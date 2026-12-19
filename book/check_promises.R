# check_promises.R — does the book keep the rules its preface states?
#
# `index.qmd` says, in the book's own voice, "Six rules govern every page, and
# you can hold the book to them." It said five until 2026-09-18, when the
# chapters gained a closing section and the preface gained the rule that goes
# with it; that sixth one is `check_closers.R`'s, not this file's. On
# 2026-07-28 a reader held the book to the first five and three were false:
#
#   * "Questions first. Chapters and recipes open with a question about data,
#     never with a feature name." — 1 of 43 plot-drawing chapters opened with a
#     question. Thirteen opened with a bare atom name as the literal first word
#     ("`point` draws one glyph per row of data").
#   * "A small cast … eight tables in all" — `book/R/data.R` defined 36 tables
#     and 33 were in use.
#   * "Read it aloud. Through Part III, every specification is accompanied by
#     its English sentence." — 473 specifications, 19 sentences. Two chapters
#     kept it perfectly (`reading.qmd`, `first-plot.qmd`) and 26 had none.
#
# The two that held were "every plot is live" and "errors on stage", and the
# second one is the lesson: it is the only rule with a test behind it
# (check_refusals.R), and it held at 138 for 138. A promise a script cannot
# check is a promise that drifts, so the wording was changed to be checkable and
# this file checks it.
#
# The read-aloud rule was narrowed deliberately, not to make the check pass. A
# gloss teaches a *skill*, and a skill is taught once; fifty-one of them in
# `transforms.qmd` would train a reader to skip them. So the rule is now the
# first specification in each chapter, and repetition after that is a choice.
#
# Scope. The opening rules bind the **teaching chapters** — Parts I, II and III
# plus the cookbook, which is exactly the span the preface's wording covers
# ("chapters and recipes"). The list is read out of `_quarto.yml` between the
# Part I divider and the Part V divider, so adding a chapter puts it under the
# rules automatically. Part V's reasons chapters, the four binding chapters and
# the generated appendices are outside it: they are reference, not teaching, and
# a question opening would be a costume rather than a structure.
#
# check_template.R owns the *end* of a mark chapter (last two sections, in
# order). This file owns the *opening* of every teaching chapter. They do not
# overlap.
#
# Run from the repo root; sourced by r-pkg/gog/tests/test_basic.R.

check_promises <- function(book = "book") {
  fail <- function(...) stop(..., call. = FALSE)
  problems <- character()

  yml <- readLines(file.path(book, "_quarto.yml"), warn = FALSE)
  # List entries only. `_quarto.yml` names chapters in comments too ("map
  # — coming, alongside space.qmd and polar.qmd"), and matching anywhere on the
  # line put `space.qmd` and `composition.qmd` in the scan twice.
  # `- part: parts/morning.qmd  # the whole grammar, one sitting` — the part
  # lines carry trailing comments, so the pattern has to allow one and then be
  # stripped back off.
  entries <- grep("^\\s*-\\s*(part:\\s*)?[A-Za-z0-9_/-]+\\.qmd\\s*(#.*)?$", yml, value = TRUE)
  listed <- sub("\\s*#.*$", "", sub("^\\s*-\\s*(part:\\s*)?", "", trimws(entries)))

  # Teaching span: everything between the Part I and Part V dividers, minus the
  # dividers themselves. Read from the file so a new chapter is covered on the
  # day it is added, which is the failure mode this whole file exists for.
  start <- match("parts/morning.qmd", listed)
  stop_ <- match("parts/reasons.qmd", listed)
  if (is.na(start) || is.na(stop_))
    fail("FAIL: check_promises cannot find the Part I / Part V dividers in _quarto.yml")
  teaching <- listed[(start + 1):(stop_ - 1)]
  teaching <- teaching[!grepl("^parts/", teaching)]

  read_chapter <- function(f) readLines(file.path(book, f), warn = FALSE)

  # --- Rule 1: every plot is live -----------------------------------------
  #
  # Four images are allowed in the whole book, and they are named here rather
  # than pattern-matched, so that adding another has to be a decision. A plot
  # arriving as a screenshot is the failure this guards, and none of the three
  # is a plot: the *Hunminjeongeum* is a photograph of a 1446 woodblock, the
  # mouth saying ㄱ is an anatomical diagram of the tongue, and the third is the
  # preface's DOI badge. No engine draws any of them. The preface's own wording
  # is kept in step with this list.
  #
  # The *Hunminjeongeum* is named by its `_paper` copy, and that is one entry
  # rather than two: the facsimile carries no background and its strokes take
  # SVG's default black, so on a dark page it was invisible, and the copy is the
  # same picture with a white ground and a margin added. Renaming it is what
  # this rule caught, which is the rule working: an exact filename is how a new
  # image is made to be a decision rather than a slip.
  #
  # The badge arrived the same way and was caught the same way, one release
  # later. It is a copy of Zenodo's badge kept in the book (ruled 2026-12-10),
  # not a link to Zenodo's badge service: that service answers a request carrying
  # Chrome's user agent with an HTML "Verifying…" page instead of the SVG, so the
  # preface showed a broken image in Chrome, on the published book as well. The
  # copy shows the concept DOI, which names every version, so a new deposit does
  # not change it.
  #
  # The fourth, added 2026-10-17, is the preface's diagram
  # of how a plot is drawn: four languages, one specification, one engine, the
  # plot. It is a drawing of the package's structure, not a plot of any data,
  # and the preface's list of static images names it. A translated edition
  # carries its own copy with the labels in its language, `.ko.svg` beside the
  # English file; translations are not read by this guard.
  allowed_images <- c("images/Hunmin_Jeongeum_paper.svg",
                      "images/Pronounciation.png",
                      "images/how-a-plot-is-drawn.svg",
                      "images/doi-badge.svg")
  for (f in listed) {
    ln <- read_chapter(f)
    img <- grep("!\\[", ln)
    for (i in img) {
      if (!any(vapply(allowed_images,
                      function(a) grepl(a, ln[i], fixed = TRUE), logical(1))))
        problems <- c(problems, sprintf(
          "%s:%d static image, but every plot must be live: %s",
          f, i, substr(trimws(ln[i]), 1, 60)))
    }
  }

  # --- Rule 2: questions first --------------------------------------------
  #
  # The first prose paragraph must ask something. A chapter may still define its
  # atom in the very next sentence — the rule fixes the *order*, question then
  # definition, not the presence of the definition. `marks/bar.qmd` is the
  # shape: "How large is each category? `bar` draws a rectangle…".
  first_prose <- function(ln) {
    ln <- ln[!grepl("^\\s*(#|:::|\\||\\[\\^)", ln)]          # headings, divs, tables, footnotes
    inchunk <- FALSE
    keep <- character()
    for (l in ln) {
      if (grepl("^```", l)) { inchunk <- !inchunk; next }
      if (!inchunk) keep <- c(keep, l)
    }
    para <- character()
    for (l in keep) {
      if (!nzchar(trimws(l))) { if (length(para)) break else next }
      para <- c(para, trimws(l))
    }
    paste(para, collapse = " ")
  }
  # The question must be in the *opening*, not merely somewhere in the first
  # paragraph. `marks/box.qmd` passed a bare `grepl("?")` while opening with
  # "`box` draws the box-and-whisker of a distribution" and asking nothing until
  # several sentences later. 120 characters is about two short sentences, which
  # leaves room for the cookbook's shape ("You have one column. What can it tell
  # you?") without letting a question four sentences down count as an opening.
  #
  # The rule's other half is "never with a feature name": nothing from the
  # kernel may be named before the question is asked. A table name in backticks
  # is welcome in an opening ("Where do `gapminder_2007` … come from?"), so the
  # test matches the kernel's atoms alone, read from the block that declares
  # them rather than kept as a second copy here.
  g <- read_chapter("grammar.qmd")
  kstart <- grep("^## The kernel", g)[1]
  # The first table in the section, which a sentence may introduce.
  kblock <- g[(kstart + 1):length(g)]
  kblock <- kblock[seq_len(c(grep("^## ", kblock) - 1, length(kblock))[1])]
  kfirst <- which(grepl("^\\|", kblock))[1]
  kblock <- if (is.na(kfirst)) character() else kblock[kfirst:length(kblock)]
  kblock <- kblock[cumprod(grepl("^\\|", kblock)) == 1]
  atoms <- gsub("`", "", unlist(regmatches(kblock, gregexpr("`[^`]+`", kblock))))
  atoms <- unique(atoms[grepl("^[a-z][a-z_0-9]*$", atoms)])
  atom_re <- paste0("`(", paste(atoms, collapse = "|"), ")`")
  for (f in teaching) {
    p <- first_prose(read_chapter(f))
    if (!grepl("\\?", substr(p, 1, 120)))
      problems <- c(problems, sprintf(
        "%s does not open with a question: %s", f, substr(p, 1, 64)))
    before_q <- if (grepl("\\?", p)) substr(p, 1, regexpr("\\?", p) - 1) else p
    if (grepl(atom_re, before_q))
      problems <- c(problems, sprintf(
        "%s names a feature before its opening question: %s",
        f, substr(before_q, 1, 64)))
  }

  # --- Rule 4: read it aloud ----------------------------------------------
  #
  # The first live specification in a chapter must be followed by its English
  # sentence, written as an italic quoted gloss — *"Given medals: bars, x is
  # country, y is gold."* Ten lines is the window: long enough for a chunk's
  # closing fence and a blank line, short enough that a gloss belonging to some
  # later plot cannot satisfy it.
  for (f in teaching) {
    ln <- read_chapter(f)
    fences <- grep("^```", ln)
    firstplot <- NA_integer_
    if (length(fences) >= 2) {
      for (k in seq(1, length(fences) - 1, by = 2)) {
        body <- ln[fences[k]:fences[k + 1]]
        # A hidden chunk (`echo: false`) shows the reader no specification, so
        # it cannot be the first one they read: a table view, or four spellings
        # of a call written as strings for `spellings()`.
        if (grepl("^```\\{r\\}", ln[fences[k]]) &&
            any(grepl("data\\(", body)) &&
            !any(grepl("error: true|include: false|echo: false", body))) {
          firstplot <- fences[k + 1]
          break
        }
      }
    }
    if (is.na(firstplot)) next                    # a chapter may draw nothing
    window <- ln[firstplot:min(length(ln), firstplot + 10)]
    # The sentence may wrap onto a second line, so the window is read as one
    # string rather than line by line.
    if (!grepl('\\*"[^"]*"\\*', paste(window, collapse = " ")))
      problems <- c(problems, sprintf(
        "%s:%d first specification has no read-aloud sentence within 10 lines",
        f, firstplot))
  }

  # --- Rule 3: a small cast -----------------------------------------------
  #
  # The promise used to carry a count of tables, which is precisely the kind of
  # number that rots: it said eight while 33 were in use. What the rule actually
  # cares about is that a reader meets few enough tables to stop noticing them,
  # so the claim is now a *share* and is re-derived here rather than asserted in
  # prose. Locally built frames are deliberately included in the denominator —
  # they are the thing the share is a share of.
  families <- c(
    "gm_all", "gapminder_2007", "gm_eras", "gm_continents", "gm_europe",
    "gapminder_asia", "gdp_rug", "life_rug",                     # gapminder
    "gm_twelve", "gm_twelve_2007", "gm_twelve_ends",             # gapminder
    "gm_twelve_gap",                                             # gapminder
    "iris_flowers", "score_band",                                # iris
    "medals",                                                    # medals
    "actuals", "forecast",                                       # forecast
    "winds", "day_cycle",                                        # winds
    "six_weeks",                                                 # the calendar
    "titanic",                                                   # the flows
    "trade_partners",                                            # the relations
    "commutes", "spending")                                      # the parts
  # The matplotlib phrasebook writes its sentences in Python, over the book's
  # tables read with pandas under the names a Python reader uses: `df` is
  # gapminder_2007 and `gm` is gm_all. Read there, those names are the families
  # they load, not local frames.
  python_names <- c(df = "gapminder_2007", gm = "gm_all")
  used <- character()
  for (f in listed) {
    m <- regmatches(read_chapter(f),
                    gregexpr("data\\(\\s*[A-Za-z_][A-Za-z0-9_.]*", read_chapter(f)))
    names_here <- sub("data\\(\\s*", "", unlist(m))
    if (basename(f) == "phrasebook-matplotlib.qmd") {
      known <- names_here %in% names(python_names)
      names_here[known] <- python_names[names_here[known]]
    }
    used <- c(used, names_here)
  }
  # The preface claims more than two in three. The floor sits above the claim
  # on purpose: it trips while the sentence is still true, so the re-decision
  # happens before the book is wrong rather than after.
  share <- mean(used %in% families)
  if (share < 0.70)
    problems <- c(problems, sprintf(
      "the nine table families carry %.0f%% of plots; the preface claims more than two in three",
      share * 100))

  # Rule 5, errors on stage, is check_refusals.R's job and is not repeated here.

  # Printed rather than pasted into the condition message: R truncates a long
  # `stop()` string, and a list of thirty chapters is exactly the case where the
  # part that gets cut is the part you needed.
  if (length(problems)) {
    for (p in problems) message("  ", p)
    fail(sprintf("FAIL: the book breaks %d rules its preface states (listed above)",
                 length(problems)))
  }
  message(sprintf(
    "check_promises: OK (%d teaching chapters open with a question and gloss their first specification; nine families carry %.0f%% of plots)",
    length(teaching), share * 100))
  invisible(TRUE)
}
