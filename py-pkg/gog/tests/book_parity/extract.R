# extract.R — take the manual's sentences, and what the engine drew for them
#
# The book is already the R binding's integration test: every plot in it comes
# from the compiled engine, so a chapter that renders is a chapter that works.
# This script makes the same 500-odd sentences available to a *second* binding,
# by recording three things per sentence: the R source exactly as the manual
# writes it, the SVG the engine drew for it (or the refusal it earned), and the
# tables it was resolved against.
#
# It works by re-running the chapters rather than pattern-matching them. A
# chunk's expressions are parsed with their source text kept, evaluated in
# order so that a frame defined in chunk 3 is there for chunk 4, and an
# expression is recorded as a sentence when its *value* is a `gog_spec` — not
# when its text looks like one. That is what lets it pick up
# `data(df) + point + …` and skip `knitr::kable(…)` without a list of
# exceptions.
#
# Run from the project root:
#   Rscript py-pkg/gog/tests/book_parity/extract.R

suppressMessages(pkgload::load_all("r-pkg/gog", export_all = FALSE, quiet = TRUE))
df_to_wire <- gog:::df_to_wire

root <- normalizePath(".")
out_dir <- file.path(root, "py-pkg", "gog", "tests", "book_parity", "corpus")
dir.create(out_dir, showWarnings = FALSE, recursive = TRUE)

setwd(file.path(root, "book"))
Sys.setenv(GOG_CLI_PATH = file.path(root, "target", "release", "gog-cli"))

# What every chapter loads on its first line. `setup.R` rather than `data.R`
# alone, because the mark chapters call its generated-options helper, and a
# chunk that cannot run is a chunk whose sentences go unrecorded.
shared <- new.env(parent = globalenv())
sys.source(file.path(root, "book", "R", "setup.R"), envir = shared)

chapters <- c(list.files(".", pattern = "\\.qmd$"),
              list.files(c("marks", "cookbook", "parts", "bindings"),
                         pattern = "\\.qmd$", full.names = TRUE))
# The English book: a translated chapter (`first-plot.ko.qmd`) draws the same
# sentences, so it adds nothing to the corpus.
chapters <- chapters[!grepl("[.][^./]{2}[.]qmd$", chapters)]

# ---------------------------------------------------------------------------
# Chunk splitting — the options matter as much as the code
#
# `#| error: true` marks a chunk the book presents as a *refusal*; the sentence
# in it is expected to fail, and the message is the documented output. Those are
# as much a part of the manual as the plots, so they are recorded too, with the
# refusal in place of the SVG.
# ---------------------------------------------------------------------------

chunks_of <- function(path) {
  lines <- readLines(path, warn = FALSE)
  starts <- grep("^```\\{r", lines)
  out <- list()
  for (start in starts) {
    ends <- grep("^```\\s*$", lines)
    ends <- ends[ends > start]
    if (!length(ends)) next
    body <- lines[(start + 1):(ends[1] - 1)]
    options <- grepl("^#\\|", body)
    out[[length(out) + 1]] <- list(
      code    = body[!options],
      error   = any(grepl("error:\\s*true", body[options])),
      skip    = any(grepl("eval:\\s*false", body[options]))
    )
  }
  out
}

sentences <- list()
tables <- list()
skipped <- list()
# Chunks that run only in the book, counted rather than listed: a chapter's own
# `source()` of the book's helpers (this harness loads `setup.R` itself), and the
# bindings chapters' calls into the host-language helpers, which draw through
# Python, Julia or Node. Listed with the rest, they hid the one that mattered:
# a Combinations table chunk that stopped the book's render sat among them
# through three re-recordings.
book_only <- 0
stats <- c(chunks = 0, expressions = 0, sentences = 0, chunk_errors = 0,
           queried = 0, host_values = 0, pruned = 0)

# **A page draws from the pruned request, so every book plot is drawn from it
# once more.** A web page and `save_json()` carry only the columns the engine says
# it reads (`gog-cli --prune`, from `PlotSpec::columns_read`), and the browser's
# engine redraws a brushed plot from that copy. A column the engine reads and the
# list leaves out draws one plot in the book and another, or a refusal, on the
# page, and nothing else here would see it: `facet(country, within = continent)`
# lost `continent` that way, and its page refused the plot the book drew. So
# each plot that draws is drawn again from its pruned request, and the two
# hashes must match. Run here because this is where every book plot is drawn
# after every engine change, which is when the list can fall behind.
prune_moved <- character(0)
prune_check <- function(value, outcome) {
  request <- gog:::wire_json(value)
  pruned <- gog:::engine_pruned(request)
  if (is.null(pruned)) return("the engine gave no pruned request")
  err <- tempfile()
  on.exit(unlink(err), add = TRUE)
  run <- gog:::run_engine(input = pruned, stderr = err)
  if (!identical(as.integer(run$status), 0L)) {
    said <- if (file.exists(err)) readLines(err, warn = FALSE) else character()
    return(paste("refused:", if (length(said)) said[1] else "no message"))
  }
  drawn <- paste0("SVG ", digest::digest(run$out, algo = "sha256", serialize = FALSE))
  if (identical(drawn, outcome)) NULL else "draws a different plot"
}

# ---------------------------------------------------------------------------
# A sentence carries its own tables, taken from the spec it built
#
# Snapshotting per *chapter* is not good enough, and the manual proves it:
# `data.qmd` defines `severity` twice on purpose — once as a text column to show
# row order, then again as a factor to show declared order — so an end-of-chapter
# snapshot hands the first sentence the second table and quietly draws a
# different plot. A `gog_spec` already holds the frames it resolved against, so
# taking them from the object is both exact and cheaper than guessing.
#
# The frames are interned into a pool, because 481 sentences that each carry
# their own copy of gapminder is a corpus nobody can commit.
# ---------------------------------------------------------------------------

pool <- list()
pool_json <- character()

# `NA` for a table that holds a value only R has a form for, such as a
# `difftime` or an `Inf`: R refuses it, and each binding refuses its own
# language's form in its own words, so the table cannot cross as written.
intern <- function(frame) {
  wire <- tryCatch(df_to_wire(frame), error = function(e) NULL)
  if (is.null(wire)) return(NA_integer_)
  # A logical column crosses as the text "TRUE" and "FALSE", so the wire alone
  # cannot say it was one. Named here for the runners, which rebuild it as their
  # own language's true and false, the way their `gog_table()` reads it.
  flags <- names(frame)[vapply(frame, is.logical, logical(1))]
  if (length(flags)) wire$logicals <- I(flags)
  json <- as.character(jsonlite::toJSON(wire, digits = NA, na = "null", json_verbatim = TRUE))
  hit <- match(json, pool_json)
  if (is.na(hit)) {
    pool_json <<- c(pool_json, json)
    pool[[length(pool) + 1]] <<- wire
    hit <- length(pool)
  }
  hit
}

# ---------------------------------------------------------------------------
# A logical column, drawn as each binding spells it
#
# Each binding labels a logical column in its own language's spelling (ruled
# 2026-10-16): `TRUE` in R, `True` in Python, `true` in JavaScript and
# Julia. So a sentence that draws one cannot draw R's bytes in Python. What it
# can draw is R's picture of the same sentence with the column spelled the
# binding's way, and that is recorded here, once per spelling: the sentence is
# evaluated again with each logical column of its tables turned into that text,
# and the names a `palette()` gives `TRUE` and `FALSE` turned the same way, as
# the translators turn them, and so the names in `values` on `shape` and
# `pattern`, which the translators turn alike. A runner compares with the
# outcome for its own spelling, still byte for byte.
# ---------------------------------------------------------------------------

# Named apart from the book's own helpers: a chapter's `source("R/setup.R")`
# lands them in the global environment, and `tabs.R` has a `spellings` of its own.
logical_spellings <- list(True = c("True", "False"), true = c("true", "false"))

logical_outcome <- function(expression, env, frames, spell) {
  scope <- new.env(parent = env)
  for (name in frames) {
    frame <- get(name, envir = env)
    for (col in names(frame)[vapply(frame, is.logical, logical(1))])
      frame[[col]] <- ifelse(frame[[col]], spell[[1]], spell[[2]])
    assign(name, frame, envir = scope)
  }
  respell <- function(named) ifelse(named == "TRUE", spell[[1]],
                                    ifelse(named == "FALSE", spell[[2]], named))
  palette_as_written <- get("palette", envir = env)
  assign("palette", function(pal) {
    if (!is.null(names(pal))) names(pal) <- respell(names(pal))
    palette_as_written(pal)
  }, envir = scope)
  # A channel reads its column unevaluated, so the call is rebuilt around the
  # channel as written rather than passed its arguments' values.
  for (channel in c("shape", "pattern")) local({
    as_written <- get(channel, envir = env)
    assign(channel, function(...) {
      call <- match.call()
      call[[1]] <- as_written
      if (!is.null(call$values)) {
        values <- eval(call$values, parent.frame())
        if (!is.null(names(values))) names(values) <- respell(names(values))
        call$values <- values
      }
      eval(call, parent.frame())
    }, envir = scope)
  })
  value <- tryCatch(withCallingHandlers(eval(expression, scope),
                                        message = function(m) invokeRestart("muffleMessage")),
                    error = function(e) structure(conditionMessage(e), class = "gog_refusal"))
  if (inherits(value, "gog_refusal")) return(paste0("REFUSED\n", as.character(value)))
  tryCatch(
    paste0("SVG ", digest::digest(suppressMessages(render_svg(value)),
                                  algo = "sha256", serialize = FALSE)),
    error = function(e) paste0("REFUSED\n", conditionMessage(e)))
}

for (chapter in chapters) {
  env <- new.env(parent = shared)
  chapter_id <- sub("\\.qmd$", "", sub("^\\./", "", chapter))
  # The blocks this chapter has named so far: atoms joined with `+` and no table,
  # kept in a variable (ruled 2026-12-21). A runner draws one sentence with no
  # chapter around it, so a sentence that uses a block is recorded with the
  # block written into it, in parentheses. A block means its atoms written in
  # that place, so the recorded sentence draws what the book's draws, and each
  # runner spells the group as its language does (an array in JavaScript).
  blocks <- list()

  for (chunk in chunks_of(chapter)) {
    if (chunk$skip || !length(chunk$code)) next
    stats["chunks"] <- stats["chunks"] + 1

    parsed <- tryCatch(parse(text = chunk$code, keep.source = TRUE),
                       error = function(e) NULL)
    if (is.null(parsed)) next
    refs <- attr(parsed, "srcref")

    # An example written once per language is a `run_spellings()` call in a
    # hidden chunk (book/R/tabs.R), with the R spelling as a string. Its
    # sentences are read out of that string and recorded like a chunk's own, so
    # a sentence moved into a four-language block is still compared byte for
    # byte; a `refusal = TRUE` block is read as an `error: true` chunk.
    units <- list()
    for (i in seq_along(parsed)) {
      expression <- parsed[[i]]
      if (is.call(expression) && identical(expression[[1]], as.name("run_spellings")) &&
          is.character(expression$r)) {
        inner <- parse(text = expression$r, keep.source = TRUE)
        inner_refs <- attr(inner, "srcref")
        for (j in seq_along(inner))
          units[[length(units) + 1]] <- list(
            expression = inner[[j]],
            source_text = paste(as.character(inner_refs[[j]]), collapse = "\n"),
            error = isTRUE(expression$refusal))
      } else {
        units[[length(units) + 1]] <- list(
          expression = expression,
          source_text = paste(as.character(refs[[i]]), collapse = "\n"),
          error = chunk$error)
      }
    }

    for (unit in units) {
      expression <- unit$expression
      source_text <- unit$source_text
      chunk$error <- unit$error
      stats["expressions"] <- stats["expressions"] + 1

      if (length(blocks) && any(all.names(expression) %in% names(blocks))) {
        expression <- do.call(substitute, list(expression, lapply(blocks, function(b)
          call("(", b))))
        source_text <- paste(deparse(expression, width.cutoff = 500L), collapse = "\n")
      }

      value <- tryCatch(withCallingHandlers(eval(expression, env),
                                            message = function(m) invokeRestart("muffleMessage")),
                        error = function(e) structure(conditionMessage(e), class = "gog_refusal"))

      if (inherits(value, "gog_block") && is.call(expression) &&
          deparse(expression[[1]]) %in% c("<-", "=") && is.name(expression[[2]])) {
        blocks[[as.character(expression[[2]])]] <- expression[[3]]
        next
      }

      # An assignment returns its value invisibly, so `p <- data(…) + …` is
      # picked up here exactly like the bare form.
      if (inherits(value, "gog_refusal")) {
        # Only a refusal the book *documents* is a sentence; a genuine error in
        # setup code is a broken harness and should be visible as one.
        if (!chunk$error) {
          stats["chunk_errors"] <- stats["chunk_errors"] + 1
          helper <- grepl('^source\\("[./]*R/[a-z]+\\.R"\\)$', trimws(source_text)) ||
            (startsWith(chapter_id, "bindings/") &&
               grepl('could not find function "(js|jl|py)_', as.character(value), fixed = FALSE))
          if (helper) {
            book_only <- book_only + 1
            next
          }
          skipped[[length(skipped) + 1]] <- paste0(
            chapter_id, ": ", substr(gsub("\\s+", " ", source_text), 1, 70),
            "  →  ", substr(as.character(value), 1, 90))
          next
        }
        outcome <- paste0("REFUSED\n", as.character(value))
      } else if (inherits(value, "gog_spec") || inherits(value, "gog_arrangement")) {
        # A *page* of plots is recorded exactly as a plot is: it is a figure the
        # engine drew, and the whole point of composition is that nothing else
        # about it is special (spec §11).
        # A plot is recorded as the SHA-256 of its SVG, not the SVG. 481 plots
        # is 8.3 MB of markup that nobody reads and git would carry forever;
        # the hash is what the comparison actually uses, and it lets the check
        # run in an environment with no R in it. A refusal keeps its full text,
        # because there the *words* are the thing being compared.
        # Hashed exactly as rendered. This used to strip trailing whitespace,
        # and the three runners stripped theirs to match, because R returned a
        # document one byte shorter than the other three drew: `system2` hands
        # back lines with their separators removed, so rejoining them lost the
        # newline the engine had written. R returns the engine's bytes now.
        #
        # The strip was applied to every side, which is why it never appeared as
        # a disagreement — and a normalization symmetric enough to be invisible
        # is one that hides the repair as well as the fault. It hid this for as
        # long as it existed.
        outcome <- tryCatch(
          paste0("SVG ", digest::digest(
            suppressMessages(render_svg(value)),
            algo = "sha256", serialize = FALSE)),
          error = function(e) paste0("REFUSED\n", conditionMessage(e))
        )
        if (startsWith(outcome, "SVG ")) {
          stats["pruned"] <- stats["pruned"] + 1
          moved <- tryCatch(prune_check(value, outcome),
                            error = function(e) paste("failed:", conditionMessage(e)))
          if (!is.null(moved))
            prune_moved <- c(prune_moved, paste0(
              chapter_id, ": ", substr(gsub("\\s+", " ", source_text), 1, 70),
              "  →  ", substr(moved, 1, 110)))
        }
      } else {
        next
      }

      # The tables this sentence actually resolved against. Absent only when the
      # binding refused before a spec existed, where the chapter's frames are
      # the honest fallback.
      used <- list()
      queried <- FALSE
      host_values <- FALSE
      if (inherits(value, "gog_spec") || inherits(value, "gog_arrangement")) {
        for (name in names(value$data_frames)) {
          # A `query()` sentence names its table with a live database connection,
          # and a connection cannot be written into a JSON corpus — so the
          # sentence is skipped rather than recorded half-formed. Nothing is lost
          # by it: what a parity run would prove here is proven directly, and
          # more strongly, by each binding's own suite, where the *same sentence*
          # over a frame and over a query is asserted byte-identical. Replaying it
          # here would re-test that at the cost of four database setups.
          if (inherits(value$data_frames[[name]], "gog_query")) {
            queried <- TRUE
            break
          }
          used[[name]] <- intern(value$data_frames[[name]])
          if (is.na(used[[name]])) {
            host_values <- TRUE
            break
          }
        }
      }
      # Said out loud rather than dropped quietly: a harness that bounds its own
      # coverage has to report what it left out, or a shrinking corpus reads as a
      # passing one.
      if (queried) {
        stats["queried"] <- stats["queried"] + 1
        next
      }
      # The R chapter's lengths of time and infinities. Each binding's own suite
      # tests its refusal of them, in its own words.
      if (host_values) {
        stats["host_values"] <- stats["host_values"] + 1
        next
      }

      stats["sentences"] <- stats["sentences"] + 1
      record <- list(
        id       = paste0(chapter_id, "#", stats["sentences"]),
        chapter  = chapter_id,
        source   = source_text,
        expects  = if (chunk$error) "refusal" else "plot",
        outcome  = outcome,
        tables   = used
      )
      # The frames that hold a logical column, by the names the sentence gave
      # them. Each must be a name the chapter can see, or the respelled copy
      # would never be read; a frame built inside the sentence is left as it is.
      if (inherits(value, "gog_spec") || inherits(value, "gog_arrangement")) {
        flagged <- Filter(function(name) {
          frame <- value$data_frames[[name]]
          is.data.frame(frame) && any(vapply(frame, is.logical, logical(1))) &&
            exists(name, envir = env)
        }, names(value$data_frames))
        if (length(flagged))
          record$spelled <- lapply(logical_spellings, function(spell)
            logical_outcome(expression, env, flagged, spell))
      }
      # A chapter may draw a refused sentence anyway, between hidden chunks that
      # set `GOG_STRICT` to 0 and clear it again, to show what the refusal
      # protects the reader from. The runners set it for that sentence too, so
      # the four bindings are compared on the same drawing.
      if (identical(Sys.getenv("GOG_STRICT"), "0")) record$strict <- "0"
      sentences[[length(sentences) + 1]] <- record
    }
  }

  # Every frame the chapter could see, including ones a chunk built itself.
  # Recorded per chapter so the Python side resolves the same names against the
  # same values — the shared ones are dumped once, under "".
  for (name in ls(env)) {
    value <- get(name, envir = env)
    if (is.data.frame(value) && is.null(tables[[paste0(chapter_id, "/", name)]])) {
      at <- intern(value)
      if (!is.na(at)) tables[[paste0(chapter_id, "/", name)]] <- at
    }
  }
}

# The shared frames, from both places a chapter can put them. `source()` defaults
# to `local = FALSE`, so a chapter's own `source("R/setup.R")` line lands its
# frames in the global environment rather than in the chapter's — which is why
# both are swept here. Missing this is not a subtle failure: it left 432 of 481
# sentences unable to name their table.
for (env_holding_frames in list(shared, globalenv())) {
  for (name in ls(env_holding_frames)) {
    value <- get(name, envir = env_holding_frames)
    if (is.data.frame(value)) tables[[paste0("/", name)]] <- intern(value)
  }
}

writeLines(jsonlite::toJSON(sentences, auto_unbox = TRUE, digits = NA),
           file.path(out_dir, "sentences.json"))
# The chapter fallback stores pool *indices*, not frames — the same gapminder
# would otherwise be written twice, once here and once for the sentences that
# name it.
writeLines(jsonlite::toJSON(tables, auto_unbox = TRUE),
           file.path(out_dir, "tables.json"))
writeLines(jsonlite::toJSON(pool, auto_unbox = FALSE, digits = NA, na = "null", json_verbatim = TRUE),
           file.path(out_dir, "pool.json"))

cat(sprintf("chunks %d | expressions %d | sentences %d | tables %d (%d distinct) | non-sentence errors %d | query sentences skipped %d | R-only values skipped %d\n",
            stats["chunks"], stats["expressions"], stats["sentences"],
            length(tables), length(pool), stats["chunk_errors"], stats["queried"],
            stats["host_values"]))

# Record what this corpus was recorded *against* — the engine that drew every
# hash in it, and the live chunks of every chapter it read. `run.py` refuses to
# report a pass when either has moved since, which is the difference between a
# comparison and a fossil.
#
# Shelled out to `corpus_stamp.py` rather than re-derived here: two spellings of
# one hash is precisely the drift the manifest exists to catch, and R computing
# it one way while Python checks it another would be a stamp that always
# disagreed. The harness already requires Python to run at all.
stamp <- system2("python3",
                 c(shQuote(file.path(root, "py-pkg", "gog", "tests", "book_parity",
                                     "corpus_stamp.py")),
                   "write", shQuote(root), shQuote(Sys.getenv("GOG_CLI_PATH"))),
                 stdout = TRUE, stderr = TRUE)
cat(paste(stamp, collapse = "\n"), "\n")
if (!is.null(attr(stamp, "status")) && attr(stamp, "status") != 0) {
  stop("could not stamp the corpus — it would read as current forever after")
}

# Anything here is code the harness could not run — printed rather than
# counted, because a silently skipped chunk is a silently untested sentence.
# **And it fails the run.** A chunk that errors here without `error: true` most
# likely stops the book's render too, as that table did. The corpus is written
# first, so the parity runs still work, and the exit status says it.
cat(sprintf("%d chunks run only in the book (its own setup lines, and the bindings chapters' helpers)\n",
            book_only))
cat(sprintf("%d plots drawn again from the columns a page carries, %d of them differently\n",
            stats["pruned"], length(prune_moved)))
if (length(prune_moved)) {
  cat("\ndrawn differently from the pruned request a page carries:\n")
  for (line in prune_moved) cat("  ", line, "\n", sep = "")
  cat("\nThe engine reads a column that `PlotSpec::columns_read` (gog-core/src/ir.rs)",
      "does not list, so a page or a `save_json()` file draws something else.\n")
}
if (length(skipped)) {
  cat("\nnot run (not marked `error: true`):\n")
  for (line in skipped) cat("  ", line, "\n", sep = "")
  cat("\nA chunk above failed outside `error: true`, so the book's render fails there too.\n")
}
if (length(prune_moved) || length(skipped)) quit(status = 1)
