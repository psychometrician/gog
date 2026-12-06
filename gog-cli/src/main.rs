/// gog-cli — the JSON→SVG bridge
///
/// Reads a `RenderRequest` (spec + column-oriented data) as JSON from stdin,
/// renders with the SVG renderer, and writes the SVG string to stdout. Asked
/// with `--png <path>` or `--gif <path>`, it writes that file instead and
/// prints its path.
///
/// Language bindings (R, Python, Julia) call this binary via a subprocess and
/// capture stdout.  No native FFI is required.
///
/// Wire format:
/// ```json
/// {
///   "spec":  { ...PlotSpec... },
///   "data": {
///     "table_name": {
///       "floats":  { "col": [1.0, 2.0, ...] },
///       "strings": { "col": ["a", "b", ...] },
///       "levels":  { "col": ["Low", "Medium", "High"] },
///       "dates":   { "col": "day" }
///     }
///   }
/// }
/// ```
use gog_core::wire::{self, RenderRequest};
use std::io::Read;

mod gif;
mod png;
mod raster;

// ---------------------------------------------------------------------------
// Arguments
// ---------------------------------------------------------------------------

/// The value after `name`, for the flags that take one (`--gif`, `--png`,
/// `--scale`).
///
/// Deliberately not a parser: this binary has a handful of flags, and a
/// dependency that can describe a hundred is a dependency the engine's users
/// would carry.
fn flag_value(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

// ---------------------------------------------------------------------------
// Main
// ---------------------------------------------------------------------------

fn main() {
    // A panic is a bug in the engine, never in the sentence. Every binding hands
    // the engine's stderr to the user as the error, so Rust's own report
    // ("thread 'main' panicked at …") arrived as gog's answer, naming a source
    // file the user has never seen. Say what happened and what to send, and keep
    // Rust's line under it for whoever reads the report.
    std::panic::set_hook(Box::new(|info| {
        eprintln!(
            "gog: the engine stopped on an internal error. This is a bug in gog, not in \
             the sentence. Please report it at https://github.com/psychometrician/gog/issues \
             and attach the file `save_json()` writes for this plot.\n  {info}"
        );
    }));

    // `gog-cli --version` prints the version this binary was built from, and
    // exists so a package can be asked whether the engine beside it is its own.
    //
    // Nothing else can answer that. A binary's bytes do not identify it: a
    // correct engine built freshly by `configure` inside an installed package
    // hashes differently from the same sources built in a checkout, because the
    // build path travels in the file. So a hash cannot tell a fresh build from
    // a wrong one, and comparing drawn output cannot either — two engines a
    // release apart agree on every sentence that did not change between them,
    // which is nearly all of them. A source tarball once shipped an engine a
    // whole version behind its own manifest and every check in this repository
    // stayed green, including the harness that draws all 740 sentences in the
    // manual through both.
    //
    // Read no stdin and exit 0, like `--rules` above it.
    if std::env::args().skip(1).any(|a| a == "--version") {
        println!("{}", env!("CARGO_PKG_VERSION"));
        std::process::exit(0);
    }

    // `gog-cli --rules` dumps the Mark × Channel legality matrix as JSON and
    // exits, reading no stdin. The book's Combinations appendix shells out to
    // this and renders the grid live, so the grid is generated from `rule_for`
    // — the one source of truth — and can never drift from what the engine
    // enforces. Checked first, before the blocking stdin read below.
    if std::env::args().skip(1).any(|a| a == "--rules") {
        match serde_json::to_string_pretty(&gog_core::legality::rules_matrix()) {
            Ok(json) => {
                println!("{json}");
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("gog-cli: failed to serialize rules matrix: {e}");
                std::process::exit(1);
            }
        }
    }

    let mut input = String::new();
    if let Err(e) = std::io::stdin().read_to_string(&mut input) {
        eprintln!("gog-cli: failed to read stdin: {e}");
        std::process::exit(1);
    }

    // `gog-cli --prune` reads a request and writes it back holding only the columns
    // its spec names (`wire::prune`), for a binding about to put the request into a
    // page: a plot that needs the engine in the browser carries its tables there,
    // and a column the sentence never mapped has no business being published. The
    // binding asks rather than deciding, so the list lives in one place.
    if std::env::args().skip(1).any(|a| a == "--prune") {
        match serde_json::from_str::<serde_json::Value>(&input) {
            Ok(request) => {
                println!("{}", wire::prune(&request));
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("gog-cli: JSON parse error: {e}");
                std::process::exit(1);
            }
        }
    }

    // `gog-cli --columns` reads a request, of which only the spec is needed, and
    // writes the names of the columns its plots read as a JSON array
    // (`wire::columns`). A binding asks before it encodes its tables, and writes
    // only those columns: at a million rows, most of a render was spent writing
    // columns the plot never reads. A spec that does not parse gets no answer and
    // exit 1, and the binding then sends every column, as the render that follows
    // will refuse the spec with its own message.
    if std::env::args().skip(1).any(|a| a == "--columns") {
        let read = serde_json::from_str::<serde_json::Value>(&input).ok()
            .and_then(|request| wire::columns(&request));
        match read {
            Some(names) => {
                println!("{}", serde_json::Value::from(names.into_iter().collect::<Vec<_>>()));
                std::process::exit(0);
            }
            None => {
                eprintln!("gog-cli: the spec does not parse, so its columns cannot be named");
                std::process::exit(1);
            }
        }
    }

    // A key or a word this engine does not know is refused with the engine's
    // version and the way to a newer one (`wire::unknown_key`), and exits 2 as
    // any refusal does. Any other parse error is a malformed request.
    let request: RenderRequest = match serde_json::from_str(&input) {
        Ok(r) => r,
        Err(e) => {
            if let Some(message) = wire::unknown_key(&input, &e.to_string(), wire::CLI_FIX) {
                eprintln!("{message}");
                std::process::exit(2);
            }
            eprintln!("gog-cli: JSON parse error: {e}");
            std::process::exit(1);
        }
    };

    // `decode` consumes the tables, so the spec is taken first; it is needed
    // after, to render. The salt likewise, for the drawing it goes into.
    let spec = request.spec.clone();
    let salt = request.salt.clone();
    let output = gog_core::plot::Output { pointer: request.pointer };

    // Decoding — including which rows a missing value costs — is `gog_core::wire`'s,
    // not this bridge's. It moved down when a second caller appeared: the
    // WebAssembly build speaks the same format over a pointer instead of stdin,
    // and two decoders would be two chances to disagree about which rows get
    // dropped. All this binary decides is where the words go.
    let (data, remarks) = wire::decode(request);
    for r in &remarks {
        eprintln!("{r}");
    }

    // Check-then-render, and the `GOG_STRICT` policy with it, are `gog_core`'s —
    // not the bridge's. They used to live here, which meant every other caller of
    // the engine (the examples, any future Rust/WASM/FFI binding) reached the
    // renderer without passing the gate and drew illegal plots in silence. All
    // this binary decides now is where the words go: diagnostics to stderr, SVG
    // to stdout, 2 on a refusal.
    // `--gif <path>` writes a file that moves where SVG animation is not read: a
    // message, a slide, a post. The frames come out of the one renderer and are
    // only converted here, so what moves is the plot rather than a second
    // drawing of it. Everything else about this branch is the SVG path's:
    // diagnostics to stderr, 2 on a refusal.
    if let Some(path) = flag_value("--gif") {
        let scale = flag_value("--scale")
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|s| s.is_finite() && *s > 0.0)
            .unwrap_or(1.0);
        match gog_core::plot::render_frames(&spec, &data) {
            Ok(drawn) => {
                // The diagnostics go to stderr exactly as on the SVG path: an
                // Assumption made while drawing a GIF is still an Assumption,
                // and this branch used to write the file and say nothing.
                for d in &drawn.diagnostics {
                    eprintln!("{}", d.message);
                }
                // Hundredths of a second is the resolution GIF has, and a moment
                // that rounds to nothing would run the sequence as fast as the
                // reader's browser felt like. One hundredth is the floor. The
                // holds are the engine's, one per moment, so the file keeps the
                // SVG's pace frame by frame, uneven gaps included.
                let delays: Vec<u16> = drawn
                    .holds
                    .iter()
                    .map(|s| ((s * 100.0).round() as u16).max(1))
                    .collect();
                match gif::write(&drawn.frames, &path, scale, &delays) {
                    Ok((w, h)) => {
                        eprintln!(
                            "gog: wrote {} frames at {w}x{h} to {path}",
                            drawn.frames.len()
                        );
                        println!("{path}");
                    }
                    Err(e) => {
                        eprintln!("gog: {e}");
                        std::process::exit(1);
                    }
                }
            }
            Err(diagnostics) => {
                for d in &diagnostics {
                    eprintln!("{}", d.message);
                }
                eprintln!("{}", gog_core::plot::REFUSED);
                std::process::exit(2);
            }
        }
        return;
    }

    // `--png <path>` writes one picture for a document, a slide or a message. It
    // is the SVG path's drawing, converted: `render_still` is `render_figure`
    // with the one refusal a still file adds, a plot that plays several frames.
    // Written only once encoded, so a refusal leaves an existing file as it was.
    // A scale left unsaid is 2, the default `save_png()` passes.
    if let Some(path) = flag_value("--png") {
        let scale = flag_value("--scale")
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|s| s.is_finite() && *s > 0.0)
            .unwrap_or(2.0);
        match gog_core::plot::render_still(&spec, &data) {
            Ok(drawing) => {
                for d in &drawing.diagnostics {
                    eprintln!("{}", d.message);
                }
                match png::write(&drawing.svg, &path, scale) {
                    Ok((w, h)) => {
                        eprintln!("gog: wrote {w}x{h} to {path}");
                        println!("{path}");
                    }
                    Err(e) => {
                        eprintln!("gog: {e}");
                        std::process::exit(1);
                    }
                }
            }
            Err(diagnostics) => {
                for d in &diagnostics {
                    eprintln!("{}", d.message);
                }
                eprintln!("{}", gog_core::plot::REFUSED);
                std::process::exit(2);
            }
        }
        return;
    }

    match gog_core::plot::render_figure_for(&spec, &data, output) {
        Ok(drawing) => {
            for d in &drawing.diagnostics {
                eprintln!("{}", d.message);
            }
            match &salt {
                Some(salt) => print!("{}", gog_core::plot::salted(&drawing.svg, salt)),
                None => print!("{}", drawing.svg),
            }
        }
        Err(diagnostics) => {
            for d in &diagnostics {
                eprintln!("{}", d.message);
            }
            eprintln!("{}", gog_core::plot::REFUSED);
            std::process::exit(2);
        }
    }
}
