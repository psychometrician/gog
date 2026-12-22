# book/R/tabs.R — every sentence in the book, in both spellings
#
# One book, not three, with the code in language tabs over the same example. Three books would be three example-drift surfaces,
# and the plot is identical across languages anyway (same engine, same
# specification), so the plan is to **render once and show the snippets**.
#
# This is that, and it touches no chapter. A knitr *source hook* sees each
# chunk's code on its way to the page, so a chunk that is a gog sentence can be
# re-emitted as a tabset: the R the author wrote, and the Python the same
# sentence spells. The plot below it is unchanged, drawn once by R.
#
# Neither the Python nor the JavaScript is hand-written here, which is the point.
# They come from the two translators whose output is checked end-to-end against
# the engine for all 493 sentences in this book — 386 byte-identical plots, 93
# word-identical refusals, no disagreements, the same tally in both languages. So
# a tab cannot document syntax a binding refuses, which is the guard §4.6 asks
# for, discharged by construction rather than by a second check.
#
# The two translators are written in different languages for a reason, and it
# shows up here as one being cheaper than the other. Python's is a handful of
# local rewrites, which regular expressions do correctly — but it is Python, so
# it costs a subprocess and a temp-file driver. JavaScript's has to *reassociate*
# R's operator tree (it cannot overload `+`, `*`, `|` or `/`, spec §8), so it is
# written in R and R's own parser supplies the precedence — which means this file
# can simply call it.
#
# One thing is deliberately left alone: a chunk that is not a sentence keeps
# its ordinary rendering. A refusal chunk (`error: true`) is tabbed like any
# other sentence. Its message comes from the engine and is the same in all four
# bindings, so the four spellings and the one message agree; a refusal that a
# binding raises before the engine reads differently in each language, and how
# those read has its own page per binding.

tab_translator <- file.path(proj_root, "py-pkg", "gog", "tests", "book_parity")
tab_js_emitter <- file.path(proj_root, "js-pkg", "gog", "test", "book_parity",
                            "translate.R")
tab_has_js <- file.exists(tab_js_emitter)
if (tab_has_js) source(tab_js_emitter, local = TRUE)

tab_jl_emitter <- file.path(proj_root, "jl-pkg", "GrammarOfGraphics", "test",
                            "book_parity", "translate.R")
tab_has_jl <- file.exists(tab_jl_emitter)
if (tab_has_jl) source(tab_jl_emitter, local = TRUE)

# Is this chunk a gog sentence rather than R around one?
#
# Deliberately strict. `data(` and a `+` is the shape of every sentence in the
# book, and requiring both keeps `knitr::kable(...)` and `head(df)` out — the
# second matters because it is *valid Python* and would otherwise earn a tab
# that says nothing true.
is_sentence <- function(code) {
  grepl("data\\(", code) && grepl("\\+", code) &&
    !grepl("<-", code) && !grepl("library\\(|source\\(|::", code)
}

# A chunk often sets a small table up before saying its sentence, and 39 of the
# book's chunks do. Testing `is_sentence()` against the *whole* chunk made every
# one of them render R-only: the sentence was translatable, the `<-` above it was
# the disqualification, and readers of the other three languages never saw those
# pages at all. The sentences were never untested — the parity corpus records all
# 513 either way — so this was a hole in what the book *showed*, not in what it
# checked, which is why nothing failed and it lasted.
#
# A table definition is admissible beside a sentence because all three
# translators can spell one: `octaves <- data.frame(freq = c(55, 110))` becomes a
# dict, an object, and a NamedTuple. A table *computed* in R (`exp(-(0:5)) * 100`)
# is refused by the translators themselves and reported as a gap, never guessed.
# `[[:alpha:]]` rather than `[A-Za-z]`, and the Data chapter is why. An R name is
# locale-aware, so `지역별 <- data.frame(지역 = ..., 값 = ...)` is as legal a name as
# `sales <- data.frame(...)`, and that chunk exists to say so. Under the ASCII
# spelling it was the one keeper in the book with no tabs: the chapter proving
# gog takes Korean column names proved it in R alone. Python's translator
# carried the same assumption in three places and was widened with this.
is_table_def <- function(code) {
  grepl("^\\s*[[:alpha:]._][[:alnum:]._]*\\s*<-\\s*data\\.frame\\s*\\(", code) &&
    !grepl("library\\(|source\\(|::", code)
}

# One Python process per chapter, not one per sentence. The hook asks for a
# translation the first time it needs one, and gets the whole file's worth back.
tab_cache <- new.env(parent = emptyenv())

tab_translate <- function(sources) {
  driver <- tempfile(fileext = ".py")
  on.exit(unlink(driver), add = TRUE)
  writeLines(c(
    "import json, sys",
    paste0("sys.path.insert(0, ", shQuote(tab_translator, type = "sh"), ")"),
    "from translate import translate",
    "out = []",
    "for source in json.load(sys.stdin):",
    "    try:",
    "        python, _rules, blocked = translate(source)",
    "    except Exception as error:",
    "        python, blocked = None, 'translator failed: %s' % error",
    "    ok = False",
    "    if python and not blocked:",
    "        try:",
    # `exec`, not `eval`. A translation that will not compile is still not
    # shown — a tab nobody can run is worse than a tab that is not there — but
    # a chunk may now be a table definition *and* a sentence, and
    # `octaves = {...}` is a statement. Under `eval` it raised SyntaxError and
    # the Python tab vanished while JavaScript and Julia rendered fine, which
    # is exactly how this was caught: a three-tab bar reading "R JavaScript
    # Julia" on a chunk all three had translated.
    "            compile(python, '<tab>', 'exec')",
    "            ok = True",
    "        except SyntaxError:",
    "            ok = False",
    # `blocked` distinguishes the two ways a tab can be absent: a sentence
    # about the host language (the R chapter's pipes, which *should* have no
    # Python tab) from a sentence the translator could not handle (a defect).
    "    out.append({'python': python or '', 'ok': ok, 'blocked': blocked or ''})",
    "json.dump(out, sys.stdout)"
  ), driver)

  errors <- tempfile()
  on.exit(unlink(errors), add = TRUE)
  # `as.character()`, not a list: `toJSON()` on a list of length-1 vectors
  # writes `[["…"]]`, and the driver then hands a *list* to a function that
  # takes a string. It fails per sentence, silently, and the only symptom is
  # tabs that never appear.
  result <- suppressWarnings(system2(
    py_exe, shQuote(driver),
    input = jsonlite::toJSON(as.character(sources)),
    stdout = TRUE, stderr = errors
  ))
  if (!is.null(attr(result, "status"))) {
    warning("book: the language-tab translator failed, so this chapter is ",
            "R-only.\n", paste(readLines(errors, warn = FALSE), collapse = "\n"),
            call. = FALSE)
    return(NULL)
  }
  jsonlite::fromJSON(paste(result, collapse = ""), simplifyDataFrame = FALSE)
}

# The JavaScript half, and it is three lines because the emitter is R. No
# subprocess, no driver, no JSON round trip — the same shape of answer as
# `tab_translate` returns, so the caller cannot tell which language did the work.
tab_translate_js <- function(sources) {
  if (!tab_has_js) return(NULL)
  lapply(sources, function(source) {
    got <- tryCatch(
      translate_js(source),
      error = function(e) list(js = NA_character_, blocked = NA_character_)
    )
    list(js = if (is.na(got$js)) "" else got$js,
         ok = !is.na(got$js),
         blocked = if (is.na(got$blocked)) "" else got$blocked)
  })
}

# And the Julia half, which is the same three lines for the same reason.
tab_translate_jl <- function(sources) {
  if (!tab_has_jl) return(NULL)
  lapply(sources, function(source) {
    got <- tryCatch(
      translate_julia(source),
      error = function(e) list(julia = NA_character_, blocked = NA_character_)
    )
    list(julia = if (is.na(got$julia)) "" else got$julia,
         ok = !is.na(got$julia),
         blocked = if (is.na(got$blocked)) "" else got$blocked)
  })
}

# A chunk is not always one sentence. `operators.qmd` puts two side by side
# under `layout-ncol: 2` to show that word order does not change the picture, so
# a chunk is split into expressions the way `extract.R` splits one, and each is
# translated on its own. Joining first and translating after produces a
# parenthesized pair that is not valid Python, which is how this was found.
tab_split <- function(code) {
  parsed <- tryCatch(parse(text = code, keep.source = TRUE), error = function(e) NULL)
  if (is.null(parsed) || !length(parsed)) return(code)
  refs <- attr(parsed, "srcref")
  vapply(seq_along(parsed),
         function(i) paste(as.character(refs[[i]]), collapse = "\n"),
         character(1))
}

# Does this chunk earn a tabset?
#
# One predicate, consulted by both `tab_prime()` (which decides what to
# translate) and the source hook (which decides what to show). They used to test
# separately, and the hook's copy was the stricter of the two — so relaxing the
# primer alone would have translated 26 chunks and displayed none of them.
#
# The chunk-level part is the cheap half of `is_sentence()`: `data(` and a `+`,
# which keeps `kable(...)` and `head(df)` out. The `<-` judgment moves down to
# the individual statements, because a table definition legitimately carries one.
is_tabbable <- function(code) {
  if (!nzchar(code)) return(FALSE)
  if (!grepl("data\\(", code) || !grepl("\\+", code)) return(FALSE)
  if (grepl("library\\(|source\\(|::", code)) return(FALSE)
  pieces <- tab_split(code)
  # Every piece must be translatable, and at least one must be a sentence: a
  # chunk of nothing but table definitions draws no plot and earns no tab.
  all(vapply(pieces, function(p) is_sentence(p) || is_table_def(p) || is_block_def(p),
             logical(1))) &&
    any(vapply(pieces, is_sentence, logical(1)))
}

# A block named for the sentences below it: atoms joined with `+` and no table,
# as in `house <- theme("bw") + palette("okabe")` (ruled 2026-12-21). All three
# translators keep its name, as they keep a table's, since the sentence below
# uses it: Python and Julia write `house = …`, and JavaScript an array.
is_block_def <- function(code) {
  if (grepl("library\\(|source\\(|::", code)) return(FALSE)
  e <- tryCatch(parse(text = code), error = function(e) NULL)
  if (length(e) != 1L) return(FALSE)
  e <- e[[1]]
  if (!is.call(e) || !deparse(e[[1]]) %in% c("<-", "=") || !is.name(e[[2]])) return(FALSE)
  operands <- function(x) {
    if (is.call(x) && deparse(x[[1]]) %in% c("+", "*") && length(x) == 3L)
      return(c(operands(x[[2]]), operands(x[[3]])))
    list(x)
  }
  # Each operand a word or a call to one, never `data()` or `query()`, and one
  # of them at least a call, or a mark and its transform joined with `*`:
  # `few <- t[t$year > 2000, ]` subsets a table, and `n <- a + b` adds two
  # numbers, while `means <- line * mean + interval * standard_error` holds two
  # layers and no call.
  word <- function(o) {
    fn <- if (is.call(o)) o[[1]] else o
    is.name(fn) && grepl("^[[:alpha:]._][[:alnum:]._]*$", as.character(fn)) &&
      !as.character(fn) %in% c("data", "query", "data.frame")
  }
  parts <- operands(e[[3]])
  length(parts) >= 2L && all(vapply(parts, word, logical(1))) &&
    (any(vapply(parts, is.call, logical(1))) || "*" %in% all.names(e[[3]]))
}

# Every sentence in the chapter being knitted, translated in one go.
tab_prime <- function() {
  input <- knitr::current_input()
  if (is.null(input) || !file.exists(input)) return(invisible(NULL))

  lines <- readLines(input, warn = FALSE)
  starts <- grep("^```\\{r", lines)
  ends <- grep("^```\\s*$", lines)

  chunks <- list()
  for (start in starts) {
    stop_at <- ends[ends > start][1]
    if (is.na(stop_at)) next
    body <- lines[(start + 1):(stop_at - 1)]
    options <- body[grepl("^#\\|", body)]
    # A `layout-` chunk is a side-by-side comparison, and Quarto owns the
    # arrangement of that cell: a tabset inside it fights the layout and is
    # dropped. Those stay R-only, said here rather than discovered as a gap.
    if (any(grepl("layout", options))) next
    body <- body[!grepl("^#\\|", body)]
    code <- trimws(paste(trimws(body, which = "right"), collapse = "\n"))
    if (!is_tabbable(code)) next
    chunks[[length(chunks) + 1]] <- list(code = code, pieces = tab_split(code))
  }
  if (!length(chunks)) return(invisible(NULL))

  sources <- unlist(lapply(chunks, `[[`, "pieces"))
  translated <- tab_translate(sources)
  translated_js <- tab_translate_js(sources)
  translated_jl <- tab_translate_jl(sources)
  if (is.null(translated) && is.null(translated_js) && is.null(translated_jl))
    return(invisible(NULL))

  # One language's translation of one chunk: the joined text if every piece of
  # it translated, `NULL` if any did not. A chunk is not always one sentence
  # (`operators.qmd` puts two side by side), and half a tab is worse than none.
  joined <- function(all_parts, at, chunk, field) {
    if (is.null(all_parts)) return(list(text = NULL, missed = FALSE))
    parts <- all_parts[at + seq_along(chunk$pieces)]
    if (all(vapply(parts, function(p) isTRUE(p$ok), logical(1)))) {
      return(list(
        text = paste(vapply(parts, `[[`, character(1), field), collapse = "\n"),
        missed = FALSE
      ))
    }
    # `blocked` distinguishes the two ways a tab can be absent: a sentence about
    # the host language (the R chapter's pipes, which *should* have no tab in
    # another language) from a sentence the translator could not handle, which
    # is a defect.
    list(text = NULL,
         missed = !any(vapply(parts, function(p) nzchar(p$blocked), logical(1))))
  }

  languages <- c(python = "Python", julia = "Julia", js = "JavaScript")
  missed <- list(python = character(), js = character(), julia = character())
  at <- 0L
  for (chunk in chunks) {
    outcomes <- list(
      python = joined(translated, at, chunk, "python"),
      js = joined(translated_js, at, chunk, "js"),
      julia = joined(translated_jl, at, chunk, "julia")
    )
    at <- at + length(chunk$pieces)

    texts <- lapply(outcomes, `[[`, "text")
    if (any(!vapply(texts, is.null, logical(1)))) {
      assign(chunk$code, texts, envir = tab_cache)
    }
    for (lang in names(languages)) {
      if (isTRUE(outcomes[[lang]]$missed)) {
        missed[[lang]] <- c(missed[[lang]], chunk$code)
      }
    }
  }
  # A sentence that does not translate loses a tab and nothing says so, which is
  # the silent drop this project refuses everywhere else. A sentence the
  # translator *declines* is not that: it reports why, and is passed over quietly.
  for (lang in names(languages)) {
    if (length(missed[[lang]])) {
      warning("book: ", length(missed[[lang]]), " sentence(s) in ", basename(input),
              " have no ", languages[[lang]], " tab. First: ",
              substr(gsub("\\s+", " ", missed[[lang]][1]), 1, 70), call. = FALSE)
    }
  }
  invisible(NULL)
}

# The hook. Quarto has already installed one, so the original is kept and used
# for everything this does not claim.
tab_default <- knitr::knit_hooks$get("source")

knitr::knit_hooks$set(source = function(x, options) {
  code <- trimws(paste(x, collapse = "\n"))

  # Which chunks are claimed at all. The format is deliberately *not* one of these
  # tests any more (see below); these three are the same in every format.
  #
  # A refusal chunk (`error: true`) is tabbed like any other sentence: the
  # reader wants the refused sentence in their own language, and the engine's
  # message is the same in all four. A laid-out chunk (`layout-ncol`) is left
  # alone because the layout is over *plots*, and re-emitting its source as four
  # blocks would put them in the grid. And a chunk that is not a gog sentence
  # has nothing to spell twice.
  laid_out <- any(nzchar(unlist(options[grepl("^layout", names(options))])))
  if (laid_out || !is_tabbable(code)) {
    return(tab_default(x, options))
  }

  if (!exists("tab_primed", envir = tab_cache)) {
    assign("tab_primed", TRUE, envir = tab_cache)
    tab_prime()
  }
  if (!exists(code, envir = tab_cache)) return(tab_default(x, options))
  entry <- get(code, envir = tab_cache)

  # **Print shows all four spellings too, and always could have** (built
  # 2026-07-26; §4.6's "print is single-language" is superseded and says so).
  #
  # The thing that made print look impossible was reading one obstacle as two. A
  # `panel-tabset` really is HTML-only — but this hook rewrites the **source**
  # display and nothing else, so the plot below is emitted by knitr exactly once
  # whatever this returns. *Four syntaxes over one plot was already the structure.*
  # What flattened badly in print was not the four code blocks; it was the `##`
  # headings the tabset needs to label its tabs, which in a book are real
  # subsections and would have put four of them in the table of contents on each of
  # ~385 examples. Print needs no tabs, so it needs no headings, so the objection
  # does not reach it: a bold label is not a section.
  #
  # So the two formats now differ only in the *container* — a tabset the reader
  # clicks, or four labeled blocks they read down — and no longer in what the book
  # says. That matters more than it looks: a print reader was seeing one binding
  # under a cover promising every language, and the fix cost four lines.
  # **The order is R, Python, Julia, JavaScript, and it is a reading order rather
  # than an alphabet.** The first three are the same sentence three times — the
  # operators are identical and only the capture idiom moves (a bare name, `col.x`,
  # `:x`), so a reader who knows one can check the next two at a glance. JavaScript
  # is the one that reads differently, because it cannot overload `+ * | /` and
  # spells them as four words (spec §8). Putting it last means the three that rhyme
  # sit together and the odd one out arrives after the pattern is established,
  # instead of interrupting it. Set here, so the tabs, the print blocks and the
  # warnings below cannot disagree; the chapter order in `_quarto.yml` matches.
  spelling_blocks(list(r = code, python = entry$python, julia = entry$julia,
                       js = entry$js))
})

# The four spellings of one example, in the two forms the formats need: a tabset
# the reader clicks in HTML, four labeled blocks they read down in print. The
# hook above hands every live chunk through here, and `spellings()` below hands
# a block written by hand through the same door, so the two can never differ in
# order or in shape. The order is the book's reading order, set once.
tab_languages <- c(R = "r", Python = "python", Julia = "julia", JavaScript = "js")

spelling_blocks <- function(sources, html = knitr::is_html_output()) {
  block <- function(name, language, source) {
    if (is.null(source)) return("")
    label <- if (html) paste0("## ", name) else paste0("**", name, "**")
    paste0(label, "\n\n```", language, "\n", source, "\n```\n\n")
  }
  body <- paste(vapply(names(tab_languages), function(name) {
    block(name, tab_languages[[name]], sources[[tab_languages[[name]]]])
  }, character(1)), collapse = "")
  if (html) paste0("\n::: {.panel-tabset}\n\n", body, ":::\n") else paste0("\n", body)
}

# A four-language block written by hand, for the places no live chunk can
# produce the tabs: an install command, a read of the shared tables. Give each
# spelling as a raw string, `r"(...)"`, so the quotes inside need no escaping,
# and call it from a chunk marked `echo: false`. A language not given is left
# out, as the hook leaves out a tab it has no translation for.
spellings <- function(r = NULL, python = NULL, julia = NULL, js = NULL) {
  knitr::asis_output(spelling_blocks(list(r = r, python = python, julia = julia, js = js)))
}

# A four-language block that is run, not only shown. It is for an example the
# translators cannot spell because it is not a sentence: what a reader does with
# a finished plot in their own language, such as printing part of
# `render_svg()`'s text or the size of the file `save_svg()` wrote. A chunk that
# did this in R alone showed R alone, and the book's rule is that every example
# has all four tabs.
#
# Each spelling runs in its own language, through the same runners the bindings
# chapters use, and its tab shows the code and what that run printed. A spelling
# that fails stops the render, as a broken R chunk does. R runs in the chapter's
# own environment, so a table it defines is there for the chunks after it.
#
# `setup` is code a spelling needs but the reader has already seen, by
# language, run first and not shown again (each run is its own process, so a
# table defined in an earlier block is defined again here). `tables` names the
# book's shared tables the other three languages need. `gapminder_2007` is
# already there; the rest are written at full precision, so all four languages
# read the same numbers.
#
# Outside a render (the parity extractor, the book's guards) only R runs. It
# defines what later chunks read, and the other three are the render's to check.
#
# `refusal = TRUE` is for an example the grammar refuses, in a chunk marked
# `error: true`. Each language's refusal is caught and its message shown, and
# a spelling that does not refuse stops the render, which is what that chunk
# option only tolerates. Outside a render the R spelling's error is left to
# propagate, so `check_refusals.R` sees the refusal as it sees any other.
run_spellings <- function(r, python, julia, js, setup = list(), tables = character(),
                          refusal = FALSE, env = parent.frame()) {
  if (!isTRUE(getOption("knitr.in.progress"))) {
    if (refusal) eval(parse(text = r), envir = env) else run_spelling_r(r, env)
    return(invisible(NULL))
  }
  r_out <- if (!refusal) run_spelling_r(r, env) else tryCatch({
    run_spelling_r(r, env)
    stop("book: this example is documented as a refusal and did not refuse.\n", r,
         call. = FALSE)
  }, error = function(e) {
    if (startsWith(conditionMessage(e), "book: ")) stop(e)
    paste0("Error:\n! ", conditionMessage(e))
  })
  if (refusal) {
    indent <- function(code, by) paste0(by, gsub("\n", paste0("\n", by), code))
    python <- list(shown = python, run = paste0(
      "try:\n", indent(python, "    "), "\n    print('DREW')\n",
      "except GogError as error:\n    print(error)\n"))
    julia <- list(shown = julia, run = paste0(
      "try\n", julia, "\n    println(\"DREW\")\ncatch error\n",
      "    error isa GogError || rethrow()\n    println(error.msg)\nend\n"))
    js <- list(shown = js, run = paste0(
      "try {\n", js, "\n  console.log('DREW');\n} catch (error) {\n",
      "  if (!(error instanceof GogError)) throw error;\n  console.log(error.message);\n}\n"))
  } else {
    python <- list(shown = python, run = python)
    julia <- list(shown = julia, run = julia)
    js <- list(shown = js, run = js)
  }

  home <- parent.env(environment())
  for (runner in c("julia.R", "javascript.R")) {
    needed <- if (runner == "julia.R") "jl_run" else "js_run"
    if (!exists(needed, envir = home, inherits = TRUE))
      sys.source(file.path(proj_root, "book", "R", runner), envir = home)
  }
  loaded <- spelled_tables(tables, env)
  run_one <- function(language, code, runner) {
    hidden <- paste(c(loaded[[language]], setup[[language]]), collapse = "\n")
    result <- runner(paste0(hidden, "\n", code$run))
    if (result$failed)
      stop("book: the ", language, " spelling failed.\n", code$shown, "\n", result$stderr,
           call. = FALSE)
    if (refusal && identical(trimws(result$stdout), "DREW"))
      stop("book: this example is documented as a refusal and did not refuse in ",
           language, ".\n", code$shown, call. = FALSE)
    result$stdout
  }
  outputs <- list(
    r = r_out,
    python = run_one("python", python, py_run),
    julia = run_one("julia", julia, jl_run),
    js = run_one("js", js, js_run)
  )
  knitr::asis_output(output_blocks(
    list(r = r, python = python$shown, julia = julia$shown, js = js$shown), outputs))
}

# R's spelling, run the way a chunk runs: each visible value is printed.
run_spelling_r <- function(code, env) {
  exprs <- parse(text = code)
  printed <- utils::capture.output(for (e in exprs) {
    shown <- withVisible(eval(e, env))
    if (shown$visible) print(shown$value)
  })
  paste(printed, collapse = "\n")
}

# The shared tables a spelling reads, as each language would load them: JSON
# for Python and JavaScript, a NamedTuple literal for Julia. Seventeen
# significant digits, because a number written shorter can land a point a
# pixel away and the four outputs would no longer agree.
spelled_tables <- function(tables, env) {
  out <- list(python = character(), julia = character(), js = character())
  jl_value <- function(v) {
    if (is.factor(v)) v <- as.character(v)
    if (is.character(v)) return(ifelse(is.na(v), "missing",
                                       paste0('"', gsub('"', '\\\\"', v), '"')))
    if (is.logical(v)) return(ifelse(is.na(v), "missing", tolower(as.character(v))))
    if (is.integer(v)) return(ifelse(is.na(v), "missing", as.character(v)))
    ifelse(is.na(v), "missing", sprintf("%.17g", v))
  }
  for (name in tables) {
    frame <- get(name, envir = env)
    columns <- lapply(frame, function(v) if (is.factor(v)) as.character(v) else v)
    json <- file.path(tempdir(), paste0(name, ".spelled.json"))
    writeLines(jsonlite::toJSON(columns, digits = I(17), na = "null"), json)
    jl <- file.path(tempdir(), paste0(name, ".spelled.jl"))
    writeLines(paste0(name, " = (", paste(vapply(names(frame), function(n)
      paste0(n, " = [", paste(jl_value(frame[[n]]), collapse = ", "), "]"),
      character(1)), collapse = ", "), ",)"), jl)
    out$python <- c(out$python, paste0("import json\n", name, " = json.load(open(",
                                       shQuote(json, type = "sh"), "))"))
    out$js <- c(out$js, paste0("const ", name, " = JSON.parse(fs.readFileSync(",
                               shQuote(json, type = "sh"), ", 'utf8'));"))
    out$julia <- c(out$julia, paste0("include(", jl_string(jl), ")"))
  }
  out
}

# Four tabs, each holding a spelling and what it printed. In print, the four
# are labeled blocks one after another, as `spelling_blocks()` lays them out.
output_blocks <- function(sources, outputs, html = knitr::is_html_output()) {
  body <- paste(vapply(names(tab_languages), function(name) {
    language <- tab_languages[[name]]
    printed <- sub("^\\s*\n", "", sub("\\s+$", "", outputs[[language]]))
    paste0(if (html) paste0("## ", name) else paste0("**", name, "**"), "\n\n",
           "```", language, "\n", trimws(sources[[language]]), "\n```\n\n",
           if (nzchar(printed)) paste0("```\n", printed, "\n```\n\n") else "")
  }, character(1)), collapse = "")
  if (html) paste0("\n::: {.panel-tabset}\n\n", body, ":::\n") else paste0("\n", body)
}
