# cheatsheets/build.R: one source, four cheatsheets
#
#   Rscript cheatsheets/build.R            # HTML and PDF, all four languages
#   Rscript cheatsheets/build.R --html     # HTML only (no Chrome needed)
#   Rscript cheatsheets/build.R --verify   # also draw every example in Python,
#                                          # Julia and JavaScript, and compare
#
# Run from the repository root, after `cargo build --release -p gog-cli`.
#
# The sheet is written once, in `src/sheet.html`, with every example as an R
# sentence. This script does three things to it, so that the sheet cannot show
# code gog refuses:
#
#   * Every example is drawn by the engine, and its picture is that drawing. An
#     example the engine refuses stops the build with the refusal.
#   * Every piece of code is spelled in each language by the translators the
#     book's language tabs use, the ones the parity harnesses check against the
#     engine for every sentence in the book.
#   * Every word of the kernel is painted in the book's inks, read from the
#     kernel table in `book/grammar.qmd`.
#
# The template's own tags:
#
#   <gog-ex t="table" w="210" h="150">sentence :: note</gog-ex>
#       A card: the drawing, the code, and a note. The sentence is written
#       without its table; `t` names it (the section's `data-table` otherwise),
#       and the card is drawn from `data(table) + sentence`.
#   <gog-ex full>sentence :: note</gog-ex>
#       The same, for a sentence that names its own tables.
#   <c>code</c>, <gog-code>code</gog-code>
#       Code inline, and on its own line. Translated and painted, not drawn.
#       `raw` keeps it as written, for code that is the same in every language
#       or belongs to one. `whole` keeps JavaScript's `plot(` around it.
#   <only l="r python">...</only>
#       Kept in the languages named and dropped from the others.
#   {{language}}, {{version}}, {{date}}, {{hex}}

args <- commandArgs(trailingOnly = TRUE)
want_pdf <- !("--html" %in% args)
want_verify <- "--verify" %in% args

root <- normalizePath(".")
if (!dir.exists(file.path(root, "gog-cli")))
  stop("cheatsheets/build.R: run from the repository root.")
here <- file.path(root, "cheatsheets")
options(browser = "true")
Sys.setenv(R_BROWSER = "true")

suppressMessages(pkgload::load_all(file.path(root, "r-pkg", "gog"),
                                   export_all = FALSE, quiet = TRUE))

# The book's tables, read as the book reads them, and the short names the sheet
# gives three of them.
tables <- new.env(parent = globalenv())
local({
  old <- setwd(file.path(root, "book")); on.exit(setwd(old))
  sys.source(file.path("R", "data.R"), envir = tables)
})
ALIASES <- c(gm = "gapminder_2007", years = "gm_all")
for (short in names(ALIASES)) assign(short, get(ALIASES[[short]], tables), tables)

source(file.path(root, "js-pkg", "gog", "test", "book_parity", "translate.R"))
source(file.path(root, "jl-pkg", "GrammarOfGraphics", "test", "book_parity",
                 "translate.R"))

LANGUAGES <- c(r = "R", python = "Python", julia = "Julia", javascript = "JavaScript")

# -- The kernel, from the book's table ---------------------------------------

kernel <- local({
  g <- readLines(file.path(root, "book", "grammar.qmd"), warn = FALSE)
  rows <- g[(grep("{#the-kernel}", g, fixed = TRUE)[1] + 1):length(g)]
  rows <- rows[grepl("^\\| \\*\\*", rows)]
  ink <- c(Sources = "table", Marks = "mark", Channels = "channel",
           Transforms = "transform", Operators = NA, Scales = NA)
  out <- character()
  for (row in rows) {
    kind <- sub("^\\| \\*\\*([A-Za-z]+)\\*\\*.*$", "\\1", row)
    if (kind %in% c("Operators", "Scales")) next
    words <- regmatches(row, gregexpr("`[a-z_]+`", row))[[1]]
    words <- gsub("`", "", words)
    out[words] <- if (kind %in% names(ink)) ink[[kind]] else "refine"
  }
  if (length(out) < 60) stop("cheatsheets/build.R: the kernel table was not read.")
  out
})
JS_WORDS <- c("plot", "layer", "across", "down", "beside", "below")
# Inside these, a bare name is a column, whatever the name is.
TAKES_COLUMNS <- c(names(kernel)[kernel == "channel"], "facet", "order", "bounds",
                   "partition", "flow", "layout", "cluster", "card", "brush")

escape <- function(s) {
  s <- gsub("&", "&amp;", s, fixed = TRUE)
  s <- gsub("<", "&lt;", s, fixed = TRUE)
  gsub(">", "&gt;", s, fixed = TRUE)
}

# Paint one piece of code. Strings keep one ink; a kernel word takes its kind's
# ink unless it is a column, a keyword argument, or a name after `.` or `:`.
paint <- function(code) {
  chars <- strsplit(code, "")[[1]]
  n <- length(chars)
  out <- character()
  stack <- character()
  last_word <- ""
  i <- 1
  while (i <= n) {
    ch <- chars[i]
    if (ch %in% c("\"", "'")) {
      j <- i + 1
      while (j <= n && chars[j] != ch) j <- j + 1
      out <- c(out, "<span class=\"s\">", escape(paste(chars[i:min(j, n)], collapse = "")),
               "</span>")
      i <- j + 1; last_word <- ""
    } else if (grepl("[A-Za-z_]", ch)) {
      j <- i
      while (j < n && grepl("[A-Za-z0-9_]", chars[j + 1])) j <- j + 1
      word <- paste(chars[i:j], collapse = "")
      before <- if (i > 1) chars[i - 1] else ""
      rest <- if (j < n) paste(chars[(j + 1):n], collapse = "") else ""
      keyword <- grepl("^\\s*(=[^=]|:)", rest)
      called <- grepl("^\\(", rest)
      column <- length(stack) && stack[length(stack)] %in% TAKES_COLUMNS && !called
      cls <- NA
      if (!(before %in% c(".", ":")) && !keyword && !column) {
        if (word %in% names(kernel)) cls <- kernel[[word]]
        else if (word %in% JS_WORDS && called) cls <- "operator"
      }
      out <- c(out, if (is.na(cls)) word
                    else paste0("<span class=\"k-", cls, "\">", word, "</span>"))
      last_word <- word
      i <- j + 1
    } else {
      if (ch == "(") { stack <- c(stack, last_word) }
      else if (ch == ")" && length(stack)) { stack <- stack[-length(stack)] }
      out <- c(out, escape(ch))
      if (!grepl("\\s", ch)) last_word <- ""
      i <- i + 1
    }
  }
  paste(out, collapse = "")
}

# -- Translation -------------------------------------------------------------

py_cache <- new.env(parent = emptyenv())
translate_python <- function(sources) {
  need <- setdiff(sources, ls(py_cache))
  if (length(need)) {
    driver <- tempfile(fileext = ".py")
    writeLines(c(
      "import json, sys",
      paste0("sys.path.insert(0, ", shQuote(file.path(root, "py-pkg", "gog", "tests",
                                                    "book_parity")), ")"),
      "from translate import translate",
      "out = []",
      "for source in json.load(sys.stdin):",
      "    python, _rules, blocked = translate(source)",
      "    out.append({'python': python or '', 'blocked': blocked or ''})",
      "json.dump(out, sys.stdout)"), driver)
    got <- system2("python3", shQuote(driver), stdout = TRUE,
                   input = jsonlite::toJSON(as.character(need)))
    if (!is.null(attr(got, "status"))) stop("cheatsheets/build.R: the Python translator failed.")
    got <- jsonlite::fromJSON(paste(got, collapse = ""), simplifyDataFrame = FALSE)
    for (k in seq_along(need)) {
      if (!nzchar(got[[k]]$python))
        stop("cheatsheets/build.R: no Python for `", need[k], "`: ", got[[k]]$blocked)
      assign(need[k], got[[k]]$python, py_cache)
    }
  }
  vapply(sources, function(s) get(s, py_cache), character(1), USE.NAMES = FALSE)
}

one_line <- function(s) gsub("\\s+", " ", trimws(s))

spell <- function(source, lang) {
  out <- switch(lang,
    r = source,
    python = translate_python(source),
    julia = {
      got <- translate_julia(source)
      if (is.na(got$julia)) stop("cheatsheets/build.R: no Julia for `", source, "`: ", got$blocked)
      got$julia
    },
    javascript = {
      got <- translate_js(source)
      if (is.na(got$js)) stop("cheatsheets/build.R: no JavaScript for `", source, "`: ", got$blocked)
      got$js
    })
  one_line(out)
}

# JavaScript spells a sentence as the arguments of `plot()`. A card shows the
# sentence without its table, so there it shows the arguments without `plot(`
# and the table; a fragment loses only the `plot(` the translator wrapped it in.
unwrap_js <- function(js, table = NULL) {
  if (!is.null(table)) {
    lead <- paste0("plot(data(", table, "), ")
    if (startsWith(js, lead) && endsWith(js, ")"))
      return(substr(js, nchar(lead) + 1, nchar(js) - 1))
    return(js)
  }
  if (startsWith(js, "plot(") && endsWith(js, ")")) {
    inner <- substr(js, 6, nchar(js) - 1)
    depth <- 0; closed <- FALSE
    for (ch in strsplit(inner, "")[[1]]) {
      if (ch == "(") depth <- depth + 1
      if (ch == ")") depth <- depth - 1
      if (depth < 0) { closed <- TRUE; break }
    }
    if (!closed) return(inner)
  }
  js
}

# -- Drawing -----------------------------------------------------------------

drawn <- new.env(parent = emptyenv())
examples <- list()
# The translated code that is shown and not drawn, by language, for `--verify`.
fragments <- list()

draw <- function(sentence, w, h) {
  key <- paste(sentence, w, h)
  if (!is.null(drawn[[key]])) return(drawn[[key]])
  sized <- paste0("(", sentence, ") + theme(width = ", w, ", height = ", h, ")")
  notes <- character()
  svg <- withCallingHandlers(
    tryCatch(render_svg(eval(parse(text = sized), tables)),
             error = function(e) stop("cheatsheets/build.R: the engine refused\n  ",
                                      sentence, "\n  ", conditionMessage(e), call. = FALSE)),
    message = function(m) { notes <<- c(notes, conditionMessage(m)); invokeRestart("muffleMessage") },
    warning = function(w) { notes <<- c(notes, conditionMessage(w)); invokeRestart("muffleWarning") })
  examples[[length(examples) + 1]] <<- list(sentence = sized, bare = sentence, w = w, h = h,
                                            notes = notes)
  uri <- paste0("data:image/svg+xml;base64,",
                jsonlite::base64_enc(charToRaw(enc2utf8(paste(svg, collapse = "\n")))))
  drawn[[key]] <- uri
  uri
}

# -- The template ------------------------------------------------------------

attr_of <- function(tag, name, default = NULL) {
  if (!length(tag)) return(default)
  m <- regmatches(tag, regexec(paste0("\\b", name, "=\"([^\"]*)\""), tag))[[1]]
  if (length(m) == 2) m[2] else default
}

replace_tags <- function(html, pattern, fn) {
  repeat {
    m <- regexpr(pattern, html, perl = TRUE)
    if (m < 0) break
    whole <- regmatches(html, m)
    html <- paste0(substr(html, 1, m - 1), fn(whole),
                   substr(html, m + attr(m, "match.length"), nchar(html)))
  }
  html
}

inner <- function(whole) trimws(sub("^<[^>]*>", "", sub("</[a-z-]+>$", "", whole)))
opening <- function(whole) regmatches(whole, regexpr("^<[^>]*>", whole))
unescape <- function(s) gsub("&amp;", "&", gsub("&gt;", ">", gsub("&lt;", "<", s, fixed = TRUE),
                                               fixed = TRUE), fixed = TRUE)

build <- function(lang) {
  html <- paste(readLines(file.path(here, "src", "sheet.html"), warn = FALSE), collapse = "\n")

  html <- replace_tags(html, "(?s)<only l=\"[^\"]*\">.*?</only>", function(whole) {
    if (lang %in% strsplit(attr_of(opening(whole), "l"), " ")[[1]]) inner(whole) else ""
  })

  code_html <- function(whole) {
    tag <- opening(whole)
    source <- one_line(unescape(inner(whole)))
    shown <- if (grepl("\\braw\\b", tag)) source else {
      s <- spell(source, lang)
      if (lang == "javascript" && !grepl("\\bwhole\\b", tag)) unwrap_js(s) else s
    }
    if (!grepl("\\b(raw|whole)\\b", tag)) fragments[[lang]] <<- c(fragments[[lang]], shown)
    paint(shown)
  }

  # Sections carry the table their cards draw from.
  starts <- c(1, as.integer(gregexpr("<section", html, fixed = TRUE)[[1]]))
  parts <- substring(html, starts, c(starts[-1] - 1, nchar(html)))
  parts <- vapply(parts, function(part) {
    section_table <- attr_of(regmatches(part, regexpr("^<section[^>]*>", part)), "data-table")
    replace_tags(part, "(?s)<gog-ex[^>]*>.*?</gog-ex>", function(whole) {
      tag <- opening(whole)
      body <- strsplit(inner(whole), "\\s*::\\s*")[[1]]
      source <- one_line(unescape(body[1]))
      note <- if (length(body) > 1) paste(body[-1], collapse = " :: ") else ""
      full <- grepl("\\bfull\\b", tag)
      table <- if (full) NULL else attr_of(tag, "t", section_table)
      if (!full && is.null(table))
        stop("cheatsheets/build.R: no table for `", source, "`.")
      sentence <- if (full) source else paste0("data(", table, ") + ", source)
      w <- attr_of(tag, "w", "210"); h <- attr_of(tag, "h", "150")
      uri <- draw(sentence, w, h)
      shown <- spell(sentence, lang)
      if (!full) {
        shown <- if (lang == "javascript") unwrap_js(shown, table)
                 else substr(shown, nchar(paste0("data(", table, ") + ")) + 1, nchar(shown))
      }
      wide <- if (grepl("\\bwide\\b", tag)) " wide" else ""
      paste0("<div class=\"ex", wide, "\"><div class=\"thumb\"><img alt=\"\" src=\"", uri, "\">",
             if (!full) paste0("<span class=\"tbl\">", table, "</span>") else "",
             "</div><div class=\"said\"><code class=\"code\">", paint(shown), "</code>",
             if (nzchar(note)) paste0("<p>", note, "</p>") else "", "</div></div>")
    })
  }, character(1))
  html <- paste(parts, collapse = "")

  html <- replace_tags(html, "(?s)<gog-code[^>]*>.*?</gog-code>", function(whole)
    paste0("<code class=\"code block\">", code_html(whole), "</code>"))
  html <- replace_tags(html, "(?s)<c\\b[^>]*>.*?</c>", function(whole)
    paste0("<code class=\"code\">", code_html(whole), "</code>"))

  version <- read.dcf(file.path(root, "r-pkg", "gog", "DESCRIPTION"))[, "Version"]
  hex <- paste0("data:image/png;base64,", jsonlite::base64_enc(
    readBin(file.path(here, "src", "hex.png"), "raw", 1e7)))
  css <- paste(readLines(file.path(here, "src", "sheet.css"), warn = FALSE), collapse = "\n")
  for (pair in list(c("{{language}}", LANGUAGES[[lang]]), c("{{lang}}", lang),
                    c("{{version}}", version), c("{{date}}", format(Sys.Date(), "%B %Y")),
                    c("{{hex}}", hex), c("{{css}}", css)))
    html <- gsub(pair[1], pair[2], html, fixed = TRUE)
  html
}

chrome <- Filter(file.exists, c(
  Sys.getenv("CHROME"),
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/Applications/Chromium.app/Contents/MacOS/Chromium",
  Sys.which(c("google-chrome", "chromium", "chromium-browser"))))

# A page that holds more than fits flows into a fifth column, off the paper.
# Chrome is asked how wide each page's content came out.
overflow <- function(file) {
  probe <- tempfile(fileext = ".html")
  on.exit(unlink(probe))
  page <- paste(readLines(file, warn = FALSE), collapse = "\n")
  # Two numbers for each page: how many columns the content ran to, and how
  # tall it is as one column, in inches, beside the room the four columns have.
  script <- paste0(
    "<script>var out=[];document.querySelectorAll('.flow').forEach(function(f){",
    "var over=Math.round(100*(f.scrollWidth-f.clientWidth)/f.clientWidth);",
    "var h=f.clientHeight,w=(f.clientWidth-3*parseFloat(getComputedStyle(f).columnGap))/4;",
    "f.style.columnCount=1;f.style.flex='none';f.style.width=w+'px';f.style.height='auto';",
    "out.push(over+':'+(f.scrollHeight/96).toFixed(1)+':'+(4*h/96).toFixed(1));});",
    "document.body.setAttribute('data-fit','FIT '+out.join(' '))</script></body>")
  writeLines(sub("</body>", script, page, fixed = TRUE), probe)
  dom <- suppressWarnings(system2(chrome[1], c("--headless", "--disable-gpu",
    "--virtual-time-budget=4000", "--dump-dom", shQuote(paste0("file://", probe))),
    stdout = TRUE, stderr = FALSE))
  fit <- regmatches(paste(dom, collapse = ""), regexpr("data-fit=\"FIT [^\"]*\"", paste(dom, collapse = "")))
  pages <- strsplit(sub("\"$", "", sub("^data-fit=\"FIT ", "", fit)), " ")[[1]]
  do.call(rbind, lapply(strsplit(pages, ":"), as.numeric))
}

# The first page as a picture, which the READMEs show and link to the PDF from
# (ruled 2026-12-21). It is made with the PDF so that it cannot show an older
# sheet than the one a click downloads.
thumbnail <- function(pdf, lang) {
  if (!nzchar(Sys.which("pdftoppm")))
    stop("cheatsheets/build.R: no pdftoppm to draw the READMEs' picture of the sheet; ",
         "install poppler, or pass --html.")
  png <- file.path(root, "images", "cheatsheets", paste0(lang, ".png"))
  page <- tempfile()
  system2("pdftoppm", c("-png", "-f", "1", "-l", "1", "-scale-to-x", "960", "-scale-to-y", "-1",
                        "-singlefile", shQuote(pdf), shQuote(page)))
  # pngquant only makes the file smaller, to about a third.
  if (nzchar(Sys.which("pngquant"))) {
    system2("pngquant", c("--quality=80-95", "--speed", "1", "--force", "--output",
                          shQuote(png), shQuote(paste0(page, ".png"))))
  } else {
    file.copy(paste0(page, ".png"), png, overwrite = TRUE)
  }
  cat("wrote", file.path("images", "cheatsheets", basename(png)), "\n")
}

failed <- FALSE
for (lang in names(LANGUAGES)) {
  out <- file.path(here, paste0("gog-cheatsheet-", lang, ".html"))
  writeLines(build(lang), out, useBytes = TRUE)
  cat("wrote", basename(out), "\n")
  if (want_pdf) {
    if (!length(chrome)) stop("cheatsheets/build.R: no Chrome found; set CHROME, or pass --html.")
    fit <- overflow(out)
    for (k in seq_len(nrow(fit))) {
      cat(sprintf("  page %d: %.1f in of content for %.1f in of columns%s\n", k, fit[k, 2],
                  fit[k, 3], if (fit[k, 1] > 0) "  DOES NOT FIT" else ""))
      if (fit[k, 1] > 0) failed <- TRUE
    }
    pdf <- sub("\\.html$", ".pdf", out)
    system2(chrome[1], c("--headless", "--disable-gpu", "--no-pdf-header-footer",
                         paste0("--print-to-pdf=", shQuote(pdf)),
                         shQuote(paste0("file://", out))), stdout = FALSE, stderr = FALSE)
    cat("wrote", basename(pdf), "\n")
    thumbnail(pdf, lang)
  }
}

# A small picture often has no room for its legend, and the engine says so each
# time. That note is expected here, so it is counted and not printed.
for (k in seq_along(examples)) {
  examples[[k]]$notes <- examples[[k]]$notes[!grepl("legend needs", examples[[k]]$notes)]
}
noted <- Filter(function(e) length(e$notes), examples)
if (length(noted)) {
  cat("\nWhat the engine said while drawing (", length(noted), "of", length(examples),
      "examples):\n")
  for (e in noted) cat(" *", e$sentence, "\n    ", paste(e$notes, collapse = "\n     "), "\n")
}

# -- Verifying the other three -----------------------------------------------
#
# Each example is drawn again in Python, Julia and JavaScript, from the code the
# sheet shows, and the drawing is compared with R's.
if (want_verify) source(file.path(here, "verify.R"), local = TRUE)

if (failed) quit(status = 1)
