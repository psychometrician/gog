//! The request envelope — the JSON a binding sends, decoded into engine types.
//!
//! `ir.rs` owns the *spec* contract. This module owns what wraps it on the way
//! in: the spec plus the column-oriented data tables, and the policy for what
//! happens to a row that is missing a value.
//!
//! It lives here rather than in a bridge because there is more than one bridge.
//! `gog-cli` speaks this format over stdin; the WebAssembly build speaks it over
//! a pointer into linear memory. Two decoders would be two chances to disagree
//! about which rows get dropped, and a disagreement there is not a crash — it is
//! the browser quietly drawing a different dataset than the command line. That
//! is the failure a deleted `png.rs` already taught this project once, when
//! duplicated layout code drifted until one renderer drew untransformed data.
//!
//! Missing values are the whole of the policy, and it has three parts. A row is
//! dropped only when a column the plot *maps* has no value in it, because real
//! tables carry gaps in columns a given plot never reads and shrinking `n` for
//! those would be a silent lie. The drop is **counted and named**, never
//! silent. And a `None` in an unmapped column becomes `NaN`, which is inert
//! because nothing reads it.

use crate::data::DataFrame;
use crate::ir::Figure;
use crate::time::TimeUnit;
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};

/// One table, as a binding sends it: columns rather than rows.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct DataFrameJson {
    /// A `None` is a missing value. R's `NA` crosses the wire as JSON `null`
    /// (`na = "null"` in the binding's `toJSON`), not as the string `"NA"`,
    /// which would fail the `f64` parse.
    #[serde(default)]
    pub floats: HashMap<String, Vec<Option<f64>>>,
    #[serde(default)]
    pub strings: HashMap<String, Vec<Option<String>>>,
    /// Declared category order for a text column — an R factor's levels.
    /// Absent for a plain character column, which has no declared order.
    #[serde(default)]
    pub levels: HashMap<String, Vec<String>>,
    /// Declared resolution for a temporal column — `"day"` for an R `Date`,
    /// `"second"` for a `POSIXct`. The values live in `floats` as epoch
    /// seconds; this marker is what keeps them being dates.
    #[serde(default)]
    pub dates: HashMap<String, TimeUnit>,
}

/// One plot, or a page of them, plus the tables it reads.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderRequest {
    /// The two shapes are told apart by their own required fields, so every
    /// spec ever written still parses and no binding needed a flag day to gain
    /// composition.
    pub spec: Figure,
    #[serde(default)]
    pub data: HashMap<String, DataFrameJson>,
    /// A word mixed into every id the drawing mints, so two copies of one drawing
    /// on one web page keep their definitions apart (`plot::salted`).
    ///
    /// Ids are derived from the drawing, which keeps a saved file reproducible,
    /// and a browser resolves an id against the whole document. So the same plot
    /// twice in one page, or in two notebooks JupyterLab holds in one document,
    /// named one clip and one texture twice, and the second copy drew with the
    /// first's; when the first sat in a hidden tab its textures drew as nothing.
    /// A binding embedding a drawing in a page sends the id of the block it
    /// writes, and the page's own redraws send the same word. A file written to
    /// disk sends none and stays byte for byte what it was.
    #[serde(default)]
    pub salt: Option<String>,
    /// Whether the drawing goes into a page that reads the row under the pointer
    /// (2026-10-15: a hover readout on every plot whose marks are rows).
    ///
    /// Then each panel whose marks stand at their own values carries the frame a
    /// brush already writes: where the panel is and what its axes measure, which
    /// is all the page needs to place a row. **Only a block asks**, as only a
    /// block sends a `salt`, so a file written to disk (`render_svg`, `save_svg`,
    /// `save_png`, the book's PDF) is byte for byte what it was. A table longer
    /// than [`crate::render::svg::POINTER_ROWS`] rows is not read this way.
    #[serde(default)]
    pub pointer: bool,
}

/// The engine's version, which a refusal of an unknown key states.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// The direction `gog-cli` gives after [`unknown_key`]'s sentence.
pub const CLI_FIX: &str = "Use the engine that came with the package: unset \
    GOG_CLI_PATH, or point it at a newer gog-cli. In a gog checkout, build it with \
    `cargo build --release -p gog-cli`.";

/// The direction the browser engine gives after [`unknown_key`]'s sentence.
pub const PAGE_FIX: &str = "This page holds a browser engine older than the package \
    that wrote the plot. Install the package again, so that the page carries the \
    browser engine that came with it.";

/// What to say when a request holds a key or a word this engine does not know,
/// or `None` when its parse error is about something else.
///
/// Every request struct refuses a key it does not know (`deny_unknown_fields`).
/// Before, an older engine read a newer package's request and dropped the key in
/// silence: `y(share, percent = TRUE)` sent to an engine from before `percent`
/// drew a plain axis, and nothing said that the package and the engine came from
/// two releases. A version number on the wire was the other design. It cannot
/// catch a stale build of the same version, which is the case in a checkout,
/// and the key names exactly what would have been dropped. `fix` is the bridge's
/// own direction: [`CLI_FIX`] or [`PAGE_FIX`].
///
/// `input` is the request as sent. A figure is untagged (`ir::Figure`), so serde
/// reports one it cannot read without the reason; it is read again here, as the
/// shape its own keys name, to find the key.
pub fn unknown_key(input: &str, parse_error: &str, fix: &str) -> Option<String> {
    let mut error = parse_error.to_string();
    if error.contains("untagged enum Figure") {
        let spec = serde_json::from_str::<serde_json::Value>(input).ok()?.get("spec")?.clone();
        error = figure_error(&spec)?;
    }
    let quoted = |before: &str| {
        let rest = &error[error.find(before)? + before.len()..];
        Some(rest[..rest.find('`')?].to_string())
    };
    if let Some(key) = quoted("unknown field `") {
        return Some(format!(
            "gog: this engine (gog {ENGINE_VERSION}) does not know `{key}`, which the \
             request holds, so it draws nothing. The package that wrote the request is \
             newer than the engine, which would otherwise have drawn the plot without \
             `{key}`. {fix}"
        ));
    }
    if let Some(word) = quoted("unknown variant `") {
        return Some(format!(
            "gog: this engine (gog {ENGINE_VERSION}) does not know the word `{word}`, \
             which the request holds. The package that wrote the request is newer than \
             the engine. {fix}"
        ));
    }
    None
}

/// Why a figure does not parse, read as the shape its keys name: a page by
/// `arrange` or `cells`, each of whose cells is read first, and otherwise a plot.
/// Only the error path comes here, so reading through `serde_json::Value`, which
/// merges a repeated key, costs nothing a drawing needs.
fn figure_error(figure: &serde_json::Value) -> Option<String> {
    use crate::ir::{PageSpec, PlotSpec};
    if figure.get("arrange").is_some() || figure.get("cells").is_some() {
        let cells = figure.get("cells").and_then(serde_json::Value::as_array);
        if let Some(found) = cells.into_iter().flatten().find_map(figure_error) {
            return Some(found);
        }
        return serde_json::from_value::<PageSpec>(figure.clone()).err().map(|e| e.to_string());
    }
    serde_json::from_value::<PlotSpec>(figure.clone()).err().map(|e| e.to_string())
}

/// Turn the wire's tables into engine tables, dropping rows a missing value has
/// made unplottable.
///
/// Returns the frames and one message per table that lost rows. The messages are
/// **returned rather than printed** because only one of the callers has a stderr
/// to print to: a WebAssembly build has none, and a decoder that reported by
/// `eprintln!` would drop its diagnostics on the floor in the browser. Deciding
/// where words go belongs to the bridge, not to the decoding.
pub fn decode(request: RenderRequest) -> (HashMap<String, DataFrame>, Vec<String>) {
    let mut data: HashMap<String, DataFrame> = HashMap::new();
    let mut remarks: Vec<String> = Vec::new();

    for (name, df_json) in request.data {
        // Every column a plot on the page maps from this table. A page's cells share
        // the data registry, so a row is dropped only if the column it is missing is
        // mapped *somewhere* — the union, not one plot's answer.
        let crate::ir::RowNeeds { place: mapped, look } = request.spec.plots().iter()
            .map(|s| s.row_needs(&name)).fold(Default::default(), crate::ir::RowNeeds::joined);
        // Frames are rectangular, so every column is the same length; take the
        // longest defensively.
        let n = df_json
            .floats
            .values()
            .map(Vec::len)
            .chain(df_json.strings.values().map(Vec::len))
            .max()
            .unwrap_or(0);

        let mut keep = vec![true; n];
        let mut culprits: BTreeSet<String> = BTreeSet::new();
        {
            let mut veto = |col: &str, missing: &[bool]| {
                if !mapped.contains(col) {
                    return;
                }
                let mut hit = false;
                for (i, &is_missing) in missing.iter().enumerate() {
                    if is_missing {
                        keep[i] = false;
                        hit = true;
                    }
                }
                if hit {
                    culprits.insert(col.to_string());
                }
            };
            for (col, vals) in &df_json.floats {
                veto(col, &vals.iter().map(Option::is_none).collect::<Vec<_>>());
            }
            for (col, vals) in &df_json.strings {
                veto(col, &vals.iter().map(Option::is_none).collect::<Vec<_>>());
            }
        }
        let dropped = keep.iter().filter(|&&k| !k).count();

        // Which mapped columns each row was missing, for the dropped rows' record
        // below. Read before the columns are consumed.
        let mut missing: Vec<Vec<String>> = vec![Vec::new(); n];
        if dropped > 0 {
            let mut note = |col: &str, gaps: Vec<bool>| {
                if mapped.contains(col) {
                    for (i, g) in gaps.into_iter().enumerate() {
                        if g { missing[i].push(col.to_string()); }
                    }
                }
            };
            for (col, vals) in &df_json.floats {
                note(col, vals.iter().map(Option::is_none).collect());
            }
            for (col, vals) in &df_json.strings {
                note(col, vals.iter().map(Option::is_none).collect());
            }
        }
        // Every row, the dropped ones too, so a joined mark can break where a
        // dropped row was (`data::Gaps`). Built only when a row was dropped, so a
        // complete table carries nothing extra.
        let mut all = (dropped > 0).then(DataFrame::new);

        let mut df = DataFrame::new();
        for (col, vals) in df_json.floats {
            // A dropped row's `None` never survives to be unwrapped; a `None` in
            // an unmapped column (row kept) becomes NaN, inert because nothing
            // reads it.
            if let Some(a) = all.take() {
                let every: Vec<f64> = vals.iter().map(|v| v.unwrap_or(f64::NAN)).collect();
                all = Some(match df_json.dates.get(&col) {
                    Some(unit) => a.with_time(col.clone(), every, *unit),
                    None => a.with_float(col.clone(), every),
                });
            }
            let clean: Vec<f64> = vals
                .into_iter()
                .zip(&keep)
                .filter(|(_, &k)| k)
                .map(|(v, _)| v.unwrap_or(f64::NAN))
                .collect();
            df = match df_json.dates.get(&col) {
                Some(unit) => df.with_time(col, clean, *unit),
                None => df.with_float(col, clean),
            };
        }
        for (col, vals) in df_json.strings {
            if let Some(a) = all.take() {
                // A missing category is not one with an empty name (`data::NO_CATEGORY`).
                let none = if mapped.contains(col.as_str()) { crate::data::NO_CATEGORY } else { "" };
                let every: Vec<String> = vals.iter()
                    .map(|v| v.clone().unwrap_or_else(|| none.to_string()))
                    .collect();
                all = Some(match df_json.levels.get(&col) {
                    Some(levels) => a.with_levels(col.clone(), every, levels.clone()),
                    None => a.with_str(col.clone(), every),
                });
            }
            let clean: Vec<String> = vals
                .into_iter()
                .zip(&keep)
                .filter(|(_, &k)| k)
                .map(|(v, _)| v.unwrap_or_else(|| match look.contains(&col) {
                    true => crate::data::NO_CATEGORY.to_string(),
                    false => String::new(),
                }))
                .collect();
            df = match df_json.levels.get(&col) {
                Some(levels) => df.with_levels(col, clean, levels.clone()),
                None => df.with_str(col, clean),
            };
        }

        if let Some(all) = all {
            df = df.with_gaps(crate::data::Gaps { all, missing });
        }
        if dropped > 0 {
            let names: Vec<String> = culprits.iter().map(|c| format!("`{c}`")).collect();
            let cols = match names.as_slice() {
                [one] => one.clone(),
                [init @ .., last] => format!("{} or {last}", init.join(", ")),
                [] => String::new(),
            };
            let them = if names.len() == 1 { cols.clone() } else { "any of them".to_string() };
            // The drop is per table, so it reaches every layer drawn from it: a
            // label column's gaps cost the points beside it their rows too. The
            // message said this was what other plotting tools do, and ggplot2
            // drops per layer, so it now says what happens and how to avoid it.
            remarks.push(format!(
                "gog: dropped {dropped} row{} of `{name}` with a missing value in {cols} — \
                 a row with no value in a column the plot maps cannot be placed, and it is \
                 left out of every layer drawn from `{name}`. To keep those rows in a layer \
                 that does not map {them}, give that layer a table of its own.",
                if dropped == 1 { "" } else { "s" },
            ));
        }
        data.insert(name, df);
    }

    (data, remarks)
}

/// **The columns a request's plots read**, from its `spec` alone, or `None` when the
/// spec does not parse.
///
/// Asked before the tables are encoded (`gog-cli --columns`): at a million rows a
/// binding spent most of a render writing columns the plot never reads, and only
/// the engine can say which those are ([`crate::ir::PlotSpec::columns_read`]), so
/// a binding sends the spec, gets the names back, and writes only those. The
/// names are of every table at once, as [`prune`] keeps them.
pub fn columns(request: &serde_json::Value) -> Option<BTreeSet<String>> {
    let figure = request.get("spec")
        .and_then(|s| serde_json::from_value::<Figure>(s.clone()).ok())?;
    Some(figure.plots().iter().flat_map(|p| p.columns_read()).collect())
}

/// The name of the column a table keeps when the spec names none of its own: all
/// zeros, so the table still has as many rows as it had (a bare `bar * count`
/// counts them) and discloses nothing.
pub const ROW_KEEPER: &str = "gog.rows";

/// **The request cut down to the columns the plot reads**, for a page to carry.
///
/// A plot that needs the engine in the browser (a brush, a cube) carries its
/// request into the page, and a binding used to send every column of every table,
/// so a published page held columns its sentence never mapped, an email address
/// beside the two numbers drawn. This keeps a column only if some plot on the page
/// reads it ([`crate::ir::PlotSpec::columns_read`]), which is asked of the *typed*
/// spec: a first version kept any column whose name appeared anywhere in the spec's
/// JSON, and so kept a column called `title` or `label` because the spec uses those
/// words as keys. The engine decides it, in one place, and the bindings ask
/// (`gog-cli --prune`) rather than each keeping a list that grows every time an atom
/// names a column. A spec that does not parse is returned whole: it cannot draw, and
/// a prune that guessed could make it draw wrong.
///
/// A table none of whose columns is read keeps [`ROW_KEEPER`] instead, so its row
/// count survives. Rows are never dropped: what is mapped is what is published.
pub fn prune(request: &serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    let Some(named) = columns(request) else {
        return request.clone();
    };
    let mut out = request.clone();
    let Some(tables) = out.get_mut("data").and_then(Value::as_object_mut) else {
        return out;
    };
    for table in tables.values_mut() {
        let Some(table) = table.as_object_mut() else { continue };
        let rows = ["floats", "strings"].iter()
            .filter_map(|kind| table.get(*kind).and_then(Value::as_object))
            .flat_map(|cols| cols.values())
            .filter_map(Value::as_array)
            .map(Vec::len)
            .max()
            .unwrap_or(0);
        for kind in ["floats", "strings", "levels", "dates"] {
            if let Some(cols) = table.get_mut(kind).and_then(Value::as_object_mut) {
                cols.retain(|col, _| named.contains(col));
            }
        }
        let kept = ["floats", "strings"].iter()
            .filter_map(|kind| table.get(*kind).and_then(Value::as_object))
            .any(|cols| !cols.is_empty());
        if !kept && rows > 0 {
            let zeros = Value::Array(vec![Value::from(0.0); rows]);
            match table.get_mut("floats").and_then(Value::as_object_mut) {
                Some(floats) => {
                    floats.insert(ROW_KEEPER.to_string(), zeros);
                }
                None => {
                    table.insert("floats".to_string(),
                        serde_json::json!({ ROW_KEEPER: zeros }));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(json: &str) -> RenderRequest {
        serde_json::from_str(json).expect("wire JSON should parse")
    }

    /// **A number is read as the double its text names** (ruled 2026-12-14). Each
    /// binding writes a number as the shortest text for its double, or at 17
    /// digits; serde_json's default reader landed 151 of the 1,020 numbers in
    /// the book's `thermals` one step off, so two values a binding held apart
    /// could arrive as one. These are four of them, in both spellings, read
    /// through the request and through `--prune`'s `Value`.
    #[test]
    fn a_number_is_read_as_the_double_its_text_names() {
        let texts = ["247.00854689646334", "921.0245046817163", "921.02450468171628",
                     "117.01961272403673", "-187.46136642128138"];
        let json = format!(r#"{{
            "spec": {{"data":"t","layers":[{{"mark":"point","encodings":{{
                "x":{{"field":"a"}},"y":{{"field":"a"}}}},"transforms":[]}}]}},
            "data": {{"t": {{"floats": {{"a": [{}]}}}}}}
        }}"#, texts.join(","));
        let (data, _) = decode(req(&json));
        let read = data["t"].float_col("a").expect("a column of numbers");
        let value: serde_json::Value = serde_json::from_str(&format!("[{}]", texts.join(","))).unwrap();
        for (i, text) in texts.iter().enumerate() {
            let named: f64 = text.parse().unwrap();
            assert_eq!(read[i].to_bits(), named.to_bits(), "{text} read as {:?}", read[i]);
            assert_eq!(value[i].as_f64().unwrap().to_bits(), named.to_bits(), "{text}, as a value");
        }
    }

    /// The policy's first half: a gap in a column the plot maps costs that row.
    #[test]
    fn a_missing_value_in_a_mapped_column_drops_its_row_and_says_so() {
        let (data, remarks) = decode(req(r#"{
            "spec": {"data":"t","layers":[{"mark":"point","encodings":{
                "x":{"field":"a"},"y":{"field":"b"}},"transforms":[]}]},
            "data": {"t": {"floats": {"a": [1.0, null, 3.0], "b": [1.0, 2.0, 3.0]}}}
        }"#));
        assert_eq!(data["t"].len(), 2, "the row with the gap is gone");
        assert_eq!(remarks.len(), 1, "and the drop is reported, never silent");
        assert!(remarks[0].contains("dropped 1 row"), "{}", remarks[0]);
        assert!(remarks[0].contains("`a`"), "names the column: {}", remarks[0]);
        assert!(remarks[0].contains("left out of every layer drawn from `t`")
            && !remarks[0].contains("other plotting tools"),
            "says the drop reaches every layer of the table: {}", remarks[0]);
    }

    /// **A region with no value to color it stays on the map** (ruled 2026-12-23), as land
    /// with a "no data" key: its outline places it. Left out, it was a hole that read as
    /// sea. A name follows its region, and is not written where it has nothing to write.
    #[test]
    fn a_region_with_no_value_is_drawn_with_no_data() {
        let land = crate::render::palette::LAND;
        let draw = |v: &str, c: &str, layers: &str| -> (String, Vec<String>) {
            let request = req(&format!(r#"{{
                "spec": {{"data":"t","x":{{"field":"lon"}},"y":{{"field":"lat"}},"coord":{{"map":{{}}}},
                    "layers":[{layers}]}},
                "data": {{"t": {{
                    "floats": {{"lon": [0,5,5,0,0, 5,9,9,5,5], "lat": [0,0,5,5,0, 0,0,5,5,0], "v": {v}}},
                    "strings": {{"g": ["a","a","a","a","a","b","b","b","b","b"], "c": {c}}}}}}}
            }}"#));
            let spec = request.spec.plots()[0].clone();
            let (data, remarks) = decode(request);
            assert!(crate::legality::check(&spec, &data).iter().all(|d| !d.is_fatal()), "{:?}", crate::legality::check(&spec, &data));
            (crate::render::svg::SvgRenderer::default().render(&spec, &data), remarks)
        };
        let zone = |field: &str| format!(r#"{{"mark":"zone","encodings":{{"group":{{"field":"g"}},"color":{{"field":"{field}"}}}},"transforms":[]}}"#);
        let (some, all) = ("[1,1,1,1,1,null,null,null,null,null]", "[1,1,1,1,1,2,2,2,2,2]");
        let (cats, full) = (r#"["p","p","p","p","p",null,null,null,null,null]"#, r#"["p","p","p","p","p","q","q","q","q","q"]"#);
        for (v, c, field) in [(some, full, "v"), (all, cats, "c")] {
            let (svg, remarks) = draw(v, c, &zone(field));
            assert_eq!(svg.matches("fill-rule=\"evenodd\"").count(), 2, "{field}: both regions are drawn");
            assert_eq!(svg.matches(&format!("fill=\"{land}\"")).count(), 2, "{field}: one region and its key");
            assert!(svg.contains(">no data<"), "{field}");
            assert!(remarks.is_empty(), "nothing was dropped: {remarks:?}");
        }
        // With every value there, nothing says "no data"; with none, nothing else is keyed.
        let (svg, _) = draw(all, full, &zone("v"));
        assert!(!svg.contains("no data") && !svg.contains(land));
        let (svg, _) = draw("[null,null,null,null,null,null,null,null,null,null]", full, &zone("v"));
        assert!(svg.contains("no data") && !svg.contains("linearGradient"));

        // A value written on each region leaves the region with none on the map.
        let label = r#"{"mark":"text","encodings":{"group":{"field":"g"},"label":{"field":"v"}},"transforms":[]}"#;
        let (svg, remarks) = draw(some, full, &format!("{},{label}", zone("v")));
        assert_eq!(svg.matches("fill-rule=\"evenodd\"").count(), 2);
        assert!(remarks.is_empty() && !svg.contains("NaN"), "{remarks:?}");
        // A dot has no outline to keep, so its row is left out as before, and says so.
        let dot = r#"{"mark":"point","encodings":{"color":{"field":"v"}},"transforms":[]}"#;
        assert!(draw(some, full, dot).1[0].contains("dropped 5 rows"));
    }

    /// **A table loses the rows its own layers cannot draw** (ruled 2026-12-23). A column
    /// that only another table's layer reads was counted against this one too.
    #[test]
    fn a_row_is_dropped_by_the_layers_that_read_its_table() {
        let (data, remarks) = decode(req(r#"{
            "spec": {"data":"land","x":{"field":"a"},"y":{"field":"b"},"layers":[
                {"mark":"point","encodings":{},"transforms":[]},
                {"mark":"point","data":"towns","encodings":{"color":{"field":"v"}},"transforms":[]}]},
            "data": {"land": {"floats": {"a": [1.0, 2.0], "b": [1.0, 2.0], "v": [null, 2.0]}},
                     "towns": {"floats": {"a": [1.0, 2.0], "b": [1.0, 2.0], "v": [null, 2.0]}}}
        }"#));
        assert_eq!((data["land"].len(), data["towns"].len()), (2, 1));
        assert_eq!(remarks.len(), 1);
    }

    /// **A joined mark breaks where a row was dropped for a missing position**,
    /// rather than joining the rows on either side with a segment nobody measured.
    /// `line`, `area` and `step` break at a missing `y`, and `path` at a missing
    /// `x` or `y`, since it joins the rows in the table's order. A row missing a
    /// color has no series to break and stays dropped, as the message says, so
    /// each series is still one stroke. A complete table draws as it always did.
    #[test]
    fn a_joined_mark_breaks_where_a_missing_value_dropped_a_row() {
        let draw = |mark: &str, a: &str, b: &str, color: Option<&str>| -> String {
            let color_enc = color.map_or(String::new(), |_| r#","color":{"field":"g"}"#.to_string());
            let strings = color.map_or(String::new(), |g| format!(r#","strings":{{"g":{g}}}"#));
            let request = req(&format!(r#"{{
                "spec": {{"data":"t","layers":[{{"mark":"{mark}","encodings":{{
                    "x":{{"field":"a"}},"y":{{"field":"b"}}{color_enc}}},"transforms":[]}}]}},
                "data": {{"t": {{"floats": {{"a": {a}, "b": {b}}}{strings}}}}}
            }}"#));
            let spec = request.spec.plots()[0].clone();
            let (data, _) = decode(request);
            crate::render::svg::SvgRenderer::default().render(&spec, &data)
        };
        let full = "[1.0, 2.0, 3.0, 4.0, 5.0]";
        let gap = "[1.0, 2.0, null, 4.0, 5.0]";
        let count = |svg: &str, tag: &str| svg.matches(tag).count();
        for (mark, tag) in [("line", "<polyline"), ("area", "<polygon"), ("step", "<polyline")] {
            assert_eq!(count(&draw(mark, full, full, None), tag), 1, "{mark}: a complete table is one stroke");
            assert_eq!(count(&draw(mark, full, gap, None), tag), 2, "{mark}: a missing `y` breaks it in two");
        }
        assert_eq!(count(&draw("path", gap, full, None), "<polyline"), 2, "path: a missing `x` breaks the route");
        assert_eq!(count(&draw("path", full, gap, None), "<polyline"), 2, "path: and so does a missing `y`");
        // A row missing its color belongs to no series, so nothing breaks.
        let g = r#"["p", "p", null, "q", "q"]"#;
        assert_eq!(count(&draw("line", "[1.0, 2.0, 3.0, 1.0, 2.0]", full, Some(g)), "<polyline"), 2,
            "two series, each one stroke");
    }

    /// The `>name<` labels of a drawn plot, in the order the SVG writes them.
    fn names(spec: &str, g: &str, v: &str, names: &[&str]) -> (String, Vec<String>) {
        let request = req(&format!(r#"{{"spec": {spec}, "data": {{"t": {{
            "floats": {{"v": {v}, "n": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]}}, "strings": {{"g": {g}}}}}}}}}"#));
        let spec = request.spec.plots()[0].clone();
        let (data, _) = decode(request);
        let svg = crate::render::svg::SvgRenderer::default().render(&spec, &data);
        let mut at: Vec<(usize, String)> = names.iter()
            .flat_map(|n| svg.match_indices(&format!(">{n}</text>")).map(|(i, _)| (i, n.to_string())).collect::<Vec<_>>())
            .collect();
        at.sort();
        (svg, at.into_iter().map(|(_, n)| n).collect())
    }

    /// **A missing value moves no category.** `b`'s first row has no `v`, and the
    /// order was read after that row was dropped, so `b` went behind `c` on the
    /// axis, in the legend, across the glyphs and across the panels.
    #[test]
    fn a_missing_value_moves_no_category() {
        let g = r#"["a", "b", "c", "a", "b", "c"]"#;
        let v = "[3.0, null, 4.0, 2.0, 5.0, 1.0]";
        let on_x = |mark: &str, ts: &str| format!(r#"{{"data":"t","layers":[{{"mark":"{mark}","encodings":{{
            "x":{{"field":"g"}},"y":{{"field":"v"}}}},"transforms":[{ts}]}}]}}"#);
        for (mark, ts) in [("point", ""), ("line", ""), ("step", ""), ("area", ""), ("path", ""),
                           ("bar", r#""mean""#), ("line", r#""mean""#)] {
            assert_eq!(names(&on_x(mark, ts), g, v, &["a", "b", "c"]).1, ["a", "b", "c"], "{mark} {ts}");
        }
        for channel in ["color", "shape"] {
            let spec = format!(r#"{{"data":"t","layers":[{{"mark":"point","encodings":{{
                "x":{{"field":"n"}},"y":{{"field":"v"}},"{channel}":{{"field":"g"}}}},"transforms":[]}}]}}"#);
            assert_eq!(names(&spec, g, v, &["a", "b", "c"]).1, ["a", "b", "c"], "{channel}'s legend");
        }
        let split = r#"{"data":"t","facet":{"col":"g"},"layers":[{"mark":"point","encodings":{
            "x":{"field":"n"},"y":{"field":"v"}},"transforms":[]}]}"#;
        assert_eq!(names(split, g, v, &["a", "b", "c"]).1, ["a", "b", "c"], "the panels");
    }

    /// A category whose every row is missing its measure keeps its slot under a
    /// joined mark, and the stroke stops there: four segments' worth of rows, cut
    /// in two. It stood at the end of the axis, and the stroke crossed its place.
    #[test]
    fn a_category_with_no_measure_breaks_the_stroke_in_its_own_place() {
        let g = r#"["a", "b", "c", "d", "e", "e"]"#;
        let v = "[3.0, 5.0, null, 4.0, 2.0, null]";
        for (mark, tag) in [("line", "<polyline"), ("area", "<polygon"), ("step", "<polyline"), ("path", "<polyline")] {
            let spec = format!(r#"{{"data":"t","layers":[{{"mark":"{mark}","encodings":{{
                "x":{{"field":"g"}},"y":{{"field":"v"}}}},"transforms":[]}}]}}"#);
            let (svg, order) = names(&spec, g, v, &["a", "b", "c", "d", "e"]);
            assert_eq!(order, ["a", "b", "c", "d", "e"], "{mark}");
            assert_eq!(svg.matches(tag).count(), 2, "{mark}: cut in two at `c`:\n{svg}");
        }
        // `order()` ranks it by a column it does have, and leaves it last, whichever
        // way it sorts, under a column it does not.
        let by = |field: &str, desc: bool| names(&format!(r#"{{"data":"t",
            "order":{{"field":"{field}","descending":{desc}}},"layers":[{{"mark":"line","encodings":{{
            "x":{{"field":"g"}},"y":{{"field":"v"}}}},"transforms":[]}}]}}"#), g, v, &["a", "b", "c", "d", "e"]).1;
        assert_eq!(by("n", false), ["a", "b", "c", "d", "e"]);
        assert_eq!(by("n", true), ["e", "d", "c", "b", "a"]);
        assert_eq!(by("v", false), ["e", "a", "d", "b", "c"]);
        assert_eq!(by("v", true), ["b", "d", "a", "e", "c"]);
    }

    /// A `path` breaks at a missing **category** as it does at a missing number. The
    /// row came back with an empty name, which took a slot of its own at the end of
    /// the axis, and the route went out to it and back. An empty name in the table
    /// is a category and keeps its slot.
    #[test]
    fn a_path_breaks_at_a_missing_category_and_gives_it_no_slot() {
        let spec = r#"{"data":"t","layers":[{"mark":"path","encodings":{
            "x":{"field":"g"},"y":{"field":"v"}},"transforms":[]}]}"#;
        let v = "[3.0, 5.0, 4.0, 2.0, 6.0, 1.0]";
        let named = ["a", "b", "", "c", "d", "e"];
        let (svg, order) = names(spec, r#"["a", "b", null, "c", "d", "e"]"#, v, &named);
        assert_eq!(svg.matches("<polyline").count(), 2, "{svg}");
        assert_eq!(order, ["a", "b", "c", "d", "e"], "no slot without a name");
        let (svg, order) = names(spec, r#"["a", "b", "", "c", "d", "e"]"#, v, &named);
        assert_eq!(svg.matches("<polyline").count(), 1, "{svg}");
        assert_eq!(order, named, "an empty name in the table is a category");
    }

    /// The policy's second half, and the reason it is not simply "drop any NA":
    /// a real table carries gaps in columns a given plot never reads, and
    /// shrinking `n` for those would misreport how much data was plotted.
    #[test]
    fn a_missing_value_in_an_unmapped_column_keeps_its_row_and_stays_quiet() {
        let (data, remarks) = decode(req(r#"{
            "spec": {"data":"t","layers":[{"mark":"point","encodings":{
                "x":{"field":"a"},"y":{"field":"b"}},"transforms":[]}]},
            "data": {"t": {"floats": {"a": [1.0,2.0,3.0], "b": [1.0,2.0,3.0], "unread": [1.0,null,3.0]}}}
        }"#));
        assert_eq!(data["t"].len(), 3, "no row is lost for a column nothing reads");
        assert!(remarks.is_empty(), "and nothing is reported: {remarks:?}");
    }

    /// A column whose name is a word the spec uses for something else, a key such
    /// as `title` or `label`, a mark's name, a table's name, is not taken for a
    /// column the plot reads.
    #[test]
    fn prune_reads_the_spec_not_its_words() {
        let request: serde_json::Value = serde_json::from_str(r#"{
            "spec": {"data":"t","title":"white","layers":[{"mark":"point","encodings":{
                "x":{"field":"a"},"label":{"field":"b"}},"transforms":[]}]},
            "data": {"t": {"floats": {"a": [1.0], "x": [2.0]},
                           "strings": {"b": ["p"], "title": ["Dr."], "label": ["HIV+"],
                                       "point": ["q"], "white": ["w"], "t": ["s"]}}}
        }"#).unwrap();
        let out = super::prune(&request);
        let t = &out["data"]["t"];
        assert_eq!(t["floats"].as_object().unwrap().keys().collect::<Vec<_>>(), vec!["a"]);
        assert_eq!(t["strings"].as_object().unwrap().keys().collect::<Vec<_>>(), vec!["b"]);
    }

    /// A page carries the columns its plot names and no others, with each kept
    /// column's declarations, and a table whose columns are all unnamed keeps its
    /// row count in a column of zeros.
    #[test]
    fn columns_reads_the_spec_alone_and_refuses_to_guess() {
        let spec = serde_json::json!({ "spec": serde_json::from_str::<serde_json::Value>(
            r#"{"data":"t","layers":[{"mark":"point","encodings":{
                "x":{"field":"gdp"},"y":{"field":"life"}},"transforms":[]}]}"#
        ).unwrap() });
        let read = columns(&spec).expect("a spec that parses names its columns");
        assert_eq!(read.into_iter().collect::<Vec<_>>(), vec!["gdp".to_string(), "life".to_string()]);
        assert!(columns(&serde_json::json!({ "spec": { "layers": "not a list" } })).is_none());
        assert!(columns(&serde_json::json!({ "data": {} })).is_none());
    }

    #[test]
    fn prune_keeps_the_named_columns_and_the_row_count() {
        let request: serde_json::Value = serde_json::from_str(r#"{
            "spec": {"data":"t","layers":[{"mark":"point","encodings":{
                "x":{"field":"a"},"color":{"field":"k"}},"transforms":[]},
                {"mark":"bar","data":"u","encodings":{},"transforms":["count"]}]},
            "data": {
                "t": {"floats": {"a": [1.0, 2.0], "email_score": [9.0, 8.0]},
                      "strings": {"k": ["p", "q"], "email": ["x@y", "z@w"]},
                      "levels": {"k": ["q", "p"], "email": ["x@y", "z@w"]},
                      "dates": {"when": "day"}},
                "u": {"strings": {"secret": ["s", "t", "u"]}}
            }
        }"#).unwrap();
        let out = super::prune(&request);
        let t = &out["data"]["t"];
        assert_eq!(t["floats"].as_object().unwrap().keys().collect::<Vec<_>>(), vec!["a"]);
        assert_eq!(t["strings"].as_object().unwrap().keys().collect::<Vec<_>>(), vec!["k"]);
        assert_eq!(t["levels"].as_object().unwrap().keys().collect::<Vec<_>>(), vec!["k"]);
        assert!(t["dates"].as_object().unwrap().is_empty());
        let u = &out["data"]["u"];
        assert!(u["strings"].as_object().unwrap().is_empty(), "the unnamed column is gone");
        assert_eq!(u["floats"][super::ROW_KEEPER].as_array().map(Vec::len), Some(3),
            "and the three rows are still counted");
        assert_eq!(out["spec"], request["spec"], "the spec is untouched");
    }

    /// **A nested facet's outer column travels with the page.** `within` is read to
    /// group the panels, and a plot whose `within` column is not in the table is
    /// refused, so a pruned request without it refused the plot the full one drew:
    /// a brushed `facet(country, within = continent)` could not be redrawn on a
    /// page, and a `save_json()` file of one could not be drawn again. The pruned
    /// request now draws the same picture, and a column nothing reads still goes.
    #[test]
    fn prune_keeps_a_nested_facets_outer_column() {
        let request: serde_json::Value = serde_json::from_str(r#"{
            "spec": {"data":"t","facet":{"col":"country","within":"continent"},
                "layers":[{"mark":"point","encodings":{
                "x":{"field":"a"},"y":{"field":"b"}},"transforms":[]}]},
            "data": {"t": {"floats": {"a": [1.0, 2.0, 3.0, 4.0], "b": [4.0, 3.0, 2.0, 1.0]},
                           "strings": {"country": ["Chad", "Chad", "Peru", "Laos"],
                                       "continent": ["Africa", "Africa", "Americas", "Asia"],
                                       "email": ["p@q", "r@s", "t@u", "v@w"]}}}
        }"#).unwrap();
        let out = super::prune(&request);
        let strings = out["data"]["t"]["strings"].as_object().unwrap();
        assert_eq!(strings.keys().collect::<Vec<_>>(), vec!["continent", "country"],
            "the outer column is kept and the unread one dropped");
        let draw = |request: &serde_json::Value| -> Result<String, String> {
            let request: RenderRequest = serde_json::from_value(request.clone()).unwrap();
            let spec = request.spec.clone();
            let (data, _) = super::decode(request);
            crate::plot::render_figure(&spec, &data).map(|d| d.svg)
                .map_err(|ds| ds.iter().map(|d| d.message.clone()).collect::<Vec<_>>().join("\n"))
        };
        let full = draw(&request).expect("the full request draws");
        assert_eq!(draw(&out), Ok(full), "the pruned request draws the same picture");
    }

    /// **A key this engine does not know is refused, and named**, wherever it
    /// sits: on the request, on a table, deep in a plot, or in a cell of an
    /// arrangement. It used to be dropped in silence, so an older engine drew a
    /// newer package's plot without the key. A word it does not know, such as a
    /// mark from a later release, is named the same way. A complete request still
    /// parses, and a request that is not JSON keeps its own error.
    #[test]
    fn a_key_the_engine_does_not_know_is_refused_and_named() {
        let plot = r#"{"data":"t","layers":[{"mark":"point","encodings":{
            "x":{"field":"a"},"y":{"field":"b"}},"transforms":[]}]}"#;
        let table = r#"{"t":{"floats":{"a":[1.0,2.0],"b":[3.0,4.0]}}}"#;
        let refusal = |json: String| -> String {
            let error = serde_json::from_str::<RenderRequest>(&json)
                .err()
                .expect("a request with an unknown key should not parse")
                .to_string();
            unknown_key(&json, &error, CLI_FIX).unwrap_or_else(|| panic!("not named: {error}"))
        };

        let top = refusal(format!(r#"{{"spec":{plot},"data":{table},"later":true}}"#));
        assert!(top.contains("does not know `later`"), "{top}");
        assert!(top.contains(&format!("gog {ENGINE_VERSION}")), "states its version: {top}");
        assert!(top.contains("GOG_CLI_PATH") && top.contains("cargo build --release -p gog-cli"),
            "gives the way to a newer engine: {top}");

        let in_table = refusal(format!(
            r#"{{"spec":{plot},"data":{{"t":{{"floats":{{"a":[1.0]}},"units":{{}}}}}}}}"#));
        assert!(in_table.contains("does not know `units`"), "{in_table}");

        let in_channel = refusal(format!(r#"{{"spec":{},"data":{table}}}"#,
            plot.replace(r#"{"field":"a"}"#, r#"{"field":"a","percentage":true}"#)));
        assert!(in_channel.contains("does not know `percentage`"),
            "a nested key is named, not lost inside the untagged figure: {in_channel}");

        let in_cell = refusal(format!(
            r#"{{"spec":{{"arrange":"beside","cells":[{plot},{}]}},"data":{table}}}"#,
            plot.replace(r#""layers""#, r#""caption_side":"left","layers""#)));
        assert!(in_cell.contains("does not know `caption_side`"), "{in_cell}");

        let word = refusal(format!(r#"{{"spec":{},"data":{table}}}"#,
            plot.replace(r#""point""#, r#""hexagon""#)));
        assert!(word.contains("does not know the word `hexagon`"), "{word}");

        assert!(serde_json::from_str::<RenderRequest>(
            &format!(r#"{{"spec":{plot},"data":{table},"salt":"s","pointer":true}}"#)).is_ok());
        assert!(serde_json::from_str::<RenderRequest>(
            &format!(r#"{{"spec":{{"arrange":"below","cells":[{plot},{plot}]}},"data":{table}}}"#))
            .is_ok(), "an arrangement still parses");
        let broken = serde_json::from_str::<RenderRequest>("{").err().unwrap().to_string();
        assert!(unknown_key("{", &broken, CLI_FIX).is_none(), "{broken}");
    }

    /// **A request still reaches the engine with its repeats and its order.** A
    /// palette that names a level twice is a refusal the engine makes, so both
    /// entries have to arrive. Reading a figure through `serde_json::Value`, as a
    /// first draft of [`unknown_key`]'s work did, merged them and sorted the rest,
    /// and the refusal vanished with only a binding's suite to notice. The figure's
    /// derived reader keeps both; this holds it there.
    #[test]
    fn a_request_keeps_a_repeated_palette_name_and_its_order() {
        let request = req(r#"{
            "spec": {"data":"t","layers":[{"mark":"point","encodings":{
                "x":{"field":"a"},"y":{"field":"a"},"color":{"field":"g"}},"transforms":[]}],
                "palette":{"levels":{"Europe":"steelblue","Asia":"tomato","Asia":"red"}}},
            "data": {"t": {"floats": {"a": [1.0]}, "strings": {"g": ["Asia"]}}}
        }"#);
        let crate::ir::PaletteDef::Levels(levels) = &request.spec.plots()[0].palette else {
            panic!("the palette should be read as levels");
        };
        let names: Vec<&str> = levels.0.iter().map(|(level, _)| level.as_str()).collect();
        assert_eq!(names, ["Europe", "Asia", "Asia"]);
    }
}
