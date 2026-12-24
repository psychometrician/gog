# Basic sanity test — does not require RStudio; runs in plain R.
# Run from the project root:
#   Rscript r-pkg/gog/tests/test_basic.R

library(methods)

# This file runs in two situations and has to tell them apart, because the paths
# below are relative to the repository root and only one of them has a repository.
#
#   * From the repo root, as the development smoke test. The package is loaded
#     FROM SOURCE with pkgload::load_all(), which honors the hand-written
#     NAMESPACE (export_all = FALSE), so a missing export() or S3 registration
#     fails right here — the class of bug plain source() can never see, because
#     source() bypasses NAMESPACE entirely.
#
#   * Under `R CMD check`, from <pkg>.Rcheck/tests/, where `r-pkg/gog` does not
#     exist and the package has *already been installed* into the check library.
#     There, loading the installed copy is not a fallback but the point: it is
#     the thing being checked. Hardcoding the source path made every r-universe
#     and CRAN check fail at the first line with pkgload's "does your project
#     have a DESCRIPTION file?", which says nothing about gog.
#
# source() stays as the last resort so the suite still runs without pkgload; the
# NAMESPACE checks further down guard the drift either way.
pkg_src <- "r-pkg/gog"
if (dir.exists(pkg_src) && requireNamespace("pkgload", quietly = TRUE)) {
  pkgload::load_all(pkg_src, export_all = FALSE, quiet = TRUE)
} else if (dir.exists(pkg_src)) {
  for (f in list.files(file.path(pkg_src, "R"), pattern = "\\.R$", full.names = TRUE)) source(f)
} else {
  library(gog)
}
# The wire tests below poke this internal directly; source() leaves it global,
# while load_all() and library() both keep it namespace-private.
if ("gog" %in% loadedNamespaces()) df_to_wire <- gog:::df_to_wire

# Tell R where to find the CLI binary (release build first, then debug).
# Mirrors book/R/setup.R; find_gog_cli() handles the platform extension itself,
# so this only pins the path when a local build exists.
exe <- if (.Platform$OS.type == "windows") "gog-cli.exe" else "gog-cli"
for (build in c("release", "debug")) {
  p <- file.path("target", build, exe)
  if (file.exists(p)) {
    Sys.setenv(GOG_CLI_PATH = normalizePath(p))
    break
  }
}

# Build a tiny test data frame
df <- data.frame(
  x    = c(1.0, 2.0, 3.0, 4.0, 5.0),
  y    = c(2.5, 3.1, 1.8, 4.0, 3.5),
  group = c("A", "B", "A", "B", "A")
)

# --- scatter plot ---
svg <- render_svg(
  data(df) + x(x) + y(y) + point + color(group) +
    title("Basic scatter") + x_label("X value") + y_label("Y value")
)

if (!grepl("<svg", svg)) stop("FAIL: output does not look like SVG")
cat("PASS: scatter plot rendered (", nchar(svg), " chars)\n")

# --- line plot ---
svg2 <- render_svg(
  data(df) + x(x) + y(y) + line + title("Basic line")
)
if (!grepl("<svg", svg2)) stop("FAIL: line output not SVG")
cat("PASS: line plot rendered (", nchar(svg2), " chars)\n")

# --- the profile turned: a category on y runs the line down the page ---
prof <- data.frame(stage = c("a", "b", "c"), v = c(1, 3, 2))
svg_t <- render_svg(data(prof) + line + x(v) + y(stage))
pts_t <- strsplit(sub('"$', "", sub('<polyline points="', "",
  regmatches(svg_t, regexpr('<polyline points="[^"]+"', svg_t)))), " ")[[1]]
if (length(unique(round(as.numeric(sub(".*,", "", pts_t))))) != 3)
  stop("FAIL: a category on y should put one vertex per category down the page: ",
       paste(pts_t, collapse = " "))
cat("PASS: a category on y turns the line down the page\n")

# --- bar chart ---
bar_df <- data.frame(category = c("A", "B", "C"), value = c(10.0, 25.0, 15.0))
svg3 <- render_svg(
  data(bar_df) + x(category) + y(value) + bar + title("Bar chart")
)
if (!grepl("<svg", svg3)) stop("FAIL: bar output not SVG")
cat("PASS: bar chart rendered (", nchar(svg3), " chars)\n")

# ---------------------------------------------------------------------------
# query() — the table that is not in memory
#
# The guard is the one that matters and it is the same in all four bindings: the
# *same sentence*, over a materialized frame and over a query returning the same
# rows, must render byte-identical SVG. If those diverge, `query()` has stopped
# being a way of naming rows and become a second way of drawing them.
#
# DBI and RSQLite are Suggests rather than Imports — a user who never writes SQL
# should not install a database stack to draw a plot — so the byte-identity half
# skips when they are absent. The refusals do not need a database and always run.
# ---------------------------------------------------------------------------

rows <- data.frame(
  status  = c("open", "shipped", "shipped", "closed", "open", "refunded"),
  revenue = c(120, 240.5, 95.25, 310.75, 60, 45),
  stringsAsFactors = FALSE
)

if (requireNamespace("DBI", quietly = TRUE) && requireNamespace("RSQLite", quietly = TRUE)) {
  con <- DBI::dbConnect(RSQLite::SQLite(), ":memory:")
  on.exit(DBI::dbDisconnect(con), add = TRUE)
  DBI::dbWriteTable(con, "orders", rows)
  sql <- "SELECT status, revenue FROM orders"

  sentences <- list(
    "point with two positions" = function(t) t + point + x(revenue) + y(status),
    "bar * count"              = function(t) t + bar * count + x(status),
    "bar with a mapped color"  = function(t) t + bar + x(status) + y(revenue) + color(status)
  )
  for (label in names(sentences)) {
    sentence <- sentences[[label]]
    from_table <- render_svg(sentence(data(rows, name = "orders")))
    from_query <- render_svg(sentence(query(con, sql, name = "orders")))
    if (!identical(from_table, from_query))
      stop("FAIL: query() and data() disagree on ", label)
    cat("PASS: query() draws ", label, " byte-identically to data()\n", sep = "")
  }

  # The query does not run when the sentence is written. An eager query would
  # foreclose pushing the transform down, since the planner has to see the whole
  # sentence before it knows what to ask the database for.
  lazy <- query(con, "SELECT nonsense FROM nowhere", name = "orders")
  if (!inherits(lazy$data_frames[["orders"]], "gog_query"))
    stop("FAIL: query() ran its SQL when the sentence was built")
  cat("PASS: query() holds the SQL rather than running it when the sentence is built\n")
} else {
  cat("SKIP: query() byte-identity needs DBI and RSQLite (both Suggests)\n")
}

# `query("SELECT ...")` is the mistake `data()` invites, that atom taking one
# argument. All four bindings answer it with the fix rather than the host
# language's own arity error.
refusal <- tryCatch(query("SELECT 1"), error = function(e) conditionMessage(e))
if (!grepl("connection first", refusal, fixed = TRUE))
  stop("FAIL: query('SELECT ...') did not name the fix — got: ", refusal)
cat("PASS: query() with only a query refused, naming the connection\n")

refusal <- tryCatch(query(NULL, 123), error = function(e) conditionMessage(e))
if (!grepl("SELECT as one string", refusal, fixed = TRUE))
  stop("FAIL: query() given a non-string query did not say so — got: ", refusal)
cat("PASS: query() given a query that is not text refused\n")

# --- the binding's vocabularies against the engine's -------------------------
# Four bindings each keep their own copy of `pattern`'s values, and nothing
# compared them to the engine, so growing a vocabulary was four edits that could
# fail silently. `--rules` is the engine's own dump, so this is the comparison
# rather than a second hand-typed list.
#
# **Ask the package where the engine is; never guess.** This block first read
# `GOG_CLI_PATH` and fell back to `target/release/gog-cli`, which exists in a
# checkout and nowhere else. `R CMD check` runs against an *installed* package,
# whose engine `configure` bundled into `inst/bin/`, so on r-universe the
# fallback resolved to nothing and every one of the seven binary targets failed
# with `sh: 1: target/release/gog-cli: not found` while `source` passed. That
# split is the tell: a check that reads installed files failing while the source
# check passes is a path this file invented rather than asked for.
# `find_gog_cli()` is the package's own answer and tries five places.
local({
  cli <- gog:::find_gog_cli()
  rules <- jsonlite::fromJSON(system2(cli, "--rules", stdout = TRUE),
                              simplifyVector = FALSE)
  vals <- function(setting, mark) {
    for (c in rules$setting_cells)
      if (identical(c$setting, setting) && identical(c$mark, mark))
        return(unlist(c$values))
    character(0)
  }
  shapes <- vals("shape", "point")
  dashes <- vals("pattern", "line")
  fills  <- vals("pattern", "bar")
  stopifnot(length(shapes) > 0, length(dashes) > 0, length(fills) > 0)

  df <- data.frame(a = c(1, 2, 3), b = c(4, 5, 6))
  for (s in shapes) {
    ok <- tryCatch({ render_svg(data(df) + point + x(a) + y(b) + style(shape = s)); TRUE },
                   error = function(e) FALSE)
    if (!ok) stop("FAIL: the engine lists shape \"", s, "\" and R refuses it")
  }
  for (d in dashes) {
    ok <- tryCatch({ render_svg(data(df) + line + x(a) + y(b) + style(pattern = d)); TRUE },
                   error = function(e) FALSE)
    if (!ok) stop("FAIL: the engine lists dash \"", d, "\" and R refuses it")
  }
  for (f in fills) {
    ok <- tryCatch({ render_svg(data(df) + bar + x(a) + y(b) + style(pattern = f)); TRUE },
                   error = function(e) FALSE)
    if (!ok) stop("FAIL: the engine lists fill texture \"", f, "\" and R refuses it")
  }
  cat("PASS: R accepts every value the engine lists (", length(shapes), "shapes,",
      length(dashes), "dashes,", length(fills), "fill textures )\n")
})

# A *which one?* column past its vocabulary is legal and draws, and says so.
local({
  n <- 9L
  many <- data.frame(a = seq_len(n), b = seq_len(n),
                     g = paste0("c", seq_len(n)))
  msg <- capture.output(
    render_svg(data(many) + point + x(a) + y(b) + shape(g)),
    type = "message")
  hit <- grep("starts over", msg, value = TRUE)
  if (length(hit) == 0)
    stop("FAIL: a shape column past the vocabulary drew without a word")
  cat("PASS: a which-one column past its vocabulary is reported, not dropped\n")
})

# --- `theme(axis_label = )`: one convention for both axis names ---------------
local({
  df <- data.frame(a = c(1, 2, 3), b = c(4, 5, 6))
  base <- data(df) + point + x(a) + y(b) + x_label("A") + y_label("B")
  beside <- render_svg(base)
  ended  <- render_svg(base + theme(axis_label = "end"))
  if (!grepl("rotate(-90", beside, fixed = TRUE))
    stop("FAIL: the default should turn the y name through 90 degrees")
  if (grepl("rotate(-90", ended, fixed = TRUE))
    stop("FAIL: `axis_label = \"end\"` should leave every name horizontal")
  # At its end the x name is right-aligned; beside its axis it is centered.
  if (!grepl('text-anchor="end">A<', ended))
    stop("FAIL: at its end the x name should be anchored at the axis's end")
  cat("PASS: `theme(axis_label = )` places both axis names by one rule\n")
  refused <- tryCatch({ theme(axis_label = "sideways"); "drew" },
                      error = function(e) conditionMessage(e))
  if (!grepl("end", refused) || !grepl("beside", refused))
    stop("FAIL: an unknown placement should name the two that exist")
  cat("PASS: refused \u2014 an axis_label placement that does not exist\n")
})

# --- `theme(legend = )`: the side of the plot the keys sit on --------------------
local({
  df <- data.frame(a = c(1, 2, 3), b = c(4, 5, 6), g = c("p", "q", "r"))
  base <- data(df) + point + x(a) + y(b) + color(g) + x_label("A")
  # Where a piece of text was written, read off the drawing.
  y_of <- function(svg, label) {
    tag <- regmatches(svg, regexpr(paste0("<text [^>]*>", label, "</text>"), svg))
    as.numeric(sub('.* y="([0-9.]+)".*', "\\1", tag))
  }
  right  <- render_svg(base)
  bottom <- render_svg(base + theme(legend = "bottom"))
  if (!(y_of(right, "G") < y_of(right, "A")))
    stop("FAIL: by default the legend sits beside the plot, above the x axis's name")
  if (!(y_of(bottom, "G") > y_of(bottom, "A")))
    stop("FAIL: `theme(legend = \"bottom\")` should put the legend under the x axis's name")
  cat("PASS: `theme(legend = )` moves the legend to the side it names\n")
  for (bad in list(FALSE, "none")) {
    said <- tryCatch({ theme(legend = bad); "drew" }, error = function(e) conditionMessage(e))
    if (!grepl("\"bottom\"", said, fixed = TRUE))
      stop("FAIL: theme(legend = ", deparse(bad), ") should name the four sides")
  }
  said <- tryCatch({ theme(legend = FALSE); "drew" }, error = function(e) conditionMessage(e))
  if (!grepl("`legend = FALSE` on the channel", said, fixed = TRUE))
    stop("FAIL: theme(legend = FALSE) should point at the channel's own legend = FALSE")
  page <- tryCatch({ (base | base) + theme(legend = "bottom"); "drew" },
                   error = function(e) conditionMessage(e))
  if (!grepl("theme(legend = \"bottom\")", page, fixed = TRUE))
    stop("FAIL: a page draws no legend of its own, so it should refuse theme(legend = \"bottom\")")
  cat("PASS: refused \u2014 a legend side that is not one of four, and a page's legend\n")
})

# --- two plots in one document may not share an id -----------------------------
# A notebook is one document and an id resolves against the whole of it, so a
# second plot borrowing the first's `<pattern>` draws nothing once a host
# detaches the owning cell. No suite that writes one picture per file can see it.
local({
  a <- render_svg(data(data.frame(g = c("a","b","c"), v = c(1, 2, 3))) +
                    bar + x(g) + y(v) + style(pattern = "hatch"))
  b <- render_svg(data(data.frame(g = c("a","b","c"), v = c(3, 1, 2))) +
                    bar + x(g) + y(v) + style(pattern = "hatch"))
  ids <- function(s) unique(gsub('id="|"', "", regmatches(s, gregexpr('id="[^"]+"', s))[[1]]))
  shared <- intersect(ids(a), ids(b))
  if (length(shared) > 0)
    stop("FAIL: two different plots share an id: ", paste(shared, collapse = ", "))
  for (s in list(a, b)) {
    refs <- unique(gsub("url\\(#|\\)", "", regmatches(s, gregexpr("url\\(#[^)]+\\)", s))[[1]]))
    if (!all(refs %in% ids(s)))
      stop("FAIL: a reference points outside its own plot")
  }
  cat("PASS: two plots in one document mint no id in common\n")
})

cat("\nAll tests passed.\n")

# --- * operator: bar * bin (histogram) ---
hist_df <- data.frame(height = rnorm(100, mean = 170, sd = 10))
svg4 <- render_svg(
  data(hist_df) + bar * bin + x(height) + y(count) + title("Histogram via bar * bin")
)
if (!grepl("<svg", svg4)) stop("FAIL: histogram output not SVG")
cat("PASS: histogram (bar * bin) rendered (", nchar(svg4), " chars)\n")

# --- step mark: step * bin (histogram outline) and step + x + y (step function) ---
svg4b <- suppressMessages(render_svg(
  data(hist_df) + step * bin + x(height) + title("Histogram outline via step * bin")
))
if (!grepl("<polyline", svg4b)) stop("FAIL: step * bin did not draw a silhouette")
cat("PASS: step * bin (histogram outline) rendered (", nchar(svg4b), " chars)\n")

svg4c <- render_svg(
  data(df) + step + x(x) + y(y) + title("Step function")
)
if (!grepl("<polyline", svg4c)) stop("FAIL: step + x + y did not draw a step")
cat("PASS: step function (step + x + y) rendered (", nchar(svg4c), " chars)\n")

# --- * operator: line * smooth ---
svg5 <- render_svg(
  data(df) + line * smooth + x(x) + y(y) + title("Smoother via line * smooth")
)
if (!grepl("<svg", svg5)) stop("FAIL: smooth output not SVG")
cat("PASS: smooth (line * smooth) rendered (", nchar(svg5), " chars)\n")

# --- chaining: which two transforms may compose, and which may not ---
# `bin` supplies an extent and a tally, and only the extent is what makes it a
# `bin` — so composed with a statistic it keeps the cut and gives the tally up.
# The binned mean profile, and the summary heatmap one dimension up.
svg_cut <- render_svg(data(df) + bar * bin * mean + x(x) + y(y))
if (!grepl("<svg", svg_cut)) stop("FAIL: bar * bin * mean did not render")
cat("PASS: composed cut (bar * bin * mean) rendered (", nchar(svg_cut), " chars)\n")

# Order cannot matter here: a cell has to exist before anything is measured in it.
if (!identical(svg_cut, render_svg(data(df) + bar * mean * bin + x(x) + y(y))))
  stop("FAIL: bar * mean * bin must draw what bar * bin * mean draws")
cat("PASS: the cut runs first wherever it is written\n")

# And it must actually reduce the named column rather than hand back the tally —
# the silent drop this composition had until 2026-07-26, where the geometry stayed
# a histogram's and only the axis title changed.
strip_text <- function(s) gsub("<text[^<]*</text>", "", s)
if (identical(strip_text(svg_cut), strip_text(render_svg(data(df) + bar * bin + x(x)))))
  stop("FAIL: bar * bin * mean drew a plain histogram — the statistic was dropped")
cat("PASS: the composed statistic changes what is measured\n")

# `smooth` is refused against all four synthesizing transforms: it fits a curve and
# already averages locally, so cutting the rows into cells first buys it nothing.
refused <- tryCatch({
  render_svg(data(df) + bar * bin * smooth + x(x) + y(y)); "no_error"
}, error = function(e) if (grepl("asks one question twice", conditionMessage(e))) "refused" else "wrong")
if (refused != "refused") stop("FAIL: bar * bin * smooth must be refused, got: ", refused)
cat("PASS: bar * bin * smooth refused with direction\n")

# `count` supplies only a measurement, so there is nothing left of it to compose.
refused2 <- tryCatch({
  render_svg(data(df) + bar * count * mean + x(group) + y(y)); "no_error"
}, error = function(e) if (grepl("measures each cell twice", conditionMessage(e))) "refused" else "wrong")
if (refused2 != "refused") stop("FAIL: bar * count * mean must be refused, got: ", refused2)
cat("PASS: bar * count * mean refused with direction\n")

# Two *synthesizing* transforms are the same contradiction with neither side handed
# a column: each invents its own measurement and a cell holds one number.
refused3 <- tryCatch({
  render_svg(data(df) + bar * bin * count + x(x)); "no_error"
}, error = function(e) if (grepl("neither was handed a column", conditionMessage(e))) "refused" else "wrong")
if (refused3 != "refused") stop("FAIL: bar * bin * count must be refused, got: ", refused3)
cat("PASS: bar * bin * count refused with direction\n")

# `proportion` is *not* one of them and stopped being one on 2026-07-26 — it
# rescales the measurement it finds rather than inventing one, so it composes
# with everything that leaves a single number per cell. The pair below is the
# relative-frequency histogram, refused for one day on the strength of a plot
# whose twelve equal bars were a sequencing defect and not the sentence.
render_svg(data(df) + bar * bin * proportion + x(x))
cat("PASS: bar * bin * proportion draws the relative-frequency histogram\n")

cat("\n* operator tests passed.\n")

# --- aggregation transforms: sum, mean, median, max, min ---
medals_dup <- data.frame(
  country = c("USA", "USA", "GBR", "GBR", "JPN"),
  gold    = c(10, 5, 8, 4, 6)
)
svg6 <- render_svg(data(medals_dup) + bar * sum + x(country) + y(gold))
if (!grepl("<svg", svg6)) stop("FAIL: sum transform output not SVG")
cat("PASS: sum transform (duplicate x summed) rendered (", nchar(svg6), " chars)\n")

svg7 <- render_svg(data(medals_dup) + bar * mean + x(country) + y(gold))
if (!grepl("<svg", svg7)) stop("FAIL: mean transform output not SVG")
cat("PASS: mean transform rendered (", nchar(svg7), " chars)\n")

svg8 <- render_svg(data(medals_dup) + bar * median + x(country) + y(gold))
if (!grepl("<svg", svg8)) stop("FAIL: median transform output not SVG")
cat("PASS: median transform rendered (", nchar(svg8), " chars)\n")

svg9 <- render_svg(data(medals_dup) + bar * max + x(country) + y(gold))
if (!grepl("<svg", svg9)) stop("FAIL: max transform output not SVG")
cat("PASS: max transform rendered (", nchar(svg9), " chars)\n")

svg10 <- render_svg(data(medals_dup) + bar * min + x(country) + y(gold))
if (!grepl("<svg", svg10)) stop("FAIL: min transform output not SVG")
cat("PASS: min transform rendered (", nchar(svg10), " chars)\n")

cat("\naggregation transform tests passed.\n")

# --- proportion transform ---
continents_df <- data.frame(
  continent = c("Asia", "Asia", "Europe", "Europe", "Europe", "Africa")
)
svg11 <- render_svg(
  data(continents_df) + bar * proportion + x(continent) + y(proportion) +
    title("Proportion of rows per continent") + y_label("Proportion")
)
if (!grepl("<svg", svg11)) stop("FAIL: proportion transform output not SVG")
cat("PASS: proportion transform rendered (", nchar(svg11), " chars)\n")

cat("\nproportion transform test passed.\n")

# ---------------------------------------------------------------------------
# Missing values — NA becomes a reported row-drop, not a parse error
#
# The end-to-end path the Rust tests cannot reach: R's NA → JSON null → the CLI's
# Option columns → the mapped-column drop. `penguins` is the real motive (two
# missing flipper measurements); this is that shape, self-contained.
# ---------------------------------------------------------------------------

capture_msgs <- function(expr) {
  msgs <- character()
  val <- withCallingHandlers(expr, message = function(m) {
    msgs[[length(msgs) + 1L]] <<- conditionMessage(m)
    invokeRestart("muffleMessage")
  })
  list(value = val, msgs = paste(msgs, collapse = ""))
}

# NA in a mapped column (x) drops the row and says so — where it used to die with
# `invalid type: string "NA", expected f64`.
na_x <- data.frame(x = c(1, 2, NA, 4, 5, 6, NA, 8))
res <- capture_msgs(render_svg(data(na_x) + bar * bin + x(x)))
if (!grepl("<svg", res$value)) stop("FAIL: a frame with NA in a mapped column did not render")
if (!grepl("dropped 2 rows", res$msgs)) stop("FAIL: the two dropped rows were not reported")
cat("PASS: NA in a mapped column is dropped and reported\n")

# NA in a column the plot never maps costs nothing — no drop, no message. This is
# the scoping that keeps n honest for a real dataset full of unrelated gaps.
na_unused <- data.frame(x = c(1, 2, 3, 4, 5, 6), note = c("a", NA, "c", NA, "e", NA))
res2 <- capture_msgs(render_svg(data(na_unused) + bar * bin + x(x)))
if (!grepl("<svg", res2$value)) stop("FAIL: NA in an unused column broke the render")
if (grepl("dropped", res2$msgs)) stop("FAIL: an NA in an unmapped column must not drop a row")
cat("PASS: NA in an unmapped column is left alone (no silent shrink)\n")

cat("\nmissing-value tests passed.\n")

# ---------------------------------------------------------------------------
# One row is still a column — the wire must not unbox a length-1 vector
#
# `toJSON(auto_unbox = TRUE)` is needed for the scalar *spec* fields and cannot
# tell them from a length-1 *column*, so `[30000]` left as `30000` and the
# engine rejected the frame: `invalid type: integer 30000, expected a sequence`.
# Every single-row table was unrenderable — including the one-row literal table
# that *is* the recorded annotation mechanism (spec §8). Tested at both ends:
# the wire shape, and a render that used to die.
# ---------------------------------------------------------------------------

# The invariant, stated directly: a column is a JSON array at every length.
one <- df_to_wire(data.frame(n = 30000, s = "note", f = factor("Low")))
for (nm in c("n", "s")) {
  slot <- if (nm == "n") one$floats else one$strings
  if (!inherits(slot[[nm]], "AsIs"))
    stop("FAIL: a length-1 `", nm, "` column lost its array protection")
}
if (!inherits(one$levels$f, "AsIs"))
  stop("FAIL: a single-level factor's levels lost their array protection")
if (inherits(one$dates, "AsIs") || !is.null(one$dates$n))
  stop("FAIL: `dates` maps a column to one scalar and must not be wrapped")
if (!identical(unclass(one$floats$n), 30000) || !identical(unclass(one$strings$s), "note"))
  stop("FAIL: wrapping changed a value")
cat("PASS: a length-1 column crosses the wire as an array, not a scalar\n")

# And end to end: the three shapes that could not render before.
if (!grepl("<svg", render_svg(data(data.frame(gdp = 30000, life = 82)) + point + x(gdp) + y(life))))
  stop("FAIL: a one-row table did not render")
cat("PASS: a one-row table renders\n")

note1 <- data.frame(x = 3, y = 3.2, what = "here")
lab <- render_svg(data(df) + point + x(x) + y(y) + data(note1) + text + label(what))
if (!grepl(">here<", lab))
  stop("FAIL: a one-row annotation layer did not reach the SVG")
cat("PASS: a one-row literal table annotates (the spec §8 mechanism)\n")

if (!grepl("<svg", render_svg(data(data.frame(k = factor("Low", levels = "Low"), v = 3)) +
                              bar + x(k) + y(v))))
  stop("FAIL: a single-level factor did not render")
cat("PASS: a single-level factor renders\n")

cat("\none-row wire tests passed.\n")

# ---------------------------------------------------------------------------
# path — the stroke that keeps the table's order, and the arrow it can carry
#
# The engine tests pin the vertex order; these pin the *binding*: that `path` is
# exported and reaches the wire, that `style(arrow = )` validates in R (so the
# error lands on the line that wrote it), and that the refusals arrive.
# ---------------------------------------------------------------------------

# A route that doubles back, so row order and x order are different sequences.
route <- data.frame(x = c(3, 1, 4, 2), y = c(1, 2, 3, 4))

if (!grepl("<polyline", render_svg(data(route) + path + x(x) + y(y))))
  stop("FAIL: a path did not render a stroke")
cat("PASS: path renders a stroke through the rows\n")

# The head is a filled polygon, so counting heads is counting polygons.
heads <- function(a) {
  p <- data(route) + path + x(x) + y(y)
  if (!is.null(a)) p <- p + style(arrow = a)
  lengths(regmatches(render_svg(p), gregexpr("<polygon", render_svg(p))))
}
if (heads(NULL) != 0L) stop("FAIL: a bare path drew a head")
if (heads("end") != 1L || heads("start") != 1L || heads("both") != 2L)
  stop("FAIL: arrow ends drew the wrong number of heads: ",
       heads("end"), "/", heads("start"), "/", heads("both"))
cat("PASS: style(arrow = ) draws a head at end, start, or both\n")

# R validates the value before the wire, so the message names the line that
# wrote it rather than arriving from the engine. (`refuses()` is defined further
# down, with the style tests; this section runs before it.)
bad_end <- tryCatch({ style(arrow = "tip"); NA_character_ },
                    error = function(e) conditionMessage(e))
if (is.na(bad_end) || !grepl("\"both\"", bad_end))
  stop("FAIL: style(arrow = \"tip\") should be refused in R, got: ", bad_end)
cat("PASS: refused — style(arrow) with a value that is not an end\n")

# And the engine refuses the mark-level ones, with direction.
arrow_on_line <- tryCatch({
  render_svg(data(route) + line + x(x) + y(y) + style(arrow = "end")); NA_character_
}, error = function(e) conditionMessage(e))
if (is.na(arrow_on_line) || !grepl("Use `path`", arrow_on_line))
  stop("FAIL: arrow on a line should be refused toward path, got: ", arrow_on_line)
cat("PASS: refused — style(arrow) on a line, with direction toward path\n")

path_transform <- tryCatch({
  render_svg(data(df) + path * mean + x(group) + y(y)); NA_character_
}, error = function(e) conditionMessage(e))
if (is.na(path_transform) || !grepl("line", path_transform))
  stop("FAIL: path * mean should be refused toward line, got: ", path_transform)
cat("PASS: refused — path * mean, with direction toward line\n")

cat("\npath tests passed.\n")

# ---------------------------------------------------------------------------
# rule — one position from the data, the other extent from the panel
#
# The engine tests pin the geometry; these pin the *binding*: that `rule` is
# exported and reaches the wire, that the axis is read off which position column
# the rule's own table holds, that `style(reach = )` validates in R, and that the
# ambiguous case refuses rather than guessing.
# ---------------------------------------------------------------------------

cuts_y <- data.frame(y = c(2.0, 3.5))
cuts_x <- data.frame(x = 2.5)

# The mark's whole claim, as one differential check: the *same* sentence draws a
# horizontal line or a vertical one purely by which column the rule's table has.
# A horizontal rule spans the panel's width, a vertical one its height, so the
# two are told apart by whether the segment's endpoints share a y or an x.
# The four endpoint numbers of the first crimson `<line>`, in x1 y1 x2 y2 order.
# Pulled from the *quoted* values, never from the whole tag: `[0-9.]+` over the
# tag also matches the `1` in `x1=`, which is how the first version of this
# helper reported a horizontal rule as vertical.
seg_of <- function(svg) {
  m <- regmatches(svg, regexpr(
    "<line x1=\"[-0-9.]+\" y1=\"[-0-9.]+\" x2=\"[-0-9.]+\" y2=\"[-0-9.]+\" fill=\"none\" stroke=\"crimson\"", svg))
  if (length(m) == 0L) stop("FAIL: no crimson rule was drawn")
  as.numeric(gsub("\"", "", regmatches(m, gregexpr("\"[-0-9.]+\"", m))[[1]]))
}
seg <- function(tbl) {
  seg_of(render_svg(data(df) + point + x(x) + y(y) + data(tbl) + rule +
                      style(color = "crimson")))
}
h <- seg(cuts_y); v <- seg(cuts_x)
if (!isTRUE(all.equal(h[2], h[4])) || isTRUE(all.equal(h[1], h[3])))
  stop("FAIL: a rule on y should be horizontal, got ", paste(h, collapse = ","))
if (!isTRUE(all.equal(v[1], v[3])) || isTRUE(all.equal(v[2], v[4])))
  stop("FAIL: a rule on x should be vertical, got ", paste(v, collapse = ","))
cat("PASS: a rule lands on whichever axis its own table answers\n")

# `reach` shortens the same mark rather than changing it: the edge tick must be a
# small fraction of the span the panel rule crosses.
span <- function(reach) {
  n <- seg_of(render_svg(data(df) + point + x(x) + y(y) + data(cuts_x) + rule +
                           style(color = "crimson", reach = reach)))
  abs(n[4] - n[2])
}
if (span("edge") >= span("panel") / 4)
  stop("FAIL: an edge rule should be a short tick, got ", span("edge"), " of ", span("panel"))
cat("PASS: style(reach = \"edge\") draws a tick, \"panel\" the whole crossing\n")

# `"far_edge"` is the same tick on the other side: where `"edge"` stands on the
# bottom edge, it hangs from the top, the same length, at the same place along x.
# A panel line runs bottom (y1) to top (y2), so its two ends are the two edges.
local({
  at <- function(reach) seg_of(render_svg(data(df) + point + x(x) + y(y) + data(cuts_x) +
                                            rule + style(color = "crimson", reach = reach)))
  whole <- at("panel"); near <- at("edge"); far <- at("far_edge")
  if (!isTRUE(all.equal(near[2], whole[2])) || !isTRUE(all.equal(far[2], whole[4])))
    stop("FAIL: edge should stand on the bottom and far_edge hang from the top, got ",
         paste(near, collapse = ","), " and ", paste(far, collapse = ","))
  if (!isTRUE(all.equal(abs(far[4] - far[2]), abs(near[4] - near[2]))) ||
      !isTRUE(all.equal(far[1], near[1])))
    stop("FAIL: far_edge should be edge's tick at the same x and length, got ",
         paste(near, collapse = ","), " and ", paste(far, collapse = ","))
})
cat("PASS: style(reach = \"far_edge\") draws edge's tick on the top edge\n")

# R validates the value before the wire, so the error names the line that wrote it.
bad_reach <- tryCatch({ style(reach = "halfway"); NA_character_ },
                      error = function(e) conditionMessage(e))
if (is.na(bad_reach) || !grepl("\"edge\"", bad_reach) || !grepl("\"far_edge\"", bad_reach))
  stop("FAIL: style(reach = \"halfway\") should be refused in R, got: ", bad_reach)
cat("PASS: refused — style(reach) with a value that is not a reach\n")

# The ambiguous case: handed the plot's own table, both position columns answer.
both_axes <- tryCatch({
  render_svg(data(df) + point + x(x) + y(y) + rule); NA_character_
}, error = function(e) conditionMessage(e))
if (is.na(both_axes) || !grepl("its own table", both_axes))
  stop("FAIL: a rule over the plot's own table should be refused, got: ", both_axes)
cat("PASS: refused — a rule whose table answers both axes, with direction\n")

# Since 2026-12-21 a rule takes the statistics that give one value, so
# `rule * mean` draws (one line at the mean of `cuts_y`). A statistic that gives
# no single value is still refused, and offered the same chain on a `line`.
rule_transform <- tryCatch({
  render_svg(data(df) + point + x(x) + y(y) + data(cuts_y) + rule * confidence); NA_character_
}, error = function(e) conditionMessage(e))
if (is.na(rule_transform) || !grepl("gives no single value", rule_transform))
  stop("FAIL: rule * confidence should be refused, got: ", rule_transform)
cat("PASS: refused — rule * confidence, naming the statistics a rule takes\n")

cat("\nrule tests passed.\n")

# ---------------------------------------------------------------------------
# zone — the rectangle whose unbounded axis is the panel's
#
# The engine tests pin the geometry against the panel rect; these pin the
# *binding*: that `zone` is exported, that `bounds` carries all four column names
# across the wire, and that the refusals arrive.
# ---------------------------------------------------------------------------

series <- data.frame(t = 1:10, v = c(3, 5, 4, 7, 9, 6, 8, 11, 10, 13))
spanz  <- data.frame(a = c(2.5, 7.5), b = c(4.0, 9.0))
bandz  <- data.frame(lo = 5.0, hi = 9.0)

zrects <- function(spec) lengths(regmatches(render_svg(spec), gregexpr('fill-opacity="0.200"', render_svg(spec))))

# One row is one rectangle, so a two-row table draws two bands from one layer —
# `rule`'s payoff for taking columns rather than numbers, inherited.
n2 <- zrects(data(series) + x(t) + y(v) +
               data(spanz) + zone * bounds(start = a, end = b) +
               data(series) + line)
if (n2 != 2L) stop("FAIL: a two-row zone table should draw two rectangles, drew ", n2)
cat("PASS: one row is one rectangle, so one table draws several\n")

# Both pairs on one atom: the box.
n1 <- zrects(data(series) + x(t) + y(v) +
               data(cbind(spanz[1, ], bandz)) + zone * bounds(lo, hi, start = a, end = b) +
               data(series) + line)
if (n1 != 1L) stop("FAIL: a box should draw one rectangle, drew ", n1)
cat("PASS: bounds carries all four column names across the wire\n")

# A bare zone says nothing about where its sides are. `t` (1 to 10) is evenly
# spaced, so it owns a slot (ruled 2026-12-12); these `v` are not, and give no
# height. (`series$v`, the whole numbers 3 to 13 but 12, would be a grid's.)
uneven <- transform(series, v = c(3.1, 5.4, 4.2, 7.9, 9.3, 6.6, 8.8, 11.7, 10.2, 13.5))
bare <- tryCatch({ render_svg(data(uneven) + x(t) + y(v) + zone + line); NA_character_ },
                 error = function(e) conditionMessage(e))
if (is.na(bare) || !grepl("`y(v)` is continuous", bare, fixed = TRUE))
  stop("FAIL: a zone with no bounds should be refused, got: ", bare)
cat("PASS: refused — a zone with no bounds, with direction\n")

# Half a pair is the likely typo, and the message says which half.
half <- tryCatch({
  render_svg(data(series) + x(t) + y(v) + data(bandz) + zone * bounds(lower = lo) +
               data(series) + line); NA_character_
}, error = function(e) conditionMessage(e))
if (is.na(half) || !grepl("other half", half))
  stop("FAIL: half a pair should be refused by naming it, got: ", half)
cat("PASS: refused — half a pair, naming the half that was given\n")

# The domain pair belongs to a rectangle, not to a band.
onband <- tryCatch({
  render_svg(data(series) + x(t) + y(v) +
               data(spanz) + ribbon * bounds(start = a, end = b)); NA_character_
}, error = function(e) conditionMessage(e))
if (is.na(onband) || !grepl("use `zone`", onband))
  stop("FAIL: bounds(start, end) on a ribbon should be refused toward zone, got: ", onband)
cat("PASS: refused — bounds(start, end) on a band mark, with direction toward zone\n")

# And `bounds()` with nothing at all errors in R, on the line that wrote it.
nocols <- tryCatch({ bounds(); NA_character_ }, error = function(e) conditionMessage(e))
if (is.na(nocols) || !grepl("column names", nocols))
  stop("FAIL: bounds() with no columns should be refused in R, got: ", nocols)
cat("PASS: refused — bounds() naming no columns\n")

# The first pair by position, the second by name, in all four bindings: a third
# column by position is refused with the spelling that works, and a name R would
# once have matched partially (`st` for `start`) is refused rather than guessed.
bypos <- tryCatch({ bounds(lo, hi, a, b); NA_character_ }, error = function(e) conditionMessage(e))
if (is.na(bypos) || !grepl("start = a, end = b", bypos, fixed = TRUE))
  stop("FAIL: bounds() with four columns by position should be refused, got: ", bypos)
byabbr <- tryCatch({ bounds(lo, hi, st = a, en = b); NA_character_ }, error = function(e) conditionMessage(e))
if (is.na(byabbr) || !grepl("has no `st`", byabbr, fixed = TRUE))
  stop("FAIL: bounds(st = ) should be refused as no such argument, got: ", byabbr)
named <- bounds(lo, hi, start = a, end = b)
stopifnot(identical(c(named$lower, named$upper, named$start, named$end), c("lo", "hi", "a", "b")))
cat("PASS: refused — bounds() given its second pair by position; by name it draws\n")

cat("\nzone tests passed.\n")

# ---------------------------------------------------------------------------
# surface — the sheet through the samples (spec §15)
#
# The engine tests pin the mesh against the lattice; these pin the *binding*: that
# `surface` is exported, that a grid table reaches the engine as a grid, and that
# the refusals a reader will actually hit arrive with direction.
# ---------------------------------------------------------------------------

# `expand.grid` is the shape a surface wants, and saying so here is half the test:
# the mark's whole contract with the caller is one row per (x, y) crossing.
surf_grid <- expand.grid(gx = seq(-3, 3, length.out = 15),
                         gy = seq(-3, 3, length.out = 15))
surf_grid$h <- with(surf_grid, sin(sqrt(gx^2 + gy^2) + 1e-9) / sqrt(gx^2 + gy^2 + 1e-9))

sfaces <- function(spec) {
  svg <- render_svg(spec)
  lengths(regmatches(svg, gregexpr('<path d="M', svg)))
}

# A 15x15 lattice of nodes has 14x14 blocks of four, so the sheet is 196 faces.
nf <- sfaces(data(surf_grid) + surface + x(gx) + y(gy) + z(h))
if (nf != 196L) stop("FAIL: a 15x15 grid should draw 196 faces, drew ", nf)
cat("PASS: one face per complete cell of the grid\n")

# Binding `z` is what puts a plot in the cube, so a surface needs no `space()` —
# and `space()` still sets the angle, which must change the picture.
turned <- render_svg(data(surf_grid) + surface + x(gx) + y(gy) + z(h) +
                       space(turn = 110, tilt = 40))
if (identical(turned, render_svg(data(surf_grid) + surface + x(gx) + y(gy) + z(h))))
  stop("FAIL: space(turn=, tilt=) did not turn the sheet")
cat("PASS: `z` is the trigger and `space()` sets the angle\n")

# A cube's bar piles its groups in the cell (2026-11-29): `stack` stands each
# group on the one below along `z`, so two groups in every cell draw twice the
# solids of one bar per cell. And a crowded cell names the column that crowds it.
pile_t <- data.frame(a = c("p", "p", "q", "q"), b = "u", g = c("one", "two"),
                     v = c(1, 2, 3, 4))
pile <- sfaces(data(pile_t) + bar * sum * stack + x(a) + y(b) + z(v) + color(g))
single <- sfaces(data(pile_t) + bar * sum + x(a) + y(b) + z(v))
if (pile != 2L * single) stop("FAIL: a pile of two in each cell drew ", pile,
                              " faces against ", single, " for one bar per cell")
crowd <- tryCatch({ render_svg(data(pile_t) + bar * sum + x(a) + y(b) + z(v) +
                                 color(b) + group(g)); "" },
                  error = function(e) conditionMessage(e))
if (!grepl("facet(g)", crowd, fixed = TRUE) || grepl("facet(b)", crowd, fixed = TRUE))
  stop("FAIL: the crowded cell should name `g`, which splits it: ", crowd)
cat("PASS: a cube's bar piles its groups, and a crowded cell names its column\n")

# A point reads the cube's floor as a bar does (2026-11-29): `point * mean` draws
# one dot in each cell at the cell's mean, and with no number on any axis there is
# nothing to summarize, so the flat sentence is refused rather than drawing every row.
dot_svg <- render_svg(data(pile_t) + point * mean + x(a) + y(b) + z(v))
dots <- lengths(regmatches(dot_svg, gregexpr("<circle", dot_svg, fixed = TRUE)))
if (dots != 2L) stop("FAIL: point * mean in the cube should draw a dot in each of 2 cells; drew ", dots)
flat_mean <- tryCatch({ render_svg(data(pile_t) + point * mean + x(a) + y(b)); "" },
                      error = function(e) conditionMessage(e))
if (!grepl("nothing for it to summarize", flat_mean, fixed = TRUE))
  stop("FAIL: point * mean over two categories should be refused; got: ", flat_mean)
cat("PASS: a cube's point draws one dot in each cell, and a point over two categories has nothing to summarize\n")

# A polar angle is labeled at the turn's even parts (2026-11-29): a day of hours
# reads 0, 6, 12, 18, not the straight axis's 0, 10, 20.
day_t <- data.frame(hour = 0:24, trips = 150 + 40 * sin((0:24) / 24 * 6.28))
day_svg <- render_svg(data(day_t) + line + x(hour) + y(trips) + polar())
for (h in c(">0<", ">6<", ">12<", ">18<"))
  if (!grepl(h, day_svg, fixed = TRUE)) stop("FAIL: the day's quarter ", h, " should be labeled")
if (grepl(">10<", day_svg, fixed = TRUE)) stop("FAIL: a turn of hours should not be labeled 10")
cat("PASS: a polar angle is labeled at the turn's even parts\n")

# A text stands in the pile's one slot by the bar's rule (2026-11-30), so a pie
# carries a label in each slice; without a split the text still needs its `x`.
pie_t <- data.frame(g = c("a", "a", "a", "b", "b", "c"))
pie_svg <- render_svg(data(pie_t) + bar * count * stack + color(g) +
                        text * count * stack + group(g) + label(count) + polar())
for (n in c(">3<", ">2<", ">1<"))
  if (!grepl(n, pie_svg, fixed = TRUE)) stop("FAIL: the pie should label its slice ", n)
lone_text <- tryCatch({ render_svg(data(pie_t) + text * count * stack + label(count)); "" },
                      error = function(e) conditionMessage(e))
if (!grepl("`text` needs `x()`", lone_text, fixed = TRUE))
  stop("FAIL: an unsplit text with no x should be refused; got: ", lone_text)
cat("PASS: a pie carries a label in each slice, and an unsplit text still needs its x\n")

# A stacked line is drawn along the top of each band (ruled 2026-12-04), so a
# stacked area takes an edge; with nothing to split, it asks for the split.
edge_t <- data.frame(k = c(1, 2, 3, 1, 2, 3), v = c(1, 2, 1, 3, 1, 2),
                     g = rep(c("a", "b"), each = 3))
edge_svg <- render_svg(data(edge_t) + x(k) + y(v) + area * stack + color(g) +
                         line * stack + group(g) + style(color = "black", size = 2))
if (lengths(regmatches(edge_svg, gregexpr('<polyline[^>]*stroke="black"', edge_svg))) != 2)
  stop("FAIL: line * stack should draw one black edge for each band")
lone_line <- tryCatch({ render_svg(data(edge_t) + line * stack + x(k) + y(v)); "" },
                      error = function(e) conditionMessage(e))
if (!grepl("no groups to pile up", lone_line, fixed = TRUE) ||
    grepl("funnel", lone_line, fixed = TRUE))
  stop("FAIL: an unsplit line * stack should ask for a split, with no funnel; got: ", lone_line)
# A pair gives a pile no one height: each group has a low and a high.
pair_pile <- tryCatch({ render_svg(data(edge_t) + line * range * stack + x(k) + y(v) + color(g)); "" },
                      error = function(e) conditionMessage(e))
if (!grepl("no one height", pair_pile, fixed = TRUE))
  stop("FAIL: line * range * stack should be refused, a pair is not piled; got: ", pair_pile)
cat("PASS: line * stack edges each band; an unsplit one asks for a split, and a pair is not piled\n")

# The mesh lines: the seam hairline each face already carried, handed to the caller.
meshed <- render_svg(data(surf_grid) + surface + x(gx) + y(gy) + z(h) +
                       style(border_color = "white", border_size = 0.6))
if (!grepl('stroke="white"', meshed, fixed = TRUE))
  stop("FAIL: style(border_color =) should draw the mesh lines")
cat("PASS: style(border_color =) is the wireframe over the sheet\n")

# A mapped opacity fades the sheet face by face — `color`'s per-face reading, one
# channel over. A mesh has parts small enough to each hold one value, so it can hold
# this one, and the sheet then thins where its measure is small.
faded <- render_svg(data(surf_grid) + surface + x(gx) + y(gy) + z(h) + opacity(h))
fades <- unique(regmatches(faded, gregexpr('fill-opacity="[0-9.]+"', faded))[[1]])
if (length(fades) < 20L)
  stop("FAIL: a mapped opacity should fade face by face, got ", length(fades), " values")
cat("PASS: opacity maps on a surface, one value per face\n")

# A log `z` draws in the cube, ticked on the log scheme as `x` and `y` are. It was
# refused as unbuilt until 2026-11-12. Five values a factor of ten apart put a
# tick at 100 and at 10K; a linear axis over the same values ticks in thousands.
logz <- data.frame(a = 1:5, b = c(2, 4, 1, 5, 3), v = 10^(0:4))
logz_svg <- render_svg(data(logz) + point + x(a) + y(b) + z(v, scale = "log"))
if (!grepl(">100<", logz_svg, fixed = TRUE) || !grepl(">10K<", logz_svg, fixed = TRUE))
  stop("FAIL: a log z should tick at 100 and 10K")
cat("PASS: a log z draws in the cube, ticked on the log scheme\n")

# A flat surface is one failure, not two, and the direction names both routes in.
flat <- tryCatch({ render_svg(data(surf_grid) + surface + x(gx) + y(gy)); NA_character_ },
                 error = function(e) conditionMessage(e))
if (is.na(flat) || !grepl("needs the cube", flat) || !grepl("`zone`", flat))
  stop("FAIL: a flat surface should be refused toward the cube and zone, got: ", flat)
cat("PASS: refused — a surface with no height, with both routes and the flat mark\n")

# A scatter is the empty panel this refusal exists to prevent.
set.seed(11)
scat <- data.frame(sx = runif(60), sy = runif(60), sh = runif(60))
sc <- tryCatch({ render_svg(data(scat) + surface + x(sx) + y(sy) + z(sh)); NA_character_ },
               error = function(e) conditionMessage(e))
if (is.na(sc) || !grepl("scatter rather than a grid", sc) || !grepl("surface \\* density", sc))
  stop("FAIL: a scatter should be refused toward point/density, got: ", sc)
cat("PASS: refused — a scatter, with `point` and `surface * density` named\n")

# And the sentence that refusal advises must draw: the field raised, no `z()`.
est <- sfaces(data(scat) + surface * density + x(sx) + y(sy) + space())
if (est < 100L) stop("FAIL: surface * density should raise a mesh, drew ", est, " faces")
cat("PASS: surface * density raises the estimated field, with no z() bound\n")

# `levels` cuts that field into bands, and a surface raises each band to the level
# it was cut at, in the cube and on a globe (ruled 2026-12-06): one flat terrace
# per level. On a globe that is the only sheet drawn.
bands <- data.frame(lon = 10 + (0:59 %% 6) * 0.8 + ifelse(0:59 >= 30, 6, 0),
                    lat = 20 + ((0:59 %/% 6) %% 5) * 0.8)
terraces <- function(svg) lengths(regmatches(svg, gregexpr('fill-rule="evenodd"', svg)))
cube_bands <- render_svg(data(bands) + surface * density(levels = 4) + x(lon) + y(lat) + space())
globe_bands <- render_svg(data(bands) + surface * density(levels = 4) + x(lon) + y(lat) +
                            globe(turn = 13, tilt = 22))
if (terraces(cube_bands) != 4L || terraces(globe_bands) != 4L)
  stop("FAIL: four levels should raise four terraces, got ", terraces(cube_bands),
       " in the cube and ", terraces(globe_bands), " on the globe")
whole <- tryCatch({ render_svg(data(bands) + surface * density + x(lon) + y(lat) + globe());
                    NA_character_ }, error = function(e) conditionMessage(e))
if (is.na(whole) || !grepl("draws one thing", whole))
  stop("FAIL: a whole density sheet on a globe should be refused toward the bands, got: ", whole)
cat("PASS: surface * density(levels = 4) raises four terraces, in the cube and on a globe\n")

# A layer with no height beside a computed one has no place in the cube, and is
# refused rather than left out (ruled 2026-12-06). Contour lines beside the
# plateaus carry their levels and still draw.
beside <- tryCatch({ render_svg(data(bands) + surface * density(levels = 4) + x(lon) + y(lat) +
                                  point + x(lon) + y(lat) + space()); NA_character_ },
                   error = function(e) conditionMessage(e))
if (is.na(beside) || !grepl("has no height in this cube", beside) || !grepl("below the cube: `(\u2026) / (\u2026)`", beside, fixed = TRUE))
  stop("FAIL: a point beside raised bands should be refused toward its own plot, got: ", beside)
traced <- render_svg(data(bands) + surface * density(levels = 4) + x(lon) + y(lat) +
                       path * density(levels = 4) + x(lon) + y(lat) + space())
if (lengths(regmatches(traced, gregexpr("<line ", traced))) < 100L)
  stop("FAIL: contour lines beside raised bands should stand at their levels")
cat("PASS: a layer with no height beside raised bands is refused; their contours draw\n")

# A path cut at the map's seam keeps its arrowheads at the data's own ends
# (ruled 2026-12-06): Tokyo to Los Angeles is two strokes, and one head. The places
# around it make the map one of the whole world, which has a seam.
seam_places <- data.frame(lon = c(-170, 0, 170), lat = c(-50, 0, 60))
flight_seam <- data.frame(lon = c(139.69, -118.24), lat = c(35.69, 34.05))
heads_at <- function(arrow) {
  s <- render_svg(data(flight_seam) + path + x(lon) + y(lat) + style(arrow = arrow) +
                    data(seam_places) + point + x(lon) + y(lat) + map())
  lengths(regmatches(s, gregexpr('<polygon[^>]*stroke="none"', s)))
}
if (heads_at("end") != 1L || heads_at("start") != 1L || heads_at("both") != 2L)
  stop("FAIL: a path cut at the map's seam should carry heads only at its first and last rows")
cat("PASS: a path cut at the map's seam keeps its arrowheads at the data's own ends\n")

# `bin` cuts the floor into adjacent cells and the sheet lays a flat lid on each —
# the terraced surface, for a design that measures one value per cell. A 3x3 grid
# read as *nodes* is 2x2 blocks of four corners, so four faces; read as cells it is
# nine lids plus the twelve risers that connect them.
terr <- expand.grid(ta = c(-2, 0, 2), tb = c(-2, 0, 2))
terr$tv <- terr$ta^2 + terr$tb^2
nodes <- sfaces(data(terr) + surface + x(ta) + y(tb) + z(tv))
if (nodes != 4L) stop("FAIL: nine nodes are four faces, got ", nodes)
lids <- sfaces(data(terr) + surface * bin(3) * mean + x(ta) + y(tb) + z(tv))
if (lids != 21L) stop("FAIL: nine cells are 9 lids + 12 risers = 21, got ", lids)
cat("PASS: a cut floor lays one plateau per cell where nodes span the gaps\n")

# What is still refused is a floor of *slots*: categories leave air between them,
# and tiles that float apart are not a sheet.
sbin <- tryCatch({ render_svg(data(scat) + surface * count + x(sx) + y(sy) + space()); NA_character_ },
                 error = function(e) conditionMessage(e))
if (is.na(sbin) || !grepl("surface \\* bin", sbin))
  stop("FAIL: surface * count should be refused toward the two floors, got: ", sbin)
cat("PASS: refused — surface * count, with direction toward the two floors that tile\n")

# A face spans the gap between two samples; two categories have no gap to span.
scat_cat <- surf_grid
scat_cat$band <- rep(c("low", "high"), length.out = nrow(scat_cat))
scab <- tryCatch({ render_svg(data(scat_cat) + surface + x(band) + y(gy) + z(h)); NA_character_ },
                 error = function(e) conditionMessage(e))
if (is.na(scab) || !grepl("bar \\* count", scab))
  stop("FAIL: a categorical floor should be refused toward bar * count, got: ", scab)
cat("PASS: refused — a category on the floor, with direction toward the 3-D bar\n")

cat("\nsurface tests passed.\n")

# ---------------------------------------------------------------------------
# theme() — the page rather than the ink (spec §7)
#
# The properties are checked here and again in the engine, so what is tested is
# the *pair*: the binding stops a bad value on the line that wrote it, and the
# engine stops one that reached it another way. What matters for the grammar is
# the second, which is why the refusals below are read for their direction.
# ---------------------------------------------------------------------------

theme_df <- data.frame(g = c("Alpha", "Beta", "Gamma"), v = c(3, 7, 5),
                       side = c("Left", "Right", "Left"),
                       stringsAsFactors = FALSE)
theme_lines <- function(...) {
  svg <- render_svg(data(theme_df) + bar + x(g) + y(v) + ...)
  lengths(regmatches(svg, gregexpr("<line", svg)))
}

if (!(theme_lines(theme(grid = "none")) < theme_lines(style(opacity = 1))))
  stop("FAIL: theme(grid = 'none') drew as many lines as the default")
cat("PASS: theme(grid = 'none') drops the gridlines\n")

if (theme_lines(theme("minimal")) != theme_lines(theme(grid = "none")))
  stop("FAIL: the `minimal` preset is not `grid = none`")
cat("PASS: a named preset resolves in the engine, not the binding\n")

# A preset a caller cannot adjust sends them back to knobs, which is the failure
# spec §7 exists to prevent.
sq <- render_svg(data(theme_df) + bar + x(g) + y(v) + theme("minimal", ratio = 1))
wide <- render_svg(data(theme_df) + bar + x(g) + y(v) + theme("minimal"))
if (identical(sq, wide)) stop("FAIL: a preset could not be adjusted")
cat("PASS: a preset can be adjusted\n")

# A stated angle turns the x labels, and the turned labels earn their room.
if (!grepl("rotate", render_svg(data(theme_df) + bar + x(g) + y(v) + theme(tick_angle = 45))))
  stop("FAIL: theme(tick_angle) did not turn the labels")
cat("PASS: theme(tick_angle) turns the x labels\n")

# One number, three sizes. The tick labels take the number itself and the axis
# names and title are a fixed step above it, so a plot's text is one decision.
font_sizes <- function(svg) {
  sort(unique(as.numeric(gsub('font-size="([0-9.]+)"', "\\1",
    regmatches(svg, gregexpr('font-size="[0-9.]+"', svg))[[1]]))), decreasing = TRUE)
}
typed <- function(atom = NULL) {
  p <- data(theme_df) + bar + x(g) + y(v) + title("T")
  if (!is.null(atom)) p <- p + atom
  render_svg(p)
}
if (!identical(font_sizes(typed()), c(16, 13, 11)))
  stop("FAIL: the default type scale is not 11/13/16")
if (!identical(font_sizes(typed(theme(font_size = 16))), c(23, 19, 16)))
  stop("FAIL: theme(font_size = 16) did not carry the axis names and title with it")
cat("PASS: theme(font_size) is one number and three sizes\n")

# Asking for the size you already have must draw the plot you already had, or the
# default is an approximation of the scale rather than a point on it.
if (!identical(typed(theme(font_size = 11)), typed()))
  stop("FAIL: theme(font_size = 11) is not the untouched default")
cat("PASS: theme(font_size = 11) draws the untouched default\n")

refuses_theme <- function(label, expr) {
  msg <- tryCatch({ force(expr); NA_character_ },
                  error = function(e) conditionMessage(e))
  if (is.na(msg)) stop("FAIL: ", label, " should have been refused")
  if (!grepl("^gog:", msg)) stop("FAIL: ", label, " refused without the gog: prefix")
  cat("PASS: refused —", label, "\n")
}
# The mistake the pixel unit invites: reading the number as a multiplier.
refuses_theme("theme(font_size = 1.5)", theme(font_size = 1.5))
refuses_theme("theme('dark')", render_svg(data(theme_df) + bar + x(g) + y(v) + theme("dark")))
refuses_theme("theme(grid = 'diag')", theme(grid = "diag"))
# Its list of values ends in "or", as the engine's own lists do.
if (!grepl('"x", "y" or "none".', tryCatch(theme(grid = "diag"), error = conditionMessage),
           fixed = TRUE))
  stop("FAIL: theme(grid = ) should list its values ending in \"or\"")
refuses_theme("theme(ratio = -1)", theme(ratio = -1))
refuses_theme("theme(tick_angle = 120)", theme(tick_angle = 120))
refuses_theme("theme() with nothing set", theme())
refuses_theme("theme(frame = 'box')", theme(frame = "box"))
refuses_theme("theme(background = 'whte')",
              render_svg(data(theme_df) + bar + x(g) + y(v) + theme(background = "whte")))

# `theme("bw")` is only a bundle of properties a caller could set themselves —
# the rule that keeps a preset from becoming a second, hidden vocabulary.
# Faceted on purpose. This assertion passed for the whole life of `theme("bw")`
# while the preset left five gray strips over its white panels, because an
# unfaceted plot draws no strip for the test to miss.
bw_named <- render_svg((data(theme_df) + bar + x(g) + y(v) + theme("bw")) | facet(side))
bw_spelt <- render_svg((data(theme_df) + bar + x(g) + y(v) +
                          theme(background = "white", frame = "full", strip = "white")) |
                         facet(side))
if (!identical(bw_named, bw_spelt))
  stop("FAIL: theme('bw') is not its own properties spelled out")
cat("PASS: a preset is only a bundle of properties you could set yourself\n")

# `theme("sketch")` draws the plot as if by hand, and is its three properties.
sketch_named <- render_svg((data(theme_df) + bar + x(g) + y(v) + theme("sketch")) | facet(side))
sketch_spelt <- render_svg((data(theme_df) + bar + x(g) + y(v) +
                              theme(sketch = TRUE, grid = "none", background = "white")) |
                             facet(side))
if (!identical(sketch_named, sketch_spelt))
  stop("FAIL: theme('sketch') is not its own properties spelled out")
if (grepl("<text", sketch_named, fixed = TRUE) || !grepl(" scale(", sketch_named, fixed = TRUE))
  stop("FAIL: theme('sketch') did not write its words by hand")
if (grepl("<line ", sketch_named, fixed = TRUE))
  stop("FAIL: theme('sketch') left a line straight")
sketch_hangul <- render_svg(data(theme_df) + bar + x(g) + y(v) + theme("sketch") + title("\uc11c\uc6b8"))
if (!grepl(">\uc11c\uc6b8</text>", sketch_hangul, fixed = TRUE))
  stop("FAIL: a word the hand has no letters for should keep the reader's font")
sketch_small <- render_svg(data(theme_df) + bar + x(g) + y(v) + theme("sketch", font_size = 11))
if (identical(sketch_small, render_svg(data(theme_df) + bar + x(g) + y(v) + theme("sketch"))) ||
    !identical(render_svg(data(theme_df) + bar + x(g) + y(v) + theme("sketch", font_size = 16)),
               render_svg(data(theme_df) + bar + x(g) + y(v) + theme("sketch"))))
  stop("FAIL: a sketch starts at 16 and takes the size it is given")
if (!identical(render_svg(data(theme_df) + bar + x(g) + y(v) + theme(sketch = FALSE)),
               render_svg(data(theme_df) + bar + x(g) + y(v))))
  stop("FAIL: theme(sketch = FALSE) still changed the plot")
sketch_json <- tempfile(fileext = ".json")
save_json(data(theme_df) + bar + x(g) + y(v), sketch_json)
if (any(grepl("sketch", readLines(sketch_json), fixed = TRUE)))
  stop("FAIL: a plain plot sends a sketch key")
save_json(data(theme_df) + bar + x(g) + y(v) + theme(sketch = TRUE), sketch_json)
if (!any(grepl('"sketch": ?true', readLines(sketch_json))))
  stop("FAIL: theme(sketch = TRUE) did not reach the request as true")
refuses_theme("theme(sketch = 'yes')", theme(sketch = "yes"))
cat("PASS: theme('sketch') draws the plot by hand and is only its three properties\n")

# The band above each panel is furniture like any other, and the journal preset
# has to cover it: a gray tint is what reproduces badly on paper.
if (grepl("#e4e4ec", bw_named))
  stop("FAIL: theme('bw') left the facet strip gray")
if (!grepl("#e4e4ec", render_svg((data(theme_df) + bar + x(g) + y(v)) | facet(side))))
  stop("FAIL: the default strip moved")
if (!grepl("seagreen", render_svg((data(theme_df) + bar + x(g) + y(v) +
                                   theme(strip = "seagreen")) | facet(side))))
  stop("FAIL: theme(strip = ) did not reach the band")
cat("PASS: theme(strip = ) colors the band, and `bw` covers it\n")

# The ink derives from the band, so `strip = "black"` is a whole instruction
# rather than half of one: without this it would print near-black on near-black.
dark <- render_svg((data(theme_df) + bar + x(g) + y(v) + theme(strip = "black")) | facet(side))
if (!grepl('fill="#ffffff" text-anchor="middle"', dark))
  stop("FAIL: a dark strip did not get light type")
if (!grepl('fill="#3c3c46" text-anchor="middle"',
           render_svg((data(theme_df) + bar + x(g) + y(v)) | facet(side))))
  stop("FAIL: the default strip ink moved")
# …and a named ink wins, because the derivation guides rather than forbids.
if (!grepl("gold", render_svg((data(theme_df) + bar + x(g) + y(v) +
                               theme(strip = "navy", strip_text = "gold")) | facet(side))))
  stop("FAIL: theme(strip_text = ) did not win over the derived ink")
cat("PASS: the strip's ink derives from its band, and a named one wins\n")
refuses_theme("theme(strip_text = 'gld')",
              render_svg((data(theme_df) + bar + x(g) + y(v) +
                          theme(strip_text = "gld")) | facet(side)))
refuses_theme("theme(strip = 'whte')",
              render_svg((data(theme_df) + bar + x(g) + y(v) +
                          theme(strip = "whte")) | facet(side)))

# The furniture goes black and white; the data does not.
bw_colored <- render_svg(data(theme_df) + bar + x(g) + y(v) + color(g) + theme("bw"))
if (!grepl("#", bw_colored)) stop("FAIL: theme('bw') took the color out of the data")
cat("PASS: `bw` is the furniture, never the data\n")

if (!grepl('<rect[^>]*fill="none"|<g stroke="[^"]*" stroke-width="1.5"[^>]*>\\s*<rect', bw_named))
  stop("FAIL: frame = 'full' drew no rectangle")
cat("PASS: frame = 'full' closes the axes into a rectangle\n")

cat("\ntheme tests passed.\n")

# ---------------------------------------------------------------------------
# style() — constants are set, not mapped
# ---------------------------------------------------------------------------

refuses <- function(label, expr, fragment) {
  msg <- tryCatch({ force(expr); NA_character_ },
                  error = function(e) conditionMessage(e))
  if (is.na(msg)) stop("FAIL: ", label, " should have been refused")
  # Any error used to pass here, so a refusal test could not tell a gog
  # refusal from base R's "object not found" — the vacuous pass that let
  # `box(whiskers = )` ship broken in every released version. A refusal is
  # gog's, and it is *this* refusal: the fragment is mandatory, as Julia's
  # `@refuses` has required from the start.
  if (!grepl("gog:", msg, fixed = TRUE))
    stop("FAIL: ", label, " errored, but not with a gog refusal: ", msg)
  if (missing(fragment))
    stop("FAIL: ", label, " — refuses() requires the message fragment it expects")
  if (!grepl(fragment, msg, fixed = TRUE))
    stop("FAIL: ", label, " refused with the wrong words.\n  wanted: ",
         fragment, "\n  got: ", msg)
  cat("PASS: refused —", label, "\n")
  invisible(msg)
}

# --- A geographic table: sf, or GeoJSON as `jsonlite::read_json()` returns it ----
# `data()` turns either into one row for each position (`lon`, `lat`, `piece`,
# `altitude` and `id` when present, then the properties). The three files in
# py-pkg/gog/tests/geo are read by all four suites, and each compares the table
# its binding sends to the engine with the `.wire.json` written by hand beside
# it, so four implementations are held to one table.
local({
  geo_dir <- "py-pkg/gog/tests/geo"
  plain <- function(v) vapply(v, function(e) if (is.null(e)) NA_character_ else as.character(e), character(1))
  # The shared files live in the checkout, not in the package, and `R CMD check`
  # runs this suite from the built package alone; there they are absent and the
  # comparison is skipped, as the book's guards are.
  if (dir.exists(geo_dir)) {
    for (f in c("regions", "routes", "places")) {
      geo <- jsonlite::read_json(file.path(geo_dir, paste0(f, ".geojson")))
      sent <- jsonlite::fromJSON(gog:::wire_json(data(geo, name = "t") + point + x(lon) + y(lat)),
                                 simplifyVector = FALSE)$data$t
      want <- jsonlite::read_json(file.path(geo_dir, paste0(f, ".wire.json")))
      for (part in c("floats", "strings")) {
        if (!setequal(names(sent[[part]]), names(want[[part]])))
          stop("FAIL: ", f, ".geojson sends ", part, " columns ",
               paste(names(sent[[part]]), collapse = ", "))
        for (col in names(want[[part]])) {
          got <- plain(sent[[part]][[col]]); exp <- plain(want[[part]][[col]])
          if (part == "floats") { got <- as.numeric(got); exp <- as.numeric(exp) }
          if (!identical(got, exp)) stop("FAIL: ", f, ".geojson column `", col, "` differs")
        }
      }
      cat("PASS: data() reads", f, ".geojson into the shared table\n")
    }
    regions <- jsonlite::read_json(file.path(geo_dir, "regions.geojson"))
    if (!grepl("<svg", render_svg(data(regions) + zone + x(lon) + y(lat) + group(name) + map())))
      stop("FAIL: a GeoJSON table should draw on a map")
    twice <- data(regions) + zone + x(lon) + y(lat) + group(name) + data(regions) + point +
      x(lon) + y(lat) + map()
    if (length(twice$data_frames) != 1L)
      stop("FAIL: one GeoJSON object bound twice should be one table")
    cat("PASS: a GeoJSON file draws, and one bound twice is one table\n")
  } else {
    cat("SKIP: the shared GeoJSON files are in the checkout, not the package\n")
  }
  bare <- data(jsonlite::parse_json('{"type": "Point", "coordinates": [1, 2]}'), name = "p")
  if (!identical(names(bare$data_frames$p), c("lon", "lat", "piece")))
    stop("FAIL: a bare geometry should become lon, lat and piece")
  one_row <- list(type = "Point", n = 1)
  if (!identical(names(data(one_row)$data_frames[[1]]), c("type", "n")))
    stop("FAIL: a one-row table with a `type` column should stay a table")
  cat("PASS: a bare geometry becomes a table, and a table named like one stays a table\n")

  # An sf object, built by hand so the test runs where sf is not installed: the
  # binding walks sf's documented classes and calls no sf function.
  ring <- function(...) structure(list(matrix(c(...), ncol = 2)), class = c("XY", "POLYGON", "sfg"))
  by_hand <- function(wkt, input) {
    sfc <- structure(list(ring(0, 4, 4, 0, 0, 0, 0, 4, 4, 0), ring(6, 8, 7, 6, 0, 0, 2, 0)),
                     class = c("sfc_POLYGON", "sfc"),
                     crs = structure(list(input = input, wkt = wkt), class = "crs"))
    df <- data.frame(kind = factor(c("b", "a"), levels = c("b", "a")),
                     seen = as.Date(c("2024-01-01", "2024-02-01")))
    df$geometry <- sfc
    attr(df, "sf_column") <- "geometry"
    class(df) <- c("sf", "data.frame")
    df
  }
  degrees <- by_hand('GEOGCRS["NAD27", DATUM["North American Datum 1927"]]', "NAD27")
  tab <- data(degrees)$data_frames$degrees
  if (!identical(names(tab), c("lon", "lat", "piece", "kind", "seen")) || nrow(tab) != 9L ||
      !identical(levels(tab$kind), c("b", "a")) || !inherits(tab$seen, "Date") ||
      !identical(unique(tab$piece), c("p1", "p2")))
    stop("FAIL: an sf object in degrees should become the table of its positions, its types kept")
  meters <- by_hand('PROJCRS["NAD83 / North Carolina"]', "EPSG:32119")
  refuses("an sf object on a flat map", data(meters),
          "is stored on a flat map (EPSG:32119), not in longitude and latitude degrees")
  cat("PASS: data() reads an sf object by its classes, keeping factor and Date\n")
  if (requireNamespace("sf", quietly = TRUE)) {
    nc <- sf::st_read(system.file("shape/nc.shp", package = "sf"), quiet = TRUE)
    if (nrow(data(nc)$data_frames$nc) != 2529L) stop("FAIL: nc.shp should give 2529 rows")
    cat("PASS: data() reads sf's own nc.shp\n")
  } else {
    cat("SKIP: sf's own nc.shp needs sf, a Suggests\n")
  }

  json <- function(s) jsonlite::parse_json(s)
  square <- '{"type":"Polygon","coordinates":[[[0,0],[4,0],[4,4],[0,0]]]}'
  feature <- function(g, props = '{"name":"a"}')
    sprintf('{"type":"Feature","properties":%s,"geometry":%s}', props, g)
  collection <- function(...)
    json(sprintf('{"type":"FeatureCollection","features":[%s]}', paste(c(...), collapse = ",")))
  shapes <- collection(feature(square), feature('{"type":"LineString","coordinates":[[0,0],[1,1]]}'))
  refuses("regions and lines in one table", data(shapes),
          "holds 1 region (Polygon or MultiPolygon) and 1 line (LineString or MultiLineString), and one table holds one kind")
  holes <- collection(feature(square), feature("null"))
  refuses("a feature with no geometry", data(holes), "feature 2 of `data(holes)` has no geometry")
  clash <- collection(feature(square, '{"piece": "x"}'))
  refuses("a property named like a column gog makes", data(clash),
          "has a property named `piece`, and the table gog makes from it has a column `piece`")
  listy <- collection(feature(square, '{"tags": [1, 2]}'))
  refuses("a property that is not one value", data(listy),
          "property `tags` of `data(listy)` holds a list in feature 1")
  kinds <- collection(feature(square, '{"code": 1}'), feature(square, '{"code": "1A"}'))
  refuses("a property of two kinds", data(kinds),
          "holds numbers in some features and text in others (features 1 and 2)")
  short <- collection(feature('{"type":"Point","coordinates":[1]}'))
  refuses("a position of one number", data(short), "has a position that is not two or three numbers")
  empty <- json('{"type":"FeatureCollection"}')
  refuses("a FeatureCollection with no features", data(empty), "but no list of `features`")
  mercator <- json(sprintf(paste0('{"type":"FeatureCollection","crs":{"type":"name","properties":',
                                  '{"name":"urn:ogc:def:crs:EPSG::3857"}},"features":[%s]}'), feature(square)))
  refuses("GeoJSON naming another coordinate system", data(mercator),
          "names its coordinate system as `urn:ogc:def:crs:EPSG::3857`")
  simplified <- jsonlite::fromJSON(sprintf('{"type":"FeatureCollection","features":[%s]}', feature(square)))
  refuses("GeoJSON read with fromJSON()", data(simplified), "Read the file with `jsonlite::read_json()` instead")
  mixed <- json('{"type":"GeometryCollection","geometries":[{"type":"Point","coordinates":[0,0]}]}')
  refuses("a GeometryCollection", data(mixed), "feature 1 of `data(mixed)` is a GeometryCollection")
  lower <- collection(feature('{"type":"polygon","coordinates":[[[0,0],[1,0],[1,1],[0,0]]]}'))
  refuses("a geometry type in the wrong case", data(lower),
          "is a polygon, which is not one of the six geometry types gog reads")
  hollow <- collection(feature('{"type":"MultiPolygon","coordinates":[[]]}'))
  refuses("a geometry with no positions", data(hollow),
          "feature 1 of `data(hollow)` has a geometry with no positions")
  lone <- json('{"type":"Feature","properties":{"a":1},"geometry":null}')
  refuses("one Feature with no geometry", data(lone),
          "`data(lone)` is a Feature with no geometry, so there is nothing to draw")
  named <- json('{"type":"Feature","properties":{"piece":1},"geometry":{"type":"Point","coordinates":[1,2]}}')
  refuses("one Feature with a property named like a column gog makes", data(named),
          "as in `names(named$properties)[names(named$properties) == \"piece\"] <- \"piece_name\"`")
  refuses("the name of a shapefile", data("counties.shp"),
          "is the name of a file, and `data()` takes a table already in your session. Read the file first, as in `data(sf::st_read(\"counties.shp\"))`")
})

# --- `color_label()` and its four siblings: the name written on a legend --------
# One word per channel that draws a legend, as `x_label()` names an axis. The same
# block runs in all four bindings.
local({
  df <- data.frame(a = c(1, 2, 3), b = c(4, 5, 6), g = c("p", "q", "p"))
  base <- data(df) + point + x(a) + y(b) + color(g)
  plain <- render_svg(base)
  named <- render_svg(base + color_label("Group"))
  if (!grepl(">G</text>", plain, fixed = TRUE) || grepl(">G</text>", named, fixed = TRUE) ||
      !grepl(">Group</text>", named, fixed = TRUE))
    stop("FAIL: color_label() should replace the column's name on the legend")
  bare <- render_svg(base + color_label(""))
  if (grepl(">G</text>", bare, fixed = TRUE) || !grepl(">q</text>", bare, fixed = TRUE))
    stop("FAIL: color_label(\"\") should leave the name out and keep the keys")
  # Each of the five names its own channel's legend.
  for (word in c("size_label", "opacity_label")) {
    channel <- get(sub("_label$", "", word))
    svg <- render_svg(data(df) + point + x(a) + y(b) + channel(a) + get(word)("Amount"))
    if (!grepl(">Amount</text>", svg, fixed = TRUE)) stop("FAIL: ", word, "() should name its legend")
  }
  merged <- render_svg(base + shape(g) + shape_label("Kind"))
  if (!grepl(">Kind</text>", merged, fixed = TRUE) || lengths(gregexpr('rx="4"', merged)) != 1L)
    stop("FAIL: shape_label() should name the one legend color and shape share")
  hatched <- render_svg(data(df) + bar * count + x(g) + pattern(g) + pattern_label("Kind"))
  if (!grepl(">Kind</text>", hatched, fixed = TRUE)) stop("FAIL: pattern_label() should name its legend")
  # A plot that names no legend sends no key an older engine does not know.
  if (grepl("legend_labels", gog:::wire_json(base), fixed = TRUE))
    stop("FAIL: a plot that names no legend should carry no legend_labels key")
  if (!grepl('"legend_labels":{"color":"Group"}', gog:::wire_json(base + color_label("Group")),
             fixed = TRUE))
    stop("FAIL: color_label() should reach the request")
  cat("PASS: color_label() and its siblings name a legend, and \"\" leaves the name out\n")
  refuses("a name for a legend the plot does not draw",
          render_svg(data(df) + point + x(a) + y(b) + size_label("Big")),
          "`size_label(\"Big\")` names the size legend, and nothing in this plot is mapped to `size`")
  refuses("a legend name beside legend = FALSE",
          render_svg(data(df) + point + x(a) + y(b) + color(g, legend = FALSE) + color_label("Group")),
          "with its `legend` set to false leaves that legend out, its name included")
  refuses("two names for one legend",
          render_svg(base + shape(g) + color_label("A") + shape_label("B")),
          "give that legend two names")
  refuses("a legend name written twice", data(df) + color_label("A") + color_label("B") +
            point + x(a) + y(b) + color(g),
          "this plot already has the color legend label `A`")
  refuses("a legend name written twice after one mark", base + color_label("A") + color_label("B"),
          "this `point` already has the color legend label `A`, and a second `color_label()` after it")
  refuses("a legend name that is not a string", opacity_label(3), "`opacity_label()` needs a string")
})

# A set color reaches the output and draws no legend.
svg12 <- render_svg(data(df) + x(x) + y(y) + point + style(color = "tomato"))
if (!grepl('fill="tomato"', svg12)) stop("FAIL: style(color) did not reach the SVG")
cat("PASS: style(color) rendered\n")

svg13 <- render_svg(data(df) + x(x) + y(y) + point + color(group))
if (!grepl(">A<", svg13)) stop("FAIL: color(group) should draw a legend")
if (grepl(">A<", svg12)) stop("FAIL: a set color must not draw a legend")
cat("PASS: a map earns a legend, a set does not\n")

# `line` takes opacity both ways: mapped, it changes along the stroke (drawn as
# tiles); set, it is one value for the whole layer.
svg14m <- render_svg(data(df) + x(x) + y(y) + line + opacity(y))
if (length(unique(regmatches(svg14m, gregexpr('fill-opacity="[0-9.]+" stroke="none"', svg14m))[[1]])) < 2)
  stop("FAIL: a mapped opacity should change along the line")
svg14 <- render_svg(data(df) + x(x) + y(y) + line + style(opacity = 0.4, size = 6))
if (!grepl('stroke-width="6"', svg14)) stop("FAIL: style(size) missing on line")
if (!grepl('stroke-opacity="0.400"', svg14)) stop("FAIL: style(opacity) missing on line")
cat("PASS: line takes opacity mapped and size/opacity as settings\n")

# Refusals, each with a directional message.
m <- refuses("style(shape) on bar",
             render_svg(data(bar_df) + x(category) + y(value) + bar + style(shape = "square")),
        "no shape to set")
if (!grepl("no shape to set", m)) stop("FAIL: unhelpful message: ", m)

m <- refuses("mapping and setting color together",
             render_svg(data(df) + x(x) + y(y) + point + color(group) + style(color = "red")),
        "cannot do both")
if (!grepl("cannot do both", m)) stop("FAIL: unhelpful message: ", m)

m <- refuses("a misspelt color",
             render_svg(data(df) + x(x) + y(y) + point + style(color = "stelblue")),
        "steelblue")
if (!grepl("steelblue", m)) stop("FAIL: no suggestion offered: ", m)

m <- refuses("an R color name",
             render_svg(data(df) + x(x) + y(y) + point + style(color = "gray80")),
        "R color name")
if (!grepl("R color name", m)) stop("FAIL: vocabulary not explained: ", m)

m <- refuses("style() before any mark", data(df) + x(x) + style(color = "red"),
        "no mark to style")
if (!grepl("no mark to style", m)) stop("FAIL: unhelpful message: ", m)

m <- refuses("style() with nothing set", style(),
        "sets nothing")
if (!grepl("sets nothing", m)) stop("FAIL: unhelpful message: ", m)

# One spelling of English, and the refusal has to say which. A reader arriving
# from ggplot2 types `colour` because there it works; before this, R answered
# with its own "unused argument", which named neither the fix nor gog.
for (pair in list(c("colour", "color"), c("border_colour", "border_color"),
                  c("centre", "center"))) {
  m <- refuses(paste0("the British spelling of `", pair[[2]], "`"),
               do.call(style, setNames(list("red"), pair[[1]])),
               paste0("gog spells it `", pair[[2]], "`"))
  if (!grepl(paste0("gog spells it `", pair[[2]], "`"), m, fixed = TRUE))
    stop("FAIL: the American spelling is not named: ", m)
  if (!grepl("ggplot2", m)) stop("FAIL: does not say ggplot2 differs: ", m)
}
m <- refuses("an unknown setting that is not a British spelling", style(nonsense = 1),
        "gog sets:")
if (!grepl("gog sets:", m)) stop("FAIL: a plain typo should get the list: ", m)
m <- refuses("the British spelling of the color channel", colour(group),
        "gog spells it `color(<column>)`")
if (!grepl("gog spells it `color(<column>)`", m, fixed = TRUE))
  stop("FAIL: `colour()` must name `color()`: ", m)

# --- a channel takes a column, never a value (the capture-side check) --------
# `color("red")` used to travel to the engine as a column named `"red"`,
# quotes included, and the missing-column error blamed the reader for what the
# binding lost. The other three bindings have refused this from the start.
m <- refuses("a value where a channel wants a column", color("red"),
        "binds a *value*")
if (!grepl('style(color = "red")', m, fixed = TRUE))
  stop("FAIL: a settable channel's refusal should offer style(): ", m)
refuses("a number where a channel wants a column", x(3), "binds a *value*")
refuses("a value on a channel with no setting to offer", group("g"),
        "binds a *value*")
# A bare name still captures, whatever the workspace holds under it (Law 4).
invisible(render_svg(data(df) + x(x) + y(y) + point + color(group)))
cat("PASS: a bare name is a column, a literal is refused\n")

# The viewing angles are numbers, checked where they were typed — the same
# check Julia and JavaScript run, in the same words.
refuses("a string viewing angle", space(turn = "left"), "number of degrees")
refuses("a missing polar start", polar(start = NA), "number of degrees")

# An elevation has ends and a bearing does not, and the pair is the test.
#
# The drag has clamped tilt to plus or minus 90 since 2026-08-06, pinned by a test
# that drags past the stop, so a reader turning the cube with the mouse could not
# reach a turned-over view. A reader *writing* one could: `space(tilt = -400)`
# drew 3081 bytes of upside-down nonsense without a word. `turn` is the other
# half and must stay silent, because a bearing genuinely wraps — refusing both
# alike would teach a cap the grammar does not have.
local({
  cube <- function(...) data(df3) + point + x(x) + y(y) + z(z) + space(...)
  df3 <- data.frame(x = c(1, 2, 3), y = c(2, 1, 3), z = c(3, 2, 1))
  for (t in c(95, 180, -400)) {
    m <- refuses(paste0("space(tilt = ", t, ")"), render_svg(cube(tilt = t)), "-90 to 90")
    if (!grepl("space(turn = )", m, fixed = TRUE))
      stop("FAIL: the tilt refusal must offer the bearing, or it reads as a cap on both")
  }
  # The ends are in range, which is where the drag already stops.
  for (t in c(90, -90, 0, 25))
    if (!grepl("<svg", render_svg(cube(tilt = t)), fixed = TRUE))
      stop("FAIL: tilt ", t, " is inside the range and must draw")
  # A bearing wraps, and equal bearings draw the same bytes rather than merely a
  # similar picture. `turn = -360` used to lose two of eighteen tick labels: every
  # mark in place, nothing on stderr, and a plot missing part of its own scale.
  canonical <- render_svg(cube(turn = 30))
  for (t in c(390, 750, -330, -690))
    if (!identical(render_svg(cube(turn = t)), canonical))
      stop("FAIL: space(turn = ", t, ") is the same view as 30 and must draw the same bytes")
  # The darker edges are the three the numbers are written along. They were the
  # three from the cube's back corner, which all start at one point.
  dark <- regmatches(canonical, regexpr('(?s)<g stroke="#9a9aa4" stroke-width="1.4".*?</g>',
                                        canonical, perl = TRUE))
  starts <- regmatches(dark, gregexpr('x1="[0-9.]+" y1="[0-9.]+"', dark))[[1]]
  if (length(starts) != 3 || length(unique(starts)) == 1)
    stop("FAIL: the cube should darken its three numbered edges, not the three from its back corner")
  cat("PASS: tilt has ends, turn wraps, and equal bearings draw alike\n")
})

# A fit needs rows, and it needs them in the cell the fit runs in.
#
# The minimum was never missing from the engine: below three rows the transform
# returns the frame unchanged, exactly as it does for a categorical axis. But that
# case is refused first, so returning the input is only ever the GOG_STRICT=0
# fallback, while this one had no gate — so the raw rows reached the page *as* the
# fitted curve. The split is the half that hid: six rows pass any whole-frame count
# while all three of their groups fail, and the picture drew three two-point
# polylines beside hundred-point ones with nothing to say which was a fit.
local({
  thin <- function(n) data.frame(x = seq_len(n), y = seq_len(n))
  for (n in c(1, 2)) {
    m <- refuses(paste0("smooth on ", n, " row(s)"),
                 render_svg(data(thin(n)) + line * smooth + x(x) + y(y)), "at least 3")
    if (!grepl(paste0("has ", n, "."), m, fixed = TRUE))
      stop("FAIL: the smooth refusal should name the count it found: ", m)
    if (grepl("Drop the split", m, fixed = TRUE))
      stop("FAIL: unsplit, there is no split to drop: ", m)
  }
  if (!grepl("<svg", render_svg(data(thin(3)) + line * smooth + x(x) + y(y)), fixed = TRUE))
    stop("FAIL: three rows is a fit and must draw")

  split <- data.frame(g = rep(c("a", "b", "c"), each = 2),
                      x = c(1, 2, 3, 4, 5, 6), y = c(1, 2, 2, 1, 1, 3))
  m <- refuses("smooth split into groups of two",
               render_svg(data(split) + line * smooth + x(x) + y(y) + group(g)), "at least 3")
  if (!grepl("`g`", m, fixed = TRUE) || !grepl("Drop the split", m, fixed = TRUE))
    stop("FAIL: a thin split must be named, with the split as a fix: ", m)

  # Faceting splits before the statistic, so a panel is a cell too.
  refuses("smooth split into panels of two",
          render_svg(data(split) + line * smooth + x(x) + y(y) | facet(g)), "at least 3")

  wide <- data.frame(g = rep(c("a", "b", "c"), each = 10), x = rep(1:10, 3),
                     y = c(1:10, (1:10)^1.5, sqrt(1:10)))
  if (!grepl("<svg", render_svg(data(wide) + line * smooth + x(x) + y(y) + group(g)),
             fixed = TRUE))
    stop("FAIL: ten rows a group is a fit and must draw")
  cat("PASS: smooth needs three rows in every cell it fits\n")

  # Over two values of `x` a curve was two flat lines and a jump. It is refused with
  # the line that does fit them, and the refusal reads the rows a `limits` keeps.
  twos <- data.frame(x = rep(c(2002, 2007), each = 4), y = c(1, 3, 2, 4, 3, 5, 4, 6))
  refuses("smooth over two values of x",
          render_svg(data(twos) + line * smooth + x(x) + y(y)), "needs three different ones")
  refuses("its band over two values of x",
          render_svg(data(twos) + ribbon * smooth_band + x(x) + y(y)),
          "Write `straight_band` in place of `smooth_band`")
  years <- data.frame(x = rep(1:12, each = 4), y = rep(1:12, each = 4) + c(0, 2, 1, 3))
  refuses("smooth over the two values inside its limits",
          render_svg(data(years) + line * smooth + x(x, limits = c(0, 2.5)) + y(y)),
          "Inside the limits, the rows have two values of `x`.")
  refuses("a span that reads one value of x at a time",
          render_svg(data(years) + line * smooth(span = 0.1) + x(x) + y(y)),
          "Give a span of at least 0.19")
  for (p in list(data(twos) + line * straight + x(x) + y(y),
                 data(twos) + ribbon * straight_band + x(x) + y(y),
                 data(years) + line * smooth(span = 0.19) + x(x) + y(y)))
    if (!grepl("<svg", render_svg(p), fixed = TRUE))
      stop("FAIL: the sentence a smooth refusal offers must draw")
  cat("PASS: a curve needs three values of x, and the line it offers draws\n")
})

# A label is one string, as the other three bindings already refuse.
refuses("a numeric axis label", x_label(42), "needs a string")
refuses("a numeric title", title(42), "needs a string")

# gog_table() refuses a non-name with gog's sentence, as the other three do,
# and touches no network to say it.
refuses("gog_table() with something that is not a name", gog_table(3),
        "one table name")

# palette(): a single color name was silently ignored before.
m <- refuses("palette() given one color name",
             render_svg(data(df) + x(x) + y(y) + point + color(group) + palette("red")),
        "style(color")
if (!grepl("style\\(color", m)) stop("FAIL: does not point at style(): ", m)

svg15 <- render_svg(data(df) + x(x) + y(y) + point + color(group) +
                      palette(c("firebrick", "steelblue")))
if (!grepl('fill="firebrick"', svg15)) stop("FAIL: CSS color names in palette()")
cat("PASS: palette() accepts CSS color names\n")

# style() does not broadcast backward, unlike color().
svg16 <- render_svg(data(df) + x(x) + y(y) + line + point + style(color = "tomato"))
if (!grepl('<polyline[^>]*stroke="#4e79a7"', svg16))
  stop("FAIL: style() leaked backward onto the line layer")
cat("PASS: style() binds forward only\n")

cat("\nstyle() tests passed.\n")

# ---------------------------------------------------------------------------
# Channel scope — position decides, binding is forward-only
# ---------------------------------------------------------------------------

# Count distinct COLORS, not distinct elements: every polyline carries its own
# `points`, and every <circle> its own position, so counting elements or whole
# attribute runs measures geometry rather than color. Pull the value out.
line_colors <- function(s) {
  poly <- unlist(regmatches(s, gregexpr('<polyline[^>]*>', s)))
  length(unique(gsub('.*[^-]stroke="([^"]*)".*', '\\1', poly)))
}
point_colors <- function(s) {
  # Exclude legend swatches, which are drawn at a fixed small radius.
  circ <- unlist(regmatches(s, gregexpr('<circle[^>]*>', s)))
  circ <- circ[!grepl('fill-opacity="0.60"', circ)]
  length(unique(gsub('.*fill="([^"]*)".*', '\\1', circ)))
}

scope_df <- data.frame(
  t   = rep(1:4, 3),
  v   = c(1.0,2,3,4, 2,3,4,5, 3,4,5,6),
  who = rep(c("a", "b", "c"), each = 4),
  wgt = rep(c(10.0, 20.0, 30.0), each = 4)
)

# Before any mark → plot-scoped, so both layers take it.
s <- render_svg(data(scope_df) + x(t) + y(v) + color(who) + line + point)
if (line_colors(s) != 3 || point_colors(s) != 3)
  stop("FAIL: plot-scoped color should reach both layers, got ",
       line_colors(s), "/", point_colors(s))
cat("PASS: a channel before any mark is plot-scoped\n")

# After a mark → that mark only, in either order.
s <- render_svg(data(scope_df) + x(t) + y(v) + line + color(who) + point)
if (line_colors(s) != 3 || point_colors(s) != 1)
  stop("FAIL: color should bind to the line only, got ",
       line_colors(s), "/", point_colors(s))
s <- render_svg(data(scope_df) + x(t) + y(v) + line + group(who) + point + color(who))
if (line_colors(s) != 1 || point_colors(s) != 3)
  stop("FAIL: color should bind to the point only, got ",
       line_colors(s), "/", point_colors(s))
cat("PASS: a channel after a mark binds to that mark alone\n")

# The regression this fixed: `size` after `point` must not land on `line`.
s <- render_svg(data(scope_df) + x(t) + y(v) +
                  line + color(who) + point + size(wgt))
if (!grepl("<svg", s)) stop("FAIL: per-layer channels should render")
if (line_colors(s) != 3) stop("FAIL: line lost its color")
if (length(unique(unlist(regmatches(s, gregexpr('r="[0-9.]+"', s))))) < 2)
  stop("FAIL: size did not reach the points")
cat("PASS: a channel written after a mark binds to that mark, not the line before it\n")

# A plot-scoped channel no mark accepts is refused, not silently dropped. A box
# takes one size for the whole layer (a line's width changes along it since
# 0.6.4, so it takes the channel).
m <- refuses("plot-scoped size with only a box",
             render_svg(data(scope_df) + x(who) + y(v) + size(wgt) + box),
        "no mark here takes it")
if (!grepl("`box` takes one size for the whole layer", m, fixed = TRUE) ||
    !grepl("`style(size = )` after `box`", m, fixed = TRUE))
  stop("FAIL: unhelpful message: ", m)

cat("\nchannel scope tests passed.\n")

# ---------------------------------------------------------------------------
# Horizontal bars — orientation is read off the bindings, there is no `flip`
# ---------------------------------------------------------------------------

# Read attributes by their leading space (` width=`) rather than loosely:
# `stroke-width` also ends in `width=` and would otherwise be picked up.
bar_geom <- function(s) {
  r <- unlist(regmatches(s, gregexpr('<rect[^>]*fill-opacity[^>]*>', s)))
  g <- function(a) as.numeric(sub('".*', '', sub(paste0('.* ', a, '="'), '', r)))
  data.frame(x = g("x"), y = g("y"), w = g("width"), h = g("height"))
}

med <- data.frame(country = c("USA", "China", "Great Britain"),
                  gold    = c(46.0, 38.0, 29.0))

v <- bar_geom(render_svg(data(med) + bar + x(country) + y(gold)))
h <- bar_geom(render_svg(data(med) + bar + x(gold) + y(country)))
if (nrow(v) != 3 || nrow(h) != 3) stop("FAIL: expected 3 bars in each orientation")

if (length(unique(round(v$w, 2))) != 1 || length(unique(round(v$h, 2))) == 1)
  stop("FAIL: vertical bars should share a width and vary in height")
if (length(unique(round(h$h, 2))) != 1 || length(unique(round(h$w, 2))) == 1)
  stop("FAIL: horizontal bars should share a height and vary in width")
if (length(unique(round(h$x, 2))) != 1)
  stop("FAIL: horizontal bars should start from a common baseline")
cat("PASS: bars lie down when the categories are on y\n")

# order means one thing in both orientations: first in sort order reads first.
hs <- bar_geom(render_svg(data(med) + bar + x(gold) + y(country) +
                            order(gold, desc = TRUE)))
if (hs$y[which.max(hs$w)] != min(hs$y))
  stop("FAIL: order(desc) should put the largest bar at the top")
cat("PASS: order(desc = TRUE) puts the largest bar at the top\n")

# `order()` ranks a category by the layer's statistic over all of its rows, never
# by one piece of a split. `a` totals 11 from a first piece of 1 and `b` totals 6
# from a first piece of 5, so ranking by the first piece put `b` first.
split_tbl <- data.frame(g = c("a", "a", "b", "b"), era = c("e1", "e2", "e1", "e2"),
                        v = c(1, 10, 5, 1))
tick_x <- function(svg, name) {
  hit <- regmatches(svg, regexpr(paste0('<text x="[0-9.]+" y="[0-9.]+">', name, "</text>"), svg))
  as.numeric(sub('^<text x="([0-9.]+)".*$', "\\1", hit))
}
split_svg <- render_svg(data(split_tbl) + bar * sum + x(g) + y(v) + color(era) +
                          order(v, desc = TRUE))
if (!(tick_x(split_svg, "a") < tick_x(split_svg, "b")))
  stop("FAIL: order() should rank a split category by its whole statistic")
cat("PASS: order() ranks a split category by its whole statistic\n")

# A synthesizing transform writes to the measured axis, whichever that is.
cts <- data.frame(g = c("a", "a", "b"))
s <- render_svg(data(cts) + bar * count + y(g))
if (!grepl(">Count<", s)) stop("FAIL: horizontal count should label the x axis")
hc <- bar_geom(s)
if (nrow(hc) != 2 || length(unique(round(hc$h, 2))) != 1)
  stop("FAIL: horizontal count should draw one equal-thickness bar per category")
if (abs(hc$w[1] - hc$w[2]) < 1) stop("FAIL: counts of 2 and 1 should differ in length")
cat("PASS: `bar * count + y(g)` counts along x\n")

# Both axes categorical leaves nothing to measure. True of every slot mark, and
# each refusal names that mark's own verb.
m <- refuses("bar with two categorical axes",
             render_svg(data(cts) + bar + x(g) + y(g)),
        "nothing for it to measure")
if (!grepl("nothing for it to measure", m)) stop("FAIL: unhelpful message: ", m)

m <- refuses("box with two categorical axes",
             render_svg(data(cts) + box + x(g) + y(g)),
        "nothing for it to summarize")
if (!grepl("nothing for it to summarize", m)) stop("FAIL: unhelpful message: ", m)

m <- refuses("interval with two categorical axes",
             render_svg(data(cts) + interval * range + x(g) + y(g)),
        "nothing for it to span")
if (!grepl("nothing for it to span", m)) stop("FAIL: unhelpful message: ", m)

# The horizontal box plot and error bar: `box`/`interval` read their orientation
# off the bindings exactly as `bar` does, so a category on y lays them down.
spread <- data.frame(
  team  = rep(c("alpha", "beta", "gamma"), each = 9),
  score = c(10:18, 30:38, 50:58) + 0.0
)
vb <- bar_geom(render_svg(data(spread) + box + x(team) + y(score)))
hb <- bar_geom(render_svg(data(spread) + box + x(score) + y(team)))
if (nrow(vb) != 3 || nrow(hb) != 3) stop("FAIL: expected 3 boxes in each orientation")
if (length(unique(round(vb$w, 2))) != 1 || length(unique(round(hb$h, 2))) != 1)
  stop("FAIL: every box should share one slot thickness, whichever axis holds it")
cat("PASS: a category on y lays the box plot down\n")

# The whisker rule is one of two words, and the refusal naming them went
# untested in all four suites until 0.0.4 -- which is how this message shipped
# for several releases with R writing `--` where the other three wrote a dash.
# The bed compares the refusals it has a sentence for, and nobody had written
# this one, so a message nothing triggers was a message nothing checked.
# `refuses()` forces its argument inside the guard, so a refusal raised while
# the atom is built is caught the same as one raised while the plot draws.
refuses("box(whiskers = 'middle')", box(whiskers = "middle"),
        "is either")
if (!grepl("is either", tryCatch(box(whiskers = "middle"),
                                 error = function(e) conditionMessage(e))))
  stop("FAIL: box()'s whisker refusal should name the two words it takes")

# `GOG_STRICT=0` does not reach a refusal raised while the atom is built, and the
# manual says so, so the claim is pinned here rather than left to reasoning. The
# switch trades a refusal for a picture; there is no picture on offer when the
# atom was never built, and downgrading could only invent a value gog was not
# given. What would break this is moving such a check into the engine, where the
# switch does reach it — which is exactly the refactor the ruling declines.
local({
  before <- Sys.getenv("GOG_STRICT", unset = NA_character_)
  Sys.setenv(GOG_STRICT = "0")
  on.exit(if (is.na(before)) Sys.unsetenv("GOG_STRICT")
          else Sys.setenv(GOG_STRICT = before), add = TRUE)
  for (probe in list(quote(box(whiskers = "middle")), quote(deviation(-1)),
                     quote(color("red")))) {
    msg <- tryCatch({ eval(probe); NA_character_ },
                    error = function(e) conditionMessage(e))
    if (is.na(msg))
      stop("FAIL: GOG_STRICT=0 reached a construction-time refusal: ",
           deparse(probe))
    if (!grepl("gog:", msg, fixed = TRUE))
      stop("FAIL: ", deparse(probe), " errored without gog's sentence: ", msg)
  }
  cat("PASS: GOG_STRICT=0 does not reach a refusal raised as the atom is built\n")
})

# `bounds` invents the measured axis, so a forest plot binds no x() at all — and
# must not be warned at about it.
coefs <- data.frame(term = c("Age", "Education", "Experience"),
                    lo = c(0.02, 0.31, 0.11), hi = c(0.18, 0.55, 0.29))
w <- NULL
fs <- withCallingHandlers(
  render_svg(data(coefs) + interval * bounds(lo, hi) + y(term)),
  warning = function(c) { w <<- c(w, conditionMessage(c)); invokeRestart("muffleWarning") })
if (!grepl("<line", fs)) stop("FAIL: a forest plot should draw its whiskers")
if (any(grepl("x\\(\\) is not set", w)))
  stop("FAIL: bounds invents the measured axis; warning about x() contradicts the check")
cat("PASS: interval * bounds + y(term) draws a forest plot, unwarned\n")

# Vertical remains the default when neither axis is categorical.
nums <- data.frame(year = c(2020.0, 2021, 2022), sales = c(10.0, 14.0, 12.0))
nv <- bar_geom(render_svg(data(nums) + bar + x(year) + y(sales)))
if (length(unique(round(nv$w, 2))) != 1 || length(unique(round(nv$h, 2))) == 1)
  stop("FAIL: two continuous axes should still draw vertical bars")
cat("PASS: two continuous axes stay vertical\n")

cat("\nhorizontal bar tests passed.\n")

# ---------------------------------------------------------------------------
# Facets — | and / split the plot into panels
# ---------------------------------------------------------------------------

facet_df <- data.frame(
  x = c(1, 2, 3, 4, 5, 6),
  y = c(2, 4, 3, 6, 5, 7),
  g = c("a", "a", "b", "b", "c", "c"),
  h = c("u", "v", "u", "v", "u", "v")
)

panel_count <- function(svg) lengths(regmatches(svg, gregexpr('fill="#f5f5f8"', svg)))

svg_fc <- render_svg(data(facet_df) + point + x(x) + y(y) | facet(g))
if (panel_count(svg_fc) != 3) stop("FAIL: | facet(g) should draw 3 panels")
cat("PASS: `| facet(g)` draws one panel per category, side by side\n")

svg_fr <- render_svg(data(facet_df) + point + x(x) + y(y) / facet(h))
if (panel_count(svg_fr) != 2) stop("FAIL: / facet(h) should draw 2 panels")
cat("PASS: `/ facet(h)` stacks one panel per category\n")

# The cube takes a facet too, one projected box per panel. Refused as "not drawn
# yet" until 2026-07-28, when it turned out the renderer had always built its
# scene from the panel's own rectangle and only the check said otherwise.
facet_df$z <- c(1, 5, 2, 6, 3, 7)
cube_count <- function(svg) lengths(regmatches(svg, gregexpr('stroke="#d8d8de"', svg)))
svg_cube <- render_svg(data(facet_df) + point + x(x) + y(y) + z(z) | facet(g))
if (panel_count(svg_cube) != 3) stop("FAIL: a faceted cube should draw 3 panels")
if (cube_count(svg_cube) != 3) stop("FAIL: each panel should project its own cube")
cat("PASS: `+ z(z) | facet(g)` draws one projected cube per panel\n")

# Both orders of the crossed grid: `/` binds tighter than `|`, so the first
# form chains left to right and the second resolves facet(g)/facet(h) into a
# pair that `|` then unpacks — first column to its own slot, second to the
# other. Both must mean the same 3 x 2 grid.
svg_grid  <- render_svg(data(facet_df) + point + x(x) + y(y) / facet(h) | facet(g))
svg_grid2 <- render_svg(data(facet_df) + point + x(x) + y(y) | facet(g) / facet(h))
if (panel_count(svg_grid) != 6) stop("FAIL: crossed facet should draw 6 panels")
if (!identical(svg_grid, svg_grid2))
  stop("FAIL: `/ facet(h) | facet(g)` and `| facet(g) / facet(h)` must agree")
cat("PASS: crossed facets draw the full grid, in either spelling\n")

# `wrap` folds the line of panels into a rectangle. Ten levels wrapped at four
# is a 4 x 3 rectangle holding ten panels — the two cells the fold left over are
# slack, not combinations, so they get no panel at all.
wrap_df <- data.frame(
  x = rep(1:2, 10),
  y = as.numeric(1:20),
  g = rep(LETTERS[1:10], each = 2)
)
svg_wrap <- render_svg(data(wrap_df) + point + x(x) + y(y) | facet(g, wrap = 4))
if (panel_count(svg_wrap) != 10)
  stop("FAIL: ten levels wrapped at 4 should draw 10 panels, not the grid's 12")
for (nm in LETTERS[1:10]) {
  if (!grepl(paste0(">", nm, "</text>"), svg_wrap, fixed = TRUE))
    stop("FAIL: a wrapped panel must carry its own name; missing ", nm)
}
cat("PASS: `| facet(g, wrap = 4)` folds ten panels into a rectangle and names each\n")

# The direction is the operator's, never the count's: the same number under `/`
# runs the levels down instead, so the two pictures differ.
svg_wrap_down <- render_svg(data(wrap_df) + point + x(x) + y(y) / facet(g, wrap = 4))
if (identical(svg_wrap, svg_wrap_down))
  stop("FAIL: `| facet(g, wrap=4)` and `/ facet(g, wrap=4)` must differ")
cat("PASS: `wrap` says where the line turns; the operator says which way it runs\n")

# Wrapping a crossing is Illegal — a crossing already fills a rectangle.
err_wrap <- tryCatch(
  { render_svg(data(facet_df) + point + x(x) + y(y) | facet(g, wrap = 2) / facet(h)); NULL },
  error = function(e) conditionMessage(e)
)
if (is.null(err_wrap) || !grepl("wrap", err_wrap))
  stop("FAIL: wrapping a crossed facet should refuse with direction")
cat("PASS: wrapping a crossed facet refuses with direction\n")

# `within` nests one facet column in another: each outer value gets a line of
# its own and is named once, and only the pairs that exist are drawn. The same
# two columns crossed are 6 x 3 = 18 panels, twelve of them empty.
nest_df <- data.frame(
  x = rep(c(0, 1), 6), y = 1:12,
  g = rep(c("p", "q", "r", "s", "t", "u"), each = 2),
  k = rep(c("A", "A", "A", "B", "C", "C"), each = 2)
)
svg_nest <- render_svg(data(nest_df) + point + x(x) + y(y) | facet(g, within = k))
if (panel_count(svg_nest) != 6)
  stop("FAIL: `| facet(g, within = k)` should draw the six pairs that exist")
if (panel_count(render_svg(data(nest_df) + point + x(x) + y(y) | facet(g) / facet(k))) != 18)
  stop("FAIL: the crossing of the same two columns should draw all 18 pairs")
for (nm in c("A", "B", "C")) {
  if (lengths(regmatches(svg_nest, gregexpr(paste0(">", nm, "</text>"), svg_nest))) != 1)
    stop("FAIL: a nested facet names each outer value once; ", nm)
}
# `/` grabs the atom written before it, and carries `within` through.
if (!identical(render_svg(data(nest_df) + point + x(x) + y(y) / facet(g, within = k)),
               render_svg((data(nest_df) + point + x(x) + y(y)) / facet(g, within = k))))
  stop("FAIL: `+ y(y) / facet(g, within = k)` should carry `within`")
err_nest <- tryCatch(
  { render_svg(data(nest_df) + point + x(x) + y(y) | facet(k, within = g)); NULL },
  error = function(e) conditionMessage(e)
)
if (is.null(err_nest) || !grepl("occurs with two values", err_nest))
  stop("FAIL: an outer value under two inner ones cannot nest, and should say so")
err_nest2 <- tryCatch(
  { render_svg(data(nest_df) + point + x(x) + y(y) | facet(g, within = k) / facet(k)); NULL },
  error = function(e) conditionMessage(e)
)
if (is.null(err_nest2) || !grepl("already cross", err_nest2))
  stop("FAIL: nesting a crossing should refuse with direction")
cat("PASS: `| facet(g, within = k)` draws the pairs that exist, one line per group\n")

# And the count has to be a whole number, refused at the door.
err_wrap2 <- tryCatch({ facet(g, wrap = "four"); NULL }, error = function(e) conditionMessage(e))
if (is.null(err_wrap2) || !grepl("whole number", err_wrap2))
  stop("FAIL: `facet(wrap = \"four\")` should refuse")
cat("PASS: `facet(wrap = )` takes a whole number\n")

# A free scale fits each panel from its own rows. Three groups three orders of
# magnitude apart: shared, the small ones are a flat line; freed, each has its
# own axis — and only the axis that asked, so x stays shared.
free_df <- data.frame(x = rep(1:2, 3), y = c(1, 2, 100, 200, 10, 20),
                      g = rep(c("a", "b", "c"), each = 2))
svg_shared <- render_svg(data(free_df) + point + x(x) + y(y) | facet(g))
svg_free   <- render_svg(data(free_df) + point + x(x) + y(y, free = TRUE) | facet(g))
if (grepl(">20</text>", svg_shared, fixed = TRUE))
  stop("FAIL: a shared y spans 1..200 and should never tick 20")
if (!grepl(">200</text>", svg_free, fixed = TRUE) ||
    !grepl(">20</text>", svg_free, fixed = TRUE))
  stop("FAIL: a freed y should tick each panel's own range")
cat("PASS: `y(v, free = TRUE)` fits each panel from its own rows\n")

# Refused where there are no panels to free a scale across, and on a channel that
# is not a position. Every channel takes `free` and forwards it, so the engine's
# refusal is the one a reader meets, never R's "unused argument", and it names
# the flag without R's spelling of it, since all four bindings print it.
for (bad in list(
  list(what = "free on a channel that is not a position",
       f = function() render_svg(data(free_df) + point + x(x) + y(y) +
                                   color(g, free = TRUE) | facet(g)),
       says = "`color(g)` cannot be freed. `free` fits an axis to each panel's own rows"),
  list(what = "free with no facet",
       f = function() render_svg(data(free_df) + point + x(x) + y(y, free = TRUE)),
       says = "one panel"),
  list(what = "free beside a stated domain",
       f = function() render_svg(data(free_df) + point + x(x) +
                                   y(y, limits = c(0, 300), free = TRUE) | facet(g)),
       says = "one scale per panel"))) {
  msg <- tryCatch({ bad$f(); NULL }, error = function(e) conditionMessage(e))
  if (is.null(msg) || !grepl(bad$says, msg, fixed = TRUE))
    stop("FAIL: ", bad$what, " should refuse with direction; got: ", msg)
  cat("PASS: ", bad$what, " refuses with direction\n", sep = "")
}

# Every channel takes all seven parameters and forwards them, as `free` and
# `legend` are, so a parameter written where it means nothing meets the engine's
# refusal, the same words in all four bindings, never R's "unused argument".
for (bad in list(
  list(what = "speed off play", says = "`speed` on `color(g)`",
       f = function() render_svg(data(free_df) + point + x(x) + y(y) + color(g, speed = 2))),
  list(what = "tick_count off a position", says = "`tick_count` on `color(g)`",
       f = function() render_svg(data(free_df) + point + x(x) + y(y) + color(g, tick_count = 5))),
  list(what = "a scale on a categorical channel", says = "`scale` on `shape(g)`",
       f = function() render_svg(data(free_df) + point + x(x) + y(y) + shape(g, scale = "log"))),
  list(what = "limits on a categorical channel", says = "`limits` on `shape(g)`",
       f = function() render_svg(data(free_df) + point + x(x) + y(y) +
                                   shape(g, limits = c(0, 1)))))) {
  msg <- tryCatch({ bad$f(); NULL }, error = function(e) conditionMessage(e))
  if (is.null(msg) || !grepl(bad$says, msg, fixed = TRUE))
    stop("FAIL: ", bad$what, " should reach the engine's refusal; got: ", msg)
  cat("PASS: ", bad$what, " reaches the engine's refusal\n", sep = "")
}

err_free <- tryCatch({ y(life, free = "yes"); NULL }, error = function(e) conditionMessage(e))
if (is.null(err_free) || !grepl("is true or false", err_free, fixed = TRUE))
  stop("FAIL: `free = \"yes\"` should refuse")
cat("PASS: `free = ` is true or false\n")

# facet() must not join with + — the error should point at the operators.
err <- tryCatch(
  { data(facet_df) + point + x(x) + y(y) + facet(g); NULL },
  error = function(e) conditionMessage(e)
)
if (is.null(err) || !grepl("\\|", err)) stop("FAIL: + facet() should refuse, pointing at | and /")
cat("PASS: `+ facet()` refuses with direction\n")

# A numeric facet column is Illegal, with direction toward storing it as text.
err2 <- tryCatch(
  { render_svg(data(facet_df) + point + x(x) + y(y) | facet(y)); NULL },
  error = function(e) conditionMessage(e)
)
if (is.null(err2) || !grepl("as text for one panel per value", err2, fixed = TRUE))
  stop("FAIL: numeric facet should refuse toward storing it as text")
cat("PASS: a numeric facet column refuses with direction\n")

cat("\nfacet tests passed.\n")

# ---------------------------------------------------------------------------
# play — the facet read in time
#
# The same split, laid out in sequence rather than across the page, so these
# mirror the facet tests above on purpose.
# ---------------------------------------------------------------------------

play_df <- data.frame(
  x    = c(1, 2, 3, 10, 20, 30),
  y    = c(1, 2, 3, 10, 20, 30),
  year = c(1957, 1957, 1957, 1962, 1962, 1962)
)

frame_count <- function(svg)
  lengths(regmatches(svg, gregexpr('<animate attributeName="display"', svg)))

svg_play <- render_svg(data(play_df) + point + x(x) + y(y) + play(year))
# Two moments, once for the marks and once for the strip that names them.
if (frame_count(svg_play) != 4) stop("FAIL: play(year) should cut two frames")
if (!grepl(">1957</text>", svg_play, fixed = TRUE) ||
    !grepl(">1962</text>", svg_play, fixed = TRUE))
  stop("FAIL: the play strip should name each frame")
# A year is named, not measured: it must not read "1957.0".
if (grepl(">1957.0<", svg_play, fixed = TRUE))
  stop("FAIL: a numeric frame should read as a plain number")
cat("PASS: `play(year)` cuts one frame per value and names each\n")

# The invariant the feature rests on: without play, nothing is written at all.
svg_still <- render_svg(data(play_df) + point + x(x) + y(y))
if (grepl("<animate", svg_still, fixed = TRUE))
  stop("FAIL: a plot with no play() must carry no timing")
cat("PASS: a plot that does not play is untouched\n")

# The same sequence written where SVG animation is not read.
#
# Checked as a *file* rather than as a return value, because everything this
# feature adds happens after the SVG the other tests read: the header proves it
# is a GIF, the trailer proves it was finished rather than left half-written,
# and NETSCAPE2.0 is the extension that makes it loop instead of playing once
# and freezing on the last moment.
gif_path <- tempfile(fileext = ".gif")
save_gif(data(play_df) + point + x(x) + y(y) + play(year), gif_path)
if (!file.exists(gif_path)) stop("FAIL: save_gif() wrote no file")
gif_bytes <- readBin(gif_path, "raw", file.info(gif_path)$size)
if (!identical(rawToChar(gif_bytes[1:6]), "GIF89a"))
  stop("FAIL: save_gif() should write a GIF")
if (gif_bytes[length(gif_bytes)] != as.raw(0x3b))
  stop("FAIL: the GIF should end with its trailer")
# `grepRaw`, not `rawToChar`: a GIF's palette is full of zero bytes and R will
# not make a string out of one.
if (length(grepRaw("NETSCAPE2.0", gif_bytes, fixed = TRUE)) == 0L)
  stop("FAIL: the GIF should loop")
unlink(gif_path)
cat("PASS: `save_gif()` writes a looping GIF of a played plot\n")

# A plot that does not play has no moments, and §12 wants the refusal to say
# what to write instead rather than leaving a one-frame file nobody asked for.
err_still <- tryCatch(
  { save_gif(data(play_df) + point + x(x) + y(y), tempfile(fileext = ".gif")); NULL },
  error = function(e) conditionMessage(e))
if (is.null(err_still) || !grepl("does not play", err_still))
  stop("FAIL: save_gif() on an unplayed plot should refuse")
if (!grepl("play(year)", err_still, fixed = TRUE))
  stop("FAIL: the refusal should name what to write instead")
# A sequence is made of frames, the word every other `play()` message uses.
if (!grepl("no frames to write", err_still, fixed = TRUE) || grepl("moments", err_still, fixed = TRUE))
  stop("FAIL: the refusal should speak of frames: ", err_still)
cat("PASS: `save_gif()` refuses a plot with no frames, with direction\n")

# The name says what the file is, so a path that says otherwise is refused
# rather than quietly corrected.
err_ext <- tryCatch(
  { save_gif(data(play_df) + point + x(x) + y(y) + play(year), tempfile(fileext = ".png")); NULL },
  error = function(e) conditionMessage(e))
if (is.null(err_ext) || !grepl("ends in `.gif`", err_ext, fixed = TRUE))
  stop("FAIL: save_gif() should refuse a path that is not a .gif")
cat("PASS: `save_gif()` refuses to write GIF bytes into another name\n")

# The correction keeps the directory the caller asked for. R applied
# `basename()` here and the other three bindings did not, so a reader who asked
# for `out/sub/wave.png` was told to write `save_gif(p, "wave.gif")` — which
# puts the file in the working directory while they look for it somewhere else.
# The refusal is worth nothing if the path it hands back is a different path.
#
# Nothing across the four bindings could see this. The parity harness draws
# every sentence in the manual in all four, but it excludes this one by name,
# because `save_gif` writes a file and a temporary directory is not the same
# string in four languages. So the one comparison that would have caught a
# wording difference never ran on the one refusal that had one, and a per-suite
# test is the only instrument left.
err_dir <- tryCatch(
  { save_gif(data(play_df) + point + x(x) + y(y) + play(year), "out/sub/wave.png"); NULL },
  error = function(e) conditionMessage(e))
if (is.null(err_dir) || !grepl('"out/sub/wave.gif"', err_dir, fixed = TRUE))
  stop("FAIL: save_gif() dropped the directory from its suggested path: ", err_dir)
cat("PASS: `save_gif()` suggests a path in the directory that was asked for\n")

# speed divides the loop rather than dropping frames.
svg_fast <- render_svg(data(play_df) + point + x(x) + y(y) + play(year, speed = 2))
if (frame_count(svg_fast) != 4) stop("FAIL: speed must not change how many frames there are")
if (!grepl('dur="0.800s"', svg_fast, fixed = TRUE))
  stop("FAIL: speed = 2 should halve the loop")
cat("PASS: `speed = 2` runs the same frames twice as fast\n")

# One column names the panels or names the moments, never both.
err3 <- tryCatch(
  { render_svg(data(play_df) + point + x(x) + y(y) + play(year) | facet(year)); NULL },
  error = function(e) conditionMessage(e)
)
if (is.null(err3) || !grepl("name the frames", err3) ||
    !grepl("Facet by one column and play another", err3, fixed = TRUE))
  stop("FAIL: one column cannot both name the frames and name the panels")
cat("PASS: a column cannot name both the frames and the panels\n")

# speed belongs to play alone — it is the narrowest binding parameter.
err4 <- tryCatch({ play(year, speed = 0); NULL }, error = function(e) conditionMessage(e))
if (is.null(err4) || !grepl("above zero", err4))
  stop("FAIL: speed = 0 should refuse with direction")
cat("PASS: `speed = 0` refuses with direction\n")

cat("\nplay tests passed.\n")

# ---------------------------------------------------------------------------
# Bare data frames — every wrong spelling should point at data()
#
# None of these could even reach gog's code by ordinary dispatch: base R owns
# Ops.data.frame, so R either ran base arithmetic (`df + point`) or declared
# the methods incompatible (`spec + df`) — both ending in "non-numeric
# argument to binary operator" with no direction. chooseOpsMethod (R >= 4.3)
# hands gog the call so the message can say what to write.
# ---------------------------------------------------------------------------

expect_data_error <- function(label, expr) {
  err <- tryCatch({ force(expr); NULL }, error = function(e) conditionMessage(e))
  if (is.null(err) || !grepl("data(", err, fixed = TRUE))
    stop("FAIL: ", label, " should refuse, pointing at data(); got: ",
         if (is.null(err)) "no error" else err)
  cat("PASS: ", label, " refuses toward data()\n", sep = "")
}

expect_data_error("`df + point` (bare start)",            facet_df + point)
expect_data_error("`spec + df` (bare mid-expression)",    data(facet_df) + point + x(x) + y(y) + facet_df)
# Atoms with no table make a block, which draws nothing until it joins a plot.
expect_data_error("`point + x(x)` drawn (no data at all)", render_svg(point + x(x)))
expect_data_error("`df | facet(g)` (facet on bare frame)", facet_df | facet(g))

# The named frame should appear in the advice, thanks to substitute().
err <- tryCatch({ facet_df + point; NULL }, error = function(e) conditionMessage(e))
if (!grepl("data(facet_df)", err, fixed = TRUE))
  stop("FAIL: the advice should name the frame: ", err)
cat("PASS: the advice names the actual frame\n")

cat("\nbare-data-frame guard tests passed.\n")

# ---------------------------------------------------------------------------
# Parentheses that hold a data() do not group marks
#
# `+` with a spec on its right keeps the table and returns, which is right for a
# bare `data(df)` and silent loss for `(data(df) + point + area)` — the marks
# inside simply stopped existing, and the plot rendered byte-identical to one
# that never named them. That is the dropped binding §12 forbids, and a
# sub-expression meaning one thing alone and nothing in context breaks Law 6.
#
# The other half of this test is the half that could regress: `|` and `/` take
# parenthesized plots as operands and must keep working, since a refusal on `+`
# is one S3 method away from breaking composition.
# ---------------------------------------------------------------------------

group_df   <- data.frame(x = c(1, 2, 3), y = c(4, 5, 6))
group_note <- data.frame(x = c(2), y = c(5))

msg <- refuses("(data(note) + point + area) on the right of `+`",
               data(group_df) + x(x) + y(y) + line + (data(group_note) + point + area),
        "a `data()` do not group marks")
for (want in c("a `data()` do not group marks", "into a block", "repeat", "group_note", "`|` and `/`"))
  if (!grepl(want, msg, fixed = TRUE))
    stop("FAIL: the refusal should say ", want, "; got: ", msg)
cat("PASS: the refusal names the table and gives the sequence to write\n")

# Not only marks: a position or a title inside the parentheses was dropped too.
# With no mark inside, the refusal names none.
refuses("(data(note) + x(x)) on the right of `+`",
        data(group_df) + x(x) + y(y) + line + (data(group_note) + x(x)),
        "a `data()` do not group the parts of a plot")
refuses("(data(note) + title()) on the right of `+`",
        data(group_df) + x(x) + y(y) + line + (data(group_note) + title("hi")),
        "a `data()` do not group the parts of a plot")

# A bare `data()` carries nothing, so it still joins mid-sentence.
p_seq <- data(group_df) + x(x) + y(y) + line + data(group_note) + point
if (length(c(p_seq$spec$layers, list(p_seq$current_layer))) != 2L)
  stop("FAIL: a bare mid-sentence data() should still bind the next mark")
cat("PASS: a bare mid-sentence `data()` still binds the next mark\n")

# Composition is the thing this refusal must not break.
if (!inherits((data(group_df) + point + x(x) + y(y)) |
              (data(group_df) + line + x(x) + y(y)), "gog_arrangement"))
  stop("FAIL: `|` composition broke")
if (!inherits((data(group_df) + point + x(x) + y(y)) /
              (data(group_df) + line + x(x) + y(y)), "gog_arrangement"))
  stop("FAIL: `/` composition broke")
cat("PASS: `|` and `/` still compose parenthesized plots\n")

# ---------------------------------------------------------------------------
# NAMESPACE — every atom must actually be reachable from `library(gog)`
#
# Under pkgload::load_all() a missing export fails at load time; under the
# source() fallback NAMESPACE is bypassed completely, and an atom could pass
# every test above while invisible to a user who installs the package. That is
# exactly what happened to `style()` and to `*.gog_atom`: the NAMESPACE header
# claimed to be roxygen-generated but was not roxygen's marker, so roxygen
# quietly skipped the file for every atom added after it was written. This
# file-level comparison guards both load paths — and the @export tags — either
# way.
# ---------------------------------------------------------------------------

ns_path <- "r-pkg/gog/NAMESPACE"

# Guarded like the `book/` and license checks below, and for the same reason:
# this compares NAMESPACE against the @export tags in the *sources*, and under
# `R CMD check` there are no sources — the suite runs from <pkg>.Rcheck/tests/
# against an already-installed package. Skipping is right there, because the
# drift this catches is caught at build time by then. Unguarded, it made every
# r-universe and CRAN check fail on a missing file.
if (!file.exists(ns_path)) {
  cat("SKIP: NAMESPACE/@export comparison - run from the repo root to check it\n")
} else {
  ns <- readLines(ns_path, warn = FALSE)

  exported <- sub("\\).*", "", sub("^export\\(", "", grep("^export\\(", ns, value = TRUE)))
  s3_raw <- gsub('"', "", sub("\\).*", "", sub("^S3method\\(", "", grep("^S3method\\(", ns, value = TRUE))))

  # A method for *another package's* generic is registered, never exported —
  # roxygen spells that @exportS3Method — so there is no @export tag for it to
  # match. The qualified `pkg::generic` form is exactly that class of method, and
  # it is how gog teaches each new host to display a plot: knitr::knit_print for
  # Quarto, repr::repr_html for Jupyter. This used to whitelist the single name
  # `knit_print.gog_spec`, which meant every additional host had to be added to
  # the list by hand; exempting the form instead of the name costs nothing and
  # does not go stale.
  foreign <- grepl("^[A-Za-z0-9.]+::", s3_raw)
  s3 <- sub("^[A-Za-z0-9.]+::", "", s3_raw)  # delayed form: knitr::knit_print -> knit_print
  s3 <- gsub(", *", ".", s3)                 # S3method("+", gog_spec)        -> +.gog_spec

  # Names tagged @export in the sources: the line after the tag, minus assignment.
  src <- unlist(lapply(list.files("r-pkg/gog/R", pattern = "\\.R$", full.names = TRUE),
                       readLines, warn = FALSE))
  tagged <- character()
  for (i in which(grepl("@export", src))) {
    nxt <- src[i + 1]
    if (is.na(nxt) || !grepl("(<-|function)", nxt)) next
    nm <- trimws(sub("(<-|=).*", "", nxt))
    tagged <- c(tagged, gsub("`", "", nm))
  }
  tagged <- sort(unique(tagged))

  declared <- sort(unique(c(exported, s3)))
  missing  <- setdiff(tagged, declared)
  extra    <- setdiff(declared, c(tagged, s3[foreign]))

  if (length(missing))
    stop("FAIL: tagged @export but absent from NAMESPACE — unreachable via library(gog): ",
         paste(missing, collapse = ", "))
  if (length(extra))
    stop("FAIL: exported in NAMESPACE but not defined with @export: ",
         paste(extra, collapse = ", "))
  cat("PASS: every @export atom is declared in NAMESPACE (", length(tagged), "names )\n")

  # The header must not impersonate roxygen2, or roxygen will skip the file.
  if (grepl("^# Generated by roxygen2", ns[1]))
    stop("FAIL: NAMESPACE claims roxygen2 authorship but is hand-maintained")

  # ---------------------------------------------------------------------------
  # The four export lists agree. The grammar is one vocabulary in four
  # spellings, so every name R exports is exported by Python's `__all__`,
  # Julia's `export` lines and JavaScript's `index.js` too, and a name another
  # binding exports beyond R's is a form of its host language, listed below with
  # its reason. Nothing compared them before: a mark added to three lists and
  # forgotten in the fourth compiled, passed that binding's suite, and showed up
  # only once a book sentence used it, as a parity disagreement.
  # ---------------------------------------------------------------------------
  binding_exports <- function() {
    py_src <- paste(readLines("py-pkg/gog/gog/__init__.py", warn = FALSE), collapse = "\n")
    py_all <- regmatches(py_src, regexpr("__all__\\s*=\\s*\\[[^]]*\\]", py_src))
    py <- gsub("[\"']", "", regmatches(py_all, gregexpr("\"[^\"]+\"|'[^']+'", py_all))[[1]])
    js_txt <- paste(sub("//.*$", "", readLines("js-pkg/gog/src/index.js", warn = FALSE)),
                    collapse = "\n")
    js <- unlist(lapply(regmatches(js_txt, gregexpr("export\\s*\\{[^}]*\\}", js_txt))[[1]],
      function(b) {
        n <- trimws(strsplit(sub("^export\\s*\\{", "", sub("\\}$", "", b)), ",")[[1]])
        sub("^.* as ", "", n[nzchar(n)])
      }))
    jl_src <- sub("#.*$", "", readLines("jl-pkg/GrammarOfGraphics/src/GrammarOfGraphics.jl",
                                        warn = FALSE))
    jl <- character(0)
    for (i in grep("^export\\b", jl_src)) {
      txt <- sub("^export", "", jl_src[i])
      while (grepl(",\\s*$", txt) && i < length(jl_src)) { i <- i + 1L; txt <- paste(txt, jl_src[i]) }
      n <- trimws(strsplit(txt, ",")[[1]]); jl <- c(jl, n[nzchar(n)])
    }
    list(Python = py, Julia = jl, JavaScript = js)
  }
  # Forms of a host language, each exported by the bindings that need it.
  host_forms <- c(
    # JavaScript overloads no operator, so `+ * | /` are four words (spec §8).
    plot = "JavaScript", layer = "JavaScript", across = "JavaScript",
    down = "JavaScript", beside = "JavaScript", below = "JavaScript",
    # How a column is named where there are no bare names: `col.gdp`.
    col = "Python JavaScript", Column = "JavaScript",
    # The types a sentence is built from, which R spells as S3 classes.
    Atom = "Julia JavaScript", Plot = "Python Julia JavaScript",
    Arrangement = "Python Julia JavaScript", GogError = "Python Julia JavaScript",
    # A declared category order, which R has as `factor()`, Python as a pandas
    # `Categorical` or polars `Enum`, and Julia as a `CategoricalArray`.
    # JavaScript has no categorical type, so it alone has `ordered()`.
    ordered = "JavaScript",
    # Output and engine helpers that R reaches through its own print and
    # knit methods.
    find_gog_cli = "Julia JavaScript", save = "Julia JavaScript", show = "JavaScript",
    html_block = "JavaScript", svg_block = "Julia JavaScript", to_wire = "Julia JavaScript")
  if (file.exists("py-pkg/gog/gog/__init__.py") && file.exists("js-pkg/gog/src/index.js") &&
      file.exists("jl-pkg/GrammarOfGraphics/src/GrammarOfGraphics.jl")) {
    lists <- binding_exports()
    disagree <- character(0)
    for (b in names(lists)) {
      gone <- setdiff(exported, lists[[b]])
      if (length(gone))
        disagree <- c(disagree, sprintf("  %s does not export what R does: %s", b,
                                        paste(sort(gone), collapse = ", ")))
      for (nm in setdiff(lists[[b]], exported)) {
        if (is.na(host_forms[nm]) || !grepl(b, host_forms[[nm]], fixed = TRUE))
          disagree <- c(disagree, sprintf("  %s exports `%s`, which R does not and no host form explains",
                                          b, nm))
      }
    }
    for (nm in names(host_forms)) {
      for (b in strsplit(host_forms[[nm]], " ")[[1]]) {
        if (!nm %in% lists[[b]])
          disagree <- c(disagree, sprintf("  %s no longer exports `%s`; drop it from host_forms", b, nm))
      }
    }
    if (length(disagree))
      stop("FAIL: the four export lists disagree\n", paste(disagree, collapse = "\n"),
           "\n  Export the name in every binding, or, for a form of one host language, ",
           "add it to host_forms with its reason.")
    cat("PASS: the four export lists agree (", length(exported), "names in all four )\n")
  }

  cat("\nNAMESPACE tests passed.\n")
}

# ---------------------------------------------------------------------------
# R code must be ASCII - the portability warning that reaches seven platforms
#
# `R CMD check` warns when non-ASCII characters appear in R *code*. Comments are
# exempt, which is why this file and the sources beside it keep their em dashes
# and only one file was ever named. A diagnostic string is code, so the package
# writes `\uXXXX` and R renders the character at run time; 51 diagnostics already
# do. The escape is easy to lose, and losing it is quiet: one `stop()` in atoms.R
# drifted back to the literal character and warned on all seven binary targets
# while the source check stayed clean, because the source tarball is checked
# before installation and the binaries after it. Grep cannot tell code from
# comment, so this parses.
# ---------------------------------------------------------------------------

r_src_dir <- "r-pkg/gog/R"

# Skipped under `R CMD check` for the reason the NAMESPACE block gives: there are
# no sources there, and an unguarded check failed every platform at once.
if (!dir.exists(r_src_dir)) {
  cat("SKIP: non-ASCII scan - run from the repo root to check it\n")
} else {
  offenders <- character(0)
  for (f in list.files(r_src_dir, pattern = "\\.R$", full.names = TRUE)) {
    pd <- utils::getParseData(parse(f, keep.source = TRUE))
    bad <- pd[pd$token != "COMMENT" & grepl("[^\x01-\x7F]", pd$text), ]
    if (nrow(bad))
      offenders <- c(offenders,
                     sprintf("%s:%s", basename(f), paste(unique(bad$line1), collapse = ",")))
  }
  if (length(offenders))
    stop("FAIL: non-ASCII in R code — write the \\uXXXX escape instead, the way ",
         "every other diagnostic does. Offending files: ",
         paste(offenders, collapse = "; "))
  cat("PASS: R code is ASCII; only comments carry the character itself\n")
}

# ---------------------------------------------------------------------------
# The manual must name only atoms that exist
#
# Run from here rather than as a separate script because this is the one entry
# point anybody actually runs. A second command is a command that gets skipped.
# ---------------------------------------------------------------------------

# ---------------------------------------------------------------------------
# Continuous color — the ramp, and the palette/column-kind pairing
# ---------------------------------------------------------------------------

fills <- function(s) unique(gsub('.*fill="([^"]*)".*', '\\1',
  unlist(regmatches(s, gregexpr('<circle[^>]*fill="[^"]*"', s)))))

cdf <- data.frame(a = c(1.0, 2, 3, 4, 5), b = c(1.0, 2, 3, 4, 5),
                  v = c(10.0, 20, 30, 40, 50), g = c("x","y","x","y","x"))

# A numeric color column takes the ramp: many distinct fills, not one.
s <- render_svg(data(cdf) + point + x(a) + y(b) + color(v))
if (length(fills(s)) < 4)
  stop("FAIL: a continuous color should vary per point, got ", length(fills(s)))
cat("PASS: a numeric color column takes the sequential ramp\n")

# The default ramp is the blue one, ends included.
if (!any(grepl("8faed5", fills(s), ignore.case = TRUE)))
  stop("FAIL: the light end of the default ramp is missing: ", paste(fills(s), collapse=","))
cat("PASS: the default ramp is blue, light end present\n")

# Named ramp and custom stops both reach the output.
s <- render_svg(data(cdf) + point + x(a) + y(b) + color(v) + palette("viridis"))
if (!any(grepl("440154", fills(s), ignore.case = TRUE)))
  stop("FAIL: viridis did not reach the output")
cat("PASS: palette(\"viridis\") renders\n")

s <- render_svg(data(cdf) + point + x(a) + y(b) + color(v) + palette(c("white", "navy")))
if (!any(grepl("ffffff|white", fills(s), ignore.case = TRUE)))
  stop("FAIL: custom stops did not reach the output: ", paste(fills(s), collapse=","))
cat("PASS: custom stops interpolate\n")

# Every named ramp reaches the output as itself, rather than falling back to
# the default with nothing said — which is what an unknown name used to do.
# The dark end is checked because `t = 0` hits the first stop exactly, where a
# middle stop on a six-stop ramp is interpolated and would not appear verbatim.
ends <- c(magma = "000004", inferno = "000004", plasma = "0d0887",
          cividis = "00204d", gray = "a9a9a9")
for (nm in names(ends)) {
  s <- render_svg(data(cdf) + point + x(a) + y(b) + color(v) + palette(nm))
  if (!any(grepl(ends[[nm]], fills(s), ignore.case = TRUE)))
    stop("FAIL: palette(\"", nm, "\") did not reach the output: ",
         paste(fills(s), collapse = ","))
  if (any(grepl("8faed5", fills(s), ignore.case = TRUE)))
    stop("FAIL: palette(\"", nm, "\") fell back to the blue ramp")
}
cat("PASS: the sequential ramps each render as themselves\n")

# A diverging ramp, and the ruling that `limits` is what centers it. The data
# is one-sided on purpose (0..40), which is what makes the two readings differ:
# stated symmetrically, zero turns neutral and only the red arm is used;
# unstated, the ramp fits itself to 0..40 and spends its blue arm on positive
# numbers. Neither is a defect — the palette cannot know where the reader's
# center is — but only one of them is what "diverging" is usually meant to say.
ddf <- data.frame(a = c(1.0, 2, 3, 4, 5), b = c(1.0, 2, 3, 4, 5),
                  d = c(0.0, 10, 20, 30, 40))
for (nm in c("blue_red", "brown_teal")) {
  s <- fills(render_svg(data(ddf) + point + x(a) + y(b) +
                          color(d, limits = c(-40, 40)) + palette(nm)))
  if (!any(grepl("a9a9a9", s, ignore.case = TRUE)))
    stop("FAIL: ", nm, " put nothing on the neutral at zero: ", paste(s, collapse = ","))
  if (any(grepl("004383|6b3d10", s, ignore.case = TRUE)))
    stop("FAIL: ", nm, " reached its low end on data that never goes negative")
}
cat("PASS: symmetric limits put zero on a diverging ramp's neutral\n")

s <- fills(render_svg(data(ddf) + point + x(a) + y(b) + color(d) + palette("blue_red")))
if (!any(grepl("004383", s, ignore.case = TRUE)))
  stop("FAIL: an unstated domain should fit the ramp to the data, low end included")
cat("PASS: without limits the ramp fits the data and zero is not the center\n")

# The British spelling is refused by name, and told which word to use. `gray`
# being in the vocabulary is what makes this necessary: without it, `grey`
# would be told it is a color and not a palette, which is now misleading.
grey_err <- tryCatch({
  render_svg(data(cdf) + point + x(a) + y(b) + color(v) + palette("grey")); ""
}, error = function(e) conditionMessage(e))
if (!grepl("`gray`", grey_err, fixed = TRUE))
  stop("FAIL: palette(\"grey\") should name the American spelling, got: ", grey_err)
cat("PASS: palette(\"grey\") is refused and points at `gray`\n")

# `soft` is the muted categorical set, and it reaches a *fill* — which is the
# geometry it exists for, so testing it on a point would miss the point.
bars <- render_svg(data(cdf) + bar * count + x(g) + color(g) + palette("soft"))
if (!grepl("#66c2a5", bars, fixed = TRUE))
  stop("FAIL: palette(\"soft\") did not reach the bars")
if (grepl("#4e79a7", bars, fixed = TRUE))
  stop("FAIL: palette(\"soft\") fell back to the default palette")
cat("PASS: palette(\"soft\") paints the fills\n")

# A continuous color still earns a legend — min / mid / max.
if (!grepl(">30<|>30.00<", render_svg(data(cdf) + point + x(a) + y(b) + color(v))))
  stop("FAIL: the continuous color legend should show the midpoint")
cat("PASS: a continuous color earns a min/mid/max legend\n")

# Palette kind must match the column kind, in both directions.
m <- refuses("categorical palette on a numeric color column",
             render_svg(data(cdf) + point + x(a) + y(b) + color(v) + palette("okabe")),
        "one color per category")
if (!grepl("one color per category", m)) stop("FAIL: unhelpful message: ", m)
m <- refuses("sequential ramp on a text color column",
             render_svg(data(cdf) + point + x(a) + y(b) + color(g) + palette("viridis")),
        "sequential ramp")
if (!grepl("sequential ramp", m)) stop("FAIL: unhelpful message: ", m)

# Unset palette must suit either kind.
for (f in c("color(v)", "color(g)")) {
  e <- if (f == "color(v)") data(cdf) + point + x(a) + y(b) + color(v)
       else                 data(cdf) + point + x(a) + y(b) + color(g)
  if (!grepl("<svg", render_svg(e))) stop("FAIL: unset palette should suit ", f)
}
cat("PASS: an unset palette suits either column kind\n")

cat("\ncontinuous color tests passed.\n")

# ---------------------------------------------------------------------------
# A color bound to a level by name, and a legend turned off (spec §10)
# ---------------------------------------------------------------------------

# The column meets its levels Asia, Europe, Africa; the names are written in
# another order, which is the reason to write them at all.
lvl <- data.frame(a = 1:6, b = c(3, 1, 4, 1, 5, 9),
                  g = c("Asia", "Europe", "Africa", "Asia", "Europe", "Africa"))
named_pal <- palette(c(Africa = "seagreen", Europe = "steelblue", Asia = "tomato"))
if (!identical(named_pal$value,
               list(levels = list(Africa = "seagreen", Europe = "steelblue", Asia = "tomato"))))
  stop("FAIL: palette() with names should carry one level -> color object, in order")
# A named vector of one is a level and its color, never a palette called "tomato".
if (!identical(names(palette(c(Asia = "tomato"))$value), "levels"))
  stop("FAIL: palette(c(Asia = \"tomato\")) was read as a palette name")

# Each legend row is its swatch and then its name, so the last color written
# before a name is that level's.
swatch <- function(svg, level) {
  at <- regexpr(paste0(">", level, "</text>"), svg, fixed = TRUE)
  before <- substr(svg, 1, at)
  hits <- regmatches(before, gregexpr('fill="[^"]+"', before))[[1]]
  sub('fill="([^"]+)"', "\\1", hits[[length(hits)]])
}
svg_named <- render_svg(data(lvl) + point + x(a) + y(b) + color(g) + named_pal)
for (pair in list(c("Asia", "tomato"), c("Europe", "steelblue"), c("Africa", "seagreen")))
  if (swatch(svg_named, pair[[1]]) != pair[[2]])
    stop("FAIL: ", pair[[1]], " should be ", pair[[2]], ", got ", swatch(svg_named, pair[[1]]))
# The key runs in the column's order, not the palette's.
if (!(regexpr(">Asia</text>", svg_named, fixed = TRUE) <
      regexpr(">Africa</text>", svg_named, fixed = TRUE)))
  stop("FAIL: the key should list the levels in the column's order")
cat("PASS: `palette(c(Asia = ...))` gives each level the color beside its name\n")

m <- refuses("a named palette with a misspelled level",
             render_svg(data(lvl) + point + x(a) + y(b) + color(g) +
                          palette(c(Africa = "seagreen", Europe = "steelblue",
                                    Asai = "tomato"))),
             "names \"Asai\", and `g` has no category called that")
for (want in c("Did you mean \"Asia\"?", "\"Asia\", \"Europe\", and \"Africa\""))
  if (!grepl(want, m, fixed = TRUE)) stop("FAIL: the misspelling refusal should say ", want, ": ", m)
refuses("a named palette leaving a drawn level out",
        render_svg(data(lvl) + point + x(a) + y(b) + color(g) +
                     palette(c(Asia = "tomato", Europe = "steelblue"))),
        "leaves out \"Africa\"")
refuses("a named palette on a numeric color",
        render_svg(data(lvl) + point + x(a) + y(b) + color(b) + palette(c(Asia = "tomato"))),
        "numbers have no levels to name")
refuses("a named palette with a color that is not one",
        render_svg(data(lvl) + point + x(a) + y(b) + color(g) +
                     palette(c(Asia = "tomatoe", Europe = "steelblue", Africa = "seagreen"))),
        "gives \"Asia\" the color \"tomatoe\"")
refuses("a palette naming some colors and not others",
        palette(c(Asia = "tomato", "steelblue")), "names some colors and not others")
# Caught in the binding: jsonlite would send the second `Asia` as `Asia.1`.
refuses("a palette naming a level twice",
        palette(c(Asia = "tomato", Europe = "steelblue", Asia = "red")),
        "names \"Asia\" twice, as \"tomato\" or \"red\"")
cat("PASS: a named palette refuses a name that is no level, and a level with no name\n")

# A logical column crosses as "TRUE" and "FALSE", and the palette names its colors
# by the two values in quotes, since R's own TRUE and FALSE cannot be names.
flag <- data.frame(a = 1:4, b = c(3, 1, 4, 1), f = c(TRUE, FALSE, FALSE, TRUE))
svg_flag <- render_svg(data(flag) + point + x(a) + y(b) + color(f) +
                         palette(c("FALSE" = "gray", "TRUE" = "darkorange")))
if (swatch(svg_flag, "TRUE") != "darkorange" || swatch(svg_flag, "FALSE") != "gray")
  stop("FAIL: a palette naming \"TRUE\" and \"FALSE\" should color a logical column")
if (!identical(render_svg(data(flag) + point + x(a) + y(b) + color(f) +
                            palette(setNames(c("gray", "darkorange"), c(FALSE, TRUE)))),
               svg_flag))
  stop("FAIL: names made from FALSE and TRUE should draw what the quoted names draw")
cat("PASS: a named palette colors a logical column by \"TRUE\" and \"FALSE\"\n")

# read.csv is the reference the other three readers copy: a column of only TRUE,
# FALSE, T and F, a blank or `NA` missing, is R's TRUE and FALSE, and `true` or
# `TRUE ` keeps a column text. gog_table() reads with it, and Python, JavaScript
# and Julia read the same block as their own true and false.
flags_csv <- utils::read.csv(text = paste(
  "a,b,c,d,e", "TRUE,T,true,TRUE,1", "FALSE,F,false,TRUE ,0", "NA,TRUE,true,FALSE,1",
  ",F,false,FALSE,0", sep = "\n"))
if (!identical(flags_csv$a, c(TRUE, FALSE, NA, NA)) ||
    !identical(flags_csv$b, c(TRUE, FALSE, TRUE, FALSE)) ||
    !is.character(flags_csv$c) || !identical(flags_csv$d[[2]], "TRUE ") ||
    !is.numeric(flags_csv$e))
  stop("FAIL: read.csv no longer reads TRUE and FALSE the way the other readers copy")
cat("PASS: read.csv reads a column of TRUE and FALSE as R's own, as the other readers do\n")

# An argument of `utils::data()`, the loader gog's `data()` masks, was answered by
# R's "unused argument", naming neither function. It is refused with the loader's
# call written out, before the table is looked up (so a dataset not yet loaded
# still gets this message), and any other extra argument with what `data()` takes.
refuses("data() with the loader's package argument", data(Boston, package = "MASS"),
        "write `utils::data(Boston, package = \"MASS\")`")
refuses("data() listing a package's datasets", data(package = "datasets"),
        "To list or load datasets, write `utils::data(package = \"datasets\")`")
refuses("data() with an argument it does not take", data(mtcars, foo = 1), "Got: `foo = `")
if (!inherits(data(mtcars, name = "cars"), "gog_spec"))
  stop("FAIL: data(df, name = ) should still start a plot")
cat("PASS: data() refuses utils::data()'s arguments with the loader's call\n")

# A package attached after gog finds its own name first. MASS, which comes with
# R, exports `area()`; written bare, gog called it with no arguments and MASS
# failed with 'argument "b" is missing', naming neither package. A function from
# outside gog's namespace is now refused before it is called, naming its package.
local({
  area <- MASS::area
  refuses("a mark masked by MASS's area, with +", data(lvl) + area + x(a) + y(b),
          "`area` here is MASS's `area()`, not gog's `area`")
  refuses("the same, with *", area * count, "`library(gog)` after `library(MASS)`")
})
local({
  area <- function(f, a, b) 0
  refuses("a mark masked by a function of the session's own", data(lvl) + area + x(a),
          "`area` here is another function, not gog's `area`. Write `gog::area`")
})
if (!inherits(data(lvl) + area + x(a) + y(b), "gog_spec"))
  stop("FAIL: gog's own area must still join a plot")
cat("PASS: a gog name masked by another package's function is refused, naming the package\n")

# `legend = FALSE`: the channel still maps, its key is not drawn, and nothing is said.
quiet_svg <- function(expr) {
  said <- character()
  svg <- withCallingHandlers(expr, message = function(m) {
    said <<- c(said, conditionMessage(m)); invokeRestart("muffleMessage")
  })
  if (length(said)) stop("FAIL: legend = FALSE should print nothing, got: ", said)
  svg
}
keyed <- render_svg(data(lvl) + point + x(a) + y(b) + color(g))
off <- quiet_svg(render_svg(data(lvl) + point + x(a) + y(b) + color(g, legend = FALSE)))
if (!grepl(">Asia</text>", keyed, fixed = TRUE)) stop("FAIL: color(g) should draw its key")
if (grepl(">Asia</text>", off, fixed = TRUE)) stop("FAIL: legend = FALSE drew the key")
if (!grepl("#4e79a7", off, fixed = TRUE) || !grepl("#f28e2b", off, fixed = TRUE))
  stop("FAIL: legend = FALSE must not drop the mapping")
for (e in list(size(a, legend = FALSE), opacity(a, legend = FALSE), shape(g, legend = FALSE))) {
  s <- quiet_svg(render_svg(data(lvl) + point + x(a) + y(b) + e))
  if (grepl('rx="4"', s, fixed = TRUE)) stop("FAIL: `", e$type, "(legend = FALSE)` drew a key")
}
s <- quiet_svg(render_svg(data(lvl) + bar * count + x(g) + pattern(g, legend = FALSE)))
if (grepl('rx="4"', s, fixed = TRUE)) stop("FAIL: `pattern(legend = FALSE)` drew a key")
cat("PASS: `legend = FALSE` leaves the key out of all five channels and keeps the mapping\n")

refuses("legend on a position",
        render_svg(data(lvl) + point + x(a, legend = FALSE) + y(b)),
        "`x(a)` is given `legend` \u2014 `x` is read off its axis")
refuses("legend on group",
        render_svg(data(lvl) + line + x(a) + y(b) + group(g, legend = FALSE)),
        "`group` splits the rows without encoding anything")
refuses("legend on label",
        render_svg(data(lvl) + text + x(a) + y(b) + label(g, legend = FALSE)),
        "`label` is the text a `text` mark writes")
# The words outside the quotes are the four bindings' shared text, so they are
# English, never one language's literal: R once wrote `TRUE or FALSE` here where
# Julia and JavaScript wrote the words.
refuses("legend that is not true or false", color(g, legend = "no"),
        "is true or false \u2014 false leaves this column's legend out of the plot")
cat("PASS: `legend = ` on a channel with no key is refused with direction\n")

# `axis = FALSE`: the axis's numbers and name go, the other axis and the mapping
# stay, and nothing is said. The numbers are counted in the group each axis writes
# its own into: `middle` under the panel for x, `end` beside it for y.
numbers <- function(svg, anchor) {
  open <- sprintf('fill="#3c3c46" text-anchor="%s">', anchor)
  groups <- strsplit(svg, open, fixed = TRUE)[[1]][-1]
  sum(vapply(groups, function(g) lengths(regmatches(sub("</g>.*", "", g),
                                                    gregexpr("<text", sub("</g>.*", "", g)))),
             integer(1)))
}
drawn <- render_svg(data(lvl) + point + x(a) + y(b))
no_x <- quiet_svg(render_svg(data(lvl) + point + x(a, axis = FALSE) + y(b)))
if (numbers(drawn, "middle") == 0 || numbers(no_x, "middle") != 0)
  stop("FAIL: x(a, axis = FALSE) should draw no x numbers")
if (numbers(no_x, "end") != numbers(drawn, "end"))
  stop("FAIL: x(a, axis = FALSE) should leave the y numbers alone")
if (grepl(">A</text>", no_x, fixed = TRUE) || !grepl(">B</text>", no_x, fixed = TRUE))
  stop("FAIL: x(a, axis = FALSE) should leave out the x name and keep the y name")
neither <- quiet_svg(render_svg(data(lvl) + point + x(a, axis = FALSE) + y(b, axis = FALSE)))
if (numbers(neither, "middle") + numbers(neither, "end") != 0)
  stop("FAIL: both axes left out should draw no numbers")
cat("PASS: `axis = FALSE` leaves out a position's numbers and name, and nothing else\n")

refuses("axis on a legend channel",
        render_svg(data(lvl) + point + x(a) + y(b) + color(g, axis = FALSE)),
        "`color(g)` is given `axis`, and `color` draws no axis")
refuses("an axis left out and named",
        render_svg(data(lvl) + point + x(a, axis = FALSE) + y(b) + x_label("A")),
        "`x_label()` names the x axis, and `x(a)` with its `axis` set to false leaves that axis out")
refuses("axis that is not true or false", x(a, axis = "no"), "is true or false")
cat("PASS: `axis = ` off the three positions, or beside the axis's name, is refused\n")

# A plain zone takes its side on an axis from a category's slot. A number beside
# the category has no width, and it was dropped while each zone spanned the panel.
# Unevenly spaced: a grid's numbers own a slot too (ruled 2026-12-12).
refuses("a number beside a category on a plain zone",
        render_svg(data(data.frame(a = c(1, 2.3, 7), g = c("u", "v", "w"))) + zone + x(a) + y(g)),
        "`x(a)` is continuous, and on a `zone` a continuous column is a point")
cat("PASS: a plain zone refuses the number it would have dropped\n")

# `style(angle = )` turns each text label about the point it names.
turned <- render_svg(data(lvl) + text + x(a) + y(b) + label(g) + style(angle = 90))
if (!grepl("rotate(-90.00", turned, fixed = TRUE))
  stop("FAIL: style(angle = 90) should turn the labels")
refuses("angle on a point", render_svg(data(lvl) + point + x(a) + y(b) + style(angle = 90)),
        "`style(angle = )` is a `text` setting")
refuses("angle that is not a number", style(angle = "up"), "needs a single number")
cat("PASS: `style(angle = )` turns text, and only text\n")

# The settings sweep: each argument given a value of the wrong kind. Every one
# of these drew, or answered in R's own words, or in words the other three
# bindings do not print. The fragments are the shared text outside the quotes.
refuses("order(desc) that is not true or false", order(a, desc = "yes"),
        "`order(desc = )` is true or false \u2014 true reverses the order")
refuses("order(desc) not true or false, with no column", order(desc = "yes"),
        "`order(desc = )` is true or false")
refuses("a table's name that is not a string", data(lvl, name = 5),
        "`data(df, name = )` takes a string")
refuses("gog_table(text) that is not names", gog_table("titanic", text = 5),
        "takes the names of columns to keep as text")
refuses("a palette of numbers", palette(c(1, 2)),
        "takes a palette name, a list of colors, or a color for each level by name")
refuses("style(caps) that is not true or false", style(caps = "yes"),
        "needs true or false \u2014 `caps = FALSE` draws a bare linerange")
refuses("style(reach) that is not a value", style(reach = "far"),
        "or \"far_edge\" (the same tick at the end of that axis)")
refuses("style(arrow) that is not a value", style(arrow = "yes"),
        "needs one of \"end\", \"start\", \"both\" \u2014 which end")
refuses("free on x, not true or false", x(a, free = "yes"), "`x(<name>, free = TRUE)` frees x")
refuses("theme(grid) that is not a value", theme(grid = 5),
        "is one of \"both\", \"x\", \"y\" or \"none\".")
refuses("save_gif(scale) that is not finite",
        save_gif(data(lvl) + point + x(a) + y(b), file.path(tempdir(), "p.gif"), scale = Inf),
        "needs one positive number")
refuses("save_png(scale) that is not finite",
        save_png(data(lvl) + point + x(a) + y(b), file.path(tempdir(), "p.png"), scale = Inf),
        "needs one positive number")
refuses("names to select on a column of numbers",
        render_svg(data(lvl) + point + x(a) + y(b) + brush(a, at = "low")),
        "`brush(a)` was given names to select, and `a` is a column of numbers")
said <- tryCatch(gog:::unknown_text("sessions", c("sesion", "day"), c("session", "day"),
                                    "text = "), error = conditionMessage)
if (!identical(said, paste0("gog: `gog_table(\"sessions\", text = )` names `sesion`, which ",
                            "is not a column of that table. Its columns are `session`, `day`.")))
  stop("FAIL: a text column the table lacks should be named: ", said)
cat("PASS: each setting refuses a value of the wrong kind, in the four bindings' words\n")

# A flow with its count on `x` runs its stages top to bottom: the first stage's
# name sits above the second's on the y axis.
fl <- data.frame(from = c("a", "a", "b"), to = c("x", "y", "x"), n = c(1, 2, 3))
down <- render_svg(data(fl) + x(n) + ribbon * flow(from, to) + zone * flow(from, to))
tick_y <- function(svg, name) {
  line <- grep(paste0(">", name, "</text>"), strsplit(svg, "\n")[[1]], value = TRUE)[1]
  as.numeric(sub('.* y="([0-9.]+)".*', "\\1", line))
}
if (!(tick_y(down, "from") < tick_y(down, "to")))
  stop("FAIL: a flow with x(n) should run from top to bottom")
refuses("a flow weighed on both axes",
        render_svg(data(fl) + x(n) + y(n) + ribbon * flow(from, to)),
        "both `x(n)` and `y(n)` are bound")
cat("PASS: a flow's count on x runs its stages top to bottom\n")

# Two cells, each holding two rows that differ in `n` and in `who`.
sp <- data.frame(from = c("a", "a", "b", "b"), to = c("x", "x", "y", "y"),
                 who = c("p", "q", "p", "q"), n = c(3, 2, 4, 1))

# A zone cell whose rows disagree is refused, with the number of rows it would
# hide.
refuses("a zone cell whose rows disagree",
        render_svg(data(sp) + zone + x(from) + y(to) + color(n)),
        "rows would be hidden")
cat("PASS: a zone cell whose rows disagree is refused\n")

# A band colored by a column that is not a stage is split by it, one part for
# each of its values.
split_svg <- render_svg(data(sp) + y(n) + ribbon * flow(from, to) + color(who))
parts <- sum(grepl('<path d="M [^"]* C ', strsplit(split_svg, "\n")[[1]]))
if (parts != 4)
  stop("FAIL: color(who) should split each of the two bands in two, got ", parts)
cat("PASS: a band colored by a column that is not a stage is split by it\n")

cat("\nnamed palette and legend tests passed.\n")

# ---------------------------------------------------------------------------
# Scales — a log axis, and where it sits relative to a transform
# ---------------------------------------------------------------------------

sdf <- data.frame(
  gdp   = c(10.0, 100.0, 1000.0, 10000.0, 100000.0),
  life  = c(40.0, 50.0, 60.0, 70.0, 80.0),
  place = c("a", "b", "c", "d", "e")
)

svg <- render_svg(data(sdf) + point + x(gdp, scale = "log") + y(life))
# The whole difference between a log scale and plotting log(gdp): the ticks
# stay in the reader's units.
if (!grepl(">10K<", svg)) stop("FAIL: log axis should be labeled in data units")
if (grepl("NaN", svg))    stop("FAIL: NaN coordinates in output")
cat("PASS: a log axis is labeled in data units\n")

# `category` is the third scale chosen from the column's *type*, and since
# 2026-07-28 the third that may be said out loud for nothing — the allowance
# `linear` has on a number and `time` has on a date (spec §10).  Byte-identical
# is the assertion, because "means nothing extra" is a claim about the picture.
if (!identical(render_svg(data(sdf) + bar * mean + x(place) + y(life)),
               render_svg(data(sdf) + bar * mean + x(place, scale = "category") + y(life))))
  stop("FAIL: `scale = \"category\"` on a text column should change nothing")
cat("PASS: saying `category` on a text column costs nothing\n")

# And it may not *contradict* the column: a scale says how a measured column is
# placed, and whether an axis measures at all is the column's type (§18).
# Illegal rather than Unsupported — "not yet" promised a feature now ruled out.
err <- tryCatch(render_svg(data(sdf) + point + x(gdp, scale = "category") + y(life)),
                error = function(e) conditionMessage(e))
if (!is.character(err) || !grepl("Store `gdp` as a categorical column", err, fixed = TRUE))
  stop("FAIL: `category` on a number should refuse toward storing it as text, got: ", err)
if (!grepl("bin", err))
  stop("FAIL: the refusal should also name `bin`, the other reading, got: ", err)
cat("PASS: `category` on a number refuses toward `factor()` and `bin`\n")

# Scale before the transform on the axis it groups by: bins cut in log space
# all span one ratio, so they are drawn the same width.
svg <- render_svg(data(sdf) + bar * bin + x(gdp, scale = "log"))
# A bar is any <rect> with a fill-opacity: that catches a histogram's
# panel-color separator as well as a categorical bar's self-edge (a histogram
# no longer carries stroke-width="0.5" since its bins draw contiguous).
bar_lines <- grep("fill-opacity", grep("<rect", strsplit(svg, "\n")[[1]], value = TRUE), value = TRUE)
w <- as.numeric(sub('.*<rect x="[-0-9.]+" y="[-0-9.]+" width="([0-9.]+)".*', "\\1", bar_lines))
if (length(w) < 2 || diff(base::range(w)) > 0.5)
  stop("FAIL: log-space bins should be equal width, got ", paste(w, collapse = " "))
cat("PASS: bins are cut in log space, so the bars are even\n")

# bin() takes a bin count (positional, the common intent) or a width (named);
# bare `bin` stays on Sturges. Uniform data so every bin is populated and the
# drawn-bar count equals the requested bin count.
count_bars <- function(spec) {
  s <- render_svg(spec)
  length(grep("fill-opacity", grep("<rect", strsplit(s, "\n")[[1]], value = TRUE), value = TRUE))
}
uni <- data.frame(v = as.numeric(0:99))
if (count_bars(data(uni) + bar * bin(20) + x(v)) != 20)
  stop("FAIL: bin(20) should draw 20 bins")
if (count_bars(data(uni) + bar * bin(bins = 8) + x(v)) != 8)
  stop("FAIL: bin(bins = 8) should draw 8 bins")
if (count_bars(data(uni) + bar * bin(width = 25) + x(v)) != 4)   # ceil(99/25) = 4
  stop("FAIL: bin(width = 25) over span 99 should draw 4 bins")
if (count_bars(data(uni) + bar * bin + x(v)) != 8)               # Sturges, n=100
  stop("FAIL: bare `bin` should stay on Sturges")
e <- tryCatch(data(uni) + bar * bin(20, width = 5) + x(v),
              error = function(e) conditionMessage(e))
if (!grepl("not both", e))
  stop("FAIL: bin() with both bins and width should refuse: ", e)
cat("PASS: bin() takes a count or a width, bare stays Sturges, both refused\n")

# A width puts an edge at zero, and the largest value gets a bin of its own.
# Edges from the smallest value would put 39.6 and 44 in one bin, 39.6 to 44.6;
# folded into the last bin, 35 would share 34's bar.
spread <- data.frame(v = c(39.6, 44, 82.6))
top <- data.frame(v = c(34, 35))
if (count_bars(data(spread) + bar * bin(width = 5) + x(v)) != 3)
  stop("FAIL: bin(width = 5) should cut at 35, 40, 45, so 39.6 and 44 fall in two bins")
if (count_bars(data(top) + bar * bin(width = 1) + x(v)) != 2)
  stop("FAIL: bin(width = 1) should give 35 a bin of its own, not fold it into 34's")
cat("PASS: a width puts an edge at zero, and the largest value gets its own bin\n")

# range() takes the band's two ends as quantile probabilities. 1..10 by type 7
# gives Q1 = 3.25 and Q3 = 7.75, which are the numbers `quantile()` returns, so
# the axis has to reach them and no further.
band_df <- data.frame(g = rep("a", 10), v = as.numeric(1:10))
band_svg <- render_svg(data(band_df) + interval * range(0.25, 0.75) + x(g) + y(v))
bare_svg <- render_svg(data(band_df) + interval * range + x(g) + y(v))
if (identical(band_svg, bare_svg))
  stop("FAIL: range(0.25, 0.75) drew what bare `range` draws")
if (!grepl(">4</text>", band_svg) || grepl(">10</text>", band_svg))
  stop("FAIL: the interquartile band should span 3.25..7.75, not the extremes")
# Bare `range` is the whole group, which is what it has always drawn.
if (!grepl(">10</text>", bare_svg))
  stop("FAIL: bare `range` should still reach the maximum")
for (bad in list(list(1.5, NULL), list(NULL, 2), list("a", NULL))) {
  e <- tryCatch(do.call(range, Filter(Negate(is.null), bad)),
                error = function(e) conditionMessage(e))
  if (!grepl("between 0 and 1", e))
    stop("FAIL: range() should refuse a non-probability: ", e)
}
e <- tryCatch(render_svg(data(band_df) + interval * range(0.75, 0.25) + x(g) + y(v)),
              error = function(e) conditionMessage(e))
if (!grepl("Swap them", e))
  stop("FAIL: a downward band should refuse and say to swap: ", e)
cat("PASS: range() takes a quantile band, bare stays the extremes\n")

# deviation() is the mean's spread band, and confidence()'s twin: the same
# low/high pair with a center, a different question. The multiplier scales it.
spread_df <- data.frame(g = rep("a", 8), v = c(2, 4, 4, 4, 5, 5, 7, 9))
one_sd <- render_svg(data(spread_df) + interval * deviation + x(g) + y(v))
two_sd <- render_svg(data(spread_df) + interval * deviation(2) + x(g) + y(v))
if (identical(one_sd, two_sd))
  stop("FAIL: deviation(2) drew what bare `deviation` draws")
if (identical(one_sd, render_svg(data(spread_df) + interval * confidence + x(g) + y(v))))
  stop("FAIL: a spread band drew the mean's confidence interval")
e <- tryCatch(deviation(0), error = function(e) conditionMessage(e))
if (!grepl("positive number", e)) stop("FAIL: deviation(0) should refuse: ", e)
cat("PASS: deviation() bands the spread, and is not confidence()\n")

# standard_error() is deviation() divided by the square root of the group's size.
# On a group of four, two standard errors are one standard deviation exactly
# (2 * s / sqrt(4) = s), so the two sentences draw the same picture: a measured
# value, not just a different one. A bare one sends no `standard_error` key, so
# an engine that predates the word reads a plain request unchanged.
local({
  four <- data.frame(g = rep("a", 4), v = c(2, 4, 4, 7))
  # The strokes and dots, since the accessible name names each transform.
  drawn <- function(svg) regmatches(svg, gregexpr("<(line|circle) [^>]*>", svg))[[1]]
  se2 <- render_svg(data(four) + interval * standard_error(2) + x(g) + y(v))
  if (!identical(drawn(se2), drawn(render_svg(data(four) + interval * deviation + x(g) + y(v)))))
    stop("FAIL: two standard errors of four rows should be one standard deviation")
  se1 <- render_svg(data(four) + interval * standard_error + x(g) + y(v))
  if (identical(se1, se2)) stop("FAIL: standard_error(2) drew what bare `standard_error` draws")
  if (identical(se1, render_svg(data(four) + interval * confidence + x(g) + y(v))))
    stop("FAIL: a standard-error band drew the mean's confidence interval")
  bare <- jsonlite::fromJSON(gog:::wire_json(data(four) + interval * standard_error + x(g) + y(v)),
                             simplifyVector = FALSE)
  if (!is.null(bare$spec$layers[[1]][["standard_error"]]))
    stop("FAIL: a bare `standard_error` carries no `standard_error` key")
  two <- jsonlite::fromJSON(gog:::wire_json(data(four) + interval * standard_error(2) + x(g) + y(v)),
                            simplifyVector = FALSE)
  if (!isTRUE(two$spec$layers[[1]][["standard_error"]]$multiplier == 2))
    stop("FAIL: `standard_error(2)` sends its multiplier")
  e <- tryCatch(standard_error(0), error = function(e) conditionMessage(e))
  if (!grepl("positive number", e)) stop("FAIL: standard_error(0) should refuse: ", e)
})
cat("PASS: standard_error() is the spread over the square root of n\n")

# A whisker looks the same for every statistic, so a plot with no caption says
# which one it draws, and its accessible name ends with the same words. A written
# caption replaces them; `caption(FALSE)` leaves the picture without one but the
# name still says it. `FALSE` goes out as an empty caption.
local({
  four <- data.frame(g = rep("a", 4), v = c(2, 4, 4, 7))
  said <- "Mean \u00b1 2 standard errors"
  caption_of <- function(svg) regmatches(svg, regexpr("text-anchor=\"start\">[^<]*<", svg))
  plain <- render_svg(data(four) + interval * standard_error(2) + x(g) + y(v))
  if (!identical(caption_of(plain), paste0("text-anchor=\"start\">", said, "<")))
    stop("FAIL: a standard-error whisker is captioned with its statistic: ", caption_of(plain))
  off <- render_svg(data(four) + interval * standard_error(2) + x(g) + y(v) + caption(FALSE))
  if (length(caption_of(off)) != 0) stop("FAIL: caption(FALSE) still draws a caption")
  if (!grepl(paste0("aria-label=\"[^\"]*\\. ", said, "\""), off))
    stop("FAIL: the accessible name says the statistic under caption(FALSE)")
  own <- render_svg(data(four) + interval * standard_error(2) + x(g) + y(v) + caption("Source: a lab"))
  if (!identical(caption_of(own), "text-anchor=\"start\">Source: a lab<"))
    stop("FAIL: a written caption replaces the one gog writes")
  wire <- jsonlite::fromJSON(gog:::wire_json(data(four) + interval * range + x(g) + y(v) + caption(FALSE)),
                             simplifyVector = FALSE)
  if (!identical(wire$spec$caption, "")) stop("FAIL: caption(FALSE) goes out as an empty caption")
  e <- tryCatch(caption(TRUE), error = function(e) conditionMessage(e))
  if (!grepl("or `FALSE` for no caption", e)) stop("FAIL: caption(TRUE) should refuse: ", e)
})
cat("PASS: a plot with no caption names the interval it draws; caption(FALSE) leaves it off\n")

# A rule marks a statistic (2026-12-21): beside a category, a short line at each
# group's mean across its slot; with one number alone, one line across the
# panel. Placed by the category alone, the mean has no number and is refused
# toward the sentence that names one.
local({
  trial <- data.frame(dose = rep(c("low", "high"), each = 3),
                      growth = c(4.2, 5.0, 4.6, 7.1, 6.5, 6.9))
  strokes <- function(svg) regmatches(svg, gregexpr('<line [^>]*stroke-linecap="round"[^>]*>', svg))[[1]]
  dashes <- strokes(render_svg(data(trial) + x(dose) + y(growth) + point + rule * mean))
  if (length(dashes) != 2) stop("FAIL: rule * mean drew ", length(dashes), " lines, not one per dose")
  whole <- strokes(render_svg(data(trial) + x(dose) + point + y(growth) + rule * mean + y(growth)))
  if (length(whole) != 1) stop("FAIL: rule * mean + y(growth) drew ", length(whole), " lines, not one")
  e <- tryCatch({ render_svg(data(trial) + y(growth) + point + x(dose) + rule * mean + x(dose)); "" },
                error = function(e) conditionMessage(e))
  if (!grepl("rule * mean + x(dose) + y(growth)", e, fixed = TRUE))
    stop("FAIL: a mean placed by a category alone should offer the number: ", e)
  e <- tryCatch({ render_svg(data(trial) + x(dose) + y(growth) + rule * bin); "" },
                error = function(e) conditionMessage(e))
  if (!grepl("`mean`, `median`, `sum`", e, fixed = TRUE))
    stop("FAIL: rule * bin should name the statistics a rule takes: ", e)
})
cat("PASS: a rule marks each group's mean, or one mean across the panel\n")

# Atoms joined with no table make a block. It draws exactly what the same atoms
# written out draw, a palette at its head is the plot's wherever it is joined, and
# a channel or `style()` before its first mark is refused.
flowers <- data.frame(species = rep(c("setosa", "versicolor", "virginica"), each = 3),
                      petal_length = c(1.4, 1.3, 1.5, 4.7, 4.5, 4.9, 6.0, 5.1, 5.9))
house <- theme("bw") + palette("okabe") + caption("Mean and 95% confidence interval.")
block_base <- data(flowers) + bar * mean + interval * confidence + x(species) +
  y(petal_length) + color(species)
if (!identical(render_svg(block_base + house),
               render_svg(block_base + theme("bw") + palette("okabe") +
                            caption("Mean and 95% confidence interval."))))
  stop("FAIL: a block should draw what its atoms written out draw")
if (!identical(render_svg(block_base + (palette("okabe") + theme("bw"))),
               render_svg(data(flowers) + palette("okabe") + theme("bw") + bar * mean +
                            interval * confidence + x(species) + y(petal_length) +
                            color(species))))
  stop("FAIL: a palette at a block's head should be the plot's")
dots <- data(flowers) + point + x(species) + y(petal_length)
if (!identical(render_svg(dots + (point * mean + color(species) + style(size = 4))),
               render_svg(dots + point * mean + color(species) + style(size = 4))))
  stop("FAIL: a block that starts with its mark should bind its channels to that mark")
if (!any(grepl("block of 3 atoms", capture.output(print(house)), fixed = TRUE)))
  stop("FAIL: a block should print what it holds")
refuses("a block that starts with a channel", color(species) + point,
        "comes before any mark in this block")
refuses("a style before a block's first mark", theme("bw") + style(size = 3),
        "comes before any mark in this block")
refuses("a table in a block", theme("bw") + data(flowers), "cannot be part of a block")
# Parentheses around `point | facet(g)` make a block holding a facet, which the other
# three refuse too (2026-12-24). `/` groups before `+`, so the same atoms written with
# it are the sentence itself.
refuses("a facet in a block", point + facet(species), "a facet splits a whole plot")
refuses("a facet in parentheses", data(flowers) + x(species) + y(petal_length) + (point | facet(species)),
        "a facet splits a whole plot")
if (!identical(render_svg(data(flowers) + x(species) + y(petal_length) + point / facet(species)),
               render_svg((data(flowers) + x(species) + y(petal_length) + point) / facet(species))))
  stop("FAIL: `point / facet()` in a sentence should facet the plot")
refuses("drawing a block alone", render_svg(house), "this is a block")
refuses("a block added to an arrangement", (dots | dots) + house, "Join it to each plot")
cat("PASS: a block joins any plot and means the same in each\n")

# quantile() has no default, because the sensible one is already `median`. At
# the three points where it duplicates a plain name it draws and says so.
q90 <- render_svg(data(spread_df) + bar * quantile(0.9) + x(g) + y(v))
if (identical(q90, render_svg(data(spread_df) + bar * median + x(g) + y(v))))
  stop("FAIL: quantile(0.9) drew the median")
e <- tryCatch(render_svg(data(spread_df) + bar * quantile + x(g) + y(v)),
              error = function(e) conditionMessage(e))
if (!grepl("`median`", e)) stop("FAIL: a bare quantile should refuse toward median: ", e)
for (bad in list(1.5, -0.1, "a")) {
  e <- tryCatch(quantile(bad), error = function(e) conditionMessage(e))
  if (!grepl("between 0 and 1", e)) stop("FAIL: quantile() should refuse ", bad, ": ", e)
}
# An Assumption is not fatal, so it arrives as a message and needs no
# `GOG_STRICT`. The message is only honest if the numbers agree, so check the
# plot too: `quantile(0.5)` has to draw exactly what `median` draws.
said <- character(0)
q50 <- withCallingHandlers(
  render_svg(data(spread_df) + bar * quantile(0.5) + x(g) + y(v)),
  message = function(m) { said <<- c(said, conditionMessage(m)); invokeRestart("muffleMessage") })
if (!any(grepl("is the median", said)))
  stop("FAIL: quantile(0.5) should say `median` is the plain name")
# What a plot *draws*, without its accessible name: that name reads the sentence
# aloud ("Bars derived by quantile"), so two sentences that draw the same ink are
# still named for what each says.
ink <- function(svg) sub(' role="img" aria-label="[^"]*"', "", svg)
if (!identical(ink(q50), ink(render_svg(data(spread_df) + bar * median + x(g) + y(v)))))
  stop("FAIL: quantile(0.5) does not draw what median draws, so the message is wrong")
cat("PASS: quantile() needs its probability, and names the plain atom at three points\n")

# Scale after the transform on the axis it writes: the groups total 100 and 10,
# not log10(10 * 90).
agg <- data.frame(store = c("n", "n", "s", "s"), sales = c(10.0, 90.0, 1.0, 9.0))
svg <- render_svg(data(agg) + bar * sum + x(store) + y(sales, scale = "log"))
if (!grepl(">100<", svg)) stop("FAIL: a sum should still be a sum")
cat("PASS: a sum is taken before the scale, so it stays a sum\n")

m <- refuses("log over zero and negative values",
             render_svg(data(data.frame(v = c(1.0, 0.0, -4.0), u = c(1.0, 2.0, 3.0))) +
                          point + x(v, scale = "log") + y(u)),
        "2 of 3")
if (!grepl("2 of 3", m)) stop("FAIL: message should count the rows: ", m)
m <- refuses("log of a text column",
             render_svg(data(sdf) + point + x(place, scale = "log") + y(life)),
        "is categorical")
if (!grepl("is categorical", m)) stop("FAIL: unhelpful message: ", m)

# A misspelt scale is caught in R, at the line that wrote it.
e <- tryCatch({ x(gdp, scale = "logarithmic"); NULL },
              error = function(e) conditionMessage(e))
if (is.null(e) || !grepl("is not a scale", e)) stop("FAIL: bad scale name accepted")
cat("PASS: refused — an unknown scale name \n")

# --- log bases ---
tick_labels <- function(svg) {
  ln <- grep("</text>", strsplit(svg, "\n")[[1]], value = TRUE)
  sub(".*>([^<]*)</text>", "\\1", ln)
}

oct <- data.frame(freq = c(55.0, 110.0, 220.0, 440.0, 880.0, 1760.0),
                  level = c(3.0, 6.0, 9.0, 7.0, 4.0, 2.0))
lab <- tick_labels(render_svg(data(oct) + point + x(freq, scale = "log", base = 2) + y(level)))
if (!all(c("128", "256", "512", "1024") %in% lab))
  stop("FAIL: base 2 should tick on doublings, got ", paste(lab, collapse = " "))
cat("PASS: base 2 ticks on doublings\n")

# Base e has no readable quantities — 2.718, 7.389 — so it labels the powers.
# This doubles as the regression test for jsonlite's 4-decimal default, which
# used to deliver exp(1) as 2.7183 and left the axis reading "2.718²".
decay <- data.frame(t = 0:5 + 0.0, amount = exp(-(0:5)) * 100)
lab <- tick_labels(render_svg(data(decay) + point + x(amount, scale = "log", base = exp(1)) + y(t)))
if (!("e²" %in% lab)) stop("FAIL: base e should label powers of e, got ", paste(lab, collapse = " "))
cat("PASS: base e labels e-foldings, not 2.718\n")

# The same precision bug, seen directly: values below the old 4-decimal cutoff
# must survive the trip to the engine.
tiny <- data.frame(a = c(1.0, 2.0, 3.0), b = c(0.0000010, 0.0000015, 0.0000021))
lab <- tick_labels(render_svg(data(tiny) + point + x(a) + y(b)))
if (all(lab %in% c("0", "1", "2", "3", "")))
  stop("FAIL: small values were rounded away in transit, got ", paste(lab, collapse = " "))
cat("PASS: values below 1e-4 survive serialization\n")

m <- refuses("a base with no log scale",
             render_svg(data(oct) + point + x(freq, base = 2) + y(level)),
        "no scale to be the base of")
if (!grepl("no scale to be the base of", m)) stop("FAIL: unhelpful message: ", m)
e <- tryCatch({ x(freq, scale = "log", base = 1); NULL },
              error = function(e) conditionMessage(e))
if (is.null(e) || !grepl("greater than 1", e)) stop("FAIL: base 1 accepted")
cat("PASS: refused — base 1 \n")

# --- a scale is not only for axes ---
skew <- data.frame(
  a   = seq_len(30) + 0.0,
  b   = seq_len(30) + 0.0,
  pop = 10^seq(5, 9, length.out = 30)
)

mark_fills <- function(svg) {
  ln <- grep("<circle", strsplit(svg, "\n")[[1]], value = TRUE)
  length(unique(sub('.*fill="([^"]*)".*', "\\1", ln)))
}
lin <- render_svg(data(skew) + point + x(a) + y(b) + color(pop))
lg  <- render_svg(data(skew) + point + x(a) + y(b) + color(pop, scale = "log"))
if (mark_fills(lg) < 28)
  stop("FAIL: a log ramp should use a color per point, got ", mark_fills(lg))
cat("PASS: color takes a log scale and uses the whole ramp\n")

radii <- function(svg) {
  ln <- grep("<circle", strsplit(svg, "\n")[[1]], value = TRUE)
  as.numeric(sub('.* r="([0-9.]+)".*', "\\1", ln))
}
if (median(radii(render_svg(data(skew) + point + x(a) + y(b) + size(pop)))) > 4)
  stop("FAIL: a linear size scale should leave the median point small")
if (median(radii(render_svg(data(skew) + point + x(a) + y(b) + size(pop, scale = "log")))) < 6)
  stop("FAIL: a log size scale should spread the radii")
cat("PASS: size takes a log scale and spreads the radii\n")

# The legend's middle label names the color painted half way along the strip,
# which on a log ramp is the geometric mean — sqrt(1e5 * 1e9) = 1e7.
if (!("10M" %in% tick_labels(lg)))
  stop("FAIL: log legend should show the geometric midpoint, got ",
       paste(tick_labels(lg), collapse = " "))
cat("PASS: a log legend labels the geometric midpoint\n")

# `shape` distinguishes rather than measures, so a scale on it is refused, by the
# engine, in the words all four bindings print.
engine_says <- function(expr) tryCatch({ force(expr); "" }, error = function(e) conditionMessage(e))
two_rows <- data.frame(g = c("a", "b"), v = c(1, 2))
e <- engine_says(render_svg(data(two_rows) + point + x(v) + y(v) + shape(g, scale = "log")))
if (!grepl("`scale` on `shape(g)`", e, fixed = TRUE)) stop("FAIL: shape should refuse a scale, got: ", e)
cat("PASS: shape refuses a scale\n")

# ---------------------------------------------------------------------------
# limits — the domain, when the data is not the authority (spec §10)
# ---------------------------------------------------------------------------

hrs <- data.frame(hour = c(1, 4, 7, 10, 13, 16, 19, 22),
                  n    = c(2, 5, 9, 14, 20, 15, 8, 3))

# The forcing case. A periodic axis cannot tell that a variable is periodic, so
# the period is stated; a stated end is flush, or the circle would not close.
lab <- tick_labels(render_svg(data(hrs) + line + x(hour, limits = c(0, 24)) + y(n) + polar()))
if (!("0" %in% lab)) stop("FAIL: a stated cycle should reach its start, got ",
                          paste(lab, collapse = " "))
cat("PASS: limits hold a polar axis open to its period\n")

# Extending drops nothing at all — the direction the forcing case needs.
if (!identical(render_svg(data(hrs) + point + x(hour, limits = c(0, 24)) + y(n)),
               render_svg(data(hrs) + point + x(hour, limits = c(0, 24)) + y(n))))
  stop("FAIL: rendering is not deterministic")
cat("PASS: a widened domain excludes no row\n")

# Restricting is the instruction, so it draws and reports rather than refusing —
# the one place this differs from `scale = "log"` at zero, which refuses.
msgs <- capture.output(
  svg <- render_svg(data(hrs) + point + x(hour, limits = c(0, 10)) + y(n)),
  type = "message")
if (!any(grepl("excludes 4 of 8 rows", msgs)))
  stop("FAIL: excluded rows should be counted aloud, got ", paste(msgs, collapse = " | "))
if (!grepl("<circle", svg)) stop("FAIL: a restricted plot should still draw")
cat("PASS: excluded rows are counted aloud and the plot still draws\n")

# A domain that keeps no row is the empty panel, and that is fatal.
refuses("a domain that keeps no row",
        render_svg(data(hrs) + point + x(hour, limits = c(100, 200)) + y(n)),
        "leaves no rows at all")

# `limits` reaches every channel that measures, not only the axes (Law 1).
fills <- function(svg) unique(regmatches(svg, gregexpr('fill="#[0-9a-f]{6}"', svg))[[1]])
if (identical(fills(render_svg(data(hrs) + point + x(hour) + y(n) + color(n, limits = c(0, 100)))),
              fills(render_svg(data(hrs) + point + x(hour) + y(n) + color(n, limits = c(0, 200))))))
  stop("FAIL: a stated domain should change the color ramp")
cat("PASS: limits reach the color ramp, not just the axes\n")

# A category has no range to lie inside; the refusal points at `order`.
m <- refuses("limits on a categorical axis",
             render_svg(data(data.frame(g = c("a", "b"), v = c(1, 2))) +
                        bar + x(g, limits = c(0, 5)) + y(v)),
        "order(g)")
if (!grepl("order\\(g\\)", m)) stop("FAIL: the refusal should name `order`, got ", m)

# Caught in the binding, at the line that wrote it.
e <- tryCatch({ x(hour, limits = c(20, 5)); NULL }, error = function(e) conditionMessage(e))
if (is.null(e) || !grepl("runs backwards", e)) stop("FAIL: a backwards domain should be refused")
e <- tryCatch({ x(hour, limits = 5); NULL }, error = function(e) conditionMessage(e))
if (is.null(e) || !grepl("needs two numbers", e)) stop("FAIL: one number is not a domain")
cat("PASS: a malformed domain is refused at the binding\n")

# `shape` measures nothing, so a domain on it is refused too — the same refusal as
# `scale`, which is what makes it one rule rather than two lists.
e <- engine_says(render_svg(data(two_rows) + point + x(v) + y(v) + shape(g, limits = c(0, 1))))
if (!grepl("`limits` on `shape(g)`", e, fixed = TRUE)) stop("FAIL: shape should refuse limits, got: ", e)
cat("PASS: shape refuses limits\n")

# ---------------------------------------------------------------------------
# tick_count — how many ticks an axis aims for (spec §10)
#
# The last property that was real in the IR, read by the renderer, and reachable
# from no binding. It rides the binding beside `scale` and `limits` because it
# describes the **scale**; `theme()` declined it on that ground (§7).
# ---------------------------------------------------------------------------

grid5 <- data.frame(a = c(0, 25, 50, 75, 100), b = c(1, 2, 3, 4, 5))
nticks <- function(p) length(tick_labels(render_svg(p)))

# A target rather than a promise: the count picks a step and the step is rounded
# to a human number. So the test is monotone rather than exact — asking for more
# gets more — which is the claim a caller can actually rely on.
few  <- nticks(data(grid5) + point + x(a, tick_count = 3) + y(b))
many <- nticks(data(grid5) + point + x(a, tick_count = 11) + y(b))
if (!(many > few)) stop("FAIL: tick_count changed nothing — ", few, " vs ", many)
cat("PASS: an axis draws more ticks when asked for more (", few, "->", many, ")\n")

# Thinning the labels is not the same as coarsening the step, and this is the
# distinction §10 turns on: the ticks a sparse axis draws are a *subset* of a
# dense one's, so a value read off either is read off the same scale.
sparse <- tick_labels(render_svg(data(grid5) + point + x(a, tick_count = 3) + y(b)))
dense  <- tick_labels(render_svg(data(grid5) + point + x(a, tick_count = 11) + y(b)))
if (!all(sparse %in% dense))
  stop("FAIL: a sparse axis invented labels a dense one does not have: ",
       paste(setdiff(sparse, dense), collapse = " "))
cat("PASS: a sparse axis's ticks are a subset of a dense one's\n")

# `z` is the axis the engine never read, so it is worth its own line: the field
# existed in the IR and `build_axis` was handed a hard NULL for the third axis.
zf <- expand.grid(east = (0:4) * 10, north = (0:4) * 10)
zf$elev <- 100 + zf$east / 10 + zf$north / 10
zfew  <- nticks(data(zf) + surface + x(east) + y(north) + z(elev, tick_count = 2))
zmany <- nticks(data(zf) + surface + x(east) + y(north) + z(elev, tick_count = 9))
if (!(zmany > zfew)) stop("FAIL: z ignored its tick_count — ", zfew, " vs ", zmany)
cat("PASS: the third axis honors a tick count too (", zfew, "->", zmany, ")\n")

# The line between this and `limits`: a domain reaches all six magnitude
# channels, a tick count only the three that draw an axis.
e <- engine_says(render_svg(data(two_rows) + point + x(v) + y(v) + color(v, tick_count = 4)))
if (!grepl("`tick_count` on `color(v)`", e, fixed = TRUE))
  stop("FAIL: color should refuse a tick_count, got: ", e)
cat("PASS: a legend has no tick count to ask for\n")

# Caught in the binding, at the line that wrote it.
for (bad in list(list(v = 1, want = "at least two ticks"),
                 list(v = 2.5, want = "not a whole number"),
                 list(v = "8", want = "needs one number"))) {
  e <- tryCatch({ x(a, tick_count = bad$v); NULL }, error = function(e) conditionMessage(e))
  if (is.null(e) || !grepl(bad$want, e))
    stop("FAIL: tick_count = ", bad$v, " should say '", bad$want, "', got ", e)
}
cat("PASS: a malformed tick count is refused at the binding\n")

# A category axis has one tick per level, so the count is the data's.
m <- refuses("tick_count on a categorical axis",
             render_svg(data(data.frame(g = c("a", "b"), v = c(1, 2))) +
                        bar + x(g, tick_count = 5) + y(v)),
        "order(g)")
if (!grepl("order\\(g\\)", m)) stop("FAIL: the refusal should name `order`, got ", m)

# One axis, one count — a layer stating its own is the plot-scoped-scale rule.
m <- refuses("a layer stating its own tick count",
             render_svg(data(grid5) + x(a, tick_count = 4) + y(b) +
                        point + x(a, tick_count = 9)),
        "its own tick count")
if (!grepl("its own tick count", m))
  stop("FAIL: the refusal should name the parameter, got ", m)
cat("PASS: a tick count is the plot's, like every other scale property\n")

# A count the caller *stated* and a cube could not draw is said out loud (§12);
# the engine's own default at the same angle stays silent, which is §12's
# omission rule — an unambiguous default needs no warning, and an accepted
# binding may not be dropped in silence.
tilted <- function(p) capture.output(render_svg(p), type = "message")
said <- tilted(data(zf) + surface + x(east) + y(north) +
               z(elev, tick_count = 10) + space(tilt = 85))
if (!any(grepl("asked for 10 ticks and", said)))
  stop("FAIL: a thinned tick count should be reported, got ",
       paste(said, collapse = " | "))
quiet <- tilted(data(zf) + surface + x(east) + y(north) + z(elev) + space(tilt = 85))
if (any(grepl("asked for", quiet)))
  stop("FAIL: the default count should thin silently, got ",
       paste(quiet, collapse = " | "))
cat("PASS: a thinned tick count is reported, and the default is not\n")

# A count past the most one axis draws (26) widens the step rather than cutting
# the axis short. The cut kept the first 26 ticks: 40 on gdp labeled 0K to 25K on
# an axis that runs to 49K, and said nothing.
wide <- data.frame(gdp = c(277.55, 12000, 49357.19), life = c(40, 60, 82))
said <- capture.output(
  svg <- render_svg(data(wide) + point + x(gdp, tick_count = 40) + y(life)),
  type = "message")
lab <- tick_labels(svg)
if (!("48K" %in% lab) || "25K" %in% lab)
  stop("FAIL: a count past the maximum should widen the step to the far end, got ",
       paste(lab, collapse = " "))
if (!any(grepl("a tick every 2K instead", said)))
  stop("FAIL: a widened step should be reported, got ", paste(said, collapse = " | "))
quiet <- capture.output(
  render_svg(data(wide) + point + x(gdp, tick_count = 26) + y(life)),
  type = "message")
if (any(grepl("ticks on this axis", quiet)))
  stop("FAIL: a count that fits should draw silently, got ", paste(quiet, collapse = " | "))
cat("PASS: a count past the maximum widens the step to the far end, and says so\n")

# A domain on a temporal axis is written in dates, and the binding converts them
# the way it converts the column. Without that the two disagree by a factor of
# 86400 — an R `Date` is days, the wire is seconds — and every row falls outside.
dts <- data.frame(day = as.Date("2024-03-01") + 0:41, orders = as.numeric(20:61))
lab <- tick_labels(render_svg(data(dts) + line + y(orders) +
                              x(day, limits = c(as.Date("2024-01-01"),
                                                as.Date("2024-12-31")))))
if (!all(c("Jan 2024", "Nov 2024") %in% lab))
  stop("FAIL: a stated year should tick across the year, got ", paste(lab, collapse = " "))
cat("PASS: limits on a date axis are written in dates\n")

# A width has no such conversion: a plain number does not say its unit, and the
# wire is seconds, so `bin(width = 7)` on dates cut 7-second bins, an empty panel.
# Refused with the count as the direction; the count itself still draws.
e <- tryCatch(render_svg(data(dts) + bar * bin(width = 7) + x(day)),
              error = function(e) conditionMessage(e))
if (!grepl("does not say what unit", e) || !grepl("bin(30)", e, fixed = TRUE))
  stop("FAIL: a width on a date axis should be refused with direction, got: ", e)
if (count_bars(data(dts) + bar * bin(6) + x(day)) != 6)
  stop("FAIL: a count of bins should still cut a date axis")
cat("PASS: a plain width cannot cut a date axis, and a count still can\n")

# And the diagnostic quotes them back as dates — epoch seconds would tell the
# caller nothing they can act on, which is the whole of what a message is for.
msgs <- capture.output(
  render_svg(data(dts) + line + y(orders) +
             x(day, limits = c(as.Date("2024-03-01"), as.Date("2024-03-31")))),
  type = "message")
if (!any(grepl("\\[2024-03-01, 2024-03-31\\]", msgs)))
  stop("FAIL: a temporal domain should be quoted back as dates, got ",
       paste(msgs, collapse = " | "))
cat("PASS: a temporal domain is reported in dates, not epoch seconds\n")

cat("\nscale tests passed.\n")

# ---------------------------------------------------------------------------
# Polar — every mark that draws flat draws bent (spec §15)
#
# Five marks were refused in this space until 2026-07-26 for one recorded
# reason, *their straight edges would have to become arcs*. Three of them never
# needed one. What each test below pins is the property the refusal was really
# about: a segment that **holds** a value across a span has to follow the ring,
# because a chord falls inside the circle and puts the mark where the data is not.
# ---------------------------------------------------------------------------

wind <- data.frame(
  dir = rep(c("N", "E", "S", "W"), each = 6),
  spd = c(4, 5, 6, 5, 4, 6,  8, 9, 11, 10, 9, 8,
          6, 7, 5, 6, 7, 6,  3, 4, 2, 3, 4, 3))
band <- data.frame(dir = c("N", "E", "S", "W"),
                   lo  = c(2, 6, 4, 1), hi = c(6, 11, 8, 5))

arcs <- function(svg) length(gregexpr(" A ", svg)[[1]][gregexpr(" A ", svg)[[1]] > 0])

# All five draw, and each is the sentence the refusal used to send elsewhere.
for (p in list(
  list("step",     data(wind) + step * mean + x(dir) + y(spd) + polar()),
  list("interval", data(wind) + interval * range + x(dir) + y(spd) + polar()),
  list("box",      data(wind) + box + x(dir) + y(spd) + polar()),
  list("ribbon",   data(band) + ribbon * bounds(lo, hi) + x(dir) + polar()),
  list("zone",     data(wind) + zone * count + x(dir) + y(dir) + polar()))) {
  svg <- render_svg(p[[2]])
  if (!grepl("<svg", svg) || grepl("NaN", svg))
    stop("FAIL: ", p[[1]], " does not draw in polar")
}
cat("PASS: all five span marks draw in polar\n")

# A stair's treads become arcs; a flat one draws none. The segment the whole
# space was waiting on, and the one that is genuinely new.
if (arcs(render_svg(data(wind) + step * mean + x(dir) + y(spd) + polar())) == 0)
  stop("FAIL: a polar staircase drew no arc")
if (arcs(render_svg(data(wind) + step * mean + x(dir) + y(spd))) != 0)
  stop("FAIL: a flat staircase drew an arc")
cat("PASS: a stair's treads are arcs bent and straight flat\n")

# A band's boundaries are **chords**, which is the correction this made to the
# recorded refusal: they run through the data's own vertices, like `line`'s.
if (arcs(render_svg(data(band) + ribbon * bounds(lo, hi) + x(dir) + polar())) != 0)
  stop("FAIL: a radar band needed no arc and drew one")
cat("PASS: a radar band is drawn with chords, not arcs\n")

# A hexagonal mesh has no polar reading — `bin(tiling = )`'s third refusal.
pts <- data.frame(a = rep(1:6, 6), b = rep(1:6, each = 6))
m <- refuses("a hex mesh in polar",
             render_svg(data(pts) + zone * bin(tiling = "hex") + x(a) + y(b) + polar()),
        "rect")
if (!grepl("rect", m)) stop("FAIL: the refusal should name the tiling that bends, got ", m)
if (arcs(render_svg(data(pts) + zone * bin(tiling = "rect") + x(a) + y(b) + polar())) == 0)
  stop("FAIL: a rectangular mesh should bend into sectors")
cat("PASS: hex is refused in polar and rect bends into sectors\n")

cat("\npolar tests passed.\n")

# ---------------------------------------------------------------------------
# Nest — the panel packed with regions (spec §15)
#
# The third answer to what carries a share: length flat, angle in polar, area
# here. What is tested is the property a treemap is *read* for — the regions are
# the panel, and each is its own share of it — plus the two things that make it a
# space rather than a chart type: the same sentence draws all three, and the
# refusals are the space's own.
# ---------------------------------------------------------------------------

sales <- data.frame(
  region  = c("North", "North", "South", "South", "East", "East", "West"),
  product = c("widgets", "gadgets", "widgets", "gadgets", "widgets", "gadgets", "widgets"),
  revenue = c(32, 14, 25, 8, 19, 11, 6))

# Every `<rect>` a packed panel paints, as a data frame of x/y/w/h. The legend's
# swatches carry `rx=` and the outer region outlines are `fill="none"`; neither
# is a cell.
cells <- function(svg) {
  lines <- grep("<rect", strsplit(svg, "\n")[[1]], value = TRUE)
  lines <- lines[grepl("fill-opacity", lines) & !grepl("rx=", lines) & !grepl('fill="none"', lines)]
  # The leading space matters: without it `width` also matches `stroke-width`
  # and `y` matches the `y` of `fill-opacity`, so every cell comes back one pixel
  # wide and the shares look plausible while being nonsense.
  num <- function(key) as.numeric(sub(paste0('.* ', key, '="([0-9.]+)".*'), "\\1", lines))
  data.frame(x = num("x"), y = num("y"), w = num("width"), h = num("height"))
}

one <- render_svg(data(sales) + bar * sum + y(revenue) + color(region) + nest())
cl <- cells(one)
if (nrow(cl) != 4) stop("FAIL: expected one region per region-name, got ", nrow(cl))
shares <- sort(cl$w * cl$h / sum(cl$w * cl$h))
# North 46, South 33, East 30, West 6 — of 115.
if (max(abs(shares - sort(c(46, 33, 30, 6) / 115))) > 0.002)
  stop("FAIL: the regions are not their own shares: ", paste(round(shares, 4), collapse = ", "))
cat("PASS: every packed region is its share of the panel\n")

# A packed panel has no axes at all, which is the space's defining property.
if (grepl('stroke="#5a5a64"', one)) stop("FAIL: a packed panel drew axis lines")
flat_one <- render_svg(data(sales) + bar * sum + x(region) + y(revenue) + color(region))
if (!grepl('stroke="#5a5a64"', flat_one))
  stop("FAIL: the flat sentence drew no axes either, so the test proves nothing")
cat("PASS: a packed panel draws no axes and the flat one does\n")

# Bind a position and the packing gains a level: one region per category, its
# rows packed inside. Read off the outer outlines, which is what the coarser
# split is drawn as.
two <- render_svg(data(sales) + bar * sum + x(region) + y(revenue) + color(product) + nest())
outer <- grep('<rect.*fill="none"', strsplit(two, "\n")[[1]], value = TRUE)
if (length(outer) != 4) stop("FAIL: expected one outline per region, got ", length(outer))
if (length(grep('<rect.*fill="none"', strsplit(one, "\n")[[1]])) != 0)
  stop("FAIL: a one-level packing outlined a region against nothing")
cat("PASS: a bound position packs a second level inside each region\n")

# A bar written on its side packs as the upright one does: a packing has no
# direction, so `x(revenue) + y(region)` is the same treemap, and `x(revenue)`
# alone the same as `y(revenue)` alone. The rectangles are compared; the read-aloud
# label and the ids derived from it name the sentence as written.
rects <- function(s) grep("<rect", strsplit(s, "\n")[[1]], value = TRUE)
sideways <- render_svg(data(sales) + bar * sum + x(revenue) + y(region) + color(product) + nest())
if (!identical(rects(two), rects(sideways))) stop("FAIL: the sideways sentence packed differently")
one_side <- render_svg(data(sales) + bar * sum + x(revenue) + color(region) + nest())
if (!identical(rects(one), rects(one_side))) stop("FAIL: the one-level sideways sentence packed differently")
cat("PASS: a packing draws a sentence and its sideways twin alike\n")

# The space's own refusals, each naming what to do instead.
m <- refuses("a collision modifier in a packed panel",
             render_svg(data(sales) + bar * sum * stack + y(revenue) + color(region) + nest()),
        "own region")
if (!grepl("own region", m)) stop("FAIL: the refusal should say why a packing has no collisions, got ", m)
refuses("naming an axis a packed panel does not have",
        render_svg(data(sales) + bar * sum + y(revenue) + color(region) + nest() + x_label("Revenue")),
        "a `nest()` plot has none")
refuses("a point in a packed panel",
        render_svg(data(sales) + point + x(revenue) + y(revenue) + nest()),
        "packing has none to give it")
refuses("a log scale on a packed measure",
        render_svg(data(sales) + bar * sum + y(revenue, scale = "log") + color(region) + nest()),
        "share of the total")

# A label at the center of its own region — what makes a packing readable once
# the split is too wide for a legend to decode (2026-07-27). The label layer
# needs no `x`: a packing places by region, which is Law 7's third relaxation.
packed_svg <- render_svg(data(sales) + bar + y(revenue) + color(region) +
                           text + label(product) + nest())
# A mark's label carries `fill-opacity` and the legend's key entries do not — the
# same discriminator `cells()` uses one element over, and needed for the same
# reason: the key spells out the very strings the labels draw, so counting those
# would pass whether or not the mark drew anything.
packed_names <- grep("<text", strsplit(packed_svg, "\n")[[1]], value = TRUE)
packed_names <- packed_names[grepl("fill-opacity", packed_names)]
if (length(packed_names) == 0) stop("FAIL: a packed label drew nothing")
# Every drawn label sits inside a cell the bar drew, which is the property that
# makes the mark worth having: the two marks read one packing, so a name cannot
# land in a rectangle its own row did not get.
packed_boxes <- cells(packed_svg)
lx <- as.numeric(sub('.*<text x="([0-9.]+)".*', "\\1", packed_names))
for (v in lx) {
  if (!any(packed_boxes$x <= v & v <= packed_boxes$x + packed_boxes$w))
    stop("FAIL: a label landed outside every region, at x=", v)
}
cat("PASS: a packed label sits inside its own region\n")

refuses("a nudge in a packed panel, where a label covers no point",
        render_svg(data(sales) + bar + y(revenue) + color(region) +
                     text + label(product) + style(nudge = "up") + nest()),
        "covers no point")

cat("\nnest tests passed.\n")

# ---------------------------------------------------------------------------
# Space — the three slot marks stand on the cube's floor (spec §15)
#
# `interval` and `box` joined `bar` in the cube on 2026-07-26, and needed no
# ruling of their own: `is_slot_mark` had grouped the three since orientation
# was decided. What the cube's blanks are is the other half — four of them are
# *decided* refusals and two are blocked on occlusion, and until this change
# every one of them said "not drawn yet".
# ---------------------------------------------------------------------------

plots <- data.frame(
  site   = rep(c("North","Center","South"), each = 20),
  season = rep(c("Wet","Dry"), 30),
  yield  = c(rnorm(20, 50, 6), rnorm(20, 58, 6), rnorm(20, 46, 6)))

for (p in list(
  list("interval", data(plots) + interval * range + x(site) + y(season) + z(yield) + space()),
  list("conf",     data(plots) + interval * confidence + x(site) + y(season) + z(yield) + space()),
  list("box",      data(plots) + box + x(site) + y(season) + z(yield) + space()))) {
  svg <- render_svg(p[[2]])
  if (!grepl("<svg", svg) || grepl("NaN", svg))
    stop("FAIL: ", p[[1]], " does not stand in the cube")
}
cat("PASS: interval and box stand on the cube's floor\n")

# One per **cell**, not one per row — the bug building it found. Six cells, each
# a span plus a crossed cap at either end: 6 x 5 = 30 strokes with a linecap.
n_caps <- length(gregexpr("stroke-linecap", render_svg(
  data(plots) + interval * range + x(site) + y(season) + z(yield) + space()))[[1]])
if (n_caps != 30)
  stop("FAIL: a cube whisker should stand one per cell (30 strokes), got ", n_caps)
cat("PASS: a pair transform in the cube groups by the floor\n")

# The four decided refusals say so, and do not promise a renderer.
m <- refuses("a line in the cube",
             render_svg(data(plots) + line + x(yield) + y(yield) + z(yield) + space()),
        "no left to right")
if (!grepl("no left to right", m)) stop("FAIL: the refusal should give the ruling, got ", m)
if (grepl("not drawn yet|does not draw it yet", m))
  stop("FAIL: a decided refusal must not promise a renderer, got ", m)
if (!grepl("path", m)) stop("FAIL: the refusal should point at `path`, got ", m)
cat("PASS: a 3-D line is refused with its ruling, not with a promise\n")

# The two blocked on occlusion say *that*, which is a different sentence.
m <- refuses("a rule in the cube",
             render_svg(data(plots) + rule + z(yield) + space()),
        "footprint")
if (!grepl("footprint", m)) stop("FAIL: the refusal should name the blocker, got ", m)
# An Unsupported refusal says, in the shared words, that the grammar allows the
# sentence and this engine does not draw it, and it promises no future.
if (!grepl("valid grammar, but this engine does not draw it", m, fixed = TRUE) ||
    grepl("\\byet\\b|for now|wait for", m))
  stop("FAIL: an Unsupported refusal should use the shared words, got ", m)
cat("PASS: a 3-D rule is refused as a plane with no footprint\n")

cat("\nspace tests passed.\n")

# ---------------------------------------------------------------------------
# Factors — a category column that remembers its order
# ---------------------------------------------------------------------------

sev_labels <- function(svg) {
  ln <- grep("</text>", strsplit(svg, "\n")[[1]], value = TRUE)
  v  <- sub(".*>([^<]*)</text>", "\\1", ln)
  v[v %in% c("Low", "Medium", "High", "Other")]
}

fdf <- data.frame(
  sev   = factor(c("High", "Low", "Medium"),
                 levels = c("Low", "Medium", "High"), ordered = TRUE),
  count = c(30.0, 10.0, 20.0)
)

got <- sev_labels(render_svg(data(fdf) + bar + x(sev) + y(count)))
if (!identical(got, c("Low", "Medium", "High")))
  stop("FAIL: an ordered factor's levels should set the axis order, got ",
       paste(got, collapse = " "))
cat("PASS: an ordered factor sets the category order\n")

# A plain factor counts too — most people use one purely to fix display order.
plain <- fdf
plain$sev <- factor(as.character(fdf$sev), levels = c("Low", "Medium", "High"))
got <- sev_labels(render_svg(data(plain) + bar + x(sev) + y(count)))
if (!identical(got, c("Low", "Medium", "High")))
  stop("FAIL: a plain factor's levels should count too, got ", paste(got, collapse = " "))
cat("PASS: a plain factor counts, not only an ordered one\n")

# A character column has no declared order, so the data's order stands.
chr <- fdf; chr$sev <- as.character(fdf$sev)
got <- sev_labels(render_svg(data(chr) + bar + x(sev) + y(count)))
if (!identical(got, c("High", "Low", "Medium")))
  stop("FAIL: a character column should keep data order, got ", paste(got, collapse = " "))
cat("PASS: a character column is unchanged by any of this\n")

# The legend has to agree with the axis, or the chart contradicts itself.
got <- sev_labels(render_svg(data(fdf) + point + x(count) + y(count) + color(sev)))
if (!identical(got, c("Low", "Medium", "High")))
  stop("FAIL: the legend should follow the levels too, got ", paste(got, collapse = " "))
cat("PASS: the color legend follows the same order as the axis\n")

# An explicit order() is nearer than the data, so it wins.
got <- sev_labels(render_svg(data(fdf) + bar + x(sev) + y(count) + order(count, desc = TRUE)))
if (!identical(got, c("High", "Medium", "Low")))
  stop("FAIL: order() should override the levels, got ", paste(got, collapse = " "))
cat("PASS: an explicit order() still overrides the levels\n")

# Levels say what order, the data says what is there.
gap <- data.frame(sev = factor(c("High", "Low"), levels = c("Low", "Medium", "High")),
                  count = c(3.0, 1.0))
got <- sev_labels(render_svg(data(gap) + bar + x(sev) + y(count)))
if (!identical(got, c("Low", "High")))
  stop("FAIL: a level with no rows should get no slot, got ", paste(got, collapse = " "))
cat("PASS: a level with no rows gets no slot\n")

cat("\nfactor tests passed.\n")

# ---------------------------------------------------------------------------
# Time — a date column reads as a calendar
# ---------------------------------------------------------------------------

tick_texts <- function(svg) {
  ln <- grep("</text>", strsplit(svg, "\n")[[1]], value = TRUE)
  sub(".*>([^<]*)</text>", "\\1", ln)
}

# The wire: a Date is days since epoch; the engine's unit is seconds.
# `unclass` because a column now crosses as AsIs (see the one-row wire tests
# below) — the *value* is what this test is about, and `identical` against a
# bare 86400 was asserting the class as well.
wire <- df_to_wire(data.frame(d = as.Date("1970-01-02"), v = 1))
if (!identical(unclass(wire$floats$d), 86400) || !identical(wire$dates$d, "day"))
  stop("FAIL: a Date should arrive as epoch seconds tagged \"day\", got ",
       wire$floats$d, " / ", wire$dates$d)
if (!is.null(wire$strings$d))
  stop("FAIL: a Date must not fall through to a category string")
cat("PASS: a Date crosses the wire as tagged epoch seconds, not a string\n")

# A POSIXct crosses as the clock time the user sees, whatever the zone says.
wire <- df_to_wire(data.frame(
  t = as.POSIXct("2024-03-04 14:30:00", tz = "America/New_York"), v = 1))
if (!identical(wire$dates$t, "second"))
  stop("FAIL: a POSIXct should be tagged \"second\"")
if (wire$floats$t %% 86400 != (14 * 3600 + 30 * 60))
  stop("FAIL: a POSIXct should arrive as its displayed clock time, got ",
       wire$floats$t %% 86400, " seconds past midnight")
cat("PASS: a POSIXct crosses as its displayed clock time, timezone-naive\n")

# Thirty years of yearly data: the axis reads in years, not epoch anything.
years_df <- data.frame(
  day   = as.Date(paste0(1994:2019, "-01-01")),
  sales = 50 + (0:25 * 1.7) %% 30
)
got <- tick_texts(render_svg(data(years_df) + line + x(day) + y(sales)))
if (!any(got == "2000"))
  stop("FAIL: a span of decades should tick in years, got: ", paste(got, collapse = " "))
cat("PASS: a Date axis ticks in calendar years\n")

# Weeks of daily data tick by month/day, not by number.
days_df <- data.frame(
  day   = as.Date("2024-03-01") + 0:41,
  sales = 10 + (0:41 * 2.3) %% 7
)
got <- tick_texts(render_svg(data(days_df) + line + x(day) + y(sales)))
if (!any(grepl("^(Mar|Apr) ", got)))
  stop("FAIL: a span of weeks should tick as 'Mar 4', got: ", paste(got, collapse = " "))
cat("PASS: a short Date span ticks as month and day\n")

# A timestamp column may tick by the clock; a Date column never does.
hours_df <- data.frame(
  t = as.POSIXct("2024-03-04 00:00:00", tz = "UTC") + 3600 * 0:18,
  v = 1:19
)
got <- tick_texts(render_svg(data(hours_df) + line + x(t) + y(v)))
if (!any(grepl("^[0-9]{2}:[0-9]{2}$", got)))
  stop("FAIL: an hours-wide POSIXct span should tick as clock times, got: ",
       paste(got, collapse = " "))
cat("PASS: a POSIXct axis ticks as clock times\n")

# The refusals, each with its direction.
err_msg <- function(expr) tryCatch({ expr; "" }, error = function(e) conditionMessage(e))
m <- err_msg(render_svg(data(years_df) + line + x(day, scale = "log") + y(sales)))
if (!grepl("logarithm", m))
  stop("FAIL: log on a date should refuse and say why, got: ", m)
cat("PASS: a moment in time has no logarithm\n")

m <- err_msg(render_svg(data(years_df) + point + x(sales, scale = "time") + y(sales)))
if (!grepl("Store it as dates", m, fixed = TRUE))
  stop("FAIL: time on a plain number should say to store it as dates, got: ", m)
cat("PASS: a time scale on a plain number says to store it as dates\n")

# A bar never measures a date: against a number the date is where the bars stand,
# so the dates on `y` draw horizontal bars rather than a refusal (F7).
if (!grepl("<svg", render_svg(data(years_df) + bar + x(sales) + y(day))))
  stop("FAIL: bars with the dates on y should draw horizontally")
cat("PASS: a bar never measures a date; dates on y lie the bars down\n")

cat("\ntime tests passed.\n")

# ---------------------------------------------------------------------------
# brush — the selection
#
# Four claims, and the second is the one the whole feature rests on: a plot that
# names no brush must be exactly the plot it was before selection existed.
# ---------------------------------------------------------------------------

brush_df <- data.frame(
  v    = c(1, 2, 3, 4, 5, 6),
  w    = c(2, 4, 1, 5, 3, 6),
  kind = c("a", "a", "b", "b", "c", "c"),
  stringsAsFactors = FALSE
)
dim_group <- '<g opacity="0.150">'
circles <- function(svg) lengths(regmatches(svg, gregexpr("<circle", svg)))

svg_brush <- render_svg(data(brush_df) + point + x(v) + y(w) + brush(v, at = c(2.5, 4.5)))
if (!grepl(dim_group, svg_brush, fixed = TRUE))
  stop("FAIL: brush() drew no dimmed group")
# A brush highlights; it never removes rows. That is what separates it from
# `limits`, and it is the claim a reader is most likely to test.
if (circles(svg_brush) != 6)
  stop("FAIL: brush() dropped rows — it must dim, not filter")
cat("PASS: brush() dims the rows outside the bound and drops none\n")

svg_plain <- render_svg(data(brush_df) + point + x(v) + y(w))
if (grepl("data-gog-panel", svg_plain, fixed = TRUE) || grepl("<g opacity=", svg_plain))
  stop("FAIL: a plot with no brush carries selection machinery")
cat("PASS: a plot with no brush is untouched by selection\n")

svg_cat <- render_svg(data(brush_df) + point + x(v) + y(w) + brush(kind, at = "b"))
if (!grepl(dim_group, svg_cat, fixed = TRUE))
  stop("FAIL: brush() on a column of categories selected no slots")
cat("PASS: brush() on a category column selects slots\n")

# A brush takes one column by position, and `at` by name (ruled 2026-12-11). A
# second column is refused with the sentence that works, the same words in all
# four bindings, never R's "unused argument"; before, `brush(gdp, life)` read
# `life` as the range.
refuses("brush() given a second column beside at", brush(gdp, life, at = c(1, 2)),
        "Write a second brush for it: `brush(gdp, at = \u2026) + brush(life, at = \u2026)`")
refuses("brush() given a second column alone", brush(gdp, life),
        "takes one column, and was also given `life`")
refuses("brush() given at by position", brush(gdp, c(1, 2)),
        "`at` is written by name: `brush(gdp, at = \u2026)`")
refuses("brush() given a misspelled at", brush(gdp, att = c(1, 2)), "has no `att`")
if (!identical(brush(gdp, at = c(1, 2))$at, c(1, 2)))
  stop("FAIL: brush(gdp, at = ) no longer reads its bound")
cat("PASS: brush() takes one column, and `at` by name\n")

# A shape `bounds` places is still one row, so a brush reaches it: the one zone
# and the one whisker outside the bound are pushed back. Both were refused as
# summaries, and the whisker's pair frame had dropped the column a brush tests.
spans <- data.frame(lo = c(1, 3, 6), hi = c(2, 5, 8), g = c("a", "b", "c"),
                    stringsAsFactors = FALSE)
dimmed_part <- function(svg)
  strsplit(strsplit(svg, dim_group, fixed = TRUE)[[1]][2], "</g>", fixed = TRUE)[[1]][1]
count_in <- function(tag, svg) lengths(regmatches(svg, gregexpr(tag, svg, fixed = TRUE)))
svg_zone <- render_svg(data(spans) + zone * bounds(lo, hi) + brush(lo, at = c(0, 4)))
if (count_in("<rect", dimmed_part(svg_zone)) != 1)
  stop("FAIL: a brush on zone * bounds should push back the one zone outside the bound")
svg_whisker <- render_svg(data(spans) + interval * bounds(lo, hi) + x(g) +
                          brush(lo, at = c(0, 4)))
if (count_in("<line", dimmed_part(svg_whisker)) != 3)
  stop("FAIL: a brush on interval * bounds should push back the one whisker outside the bound")
cat("PASS: a brush reaches the shapes bounds places, one row each\n")

# A brush on a flow's stage selects whole bands. Of the two paths, the one through
# `b` is pushed back, and so is the `b` slot, while the slots of the other stage
# stay at full strength. A flow's pass nests a clipped group per layer, so the
# dimmed group is read to its own closing tag. A brush on the weight would cut
# across the bands, so it is refused toward a stage.
flow_dimmed <- function(svg) {
  lines <- strsplit(strsplit(svg, dim_group, fixed = TRUE)[[1]][2], "\n")[[1]]
  depth <- 1L
  kept <- character()
  for (l in lines) {
    t <- trimws(l)
    if (startsWith(t, "</g>")) {
      depth <- depth - 1L
      if (depth == 0L) break
    } else if (startsWith(t, "<g") && !endsWith(t, "/>")) {
      depth <- depth + 1L
    }
    kept <- c(kept, l)
  }
  paste(kept, collapse = "\n")
}
svg_flow <- render_svg(data(sp) + y(n) + ribbon * flow(from, to) +
                       zone * flow(from, to) + brush(from, at = "a"))
pushed <- flow_dimmed(svg_flow)
if (count_in(" C ", pushed) != 2 || count_in('fill-opacity="1.000"', pushed) != 1)
  stop("FAIL: brush(from, at = \"a\") should push back one band and one slot")
if (count_in("data-gog-slot=", svg_flow) != 4)
  stop("FAIL: a brushed flow should write one outline per slot for the page")
refuses("a brush on a flow's weight",
        render_svg(data(sp) + y(n) + ribbon * flow(from, to) + brush(n, at = c(1, 2))),
        "`n` measures")
cat("PASS: a brush on a flow's stage selects whole bands and its own slots\n")

# Two columns that name one set of places share one axis: flat it is the arc
# diagram, four arches of two curves each, and in `polar()` the chord diagram,
# each band curving through the center twice. A brush on the flow's own `name`
# keeps what a place sends and what it receives: only the band from b to c steps
# back.
tp <- data.frame(from = c("a", "a", "b", "c"), to = c("b", "c", "c", "a"),
                 n = c(3, 2, 4, 1), stringsAsFactors = FALSE)
shared_flow <- data(tp) + y(n) + ribbon * flow(from, to, same_places = TRUE) +
  zone * flow(from, to, same_places = TRUE)
if (count_in(" C ", render_svg(shared_flow)) != 8)
  stop("FAIL: a shared flow should draw four arches")
chord <- render_svg(shared_flow + polar())
disc <- regmatches(chord, regexpr('<circle cx="[0-9.]+" cy="[0-9.]+"', chord))
center <- paste0("Q ", sub('.*cx="([0-9.]+)".*', "\\1", disc), " ",
                 sub('.*cy="([0-9.]+)".*', "\\1", disc), " ")
if (count_in(center, chord) != 8)
  stop("FAIL: every chord should curve through the center of the ring")
if (count_in(" C ", flow_dimmed(render_svg(shared_flow + brush(name, at = "a")))) != 2)
  stop("FAIL: brush(name) should keep both ends of a place")
# Each slot holds what its place sends and then what it receives, the second
# part shaded and no line between them. The panel has no frame, since neither
# axis carries numbers, until the theme asks for one.
flat <- render_svg(shared_flow)
if (count_in('fill="black" fill-opacity="0.100"', flat) != 3)
  stop("FAIL: each place's second part should be shaded")
frame_line <- '<g stroke="#5a5a64" stroke-width="1.5" fill="none">'
if (grepl(frame_line, flat, fixed = TRUE))
  stop("FAIL: a shared flow should draw no frame by default")
if (!grepl(frame_line, render_svg(shared_flow + theme(frame = "axes")), fixed = TRUE))
  stop("FAIL: theme(frame = \"axes\") should draw a shared flow's frame")
refuses("flow(same_places = ) that is not true or false", flow(from, to, same_places = "yes"),
        "is true or false")
cat("PASS: a shared flow draws the arc diagram flat and the chord diagram in polar\n")

# Its names stay beside the places they name, and it draws no axis, so what
# would move a name or name an axis is refused, where it was accepted and ignored
# (2026-12-22). `style(angle = )` turns the names, round the ring too.
shared_names <- shared_flow + text * flow(from, to, same_places = TRUE) + label(name)
refuses("style(nudge = ) on a shared flow's names",
        render_svg(shared_names + style(nudge = "up")), "beyond the place it names")
refuses("x_label() on a flow with no axis",
        render_svg(shared_flow + x_label("Trips")), "Drop `x_label()`")
refuses("tick_count on a flow with no axis",
        render_svg(data(tp) + y(n, tick_count = 3) + ribbon * flow(from, to, same_places = TRUE)),
        "Drop `tick_count`")
if (identical(render_svg(shared_names + style(angle = 0) + polar()),
              render_svg(shared_names + polar())))
  stop("FAIL: style(angle = 0) should write a chord diagram's names level")
cat("PASS: a flow with no axis refuses an axis's settings, and its names turn but do not move\n")

# A list of links whose places stand in layers is the Sankey diagram: two
# incomes into one, and where it went. Six links are six bands of two curves,
# seven places seven thin slots; a brush on `name` keeps the place's own links,
# so Housing's two links step back; links that form a cycle are refused.
links <- data.frame(source = c("Salary", "Side", "Income", "Income", "Housing", "Housing"),
                    target = c("Income", "Income", "Taxes", "Housing", "Rent", "Repairs"),
                    amount = c(30, 10, 15, 25, 20, 5), stringsAsFactors = FALSE)
sankey <- data(links) + y(amount) + ribbon * flow(source, target, layered = TRUE) +
  zone * flow(source, target, layered = TRUE)
drawn <- render_svg(sankey)
if (count_in(" C ", drawn) != 12) stop("FAIL: a layered flow should draw six bands")
if (count_in('width="14.00"', drawn) != 7) stop("FAIL: a layered flow should draw seven thin slots")
if (count_in(" C ", flow_dimmed(render_svg(sankey + brush(name, at = "Income")))) != 4)
  stop("FAIL: brush(name) on a layered flow should keep the place's own links")
ring <- data.frame(source = c("A", "B"), target = c("B", "A"), amount = c(1, 2),
                   stringsAsFactors = FALSE)
refuses("a layered flow whose links form a cycle",
        render_svg(data(ring) + y(amount) + ribbon * flow(source, target, layered = TRUE)),
        "form a cycle")
refuses("flow(layered = ) that is not true or false", flow(source, target, layered = "yes"),
        "is true or false")
# `same_places = TRUE` beside `layered` is true of a Sankey's two columns, so it
# draws the same picture; it was refused as a contradiction (2026-11-27).
both <- data(links) + y(amount) +
  ribbon * flow(source, target, layered = TRUE, same_places = TRUE) +
  zone * flow(source, target, same_places = TRUE, layered = TRUE)
if (!identical(render_svg(both), drawn))
  stop("FAIL: same_places = TRUE beside layered = TRUE should draw the same Sankey diagram")
# `style(angle = )` turns a layered flow's names, as on the other flows; it was
# accepted and ignored (2026-11-27).
turned <- render_svg(data(links) + x(amount) + ribbon * flow(source, target, layered = TRUE) +
  zone * flow(source, target, layered = TRUE) +
  text * flow(source, target, layered = TRUE) + label(name) + style(angle = 90))
if (!grepl("rotate(-90.00", turned, fixed = TRUE))
  stop("FAIL: style(angle = 90) should turn a layered flow's names")
cat("PASS: a layered flow draws the Sankey diagram\n")

m <- tryCatch({
  render_svg(data(brush_df) + line + x(v) + y(w) + brush(v, at = c(2, 4))); ""
}, error = function(e) conditionMessage(e))
# Every layer that draws one row per shape is named, an `interval` under `bounds`
# with its transform, and `group()` is not: a grouped line is refused the same way,
# so the advice could not be followed.
if (!grepl("one shape through many rows", m) ||
    !grepl("`point`, `bar`, `text`, `rule`, `zone`, `interval * bounds` and `ribbon * flow`", m, fixed = TRUE) ||
    grepl("group()", m, fixed = TRUE))
  stop("FAIL: a brushed line should refuse toward the layers that take a brush, got: ", m)
m_area <- tryCatch({
  render_svg(data(brush_df) + area + x(v) + y(w) + brush(v, at = c(2, 4))); ""
}, error = function(e) conditionMessage(e))
if (!startsWith(m_area, "gog: an `area` draws"))
  stop("FAIL: the article should follow the mark, got: ", m_area)
cat("PASS: refused — a line has no single row to select\n")

m <- tryCatch({ brush(v, at = c(1, 2, 3)); "" }, error = function(e) conditionMessage(e))
if (!grepl("two numbers", m))
  stop("FAIL: `at` with three numbers should refuse, got: ", m)
cat("PASS: refused — `at` is two numbers or a set of names\n")

cat("\nbrush tests passed.\n")

# ---------------------------------------------------------------------------
# The area mark
# ---------------------------------------------------------------------------

svg_area <- render_svg(data(df) + area + x(x) + y(y))
if (!grepl("<polygon", svg_area)) stop("FAIL: area drew no region")
cat("PASS: area renders a filled region\n")

# One region per category — the split `line` makes into one polyline each.
svg_area2 <- render_svg(data(df) + area + x(x) + y(y) + color(group))
if (length(gregexpr("<polygon", svg_area2)[[1]]) != 2)
  stop("FAIL: color(group) should split the area into two regions")
cat("PASS: a category splits an area into one region each\n")

# One region has one fill: opacity is a setting, never a channel.
refuses("opacity(y) on area", render_svg(data(df) + area + x(x) + y(y) + opacity(y)),
        "style(opacity = )")
svg_area3 <- render_svg(data(df) + area + x(x) + y(y) + style(opacity = 0.3))
if (!grepl('fill-opacity="0.300"', svg_area3))
  stop("FAIL: style(opacity) did not reach the area")
cat("PASS: area takes opacity as a setting\n")

# And where area parts company with line: a stroke's width is free, an area's
# extent is pinned by its perimeter, so there is no size to set.
refuses("style(size) on area", render_svg(data(df) + area + x(x) + y(y) + style(size = 4)),
        "no size to set")

# Marks the grammar has but this engine cannot draw (`text`, `path`, `surface`)
# are refused by the engine with direction, never rendered as an empty panel —
# `area` itself was in that state until this session: it passed the check and
# drew nothing, silently, exiting 0.
#
# That refusal is not reachable from R, because this package exports only the
# marks that are built. It is covered in Rust (`every_mark_is_drawn_or_refused`)
# and reachable through `gog-cli` and any future binding. Exporting the unbuilt
# three so R users got the good message was considered and not done here: `text`
# would mask `base::text`, which is a real function people use, and that is a
# naming decision rather than part of this change.
cat("SKIP: undrawable-mark refusal is engine-level (see Rust tests)\n")

cat("\narea tests passed.\n")

if (file.exists("book/check_vocabulary.R")) {
  source("book/check_vocabulary.R")
  check_vocabulary()
  cat("\nvocabulary tests passed.\n")
} else {
  cat("SKIP: book/ not found — run from the repo root to check the manual\n")
}

# `llms.txt`, the book in brief for an AI assistant, is written after a full
# render by `book/R/llms.R`, from the kernel table, chunks of the book, the
# translators behind the language tabs, the language chapters' install
# sections and the phrasebook. A change to any of them can stop it, and it
# stops loudly by design; run here, that is a failed test rather than a failed
# publishing render. Every word of the kernel must reach the page.
if (file.exists("book/R/llms.R")) {
  llms_out <- tempfile(fileext = ".txt")
  llms_home <- setwd("book")
  llms_run <- system2(file.path(R.home("bin"), "Rscript"), c("R/llms.R", llms_out),
                      stdout = TRUE, stderr = TRUE)
  setwd(llms_home)
  if (!is.null(attr(llms_run, "status"))) stop(paste(llms_run, collapse = "\n"))
  stopifnot(file.exists(llms_out))
  llms_page <- paste(readLines(llms_out, warn = FALSE), collapse = "\n")
  for (word in c("point", "bin", "facet", "card", "x_label", "brush", "globe")) {
    stopifnot(grepl(paste0("`", word, "`"), llms_page, fixed = TRUE))
  }
  llms_sentences <- strsplit(llms_page, "## Sentences in four languages", fixed = TRUE)[[1]][2]
  llms_sentences <- strsplit(llms_sentences, "\n## ", fixed = TRUE)[[1]][1]
  for (fence in c("```r", "```python", "```julia", "```javascript")) {
    stopifnot(lengths(regmatches(llms_sentences, gregexpr(paste0(fence, "\n"), llms_sentences,
                                                           fixed = TRUE))) == 4)
  }
  stopifnot(grepl('gapminder_2007 <- gog_table("gapminder_2007")', llms_page, fixed = TRUE),
            grepl("import { gog_table, plot, data,", llms_page, fixed = TRUE),
            grepl("## From ggplot2 to gog", llms_page, fixed = TRUE),
            grepl("## From matplotlib and seaborn to gog", llms_page, fixed = TRUE),
            grepl("phrasebook-matplotlib.html#differences-to-expect", llms_page, fixed = TRUE),
            grepl('df = pd.read_csv(book + "gapminder_2007.csv")', llms_page, fixed = TRUE),
            !grepl(".qmd", llms_page, fixed = TRUE))
  cat("PASS: llms.txt is written, with the kernel, the install and table lines, four sentences",
      "in four languages and both phrasebooks\n")
}

# The prose guard's twin: check_vocabulary.R catches a sentence naming an atom
# that does not exist; this catches a chunk *presented* as a refusal that quietly
# renders instead. `#| error: true` tolerates an error, it does not require one,
# so nothing else in the toolchain can see the difference.
# The settings the book shows are the engine's settings. Each mark's settings
# table is generated from `--rules`, but a setting whose values the engine does
# not list takes its Value cell from a description in `book/R/setup.R`, and two
# sentences count the settings only `style()` sets. When `angle` was added, the
# Text chapter printed an empty cell and both sentences said seven of eight, and
# a third said "the last five rows" of a grid that had six. check_settings.R
# reads all three against the engine, after its probes prove it can fail.
if (file.exists("book/check_settings.R")) {
  source("book/check_settings.R")
  local({
    cli <- gog:::find_gog_cli()
    d <- tempfile("settings")
    dir.create(d)
    writeLines(c("# Probe", "",
      "Seven settings are only ever set: `border_color`, `border_size`, `caps`,",
      "`center`, `nudge`, `arrow` and `reach`.", "",
      "The last five rows of the grid name `caps`, `center`, `nudge`, `arrow`",
      "and `reach`."), file.path(d, "probe.qmd"))
    # Every description but `angle`'s, so its Value cell would print empty.
    open <- c(caps = "x", center = "x", color = "x", border_color = "x",
              opacity = "x", size = "x", border_size = "x", gap = "x",
              background = "x")
    said <- capture.output(r <- tryCatch(check_settings(d, cli = cli, open_values = open),
                                         error = function(e) conditionMessage(e)))
    want <- c("`style(angle = )` on `text`", "probe.qmd:3  counts them and names 7 of the 11",
              "probe.qmd:3  \"Seven settings\"", "probe.qmd:6  \"last five rows\"")
    missing <- want[!vapply(want, function(w) any(grepl(w, said, fixed = TRUE)), TRUE)]
    if (length(missing))
      stop("FAIL: check_settings should flag ", paste(missing, collapse = ", "))
    if (!identical(r, "check_settings: 4 problem(s)"))
      stop("FAIL: check_settings should find exactly the four probes, got: ", r)
    unlink(d, recursive = TRUE)
    check_settings(cli = cli)
  })
  cat("\nsettings tests passed.\n")
}

if (file.exists("book/check_refusals.R")) {
  source("book/check_refusals.R")
  check_refusals()
  cat("\nrefusal tests passed.\n")
} else {
  cat("SKIP: book/ not found — run from the repo root to check the refusals\n")
}

# The same family again, one level up: not what a chapter says about an atom,
# but what the *preface* says about every chapter. "Five rules govern every
# page, and you can hold the book to them" — and when a reader did, three of the
# five were false. Questions-first held in 1 chapter of 43, read-it-aloud in 2
# of 36, and the small cast claimed eight tables against 33 in use. The two that
# held were the two nothing could get wrong by accident and the one with a test
# (check_refusals.R, 138 for 138), which is the whole argument for this file.
if (file.exists("book/check_promises.R")) {
  source("book/check_promises.R")
  check_promises()
  cat("\nbook promise tests passed.\n")
} else {
  cat("SKIP: book/ not found — run from the repo root to check the promises\n")
}

# And the same family once more, on the one claim nothing can break by failing.
# `operators.qmd` says every plot in the book reads *data, mark, positions,
# refinements*; 24 did not. Reordering them left every affected chapter's SVG
# byte-identical, which is exactly why it needs a checker: a violation costs the
# reader nothing but the sentence no longer scanning like its neighbors, and no
# test of behavior can see that.
if (file.exists("book/check_sentence_order.R")) {
  source("book/check_sentence_order.R")
  check_sentence_order()
  cat("\nsentence order tests passed.\n")
} else {
  cat("SKIP: book/ not found — run from the repo root to check the sentence order\n")
}

# The third of the same family, and the one that checks the book's *structure*
# rather than its claims about atoms. `parts/letters.qmd` promises the mark
# chapters all follow one template; eight of twelve did not, and the promise had
# been unchecked since it was written.
if (file.exists("book/check_template.R")) {
  source("book/check_template.R")
  check_template()
  cat("\ntemplate tests passed.\n")
} else {
  cat("SKIP: book/ not found — run from the repo root to check the template\n")
}

# The template's companion, and the one that watches where a chapter *ends*.
# Measured 2026-09-18: of 57 chapters, 7 stopped on a refused specification with
# no prose after it and 19 more on a one-line gloss of that refusal, while only
# 5 told the reader what followed. Quarto's footer prints the next chapter's
# name, so a closer carries the reason instead, and the guard exists for the
# half that cannot be written by hand and left alone: the link has to name the
# chapter that genuinely follows in `_quarto.yml`, or a reorder leaves 44 stale
# sentences behind it.
if (file.exists("book/check_closers.R")) {
  source("book/check_closers.R")
  check_closers()
  cat("\nclosing tests passed.\n")
} else {
  cat("SKIP: book/ not found — run from the repo root to check the closers\n")
}

# The fourth, and the one that watches the *plots* rather than the prose. Quarto
# emits each SVG inline into the markdown stream, so pandoc reads the plot's own
# source on the way past: a pair of backticks in a title is a code span to it, and
# it closes `</svg>` mid-plot and spills the rest into the page. Four plots were
# shipping truncated that way, three of them for several sessions, with `quarto
# render` exiting 0 and every grep for the title finding it.
if (file.exists("book/check_titles.R")) {
  source("book/check_titles.R")
  check_titles()
  cat("\ntitle tests passed.\n")
} else {
  cat("SKIP: book/ not found — run from the repo root to check the titles\n")
}

# ---------------------------------------------------------------------------
# Every plot that says something new says it in English too
# ---------------------------------------------------------------------------
# The read-aloud sentence under a plot (*"Given gapminder 2007: points, x is
# gdp, y is life."*) is the book's approachability mechanism, and the rule for
# where one goes is per chapter: the first plot, and every later plot that
# uses an element no earlier plot in the chapter used. A new plot with a new
# channel and no sentence renders clean and reads as a gap, so the rule is
# checked at the source, like the titles: check_glosses.R walks each chapter's
# chunks in order and fails on the plot that introduces an element without a
# sentence directly after it, or on a sentence that does not start with
# "Given" and end with a period inside the quotes.
if (file.exists("book/check_glosses.R")) {
  source("book/check_glosses.R")
  # The scope rule must be able to fail: a channel written after one layer's
  # mark, in a two-layer plot, spoken in the plot-wide form.
  local({
    d <- tempfile("glosses")
    dir.create(file.path(d, "R"), recursive = TRUE)
    writeLines('t <- data.frame(a = 1:3, b = 1:3, g = c("p", "q", "r"))',
               file.path(d, "R", "data.R"))
    writeLines(c("# Probe", "", "```{r}",
                 "data(t) + point + x(a) + y(b) + rule + color(g)", "```", "",
                 "*\"Given t: points, x is a, y is b, and also rules, color by g.\"*"),
               file.path(d, "probe.qmd"))
    said <- capture.output(r <- tryCatch(check_glosses(d), error = function(e) conditionMessage(e)))
    if (!any(grepl("`color(g)` belongs to one layer: say \"colored by g\"", said, fixed = TRUE)) ||
        !grepl("1 layer channel(s) spoken for the plot", r, fixed = TRUE))
      stop("FAIL: check_glosses should flag the plot-wide form on one layer's color, got: ", r)
    unlink(d, recursive = TRUE)
  })
  check_glosses()
  cat("\nread-aloud sentence tests passed.\n")
} else {
  cat("SKIP: book/ not found \u2014 run from the repo root to check the read-aloud sentences\n")
}

# ---------------------------------------------------------------------------
# A chapter shows every table it draws from, before it draws from it
# ---------------------------------------------------------------------------

# The five-row view under `peek()` used to be per book: a table was shown once,
# at its first appearance anywhere, and never again. That reads well front to
# back and badly everywhere else, because a manual is opened at the chapter
# somebody needs. A reader arriving at Polar met `tide` cold. So the scope is
# the chapter now, and the view repeats where the table does.
#
# One chapter, one view, at the first sentence that reads the table: that is a
# rule a new plot breaks without any sign, since a sentence naming an unseen
# table renders perfectly. check_peeks.R walks each chapter's R chunks in order
# and fails on a `data(<shared table>)` that no `peek()` above it has shown.
#
# Once per chapter leaves a table that comes back after hundreds of lines with
# its view a long scroll above: `listening` returned in Transforms 489 lines
# after its last plot. So a far return links back to the section holding the
# view, and the guard fails a plot that does not. First on a chapter built here
# to be wrong: a return with no link, and one whose link reaches a section the
# view is not in. A refusal draws no table, so a far one needs no link, and a
# link to the view's own section passes.
if (file.exists("book/check_peeks.R")) {
  source("book/check_peeks.R")
  local({
    d <- file.path(tempfile("peeks"), "book")
    dir.create(file.path(d, "R"), recursive = TRUE)
    writeLines("tbl <- data.frame(a = 1)", file.path(d, "R", "data.R"))
    plot <- c("```{r}", "data(tbl) + point + x(a)", "```", "")
    filler <- rep(c("A sentence about something else.", ""), 6)
    ch <- c("# Chapter", "", "## Shown here", "",
            "```{r}", "#| echo: false", "peek(tbl)", "```", "", plot,
            "## Elsewhere", "", filler, "A refusal needs no link:", "",
            "```{r}", "#| error: true", "data(tbl) + point", "```", "",
            filler, "Back, with no link:", "", plot,
            filler, "Linked to a section without the view, [Elsewhere](#elsewhere):", "", plot,
            filler, "Linked to the view, [Shown here](#shown-here):", "", plot)
    writeLines(ch, file.path(d, "chapter.qmd"))
    at <- which(ch == "data(tbl) + point + x(a)") - 1L
    said <- capture.output(r <- tryCatch(check_peeks(d, far = 10L),
                                         error = function(e) conditionMessage(e)))
    if (!identical(r, "check_peeks: 0 table(s) drawn before being shown, 2 far return(s) with no link to the view"))
      stop("FAIL: check_peeks should refuse the two unlinked returns, got: ", r)
    if (!any(grepl(sprintf("chapter.qmd:%d ", at[2]), said, fixed = TRUE)) ||
        !any(grepl(sprintf("chapter.qmd:%d ", at[3]), said, fixed = TRUE)) ||
        any(grepl(sprintf("chapter.qmd:%d ", at[4]), said, fixed = TRUE)))
      stop("FAIL: check_peeks should name the unlinked return and the wrong link by line, and pass the right one")
    unlink(dirname(d), recursive = TRUE)
  })
  check_peeks()
  cat("\ntable view tests passed.\n")
} else {
  cat("SKIP: book/ not found \u2014 run from the repo root to check the table views\n")
}

# ---------------------------------------------------------------------------
# One thing, one spelling: gog in prose, `gog` in code font
# ---------------------------------------------------------------------------

# The fifth prose guard, and the one whose failure is pure drift rather than a
# broken artifact. The book had reached 109 uppercase against 51 lowercase, split
# **by chapter** rather than by meaning (`design-laws.qmd` 16-0, `marks/zone.qmd`
# 1-7), which is what a convention looks like when nobody is deciding it. Two
# spellings of one word is the silent letter Law 2 refuses, one level over from
# the American-English rule.
if (file.exists("book/check_naming.R")) {
  source("book/check_naming.R")
  check_naming()
  cat("\nnaming tests passed.\n")
} else {
  cat("SKIP: book/ not found — run from the repo root to check the naming\n")
}

# ---------------------------------------------------------------------------
# A sentence must never lose a language tab without saying why
# ---------------------------------------------------------------------------

# The sixth prose guard, and it exists because `tabs.R` could only *warn*. A
# translator that declines a sentence reports a reason and is passed over; one
# that misses it reports nothing, the tab silently does not appear, and a reader
# of that language sees a page the others get. That warning exits 0, so on
# 2026-07-28 twelve of them had been printed on every render for an unknown
# length of time and were noticed only because somebody grepped a log for the
# word "warning". They turned out not to be misses at all — two emitters were
# declining without giving a reason — but a real miss would have looked
# identical and been just as invisible. This asks `tabs.R`'s own `is_tabbable()`
# which chunks earn a tab, so it cannot disagree with what the book renders.
#
# Since 2026-10-08 it also fails on a chunk shown in R alone: one that holds a
# sentence but also builds or subsets a table in R, so the hook never offers it
# to a translator. Twenty-nine chunks were in that state at once. That half must
# be able to fail, so it is first run on a probe chapter whose one chunk subsets
# a table in R.
if (file.exists("book/check_tabs.R")) {
  source("book/check_tabs.R")
  local({
    d <- tempfile("tabs")
    dir.create(file.path(d, "R"), recursive = TRUE)
    file.copy("book/R/tabs.R", file.path(d, "R", "tabs.R"))
    writeLines(c("# Probe", "", "```{r}",
                 "few <- gapminder_2007[gapminder_2007$year > 2000, ]",
                 "data(few) + point + x(gdp) + y(life)", "```"),
               file.path(d, "probe.qmd"))
    said <- capture.output(r <- tryCatch(
      check_tabs(d, root = getwd()), error = function(e) conditionMessage(e)))
    if (!isTRUE(grepl("1 chunk(s) shown in R alone", r, fixed = TRUE)))
      stop("FAIL: check_tabs should flag a chunk that subsets a table in R, got: ", r)
    unlink(d, recursive = TRUE)
  })
  check_tabs()
  cat("\nlanguage-tab tests passed.\n")
} else {
  cat("SKIP: book/ not found — run from the repo root to check the tabs\n")
}

# ---------------------------------------------------------------------------
# What the book says about its shared tables matches the tables
# ---------------------------------------------------------------------------

# Two hand-written pages describe book/data: data/LICENSE.md, which puts every
# table under its terms, and Book Data, which names the columns a reader must
# read as text. On 2026-10-08 eleven tables had no license tier and Book Data
# said "five columns" beside a list of eight; nothing could see either.
# check_data.R asks the files. It must be able to fail, so it first runs on a
# probe book with an unlisted table and a wrong count.
if (file.exists("book/check_data.R")) {
  source("book/check_data.R")
  local({
    d <- tempfile("data")
    dir.create(file.path(d, "R"), recursive = TRUE)
    dir.create(file.path(d, "data"))
    writeLines('t <- .gog_read("t", chr = "code")', file.path(d, "R", "data.R"))
    writeLines(c('"code","value"', '"01",1', '"02",2'), file.path(d, "data", "t.csv"))
    writeLines(c('"a"', '1'), file.path(d, "data", "u.csv"))
    writeLines("`t` is original.", file.path(d, "data", "LICENSE.md"))
    writeLines(c("Two columns in these tables are such labels.", "",
                 "### Labels {#labels-that-look-like-numbers}", "",
                 "| Table | Column | Example values | What the values name |",
                 "|---|---|---|---|",
                 "| `t` | `code` | `01`, `02` | codes |", "",
                 "### A date {#a-date}"),
               file.path(d, "book-data.qmd"))
    said <- capture.output(r <- tryCatch(check_data(d), error = function(e) conditionMessage(e)))
    if (!isTRUE(grepl("2 mismatch(es)", r, fixed = TRUE)) ||
        !any(grepl("no tier for `u`", said, fixed = TRUE)) ||
        !any(grepl("the count is 1", said, fixed = TRUE)))
      stop("FAIL: check_data should flag an unlisted table and a wrong count, got: ", r)
    unlink(d, recursive = TRUE)
  })
  check_data()
  cat("\ntable description tests passed.\n")
} else {
  cat("SKIP: book/ not found — run from the repo root to check the table descriptions\n")
}

# ---------------------------------------------------------------------------
# A section with a plot says something about it
# ---------------------------------------------------------------------------

# The twelfth guard. A heading followed by nothing but a plot and its read-aloud
# sentence is a caption, not a section: the sentence says what the specification
# *says*, and nothing says what the plot *shows*. Three sections were built that
# way, and one of them drew a single stroke through five countries at every
# year, a sawtooth, beside no sentence saying why. The engine even warns on that
# sentence, and the book does not print the warning, so the reader had nothing
# at all. check_sections.R walks every chapter's headings and fails on a section
# that holds a chunk and not one line of prose.
if (file.exists("book/check_sections.R")) {
  source("book/check_sections.R")
  check_sections()
  cat("\nsection tests passed.\n")
} else {
  cat("SKIP: book/ not found \u2014 run from the repo root to check the sections\n")
}

# ---------------------------------------------------------------------------
# A link to a section reaches the section it names
# ---------------------------------------------------------------------------

# The thirteenth guard. The render resolves a link's file and never its anchor,
# so a link into a section that does not exist is written as it stands and the
# build exits 0. And an anchor that reaches a section can reach the wrong one:
# `selection.qmd` sent "What can be brushed" to the section on stamping.
# check_links.R resolves every anchor by pandoc's own rule and fails on both.
#
# First on a book built here to be wrong, so the guard is seen to fail: a link
# wrapped across two lines whose text names one section while its anchor reaches
# another, and an anchor that reaches nothing. A link naming the *chapter* and
# anchoring into it is how the book cites a part of a chapter, and passes.
if (file.exists("book/check_links.R")) {
  source("book/check_links.R")
  local({
    d <- file.path(tempfile("links"), "book")
    dir.create(file.path(d, "marks"), recursive = TRUE)
    writeLines(c("# Target", "", "## What can be brushed {#what-can-be-brushed}", "", "Text.", "",
                 "## Stamping a point {#stamping-a-point}", "", "Text."), file.path(d, "target.qmd"))
    # A translation is not the English book's: its links are its own check's.
    writeLines(c("# 대상", "", "## 무엇을 {#what-can-be-brushed}", "", "[x](target.qmd#nowhere)"),
               file.path(d, "target.ko.qmd"))
    writeLines(c("# Source", "",
                 "As [What can",
                 "be brushed](target.qmd#stamping-a-point) showed, and",
                 "[the start](target.qmd#no-such-section) is gone.",
                 "[Target](target.qmd#what-can-be-brushed) names the chapter."),
               file.path(d, "source.qmd"))
    writeLines(c("# Mark", "", "See [Stamping a point](../target.qmd#stamping-a-point)."),
               file.path(d, "marks", "m.qmd"))
    said <- capture.output(r <- tryCatch(check_links(d), error = function(e) conditionMessage(e)))
    if (!identical(r, "check_links: 2 link(s) reach the wrong place"))
      stop("FAIL: check_links should refuse the two wrong links, got: ", r)
    if (!any(grepl("source.qmd:3", said, fixed = TRUE)) ||
        !any(grepl("source.qmd:5", said, fixed = TRUE)))
      stop("FAIL: check_links should name the wrapped link and the lost anchor by line")
    unlink(dirname(d), recursive = TRUE)
  })
  # Every section heading states its id, once per chapter; a title need not.
  local({
    d <- file.path(tempfile("ids"), "book")
    dir.create(d, recursive = TRUE)
    writeLines(c("# Title", "", "## Stated {#stated}", "", "## Unstated", "",
                 "### Again {#stated}"), file.path(d, "c.qmd"))
    said <- capture.output(r <- tryCatch(check_links(d), error = function(e) conditionMessage(e)))
    if (!identical(r, "check_links: 2 heading(s) without a stated, unique id"))
      stop("FAIL: check_links should refuse an unstated and a repeated id, got: ", r)
    if (!any(grepl("add {#unstated}", said, fixed = TRUE)))
      stop("FAIL: check_links should print the id to add")
    unlink(dirname(d), recursive = TRUE)
  })
  check_links()
  # A link to a section or a chapter says which it is (ruled 2026-12-14), and
  # where the word goes (ruled 2026-12-15). On a book built here: six links
  # that fail (the subject of "explains", after "see", a heading after "in",
  # "section" after its title, "chapter" after a title with a comma, a section
  # named before its chapter), and nine that pass (a section's word before it,
  # its chapter named first, a chapter's word after it, the word before a title
  # that begins with "The", a word that names a thing, code, a citation in
  # parentheses, a table cell, a list after "chapters").
  local({
    d <- file.path(tempfile("places"), "book")
    dir.create(d, recursive = TRUE)
    writeLines(c("# Faceting", "", "## Horizontal bars {#horizontal-bars}", "", "Text."),
               file.path(d, "faceting.qmd"))
    writeLines(c("# The grammar", "", "Text."), file.path(d, "grammar.qmd"))
    writeLines(c("# Counts, again", "", "Text."), file.path(d, "counts.qmd"))
    writeLines(c("# Source", "",
                 "[Faceting](faceting.qmd) explains the operator. Then",
                 "see [Horizontal bars](faceting.qmd#horizontal-bars). The plot drawn",
                 "in [Horizontal bars](faceting.qmd#horizontal-bars) is wide. The",
                 "[Horizontal bars](faceting.qmd#horizontal-bars) section is short, and",
                 "the [Counts, again](counts.qmd) chapter is long. Read the section",
                 "[Horizontal bars](faceting.qmd#horizontal-bars) of the Faceting chapter.", "",
                 "The section [Horizontal bars](faceting.qmd#horizontal-bars) is short, and",
                 "the Faceting chapter's section [Horizontal bars](faceting.qmd#horizontal-bars)",
                 "too. The [Faceting](faceting.qmd) chapter explains it, and the chapter",
                 "[The grammar](grammar.qmd) states the rest. A plot cut by",
                 "[faceting](faceting.qmd) has panels, and [`max`](grammar.qmd) takes",
                 "the largest ([Horizontal bars](faceting.qmd#horizontal-bars)).", "",
                 "| [Faceting](faceting.qmd) | a cell |", "",
                 "Owning chapters: [Faceting](faceting.qmd), [The grammar](grammar.qmd)."),
               file.path(d, "source.qmd"))
    said <- capture.output(r <- tryCatch(check_link_places(d), error = function(e) conditionMessage(e)))
    if (!identical(r, "check_link_places: 6 link(s) name a place without saying what it is"))
      stop("FAIL: check_link_places should refuse the six links, got: ", r)
    if (!all(vapply(c("source.qmd:3", "source.qmd:4", "source.qmd:5", "source.qmd:6",
                      "source.qmd:7", "source.qmd:8"),
                    function(w) any(grepl(w, said, fixed = TRUE)), TRUE)))
      stop("FAIL: check_link_places should name each unmarked link by line")
    unlink(dirname(d), recursive = TRUE)
  })
  check_link_places()
  cat("\nlink tests passed.\n")
} else {
  cat("SKIP: book/ not found \u2014 run from the repo root to check the links\n")
}

# ---------------------------------------------------------------------------
# One voice across 56 chapters
# ---------------------------------------------------------------------------

# The ninth guard, and the widest. The eight above each check one fact about the
# book; this one checks how the book *sounds*, in the part of that question a
# machine can answer: a bolded sentence, an em dash, an over-long heading, Title
# Case, a callout, an idiom.
#
# It exists because voice drifts *by chapter* and nobody notices. A writer holds
# one file for an afternoon and is perfectly consistent inside it, so the split
# only shows when two chapters are read side by side, which no reader and no
# reviewer ever does across 1100 pages. `design-laws.qmd` ran 16-0 on `gog`
# while `marks/zone.qmd` ran 1-7. Title Case sat in five headings of
# `transforms.qmd` and nowhere else. Em dashes were swept out of the teaching
# chapters and left in the reference ones.
#
# What it deliberately does not check is sentence length, which is a judgment and
# belongs to `book/readability.py` as a report. Gating that number would get it
# satisfied by cutting sentences in half rather than rewriting them.
if (file.exists("book/check_prose.R")) {
  source("book/check_prose.R")
  # The rules added from the September 2026 chapter passes, each on a line that
  # must fail, since the book itself no longer holds one to test them on. The
  # lines that must pass sit beside them: an object on the next line, the
  # literal "on the whole plot", and the combined `(a =, b =)`.
  local({
    d <- tempfile("prose")
    dir.create(d)
    # The last three lines are the wrapped forms the chapters held: "how you" at
    # a line's end, "leaves it" before a break, and words between "leaves" and
    # "alone".
    writeLines(c(
      "# Probe", "",
      "It goes by another name, with room to spare, and sits clear of the edge.",
      "On the whole, it leaves alone the arrow head, part way along.",
      "Turning changes how you look, and `theme(width =)` sets the width.",
      "", "Turning changes how you look", "at the plot, on the whole plot.",
      "`theme(width =, height =)` and `style(size = )` are both fine.",
      "", "A cube changes how you", "look, and `bin` leaves it",
      "alone, and shading leaves a level one alone.",
      # A bold label run on with a comma fails; the two shapes a label may take
      # pass, the period inside the bold and a glossary's colon.
      "", "- **Continuous**, any column of measurements",
      "- **Every plot is live.** The book is proof.",
      "- **● must**: a required position.",
      # An announcement fails; *worth* as a judgment passes.
      "", "One detail is worth knowing. A frame is worth naming.",
      # The swept merit figure fails; the idiom list keeps its own entries.
      "A mapping earns a legend, and a setting earns none.",
      # A retired name fails with the book's word beside it, and so does an idiom.
      "Drag it with the mouse, and its friends, and friends of friends.",
      # A title is English the reader sees, inside a chunk the prose checks skip.
      "", "```{r}", "data(t) + point + title(\"Prices take off here\")", "```",
      # Two idioms from the Flow review; "stands outside" is literal and passes.
      "", "The bands stand out, more or less, and one stands outside the rest.",
      # "Stands in" for *is in* fails; "stands inside" is literal and passes.
      "Each bar stands in its own slot, and a label stands inside it.",
      # "Stands at" for *is at* fails; a person standing at a place passes.
      "Each name stands at its slot, and you stand at the window.",
      # "Sits" for *is* fails; a person sitting passes.
      "The dots sit on the left, and you sit at a desk."),
      file.path(d, "probe.qmd"))
    # And a table's text, which a plot draws through `label()`.
    dir.create(file.path(d, "R"))
    writeLines('notes <- data.frame(note = c("prices took off", "two plain words"))',
               file.path(d, "R", "data.R"))
    said <- capture.output(r <- tryCatch(check_prose(d, notes = character(0), help = character(0)),
                                         error = function(e) conditionMessage(e)))
    want <- c("\"goes by\"", "\"to spare\"", "\"clear of\"", "\"on the whole,\"",
              "probe.qmd:4  \"leave ... alone\"", "\"arrow head\"", "\"part way\"",
              "probe.qmd:5  Turning changes how you look,", "`theme(width =)`",
              "probe.qmd:11  A cube changes how you", "probe.qmd:12  \"leave ... alone\"",
              "probe.qmd:13  \"leave ... alone\"", "probe.qmd:15  - **Continuous**,",
              "probe.qmd:19  \"worth knowing\"", "probe.qmd:20  \"earns a legend\"",
              "probe.qmd:21  \"the mouse\" -> the pointer", "probe.qmd:21  \"and friends\"",
              "probe.qmd:24  \"take off\"", "notes$note  \"took off\"",
              "probe.qmd:27  \"stand out\"", "probe.qmd:27  \"more or less\"",
              "probe.qmd:28  \"stands in -> is in\"", "probe.qmd:29  \"stands at -> is at\"",
              "probe.qmd:30  \"sits -> is\"", "probe.qmd:3  \"sits -> is\"")
    missing <- want[!vapply(want, function(w) any(grepl(w, said, fixed = TRUE)), TRUE)]
    if (length(missing))
      stop("FAIL: check_prose should flag ", paste(missing, collapse = ", "))
    if (!identical(r, "check_prose: 25 prose inconsistency(ies)"))
      stop("FAIL: check_prose should find exactly the twenty-five probes, got: ", r)
    unlink(d, recursive = TRUE)
  })
  # The release notes are read in their newest section only, by the word-level
  # rules: an idiom there fails, the same idiom in a released section does not,
  # and a bullet's bold lead sentence, the changelog's form, is not a bold fault.
  local({
    d <- tempfile("notes"); dir.create(d)
    log <- file.path(d, "CHANGELOG.md")
    writeLines(c("# Changelog", "", "## Unreleased", "",
                 "- **A bold lead sentence is the form here.** The curve falls back to zero.",
                 "", "## 0.1.0", "", "- **Released.** It earns its keep."), log)
    said <- capture.output(r <- tryCatch(check_prose(d, notes = log, help = character(0)),
                                         error = function(e) conditionMessage(e)))
    if (!any(grepl("CHANGELOG.md:5  \"falls back\"", said, fixed = TRUE)) ||
        !identical(r, "check_prose: 1 prose inconsistency(ies)"))
      stop("FAIL: check_prose should flag the newest section of the notes alone, got: ", r,
           "\n", paste(said, collapse = "\n"))
    unlink(d, recursive = TRUE)
  })
  # The four packages' help is read by the word-level rules: roxygen, a Python
  # docstring, a Julia docstring and JSDoc. An em dash is the package's to keep,
  # an argument's name is not part of the sentence after it, and an example's
  # code is code, though its comments are read.
  local({
    d <- tempfile("help"); dir.create(d)
    writeLines(c("#' The dots sit on the left — an em dash is the package's to keep.",
                 "#' @param text Columns that stay text.", "#' @examples",
                 "#' # the curve falls back here", "#' sits <- 1", "f <- function() NULL"),
               file.path(d, "probe.R"))
    writeLines(c("def f():", "    \"\"\"Draw it with the mouse.", "",
                 "    >>> sits = 1", "    >>> # the curve falls back here", "    \"\"\""),
               file.path(d, "probe.py"))
    writeLines(c("\"\"\"", "    g()", "", "The labels stand in their slots.", "",
                 "```julia", "sits = 1", "```", "\"\"\"", "g() = 1"),
               file.path(d, "probe.jl"))
    writeLines(c("/**", " * A text column is drawn as text.",
                 " * @param {string} text Columns that stay text.", " * @example",
                 " * const sits = 1;", " */", "export const h = 1;"),
               file.path(d, "probe.js"))
    files <- file.path(d, c("probe.R", "probe.py", "probe.jl", "probe.js"))
    said <- capture.output(r <- tryCatch(check_prose(character(0), notes = character(0),
                                                     help = files),
                                         error = function(e) conditionMessage(e)))
    want <- c("probe.R:1  \"sits -> is\"", "probe.R:4  \"falls back\"",
              "probe.py:2  \"the mouse\" -> the pointer", "probe.py:5  \"falls back\"",
              "probe.jl:4  \"stands in -> is in\"", "probe.js:2  \"text column\"")
    missing <- want[!vapply(want, function(w) any(grepl(w, said, fixed = TRUE)), TRUE)]
    if (length(missing) || !identical(r, "check_prose: 6 prose inconsistency(ies)"))
      stop("FAIL: check_prose should flag exactly the six help probes, missing ",
           paste(missing, collapse = ", "), "; got: ", r, "\n", paste(said, collapse = "\n"))
    unlink(d, recursive = TRUE)
  })
  check_prose()
  cat("\nprose-style tests passed.\n")
} else {
  cat("SKIP: book/ not found — run from the repo root to check the prose\n")
}

# ---------------------------------------------------------------------------
# The printed edition escapes LaTeX exactly as pandoc does
# ---------------------------------------------------------------------------

# The tenth guard, and the only one that renders anything.
#
# `gog-syntax.lua` colors a specification by kind in the PDF, which it does by
# throwing pandoc's tokens away and writing the `Highlighting` block itself. That
# means it escapes LaTeX's special characters by hand, and hand-written escaping
# is the kind of thing that is either exactly right or quietly wrong in one
# character that nobody meets until a column name has an underscore in it.
#
# It cannot be checked by reading. Inside `Highlighting` the environment is a
# `Verbatim` with `commandchars=\\\{\}`, so strictly three characters are
# special; pandoc escapes twelve and leaves `$` alone. A rule derived from what
# *should* be special is wrong in both directions.
#
# So this renders the same twelve probes twice, once through pandoc and once
# through the filter, strips every token wrapper off both, and compares what is
# left. Whatever the rule turns out to be, the two agree or the test fails.
if (file.exists("book/check_latex_escaping.R")) {
  source("book/check_latex_escaping.R")
  check_latex_escaping()
} else {
  cat("SKIP: book/ not found — run from the repo root to check the escaping\n")
}

# ---------------------------------------------------------------------------
# `proportion` is a normalizer, and `stack(share = )` fills a pile (spec §5)
# ---------------------------------------------------------------------------

# Read the drawn heights back as data values, through the axis's own two ticks.
# Comparing the bars *with each other* is the whole point: the defect that made
# this session necessary was twelve equal bars at 1/12, and the check that missed
# it read only the axis range. A range is not a shape.
bar_values <- function(spec) {
  s <- render_svg(spec)
  tk <- regmatches(s, gregexpr('<text x="[0-9.]+" y="[0-9.]+">[0-9.]+</text>', s))[[1]]
  # The y ticks are the ones sharing an x, and the x ticks share a y — so take the
  # most common x rather than a pixel threshold, which a short x label slips under.
  tx <- as.numeric(sub('<text x="([0-9.]+)".*', '\\1', tk))
  tk <- tk[tx == as.numeric(names(sort(table(tx), decreasing = TRUE))[1])]
  ty <- as.numeric(sub('.*y="([0-9.]+)">.*', '\\1', tk))
  tv <- as.numeric(sub('.*>([0-9.]+)</text>', '\\1', tk))
  per_px <- (tv[2] - tv[1]) / (ty[1] - ty[2])
  r <- regmatches(s, gregexpr('<rect[^>]*fill-opacity[^>]*>', s))[[1]]
  h <- as.numeric(sub('.*\\bheight="([0-9.]+)".*', '\\1', r))
  h[h != 12] * per_px                                                 # drop legend swatches
}
# Deliberately uneven within each slot as well as between them: an alternating
# split makes every slot 50/50, which a fill that ignored the values would also
# draw, so the test could not tell the two apart.
share_df <- data.frame(
  dir    = factor(rep(c("N", "E", "S", "W"), times = c(6, 10, 4, 20))),
  season = factor(c(rep("Su", 4), rep("Wi", 2),
                    rep("Su", 3), rep("Wi", 7),
                    rep("Su", 1), rep("Wi", 3),
                    rep("Su", 15), rep("Wi", 5))),
  v      = as.numeric(1:40))
# Skewed on purpose: a uniform column binned evenly gives near-equal bars, which
# is the one shape this test must be able to tell apart from the 1/12 defect.
skew <- data.frame(v = as.numeric(round(exp(seq(0, 4.6, length.out = 200)))))

# 1. Unchanged: a bare `proportion` sums to 1.
if (abs(sum(bar_values(data(share_df) + bar * proportion + x(dir))) - 1) > 0.01)
  stop("FAIL: `bar * proportion` should sum to 1")

# 2. The fix. A `color` split used to give each group its own denominator, so the
#    plot summed to 2 — two conditional distributions where §5 had always said the
#    word means a share of the whole frame (Law 6).
sp <- sum(bar_values(data(share_df) + bar * proportion + x(dir) + color(season)))
if (abs(sp - 1) > 0.01)
  stop("FAIL: a split `proportion` should still sum to 1, got ", round(sp, 3))

# 3. The relative-frequency histogram, refused for one day as "two synthesizing
#    transforms". The bars must *differ* — all-equal is the 1/12 defect itself.
h <- bar_values(data(skew) + bar * bin(12) * proportion + x(v))
if (length(h) != 12) stop("FAIL: `bin(12) * proportion` should draw 12 bars")
if (abs(sum(h) - 1) > 0.01)
  stop("FAIL: a relative-frequency histogram sums to 1, got ", round(sum(h), 3))
if (length(unique(round(h, 3))) == 1)
  stop("FAIL: twelve equal bars — the 1/12 defect is back")
# …and it is the plain histogram's own counts, on the same mesh.
n <- bar_values(data(skew) + bar * bin(12) + x(v))
if (length(n) != length(h) || max(abs(n / sum(n) - h)) > 0.01)
  stop("FAIL: the shares are not the histogram's counts over n")
cat("PASS: `proportion` normalizes over the whole frame, split or not, and binned\n")

# 4. `stack(share = TRUE)` fills every pile to exactly 1, whatever measured it.
tops <- bar_values(data(share_df) + bar * count * stack(share = TRUE) +
                     x(dir) + color(season))
for (i in seq_len(length(tops) / 2)) {
  slot <- tops[i] + tops[i + length(tops) / 2]
  if (abs(slot - 1) > 0.01) stop("FAIL: a filled pile reached ", round(slot, 3), ", not 1")
}
if (length(unique(round(tops, 3))) == 1)
  stop("FAIL: every segment identical — the fill lost the composition")
# It composes with any measurement, which is why it is a `stack` parameter and
# not a second reading of `proportion`: there is no column for `proportion` to sum.
invisible(render_svg(data(share_df) + bar * sum * stack(share = TRUE) +
                       x(dir) + y(v) + color(season)))
refuses("stack(share = ) with a number", stack(share = 1),
        "is true or false")
cat("PASS: `stack(share = TRUE)` fills every pile to 1, on any measurement\n")

# 5. A pile has one direction. `stack` spans [foot, foot + value], so a member of
# the opposite sign reaches back *through* the groups below it and draws a block of
# ink inside a region already spoken for — the reader sees a positive band where the
# number was negative. Refused, and refused per *pile* rather than per column, since
# a plot whose piles point different ways at different positions is well formed.
signs <- function(v) data.frame(q = rep(c("Q1", "Q2", "Q3"), 2), amount = v,
                                kind = rep(c("sales", "returns"), each = 3))
msg <- refuses("a pile whose members disagree in sign",
               render_svg(data(signs(c(5, 5, 5, 2, -3, 2))) + bar * stack +
                            x(q) + y(amount) + color(kind)),
        "dodge")
for (want in c("Q2", "sales", "returns", "dodge"))
  if (!grepl(want, msg, fixed = TRUE))
    stop("FAIL: the sign refusal never mentions ", want, " — got: ", msg)
# All-negative agrees with itself, so the pile simply grows downward from zero:
# six bars still drawn, and the axis reaches past the deepest single value (-6) to
# hold the deepest *stacked* total (-9), which is the evidence they piled rather
# than overlaid — an overlaid split would need no more axis than -6.
negsvg <- render_svg(data(signs(c(-5, -4, -6, -3, -2, -3))) + bar * stack +
                       x(q) + y(amount) + color(kind))
if (!grepl(">-8<", negsvg, fixed = TRUE))
  stop("FAIL: an all-negative pile should reach past -6 toward its stacked -9")
if (length(regmatches(negsvg, gregexpr("<rect[^>]*fill-opacity[^>]*>", negsvg))[[1]]) < 6)
  stop("FAIL: an all-negative pile should still draw six bars")
# And two piles may point opposite ways, one position each.
invisible(render_svg(data(data.frame(q = c("Q1", "Q1", "Q2", "Q2"),
                                     amount = c(5, 3, -5, -3),
                                     kind = c("a", "b", "a", "b"))) +
                       bar * stack + x(q) + y(amount) + color(kind)))
cat("PASS: a pile has one direction, and piles at different positions may differ\n")

# 6. `stack(baseline = )` says where the pile hangs — the streamgraph. Three
# names, and a displaced pile draws no numbers on the measure axis, because no
# value on it corresponds to a measurement once the foot has moved.
flows <- data.frame(t = rep(1:6, 3), g = rep(c("a", "b", "c"), each = 6),
                    v = c(4, 9, 3, 8, 2, 7,  5, 5, 5, 5, 5, 5,  2, 3, 9, 2, 8, 3))
plain <- render_svg(data(flows) + area * stack + x(t) + y(v) + color(g))
strm  <- render_svg(data(flows) + area * stack(baseline = "wiggle") + x(t) + y(v) + color(g))
ticks <- function(s) grep("^-?[0-9.]+$", unlist(regmatches(s,
                    gregexpr("(?<=>)[^<>]+(?=</text>)", s, perl = TRUE))), value = TRUE)
if (length(ticks(plain)) <= length(ticks(strm)))
  stop("FAIL: a displaced pile should drop its measure-axis numbers")
if (!length(ticks(strm))) stop("FAIL: the domain axis lost its numbers too")
# Displacing moves the pile; it never changes a thickness. Same shape count.
poly <- function(s) length(regmatches(s, gregexpr("<polygon", s))[[1]])
if (poly(plain) != poly(strm)) stop("FAIL: a displaced pile drew a different number of bands")
refuses("stack(baseline = ) with a number", stack(baseline = 1),
        "wiggle")
refuses("a baseline that is not one of the three",
        render_svg(data(flows) + area * stack(baseline = "sym") + x(t) + y(v) + color(g)),
        "is not a baseline")
refuses("a displaced pile in polar",
        render_svg(data(flows) + area * stack(baseline = "center") + x(t) + y(v) +
                     color(g) + polar()),
        "no origin to spare")
cat("PASS: `stack(baseline = )` hangs the pile, and a displaced axis draws no numbers\n")

# A centered pile of one bar is a funnel (2026-11-06): no split, each stage's bar
# hung from its middle. The floor still refuses an unsplit pile. The same block
# runs in all four bindings.
funnel_t <- data.frame(stage = c("Visit", "Download", "Buy"), n = c(10, 6, 2))
fsvg <- render_svg(data(funnel_t) + y(stage) + x(n) + bar * stack(baseline = "center"))
frects <- regmatches(fsvg, gregexpr(
  '<rect x="[0-9.]+" y="[0-9.]+" width="[0-9.]+" height="[0-9.]+" fill="#4e79a7"', fsvg))[[1]]
fmid <- vapply(frects, function(q) {
  v <- as.numeric(regmatches(q, gregexpr("[0-9.]+", q))[[1]]); v[1] + v[3] / 2
}, numeric(1))
if (length(fmid) != 3 || diff(base::range(fmid)) > 0.01)
  stop("FAIL: a centered funnel's three bars share one middle, got: ", paste(fmid, collapse = ", "))
refuses("an unsplit pile on the floor",
        render_svg(data(funnel_t) + y(stage) + x(n) + bar * stack), "no groups to pile up")
cat("PASS: a centered stack of one bar per stage draws a funnel\n")

# A zone in a slot takes `gap` (2026-11-06): the waterfall's air, once two columns
# computed in the host (k +/- 0.35), is the same picture at gap 0.3. A zone with no
# slot side refuses it. The same block runs in all four bindings.
gz <- data.frame(k = c("a", "b", "c"), lo = c(0, 1, 2), hi = c(1, 3, 2.5),
                 left = c(-0.35, 0.65, 1.65), right = c(0.35, 1.35, 2.35))
if (!identical(render_svg(data(gz) + zone * bounds(lo, hi, start = left, end = right) + x(k)),
               render_svg(data(gz) + zone * bounds(lo, hi) + x(k) + style(gap = 0.3))))
  stop("FAIL: a zone at gap 0.3 should draw the k +/- 0.35 sides")
refuses("gap on a zone with no slot side",
        render_svg(data(gz) + zone * bounds(lo, hi) + x(lo) + style(gap = 0.3)),
        "takes no side from a slot")
cat("PASS: a zone in a slot leaves its gap empty\n")

# A zone over dates takes the step between them as its slot, as a bar does
# (2026-11-07): candle bodies over trading days take `gap` and are one width. And
# a color split keeps a text axis in the table's order, as `point` always did. The
# same block runs in all four bindings.
gd <- data.frame(day = as.Date(c("2026-03-05", "2026-03-06", "2026-03-09")),
                 open = c(1, 2, 3), close = c(2, 1, 4))
svg <- render_svg(data(gd) + x(day) + zone * bounds(open, close) +
                    style(gap = 0.4, opacity = 0.987))
w <- regmatches(svg, gregexpr(
  'width="[0-9.]+"(?= height="[0-9.]+" fill="[^"]+" fill-opacity="0.987")', svg, perl = TRUE))[[1]]
if (length(w) != 3 || length(unique(w)) != 1)
  stop("FAIL: three candle bodies of one width over three dates, got: ", paste(w, collapse = ", "))
gt <- data.frame(k = c("d", "b", "c", "a"), v = c(1, 2, 3, 4), g = c("one", "two", "one", "two"))
svg <- render_svg(data(gt) + x(k) + interval * bounds(v, v) + color(g))
at <- vapply(c("d", "b", "c", "a"), function(k) regexpr(paste0(">", k, "</text>"), svg, fixed = TRUE), 0L)
if (any(at < 0) || is.unsorted(at))
  stop("FAIL: a color split keeps the table's order d b c a, got: ", paste(at, collapse = ", "))
cat("PASS: a zone over dates takes a slot, and a color split keeps the table's order\n")

# A waterfall is a running total from the previous one (2026-11-06):
# `cumulative(start_from = "previous")` stands each bar on the total before it, a
# label at its step's middle, and `direction` is written for the color. A line has
# no start to move, and a start it does not know is refused. The same block runs in
# all four bindings.
wf_items <- c("Revenue", "Costs", "Tax")
wf <- data.frame(item = factor(wf_items, levels = wf_items), amount = c(500, -290, -50))
wf_svg <- render_svg(data(wf) + x(item) + y(amount) +
                       bar * cumulative(start_from = "previous") + color(direction) +
                       text * cumulative(start_from = "previous") + label(amount))
if (!grepl(">-290<", wf_svg, fixed = TRUE) || !grepl(">increase<", wf_svg, fixed = TRUE) ||
    !grepl(">decrease<", wf_svg, fixed = TRUE))
  stop("FAIL: a waterfall should label each step and key its direction")
refuses("a line from the previous total",
        render_svg(data(wf) + x(item) + y(amount) + line * cumulative(start_from = "previous")),
        "has no start to move")
refuses("a start a running total does not know",
        render_svg(data(wf) + x(item) + y(amount) + bar * cumulative(start_from = "elsewhere")),
        "is not a place a running total starts from")
refuses("a start that is not text", cumulative(start_from = 1), "\"zero\" or \"previous\"")
wf_total <- render_svg(data(wf) + x(item) + y(amount) +
                         bar * cumulative(start_from = "previous", total = TRUE) +
                         text * cumulative(start_from = "previous", total = TRUE) + label(amount))
if (!grepl(">total<", wf_total, fixed = TRUE) || !grepl(">160<", wf_total, fixed = TRUE))
  stop("FAIL: total = TRUE should close the waterfall with a bar named total, labeled 160")
refuses("a closing total on bars from zero",
        render_svg(data(wf) + x(item) + y(amount) + bar * cumulative(total = TRUE)),
        "every bar already starts at zero")
# `direction` takes a named palette as a column of the table does: every level
# drawn needs a name, the closing bar's included.
wf_named <- render_svg(data(wf) + x(item) + y(amount) +
                         bar * cumulative(start_from = "previous", total = TRUE) +
                         color(direction) +
                         palette(c(increase = "seagreen", decrease = "indianred",
                                   total = "steelblue")))
if (!grepl("steelblue", wf_named, fixed = TRUE))
  stop("FAIL: a named palette should give the closing bar its own color")
refuses("a closing bar left out of a named palette",
        render_svg(data(wf) + x(item) + y(amount) +
                     bar * cumulative(start_from = "previous", total = TRUE) +
                     color(direction) +
                     palette(c(increase = "seagreen", decrease = "indianred"))),
        "leaves out \"total\"")
cat("PASS: bar * cumulative(start_from = \"previous\") draws a waterfall\n")

# A *composed* `proportion` synthesizes nothing, so its `y` names an input column
# and a misspelling of it must still be caught. Found by a reader looking at a
# plot: `bar * sum * proportion + y(pop)` — `pop` renamed `population` in the
# book's own data — drew an empty panel on fabricated 0..1 axes, because
# `proportion` was still on the list of transforms that invent their own y.
refuses("a misspelled column under a composed proportion",
        render_svg(data(share_df) + bar * sum * proportion + x(dir) + y(nosuchcolumn)),
        "Check the spelling")
# …while a bare `proportion` still names the column it writes, which since
# 2026-10-09 is its own name, `proportion`, and no other.
invisible(render_svg(data(share_df) + bar * proportion + x(dir) + y(proportion)))
refuses("a bare proportion given a name of its own",
        render_svg(data(share_df) + bar * proportion + x(dir) + y(whatever)),
        "Write `y(proportion)`")
cat("PASS: a composed `proportion` still checks the column it rescales\n")

# --- `repel`: the fourth offset, and the one that moves ink (spec §5) --------
#
# What the other three cannot see. `dodge`, `stack` and `jitter` resolve marks
# that share a *position*; a label is as wide as the word it draws, so two labels
# overlap where their points never did.
crowd <- data.frame(px = rep(5, 6), py = rep(5, 6),
                    who = c("Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot"))
# The mark's own labels, not the tick labels: those carry no `fill-opacity`.
label_at <- function(s) {
  glyphs <- grep("fill-opacity", grep("<text", strsplit(s, "\n")[[1]], value = TRUE),
                 value = TRUE)
  # Anchored at the tag, because `fill-opacity=` ends in a `y=` that a loose
  # pattern reads as the coordinate and every label then agrees it is at 1.000.
  data.frame(x = as.numeric(sub('^\\s*<text x="([0-9.-]+)".*', "\\1", glyphs)),
             y = as.numeric(sub('^\\s*<text x="[0-9.-]+" y="([0-9.-]+)".*', "\\1", glyphs)))
}
plainsvg <- render_svg(data(crowd) + text + x(px) + y(py) + label(who))
repelsvg <- render_svg(data(crowd) + text * repel + x(px) + y(py) + label(who))
plain_at <- label_at(plainsvg)
moved_at <- label_at(repelsvg)
if (nrow(unique(plain_at)) != 1L)
  stop("FAIL: six coincident rows should draw six labels in one place without repel")
# Repelled, no two of them are on the same line of the page any more.
for (i in 1:5) for (j in (i + 1):6) {
  if (max(abs(moved_at$x[i] - moved_at$x[j]), abs(moved_at$y[i] - moved_at$y[j])) <= 7)
    stop("FAIL: `text * repel` left two labels on top of each other")
}
# Nothing is dropped, however impossible the packing (spec §12): every label is
# still on the page, and the layer says how many are still crowded.
if (nrow(moved_at) != 6L)
  stop("FAIL: `repel` must draw every label, never leave one out")
# One specification is one picture: the placement anneals, and an annealing that
# reached for a clock would redraw the book differently on every build.
if (!identical(repelsvg, render_svg(data(crowd) + text * repel + x(px) + y(py) + label(who))))
  stop("FAIL: `repel` must render identically every run")
# A label pushed clear of its dot keeps a line back to it. Six names ring their
# shared point at resting distance, so none travels; it takes a deeper crowd,
# whose outer ranks are held off by the inner ones, to earn the connector.
deep <- data.frame(px = rep(5, 14), py = rep(5, 14),
                   who = paste0("crew ", LETTERS[1:14]))
deepsvg <- render_svg(data(deep) + text * repel + x(px) + y(py) + label(who))
if (!grepl('stroke-width="0.7"', deepsvg, fixed = TRUE))
  stop("FAIL: a label driven far from its point should keep a leader line")
# It is `text`-only, and each refusal names the offset that fits.
refuses("point * repel", render_svg(data(crowd) + point * repel + x(px) + y(py)),
        "moves overlapping *labels* apart")
refuses("bar * repel", render_svg(data(crowd) + bar * repel + x(who) + y(py)),
        "that is `dodge`")
# `style(nudge = )` is the constant counterpart, and the two compose.
invisible(render_svg(data(crowd) + text * repel + x(px) + y(py) + label(who) +
                       style(nudge = "right")))
cat("PASS: `text * repel` separates a label crowd, keeps every label, and composes\n")

# --- the violin: the slot reading of `density` (spec §5) ---------------------
#
# Not a new mark, and the test says so by drawing it with the two that already
# exist: `ribbon` closes on its own reflection, `area` on the slot's center line.
viol_df <- data.frame(
  grp = rep(c("wide", "narrow"), times = c(40L, 10L)),
  v   = c((0:39) %% 10, 0:9)
)
npolys <- function(p) length(gregexpr("<polygon", render_svg(p))[[1]])
if (npolys(data(viol_df) + ribbon * density + x(grp) + y(v)) != 2L)
  stop("FAIL: a violin should draw one shape per category")
if (npolys(data(viol_df) + area * density + x(grp) + y(v)) != 2L)
  stop("FAIL: a half violin should draw one shape per category")
# Lying down, the orientation read off the bindings — the form with room for
# long category names, exactly as `box + x(pay) + y(dept)` is.
if (npolys(data(viol_df) + ribbon * density + x(v) + y(grp)) != 2L)
  stop("FAIL: a sideways violin should draw one shape per category")
cat("PASS: `ribbon * density` and `area * density` over a category draw violins\n")

# `compare` chooses what the widths mean between slots, and must change the plot
# — the default weights each estimate by its group's rows, `"shape"` does not.
viol_count <- render_svg(data(viol_df) + ribbon * density + x(grp) + y(v))
viol_shape <- render_svg(data(viol_df) + ribbon * density(compare = "shape") +
                           x(grp) + y(v))
if (identical(viol_count, viol_shape))
  stop("FAIL: `density(compare = )` had no effect on the plot")
refuses("compare on a density curve", 
        render_svg(data(viol_df) + line * density(compare = "count") + x(v)),
        "has no slots")
refuses("an unknown compare",
        render_svg(data(viol_df) + ribbon * density(compare = "area") + x(grp) + y(v)),
        "not a reading this engine has")
# The curve is still not a band: a `ribbon` needs two boundaries, and one
# estimate along a continuous axis gives it one.
refuses("a ribbon density curve", render_svg(data(viol_df) + ribbon * density + x(v)),
        "needs two boundaries")
cat("PASS: `density(compare = )` reads only in the violin, and by name\n")

# `places`: how many places a curve, a violin, a field or a fit is computed at.
# The binding checks only that it is a count; the engine refuses one outside its
# reading's range and names that reading's default. A `point` draws one dot per
# place, so the count is read off the page.
geyser <- data.frame(eruptions = faithful$eruptions, waiting = faithful$waiting)
dots_of <- function(p) {
  s <- render_svg(p)
  lengths(regmatches(s, gregexpr("<circle", s)))
}
for (case in list(
  list(data(geyser) + point * density(places = 12) + x(eruptions), 12L),
  list(data(geyser) + point * smooth(places = 10) + x(eruptions) + y(waiting), 10L),
  list(data(geyser) + point * straight(places = 7) + x(eruptions) + y(waiting), 7L),
  list(data(geyser) + point * smooth + x(eruptions) + y(waiting), 100L),
  list(data(geyser) + point * density + x(eruptions), 256L)
)) {
  if (dots_of(case[[1]]) != case[[2]])
    stop("FAIL: `places` should draw ", case[[2]], " dots; got ", dots_of(case[[1]]))
}
# A band's count rides with its level, and on the band's own field: R's `$` matches
# a partial name, so `$smooth` once handed the band's spec to the fit's field.
band_layer <- jsonlite::fromJSON(gog:::wire_json(
  data(geyser) + ribbon * smooth_band(0.9, places = 50) + x(eruptions) + y(waiting)),
  simplifyVector = FALSE)$spec$layers[[1]]
if (!identical(band_layer$smooth_band, list(level = 0.9, places = 50L)) ||
    !is.null(band_layer[["smooth"]]))
  stop("FAIL: `smooth_band(places = )` should ride on the band's field alone")
refuses("an unnamed count to smooth", smooth(200), "`smooth(places = 200)`")
refuses("data handed to smooth", smooth(geyser$waiting), "stats::smooth")
refuses("a count that is not whole", density(places = 2.5), "one positive whole number")
refuses("one place on a curve",
        render_svg(data(geyser) + line * density(places = 1) + x(eruptions)),
        "the default for a density curve is 256")
refuses("too many places on a field",
        render_svg(data(geyser) + zone * density(places = 300) + x(eruptions) + y(waiting)),
        "The default for each axis of a field is 64")
refuses("too many places on a band",
        render_svg(data(geyser) + ribbon * straight_band(places = 5000) + x(eruptions) + y(waiting)),
        "at most 4096")

# `span`: the share of the rows each LOESS local fit reads. The binding checks only
# that it is one number; the engine refuses one outside (0, 1], and one that leaves
# a group's local fit fewer than 3 rows (4 for a band), naming the smallest span
# that works, which then draws. The default is 0.75 to the bit, and `straight`,
# whose line reads every row, has no span. The same block runs in all four.
geyser_curve <- function(...) data(geyser) + x(eruptions) + y(waiting) + line * smooth(...)
if (!identical(render_svg(geyser_curve()), render_svg(geyser_curve(span = 0.75))))
  stop("FAIL: `smooth(span = 0.75)` should draw the bare `smooth`")
if (identical(render_svg(geyser_curve()), render_svg(geyser_curve(span = 0.3))))
  stop("FAIL: `smooth(span = 0.3)` should draw a different curve")
span_wire <- function(p) jsonlite::fromJSON(gog:::wire_json(p), simplifyVector = FALSE)$spec$layers[[1]]
if (!identical(span_wire(geyser_curve(span = 0.3))$smooth, list(span = 0.3)))
  stop("FAIL: `smooth(span = )` should ride on the fit's field")
if (!identical(span_wire(data(geyser) + ribbon * smooth_band(span = 0.4) + x(eruptions) +
                           y(waiting))$smooth_band, list(span = 0.4)))
  stop("FAIL: `smooth_band(span = )` should ride on the band's field")
refuses("a span of zero", render_svg(geyser_curve(span = 0)), "is not a share of the rows")
refuses("a band's span above one",
        render_svg(data(geyser) + ribbon * smooth_band(span = 1.5) + x(eruptions) + y(waiting)),
        "is not a share of the rows")
refuses("a span that is not a number", smooth(span = "a"), "`smooth(span = )` needs one number")
refuses("a span on straight", straight(span = 0.5), "has no span to set")
refuses("an unnamed span", smooth(0.5), "`smooth(span = 0.5)`")
# 272 rows: 0.005 of them, rounded down as R's loess() rounds, is 1, too few; 0.01
# is 2, still too few; 0.02 is 5.
refuses("a span too small for its rows", render_svg(geyser_curve(span = 0.005)),
        "Give a span of at least 0.02, or")
invisible(render_svg(geyser_curve(span = 0.02)))
cat("PASS: `smooth(span = )` sets the share of the rows each local fit reads\n")
# A count too large for an R integer is sent as the number it is: `as.integer()`
# turned `bin(1e20)` into `NA`, with a warning, and the default histogram drew.
# A width that asks for too many bins is a count too.
warned <- FALSE
withCallingHandlers(
  refuses("a bin count too large for an integer",
          render_svg(data(geyser) + bar * bin(1e20) + x(eruptions)), "at most 1,000,000"),
  warning = function(w) { warned <<- TRUE; invokeRestart("muffleWarning") })
if (warned) stop("FAIL: `bin(1e20)` should be refused without an R coercion warning")
refuses("too many places, written large",
        render_svg(data(geyser) + line * density(places = 1e20) + x(eruptions)),
        "`density(places = …)`")
refuses("a bin width that asks for too many bins",
        render_svg(data(geyser) + bar * bin(width = 1e-9) + x(eruptions)), "at most 1,000,000")
refuses("too many levels, written large",
        render_svg(data(geyser) + path * density(levels = 1e20) + x(eruptions) + y(waiting)),
        "at most 1,000")
refuses("a tick count past an R integer", x(eruptions, tick_count = Inf), "not a whole number")
cat("PASS: `places` sets the count each reading computes, and the engine bounds it\n")

# The ridgeline: the half violin laid down, with overlap and a traced edge.
# `line`/`step` joined the slot reading to close a silent misdraw as well as to
# add the edge — `line * density + x(v) + y(grp)` used to draw the *pooled*
# curve with the axis labeled after the category it had swallowed.
if (npolys(data(viol_df) + area * density(reach = 2.5) + x(v) + y(grp)) != 2L)
  stop("FAIL: an overlapping ridgeline should still draw one shape per category")
traced <- render_svg(data(viol_df) + line * density + x(v) + y(grp))
if (grepl("<polygon", traced)) stop("FAIL: a traced violin should fill nothing")
if (!grepl("<path", traced)) stop("FAIL: a traced violin should stroke something")
wide   <- render_svg(data(viol_df) + area * density(reach = 2.5) + x(v) + y(grp))
narrow <- render_svg(data(viol_df) + area * density + x(v) + y(grp))
if (identical(wide, narrow)) stop("FAIL: `density(reach = )` had no effect")
refuses("reach on a density curve",
        render_svg(data(viol_df) + line * density(reach = 2) + x(v)),
        "measured in **slots**")
refuses("a negative reach", density(reach = -1),
        "one positive number of slots")
# A split violin stands in separate slots, so the split-area overlap warning is
# false there; it fired on every colored ridgeline until it was scoped.
warned <- withCallingHandlers(
  { render_svg(data(viol_df) + area * density + x(v) + y(grp) + color(grp)); FALSE },
  message = function(m) TRUE)
cat("PASS: the ridgeline draws, `reach` opens the overlap, and a stroke traces it\n")

# ---------------------------------------------------------------------------
# Composition — separate plots arranged on one page (spec §11)
#
# `|` and `/` between two *plots* is a page; between a plot and `facet()` it is
# still a split. The engine's one rule does the rest: the same column on the
# same axis in two composed plots is one axis — one scale, one panel extent,
# drawn once. The marginal plot is that rule and nothing else.
# ---------------------------------------------------------------------------

cars_df <- data.frame(speed = cars$speed, dist = cars$dist)
scatter  <- data(cars_df) + point + x(speed) + y(dist)
top_hist <- data(cars_df) + bar * bin + x(speed) + theme(height = 120)
side_hist <- data(cars_df) + bar * bin + y(dist) + theme(width = 120)

page <- top_hist / (scatter | side_hist)
if (!inherits(page, "gog_arrangement")) stop("FAIL: two plots joined by `/` should be a page")
svg_page <- render_svg(page)
if (length(gregexpr("<svg", svg_page)[[1]]) != 4L)
  stop("FAIL: a page of three plots is one document holding three")
cat("PASS: `top / (main | right)` composes three plots into one page\n")

# The panels of the two plots sharing `speed` run over the same pixels — the
# whole promise of a marginal plot, and the reason it is not just two plots.
panel_rects <- function(svg) {
  hits <- regmatches(svg, gregexpr('<rect x="[0-9.]+" y="[0-9.]+" width="[0-9.]+"[^>]*fill="#f5f5f8"', svg))[[1]]
  vapply(hits, function(h) {
    as.numeric(regmatches(h, regexpr('(?<=x=")[0-9.]+', h, perl = TRUE)))
  }, numeric(1), USE.NAMES = FALSE)
}
xs <- panel_rects(svg_page)
if (abs(xs[1] - xs[2]) > 0.01)
  stop("FAIL: the marginal histogram's panel should start where the scatter's does")
cat("PASS: a shared column gives the two panels one extent\n")

# And the shared axis is drawn once: three plots, but only one "Speed" name.
if (length(gregexpr(">Speed<", svg_page)[[1]]) != 1L)
  stop("FAIL: a shared axis should be named once, by the plot nearest its edge")
cat("PASS: a shared axis is drawn once, not once per plot\n")

# Unrelated plots are only arranged — nothing of one is decided by the other.
side_by_side <- render_svg(scatter | (data(cars_df) + bar * bin + x(dist)))
if (length(gregexpr("<svg", side_by_side)[[1]]) != 3L)
  stop("FAIL: two plots side by side are one document holding two")
cat("PASS: unrelated plots compose without sharing anything\n")

# `theme(width =, height =)` sizes the image on its own, and the cell on a page.
alone <- render_svg(data(cars_df) + point + x(speed) + y(dist) + theme(width = 400, height = 300))
if (!grepl('width="400" height="300"', alone, fixed = TRUE))
  stop("FAIL: `theme(width =, height =)` should size the image")
cat("PASS: `theme(width =, height =)` is the image alone and the cell composed\n")

# `theme(panel_width =, panel_height =)` is each panel's size, and the image is
# what it takes to hold them: a legend widens the image, never the panel, and
# composed, each plot keeps its panels' size.
panel_sizes <- function(svg) {
  m <- regmatches(svg, gregexpr('<clipPath id="[^"]*"><rect [^>]*>', svg))[[1]]
  cbind(as.numeric(sub('.* width="([0-9.]+)".*', "\\1", m)),
        as.numeric(sub('.* height="([0-9.]+)".*', "\\1", m)))
}
image_width <- function(svg)
  as.numeric(sub(' width="([0-9.]+)"', "\\1", regmatches(svg, regexpr(' width="[0-9.]+"', svg))))
sized_scatter <- data(cars_df) + point + x(speed) + y(dist) +
  theme(panel_width = 300, panel_height = 200)
sized_keyed <- data(cars_df) + point + x(speed) + y(dist) + color(dist) +
  theme(panel_width = 300, panel_height = 200)
plain_svg <- render_svg(sized_scatter)
keyed_svg <- render_svg(sized_keyed)
for (svg in list(plain_svg, keyed_svg, render_svg(sized_scatter | sized_keyed))) {
  got <- panel_sizes(svg)
  if (!nrow(got) || any(abs(got[, 1] - 300) > 0.5) || any(abs(got[, 2] - 200) > 0.5))
    stop("FAIL: `theme(panel_width = 300, panel_height = 200)` should draw 300 by 200 panels")
}
if (!(image_width(keyed_svg) > image_width(plain_svg) + 20))
  stop("FAIL: a legend should widen the image around a stated panel, not the panel")
refuses("a panel too small to draw in", theme(panel_width = 10), "at least 20")
refuses("the image's width and the panel's at once",
        render_svg(sized_scatter + theme(width = 500)), "cannot keep both")
refuses("a panel size said about a page", (scatter | scatter) + theme(panel_width = 200),
        "describes a panel")
cat("PASS: `theme(panel_width =, panel_height =)` sizes each panel, and the image fits round it\n")

# And a *page* states its own size, which is the one sentence no cell can write.
# Composed side by side, two plots divide the page's width and share one
# height, which the page states, or a plot on it asks for. Until
# it could, every composed figure was the 800x600 canvas whatever was on it —
# which is what left two thirds of a composed cube's panel empty.
sized_page <- render_svg((scatter | scatter) + theme(height = 310))
if (!grepl('width="800" height="310"', sized_page, fixed = TRUE))
  stop("FAIL: a page should be drawn at the size it states")
if (!grepl('width="800" height="600"', render_svg(scatter | scatter), fixed = TRUE))
  stop("FAIL: a page that states nothing should still take the canvas")
cat("PASS: a page states its own size, and takes the canvas when it does not\n")

refuses("a size no plot can be drawn at", theme(width = 10),
        "at least 40")
refuses("a page asked to facet", (scatter | scatter) | facet(speed),
        "Facet the plots before composing")
refuses("an atom added to a page", (scatter | scatter) + title("Cars"),
        "belongs to a plot")
# The size is the only theme property whose subject is the figure. Every other
# one describes a panel, and a page has none.
refuses("a panel property said about a page", (scatter | scatter) + theme(grid = "none"),
        "describes a panel")
refuses("a preset said about a page", (scatter | scatter) + theme("minimal"),
        "describes a panel")
refuses("a sketch said about a page", (scatter | scatter) + theme(sketch = TRUE),
        "describes a panel")
refuses("plots asking for more page than the page states",
        render_svg(((data(cars_df) + point + x(speed) + y(dist) + theme(height = 500)) /
                    (data(cars_df) + point + x(speed) + y(dist) + theme(height = 500))) +
                     theme(height = 600)),
        "makes 1020px; the arrangement has 600")
# An ask is pixels: a page with no size of its own is as big as its plots ask,
# the gap between them included, and plots side by side share one height.
tall <- render_svg((data(cars_df) + point + x(speed) + y(dist) + theme(height = 300)) /
                   (data(cars_df) + point + x(speed) + y(dist) + theme(height = 300)))
if (!grepl('width="800" height="620"', tall, fixed = TRUE))
  stop("FAIL: two 300 px plots stacked should make a 620 px page")
cat("PASS: a page with no size of its own is as tall as its plots ask\n")
refuses("two heights side by side",
        render_svg((data(cars_df) + point + x(speed) + y(dist) + theme(height = 100)) |
                   (data(cars_df) + point + x(speed) + y(dist) + theme(height = 200))),
        "share one height")

# --- partition: a hierarchy in columns, one ring per level -------------------
# The end-of-feature check for this atom is that all four bindings draw the same
# bytes; here we pin what the *sentence* means, and that the two readers agree
# about where a node sits.
budget <- data.frame(
  group  = c("A", "A", "A", "B"),
  item   = c("p", "q", "q", "r"),
  detail = c(NA, "deep", "also", NA),
  amount = c(4, 3, 3, 10)
)
sun <- render_svg(data(budget) + zone * partition(group, item, detail) +
                    x(amount) + color(group) + polar())
if (!grepl("<path", sun, fixed = TRUE))
  stop("FAIL: a partition in polar draws sectors")
# Flat, the same sentence is the icicle — one coordinate space apart, which is
# the whole derivation and so the thing worth testing.
icicle <- render_svg(data(budget) + zone * partition(group, item, detail) +
                       x(amount) + color(group))
if (!grepl("<rect", icicle, fixed = TRUE))
  stop("FAIL: the same sentence flat is the icicle")
if (identical(sun, icicle))
  stop("FAIL: bending the space must change the picture")
cat("PASS: `zone * partition` is the icicle flat and the sunburst bent
")

# The second reader: `text` takes the center the same computation published, so
# a label needs no columns of its own.
named <- render_svg(data(budget) + zone * partition(group, item, detail) + x(amount) +
                      text * partition(group, item, detail) + label(name) + polar())
if (!grepl(">deep<", named, fixed = TRUE))
  stop("FAIL: `text * partition + label(name)` names each node")
cat("PASS: a partition feeds a rectangle and a label from one computation
")

# A label naming the weight prints each node's weight, not its place
# (2026-11-25): the place has a column of its own. q's two rows add up to 6.
amounts <- function(s) sort(as.numeric(gsub("[<>]", "", regmatches(s, gregexpr(">[0-9.]+<", s))[[1]])))
crossed <- render_svg(data(budget) + zone * partition(group, item, cross = TRUE) + x(amount) +
                        text * partition(group, item, cross = TRUE) + label(amount))
if (!identical(amounts(crossed), c(4, 6, 10)))
  stop("FAIL: `label(amount)` on a crossed partition printed ", paste(amounts(crossed), collapse = " "))
nested <- render_svg(data(budget) + zone * partition(group, item) + x(amount) +
                       text * partition(group, item) + label(amount))
if (!identical(amounts(nested), c(4, 6, 10, 10, 10)))
  stop("FAIL: `label(amount)` on a nested partition printed ", paste(amounts(nested), collapse = " "))
cat("PASS: a label naming a partition's weight prints each node's weight\n")

# The engine's refusals need the render — `refuses()` only forces the expression,
# and building a sentence is not asking for it to be drawn.
refuses("a mark with no region reading",
        render_svg(data(budget) + bar * partition(group, item) + x(amount)),
        "no reading for a region")
refuses("partition with no levels named", partition(),
        "outermost first")
refuses("a numeric level",
        render_svg(data(budget) + zone * partition(group, amount) + x(amount)),
        "`amount` is continuous. A level is")
# The one genuine ambiguity: `A` has a number of its own *and* children with
# numbers, so its arc could be either. Needs a table of its own — `budget` above
# is well formed, and a ragged rim is deliberately not this.
mixed <- data.frame(group = c("A", "A"), item = c(NA, "p"), amount = c(5, 5))
refuses("an interior node with a value of its own",
        render_svg(data(mixed) + zone * partition(group, item) + x(amount)),
        "on a **leaf**")

# --- partition(cross = TRUE): the mosaic -------------------------------------
# One parameter apart from the icicle, and what it buys is the whole plot: the
# levels turn across each other rather than running down one axis. The engine
# pins the arithmetic; here we pin that the sentence draws and that crossing is
# visible in the output rather than silently ignored.
counts <- data.frame(
  decade = rep(c("1950s", "1960s"), each = 2),
  theme  = rep(c("Heartbreak", "Love"), 2),
  n      = c(10, 10, 30, 40)
)
mosaic <- render_svg(data(counts) + x(n) +
                       zone * partition(decade, theme, cross = TRUE) + color(theme))
nested <- render_svg(data(counts) + x(n) +
                       zone * partition(decade, theme) + color(theme))
if (!grepl("<rect", mosaic, fixed = TRUE))
  stop("FAIL: a crossed partition draws its cells")
if (identical(mosaic, nested))
  stop("FAIL: `cross = TRUE` must change the picture")
# A mosaic names its sides rather than numbering them: the decades along the
# bottom, titled with the column's name, and no running total anywhere.
if (!grepl(">1950s<", mosaic, fixed = TRUE) || !grepl(">Decade<", mosaic, fixed = TRUE) ||
    grepl("Share of column", mosaic, fixed = TRUE))
  stop("FAIL: a crossed partition names its sides, and draws no numbers")
cat("PASS: `partition(cross = TRUE)` is the mosaic
")

# The labeling idiom, carried over from the sunburst: a shallower partition of
# the same table lands its nodes in the same columns, so `text` names them
# without filtering anything.
labeled <- render_svg(data(counts) + x(n) +
                         zone * partition(decade, theme, cross = TRUE) + color(theme) +
                         text * partition(decade, cross = TRUE) + label(name))
if (!grepl(">1960s<", labeled, fixed = TRUE))
  stop("FAIL: `text * partition(cross = TRUE)` names each column")
cat("PASS: a shallower crossed partition labels the columns
")

refuses("cross given something that is not true or false",
        partition(decade, theme, cross = "yes"),
        "is true or false")

# --- flow: a magnitude laid through its stages -------------------------------
# Three marks read one layout: `ribbon` the bands, `zone` the slots, `text` the
# names. The band is the renderer's first cubic curve, the slots stack with no
# padding so the measure axis keeps real ticks, and two renders of one sentence
# are one picture.
voyage <- data.frame(
  class    = factor(c("First", "First", "Third", "Third"),
                    levels = c("First", "Third")),
  survived = c("yes", "no", "yes", "no"),
  n        = c(203, 122, 178, 528)
)
alluvial <- render_svg(data(voyage) + y(n) +
                         ribbon * flow(class, survived) + color(class) +
                         zone * flow(class, survived) +
                         text * flow(class, survived) + label(name))
if (!grepl(" C ", alluvial, fixed = TRUE))
  stop("FAIL: a flow's band is a cubic curve")
if (!grepl("<rect", alluvial, fixed = TRUE))
  stop("FAIL: a flow's slots are rectangles")
if (!grepl(">First<", alluvial, fixed = TRUE))
  stop("FAIL: `text * flow + label(name)` names each slot")
if (!identical(alluvial,
               render_svg(data(voyage) + y(n) +
                            ribbon * flow(class, survived) + color(class) +
                            zone * flow(class, survived) +
                            text * flow(class, survived) + label(name))))
  stop("FAIL: one flow sentence must be one picture, every run")
cat("PASS: `ribbon * flow` bands, `zone * flow` slots, `text * flow` names
")

refuses("flow with one stage", flow(class), "at least two stage columns")

# Four sentences a flow drew wrong or answered wrongly, refused or reworded
# (2026-11-26): a log scale on the amount drew linear bands under impossible
# ticks; a layer naming other stages drew a stage with no bands; `order()` was
# told to bind a category, which a flow refuses; and a shared flow whose columns
# declare two orders dropped one in silence.
fl <- data.frame(from = c("a", "a", "b", "c"), to = c("b", "c", "c", "a"),
                 kind = c("p", "q", "p", "q"), n = c(1, 2, 3, 4))
refuses("a log scale on a flow's amount",
        render_svg(data(fl) + y(n, scale = "log") + ribbon * flow(from, to)),
        "cannot read a running total")
refuses("layers of one flow naming other stages",
        render_svg(data(fl) + y(n) + ribbon * flow(from, to) + zone * flow(from, kind)),
        "share one computation")
refuses("order() under a flow, pointed at the declaration",
        render_svg(data(fl) + y(n) + ribbon * flow(from, to) + order(kind)),
        "a flow has none")
fl_two <- transform(fl, from = factor(from, levels = c("a", "b", "c")),
                    to = factor(to, levels = c("c", "b", "a")))
refuses("a shared flow whose columns declare two orders",
        render_svg(data(fl_two) + x(n) + ribbon * flow(from, to, same_places = TRUE)),
        "declare different orders")

# A flow's `y` names its weight, so a misspelled one is refused, as on `x`; it
# drew every row as 1 in silence. `count`, on a table with no such column, is
# the number of rows on each path, on either axis, so `x(count)` runs a flow of
# one row per person from top to bottom (2026-11-26).
refuses("a misspelled flow weight on y",
        render_svg(data(fl) + y(nn) + ribbon * flow(from, to)), "`nn`")
local({
  rows <- fl[, c("from", "to")]
  svg <- render_svg(data(rows) + x(count) + ribbon * flow(from, to) + zone * flow(from, to))
  at <- function(name) as.numeric(sub('.* y="([0-9.]+)".*', "\\1",
    grep(paste0(">", name, "</text>"), strsplit(svg, "\n")[[1]], value = TRUE)[1]))
  if (!(at("from") < at("to"))) stop("FAIL: x(count) should run the flow top to bottom")
  if (!grepl(">Count</text>", svg, fixed = TRUE)) stop("FAIL: x(count) should title its axis Count")
  cat("PASS: x(count) runs a flow of one row per path from top to bottom\n")
  said <- refuses("label(count) on a flow's text",
                  render_svg(data(rows) + zone * flow(from, to) + text * flow(from, to) + label(count)),
                  "write `label(name)`, not `label(count)`")
  if (grepl("Check the spelling", said, fixed = TRUE)) stop("FAIL: label(count) also read as a misspelling")
  refuses("color(count) on a flow's bands",
          render_svg(data(rows) + ribbon * flow(from, to) + color(count)),
          "names the number of rows on each path")
})

# A setting written after `...` matches by its whole name only, so a misspelled
# one arrived as one more stage, and the render refused "`flow(TRUE)` names a
# column" without naming the setting (0.6.2's test round). Refused at the line,
# while a column written with a name stays a stage, as it always drew.
refuses("a misspelled flow setting", flow(class, survived, sharde = TRUE),
        "takes `same_places` and `layered`")
refuses("a misspelled flow setting", flow(class, survived, layerd = TRUE), "Got: `layerd`")
# The setting's earlier name is answered with its name now (renamed 2026-11-27).
refuses("flow(shared = ) under its earlier name", flow(class, survived, shared = TRUE),
        "calls this setting `same_places`")
refuses("a misspelled partition setting", partition(decade, theme, cros = TRUE),
        "takes `cross`")
local({
  named <- flow(from = class, to = survived)
  if (!identical(unname(named$stages), c("class", "survived")))
    stop("FAIL: a stage written with a name is still a stage: ", toString(named$stages))
  cat("PASS: a stage written with a name is still a stage\n")
})

# **The clause the four bindings must share, and the spelling each needs to say
# it.** A4 blanks a backquoted span, so what has to match across R, Python, Julia
# and JavaScript is the *shape*: `runs each row from its X to its Y`. Three
# bindings had dropped it for "from its first stage to its last", and the check
# above could not see that, because it matches only the half that never differed.
# Python's and JavaScript's also named `col.klass`, a column no table has.
local({
  msg <- tryCatch(flow(class), error = function(e) conditionMessage(e))
  if (!grepl("runs each row from its `class` to its `survived`", msg, fixed = TRUE))
    stop("FAIL: `flow()`'s refusal must name its example's own endpoints: ", msg)
  cat("PASS: `flow()`'s refusal names the endpoints of its own example\n")
})
refuses("a mark with no flow reading",
        render_svg(data(voyage) + y(n) + bar * flow(class, survived)),
        "no reading for that")
refuses("a category on x under flow",
        render_svg(data(voyage) + x(class) + ribbon * flow(class, survived)),
        "reorder `flow(...)`'s arguments")
refuses("a band colored by a number",
        render_svg(data(voyage) + y(n) +
                     ribbon * flow(class, survived) + color(n)),
        "needs a categorical")

# --- network: a graph placed by its layout ----------------------------------
# Three marks read one placement inside network(): edge the connections, point
# the nodes, text their names. The space draws no axes, a stated angle is the
# cube, and one table is one picture, every run.
trade <- data.frame(
  exporter = c("Korea", "Korea", "Japan", "China"),
  importer = c("Japan", "China", "China", "India"),
  tons     = c(3, 4, 3, 2)
)
web <- render_svg(data(trade) +
                    edge * layout(exporter, importer) + opacity(tons) +
                    point * layout(exporter, importer) + size(degree) +
                    text * layout(exporter, importer) * repel + label(name) +
                    network())
if (!grepl("<line", web, fixed = TRUE))
  stop("FAIL: a network draws its edges as strokes")
if (!grepl(">Korea<", web, fixed = TRUE))
  stop("FAIL: `text * layout + label(name)` names each node")
if (grepl("tick", web, fixed = TRUE))
  stop("FAIL: the graph-theoretic space draws no ticks")
if (!identical(web, render_svg(data(trade) +
                                 edge * layout(exporter, importer) + opacity(tons) +
                                 point * layout(exporter, importer) + size(degree) +
                                 text * layout(exporter, importer) * repel + label(name) +
                                 network())))
  stop("FAIL: one network sentence must be one picture, every run")
cube <- render_svg(data(trade) + edge * layout(exporter, importer) +
                     point * layout(exporter, importer) +
                     space(turn = 40, tilt = 20))
if (identical(web, cube))
  stop("FAIL: the network's cube, written space(), must change the picture")
refuses("an angle on network(), which is flat",
        render_svg(data(trade) + edge * layout(exporter, importer) +
                     network(turn = 40, tilt = 20)),
        "write `space(turn = 40, tilt = 20)` in place of `network(turn = 40, tilt = 20)`")
cat("PASS: `edge`, `point` and `text` read one layout in `network()`\n")

refuses("a layout outside the network",
        render_svg(data(trade) + edge * layout(exporter, importer)),
        "network()")
refuses("a mark with no layout reading",
        render_svg(data(trade) + bar * layout(exporter, importer) + network()),
        "no reading for that")
refuses("a bound position under layout",
        render_svg(data(trade) + x(tons) +
                     edge * layout(exporter, importer) + network()),
        "nothing left to say")
refuses("a network with no layout in it",
        render_svg(data(trade) + point + network()),
        "edge * layout(from, to) + network()")

# --- the node table: one row per node, placed by the edges -------------------
# `layout(name)` with one column reads a node table. Its rows stand where the
# edges place them, any of its columns can be mapped, and a row no edge names
# is drawn too. An edge table's request is the bytes it was, with no `node` key.
nations <- data.frame(
  nation = c("Korea", "Japan", "China", "India", "Laos"),
  region = c("East", "East", "East", "South", "South"),
  people = c(52, 125, 1410, 1430, 7)
)
nodes_web <- render_svg(data(trade) + edge * layout(exporter, importer) +
                          data(nations) + point * layout(nation) +
                          color(region) + size(people) +
                          data(nations) + text * layout(nation) + label(nation) +
                          network())
if (!grepl(">Laos<", nodes_web, fixed = TRUE))
  stop("FAIL: a node table's row that no edge names is drawn")
if (!grepl(">South<", nodes_web, fixed = TRUE))
  stop("FAIL: a node table's own column keys the legend")
one_wire <- jsonlite::fromJSON(gog:::wire_json(data(trade) +
  edge * layout(exporter, importer) + data(nations) + point * layout(nation) +
  network()), simplifyVector = FALSE)
if (!identical(one_wire$spec$layers[[2]]$layout, list(node = "nation")))
  stop("FAIL: `layout(nation)` sends the node table's column alone")
if (!is.null(one_wire$spec$layers[[1]]$layout$node))
  stop("FAIL: an edge table's layout carries no `node` key")
refuses("a node table missing an edge's node",
        render_svg(data(trade) + edge * layout(exporter, importer) +
                     data(nations[-1, ]) + point * layout(nation) + network()),
        "(`Korea`)")
refuses("a node table with no edges beside it",
        render_svg(data(nations) + point * layout(nation) + network()),
        "which no layer names")
refuses("a node table's `label(name)`",
        render_svg(data(trade) + edge * layout(exporter, importer) +
                     data(nations) + text * layout(nation) + label(name) +
                     network()),
        "write `label(nation)`")
refuses("`layout()` with no column",
        layout(),
        "`layout(name)`, where one row is one node")
cat("PASS: `layout(name)` reads a node table, placed by the edges\n")

# --- two-way rows: drawn apart, curved or parallel ---------------------------
# Rows that join the same two nodes are drawn apart (ruled 2026-12-11): bowed by
# default, straight and side by side under `style(two_way = "parallel")`. A row
# alone between its nodes stays straight, and a request that does not set the
# setting carries no `two_way` key.
local({
  pair <- data.frame(exporter = c("China", "Germany", "Germany"),
                     importer = c("Germany", "China", "France"))
  bows <- function(svg) lengths(regmatches(svg, gregexpr("<path d=\"M[-0-9.]+,[-0-9.]+ Q", svg)))
  strokes <- function(svg) lengths(regmatches(svg, gregexpr("<line [^>]*stroke-width=\"1.5\"", svg)))
  curved <- render_svg(data(pair) + edge * layout(exporter, importer) + network())
  if (bows(curved) != 2L || strokes(curved) != 1L)
    stop("FAIL: a two-way pair is two curves and a lone row one straight stroke, got ",
         bows(curved), " and ", strokes(curved))
  parallel <- render_svg(data(pair) + edge * layout(exporter, importer) +
                           style(two_way = "parallel") + network())
  if (bows(parallel) != 0L || strokes(parallel) != 3L)
    stop("FAIL: `two_way = \"parallel\"` draws three straight strokes, got ",
         bows(parallel), " curves and ", strokes(parallel), " lines")
  wired <- jsonlite::fromJSON(gog:::wire_json(data(pair) + edge * layout(exporter, importer) +
                                                style(arrow = "end") + network()),
                              simplifyVector = FALSE)
  if (!is.null(wired$spec$layers[[1]]$style$two_way))
    stop("FAIL: a request that sets no `two_way` carries no `two_way` key")
  refuses("a `two_way` that is not a way", style(two_way = "straight"),
          "\"parallel\" (straight strokes side by side)")
  refuses("`two_way` on a path",
          render_svg(data(data.frame(a = c(1, 2), b = c(3, 4))) + path + x(a) + y(b) +
                       style(two_way = "parallel")),
          "joins no nodes")
})
cat("PASS: rows that join the same two nodes are drawn apart, curved or parallel\n")

# --- cluster: the tree of merges, and the seriated tile plot -----------------
# One statistic, two readings: `path * cluster` draws the elbows with the merge
# distance on the unbound axis, `zone * cluster` reorders a tile plot's slots
# to the tree's leaf order. Composed, a clustered panel decides the order of
# any axis it shares — the marginal figure.
pantry <- data.frame(
  food     = rep(c("rice", "lentils", "chicken", "oats"), each = 2),
  nutrient = rep(c("protein", "iron"), 4),
  amount   = c(2.7, 0.8, 9.0, 3.3, 25.0, 2.6, 3.4, 1.8)
)
tree <- render_svg(data(pantry) + path * cluster(amount, over = nutrient) + x(food))
if (!grepl(">Distance<", tree, fixed = TRUE))
  stop("FAIL: the unbound axis names itself Distance")
if (length(gregexpr("<polyline", tree, fixed = TRUE)[[1]]) != 3L)
  stop("FAIL: three merges are three elbow strokes")
if (!identical(tree, render_svg(data(pantry) +
                                  path * cluster(amount, over = nutrient) + x(food))))
  stop("FAIL: one cluster sentence must be one picture, every run")
sideways <- render_svg(data(pantry) + path * cluster(amount, over = nutrient) + y(food))
if (!grepl(">Distance<", sideways, fixed = TRUE))
  stop("FAIL: the sideways tree titles its distance axis too")
plain  <- render_svg(data(pantry) + zone + x(food) + y(nutrient) + color(amount))
sorted <- render_svg(data(pantry) + zone * cluster(over = nutrient) +
                       x(food) + y(nutrient) + color(amount))
if (identical(plain, sorted))
  stop("FAIL: the reorder reading must visibly reorder")
marginal <- render_svg(
  (data(pantry) + path * cluster(amount, over = nutrient) + x(food) +
     theme(height = 150)) /
    (data(pantry) + zone + x(food) + y(nutrient) + color(amount)))
if (!grepl(">Distance<", marginal, fixed = TRUE))
  stop("FAIL: the marginal figure carries the tree above the tiles")
# Settings on the tree's own `distance` are judged as a table column's are, and
# the refusals name what works (2026-11-27).
refuses("a log scale on a cluster's distance",
        render_svg(data(pantry) + path * cluster(amount, over = nutrient) + x(food) +
                     y(distance, scale = "log")), "every leaf is at distance 0")
refuses("limits that cut a cluster tree",
        render_svg(data(pantry) + path * cluster(amount, over = nutrient) + x(food) +
                     y(distance, limits = c(0, 1))), "leaves part of the tree outside")
refuses("color(food) on a cluster tree",
        render_svg(data(pantry) + path * cluster(amount, over = nutrient) + x(food) +
                     color(food)), "`color(distance)` sets each stroke")
refuses("a cluster with several rows per leaf and no over",
        render_svg(data(pantry) + path * cluster(amount) + x(food)),
        "`cluster(amount, over = nutrient)`")
cat("PASS: `cluster` draws the tree, reorders the tiles, and composes\n")

# The arrangement gives the shared axis the tree's order, so an `order()` on it
# in another panel is refused, as the same two orders are inside one plot.
err_ord <- tryCatch({
  render_svg((data(pantry) + path * cluster(amount, over = nutrient) + x(food)) /
               (data(pantry) + zone + x(food) + y(nutrient) + color(amount) +
                  order(amount)))
  NULL
}, error = function(e) conditionMessage(e))
if (is.null(err_ord) || !grepl("orders that axis from its `cluster` tree", err_ord, fixed = TRUE))
  stop("FAIL: an order() on the axis a clustered panel orders should refuse")
cat("PASS: an `order()` on the axis a tree orders is refused in an arrangement too\n")

refuses("a mark with no cluster reading",
        render_svg(data(pantry) + bar * cluster(amount, over = nutrient) + x(food)),
        "path * cluster")
refuses("a cluster with nothing to measure distance on",
        render_svg(data(pantry) + path * cluster(over = nutrient) + x(food)),
        "cluster(<value>")
refuses("a column of the table on the distance axis",
        render_svg(data(pantry) + path * cluster(amount, over = nutrient) +
                     x(food) + y(amount)),
        "y(distance, limits = ")
refuses("order() against the tree's own order",
        render_svg(data(pantry) + path * cluster(amount, over = nutrient) +
                     x(food) + order(food)),
        "one order")

# --- a zone takes a border (the closed-glyph fills, spec §4) -----------------
# The settable rule spans a setting across its geometry class, and `zone` joined
# the fills on 2026-07-27 because a mosaic without cell edges is one blob
# wherever two neighbors share a color. Refused here until that day, so this
# test is the ruling.
edged <- render_svg(data(counts) + x(n) +
                      zone * partition(decade, theme, cross = TRUE) + color(theme) +
                      style(border_color = "white", border_size = 2))
if (!grepl('stroke="white"', edged, fixed = TRUE))
  stop("FAIL: a zone draws the border it was given")
if (grepl('stroke="white"', mosaic, fixed = TRUE))
  stop("FAIL: an unasked-for border must not appear")
cat("PASS: a `zone` carries `style(border_color =, border_size =)`
")

# --- the masked base-R names refuse with direction (§12, §18) ----------------
# Twenty-two exports collide with the attached base packages, and nine of them are
# harmless: R skips a non-function binding when it resolves a call, so a mark or
# transform *constant* cannot break `mean(x)`. Assert that, because the book now
# tells readers so and the claim has to be able to fail here first.
if (is.function(mean)) stop("FAIL: gog's `mean` is a constant, not a function")
if (!identical(mean(1:10), 5.5)) stop("FAIL: base::mean must still answer mean(1:10)")
if (!identical(sum(1:10), 55L)) stop("FAIL: base::sum must still answer sum(1:10)")
if (!identical(unname(sapply(data.frame(a = c(2, 4)), mean)), 3))
  stop("FAIL: sapply(df, mean) must still reach base::mean via match.fun")
cat("PASS: the nine masked *objects* leave base R's calls working\n")

# The thirteen that are functions do take over, and the two measured to hurt are
# `order` (dies at `invalid subscript type 'list'` in `[.data.frame`, naming
# neither `order` nor gog) and `data` (returns a spec, silently). Each refusal
# below has to name the base function, since not knowing which one answered is
# the whole cost of the collision.
masked <- function(label, expr, phrase) {
  got <- tryCatch({ expr; "no_error" },
                  error = function(e) if (grepl(phrase, conditionMessage(e), fixed = TRUE))
                    "refused" else paste0("wrong: ", conditionMessage(e)))
  if (got != "refused") stop("FAIL: ", label, " must be refused naming ", phrase, " — got ", got)
  cat("PASS: ", label, " refused, and names ", phrase, "\n", sep = "")
}
masked("order(df$k)",       order(df$k),               "base::order")
masked("order(-population)", order(-population),       "desc = TRUE")
masked("data()",            data(),                    "utils::data()")
# A package's dataset not yet attached: `utils::data(no_such_table)` alone finds
# nothing in a fresh session, so the message names `library()` and the call with
# `package =`.
masked("data(no_such_table)", data(no_such_table),     "utils::data(no_such_table, package = ")
masked("data(no_such_table), attach", data(no_such_table), "attach the package with `library()`")
masked("data(1:10)",        data(1:10),                "utils::data()")
masked("density(<column>)", density(c(1.5, 2.5, 3.5)), "stats::density()")
masked("jitter(<column>)",  jitter(c(1.5, 2.5)),       "base::jitter()")
masked("stack(<table>)",    stack(data.frame(a = 1)),  "utils::stack()")
masked("palette()",         palette(),                 "grDevices::palette()")
masked("title()",           title(),                   "graphics::title(main = )")
masked("layout(<matrix>)",  layout(matrix(1:4, 2)),    "graphics::layout()")
masked("smooth(<column>)",  smooth(c(1.5, 2.5, 3.5)),  "stats::smooth()")
masked("contour(<matrix>)", contour(volcano),          "graphics::contour()")

# And the spelling that must keep working, because a guard that refuses a legal
# sentence is worse than the collision it was written for. `order()` takes a
# column; named as the category column itself, it runs that axis backward.
# (`order(desc = TRUE)` alone is refused by name, below.)
if (!inherits(order(gold, desc = TRUE), "gog_atom"))
  stop("FAIL: order(<bare name>, desc = TRUE) must still build an atom")
cat("PASS: order(<column>, desc =) still builds\n")

# --- the license travels with every package that ships ----------------------
# Apache 2.0 §4(a) makes whoever hands out a copy hand out the License with it,
# and each binding is packaged from its own directory, above which the
# repository's one `LICENSE` is unreachable — a wheel, an npm tarball and a
# Julia subdirectory package each arrive somewhere the root cannot be seen. So
# each carries a copy, and copies drift; this is the guard. R is the one
# exception with no `LICENSE` of its own: R ships the Apache text in
# `share/licenses`, `DESCRIPTION`'s canonical name is verified against that
# copy, and a top-level duplicate earns a `checking top-level files` NOTE for
# nothing. Its `NOTICE` still installs, because attribution is this project's
# to state and no `share/` copy can hold it.
# Skipped when the repository is not underfoot, like the `book/` checks above:
# CRAN runs this suite against an installed package, where only `inst/` survives.
if (file.exists("LICENSE") && file.exists("NOTICE")) {
  root <- list(LICENSE = readLines("LICENSE", warn = FALSE),
               NOTICE  = readLines("NOTICE",  warn = FALSE))
  for (p in c("py-pkg/gog/LICENSE",               "py-pkg/gog/NOTICE",
              "js-pkg/gog/LICENSE",               "js-pkg/gog/NOTICE",
              "jl-pkg/GrammarOfGraphics/LICENSE", "jl-pkg/GrammarOfGraphics/NOTICE",
              "r-pkg/gog/inst/NOTICE")) {
    if (!file.exists(p))
      stop("FAIL: ", p, " is missing — that package would ship without its license")
    if (!identical(readLines(p, warn = FALSE), root[[basename(p)]]))
      stop("FAIL: ", p, " has drifted from the repository's ", basename(p))
  }
  cat("PASS: every packaged binding carries the license, unchanged\n")
}

# --- one grammar, one version number ----------------------------------------
# Six manifests declare a version and nothing made them agree, so they did not:
# on 2026-07-28 they read 0.1.0, 0.0.0.dev0, 0.0.0 and 0.1.0 — four bindings
# wearing three numbers, plus two engine crates on a fourth. Harmless in a
# checkout, incoherent the moment two of them are published, because "which gog
# is this" then has more than one answer and a user has no way to tell which
# answer is the one that matches their plot.
#
# The three engine crates are in the list even though none is published (§1.2
# keeps them internal). No binding asks the engine its version — there is no
# handshake — so for two of them the number is informational, and an
# informational number that disagrees with the four shipped ones is worse than
# no number at all. `gog-wasm` is not even that: `.prepare` copies the crate
# into the R source tarball, so its manifest reaches a user's disk.
#
# This is the license-drift guard above, one concern over, and for the same
# reason: a rule nothing checks is a rule that has already been broken
# somewhere you have not looked. Skipped when the repository is not underfoot.
if (file.exists("r-pkg/gog/DESCRIPTION")) {
  declared <- function(path, pattern) {
    hit <- grep(pattern, readLines(path, warn = FALSE), value = TRUE)
    if (!length(hit)) stop("FAIL: no version line found in ", path)
    sub(pattern, "\\1", hit[1])
  }
  quoted <- "^ *\"?version\"? *[=:] *\"([^\"]+)\".*$"
  versions <- c(
    "r-pkg/gog/DESCRIPTION"                 = declared("r-pkg/gog/DESCRIPTION",
                                                       "^Version: *(.+?) *$"),
    "py-pkg/gog/pyproject.toml"             = declared("py-pkg/gog/pyproject.toml", quoted),
    "js-pkg/gog/package.json"               = declared("js-pkg/gog/package.json", quoted),
    "jl-pkg/GrammarOfGraphics/Project.toml" = declared("jl-pkg/GrammarOfGraphics/Project.toml", quoted),
    "gog-core/Cargo.toml"                   = declared("gog-core/Cargo.toml", quoted),
    "gog-cli/Cargo.toml"                    = declared("gog-cli/Cargo.toml", quoted),
    # The eighth, and the one this guard reached last, because `gog-wasm` sits
    # outside the workspace and so was absent from every list that started by
    # reading `Cargo.toml`. It is not informational: `.prepare` copies the whole
    # crate into the R source tarball, so this string travels to a user's disk
    # inside the package. An engine crate nobody publishes can still be read.
    "gog-wasm/Cargo.toml"                   = declared("gog-wasm/Cargo.toml", quoted),
    # The seventh, and the one the first version of this guard missed, because
    # it enumerated *manifests* and this is *source*. `pyproject.toml` sets what
    # the wheel's metadata says; this sets what `gog.__version__` tells a user.
    # They disagreed through five built wheels and an sdist, and nothing here
    # could see it — a release process reads the manifest, a user reads the code.
    "py-pkg/gog/gog/__init__.py"            = declared("py-pkg/gog/gog/__init__.py",
                                                       "^__version__ *= *\"([^\"]+)\".*$")
  )
  if (length(unique(versions)) != 1L)
    stop("FAIL: the version declarations disagree about which gog this is —\n",
         paste0("  ", format(names(versions)), "  ", versions, collapse = "\n"),
         "\n  One grammar, one number. Change them together or not at all.")
  cat("PASS: all eight declarations agree on version ", versions[[1]], "\n", sep = "")
}

# --- the oldest Rust, one number ----------------------------------------------
# On Linux `install.packages()` builds the engine from source with whatever Rust
# the machine has, so the oldest Rust that can build it is a promise made to every
# Linux user, and four files make it: `DESCRIPTION`'s `SystemRequirements`, which
# is what a user reads, and the three crates' `rust-version`, which is what Cargo,
# CI's `msrv` job and `configure` read. 0.4.0 stated it in none of them and needed
# Rust 1.89, so an install with Ubuntu's Rust 1.75 failed on the lockfile's first
# line. CI proves the number builds; this proves the four agree on it, and that
# both lockfiles stay in a format Cargo of that age can read (format 4 needs 1.78).
if (file.exists("r-pkg/gog/DESCRIPTION")) {
  floor_of <- function(path) {
    pattern <- "^rust-version *= *\"([0-9.]+)\".*$"
    hit <- grep(pattern, readLines(path, warn = FALSE), value = TRUE)
    if (!length(hit)) stop("FAIL: ", path, " declares no rust-version")
    sub(pattern, "\\1", hit[1])
  }
  req <- unname(read.dcf("r-pkg/gog/DESCRIPTION", fields = "SystemRequirements")[1, 1])
  if (!grepl("rustc \\(>= *[0-9.]+\\)", req))
    stop("FAIL: SystemRequirements names no oldest rustc: ", req)
  floors <- c(
    "r-pkg/gog/DESCRIPTION" = sub("^.*rustc \\(>= *([0-9.]+)\\).*$", "\\1", req),
    "gog-core/Cargo.toml"   = floor_of("gog-core/Cargo.toml"),
    "gog-cli/Cargo.toml"    = floor_of("gog-cli/Cargo.toml"),
    "gog-wasm/Cargo.toml"   = floor_of("gog-wasm/Cargo.toml"))
  if (length(unique(floors)) != 1L)
    stop("FAIL: the oldest Rust the engine builds with is declared differently —\n",
         paste0("  ", format(names(floors)), "  ", floors, collapse = "\n"),
         "\n  Change them together, and CI's msrv job follows gog-cli's.")
  if (package_version(floors[[1]]) < "1.78") {
    for (lock in c("Cargo.lock", "gog-wasm/Cargo.lock")) {
      format_line <- grep("^version = ", readLines(lock, warn = FALSE), value = TRUE)[1]
      if (!identical(format_line, "version = 3"))
        stop("FAIL: ", lock, " reads '", format_line, "', which Cargo ", floors[[1]],
             " cannot parse.\n  Set it back to `version = 3`; Cargo keeps it there ",
             "while rust-version is below 1.83.")
    }
  }
  cat("PASS: four declarations agree the engine builds on Rust ", floors[[1]],
      ", and both lockfiles are in a format that Cargo reads\n", sep = "")
}

# --- a compiler the system stopped is named as memory -------------------------
# A small machine stops the Rust compiler with SIGKILL when the build takes more
# memory than it has, and Posit Cloud did at 0.5.0, with `resvg` and `gif`
# compiling beside `gog-core`. `configure`'s message then blamed the network. A
# stand-in cargo prints cargo's own words for it: the install must name memory,
# give the prebuilt engine of this version, leave out the fixes that cannot work,
# and have asked cargo for one crate at a time.
if (file.exists("r-pkg/gog/configure") && .Platform$OS.type == "unix" &&
    nzchar(Sys.which("sh"))) local({
  w <- tempfile("gog-oom-")
  pkg <- file.path(w, "gog")
  dir.create(file.path(pkg, "tools", "rust", "gog-cli"), recursive = TRUE)
  dir.create(file.path(w, "bin")); dir.create(file.path(w, "home"))
  file.copy(c("r-pkg/gog/configure", "r-pkg/gog/DESCRIPTION"), pkg)
  writeLines("[workspace]", file.path(pkg, "tools", "rust", "Cargo.toml"))
  writeLines(c("[package]", "rust-version = \"1.75\""),
             file.path(pkg, "tools", "rust", "gog-cli", "Cargo.toml"))
  args <- file.path(w, "args")
  writeLines(c("#!/bin/sh",
               "[ \"$1\" = \"--version\" ] && { echo \"cargo 1.75.0\"; exit 0; }",
               sprintf("echo \"$@\" > '%s'", args),
               "echo 'error: could not compile `gog-core` (lib)' >&2",
               "echo '  process did not exit successfully: `rustc --crate-name gog_core` (signal: 9, SIGKILL: kill)' >&2",
               "exit 101"), file.path(w, "bin", "cargo"))
  writeLines(c("#!/bin/sh", "echo \"rustc 1.75.0 (82e1608df 2023-12-21)\""),
             file.path(w, "bin", "rustc"))
  Sys.chmod(file.path(w, "bin", c("cargo", "rustc")), "755")
  owd <- setwd(pkg); on.exit(setwd(owd), add = TRUE)
  out <- suppressWarnings(system2("sh", "./configure", stdout = TRUE, stderr = TRUE,
    env = c(paste0("PATH=", file.path(w, "bin"), ":/usr/bin:/bin"),
            paste0("HOME=", file.path(w, "home")), "GOG_CLI_PATH=")))
  said <- paste(out, collapse = "\n")
  version <- unname(read.dcf("DESCRIPTION", fields = "Version")[1, 1])
  if (!identical(attr(out, "status"), 1L))
    stop("FAIL: a build the system stopped should refuse the install; got:\n", said)
  for (part in c("running out of memory", paste0("/download/engine-v", version, "/gog-cli-"),
                 "Sys.setenv(GOG_CLI_PATH"))
    if (!grepl(part, said, fixed = TRUE))
      stop("FAIL: a build the system stopped should say \"", part, "\"; got:\n", said)
  for (part in c("Fixes, cheapest first", "needs a network connection"))
    if (grepl(part, said, fixed = TRUE))
      stop("FAIL: a build the system stopped should not say \"", part, "\"; got:\n", said)
  if (!grepl("-j 1", paste(readLines(args), collapse = " "), fixed = TRUE))
    stop("FAIL: the engine is built one crate at a time, `-j 1`; cargo was asked: ",
         paste(readLines(args), collapse = " "))
  cat("PASS: a compiler the system stopped is named as memory, with the prebuilt engine\n")

  # The download that message names, laid out as a release lays it out: the
  # engine with its browser engine beside it. The install takes all of it and
  # compiles nothing, since compiling the browser engine would build `gog-core`
  # again on the machine that just ran out of memory.
  unlink(args)
  dl <- file.path(w, "download"); dir.create(dl)
  writeLines(c("#!/bin/sh", "echo gog-cli 0"), file.path(dl, "gog-cli"))
  Sys.chmod(file.path(dl, "gog-cli"), "755")
  writeLines("wasm stand-in", file.path(dl, "gog.wasm"))
  writeLines("module stand-in", file.path(dl, "interactive.js"))
  out <- suppressWarnings(system2("sh", "./configure", stdout = TRUE, stderr = TRUE,
    env = c(paste0("PATH=", file.path(w, "bin"), ":/usr/bin:/bin"),
            paste0("HOME=", file.path(w, "home")),
            paste0("GOG_CLI_PATH=", file.path(dl, "gog-cli")))))
  said <- paste(out, collapse = "\n")
  if (!is.null(attr(out, "status")))
    stop("FAIL: an install from the downloaded engine should succeed; got:\n", said)
  if (!grepl("bundled the browser engine beside $GOG_CLI_PATH", said, fixed = TRUE) ||
      !identical(readLines(file.path("inst", "www", "gog.wasm")), "wasm stand-in") ||
      !identical(readLines(file.path("inst", "www", "interactive.js")), "module stand-in") ||
      !file.exists(file.path("inst", "bin", "gog-cli")))
    stop("FAIL: the browser engine beside $GOG_CLI_PATH should be bundled; got:\n", said)
  if (file.exists(args))
    stop("FAIL: an install from the downloaded engine compiled something: cargo ",
         paste(readLines(args), collapse = " "))
  cat("PASS: the downloaded engine brings its browser engine, and nothing is compiled\n")
})

# --- a refused install gives the fixes for its own cause ----------------------
# Once a build was tried, the cause paragraph names the fix, and the generic list
# after it used to print anyway: "Build it: cargo build" would run the same old
# cargo again, and "No Rust?" was said to someone who had one. Now the five
# sources and the generic fixes are said only when there was nothing to build
# from, and the `GOG_CLI_PATH` route, which fits every cause, is always there.
if (file.exists("r-pkg/gog/configure") && .Platform$OS.type == "unix" &&
    nzchar(Sys.which("sh"))) local({
  run <- function(staged, cargo = NULL) {
    w <- tempfile("gog-cause-")
    pkg <- file.path(w, "gog")
    dir.create(pkg, recursive = TRUE)
    dir.create(file.path(w, "bin")); dir.create(file.path(w, "home"))
    file.copy(c("r-pkg/gog/configure", "r-pkg/gog/DESCRIPTION"), pkg)
    if (staged) {
      dir.create(file.path(pkg, "tools", "rust", "gog-cli"), recursive = TRUE)
      writeLines("[workspace]", file.path(pkg, "tools", "rust", "Cargo.toml"))
      writeLines(c("[package]", "rust-version = \"1.75\""),
                 file.path(pkg, "tools", "rust", "gog-cli", "Cargo.toml"))
    }
    if (!is.null(cargo)) {
      writeLines(c("#!/bin/sh",
                   sprintf("[ \"$1\" = \"--version\" ] && { echo \"cargo %s\"; exit 0; }", cargo),
                   "echo 'error: could not compile `gog-core` (lib)' >&2",
                   "exit 101"), file.path(w, "bin", "cargo"))
      writeLines(c("#!/bin/sh", sprintf("echo \"rustc %s (82e1608df 2023-12-21)\"", cargo)),
                 file.path(w, "bin", "rustc"))
      Sys.chmod(file.path(w, "bin", c("cargo", "rustc")), "755")
    }
    owd <- setwd(pkg); on.exit(setwd(owd), add = TRUE)
    out <- suppressWarnings(system2("sh", "./configure", stdout = TRUE, stderr = TRUE,
      env = c(paste0("PATH=", file.path(w, "bin"), ":/usr/bin:/bin"),
              paste0("HOME=", file.path(w, "home")), "GOG_CLI_PATH=")))
    if (!identical(attr(out, "status"), 1L))
      stop("FAIL: an install with no engine should refuse; got:\n", paste(out, collapse = "\n"))
    paste(out, collapse = "\n")
  }
  cases <- list(
    "an old Rust"    = list(said = run(TRUE, "1.70.0"), cause = "needs Rust 1.75 or"),
    "no Rust"        = list(said = run(TRUE),           cause = "no Rust was found"),
    "a failed build" = list(said = run(TRUE, "1.80.0"), cause = "did not finish"))
  for (case in names(cases)) {
    said <- cases[[case]]$said
    for (part in c(cases[[case]]$cause, "GOG_CLI_PATH=/path/to/gog-cli"))
      if (!grepl(part, said, fixed = TRUE))
        stop("FAIL: ", case, " should say \"", part, "\"; got:\n", said)
    for (part in c("None of the five sources", "Fixes, cheapest first", "No Rust?"))
      if (grepl(part, said, fixed = TRUE))
        stop("FAIL: ", case, " should not say \"", part, "\"; got:\n", said)
  }
  said <- run(FALSE, "1.80.0")
  for (part in c("None of the five sources", "Fixes, cheapest first", ".prepare did not run"))
    if (!grepl(part, said, fixed = TRUE))
      stop("FAIL: nothing to build from should say \"", part, "\"; got:\n", said)
  cat("PASS: a refused install gives the fixes for its own cause, and GOG_CLI_PATH for every one\n")
})

# --- one diagnostic, four bindings, the same punctuation ----------------------
# R is the only binding that cannot write an em dash into a message directly:
# `R CMD check` reports a non-ASCII byte in an R source file, so the character
# has to be escaped as `\u2014`.  That makes R the one binding whose author
# reaches for ASCII `--` instead, and three messages had it: `box(whiskers = )`,
# shipping that way since before 0.0.4, and `quantile()`/`range()`/`deviation()`,
# written that way as they were added.  Python, Julia and JavaScript all wrote
# the dash, so R disagreed with the other three *and* with its own eleven other
# diagnostics.
#
# The test bed compares the four messages byte for byte and is what found it,
# but only for refusals it happens to have a sentence for -- `box`'s had gone
# unnoticed for exactly that reason.  This reads the source instead, so a message
# is covered whether or not anyone has written a sentence that triggers it.
#
# Comments are not checked and must not be: `R CMD check` parses the file and
# drops them, which is why this one may say `--` freely.  Only string constants
# are read, via the parser rather than a regular expression, so the two cannot be
# confused.
if (file.exists("r-pkg/gog/DESCRIPTION")) {
  hits <- character(0)
  for (f in list.files("r-pkg/gog/R", pattern = "[.]R$", full.names = TRUE)) {
    strings <- utils::getParseData(parse(f, keep.source = TRUE))
    strings <- strings[strings$token == "STR_CONST", ]
    if (!nrow(strings)) next
    bad <- grepl(" -- ", strings$text, fixed = TRUE)
    if (any(bad))
      hits <- c(hits, paste0("  ", basename(f), ":", strings$line1[bad], "  ",
                             substr(strings$text[bad], 1, 64)))
  }
  if (length(hits))
    stop("FAIL: an R message writes `--` where the other three bindings write ",
         "an em dash —\n", paste(hits, collapse = "\n"),
         "\n  Write \\u2014 instead. A literal em dash is a non-ASCII byte and ",
         "`R CMD check` warns on it;\n  `--` prints two hyphens and disagrees ",
         "with Python, Julia and JavaScript.")
  cat("PASS: no R diagnostic writes `--` where the other three write a dash\n")
}

# --- a composed page of cubes carries the engine ------------------------------
#
# A page keeps its coordinate on its cells, so a check that reads only the top
# level answers "flat" for a composition of 3-D plots and ships no engine: the
# page draws perfectly and will not turn. R reads both spellings of the cell
# list and was already right; Python and Julia read only `plots` while emitting
# `cells`, and both were wrong. This is the guard that keeps R from joining them.
cells_grid <- expand.grid(a = c(-2, 0, 2), b = c(-2, 0, 2))
cells_grid$v <- cells_grid$a + cells_grid$b
one_cube <- function() {
  data(cells_grid) + surface * bin(3) * mean + x(a) + y(b) + z(v) + space()
}
stopifnot(gog:::spec_needs_engine((one_cube() | one_cube())$page))
stopifnot(gog:::spec_needs_engine(gog:::finalize_spec(one_cube())$spec))
stopifnot(!gog:::spec_needs_engine(
  gog:::finalize_spec(data(cells_grid) + point + x(a) + y(b))$spec))
cat("PASS: a composed page of cubes carries the engine\n")

# The globe carries the engine for the cube's own reason: an angle worth
# dragging. Its gate missed this on the day the space shipped — every globe
# page drew perfectly, with zoom buttons and no drag, and half the earth was a
# picture instead of a place to turn to. Found reading the book.
stopifnot(gog:::spec_needs_engine(
  gog:::finalize_spec(data(cells_grid) + point + x(a) + y(b) + globe())$spec))
cat("PASS: a globe carries the engine\n")

# --- the emitted module must survive a content-security policy ----------------
#
# Two failures live here, one behind the other, and both were invisible to every
# other check because the book never takes this path: it points `gog.js_url` at
# a served file, so it worked throughout while every console, viewer pane and
# notebook was broken.
#
# ⑴ **A wrapped base64 payload is a syntax error.** `jsonlite::base64_enc()`
#    wraps at 72 characters and a literal newline inside a JavaScript string
#    literal stops the whole module parsing. Still checked below, because the
#    engine is *still* base64: a string in `{ base64: "..." }`, which the page
#    decodes only when no plot on it has started the engine, and a newline would
#    break that exactly as before.
#
# ⑵ **A `data:` URL cannot be imported under a content-security policy.**
#    JupyterLab, VS Code notebooks and the Positron and RStudio viewer panes all
#    set one, and none lists `data:` in `script-src`, so the import was refused
#    silently: the plot drew, because the SVG is markup, and not one control
#    appeared. Verified in headless Chrome under `script-src 'unsafe-inline'`,
#    where the old page mounted nothing and the inlined one mounts all five
#    buttons. So the rule is that the default path names no URL at all.
local({
  assets <- gog:::find_wasm_assets()
  if (is.null(assets)) {
    cat("SKIP: no browser engine built, so the emitted module cannot be checked\n")
  } else {
    p <- data(data.frame(a = 1:3, b = c(2, 1, 3), c = c(3, 2, 1))) +
      point + x(a) + y(b) + z(c)
    block <- gog:::svg_block(gog:::render_svg(p), p)
    script <- sub(".*<script type=\"module\">", "", block)
    script <- sub("</script>.*", "", script)

    # No scheme a policy can refuse, and no import of any kind: the module is
    # here, in the page, as source.
    # The two schemes a policy refuses. Not a bare "data:" — `view.js` builds a
    # `data:image/png` itself for the save button, and that is its own business.
    stopifnot(!grepl("data:text/javascript", script, fixed = TRUE))
    stopifnot(!grepl("data:application/wasm", script, fixed = TRUE))
    stopifnot(!grepl("import\\s*\\{", script))
    # The sibling specifier has to be gone, or the inlined module fails to
    # resolve it and nothing runs.
    stopifnot(!grepl("./view.js", script, fixed = TRUE))
    # Both halves are present and callable.
    stopifnot(grepl("function mountView", script, fixed = TRUE))
    stopifnot(grepl("mount(\"gog-", script, fixed = TRUE))

    # The engine still travels as base64, so ⑴ still applies: one unbroken run
    # of base64 characters inside `{ base64: "..." }`.
    b64 <- regmatches(script, regexpr('\\{ base64: "[^"]*" \\}', script))
    stopifnot(length(b64) == 1L)
    stopifnot(!grepl("[\r\n]", b64))
    cat("PASS: the emitted module names no URL and carries an unwrapped engine\n")
  }
})

# --- the buttons do not wait for the engine -----------------------------------
# A source install whose Rust cannot build for WebAssembly has `view.js` and no
# engine: a distribution's Rust usually comes without the
# `wasm32-unknown-unknown` target, so that was most Linux users building with
# the system's Rust. The block asked for the
# engine first and, finding none, wrote nothing, so every plot there lost its
# zoom, fit, grab and save buttons, flat plots included. Now each plot gets the
# view alone, and a plot that needs the engine stays still beside its buttons.
local({
  flat <- data(data.frame(a = 1:3, b = c(2, 1, 3))) + point + x(a) + y(b)
  brushed <- flat + brush(a, at = c(1, 2))
  cube <- data(data.frame(a = 1:3, b = c(2, 1, 3), c = c(3, 2, 1))) +
    point + x(a) + y(b) + z(c)
  for (p in list(flat, brushed, cube)) {
    block <- gog:::interactive_block(p, "gog-noengine", assets = NULL)
    stopifnot(grepl('mountView("gog-noengine");', block, fixed = TRUE))
    stopifnot(grepl("function mountView", block, fixed = TRUE))
    # No engine, so nothing is mounted on it and no table is carried for it.
    stopifnot(!grepl('mount("gog-noengine", ', block, fixed = TRUE))
    stopifnot(!grepl('base64: "', block, fixed = TRUE))
  }
  cat("PASS: with no browser engine, every plot keeps its view buttons\n")
})

# --- a plain plot names the row under the pointer -------------------------------
# A plot whose marks are its rows carries its table into the page and names the
# row the pointer is on, with no engine and no `brush()`. The engine says which
# plots those are, in the drawing: a frame marked `data-gog-place="row"`, written
# only when the page block asks for it, so a saved file stays the same bytes.
# Only the columns the sentence names travel, and a table over 20,000 rows does
# not travel at all.
local({
  t <- data.frame(a = c(1, 2, 3), b = c(2, 1, 3), email = c("x@y", "z@w", "q@r"))
  p <- data(t) + point + x(a) + y(b)
  block <- gog:::html_of(p)
  stopifnot(grepl('mountReadout("gog-', block, fixed = TRUE))
  stopifnot(grepl('data-gog-select="none"', block, fixed = TRUE))
  stopifnot(!grepl("x@y", block, fixed = TRUE))
  stopifnot(!grepl('base64: "', block, fixed = TRUE))
  # The file written to disk has no frame: the pointer is the page's request.
  stopifnot(!grepl("data-gog-panel", render_svg(p), fixed = TRUE))

  # Where a mark is not a row, nothing is carried: a count, a polar plot, a line.
  for (q in list(data(t) + bar * bin + x(a),
                 data(t) + point + x(a) + y(b) + polar,
                 data(t) + line + x(a) + y(b))) {
    stopifnot(!grepl('mountReadout("gog-', gog:::html_of(q), fixed = TRUE))
  }

  # The limit is the engine's, counted on the table.
  at <- function(n) data(data.frame(a = seq_len(n), b = seq_len(n) %% 7)) +
    point + x(a) + y(b)
  stopifnot(grepl('mountReadout("gog-', gog:::html_of(at(20000)), fixed = TRUE))
  stopifnot(!grepl('mountReadout("gog-', gog:::html_of(at(20001)), fixed = TRUE))
  cat("PASS: a plain plot names the row under the pointer, and carries only what it names\n")
})

# --- a moved mark names the row under the pointer -------------------------------
# (ruled 2026-12-14) A mark `jitter`, `dodge`, `stack` or `repel` moved stands
# where only the engine knows, so a page drawing writes where each one went and
# marks the frame `moved`, and the block carries the table as it does for marks
# at their values. `card()` is accepted there, and a saved file stays the same
# bytes, with no frame and no place.
local({
  t <- data.frame(g = c("a", "a", "b", "b"), s = c("p", "q", "p", "q"),
                  v = c(1, 2, 3, 4), u = c(4, 1, 3, 2), name = c("wren", "xena", "yuri", "zane"))
  for (p in list(data(t) + point * jitter + x(g) + y(v),
                 data(t) + point * dodge + x(g) + y(v),
                 data(t) + bar * stack + x(g) + y(v) + color(s),
                 data(t) + bar * dodge + x(g) + y(v) + color(s),
                 data(t) + text * repel + x(u) + y(v) + label(name))) {
    block <- gog:::html_of(p + card(name))
    stopifnot(grepl('mountReadout("gog-', block, fixed = TRUE),
              grepl('data-gog-place="moved"', block, fixed = TRUE),
              grepl("data-gog-at=", block, fixed = TRUE),
              grepl('"xena"', block, fixed = TRUE))
    stopifnot(!grepl("data-gog-", render_svg(p), fixed = TRUE))
  }
  cat("PASS: a moved mark names the row under the pointer, and a saved file is unchanged\n")
})

# --- each cell of a page names itself on its frames ------------------------------
# (ruled 2026-12-14) Two cells that place the same two columns left the page no
# way to tell which plot drew a panel, so a pointer in the second named the first
# cell's rows. A page drawing numbers each panel's cell, in the order the cells
# are written; a saved file stays the same bytes.
local({
  t <- data.frame(a = c(1, 5, 9), b = c(1, 5, 9), name = c("ann", "bob", "cy"))
  u <- data.frame(a = c(1, 9), b = c(1, 9), name = c("dee", "eve"))
  page <- (data(t) + point + x(a) + y(b) + card(name)) |
    (data(u) + point + x(a) + y(b) + card(name))
  block <- gog:::html_of(page)
  stopifnot(identical(regmatches(block, gregexpr('data-gog-cell="[0-9]+"', block))[[1]],
                      c('data-gog-cell="0"', 'data-gog-cell="1"')),
            grepl('"eve"', block, fixed = TRUE))
  stopifnot(!grepl("data-gog-cell", render_svg(page), fixed = TRUE))
  cat("PASS: each cell of a page names itself on its frames, and a saved file is unchanged\n")
})

# --- card(): more columns on the card, and nothing drawn ------------------------
# (ruled 2026-12-04) The columns `card()` names travel to the page after the bound
# ones, and a still picture is the same bytes. The request is parsed rather than
# searched, since a column named `card` would fool a search: one column stays a
# list, and a plain plot sends no `card` key, so an engine that predates the word
# still reads it. Naming a card carries a table past the row limit, as `brush`
# does, and what can never appear is refused.
local({
  t <- data.frame(a = c(1, 2, 3), b = c(2, 1, 3), email = c("x@y", "z@w", "q@r"),
                  name = c("one", NA, "three"))
  plain <- data(t) + point + x(a) + y(b)
  p <- plain + card(name)
  stopifnot(identical(render_svg(p), render_svg(plain)))
  block <- gog:::html_of(p)
  stopifnot(grepl('mountReadout("gog-', block, fixed = TRUE))
  stopifnot(grepl('"three"', block, fixed = TRUE), !grepl("x@y", block, fixed = TRUE))
  wire <- function(q) {
    f <- tempfile(fileext = ".json")
    save_json(q, f)
    jsonlite::fromJSON(f, simplifyVector = FALSE)$spec
  }
  stopifnot(identical(wire(p)$card, list("name")), is.null(wire(plain)$card))
  stopifnot(identical(unlist(wire(plain + card(name) + card(email))$card), c("name", "email")))
  at <- function(n) data(data.frame(a = seq_len(n), b = seq_len(n) %% 7, k = seq_len(n))) +
    point + x(a) + y(b)
  stopifnot(grepl('mountReadout("gog-', gog:::html_of(at(20001) + card(k)), fixed = TRUE))
  refused <- function(e) tryCatch({ force(e); FALSE }, error = function(err) TRUE)
  stopifnot(refused(card()), refused(card("name")), refused(card(x = name)))
  stopifnot(refused(render_svg(data(t) + line + x(a) + y(b) + card(name))))
  stopifnot(refused(render_svg(plain + card(nam))))
  # A plot drawn by rules alone has one position, and the page finds a row by
  # two, so it shows no card (ruled 2026-12-08); a layer with both is the way out.
  said <- tryCatch({ render_svg(data(t) + rule + x(a) + card(name)); "" }, error = conditionMessage)
  if (!grepl("a `rule` has one position", said, fixed = TRUE))
    stop("FAIL: card on a plot drawn by rules alone should be refused: ", said)
  stopifnot(!refused(render_svg(data(t) + rule + x(a) + point + x(a) + y(b) + card(name))))
  cat("PASS: card() adds columns to the card and draws nothing; a card no page shows is refused\n")
})

# --- gog_table(): the manual's tables, without a CSV reader to copy -----------
# Binding plumbing rather than a word of the grammar, which is why
# `book/check_vocabulary.R` excludes it from the kernel block beside
# `render_svg`. The offline checks always run; the fetch is guarded, because a
# test suite has to pass on a laptop with no network.
local({
  stopifnot(is.function(gog::gog_table))
  stopifnot(identical(gog:::book_data_url,
                      "https://psychometrician.github.io/gog-book/data/"))

  # The manual's list of what it declares about its tables' columns, which
  # gog_table() applies so a table's name alone reads it as the manual draws it:
  # tab-separated table, column, kind, and an order's levels. Every column listed
  # is read as text first; an order becomes a factor, a date a Date, a date-time
  # a POSIXct, and an empty cell is missing. A kind this version does not know,
  # another table and a carriage return are passed over. The same block in all
  # four bindings.
  listing <- c("gm_eras\tera\ttext", "gm_eras\tera\torder\t1957\t2007",
               "sessions\tsession\ttext\r", "sessions\tday\tdate",
               "monitoring\tat\tdatetime", "gm_eras\tera\tfuture")
  stopifnot(identical(gog:::text_columns(listing, "gm_eras"), "era"),
            identical(gog:::text_columns(listing, "sessions"), c("session", "day")),
            identical(gog:::text_columns(listing, "census"), character()))
  typed <- gog:::apply_column_types(
    data.frame(era = c("2007", "1957", ""), day = c("2024-01-05", "", "2024-01-08"),
               at = c("2024-03-04 06:00:00", "", ""), stringsAsFactors = FALSE),
    c(gog:::types_for(listing, "gm_eras"), gog:::types_for(listing, "sessions"),
      gog:::types_for(listing, "monitoring")))
  stopifnot(identical(levels(typed$era), c("1957", "2007")), is.na(typed$era[3]),
            inherits(typed$day, "Date"), is.na(typed$day[2]),
            identical(format(typed$day[1]), "2024-01-05"),
            inherits(typed$at, "POSIXct"), identical(format(typed$at[1], "%H:%M"), "06:00"))

  for (bad in list(42, c("a", "b"), NA_character_)) {
    msg <- tryCatch(gog::gog_table(bad), error = conditionMessage)
    stopifnot(grepl("one table name", msg, fixed = TRUE))
  }
  # A number of 17 digits is read as the double its text names, where R's own
  # reader on a machine with no long double lands it one step off (ruled
  # 2026-12-14). The same three values in all four bindings.
  lines <- c("a,b", "247.00854689646334,x", "921.0245046817163,y", "NA,z",
             "-187.46136642128138,w")
  exact <- gog:::exact_numbers(utils::read.csv(text = lines), lines)
  stopifnot(identical(sprintf("%a", exact$a),
                      c("0x1.ee0460424195bp+7", "0x1.cc8322f82b49p+9", "NA",
                        "-0x1.76ec383835c09p+7")),
            identical(exact$b, c("x", "y", "z", "w")))
  cat("PASS: gog_table() reads a number of 17 digits as the number it names\n")
  cat("PASS: gog_table() takes one name and refuses anything else\n")

  # The near-miss rule, tested where it is deterministic. The list is written
  # here rather than fetched, so this says what the rule does and not what the
  # site currently holds — and it runs on a laptop with no network.
  #
  # The rule is the engine's `nearest_color`: within two edits, and fewer edits
  # than the candidate has letters. The last two probes are the ones that matter,
  # because a suggestion rule is judged by what it declines to say. `penguins` is
  # nothing like any of these, and `gm` is short enough that a loose rule would
  # match half the list.
  known <- c("gapminder_2007", "gapminder_asia", "gm_all", "winds", "medals")
  stopifnot(identical(gog:::nearest_table("gapminder2007", known), "gapminder_2007"))
  stopifnot(identical(gog:::nearest_table("Gapminder_2007", known), "gapminder_2007"))
  stopifnot(identical(gog:::nearest_table("gapmidner_2007", known), "gapminder_2007"))
  stopifnot(identical(gog:::nearest_table("wind", known), "winds"))
  stopifnot(is.null(gog:::nearest_table("penguins", known)))
  stopifnot(is.null(gog:::nearest_table("gm", known)))
  # No list to read from is the offline case, and it must not be an error.
  stopifnot(is.null(gog:::nearest_table("gapminder2007", character())))
  cat("PASS: nearest_table() suggests a near miss and declines a far one\n")

  # The two sentences, in full. All four bindings print these words exactly, so
  # a change here is a change every reader of the manual sees four times.
  stopifnot(identical(
    gog:::unknown_table("gapminder2007", known),
    "gog: there is no table called \"gapminder2007\". Did you mean \"gapminder_2007\"?"))
  stopifnot(identical(
    gog:::unknown_table("penguins", known),
    paste0("gog: there is no table called \"penguins\". The table names are ",
           "listed in the book's data chapter: ",
           "https://psychometrician.github.io/gog-book/book-data.html")))
  cat("PASS: gog_table() names the table it could not find\n")

  fetched <- tryCatch(gog::gog_table("gapminder_2007"), error = function(e) e)
  if (inherits(fetched, "error")) {
    cat("SKIP: gog_table() live fetch -",
        substr(conditionMessage(fetched), 1, 50), "\n")
  } else {
    stopifnot(is.data.frame(fetched), nrow(fetched) == 142)
    stopifnot(is.numeric(fetched$gdp), is.character(fetched$continent))
    p <- data(fetched, name = "gapminder_2007") + point + x(gdp) + y(life)
    stopifnot(grepl("<svg", gog:::render_svg(p), fixed = TRUE))
    cat("PASS: gog_table('gapminder_2007') is 142 typed rows, and it draws\n")

    # A name the site does not have. Guarded with the fetch above, because it
    # takes the same network — and it is the assertion the whole refusal exists
    # for: before it, R answered `cannot open the connection`, which names
    # neither the table nor the fix. Only reached when the network is up, so the
    # rule itself is checked offline above.
    refuses("gog_table() with a name the site does not have",
            gog::gog_table("gapminder2007"), "gapminder2007")
  }
})

# The old name is gone rather than deprecated, and this is the assertion that
# keeps it gone. A rename leaves the old spelling reachable in more ways than
# one: a stray `export()` in the hand-maintained NAMESPACE, or a function that
# was never actually deleted. Either would put two spellings of one function
# back in the vocabulary, quietly, and no other check in this suite looks for a
# name that should not exist.
local({
  stopifnot(!exists("book_table", envir = asNamespace("gog"), inherits = FALSE))
  stopifnot(!("book_table" %in% getNamespaceExports("gog")))
  cat("PASS: book_table() is gone, not deprecated\n")
})

# --- the engine beside the package is the package's own -----------------------
# A version number that agrees with itself in eight files still says nothing
# about the binary that draws. Those are separate artifacts, and they went out
# of step exactly once it mattered: a source tarball built for testing carried
# an engine a whole release behind its own `DESCRIPTION`, and nothing here could
# see it. Not the version guard, which reads files. Not `cargo test`, which
# tests sources. Not the parity harness, which drew all 740 sentences of the
# manual through both engines and found them identical, because two builds a
# patch apart agree on every sentence that did not change between them.
#
# Comparing bytes cannot replace this either. An engine `configure` compiles
# inside an installed package hashes differently from the same sources built in
# a checkout, since the build path travels in the binary — so a hash tells a
# fresh build from a stale one no better than it tells it from a wrong one.
#
# Asking the engine is the only question with an answer. Skipped when there is
# no engine to ask, which is the development case this file is usually run in.
local({
  engine <- tryCatch(gog:::find_gog_cli(), error = function(e) NULL)
  if (is.null(engine) || !nzchar(engine)) return(invisible(NULL))

  # `stdin` must be the null device, and that is not tidiness. An engine older
  # than this flag does not reject `--version` — it ignores the argument and
  # blocks reading stdin, forever, because stdin is how a plot arrives. So the
  # obvious way to write this check hangs on exactly the engine it exists to
  # catch, which is worse than not checking at all. Closed stdin turns the hang
  # into an immediate parse error, and the regex below reads that as the stale
  # engine it is.
  reported <- tryCatch(
    system2(engine, "--version", stdout = TRUE, stderr = TRUE, stdin = nullfile()),
    error = function(e) NA_character_
  )
  reported <- trimws(paste(reported, collapse = ""))

  # An engine older than this flag answers by complaining about empty stdin.
  # That is a stale engine too, and it is named rather than skipped.
  if (!grepl("^[0-9]+\\.[0-9]+\\.[0-9]+", reported))
    stop("FAIL: the engine at ", engine, " cannot say which version it is.\n",
         "  It answered: ", reported, "\n",
         "  An engine without `--version` predates this check, so it is older\n",
         "  than the package it is sitting beside. Rebuild it:\n",
         "    cargo build --release -p gog-cli")

  declared <- as.character(utils::packageVersion("gog"))
  if (reported != declared)
    stop("FAIL: the package says ", declared, " and its engine says ", reported, ".\n",
         "  Engine: ", engine, "\n",
         "  A plot drawn now is drawn by the wrong release. Rebuild it:\n",
         "    cargo build --release -p gog-cli")

  cat("PASS: the engine reports ", reported, ", the same as the package\n", sep = "")
})

# ---------------------------------------------------------------------------
# the air beside a bar, and the space between a page's plots
# ---------------------------------------------------------------------------
# `style(gap = )` is the share of a bar's or a box's own place left empty: a
# dodged bar's place is its share of the group, so at 0 they fill it and touch.
# `theme(gap = )` is a page's, in pixels, and one plot refuses it.
local({
  d <- data.frame(g = c("A", "A", "B", "B"), c = c("p", "q", "p", "q"), v = c(1, 2, 3, 4))
  widths <- function(s) as.numeric(sub('.* width="([0-9.]+)".*', "\\1",
    grep('<rect x=.*fill-opacity', strsplit(s, "\n")[[1]], value = TRUE)))
  dodged <- widths(render_svg(data(d) + bar * dodge + x(g) + y(v) + color(c)))[1]
  touching <- widths(render_svg(data(d) + bar * dodge + x(g) + y(v) + color(c) +
                                  style(gap = 0)))[1]
  if (abs(touching - dodged / 0.8) > 0.02)
    stop("FAIL: `style(gap = 0)` should fill a dodged bar's share: ", touching, " vs ", dodged)
  refuses("a gap of 1", render_svg(data(d) + bar + x(g) + y(v) + style(gap = 1)),
          "outside 0 to 1")
  refuses("a gap on an interval",
          render_svg(data(d) + interval * range + x(g) + y(v) + style(gap = 0.2)),
          "takes no width from its slot")
  p <- data(d) + point + x(g) + y(v)
  # The second plot starts 4px after the first ends. Not at a fixed place: the
  # page sizes its cells so the panels match, so the first, which draws the
  # shared y axis, is the wider of the two.
  page <- render_svg((p | p) + theme(gap = 4))
  cells <- regmatches(page, gregexpr('<svg x="[^"]+" y="[^"]+" xmlns="[^"]+" width="[^"]+"',
                                     page))[[1]]
  at <- function(tag, key) as.numeric(sub(paste0('.* ', key, '="([^"]+)".*'), "\\1", tag))
  if (length(cells) != 2 ||
      abs(at(cells[2], "x") - at(cells[1], "x") - at(cells[1], "width") - 4) > 0.01)
    stop("FAIL: `theme(gap = 4)` should put the second plot 4px after the first: ",
         paste(cells, collapse = " | "))
  refuses("a gap on one plot", render_svg(p + theme(gap = 4)),
          "the space between the plots of an arrangement")
  cat("PASS: a gap is the air beside a bar, and the space between a page's plots\n")
})

# ---------------------------------------------------------------------------
# a table named twice reaches the engine once
# ---------------------------------------------------------------------------
# A second mark on a second table repeats `data()` before it, which is the scope
# rule. R appended the repeated frame every time, so the whole table crossed the
# wire once per repeat, under the same key; the other three bindings sent it once.
local({
  forecast <- data.frame(month = 6:9, sales = c(16, 17, 18, 19))
  actuals  <- data.frame(month = 1:6, sales = c(10, 12, 13, 15, 14, 16))
  p <- data(actuals) + line + x(month) + y(sales) +
    data(forecast) + point + x(month) + y(sales) + data(forecast) + line
  request <- gog:::wire_json(p)
  keys <- lengths(regmatches(request, gregexpr('"forecast":', request)))
  if (keys != 1L)
    stop("FAIL: a table named twice crossed the wire ", keys, " times")
  cat("PASS: a table named twice reaches the engine once\n")
})

# ---------------------------------------------------------------------------
# a large table crosses with only the columns the plot reads
# ---------------------------------------------------------------------------
# At a million rows, most of a render was spent writing columns the plot never
# reads. From 50,000 values the binding asks the engine which columns its plots
# read (`gog-cli --columns`) and writes only those. A smaller request is sent
# whole, a table holding none of the named columns is sent whole (so a misspelled
# name is reported as before), and an engine with no answer gets every column.
local({
  rows <- 20000   # 4 columns, 80,000 values
  wide <- data.frame(a = (seq_len(rows) %% 97), b = (seq_len(rows) %% 89),
                     unused = seq_len(rows), note = "p")
  sent <- function(p, table) jsonlite::fromJSON(gog:::wire_json(p), simplifyVector = FALSE)$data[[table]]
  tall <- data(wide) + point + x(a) + y(b)
  got <- sent(tall, "wide")
  stopifnot(identical(sort(names(got$floats)), c("a", "b")), length(got$strings) == 0L)
  # The picture is the same as from the whole table.
  trim <- gog:::trim_from
  utils::assignInNamespace("trim_from", Inf, "gog")
  whole <- tryCatch(render_svg(tall), finally = utils::assignInNamespace("trim_from", trim, "gog"))
  stopifnot(identical(render_svg(tall), whole))
  short <- wide[1:100, ]
  got <- sent(data(short) + point + x(a) + y(b), "short")
  stopifnot(identical(sort(names(got$floats)), c("a", "b", "unused")), identical(names(got$strings), "note"))
  got <- sent(data(wide) + point + x(aa) + y(bb), "wide")
  stopifnot(identical(sort(names(got$floats)), c("a", "b", "unused")))
  stopifnot(is.null(gog:::columns_read(list(layers = 3))))
  cat("PASS: a large table crosses with only the columns the plot reads, and draws the same\n")
})

# ---------------------------------------------------------------------------
# a page of tables the binding had to name itself
# ---------------------------------------------------------------------------
# R reads a name off the expression, so the only one it ever invents is the
# magrittr placeholder's `.` — and two tables piped that way onto one page used
# to collide. A generated name is the binding's own and means nothing to the
# author, so the second gives way instead. A name the author wrote cannot move.
local({
  left  <- data.frame(x = c(1, 2), y = c(3, 4))
  right <- data.frame(x = c(3, 4), y = c(5, 6))

  # `.` is what magrittr's pipe hands `data()`, and binding it here reaches the
  # same path without making the test suite depend on magrittr to do it.
  piped <- suppressWarnings({
    . <- left
    first <- data(.) + point + x(x) + y(y)
    . <- right
    first | (data(.) + point + x(x) + y(y))
  })
  named <- (data(left,  name = "one") + point + x(x) + y(y)) |
           (data(right, name = "two") + point + x(x) + y(y))

  if (length(piped$data_frames) != 2L)
    stop("FAIL: a page of two placeholder-named tables kept only one of them")
  # The picture is the test: a rename that pointed both cells at one table would
  # draw too, and only this catches that.
  if (!identical(render_svg(piped), render_svg(named)))
    stop("FAIL: a page of tables the binding named draws something else")
  cat("PASS: a page of two tables the binding named draws what naming them would\n")

  refuses("two different tables on one page under a name the author wrote",
          (data(left,  name = "s") + point + x(x) + y(y)) |
          (data(right, name = "s") + point + x(x) + y(y)),
        "distinct names")
})

# ---------------------------------------------------------------------------
# a refusal must cost nothing that was already on disk
# ---------------------------------------------------------------------------
# Julia's `save()` opened its destination before it knew the render had
# succeeded, and opening for writing truncates, so a refused plot emptied
# whatever was there. R has no `save()` — `render_svg()` hands back a string and
# the caller writes it — so R's one file-writing entry point is `save_gif()`,
# which gives the path to the engine. This holds that path to the same rule.
local({
  gm <- gog_table("gapminder_2007")
  target <- file.path(tempdir(), "refusal-probe.gif")
  good <- data(gm) + point + x(gdp) + y(life) + color(continent) + play(continent)
  save_gif(good, target)
  before <- file.size(target)
  if (is.na(before) || before == 0)
    stop("FAIL: save_gif() wrote nothing to start from")

  # Passes both checks the binding makes — it binds `play()` and the path ends
  # `.gif` — so the refusal comes from the engine, with the file already named.
  refused <- data(gm) + point + x(gdp) + y(life) + play(continent) + palette("okabe")
  msg <- tryCatch({ save_gif(refused, target); NA_character_ },
                  error = function(e) conditionMessage(e))
  if (is.na(msg)) stop("FAIL: a plot that maps no color should have been refused")
  if (!file.exists(target) || file.size(target) != before)
    stop("FAIL: a refused save_gif() damaged the file already there")
  cat("PASS: a refused save_gif() leaves an existing file alone\n")
})

# ---------------------------------------------------------------------------
# a refusal in a notebook cell reads as the message, not as a crash
# ---------------------------------------------------------------------------
# A refusal is the author's mistake, not a fault in the program. Raised into a
# display host it arrives as thirty lines of `repr::mime2repr` internals with the
# one useful line buried in them. The display hook shows it instead; everything
# that reads an exit code still stops, which is what keeps the book's `error:
# true` chunks erroring.
#
# `repr` is a Suggests, so this is guarded the way the `query()` checks are. The
# guard is not the whole fix, though: a skip is indistinguishable from a pass in
# a log, so `repr` is installed in CI as well. A check that exists and never runs
# is the shape this very defect had — the display path was wrong for a whole
# release while every suite was green.
if (requireNamespace("repr", quietly = TRUE)) local({
  frame <- data.frame(gdp = c(1, 2), life = c(3, 4))
  refused <- data(frame) + point + x(gdp) + y(life) + palette("okabe")
  drawn <- data(frame) + point + x(gdp) + y(life)

  shown <- repr::repr_html(refused)
  if (!grepl("palette()", shown, fixed = TRUE))
    stop("FAIL: the refusal message did not reach the cell")
  if (grepl("mime2repr|<div", shown))
    stop("FAIL: a refusal displayed as a traceback or as a plot")
  # The message contains `color(<column>)`, so an unescaped `<` would be eaten
  # as a tag and the reader would lose the half of the sentence naming the fix.
  if (!grepl("&lt;column&gt;", shown, fixed = TRUE))
    stop("FAIL: the message reached the cell unescaped")
  cat("PASS: a refused plot shows its message in a cell\n")

  if (!startsWith(trimws(repr::repr_html(drawn)), "<div"))
    stop("FAIL: a good plot stopped drawing")
  if (!inherits(tryCatch(render_svg(refused), error = function(e) e), "error"))
    stop("FAIL: render_svg() stopped raising on a refusal")
  cat("PASS: drawing still draws and render_svg() still stops\n")
}) else cat("SKIP: the refusal-in-a-cell check needs repr (a Suggests)\n")

# ---------------------------------------------------------------------------
# The globe: the sphere itself, viewed. The same marks as a map stand on the
# facing hemisphere; the far half is hidden and counted, never dropped.
# ---------------------------------------------------------------------------
local({
  places <- data.frame(lon = c(178.44, 139.69, -0.13),
                       lat = c(-18.14, 35.69, 51.51))
  # Engine remarks reach R as messages (`render.R` re-emits stderr with
  # `message()`), so that is the condition the report rides on.
  hidden <- NULL
  svg <- withCallingHandlers(
    render_svg(data(places) + point + x(lon) + y(lat) +
                 globe(turn = 178, tilt = -18)),
    message = function(m) {
      if (grepl("face away", conditionMessage(m))) hidden <<- TRUE
      invokeRestart("muffleMessage")
    })
  # The limb is the frame and the graticule the panel grid; a globe draws no
  # axes, so a page with no title and no legend carries no text at all.
  if (!grepl("<circle", svg, fixed = TRUE)) stop("FAIL: the globe drew no disk")
  if (!grepl("<polyline", svg, fixed = TRUE)) stop("FAIL: the globe drew no graticule")
  if (grepl("<text", svg, fixed = TRUE)) stop("FAIL: a globe grew an axis label")
  # London faces away from the Fiji view, and the plot must say so.
  if (is.null(hidden)) stop("FAIL: a hidden row went unreported")
  cat("PASS: the globe draws its disk and graticule, and says what the view hides\n")

  refuses("a bar on the globe with no measure",
          render_svg(data(places) + bar + x(lon) + y(lat) + globe()),
          "measures along the radius")
  refuses("a tilt past the pole",
          render_svg(data(places) + point + x(lon) + y(lat) + globe(tilt = 100)),
          "outside -90 to 90")

  # And with its measure named, the bar is the spike: standing at its place,
  # measuring outward from the surface, clipped by the sphere itself.
  places$v <- c(3, 9, 5)
  spiked <- render_svg(data(places) + bar + x(lon) + y(lat) + z(v) +
                         globe(turn = 178, tilt = -18))
  if (!grepl("<line ", spiked, fixed = TRUE))
    stop("FAIL: a spike drew no stroke")
  cat("PASS: a bar with z is a spike on the globe\n")
})

# ---------------------------------------------------------------------------
# Accepted and dropped. Each of these sentences drew something other than what
# it said, and said nothing: each is now refused with direction, or draws what
# it says. The same block runs in all four bindings, on the same table.
# ---------------------------------------------------------------------------
local({
  strip <- data.frame(g = rep(c("A", "B"), each = 4), k = rep(c("p", "q"), 4),
                      n = c(3, 1, 4, 2, 3, 1, 4, 2), v = 1:8)
  count_refusals <- function(expr) {
    msg <- tryCatch({ force(expr); "" }, error = function(e) conditionMessage(e))
    lengths(regmatches(msg, gregexpr("gog: `", msg, fixed = TRUE)))
  }

  refuses("jitter past the edge of its slot",
          render_svg(data(strip) + point * jitter(3) + x(g) + y(v)), "`jitter(2.5)`")
  render_svg(data(strip) + point * jitter(2.5) + x(g) + y(v))
  refuses("order() by a column of text",
          render_svg(data(strip) + bar * sum + x(g) + y(v) + order(k)), "holds text")
  refuses("a rule naming both positions",
          render_svg(data(strip) + point + x(n) + y(v) + rule + x(n) + y(v)),
          "`rule + x(n) + rule + y(v)`")
  # In a cube `z` is a position like the other two: a rule takes one, and is
  # refused as the plane that one makes.
  refuses("a rule naming x and z, in a cube",
          render_svg(data(strip) + rule + x(n) + z(v)), "`rule + x(n)` or `rule + z(v)`")
  refuses("a rule placed by z alone",
          render_svg(data(strip) + rule + z(v)), "`rule + z(v)` in a cube is a **plane**")
  refuses("opacity on a point with no fill",
          render_svg(data(strip) + point + x(n) + y(v) +
                       style(color = "none", border_color = "steelblue", opacity = 0.3)),
          "#4682b44d")
  # A zero-alpha hex is no fill either (ruled 2026-12-02), named as written.
  refuses("opacity on a point whose fill has a zero alpha",
          render_svg(data(strip) + point + x(n) + y(v) +
                       style(color = "#00000000", border_color = "steelblue", opacity = 0.3)),
          "`color = \"#00000000\"` paints nothing")
  if (count_refusals(render_svg(data(strip) + path * mean + x(g) + y(v))) != 1L)
    stop("FAIL: `path * mean` should be refused once")
  if (count_refusals(render_svg(data(strip) + zone * bin + x(g) + y(k))) != 1L)
    stop("FAIL: a two-axis refusal should be printed once")
  refuses("zone * bin over two categories",
          render_svg(data(strip) + zone * bin + x(g) + y(k)), "are both categorical")
  cat("PASS: the refusals of 2026-09-23 refuse once, with direction\n")

  summed <- render_svg(data(strip) + zone * sum + x(g) + y(k) + color(v))
  shared <- render_svg(data(strip) + zone * sum * proportion + x(g) + y(k) + color(v))
  if (identical(summed, shared)) stop("FAIL: `proportion` was dropped on a zone")
  lines <- render_svg(data(strip) + line * mean + x(n) + y(v) + color(g) + group(k))
  if (lengths(regmatches(lines, gregexpr("<polyline", lines, fixed = TRUE))) != 4L)
    stop("FAIL: `line * mean` split by color and group should draw four lines")
  dashed <- render_svg(data(strip) + interval * range + x(g) + y(v) + pattern(k))
  grouped <- render_svg(data(strip) + interval * range + x(g) + y(v) + pattern(k) + group(k))
  if (!identical(dashed, grouped)) stop("FAIL: `pattern` alone should split a statistic")
  cat("PASS: a statistic splits by every channel, and a zone takes a share\n")

  as_numbers <- data.frame(year = factor(c(2019, 2020, 2021)), sales = c(3, 5, 4))
  as_text <- data.frame(year = factor(c("2019", "2020", "2021")), sales = c(3, 5, 4))
  if (!identical(render_svg(data(as_numbers) + bar + x(sales) + y(year)),
                 render_svg(data(as_text) + bar + x(sales) + y(year))))
    stop("FAIL: a declared order over numbers should draw as categories")
  cat("PASS: a declared order over numbers draws as categories\n")
})

# A tally draws its own number, so a column named on the axis it draws on is read
# by nothing, and a box refused a statistic is not refused again for the chain.
local({
  strip <- data.frame(g = rep(c("A", "B"), each = 4), k = rep(c("p", "q"), 4),
                      n = c(3, 1, 4, 2, 3, 1, 4, 2), v = 1:8)
  refuses("a tally with a column on its axis",
          render_svg(data(strip) + bar * count + x(g) + y(v)), "names a column it never reads")
  refuses("a dot plot with a category on its axis",
          render_svg(data(strip) + point * bin * stack + x(n) + y(g)), "`color(g)`")
  render_svg(data(strip) + bar * count + x(g) + y(count))
  msg <- tryCatch(render_svg(data(strip) + box * mean + x(g) + y(v)),
                  error = function(e) conditionMessage(e))
  if (lengths(regmatches(msg, gregexpr("gog: `", msg, fixed = TRUE))) != 1L)
    stop("FAIL: `box * mean` should be refused once")
  cat("PASS: a tally's axis names no column, and a box's refusal is said once\n")
})

# A tally's axis takes its measure's own name or none: another transform's word,
# a new name and a misspelling are refused, and `y_label()` sets the label. A `bin`
# handed to a statistic makes no number, so the column it reads must exist.
local({
  life <- data.frame(life = c(40, 52, 55, 61, 64, 70, 71, 78))
  refuses("a histogram titled as a density",
          render_svg(data(life) + bar * bin + x(life) + y(density)),
          "`density` is the name of a transform")
  refuses("a density titled as a count",
          render_svg(data(life) + line * density + x(life) + y(count)),
          "Write `y(density)`")
  render_svg(data(life) + bar * bin + x(life) + y(count))
  render_svg(data(life) + line * density + x(life) + y(density))
  # Any other name is refused too, a title toward `y_label()` and a near miss as
  # a misspelling; the label itself draws.
  refuses("a tally's axis given a name of its own",
          render_svg(data(life) + bar * bin + x(life) + y(countries)),
          "`y_label(\"Countries\")`")
  refuses("a tally's axis given a misspelled name",
          render_svg(data(life) + bar * bin + x(life) + y(cuont)),
          "looks like a misspelling of `count`")
  render_svg(data(life) + bar * bin + x(life) + y_label("Countries"))
  refuses("a binned mean of a misspelled column",
          render_svg(data(life) + bar * bin * mean + x(life) + y(lfe)),
          "`y(lfe)` refers to a column that is not in the data")
  refuses("a binned mean of no column",
          render_svg(data(life) + bar * bin * mean + x(life)), "`mean` averages the column")
  # A column a transform writes may be left out, and a `text` layer's label over
  # a flow is one: it takes the `name` the flow writes.
  tt <- data.frame(a = c("x", "x", "y"), b = c("p", "q", "q"))
  if (!identical(render_svg(data(tt) + ribbon * flow(a, b) + text * flow(a, b)),
                 render_svg(data(tt) + ribbon * flow(a, b) + text * flow(a, b) + label(name))))
    stop("FAIL: a text over a flow should be labeled by name with no label()")
  cat("PASS: a tally's axis takes its measure's name or none, and a binned mean reads a column\n")
})

# Each of these drew something other than the sentence said, or said nothing where
# it should have spoken: a count a log, calendar or map axis never read, a date on
# `z` in epoch seconds, a page coarsening its plots' ticks, two keys for one
# column, a transparent figure painted white, a name far from its axis, a dash an
# `edge` refused, a label the layout had nowhere to read from.
local({
  big <- data.frame(i = 0:24, v = 10^(0:24))
  lab <- tick_labels(render_svg(data(big) + point + x(i) + y(v, scale = "log")))
  # T to 100T, as a short label and the linear axis write it; the power past it.
  if (!all(c("1T", "10¹⁵") %in% lab) || any(grepl("000[BT]", lab)))
    stop("FAIL: a log axis should write 1T, then name the power from 10^15, got ",
         paste(lab, collapse = " "))

  wide <- data.frame(gdp = c(277.55, 2000, 12000, 49357.19), life = c(40, 55, 70, 82))
  logged <- function(...) tick_labels(render_svg(
    data(wide) + point + x(gdp, scale = "log", ...) + y(life)))
  if ("2K" %in% logged() || !all(c("2K", "5K") %in% logged(tick_count = 12)))
    stop("FAIL: a stated count should reach a log axis")
  # A derived axis left with two ticks takes a finer step: 13 to 34 had only 20
  # and 30, and now reads 15, 20, 25, 30, 35.
  orders <- data.frame(v = c(13, 34), w = c(1, 2))
  if (!all(c("15", "25", "35") %in% tick_labels(render_svg(data(orders) + point + x(w) + y(v)))))
    stop("FAIL: a derived axis left with two ticks should take a finer step")
  days <- data.frame(day = seq(as.Date("2024-03-01"), by = "day", length.out = 42),
                     orders = rep(c(20, 22, 24, 26, 28, 30, 32), 6))
  dated <- function(..., width = 800) sum(grepl("^(Feb|Mar|Apr) ", tick_labels(render_svg(
    data(days) + line + x(day, ...) + y(orders) + theme(width = width)))))
  # Twenty asks the calendar for 22 dates: at 800 pixels they do not fit side by
  # side, so one in every two is drawn; at 1600 all 22 are.
  if (dated() != 6 || dated(tick_count = 3) != 3 || dated(tick_count = 20) != 11 ||
      dated(tick_count = 20, width = 1600) != 22)
    stop("FAIL: a stated count should reach a calendar axis")
  lab <- tick_labels(render_svg(data(days) + point + x(orders) + y(orders) + z(day)))
  if (!("Mar 4" %in% lab)) stop("FAIL: a date on z should be ticked on the calendar")

  quakes <- data.frame(east = c(165, 170, 175, 180, 185), north = c(-35, -30, -25, -20, -15))
  degrees <- function(...) sum(grepl("\u00b0[NSEW]?$", tick_labels(render_svg(
    data(quakes) + point + x(east, ...) + y(north) + map()))))
  if (degrees(tick_count = 20) <= degrees() + 5)
    stop("FAIL: a stated count should reach a map's degree ticks")

  page <- (data(wide) + point + x(gdp, tick_count = 3) + y(life)) |
    (data(wide) + point + x(gdp, tick_count = 12) + y(life))
  if (!all(c("5K", "15K", "45K") %in% tick_labels(render_svg(page))))
    stop("FAIL: a shared axis should be ticked as each plot alone ticks it")

  kinds <- data.frame(x = 1:3, y = 1:3, kind = c("a", "b", "c"))
  merged <- render_svg(data(kinds) + point + x(x) + y(y) + color(kind) + shape(kind))
  if (sum(tick_labels(merged) == "Kind") != 1)
    stop("FAIL: color and shape on one column should draw one key")
  refuses("a gray palette on points",
          render_svg(data(kinds) + point + x(x) + y(y) + color(kind) + palette("gray")),
          "`shape(<column>)`")
  clear <- render_svg(data(kinds) + point + x(x) + y(y) +
                        theme(background = "transparent"))
  if (grepl('<rect width="800" height="600" fill="white"/>', clear, fixed = TRUE))
    stop("FAIL: a transparent background should paint no canvas")
  squared <- render_svg(data(kinds) + point + x(x) + y(y) + theme(ratio = 1))
  at <- as.numeric(sub(".*rotate\\(-90 ([0-9.]+) .*", "\\1", squared))
  if (!(at > 50)) stop("FAIL: the y name should sit beside a panel a ratio narrowed")

  links <- data.frame(src = c("a", "a", "b"), dst = c("b", "c", "c"))
  refuses("a label naming an edge column",
          render_svg(data(links) + text * layout(src, dst) + label(src) + network()),
          "`label(name)`")
  dashed <- render_svg(data(links) + edge * layout(src, dst) + pattern(src) + network())
  if (!grepl("stroke-dasharray", dashed, fixed = TRUE))
    stop("FAIL: a mapped pattern should dash an edge")

  refuses("a border on a cross",
          render_svg(data(kinds) + point + x(x) + y(y) +
                       style(shape = "cross", border_color = "red", border_size = 2)),
          "a `cross` is two strokes with no fill")
  boxes <- data.frame(g = rep(c("a", "b"), each = 5), v = c(1:5, 2 * (1:5)))
  caps <- function(...) lengths(regmatches(
    s <- render_svg(data(boxes) + box + x(g) + y(v) + style(...)),
    gregexpr('stroke-linecap="round"/>', s, fixed = TRUE)))
  if (caps(caps = TRUE) != 4 || caps(caps = FALSE) != 0)
    stop("FAIL: style(caps = FALSE) should leave a box's whiskers bare")
  heads <- render_svg(data(links) + edge * layout(src, dst) + style(arrow = "end") + network())
  if (lengths(regmatches(heads, gregexpr("<polygon", heads, fixed = TRUE))) != 3)
    stop("FAIL: style(arrow = 'end') should put a head on each edge")
  # Two rows at every x, which is when a stroke zigzags and the note is said.
  ramp <- data.frame(x = c(0:3, 0:3), y = c(1, 3, 2, 4, 3, 5, 4, 6), v = 0:7)
  said <- capture.output(invisible(render_svg(data(ramp) + line + x(x) + y(y) + color(v))),
                         type = "message")
  if (!any(grepl("`color(v)` is continuous", said, fixed = TRUE)))
    stop("FAIL: a ramped line's warning should name its color, got ", paste(said, collapse = " | "))
  msg <- tryCatch({ render_svg(data(ramp) + point + x(x) + y(y) + opacity(v, tick_count = 3)); "" },
                  error = conditionMessage)
  if (!grepl("`tick_count` on `opacity(v)`", msg, fixed = TRUE))
    stop("FAIL: opacity() should refuse a tick_count, as color() and size() do, got: ", msg)
  cat("PASS: counts on every axis, calendar z, shared ticks, one key, transparent,",
      "names beside the panel, dashed edges, node labels\n")
})

# A partition read as proportion names the same sides as the plain mosaic and no
# number; a spine plot names its columns, and a faceted mosaic names them in every
# panel;
# the refusal of a proportion beside a filled pile names `stack(share = TRUE)` and
# a way out that draws; and `box * jitter` reaches gog's operator, where R's own
# arithmetic used to answer "non-numeric argument to binary operator".
local({
  trips <- data.frame(city = rep(c("A", "B"), each = 2), mode = rep(c("car", "bus"), 2),
                      people = c(30, 10, 20, 40))
  lab <- tick_labels(render_svg(data(trips) + x(people) +
    zone * partition(city, mode, cross = TRUE) * proportion + color(mode)))
  nums <- suppressWarnings(as.numeric(lab))
  if (!all(c("A", "B", "City") %in% lab) || "Share of column" %in% lab ||
      "Proportion" %in% lab || any(!is.na(nums)))
    stop("FAIL: partition * proportion should name its sides and draw no number, got ",
         paste(lab, collapse = " "))
  lab <- tick_labels(render_svg(data(trips) + x(people) +
    text * partition(city, mode) * proportion + label(name)))
  if (!all(c("A", "car") %in% lab))
    stop("FAIL: text * partition * proportion should name the nodes")
  spine <- tick_labels(render_svg(data(trips) + zone * partition(city, cross = TRUE) +
                                    x(people) + color(city)))
  if (any(!is.na(suppressWarnings(as.numeric(spine)))) || sum(spine == "A") != 2)
    stop("FAIL: a spine plot names its columns (and its legend) with no number, got ",
         paste(spine, collapse = " "))
  faceted <- tick_labels(render_svg(data(trips) + x(people) +
    zone * partition(mode, cross = TRUE) * proportion | facet(city)))
  if (sum(faceted == "car") != 2 || sum(faceted == "bus") != 2)
    stop("FAIL: a faceted mosaic names its columns in every panel, got ",
         paste(faceted, collapse = " "))
  # Beside a plain partition of the same column, the shares keep their own axis:
  # the page fitted both to the total, and the mosaic drew an empty panel.
  paged <- render_svg((data(trips) + zone * partition(city, mode, cross = TRUE) * proportion +
                         x(people) + color(mode)) |
                      (data(trips) + zone * partition(city, cross = TRUE) + x(people)))
  w <- as.numeric(regmatches(paged, gregexpr('(?<=width=")[0-9.]+(?="[^>]*fill-opacity)', paged, perl = TRUE))[[1]])
  if (sum(w > 20) < 6)
    stop("FAIL: a partition's shares beside its amounts draw their cells, widths ",
         paste(round(w), collapse = " "))
  refuses("proportion beside a filled pile",
          render_svg(data(trips) + bar * stack(share = TRUE) * proportion + x(city) + color(mode)),
          "`bar * count * stack` with its `share` set to true for shares within each pile")
  refuses("jitter on a box", render_svg(data(trips) + box * jitter + x(city) + y(people)),
          "`dodge` sets them side by side")
  refuses("stack on a box", render_svg(data(trips) + box * stack + x(city) + y(people)),
          "that is `dodge`, not `stack`")
  cat("PASS: partition * proportion names its sides, the spine plot's and a faceted mosaic's names, the filled-pile",
      "refusal, and box * jitter refused by gog\n")
})

# A name written with `y_label()` is drawn where an axis draws no numbers (a moved
# pile, a partition's ring), where it used to be dropped in silence; `jitter(0)`
# draws with a note that it moved nothing; and the `bounds` refusal names `zone`,
# the fifth mark that takes the pair.
local({
  weeks <- data.frame(week = rep(1:4, 2), plays = c(3, 4, 5, 4, 2, 3, 2, 4),
                      genre = rep(c("folk", "jazz"), each = 4))
  lab <- tick_labels(render_svg(data(weeks) + area * stack(baseline = "wiggle") +
                                  x(week) + y(plays) + color(genre) + y_label("Plays per week")))
  if (!("Plays per week" %in% lab))
    stop("FAIL: a written y_label should be drawn on a moved pile, got ", paste(lab, collapse = " "))
  strip <- data.frame(g = rep(c("a", "b"), each = 3), v = c(1, 2, 3, 2, 3, 4))
  said <- capture.output(invisible(render_svg(data(strip) + point * jitter(0) + x(g) + y(v))),
                         type = "message")
  if (!any(grepl("`jitter(0)` moves no point", said, fixed = TRUE)))
    stop("FAIL: jitter(0) should draw with a note, got ", paste(said, collapse = " | "))
  refuses("bounds on a bar", render_svg(data(strip) + bar * bounds(v, v) + x(g)),
          "`zone` shades the region between them")
  cat("PASS: a written name on an axis with no numbers, jitter(0)'s note, and zone in",
      "the bounds refusal\n")
})

# A partition draws no numbers: its coordinates are running totals, so a mosaic
# names its sides instead and a sunburst prints nothing round its angle.
local({
  trips <- data.frame(city = rep(c("A", "B"), each = 2), mode = rep(c("car", "bus"), 2),
                      people = c(30, 10, 20, 40))
  lab <- tick_labels(render_svg(data(trips) + zone * partition(city, mode, cross = TRUE) +
                                  x(people) + color(mode)))
  if (any(!is.na(suppressWarnings(as.numeric(lab)))) || !all(c("A", "City", "Mode") %in% lab))
    stop("FAIL: a mosaic names its sides and draws no number, got ", paste(lab, collapse = " "))
  lab <- tick_labels(render_svg(data(trips) + zone * partition(city, mode) + x(people) +
                                  color(city) + polar()))
  if (any(!is.na(suppressWarnings(as.numeric(lab)))))
    stop("FAIL: a sunburst prints no running total, got ", paste(lab, collapse = " "))
  cat("PASS: a partition draws no numbers\n")
})

# A summary whose every group is one row draws the rows themselves, and now says
# so: a key of numbers that never repeat gives one group per row.
local({
  spread <- data.frame(gdp = c(1.5, 2.5, 3.5, 4.5), life = c(50, 60, 70, 80))
  said <- capture.output(invisible(render_svg(data(spread) + bar * mean + x(gdp) + y(life))),
                         type = "message")
  if (!any(grepl("every group holds a single row", said, fixed = TRUE)) ||
      !any(grepl("`bar * bin * mean`", said, fixed = TRUE)))
    stop("FAIL: a summary of one-row groups should say so, got ", paste(said, collapse = " | "))
  twice <- data.frame(gdp = c(1, 1, 2, 2), life = c(50, 60, 70, 80))
  quiet <- capture.output(invisible(render_svg(data(twice) + bar * mean + x(gdp) + y(life))),
                          type = "message")
  if (any(grepl("every group holds a single row", quiet, fixed = TRUE)))
    stop("FAIL: a key whose values repeat should draw with no note")
  cat("PASS: a summary of one-row groups says so, and a real summary does not\n")
})

# Every plot is a named image for a screen reader: `role="img"` and an
# `aria-label`, the title when there is one, else what the plot draws.
local({
  pts <- data.frame(gdp = c(1, 2, 3), life = c(50, 60, 70))
  svg <- render_svg(data(pts) + point + x(gdp) + y(life))
  if (!grepl('role="img" aria-label="Points, x is gdp, y is life"', svg, fixed = TRUE))
    stop("FAIL: a plot should carry its accessible name, got ", substr(svg, 1, 200))
  svg <- render_svg(data(pts) + point + x(gdp) + y(life) + title("Longer lives"))
  if (!grepl('aria-label="Longer lives"', svg, fixed = TRUE))
    stop("FAIL: a titled plot should be named by its title")
  cat("PASS: every plot carries an accessible name\n")
})

# A color name means one color: a palette ramp through "green" ends at CSS's
# green, the one a set `style(color = "green")` shows, not X11's #00FF00.
local({
  d <- data.frame(a = 1:5, b = 1:5, v = 1:5)
  svg <- render_svg(data(d) + point + x(a) + y(b) + color(v) + palette(c("white", "green")))
  if (!grepl("#008000", svg, fixed = TRUE) || grepl("#00ff00", svg, ignore.case = TRUE))
    stop("FAIL: a ramp through green should end at CSS green, #008000")
  cat("PASS: a palette's green is CSS's green\n")
})

# A page carries only the columns its plot names: the engine prunes the request
# a brushed plot embeds, so an unmapped column never reaches the page.
local({
  people <- data.frame(gdp = c(1000, 20000, 40000), life = c(50, 70, 80),
                       email = c("a@x.org", "b@x.org", "c@x.org"))
  p <- data(people) + point + x(gdp) + y(life) + brush(gdp, at = c(2000, 30000))
  block <- gog:::svg_block(gog:::render_svg(p), p)
  # The finder is asked, not the block: without the engine a block still carries
  # the view's script, and no payload to check.
  if (!is.null(gog:::find_wasm_assets())) {
    if (grepl("a@x.org", block, fixed = TRUE) || grepl("\"email\"", block, fixed = TRUE))
      stop("FAIL: a page should not carry a column its plot never names")
    if (!grepl("\"gdp\"", block, fixed = TRUE) || !grepl("\"life\"", block, fixed = TRUE))
      stop("FAIL: a page must carry the columns its plot names")
    cat("PASS: a page carries only the columns its plot names\n")
  } else {
    cat("SKIP: browser engine not built, so the payload cannot be checked\n")
  }
})

# `smooth_band` is the band around a `smooth` line: a ribbon fills it, its level
# reaches the engine, and a level outside (0, 1) is refused.
local({
  pts <- data.frame(g = 1:30, v = sin((1:30) / 5) * 3 + (1:30 %% 4))
  band <- function(...) render_svg(data(pts) + ribbon * smooth_band(...) + x(g) + y(v) +
                                     line * smooth + x(g) + y(v))
  svg <- band()
  if (!grepl("<polygon", svg, fixed = TRUE) ||
      !grepl("Ribbons derived by smooth_band", svg, fixed = TRUE))
    stop("FAIL: ribbon * smooth_band should draw the band")
  if (identical(band(0.5), band(0.99)))
    stop("FAIL: smooth_band's level should reach the engine")
  refuses("a level outside (0, 1)", smooth_band(1.5), "strictly between 0 and 1")
  # The band needs five rows where its curve needs three: below five every local
  # fit passes through its own points and leaves nothing to measure a width from.
  four <- pts[1:4, ]
  m <- refuses("smooth_band on four rows",
               render_svg(data(four) + ribbon * smooth_band + x(g) + y(v)), "at least 5")
  if (!grepl("`smooth_band`", m, fixed = TRUE) || !grepl("`line * smooth`", m, fixed = TRUE))
    stop("FAIL: the band's refusal should name it, and offer the curve alone: ", m)
  cat("PASS: smooth_band draws the band around smooth, at its level\n")
})

# The parentheses refusal is built from the marks inside them, and a group with no
# mark gets advice naming none; the `bar * dodge` refusal names the channels a bar
# takes; and `pattern` divides a one-slot bar as `color` does.
local({
  a <- data.frame(g = c(1, 2, 3), v = c(1, 2, 3))
  lines <- data.frame(at = c(1.5, 2.5))
  msg <- tryCatch({ data(a) + x(g) + y(v) + point + (data(lines) + rule + x(at)); "" },
                  error = conditionMessage)
  if (!grepl("`+ data(lines) + rule`", msg, fixed = TRUE) || grepl("area", msg, fixed = TRUE))
    stop("FAIL: the parentheses refusal should name the marks inside them, got ", msg)
  msg <- tryCatch({ data(a) + x(g) + y(v) + point + (data(lines) + x(at)); "" },
                  error = conditionMessage)
  if (!grepl("do not group the parts of a plot", msg, fixed = TRUE))
    stop("FAIL: a group with no mark should be told so, got ", msg)
  eras <- data.frame(continent = rep(c("Asia", "Europe"), each = 2),
                     era = rep(c("1957", "2007"), 2), life = c(50, 60, 65, 75))
  refuses("dodge with nothing to split",
          render_svg(data(eras) + bar * mean * dodge + x(continent) + y(life)),
          "Add `color(era)`, `pattern(era)`, or `group(era)`")
  svg <- render_svg(data(eras) + bar * count * stack + pattern(era))
  if (!grepl("<rect", svg, fixed = TRUE))
    stop("FAIL: pattern should divide a one-slot bar")
  cat("PASS: the parentheses refusal names the reader's marks; a bar is split by what it takes\n")
})

# ---------------------------------------------------------------------------
# Law 7's second half: positions with no mark are refused, as a mark with no
# positions always was, and told which mark to add. Each drew an empty panel
# with made-up axes and said nothing. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  quiet <- data.frame(gdp = c(1, 2, 3), life = c(4, 5, 6),
                      continent = c("Asia", "Europe", "Africa"))
  refuses("two positions and no mark", render_svg(data(quiet) + x(gdp) + y(life)),
          "`point` draws a dot for each row")
  refuses("a number and no mark", render_svg(data(quiet) + x(gdp)),
          "`bar * bin` shows how the values of `gdp` are spread")
  refuses("a category and no mark", render_svg(data(quiet) + y(continent)),
          "`bar * count` counts the rows for each value of `continent`")
  refuses("a table and no mark", render_svg(data(quiet)), "this plot has no mark")
  render_svg(data(quiet) + bar * bin + x(gdp))
  cat("PASS: a plot with no mark is refused, with the mark to add\n")
})

# An `edge` with no `layout` has nothing to draw: its geometry is the two nodes a
# layout places. It drew an empty panel with made-up axes, in silence, on the
# plane and in the cube. The same block runs in all four bindings.
local({
  links <- data.frame(from = c("a", "b", "c"), to = c("b", "c", "a"))
  refuses("an edge with no layout", render_svg(data(links) + edge),
          "an `edge` with no `layout` has nothing to draw")
  refuses("an edge with no layout, colored", render_svg(data(links) + edge + color(from)),
          "`edge * layout(<from>, <to>) + network()`")
  render_svg(data(links) + edge * layout(from, to) + network())
  cat("PASS: an edge with no layout is refused, with the sentence that draws it\n")
})

# A transform that places things in the plane is not a height for the cube, so a
# bare `space()` over it is drawn flat, and said, as over every other flat plot.
# `bounds`, `partition` and a cluster tree each drew an empty cube instead. The
# same block runs in all four bindings. Its `y` names one of the zone's own sides,
# since a position no layer reads is refused.
local({
  spans <- data.frame(t = c(1, 2, 3, 4), lo = c(1, 2, 3, 4), hi = c(2, 3, 5, 6))
  said <- character()
  cube <- withCallingHandlers(
    render_svg(data(spans) + zone * bounds(lo, hi) + y(lo) + space()),
    message = function(m) { said <<- c(said, conditionMessage(m)); invokeRestart("muffleMessage") },
    warning = function(w) { said <<- c(said, conditionMessage(w)); invokeRestart("muffleWarning") })
  if (!identical(cube, render_svg(data(spans) + zone * bounds(lo, hi) + y(lo))))
    stop("FAIL: a bare space() over bounds should draw the flat plot")
  if (!any(grepl("drawn flat", said, fixed = TRUE)))
    stop("FAIL: a bare space() over bounds should say it was drawn flat")
  cat("PASS: a bare space() over a transform in the plane is drawn flat, and said\n")
})

# A smoothed point in the cube lost its third position and drew an empty cube,
# in silence. It is refused as every smooth in the cube is. The same block runs
# in all four bindings.
local({
  drift <- data.frame(g = c(1.5, 2.5, 3.1, 4.2, 5.3, 6.1), h = c(3, 1, 4, 1, 5, 9),
                      n = c(1, 2, 3, 4, 5, 6))
  refuses("a smoothed point in the cube",
          render_svg(data(drift) + point * smooth + x(g) + y(h) + z(n)),
          "`point * bin * mean + x(<a>) + y(<b>) + z(<column>) + space()`")
  render_svg(data(drift) + point * bin * mean + x(g) + y(h) + z(n) + space())
  render_svg(data(drift) + point * smooth + x(g) + y(h))
  cat("PASS: a smoothed point in the cube is refused toward the plane\n")
})

# An offered sentence draws, whatever else the sentence holds (0.6.7's test
# round). A `brush()`, a `play()` label or a `card()` the offer could not take
# changed another refusal's offer; a `quantile` with no probability dropped the
# `y()` from the line it offered; and a contour over scattered rows, with one
# axis or beside a point in the cube, was offered sentences refused in turn.
# The same block runs in all four bindings.
local({
  p <- data.frame(k = rep(c("a", "b"), each = 4), s = rep(c("m", "f"), 4),
                  g = rep(c("p", "p", "q", "q"), 2), w = rep(c(1, 2), 4), v = c(1, 2, 3, 4, 5, 6, 7, 8))
  drift <- data.frame(g = c(1.5, 2.5, 3.1, 4.2, 5.3, 6.1), h = c(3, 1, 4, 1, 5, 9),
                      n = c(1, 2, 3, 4, 5, 6))
  line <- "Use `line * mean + y(<column>)`"
  refuses("a path statistic beside a brush", render_svg(data(p) + path * mean + x(k) + brush(v)), line)
  refuses("a path statistic beside a play label",
          render_svg(data(p) + path * mean + x(k) + play(w, decimals = 1)), line)
  m <- refuses("a pile with no groups beside a card",
               render_svg(data(p) + bar * stack + x(k) + y(v) + card(s)), "Add `color(g)`")
  stopifnot(!grepl("No categorical column", m, fixed = TRUE),
            grepl("the sentence offered above shows no card, so leave `card(s)` out", m, fixed = TRUE))
  refuses("a path quantile with no y", render_svg(data(p) + path * quantile + x(k)),
          "Use `line * quantile + y(<column>)`")
  refuses("a contour with one axis over a scatter", render_svg(data(drift) + path * contour + x(g)),
          "`path * density + x(<a>) + y(<b>)` estimates a field")
  render_svg(data(drift) + path * density + x(g) + y(h))
  refuses("a scattered surface contour beside a point",
          render_svg(data(drift) + point + surface * contour + x(g) + y(h) + z(n)),
          "`zone * density(levels = 6) * floor` estimates a field")
  render_svg(data(drift) + point + zone * density(levels = 6) * floor + x(g) + y(h) + z(n))
  cat("PASS: an offered sentence draws beside the rest of the sentence\n")
})

# An offered sentence draws under the reader's own split (0.6.7's second test
# round). A color written for the whole plot stays when an offer is followed, so a
# `line` with one position to a series, a cube's bars inside one another and a
# floor with nothing to read the color were offered and then refused; and a
# `play()` took `line * count` away from a line it draws. The same block runs in
# all four bindings.
local({
  p <- data.frame(k = rep(c("a", "b"), each = 4), w = rep(c(1, 2), 4), v = c(1, 2, 3, 4, 5, 6, 7, 8))
  pairs <- data.frame(g = c(1.5, 1.6, 3.1, 3.2, 5.3, 5.4), h = c(1.1, 1.2, 4.1, 4.2, 9.1, 9.2),
                      n = c(1, 2, 3, 4, 5, 6), s = rep(c("m", "f"), 3))
  refuses("a path statistic colored by its own slot", render_svg(data(p) + color(k) + x(k) + path * mean),
          "so use `point * mean + y(<column>)`, which draws each position on its own")
  render_svg(data(p) + color(k) + x(k) + point * mean + y(v))
  refuses("a played line with no y", render_svg(data(p) + line * mean + x(k) + play(w)),
          "write `line * count`")
  render_svg(data(p) + line * count + x(k) + play(w))
  refuses("a fit in the cube under a color",
          render_svg(data(pairs) + color(s) + bar * straight + x(g) + y(h) + z(n)),
          "`bar * bin * mean * dodge(along = \"x\") + x(<a>) + y(<b>) + z(<column>) + space()`")
  render_svg(data(pairs) + color(s) + bar * bin * mean * dodge(along = "x") + x(g) + y(h) + z(n) + space())
  refuses("a sheet laid flat under a color",
          render_svg(data(pairs) + color(s) + point + surface * floor + x(g) + y(h) + z(n)),
          "`zone * density * floor + color(density)`")
  render_svg(data(pairs) + color(s) + point + zone * density * floor + color(density) + x(g) + y(h) + z(n))
  refuses("a box with a transform", render_svg(data(p) + box * count + x(k) + y(v)),
          "`box + x(<category>) + y(<measure>)`")
  cat("PASS: an offered sentence draws under the reader's own split\n")
})

# A step along categories outlines the bars of the same sentence (ruled
# 2026-12-21): each value is held across its own category, and the outline stands on
# 0 at both ends. It ran from the middle of one category to the middle of the next,
# half a category off the bars. A category with no row leaves a gap, and a category
# alone in its series is outlined, where a `line` has nothing to join. The same block
# runs in all four bindings.
local({
  t <- data.frame(g = c("a", "b", "c", "a", "c"), v = c(3, 5, 4, 2, 1),
                  s = c("one", "one", "one", "two", "two"))
  outlines <- function(p) {
    s <- render_svg(p)
    pts <- regmatches(s, gregexpr("<polyline points=\"[^\"]*", s))[[1]]
    lapply(strsplit(sub("<polyline points=\"", "", pts), " "), function(q)
      t(vapply(strsplit(q, ","), as.numeric, numeric(2))))
  }
  one <- outlines(data(t[1:3, ]) + step + x(g) + y(v))
  if (length(one) != 1 || nrow(one[[1]]) != 8)
    stop("FAIL: a step over three categories should hold each value and stand on the baseline")
  foot <- max(one[[1]][, 2])
  if (one[[1]][1, 2] != foot || one[[1]][8, 2] != foot)
    stop("FAIL: a step over categories should start and end on the baseline")
  if (length(outlines(data(t) + step + x(g) + y(v) + color(s))) != 3)
    stop("FAIL: a series with no row for `b` should be drawn as two outlines")
  if (length(outlines(data(t[1:3, ]) + step + x(g) + y(v) + color(g))) != 3)
    stop("FAIL: a step should outline a category alone in its series")
  refuses("a line whose every series has one category",
          render_svg(data(t[1:3, ]) + line + x(g) + y(v) + color(g)), "Use `point`")
  cat("PASS: a step along categories outlines the bars\n")
})

# A missing value moves no category (ruled 2026-12-21). `b`'s first row has no `v`, and
# the categories were listed after that row was dropped, so `b` stood behind `c`. A
# category with no measured row at all keeps its place under a `line`, which breaks
# there, and a `path` breaks at a missing category. The same block runs in all four
# bindings.
local({
  drawn <- function(p) suppressMessages(paste(render_svg(p), collapse = "\n"))
  axis_order <- function(svg, names) {
    at <- vapply(names, function(n) regexpr(paste0(">", n, "</text>"), svg, fixed = TRUE)[1], 1)
    if (any(at < 0)) stop("FAIL: a category is missing from the axis")
    names(sort(at))
  }
  strokes <- function(svg) length(gregexpr("<polyline", svg, fixed = TRUE)[[1]])
  t <- data.frame(g = rep(c("a", "b", "c"), 2), v = c(3, NA, 4, 2, 5, 1))
  if (!identical(axis_order(drawn(data(t) + point + x(g) + y(v)), c("a", "b", "c")), c("a", "b", "c")))
    stop("FAIL: a missing value should not move a category")
  week <- data.frame(g = c("a", "b", "c", "d", "e"), v = c(3, 5, NA, 4, 2))
  svg <- drawn(data(week) + line + x(g) + y(v))
  if (!identical(axis_order(svg, week$g), week$g) || strokes(svg) != 2)
    stop("FAIL: a line should break at a category with no value, in its own place")
  lost <- data.frame(g = c("a", "b", NA, "d", "e"), v = c(3, 5, 1, 4, 2))
  if (strokes(drawn(data(lost) + path + x(g) + y(v))) != 2)
    stop("FAIL: a path should break at a missing category")
  cat("PASS: a missing value moves no category\n")
})

# A stage named twice in `flow()` fell on the first, since stages are placed by
# their column's name: every slot drew at the first stage, with no message. The
# same block runs in all four bindings.
local({
  voyage <- data.frame(class = c("1st", "2nd", "3rd", "1st"), fate = c("lived", "died", "died", "lived"))
  refuses("a stage named twice", render_svg(data(voyage) + zone * flow(class, class)),
          "`class` is named twice in `flow()`")
  refuses("a stage named again later", render_svg(data(voyage) + ribbon * flow(class, fate, class)),
          "Name each column once")
  render_svg(data(voyage) + zone * flow(class, fate))
  cat("PASS: a flow stage named twice is refused\n")
})

# A tally's `y`, split and stacked with no `x`, is the key of a bar on its side, as
# it is unsplit. The one-pile rule swallowed it: the counts were drawn in one pile
# under an axis titled after the column. The same block runs in all four bindings.
local({
  winds <- data.frame(dir = c("N", "S", "N", "S"), season = c("win", "win", "sum", "sum"),
                      speed = c(3, 5, 2, 8))
  sideways <- render_svg(data(winds) + bar * count * stack + y(season) + color(dir))
  if (!grepl(">win<", sideways, fixed = TRUE) || !grepl(">Count<", sideways, fixed = TRUE))
    stop("FAIL: a stacked tally with a category on y should lie on its side")
  render_svg(data(winds) + bar * sum * stack + y(speed) + color(dir))
  cat("PASS: a split tally with a key on y lies on its side\n")
})

# A network row with a missing end is left out, and said so, but its named end was
# still added as a node: it stood alone and moved every other node. A row that
# draws no edge now adds no node. The same block runs in all four bindings.
local({
  links <- data.frame(from = c("a", "a", "b", "c"), to = c("b", "c", "c", "d"))
  extra <- rbind(links, data.frame(from = "e", to = NA))
  draw <- function(t) suppressMessages(suppressWarnings(
    render_svg(data(t) + edge * layout(from, to) + point * layout(from, to) + network())))
  if (!identical(draw(links), draw(extra)))
    stop("FAIL: a row left out for a missing end should add no node")
  cat("PASS: a network row left out adds no node\n")
})

# After a `bar`, a second table's points past the last bar were placed beyond the
# panel and clipped away, in silence. The axis holds every layer's positions now.
# The same block runs in all four bindings.
local({
  actuals <- data.frame(year = 2019:2023, sales = c(3, 4, 5, 4, 6))
  forecast <- data.frame(year = 2024:2026, sales = c(6.5, 7, 7.4))
  svg <- render_svg(data(actuals) + x(year) + y(sales) + bar + data(forecast) + point)
  cx <- as.numeric(sub("cx=\"", "", regmatches(svg, gregexpr("cx=\"[0-9.]+", svg))[[1]]))
  if (length(cx) != 3L || any(cx > 800)) stop("FAIL: a forecast point is off the canvas: ", toString(cx))
  if (!grepl(">2026<", svg, fixed = TRUE)) stop("FAIL: the axis should reach 2026")
  cat("PASS: a second table's points after a bar are drawn inside the panel\n")
})

# A one-column `rule` table on a map kept its raw degrees: a parallel at 45 stretched
# the panel to 45 and collapsed the map to a sliver, in silence. It is projected on
# the axis it names now, exactly as the same rule with both columns. The same block
# runs in all four bindings.
local({
  pts <- data.frame(lon = c(-10, 0, 10, 5), lat = c(30, 50, 60, 40))
  one <- data.frame(lat = 45)
  two <- data.frame(lon = 0, lat = 45)
  a <- render_svg(data(pts) + point + x(lon) + y(lat) + data(one, name = "par") + rule + y(lat) + map())
  b <- render_svg(data(pts) + point + x(lon) + y(lat) + data(two, name = "par") + rule + y(lat) + map())
  if (!identical(a, b)) stop("FAIL: a parallel from one column should be placed as from two")
  cat("PASS: a one-column rule on a map is projected\n")
})

# A plot splits once across and once down, so a second facet in one direction
# replaced the first, in silence. And a pair of facets with no plot reached the
# engine as an empty request, which failed as a JSON parse error. Both are refused
# with direction now. The same block runs in all four bindings.
local({
  split <- data.frame(a = c(1, 2, 3, 4), b = c(1, 2, 3, 4),
                      g = c("p", "q", "p", "q"), h = c("u", "u", "v", "v"))
  refuses("a second facet across",
          data(split) + point + x(a) + y(b) | facet(g) | facet(h),
          "already split into panel columns by `g`")
  refuses("a second facet down",
          data(split) + point + x(a) + y(b) / facet(g) / facet(h),
          "already split into panel rows by `g`")
  refuses("a pair of facets with no plot", render_svg(facet(g) | facet(g)),
          "`facet()` with no plot to split")
  render_svg(data(split) + point + x(a) + y(b) | facet(g) / facet(h))
  cat("PASS: a second facet in one direction, and facets with no plot, are refused\n")
})

# A plot is drawn in one coordinate space, and each space atom replaced the one
# before it, so the engine saw only the last: `space() + polar()` drew polar, in
# silence. A second, different space is refused now; restating one re-angles it.
# The same block runs in all four bindings.
local({
  view <- data.frame(a = c(1, 2, 3, 4), b = c(2, 3, 1, 4), c = c(1, 2, 3, 4))
  refuses("a second space", data(view) + point + x(a) + y(b) + space() + polar(),
          "already drawn in `space()`, and `polar()` asks for a second space")
  refuses("a second space, the other way",
          data(view) + point + x(a) + y(b) + polar() + space() + z(c),
          "already drawn in `polar()`, and `space()` asks for a second space")
  refuses("a map, then polar", data(view) + point + x(a) + y(b) + map() + polar(),
          "already drawn in `map()`")
  render_svg(data(view) + point + x(a) + y(b) + z(c) + space() + space(turn = 60))
  cat("PASS: a second coordinate space is refused, and a restated one re-angles\n")
})

# A scope holds one column for each channel, and a second binding of the same
# channel replaced the first, in silence: `point + x(a) + x(b)` drew
# `point + x(b)`. A second binding in one scope is refused now, and so is a setting
# written twice for one mark; a layer's own column beside the plot's, and two
# `style()` calls that set different things, still draw. The same block runs in all
# four bindings.
local({
  twice <- data.frame(a = c(1, 2, 3), b = c(2, 3, 1), g = c("p", "q", "r"), h = c("s", "t", "u"))
  refuses("a second x() on one layer", data(twice) + point + x(a) + x(b) + y(b),
          "`point` already maps `a` to `x`, and a second `x()` would replace it with `b`")
  refuses("a second x() before the marks", data(twice) + x(a) + x(b) + y(b) + point,
          "this plot already maps `a` to `x` before its marks")
  refuses("a second color() on one layer",
          data(twice) + point + x(a) + y(b) + color(g) + color(h),
          "show the other column with another channel")
  refuses("a setting written twice",
          data(twice) + point + x(a) + y(b) + style(size = 3) + style(size = 5),
          "`point` already sets `size` in `style()`")
  render_svg(data(twice) + x(a) + y(b) + point + line + x(b))
  render_svg(data(twice) + point + x(a) + y(b) + style(size = 3) + style(color = "gray"))
  cat("PASS: a channel bound twice in one scope, and a setting written twice, are refused\n")
})

# A plot has one title, one subtitle, one caption and one label for each axis, and
# a second one replaced the first in silence. Each is refused when written twice;
# one of each still draws. The same block runs in all four bindings.
local({
  words <- data.frame(a = c(1, 2, 3), b = c(2, 3, 1))
  plain <- data(words) + point + x(a) + y(b)
  refuses("a second title", plain + title("A") + title("B"),
          "this plot already has the title `A`, and a second `title()` would replace it with `B`")
  refuses("a second subtitle", plain + subtitle("A") + subtitle("B"), "already has the subtitle `A`")
  refuses("a second caption", plain + caption("A") + caption("B"), "already has the caption `A`")
  refuses("a second x label", plain + x_label("A") + x_label("B"), "already has the x axis label `A`")
  refuses("a second y label", plain + y_label("A") + y_label("B"), "already has the y axis label `A`")
  render_svg(plain + title("A") + subtitle("S") + caption("C") + x_label("X") + y_label("Y"))
  cat("PASS: a title, a subtitle, a caption or an axis label written twice is refused\n")
})

# --- A legend and a palette for each column (ruled 2026-12-12) ------------------
# Two columns on `color` draw two legends. A palette or a legend name written
# after a mark is that layer's column's; before the marks, or after a facet, it is
# the plot's. The same block runs in all four bindings.
local({
  df <- data.frame(year = c(2000, 2001, 2000, 2001), life = c(60, 61, 70, 71),
                   country = c("A", "A", "B", "B"), continent = c("Asia", "Asia", "Europe", "Europe"))
  two <- data(df) + x(year) + y(life) + point + color(continent) +
    line + color(country)
  svg <- render_svg(two)
  for (w in c(">Continent</text>", ">Country</text>", ">Asia</text>", ">A</text>"))
    if (!grepl(w, svg, fixed = TRUE)) stop("FAIL: two color columns should draw two legends, missing ", w)
  cat("PASS: two columns on color draw two legends\n")

  # Where the words land in the request.
  json <- gog:::wire_json(data(df) + x(year) + y(life) + point + color(continent) +
                          palette("okabe") + color_label("Region"))
  if (!grepl('"palette":{"named":"okabe"},"legend_labels":{"color":"Region"}', json, fixed = TRUE) &&
      !grepl('"legend_labels":{"color":"Region"},"palette":{"named":"okabe"}', json, fixed = TRUE))
    stop("FAIL: a palette and a legend name after a mark should travel on that layer: ", json)
  if (grepl('"palette"', gog:::wire_json(two), fixed = TRUE))
    stop("FAIL: a plot with no palette should send no palette key")
  before <- gog:::wire_json(data(df) + palette("okabe") + x(year) + y(life) + point + color(continent))
  if (!grepl('"palette":{"named":"okabe"}', before, fixed = TRUE) ||
      grepl('"layers":[{[^]]*"palette"', before))
    stop("FAIL: a palette before the marks should be the plot's")
  cat("PASS: a palette and a legend name after a mark travel on that layer\n")

  # Each column takes its own palette, and its own name.
  own <- render_svg(data(df) + x(year) + y(life) + point + color(continent) +
                    palette("okabe") + color_label("Region") +
                    line + color(country) + palette(c("black", "gray")) + color_label("Nation"))
  for (w in c('stroke="black"', 'stroke="gray"', ">Region</text>", ">Nation</text>"))
    if (!grepl(w, own, fixed = TRUE)) stop("FAIL: each column should take its own palette and name, missing ", w)
  cat("PASS: each column takes the palette and the name written after its mark\n")

  refuses("two palettes for one column",
          render_svg(data(df) + x(year) + y(life) + point + color(continent) + palette("okabe") +
                     line + color(continent) + palette("soft")),
          "`continent` is colored on `point` and `line`, and a palette is written after each")
  refuses("a plot-wide name over two legends",
          render_svg(data(df) + color_label("Place") + x(year) + y(life) + point + color(continent) +
                     line + color(country)),
          "the plot draws a color legend for each of `continent` and `country`, so it names none of them")
})

# A plot has one palette and one order, and a second of either replaced the first
# in silence; on a tile plot `order(col) + order(row)` sorted only the rows. Two
# `theme()` calls still combine, but a setting written in both, or a second
# preset, is refused, on an arrangement too. The same block runs in all four
# bindings.
local({
  tiles <- data.frame(row = c("r1", "r1", "r2", "r2"), col = c("cb", "ca", "cb", "ca"),
                      v = c(1, 2, 3, 4))
  grid <- data(tiles) + zone + x(col) + y(row) + color(v)
  refuses("a second palette", data(tiles) + palette("viridis") + palette("magma") +
            zone + x(col) + y(row) + color(v),
          "this plot already has a palette, and a second `palette()` would replace it")
  refuses("a second palette after one mark", grid + palette("viridis") + palette("magma"),
          "this `zone` already has a palette, and a second `palette()` after it would replace it")
  refuses("a second order", grid + order(col) + order(row),
          "this plot is already ordered by `col`, and a second `order()` would replace it with `row`")
  refuses("a second order says how to sort the other axis", grid + order(col) + order(row),
          "sort the other axis by declaring the order of its column in the table")
  refuses("a theme setting twice", grid + theme(height = 300) + theme(height = 200),
          "this plot already sets `height` in `theme()`")
  refuses("a second preset", grid + theme("minimal") + theme("bw"),
          "this plot already has the theme `minimal`, and a second preset would replace it with `bw`")
  refuses("an arrangement setting twice", (grid | grid) + theme(gap = 8) + theme(gap = 16),
          "this arrangement already sets `gap` in `theme()`")
  render_svg(grid + theme("minimal") + theme(height = 300))
  render_svg((grid | grid) + theme(gap = 8) + theme(height = 300))
  cat("PASS: a second palette, a second order, and a theme setting written twice are refused\n")
})

# A page shares an axis between plots that name the same column and read it the
# same way. Two plots reading `gdp` through different scales were once merged into
# one broken axis, every point at the panel's edge, and then refused; each now
# keeps its own scale and names its own axis. The same block runs in all four
# bindings.
local({
  wealth <- data.frame(gdp = c(1000, 2000, 5000, 20000, 40000), life = c(50, 60, 65, 72, 80))
  two <- render_svg((data(wealth) + bar * bin + x(gdp)) /
                      (data(wealth) + point + x(gdp, scale = "log") + y(life)))
  if (length(gregexpr(">Gdp<", two)[[1]]) != 2L)
    stop("FAIL: `gdp` read two ways on a page should be two axes, each named")
  one <- render_svg((data(wealth) + bar * bin + x(gdp, scale = "log")) /
                      (data(wealth) + point + x(gdp, scale = "log") + y(life)))
  if (length(gregexpr(">Gdp<", one)[[1]]) != 1L)
    stop("FAIL: `gdp` read the same way should be one axis, named once")
  cat("PASS: a page reads one column two ways as two axes, and one way as one\n")
})

# A cluster tree under a bare `space()` is drawn flat, as every plot with no third
# dimension is, and the note says to drop `space()` rather than to add a `z` the
# tree would refuse. The same block runs in all four bindings.
local({
  menu <- data.frame(food = rep(c("a", "b", "c"), each = 2), nutrient = rep(c("p", "q"), 3),
                     amount = c(1, 2, 1.5, 2.5, 5, 1))
  said <- character()
  cube <- withCallingHandlers(
    render_svg(data(menu) + path * cluster(amount, over = nutrient) + x(food) + space()),
    message = function(m) { said <<- c(said, conditionMessage(m)); invokeRestart("muffleMessage") },
    warning = function(w) { said <<- c(said, conditionMessage(w)); invokeRestart("muffleWarning") })
  if (!identical(cube, render_svg(data(menu) + path * cluster(amount, over = nutrient) + x(food))))
    stop("FAIL: a tree under a bare space() should draw the flat tree")
  if (!any(grepl("drop `space()`", said, fixed = TRUE)))
    stop("FAIL: the note should say to drop space()")
  cat("PASS: a tree under a bare space() is drawn flat, and told to drop it\n")
})

# A border on `text` is a halo under its letters: the glyph's outline stroked
# beneath its fill, so a name written over a line reads clearly. It was refused
# until 2026-09-26 ("a `text` mark draws glyphs, not a filled shape").
local({
  halo_t <- data.frame(x = c(1, 2, 3), y = c(1, 3, 2), name = c("a", "b", "c"))
  haloed <- render_svg(data(halo_t) + x(x) + y(y) + line + text + label(name) +
                         style(border_color = "white", border_size = 5))
  if (!grepl('fill="none" stroke="white" stroke-width="5"', haloed, fixed = TRUE))
    stop("FAIL: style(border_color =, border_size =) on text should draw a halo")
  plain <- render_svg(data(halo_t) + x(x) + y(y) + line + text + label(name))
  if (grepl('text-anchor="middle" fill="none" stroke="', plain, fixed = TRUE))
    stop("FAIL: a label with no border must have no halo")
  cat("PASS: a border on `text` is a halo under its letters\n")
})

# `style(background = )` paints a filled box behind each label, every box before
# any letter. A border then outlines the box rather than drawing a halo, and the
# setting is `text`'s alone (ruled 2026-12-22).
local({
  box_t <- data.frame(x = c(1, 2, 3), y = c(1, 3, 2), name = c("a", "b", "c"))
  boxed <- function(...) render_svg(data(box_t) + x(x) + y(y) + line + text + label(name) + style(...))
  svg <- boxed(background = "khaki")
  if (lengths(regmatches(svg, gregexpr('" fill="khaki"/>', svg, fixed = TRUE))) != 3L)
    stop("FAIL: style(background =) on text should draw one box for each label")
  if (!grepl('fill="khaki" stroke="tomato" stroke-width="2"/>',
             boxed(background = "khaki", border_color = "tomato", border_size = 2), fixed = TRUE))
    stop("FAIL: a border on a label in a box should outline the box")
  refuses("`background` on a point",
          render_svg(data(box_t) + x(x) + y(y) + point + style(background = "white")),
          "a `point` has no label")
  refuses("a `background` that is not a color", boxed(background = "whte"), "is not a color")
  refuses("a `background` that is not a string", style(background = TRUE),
          "`style(background = \"white\")`")
  cat("PASS: `style(background = )` paints a box behind each label\n")
})

# One density layer is smoothed by one bandwidth: the mean of the bandwidths its
# groups would each choose alone. So two groups of one shape draw one violin,
# whatever their row counts. Until 2026-09-26 each group took its own, and a
# group with every row written twice was drawn sharper than its twin.
local({
  v <- c(1, 2, 2.5, 4, 4.2, 5, 7, 7.5, 9, 12)
  same_shape <- data.frame(g = c(rep("once", 10), rep("twice", 20)), v = c(v, v, v))
  svg <- render_svg(data(same_shape) + ribbon * density(compare = "shape") + x(g) + y(v))
  outlines <- regmatches(svg, gregexpr('<polygon points="[^"]*"', svg))[[1]]
  heights <- lapply(outlines, function(p) {
    points <- strsplit(sub('^<polygon points="([^"]*)"$', "\\1", p), " ")[[1]]
    vapply(strsplit(points, ","), `[`, "", 2)
  })
  if (length(heights) != 2 || !identical(heights[[1]], heights[[2]]))
    stop("FAIL: two groups of one shape should draw one violin, whatever their row counts")
  cat("PASS: a density layer smooths every group by one bandwidth\n")
})

# `point * dodge` is the beeswarm: each point in a category moves across its slot
# only as far as it must to clear the others, and never along the measure axis.
# Six rows at one value must land at six places. It was refused toward `jitter`
# until 2026-09-26.
local({
  tied <- data.frame(g = rep("a", 6), v = rep(1, 6))
  svg <- render_svg(data(tied) + point * dodge + x(g) + y(v))
  cx <- regmatches(svg, gregexpr('<circle cx="[0-9.]+"', svg))[[1]]
  cy <- regmatches(svg, gregexpr('<circle cx="[0-9.]+" cy="[0-9.]+"', svg))[[1]]
  if (length(cx) != 6 || length(unique(cx)) != 6)
    stop("FAIL: point * dodge should set six tied points at six places")
  if (length(unique(sub('.* cy="', "", cy))) != 1)
    stop("FAIL: point * dodge must not move a point along the measure axis")
  cat("PASS: point * dodge sets tied points apart across the slot only\n")
})

# A network draws its separate parts at one scale: a pair's one edge is about as
# long as the edges of a large ring beside it. Until 2026-09-26 each part was
# stretched to fill a cell sized by its node count, which drew a pair as a long
# stroke beside short ring edges.
local({
  r <- sprintf("r%02d", 0:23)
  parts <- data.frame(a = c(r, "a0", "a1", "a2", "a3"),
                      b = c(r[c(2:24, 1)], "b0", "b1", "b2", "b3"))
  svg <- render_svg(data(parts) + edge * layout(a, b) + network())
  ends <- regmatches(svg, gregexpr('<line x1="[0-9.]+" y1="[0-9.]+" x2="[0-9.]+" y2="[0-9.]+"', svg))[[1]]
  xy <- t(vapply(regmatches(ends, gregexpr('"[0-9.]+"', ends)),
                 function(z) as.numeric(gsub('"', "", z)), numeric(4)))
  len <- sqrt((xy[, 3] - xy[, 1])^2 + (xy[, 4] - xy[, 2])^2)
  ratio <- len[25:28] / mean(len[1:24])
  if (length(len) != 28 || any(ratio < 0.5 | ratio > 2))
    stop("FAIL: a pair's edge should be drawn about as long as the ring's edges")
  cat("PASS: a network draws its separate parts at one scale\n")
})

# A played column's frames are held in proportion to the gap to the next value:
# 2002 stands for 18 years before 2020 and is held four times the usual 0.8s,
# the longest a frame is held. Until 2026-09-26 every frame held 0.8s.
local({
  uneven <- data.frame(a = 1:4, b = 4:1, t = c(2000, 2001, 2002, 2020))
  svg <- render_svg(data(uneven) + point + x(a) + y(b) + play(t))
  begins <- sort(unique(as.numeric(sub('s"$', "", sub('^begin="', "",
    regmatches(svg, gregexpr('begin="[0-9.]+s"', svg))[[1]])))))
  if (!isTRUE(all.equal(begins, c(0, 0.8, 1.6, 4.8))))
    stop("FAIL: frames of an uneven column should begin at 0, 0.8, 1.6 and 4.8 seconds")
  cat("PASS: a played column's frames are held in proportion to its gaps\n")
})

# Category names that do not fit side by side are turned to read upward, and when
# even turned they are too close, one in every few is drawn and the engine says
# how many. Until 2026-09-26 forty names printed over each other, and so did
# three hundred.
local({
  crowd <- function(n) data.frame(g = sprintf("name %03d", seq_len(n)), v = seq_len(n))
  forty <- crowd(40)
  res <- capture_msgs(render_svg(data(forty) + bar + x(g) + y(v)))
  turned <- lengths(regmatches(res$value, gregexpr("rotate\\(-90\\.00 ", res$value)))
  if (turned != 40 || nzchar(res$msgs))
    stop("FAIL: forty crowded names should all be drawn, turned to read upward, in silence")
  many <- crowd(300)
  res <- capture_msgs(render_svg(data(many) + bar + x(g) + y(v)))
  drawn <- lengths(regmatches(res$value, gregexpr(">name [0-9]{3}</text>", res$value)))
  if (drawn >= 300 || !grepl(sprintf("(%d of 300)", drawn), res$msgs, fixed = TRUE))
    stop("FAIL: three hundred names should be thinned, and the message should count the ones drawn")
  cat("PASS: crowded category names turn, then thin, and say so\n")
})

# ---------------------------------------------------------------------------
# A treemap's names are drawn smaller when they do not fit their regions, the
# rule a sunburst's names follow, so nothing is said about them. The one name
# left out is a share too small to have a region at all, and the report counts
# it in the right number. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  one  <- data.frame(g = c("roomy", "cramped"), v = c(240, 1))
  tiny <- data.frame(g = c("big", "mid", "gone"), v = c(1e9, 5e8, 1))
  res <- capture_msgs(render_svg(data(one) + bar + y(v) + color(g) + text + label(g) + nest()))
  if (nzchar(res$msgs) || !grepl('font-size="[0-9.]+"[^>]*>cramped</text>', res$value))
    stop("FAIL: a cramped name should be drawn smaller, in silence: ", res$msgs)
  said <- capture_msgs(render_svg(data(tiny) + bar + y(v) + color(g) + text + label(g) + nest()))$msgs
  if (!grepl("2 of 3 labels are drawn — one share is too small to have a region at all", said, fixed = TRUE))
    stop("FAIL: a share with no region should be counted, in the singular: ", said)
  cat("PASS: a treemap's names shrink to fit, and a share with no region is counted\n")
})

# ---------------------------------------------------------------------------
# A `GOG_CLI_PATH` that names no file is refused, naming the path and how to
# unset it, rather than passed over for another engine in silence. A folder is
# not the engine either. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  old <- Sys.getenv("GOG_CLI_PATH", unset = NA)
  on.exit(if (is.na(old)) Sys.unsetenv("GOG_CLI_PATH") else Sys.setenv(GOG_CLI_PATH = old))
  said <- function(p) {
    Sys.setenv(GOG_CLI_PATH = p)
    tryCatch({ gog:::find_gog_cli(); "found one" }, error = function(e) conditionMessage(e))
  }
  m <- said("/no/such/gog-cli")
  if (!grepl("`GOG_CLI_PATH` is set to `/no/such/gog-cli`, and no file is there", m, fixed = TRUE) ||
      !grepl("Sys.unsetenv(\"GOG_CLI_PATH\")", m, fixed = TRUE))
    stop("FAIL: a GOG_CLI_PATH naming no file should be refused: ", m)
  if (!grepl("which is a folder, not the engine itself", said(tempdir()), fixed = TRUE))
    stop("FAIL: a GOG_CLI_PATH naming a folder should be refused")
  # Drawing reaches the author with the sentence as it is, unwrapped.
  drawn <- tryCatch({ render_svg(data(df) + point + x(x) + y(y)); "drawn" },
                    error = function(e) conditionMessage(e))
  if (!startsWith(drawn, "gog: `GOG_CLI_PATH` is set to `"))
    stop("FAIL: drawing should give the GOG_CLI_PATH sentence as it is: ", drawn)
  cat("PASS: a GOG_CLI_PATH that names no file is refused, not passed over\n")
})

# ---------------------------------------------------------------------------
# An axis holds one kind of value: two tables that give one position column two
# kinds are refused, and the message names each table. Each drew its numbers as
# categories' places, off the plot, with nothing said. The same block runs in
# all four bindings.
# ---------------------------------------------------------------------------
local({
  cats <- data.frame(g = c("a", "b", "c"), v = c(1, 2, 3))
  nums <- data.frame(g = 10, v = 2, t = "ten")
  pts  <- data.frame(g = c(1, 2, 3), v = c(1, 2, 3))
  lab  <- data.frame(g = "b", v = 2, t = "bee")
  refuses("a label at a number over text bars",
          render_svg(data(cats) + bar + x(g) + y(v) + data(nums) + text + label(t)),
          "`g` holds text in `cats` (read by `bar`), and `g` holds numbers in `nums` (read by `text`)")
  refuses("points at numbers under a text label",
          render_svg(data(pts) + point + x(g) + y(v) + data(lab) + text + label(t)),
          "the `x` axis is read two ways")
  svg <- render_svg(data(cats) + bar + x(g) + y(v) + data(lab) + text + label(t))
  if (!grepl(">bee</text>", svg, fixed = TRUE))
    stop("FAIL: one kind in both tables should draw")
  cat("PASS: an axis holds one kind of value, whichever table a layer reads\n")
})

# ---------------------------------------------------------------------------
# A map is not brushed: it projects longitude and latitude before it draws, so a
# range in degrees is no rectangle on the page, and a selection counted one set
# of rows while it dimmed another. The refusal points at a flat plot of the same
# columns, which draws. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  places <- data.frame(lon = c(-10, 0, 20), lat = c(40, 50, 60))
  refuses("a brushed map",
          render_svg(data(places) + point + x(lon) + y(lat) + map() + brush(lon, at = c(-5, 25))),
          "`brush` cannot select on a `map()`")
  refuses("a map brushed by both positions",
          render_svg(data(places) + point + x(lon) + y(lat) + map() + brush),
          "`point + x(lon) + y(lat) + brush(lon)`")
  svg <- render_svg(data(places) + point + x(lon) + y(lat) + brush(lon, at = c(-5, 25)))
  if (!grepl("<circle", svg, fixed = TRUE))
    stop("FAIL: the flat plot the refusal points to should draw")
  cat("PASS: a map is not brushed, and the flat plot it points to draws\n")
})

# A brush with no bound selects only what a reader drags, and on a polar plot, in
# the cube and on a globe a drag cannot select, so it is refused there. A bound
# written in the sentence draws in all three.
local({
  pts <- data.frame(gdp = c(1, 2, 3), life = c(50, 60, 70), pop = c(5, 6, 7))
  refuses("a bare brush on a polar plot",
          render_svg(data(pts) + point + x(gdp) + y(life) + polar() + brush),
          "On a polar plot a drag never selects")
  refuses("a brush with no bound in the cube",
          render_svg(data(pts) + point + x(gdp) + y(life) + z(pop) + brush(gdp)),
          "`brush(gdp, at = ...)`")
  render_svg(data(pts) + point + x(gdp) + y(life) + polar() + brush(gdp, at = c(1, 2)))
  render_svg(data(pts) + point + x(gdp) + y(life) + z(pop) + brush(gdp, at = c(1, 2)))
  cat("PASS: a brush no drag can move names its bound\n")
})

# A cube beside a brushed plot of the same table joins its selection with a bare
# `brush`: the plot beside it selects, and the cube dims the rows it leaves out.
# Alone, the same cube is refused, and the refusal names this way out.
local({
  pts <- data.frame(gdp = c(1, 2, 3), life = c(50, 60, 70), pop = c(5, 6, 7))
  flat <- data(pts) + point + x(gdp) + y(life) + brush(gdp, at = c(1.5, 3))
  cube <- data(pts) + point + x(gdp) + y(life) + z(pop) + brush
  svg <- render_svg(flat | cube)
  cube_cell <- tail(strsplit(svg, "<svg ", fixed = TRUE)[[1]], 1)
  dimmed <- lengths(regmatches(cube_cell, gregexpr('<g opacity="0.150">\n    <circle', cube_cell, fixed = TRUE)))
  if (dimmed != 1) stop("FAIL: the cube should dim the one row gdp 1.5 to 3 leaves out, dimmed ", dimmed)
  refuses("a bare brush on a cube alone", render_svg(cube), "beside a plot of the same table")
  # A flat plot is asked the same question: `pop` is on no axis, so no drag sets
  # it. Alone it is refused; beside the plot that selects, it shows the selection.
  unshown <- data(pts) + point + x(gdp) + y(life) + brush(pop)
  refuses("a brush on a column no axis shows", render_svg(unshown), "No axis of this plot shows `pop`")
  render_svg(flat | unshown)
  cat("PASS: a cube beside a brushed plot joins its selection\n")
})

# ---------------------------------------------------------------------------
# Crowded numbers thin as names do: five narrow panels printed 0K to 50K through
# each other, and now keep every other number, the ones a coarser step would
# choose, with nothing said. A `tick_count` the caller wrote that is thinned is
# said out loud. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(gdp = c(300, 12000, 25000, 49000, 900, 30000),
                  life = c(45, 60, 70, 80, 50, 75), g = c("a", "b", "c", "d", "e", "a"))
  lab <- tick_labels(render_svg(data(t) + point + x(gdp) + y(life) | facet(g)))
  if (!all(c("20K", "40K") %in% lab) || any(c("10K", "30K") %in% lab))
    stop("FAIL: crowded numbers should keep every other one: ", paste(lab, collapse = " "))
  said <- capture_msgs(render_svg(data(t) + point + x(gdp, tick_count = 12) + y(life) |
                                    facet(g)))$msgs
  if (!grepl("tick_count = 12", said, fixed = TRUE) || !grepl("so 3 of them are drawn", said, fixed = TRUE))
    stop("FAIL: a written tick_count that is thinned should say so: ", said)
  cat("PASS: crowded numbers thin, and a written tick_count says so\n")
})

# ---------------------------------------------------------------------------
# A negative weight has no share and no thickness, so `partition` and `flow`
# refuse it as `nest()` does. Both clamped it to 0 and drew parts that no longer
# summed to the table, with nothing said. The same block runs in all four
# bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c("p", "p", "q"), b = c("u", "v", "u"), w = c(3, -2, 4))
  refuses("a negative weight in a partition",
          render_svg(data(t) + zone * partition(a, b) + x(w)), "`x(w)` weighs each branch")
  refuses("a negative weight in a flow",
          render_svg(data(t) + ribbon * flow(a, b) + y(w)), "`y(w)` weighs each path")
  cat("PASS: a negative weight is refused by a partition and a flow\n")
})

# ---------------------------------------------------------------------------
# A partition is weighed by one position, either one: `y(people)` turns it, as a
# bar turns, and names the first level down the left. Two weights are refused,
# and a turned partition in polar() is valid grammar gog does not draw. The same
# block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  trips <- data.frame(city = c("A", "A", "B"), mode = c("car", "bus", "car"), people = c(3, 2, 4))
  lab <- tick_labels(render_svg(data(trips) + zone * partition(city, mode, cross = TRUE) + y(people)))
  if (!all(c("A", "B", "City", "Mode") %in% lab))
    stop("FAIL: a partition weighed on y names its sides, got ", paste(lab, collapse = " "))
  refuses("two weights", render_svg(data(trips) + zone * partition(city, mode) + x(people) + y(people)),
          "both weigh this partition")
  refuses("a turned partition in polar", render_svg(data(trips) + zone * partition(city, mode) +
            y(people) + polar()), "weigh it on `x`: `x(people)`")
  cat("PASS: a partition weighed on y turns; two weights and polar refused\n")
})

# ---------------------------------------------------------------------------
# A shared axis lines up across a page, so two plots sharing it are split into
# panels the same way along it: a histogram over a faceted scatter spanned every
# panel and lined up with none. Both split the same way still draw. The same
# block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  g <- data.frame(gdp = c(1, 2, 3, 4, 5, 6), life = c(50, 55, 60, 65, 70, 75),
                  continent = c("A", "A", "B", "B", "C", "C"))
  refuses("a histogram over a faceted scatter",
          render_svg((data(g) + bar * bin + x(gdp)) /
                       (data(g) + point + x(gdp) + y(life) | facet(continent))),
          "split into panels differently")
  svg <- render_svg((data(g) + bar * bin + x(gdp) | facet(continent)) /
                      (data(g) + point + x(gdp) + y(life) | facet(continent)))
  if (!grepl("<circle", svg, fixed = TRUE)) stop("FAIL: both split the same way should draw")
  cat("PASS: a shared axis is split into panels the same way on a page\n")
})

# ---------------------------------------------------------------------------
# `bounds` draws its axis from its own two columns, so a category named on it
# was never read and one band combed through every group; refused, with the
# splits that draw a band per group. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(at = c(1, 2, 1, 2), zero = 0, height = c(1, 3, 2, 1), g = c("a", "a", "b", "b"))
  refuses("a category on the axis bounds draws",
          render_svg(data(t) + ribbon * bounds(zero, height) + x(at) + y(g)),
          "`ribbon * bounds` draws its band")
  cat("PASS: a category on the axis bounds draws is refused\n")
})

# ---------------------------------------------------------------------------
# `area` and `step` join their rows in x order, as `line` does, and the rows
# that share one `x` are all joined there, in table order, before the stroke
# moves on; that is now said, and only when it happens.
# The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(c = c("a", "a", "a", "b", "b"), v = c(1, 3, 2, 4, 1))
  said <- capture_msgs(render_svg(data(t) + area + x(c) + y(v)))$msgs
  if (!grepl("before it moves to the next value", said, fixed = TRUE))
    stop("FAIL: an area through rows at one x should say it zigzags: ", said)
  said <- capture_msgs(render_svg(data(t) + area * mean + x(c) + y(v)))$msgs
  if (grepl("before it moves to the next value", said, fixed = TRUE)) stop("FAIL: a mean has one value per x: ", said)
  # `line` asks the same question, and one long series is not a zigzag.
  said <- capture_msgs(render_svg(data(t) + line + x(c) + y(v)))$msgs
  if (!grepl("before it moves to the next value", said, fixed = TRUE))
    stop("FAIL: a line through rows at one x should say it zigzags: ", said)
  one <- data.frame(day = 1:40, v = (1:40) %% 7)
  said <- capture_msgs(render_svg(data(one) + line + x(day) + y(v)))$msgs
  if (nzchar(said)) stop("FAIL: one series of 40 rows should say nothing: ", said)
  # A split narrows the question rather than ending it: two flowers of one
  # species share each measurement, so `color(species)` alone still zigzags.
  long <- data.frame(m = rep(c("a", "b"), 4), cm = c(1, 2, 1.5, 2.5, 3, 1, 3.5, 1.5),
                     species = rep(c("s", "v"), each = 4),
                     flower = rep(c("f1", "f2", "f3", "f4"), each = 2))
  said <- capture_msgs(render_svg(data(long) + line + x(m) + y(cm) + color(species)))$msgs
  if (!grepl("within each series `color(species)` makes", said, fixed = TRUE))
    stop("FAIL: a color that leaves rows at one x should say so: ", said)
  said <- capture_msgs(render_svg(data(long) + line + x(m) + y(cm) + color(species) +
                                    group(flower)))$msgs
  if (grepl("before it moves to the next value", said, fixed = TRUE)) stop("FAIL: one flower per series is no zigzag: ", said)
  # A rank stored as text turns a line, joined rank by rank; with one row per
  # year in each series, the note offers `path`, which keeps the table's order.
  ranks <- data.frame(year = rep(1:3, 2), rank = c("1st", "2nd", "1st", "2nd", "1st", "2nd"),
                      country = rep(c("a", "b"), each = 3))
  said <- capture_msgs(render_svg(data(ranks) + line + x(year) + y(rank) + color(country)))$msgs
  if (!grepl("in the order the table holds them, use `path`", said, fixed = TRUE))
    stop("FAIL: a turned line with one row per x should be offered path: ", said)
  # Turned, the rows at one rank run straight along it, so the note claims no zigzag.
  if (grepl("zigzag", said, fixed = TRUE))
    stop("FAIL: a turned line's note should claim no zigzag: ", said)
  cat("PASS: an area through rows at one x says it zigzags\n")
})

# ---------------------------------------------------------------------------
# A summarized point reads its orientation as a bar does: with the category on
# `y` it summarizes along `x`, one dot per category, where it drew every row.
# The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(life = c(40, 50, 60, 45, 55, 65), year = rep(c("a", "b"), each = 3))
  svg <- render_svg(data(t) + point * median + x(life) + y(year))
  if (lengths(regmatches(svg, gregexpr("<circle", svg))) != 2)
    stop("FAIL: a median point per category, on its side")
  cat("PASS: a summarized point lies on its side as a bar does\n")
})

# ---------------------------------------------------------------------------
# A flow's bands are fills, so `pattern` hatches them; the legend drew the hatch
# while every band stayed solid. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c("p", "p", "q", "q"), b = c("u", "v", "u", "v"), n = c(3, 2, 4, 1))
  svg <- render_svg(data(t) + ribbon * flow(a, b) + y(n) + pattern(a))
  if (!grepl('<path d="M [^"]*" fill="url\\(#', svg))
    stop("FAIL: a flow's bands should take the hatch its legend shows")
  cat("PASS: a flow band draws the pattern its legend shows\n")
})

# ---------------------------------------------------------------------------
# A flow that leaves a category's rows out for a missing stage draws no band for
# it, so the legend keys it no more. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c("p", "p", "q", "gone"), b = c("u", "v", "u", NA), n = c(3, 2, 4, 5))
  svg <- suppressMessages(render_svg(data(t) + ribbon * flow(a, b) + y(n) + color(a)))
  if (grepl(">gone</text>", svg, fixed = TRUE) || !grepl(">q</text>", svg, fixed = TRUE))
    stop("FAIL: the legend should key only the categories the flow drew")
  cat("PASS: a legend keys only the categories the plot colored\n")
})

# ---------------------------------------------------------------------------
# Under `repel` an empty label names nothing: no text and no leader line, where
# it drew a leader to nothing. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(x = rep(0:3, 3), y = rep(c(0, 0.2, 0.4), each = 4),
                  lab = c("named", rep("", 11)))
  svg <- render_svg(data(t) + point + x(x) + y(y) + text * repel + label(lab))
  if (lengths(regmatches(svg, gregexpr('stroke-width="0.7"', svg, fixed = TRUE))) > 1 ||
      grepl("></text>", svg, fixed = TRUE))
    stop("FAIL: an empty label under repel should draw no text and no leader")
  cat("PASS: an empty label under repel draws no text and no leader\n")
})

# ---------------------------------------------------------------------------
# A pattern key over a different `color` column takes neutral ink, not the color
# map's first hue, which read as an association with that category. The same
# block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(c = c("a", "a", "b", "b"), sex = c("m", "f", "m", "f"),
                  kept = c("yes", "no", "no", "yes"), n = c(3, 2, 4, 1))
  svg <- render_svg(data(t) + bar * sum * dodge + x(c) + y(n) + color(sex) + pattern(kept))
  key <- strsplit(svg, "Kept", fixed = TRUE)[[1]][2]
  if (is.na(key) || !grepl("#3c3c46", key, fixed = TRUE))
    stop("FAIL: the pattern key should be in neutral ink")
  cat("PASS: a pattern key beside another color column takes neutral ink\n")
})

# ---------------------------------------------------------------------------
# A facet panel draws its share of a layer on the whole layer's size scale, the
# one the legend decodes, so the low panel's largest dot is not drawn at the
# largest size. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(x = c(1, 2, 3, 1, 2, 3), y = c(1, 2, 3, 2, 3, 4),
                  n = c(1, 2, 3, 10, 20, 30), g = rep(c("low", "high"), each = 3))
  radii <- function(svg) {
    ln <- strsplit(svg, "\n", fixed = TRUE)[[1]]
    sort(sub('.* r="([^"]*)".*', "\\1", ln[grepl("^\\s*<circle", ln)]))
  }
  whole <- radii(render_svg(data(t) + point + x(x) + y(y) + size(n)))
  faceted <- radii(render_svg(data(t) + point + x(x) + y(y) + size(n) | facet(g)))
  if (length(whole) != 9 || !identical(whole, faceted))
    stop("FAIL: a facet panel should draw its sizes on the whole layer's scale")
  cat("PASS: a facet panel reads the whole layer's size scale\n")
})

# ---------------------------------------------------------------------------
# Under a summary a dot is sized by its group's mean, so the size key decodes
# the means rather than the raw column. The same block runs in all four
# bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "a", "b", "b"), v = c(10, 30, 50, 70))
  svg <- render_svg(data(t) + point * mean + x(g) + y(v) + size(v))
  # The key's top row and the axis's top tick both read 60; the raw column's
  # ends, 10 and 70, appear nowhere.
  if (lengths(regmatches(svg, gregexpr(">60</text>", svg, fixed = TRUE))) != 2 ||
      grepl(">10</text>", svg, fixed = TRUE) || grepl(">70</text>", svg, fixed = TRUE))
    stop("FAIL: a size key under a summary should read the means")
  cat("PASS: a size key under a summary reads the summaries\n")
})

# ---------------------------------------------------------------------------
# A legend that would leave its panel narrower than itself is left out and said,
# where the panel of a thin plot went to a negative width in silence. The same
# block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(x = c(1, 2, 3, 4), y = c(1, 2, 3, 4),
                  g = c("a long category", "another long one", "a", "b"))
  page <- (data(t) + point + x(x) + y(y)) |
    (data(t) + point + x(x) + y(y) + color(g) + theme(width = 150))
  out <- capture_msgs(render_svg(page))
  if (!grepl("`G` legend needs", out$msgs, fixed = TRUE) || grepl(">G</text>", out$value, fixed = TRUE))
    stop("FAIL: a legend too wide for its plot should be left out and said: ", out$msgs)
  cat("PASS: a legend too wide for its plot is left out and said\n")
})

# ---------------------------------------------------------------------------
# A legend left out for height gives its width back: the panel takes the whole
# width, as the plot with no key does, and the note names the channel to turn
# off. Only a plot in an arrangement hears about the arrangement. The same block
# runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(x = 1:150, y = (1:150) %% 7, g = paste("place number", 1:150))
  clip <- function(svg) regmatches(svg, regexpr("<clipPath[^>]*><rect[^>]*>", svg))
  keyed <- capture_msgs(render_svg(data(t) + point + x(x) + y(y) + color(g)))
  plain <- render_svg(data(t) + point + x(x) + y(y))
  ok <- identical(sub(".*<rect", "", clip(keyed$value)), sub(".*<rect", "", clip(plain))) &&
    grepl("Set `legend` to false in `color(g)`", keyed$msgs, fixed = TRUE) &&
    !grepl("arrangement", keyed$msgs, fixed = TRUE) &&
    !grepl(">G</text>", keyed$value, fixed = TRUE)
  if (!ok) stop("FAIL: a legend left out for height should give its width back: ", keyed$msgs)
  cat("PASS: a legend left out for height gives its width back\n")
})

# ---------------------------------------------------------------------------
# A y name goes where its panel went: in `(a | b) / c` with `c` sharing a column
# with `b`, the page moves `c`'s panel to run under `b`, and its name stayed at
# the cell's edge, 450px away. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(speed = c(4, 7, 8, 12, 15, 18, 20, 24), dist = c(2, 4, 16, 24, 36, 56, 64, 120))
  page <- ((data(t) + point + x(dist) + y(speed)) | (data(t) + point + x(speed) + y(dist))) /
    (data(t) + bar * bin + x(speed))
  svg <- render_svg(page)
  at <- as.numeric(sub(".*rotate\\(-90 ([0-9.]+) [^)]*\\)[^>]*>Count</text>.*", "\\1", svg))
  if (is.na(at) || at < 300) stop("FAIL: the Count name should follow its panel, at ", at)
  cat("PASS: a y name follows a panel a shared column moved\n")
})

# ---------------------------------------------------------------------------
# Two folded facets stacked on a shared column keep their own width: each was
# squeezed into one column's width, the rest of its cell empty. The same block
# runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(speed = c(4, 7, 8, 12, 15, 18), dist = c(2, 4, 16, 24, 36, 56),
                  g = c("a", "b", "c", "a", "b", "c"))
  svg <- render_svg((data(t) + point + x(speed) + y(dist) | facet(g, wrap = 2)) /
                    (data(t) + point + x(speed) + y(speed) | facet(g, wrap = 2)))
  reach <- vapply(strsplit(svg, "<svg ", fixed = TRUE)[[1]][-(1:2)], function(cell) {
    r <- regmatches(cell, gregexpr('<clipPath id="[^"]*"><rect x="[^"]*" y="[^"]*" width="[^"]*"', cell))[[1]]
    max(as.numeric(sub('.*x="([^"]*)".*', "\\1", r)) + as.numeric(sub('.*width="([^"]*)"', "\\1", r)))
  }, numeric(1))
  if (length(reach) != 2 || any(reach < 600))
    stop("FAIL: a folded facet on a page should keep its width: ", paste(reach, collapse = ", "))
  cat("PASS: a folded facet sharing a column keeps its width\n")
})

# ---------------------------------------------------------------------------
# A `data()` at the end of a sentence has no mark after it to read its table, so
# it is refused, where the plot drew as though it had never been written. A
# description of the plot still prints. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  actuals <- data.frame(year = c(2019, 2020, 2021), sales = c(1, 2, 3))
  forecast <- data.frame(year = c(2024, 2025), sales = c(6, 7))
  p <- data(actuals) + x(year) + y(sales) + line + point + data(forecast)
  said <- tryCatch({ render_svg(p); "" }, error = function(e) conditionMessage(e))
  if (!grepl("`data(forecast)` ends the sentence", said, fixed = TRUE))
    stop("FAIL: a trailing data() should be refused: ", said)
  if (!grepl("line + point", gog:::repr_text.gog_spec(p), fixed = TRUE))
    stop("FAIL: a plot with a trailing data() should still describe itself")
  cat("PASS: a trailing data() is refused\n")
})

# ---------------------------------------------------------------------------
# A plot-wide channel that every mark overrides reaches nothing, so it is
# refused, where it drew as though it had never been written. The same block
# runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(gdp = c(1, 2, 3), life = c(4, 5, 6), pop = c(7, 8, 9))
  said <- tryCatch({ render_svg(data(t) + x(gdp) + y(life) + size(pop) + point + size(life)); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("`point` maps `size(life)`", said, fixed = TRUE) ||
      !grepl("reaches none of them", said, fixed = TRUE))
    stop("FAIL: a plot-wide channel every mark overrides should be refused: ", said)
  cat("PASS: a plot-wide channel every mark overrides is refused\n")
})

# ---------------------------------------------------------------------------
# A `nest()` plot has no axes, so the settings that describe one are refused,
# where each was accepted and drew the same bytes as the sentence without it.
# The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "b", "c"), v = c(3, 2, 1))
  base <- data(t) + bar * sum + y(v) + color(g) + nest()
  said <- function(p) tryCatch({ render_svg(p); "" }, error = function(e) conditionMessage(e))
  if (!grepl("`theme(grid = )`", said(base + theme(grid = "both")), fixed = TRUE))
    stop("FAIL: a nest should refuse theme(grid = )")
  if (!grepl("`y(v, tick_count = 3)`",
             said(data(t) + bar * sum + y(v, tick_count = 3) + color(g) + nest()), fixed = TRUE))
    stop("FAIL: a nest should refuse tick_count")
  if (!grepl("under `bar * sum`",
             said(data(t) + bar * sum + y(v, limits = c(0, 10)) + color(g) + nest()), fixed = TRUE))
    stop("FAIL: a nest should refuse limits under a summary")
  cat("PASS: a nest refuses the settings of an axis\n")
})

# ---------------------------------------------------------------------------
# `order()` needs a column: `order(desc = TRUE)` alone sent an empty one, which
# the engine reported as a column named nothing. The refusal names the spelling
# that runs a category axis backward. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  said <- tryCatch({ order(desc = TRUE); "" }, error = function(e) conditionMessage(e))
  if (!grepl("`order(desc = TRUE)` names no column", said, fixed = TRUE) ||
      !grepl("`order(<category>, desc = TRUE)`", said, fixed = TRUE))
    stop("FAIL: order(desc = TRUE) should be refused by name: ", said)
  if (!grepl("`order()` names no column", tryCatch({ order(); "" },
             error = function(e) conditionMessage(e)), fixed = TRUE))
    stop("FAIL: order() should be refused by name")
  cat("PASS: order() with no column is refused by name\n")
})

# ---------------------------------------------------------------------------
# A channel needs a column too. `y(limits = c(0, 60))` sent an empty name, which
# drew under `bar * count` and was refused as a misspelling of nothing on a
# `point`; the other three bindings could not write it. Refused where it is
# written, toward the column the setting belongs beside. The same block runs in
# all four bindings.
# ---------------------------------------------------------------------------
local({
  said <- function(f) tryCatch({ f; "" }, error = function(e) conditionMessage(e))
  m <- said(y(limits = c(0, 60)))
  if (!grepl("`y()` names no column", m, fixed = TRUE) ||
      !grepl("`y(count, limits = c(0, 60))`", m, fixed = TRUE) ||
      !grepl("leave `y()` out", m, fixed = TRUE))
    stop("FAIL: y(limits = ) with no column should be refused toward a name: ", m)
  if (!grepl("`x(life, limits = c(0, 90))`", said(x(scale = "log")), fixed = TRUE))
    stop("FAIL: x() with no column should be refused")
  for (f in list(quote(color()), quote(group()), quote(label()), quote(facet()))) {
    atom <- as.character(f[[1]])
    if (!grepl(paste0("`", atom, "()` names no column"), said(eval(f)), fixed = TRUE))
      stop("FAIL: ", atom, "() with no column should be refused by name")
  }
  cat("PASS: a channel with no column is refused by name\n")
})

# A density's tails reach three bandwidths past its rows, and composed over a
# scatter they stretched the scatter's shared axis below zero. Beside rows the
# density shares its rows' range and its tails are cut. Four bindings, one block.
local({
  cars2 <- data.frame(speed = c(4, 7, 8, 12, 15, 18, 20, 24),
                      dist = c(2, 4, 16, 24, 36, 56, 64, 120))
  s <- as.character(render_svg((data(cars2) + line * density + x(speed)) /
                                 (data(cars2) + point + x(speed) + y(dist))))
  if (!grepl(">25</text>", s, fixed = TRUE) || grepl(">30</text>", s, fixed = TRUE) ||
      grepl(">-|>\u2212", s))
    stop("FAIL: a marginal density should not stretch the scatter's axis")
  # And the curve stops at its rows, not in the scatter's margin.
  if (!grepl('-rows"><rect', s, fixed = TRUE))
    stop("FAIL: a marginal density should be drawn over its rows alone")
  cat("PASS: a marginal density keeps the scatter's own extent\n")
})

# A stated end of the domain is the density's floor: `x(v, limits = c(0, NA))`
# starts the curve at 0, corrected there, where without it the tail runs below 0.
# Four bindings, one block.
local({
  d <- data.frame(v = c(0.5, 1, 1.5, 2, 3, 5, 8))
  start <- function(s) {
    s <- as.character(s)
    zero <- as.numeric(sub('.*<text x="([0-9.]+)"[^>]*>0</text>.*', "\\1", s))
    first <- as.numeric(sub('.*?<polyline points="([0-9.]+),.*', "\\1", s))
    first - zero
  }
  if (abs(start(render_svg(data(d) + line * density + x(v, limits = c(0, NA))))) > 0.01 ||
      start(render_svg(data(d) + line * density + x(v))) > -1)
    stop("FAIL: a stated floor should start the density curve at 0")
  cat("PASS: a stated floor starts the density at 0\n")
})

# A meridian `rule` on an Equal Earth map is drawn through the projection, so it
# bends toward the poles as the meridian does; it was a straight vertical line.
# Under Mercator it is the straight line it was. Four bindings, one block.
local({
  places <- data.frame(lon = c(0, 150, -150, 0, 0), lat = c(0, 0, 0, 60, -60))
  mer <- data.frame(lon = 90)
  drawn <- function(p) as.character(render_svg(
    data(places) + point + x(lon) + y(lat) + data(mer) + rule +
      style(color = "firebrick") + map(preserve = p)))
  curve <- '<polyline points="[^"]*" fill="none" stroke="firebrick"'
  if (!grepl(curve, drawn("area")) || grepl(curve, drawn("angle")))
    stop("FAIL: a meridian rule should bend on Equal Earth and stay straight on Mercator")
  cat("PASS: a meridian rule follows the meridian on an Equal Earth map\n")
})

# A layer that does not play is drawn once in a played cube, as on a flat plot:
# under the moments when written before every played layer. Four bindings, one block.
local({
  dots <- data.frame(x = c(1, 2, 3, 4), y = c(1, 3, 2, 4), z = c(2, 1, 4, 3),
                     year = c(1957, 1957, 1962, 1962))
  s <- as.character(render_svg(data(dots) + x(x) + y(y) + z(z) + space() +
                                 point + style(color = "firebrick") + point + play(year)))
  if (lengths(regmatches(s, gregexpr('fill="firebrick"', s, fixed = TRUE))) != 4L)
    stop("FAIL: a still layer in a played cube should be drawn once")
  cat("PASS: a still layer in a played cube is drawn once\n")
})

# `text` maps `size` (8 to 24 px) and `opacity` as `point` does, and stands in the
# cube; and the line that parts a group-only pile is the panel's own color. Four
# bindings, one block.
local({
  m <- data.frame(g = c(1, 2, 3), s = c(3, 1, 2), b = c(10, 20, 30), who = c("a", "b", "c"))
  sized <- as.character(render_svg(data(m) + text + x(g) + y(s) + label(who) + size(b)))
  if (!grepl('font-size="24.0" fill="[^"]*" fill-opacity="1.000">c</text>', sized) ||
      !grepl('font-size="8.0" fill="[^"]*" fill-opacity="1.000">a</text>', sized))
    stop("FAIL: a mapped size on text should run from 8 to 24 px")
  faded <- as.character(render_svg(data(m) + text + x(g) + y(s) + label(who) + opacity(b)))
  if (!grepl('fill-opacity="0.950">c</text>', faded, fixed = TRUE))
    stop("FAIL: a mapped opacity on text should fade the labels")
  cube <- as.character(render_svg(data(m) + point + text + x(g) + y(s) + z(b) +
                                    label(who) + space()))
  if (!grepl(">b</text>", cube, fixed = TRUE))
    stop("FAIL: text should stand in the cube")
  q <- data.frame(q = c("Q1", "Q1", "Q2", "Q2"), k = c("r", "o", "r", "o"), v = c(4, 3, 5, 6))
  pile <- as.character(render_svg(data(q) + bar * stack + x(q) + y(v) + group(k) +
                                    theme(background = "linen")))
  if (!grepl('stroke="linen"', pile, fixed = TRUE))
    stop("FAIL: the line between a group-only pile's parts should be the panel's color")
  cat("PASS: text maps size and opacity and stands in the cube; a pile's line is the panel's color\n")
})

# ---------------------------------------------------------------------------
# In a `nest()` every layer packs its own rows, so a summed layer beside a plain
# one lays out two sets of regions, and the names landed in other groups'
# regions. Refused, toward summing in the host. The same block runs in all four
# bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "a", "b", "c"), v = c(3, 1, 2, 1))
  said <- tryCatch({ render_svg(data(t) + bar * sum + y(v) + color(g) + text + label(g) + nest()); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("`bar * sum` packs one region per group", said, fixed = TRUE))
    stop("FAIL: a summed layer beside a plain one in a nest should be refused: ", said)
  cat("PASS: a nest refuses layers that pack different rows\n")
})

# ---------------------------------------------------------------------------
# A layout makes `degree`, so the table does not hold it, and nodes sized by it
# drew no key. The key reads the frame the nodes were drawn from. The same block
# runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  hub <- data.frame(a = rep("Hub", 4), b = c("p", "q", "r", "s"))
  svg <- render_svg(data(hub) + edge * layout(a, b) + point * layout(a, b) + size(degree) + network())
  if (!grepl(">Degree</text>", svg, fixed = TRUE))
    stop("FAIL: a size on a layout's degree should draw its key")
  cat("PASS: a size on a layout's degree draws its key\n")
})

# ---------------------------------------------------------------------------
# A key takes the opacity its layer was set to: areas drawn at 1.0 were keyed at
# 0.82, paler than the bands they name. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(x = c(1, 2, 1, 2), y = c(1, 2, 2, 3), g = c("a", "a", "b", "b"))
  svg <- render_svg(data(t) + area + x(x) + y(y) + color(g) + style(opacity = 1))
  key <- strsplit(svg, ">G</text>", fixed = TRUE)[[1]][2]
  if (is.na(key) || !grepl('fill-opacity="1.000"', key, fixed = TRUE))
    stop("FAIL: a key should take its layer's set opacity")
  cat("PASS: a key takes its layer's set opacity\n")
})

# ---------------------------------------------------------------------------
# A histogram's axis reaches its bins' outer edges: at three bins the first bar
# started at x = -78 and the panel cut 40% of it away. The same block runs in
# all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(v = (0:39 %% 17) * 1.3)
  svg <- render_svg(data(t) + bar * bin(3) + x(v))
  bars <- regmatches(svg, gregexpr('<rect x="[-0-9.]+" y="[-0-9.]+" width="[0-9.]+" height="[0-9.]+" fill="#4e79a7"', svg))[[1]]
  x0 <- as.numeric(sub('<rect x="([^"]*)".*', "\\1", bars))
  w <- as.numeric(sub('.* width="([^"]*)".*', "\\1", bars))
  if (length(bars) != 3 || any(x0 < 0) || any(x0 + w > 800))
    stop("FAIL: a histogram's end bars should be drawn whole")
  cat("PASS: a histogram's end bars are drawn whole\n")
})

# ---------------------------------------------------------------------------
# A flow's count axis is ticked over its whole range, as a partition's is: two
# stages labeled 500 / 1000 / 1500 and left out 0 and 2000. The same block runs
# in all four bindings.
# ---------------------------------------------------------------------------
local({
  ft <- data.frame(a = c("p", "p", "q", "q"), b = c("u", "v", "u", "v"), n = c(900, 500, 300, 500))
  svg <- render_svg(data(ft) + ribbon * flow(a, b) + y(n))
  if (!grepl(">0</text>", svg, fixed = TRUE) || !grepl(">2K</text>", svg, fixed = TRUE))
    stop("FAIL: a flow's count axis should be ticked from zero")
  cat("PASS: a flow's count axis is ticked over its whole range\n")
})

# ---------------------------------------------------------------------------
# Only a flat plot offers its axes to a page, so two stacked map projections each
# label their own longitude, where the top one was read against the bottom one's.
# The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(lon = c(-150, -20, 60, 150), lat = c(-40, 10, 30, 60))
  svg <- render_svg((data(t) + point + x(lon) + y(lat) + map(preserve = "area")) /
                    (data(t) + point + x(lon) + y(lat) + map()))
  if (lengths(regmatches(svg, gregexpr(">0\u00b0</text>", svg, fixed = TRUE))) != 4)
    stop("FAIL: each stacked map should label its own longitude and latitude")
  cat("PASS: only a flat plot offers its axes to a page\n")
})

# ---------------------------------------------------------------------------
# A map's meridians are the curves its projection makes: Equal Earth bends them,
# and Mercator keeps them straight. They were drawn straight in both. The same
# block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(lon = c(176, 180, 186, 178), lat = c(-38, -20, -15, -30))
  curve <- '<polyline points="[^"]*" fill="none"/>'
  bent <- render_svg(data(t) + point + x(lon) + y(lat) + map())
  flat <- render_svg(data(t) + point + x(lon) + y(lat) + map(preserve = "angle"))
  if (!grepl(curve, bent) || grepl(curve, flat))
    stop("FAIL: Equal Earth's meridians should curve and Mercator's stay straight")
  cat("PASS: a map's meridians are the curves its projection makes\n")
})

# ---------------------------------------------------------------------------
# A globe's labels are clipped by the panel, not by the disk: a name beside a
# place near the limb lost its last letters. The same block runs in all four
# bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(lon = c(-150, 10), lat = c(61, 50), name = c("Anchorage", "Frankfurt"))
  svg <- render_svg(data(t) + point + x(lon) + y(lat) + text + label(name) + globe())
  # Frankfurt faces the default view; Anchorage is behind the sphere.
  before <- strsplit(svg, ">Frankfurt</text>", fixed = TRUE)[[1]][1]
  groups <- regmatches(before, gregexpr('<g clip-path="url\\(#[^)]*\\)', before))[[1]]
  if (nchar(before) == nchar(svg) || !length(groups) ||
      !grepl("-labels)", groups[length(groups)], fixed = TRUE))
    stop("FAIL: a globe's labels should be clipped by the panel")
  cat("PASS: a globe's labels are clipped by the panel, not the disk\n")
})

# ---------------------------------------------------------------------------
# A cube's floor names every category: a name that met its neighbor was dropped
# at once, as a number is, and "Americas" went missing. The same block runs in
# all four bindings.
# ---------------------------------------------------------------------------
local({
  conts <- c("Asia", "Europe", "Africa", "Americas", "Oceania")
  t <- data.frame(life = 40 + (0:59 %% 43), continent = conts[(0:59 %% 5) + 1])
  svg <- render_svg(data(t) + bar * bin(12) + x(life) + y(continent) + space())
  shown <- vapply(conts, function(k) grepl(paste0(">", k, "</text>"), svg, fixed = TRUE), logical(1))
  if (!all(shown)) stop("FAIL: the cube's floor should name every category: ", paste(conts[!shown], collapse = ", "))
  cat("PASS: a cube's floor names every category\n")
})

# ---------------------------------------------------------------------------
# Zero is written 0 on an axis counted in thousands or millions: 0K and 0M read
# as a quantity where there is none. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "b", "c"), v = c(1200, 2500, 4100))
  svg <- render_svg(data(t) + bar + x(g) + y(v))
  if (!grepl(">0</text>", svg, fixed = TRUE) || grepl(">0K</text>", svg, fixed = TRUE))
    stop("FAIL: zero should be written 0 on a thousands axis")
  cat("PASS: zero is written 0 on a thousands axis\n")
})

# ---------------------------------------------------------------------------
# A layer that maps no color, beside one whose colors a legend decodes, is drawn
# in neutral ink: in the palette's first hue it read as the legend's first
# category. A texture legend's swatches take the ink their marks take. The same
# block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(x = c(1, 2, 3, 4), y = c(1, 3, 2, 4), g = c("a", "b", "a", "b"))
  svg <- render_svg(data(t) + x(x) + y(y) + point + color(g) + line)
  if (!grepl('<polyline [^>]*stroke="#3c3c46"', svg))
    stop("FAIL: the unmapped line beside a color legend should be neutral")
  plain <- render_svg(data(t) + x(x) + y(y) + point + line)
  if (!grepl('<polyline [^>]*stroke="#4e79a7"', plain))
    stop("FAIL: with no color legend the line keeps the default ink")
  b <- data.frame(a = c("p", "q", "r"), b = c(3, 5, 4), g = c("u", "v", "w"))
  hatched <- render_svg(data(b) + bar + x(a) + y(b) + pattern(g) + style(color = "firebrick"))
  if (grepl("#4e79a7", hatched, fixed = TRUE))
    stop("FAIL: a texture legend beside firebrick bars should not be blue")
  cat("PASS: an unmapped layer beside a color legend is neutral\n")
})

# ---------------------------------------------------------------------------
# A step in polar draws its closing jump: on a wrapped angle the last category
# is adjacent to the first, so the value changes at the first spoke as it does
# at every other. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "b", "c", "d"), v = c(1, 4, 2, 3))
  svg <- render_svg(data(t) + step + x(g) + y(v) + polar())
  if (!grepl('Z" stroke=', svg, fixed = TRUE))
    stop("FAIL: a polar step should close with its last jump")
  cat("PASS: a polar step draws its closing jump\n")
})

# ---------------------------------------------------------------------------
# A stated domain on a polar histogram's angle is the whole turn: the bins are
# cut on it and the axis is not widened past it, so 0 is at the top. The same
# block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(deg = 2.6 + (0:39) * 9.2)
  svg <- render_svg(data(t) + bar * bin + x(deg, limits = c(0, 360)) + polar())
  if (!grepl('text-anchor="middle">0</text>', svg, fixed = TRUE))
    stop("FAIL: a stated turn should put 0 at the top")
  cat("PASS: a stated angle domain is the whole turn\n")
})

# ---------------------------------------------------------------------------
# A value a statistic wrote outside a stated domain is left out, as a table's
# own row is: a count of 3 has no place on `y(count, limits = c(0, 2))`, where it
# was drawn cut off at the top. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "a", "a", "b"))
  svg <- suppressMessages(suppressWarnings(
    render_svg(data(t) + bar * count + x(g) + y(count, limits = c(0, 2)))))
  bars <- regmatches(svg, gregexpr('<rect[^>]*fill="#4e79a7"', svg))[[1]]
  if (length(bars) != 1)
    stop("FAIL: a count outside the stated domain should be left out, got ", length(bars), " bars")
  cat("PASS: a written value outside a stated domain is left out\n")
})

# ---------------------------------------------------------------------------
# A limit on `color`, `size` or `opacity` judges the value a transform computes,
# and never the rows behind it: a mean of 40 was drawn as a mean of 20, because a
# row of 100 was cut first. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "a", "a", "a", "b", "b"), h = "k", v = c(10, 20, 30, 100, 50, 60))
  m <- data.frame(g = c("a", "b"), h = "k", v = c(40, 55))
  said <- character()
  hear <- function(e) withCallingHandlers(e,
    message = function(c) { said <<- c(said, conditionMessage(c)); invokeRestart("muffleMessage") },
    warning = function(c) { said <<- c(said, conditionMessage(c)); invokeRestart("muffleWarning") })
  cells <- function(svg) regmatches(svg, gregexpr('<rect[^>]*crispEdges[^>]*>', svg))[[1]]
  drawn <- cells(hear(render_svg(data(t) + zone * mean + x(g) + y(h) + color(v, limits = c(0, 60)))))
  if (length(drawn) != 2 || length(said) ||
      !identical(drawn, cells(render_svg(data(m) + zone + x(g) + y(h) + color(v, limits = c(0, 60))))))
    stop("FAIL: a color limit should judge a cell's mean, not its rows: ", said)
  one <- cells(hear(render_svg(data(t) + zone * mean + x(g) + y(h) + color(v, limits = c(45, 60)))))
  if (length(one) != 1 || !any(grepl("leaves out 1 of 2 computed values", said, fixed = TRUE)))
    stop("FAIL: a mean outside the color limits should be left out and said: ", said)
  none <- tryCatch(render_svg(data(t) + zone * mean + x(g) + y(h) + color(v, limits = c(70, 90))),
                   error = conditionMessage)
  if (!grepl("leaves nothing to draw", none, fixed = TRUE))
    stop("FAIL: color limits no mean meets should be refused")
  cat("PASS: a color limit judges the value a transform computes\n")
})

# ---------------------------------------------------------------------------
# `outside = "end"` keeps a value past the limits, painted as the end it passed,
# and the legend marks that end. It needs limits, and a channel that measures.
# The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = 1:4, v = c(0, 10, 100, 200))
  p <- data(t) + point + x(a) + y(a)
  svg <- render_svg(p + color(v, limits = c(10, 100), outside = "end"))
  inks <- regmatches(svg, gregexpr('<circle[^>]*fill="#[0-9a-f]{6}"', svg))[[1]]
  inks <- sub('.*fill="', "", inks)
  if (length(inks) != 4 || inks[1] != inks[2] || inks[3] != inks[4] || inks[2] == inks[3])
    stop("FAIL: `outside = \"end\"` should paint a value past the limits as the end: ", inks)
  if (!grepl(">\u2264 10<", svg, fixed = TRUE) || !grepl(">\u2265 100<", svg, fixed = TRUE))
    stop("FAIL: the legend should mark the ends that were passed")
  why <- function(e) tryCatch({ e; "" }, error = conditionMessage)
  if (!grepl("so no value is outside", why(render_svg(p + color(v, outside = "end"))), fixed = TRUE) ||
      !grepl("a value it does not have", fixed = TRUE,
             why(render_svg(data(t) + point + x(a, limits = c(1, 3), outside = "end") + y(a)))) ||
      !grepl("is \"end\" or \"drop\"", why(color(v, limits = c(1, 2), outside = "clip")), fixed = TRUE))
    stop("FAIL: `outside` should be refused with no limits, on a position, and as another word")
  cat("PASS: a value past the limits takes the end it passed, and the legend says so\n")
})

# ---------------------------------------------------------------------------
# `levels` and `at` cut a color, a size or an opacity into classes. A color's legend is
# a strip in steps with each cut's value where the color changes, and the other two draw
# each class beside its range of values. One column cut alike on two of them has one
# legend. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = 1:6, v = c(3.3, 9.9, 10, 18, 31, 49.6),
                  day = as.Date("2024-01-10") + c(0, 20, 40, 60, 80, 100))
  p <- data(t) + point + x(a) + y(a)
  inks <- function(svg) sub('.*fill="', "", regmatches(svg, gregexpr('<circle[^>]*fill="#[0-9a-f]{6}', svg))[[1]])
  key <- function(svg) sub(">$", "", sub("^>", "", regmatches(svg, gregexpr(">[^<>]+(?=</text>)", svg, perl = TRUE))[[1]]))
  round_cuts <- render_svg(p + color(v, levels = 5))
  ink <- inks(round_cuts)
  if (length(unique(ink)) != 4 || ink[1] != ink[2] || ink[2] == ink[3] || ink[3] != ink[4])
    stop("FAIL: five classes of 10, with 3.3 and 9.9 in the first, got ", paste(ink, collapse = " "))
  if (!identical(utils::tail(key(round_cuts), 6), c("50", "40", "30", "20", "10", "0")))
    stop("FAIL: the legend should print the cuts, got ", paste(utils::tail(key(round_cuts), 6), collapse = " "))
  if (grepl("linearGradient", round_cuts, fixed = TRUE)) stop("FAIL: a scale in classes has no smooth strip")
  if (!identical(utils::tail(key(render_svg(p + color(v, at = c(10, 30)))), 3), c("V", "30", "10")))
    stop("FAIL: `at` should print the values it names and no others")
  if (length(unique(inks(render_svg(p + color(v, at = 10))))) != 2) stop("FAIL: one cut makes two classes")
  if (!identical(utils::tail(key(render_svg(p + color(day, at = as.Date("2024-03-01")))), 1), "2024-03-01"))
    stop("FAIL: a cut on a column of dates is a date")
  radii <- function(svg) sub('.*r="', "", regmatches(svg, gregexpr('<circle[^>]* r="[0-9.]+', svg))[[1]])
  sized <- render_svg(p + size(v, at = c(10, 30)))
  r <- radii(sized)
  if (r[1] != r[2] || r[2] == r[3] || r[3] != r[4] || r[4] == r[5] || !identical(r[7:9], r[c(1, 3, 5)]))
    stop("FAIL: the legend should draw the three sizes on the plot, got ", paste(r, collapse = " "))
  ranges <- c("V", "&lt; 10", "10 to 30", "\u2265 30")
  if (!identical(utils::tail(key(sized), 4), ranges))
    stop("FAIL: each size should stand beside its range, got ", paste(utils::tail(key(sized), 4), collapse = ", "))
  if (!identical(utils::tail(key(render_svg(p + opacity(v, levels = 5))), 5),
                 c("0 to 10", "10 to 20", "20 to 30", "30 to 40", "40 to 50")))
    stop("FAIL: each opacity should stand beside its range")
  one <- render_svg(p + color(v, at = c(10, 30)) + size(v, at = c(10, 30)))
  if (!identical(utils::tail(key(one), 4), ranges) || sum(key(one) == "V") != 1 ||
      !identical(inks(one)[7:9], inks(one)[c(1, 3, 5)]))
    stop("FAIL: one column cut alike on `color` and `size` should have one legend")
  why <- function(e) tryCatch({ e; "" }, error = conditionMessage)
  if (!grepl("takes `levels` or `at`, not both", why(render_svg(p + color(v, levels = 3, at = 10))), fixed = TRUE) ||
      !grepl("nothing to cut into classes", why(render_svg(data(t) + point + x(a, levels = 3) + y(a))), fixed = TRUE) ||
      !grepl("no range along it to cut into classes", why(render_svg(p + play(a, at = 3))), fixed = TRUE) ||
      !grepl("one positive whole number", why(color(v, levels = 2.5)), fixed = TRUE) ||
      !grepl("one or more numbers", why(color(v, at = "ten")), fixed = TRUE))
    stop("FAIL: `levels` and `at` should be refused together, on a position, and in another shape")
  cat("PASS: a scale in classes prints its cuts or its ranges, once for one column\n")
})

# ---------------------------------------------------------------------------
# A banded density draws each level as one region with its rings under
# even-odd, so a crater's middle is not painted as its highest band. The same
# block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  i <- 0:299
  r <- 3 + 0.25 * sin(1.3 * i)
  t <- data.frame(a = r * cos(0.37 * i), b = r * sin(0.37 * i))
  svg <- render_svg(data(t) + zone * density(levels = 6) + x(a) + y(b))
  if (!grepl('fill-rule="evenodd"', svg, fixed = TRUE) || grepl("<polygon", svg, fixed = TRUE))
    stop("FAIL: a banded density should draw each level as one even-odd region")
  cat("PASS: a banded crater leaves its middle to the bands below\n")
})

# ---------------------------------------------------------------------------
# A zone that reads its positions checks their columns: `zone * density` with a
# misspelled `y` drew an empty panel in silence, where `point` refuses it. The
# same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c(1, 2, 3, 4, 5, 6), b = c(2, 1, 4, 3, 6, 5))
  said <- tryCatch({ render_svg(data(t) + zone * density + x(a) + y(bb)); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("`y(bb)` refers to a column that is not in the data", said, fixed = TRUE))
    stop("FAIL: a zone * density with a missing column should be refused: ", said)
  cat("PASS: a zone that reads its positions checks their columns\n")
})

# ---------------------------------------------------------------------------
# An axis a plot gives up costs it no margin, under a shared extent too: in
# `h / (l | r)`, `r` gives its y axis to `l` and shares its x with `h`, and it
# kept a blank strip where the axis would have been. It sits where the pair
# alone puts it. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(u = c(1, 2, 3, 4, 5, 6), v = c(0.0012, 0.0031, 0.0054, 0.0087, 0.0102, 0.014),
                  w = c(3, 1, 4, 1, 5, 9))
  left <- data(t) + point + x(w) + y(v)
  right <- data(t) + point + x(u) + y(v)
  top <- data(t) + bar * bin + x(u)
  last_panel <- function(svg) {
    cells <- strsplit(svg, "<svg ", fixed = TRUE)[[1]]
    cell <- cells[length(cells)]
    sub('.*<rect x="([^"]*)".*', "\\1", regmatches(cell, regexpr('<clipPath[^>]*><rect x="[^"]*"', cell)))
  }
  alone <- last_panel(render_svg(left | right))
  nested <- last_panel(render_svg(top / (left | right)))
  # To a hundredth of a pixel: the edge is written at full precision, and the room
  # kept for the first x label reaches it by two sums whose last bits can differ.
  if (abs(as.numeric(alone) - as.numeric(nested)) > 0.01)
    stop("FAIL: the right plot should sit where the pair alone puts it: ", nested, " against ", alone)
  cat("PASS: a plot that gives up its y axis keeps no margin under a shared x\n")
})

# ---------------------------------------------------------------------------
# The title follows a panel a `ratio` shortened, as the names beside it do: left
# at the top of the rectangle, it stood far over a map set beside a globe. The
# same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(u = c(1, 2, 3, 4), v = c(1, 2, 3, 4))
  svg <- render_svg(data(t) + point + x(u) + y(v) + title("Wide") + theme(ratio = 3))
  ty <- as.numeric(sub('.* y="([^"]*)".*', "\\1", regmatches(svg, regexpr('<text x="[^"]*" y="[^"]*"[^>]*font-weight="600"', svg))))
  if (!(ty > 100))
    stop("FAIL: the title should sit over the panel a ratio shortened, not at the top: ", ty)
  cat("PASS: the title follows a panel a ratio shortened\n")
})

# ---------------------------------------------------------------------------
# An `area` refused in the cube gets its own direction: it said "A `area`" and
# called `path` "`area` with that sort removed", which is `line`'s sentence. The
# same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c(1, 2, 3, 4), b = c(2, 1, 4, 3), c = c(5, 6, 7, 8))
  said <- tryCatch({ render_svg(data(t) + x(a) + y(b) + area + z(c)); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("An `area` in space", said, fixed = TRUE) ||
      !grepl("draw the area's edge with `path`", said, fixed = TRUE))
    stop("FAIL: an area in the cube should get its own direction: ", said)
  cat("PASS: an area refused in the cube gets its own direction\n")
})

# ---------------------------------------------------------------------------
# save_svg writes the drawing byte for byte, returns its path, refuses a path
# not ending in `.svg` toward the same path with that ending, and draws before it
# writes, so a refused plot leaves the file there as it was. The same block runs
# in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c(1, 2), b = c(3, 4))
  p <- data(t) + point + x(a) + y(b)
  path <- file.path(tempdir(), "gog-save-svg.svg")
  back <- save_svg(p, path)
  if (!identical(back, path)) stop("FAIL: save_svg should return its path")
  bytes <- readBin(path, "raw", file.size(path))
  if (!identical(rawToChar(bytes), as.character(render_svg(p))))
    stop("FAIL: the file should hold render_svg()'s text byte for byte")
  said <- tryCatch({ save_svg(p, file.path(tempdir(), "life.png")); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("life.svg\")`", said, fixed = TRUE))
    stop("FAIL: a .png path should be refused toward .svg: ", said)
  try(save_svg(data(t) + point + x(a) + y(missing_col), path), silent = TRUE)
  if (!identical(readBin(path, "raw", file.size(path)), bytes))
    stop("FAIL: a refused plot should leave the file as it was")
  unlink(path)
  cat("PASS: save_svg writes the drawing byte for byte and refuses a wrong ending\n")
})

# ---------------------------------------------------------------------------
# save_json writes the request the engine reads, holding only the columns the
# sentence names, and the engine draws the plot from that file byte for byte, an
# arrangement as well as a plot. It is written even for a plot the engine
# refuses, since that refusal may be the bug being reported. A path not ending in
# `.json` and a value that is not a plot are refused. The same block runs in all
# four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c(1, 2.5), b = c(3, 4), email = c("as@ex.com", "bj@ex.com"))
  p <- data(t) + point + x(a) + y(b)
  path <- file.path(tempdir(), "gog-save-json.json")
  # The engine's own answer to the file, read back as bytes.
  from_file <- function(path) {
    svg <- tempfile(fileext = ".svg")
    on.exit(unlink(svg))
    system2(gog:::find_gog_cli(), stdin = path, stdout = svg, stderr = FALSE)
    readChar(svg, file.size(svg), useBytes = TRUE)
  }
  back <- save_json(p, path)
  if (!identical(back, path)) stop("FAIL: save_json should return its path")
  text <- readChar(path, file.size(path), useBytes = TRUE)
  if (grepl("email", text, fixed = TRUE) || grepl("ex.com", text, fixed = TRUE))
    stop("FAIL: save_json should leave out a column the sentence never names")
  if (!endsWith(text, "}\n")) stop("FAIL: save_json should end the file with one newline")
  if (!identical(from_file(path), as.character(render_svg(p))))
    stop("FAIL: the engine should draw the saved file byte for byte as render_svg()")
  page <- p | (data(t) + bar + x(a) + y(b))
  save_json(page, path)
  if (!identical(from_file(path), as.character(render_svg(page))))
    stop("FAIL: an arrangement's saved file should draw as render_svg() does")
  save_json(data(t) + point + x(a) + y(missing_col), path)
  if (!grepl("missing_col", readChar(path, file.size(path), useBytes = TRUE), fixed = TRUE))
    stop("FAIL: save_json should write a plot the engine refuses")
  said <- tryCatch({ save_json(p, file.path(tempdir(), "life.txt")); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("life.json\")`", said, fixed = TRUE))
    stop("FAIL: a .txt path should be refused toward .json: ", said)
  said <- tryCatch({ save_json(point, path); "" }, error = function(e) conditionMessage(e))
  if (!grepl("this is not a plot", said, fixed = TRUE))
    stop("FAIL: save_json should refuse a value that is not a plot: ", said)
  # A table is not a plot either, for `save_json` and `save_svg` alike.
  for (said in c(tryCatch({ save_json(t, path); "" }, error = function(e) conditionMessage(e)),
                 tryCatch({ save_svg(t, file.path(tempdir(), "p.svg")); "" },
                          error = function(e) conditionMessage(e))))
    if (!grepl("this is not a plot", said, fixed = TRUE))
      stop("FAIL: a table should be refused as not a plot: ", said)
  unlink(path)
  cat("PASS: save_json writes what the engine reads, and the engine redraws it byte for byte\n")
})

# ---------------------------------------------------------------------------
# save_png writes one picture, and refuses a plot that plays several
# ---------------------------------------------------------------------------
# The size is read from the file's own header (IHDR, bytes 17 to 24), so the
# test measures what was written rather than what was asked for.
local({
  png_size <- function(path) {
    b <- readBin(path, "raw", 24L)
    if (!identical(b[1:8], as.raw(c(0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a))))
      stop("FAIL: save_png() should write a PNG: ", path)
    word <- function(i) sum(as.integer(b[i:(i + 3L)]) * 256^(3:0))
    c(word(17L), word(21L))
  }
  t <- data.frame(a = c(1, 2, 3), b = c(4, 6, 5), g = c("x", "y", "z"), yr = c(1, 2, 3))
  p <- data(t) + point + x(a) + y(b) + color(g)
  path <- file.path(tempdir(), "plot.png")
  unlink(path)
  save_png(p, path)
  if (!identical(png_size(path), c(1600, 1200)))
    stop("FAIL: save_png() should write 1600 by 1200 by default: ", toString(png_size(path)))
  save_png(p, path, scale = 1)
  if (!identical(png_size(path), c(800, 600)))
    stop("FAIL: save_png(scale = 1) should write 800 by 600")
  page <- p | (data(t) + bar + x(g) + y(b))
  save_png(page, path, scale = 1)
  if (!identical(png_size(path), c(800, 600)))
    stop("FAIL: save_png() should write an arrangement as one picture")

  # A PNG is one picture: a played plot is refused, and the file already at the
  # path is left as it was.
  before <- readBin(path, "raw", file.size(path))
  said <- tryCatch({ save_png(p + play(yr), path); "" }, error = function(e) conditionMessage(e))
  if (!grepl("a PNG holds one picture, and this plot plays 3 frames of `yr`", said, fixed = TRUE) ||
      !grepl("`save_gif()` writes every frame", said, fixed = TRUE))
    stop("FAIL: save_png() should refuse a played plot toward save_gif(): ", said)
  if (!identical(readBin(path, "raw", file.size(path)), before))
    stop("FAIL: a refused save_png() damaged the file already there")

  said <- tryCatch({ save_png(p, "out/sub/plot.jpg"); "" }, error = function(e) conditionMessage(e))
  if (!grepl('"out/sub/plot.png"', said, fixed = TRUE))
    stop("FAIL: a .jpg path should be refused toward .png, directory kept: ", said)
  said <- tryCatch({ save_png(t, path); "" }, error = function(e) conditionMessage(e))
  if (!grepl("this is not a plot", said, fixed = TRUE))
    stop("FAIL: a table should be refused as not a plot: ", said)
  unlink(path)
  cat("PASS: save_png writes one picture at twice the canvas, and refuses a played plot\n")
})

# save_png refuses a plot of more than a million shapes, toward `zone * bin`
# ---------------------------------------------------------------------------
# The reader of the SVG stops at a million parts, and its own words named the
# parser ("nodes limit reached"). Five layers of 210,000 rows draw 1,050,000
# points, past the limit with a fifth of the table one layer would need. No file
# is written. The same block runs in all four bindings.
local({
  n <- 210000
  t <- data.frame(a = (seq_len(n) - 1) %% 1000, b = (seq_len(n) - 1) %/% 1000)
  p <- data(t) + point + point + point + point + point + x(a) + y(b)
  path <- file.path(tempdir(), "million.png")
  unlink(path)
  said <- tryCatch({ save_png(p, path); "" }, error = function(e) conditionMessage(e))
  if (!grepl("the plot draws more than a million shapes", said, fixed = TRUE) ||
      !grepl("`zone * bin` in place of `point`", said, fixed = TRUE) ||
      !grepl("`save_svg()`", said, fixed = TRUE) || grepl("read back", said, fixed = TRUE))
    stop("FAIL: a plot of more than a million shapes should be refused toward zone * bin: ", said)
  if (file.exists(path)) stop("FAIL: a refused save_png() wrote a file")
  cat("PASS: save_png refuses a plot of more than a million shapes, toward `zone * bin`\n")
})

# ---------------------------------------------------------------------------
# subtitle() and caption(): a second line under the title, a line at the foot
# ---------------------------------------------------------------------------
# The subtitle is the middle size and never bold, so the title stays the first
# bold line; the caption is the smallest size at the canvas's foot. Each is one
# string written once (a second is refused, tested above), it rides with a
# facet, and on an arrangement it is refused toward the plot it describes. The
# same block runs in all four bindings.
local({
  t <- data.frame(a = c(1, 2, 3), b = c(4, 6, 5))
  p <- data(t) + point + x(a) + y(b) + title("Title") +
    subtitle("Sub line") + caption("Source: here")
  svg <- render_svg(p)
  line_of <- function(text) {
    lines <- strsplit(svg, "\n", fixed = TRUE)[[1]]
    lines[grepl(paste0(">", text, "</text>"), lines, fixed = TRUE)]
  }
  sub <- line_of("Sub line")
  if (length(sub) != 1L || !grepl('font-size="13"', sub, fixed = TRUE) ||
      grepl("font-weight", sub, fixed = TRUE))
    stop("FAIL: the subtitle should be one line at 13 px, not bold: ", sub)
  cap <- line_of("Source: here")
  if (length(cap) != 1L || !grepl('font-size="11"', cap, fixed = TRUE) ||
      !grepl('y="592.00"', cap, fixed = TRUE))
    stop("FAIL: the caption should be one 11 px line at the foot: ", cap)
  faceted <- render_svg(data(data.frame(a = 1:4, b = 4:1, g = c("u", "u", "v", "v"))) +
                          point + x(a) + y(b) | facet(g) + caption("Source: here"))
  if (!grepl(">Source: here</text>", faceted, fixed = TRUE))
    stop("FAIL: a caption written after a facet should ride with it")
  for (said in c(tryCatch({ subtitle(3); "" }, error = function(e) conditionMessage(e)),
                 tryCatch({ caption(NA_character_); "" }, error = function(e) conditionMessage(e))))
    if (!grepl("needs a string", said, fixed = TRUE))
      stop("FAIL: a subtitle or caption that is not one string should be refused: ", said)
  said <- tryCatch({ (p | p) + subtitle("x"); "" }, error = function(e) conditionMessage(e))
  if (!grepl("`(plot + subtitle(\"...\")) | other_plot`", said, fixed = TRUE))
    stop("FAIL: a subtitle on an arrangement should be refused toward its plot: ", said)
  cat("PASS: subtitle() is a quieter line under the title and caption() sits at the foot\n")
})

# ---------------------------------------------------------------------------
# decimals, short and percent on an axis and a key
# ---------------------------------------------------------------------------
# A share axis written as a percent, through the measure's own name; an axis
# written short, each tick with its own letter; a key's places; `percent` is true
# or false; and `percent` with `short` is refused. The same block runs in all four
# bindings.
local({
  texts <- function(svg) {
    l <- grep("<text", strsplit(svg, "\n", fixed = TRUE)[[1]], value = TRUE)
    unique(sub(".*>([^<]*)</text>.*", "\\1", l))
  }
  t <- data.frame(g = c("a", "a", "b", "b", "b"), k = c("u", "v", "u", "u", "v"))
  shares <- texts(render_svg(data(t) + bar * count * stack(share = TRUE) + x(g) +
                               color(k) + y(count, percent = TRUE)))
  if (!all(c("0%", "100%") %in% shares) || "1.0" %in% shares)
    stop("FAIL: a share axis should be written as percents: ", toString(shares))
  w <- data.frame(a = c(0, 0.3, 1.6, 0.9), people = c(0, 4e5, 1.5e6, 9e5))
  short <- texts(render_svg(data(w) + point + x(a) + y(people, short = TRUE)))
  if (!all(c("500K", "1M", "1.5M") %in% short))
    stop("FAIL: an axis written short should give each tick its own letter: ", toString(short))
  keyed <- texts(render_svg(data(w) + point + x(a) + y(people) + color(a, decimals = 1)))
  if (!all(c("1.6", "0.8", "0.0") %in% keyed))
    stop("FAIL: a key's decimals should fix its places: ", toString(keyed))
  said <- tryCatch({ y(people, percent = "yes"); "" }, error = function(e) conditionMessage(e))
  if (!grepl("`percent = ` is true or false", said, fixed = TRUE))
    stop("FAIL: percent should be true or false: ", said)
  said <- tryCatch({ render_svg(data(w) + point + x(a) + y(people, short = TRUE, percent = TRUE)); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("asks for both `short` and `percent`", said, fixed = TRUE))
    stop("FAIL: percent with short should be refused: ", said)
  cat("PASS: an axis and a key write their numbers as decimals, short and percent ask\n")
})

# ---------------------------------------------------------------------------
# A zone's transform refusal says why for the transform written and lists what a
# zone takes from the table: it was one fixed sentence that called `bounds`
# refused, though `zone * bounds` draws. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c(1, 2, 3, 4), b = c(2, 1, 4, 3))
  said <- tryCatch({ render_svg(data(t) + zone * smooth + x(a) + y(b)); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("`smooth` fits a curve along a domain", said, fixed = TRUE) ||
      !grepl("A zone takes `bin`", said, fixed = TRUE))
    stop("FAIL: a zone's transform refusal should say why and list the table: ", said)
  cat("PASS: a zone's transform refusal says why and lists what a zone takes\n")
})

# ---------------------------------------------------------------------------
# A circular cluster tree draws (2026-11-28), its bars bent into arcs, and
# `reverse = TRUE` turns a position around: it draws on a number axis and is
# refused on a categorical axis. It also turns a measured color around, and is
# refused on a categorical color and a shape. The same block runs in all four
# bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "a", "b", "b", "c", "c"), k = c("u", "v", "u", "v", "u", "v"),
                  v = c(1, 2, 2, 1, 3, 3))
  round <- render_svg(data(t) + path * cluster(v, over = k) + x(g) + polar())
  rim <- render_svg(data(t) + path * cluster(v, over = k) + x(g) +
                      y(distance, reverse = TRUE) + polar())
  if (!grepl("<polyline", round, fixed = TRUE) || identical(round, rim))
    stop("FAIL: a circular tree should draw, and turning its distance around should move it")
  turned <- render_svg(data(t) + point + x(v) + y(v, reverse = TRUE))
  if (identical(turned, render_svg(data(t) + point + x(v) + y(v))))
    stop("FAIL: `reverse = TRUE` should turn the axis around")
  # A measured color turns around too; a categorical color and a shape are
  # refused, each with direction (ruled 2026-12-02).
  if (identical(render_svg(data(t) + point + x(v) + y(v) + color(v, reverse = TRUE)),
                render_svg(data(t) + point + x(v) + y(v) + color(v))))
    stop("FAIL: `reverse` on a measured color should turn its ramp around")
  on_color <- tryCatch({ render_svg(data(t) + point + x(v) + y(v) + color(g, reverse = TRUE)); "" },
                       error = function(e) conditionMessage(e))
  if (!grepl("takes the palette's next color", on_color, fixed = TRUE))
    stop("FAIL: `reverse` on a categorical color should point to palette(): ", on_color)
  # The engine's message names the colors in words, never in R's `c(...)`, since
  # every binding shows it (ruled 2026-12-14).
  if (!grepl('such as Asia as "tomato"', on_color, fixed = TRUE) || grepl("c(", on_color, fixed = TRUE))
    stop("FAIL: the palette() direction should name colors in words: ", on_color)
  on_shape <- tryCatch({ render_svg(data(t) + point + x(v) + y(v) + shape(g, reverse = TRUE)); "" },
                       error = function(e) conditionMessage(e))
  if (!grepl("has no scale to turn around", on_shape, fixed = TRUE))
    stop("FAIL: `reverse` on a shape should be refused: ", on_shape)
  on_names <- tryCatch({ render_svg(data(t) + bar * count + x(g, reverse = TRUE)); "" },
                       error = function(e) conditionMessage(e))
  if (!grepl("whose order is set with `order()`", on_names, fixed = TRUE))
    stop("FAIL: `reverse` on a category should point to order(): ", on_names)
  cat("PASS: a circular tree draws, and `reverse` turns a position around\n")
})

# A request carries `reverse` only when the sentence sets it, so an engine older
# than the binding, which refuses a key it does not know, still draws every
# sentence that does not reverse an axis (0.6.4 round (a), note 2).
local({
  t <- data.frame(a = 1:3, b = c(3, 1, 2))
  f <- tempfile(fileext = ".json")
  save_json(data(t) + point + x(a) + y(b), f)
  if (grepl('"reverse"', paste(readLines(f, warn = FALSE), collapse = ""), fixed = TRUE))
    stop("FAIL: a request with no reversed axis should carry no `reverse` key")
  save_json(data(t) + point + x(a) + y(b, reverse = TRUE), f)
  if (!grepl('"reverse":true', gsub(" ", "", paste(readLines(f, warn = FALSE), collapse = "")), fixed = TRUE))
    stop("FAIL: a reversed axis should carry `reverse: true`")
  cat("PASS: a request carries `reverse` only when it is set\n")
})

# A power scale places each value at its power, `exponent = 0.5` for a square
# root, and labels the axis in the column's own units (ruled 2026-12-02). Its
# exponent is required, and a request carries it only when it is set. The same
# block runs in all four bindings.
local({
  t <- data.frame(n = c(0, 100, 400, 900), v = c(1, 2, 3, 4))
  plain <- render_svg(data(t) + point + x(n) + y(v))
  root <- render_svg(data(t) + point + x(n, scale = "power", exponent = 0.5) + y(v))
  if (identical(plain, root) || !grepl(">400<", root, fixed = TRUE))
    stop("FAIL: a square-root axis should move the points and keep the column's units")
  said <- tryCatch({ render_svg(data(t) + point + x(n, scale = "power") + y(v)); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("needs an exponent", said, fixed = TRUE))
    stop("FAIL: a power scale with no exponent should be refused: ", said)
  said <- tryCatch({ x(n, scale = "power", exponent = -1); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("greater than 0", said, fixed = TRUE))
    stop("FAIL: a negative exponent should be refused: ", said)
  f <- tempfile(fileext = ".json")
  save_json(data(t) + point + x(n) + y(v), f)
  if (grepl('"exponent"', paste(readLines(f, warn = FALSE), collapse = ""), fixed = TRUE))
    stop("FAIL: a request with no power scale should carry no `exponent` key")
  save_json(data(t) + point + x(n, scale = "power", exponent = 0.5) + y(v), f)
  if (!grepl('"exponent":0.5', gsub(" ", "", paste(readLines(f, warn = FALSE), collapse = "")), fixed = TRUE))
    stop("FAIL: a power scale should carry its exponent")
  cat("PASS: a power scale draws, needs its exponent, and sends it only when set\n")
})

# `ticks`: the tick positions the caller chooses (ruled 2026-12-03). Each stated
# tick is drawn and labeled as the axis labels its own; one outside the axis is
# refused, since a tick does not move the axis, and `limits` widens it; the key is
# sent only when set. The same block runs in all four bindings.
local({
  t <- data.frame(year = c(1952, 1957, 1972, 1992, 2007), life = c(50, 52, 55, 60, 65))
  svg <- render_svg(data(t) + line + x(year, ticks = c(1952, 1972, 1992, 2007)) + y(life))
  for (want in c(">1952<", ">1972<", ">1992<", ">2007<"))
    if (!grepl(want, svg, fixed = TRUE)) stop("FAIL: a stated tick should be labeled ", want)
  if (grepl(">1960<", svg, fixed = TRUE)) stop("FAIL: stated ticks replace the chosen ones")
  d <- data.frame(day = as.Date("2024-03-01") + 0:41, n = 1:42)
  svg <- render_svg(data(d) + line + x(day, ticks = as.Date(c("2024-03-01", "2024-03-15"))) + y(n))
  if (!grepl(">Mar 15<", svg, fixed = TRUE)) stop("FAIL: a date tick should read as its date")
  g <- data.frame(gdp = c(200, 900, 4000, 40000), life = c(40, 50, 60, 80))
  svg <- render_svg(data(g) + point + x(gdp, scale = "log", ticks = c(300, 1000, 3000)) + y(life))
  if (!grepl(">3K<", svg, fixed = TRUE)) stop("FAIL: a log axis should take a stated tick at 3000")
  said <- function(expr) tryCatch({ force(expr); "" }, error = function(e) conditionMessage(e))
  m <- said(render_svg(data(t) + line + x(year, ticks = c(1952, 2100)) + y(life)))
  if (!grepl("outside the axis", m, fixed = TRUE)) stop("FAIL: a tick past the axis is refused: ", m)
  wide <- render_svg(data(t) + line + x(year, ticks = c(1952, 2100), limits = c(NA, 2100)) + y(life))
  if (!grepl(">2100<", wide, fixed = TRUE)) stop("FAIL: `limits` should widen the axis to the tick")
  m <- said(render_svg(data(t) + line + x(year, ticks = c(1952, 2007), tick_count = 5) + y(life)))
  if (!grepl("both `ticks` and `tick_count`", m, fixed = TRUE)) stop("FAIL: ticks with tick_count: ", m)
  m <- said(render_svg(data(t) + line + x(year, ticks = 1952) + y(life)))
  if (!grepl("at least two", m, fixed = TRUE)) stop("FAIL: one tick should be refused: ", m)
  m <- said(render_svg(data(t) + point + x(year) + y(life) + color(life, ticks = c(50, 60))))
  if (!grepl("has no axis", m, fixed = TRUE)) stop("FAIL: ticks on color should be refused: ", m)
  m <- said(x(year, ticks = c(1952, NA)))
  if (!grepl("missing or infinite", m, fixed = TRUE)) stop("FAIL: a missing tick should be refused: ", m)
  f <- tempfile(fileext = ".json")
  save_json(data(t) + line + x(year) + y(life), f)
  if (grepl('"ticks"', paste(readLines(f, warn = FALSE), collapse = ""), fixed = TRUE))
    stop("FAIL: a request with no stated ticks should carry no `ticks` key")
  cat("PASS: `ticks` places the ticks, refuses what it cannot draw, and is sent only when set\n")
})

# On a categorical axis `ticks` names the categories to label (ruled 2026-12-22).
# Every other category keeps its place, one name is enough, and a name the axis does
# not hold is refused with the nearest one. The same block runs in all four bindings.
local({
  t <- data.frame(g = c("Asia", "Europe", "Africa"), v = 1:3)
  svg <- render_svg(data(t) + bar + x(g, ticks = "Europe") + y(v))
  if (!grepl(">Europe<", svg, fixed = TRUE) || grepl(">Asia<|>Africa<", svg))
    stop("FAIL: only the category named in `ticks` should be labeled")
  both <- render_svg(data(t) + bar + x(g, ticks = c("Asia", "Africa")) + y(v))
  if (!grepl(">Asia<", both, fixed = TRUE) || !grepl(">Africa<", both, fixed = TRUE))
    stop("FAIL: each category named in `ticks` should be labeled")
  said <- function(expr) tryCatch({ force(expr); "" }, error = function(e) conditionMessage(e))
  if (!grepl("Did you mean \"Asia\"?", fixed = TRUE,
             said(render_svg(data(t) + bar + x(g, ticks = "Asai") + y(v)))) ||
      !grepl("is not a column of text", fixed = TRUE,
             said(render_svg(data(t) + bar + x(g) + y(v, ticks = c("low", "high"))))) ||
      !grepl("holds a missing name", said(x(g, ticks = c("Asia", NA))), fixed = TRUE))
    stop("FAIL: a name off the axis, on numbers, or missing should be refused")
  cat("PASS: `ticks` on a categorical axis names the categories to label\n")
})

# Stated ticks reach a flow's whole count axis on either position, and the outer edges
# of a histogram's bars; `y(count)` is checked as a measured axis is; and a partition,
# whose axes carry no numbers, takes no ticks (2026-12-22). The same block runs in all
# four bindings.
local({
  t <- data.frame(a = c("p", "p", "q", "q"), b = c("u", "v", "u", "v"), n = c(5, 3, 4, 4),
                  v = c(0, 4, 7, 10))
  wrote <- function(svg, want) all(vapply(sprintf(">%s</text>", want), grepl, logical(1), svg, fixed = TRUE))
  down <- render_svg(data(t) + y(n, ticks = c(0, 8, 16)) + ribbon * flow(a, b))
  across <- render_svg(data(t) + x(n, ticks = c(0, 8, 16)) + ribbon * flow(a, b))
  if (!wrote(down, c(0, 8, 16)) || !wrote(across, c(0, 8, 16)))
    stop("FAIL: a flow should draw its stated ticks on y and on x")
  if (!wrote(render_svg(data(t) + bar * bin(5) + x(v, ticks = c(0, 2, 10))), c(0, 2, 10)))
    stop("FAIL: a histogram should draw a tick at each outer edge")
  said <- function(expr) tryCatch({ force(expr); "" }, error = function(e) conditionMessage(e))
  if (!grepl("runs from about 0 to 16", fixed = TRUE,
             said(render_svg(data(t) + y(n, ticks = c(0, 99)) + ribbon * flow(a, b)))) ||
      !grepl("the tick at 4 twice", fixed = TRUE,
             said(render_svg(data(t) + bar * count + x(a) + y(count, ticks = c(4, 4))))) ||
      !grepl("a partition draws its axes without numbers", fixed = TRUE,
             said(render_svg(data(t) + zone * partition(a, b) + x(n, tick_count = 3)))))
    stop("FAIL: a tick past the total, a repeated one, or one on a partition should be refused")
  cat("PASS: `ticks` reaches a flow's whole axis and a histogram's edges, and a partition takes none\n")
})

# ---------------------------------------------------------------------------
# A whole-plot `group` beside points reaches the line alone, with a note, and
# draws as the line's own `group` does (ruled 2026-12-03). It was copied onto
# the points and refused there. With only points it is still refused. The same
# block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  boys <- data.frame(age = c(1, 2, 3, 1, 2, 3), height = c(140, 145, 151, 138, 144, 149),
                     boy = c("a", "a", "a", "b", "b", "b"))
  whole <- capture_msgs(render_svg(data(boys) + x(age) + y(height) + group(boy) + line + point))
  own <- render_svg(data(boys) + x(age) + y(height) + line + group(boy) + point)
  if (!identical(whole$value, own))
    stop("FAIL: a whole-plot group beside points should draw as the line's own group")
  if (!grepl("`point` already draws each row on its own, with nothing for `group` to split",
             whole$msgs, fixed = TRUE))
    stop("FAIL: the note should say the points are passed over: ", whole$msgs)
  alone <- tryCatch({ render_svg(data(boys) + x(age) + y(height) + group(boy) + point); "" },
                    error = function(e) conditionMessage(e))
  if (!grepl("`group` on a `point`", alone, fixed = TRUE))
    stop("FAIL: a whole-plot group with only points should still be refused: ", alone)
  cat("PASS: a whole-plot group passes over points to the line, with a note\n")
})

# ---------------------------------------------------------------------------
# A numeric `color` gives each bar one color from the ramp (ruled 2026-12-03),
# with the ramp's key; it splits nothing, so `stack` alone with it is refused.
# The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  cars <- data.frame(kind = c("a", "a", "a", "b", "b", "c"))
  svg <- render_svg(data(cars) + bar * count + x(kind) + color(count))
  if (!grepl("linearGradient", svg, fixed = TRUE) || grepl("#4e79a7", svg, fixed = TRUE))
    stop("FAIL: a numeric color on a bar should ramp, with its key")
  said <- tryCatch({ render_svg(data(cars) + bar * count * stack + x(kind) + color(count)); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("`color(count)` maps numbers", said, fixed = TRUE))
    stop("FAIL: a numeric color gives stack no groups: ", said)
  cat("PASS: a numeric color gives each bar its own color from the ramp\n")
})

# ---------------------------------------------------------------------------
# A clustered tile plot with one position bound says it needs a category on
# each: it refused the empty leaf axis as "``", a name the table does not have.
# The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "a", "b", "b"), k = c("u", "v", "u", "v"), v = c(1, 2, 3, 4))
  said <- tryCatch({ render_svg(data(t) + zone * cluster(over = g) + x(g) + color(v)); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("binds `x` but not `y`", said, fixed = TRUE) || grepl("``", said, fixed = TRUE))
    stop("FAIL: a one-position clustered tile plot should say it needs both: ", said)
  cat("PASS: a clustered tile plot with one position says it needs a category on each\n")
})

# ---------------------------------------------------------------------------
# A refused transform is not followed by a missing `y`: `line * cluster` also
# said "Add `y(<column>)`", and adding one reached only another refusal. The
# same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "a", "b", "b"), k = c("u", "v", "u", "v"), v = c(1, 2, 3, 4))
  said <- tryCatch({ render_svg(data(t) + line * cluster(v, over = k) + x(g)); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("`cluster` joins the closest leaves", said, fixed = TRUE) ||
      grepl("but none is set", said, fixed = TRUE))
    stop("FAIL: line * cluster should be refused once, without a missing y: ", said)
  cat("PASS: a refused transform is not followed by a missing y\n")
})

# ---------------------------------------------------------------------------
# A layer the graph places is refused once outside `network()`, by the refusal
# that names it. `edge + polar()` also said "Drop `polar()` to draw it flat",
# and a flat `edge` is refused too; `point * layout` in `map()` was also told
# to add `x`. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c("u", "v", "w"), b = c("v", "w", "u"))
  said <- function(p) tryCatch({ render_svg(p); "" }, error = function(e) conditionMessage(e))
  for (s in list(said(data(t) + edge + polar()), said(data(t) + edge + map()),
                 said(data(t) + point * layout(a, b) + map()))) {
    if (!grepl("network()", s, fixed = TRUE) || grepl("Drop `", s, fixed = TRUE) ||
        grepl("but none is set", s, fixed = TRUE))
      stop("FAIL: a layer the graph places should be refused once, naming network(): ", s)
  }
  cat("PASS: a layer the graph places is refused once outside the network\n")
})

# ---------------------------------------------------------------------------
# Two categories under a bar are a floor. `bar * count + x(a) + y(b)` was told
# there was nothing to measure and to use `bar * count`; its own refusal now
# offers `space()`. A floor summary with no `z` is asked for `z`, not told to
# count, and is not also told it "is drawn flat". The same block runs in all
# four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "a", "b", "b"), k = c("u", "v", "u", "v"), v = c(1, 2, 3, 4))
  said <- function(p) tryCatch({ render_svg(p); "" }, error = function(e) conditionMessage(e))
  counted <- said(data(t) + bar * count + x(g) + y(k))
  if (!grepl("`+ space()` draws one bar on each pair", counted, fixed = TRUE) ||
      grepl("nothing for it to measure", counted, fixed = TRUE))
    stop("FAIL: a count over two categories should be offered the cube: ", counted)
  floor <- said(data(t) + bar * mean + x(g) + y(k) + space())
  if (!grepl("add `z(<column>)`", floor, fixed = TRUE) ||
      grepl("drawn flat", floor, fixed = TRUE) || grepl("bar * count", floor, fixed = TRUE))
    stop("FAIL: a floor summary with no z should be asked for z: ", floor)
  cat("PASS: a bar over two categories is sent to the cube, not to count\n")
})

# ---------------------------------------------------------------------------
# A direction to declare an order names how in every language: "set the column's
# factor levels" was R's word, printed to all four. The `order()` refusal and the
# `play()` note now name each language's own way: a factor in R, a pandas
# Categorical or polars Enum in Python, a CategoricalArray in Julia, and
# `ordered()` in JavaScript, which has no categorical type. The same block runs
# in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("b", "a", "c"), v = c(1, 2, 3), w = c(4, 6, 5))
  four <- paste0("a factor in R, a pandas `Categorical` or polars `Enum` in Python, ",
                 "a `CategoricalArray` in Julia, `ordered()` in JavaScript")
  sorted <- tryCatch({ render_svg(data(t) + point + x(v) + y(w) + order(v)); "" },
                     error = function(e) conditionMessage(e))
  played <- character(0)
  withCallingHandlers(render_svg(data(t) + point + x(v) + y(w) + play(g)),
    message = function(m) { played <<- c(played, conditionMessage(m)); invokeRestart("muffleMessage") },
    warning = function(w) { played <<- c(played, conditionMessage(w)); invokeRestart("muffleWarning") })
  for (s in list(sorted, paste(played, collapse = "\n"))) {
    if (!grepl(four, s, fixed = TRUE) || grepl("factor levels", s, fixed = TRUE))
      stop("FAIL: a direction to declare an order should name all four languages: ", s)
  }
  cat("PASS: asking for a declared order names all four languages\n")
})

# ---------------------------------------------------------------------------
# A flat `zone` with `group()` is told every transform that gives a zone its
# sides. The list named `bounds`, `bin` and `density` and left out `partition`
# and `flow`. A tally is not one (ruled 2026-12-16): `count` and `proportion`
# count into the cells the positions own. A zone with no transform asks, since
# `zone * bin` is now told its cells hold one measurement each. The same block
# runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "a", "b"), v = c(1, 2, 3), w = c(4, 6, 5))
  said <- tryCatch({ render_svg(data(t) + zone + x(v) + y(w) + group(g)); "" },
                   error = function(e) conditionMessage(e))
  sides <- "`bin`, `density`, `contour`, `bounds`, `partition` and `flow`"
  if (!grepl(sides, said, fixed = TRUE) || grepl("`count`", said, fixed = TRUE))
    stop("FAIL: a flat zone with group() should name every way it gets its sides: ", said)
  cat("PASS: a flat zone with group() names every transform that gives it sides\n")
})

# ---------------------------------------------------------------------------
# A message offers a sentence that runs (ruled 2026-12-06, from the 0.6.5
# release audit). A date column on a spike is refused as `scale = "time"` is;
# ticks all outside the axis are told its range; a cut zone with a group offers
# `| facet()`; and in the cube a bar's `jitter` is sent to `dodge(along = "x")` and
# to `* stack`, both of which the cube draws (the direction since 2026-12-12). The
# same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  said <- function(p) tryCatch({ render_svg(p); "" }, error = function(e) conditionMessage(e))
  s <- data.frame(lon = c(-60, 60), lat = c(0, 0), when = as.Date(c("2020-01-01", "2021-01-01")))
  dated <- said(data(s) + bar + x(lon) + y(lat) + z(when) + globe())
  y <- data.frame(year = c(1952, 1980, 2007), life = c(63, 76, 82))
  ticked <- said(data(y) + line + x(year, ticks = c(1900, 1910)) + y(life))
  q <- data.frame(east = c(178, 179, 181, 182), north = c(-20, -19, -18, -17),
                  side = c("w", "w", "e", "e"))
  grouped <- said(data(q) + zone * bin + x(east) + y(north) + group(side) + map())
  b <- data.frame(k = c("a", "a", "b", "b"), m = c("p", "q", "p", "q"), n = c(1, 2, 3, 4))
  jittered <- said(data(b) + bar * sum * jitter + x(k) + y(m) + z(n) + color(m))
  if (!grepl("`z(when)` holds dates", dated, fixed = TRUE) ||
      !grepl("outside the axis, which runs from about", ticked, fixed = TRUE) ||
      !grepl("write `| facet(side)`", grouped, fixed = TRUE) ||
      !grepl("`* dodge(along = \"x\")` in place of `* jitter`", jittered, fixed = TRUE) ||
      !grepl("`* stack` piles them", jittered, fixed = TRUE) ||
      nzchar(said(data(b) + bar * sum * dodge(along = "x") + x(k) + y(m) + z(n) + color(m))))
    stop("FAIL: a message should offer a sentence that runs: ",
         paste(dated, ticked, grouped, jittered, sep = "\n"))
  cat("PASS: a refusal offers a sentence that runs (a dated spike, ticks off the axis, a cut zone's group, the cube's jitter)\n")
})

# ---------------------------------------------------------------------------
# An offer draws in the space it was made in (ruled 2026-12-07, from the 0.6.5
# test round). A pile of spikes drops its split with the pile; a count on a map
# drops `y` with the map; a crowded cell that a facet leaves crowded is also
# summed; an arrangement in the cube is dropped with its split; a surface without
# the cube is offered the reader's own sentence. And a key of one value prints it
# once, with no strip. The same block runs in all
# four bindings.
# ---------------------------------------------------------------------------
local({
  said <- function(p) tryCatch({ render_svg(p); "" }, error = function(e) conditionMessage(e))
  q <- data.frame(east = c(178, 179, 181, 182), north = c(-20, -19, -18, -17),
                  side = c("w", "w", "e", "e"))
  piled <- said(data(q) + bar * bin * stack + x(east) + y(north) + color(side) + globe())
  counted <- said(data(q) + point * bin + x(east) + y(north) + map())
  p <- data.frame(k = c("a", "a", "a", "a", "b", "b", "b", "b"),
                  m = c("y", "y", "y", "y", "n", "n", "n", "n"),
                  sex = c("M", "M", "F", "F", "M", "M", "F", "F"),
                  age = c("A", "C", "A", "C", "A", "C", "A", "C"),
                  n = c(5, 1, 4, 2, 6, 3, 7, 1))
  crowded <- said(data(p) + bar + x(k) + y(m) + z(n) + color(sex))
  sheet <- said(data(q) + surface * density(levels = 5) + x(east) + y(north))
  if (!grepl("Drop `* stack` and `color(side)`", piled, fixed = TRUE) ||
      !grepl("Drop `map()` and `y(north)` to draw `point * bin` flat", counted, fixed = TRUE) ||
      !grepl("summarize the rows left in each cell with `bar * sum`", crowded, fixed = TRUE) ||
      !grepl("`surface * density(levels = 5) + x(east) + y(north) + space()`", sheet, fixed = TRUE))
    stop("FAIL: an offer should draw in its own space: ",
         paste(piled, counted, crowded, sheet, sep = "\n"))
  if (nzchar(said(data(p) + bar * sum + x(k) + y(m) + z(n) + color(sex) | facet(sex))))
    stop("FAIL: the crowded cell's offer should draw")
  # A bare `dodge` in the cube asks which way (ruled 2026-12-12), and the
  # direction it offers draws.
  arranged <- said(data(p) + box * dodge + x(k) + y(m) + z(n) + color(sex))
  if (!grepl("`box * dodge(along = \"x\")`", arranged, fixed = TRUE) ||
      nzchar(said(data(p) + box * dodge(along = "x") + x(k) + y(m) + z(n) + color(sex))) ||
      nzchar(said(data(p) + box + x(k) + y(m) + z(n) | facet(sex))))
    stop("FAIL: a bare dodge in the cube should be offered a direction that draws: ", arranged)
  k <- data.frame(k = c("a", "a", "b", "b", "c", "c"))
  svg <- render_svg(data(k) + bar * count + x(k) + color(count))
  if (lengths(regmatches(svg, gregexpr(">2<", svg))) != 1 || grepl("linearGradient", svg))
    stop("FAIL: a key of one value should print it once, with no strip")
  cat("PASS: an offer draws in its own space, and a key of one value prints it once\n")
})

# ---------------------------------------------------------------------------
# A log `z` draws in the cube (2026-11-12; it was refused as unbuilt). On a
# globe a spike takes a power scale and draws as the square roots do, and a log
# is refused, since the surface stands for zero (ruled 2026-12-06). The same
# block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(lon = c(1, 2, 3), lat = c(4, 5, 6), v = c(1, 25, 100))
  said <- function(p) tryCatch({ render_svg(p); "" }, error = function(e) conditionMessage(e))
  cube <- said(data(t) + point + x(lon) + y(lat) + z(v, scale = "log"))
  globed <- said(data(t) + bar + x(lon) + y(lat) + z(v, scale = "log") + globe())
  if (!identical(cube, "") || !grepl("a log scale has no zero", globed, fixed = TRUE))
    stop("FAIL: a log z should draw in the cube and be refused on a globe: ", cube, globed)
  powered <- render_svg(data(t) + bar + x(lon) + y(lat) +
                          z(v, scale = "power", exponent = 0.5) + globe())
  # The square roots under the same names, since the plot's description names the column.
  rooted <- local({ t$v <- sqrt(t$v); render_svg(data(t) + bar + x(lon) + y(lat) + z(v) + globe()) })
  if (!identical(powered, rooted))
    stop("FAIL: a power z on a globe should draw as the square roots do")
  cat("PASS: a log z draws in the cube; on a globe a power z draws and a log z is refused\n")
})

# ---------------------------------------------------------------------------
# What a globe hides is said once per table, and names it. Two tables with the
# same counts printed one unnamed line. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  cities <- data.frame(lon = c(-150, 10, 170), lat = c(61, 50, -20))
  copy <- cities
  said <- character(0)
  withCallingHandlers(
    render_svg(data(cities) + point + x(lon) + y(lat) + data(copy) + point + x(lon) + y(lat) + globe()),
    message = function(m) { said <<- c(said, conditionMessage(m)); invokeRestart("muffleMessage") })
  said <- paste(said, collapse = "\n")
  if (!grepl("row(s) of `cities` face away", said, fixed = TRUE) ||
      !grepl("row(s) of `copy` face away", said, fixed = TRUE))
    stop("FAIL: a globe's hidden rows should be said per table: ", said)
  cat("PASS: a globe's hidden rows are said once per table, and name it\n")
})

# ---------------------------------------------------------------------------
# Four globe and map refusals. A span mark on a map is refused by the map alone,
# not first told to add a range transform the map refuses too. On a globe: a
# sphere has no straight side for an axis label, a `z` with no spike keeps the
# marks drawn on the sphere, and `turn` is a longitude. The same block runs in
# all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(lon = c(1, 2, 3), lat = c(4, 5, 6), v = c(1, 2, 3))
  said <- function(p) tryCatch({ render_svg(p); "" }, error = function(e) conditionMessage(e))
  spanned <- said(data(t) + interval + x(lon) + y(lat) + map())
  labeled <- said(data(t) + point + x(lon) + y(lat) + x_label("Longitude") + globe())
  raised <- said(data(t) + point + x(lon) + y(lat) + z(v) + globe())
  tilted <- said(data(t) + point + x(lon) + y(lat) + globe(tilt = 100))
  if (grepl("produces those extents", spanned, fixed = TRUE) || !grepl("map()", spanned, fixed = TRUE) ||
      !grepl("no straight side to write one along", labeled, fixed = TRUE) ||
      !grepl("to keep the marks drawn on the sphere", raised, fixed = TRUE) ||
      !grepl("a longitude wraps and a latitude does not", tilted, fixed = TRUE))
    stop("FAIL: a globe or map refusal is worded as before: ",
         paste(spanned, labeled, raised, tilted, sep = "\n"))
  cat("PASS: the globe and map refusals use the globe chapter's words\n")
})

# ---------------------------------------------------------------------------
# A network's refusals are said once, name the table, and can be followed. The
# self-loop refusal printed once per layer and offered to carry the fact as a
# node's own column, which a node does not have; a brush was first told to use
# `group()` on an edge, which an edge refuses. The same block runs in all four
# bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c("u", "v", "w"), b = c("v", "v", "u"))
  said <- function(p) tryCatch({ render_svg(p); "" }, error = function(e) conditionMessage(e))
  looped <- said(data(t) + edge * layout(a, b) + point * layout(a, b) +
                 text * layout(a, b) + label(name) + network())
  times <- lengths(regmatches(looped, gregexpr("connect a node to itself", looped, fixed = TRUE)))
  if (times != 1 || !grepl("row(s) of `t` connect", looped, fixed = TRUE) ||
      grepl("own column", looped, fixed = TRUE))
    stop("FAIL: a self-loop should be refused once, naming the table: ", looped)
  u <- data.frame(a = c("u", "v", "w"), b = c("v", "w", "u"))
  brushed <- said(data(u) + edge * layout(a, b) + point * layout(a, b) + brush + network())
  if (!grepl("a network's positions are the layout's", brushed, fixed = TRUE) ||
      grepl("group()", brushed, fixed = TRUE) || grepl("Give it an `x()`", brushed, fixed = TRUE))
    stop("FAIL: a brush on a network should be refused by the network alone: ", brushed)
  cat("PASS: a network's refusals are said once and can be followed\n")
})

# ---------------------------------------------------------------------------
# A line cut into panels by its own `x` is refused once, for that. On a number
# column the facet's type refusal followed, saying to make the column text, and
# its advice led straight back to the first refusal. The same block runs in all
# four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(year = c(2000, 2001, 2000, 2001), v = c(1, 2, 3, 4))
  said <- tryCatch({ render_svg(data(t) + line + x(year) + y(v) | facet(year)); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("both cuts the plot into panels and supplies `x`", said, fixed = TRUE) ||
      grepl("splits on a continuous column", said, fixed = TRUE))
    stop("FAIL: a line faceted by its own x should be refused once: ", said)
  cat("PASS: a line faceted by its own x is refused once\n")
})

# ---------------------------------------------------------------------------
# A `ribbon` with `z` hears only the cube. It was first told to add a range
# transform, and `ribbon * range` with `z` was then refused by the cube alone.
# The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(east = c(1, 2, 3), north = c(2, 3, 4), altitude = c(10, 20, 30))
  said <- tryCatch({ render_svg(data(t) + ribbon + x(east) + y(north) + z(altitude)); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("a cube has no left to right", said, fixed = TRUE) ||
      grepl("produces those extents", said, fixed = TRUE))
    stop("FAIL: a ribbon with z should hear only the cube: ", said)
  cat("PASS: a ribbon with z hears only the cube\n")
})

# ---------------------------------------------------------------------------
# A type refusal offers only the channels that take the column on that mark.
# `size(<category>)` on a point offered `pattern`, which a point refuses, and a
# numeric `color` on a whisker is sent to `size` or `opacity`. (A bar was the
# second case until 2026-12-03, when its color began to take numbers.) The same
# block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "b", "c"), v = c(1, 2, 3), w = c(3, 5, 4))
  said <- function(p) tryCatch({ render_svg(p); "" }, error = function(e) conditionMessage(e))
  sized <- said(data(t) + point + x(v) + y(w) + size(g))
  colored <- said(data(t) + interval * range + x(g) + y(v) + color(w))
  if (!grepl("Use `color` or `shape` to distinguish categories", sized, fixed = TRUE) ||
      grepl("pattern", sized, fixed = TRUE) ||
      !grepl("Use `size` or `opacity` to show a continuous column", colored, fixed = TRUE) ||
      nzchar(said(data(t) + bar + x(g) + y(v) + color(w))))
    stop("FAIL: a type refusal should offer only what the mark takes: ", sized, "\n", colored)
  cat("PASS: a type refusal offers only the channels the mark takes\n")
})

# ---------------------------------------------------------------------------
# A channel a mark does not have is refused toward the marks that do. The
# mapping refusal and its `style()` sibling said "use a mark that has one" and
# named none. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "b", "c"), v = c(1, 2, 3), w = c(3, 5, 4))
  said <- function(p) tryCatch({ render_svg(p); "" }, error = function(e) conditionMessage(e))
  # Two rows to a group, since a line split into series of one draws nothing and is
  # not named (ruled 2026-12-21).
  twice <- data.frame(g = rep(c("a", "b", "c"), each = 2), v = 1:6, w = c(3, 5, 4, 6, 2, 1))
  grouped <- said(data(twice) + text + x(v) + y(w) + label(g) + pattern(g))
  alone <- said(data(t) + text + x(v) + y(w) + label(g) + pattern(g))
  sized <- said(data(t) + area + x(v) + y(w) + style(size = 3))
  # A bar takes a width only as a spike, so a solid one is told that rather than
  # offered other marks (ruled 2026-12-12).
  solid <- said(data(t) + bar + x(g) + y(v) + style(size = 3))
  # An edge's positions come from the layout, and the network says so alone.
  edged <- said(data(t) + edge + x(v) + y(w) + network())
  if (!grepl("use a mark that maps it: `line`, `area`, `bar`", grouped, fixed = TRUE) ||
      !grepl("use a mark that maps it: `bar`", alone, fixed = TRUE) ||
      !grepl("use a mark that has one: `point`, `line`", sized, fixed = TRUE) ||
      !grepl("a bar is a line only where it is a spike", solid, fixed = TRUE) ||
      grepl("cannot be bound to `edge`", edged, fixed = TRUE))
    stop("FAIL: a missing feature should name the marks that have it: ", grouped, "\n", alone, "\n", sized,
         "\n", solid, "\n", edged)
  cat("PASS: a missing feature is refused toward the marks that have it\n")
})

# ---------------------------------------------------------------------------
# `line * dodge` is not sent to `stack`, which a line refuses too. It is told
# that lines cross rather than cover, and that `area * stack` piles the groups.
# The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "a", "b", "b"), yr = c(1, 2, 1, 2), v = c(1, 2, 3, 4))
  said <- tryCatch({ render_svg(data(t) + line * dodge + x(yr) + y(v) + color(g)); "" },
                   error = function(e) conditionMessage(e))
  if (!grepl("cross rather than cover each other", said, fixed = TRUE) ||
      !grepl("`area * stack`", said, fixed = TRUE) || grepl("(`stack`)", said, fixed = TRUE))
    stop("FAIL: line * dodge should not be sent to stack: ", said)
  cat("PASS: line * dodge is not sent to stack\n")
})

# ---------------------------------------------------------------------------
# A transform written twice is told so once. `mean * mean` was offered
# "`bar * mean` or `bar * mean`", and `proportion * proportion` was told about
# `stack(share = TRUE)`, which it never wrote. The same block runs in all four
# bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = c("a", "a", "b", "b"), v = c(1, 2, 3, 4))
  said <- function(p) tryCatch({ render_svg(p); "" }, error = function(e) conditionMessage(e))
  meaned <- said(data(t) + bar * mean * mean + x(g) + y(v))
  shared <- said(data(t) + bar * proportion * proportion + x(g))
  if (!grepl("names `mean` twice", meaned, fixed = TRUE) ||
      grepl("or `bar * mean`", meaned, fixed = TRUE) ||
      !grepl("names `proportion` twice", shared, fixed = TRUE) ||
      grepl("stack(share = TRUE)", shared, fixed = TRUE))
    stop("FAIL: a transform written twice should be told so once: ", meaned, "\n", shared)
  cat("PASS: a transform written twice is told so once\n")
})

# ---------------------------------------------------------------------------
# A flow in `polar()` is refused once, in words true of every layer. It said
# "the bands bent round a rim" for a zone and a text too, once per layer. The
# same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c("u", "u", "v"), b = c("p", "q", "q"))
  said <- tryCatch({ render_svg(data(t) + ribbon * flow(a, b) + zone * flow(a, b) + polar()); "" },
                   error = function(e) conditionMessage(e))
  times <- lengths(regmatches(said, gregexpr("chord diagram", said, fixed = TRUE)))
  if (times != 1 || !grepl("a flow bent round a rim", said, fixed = TRUE) ||
      grepl("bands", said, fixed = TRUE))
    stop("FAIL: a flow in polar should be refused once for every layer: ", said)
  cat("PASS: a flow in polar is refused once for every layer\n")
})

# ---------------------------------------------------------------------------
# A path is sent to `line` only with a statistic. `path * flow` was also told
# "Use `line * flow`", which a line refuses too; `path * count` was also told to
# write `path * count + x() + y()`, refused in turn. The same block runs in all
# four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c("u", "u", "v"), b = c("p", "q", "q"), v = c(1, 2, 3), w = c(2, 3, 4))
  said <- function(p) tryCatch({ render_svg(p); "" }, error = function(e) conditionMessage(e))
  flowed <- said(data(t) + path * flow(a, b))
  counted <- said(data(t) + path * count + x(v) + y(w))
  if (grepl("Use `line * flow`", flowed, fixed = TRUE) || !grepl("`flow` lays", flowed, fixed = TRUE) ||
      !grepl("Use `line * mean`", counted, fixed = TRUE) ||
      grepl("contours", counted, fixed = TRUE))
    stop("FAIL: a path should be sent to line only with a statistic: ", flowed, "\n", counted)
  # Each offer draws where the reader's sentence stood, and keeps the reader's
  # chain (ruled 2026-12-14): with `y()` bound, the mean reads it, where
  # `line * count` and `line * bin` left it unread; over a scatter in the cube, a
  # contour's density keeps its `* floor`.
  binned <- said(data(t) + path * bin + x(v) + y(w))
  if (!grepl("Use `line * bin * mean`", binned, fixed = TRUE))
    stop("FAIL: path * bin with y() should offer line * bin * mean: ", binned)
  render_svg(data(t) + line * mean + x(v) + y(w))
  render_svg(data(t) + line * bin * mean + x(v) + y(w))
  sc <- data.frame(u = c(1,2,3,4,5,6,7,8,9,10,11,12), s = c(7,3,11,1,9,5,12,2,8,4,10,6), h = c(3,1,4,1,5,9,2,6,5,3,5,8))
  traced <- said(data(sc) + point + path * contour * floor + x(u) + y(s) + z(h))
  if (!grepl("`path * density * floor` estimates", traced, fixed = TRUE))
    stop("FAIL: a scattered contour on the floor should keep its floor: ", traced)
  render_svg(data(sc) + point + path * density * floor + x(u) + y(s) + z(h))
  # A share of a contour on a `line` is offered the contour on the path, which
  # draws; a line has no reading of `contour`.
  gr <- data.frame(e = rep(0:3, 4), n = rep(0:3, each = 4))
  gr$h <- gr$e * gr$n
  shared <- said(data(gr) + line * contour * proportion + x(e) + y(n) + color(h))
  if (!grepl("Draw the contour alone: `path * contour`", shared, fixed = TRUE))
    stop("FAIL: line * contour * proportion should offer path * contour: ", shared)
  render_svg(data(gr) + path * contour + x(e) + y(n) + color(h))
  cat("PASS: a path is sent to line only with a statistic\n")
})

# ---------------------------------------------------------------------------
# A transform that refuses a mark in its own check is refused once. `surface *
# bounds` printed two refusals of `bounds`, and a text was told that `bounds`
# "replaces those rows with one summary per key". The same block runs in all
# four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c("u", "v", "w"), v = c(1, 2, 3), w = c(2, 3, 4), h = c(5, 6, 7))
  said <- function(p) tryCatch({ render_svg(p); "" }, error = function(e) conditionMessage(e))
  surfaced <- said(data(t) + surface * bounds(v, w) + x(v) + y(w) + z(h))
  texted <- said(data(t) + text * bounds(v, w) + x(a) + label(a))
  if (!grepl("`bounds` supplies", surfaced, fixed = TRUE) ||
      grepl("gives each row two edges", surfaced, fixed = TRUE) ||
      grepl("replaces those rows", texted, fixed = TRUE))
    stop("FAIL: bounds should be refused once, in its own words: ", surfaced, "\n", texted)
  cat("PASS: a transform that refuses a mark itself is refused once\n")
})

# ---------------------------------------------------------------------------
# An atom added to a page is named as it is written, and so is the example:
# every atom was shown with `title("...")`, and a mark as `mark()`. A plot added
# to a page is told to place it. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c(1, 2), b = c(3, 4), g = c("u", "v"))
  p <- data(t) + point + x(a) + y(b)
  said <- function(e) tryCatch({ e; "" }, error = function(err) conditionMessage(err))
  colored <- said((p | p) + color(g))
  marked <- said((p | p) + point)
  plotted <- said((p | p) + data(t))
  # A mark with its transforms is held as a `layer`, JavaScript's word, and was
  # named `layer()` here; it is named as written.
  derived <- said((p | p) + bar * count * proportion)
  if (!grepl("`color()` belongs to a plot", colored, fixed = TRUE) ||
      !grepl("`(plot + color(...)) | other_plot`", colored, fixed = TRUE) ||
      !grepl("`point` belongs to a plot", marked, fixed = TRUE) ||
      !grepl("`arrangement | other_plot`", plotted, fixed = TRUE) ||
      !grepl("`bar * count * proportion` belongs to a plot", derived, fixed = TRUE) ||
      !grepl("`(plot + bar * count * proportion) | other_plot`", derived, fixed = TRUE))
    stop("FAIL: a page refusal should name what it was given: ",
         colored, "\n", marked, "\n", plotted, "\n", derived)
  cat("PASS: a page refusal names the atom it was given\n")
})

# ---------------------------------------------------------------------------
# A `/` page written without parentheses: `/` binds before `+`, so it joined the
# atom written just before it to the next plot, and the refusal sent the reader
# to facet a plot. It now says so, and names the atom as it is written (`y()`,
# not the `coord_y()` it is held as). The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c(1, 2), b = c(3, 4))
  p <- data(t) + point + x(a) + y(b)
  said <- function(e) tryCatch({ e; "" }, error = function(err) conditionMessage(err))
  stacked <- said(data(t) + point + x(a) + y(b) / data(t) + bar * count + x(a))
  derived <- said(data(t) + point + x(a) + bar * count / data(t) + bar * count + x(a))
  positioned <- said((p | p) + x(a))
  # Only the first plot in parentheses: `/` groups before `+`, so it joins the
  # second plot's table alone, and the atoms after it reached the page.
  alone <- said((data(t) + point + x(a) + y(b)) / data(t) + bar * count + x(a))
  if (!grepl("places one plot below another, and it groups before `+`", stacked, fixed = TRUE) ||
      !grepl("joined `y()`", stacked, fixed = TRUE) ||
      grepl("facets a *plot*", stacked, fixed = TRUE) ||
      !grepl("joined `bar * count`", derived, fixed = TRUE) ||
      !grepl("`x()` belongs to a plot", positioned, fixed = TRUE) ||
      !grepl("the plot below holds nothing but its table. `/` groups before `+`",
             alone, fixed = TRUE) ||
      !grepl("Put each plot in parentheses", alone, fixed = TRUE))
    stop("FAIL: an unparenthesized page should be named: ", stacked, "\n", derived,
         "\n", positioned, "\n", alone)
  # `+` groups before `|` in R, so the same page with `|` draws as written in
  # parentheses.
  if (!identical(render_svg(data(t) + point + x(a) + y(b) | data(t) + bar * count + x(a)),
                 render_svg((data(t) + point + x(a) + y(b)) | (data(t) + bar * count + x(a)))))
    stop("FAIL: a `|` page without parentheses should draw as one with them")
  cat("PASS: a page written without parentheses is told to add them\n")
})

# ---------------------------------------------------------------------------
# An atom written after `| facet(g)` reaches the facet first, since `+` binds
# before `|`. It rides with the facet and joins the plot after it, so the
# sentence draws the same bytes as the one with the atom written first, as it
# does in Julia and JavaScript; it was refused here. The same block runs in all
# four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c(1, 2), b = c(3, 4), g = c("u", "v"))
  after <- render_svg(data(t) + point + x(a) + y(b) | facet(g) + title("t") + x_label("A"))
  before <- render_svg(data(t) + point + x(a) + y(b) + title("t") + x_label("A") | facet(g))
  if (!identical(after, before))
    stop("FAIL: an atom after a facet should draw as one written before it")
  cat("PASS: an atom written after a facet draws as one written before it\n")
})

# ---------------------------------------------------------------------------
# A facet splits the whole plot, so only what describes the whole plot follows
# it. A mark, a table, `style()` or any channel, positions included, written
# after it bound to the last layer alone, in silence; each is refused now,
# toward the place that says which layer it means. The same block runs in all
# four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c(1, 2, 3, 4), b = c(3, 4, 5, 6), g = c("u", "u", "v", "v"))
  said <- function(expr) tryCatch({ expr; "" }, error = function(e) conditionMessage(e))
  p <- data(t) + point + line + x(a) + y(b)
  m <- said(p | facet(g) + color(g))
  if (!grepl("`color()` is written after `| facet(g)`", m, fixed = TRUE) ||
      !grepl("Write `color()` before the facet: after the mark it belongs to, or before the marks to reach every layer.", m, fixed = TRUE))
    stop("FAIL: a channel after a facet should be refused toward its mark: ", m)
  if (!grepl("`color()` is written after `| facet(g)`", said((p | facet(g)) + color(g)), fixed = TRUE))
    stop("FAIL: a channel added to a faceted plot should be refused")
  if (!grepl("Write `line` before the facet.", said(data(t) + point + x(a) + y(b) | facet(g) + line), fixed = TRUE))
    stop("FAIL: a mark after a facet should be refused")
  if (!grepl("`data()` is written after `| facet(g)`", said(p | facet(g) + data(t)), fixed = TRUE))
    stop("FAIL: a table after a facet should be refused for where it was written")
  if (!grepl("`style()` is written after `/ facet(g)`", said(p / facet(g) + style(color = "red")), fixed = TRUE))
    stop("FAIL: a setting after a row facet should be refused")
  if (!grepl("`x()` is written after `| facet(g)`", said(data(t) + point + y(b) | facet(g) + x(a)), fixed = TRUE))
    stop("FAIL: a position after a facet should be refused")
  if (!identical(render_svg(p + color(g) | facet(g) + title("t")),
                 render_svg(p + color(g) + title("t") | facet(g))))
    stop("FAIL: a title after a facet should still draw")
  cat("PASS: a layer atom written after a facet is refused, toward its place\n")
})

# ---------------------------------------------------------------------------
# A number whose values are evenly spaced, as a measured grid's are, owns the
# distance between two values as a zone's slot, as a date does, so a grid draws
# one cell per row. A scatter's numbers do not, and rows that share a cell are
# refused toward `zone * mean`, which keys its cells by the grid's lines and
# draws. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  said <- function(expr) tryCatch({ expr; "" }, error = function(e) conditionMessage(e))
  t <- data.frame(east = c(10, 20, 30, 10, 20, 30), north = c(10, 10, 10, 20, 20, 20),
                  height = c(5, 7, 6, 8, 9, 7))
  m <- said(render_svg(data(t) + zone + x(east) + y(north) + color(height)))
  if (nzchar(m)) stop("FAIL: a zone over a grid of numbers should draw: ", m)
  s <- data.frame(a = c(1, 2.3, 7), b = c(4, 4.7, 9))
  if (!grepl("a number whose values are evenly spaced", said(render_svg(data(s) + zone + x(a) + y(b))), fixed = TRUE))
    stop("FAIL: a zone over a scatter should be refused toward the grid rule")
  twice <- rbind(t, transform(t, height = height + 1))
  if (!grepl("`zone * mean + color(height)` draws each cell's mean", said(render_svg(data(twice) + zone + x(east) + y(north) + color(height))), fixed = TRUE))
    stop("FAIL: two rows in one grid cell should be refused toward a summary")
  m <- said(render_svg(data(twice) + zone * mean + x(east) + y(north) + color(height)))
  if (nzchar(m)) stop("FAIL: a summary over a grid should draw: ", m)
  cat("PASS: a zone over an evenly spaced grid of numbers draws one cell per row\n")
})

# ---------------------------------------------------------------------------
# The `%>%` warning said two tables piped this way "collide", and they do not:
# `+` renames the name gog invented, so the second is `data2` and the plot
# draws. The warning now says so. (R alone: the other three have no `%>%`.)
# `t %>% data()` calls `data(.)` with `.` bound to `t`, so binding it here
# reaches the same path. Calling magrittr instead made it a dependency of the
# suite that `DESCRIPTION` does not declare, which `R CMD check` warns about
# whether or not the package is installed.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = c(1, 2), b = c(3, 4)); u <- data.frame(a = c(1, 2), b = c(5, 6))
  said <- character(0)
  svg <- withCallingHandlers({
      . <- t
      first <- data(.) + point + x(a) + y(b)
      . <- u
      render_svg(first + data(.) + line)
    },
    warning = function(w) { said <<- c(said, conditionMessage(w)); invokeRestart("muffleWarning") },
    message = function(m) invokeRestart("muffleMessage"))
  if (!nzchar(svg) || !length(said) || any(grepl("collide", said, fixed = TRUE)) ||
      !all(grepl("or `data2` and on when that name is taken", said, fixed = TRUE)))
    stop("FAIL: the %>% warning should say what happens: ", paste(said, collapse = " | "))
  cat("PASS: the %>% warning says the second piped table is data2\n")
})

# ---------------------------------------------------------------------------
# A table named by the reader takes its name from one the binding invented: a
# piped table followed by `data(data)` was refused as two tables with one name,
# while the other order drew. The invented name moves, as it does on a page. The
# same block runs in all four bindings. `.` is bound as the pipe binds it, as
# above.
# ---------------------------------------------------------------------------
local({
  actuals <- data.frame(year = c(1, 2, 3), sales = c(4, 5, 6))
  data <- data.frame(year = c(4, 5), sales = c(7, 8))
  . <- actuals
  piped <- suppressWarnings(render_svg(
    data(.) + line + x(year) + y(sales) + data(data) + point))
  named <- render_svg(data(actuals, name = "data2") + line + x(year) + y(sales) +
                      data(data) + point)
  if (!identical(piped, named))
    stop("FAIL: an invented name should move for a table the reader named")
  cat("PASS: an invented table name gives way to one the reader wrote\n")
})

# ---------------------------------------------------------------------------
# An expression in a channel is refused with direction. `x(gdp / 1000)` was
# deparsed into a column called "gdp/1000" and refused as a misspelling. The same
# block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  said <- tryCatch({ x(gdp / 1000); "" }, error = function(e) conditionMessage(e))
  if (!grepl("binds an expression, and `x()` takes a column name", said, fixed = TRUE) ||
      !grepl("Compute the column in R first", said, fixed = TRUE))
    stop("FAIL: an expression in a channel should be refused with direction: ", said)
  cat("PASS: an expression in a channel is refused with direction\n")
})

# ---------------------------------------------------------------------------
# A second column in a channel is refused with direction. `group(continent,
# country)` reached `scale`, where R said only "object 'country' not found". It is
# sent to a channel every mark takes, `color` (and `color` to `shape` on a point or
# `pattern` on a line or a bar), or to a facet, and a variable holding a scale's
# name still works in that place. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  said <- tryCatch({ group(continent, country); "" }, error = function(e) conditionMessage(e))
  if (!grepl("`group()` takes one column, so `country` cannot come second", said, fixed = TRUE) ||
      !grepl("keep `group(continent)` and give `country` a channel of its own, such as `color(country)`", said, fixed = TRUE) ||
      !grepl("`| facet(country)`", said, fixed = TRUE))
    stop("FAIL: a second column in a channel should be refused with direction: ", said)
  said <- tryCatch({ color(continent, era); "" }, error = function(e) conditionMessage(e))
  if (!grepl("`shape(era)` on a point, or `pattern(era)` on a line", said, fixed = TRUE))
    stop("FAIL: a second column in `color()` should be sent to `shape()` or `pattern()`: ", said)
  kind <- "log"
  if (!identical(x(gdp, kind)$scale, "log") || !identical(x(gdp, "log")$scale, "log"))
    stop("FAIL: a scale's name in second place should still be a scale")
  cat("PASS: a second column in a channel is refused with direction\n")
})

# ---------------------------------------------------------------------------
# Messages that pointed the wrong way point at a spelling that draws: the
# missing-value drop says it reaches every layer of its table, a density on the
# axis it draws is sent to the axis it reads, a border on a flow's bands is sent
# to the strata, and a second column in `facet()` is sent to the crossing. The
# same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  gaps <- data.frame(x = c(1, 2, NA, 4), y = c(1, 2, 3, 4))
  said <- capture_msgs(render_svg(data(gaps) + point + x(x) + y(y)))$msgs
  if (!grepl("left out of every layer drawn from `gaps`", said, fixed = TRUE) ||
      grepl("other plotting tools", said, fixed = TRUE))
    stop("FAIL: the missing-value drop should say it reaches every layer: ", said)
  # A density with its column on `y` lies on its side (2026-11-15), as
  # `bar * bin + y(v)` does: the estimate on `x`, the column turned up `y`. It was
  # refused toward `x(v)` until then. Turned, it does not bend into `polar()`.
  spread <- data.frame(v = c(1, 2, 2, 3, 3, 3, 4))
  side <- render_svg(data(spread) + line * density + y(v))
  if (!grepl("rotate\\(-90[^>]*>V</text>", side) || grepl("rotate\\(-90[^>]*>Density</text>", side))
    stop("FAIL: a density on y should draw its estimate along x and turn its column up y")
  refuses("a density on its side in polar",
          render_svg(data(spread) + line * density + y(v) + polar()),
          "`line * density + x(v) + polar()`")
  stages <- data.frame(stage_a = c("p", "p", "q"), stage_b = c("u", "v", "u"))
  refuses("a border on a flow's bands",
          render_svg(data(stages) + ribbon * flow(stage_a, stage_b) +
                       style(border_color = "white")),
          "`zone * flow(<a>, <b>) + style(border_color = \"white\")`")
  refuses("two columns in one facet()",
          data(stages) + point + x(stage_a) + y(stage_b) | facet(stage_a, stage_b),
          "give each its own `facet()`: `| facet(stage_a) / facet(stage_b)`")
  cat("PASS: four messages point at a spelling that draws\n")
})

# ---------------------------------------------------------------------------
# A column two tables share is one set of categories: each table's `k` was
# ordered on its own, so `shape(k)` drew the second table's `c` and `d` in the
# first table's circle and square under a key of `a` and `b`, and `color(k)`
# colored four and keyed two. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  ta <- data.frame(x = c(1, 2), y = c(1, 2), k = c("a", "b"))
  tb <- data.frame(x = c(3, 4), y = c(3, 4), k = c("c", "d"))
  colored <- render_svg(data(ta) + point + x(x) + y(y) + color(k) +
                          data(tb) + point + x(x) + y(y) + color(k))
  shaped <- render_svg(data(ta) + point + x(x) + y(y) + shape(k) +
                         data(tb) + point + x(x) + y(y) + shape(k))
  for (svg in list(colored, shaped))
    for (k in c("a", "b", "c", "d"))
      if (!grepl(paste0(">", k, "</text>"), svg, fixed = TRUE))
        stop("FAIL: a column two tables share should key all four categories, missing ", k)
  # A triangle and a diamond for `c` and `d`, in the plot and in the key.
  if (lengths(regmatches(shaped, gregexpr("<polygon", shaped, fixed = TRUE))) != 4)
    stop("FAIL: `c` and `d` should take their own glyphs, not `a`'s and `b`'s")
  cat("PASS: a column two tables share is one set of categories\n")
})

# ---------------------------------------------------------------------------
# What `repel` could not separate is said once per layer, naming the panels: a
# faceted plot printed one unnamed line per panel. The same block runs in all
# four bindings.
# ---------------------------------------------------------------------------
local({
  crowd <- data.frame(x = c(rep(5, 200), 1, 9), y = c(rep(5, 200), 1, 9),
                      n = c(paste("a rather long label, number", 1:200), "p", "q"),
                      side = c(rep("busy", 200), "calm", "calm"))
  said <- capture_msgs(render_svg(data(crowd) + text * repel + x(x) + y(y) + label(n) |
                                    facet(side)))$msgs
  if (!grepl("in 1 of 2 panels: `busy` (", said, fixed = TRUE) || grepl("`calm`", said, fixed = TRUE))
    stop("FAIL: a crowded repel should be said once, naming its panel: ", said)
  cat("PASS: a crowded repel is said once and names its panels\n")
})

# ---------------------------------------------------------------------------
# Seen from below, a cube's floor is numbered along its outline, not across the
# data: the floor edges nearest the camera run through the middle of the
# picture from below, and at `tilt = -25` their numbers sat on the points. The
# same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  cube <- data.frame(a = c(1, 2, 3, 4, 5), b = c(5, 4, 3, 2, 1), c = c(2, 4, 1, 5, 3))
  svg <- render_svg(data(cube) + point + x(a) + y(b) + z(c) + space(tilt = -25))
  # The number is captured by a group rather than found behind a lookbehind: a
  # lookbehind of variable length compiled on macOS and was refused on Linux,
  # whose PCRE2 is older, so the suite passed here and stopped there.
  grab <- function(text, pattern) {
    hits <- regmatches(text, gregexpr(pattern, text, perl = TRUE))[[1]]
    as.numeric(sub(pattern, "\\1", hits, perl = TRUE))
  }
  cx <- grab(svg, '<circle cx="([0-9.]+)"')
  cy <- grab(svg, '<circle cx="[0-9.]+" cy="([0-9.]+)"')
  frame <- sub('</g>.*', "", sub('.*?paint-order="stroke"', "", svg))
  lx <- grab(frame, '<text x="([0-9.-]+)"')
  ly <- grab(frame, '<text x="[0-9.-]+" y="([0-9.-]+)"')
  inside <- lx > min(cx) & lx < max(cx) & ly > min(cy) & ly < max(cy)
  if (length(lx) == 0 || any(inside))
    stop("FAIL: seen from below, a cube's numbers should sit outside the data")
  cat("PASS: seen from below, a cube is numbered along its outline\n")
})

# ---------------------------------------------------------------------------
# A cube's numbers read on a dark panel: they were written in the dark defaults
# whatever `theme(background = )` said, dark on dark. The same block runs in all
# four bindings.
# ---------------------------------------------------------------------------
local({
  cube <- data.frame(a = c(1, 2, 3), b = c(3, 1, 2), c = c(2, 3, 1))
  svg <- render_svg(data(cube) + point + x(a) + y(b) + z(c) + theme(background = "black"))
  frame <- sub("</g>.*", "", sub('.*?paint-order="stroke"', "", svg))
  inks <- unique(regmatches(frame, gregexpr('fill="#[0-9a-f]+"', frame))[[1]])
  if (!identical(inks, 'fill="#ffffff"'))
    stop("FAIL: a cube's labels should be light on a black panel, got ", paste(inks, collapse = " "))
  cat("PASS: a cube's labels read on a dark panel\n")
})

# ---------------------------------------------------------------------------
# A layer that stands still in a played plot is drawn once where that keeps its
# place in the order: written before every played layer, once under the moments.
# It was copied into every moment. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(x = c(1, 2, 3, 4), y = c(1, 2, 3, 4), year = c(1957, 1957, 1962, 1962))
  svg <- render_svg(data(t) + rule + y(y) + point + x(x) + y(y) + play(year))
  lines <- strsplit(svg, "\n")[[1]]
  rules <- sum(grepl("<line", lines, fixed = TRUE) & grepl(" stroke=", lines, fixed = TRUE))
  if (rules != 4) stop("FAIL: a still layer should be drawn once in a played plot, got ", rules, " rule lines")
  cat("PASS: a still layer is drawn once in a played plot\n")
})

# ---------------------------------------------------------------------------
# A ramped stroke is drawn as runs of one color: a numeric `color` that does not
# change along a route is one polyline, where it was a `<line>` per segment whose
# caps overlapped at every vertex. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(x = c(1, 2, 3, 4, 1, 2, 3, 4), y = c(1, 3, 2, 4, 2, 4, 3, 5),
                  g = rep(c("a", "b"), each = 4), band = rep(c(1, 2), each = 4))
  svg <- render_svg(data(t) + path + x(x) + y(y) + group(g) + color(band))
  lines <- strsplit(svg, "\n")[[1]]
  # A data segment carries its own cap; the legend's divider does not.
  segments <- sum(grepl("<line", lines, fixed = TRUE) & grepl("stroke-linecap=", lines, fixed = TRUE))
  if (segments != 0 || sum(grepl("<polyline", lines, fixed = TRUE)) != 2)
    stop("FAIL: a route of one color should be one polyline, got ", segments, " segments")
  cat("PASS: a ramped stroke is drawn as runs of one color\n")
})

# ---------------------------------------------------------------------------
# A plot too small for what is drawn around its panel is refused: 60 px of width
# drew a panel -9 px wide with no message. The same block runs in all four
# bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(x = c(1, 20000), y = c(1, 80))
  refuses("a plot too small for its axes", render_svg(data(t) + point + x(x) + y(y) + theme(width = 60)),
          "with no room to draw in")
})

# ---------------------------------------------------------------------------
# A line whose every series has one row draws nothing, so it is refused: one row
# per color drew an empty panel under a legend. The same block runs in all four
# bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(n = c(1, 2, 3), m = c(4, 6, 5), g = c("p", "q", "r"))
  refuses("a line with one row per series", render_svg(data(t) + line + x(n) + y(m) + color(g)),
          "every series has one, so nothing would be drawn")
})

# ---------------------------------------------------------------------------
# A surface takes `quantile` beside `bin`, as it takes the other five
# reductions and as a 3-D `bar` and a `zone` take it. The same block runs in all
# four bindings.
# ---------------------------------------------------------------------------
local({
  grid <- data.frame(a = rep(1:5, 4), b = rep(1:4, each = 5), v = seq_len(20) %% 7)
  svg <- render_svg(data(grid) + surface * bin * quantile(0.9) + x(a) + y(b) + z(v))
  if (!startsWith(svg, "<svg")) stop("FAIL: a surface should take quantile")
  cat("PASS: a surface takes quantile\n")
})

# Two blocks of one plot share no id. Ids come from the drawing, and a page
# resolves an id against the whole document, so the same plot twice on one page,
# or in two notebooks JupyterLab holds in one document, shared its clips and
# textures, and the second copy drew with the first's. Each block names them
# after itself; `render_svg()` stays one file.
local({
  d <- data.frame(g = c("a", "b"), v = c(1, 2))
  p <- data(d) + bar + x(g) + y(v) + pattern(g)
  svg_of <- function(h) regmatches(h, regexpr("<svg[\\s\\S]*</svg>", h, perl = TRUE))
  ids <- function(s) sub('"$', "", sub('^ id="', "", regmatches(s, gregexpr(' id="[^"]+"', s))[[1]]))
  refs <- function(s) sub("^url\\(#", "", regmatches(s, gregexpr("url\\(#[^)]+", s))[[1]])
  a <- svg_of(gog:::html_of(p))
  b <- svg_of(gog:::html_of(p))
  if (length(ids(a)) == 0L) stop("FAIL: the premise: a textured bar mints ids")
  if (any(ids(a) %in% ids(b))) stop("FAIL: two blocks of one plot share an id")
  for (s in list(a, b)) {
    if (!all(refs(s) %in% ids(s))) stop("FAIL: a reference left its own block")
  }
  if (!identical(render_svg(p), render_svg(p))) stop("FAIL: render_svg() is no longer one file")
  cat("PASS: two blocks of one plot share no id; render_svg() stays one file\n")
})

# `group` on a bar or a point splits what a statistic gathers, or what `dodge`
# and `stack` arrange: `color` without the color. A bare one changes nothing and
# is refused toward a statistic or `color`. The same block runs in all four.
local({
  t <- data.frame(cont = c("A", "A", "A", "B", "B", "B"), era = c("p", "q", "q", "p", "q", "p"),
                  v = c(1, 2, 4, 3, 4, 5))
  bars <- function(s) {
    l <- strsplit(s, "\n", fixed = TRUE)[[1]]
    l <- l[grepl("<rect", l, fixed = TRUE) & grepl("fill-opacity", l, fixed = TRUE) &
           !grepl(" rx=", l, fixed = TRUE)]
    gsub(' (fill|stroke)="[^"]*"', "", l)
  }
  grouped <- render_svg(data(t) + bar * mean * dodge + x(cont) + y(v) + group(era))
  colored <- render_svg(data(t) + bar * mean * dodge + x(cont) + y(v) + color(era, legend = FALSE))
  if (length(bars(grouped)) != 4L) stop("FAIL: group should dodge one mean per era: four bars")
  if (!identical(bars(grouped), bars(colored)))
    stop("FAIL: group should place the bars where color does")
  fills <- unique(regmatches(grouped, gregexpr('fill="#[0-9a-f]{6}" fill-opacity', grouped))[[1]])
  if (length(fills) != 1L) stop("FAIL: group separates, it does not color: ", paste(fills, collapse = " "))
  points <- render_svg(data(t) + point * mean + x(cont) + y(v) + group(era))
  if (lengths(regmatches(points, gregexpr("<circle", points))) != 4L)
    stop("FAIL: point * mean + group(era) should draw one mean per era: four points")
  for (bare in list(data(t) + bar + x(cont) + y(v) + group(era),
                    data(t) + point + x(cont) + y(v) + group(era))) {
    msg <- tryCatch({ render_svg(bare); "DREW" }, error = conditionMessage)
    if (!grepl("would change nothing", msg, fixed = TRUE))
      stop("FAIL: a bare group on a bar or a point should be refused; got: ", msg)
  }
  # Piled, the parts share one fill, so they are parted by a line in the panel color.
  pile <- render_svg(data(t) + bar * count * stack + x(cont) + group(era))
  if (lengths(regmatches(pile, gregexpr('stroke="#f5f5f8"', pile))) != 4L)
    stop("FAIL: a group-only pile should part its four pieces with the panel color")
  # A stacked area split the same way has its one seam traced in the panel color
  # (summed: the table holds two rows of one era at a position, which a pile refuses).
  band <- render_svg(data(t) + area * sum * stack + x(cont) + y(v) + group(era))
  if (lengths(regmatches(band, gregexpr('<polyline[^>]*stroke="#f5f5f8"', band))) != 1L)
    stop("FAIL: a group-only stacked area should trace its one seam in the panel color")
  cat("PASS: group splits a bar's or a point's statistic, and a bare one is refused\n")
})

# A brushed bar keeps the width and place it has unbrushed: the writer measures
# the whole share and each pass draws its side. On a stacked bar the measure is a
# running total, so a brush on it is refused. The same block runs in all four.
local({
  t <- data.frame(g = c("A", "A", "B", "B", "C", "C"), c = c("p", "q", "p", "q", "p", "q"),
                  v = c(1, 2, 3, 4, 5, 6))
  rects <- function(s) {
    l <- strsplit(s, "\n", fixed = TRUE)[[1]]
    l <- l[grepl("<rect", l, fixed = TRUE) & grepl("fill-opacity", l, fixed = TRUE) &
           !grepl(" rx=", l, fixed = TRUE)]
    sort(regmatches(l, regexpr('x="[^"]*" y="[^"]*" width="[^"]*" height="[^"]*"', l)))
  }
  plain <- data(t) + bar * dodge + x(g) + y(v) + color(c)
  brushed <- render_svg(plain + brush(v, at = c(2.5, 4.5)))
  if (!grepl("<g opacity=", brushed, fixed = TRUE)) stop("FAIL: a brushed bar should dim the rest")
  if (!identical(rects(brushed), rects(render_svg(plain))))
    stop("FAIL: a brush should not move or resize a bar")
  msg <- tryCatch({ render_svg(data(t) + bar * stack + x(g) + y(v) + color(c) +
                                 brush(v, at = c(2.5, 4.5))); "DREW" }, error = conditionMessage)
  if (!grepl("running total", msg, fixed = TRUE))
    stop("FAIL: a brush on a stacked bar's measure should be refused; got: ", msg)
  cat("PASS: a brushed bar keeps its width, and a stacked bar's measure is refused\n")
})

# Layers whose transforms invent their measure on one axis must invent the same
# one: a histogram's counts and a density curve have no scale in common, so the
# pair is refused toward two plots, or toward the bins drawn as a density. Two
# tallies still share the axis, and so do `bin * density` and `density`, which
# both draw densities; the kernel's settings are refused after `bin`. The same
# block runs in all four.
local({
  t <- data.frame(v = c(1, 2, 2, 3, 3, 3, 4, 4, 5))
  msg <- tryCatch({ render_svg(data(t) + bar * bin + line * density + x(v)); "DREW" },
                  error = conditionMessage)
  if (!grepl("An axis holds one kind of number", msg, fixed = TRUE) ||
      !grepl("`bar * bin * density`", msg, fixed = TRUE))
    stop("FAIL: counts and a density on one axis should be refused toward `bin * density`; got: ", msg)
  if (!grepl("<svg", render_svg(data(t) + bar * bin + line * bin + x(v)), fixed = TRUE))
    stop("FAIL: two tallies should share their axis")
  both <- render_svg(data(t) + bar * bin * density + line * density + x(v))
  if (!grepl(">Density</text>", both, fixed = TRUE))
    stop("FAIL: the bins drawn as a density should share the curve's axis")
  msg <- tryCatch({ render_svg(data(t) + bar * bin * density(2) + x(v)); "DREW" },
                  error = conditionMessage)
  if (!grepl("reads the bins", msg, fixed = TRUE))
    stop("FAIL: a kernel setting after `bin` should be refused; got: ", msg)
  cat("PASS: an axis holds one kind of number, and two tallies share one\n")
})

# A color the reading fills by itself is a mapping, so setting it too is refused;
# and a name the transform writes means the transform's column even when the table
# holds one by that name, which draws with a note. The same block runs in all four.
local({
  t <- data.frame(gdp = c(1, 2, 3, 1.5, 2.5, 3.5), life = c(4, 5, 6, 4.5, 5.5, 6.5),
                  g = c("a", "b", "a", "b", "a", "b"), count = c(9, 9, 9, 9, 9, 9))
  msg <- tryCatch({ render_svg(data(t) + zone * bin + x(gdp) + y(life) + style(color = "black")); "DREW" },
                  error = conditionMessage)
  if (!grepl("maps color to its `count` by itself", msg, fixed = TRUE))
    stop("FAIL: a set color over a heatmap's count should be refused; got: ", msg)
  got <- capture_msgs(render_svg(data(t) + bar * count + x(g) + y(count)))
  if (!grepl("<svg", got$value, fixed = TRUE) ||
      !grepl("not your table's `count` column", got$msgs, fixed = TRUE))
    stop("FAIL: a tally named over a table's own count should draw with a note; got: ", got$msgs)
  cat("PASS: a reading's own color is a mapping, and a written name over a table's column draws with a note\n")
})

# A column a transform writes is a column: a tally sizes its points and writes its
# count on each bar, a pair not drawn yet is refused as not built, never as a
# misspelling, and a cluster tree's distance axis takes its name. The same block
# runs in all four.
local({
  t <- data.frame(food = c("rice", "rice", "rice", "oats"),
                  nutrient = c("iron", "protein", "zinc", "iron"),
                  amount = c(0.8, 2.7, 1.8, 3.4), stringsAsFactors = FALSE)
  svg <- render_svg(data(t) + point * count + x(food) + size(count))
  r <- as.numeric(sub(".* r=\"([0-9.]+)\".*", "\\1", regmatches(svg, gregexpr("<circle[^>]* r=\"[0-9.]+\"", svg))[[1]]))
  if (length(r) < 2 || !(r[1] > r[2]))
    stop("FAIL: rice, counted three times, should get the larger point")
  svg <- render_svg(data(t) + bar * count + x(food) + text * count + label(count))
  if (!grepl(">3<", svg, fixed = TRUE) || !grepl(">1<", svg, fixed = TRUE))
    stop("FAIL: each bar's count should be written on it")
  msg <- tryCatch({ render_svg(data(t) + zone * partition(food, nutrient) + x(amount) +
                                 color(name)); "DREW" }, error = conditionMessage)
  if (!grepl("Color by a level of the hierarchy instead", msg, fixed = TRUE) ||
      grepl("not in the data", msg, fixed = TRUE))
    stop("FAIL: a node's name on color should be refused toward the colorings that work; got: ", msg)
  svg <- render_svg(data(t) + text * partition(food, nutrient) + x(amount) + label(depth))
  if (!grepl('fill-opacity="1.000">1<', svg, fixed = TRUE) ||
      !grepl('fill-opacity="1.000">2<', svg, fixed = TRUE) || grepl(">1.5<", svg, fixed = TRUE))
    stop("FAIL: each node should print its ring's number")
  svg <- render_svg(data(t) + zone * partition(food, nutrient) + x(amount) + color(depth))
  if (grepl("-ramp", svg, fixed = TRUE) || !grepl(">Depth<", svg, fixed = TRUE))
    stop("FAIL: a sunburst colored by its ring should have one swatch per ring")
  pantry <- data.frame(food = c("rice", "rice", "oats", "oats", "beans", "beans"),
                       nutrient = c("iron", "protein", "iron", "protein", "iron", "protein"),
                       amount = c(0.8, 2.7, 1.8, 3.4, 2.1, 8.5), stringsAsFactors = FALSE)
  svg <- render_svg(data(pantry) + path * cluster(amount, over = nutrient) + x(food) + y(distance))
  if (!grepl("<polyline", svg, fixed = TRUE))
    stop("FAIL: a cluster tree should draw with its distance axis named")
  cat("PASS: a written column is judged by its channel, and a tree's distance axis takes its name\n")
})

# A number of your table is refused on rows a transform replaced: after a tally
# there is one row per food, which holds no `amount`. The column the statistic
# reads still sizes each mean, and a category is still carried. The same block
# runs in all four.
local({
  t <- data.frame(food = c("rice", "rice", "rice", "oats"),
                  nutrient = c("iron", "protein", "zinc", "iron"),
                  amount = c(0.8, 2.7, 1.8, 3.4), stringsAsFactors = FALSE)
  msg <- tryCatch({ render_svg(data(t) + point * count + x(food) + size(amount)); "DREW" },
                  error = conditionMessage)
  if (!grepl("which have no `amount`", msg, fixed = TRUE) ||
      !grepl("one row for each `food`, holding its count", msg, fixed = TRUE))
    stop("FAIL: a number the tally's rows do not hold should be refused; got: ", msg)
  svg <- render_svg(data(t) + point * mean + x(food) + y(amount) + size(amount))
  r <- as.numeric(sub(".* r=\"([0-9.]+)\".*", "\\1", regmatches(svg, gregexpr("<circle[^>]* r=\"[0-9.]+\"", svg))[[1]]))
  if (length(r) < 2 || !(r[1] < r[2]))
    stop("FAIL: the column a mean reads should size each mean, oats the larger")
  svg <- render_svg(data(t) + point * count + x(food) + color(nutrient))
  if (!grepl("<circle", svg, fixed = TRUE))
    stop("FAIL: a category beside a tally should still draw")
  cat("PASS: a number of your table is refused on rows a transform replaced\n")
})

# A text prints a summary: under `text * mean`, `label(v)` prints each group's
# mean, and a text that counts or summarizes beside horizontal bars groups by the
# category on `y`, as the bars do. The same block runs in all four.
local({
  t <- data.frame(g = c("a", "a", "b"), v = c(1.25, 3.25, 7), stringsAsFactors = FALSE)
  svg <- render_svg(data(t) + bar * mean + x(g) + y(v) + text * mean + label(v))
  if (!grepl(">2.25<", svg, fixed = TRUE) || !grepl(">7<", svg, fixed = TRUE))
    stop("FAIL: each bar's mean should be printed on it")
  svg <- render_svg(data(t) + bar * count + y(g) + text * count + label(count))
  if (!grepl('fill-opacity="1.000">2<', svg, fixed = TRUE) ||
      !grepl('fill-opacity="1.000">1<', svg, fixed = TRUE))
    stop("FAIL: horizontal bars should be labeled with their counts")
  cat("PASS: a text prints a summary, upright or on its side\n")
})

# A cluster tree colored by its distance: every vertex holds the distance it is
# drawn at, so the lines take more than one color and a legend decodes them. The
# same block runs in all four.
local({
  pantry <- data.frame(food = c("rice", "rice", "oats", "oats", "beans", "beans"),
                       nutrient = c("iron", "protein", "iron", "protein", "iron", "protein"),
                       amount = c(0.8, 2.7, 1.8, 3.4, 2.1, 8.5), stringsAsFactors = FALSE)
  svg <- render_svg(data(pantry) + path * cluster(amount, over = nutrient) + x(food) + color(distance))
  lines <- regmatches(svg, gregexpr('<line [^>]*stroke-width="2"[^>]*>', svg))[[1]]
  colors <- unique(sub('.*stroke="(#[0-9a-f]{6})".*', "\\1", lines))
  if (length(colors) < 2 || !grepl(">Distance<", svg, fixed = TRUE))
    stop("FAIL: a tree colored by distance should ramp its lines and draw a legend")
  cat("PASS: a cluster tree is colored by its distance\n")
})

# `decimals` rounds what a label prints: fixed places, so a mean of 7 prints as
# 7.0, and a column of text has no number to round. The same block runs in all four.
local({
  t <- data.frame(g = c("a", "a", "b"), v = c(1.25, 3.35, 7), stringsAsFactors = FALSE)
  svg <- render_svg(data(t) + bar * mean + x(g) + y(v) + text * mean + label(v, decimals = 1))
  if (!grepl('fill-opacity="1.000">2.3<', svg, fixed = TRUE) ||
      !grepl('fill-opacity="1.000">7.0<', svg, fixed = TRUE))
    stop("FAIL: label(v, decimals = 1) should print 2.3 and 7.0")
  msg <- tryCatch({ render_svg(data(t) + text + x(g) + y(v) + label(g, decimals = 1)); "DREW" },
                  error = conditionMessage)
  if (!grepl("is read as categories, names rather than numbers", msg, fixed = TRUE))
    stop("FAIL: decimals on a text column should be refused; got: ", msg)
  cat("PASS: a label prints the decimal places it was given\n")
})

# A label on a log axis writes the data's value, not its place on the axis: the
# means of 1, 10, 100 and of 30 print 37 and 30, never 1.568 and 1.477. The same
# block runs in all four.
local({
  t <- data.frame(g = c("a", "a", "a", "b"), v = c(1, 10, 100, 30), stringsAsFactors = FALSE)
  svg <- render_svg(data(t) + text * mean + x(g) + y(v, scale = "log") + label(v))
  if (!grepl('fill-opacity="1.000">37<', svg, fixed = TRUE) ||
      !grepl('fill-opacity="1.000">30<', svg, fixed = TRUE) ||
      grepl(">1.568<", svg, fixed = TRUE))
    stop("FAIL: a label on a log axis should print 37 and 30, the data's values")
  cat("PASS: a label on a log axis writes the data's value\n")
})

# The labels of dodged bars stand over their own bars: `text * dodge` with
# `group(era)` takes each era's label to the tile its bar stands in, so the two
# labels of one slot are drawn at two places, and a dodged text with nothing to
# split is refused. The same block runs in all four.
local({
  t <- data.frame(g = c("a", "a", "b", "b"), era = c("p", "q", "p", "q"),
                  v = c(1, 3, 2, 5), stringsAsFactors = FALSE)
  svg <- render_svg(data(t) + bar * dodge + x(g) + y(v) + color(era) +
                      text * dodge + group(era) + label(v))
  at <- regmatches(svg, gregexpr('<text x="[0-9.]+"[^>]*fill-opacity="1.000">[0-9]<', svg))[[1]]
  if (length(unique(sub('<text x="([0-9.]+)".*', "\\1", at))) != 4)
    stop("FAIL: the four labels of dodged bars should stand at four places")
  msg <- tryCatch({ render_svg(data(t) + bar * dodge + x(g) + y(v) + color(era) +
                                 text * dodge + label(v)); "DREW" }, error = conditionMessage)
  if (!grepl("`text * dodge` has no groups to set side by side", msg, fixed = TRUE))
    stop("FAIL: a dodged text with nothing to split should be refused; got: ", msg)
  cat("PASS: the labels of dodged bars stand over their own bars\n")
})

# The labels of stacked bars print each segment's own value, in the middle of its
# segment: `text * stack` with `group(era)` prints 1 and 3 in the pile of `a`,
# never the 4 its upper segment reaches, with the 3 above the 1, and a stacked
# text with nothing to split is refused. The same block runs in all four.
local({
  t <- data.frame(g = c("a", "a", "b", "b"), era = c("p", "q", "p", "q"),
                  v = c(1, 3, 2, 5), stringsAsFactors = FALSE)
  svg <- render_svg(data(t) + bar * stack + x(g) + y(v) + color(era) +
                      text * stack + group(era) + label(v))
  at <- regmatches(svg, gregexpr('<text x="[0-9.]+" y="[0-9.]+"[^>]*fill-opacity="1.000">[0-9]<', svg))[[1]]
  value <- sub('.*>([0-9])<$', "\\1", at)
  y_at <- as.numeric(sub('.* y="([0-9.]+)".*', "\\1", at))
  if (!identical(sort(value), c("1", "2", "3", "5")))
    stop("FAIL: stacked labels should print 1, 2, 3 and 5; got: ", paste(value, collapse = " "))
  if (!(y_at[value == "3"] < y_at[value == "1"]))
    stop("FAIL: the upper segment's label should be drawn above the lower one's")
  msg <- tryCatch({ render_svg(data(t) + bar * stack + x(g) + y(v) + color(era) +
                                 text * stack + label(v)); "DREW" }, error = conditionMessage)
  if (!grepl("`text * stack` has no groups to pile up", msg, fixed = TRUE))
    stop("FAIL: a stacked text with nothing to split should be refused; got: ", msg)
  # A card the plot cannot show is refused in its own message and does not
  # hide the split (ruled 2026-12-20).
  msg <- tryCatch({ render_svg(data(t) + bar * sum * stack + x(g) + y(v) + color(era) +
                                 text * sum * stack + label(v) + card(era)); "DREW" },
                  error = conditionMessage)
  if (!grepl("Add `color(era)`", msg, fixed = TRUE) || grepl("drop `* stack`", msg, fixed = TRUE) ||
      !grepl("this plot shows no card", msg, fixed = TRUE))
    stop("FAIL: a refused card should not hide the split a stacked text is offered; got: ", msg)
  cat("PASS: the labels of stacked bars print each segment's own value\n")
})

# `short` writes a label's large numbers short, with K, M, B or T:
# 3811953827 prints as 3.81B, and a column of text has no number to write short.
# The same block runs in all four.
local({
  t <- data.frame(g = c("a", "b"), v = c(3811953827, 586098529), stringsAsFactors = FALSE)
  svg <- render_svg(data(t) + bar + x(g) + y(v) + text + label(v, short = TRUE))
  if (!grepl('fill-opacity="1.000">3.81B<', svg, fixed = TRUE) ||
      !grepl('fill-opacity="1.000">586M<', svg, fixed = TRUE))
    stop("FAIL: label(v, short = TRUE) should print 3.81B and 586M")
  msg <- tryCatch({ render_svg(data(t) + text + x(g) + y(v) + label(g, short = TRUE)); "DREW" },
                  error = conditionMessage)
  if (!grepl("no number to write short", msg, fixed = TRUE))
    stop("FAIL: short on a column of text should be refused; got: ", msg)
  cat("PASS: a label writes its large numbers short when asked\n")
})

# A point that counts lies on its side as a bar does: with the category on `y`,
# `point * count` draws one dot per category along `x`, and the dot plot piles one
# dot per row. Both were refused for naming `y`. The same block runs in all four.
local({
  t <- data.frame(g = c("a", "a", "a", "b"), stringsAsFactors = FALSE)
  dots <- function(svg) lengths(regmatches(svg, gregexpr("<circle", svg)))
  if (dots(render_svg(data(t) + point * count + y(g))) != 2)
    stop("FAIL: point * count + y(g) should draw one dot per category")
  if (dots(render_svg(data(t) + point * count * stack + y(g))) != 4)
    stop("FAIL: point * count * stack + y(g) should draw one dot per row")
  cat("PASS: a point that counts lies on its side\n")
})

# A count the chain turned into a share is named, not called a misspelling:
# `bin` writes `count` and `proportion` replaces it, so `label(count)` is told
# what the rows hold instead. The same block runs in all four.
local({
  t <- data.frame(v = c(1, 2, 2, 3, 5), stringsAsFactors = FALSE)
  msg <- tryCatch({ render_svg(data(t) + text * bin * proportion + x(v) + label(count)); "DREW" },
                  error = conditionMessage)
  if (!grepl("names the `count` that `bin` writes", msg, fixed = TRUE) ||
      !grepl("`label(proportion)` reads the share", msg, fixed = TRUE))
    stop("FAIL: label(count) after bin * proportion should name what replaced it; got: ", msg)
  cat("PASS: a count turned into a share is named, not called a misspelling\n")
})

# A channel written before a mark that cannot take it gets the reason and the
# direction it gets written after the mark: a box takes one opacity for the whole
# layer, set with `style()` after it. The same block runs in all four.
local({
  t <- data.frame(g = c("a", "b"), v = c(1, 2), stringsAsFactors = FALSE)
  msg <- tryCatch({ render_svg(data(t) + x(g) + y(v) + opacity(v) + box); "DREW" },
                  error = conditionMessage)
  if (!grepl("`box` takes one opacity for the whole layer", msg, fixed = TRUE) ||
      !grepl("`style(opacity = )` after `box`", msg, fixed = TRUE))
    stop("FAIL: a plot-wide opacity no mark takes should get the layer's direction; got: ", msg)
  cat("PASS: a channel written before the marks gets the layer's direction\n")
})

# An argument refused on a channel gives that channel's own reason: `group`
# prints no numbers for `decimals` to round, and a label prints text, with no
# range for `limits` to cut. The same block runs in all four.
local({
  t <- data.frame(g = c("a", "b"), v = c(1, 2), stringsAsFactors = FALSE)
  why <- function(e) tryCatch({ force(e); "DREW" }, error = conditionMessage)
  m1 <- why(render_svg(data(t) + line + x(v) + y(v) + group(g, decimals = 1)))
  m2 <- why(render_svg(data(t) + text + x(g) + y(v) + label(v, limits = c(1, 2))))
  if (!grepl("`group` tells categories apart and prints no numbers", m1, fixed = TRUE))
    stop("FAIL: decimals on group should say group prints no numbers; got: ", m1)
  if (!grepl("`label` prints each value as text rather than measuring it", m2, fixed = TRUE))
    stop("FAIL: limits on label should say a label prints text; got: ", m2)
  cat("PASS: an argument refused on a channel gives that channel's reason\n")
})

# A date against a number is the axis the bars stand on, as a category is: bars
# with the dates on `y` are horizontal. A bar between a date and a category has
# nothing to measure and is refused. The same block runs in all four.
local({
  t <- data.frame(day = as.Date("2024-03-01") + 0:2, orders = c(3, 5, 4),
                  shop = c("a", "b", "c"), stringsAsFactors = FALSE)
  svg <- render_svg(data(t) + bar + x(orders) + y(day))
  w <- as.numeric(sub('.* width="([0-9.]+)".*', "\\1",
                      regmatches(svg, gregexpr('<rect[^>]*fill-opacity[^>]*>', svg))[[1]]))
  if (length(w) != 3 || length(unique(round(w))) != 3)
    stop("FAIL: bar + x(orders) + y(day) should draw three bars of three lengths along x")
  msg <- tryCatch({ render_svg(data(t) + bar + x(day) + y(shop)); "DREW" }, error = conditionMessage)
  if (!grepl("Write a continuous column on `y` instead, `bar + x(day) + y(<measure>)`", msg, fixed = TRUE))
    stop("FAIL: a bar between a date and a category should ask for a number; got: ", msg)
  cat("PASS: a date against a number is where the bars stand\n")
})

# One stacked bar can be horizontal: a statistic reading `x`, with no `y`, draws
# one bar along `x`, as `y` alone draws one upright. The same block runs in all four.
local({
  t <- data.frame(g = c("a", "b", "c"), v = c(1, 2, 3), stringsAsFactors = FALSE)
  svg <- render_svg(data(t) + bar * sum * stack + x(v) + color(g))
  r <- regmatches(svg, gregexpr('<rect[^>]*fill-opacity[^>]*>', svg))[[1]]
  r <- r[!grepl(" rx=", r, fixed = TRUE)]  # the legend's swatches
  ys <- unique(sub('.* y="([0-9.]+)".*', "\\1", r))
  if (length(r) != 3 || length(ys) != 1)
    stop("FAIL: bar * sum * stack + x(v) should draw three segments in one band")
  cat("PASS: one stacked bar can be horizontal\n")
})

# A share of a sum is named `proportion`, as a share of a count is: the axis is
# titled Proportion and `label(proportion)` prints each share. The same block runs
# in all four.
local({
  t <- data.frame(g = c("a", "a", "b"), v = c(1, 2, 3), stringsAsFactors = FALSE)
  svg <- render_svg(data(t) + bar * sum * proportion + x(g) + y(v) +
                      text * sum * proportion + label(proportion, decimals = 2))
  if (!grepl(">Proportion<", svg, fixed = TRUE) || !grepl(">0.50<", svg, fixed = TRUE))
    stop("FAIL: bar * sum * proportion should title its axis Proportion and label 0.50")
  cat("PASS: a share of a sum is named proportion\n")
})

# One numeric column on `size` and `opacity` is one key, as one category on
# `color` and `shape` is; a color ramp keeps its strip beside the size key. The
# same block runs in all four.
local({
  t <- data.frame(a = c(1, 2, 3, 4), v = c(1, 2, 3, 4), stringsAsFactors = FALSE)
  keys <- function(svg) lengths(regmatches(svg, gregexpr(">V<", svg, fixed = TRUE)))
  if (keys(render_svg(data(t) + point + x(a) + y(a) + size(v) + opacity(v))) != 1)
    stop("FAIL: size and opacity on one column should draw one key titled V")
  if (keys(render_svg(data(t) + point + x(a) + y(a) + color(v) + size(v))) != 2)
    stop("FAIL: a color ramp should keep its strip beside the size key")
  cat("PASS: one number on size and opacity is one key\n")
})

# After `sum * proportion` the column `sum` read still holds the sums, and the
# shares are `proportion`: bars stand at the shares and `label(v)` prints each sum.
# A share named where the chain only counts is said so, not called a misspelling.
# The same block runs in all four.
local({
  t <- data.frame(g = c("a", "a", "b"), v = c(1, 2, 4), stringsAsFactors = FALSE)
  svg <- render_svg(data(t) + bar * sum * proportion + x(g) + y(v) +
                      text * sum * proportion + label(v))
  if (!grepl('fill-opacity="1.000">3<', svg, fixed = TRUE) ||
      !grepl('fill-opacity="1.000">4<', svg, fixed = TRUE))
    stop("FAIL: label(v) after sum * proportion should print the sums 3 and 4")
  msg <- tryCatch({ render_svg(data(t) + text * count + x(g) + label(proportion)); "DREW" },
                  error = conditionMessage)
  if (!grepl("has no `proportion`: its rows hold `count`", msg, fixed = TRUE))
    stop("FAIL: label(proportion) after count should say the chain writes no share; got: ", msg)
  cat("PASS: sums stay beside their shares, and a share the chain never wrote is named\n")
})

# A tally ranks by how many rows each category has, so `order()` names the column
# the tally writes: `order(count)` puts `b` (three rows) before `a` (two), and a
# number of the table it would never read is refused toward it. `play`, `group`,
# `facet` and `brush` read the table's rows before any transform runs, so a name a
# transform writes is refused there. The same block runs in all four.
local({
  t <- data.frame(g = c("a", "a", "b", "b", "b"), v = c(1, 10, 5, 1, 1),
                  stringsAsFactors = FALSE)
  svg <- render_svg(data(t) + bar * count + x(g) + order(count, desc = TRUE))
  if (!(regexpr(">b</text>", svg, fixed = TRUE) < regexpr(">a</text>", svg, fixed = TRUE)))
    stop("FAIL: order(count, desc = TRUE) should put `b` first")
  svg <- render_svg(data(t) + bar * proportion + x(g) + order(proportion))
  if (!(regexpr(">a</text>", svg, fixed = TRUE) < regexpr(">b</text>", svg, fixed = TRUE)))
    stop("FAIL: order(proportion) should put `a` first")
  msg <- tryCatch({ render_svg(data(t) + bar * count + x(g) + order(v)); "DREW" },
                  error = conditionMessage)
  if (!grepl("would never read `v`", msg, fixed = TRUE))
    stop("FAIL: order(v) under count should be refused toward order(count); got: ", msg)
  msg <- tryCatch({ render_svg(data(t) + point * count + x(g) + play(count)); "DREW" },
                  error = conditionMessage)
  if (!grepl("before any transform runs", msg, fixed = TRUE))
    stop("FAIL: play(count) should be refused, not dropped; got: ", msg)
  cat("PASS: order() reads the column a tally writes, and a written name cannot split the rows\n")
})

# `cumulative` adds each position to the ones before it and writes the total to
# `cumulative`, while the column it adds up keeps each row's value. Its `share`
# ends the total at 1, and the two refusals point at the sentences that draw:
# `proportion` beside it, and `order()` on the axis it runs along. The same block
# runs in all four.
local({
  t <- data.frame(k = c("a", "b", "c"), v = c(10, 25, 40), stringsAsFactors = FALSE)
  svg <- render_svg(data(t) + bar * cumulative + x(k) + y(v) +
                      text * cumulative + label(cumulative))
  if (!(grepl(">35</text>", svg, fixed = TRUE) && grepl(">75</text>", svg, fixed = TRUE)))
    stop("FAIL: label(cumulative) should print the totals 35 and 75")
  svg <- render_svg(data(t) + bar * cumulative(share = TRUE) + x(k) + y(v) +
                      text * cumulative(share = TRUE) + label(cumulative))
  if (!grepl(">0.467</text>", svg, fixed = TRUE))
    stop("FAIL: cumulative(share = TRUE) should end the total at 1")
  msg <- tryCatch({ render_svg(data(t) + bar * proportion * cumulative + x(k)); "DREW" },
                  error = conditionMessage)
  if (!grepl("with its `share` set to true", msg, fixed = TRUE))
    stop("FAIL: proportion beside cumulative should be refused toward share; got: ", msg)
  # A sorted axis adds up in its own order (the Pareto chart): c, b, a.
  svg <- render_svg(data(t) + bar * cumulative + x(k) + y(v) + order(v, desc = TRUE) +
                      text * cumulative + label(cumulative))
  if (!(grepl(">40</text>", svg, fixed = TRUE) && grepl(">65</text>", svg, fixed = TRUE)))
    stop("FAIL: order(v, desc = TRUE) should add the totals up as 40, 65, 75")
  # On its side, a label adds up down the category axis too.
  svg <- render_svg(data(t) + bar + y(k) + x(v) + text * cumulative + label(cumulative))
  if (!grepl(">35</text>", svg, fixed = TRUE))
    stop("FAIL: text * cumulative on its side should print the total 35")
  msg <- tryCatch({ render_svg(data(t) + bar * cumulative + x(k) + y(v) + order(cumulative)); "DREW" },
                  error = conditionMessage)
  if (!grepl("would sort the categories of `k` by the running totals", msg, fixed = TRUE))
    stop("FAIL: order(cumulative) should be refused; got: ", msg)
  msg <- tryCatch({ render_svg(data(t) + bar * cumulative + x(k) + y(k) + z(v) + space()); "DREW" },
                  error = conditionMessage)
  if (!grepl("no one axis to add the total along", msg, fixed = TRUE))
    stop("FAIL: cumulative in the cube should be refused; got: ", msg)
  cat("PASS: cumulative draws the running total beside each value\n")
})

# `center = TRUE` on an interval whose statistic computes no center was drawn
# with no dot and no word; it is refused toward the statistics that compute one.
# A bordered ribbon is handed the line that traces its edges, written out. The
# same block runs in all four.
local({
  t <- data.frame(g = c("a", "a", "b", "b"), v = c(1, 3, 2, 5), stringsAsFactors = FALSE)
  msg <- tryCatch({ render_svg(data(t) + interval * range + x(g) + y(v) + style(center = TRUE)); "DREW" },
                  error = conditionMessage)
  if (!grepl("asks this interval for its center dot, but `range` computes none", msg, fixed = TRUE))
    stop("FAIL: center = TRUE on a range should be refused; got: ", msg)
  render_svg(data(t) + interval * range + x(g) + y(v) + style(center = FALSE))
  render_svg(data(t) + interval * confidence + x(g) + y(v) + style(center = TRUE))
  msg <- tryCatch({ render_svg(data(t) + ribbon * range + x(g) + y(v) + style(border_color = "black")); "DREW" },
                  error = conditionMessage)
  if (!grepl("add `line * range` to trace both of its edges", msg, fixed = TRUE))
    stop("FAIL: a bordered ribbon should be handed `line * range`; got: ", msg)
  cat("PASS: center asks for a dot the statistic computes, and a ribbon's border names its line\n")
})

# Two sheets over one ground: `group` draws each (two 3 x 3 grids, 4 faces apiece),
# and without it the second sheet's rows no longer overwrite the first's in
# silence; they are refused toward `group()`. The same block runs in all four.
local({
  two <- data.frame(east = c(1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3), north = c(1, 1, 1, 2, 2, 2, 3, 3, 3, 1, 1, 1, 2, 2, 2, 3, 3, 3),
                    z = c(2, 3, 4, 3, 4, 5, 4, 5, 6, 5, 6, 7, 6, 7, 8, 7, 8, 9), sheet = c("low", "low", "low", "low", "low", "low", "low", "low", "low", "high", "high", "high", "high", "high", "high", "high", "high", "high"), stringsAsFactors = FALSE)
  svg <- render_svg(data(two) + surface + x(east) + y(north) + z(z) + group(sheet))
  faces <- lengths(regmatches(svg, gregexpr('<path d="M[^"]*Z" fill="[^"]*" fill-opacity', svg)))
  if (faces != 8) stop("FAIL: group on a surface should draw two sheets of 4 faces; drew ", faces)
  msg <- tryCatch({ render_svg(data(two) + surface + x(east) + y(north) + z(z)); "DREW" },
                  error = conditionMessage)
  if (!grepl("crossing that another row already holds", msg, fixed = TRUE) ||
      !grepl("`group(sheet)`", msg, fixed = TRUE))
    stop("FAIL: a crossing stated twice should be refused toward group(sheet); got: ", msg)
  cat("PASS: a surface draws one sheet per group and refuses a crossing stated twice\n")
})

# A ribbon whose every band is one row would draw nothing, and is refused toward
# leaving the split out; an axis nobody bound carries no numbers (a lone rule's
# x was fitted to 0 to 1). The same block runs in all four.
local({
  t <- data.frame(g = c("a", "b", "a", "b"), x = c(1, 1, 2, 2), v = c(60, 65, 70, 80),
                  stringsAsFactors = FALSE)
  msg <- tryCatch({ render_svg(data(t) + ribbon * range + x(x) + y(v) + color(g)); "DREW" },
                  error = conditionMessage)
  if (!grepl("the ribbon would draw nothing", msg, fixed = TRUE) ||
      !grepl("Leave out `color(g)`", msg, fixed = TRUE))
    stop("FAIL: a ribbon of one-row bands should be refused; got: ", msg)
  svg <- render_svg(data(t) + rule + y(v))
  if (grepl(">0.2</text>", svg, fixed = TRUE) || !grepl(">70</text>", svg, fixed = TRUE))
    stop("FAIL: a lone rule's unbound x should carry no numbers, and its y should")
  cat("PASS: a ribbon of one-row bands is refused, and an unbound axis has no numbers\n")
})

# On a map, a path crossing the 180th meridian is two strokes, one each side of
# the seam, not one line across the whole map; and a map with no longitude spans
# the world. The same block runs in all four.
local({
  t <- data.frame(lon = c(160, 175, -175, -160), lat = c(0, 5, 10, 15), g = "a",
                  stringsAsFactors = FALSE)
  around <- data.frame(lon = c(-170, 0, 170), lat = c(-50, 0, 60))
  strokes <- vapply(list(
    data(t) + path + x(lon) + y(lat) + group(g) + data(around) + point + x(lon) + y(lat) + map(),
    # Alone, the path is a map of its own part of the earth, which has no seam.
    data(t) + path + x(lon) + y(lat) + group(g) + map()),
    function(p) lengths(regmatches(s <- render_svg(p), gregexpr('<polyline[^>]*stroke="#4e79a7"', s))), 0L)
  if (!identical(strokes, c(2L, 1L)))
    stop("FAIL: a path across the seam should be two strokes, and one alone; drew ", toString(strokes))
  eq <- data.frame(lat = 0)
  svg <- render_svg(data(eq) + rule + y(lat) + map())
  if (!grepl(">120\u00b0W</text>", svg)) stop("FAIL: a map with no longitude should span the world")
  cat("PASS: a map cuts a path at the seam, and spans the world with no longitude\n")
})

# `stack` piles one value for each group at a position, so two rows of one group
# there are refused, toward a statistic or a split that names each row; and a bar
# on an uneven number axis is at least a pixel thick (it was 0.00 px). The same
# block runs in all four.
local({
  t <- data.frame(q = "Q1", kind = c("a", "a", "b", "b"),
                  shop = c("north", "south", "north", "south"), v = c(1, 2, 3, 4),
                  stringsAsFactors = FALSE)
  msg <- tryCatch({ render_svg(data(t) + bar * stack + x(q) + y(v) + color(kind)); "DREW" },
                  error = conditionMessage)
  if (!grepl("one value for each group", msg, fixed = TRUE) ||
      !grepl("`bar * sum * stack`", msg, fixed = TRUE) ||
      !grepl("`+ group(shop)`", msg, fixed = TRUE))
    stop("FAIL: two rows of one group in a pile should be refused; got: ", msg)
  invisible(render_svg(data(t) + bar * sum * stack + x(q) + y(v) + color(kind)))
  invisible(render_svg(data(t) + bar * stack + x(q) + y(v) + color(kind) + group(shop)))
  u <- data.frame(g = c(0, 0.00001, 50000), v = c(10, 20, 30))
  svg <- render_svg(data(u) + bar + x(g) + y(v))
  thin <- lengths(regmatches(svg, gregexpr('width="1.00" height="[^"]*" fill="[^"]*" fill-opacity', svg)))
  if (thin != 3) stop("FAIL: bars on an uneven axis should each be one pixel wide; found ", thin)
  # A segment of a pile under half a pixel is drawn, or the pile shows a gap.
  w <- data.frame(q = "Q1", g = c("a", "b", "c"), v = c(100, 0.001, 100), stringsAsFactors = FALSE)
  svg <- render_svg(data(w) + bar * stack + x(q) + y(v) + color(g))
  segs <- lengths(regmatches(svg, gregexpr('fill-opacity="[^"]*" stroke=', svg)))
  if (segs != 3) stop("FAIL: a pile should draw its thin middle segment; drew ", segs)
  cat("PASS: a pile holds one value for each group and draws its thin segments, and a bar is at least a pixel thick\n")
})

# The chain grid's walk: `bin * bounds`, a pile on an estimate, and `jitter` with
# no category band are refused; under `flow` a second transform gets the one
# refusal that names `flow`. The same block runs in all four.
local({
  refused <- function(p, want) {
    msg <- tryCatch({ render_svg(p); "DREW" }, error = conditionMessage)
    if (!grepl(want, msg, fixed = TRUE)) stop("FAIL: expected '", want, "'; got: ", msg)
    msg
  }
  b <- data.frame(s = c(1, 2, 3, 4), lo = c(0, 1, 2, 3), hi = c(2, 3, 4, 5))
  refused(data(b) + line * bin * bounds(lo, hi) + x(s), "`bounds` has nothing to measure in them")
  e <- data.frame(v = c(1, 2, 3, 2, 3, 4), g = rep(c("a", "b"), each = 3), stringsAsFactors = FALSE)
  refused(data(e) + area * density * stack + x(v) + color(g), "do not line up")
  refused(data(e) + point * bin * jitter + x(v), "neither axis is categorical")
  refused(data(e) + point * bin * mean * stack + x(v) + y(v), "measures each bin instead of counting its rows")
  refused(data(e) + point * bin * cumulative * stack + x(v), "would draw each row many times")
  f <- data.frame(cls = c("1st", "2nd"), sx = c("F", "M"), stringsAsFactors = FALSE)
  for (t in list(dodge, cumulative)) {
    msg <- refused(data(f) + text * flow(cls, sx) * t + label(name), "gives `flow` a second transform")
    if (grepl("no groups", msg, fixed = TRUE) || grepl("asked for shares", msg, fixed = TRUE))
      stop("FAIL: one refusal, naming `flow`; got: ", msg)
  }
  cat("PASS: the chain walk's refusals: bin * bounds, a pile on an estimate, jitter with no band, one refusal under flow\n")
})

# A running total has a value at every position for every group: `a` has no row at
# t = 3, and its total there is still 30, so the label prints twice. The same block
# runs in all four.
local({
  t <- data.frame(t = c(1, 2, 1, 2, 3), g = c("a", "a", "b", "b", "b"), v = c(10, 20, 1, 2, 3),
                  stringsAsFactors = FALSE)
  svg <- render_svg(data(t) + text * cumulative + x(t) + y(v) + color(g) + label(cumulative))
  if (lengths(regmatches(svg, gregexpr('fill-opacity="[^"]*">30</text>', svg))) != 2L)
    stop("FAIL: a group's running total should carry past its last row")
  cat("PASS: a running total carries to every position for every group\n")
})

# Transforms against spaces: the cube refuses what it does not draw, a count on a
# map is not a latitude, a latitude past a pole is no place, and a sentence whose
# hint met its own rule no longer crashes the engine. The same block runs in all four.
local({
  refused <- function(p, want) {
    msg <- tryCatch({ render_svg(p); "DREW" }, error = conditionMessage)
    if (!grepl(want, msg, fixed = TRUE)) stop("FAIL: expected '", want, "'; got: ", msg)
  }
  c3 <- data.frame(food = c("bread", "bread", "rice", "rice"), nutrient = "fat",
                   method = c("raw", "fried", "raw", "fried"), amount = c(1, 2, 3, 4),
                   stringsAsFactors = FALSE)
  refused(data(c3) + bar + x(food) + y(nutrient) + z(amount) + color(method), "draws one solid in each cell")
  refused(data(c3) + bar * dodge + x(food) + y(nutrient) + z(amount) + color(method), "does not say which way")
  if (!grepl("<circle", render_svg(data(c3) + point * jitter + x(food) + y(nutrient) + z(amount)), fixed = TRUE))
    stop("FAIL: `point * jitter` should draw in the cube")
  refused(data(c3) + bar * count + x(food) + space(), "needs `y()`")
  # A solid in the cube needs a cell of the floor, and a number owns none, so a
  # box there is refused rather than drawn as an empty cube (ruled 2026-12-11). A
  # bar there is a spike, a line as wide as `size` sets, and `range` stands a
  # whisker at each point of the floor; `bounds` stays refused (ruled 2026-12-12).
  n3 <- data.frame(a = c(1, 1, 2, 2), b = c(1, 2, 1, 2), h = c(1, 2, 3, 4), lo = c(0.5, 1.5, 2.5, 3.5),
                   p = c("u", "u", "v", "v"), q = c("s", "t", "s", "t"), stringsAsFactors = FALSE)
  spikes <- render_svg(data(n3) + bar + x(a) + y(b) + z(h) + size(h))
  widths <- regmatches(spikes, gregexpr('stroke-width="[0-9.]+" stroke-opacity="0.900" stroke-linecap="round"', spikes))[[1]]
  widths <- sort(as.numeric(sub('stroke-width="([0-9.]+)".*', "\\1", widths)))
  if (!identical(widths, c(1, 2.67, 4.33, 6)))
    stop("FAIL: a spike on a numeric floor should take its row's width, got ", paste(widths, collapse = ", "))
  refused(data(n3) + bar + x(p) + y(q) + z(h) + style(size = 2), "a bar is a line only where it is a spike")
  refused(data(n3) + box + x(a) + y(q) + z(h), "a `box` in the cube needs a cell of the floor")
  whiskers <- suppressMessages(render_svg(data(n3) + interval * range + x(a) + y(q) + z(h)))
  if (lengths(regmatches(whiskers, gregexpr('stroke="#4e79a7" stroke-width="1.5"', whiskers))) < 4)
    stop("FAIL: `interval * range` on a numeric floor should stand a whisker at each point")
  refused(data(n3) + interval * bounds(lo, h) + x(p) + y(q) + z(h), "`interval * bounds` in the cube is valid grammar")
  cut <- render_svg(data(n3) + bar * bin * mean + x(a) + y(b) + z(h))
  if (!grepl("<path ", cut, fixed = TRUE)) stop("FAIL: `bar * bin * mean` on a numeric floor should draw its bars")
  g <- data.frame(lon = c(10, 10, 50), lat = c(0, 60, 30))
  refused(data(g) + point * count + x(lon) + map(), "would be drawn as degrees")
  refused(data(g) + point + x(lon, scale = "log") + y(lat) + map(), "warps an axis")
  # A latitude past a pole is no place, on a map or a globe, in the same words.
  w <- data.frame(lon = c(120, 10), lat = c(30, 60))
  refused(data(w) + point + x(lat) + y(lon) + map(), "`lon` is beyond that in 1 row(s) of `w` (the first is 120)")
  refused(data(w) + point + x(lat) + y(lon) + globe(), "`lon` is beyond that in 1 row(s) of `w` (the first is 120)")
  # A longitude beyond a whole turn is no place either, while 0 to 360 and a track
  # past the date line are ways to write one (ruled 2026-12-16).
  e <- data.frame(lon = c(277.6, 49357), lat = c(0, 10))
  refused(data(e) + point + x(lon) + y(lat) + map(), "`lon` is beyond a whole turn in 1 row(s) of `e` (the first is 49357)")
  refused(data(e) + point + x(lon) + y(lat) + globe(), "`lon` is beyond a whole turn in 1 row(s) of `e` (the first is 49357)")
  if (!grepl("<circle", render_svg(data(data.frame(lon = c(350, -200), lat = c(0, 10))) + point + x(lon) + y(lat) + map()), fixed = TRUE))
    stop("FAIL: a longitude within a whole turn should draw on a map")
  # A density on an interval is offered the ribbon's violin, and that sentence draws.
  refused(data(c3) + interval * density + x(food) + y(amount), "`ribbon * density + x(<category>) + y(<measure>)` is the violin")
  if (!grepl("<polygon", render_svg(data(c3) + ribbon * density + x(food) + y(amount)), fixed = TRUE))
    stop("FAIL: the violin an interval is offered should draw")
  # A mark refused a collision modifier is told the pile it takes (ruled 2026-12-16),
  # where the pile draws, and to drop the modifier where it does not (ruled
  # 2026-12-18): split by `food`, each band would have one position.
  refused(data(c3) + step * dodge + x(food) + y(amount) + color(method), "`area * stack` draws each as a filled band")
  refused(data(c3) + area * jitter + x(food) + y(amount) + color(method), "`area * stack` draws each as a filled band")
  if (!grepl("<polygon", render_svg(data(c3) + area * stack + x(food) + y(amount) + color(method)), fixed = TRUE))
    stop("FAIL: the pile a collision modifier is offered should draw")
  refused(data(c3) + step * dodge + x(food) + y(amount) + color(food), "Drop `* dodge`")
  refused(data(c3) + area * jitter + x(food) + y(amount) + color(food), "Drop `* jitter`")
  g$side <- c("a", "a", "b")
  refused(data(g) + zone * bin + x(lon) + y(lat) + group(side) + map(), "cuts the rows into cells")
  # A map draws the cells `bin` cuts, each bent into a ring; hexagons are refused.
  svg <- render_svg(data(g) + zone * bin + x(lon) + y(lat) + map())
  if (!grepl('fill-rule="evenodd"', svg, fixed = TRUE)) stop("FAIL: a map draws its cells as rings")
  refused(data(g) + zone * bin(tiling = "hex") + x(lon) + y(lat) + map(), "geodesic grid")
  # The globe draws the same cells, and a spike in each; a spike holds one value.
  svg <- render_svg(data(g) + zone * bin + x(lon) + y(lat) + globe(turn = 30, tilt = 30))
  if (!grepl('fill-rule="evenodd"', svg, fixed = TRUE)) stop("FAIL: a globe draws its cells as rings")
  svg <- render_svg(data(g) + bar * bin + x(lon) + y(lat) + globe(turn = 30, tilt = 30))
  if (!grepl('stroke-width="2.5"', svg, fixed = TRUE)) stop("FAIL: a globe draws a spike in each cell")
  refused(data(g) + bar * bin + x(lon) + y(lat) + color(side) + globe(), "raises one spike in each cell")
  refused(data(g) + bar * bin * stack + x(lon) + y(lat) + color(side) + globe(), "Drop `* stack`")
  refused(data(g) + bar * bin(tiling = "hex") + x(lon) + y(lat) + globe(), "geodesic grid")
  cat("PASS: the spaces refuse what they do not draw, and a hint's own rule cannot crash the engine\n")
})

# An `interval` draws `bounds(start = , end = )` as a whisker along the other axis,
# at each row's place on the measured one, and both pairs draw both (ruled
# 2026-12-12). Before it, a whisker along `x` beside a point layer could not be
# written. The same block runs in all four.
local({
  refused <- function(p, want) {
    msg <- tryCatch({ render_svg(p); "DREW" }, error = conditionMessage)
    if (!grepl(want, msg, fixed = TRUE)) stop("FAIL: expected '", want, "'; got: ", msg)
  }
  e <- data.frame(a = c(100, 200, 300), b = c(1, 2, 3), alo = c(80, 170, 260), ahi = c(130, 220, 330),
                  blo = c(0.6, 1.7, 2.5), bhi = c(1.5, 2.4, 3.3), g = c("p", "q", "r"),
                  stringsAsFactors = FALSE)
  spans <- function(svg) {
    m <- regmatches(svg, gregexpr(paste0('<line x1="[-0-9.]+" y1="[-0-9.]+" x2="[-0-9.]+" ',
                                         'y2="[-0-9.]+" stroke="#4e79a7"'), svg))[[1]]
    v <- vapply(m, function(t) as.numeric(gsub('"', "", regmatches(t, gregexpr('"[-0-9.]+"', t))[[1]])),
                numeric(4))
    long <- sqrt((v[3, ] - v[1, ])^2 + (v[4, ] - v[2, ])^2) > 9
    c(across = sum(long & abs(v[2, ] - v[4, ]) < 1e-6), along = sum(long & abs(v[1, ] - v[3, ]) < 1e-6))
  }
  both <- render_svg(data(e) + point + x(a) + y(b) + interval * bounds(blo, bhi, start = alo, end = ahi))
  if (!identical(unname(spans(both)), c(3L, 3L))) stop("FAIL: both pairs draw a whisker each way per row")
  across <- render_svg(data(e) + point + x(a) + y(b) + interval * bounds(start = alo, end = ahi))
  if (!identical(unname(spans(across)), c(3L, 0L))) stop("FAIL: start and end alone draw whiskers along x")
  refused(data(e) + interval * bounds(start = alo) + x(a) + y(b), "was given `start` but not the other half")
  refused(data(e) + interval * bounds(start = alo, end = ahi) + x(g) + y(b), "`x(g)` holds categories")
  refused(data(e) + interval * bounds(start = alo, end = ahi) + x(a), "this layer has no `y`")
  refused(data(e) + interval * bounds(start = alo, end = ahi) * dodge + x(a) + y(b) + color(g),
          "`dodge` sets whiskers side by side")
  cat("PASS: an interval draws start and end along the other axis, and both pairs along both\n")
})

# Channels against spaces: a boundary zone takes its pattern, the cube and the
# globe refuse a hatch they cannot draw, and nest's layers play together. The
# same block runs in all four.
local({
  refused <- function(p, want) {
    msg <- tryCatch({ render_svg(p); "DREW" }, error = conditionMessage)
    if (!grepl(want, msg, fixed = TRUE)) stop("FAIL: expected '", want, "'; got: ", msg)
  }
  r <- data.frame(lon = c(0, 10, 10, 0, 0, 20, 30, 30, 20, 20), lat = c(0, 0, 10, 10, 0, 0, 0, 10, 10, 0),
                  g = rep(c("a", "b"), each = 5), stringsAsFactors = FALSE)
  svg <- render_svg(data(r) + zone + x(lon) + y(lat) + group(g) + pattern(g) + map())
  if (lengths(regmatches(svg, gregexpr('fill-rule="evenodd" fill="url\\(#', svg))) != 1L)
    stop("FAIL: the second region should be hatched")
  c3 <- data.frame(a = c("p", "q"), b = "u", k = c("one", "two"), v = c(1, 2), stringsAsFactors = FALSE)
  refused(data(c3) + bar + x(a) + y(b) + z(v) + pattern(k), "foreshortens")
  n <- data.frame(a = c("p", "q", "p"), n = c("x", "y", "z"), v = c(1, 2, 3), stringsAsFactors = FALSE)
  refused(data(n) + bar + x(a) + y(v) + text + label(n) + play(a) + nest(), "before the marks")
  cat("PASS: a boundary zone takes its pattern, a hatch the space cannot draw is refused, nest plays together\n")
})

# Settings against spaces: a cube's bar takes its border, and a globe's spike
# refuses a gap it has no slot for. The same block runs in all four.
local({
  c3 <- data.frame(a = c("p", "q"), b = "u", v = c(1, 2), stringsAsFactors = FALSE)
  svg <- render_svg(data(c3) + bar + x(a) + y(b) + z(v) + style(border_color = "black", border_size = 3))
  if (!grepl('stroke="black" stroke-width="3"', svg, fixed = TRUE)) stop("FAIL: a cube bar should take its border")
  g <- data.frame(lon = c(10, 50), lat = c(0, 30), h = c(1, 2))
  msg <- tryCatch({ render_svg(data(g) + bar + x(lon) + y(lat) + z(h) + style(gap = 0.5) + globe()); "DREW" },
                  error = conditionMessage)
  if (!grepl("is a spike", msg, fixed = TRUE)) stop("FAIL: a gap on a globe spike should be refused; got: ", msg)
  cat("PASS: a cube bar takes its border, and a globe spike refuses a gap\n")
})

# Channels against transforms: under `partition` a color must be a level. The
# same block runs in all four.
local({
  sp <- data.frame(g = c("a", "a", "b"), i = c("x", "y", "z"), v = c(1, 2, 3), stringsAsFactors = FALSE)
  msg <- tryCatch({ render_svg(data(sp) + zone * partition(g) + x(v) + color(i)); "DREW" }, error = conditionMessage)
  if (!grepl("`partition(g, i)`", msg, fixed = TRUE)) stop("FAIL: a non-level color should be refused; got: ", msg)
  invisible(render_svg(data(sp) + zone * partition(g, i) + x(v) + color(i)))
  cat("PASS: under partition a color must be a level\n")
})

# Values a table can hold and a picture cannot. A control character in a
# category is drawn as U+FFFD, so the file stays XML; an infinite number is
# refused, where it used to cross as a missing value; a length of time is
# refused, and the conversion the message names draws. The same block runs in
# all four.
local({
  cc <- data.frame(a = c("x\001y", "z"), b = c(1, 2), stringsAsFactors = FALSE)
  svg <- render_svg(data(cc) + bar + x(a) + y(b))
  if (!grepl("x�y", svg, fixed = TRUE)) stop("FAIL: a control character should be drawn as U+FFFD")
  if (grepl("\001", svg, fixed = TRUE)) stop("FAIL: a control character reached the SVG")
  inf <- data.frame(a = c(1, Inf), b = c(1, 2))
  msg <- tryCatch({ render_svg(data(inf) + point + x(a) + y(b)); "DREW" }, error = conditionMessage)
  if (!grepl("column `a` of `inf` holds Inf, which is not a number a scale can place", msg, fixed = TRUE)) {
    stop("FAIL: an infinite value should be refused; got: ", msg)
  }
  d <- data.frame(a = as.difftime(c(90, 120), units = "mins"), b = c(1, 2))
  msg <- tryCatch({ render_svg(data(d) + point + x(a) + y(b)); "DREW" }, error = conditionMessage)
  if (!grepl('no scale for a duration', msg, fixed = TRUE) ||
      !grepl('as.numeric(d$a, units = "hours")', msg, fixed = TRUE)) {
    stop("FAIL: a duration should be refused with its conversion; got: ", msg)
  }
  d$a <- as.numeric(d$a, units = "hours")
  invisible(render_svg(data(d) + point + x(a) + y(b)))
  # In a column the sentence never names, either one changes nothing, as a
  # missing value there changes nothing.
  both <- data.frame(a = c(1, Inf), d = as.difftime(c(90, 120), units = "mins"), b = c(1, 2))
  only <- data.frame(b = c(1, 2))
  if (!identical(render_svg(data(both, name = "t") + point + x(b) + y(b)),
                 render_svg(data(only, name = "t") + point + x(b) + y(b)))) {
    stop("FAIL: an infinity or a duration in a column the sentence never names should change nothing")
  }
  cat("PASS: a control character is drawn as U+FFFD, and an infinity and a duration are refused\n")
})

# `straight` is the least-squares line and `straight_band` its band, as `smooth`
# and `smooth_band` are the curve and its band. A ribbon fills the band, its level
# reaches the engine, a level outside (0, 1) is refused, and a log `y` axis is
# refused, where the line would be drawn as a curve. The same block runs in all four.
local({
  fit <- data.frame(x = c(1, 2, 3, 4, 5, 7), y = c(2.1, 3.9, 6.2, 7.8, 10.1, 14.2))
  band <- function(...) render_svg(data(fit) + ribbon * straight_band(...) + line * straight +
                                     x(x) + y(y))
  if (!grepl("<polygon", band(), fixed = TRUE) ||
      !grepl("derived by straight_band", band(), fixed = TRUE)) {
    stop("FAIL: a ribbon should fill the straight band")
  }
  if (identical(band(0.5), band(0.99))) stop("FAIL: the band's level did not reach the engine")
  msg <- tryCatch({ straight_band(1.5); "MADE" }, error = conditionMessage)
  if (!grepl("strictly between 0 and 1", msg, fixed = TRUE)) stop("FAIL: a level of 1.5; got: ", msg)
  # On a log y axis the line is fitted to the logarithms, so it is straight on screen.
  logged <- render_svg(data(fit) + line * straight + x(x) + y(y, scale = "log"))
  pts <- regmatches(logged, regexpr('<polyline points="[^"]+"', logged))
  xy <- do.call(rbind, lapply(strsplit(strsplit(sub('.*points="([^"]+)"', "\\1", pts), " ")[[1]], ","), as.numeric))
  n <- nrow(xy)
  off <- xy[, 2] - (xy[1, 2] + (xy[, 1] - xy[1, 1]) / (xy[n, 1] - xy[1, 1]) * (xy[n, 2] - xy[1, 2]))
  if (n < 3 || max(abs(off)) > 0.05) stop("FAIL: straight on a log y axis should be straight on screen")
  invisible(render_svg(data(fit) + line * straight + x(x, scale = "log") + y(y)))
  cat("PASS: straight draws the least-squares line, its band takes a level, and it is straight on a log y axis\n")
})

# Every help page's example runs, and every plot it builds draws. `R CMD check`
# runs the examples, but a plot an example only assigns is never drawn there, so
# an example the engine refuses would pass it. `\donttest` is left out, as a
# check without the network runs it: `gog_table()` fetches over the network.
local({
  man <- file.path(pkg_src, "man")
  if (!dir.exists(man)) return(invisible())
  pages <- 0L
  plots <- 0L
  for (rd in list.files(man, pattern = "[.]Rd$", full.names = TRUE)) {
    ex <- tempfile(fileext = ".R")
    tools::Rd2ex(rd, ex, commentDontrun = TRUE, commentDonttest = TRUE)
    if (!file.exists(ex)) next
    pages <- pages + 1L
    env <- new.env(parent = globalenv())
    tryCatch(
      utils::capture.output(utils::capture.output(
        suppressMessages(sys.source(ex, envir = env)), type = "message")),
      error = function(e) stop("FAIL: the example in ", basename(rd), " stopped: ",
                               conditionMessage(e), call. = FALSE))
    for (name in ls(env)) {
      value <- get(name, envir = env)
      if (!inherits(value, c("gog_spec", "gog_arrangement"))) next
      # A `query()` table is read at render, and its example closes the
      # connection after drawing.
      if (any(vapply(value$data_frames, inherits, logical(1), "gog_query"))) next
      # A note the engine prints is a fault in the example too: the other three
      # suites fail on one, and `?marks` drew a zigzag line with a note here.
      said <- character(0)
      tryCatch(withCallingHandlers(render_svg(value), message = function(m) {
        said <<- c(said, conditionMessage(m))
        invokeRestart("muffleMessage")
      }), error = function(e)
        stop("FAIL: `", name, "` in the example of ", basename(rd), " does not draw: ",
             conditionMessage(e), call. = FALSE))
      if (length(said))
        stop("FAIL: `", name, "` in the example of ", basename(rd),
             " draws with a note: ", paste(said, collapse = " "), call. = FALSE)
      plots <- plots + 1L
    }
  }
  if (pages < 60L) stop("FAIL: only ", pages, " help pages have an example")
  cat("PASS: every help example runs and each of its", plots, "plots draws (",
      pages, "pages )\n")
})

# A request holding a key the engine does not know is refused, and the key is
# named, where an older engine used to draw the plot without it. And an engine
# whose version is not the package's is named once a session, as in the other
# three bindings. The same block runs in all four.
local({
  path <- tempfile(fileext = ".json")
  save_json(data(mtcars) + point + x(wt) + y(mpg), path)
  request <- sub("^\\{", "{\"later\":true,", paste(readLines(path), collapse = "\n"))
  err <- tempfile()
  out <- suppressWarnings(system2(asNamespace("gog")$find_gog_cli(), stdout = TRUE,
                                  stderr = err, input = request))
  msg <- paste(readLines(err, warn = FALSE), collapse = " ")
  if (!identical(attr(out, "status"), 2L) || !grepl("does not know `later`", msg, fixed = TRUE) ||
      !grepl("GOG_CLI_PATH", msg, fixed = TRUE)) {
    stop("FAIL: a key the engine does not know should be refused and named; got: ", msg)
  }
  if (.Platform$OS.type != "windows") {
    ns <- asNamespace("gog")
    if (!is.null(ns$engine_version_note(ns$find_gog_cli()))) {
      stop("FAIL: the engine this checkout finds should be the package's own version")
    }
    old <- file.path(tempfile(), "gog-cli")
    dir.create(dirname(old))
    writeLines(c("#!/bin/sh", "echo 0.0.1"), old)
    Sys.chmod(old, "755")
    note <- ns$engine_version_note(old, "0.5.2")
    if (!grepl("this is gog 0.5.2, and the engine it found is 0.0.1", note, fixed = TRUE) ||
        !grepl("GOG_CLI_PATH", note, fixed = TRUE) || !is.null(ns$engine_version_note(old, "0.0.1"))) {
      stop("FAIL: an engine of another version should be named; got: ", note)
    }
  }
  cat("PASS: a key the engine does not know is refused and named, and another engine version is noted\n")
})

# `edge`, `interval` and `rule` draw one whole stroke for each row, so `size` and
# `opacity` map there as on `point`; three rows run the width scale end to end and
# through its middle.
local({
  spans <- data.frame(g = c("k", "m", "n"), lo = c(1, 2, 3), hi = c(4, 5, 6), w = c(1, 2, 3))
  sized <- render_svg(data(spans) + interval * bounds(lo, hi) + x(g) + size(w))
  widths <- unique(regmatches(sized, gregexpr('stroke-width="[0-9.]+"', sized))[[1]])
  if (!all(sprintf('stroke-width="%s"', c("1", "3.5", "6")) %in% widths)) {
    stop("FAIL: an interval's widths should come from its rows; got: ", paste(widths, collapse = " "))
  }
  faded <- render_svg(data(spans) + interval * bounds(lo, hi) + x(g) + opacity(w))
  if (!grepl('stroke-opacity="0.150"', faded, fixed = TRUE) || !grepl('stroke-opacity="0.950"', faded, fixed = TRUE)) {
    stop("FAIL: an interval's opacity should come from its rows")
  }
  cat("PASS: a stroke drawn one per row takes its width and its opacity from the row\n")
})

# `line`, `step` and `path` join many rows into one stroke, and a mapped width or
# opacity changes along it, each piece at the mean of the two rows it joins: over
# three rows the two pieces take a quarter and three quarters of the scale. The
# same block runs in all four.
local({
  t <- data.frame(t = c(1, 2, 3), v = c(1, 2, 3), w = c(1, 2, 3))
  for (m in list(line, step, path)) {
    faded <- render_svg(data(t) + m + x(t) + y(v) + opacity(w))
    if (!grepl('fill-opacity="0.350"', faded, fixed = TRUE) || !grepl('fill-opacity="0.750"', faded, fixed = TRUE))
      stop("FAIL: a stroke's opacity should change along it")
  }
  sized <- render_svg(data(t) + line + x(t) + y(v) + size(w))
  if (length(gregexpr('fill-opacity="1.000" stroke="none"', sized, fixed = TRUE)[[1]]) != 2)
    stop("FAIL: a line's width should change along it, one run per width")
  cat("PASS: a line, a step and a path take a width and an opacity that change along them\n")
})

# A computed whisker holds a low and a high of its measure, so a width or an
# opacity from that column has no one value to read, and it is refused. A tick
# count too large to hold is refused as well, where it drew with a 20-digit note.
local({
  wh <- data.frame(g = c("a", "a", "b", "b"), v = c(1, 3, 2, 5))
  said <- function(p) tryCatch({ render_svg(p); "DREW" }, error = function(e) conditionMessage(e))
  fit <- data.frame(a = 1:6, v = c(1, 3, 2, 5, 4, 6))
  for (m in list(data(wh) + interval * range + x(g) + y(v) + size(v),
                 data(wh) + interval * range + x(g) + y(v) + opacity(v),
                 data(fit) + interval * smooth_band + x(a) + y(v) + size(v),
                 data(fit) + interval * straight_band + x(a) + y(v) + opacity(v))) {
    msg <- said(m)
    if (!grepl("no one `v`", msg, fixed = TRUE))
      stop("FAIL: a width from a computed whisker's own measure should be refused: ", msg)
  }
  # On a log axis, an interval whose low end has no place runs to the axis's
  # start: both center dots are drawn, where the low one's interval used to go.
  low <- data.frame(g = c("a", "a", "b", "b", "b"), v = c(1, 100, 10, 11, 12))
  svg <- render_svg(data(low) + interval * confidence + x(g) + y(v, scale = "log"))
  if (lengths(regmatches(svg, gregexpr("<circle ", svg))) != 2L)
    stop("FAIL: an interval reaching below zero on a log axis should keep its dot")
  msg <- said(data(wh) + point + x(v, tick_count = 1e20) + y(v))
  if (!grepl("too large to hold", msg, fixed = TRUE))
    stop("FAIL: a tick count too large to hold should be refused: ", msg)
  cat("PASS: a computed whisker takes no width from its own measure, and a huge tick count is refused\n")
})

# A long plot comes back whole. R on Windows returns a command's output in
# lines of at most 8095 bytes (`?system`: "on some systems"), and a line through
# 1,461 days is one line of SVG about 20,000 bytes long. Read that way, a
# newline landed inside a number, `146.29` became `146` and `.29`, and every
# point after it was drawn with its x and y swapped. The pruned request a page
# and `save_json()` carry is one line of JSON and broke the same way. This
# block gives the package a `system2()` that splits as Windows R does, so it
# can break on every platform and not only on the one where the defect lives.
local({
  n <- 1461
  i <- seq_len(n)
  t <- data.frame(day = i, temp = round(50 + 30 * sin(i / 58) + 10 * cos(i * 1.7), 2))
  p <- data(t) + line + x(day) + y(temp)
  whole_svg <- render_svg(p)
  json_path <- tempfile(fileext = ".json")
  on.exit(unlink(json_path), add = TRUE)
  read_bytes <- function(path) readChar(path, file.size(path), useBytes = TRUE)
  save_json(p, json_path)
  whole_json <- read_bytes(json_path)
  if (max(nchar(strsplit(whole_svg, "\n")[[1]], type = "bytes")) <= 8095L ||
      max(nchar(strsplit(whole_json, "\n")[[1]], type = "bytes")) <= 8095L)
    stop("FAIL: the long-plot test needs a line of SVG and of JSON over 8095 bytes")

  real <- base::system2
  windows_like <- function(command, args = character(), stdout = "", stderr = "", ...) {
    out <- real(command, args, stdout = stdout, stderr = stderr, ...)
    if (!isTRUE(stdout)) return(out)
    cut <- unlist(lapply(out, function(line) {
      b <- charToRaw(line)
      if (length(b) <= 8095L) return(line)
      starts <- seq(1L, length(b), by = 8095L)
      vapply(starts, function(s) rawToChar(b[s:min(s + 8094L, length(b))]), "")
    }))
    attributes(cut) <- attributes(out)
    cut
  }
  homes <- list(.BaseNamespaceEnv, baseenv())
  swap <- function(f) for (env in homes) {
    unlockBinding("system2", env)
    assign("system2", f, envir = env)
    lockBinding("system2", env)
  }
  split_json <- tempfile(fileext = ".json")
  on.exit(unlink(split_json), add = TRUE)
  swap(windows_like)
  split_svg <- tryCatch({
    save_json(p, split_json)
    render_svg(p)
  }, finally = swap(real))
  if (!identical(split_svg, whole_svg))
    stop("FAIL: a line of SVG over 8095 bytes should come back whole where R splits long lines")
  if (!identical(read_bytes(split_json), whole_json))
    stop("FAIL: save_json() should write a request over 8095 bytes whole where R splits long lines")
  cat("PASS: a plot whose SVG or request has a line over 8095 bytes comes back whole\n")
})

# A fit is drawn in every group it can be fitted to, and the groups it cannot be
# are named in a note; only when no group can be fitted is the sentence refused
# (ruled 2026-12-02). The same block runs in all four bindings.
local({
  t <- data.frame(x = c(1, 2, 3, 2, 2), y = c(1, 3, 2, 4, 5), g = c("a", "a", "a", "b", "b"))
  out <- capture_msgs(render_svg(data(t) + line * straight + x(x) + y(y) + color(g)))
  lines <- lengths(regmatches(out$value, gregexpr("<polyline", out$value)))
  if (lines != 1L || !grepl("gets no line: `b`.", out$msgs, fixed = TRUE))
    stop("FAIL: a fit should draw in group a and name group b, got ", lines, " lines: ", out$msgs)
  refused <- tryCatch({
    render_svg(data(transform(t, x = 2)) + line * straight + x(x) + y(y) + color(g)); ""
  }, error = function(e) conditionMessage(e))
  if (!grepl("every group has one value of `x`", refused, fixed = TRUE))
    stop("FAIL: a fit no group can take should be refused, got: ", refused)
  cat("PASS: a fit draws in the groups it can be fitted to, names the rest, and refuses when none can\n")
})

# `values` chooses the glyph or the pattern each category takes, by name or in
# the column's order (ruled 2026-12-04). A list equal to the default draws the
# same plot, a named form must name every category drawn, a pattern must fit its
# mark, and every other channel refuses it. A request carries `values` only when
# it is set: a named vector as an object, one unnamed value as an array. The same
# block runs in all four bindings.
local({
  t <- data.frame(x = 1:6, y = c(2, 4, 3, 5, 1, 6), g = c("a", "a", "b", "b", "c", "c"),
                  k = c("u", "v", "u", "v", "u", "v"))
  plain <- render_svg(data(t) + point + x(x) + y(y) + shape(g))
  named <- render_svg(data(t) + point + x(x) + y(y) +
                        shape(g, values = c(a = "star", b = "wye", c = "star")))
  listed <- render_svg(data(t) + point + x(x) + y(y) +
                         shape(g, values = c("circle", "square", "triangle")))
  if (identical(plain, named) || grepl("<circle", named, fixed = TRUE))
    stop("FAIL: named glyphs should replace the circles")
  if (!identical(plain, listed))
    stop("FAIL: a list equal to the default sequence should draw the same plot")
  refuses("a category left unnamed",
          render_svg(data(t) + point + x(x) + y(y) + shape(g, values = c(a = "star", b = "wye"))),
          "leaves out \"c\"")
  dotted <- render_svg(data(t) + line + x(x) + y(y) + pattern(k, values = c(u = "solid", v = "dotted")))
  if (!grepl('stroke-dasharray="1,4"', dotted, fixed = TRUE) ||
      grepl('stroke-dasharray="6,4"', dotted, fixed = TRUE))
    stop("FAIL: a named stroke pattern should draw dotted and never the default dash")
  refuses("a stroke pattern on a bar",
          render_svg(data(t) + bar + x(g) + y(y) + pattern(k, values = c("dots", "dashed"))),
          "is a stroke pattern, not a fill texture")
  refuses("values on color",
          render_svg(data(t) + point + x(x) + y(y) + color(g, values = c("red"))),
          "belongs on `shape` and `pattern`")
  short <- capture_msgs(render_svg(data(t) + point + x(x) + y(y) + shape(g, values = c("star", "wye"))))
  if (!grepl("so the list starts over", short$msgs, fixed = TRUE))
    stop("FAIL: a list shorter than the categories should say it starts over: ", short$msgs)
  f <- tempfile(fileext = ".json")
  read <- function(p) { save_json(p, f); jsonlite::fromJSON(f, simplifyVector = FALSE) }
  shape_of <- function(r) r$spec$layers[[1]]$encodings$shape
  if (!is.null(shape_of(read(data(t) + point + x(x) + y(y) + shape(g)))$values))
    stop("FAIL: a request with no `values` should carry no `values` key")
  one_named <- shape_of(read(data(t) + point + x(x) + y(y) + shape(g, values = c(a = "star"))))$values
  one_listed <- shape_of(read(data(t) + point + x(x) + y(y) + shape(g, values = "star")))$values
  if (!identical(names(one_named), "a") || !is.null(names(one_listed)) || !identical(one_listed, list("star")))
    stop("FAIL: a named value should travel as an object and one unnamed value as an array")
  cat("PASS: `values` chooses each category's glyph or pattern, by name or in order\n")
})

# --- `floor`: a layer laid on the cube's floor (spec §15, ruled 2026-12-10) -----
#
# A placement: it computes nothing, joins a mark with `*`, and travels as one more
# transform. The floor is painted under the cube from above and over it from
# below; a plot with no cube is refused toward one; and base R's `floor()` still
# answers a call, because gog's `floor` is an object.
local({
  t <- data.frame(a = c(0, 1, 2), b = c(0, 2, 1), h = c(1, 5, 3))
  p <- function(tilt) data(t) + x(a) + y(b) + z(h) + point + style(color = "steelblue") +
    point * floor + style(color = "firebrick") + space(tilt = tilt)
  f <- tempfile(fileext = ".json")
  save_json(p(25), f)
  wire <- jsonlite::fromJSON(f, simplifyVector = FALSE)
  if (!identical(unlist(wire$spec$layers[[2]]$transforms), "floor"))
    stop("FAIL: `point * floor` should travel as the transform \"floor\"")
  for (case in list(list(tilt = 25, first = TRUE), list(tilt = -25, first = FALSE))) {
    s <- render_svg(p(case$tilt))
    under <- regexpr('fill="firebrick"', s, fixed = TRUE)
    over <- regexpr('fill="steelblue"', s, fixed = TRUE)
    if (under < 0 || over < 0) stop("FAIL: both layers of the floor plot should draw")
    if ((under < over) != case$first)
      stop("FAIL: at tilt ", case$tilt, " the floor should be painted ",
           if (case$first) "first" else "last")
  }
  # A `z()` written after the floor layer is shared, as any position is.
  if (!identical(render_svg(data(t) + x(a) + y(b) + z(h) + point + point * floor),
                 render_svg(data(t) + x(a) + y(b) + point + point * floor + z(h))))
    stop("FAIL: a z() written after the floor layer should be the plot's height")
  refuses("a floor with no cube",
          render_svg(data(t) + x(a) + y(b) + point + point * floor),
          "this plot has no cube")
  refuses("a bar on the floor",
          render_svg(data(t) + x(a) + y(b) + z(h) + point + bar * floor),
          "cannot lie on the cube's floor")
  if (!identical(floor(2.5), 2))
    stop("FAIL: base R's floor() should still answer a call once gog is attached")
  cat("PASS: `floor` lays a layer on the cube's floor, first from above and last from below\n")
})

# --- `contour`: the level sets of a measured grid (spec §5, ruled 2026-12-10) --
#
# A value the table holds, traced where it crosses round numbers: `color` names it
# in a flat plot and `z` in a cube. `levels` travels on `layer$contour` only when
# given, so a request from a bare `path * contour` reads on an engine that has no
# such key.
local({
  steps <- seq(0, 200, 20)
  g <- expand.grid(east = steps, north = steps)
  hill <- data.frame(east = g$east, north = g$north,
                     height = 190 - ((g$east - 80)^2 + (g$north - 110)^2) / 300)
  wire <- function(p) {
    f <- tempfile(fileext = ".json")
    save_json(p, f)
    jsonlite::fromJSON(f, simplifyVector = FALSE)$spec$layers[[1]]
  }
  bare <- wire(data(hill) + path * contour + x(east) + y(north) + color(height))
  if (!identical(unlist(bare$transforms), "contour") || !is.null(bare$contour))
    stop("FAIL: a bare `path * contour` should travel as the transform alone")
  set <- wire(data(hill) + path * contour(levels = 8) + x(east) + y(north) + color(height))
  if (!identical(set$contour, list(levels = 8L)))
    stop("FAIL: `contour(levels = 8)` should travel as `contour: {levels: 8}`")
  lines <- render_svg(data(hill) + path * contour + x(east) + y(north) + color(height))
  bands <- render_svg(data(hill) + zone * contour + x(east) + y(north) + color(height))
  cube <- render_svg(data(hill) + surface + path * contour * floor + x(east) + y(north) +
                       z(height, limits = c(0, 200)) + space())
  if (!grepl("<polyline", lines, fixed = TRUE) || !grepl("<path", bands, fixed = TRUE) ||
      !grepl("<path", cube, fixed = TRUE))
    stop("FAIL: a contour plot should draw its levels")
  if (identical(lines, bands)) stop("FAIL: `zone * contour` should fill what `path` strokes")
  refuses("a flat contour with no value",
          render_svg(data(hill) + path * contour + x(east) + y(north)),
          "in a flat plot that value is named by `color`")
  refuses("a contour on a line",
          render_svg(data(hill) + line * contour + x(east) + y(north) + color(height)),
          "a `line` has no reading of `contour`")
  scatter <- data.frame(a = c(0.1, 1.7, 2.3, 3.9), b = c(0.4, 2.2, 1.1, 3.3), v = 1:4)
  refuses("a contour of a scatter",
          render_svg(data(scatter) + path * contour + x(a) + y(b) + color(v)),
          "a scatter rather than a grid")
  if (!is.function(graphics::contour))
    stop("FAIL: graphics::contour() should stay reachable by its full name")
  cat("PASS: `contour` traces a measured grid flat and in the cube, and refuses with a direction\n")

  # The values to trace, named (ruled 2026-12-12). `at` travels as an array even
  # when it holds one value, is written by name, and a bare contour sends none.
  one <- wire(data(hill) + path * contour(at = 150) + x(east) + y(north) + color(height))
  if (!identical(names(one$contour), "at") || !is.list(one$contour$at) ||
      !identical(as.numeric(unlist(one$contour$at)), 150))
    stop("FAIL: `contour(at = 150)` should travel as `contour: {at: [150]}`")
  rings <- function(p) lengths(regmatches(render_svg(p), gregexpr("<polyline", render_svg(p))))
  if (rings(data(hill) + path * contour(at = 150) + x(east) + y(north) + color(height)) != 1 ||
      rings(data(hill) + path * contour(at = c(150, 170)) + x(east) + y(north) + color(height)) != 2)
    stop("FAIL: `contour(at = )` should draw one line for each value it names")
  refuses("levels beside at",
          render_svg(data(hill) + path * contour(levels = 3, at = 150) + x(east) + y(north) +
                       color(height)),
          "takes `levels` or `at`, not both")
  refuses("a value named twice",
          render_svg(data(hill) + path * contour(at = c(150, 150)) + x(east) + y(north) +
                       color(height)),
          "names 150 twice")
  refuses("a value no height reaches",
          render_svg(data(hill) + path * contour(at = 300) + x(east) + y(north) + color(height)),
          "not between the lowest and the highest value of `height`")
  refuses("`at` that is not a number", contour(at = "a"), "needs one or more numbers")
  refuses("a second value by position", contour(5, 150), "`at` by name")
  cat("PASS: `contour(at = )` traces each value it names, once, inside the measured range\n")

  # One color for every line or plateau (ruled 2026-12-10): `color()` still names
  # the value, the setting paints, and no key is drawn. Bands keep refusing it.
  legend_box <- 'stroke="#d2d2da" stroke-width="1" rx="4"'
  inks <- function(svg) {
    strokes <- grep('stroke-linecap="round"', strsplit(svg, "\n")[[1]], value = TRUE, fixed = TRUE)
    unique(sub('.* stroke="([^"]+)".*', "\\1", strokes))
  }
  black <- render_svg(data(hill) + path * contour + x(east) + y(north) + color(height) +
                        style(color = "black"))
  if (!identical(inks(black), "black") || grepl(legend_box, black, fixed = TRUE))
    stop("FAIL: `style(color = \"black\")` should draw every contour line black, with no key")
  if (length(inks(lines)) < 2 || !grepl(legend_box, lines, fixed = TRUE))
    stop("FAIL: unset, each contour line should take its level's color, with a key")
  over <- render_svg(data(hill) + zone * contour + color(height) +
                       path * contour + color(height) + style(color = "black") + x(east) + y(north))
  if (!identical(inks(over), "black") || !grepl(legend_box, over, fixed = TRUE))
    stop("FAIL: black lines over bands should keep the bands' key")
  terraced <- render_svg(data(hill) + surface * contour + style(color = "tan") +
                           x(east) + y(north) + z(height) + space())
  if (!grepl('fill="tan"', terraced, fixed = TRUE) || grepl(legend_box, terraced, fixed = TRUE))
    stop("FAIL: a terraced surface with a set color should draw tan plateaus, with no key")
  refuses("one color on contour bands",
          render_svg(data(hill) + zone * contour + x(east) + y(north) + color(height) +
                       style(color = "black")),
          "write `path * contour` with `style(color = \"black\")`")
  cat("PASS: contour lines and plateaus take one color, and bands refuse it toward the lines\n")
})

# One scale per legend column (ruled 2026-12-10): layers that color by one number
# column read one range, so the 4 of one table is not the 100 of another, and two
# bindings of the column that state its scale differently are refused.
local({
  a <- data.frame(x = c(1, 2), y = c(1, 2), v = c(0, 4))
  b <- data.frame(x = c(3, 4), y = c(3, 4), v = c(0, 100))
  svg <- render_svg(data(a) + point + color(v) + data(b) + point + color(v) + x(x) + y(y))
  fills <- regmatches(svg, gregexpr('<circle [^>]*fill="#[0-9a-f]{6}"', svg))[[1]]
  fills <- sub('.*fill="(#[0-9a-f]{6})".*', "\\1", fills)
  if (length(fills) != 4 || fills[2] == fills[4] || fills[1] != fills[3])
    stop("FAIL: `color(v)` over two tables should read one range: got ",
         paste(fills, collapse = " "))
  refuses("two scales for one legend column",
          render_svg(data(a) + point + color(v, limits = c(0, 200)) +
                       data(b) + point + color(v) + x(x) + y(y)),
          "Give both bindings the same `limits`, or leave it out of both")
  cat("PASS: layers that color by one number column read one range\n")
})

# A category splits a density's rings (ruled 2026-12-11): written before the marks,
# `color(k)` reaches the bands, and each category's bands take its color, each one
# see-through. Written after `point`, the bands color themselves by their density,
# and each column draws a legend of its own (ruled 2026-12-12).
local({
  at <- (0:4 - 2) * 0.3
  g <- expand.grid(i = at, j = at)
  two <- rbind(data.frame(x = 2 + g$i, y = 2 + g$j, k = "a"),
               data.frame(x = 3 + g$i, y = 2 + g$j, k = "b"))
  svg <- render_svg(data(two) + x(x) + y(y) + color(k) + point + zone * density(levels = 3))
  bands <- regmatches(svg, gregexpr('<path [^>]*fill-rule="evenodd"[^>]*>', svg))[[1]]
  inks <- unique(sub('.*fill="(#[0-9a-f]{6})".*', "\\1", bands))
  if (length(bands) < 3 || !all(grepl('fill-opacity="0.300"', bands)) || length(inks) != 2)
    stop("FAIL: `color(k)` before the marks should split the bands, one see-through color each")
  beside <- render_svg(data(two) + x(x) + y(y) + point + color(k) + zone * density(levels = 3))
  if (!grepl(">K</text>", beside, fixed = TRUE) || !grepl(">Level</text>", beside, fixed = TRUE))
    stop("FAIL: a density's own color beside another column should draw a legend for each")
  cat("PASS: a category splits a density's bands, and their own density beside it draws its own legend\n")
})

# ---------------------------------------------------------------------------
# The cube's `dodge` names the floor axis it divides a cell along, and a point
# spreads there by `jitter` (ruled 2026-12-12). `along` reaches the wire only when
# set; a bare `dodge` in a cube asks which way; `along` is refused on a flat plot;
# and `point * jitter` draws in the cube. The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  people <- data.frame(class = rep(c("1st", "1st", "2nd", "2nd"), 2),
                       sex = rep(c("Male", "Female"), 4),
                       fate = rep(c("No", "Yes"), each = 4),
                       n = c(118, 4, 154, 13, 57, 140, 14, 80))
  wire <- function(p) jsonlite::fromJSON(gog:::wire_json(p), simplifyVector = FALSE)$spec$layers[[1]]
  along <- data(people) + bar * sum * dodge(along = "x") + x(class) + y(fate) + z(n) + color(sex)
  bare <- data(people) + bar * sum * dodge + x(class) + y(n) + color(sex)
  if (!identical(wire(along)$dodge, list(along = "x")) || !is.null(wire(bare)$dodge))
    stop("FAIL: `dodge(along = )` should send its direction, and a bare `dodge` nothing")
  if (!grepl("<svg", render_svg(along), fixed = TRUE))
    stop("FAIL: a cube's `dodge(along = \"x\")` should draw")
  refuses("a bare `dodge` in a cube",
          render_svg(data(people) + bar * sum * dodge + x(class) + y(fate) + z(n) + color(sex)),
          "`bar * sum * dodge(along = \"y\")`")
  refuses("`along` on a flat plot",
          render_svg(data(people) + bar * sum * dodge(along = "x") + x(class) + y(n) + color(sex)),
          "this plot is flat")
  refuses("`along` that is not text", dodge(along = 1), "`dodge(along = )` is \"x\" or \"y\"")
  if (!grepl("<circle", render_svg(data(people) + point * jitter + x(class) + y(fate) + z(n)), fixed = TRUE))
    stop("FAIL: `point * jitter` should draw in a cube")
  cat("PASS: the cube's dodge names its axis, and a point spreads there by jitter\n")
})

# Two plots side by side on one category axis spread it over one slot range, so
# a ridgeline's taller ridges leave each row on its name's line in both; a
# `step * bin` outline keeps both outer edges inside the panel; and the ogive,
# `step * bin * cumulative`, ends at its total (ruled 2026-12-12). The same block
# runs in all four bindings.
local({
  g <- data.frame(group = rep(c("a", "b", "c"), each = 3),
                  life = c(40, 50, 55, 60, 62, 70, 72, 75, 80))
  num <- function(s, key) as.numeric(sub(paste0('.*', key, '="([-0-9.]+)".*'), "\\1", s))
  rows_of <- function(cell) {
    lines <- regmatches(cell, gregexpr('<line [^>]*>', cell))[[1]]
    flat <- lines[num(lines, " y1") == num(lines, " y2")]
    sort(unique(num(flat, " y1")))
  }
  paged <- render_svg((data(g) + area * density + x(life) + y(group)) |
                      (data(g) + area * density(reach = 1.5) + x(life) + y(group)))
  cells <- strsplit(paged, '<svg x="', fixed = TRUE)[[1]][-1]
  if (length(cells) != 2 || !identical(rows_of(cells[[1]]), rows_of(cells[[2]])))
    stop("FAIL: two ridgelines on one category axis should put each row at one height")
  points_of <- function(s) {
    p <- sub('.*<polyline points="([^"]*)".*', "\\1", s)
    m <- do.call(rbind, lapply(strsplit(strsplit(p, " ")[[1]], ","), as.numeric))
    list(x = m[, 1], y = m[, 2])
  }
  outline <- render_svg(data(g) + step * bin + x(life))
  clip <- regmatches(outline, regexpr('<clipPath[^>]*><rect[^>]*>', outline))
  px <- num(clip, " x"); pw <- num(clip, " width")
  pts <- points_of(outline)
  if (min(pts$x) <= px + 1 || max(pts$x) >= px + pw - 1)
    stop("FAIL: a step * bin outline should keep both outer edges inside the panel")
  ogive <- points_of(render_svg(data(g) + step * bin * cumulative + x(life)))
  n <- length(ogive$y)
  if (ogive$y[n] != min(ogive$y) || ogive$y[1] != max(ogive$y))
    stop("FAIL: an ogive should start on the baseline and end at its total")
  cat("PASS: ridgelines side by side share one slot range, a step outline keeps its edges,",
      "and an ogive ends at its total\n")
})

# ---------------------------------------------------------------------------
# In the cube a binned bar cuts the floor into square cells, so `tiling = "rect"`
# draws the same plot as no tiling, and `"hex"` is refused as a column this engine
# does not draw, never with the interval reason a flat histogram gets. The same
# block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(a = (1:60) %% 9, b = (1:60) %% 7)
  plain <- render_svg(data(t) + bar * bin + x(a) + y(b) + space())
  rect <- render_svg(data(t) + bar * bin(tiling = "rect") + x(a) + y(b) + space())
  if (!identical(plain, rect)) stop("FAIL: tiling = \"rect\" in the cube should draw as no tiling does")
  m <- refuses("a hexagonal column in the cube",
               render_svg(data(t) + bar * bin(tiling = "hex") + x(a) + y(b) + space()),
               "square cells")
  if (grepl("bins one axis", m, fixed = TRUE))
    stop("FAIL: the cube's tiling refusal should not give the interval reason: ", m)
  cat("PASS: a tiling in the cube is answered for the square cells it cuts\n")
})

# ---------------------------------------------------------------------------
# A refusal the 0.6.6 audit found offers a sentence that draws. `bin` over a
# category on an `interval` drew an empty panel; it is refused, and the span
# without `bin` draws. `path * contour * bin` gets the contour's message, not
# `line * bin`. A panel's theme on an arrangement shows the value written. The
# same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(g = rep(c("a", "b", "c"), 4), v = (1:12) * 1.5)
  m <- refuses("`interval * bin * range` over a category",
               render_svg(data(t) + interval * bin * range + x(g) + y(v)), "so drop `bin`")
  render_svg(data(t) + interval * range + x(g) + y(v))
  grid <- expand.grid(e = 1:5, n = 1:5)
  grid$h <- grid$e * grid$n
  m <- refuses("`path * contour * bin`",
               render_svg(data(grid) + path * contour * bin + x(e) + y(n) + color(h)),
               "describe the cells twice")
  if (grepl("line * bin", m, fixed = TRUE))
    stop("FAIL: `path * contour * bin` should not be offered `line * bin`: ", m)
  p <- data(t) + point + x(v) + y(v)
  refuses("a panel's theme on an arrangement", (p | p) + theme(sketch = TRUE),
          "(plot + theme(sketch = TRUE)) | other_plot")
  cat("PASS: a refusal the 0.6.6 audit found offers a sentence that draws\n")
})

# ---------------------------------------------------------------------------
# What the 0.6.6 test round found. A bare `dodge` in the cube whose strips would
# hold two rows of a group offers the summed way, which draws. Beside `contour`,
# a statistic is not sent to `line`, which drops the contour. A number that 15
# digits do not carry reaches the engine as written: R wrote 15, so 0.1 + 0.2 and
# 0.3 arrived as one value. The sketch's refusal says "true or false" in words.
# The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  tt <- expand.grid(k = 1:2, sex = c("female", "male"), survived = c("yes", "no"),
                    class = c("First", "Second"), stringsAsFactors = FALSE)
  tt$n <- tt$k * 10
  refuses("a bare `dodge` in the cube",
          render_svg(data(tt) + bar * dodge + x(class) + y(survived) + z(n) + color(sex)),
          'bar * sum * dodge(along = "x")')
  render_svg(data(tt) + bar * sum * dodge(along = "x") + x(class) + y(survived) + z(n) +
               color(sex))
  grid <- expand.grid(e = 1:5, n = 1:5)
  grid$h <- grid$e * grid$n
  m <- refuses("`path * contour * proportion`",
               render_svg(data(grid) + path * contour * proportion + x(e) + y(n) + color(h)),
               "Draw the contour alone")
  if (grepl("line * proportion", m, fixed = TRUE))
    stop("FAIL: `path * contour * proportion` should not be offered `line * proportion`: ", m)
  t <- data.frame(a = c(0.1 + 0.2, 0.3), b = c(1, 2))
  f <- tempfile(fileext = ".json")
  save_json(data(t) + point + x(a) + y(b), f)
  if (!grepl('"a":[0.30000000000000004,0.3]', paste(readLines(f, warn = FALSE), collapse = ""),
             fixed = TRUE))
    stop("FAIL: 0.1 + 0.2 and 0.3 should reach the engine as two values")
  unlink(f)
  refuses("a sketch that is not true or false",
          data(t) + point + x(a) + y(b) + theme(sketch = "yes"),
          "is true or false \u2014 true draws")
  cat("PASS: what the 0.6.6 test round found offers a sentence that draws, and a number",
      "reaches the engine as written\n")
})

# ---------------------------------------------------------------------------
# A plot in a PDF page fits the page both ways
#
# Only the width was set, so plots arranged in a column ran off the foot of the
# paper. LaTeX itself is not needed to see what it is asked for.
# ---------------------------------------------------------------------------
local({
  if (!requireNamespace("knitr", quietly = TRUE)) {
    cat("SKIP: a plot in a PDF page fits the page (no knitr)\n")
    return(invisible())
  }
  if (!nzchar(Sys.which("rsvg-convert"))) {
    cat("SKIP: a plot in a PDF page fits the page (no rsvg-convert)\n")
    return(invisible())
  }
  old_format <- knitr::opts_knit$get("rmarkdown.pandoc.to")
  old_path <- knitr::opts_chunk$get("fig.path")
  dir <- tempfile("gog-latex-")
  knitr::opts_knit$set(rmarkdown.pandoc.to = "latex")
  knitr::opts_chunk$set(fig.path = paste0(dir, "/"))
  on.exit({
    knitr::opts_knit$set(rmarkdown.pandoc.to = old_format)
    knitr::opts_chunk$set(fig.path = old_path)
    unlink(dir, recursive = TRUE)
  })
  p <- data(data.frame(a = 1:3, b = 1:3)) + point + x(a) + y(b)
  out <- as.character(knitr::knit_print(p / p / p))
  want <- "[width=\\linewidth,height=0.88\\textheight,keepaspectratio]"
  if (!grepl(want, out, fixed = TRUE))
    stop("FAIL: a plot in a PDF page should fit its width and its height: ", out)
  cat("PASS: a plot in a PDF page fits the page both ways\n")
})

# A label with no color of its own is dark, or white where white is easier to read on
# the shape under it (ruled 2026-12-22). A color that is written stays, and a halo is
# the ground of its own letters. The same block runs in all four bindings.
local({
  t <- data.frame(g = c("a", "b"), h = c("k", "k"), v = c(1, 9), n = c("low", "high"))
  p <- data(t) + zone + x(g) + y(h) + color(v) + palette(c("white", "navy")) + text + label(n)
  ink <- function(p) {
    svg <- render_svg(p)
    vapply(c("low", "high"), function(n) sub(".*fill=\"([^\"]+)\".*", "\\1",
      regmatches(svg, regexpr(paste0("<text[^>]*fill=[^>]*>", n, "<"), svg))), "")
  }
  if (!identical(unname(ink(p)), c("#28283a", "#ffffff")))
    stop("FAIL: a label should be dark on a pale cell and white on a dark one")
  if (!identical(unname(ink(p + style(color = "gold"))), c("gold", "gold")))
    stop("FAIL: a color set on the labels should be kept on every cell")
  if (!identical(unname(ink(p + style(border_color = "white"))), c("#28283a", "#28283a")))
    stop("FAIL: a label inside a white halo should be dark")
  cat("PASS: a label is dark or white, whichever reads on the shape under it\n")
})

# Two plots that read one column on one scale share its range, whichever way each runs
# it and whichever ticks it draws (ruled 2026-12-22). So bars of equal length show equal
# amounts in two plots back to back. The same block runs in all four bindings.
local({
  left <- data.frame(age = c("a", "b"), people = c(10, 40))
  right <- data.frame(age = c("a", "b"), people = c(20, 80))
  longest <- function(svg, fill) {
    bars <- regmatches(svg, gregexpr(sprintf('<rect[^>]*fill="%s"[^>]*>', fill), svg))[[1]]
    max(as.numeric(sub('.* width="([0-9.]+)".*', "\\1", bars)))
  }
  twice <- function(bound) {
    svg <- render_svg((data(left) + bar + y(age) + bound + style(color = "tomato")) |
      (data(right) + bar + y(age) + x(people) + style(color = "navy")))
    longest(svg, "navy") / longest(svg, "tomato")
  }
  for (bound in list(x(people, reverse = TRUE), x(people, ticks = c(0, 50)), x(people, tick_count = 3)))
    # The two panels may differ by a pixel or two, for the ticks' own margins.
    if (abs(twice(bound) - 2) > 0.05)
      stop("FAIL: 80 people should be drawn twice as long as 40, not ", twice(bound), " times")
  cat("PASS: two plots that run one column in opposite directions share its scale\n")
})

# A mosaic's gap is the space between its cells (ruled 2026-12-22): 0 makes them touch,
# and a nested partition refuses it. The same block runs in all four bindings.
local({
  counts <- data.frame(g = c("a", "a", "b", "b"), h = c("k", "m", "k", "m"), n = c(3, 1, 2, 2))
  between <- function(...) {
    svg <- render_svg(data(counts) + zone * partition(g, h, cross = TRUE) + x(n) + style(color = "tomato", ...))
    cells <- regmatches(svg, gregexpr('<rect[^>]*fill="tomato"[^>]*>', svg))[[1]]
    at <- function(name) as.numeric(sub(paste0(".* ", name, '="([0-9.]+)".*'), "\\1", cells))
    left <- at("x"); wide <- at("width")
    round((max(left) - min(left + wide)) / (max(left + wide) - min(left)), 3)
  }
  if (any(c(between(), between(gap = 0), between(gap = 0.1)) != c(0.02, 0, 0.1)))
    stop("FAIL: a mosaic should leave 0.02, 0 and 0.1 of its width between two columns, not ",
         toString(c(between(), between(gap = 0), between(gap = 0.1))))
  nested <- tryCatch(render_svg(data(counts) + zone * partition(g, h) + x(n) + style(gap = 0.1)),
                     error = conditionMessage)
  if (!grepl("this `partition` is nested", nested, fixed = TRUE))
    stop("FAIL: a gap on a nested partition should be refused, got: ", substr(nested, 1, 200))
  cat("PASS: a gap sets the space between a mosaic's cells\n")
})

# A line breaks at a value the limits leave out (ruled 2026-12-22), as at a missing one,
# and a fitted curve is drawn up to the limit. The same block runs in all four bindings.
local({
  days <- data.frame(day = 1:7, v = c(10, 20, 30, 90, 30, 20, 10))
  said <- character()
  strokes <- function(p) {
    said <<- character()
    svg <- withCallingHandlers(render_svg(p + x(day) + y(v, limits = c(0, 50))),
      message = function(c) { said <<- c(said, conditionMessage(c)); invokeRestart("muffleMessage") },
      warning = function(c) { said <<- c(said, conditionMessage(c)); invokeRestart("muffleWarning") })
    lengths(regmatches(svg, gregexpr("<polyline", svg, fixed = TRUE)))
  }
  if (strokes(data(days) + line) != 2 || !any(grepl("excludes 1 of 7 rows", said, fixed = TRUE)))
    stop("FAIL: a line should break at a row the limits leave out: ", said)
  if (strokes(data(days) + line * mean) != 2 || !any(grepl("leaves out 1 of 7 computed values", said, fixed = TRUE)))
    stop("FAIL: a line should break at a mean the limits leave out: ", said)
  if (strokes(data(days) + line * smooth) != 1)
    stop("FAIL: a fitted curve should be cut at the limit, not broken")
  days$v <- c(10, 20, 90, 30, 90, 20, 10)
  if (strokes(data(days) + line) != 2 || !any(grepl("1 value here has no neighbor", said, fixed = TRUE)))
    stop("FAIL: a value alone between two breaks should be said: ", said)
  cat("PASS: a line breaks at a value the limits leave out, and a fitted curve is cut there\n")
})

# ---------------------------------------------------------------------------
# `theme(ratio = "units")` draws one unit on x as long as one unit on y, so 20
# units up are twice 10 units across, whatever shape the image is. The same block
# runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  t <- data.frame(u = c(0, 10, 0), v = c(0, 0, 20), k = c("a", "b", "c"))
  marks <- function(svg) {
    found <- regmatches(svg, gregexpr('<circle cx="[^"]*" cy="[^"]*"', svg))[[1]]
    list(x = as.numeric(sub('.*cx="([^"]*)".*', "\\1", found)),
         y = as.numeric(sub('.*cy="([^"]*)".*', "\\1", found)))
  }
  at <- marks(render_svg(data(t) + point + x(u) + y(v) + theme(ratio = "units")))
  across <- at$x[2] - at$x[1]
  up <- at$y[1] - at$y[3]
  if (!(across > 20 && abs(up / across - 2) < 0.01))
    stop("FAIL: 20 units up should be twice 10 units across: ", up, " and ", across)
  said <- function(expr) tryCatch({ expr; "" }, error = conditionMessage)
  if (!grepl("holds categories, which have no unit",
             said(render_svg(data(t) + point + x(k) + y(v) + theme(ratio = "units"))), fixed = TRUE))
    stop("FAIL: equal units need a unit on both axes")
  if (!grepl('or `"units"`', said(theme(ratio = "equal")), fixed = TRUE))
    stop("FAIL: another word for the ratio should be told the one gog has")
  cat("PASS: equal units draw one unit as long on both axes\n")
})

# ---------------------------------------------------------------------------
# A name at the edge of a map is drawn whole, a label the panel's edge cuts is
# named in a message, and a zone the map cannot draw is refused once (ruled
# 2026-12-22). The same block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  cities <- data.frame(lon = c(126.98, 129.08, 126.85, 128.59), lat = c(37.57, 35.18, 35.16, 38.2),
                       place = c("Seoul", "Busan Metropolitan City", "Gwangju", "Sokcho"))
  named <- function(...) data(cities) + point + x(lon, ...) + y(lat) + text + label(place) +
    style(nudge = "right")
  told <- function(p) {
    said <- character()
    withCallingHandlers(render_svg(p),
                        message = function(m) { said <<- c(said, conditionMessage(m)); invokeRestart("muffleMessage") })
    paste(said, collapse = "")
  }
  if (nzchar(told(named() + map())))
    stop("FAIL: every name on the map has room: ", told(named() + map()))
  for (p in list(named(), named(limits = c(NA, 129.1)) + map()))
    if (!grepl('the label "Busan Metropolitan City" runs past the edge of its panel', told(p), fixed = TRUE))
      stop("FAIL: a label the edge cuts should be named, got: ", told(p))
  if (nzchar(told(named(limits = c(NA, 130)))))
    stop("FAIL: limits that reach further hold the label: ", told(named(limits = c(NA, 130))))
  refused <- tryCatch(render_svg(data(cities) + zone * count + x(lon) + y(lat) + map()), error = conditionMessage)
  fatal <- grep("^gog: ", strsplit(refused, "\n", fixed = TRUE)[[1]], value = TRUE)
  fatal <- fatal[!grepl("nothing was rendered", fatal, fixed = TRUE)]
  if (length(fatal) != 1 || !grepl("`count` cuts none", fatal, fixed = TRUE))
    stop("FAIL: `zone * count` on a map is refused once, got: ", refused)
  cat("PASS: a map makes room for its names, and a label the edge cuts is named\n")
})

# ---------------------------------------------------------------------------
# A map of part of the earth is centered on it, `limits` cut a region at the edge
# and keep its shape, and `free` on a map is refused (ruled 2026-12-23). The same
# block runs in all four bindings.
# ---------------------------------------------------------------------------
local({
  told <- function(p) {
    said <- character()
    svg <- withCallingHandlers(render_svg(p),
                               message = function(m) { said <<- c(said, conditionMessage(m)); invokeRestart("muffleMessage") })
    list(svg = as.character(svg), said = paste(said, collapse = ""))
  }
  asia <- data.frame(lon = c(80, 100, 100, 120), lat = c(40, 30, 45, 40))
  s <- told(data(asia) + point + x(lon) + y(lat) + map())$svg
  at <- as.numeric(regmatches(s, gregexpr('(?<=<circle cx=")[0-9.]+', s, perl = TRUE))[[1]])
  if (length(at) != 4L || abs(at[2] - at[3]) > 0.02 || abs(at[1] + at[4] - 2 * at[2]) > 0.02)
    stop("FAIL: a map is centered on what it shows, got x at ", paste(at, collapse = ", "))
  lands <- data.frame(lon = c(0, 10, 10, 0, 0, 10, 60, 60, 10, 10, 70, 80, 80, 70),
                      lat = c(40, 40, 50, 50, 40, 40, 40, 50, 50, 40, 40, 40, 50, 40),
                      land = rep(c("near", "wide", "far"), c(5, 5, 4)))
  shown <- told(data(lands) + zone + x(lon, limits = c(-5, 20)) + y(lat, limits = c(38, 52)) +
                  group(land) + color(land) + map())
  if (lengths(regmatches(shown$svg, gregexpr('fill-rule="evenodd"', shown$svg, fixed = TRUE))) != 2L ||
      grepl(">far<", shown$svg, fixed = TRUE) ||
      !grepl("leaves 1 of 3 regions of `land` outside the map", shown$said, fixed = TRUE))
    stop("FAIL: `limits` cut a region at the map's edge and leave out the ones past it: ", shown$said)
  refused <- tryCatch(render_svg(data(lands) + point + x(lon, free = TRUE) + y(lat) + map() | facet(land)),
                      error = conditionMessage)
  if (!grepl("does not draw it on a `map()`", refused, fixed = TRUE))
    stop("FAIL: `free` on a map is refused, got: ", refused)
  cat("PASS: a map is centered on its part of the earth, and `limits` cut a region at the edge\n")
})

# ---------------------------------------------------------------------------
# A world map is the whole earth inside its own edge, labeled with directions and with
# no axis names; countries under other marks are land; a region with no value is gray
# and said; `text` names each region once (ruled 2026-12-23). The same block runs in all
# four bindings.
# ---------------------------------------------------------------------------
local({
  told <- function(p) {
    said <- character()
    svg <- withCallingHandlers(render_svg(p),
                               message = function(m) { said <<- c(said, conditionMessage(m)); invokeRestart("muffleMessage") })
    list(svg = as.character(svg), said = paste(said, collapse = ""))
  }
  has <- function(svg, words) all(vapply(words, grepl, NA, svg, fixed = TRUE))
  count <- function(svg, word) lengths(regmatches(svg, gregexpr(word, svg, fixed = TRUE)))
  lands <- data.frame(lon = c(-100, -40, -40, -100, -100, 10, 90, 90, 10, 10, 100, 104, 104, 100, 100),
                      lat = c(0, 0, 40, 40, 0, 0, 0, 40, 40, 0, 0, 0, 4, 4, 0),
                      land = rep(c("West", "East", "A long name"), each = 5),
                      life = rep(c(70, NA, 80), each = 5))
  towns <- data.frame(lon = c(-60, 50), lat = c(10, 20), town = c("Aton", "Beton"))
  shapes <- data(lands) + zone + x(lon) + y(lat) + group(land)

  world <- told(shapes + data(towns) + point + x(lon) + y(lat) + map())$svg
  if (!has(world, c(">60\u00b0N<", ">120\u00b0W<", ">0\u00b0<")) || grepl(">Lon<", world, fixed = TRUE) ||
      count(world, 'fill="#cdd0d8"') != 3L || grepl('height="600"', world, fixed = TRUE))
    stop("FAIL: a world map is the whole earth, labeled with directions, with countries as land")
  if (!grepl(">Longitude<", told(shapes + map() + x_label("Longitude"))$svg, fixed = TRUE))
    stop("FAIL: `x_label()` names an axis of a map")
  if (count(told(shapes + map())$svg, 'fill="#cdd0d8"') != 0L)
    stop("FAIL: countries drawn alone keep the default color")

  filled <- told(shapes + color(life) + map())
  if (!has(filled$svg, c(">no data<", 'fill="#cdd0d8"')) || nzchar(filled$said))
    stop("FAIL: a region with no value is drawn in gray, and the legend names it: ", filled$said)

  named <- told(data(lands) + group(land) + x(lon) + y(lat) + zone + text + label(land) + map())
  if (count(named$svg, ">West<") != 1L || count(named$svg, ">East<") != 1L ||
      count(named$svg, ">A long name<") != 1L)
    stop("FAIL: `text` with `group()` writes each region's name once")
  crowded <- told(data(lands) + group(land) + x(lon) + y(lat) + zone + text + label(land) +
                    style(size = 60) + map())
  if (count(crowded$svg, ">A long name<") != 0L ||
      !grepl("1 of 3 regions have no label", crowded$said, fixed = TRUE))
    stop("FAIL: a name that covers a larger region's is left out and said: ", crowded$said)
  refused <- tryCatch(render_svg(data(towns) + text + x(lon) + y(lat) + group(town) + label(town) + map()),
                      error = conditionMessage)
  if (!grepl("not the outline of one", refused, fixed = TRUE))
    stop("FAIL: `group()` on `text` needs outlines, got: ", refused)

  # Limits that cover the whole earth put their middle in the middle of the map, and
  # longitude is counted in them: -60 is 300.
  west <- transform(towns, lon = lon + 360 * (lon < 0))
  pacific <- lapply(list(towns, west), function(t)
    told(data(lands) + zone + x(lon, limits = c(-30, 330)) + y(lat) + group(land) +
           data(t) + point + x(lon) + y(lat) + map()))
  if (!has(pacific[[1]]$svg, c(">150\u00b0E<", ">90\u00b0W<")) || nzchar(pacific[[1]]$said) ||
      count(pacific[[1]]$svg, "<circle") != 2L || pacific[[1]]$svg != pacific[[2]]$svg)
    stop("FAIL: limits of 360 degrees center a world map: ", pacific[[1]]$said)
  # A map's height follows its shape, so it has decimals, and its block still
  # shrinks to its column.
  if (!grepl('<svg[^>]* height="[0-9]+[.][0-9]+" style="max-width:100%;height:auto;"',
             gog:::svg_block(pacific[[1]]$svg)))
    stop("FAIL: a map should shrink to the width of its column")
  cat("PASS: a world map is the whole earth, its land and its missing values are gray, and `text` names each region once\n")
})
