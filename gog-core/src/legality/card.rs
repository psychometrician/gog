//! `card`: the columns the card lists after the ones the sentence binds.

use super::*;

// ---------------------------------------------------------------------------
// Card — columns for the card a pointer shows, and nothing drawn
//
// The card itself is the page's: resting the pointer on a mark shows that row's
// values, and that changes nothing the picture claims (spec §15). What the card
// lists is a different question, and it is the author's: the bound columns by
// default, and `card(country, population)` adds columns the plot does not draw
// (ruled 2026-12-04). The same list reaches the stamp a click leaves and the
// row table of a selection, because all three read one list on the page.
//
// So a still picture never changes, and what is checked here is only whether
// the word can act: each column is in the table the card reads, named once,
// and the plot shows a card or a row table at all. Accepting the word on a plot
// that shows neither would be the silent drop §12 forbids.
// ---------------------------------------------------------------------------

/// Refuse `card` columns the page could never show.
pub(super) fn check_card(out: &mut Vec<Diagnostic>, spec: &PlotSpec, data: &HashMap<String, DataFrame>) {
    if spec.card.is_empty() {
        return;
    }
    let written = spec.card.iter().map(|f| f.as_str()).collect::<Vec<_>>().join(", ");

    // Named twice, across one `card` or two: each column is one line of the
    // card, so the second is a slip rather than a second line.
    let mut seen: Vec<&str> = Vec::new();
    for f in &spec.card {
        if seen.contains(&f.as_str()) {
            out.push(Diagnostic {
                kind: DiagnosticKind::Illegal,
                message: format!(
                    "gog: `card()` names `{f}` twice. The card lists each column once; \
                     drop the second `{f}`."
                ),
            });
            return;
        }
        seen.push(f);
    }

    // The plot's own table is the one the page reads a row from, so a plot whose
    // layers each bring their own table has no card to add to.
    let Some(table) = spec.data.as_deref() else {
        out.push(Diagnostic {
            kind: DiagnosticKind::Illegal,
            message: format!(
                "gog: `card({written})` lists columns of the plot's table, and this plot binds \
                 no table of its own: each layer brings its own. Bind the table once, with \
                 `data()` at the start of the sentence, so the card has one table to read."
            ),
        });
        return;
    };

    if let Some(why) = no_card_reason(spec) {
        out.push(Diagnostic { kind: DiagnosticKind::Illegal, message: format!(
            "gog: `card({written})` adds columns to the card a web page shows when the \
             pointer rests on a mark, and this plot shows no card: {why}"
        ) });
        return;
    }

    // A table that was not sent says nothing about its columns.
    let Some(df) = data.get(table) else { return };
    for f in &spec.card {
        if df.float_col(f).is_some() || df.str_col(f).is_some() {
            continue;
        }
        let literal = f.len() >= 2 && f.starts_with('"') && f.ends_with('"');
        let message = if literal {
            let inner = &f[1..f.len() - 1];
            format!(
                "gog: `card({f})` is quoted, so it names a column called `{inner}`, and there \
                 is no such column. Column names are written bare: `card({inner})`."
            )
        } else if let Some(chain) = written_after_split(spec, data, None, f) {
            format!(
                "gog: `card({f})` names the `{f}` that `{chain}` writes, but the card lists \
                 the table's rows, and `{f}` is written after them, on the rows `{chain}` \
                 makes. Name a column of `{table}`."
            )
        } else {
            format!(
                "gog: `card({f})` names a column that `{table}` does not have. Check the \
                 spelling of `{f}`: the card lists columns of the plot's table."
            )
        };
        out.push(Diagnostic { kind: DiagnosticKind::Illegal, message });
    }
}

/// Why this plot shows neither a card nor a row table, as the end of a sentence
/// with its direction, or `None` when it shows one.
///
/// A brush always gives the page a row table, which lists these columns too, so
/// a brushed plot needs no more. Without one, the card appears only where the
/// renderer writes a pointer frame: a plane ([`space_of`] is flat) whose
/// [`pointer_place`] is a row, or a moved mark whose place it wrote.
pub(super) fn no_card_reason(spec: &PlotSpec) -> Option<String> {
    if !spec.brush.is_empty() || spec.region.is_some() {
        return None;
    }
    // A selection's row table lists these columns on the spaces where a brush is
    // written; those get that way out as well as the plain one.
    let or_brush = "Drop `card()`, or add a `brush` with a bound: the row table of what it \
                    selects lists these columns.";
    let space = match space_of(spec) {
        SpaceKind::Flat => None,
        SpaceKind::Polar => Some(format!(
            "a polar plot bends both axes, so the page cannot work out where a row was \
             drawn. {or_brush}")),
        SpaceKind::Space => Some(format!(
            "in the cube the viewing angle moves every mark, so the page cannot work out \
             where a row was drawn. {or_brush}")),
        SpaceKind::Map => Some("a map projects its two columns before they are drawn. \
                                Drop `card()`.".to_string()),
        SpaceKind::Globe => Some("a globe projects its two columns before they are drawn. \
                                  Drop `card()`.".to_string()),
        SpaceKind::Nest => Some("`nest()` draws each row as an area of the panel, with no \
                                 axis to read a value from. Drop `card()`.".to_string()),
        SpaceKind::Network => Some("a network places its rows by the layout, not by their \
                                    values. Drop `card()`.".to_string()),
    };
    if space.is_some() {
        return space;
    }
    let add_point = "Add a layer that draws each mark at its row's values, such as `point`, \
                     and the card appears on that layer's marks.";
    let first = spec.layers.first()?;
    let m = mark_name(&first.mark);
    let why = match pointer_place(spec)? {
        // The engine writes where it drew each moved mark, and the card appears
        // there (ruled 2026-12-14).
        "moved" => return None,
        "flow" => format!(
            "a flow places its bands by running totals, not by any row's values. {or_brush}"),
        // A moved mark shows a card on a layer that reads the plot's own table
        // and binds both positions; this one does not (ruled 2026-12-14).
        w @ ("jitter" | "repel" | "dodge" | "stack") => format!(
            "`{w}` moves each mark, and the page finds a moved mark only on a layer \
             that reads the plot's own table and binds both `x` and `y`. {add_point}"),
        "bounds" => format!(
            "`bounds` draws each row as a span, not at one point the page can find. \
             {add_point}"),
        "summary" => {
            // A `box` carries its summary as a transform of the same name, so
            // the chain names the mark once: `a box`, never `box * box`.
            let chain = std::iter::once(m)
                .chain(first.transforms.iter().map(transform_name).filter(|t| *t != m))
                .collect::<Vec<_>>().join(" * ");
            let a = if chain == m { "a " } else { "" };
            format!("{a}`{chain}` draws one shape for many rows. {add_point}")
        }
        _ => match first.mark {
            // A plot drawn by rules alone stands at its rows' values on one axis,
            // and the page finds a row by both (ruled 2026-12-08).
            Mark::Rule => format!(
                "a `rule` has one position, and the page needs two to find a row. Add a \
                 layer that has both `x` and `y`, such as `point`, and the card appears on \
                 that layer's marks."),
            Mark::Box => format!("a `box` summarizes many rows in one shape. {add_point}"),
            Mark::Line | Mark::Step | Mark::Path | Mark::Area | Mark::Ribbon => format!(
                "{} `{m}` draws one shape through many rows. {add_point}", article(m)),
            _ => format!("{} `{m}` is not drawn at one row's values. {add_point}", article(m)),
        },
    };
    Some(why)
}
