# llms.R — write `llms.txt`, the book in brief for an AI assistant.
#
# An assistant asked for a plot in R or Python writes ggplot2 or matplotlib by
# habit, because gog is too new to be in what it learned. `llms.txt` at the
# book's root (the convention of llmstxt.org) is one plain-text page it can be
# pointed at: the vocabulary, how to install and load gog and read a table in
# each language, four of the book's sentences in all four languages, the ggplot2
# phrasebook, the matplotlib and seaborn phrasebook, and a link to every chapter.
#
# Nothing in it is written twice. The vocabulary is the kernel table in
# `grammar.qmd`; the sentences are whole chunks of the book, each with the
# read-aloud sentence printed under it; the other three spellings come from the
# translators that make the book's language tabs; the install lines are the
# code blocks of each language chapter's first section; the lines that read a
# table are those of `book-data.qmd`; JavaScript's import line is built from the
# words its sentences use and the package's export list; and the two phrasebook
# parts are `phrasebook.qmd` and `phrasebook-matplotlib.qmd` themselves. A sentence that leaves the book, or a translation
# that is refused, stops the script with a message rather than publishing a
# stale page. Only the few lines in `intro` below are written here.
#
# Run after a full render (`post-render` in `_quarto.yml`), and by hand:
#   Rscript R/llms.R [output-file]        # from book/; default _book/llms.txt

# The page is the English book's. A translated edition renders a copy of the
# book in a temporary folder (`i18n/render-editions.R`, which names the
# edition's language), and writes no page of its own.
if (nzchar(Sys.getenv("GOG_BOOK_LANG"))) quit(save = "no")

# Under `quarto preview`, a render of one chapter runs this too; the page is
# rewritten only by a render of the whole book, or when run by hand.
if (nzchar(Sys.getenv("QUARTO_PROJECT_OUTPUT_DIR")) &&
    !identical(Sys.getenv("QUARTO_PROJECT_RENDER_ALL"), "1")) {
  quit(save = "no")
}

proj_root <- normalizePath("..")
site <- "https://psychometrician.github.io/gog-book/"

# The interpreter the translator runs under, found as `R/python.R` finds it.
# That file also reads the book's table, which this script does not need.
py_exe <- Sys.getenv("GOG_BOOK_PYTHON", unset = "")
if (!nzchar(py_exe) && dir.exists(file.path(proj_root, "book", ".venv", "bin"))) {
  py_exe <- file.path(normalizePath(file.path(proj_root, "book", ".venv", "bin")), "python")
}
if (!nzchar(py_exe)) py_exe <- Sys.which("python3")
source("R/tabs.R")

args <- commandArgs(trailingOnly = TRUE)
out_dir <- Sys.getenv("QUARTO_PROJECT_OUTPUT_DIR", unset = "_book")
out <- if (length(args)) args[[1]] else file.path(out_dir, "llms.txt")

read <- function(path) readLines(path, warn = FALSE, encoding = "UTF-8")

# A link in the book's source, made a link on the published site.
absolute <- function(text, from = "", page = "phrasebook.html") {
  text <- gsub("\\]\\((?!https?:)([^)#]*?)\\.qmd(#[^)]*)?\\)",
               paste0("](", site, from, "\\1.html\\2)"), text, perl = TRUE)
  text <- gsub("\\]\\(#([^)]*)\\)", paste0("](", site, from, page, "#\\1)"), text)
  text <- gsub(" ?\\[@[^]]*\\]", "", text)
  gsub("^(#+ .*?) \\{#[^}]*\\}$", "\\1", text, perl = TRUE)
}

# The section of a chapter that starts at `heading`, up to the next one as deep.
section <- function(lines, heading) {
  at <- which(startsWith(lines, heading))
  if (length(at) != 1) stop("llms.R: no single section starting '", heading, "'", call. = FALSE)
  level <- sub(" .*", "", heading)
  rest <- seq(at + 1, length(lines))
  end <- rest[grepl(paste0("^#{1,", nchar(level), "} "), lines[rest])][1]
  lines[at:(if (is.na(end)) length(lines) else end - 1)]
}

# ---- The vocabulary -------------------------------------------------------
grammar <- read("grammar.qmd")
top <- which(grammar == "| Kind | The words |")
rows <- grammar[(top + 2):length(grammar)]
rows <- rows[seq_len(which(!startsWith(rows, "|"))[1] - 1)]
if (length(rows) < 10) stop("llms.R: the kernel table in grammar.qmd was not found", call. = FALSE)
vocabulary <- vapply(strsplit(rows, " | ", fixed = TRUE), function(cell) {
  kind <- gsub("[|* ]", "", cell[1])
  words <- sub(" ?\\|$", "", cell[2])
  sprintf("- %s: %s", kind, words)
}, "")

# ---- Sentences, in four languages -----------------------------------------
# Each is found by one line of its chunk, and the whole chunk is taken.
examples <- list(
  c("first-plot.qmd", 'data(gapminder_2007) + point + x(gdp, scale = "log") + y(life) +'),
  c("summaries.qmd", 'title("The trend, and how precisely it is known")'),
  c("operators.qmd", "data(gapminder_2007) + bar * bin + x(life) | facet(continent)"),
  c("operators.qmd", "(data(gapminder_2007) + bar * bin * mean + x(gdp) + y(life) +")
)

chunk_with <- function(file, line) {
  lines <- read(file)
  opens <- which(lines == "```{r}")
  hits <- list()
  for (o in opens) {
    close <- o + which(lines[(o + 1):length(lines)] == "```")[1]
    code <- lines[(o + 1):(close - 1)]
    if (any(trimws(code) == trimws(line))) hits[[length(hits) + 1]] <- list(code = code, after = close)
  }
  if (length(hits) != 1) {
    stop("llms.R: ", length(hits), " chunks in ", file, " hold the line\n  ", line,
         "\nThe book has changed; choose the sentence again in `examples`.", call. = FALSE)
  }
  hit <- hits[[1]]
  code <- hit$code[!startsWith(hit$code, "#|")]
  # The read-aloud sentence printed under every drawn plot.
  tail <- paste(lines[(hit$after + 1):min(length(lines), hit$after + 12)], collapse = " ")
  gloss <- regmatches(tail, regexpr('\\*"Given [^"]*"\\*', tail))
  if (!length(gloss)) stop("llms.R: no read-aloud sentence under the chunk in ", file, call. = FALSE)
  list(code = paste(code, collapse = "\n"), gloss = gsub('^\\*"|"\\*$', "", gloss))
}

found <- lapply(examples, function(e) chunk_with(e[1], e[2]))
sources <- vapply(found, `[[`, "", "code")
python <- tab_translate(sources)
js <- tab_translate_js(sources)
julia <- tab_translate_jl(sources)
sentences <- unlist(lapply(seq_along(found), function(i) {
  spelled <- list(python[[i]], julia[[i]], js[[i]])
  if (!all(vapply(spelled, function(s) isTRUE(s$ok) && !nzchar(s$blocked), TRUE))) {
    stop("llms.R: a translator refused the sentence in ", examples[[i]][1], call. = FALSE)
  }
  c(sprintf("### %s", found[[i]]$gloss), "",
    "```r", sources[i], "```", "",
    "```python", python[[i]]$python, "```", "",
    "```julia", julia[[i]]$julia, "```", "",
    "```javascript", js[[i]]$js, "```", "")
}))

# ---- Installing and loading ------------------------------------------------
languages <- c(r = "R", python = "Python", julia = "Julia", javascript = "JavaScript")
install <- unlist(lapply(names(languages), function(lang) {
  lines <- section(read(file.path("bindings", paste0(lang, ".qmd"))),
                   "## Installing and loading gog")
  fences <- which(grepl("^```", lines))
  if (length(fences) < 4 || length(fences) %% 2) {
    stop("llms.R: the install section of bindings/", lang, ".qmd has no code", call. = FALSE)
  }
  blocks <- unlist(lapply(seq(1, length(fences), by = 2), function(k) {
    info <- sub("^```\\{?([A-Za-z]+).*", "\\1", lines[fences[k]])
    body <- lines[(fences[k] + 1):(fences[k + 1] - 1)]
    c(paste0("```", info), body[!startsWith(body, "#|")], "```", "")
  }))
  c(sprintf("### %s", languages[[lang]]), "",
    sprintf("The %s chapter: %sbindings/%s.html", languages[[lang]], site, lang), "", blocks)
}))

# ---- Reading a table -------------------------------------------------------
# The first line of each spelling in `book-data.qmd`'s "Reading a table".
reading <- paste(section(read("book-data.qmd"), "## Reading a table"), collapse = "\n")
fences <- c(r = "r", python = "python", julia = "julia", js = "javascript")
read_lines <- unlist(lapply(names(fences), function(lang) {
  found <- regmatches(reading, regexec(paste0("\\b", lang, ' = r"\\(([^\n]*)'), reading))[[1]]
  if (length(found) != 2 || !grepl("gog_table(", found[2], fixed = TRUE)) {
    stop("llms.R: no `", lang, "` line reading a table in book-data.qmd's \"Reading a table\"",
         call. = FALSE)
  }
  c(paste0("```", fences[[lang]]), found[2], "```", "")
}))

# JavaScript imports each word it uses. The words of the sentences below that
# the package exports, in the order the sentences first use them.
index <- paste(read(file.path(proj_root, "js-pkg", "gog", "src", "index.js")), collapse = "\n")
exported <- unlist(lapply(regmatches(index, gregexpr("export \\{[^}]*\\}", index))[[1]], function(block) {
  names <- trimws(strsplit(gsub("export \\{|\\}|//[^\n]*", "", block), ",")[[1]])
  sub(".* as ", "", names[nzchar(names)])
}))
# A word inside a string, or an option's name (`{ opacity: 0.3 }`), is not one.
code <- paste(vapply(js, `[[`, "", "js"), collapse = " ")
code <- gsub('"[^"]*"', '""', code)
code <- gsub("\\b[A-Za-z_]+\\s*:", ":", code)
used <- unique(c("gog_table", regmatches(code, gregexpr("\\b[A-Za-z_]+\\b", code))[[1]]))
imports <- used[used %in% exported]
import_line <- strwrap(sprintf('import { %s } from "grammar-of-graphics";', paste(imports, collapse = ", ")),
                       width = 78, exdent = 2)

# ---- The phrasebook --------------------------------------------------------
phrasebook <- read("phrasebook.qmd")
opening <- paste(phrasebook[seq_len(which(startsWith(phrasebook, "## "))[1] - 1)], collapse = " ")
ggplot2_version <- regmatches(opening, regexpr("ggplot2 [0-9][0-9.]*[0-9]", opening))
if (!length(ggplot2_version)) stop("llms.R: phrasebook.qmd names no ggplot2 version", call. = FALSE)
phrasebook <- phrasebook[which(startsWith(phrasebook, "## "))[1]:length(phrasebook)]
phrasebook <- sub("^## ", "### ", absolute(phrasebook))

# The matplotlib and seaborn phrasebook, from its first section, with the block
# that reads the tables its sentences name (`df`, `gm` and the others) above it.
mpl <- read("phrasebook-matplotlib.qmd")
mpl_first <- which(startsWith(mpl, "## "))[1]
mpl_opening <- mpl[seq_len(mpl_first - 1)]
mpl_versions <- regmatches(paste(mpl_opening, collapse = " "),
                           regexpr("matplotlib [0-9.]*[0-9], seaborn [0-9.]*[0-9] and pandas [0-9.]*[0-9]",
                                   paste(mpl_opening, collapse = " ")))
if (!length(mpl_versions)) {
  stop("llms.R: phrasebook-matplotlib.qmd names no matplotlib, seaborn and pandas versions",
       call. = FALSE)
}
mpl_open <- which(mpl_opening == "```python")
if (length(mpl_open) != 1) {
  stop("llms.R: phrasebook-matplotlib.qmd has no single block that reads its tables", call. = FALSE)
}
mpl_setup <- mpl_opening[mpl_open:(mpl_open + which(mpl_opening[-seq_len(mpl_open)] == "```")[1])]
mpl <- absolute(mpl[mpl_first:length(mpl)], page = "phrasebook-matplotlib.html")
mpl <- sub("^(#{2,}) ", "#\\1 ", mpl)

# ---- Every chapter ---------------------------------------------------------
files <- function(node) {
  if (is.character(node)) return(node[endsWith(node, ".qmd")])
  if (is.list(node)) return(unlist(lapply(node, files), use.names = FALSE))
  character()
}
config <- yaml::read_yaml("_quarto.yml")
chapters <- unique(files(config$book[c("chapters", "appendices")]))
chapters <- chapters[!startsWith(chapters, "parts/")]
contents <- vapply(chapters, function(file) {
  lines <- read(file)
  heading <- lines[startsWith(lines, "# ")][1]
  title <- trimws(sub(" \\{[^}]*\\}$", "", sub("^# ", "", heading)))
  sprintf("- [%s](%s%s)", gsub("`", "", title), site, sub("\\.qmd$", ".html", file))
}, "")

# ---- The page --------------------------------------------------------------
columns_of <- function(csv) {
  names <- paste0("`", names(utils::read.csv(csv, nrows = 1)), "`")
  paste(paste(names[-length(names)], collapse = ", "), "and", names[length(names)])
}

version <- sub("^Version: *", "", grep("^Version:", read(file.path(proj_root, "r-pkg", "gog", "DESCRIPTION")), value = TRUE))
intro <- c(
  "# gog",
  "",
  "> gog is a grammar of graphics for R, Python, Julia and JavaScript. A plot is",
  "> written as a sentence: a table, a mark, and channels, which map columns to",
  "> positions, colors and sizes. One engine draws every plot, so the same",
  "> sentence draws the same picture in all four languages.",
  "",
  sprintf("This page is generated from the gog book (%s), for gog %s.", site, version),
  "It is meant for AI assistants and other programs that write gog code.",
  "",
  "How to write a gog sentence, in brief:",
  "",
  "- A sentence starts with `data(table)` and adds words with `+`. A mark",
  "  (`point`, `line`, `bar`, ...) takes no parentheses: write `point`, not",
  "  `point()`. A mark has them only for an argument, as in",
  "  `box(whiskers = \"range\")`. A channel names a column: `x(gdp)`.",
  "- `*` attaches a transform to the mark before it: `bar * bin` is a histogram,",
  "  and `line * smooth` is a trend line.",
  "- `|` places panels or whole plots side by side, and `/` places them one",
  "  above the other. With `facet(column)` on the right they make panels.",
  "  Between two whole plots, put each plot in parentheses: `(a) | (b)`.",
  "- R writes a column as a bare name (`gdp`), Python and JavaScript write",
  "  `col.gdp`, and Julia writes `:gdp`.",
  "- JavaScript cannot give `+ * | /` a new meaning, so it spells them as six",
  "  words. `plot()` takes the words as arguments where R joins them with `+`,",
  "  and `layer(bar, bin)` is `bar * bin`. `across(col.g)` and `down(col.g)` are",
  "  `| facet(g)` and `/ facet(g)`, and `beside(a, b)` and `below(a, b)` place",
  "  whole plots.",
  "- gog is not ggplot2. There is no `ggplot()`, `aes()` or `geom_*()`. The",
  "  phrasebook below gives the gog sentence for the common ggplot2 calls, and",
  sprintf("  Coverage (%scoverage.html) lists what gog does not draw.", site),
  "- gog is not matplotlib or seaborn either. There is no figure or Axes to",
  "  create, and a column is `col.gdp`, never the string `\"gdp\"`. The second",
  "  phrasebook below does the same for matplotlib, seaborn and pandas.",
  ""
)

page <- c(
  intro,
  "## The vocabulary", "",
  "These are all of gog's words, by kind. Each language's helpers, such as",
  "`col` and `gog_table()`, are in its chapter.", "",
  vocabulary, "",
  "## Installing and loading gog", "",
  "In each language, install gog once, then load it in every session.", "",
  install,
  "## Reading the book's tables", "",
  "`gog_table()` reads any of the book's tables by name. The sentences below draw",
  sprintf("from `gapminder_2007`, one row for each country in 2007, with the columns %s.",
          columns_of("data/gapminder_2007.csv")),
  "Each language reads it in one line:", "",
  read_lines,
  "In JavaScript, one import line names every word a script uses. For the",
  "sentences below, it is:", "",
  "```javascript", import_line, "```", "",
  "## Sentences in four languages", "",
  "Each heading is the code under it, said in plain English.", "",
  sentences,
  "## From ggplot2 to gog", "",
  sprintf("This is the book's phrasebook (%sphrasebook.html), without its opening", site),
  sprintf("paragraphs. Its ggplot2 calls are those of %s.", ggplot2_version), "",
  phrasebook, "",
  "## From matplotlib and seaborn to gog", "",
  sprintf("This is the book's matplotlib and seaborn phrasebook (%sphrasebook-matplotlib.html),", site),
  sprintf("without its opening paragraphs. Its calls are those of %s.", mpl_versions),
  "Its gog sentences are written in Python, over tables read under these names:", "",
  mpl_setup, "",
  mpl, "",
  "## The chapters", "",
  "Every chapter of the book, in reading order.", "",
  contents
)

dir.create(dirname(out), showWarnings = FALSE, recursive = TRUE)
writeLines(page, out, useBytes = TRUE)
cat(sprintf("llms.R: wrote %s (%d lines)\n", out, length(page)))
