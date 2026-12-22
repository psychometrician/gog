/// Simple in-memory DataFrame — a named column store.
///
/// This is a thin stand-in until Apache Arrow integration lands.
/// Every column is either a float (f64) or a string sequence.
use crate::time::TimeUnit;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum Column {
    /// Numbers, optionally declared to be moments in time.
    ///
    /// `time` is how a date column keeps being a date across the wire: the
    /// values are epoch seconds — every numeric path works on them unchanged —
    /// and the marker is what tells an axis to cut them at calendar
    /// boundaries instead of round numbers. Without it a `Date` arrived as
    /// the category string `"2026-01-02"`, the same silent fall-through a
    /// factor's levels had.
    Float {
        values: Vec<f64>,
        time: Option<TimeUnit>,
    },
    /// Text, optionally carrying the category order it was declared in.
    ///
    /// `levels` is how an R factor's order survives the trip: writing
    /// `factor(x, levels = c("Low", "Medium", "High"))` is the normal way to say
    /// what order categories go in, and without somewhere to put it the order
    /// was silently lost and the axis fell back to the order of the rows.
    Str {
        values: Vec<String>,
        levels: Option<Vec<String>>,
    },
}

#[derive(Debug, Clone, Default)]
pub struct DataFrame {
    columns: HashMap<String, Column>,
    len: usize,
    /// The rows a missing value took out when the table arrived, kept beside it
    /// so a joined mark can break where they were ([`Gaps`]). Only the table as
    /// decoded carries them: every frame derived from it is built afresh and has
    /// none, which is what keeps them out of every reading but the one that asks.
    gaps: Option<Box<Gaps>>,
    /// The order a text column's categories had in the table as it arrived, for
    /// each column whose order a dropped row changed ([`with_gaps`](Self::with_gaps)).
    /// `None` for a table that lost no row, and for one whose drops moved nothing.
    ///
    /// **A missing value moves no category** (ruled 2026-12-21). First appearance
    /// was read after the drop, so a category whose first row had a missing value
    /// went behind the ones after it: `a b c` was drawn `a c b`, on the axis, in
    /// the legend and across the panels. Unlike [`Gaps`], a subset of the rows keeps
    /// it, because a panel's categories are ordered by the same table.
    seen: Option<Arc<HashMap<String, Vec<String>>>>,
}

/// The whole table as it arrived, dropped rows included, for the one reading
/// that needs to know where they were.
///
/// A row with a missing value in a column the plot maps is dropped from the
/// table before any layer reads it, so a `line` joined the rows on either side
/// of the gap as if nothing had been there. Most plotting tools break the line
/// instead, and a missing value says exactly that: nothing is known there. This
/// is what lets the renderer put the row back for a joined mark, as a break, and
/// for no other reading of the table.
#[derive(Debug, Clone)]
pub struct Gaps {
    /// Every row in its original order, with `NaN` or an empty string where a
    /// value was missing.
    pub all: DataFrame,
    /// For each row of `all`, the mapped columns its missing values were in;
    /// empty for a row that was kept.
    pub missing: Vec<Vec<String>>,
}

/// The column a drawing for a web page carries with each row's number in the
/// table as it was sent: 0, 1, 2, … counted before a missing value dropped any
/// row ([`DataFrame::sent_rows`]).
///
/// A page finds the row under the pointer in the table it carries, which is the
/// table as sent. Where a mark stands at its row's values the page works out
/// the place itself; where `jitter`, `dodge`, `stack` or `repel` moved it, only
/// the engine knows the place, so it writes each one beside the row's number
/// (`SvgRenderer::write_row_places`). This column is how that number survives
/// the facets, moments and transforms between the table and the mark. Its name
/// begins with a control character, so no column a sentence binds can meet it.
pub const ROW: &str = "\u{1f}row";

/// The column that marks a computed row its layer leaves out: 1 where a value the
/// layer's own transform wrote lies outside the `limits` of the `color`, `size` or
/// `opacity` that reads it, and absent when no row does.
///
/// Such a row keeps its positions, so its slot stays on the axis and a neighbor's
/// width is still measured from it, and every mark skips it. Named as [`ROW`] is,
/// so no column a sentence binds can meet it.
pub const LEFT_OUT: &str = "\u{1f}left_out";

/// What [`DataFrame::measured_col`] puts before a column's name to keep its values
/// apart from its positions. A control character, as [`ROW`]'s is.
const MEASURED: &str = "\u{1f}measured:";

/// What a missing value of a mapped text column reads as in [`Gaps::all`]. It is
/// no category: [`categories_across`] never lists it, and a position read from it
/// is `NaN`, so a `path` breaks there as it does at a missing number. An empty
/// string stood here, which was listed as a category with no name, and the path
/// went through its slot. An empty string in the table itself is still a category.
pub const NO_CATEGORY: &str = "\u{1f}missing";

impl DataFrame {
    pub fn new() -> Self {
        Self::default()
    }

    /// Each row's number in the table as it was sent, before a missing value
    /// dropped any row ([`ROW`]). A row that was dropped has an empty list in
    /// [`Gaps::missing`], so the kept rows are the rest, in order. `None` if that
    /// record does not account for this table's length, so no row is ever
    /// numbered wrongly.
    pub fn sent_rows(&self) -> Option<Vec<f64>> {
        match self.gaps() {
            None => Some((0..self.len).map(|i| i as f64).collect()),
            Some(g) => {
                let kept: Vec<f64> = g.missing.iter().enumerate()
                    .filter(|(_, m)| m.is_empty())
                    .map(|(i, _)| i as f64)
                    .collect();
                (kept.len() == self.len).then_some(kept)
            }
        }
    }

    /// Drop a column, if it is there. The one operation a *rename* needs that
    /// `with_*` cannot do: `transform::share_cells` divides a tally into shares and
    /// has to retire the old name with it, since the legend titles itself from the
    /// column and would otherwise find both.
    pub fn without_col(mut self, name: &str) -> Self {
        self.columns.remove(name);
        self
    }

    pub fn with_float(mut self, name: impl Into<String>, values: Vec<f64>) -> Self {
        self.len = self.len.max(values.len());
        self.columns.insert(name.into(), Column::Float { values, time: None });
        self
    }

    /// A numeric column whose values are moments — epoch seconds, declared at
    /// the given resolution.
    pub fn with_time(mut self, name: impl Into<String>, values: Vec<f64>, unit: TimeUnit) -> Self {
        self.len = self.len.max(values.len());
        self.columns.insert(name.into(), Column::Float { values, time: Some(unit) });
        self
    }

    pub fn with_str(mut self, name: impl Into<String>, values: Vec<String>) -> Self {
        let name = name.into();
        self.len = self.len.max(values.len());
        // New values have their own order, not the arrived column's.
        if self.seen_order(&name).is_some() {
            if let Some(seen) = &mut self.seen { Arc::make_mut(seen).remove(&name); }
        }
        self.columns.insert(name, Column::Str { values, levels: None });
        self
    }

    /// A text column that declares what order its categories go in.
    pub fn with_levels(
        mut self,
        name: impl Into<String>,
        values: Vec<String>,
        levels: Vec<String>,
    ) -> Self {
        self.len = self.len.max(values.len());
        self.columns.insert(
            name.into(),
            Column::Str { values, levels: Some(levels) },
        );
        self
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn float_col(&self, name: &str) -> Option<&Vec<f64>> {
        match self.columns.get(name)? {
            Column::Float { values, .. } => Some(values),
            _ => None,
        }
    }

    /// A number column in the data's own units, for a channel that is not a
    /// position.
    ///
    /// A log or a power axis writes its positions over the column it places, so
    /// `color(v)` beside `y(v, scale = "log")` read the logarithms: a legend for
    /// values of 50 to 2,000 ran from 1.7 to 3.3, and `limits` in the data's units
    /// were laid over them. [`with_measured`](Self::with_measured) keeps the values
    /// beside the positions, and a channel reads them here.
    pub fn measured_col(&self, name: &str) -> Option<&Vec<f64>> {
        self.float_col(&format!("{MEASURED}{name}")).or_else(|| self.float_col(name))
    }

    /// Keep `name`'s values in the data's own units beside its positions.
    pub fn with_measured(self, name: &str, values: Vec<f64>) -> Self {
        self.with_float(format!("{MEASURED}{name}"), values)
    }

    /// The resolution this column's moments were declared at, if it is one of
    /// dates or timestamps. `None` for a plain number — the caller's signal to
    /// treat the values as quantities rather than calendar points.
    pub fn time_unit(&self, name: &str) -> Option<TimeUnit> {
        match self.columns.get(name)? {
            Column::Float { time, .. } => *time,
            _ => None,
        }
    }

    pub fn str_col(&self, name: &str) -> Option<&Vec<String>> {
        match self.columns.get(name)? {
            Column::Str { values, .. } => Some(values),
            _ => None,
        }
    }

    /// The order this column's categories were declared in, if any.
    pub fn levels(&self, name: &str) -> Option<&[String]> {
        match self.columns.get(name)? {
            Column::Str { levels, .. } => levels.as_deref(),
            _ => None,
        }
    }

    pub fn column_names(&self) -> impl Iterator<Item = &str> {
        self.columns.keys().map(String::as_str)
    }

    /// Keep [`Gaps`] beside this table: the rows a missing value took out.
    pub fn with_gaps(mut self, mut gaps: Gaps) -> Self {
        let mut seen: HashMap<String, Vec<String>> = HashMap::new();
        for (name, col) in &gaps.all.columns {
            let Column::Str { values, levels: None } = col else { continue };
            let sent = first_appearance(values);
            if self.str_col(name).is_some_and(|kept| first_appearance(kept) != sent) {
                seen.insert(name.clone(), sent.into_iter().map(str::to_string).collect());
            }
        }
        if !seen.is_empty() {
            let seen = Arc::new(seen);
            gaps.all.seen = Some(Arc::clone(&seen));
            self.seen = Some(seen);
        }
        self.gaps = Some(Box::new(gaps));
        self
    }

    /// The order `field`'s categories had in the table as it arrived, when a
    /// dropped row changed it.
    fn seen_order(&self, field: &str) -> Option<&[String]> {
        self.seen.as_ref()?.get(field).map(Vec::as_slice)
    }

    /// Give column `to` the arrived order of column `from`, whose values it copies.
    pub fn with_order_of(mut self, from: &str, to: &str) -> Self {
        if let Some(order) = self.seen_order(from).map(<[String]>::to_vec) {
            if let Some(seen) = &mut self.seen { Arc::make_mut(seen).insert(to.to_string(), order); }
        }
        self
    }

    /// The table as it arrived, dropped rows included; itself when none was.
    pub fn as_sent(&self) -> &DataFrame {
        self.gaps().map_or(self, |g| &g.all)
    }

    /// The rows a missing value took out when this table arrived, if any did.
    pub fn gaps(&self) -> Option<&Gaps> {
        self.gaps.as_deref()
    }

    /// The rows whose value in `field` equals `value` — one facet panel's slice.
    ///
    /// Every column keeps its declarations (a factor's levels, a date column's
    /// resolution): a panel is a subset of the rows, not a new table, so nothing
    /// about the columns' meaning changes. A frame that does not have the column
    /// is returned whole — that is what lets a layer without the facet variable
    /// appear in every panel, the way a shared reference layer should.
    pub fn filter_str_eq(&self, field: &str, value: &str) -> DataFrame {
        let Some(keys) = self.str_col(field) else { return self.clone() };
        let keep: Vec<bool> = keys.iter().map(|k| k == value).collect();
        self.keep_rows(&keep)
    }

    /// The rows whose value in `field` equals `value` — one `play` frame's slice.
    ///
    /// [`filter_str_eq`](Self::filter_str_eq)'s numeric twin, and it inherits both
    /// of that method's contracts: the columns keep their declarations, and a frame
    /// that does not have the column is returned **whole**, which is what lets a
    /// layer with no `play` binding stand still behind one that moves.
    ///
    /// Exact equality is the right test rather than a tolerance, because `value`
    /// came out of this column by way of [`frames_across`] — comparing a value to
    /// itself, not to a computed neighbor.
    pub fn filter_float_eq(&self, field: &str, value: f64) -> DataFrame {
        let Some(keys) = self.float_col(field) else { return self.clone() };
        let keep: Vec<bool> = keys.iter().map(|k| *k == value).collect();
        self.keep_rows(&keep)
    }

    /// The rows `keep` marks true, every column keeping its declarations.
    ///
    /// Split out of [`filter_str_eq`](Self::filter_str_eq) when scale limits
    /// gained a second row filter (spec §10): a stated domain excludes rows the
    /// same way a facet does, and the two must agree about what surviving means
    /// — a factor's levels, a date column's resolution — or a limited facet
    /// would quietly lose one of them. `keep` is one entry per row; any other
    /// length is a caller bug and returns the frame untouched rather than
    /// misaligning the columns.
    pub fn keep_rows(&self, keep: &[bool]) -> DataFrame {
        if keep.len() != self.len {
            return self.clone();
        }
        let mut out = DataFrame::new();
        for (name, col) in &self.columns {
            let filtered = match col {
                Column::Float { values, time } => Column::Float {
                    values: values.iter().zip(keep).filter(|(_, &k)| k).map(|(v, _)| *v).collect(),
                    time: *time,
                },
                Column::Str { values, levels } => Column::Str {
                    values: values.iter().zip(keep).filter(|(_, &k)| k).map(|(v, _)| v.clone()).collect(),
                    levels: levels.clone(),
                },
            };
            out.columns.insert(name.clone(), filtered);
        }
        out.len = keep.iter().filter(|&&k| k).count();
        out.seen = self.seen.clone();
        out
    }

    /// The rows at these indices, in this order, repeats allowed, every column
    /// keeping its declarations: a row inserted beside another copies all of its
    /// columns. An index past the end is skipped rather than misaligning the
    /// columns. Built for the map's seam (`render::geo::cut_at_seam`), where a
    /// path's step across the 180th meridian gains a point at each edge.
    pub fn take_rows(&self, idx: &[usize]) -> DataFrame {
        let idx: Vec<usize> = idx.iter().copied().filter(|&i| i < self.len).collect();
        let mut out = DataFrame::new();
        for (name, col) in &self.columns {
            let taken = match col {
                Column::Float { values, time } => Column::Float {
                    values: idx.iter().map(|&i| values[i]).collect(),
                    time: *time,
                },
                Column::Str { values, levels } => Column::Str {
                    values: idx.iter().map(|&i| values[i].clone()).collect(),
                    levels: levels.clone(),
                },
            };
            out.columns.insert(name.clone(), taken);
        }
        out.seen = self.seen.clone();
        out.len = idx.len();
        out
    }

    /// Each row repeated as many times as `times` says — the inverse of a tally.
    ///
    /// A counting statistic collapses rows into one row per slot carrying how many
    /// there were; a mark that draws **one glyph per observation** needs those rows
    /// back, which is the dot plot's pile (`transform::pile`, spec §5). Every column
    /// keeps its declaration, so a factor's order and a date's resolution survive
    /// the expansion, and a count of 0 drops the row — which is how an empty bin
    /// draws nothing. `times` is one entry per row; any other length is a caller
    /// bug and returns the frame untouched rather than misaligning the columns.
    pub fn repeat_rows(&self, times: &[usize]) -> DataFrame {
        if times.len() != self.len {
            return self.clone();
        }
        let idx: Vec<usize> = times.iter().enumerate()
            .flat_map(|(i, &n)| std::iter::repeat(i).take(n))
            .collect();
        let mut out = DataFrame::new();
        for (name, col) in &self.columns {
            let expanded = match col {
                Column::Float { values, time } => Column::Float {
                    values: idx.iter().map(|&i| values.get(i).copied().unwrap_or(f64::NAN)).collect(),
                    time: *time,
                },
                Column::Str { values, levels } => Column::Str {
                    values: idx.iter().map(|&i| values.get(i).cloned().unwrap_or_default()).collect(),
                    levels: levels.clone(),
                },
            };
            out.columns.insert(name.clone(), expanded);
        }
        out.seen = self.seen.clone();
        out.len = idx.len();
        out
    }

    /// Stack frames of the same shape end to end — the rows of the second after
    /// the rows of the first, and so on.
    ///
    /// The schema is taken from the first frame: each of its columns is
    /// concatenated across every frame, keeping that column's declaration (a
    /// factor's levels, a date's resolution). This is the join a grouped
    /// transform makes when it runs a statistic within each color group and
    /// then reassembles one frame the renderer can color — every part carries
    /// the same `(key, out, group)` columns, so column-by-column concatenation is
    /// exactly right. A column missing from a later frame contributes no rows,
    /// which would misalign the columns; callers pass frames that agree.
    pub fn vconcat(frames: &[DataFrame]) -> DataFrame {
        let mut out = DataFrame::new();
        let Some(first) = frames.first() else { return out };
        out.seen = first.seen.clone();
        let names: Vec<String> = first.columns.keys().cloned().collect();
        for name in names {
            let col = match &first.columns[&name] {
                Column::Float { time, .. } => {
                    let mut values = Vec::new();
                    for f in frames {
                        if let Some(c) = f.float_col(&name) { values.extend(c.iter().copied()); }
                    }
                    Column::Float { values, time: *time }
                }
                Column::Str { levels, .. } => {
                    let mut values = Vec::new();
                    for f in frames {
                        if let Some(c) = f.str_col(&name) { values.extend(c.iter().cloned()); }
                    }
                    Column::Str { values, levels: levels.clone() }
                }
            };
            let n = match &col {
                Column::Float { values, .. } => values.len(),
                Column::Str { values, .. } => values.len(),
            };
            out.len = out.len.max(n);
            out.columns.insert(name, col);
        }
        out
    }
}

/// The distinct values of a text column, in the order they should be shown.
///
/// One owner, because the axis, the color assignment, and every legend have to
/// agree: a chart whose bars run Low, Medium, High above a legend that runs
/// High, Low, Medium is worse than either order alone.
///
/// A **declared** order wins — an R factor's levels, which is how someone says
/// "Low, Medium, High" and means it. Otherwise it is first appearance in the
/// data, the only order the data itself supplies. That is the table as it arrived:
/// a row dropped for a missing value still says where its category comes, so the
/// drop moves none ([`DataFrame::with_gaps`]).
///
/// Levels decide the *order*, never the *membership*. A level with no rows draws
/// no mark, and a labeled gap a reader cannot interpret is worse than a shorter
/// axis; conversely a value present in the data but missing from the levels
/// keeps its place at the end rather than vanishing, because dropping a row in
/// silence is the one outcome the grammar refuses.
pub fn categories_across(frames: &[&DataFrame], field: &str) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for df in frames {
        let Some(vals) = df.str_col(field) else { continue };
        if let Some(order) = df.seen_order(field) {
            let held: HashSet<&str> = vals.iter().map(String::as_str).collect();
            for v in order.iter().filter(|v| held.contains(v.as_str())) {
                if !seen.contains(v) {
                    seen.push(v.clone());
                }
            }
        }
        for v in vals {
            if v != NO_CATEGORY && !seen.contains(v) {
                seen.push(v.clone());
            }
        }
    }

    let Some(levels) = frames.iter().find_map(|df| df.levels(field)) else {
        return seen;
    };

    let mut ordered: Vec<String> = levels.iter().filter(|l| seen.contains(l)).cloned().collect();
    for v in seen {
        if !ordered.contains(&v) {
            ordered.push(v);
        }
    }
    ordered
}

/// The distinct values of a text column in the order they first appear, a missing
/// one left out.
fn first_appearance(values: &[String]) -> Vec<&str> {
    let mut held: HashSet<&str> = HashSet::new();
    values.iter().map(String::as_str)
        .filter(|v| *v != NO_CATEGORY && held.insert(v))
        .collect()
}

/// How a row is tested for membership in one frame of a `play` sequence.
///
/// Two variants because `play` accepts either column type, which is the one place
/// it parts company with `facet` (see [`frames_across`]). A category tests by
/// string; a number tests by exact `f64` equality, which is safe here for the
/// reason [`Lattice::of`] relies on it — every value compared came out of the
/// column itself, so the ones that should coincide are bit-identical rather than
/// merely close.
#[derive(Debug, Clone, PartialEq)]
pub enum FrameKey {
    Str(String),
    Float(f64),
}

/// One frame of a `play` sequence: which rows it holds, and what it is called.
///
/// The two are kept apart because they are not the same string. A year arrives as
/// the `f64` `1957.0` and must read `1957`; a date column arrives as epoch seconds
/// and must read as a date. Formatting at the point of comparison would have the
/// strip and the filter disagree the moment either changed.
#[derive(Debug, Clone)]
pub struct FrameLevel {
    pub key: FrameKey,
    /// What the play strip reads while this frame is showing.
    pub label: String,
}

/// A distinct value as a label a reader looks *up* rather than measures.
///
/// Deliberately not `ticks::format_tick`, which would print a year 1957 as "2K":
/// that function formats a point on a measured axis, where the step says how much
/// precision is meaningful and a suffix is a kindness. A frame level has no step
/// and no neighbors — it is a name — so the rule is the plain one: an exact
/// integer prints as an integer, and anything else keeps just the digits it needs.
fn fmt_level(v: f64) -> String {
    if !v.is_finite() {
        return String::new();
    }
    if v == v.trunc() && v.abs() < 1e15 {
        return format!("{v:.0}");
    }
    let s = format!("{v:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

/// The frames a column cuts a plot into — [`categories_across`] read in time.
///
/// `play` and `facet` are the same partition: both split the rows into subsets by
/// a column's distinct values. One lays the subsets out across the page, the other
/// in sequence. So this is `categories_across` with one deliberate difference —
/// **it accepts a numeric column, where `check_facet` refuses one.**
///
/// That difference is a ruling, not an oversight, and the reason is what the two
/// subsets compete for. Facet panels compete for **page area**: N panels each get
/// 1/N of it, so a hundred of them are unreadable at any canvas size, and refusing
/// a continuous column is the only way to say so before the picture is drawn.
/// Frames compete for **time**: each plays at full size, and a hundred of them is
/// a longer loop rather than a smaller picture. The cost function genuinely
/// differs, which is why the canonical sentence has always been `play(year)` on a
/// number. What a long sequence *does* earn is a word about the loop it implies,
/// and `legality::check_play` says it.
///
/// A text column delegates whole, so a declared factor order runs the frames the
/// same way it runs an axis. A numeric column takes its distinct values **sorted
/// ascending**, which is also what puts a year, or a date, in the only order it
/// could sensibly play in — there is nothing to declare and nothing to guess.
pub fn frames_across(frames: &[&DataFrame], field: &str) -> Vec<FrameLevel> {
    // A text column is the facet case exactly, levels and all.
    if frames.iter().any(|df| df.str_col(field).is_some()) {
        return categories_across(frames, field)
            .into_iter()
            .map(|v| FrameLevel { key: FrameKey::Str(v.clone()), label: v })
            .collect();
    }

    let unit = frames.iter().find_map(|df| df.time_unit(field));
    let mut seen: Vec<f64> = Vec::new();
    for df in frames {
        let Some(vals) = df.float_col(field) else { continue };
        for v in vals {
            if v.is_finite() {
                seen.push(*v);
            }
        }
    }
    seen.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    seen.dedup();

    seen.into_iter()
        .map(|v| FrameLevel {
            key: FrameKey::Float(v),
            label: match unit {
                Some(u) => crate::time::fmt_moment(v, u),
                None => fmt_level(v),
            },
        })
        .collect()
}

/// The shortest a frame may hold, in default holds: a quarter, 0.2 s at the
/// normal pace, which is about one fixation. A gap far smaller than the
/// sequence's usual step would otherwise flash a frame too briefly to see, and a
/// frame nobody can see is a frame dropped in silence.
const HOLD_SHORTEST: f64 = 0.25;

/// The longest a frame may hold, in default holds: four, 3.2 s at the normal
/// pace. Nothing moves while a frame holds, since frames do not tween, so a hold
/// much longer than this reads as a sequence that has stopped rather than as a
/// long stretch of time. Past it a gap reads as "long", not as how long.
const HOLD_LONGEST: f64 = 4.0;

/// How long each frame of a `play` sequence holds, in **default holds**, in
/// frame order — so a hold is this times `ChannelDef::frame_seconds`, and `speed`
/// divides every hold alike without touching their proportions.
///
/// A frame of a numeric or date column stands for the stretch from its value to
/// the next, so it holds in proportion to that gap: 2000, 2001, 2002 and 2020
/// hold 1, 1, 4 and 1 rather than 1 each, and eighteen years no longer pass as
/// fast as one. Four rules finish it:
///
/// - **The typical step holds one default hold.** The reference is the median
///   gap (the lower one of an even count, so it is a gap the data has), which is
///   what keeps an evenly spaced sequence exactly as it was, and keeps the usual
///   pace of an uneven one at the pace an even one reads at.
/// - **The last frame holds one default hold.** It has no next value, so it gets
///   the typical step. The loop back to the first frame is not a stretch of time.
/// - **Holds run from a quarter to four**, for the reasons on the two bounds.
/// - **Holds are rounded to the nearest quarter.** A few percent in a hold is not
///   something a reader can see, and without the rounding months of 28 to 31 days
///   and years of 365 or 366 would each hold a slightly different time.
///
/// A category has no gaps, only an order, so every frame of one holds one default
/// hold, as every frame of every sequence did before this rule.
pub fn frame_holds(levels: &[FrameLevel]) -> Vec<f64> {
    let values: Option<Vec<f64>> = levels
        .iter()
        .map(|l| match l.key {
            FrameKey::Float(v) => Some(v),
            FrameKey::Str(_) => None,
        })
        .collect();
    let Some(values) = values.filter(|v| v.len() >= 2) else {
        return vec![1.0; levels.len()];
    };
    // Sorted ascending and distinct already (`frames_across`), so every gap is
    // positive and finite.
    let gaps: Vec<f64> = values.windows(2).map(|w| w[1] - w[0]).collect();
    let mut sorted = gaps.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let step = sorted[(sorted.len() - 1) / 2];
    // In quarters, rounded, then bounded: a quarter is a power of two, so every
    // hold and every sum of holds below is exact, and an even sequence gets
    // exactly 1.0 per frame — the arithmetic every played plot had before.
    let quarters = |g: f64| {
        (g / step * 4.0).round().clamp(HOLD_SHORTEST * 4.0, HOLD_LONGEST * 4.0) / 4.0
    };
    gaps.iter().map(|&g| quarters(g)).chain(std::iter::once(1.0)).collect()
}

/// The step of a numeric column whose values sit on evenly spaced lines, as the
/// columns of a measured grid do: `None` unless every gap between two neighboring
/// distinct values is a whole multiple of the smallest gap, and at least half of
/// the lines from the first value to the last hold a value.
///
/// **What makes a number a cell** (spec §5, ruled 2026-12-12). A date owns a slot,
/// the smallest gap between two dates, because a calendar has units; a number has
/// none, so the only evidence that numbers are the centers of cells is the grid
/// itself. `maunga_whau`'s `east` (20, 40, …, 620) is one, and so is a census
/// year column with one census missing. A scatter's `gdp` is not: its gaps share
/// no step. The half is the guard for integers, whose gaps are all whole multiples
/// of 1: 142 populations spread over a billion steps of 1 would be cells no one
/// could see. A line missing here and there is a hole in a grid; most lines
/// missing is not a grid.
///
/// A whole multiple is read to a millionth of the step, since `seq(0.1, 2, 0.1)`
/// stores gaps that differ in the last bits. One distinct value has no gap, so no
/// step, and the caller says so.
pub fn even_step(col: &[f64]) -> Option<f64> {
    let mut v: Vec<f64> = col.iter().copied().filter(|f| f.is_finite()).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v.dedup();
    if v.len() < 2 {
        return None;
    }
    let span = v[v.len() - 1] - v[0];
    let step = v.windows(2).map(|w| w[1] - w[0]).fold(f64::INFINITY, f64::min);
    if !(step > span * 1e-12) {
        return None;
    }
    let whole = v.windows(2).all(|w| {
        let k = (w[1] - w[0]) / step;
        (k - k.round()).abs() <= 1e-6 * k.round().max(1.0)
    });
    let lines = (span / step).round() + 1.0;
    (whole && (v.len() as f64) * 2.0 >= lines).then_some(step)
}

/// The grid two numeric columns describe — [`categories_across`]'s numeric
/// sibling, and what a `surface` reads instead of a footprint (spec §15).
///
/// A `bar` in the cube stands on a **cell** and reads its two pairs of edges off
/// the table. A surface has no cell: its rows are **nodes**, and the sheet is the
/// quads between adjacent ones — so what it needs is not an extent but an
/// *adjacency*, and the data already states one. The sorted distinct values of `x`
/// are the mesh's columns, of `y` its rows, and each row of the table lands at one
/// crossing.
///
/// **Recovered rather than declared, so one mechanism serves every source.** A
/// table the user built on a grid and a `density` estimate over a cut plane arrive
/// here the same shape, and neither has to say so. Exact equality is the right
/// test for both: `expand.grid` repeats the identical `f64`, and a cut mesh
/// computes each cell's center from the same cutpoints, so the values that should
/// coincide are bit-identical rather than merely close. Values that *don't*
/// coincide simply describe a finer lattice with holes in it, which is the case
/// [`Lattice::faces`] reports rather than papers over.
///
/// Lives here, below both callers, because `legality` asks whether a face can be
/// drawn and the mark writer draws it: two copies of this would be the drift that
/// `positions` was moved down to end.
pub struct Lattice {
    /// The distinct `x` values, ascending — the mesh's columns.
    pub xs: Vec<f64>,
    /// The distinct `y` values, ascending — the mesh's rows.
    pub ys: Vec<f64>,
    /// `node[j * xs.len() + i]` is the table row sitting at column `i`, row `j`,
    /// or `None` where the grid has a hole. A later row wins a collision, which
    /// only arises when a table states one crossing twice; `collided` counts them,
    /// so the caller can say so rather than drop the earlier row unseen.
    node: Vec<Option<usize>>,
    /// How many rows landed on a crossing an earlier row already held. Each is a
    /// row the mesh does not draw, which `legality::check_surface` refuses.
    pub collided: usize,
}

impl Lattice {
    /// Read the lattice two columns describe. `None` if either column is absent
    /// or holds no finite value — the caller then has nothing to draw and says so.
    pub fn of(xs_col: &[f64], ys_col: &[f64]) -> Option<Lattice> {
        let n = xs_col.len().min(ys_col.len());
        Lattice::of_rows(xs_col, ys_col, &(0..n).collect::<Vec<_>>())
    }

    /// The lattice of only these rows, its nodes still naming rows of the whole
    /// table: one sheet of several, when a `group` splits a surface's rows.
    pub fn of_rows(xs_col: &[f64], ys_col: &[f64], rows: &[usize]) -> Option<Lattice> {
        let n = xs_col.len().min(ys_col.len());
        let rows: Vec<usize> = rows.iter().copied().filter(|&r| r < n).collect();
        let axis = |col: &[f64]| -> Vec<f64> {
            let mut v: Vec<f64> = rows.iter().map(|&r| col[r]).filter(|f| f.is_finite()).collect();
            v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            v.dedup();
            v
        };
        let (xs, ys) = (axis(xs_col), axis(ys_col));
        if xs.is_empty() || ys.is_empty() {
            return None;
        }
        let mut node = vec![None; xs.len() * ys.len()];
        let mut collided = 0;
        for &r in &rows {
            // NaN is skipped *before* the search, not by it: inside the
            // comparator a NaN would panic on the `unwrap`, never reach the
            // `else` arm the way ±infinity does — and a NaN coordinate is
            // reachable, through `GOG_STRICT=0` on a log axis.
            if !xs_col[r].is_finite() || !ys_col[r].is_finite() {
                continue; // a non-finite coordinate — no crossing to sit at
            }
            let (Ok(i), Ok(j)) = (
                xs.binary_search_by(|p| p.partial_cmp(&xs_col[r]).unwrap()),
                ys.binary_search_by(|p| p.partial_cmp(&ys_col[r]).unwrap()),
            ) else {
                continue; // finite values are all on the axes; kept for safety
            };
            if node[j * xs.len() + i].replace(r).is_some() {
                collided += 1;
            }
        }
        Some(Lattice { xs, ys, node, collided })
    }

    /// The table row at column `i`, row `j`, if the grid has one there.
    pub fn at(&self, i: usize, j: usize) -> Option<usize> {
        *self.node.get(j * self.xs.len() + i)?
    }

    /// Every complete block of four adjacent nodes, as the table rows at its
    /// corners in `(i,j), (i+1,j), (i+1,j+1), (i,j+1)` order — counter-clockwise
    /// seen from above, matching the winding the projector's face culling expects.
    ///
    /// A block with any corner missing is skipped, which is what makes a hole an
    /// opening in the sheet rather than a face drawn across it.
    pub fn faces(&self) -> Vec<[usize; 4]> {
        let mut out = Vec::new();
        for j in 0..self.ys.len().saturating_sub(1) {
            for i in 0..self.xs.len().saturating_sub(1) {
                if let (Some(a), Some(b), Some(c), Some(d)) = (
                    self.at(i, j), self.at(i + 1, j), self.at(i + 1, j + 1), self.at(i, j + 1),
                ) {
                    out.push([a, b, c, d]);
                }
            }
        }
        out
    }

    /// How many crossings the lattice has, and how many the table filled — the two
    /// numbers the partial-mesh Assumption reports (spec §15).
    pub fn fill(&self) -> (usize, usize) {
        (self.node.len(), self.node.iter().filter(|n| n.is_some()).count())
    }
}

/// The rows of each sheet a `group` names: one list per value of `keys`, in the
/// order the values first appear, or every row as one list when there is no
/// group. A surface's check and its writer both split by it, so it lives below
/// both rather than being written twice.
pub fn split_rows(keys: Option<&[String]>, n: usize) -> Vec<Vec<usize>> {
    let Some(keys) = keys else { return vec![(0..n).collect()] };
    let mut seen: Vec<&str> = Vec::new();
    let mut out: Vec<Vec<usize>> = Vec::new();
    for (r, k) in keys.iter().enumerate().take(n) {
        match seen.iter().position(|s| *s == k.as_str()) {
            Some(i) => out[i].push(r),
            None => {
                seen.push(k);
                out.push(vec![r]);
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// **A grid's numbers have a step; a scatter's do not** (ruled 2026-12-12).
    /// Every gap a whole multiple of the smallest, and at least half the lines
    /// held: a missing line is a hole, most lines missing is not a grid.
    #[test]
    fn even_step_reads_a_grid_and_refuses_a_scatter() {
        let east: Vec<f64> = (1..=31).map(|i| 20.0 * i as f64).collect();
        assert_eq!(even_step(&east), Some(20.0));
        // Repeats and order do not matter: the lines are the distinct values.
        assert_eq!(even_step(&[30.0, 10.0, 20.0, 10.0, 30.0]), Some(10.0));
        // One census missing is a hole in the grid.
        assert_eq!(even_step(&[1950.0, 1960.0, 1970.0, 1990.0]), Some(10.0));
        // Stored tenths differ in their last bits and are still one step.
        let tenths: Vec<f64> = (1..=20).map(|i| i as f64 * 0.1).collect();
        assert!(even_step(&tenths).is_some_and(|s| (s - 0.1).abs() < 1e-9));
        // A scatter's gaps share no step.
        assert_eq!(even_step(&[974.6, 5937.0, 6223.4, 4797.2, 12779.4]), None);
        // Integers are all whole multiples of 1, but three values over a thousand
        // lines are not a grid.
        assert_eq!(even_step(&[0.0, 1.0, 1000.0]), None);
        // One value has no gap; non-finite values are not lines.
        assert_eq!(even_step(&[5.0, 5.0]), None);
        assert_eq!(even_step(&[0.0, f64::NAN, 2.0, 4.0]), Some(2.0));
    }

    fn frame(values: &[&str], levels: Option<&[&str]>) -> DataFrame {
        let v: Vec<String> = values.iter().map(|s| s.to_string()).collect();
        match levels {
            Some(l) => DataFrame::new().with_levels("sev", v, l.iter().map(|s| s.to_string()).collect()),
            None => DataFrame::new().with_str("sev", v),
        }
    }

    #[test]
    fn without_levels_the_data_order_stands() {
        let df = frame(&["High", "Low", "Medium"], None);
        assert_eq!(categories_across(&[&df], "sev"), ["High", "Low", "Medium"]);
    }

    /// A 3×2 grid stated in scrambled row order still recovers as a 3×2 grid with
    /// two faces — the whole point of *recovering* the lattice rather than trusting
    /// the table to arrive sorted.
    #[test]
    fn a_grid_recovers_its_own_lattice_whatever_order_the_rows_arrive_in() {
        let xs = [2.0, 0.0, 1.0, 1.0, 2.0, 0.0];
        let ys = [10.0, 20.0, 20.0, 10.0, 20.0, 10.0];
        let l = Lattice::of(&xs, &ys).unwrap();
        assert_eq!(l.xs, [0.0, 1.0, 2.0]);
        assert_eq!(l.ys, [10.0, 20.0]);
        assert_eq!(l.fill(), (6, 6));
        assert_eq!(l.faces().len(), 2, "a 3x2 grid has two quads");
        // Each face names its four table rows counter-clockwise from (i,j).
        assert_eq!(l.faces()[0], [5, 3, 2, 1]);
    }

    /// A NaN coordinate is a row with no crossing, never a panic. Reachable:
    /// `GOG_STRICT=0` on a log axis writes NaN into the column a `surface`
    /// then reads, and a panic here aborts the CLI and traps the wasm module.
    #[test]
    fn a_nan_coordinate_is_skipped_rather_than_a_panic() {
        let xs = [0.0, 1.0, f64::NAN, 0.0, 1.0, f64::NEG_INFINITY];
        let ys = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let l = Lattice::of(&xs, &ys).unwrap();
        assert_eq!(l.xs, [0.0, 1.0]);
        assert_eq!(l.ys, [0.0, 1.0]);
        // Four finite crossings sit; the NaN row and the -inf row sit nowhere.
        assert_eq!(l.fill(), (4, 4));
    }

    /// A scatter is the case the fatal check exists for: *n* points in general
    /// position describe an *n*×*n* lattice holding *n* nodes, and not one complete
    /// block of four. A surface over it would be an empty panel (spec §15).
    #[test]
    fn a_scatter_describes_a_lattice_with_no_complete_face() {
        let xs = [0.11, 0.42, 0.77, 0.93, 0.28];
        let ys = [0.51, 0.13, 0.88, 0.34, 0.67];
        let l = Lattice::of(&xs, &ys).unwrap();
        assert_eq!(l.fill(), (25, 5));
        assert!(l.faces().is_empty(), "scattered points must yield no face");
    }

    /// A hole is an opening in the sheet, not a face drawn across it: drop one
    /// corner of a 3×3 grid and the three faces not touching it survive.
    #[test]
    fn a_hole_removes_only_the_faces_that_touch_it() {
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for j in 0..3 {
            for i in 0..3 {
                if (i, j) == (0, 0) { continue }
                xs.push(i as f64);
                ys.push(j as f64);
            }
        }
        let l = Lattice::of(&xs, &ys).unwrap();
        assert_eq!(l.fill(), (9, 8));
        assert_eq!(l.faces().len(), 3, "a full 3x3 has four quads; one corner kills one");
        assert_eq!(l.at(0, 0), None);
    }

    #[test]
    fn declared_levels_decide_the_order() {
        // The whole point: the rows arrive High, Low, Medium and the chart
        // still reads Low, Medium, High.
        let df = frame(&["High", "Low", "Medium"], Some(&["Low", "Medium", "High"]));
        assert_eq!(categories_across(&[&df], "sev"), ["Low", "Medium", "High"]);
    }

    #[test]
    fn a_level_with_no_rows_gets_no_slot() {
        // Levels say what order, the data says what is there.
        let df = frame(&["High", "Low"], Some(&["Low", "Medium", "High"]));
        assert_eq!(categories_across(&[&df], "sev"), ["Low", "High"]);
    }

    #[test]
    fn a_value_missing_from_the_levels_is_kept_not_dropped() {
        // Silently losing a row is the one outcome the grammar refuses, so an
        // unlisted value goes last rather than nowhere.
        let df = frame(&["High", "Other", "Low"], Some(&["Low", "High"]));
        assert_eq!(categories_across(&[&df], "sev"), ["Low", "High", "Other"]);
    }

    #[test]
    fn levels_carry_across_layers() {
        let a = frame(&["High"], Some(&["Low", "Medium", "High"]));
        let b = frame(&["Low", "Medium"], None);
        assert_eq!(categories_across(&[&a, &b], "sev"), ["Low", "Medium", "High"]);
    }

    #[test]
    fn a_column_with_no_levels_reports_none() {
        let df = frame(&["a"], None);
        assert!(df.levels("sev").is_none());
        assert!(df.levels("nope").is_none());
    }

    #[test]
    fn vconcat_stacks_rows_and_keeps_the_group_levels() {
        // Two per-group results reassembled into one frame: the key and count
        // columns run end to end, and the group column keeps its declared order
        // so colors and the legend follow the factor, not row order.
        let a = DataFrame::new()
            .with_float("x", vec![1.0, 2.0])
            .with_float("count", vec![3.0, 4.0])
            .with_levels("g", vec!["b".into(), "b".into()], vec!["b".into(), "a".into()]);
        let b = DataFrame::new()
            .with_float("x", vec![1.0, 2.0])
            .with_float("count", vec![5.0, 6.0])
            .with_levels("g", vec!["a".into(), "a".into()], vec!["b".into(), "a".into()]);
        let out = DataFrame::vconcat(&[a, b]);
        assert_eq!(out.len(), 4);
        assert_eq!(out.float_col("x").unwrap(), &[1.0, 2.0, 1.0, 2.0]);
        assert_eq!(out.float_col("count").unwrap(), &[3.0, 4.0, 5.0, 6.0]);
        assert_eq!(out.str_col("g").unwrap(), &["b", "b", "a", "a"]);
        assert_eq!(out.levels("g"), Some(["b".to_string(), "a".to_string()].as_slice()));
    }

    #[test]
    fn vconcat_of_nothing_is_empty() {
        assert!(DataFrame::vconcat(&[]).is_empty());
    }

    #[test]
    fn a_time_column_is_still_numeric_and_knows_its_unit() {
        // The marker rides on the Float variant precisely so every numeric
        // path — ranges, transforms, scales — works on a date unchanged.
        let df = DataFrame::new()
            .with_time("day", vec![0.0, 86_400.0], crate::time::TimeUnit::Day)
            .with_float("v", vec![1.0, 2.0]);
        assert_eq!(df.time_unit("day"), Some(crate::time::TimeUnit::Day));
        assert!(df.float_col("day").is_some());
        assert!(df.time_unit("v").is_none());
        assert!(df.time_unit("nope").is_none());
    }

    /// A year is an `f64` on the wire and must not read like one. This is the
    /// whole reason `FrameLevel` keeps the key and the label apart.
    #[test]
    fn a_numeric_frame_reads_as_a_number_and_plays_in_order() {
        let df = DataFrame::new()
            .with_float("year", vec![1967.0, 1957.0, 1967.0, 1962.0])
            .with_float("v", vec![1.0, 2.0, 3.0, 4.0]);
        let frames = frames_across(&[&df], "year");
        let labels: Vec<&str> = frames.iter().map(|f| f.label.as_str()).collect();
        assert_eq!(labels, ["1957", "1962", "1967"], "sorted ascending, and no `.0`");
        assert_eq!(frames[0].key, FrameKey::Float(1957.0));
    }

    /// A text column is the facet case exactly, declared order and all — the
    /// point being that `play` did not grow a second ordering rule.
    #[test]
    fn a_categorical_frame_honors_declared_levels() {
        let df = DataFrame::new().with_levels(
            "size",
            vec!["High".into(), "Low".into(), "Medium".into()],
            vec!["Low".into(), "Medium".into(), "High".into()],
        );
        let frames = frames_across(&[&df], "size");
        let labels: Vec<&str> = frames.iter().map(|f| f.label.as_str()).collect();
        assert_eq!(labels, ["Low", "Medium", "High"]);
    }

    /// A frame holds in proportion to the gap to the next value, bounded and
    /// rounded — and an even sequence holds exactly what it always did.
    #[test]
    fn a_frame_holds_in_proportion_to_the_gap_it_stands_for() {
        let holds = |years: Vec<f64>| {
            let df = DataFrame::new().with_float("t", years);
            frame_holds(&frames_across(&[&df], "t"))
        };
        // Even: exactly 1.0 each, so the SMIL is byte-for-byte the old one.
        assert_eq!(holds(vec![1952.0, 1957.0, 1962.0, 1967.0]), [1.0; 4]);
        // 18 years is capped at four steps; the last frame holds one.
        assert_eq!(holds(vec![2000.0, 2001.0, 2002.0, 2020.0]), [1.0, 1.0, 4.0, 1.0]);
        // A near-duplicate is floored at a quarter, not flashed.
        assert_eq!(holds(vec![2000.0, 2001.0, 2001.01, 2002.0, 2003.0]),
                   [1.0, 0.25, 1.0, 1.0, 1.0]);
        // Rounded to quarters: 15 years against a 20-year step is 0.75.
        assert_eq!(holds(vec![1952.0, 1972.0, 1992.0, 2007.0]), [1.0, 1.0, 0.75, 1.0]);
        // Months of 28 to 31 days hold alike.
        let day = crate::time::SECS_PER_DAY;
        let months: Vec<f64> = [0.0, 31.0, 59.0, 90.0, 120.0].iter().map(|d| d * day).collect();
        let df = DataFrame::new().with_time("m", months, crate::time::TimeUnit::Day);
        assert_eq!(frame_holds(&frames_across(&[&df], "m")), [1.0; 5]);
        // A category has an order and no gaps.
        let df = DataFrame::new().with_str("c", vec!["b".into(), "a".into(), "c".into()]);
        assert_eq!(frame_holds(&frames_across(&[&df], "c")), [1.0; 3]);
    }

    /// A date column plays as dates. Without the `TimeUnit` branch a `Date` frame
    /// would read as epoch seconds — the same silent fall-through the marker
    /// exists to close.
    #[test]
    fn a_date_frame_reads_as_a_date() {
        let df = DataFrame::new()
            .with_time("day", vec![86_400.0, 0.0], crate::time::TimeUnit::Day);
        let frames = frames_across(&[&df], "day");
        let labels: Vec<&str> = frames.iter().map(|f| f.label.as_str()).collect();
        assert_eq!(labels, ["1970-01-01", "1970-01-02"]);
    }

    /// The static-backdrop rule, one level down: a table without the column is
    /// returned whole, so a layer that does not animate is drawn in every frame.
    #[test]
    fn a_frame_filter_leaves_a_table_without_the_column_alone() {
        let df = DataFrame::new().with_float("v", vec![1.0, 2.0, 3.0]);
        assert_eq!(df.filter_float_eq("year", 1957.0).len(), 3);

        let played = DataFrame::new()
            .with_float("year", vec![1957.0, 1962.0, 1957.0])
            .with_float("v", vec![1.0, 2.0, 3.0]);
        assert_eq!(played.filter_float_eq("year", 1957.0).len(), 2);
    }

    /// A fractional level keeps the digits it needs and no more.
    #[test]
    fn a_fractional_level_is_not_padded() {
        assert_eq!(fmt_level(0.5), "0.5");
        assert_eq!(fmt_level(-3.0), "-3");
        assert_eq!(fmt_level(1957.0), "1957");
    }
}
