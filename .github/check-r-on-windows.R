# The R package where it meets the operating system, run on Windows by CI.
#
# The grammar and the engine draw the same bytes on every platform, and the
# Linux suite checks both. What differs on Windows is the edge between the
# package and the system: how R reads the engine's output, how it names files,
# and how text crosses between the two. No other job ran R on Windows, and
# r-universe builds the Windows binary without running the suite. So the 0.6.4
# Windows binary read the engine's SVG in lines of at most 8095 bytes, as R does
# there, and drew a line through 1,461 days with every point after the first cut
# swapped, while every check was green.
#
# Each block covers one such edge. The script loads the installed package and is
# run from a folder with no checkout above it, the way a user meets it. It runs
# on any platform, so it can be tried locally before CI runs it.

library(gog)

fail <- function(...) stop("FAIL: ", ..., call. = FALSE)
pass <- function(...) cat("PASS:", ..., "\n")
bytes_of <- function(s) charToRaw(enc2utf8(s))
read_raw <- function(path) readBin(path, "raw", file.size(path))

cli <- gog:::find_gog_cli()
cat("gog", format(packageVersion("gog")), "| engine", cli, "\n")
cat(R.version.string, "|", .Platform$OS.type, "| UTF-8 native:",
    l10n_info()[["UTF-8"]], "\n\n")

# The engine's own drawing of a file `save_json()` wrote, read as bytes.
engine_draws <- function(json_path) {
  out <- tempfile(fileext = ".svg")
  on.exit(unlink(out))
  status <- system2(cli, stdin = json_path, stdout = out, stderr = FALSE)
  if (!identical(as.integer(status), 0L))
    fail("the engine refused a file save_json() wrote: ", json_path)
  read_raw(out)
}

# A line through 2,000 points is one line of SVG far longer than 8095 bytes, and
# its request is one line of JSON as long. Both come back whole: every point's
# two numbers, no newline among them, and the bytes the engine itself draws.
n <- 2000
i <- seq_len(n)
long <- data.frame(day = i, temp = round(50 + 30 * sin(i / 58) + 10 * cos(i * 1.7), 2))
p <- data(long) + line + x(day) + y(temp)
svg <- render_svg(p)
points <- regmatches(svg, regexpr('points="[^"]*"', svg))
if (length(points) != 1L) fail("a line through ", n, " points drew no single polyline")
if (nchar(points, type = "bytes") <= 8095L)
  fail("the polyline is too short to test the 8095-byte cut")
numbers <- regmatches(points, gregexpr("-?[0-9.]+", points))[[1]]
if (length(numbers) != 2L * n)
  fail("a line through ", n, " points carries ", length(numbers), " numbers, not ", 2L * n)
if (grepl("\n", points, fixed = TRUE)) fail("a newline sits among the line's points")
json <- tempfile(fileext = ".json")
save_json(p, json)
if (file.size(json) <= 8095) fail("the saved request is too short to test the 8095-byte cut")
if (!identical(engine_draws(json), bytes_of(svg)))
  fail("render_svg() and the engine's drawing of save_json()'s file differ")
pass("a line through", n, "points comes back whole, from render_svg() and save_json()")

# A page whose rows can be read carries the table in its script, again as one
# long line. It has to parse as JSON, or the page cannot name a row.
page <- gog:::html_of(data(long) + point + x(day) + y(temp))
call <- grep("^mountReadout\\(", strsplit(page, "\n", fixed = TRUE)[[1]], value = TRUE)
if (length(call) != 1L) fail("the page of a ", n, "-row scatter carries no table to read")
table_json <- sub('^mountReadout\\("[^"]*", ', "", sub("\\);$", "", call))
if (nchar(table_json, type = "bytes") <= 8095L)
  fail("the page's table is too short to test the 8095-byte cut")
parsed <- tryCatch(jsonlite::fromJSON(table_json, simplifyVector = FALSE),
                   error = function(e) NULL)
if (is.null(parsed)) fail("the page's table is not valid JSON")
pass("a page carries its", n, "rows as JSON that parses")

# Files saved into a folder whose name has spaces, under a Korean title. The SVG
# file holds the bytes render_svg() returns, the PNG is a PNG, and the engine
# draws the JSON file as render_svg() does.
korean <- "기온" # "temperature"
folder <- file.path(tempdir(), "a folder with spaces")
dir.create(folder, showWarnings = FALSE)
small <- data.frame(a = c(1, 2, 3), b = c(2, 1, 3))
q <- data(small) + point + x(a) + y(b) + title(korean)
svg_q <- render_svg(q)
if (!grepl(korean, svg_q, fixed = TRUE)) fail("a Korean title did not come back from the engine")
svg_file <- file.path(folder, "plot one.svg")
save_svg(q, svg_file)
if (!identical(read_raw(svg_file), bytes_of(svg_q)))
  fail("save_svg() wrote other bytes than render_svg() returns")
png_file <- file.path(folder, "plot one.png")
save_png(q, png_file)
png_magic <- as.raw(c(0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a))
if (!file.exists(png_file) || !identical(readBin(png_file, "raw", 8L), png_magic))
  fail("save_png() wrote no PNG into a folder with spaces")
json_file <- file.path(folder, "plot one.json")
save_json(q, json_file)
if (!identical(engine_draws(json_file), bytes_of(svg_q)))
  fail("the engine's drawing of save_json()'s file differs from render_svg()")
pass("save_svg(), save_png() and save_json() write a Korean title into a folder with spaces")

# A column named in Korean goes out to the engine and comes back as the axis
# title. A column that is not there comes back in the refusal, which the engine
# writes to its error stream, and the message is still valid UTF-8.
named <- data.frame(a = c(1, 2, 3))
named[[korean]] <- c(2, 1, 3)
drawn <- eval(bquote(render_svg(data(named) + point + x(a) + y(.(as.name(korean))))))
if (!grepl(korean, drawn, fixed = TRUE)) fail("a Korean column name did not reach the axis title")
missing <- "없음" # "none"
said <- tryCatch({
  eval(bquote(render_svg(data(named) + point + x(a) + y(.(as.name(missing))))))
  ""
}, error = function(e) conditionMessage(e))
if (!nzchar(said)) fail("a column that is not in the table drew")
if (!validUTF8(said)) fail("the refusal is not valid UTF-8: ", said)
if (!grepl(missing, said, fixed = TRUE))
  fail("the refusal does not name the Korean column it could not find: ", said)
pass("a Korean column name reaches the axis, and a refusal names one intact")

cat("\nAll checks passed.\n")
