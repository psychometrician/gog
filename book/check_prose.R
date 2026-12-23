# book/check_prose.R
# The book has one voice, and this is the half of it a machine can hold.
#
# Every convention in this book has drifted at least once, and always the same
# way: not by anyone deciding, but *by chapter*. A writer holds one file in their
# head for an afternoon and spells things consistently inside it. `design-laws.qmd`
# ran 16-0 on `gog` while `marks/zone.qmd` ran 1-7. Title Case sits in five
# headings, all in the first half of `transforms.qmd`. Em dashes were swept out of
# the teaching chapters in one pass and left in the reference chapters, so
# `index.qmd` had 1 and `combinations.qmd` had 40. Nobody reading either file
# alone would ever see the split, which is why these are checked rather than
# merely written down.
#
# What is checked here is only what is **true or false about a line**: a bold run
# is longer than eight words or it is not, an em dash is present or it is not.
# Sentence length is deliberately absent, and belongs to `book/readability.py`,
# which is a report and must stay one. A threshold on words per sentence gets
# satisfied by splitting sentences in half rather than by rewriting them, which is
# the metric improving while the prose gets worse.
#
# Scope is the book's prose and any English the book *shows* a reader: chunk
# comments, plot titles, axis labels and chunk options all reach the page. It is
# not the four packages. A diagnostic string in `r-pkg/gog/R/spec.R` is the
# package's voice and follows the package's conventions; on 2026-08-02 a session
# rewrote six of `query()`'s refusals to remove an em dash and then reverted
# itself, because the same character was already written 36 times across
# `atoms.R`, `render.R` and `spec.R`.
#
# Run from the repo root; sourced by r-pkg/gog/tests/test_basic.R.

# The help text of the four packages is read by the word-level rules too. It is
# the package's voice, so the em dash and the layout rules stay the book's own,
# but an idiom does not translate in a help page any better than in a chapter,
# and a prose review of the Python help in October 2026 found about 35 phrases
# these lists already held. Help is the text a reader gets from `?name`,
# `help(name)` or an editor's hover: roxygen in R, JSDoc in JavaScript, and the
# triple-quoted strings of Python and Julia, which hold their docstrings and the
# shared paragraphs those are built from. A private function's docstring is read
# as well: it is one `help()` away, and plain words cost it nothing. In the checkout of another project
# none of these folders exists, so nothing is read.
help_sources <- function() {
  c(list.files("r-pkg/gog/R", pattern = "[.]R$", full.names = TRUE),
    list.files("py-pkg/gog/gog", pattern = "[.]py$", full.names = TRUE),
    list.files("jl-pkg/GrammarOfGraphics/src", pattern = "[.]jl$", full.names = TRUE),
    # JavaScript's help is the JSDoc on the exports, which live in these six
    # files; `interactive.js` and `view.js` are page code, and their comments
    # are for whoever edits them.
    Filter(file.exists, file.path("js-pkg/gog/src", c("atoms.js", "spec.js", "render.js",
                                                     "columns.js", "errors.js", "tables.js"))))
}

# One file's help, as lines of plain text in their own places, so a report keeps
# the source's line number: every line that is not help is blank. `code` marks
# the lines of an example, which are read the way a chunk is (its comments and
# its titles, never its code).
help_lines <- function(f) {
  raw <- readLines(f, warn = FALSE)
  n <- length(raw)
  text <- character(n)
  code <- logical(n)
  ext <- tolower(sub(".*[.]", "", f))
  if (ext == "r") {
    in_ex <- FALSE
    for (i in seq_len(n)) {
      if (!grepl("^\\s*#'", raw[i])) { in_ex <- FALSE; next }
      t <- sub("^\\s*#' ?", "", raw[i])
      if (grepl("^@", t)) in_ex <- grepl("^@examples", t)
      # An argument's name is code, not a word of the sentence after it:
      # `@param text Columns that …` is not "text columns".
      text[i] <- sub("^@param\\s+\\S+\\s*", "", t)
      code[i] <- in_ex && !grepl("^@examples", t)
    }
  } else if (ext == "js") {
    inb <- FALSE; in_ex <- FALSE
    for (i in seq_len(n)) {
      l <- raw[i]
      if (!inb && grepl("^\\s*/\\*\\*", l)) { inb <- TRUE; in_ex <- FALSE }
      if (!inb) next
      ends <- grepl("*/", l, fixed = TRUE)
      t <- sub("^\\s*/\\*\\*\\s?", "", l)
      t <- sub("\\s*\\*/.*$", "", t)
      t <- sub("^\\s*\\* ?", "", t)
      if (grepl("^@", t)) in_ex <- grepl("^@example", t)
      # An example's caption is prose; the lines after it are code. An
      # argument's type and name are code too.
      t <- sub("^@param\\s+(\\{.*?\\}\\s*)?\\S+\\s*", "", t, perl = TRUE)
      text[i] <- sub("^@example\\s*", "", t)
      code[i] <- in_ex && !grepl("^@example", t)
      if (ends) { inb <- FALSE; in_ex <- FALSE }
    }
  } else {
    # Python and Julia: the triple-quoted strings. A Python example line starts
    # with its prompt, `>>>` or `...`, and Julia's are fenced, which the reader
    # below already treats as a chunk.
    ins <- FALSE
    for (i in seq_len(n)) {
      l <- raw[i]
      k <- lengths(regmatches(l, gregexpr('"""', l, fixed = TRUE)))
      if (!ins && k == 0L) {
        # A Python atom's one-line summary is a plain string beside its help.
        if (grepl("_helped(", l, fixed = TRUE))
          text[i] <- paste(gsub('^"|"$', "", regmatches(l, gregexpr('"([^"\\\\]|\\\\.)*"', l))[[1]]),
                           collapse = " ")
        next
      }
      t <- l
      if (!ins) t <- sub('^.*?"""', "", t, perl = TRUE)
      closes <- if (ins) k >= 1L else k >= 2L
      if (closes) t <- sub('""".*$', "", t)
      if (k %% 2L == 1L) ins <- !ins
      t <- trimws(t, "left")
      if (grepl("^(>>>|\\.\\.\\.)( |$)", t)) {
        t <- sub("^(>>>|\\.\\.\\.) ?", "", t)
        code[i] <- TRUE
      }
      text[i] <- t
    }
  }
  list(lines = text, code = code)
}

# `dirs` is a list rather than a fixed directory, and the reason is the site
# this book is linked from. It is held to these same rules, because it is the
# same voice reaching the same readers and a post that reads differently from
# the manual it links to is the thing this guard exists to prevent. It lives in
# its own repository and runs this file over its own pages from there, which is
# why one directory is named here and the argument stays open. A directory that
# is absent yields no files and no complaint.
check_prose <- function(dirs = "book", notes = c("CHANGELOG.md", "NEWS.md"),
                        help = help_sources()) {
  qmds <- unlist(lapply(dirs, function(d)
    list.files(d, pattern = "[.]qmd$", recursive = TRUE, full.names = TRUE)))
  # The English book only: a translated chapter (`first-plot.ko.qmd`) has its own
  # check. Written out rather than sourced, since this file also runs from the
  # blog's repository, where the book's shared helpers are not.
  qmds <- qmds[!grepl("[.][^./]{2}[.]qmd$", qmds)]

  # One rule for every build directory rather than a list of them: `_book/`,
  # `_site/` and `_freeze/` are all output, and a `_`-prefixed post is one the
  # author has deliberately withheld from the listing. This is the same test
  # `readability.py` already applies.
  qmds <- qmds[!grepl("/_", qmds, fixed = TRUE)]

  # The release notes, read in the book's register because they are written in
  # it and they are public: the first page many readers open. Three prose
  # reviews in one day caught their wording by hand ("falls back", "language
  # error"), and none of these rules read them. Only the newest section is read,
  # since a released entry is history and is not rewritten, and only the
  # word-level rules apply: every changelog bullet opens with a bold sentence by
  # design, and a version heading is not a chapter's label. A directory without
  # them, the site's, reads none.
  notes <- notes[file.exists(notes)]

  # Idiom. The list is a probe rather than a boundary: a phrase meaning something
  # other than the sum of its words is an idiom whether or not it is named here.
  # It is the translation test that makes this a rule instead of a preference —
  # the book is planned in every major language, and an idiom does not survive
  # into any of them. It becomes nonsense, or 26 translators invent 26 different
  # replacements.
  idioms <- c(
    "earns its keep", "earn their keep", "pays off", "pays back", "the giveaway",
    "under the hood", "out of the box", "rule of thumb", "at the end of the day",
    "boils down", "in a nutshell", "hand in hand", "bread and butter",
    "low-hanging", "heavy lifting", "moving parts", "sweet spot",
    "silver bullet", "best of both worlds", "from scratch", "bells and whistles",
    "apples to apples", "cuts both ways", "no free lunch",
    "elephant in the room", "tip of the iceberg", "second nature",
    "load-bearing", "the expert's convenience", "takes the part of", "take the part of",
    # Added after each one was written into a post on the site and read past by the
    # author, the reviewer and this guard. Every phrase here means something
    # other than the sum of its words, so a translator has to guess: "held" for
    # delayed, "part company" for differ, "falls behind" for is out of date.
    # The `earn` family, in every form. `earns its keep` and `earn their keep`
    # were on this list from the start and **a gerund walked straight past
    # them**: "This is the distinction earning its keep" is in `style.qmd` and
    # passed every build. Matching is `fixed = TRUE`, so each inflection has to
    # be written out; there is no stem to catch them all.
    "earning its keep", "earning their keep", "earn its keep",
    # The `put to work` family: a stock phrase standing in for "use", found in
    # three chapters at once by a reader-review of the cluster chapter. Each
    # inflection written out, as with `earn`.
    "put to work", "puts it to work", "put this to work", "puts this to work",
    "put it to work", "putting it to work", "put them to work",
    "puts this rule to work", "put this vocabulary to work",
    "earns its place", "earn its place", "earning its place",
    "earns a place", "earn a place", "earns a shortcut", "earn a shortcut",
    "worth reaching for", "reach for it", "reach for this", "reach for that",
    "ships with", "ship with", "refuses to ship",
    "consolation prize", "needing an apology", "needs an apology",
    "catches people out", "caught out", "takes doing", "getting away with",
    "check yourself on", "trip-up", "on the roadmap", "the exception that proves",
    "shrug at", "part company", "parts company", "falls behind",
    "fall behind", "held back", "the good news", "the bad news",
    "earned its keep", "on the fly", "down the line", "across the board",
    "go a long way", "goes a long way", "comes down to", "a far cry",
    "by and large", "hit the ground", "off the shelf", "battle-tested",
    "no small feat", "can of worms", "sharp edges", "rough edges",
    "win-win", "game-changer", "game-changing", "move the needle",
    "first-class citizen", "nuts and bolts", "in the box",
    # Written into the `range` band sections and caught by review rather than by
    # this list. Each is a stock phrase standing in for a plain verb, which is
    # the shape the entries above already cover: "tells a different story" for
    # differs, "fell back" for declined, "wins the lookup" for is found first,
    # "tells apart" for distinguishes.
    # ("leaves the other alone" was here too; the pattern for "leave ... alone"
    # below reaches it and every form like it.)
    "tells a different story", "tell a different story", "fell back",
    "falls back", "wins the lookup",
    # **"N times shorter"**, and its family. Not an idiom but a fixed shape, and
    # the one construction from this round worth making mechanical: it is always
    # ambiguous (does "three times shorter" mean a third, or three times as
    # long?), translators split on it, and unlike the figurative senses above it
    # can be matched exactly. Written into the `deviation` comparison and caught
    # by review. The literal form is "less than a third as long".
    "times shorter", "times smaller", "times lower", "times fewer",
    "times less",
    # The `tell apart` family, in every inflection. A stock phrase for
    # *distinguishes*, and the sweep it demanded is done: eight instances across
    # six files, four of them in `channels.qmd`. The replacements are all plain
    # verbs a translator can carry — *separates*, *is distinct from*, *stay
    # distinct*, *the operand decides which*. Matching is `fixed = TRUE`, so each
    # form has to be written out; there is no stem to catch them all.
    "tells apart", "tell apart", "told apart", "telling apart",
    "tells them apart", "tell them apart",
    # Found in the `surface` chapter by a reader-review, after a whole-book review
    # had read past them. "No amount of turning" for *turning alone does not*,
    # "the whole way" for *steadily* or *all of it*, "see past" for *see through*
    # (it also means *ignore*), "a standing hazard" for *a problem every view
    # has*. Each has a plain replacement a translator can carry.
    "no amount of", "the whole way", "see past", "standing hazard",
    # Found in the `operators` chapter by a reader-review: "written the other way
    # round" for *written in the reverse order*. Both spellings, since matching
    # is `fixed = TRUE`. "The other way" alone stays legal, because the book
    # uses it literally, for a direction.
    "the other way round", "the other way around",
    # Found in the `network` chapter by a reader-review: "to the byte" for
    # *exactly*, a compressed form the book also wrote as "byte for byte". One
    # phrase for one claim, and the one kept is the one a translator knows from
    # computing, with `utilities.qmd`'s section of that name explaining it.
    "to the byte",
    # Found by the chapter passes of September 2026, each written in and
    # removed by hand before this list held it. "Goes by" for *is called*, "to
    # spare" for *more than enough*, "clear of" for *not touching*, and "on the
    # whole," for *in general* (with its comma, which is the idiom: the book
    # also writes "on the whole plot", literally). "Leave alone", for *does not
    # change*, is a pattern below, since it takes words in its middle.
    "goes by", "to spare", "clear of", "on the whole,", "and friends",
    # Found in the new section on parentheses in `operators.qmd` by a
    # reader-review: "the order can work against you" for *can group a sentence
    # in a way you did not mean*. Every inflection, since matching is fixed.
    "work against", "works against", "worked against", "working against",
    # Found in a table rather than a chapter: the `milestones` notes read
    # "income takes off", a phrasal verb for *starts to rise fast*, drawn on
    # plots in three chapters. Every inflection, since matching is fixed.
    "takes off", "take off", "taking off", "took off",
    # Found in new refusal prose (November 2026) by a reader-review: "the way out"
    # for *the fix*, and "break ties" for *order rows whose values are equal*.
    # Every inflection, since matching is fixed.
    "the way out", "break ties", "breaks ties", "breaking ties", "broke ties",
    "break the tie", "breaks the tie",
    # Found in the Flow chapter's colors section by a reader-review: "more or
    # less see-through" for *how see-through*, since "more or less" also means
    # *roughly*. ("Stand out" was beside it; it is a pattern below, since
    # "stands outside" is literal and a fixed phrase would match it.)
    "more or less",
    # Found by the reviews of the box, ribbon, text and path chapters (October
    # 2026), each rewritten by hand before this list held it. "Run together" for
    # *merge*; "verdict", a court's word, for the engine's answer; "go to" in
    # front of a link for *see*, which reads as moving somewhere; and "a box's
    # body" for the box itself, a part no reader can find on the plot. Every
    # inflection, since matching is fixed.
    "run together", "runs together", "ran together", "running together",
    "verdict", "go to [", "goes to [", "box's body"
  )

  # The announcement: a clause saying a point is worth knowing, seeing or stating,
  # set in front of the point itself. A reader in a second language parses the
  # clause, finds nothing in it, and then reads the point. Forty-seven were
  # swept in September 2026 and they kept coming back, one chapter at a time.
  # *Worth* as a value judgment stays ("worth your time", "worth naming a
  # point"), so only the announcing verbs are listed. The preface's signed
  # section keeps its one, in the author's own voice.
  announcements <- c("worth knowing", "worth seeing", "worth noticing",
                     "worth stating", "worth pointing out", "worth remembering",
                     "worth a look")
  announcement_exempt <- list("index.qmd" = "worth stating plainly")

  # A second word for something the book names one way, each retired by a
  # ruling of September 2026. The pointer, never the mouse (a trackpad has
  # none); valid grammar, the engine's word; the PDF, one of the two editions'
  # names; a closed-shape fill, since *glyph* names a point's symbol alone.
  # Only forms that cannot be literal are listed: `style.qmd` prints gray on
  # paper, and the preface's author drew on paper. A mark joined to its
  # transforms by `*` is a compound mark, a term the Operators chapter
  # introduces; "derived layer" was its second name, in the Python chapter,
  # until October 2026. The lines `theme(frame = )` draws around a panel are the
  # frame: "the axis lines" made them part of an axis, which `axis = FALSE` does
  # not remove, and "the panel's lines" did not say which lines. The `gdp`
  # column is GDP per person: the book wrote "per capita" 47 times and "per
  # person" 23, in prose and in axis labels both, until October 2026, and
  # "per person" is the one a translator does not have to look up. `bin`,
  # `count` and `density` are the counting transforms, named for what they do,
  # and "inventing transforms" was their name until October 2026: the family is
  # defined by supplying its own measure rather than by how many columns it
  # reads (`zone * bin` reads two), and "invented" is also the book's word for
  # data that was made up. `facet`, `group` and `play` *split* the rows, and
  # *divide* is `proportion`'s arithmetic, so "divides the rows" put the
  # arithmetic's word on the split; two prose reviews of October 2026 flagged it.
  # `pattern` takes a **stroke pattern** on a stroke and a **fill texture** on a
  # fill, the words the engine's refusals print. "A hatch" and "a dash" named the
  # two groups until October 2026, but `"hatch"` is one value of the setting and
  # `"solid"` is neither, so the group names claimed the setting turned into one
  # of its values. A sentence about a plot drawn with `"hatch"` or `"dashed"`
  # still says hatch or dash. The packages' help text says the same.
  # The book says "log scale", 203 times in 27 files when Cluster wrote
  # "logarithmic scale" once, so a reader met a second name for one scale.
  retired <- c("logarithmic scale" = "log scale",
               "divides the rows" = "splits the rows", "divide the rows" = "split the rows",
               "divided the rows" = "split the rows", "dividing the rows" = "splitting the rows",
               "the mouse" = "the pointer", "legal grammar" = "valid grammar",
               "derived layer" = "compound mark",
               "the axis lines" = "the frame", "the panel's lines" = "the frame",
               "the printed page" = "the PDF", "the printed figure" = "the PDF",
               "printed sequence" = "the PDF", "on paper and in the pdf" = "in the PDF",
               "picture-computing" = "a transform that computes a whole picture",
               "closed-glyph" = "closed-shape", "per capita" = "per person",
               "inventing transform" = "counting transform",
               "a fill's hatch" = "a fill texture", "a stroke's dash" = "a stroke pattern",
               "fill hatch" = "fill texture", "stroke dash" = "stroke pattern",
               "a hatch on" = "a fill texture on", "a dash on" = "a stroke pattern on",
               "the five dashes" = "the five stroke patterns")

  # `index.qmd` quotes an imagined fluent expert saying "the difficulty earns its
  # keep". That sentence is the one the preface is arguing *against*, and removing
  # its idiom would remove the thing being shown. The rules govern prose the book
  # writes, never text it quotes.
  idiom_exempt <- list("index.qmd" = "difficulty earns its keep")

  # gog is one grammar in four languages, and the prose speaks for all four.
  # The code chunks are R with a tab per language, so a sentence about the
  # grammar never calls a thing R's unless it is: a *table*, not a data frame
  # or a tibble; *your session*, not your R environment or workspace; *the
  # colors themselves*, not a character vector. The bindings part and the
  # preface's install section are where R is R, and they are exempt; so is the
  # one sentence in the Data chapter that names all four tables side by side.
  r_only <- c("data frame", "tibble", "r environment", "your workspace",
              "character vector", "vector of colors", "color vector")
  r_only_exempt <- list("data.qmd" = "a data frame in r,")

  # Two names for one kind of column. The book's kinds are *continuous* and
  # *categorical*, the words the engine's refusals lead with. "Numeric" and
  # "text" name what a column holds, not how the grammar reads it, and a column
  # of numbers with a declared order is categorical, so as labels for the kinds
  # they are wrong as well as second. Where what a column holds is the point,
  # say it in words: "a column of text", "a column that holds numbers". The
  # book had 14 "numeric column" against 8 "continuous column", and 18 "text
  # column" against 19 "categorical column", before the 2026-09-12 sweep.
  # "A numeric one" is the same word with the noun left out, found in October
  # 2026 in a sentence that had just said "a categorical column".
  # The axis that holds one takes the same word: a *categorical axis*. The book
  # had 34 of those against 16 "category axis" until the 2026-10-23 sweep, and
  # a reviewer reading the point chapter found both in one paragraph.
  kinds <- c("numeric column", "a numeric one", "text column", "string column", "discrete column",
             "numeric or categorical", "categorical or continuous",
             "column of categories", "category column",
             "category axis", "category axes", "numeric domain",
             "number column")

  # A sentence is written; a plot is drawn. The reader writes a specification,
  # the engine draws the plot from it, and "write a plot" collapses the two
  # things the whole book keeps apart. Each inflection written out, as with
  # `earn`, since matching is fixed.
  plot_verbs <- c("write a plot", "writes a plot", "writing a plot", "wrote a plot",
                  "written a plot", "write the plot", "writes the plot",
                  "writing the plot", "wrote the plot", "written the plot",
                  "write plots", "writing plots")

  # One spelling, the American one. Spelling went unchecked until 2026-09-18,
  # and that day showed the cost: Law 8 was written `Pronounceable ≠ Useable` in
  # `combinations.qmd` and `CONTRIBUTING.md`, and `Pronounceable ≠ Usable` in the
  # heading that names it. The heading was right twice over, since American English takes
  # `usable` and `marks/bar.qmd` already links to the anchor built from it.
  #
  # Only variants that cannot appear as data are listed. `colour` is deliberately
  # absent: it is a real R export, kept so it can be refused, and the style
  # chapter writes it. `grey` is absent for the same reason, R's `grey80` being a
  # color name rather than a word.
  # Two closed compounds join the list, American usage writing each as one
  # word: "arrowhead" and "partway", as the book already does everywhere else.
  # "Misspelt" is the British form of "misspelled", and it was written four
  # times into the 0.6.2 release notes before a prose review caught it.
  spelling <- c("useable", "centre", "behaviour", "normalise", "labelled",
                "arrow head", "part way", "misspelt")

  # Jargon with a plain description available. A reader asked what a polyline
  # was; the answer, straight pieces laid end to end from one row's point to the
  # next, is shorter than the reader's stop, so the book says that instead.
  #
  # `tread` and `riser` are the same case from a different trade. They are the
  # exact terms for the two parts of a stair, so they are not loose writing, but
  # they come from carpentry rather than from this subject, and a translator has
  # to find a building term in each language for a shape the book can name
  # directly. A step function is flat between observations and *jumps* at each
  # one, which is the word the statistics of step functions already uses, and
  # the chapter's own definition sentence reached for "the flat part" and "the
  # jump" first. So the book says those, and in the cube, where the jump is a
  # rectangle rather than a segment, "a vertical face".
  # `jamo` (자모) was the third: Hangeul's individual letters, its consonants and
  # its vowels. It is the right Korean word and the book used it twice, in two
  # adjacent lines of one paragraph, then never again — and the paragraph itself
  # switched to "consonants" and "vowels" one sentence later. A reader who does
  # not read Korean has to hold a term that earns nothing, and the metaphor the
  # whole book runs on (a mark is a consonant, a position is a vowel) is already
  # in plain words everywhere else. Hangeul and Hunminjeongeum stay: one names
  # the writing system, the other a book, and neither has an English equivalent.
  jargon <- c("polyline", "tread", "riser", "jamo")

  # One place transcribes an engine diagnostic word for word, and a diagnostic is
  # the *package's* sentence, not the book's. The book has to quote it exactly or
  # it is claiming output the reader will not get, so the em dash stays and the
  # engine keeps its own punctuation. (channels.qmd used to be the second such
  # place; its quoted refusal became a live chunk, whose output the reader gets
  # from the engine itself.)
  dash_exempt <- list(
    "transforms.qmd" = "a share is a share *of*"
  )
  dash_ok <- function(short, line) {
    ex <- dash_exempt[[short]]
    !is.null(ex) && grepl(ex, line, fixed = TRUE)
  }

  # `—` is also a *glyph* on the combinations grids, where it sits beside `●` and
  # `✅` and means "the mark has no such feature". A symbol is not punctuation, so
  # those uses stay, and they are recognized by shape rather than by filename: the
  # whole content of a string in code, or the first thing inside a legend label,
  # or a comment defining the symbol. Anything else on the line is still checked.
  ungl <- function(s) {
    s <- gsub("\"—\"", "\"\"", s)          # "—", the glyph as a code value
    s <- gsub("\\*\\*—", "**", s)          # **— none**, a legend label
    s <- gsub("^\\s*#\\s+—\\s", "# ", s) # #   —  the mark has no such feature
    s <- gsub("\\|\\s*—\\s*(?=\\|)", "| ", s, perl = TRUE)  # | — | a cell that is the glyph
    s
  }

  # The Nine Laws carry official names, set in spec §4.
  # `## Law 5: Explicit Over Implicit` is that name, not Title
  # Case drift, and rewriting it here would desync the chapter from the law.
  law_heading <- "^#+\\s*Law\\s+[0-9]"

  # Title Case is found by capitalization, so the proper nouns have to be named or
  # every one of them is a false positive. Keep this list short and concrete: it
  # is cheaper to add a name here than to weaken the rule into uselessness.
  # `gog` is deliberately absent. This list whitelists *capitalized* words, and
  # the package name is lowercase everywhere now, so an entry for it could never
  # match the `^[A-Z]` test below.
  proper <- c("R", "Python", "Julia", "JavaScript", "LOESS", "SVG", "PDF",
              "GIF", "HTML", "CSS", "SQL", "CSV", "JSON", "Quarto", "Quarto's", "Posit",
              "Arrow", "Anthropic", "Wilkinson", "Playfair", "Herschel", "Bertin",
              "Tufte", "Sejong", "Hangeul", "Hunminjeongeum", "Mercator", "Sankey",
              "Korean", "English", "American", "Pacific", "Law", "Part", "Jupyter",
              "RStudio", "Windows", "macOS", "Linux", "CRAN", "PyPI", "ISO",
              "Cartesian", "Continuous", "Categorical", "Nine", "Laws",
              "R's", "Wilkinson's", "Hangeul's", "gog's", "Sejong's")

  MAX_HEADING <- 8
  MAX_BOLD <- 8

  # The English a chunk shows a reader: a title or an axis name drawn into the
  # SVG, a caption, and a comment printed beside the code. Each stays English in
  # every edition, since a plot's text and its code are never translated, so a
  # figure of speech there is one no translator can repair. The prose checks
  # below never read them: "Every point sits clear of the panel edge" was a
  # title in `scales.qmd`, under an idiom this list already held. A title
  # spelled for another language inside a string (`py_plot("... title(\"...\")")`)
  # is the same title as its R chunk's, so only the R spelling is read.
  shown_strings <- function(line) {
    out <- character(0)
    m <- regmatches(line, gregexpr(
      '\\b(title|subtitle|caption|x_label|y_label|z_label)\\(\\s*"((\\\\.|[^"\\\\])*)"', line, perl = TRUE))[[1]]
    if (length(m)) out <- sub('^[a-z_]+\\(\\s*"(.*)"$', "\\1", m)
    if (grepl("^\\s*#\\|\\s*fig-cap:", line))
      out <- c(out, sub("^\\s*#\\|\\s*fig-cap:\\s*", "", line))
    if (grepl("^\\s*#(?!\\|)", line, perl = TRUE))
      out <- c(out, sub("^\\s*#+\\s*", "", line))
    out
  }

  # Strip inline code before counting anything. A code span is one name however
  # many spaces are inside it, and `` `—` `` in the combinations legend is a glyph
  # in a table rather than punctuation in a sentence.
  # Lowercase on purpose. An uppercase placeholder reads as a capitalized word to
  # the Title Case rule below, and every heading naming an atom becomes a hit.
  strip_code <- function(s) gsub("`[^`]*`", "code", s)

  nwords <- function(s) {
    s <- strip_code(s)
    s <- gsub("[*_]", "", s)
    s <- trimws(gsub("\\s+", " ", s))
    if (!nzchar(s)) return(0L)
    length(strsplit(s, " ", fixed = TRUE)[[1]])
  }

  bad_bold <- character(0)
  bad_dash <- character(0)
  bad_head <- character(0)
  bad_case <- character(0)
  bad_call <- character(0)
  bad_idiom <- character(0)
  bad_r <- character(0)
  bad_kind <- character(0)
  bad_verb <- character(0)
  bad_jargon <- character(0)
  bad_spelling <- character(0)
  bad_look <- character(0)
  bad_arg <- character(0)
  bad_label <- character(0)
  bad_announce <- character(0)
  bad_retired <- character(0)

  for (f in c(qmds, notes, help)) {
    is_help <- f %in% help
    code <- NULL
    if (is_help) {
      h <- help_lines(f)
      lines <- h$lines
      code <- h$code
    } else {
      lines <- readLines(f, warn = FALSE)
    }
    short <- if (is_help) f else sub("^.*book/", "", f)
    is_note <- f %in% notes
    if (is_note) {
      # The newest section: from the first version heading to the next. A version
      # heading is the shallowest level that occurs more than once, which is `##`
      # under the changelog's one title and `#` in `NEWS.md`, R's own shape for
      # `news()`. Every other line is blanked rather than dropped, so a report
      # keeps its line number.
      depth <- nchar(sub("^(#+).*", "\\1", grep("^#+ ", lines, value = TRUE)))
      level <- suppressWarnings(min(as.integer(names(which(table(depth) > 1L)))))
      heads <- if (is.finite(level)) grep(paste0("^#{", level, "} "), lines) else integer(0)
      keep <- if (length(heads)) {
        seq(heads[1] + 1L, if (length(heads) > 1L) heads[2] - 1L else length(lines))
      } else seq_along(lines)
      lines[-keep] <- ""
      short <- basename(f)
    }
    # Help is read as the notes are, by the word-level rules alone, and the em
    # dash is the package's to keep.
    is_note <- is_note || is_help
    in_chunk <- FALSE
    in_yaml <- FALSE
    where <- function(i) sprintf("  %s:%d  %s", short, i, trimws(lines[i]))

    # A bold run is tracked across lines, because prose here is hard-wrapped at
    # about 80 characters and a bolded sentence is usually longer than that. The
    # first version of this check read one line at a time and silently missed
    # every wrapped one, which is the same line-wrap blind spot that hid three of
    # eleven hits in the 2026-08-01 rename.
    b_open <- FALSE; b_start <- NA_integer_; b_text <- ""; b_item <- FALSE

    for (i in seq_along(lines)) {
      line <- lines[i]

      # YAML front matter carries the chapter title, which is prose a reader sees.
      if (!is_help && i == 1L && grepl("^---\\s*$", line)) { in_yaml <- TRUE; next }
      if (in_yaml) {
        if (grepl("^---\\s*$", line)) in_yaml <- FALSE
        else if (grepl("—", line)) bad_dash <- c(bad_dash, where(i))
        next
      }

      if (grepl("^\\s*```", line)) { in_chunk <- !in_chunk; next }
      in_example <- in_chunk || (is_help && code[i])

      # Inside a chunk, every em dash reaches the reader one way or another: in a
      # comment they read, in a `title()` string drawn into the SVG, or in a
      # `#| fig-cap` rendered as a caption.
      if (in_example) {
        if (!is_help && grepl("—", ungl(line)) && !dash_ok(short, line))
          bad_dash <- c(bad_dash, where(i))
        for (shown in shown_strings(line)) {
          low_s <- tolower(gsub("*", "", shown, fixed = TRUE))
          for (p in idioms) {
            if (!grepl(p, low_s, fixed = TRUE)) next
            ex <- idiom_exempt[[short]]
            if (!is.null(ex) && grepl(ex, low_s, fixed = TRUE)) next
            bad_idiom <- c(bad_idiom, sprintf("  %s:%d  \"%s\"", short, i, p))
          }
          for (p in names(retired)) {
            if (grepl(p, low_s, fixed = TRUE))
              bad_retired <- c(bad_retired,
                               sprintf("  %s:%d  \"%s\" -> %s", short, i, p, retired[[p]]))
          }
        }
        next
      }

      if (grepl("^\\s*:::\\s*\\{?\\.callout", line)) {
        bad_call <- c(bad_call, where(i))
        next
      }

      # --- Headings ---------------------------------------------------------
      if (is_note && grepl("^#+\\s", line)) next
      if (grepl("^#+\\s+\\S", line)) {
        h <- sub("^#+\\s+", "", line)
        h <- gsub("\\{#[^}]*\\}", "", h)   # explicit anchors are not words
        n <- nwords(h)
        # A heading is prose a reader sees, so it is checked for the em dash too.
        # The first version returned before this point and never looked.
        if (grepl("—", ungl(strip_code(h))) && !dash_ok(short, line))
          bad_dash <- c(bad_dash, where(i))
        # Two sentences in a heading is the same defect as an over-long one: the
        # argument has climbed out of the paragraph and into the label.
        # A capital after the stop is what marks a second sentence. Requiring it
        # keeps "Plot-level vs. layer-level data" out of the report.
        if (n > MAX_HEADING || grepl("[.!?]\\s+[A-Z]", h))
          bad_head <- c(bad_head, sprintf("  %s:%d  [%dw] %s", short, i, n, trimws(h)))
        if (!grepl(law_heading, line)) {
          # A word opening a second sentence is capitalized by grammar, not by
          # Title Case, so it is neutralized before the count.
          h2 <- gsub("([.!?])\\s+[A-Z]", "\\1 x", strip_code(h))
          # `3-D` is the book's own spelling, written 30 times in the prose.
          # Stripping the punctuation below leaves a bare `D`, which reads as a
          # capitalized word and fails every heading that names the term. The
          # term is neutralized rather than adding `D` to the proper-noun list,
          # which would excuse a real capital anywhere in a heading.
          h2 <- gsub("[0-9]-D\\b", "", h2)
          words <- strsplit(trimws(gsub("[^A-Za-z' ]", " ", h2)), "\\s+")[[1]]
          words <- words[nzchar(words)]
          if (length(words) > 1L) {
            capd <- words[-1][grepl("^[A-Z]", words[-1]) & !(words[-1] %in% proper)]
            if (length(capd))
              bad_case <- c(bad_case, sprintf("  %s:%d  %s   (%s)", short, i,
                                              trimws(h), paste(capd, collapse = ", ")))
          }
        }
        next
      }

      prose <- strip_code(line)

      # --- Em dash ----------------------------------------------------------
      if (!is_help && grepl("—", ungl(prose)) && !dash_ok(short, line))
        bad_dash <- c(bad_dash, where(i))

      # --- Idiom ------------------------------------------------------------
      low <- tolower(line)
      # Bold and italic markers split a phrase ("A **text** column"), and every
      # list below is matched as a fixed phrase, so read through the markers.
      low <- gsub("*", "", low, fixed = TRUE)
      for (p in idioms) {
        if (grepl(p, low, fixed = TRUE)) {
          ex <- idiom_exempt[[short]]
          if (!is.null(ex) && grepl(ex, low, fixed = TRUE)) next
          bad_idiom <- c(bad_idiom, sprintf("  %s:%d  \"%s\"", short, i, p))
        }
      }

      for (p in names(retired)) {
        if (grepl(p, low, fixed = TRUE))
          bad_retired <- c(bad_retired, sprintf("  %s:%d  \"%s\" -> %s", short, i, p, retired[[p]]))
      }

      for (p in announcements) {
        if (grepl(p, low, fixed = TRUE)) {
          ex <- announcement_exempt[[short]]
          if (!is.null(ex) && grepl(ex, low, fixed = TRUE)) next
          bad_announce <- c(bad_announce, sprintf("  %s:%d  \"%s\"", short, i, p))
        }
      }

      # The two phrases below are patterns rather than fixed strings, and each is
      # read across the line break, since prose here is hard-wrapped and both
      # were split by one ("how you" at a line's end, "look" at the next line's
      # start). A hit counts on the line where it starts, so the next line does
      # not report it a second time.
      after <- if (i < length(lines)) tolower(gsub("*", "", trimws(lines[i + 1L]), fixed = TRUE)) else ""
      joined <- paste(low, after)
      starts_here <- function(pat) {
        at <- gregexpr(pat, joined, perl = TRUE)[[1]]
        any(at > 0 & at <= nchar(low))
      }

      # "Leave alone" for *does not change*, with up to three words between the
      # two: "leaves it alone", "leaves a level one alone". The words in the
      # middle are what a fixed phrase cannot reach.
      if (starts_here("\\bleav(e|es|ing)( \\S+){0,3} alone\\b"))
        bad_idiom <- c(bad_idiom, sprintf("  %s:%d  \"%s\"", short, i, "leave ... alone"))

      # "Stand out" for *is easy to find*, in every inflection. The word
      # boundary after "out" is what keeps "stands outside the syllable", which
      # is literal, out of the report.
      if (starts_here("\\b(stand|stands|standing|stood) out\\b"))
        bad_idiom <- c(bad_idiom, sprintf("  %s:%d  \"%s\"", short, i, "stand out"))

      # "Stands in" for *is in* or *is drawn in*: a mark has no feet, and "stand
      # in" is also a phrasal verb for *replace someone*. Fourteen were swept in
      # October 2026, to "is in the second layer", "is drawn in the cube", "is
      # in front of the crater". The boundary after "in" keeps "stands inside"
      # literal. The preface's signed section keeps its one, a person standing
      # in a position, in the author's own voice.
      if (starts_here("\\b(stand|stands|standing|stood) in\\b") &&
          !(short == "index.qmd" && grepl("could be standing in it", joined, fixed = TRUE)))
        bad_idiom <- c(bad_idiom, sprintf("  %s:%d  \"%s\"", short, i, "stands in -> is in"))

      # "Stands on" for *is on*, *is drawn on* or *starts at*, the same figure one
      # preposition over: "the mark stands on the left", "a block stands on the
      # total before it", "nothing standing on it". Two prose reviews of October
      # 2026 flagged it, and nine were swept that day. A person does stand on a
      # side, so "you stand on" stays literal.
      if (starts_here("(?<!\\byou )\\b(stand|stands|standing|stood) on\\b"))
        bad_idiom <- c(bad_idiom, sprintf("  %s:%d  \"%s\"", short, i, "stands on -> is on"))

      # "Stands at", "stands still", "stands upright" and their kin: the same
      # figure again, for *is at*, *is drawn at*, *does not move*, *is upright*.
      # A prose review listed thirteen in October 2026, and a sweep found 46 in
      # 18 chapters. Every word after "stand" here has no literal use in the
      # book: a person does stand, so "you stand" stays, and "stand alone",
      # "stand between", "stand there" and "stand for" are left out because the
      # book holds each in a sense of its own. "Near" joined in November 2026,
      # when "China and India stand near the top of the cube" passed the guard
      # and a prose review caught it.
      if (starts_here(paste0("(?<!\\byou )\\b(stand|stands|standing|stood) ",
                             "(at|still|apart|upright|side by side|next to|beside|above|",
                             "below|around|together|somewhere|over|after|far|near)\\b")))
        bad_idiom <- c(bad_idiom, sprintf("  %s:%d  \"%s\"", short, i, "stands at -> is at"))

      # "Sits" for *is*, *is drawn* or *is placed*, in every inflection: the
      # figure of the rules above with a chair instead of feet, and too
      # informal for the book's register (ruled October 2026, when 224 were
      # swept). A value falls in a bin, a mark is drawn at a place, a label is
      # written in a region. A person does sit, so "you sit" stays.
      if (starts_here("(?<!\\byou )\\b(sit|sits|sitting|sat)\\b"))
        bad_idiom <- c(bad_idiom, sprintf("  %s:%d  \"%s\"", short, i, "sits -> is"))

      # "Runs its own total" for *has its own running total*: "run" is the verb
      # of a program or a race, and a translator has to guess which. Flagged by
      # the same two reviews, in the `cumulative` sections, where each group
      # *adds up* its own total.
      if (starts_here("\\b(run|runs|running|ran) (its|their) own (running )?totals?\\b"))
        bad_idiom <- c(bad_idiom, sprintf("  %s:%d  \"%s\"", short, i, "runs its own total -> adds up its own total"))

      # "A mapping earns a legend": a merit figure for the test between mapping
      # and setting, swept in September 2026 to "gets a legend", "gets an axis".
      # The fixed entries above already report "earns its keep" and "earns a
      # place", so they are left out here rather than reported twice.
      if (starts_here("\\bearns? (a|an|no|none|the|neither|one)\\b(?! (place|shortcut))"))
        bad_idiom <- c(bad_idiom, sprintf("  %s:%d  \"%s\"", short, i, "earns a legend"))

      # The order in which operators combine has one verb, *groups*: `*` groups
      # before `+`, and Julia groups `|` together with `+`, from left to right.
      # The order itself is precedence. Ruled in October 2026, when a review
      # found that one rule worded six ways in the chapters that teach it ("is
      # applied before", "comes before", "has higher precedence", "the same
      # precedence as", "a precedence table", "puts `|` below `+`"), twenty
      # times in six chapters. A reader could not tell whether six wordings
      # meant six rules. "Binds before" is listed as well: a refusal said it
      # until the same change. Read across the line break, like the two
      # patterns above. "Is applied" stays legal for anything but an operator,
      # since a log scale is applied before `bin` cuts. A `*` arrives here as an
      # empty code span, because the emphasis markers were removed from the
      # line, so each class of operators allows the empty one.
      precedence <- list(
        c("`[+|/]?` (is|are) applied\\b", "`+` is applied", "`+` groups"),
        c("\\boperators? (is|are) applied (first|before|after|last)\\b",
          "an operator is applied first", "an operator groups first"),
        c("`[+|/]?` (come|comes) (first|before|after|last)\\b",
          "`+` comes before", "`+` groups before"),
        c("\\bsame precedence\\b", "the same precedence", "groups together with"),
        c("\\b(higher|lower) precedence\\b", "higher precedence", "groups before"),
        c("\\bprecedence table\\b", "precedence table", "precedence"),
        c("\\bbinds (before|after|tighter|looser)\\b", "binds before", "groups before"),
        c("`[+|/]?` (below|above) `[+|/]?`", "puts `|` below `+`", "groups `|` after `+`"))
      for (q in precedence) {
        if (starts_here(q[1]))
          bad_retired <- c(bad_retired, sprintf("  %s:%d  \"%s\" -> %s", short, i, q[2], q[3]))
      }

      # A transform *writes* the columns it adds, the word of the Transforms
      # section "Columns a transform writes". Ruled in October 2026, when 26
      # sentences in eight chapters said "invents", "makes" or "produces" for
      # the same thing, and a prose review found eleven more the same day.
      # "Invents" was 21 of them, and it is also the book's word for data that
      # was made up ("The numbers are invented"). That plain sense stays legal:
      # the pattern matches "invents", "invented" or a form of "produce" only,
      # near a word that names a column or a measure. The old family name,
      # "inventing transforms", is in the retired list above. "Makes" is too
      # common a word for a pattern, so it is left to the prose reviewer.
      if (starts_here("\\b(invent(s|ed)?|produc(e|es|ed|ing))\\b( \\S+){0,3} (column|count|counts|measure|measurement|axis|share|shares|height|y|low|pair)\\b"))
        bad_retired <- c(bad_retired, sprintf("  %s:%d  \"%s\" -> %s", short, i,
                                              "invents the column", "writes the column"))

      # --- R-only wording ---------------------------------------------------
      # A release note names the package a change is in ("In R, …"), so it
      # speaks for one binding where it says so, as a binding chapter does.
      if (!is_note && !grepl("^(bindings/|index\\.qmd)", short)) {
        for (p in r_only) {
          if (grepl(p, low, fixed = TRUE)) {
            ex <- r_only_exempt[[short]]
            if (!is.null(ex) && grepl(ex, low, fixed = TRUE)) next
            bad_r <- c(bad_r, sprintf("  %s:%d  \"%s\"", short, i, p))
          }
        }
      }

      # --- Two names for one kind of column ---------------------------------
      for (p in kinds) {
        if (grepl(p, low, fixed = TRUE)) {
          bad_kind <- c(bad_kind, sprintf("  %s:%d  \"%s\"", short, i, p))
        }
      }

      # --- A sentence is written, a plot is drawn ----------------------------
      for (p in plot_verbs) {
        if (grepl(p, low, fixed = TRUE)) {
          bad_verb <- c(bad_verb, sprintf("  %s:%d  \"%s\"", short, i, p))
        }
      }

      # --- One spelling, the American one ------------------------------------
      # Read the code-stripped line, unlike the lists above. A British spelling
      # inside backticks is data rather than prose: `design-laws.qmd` writes
      # ``border_colour`` and ``centre`` to show what the grammar refuses, and
      # the first thing this check did on the whole book was flag that sentence.
      low_prose <- tolower(gsub("*", "", prose, fixed = TRUE))
      for (p in spelling) {
        if (grepl(p, low_prose, fixed = TRUE)) {
          bad_spelling <- c(bad_spelling, sprintf("  %s:%d  \"%s\"", short, i, p))
        }
      }

      # --- Jargon with a plain description available -------------------------
      for (p in jargon) {
        if (grepl(p, low, fixed = TRUE)) {
          bad_jargon <- c(bad_jargon, sprintf("  %s:%d  \"%s\"", short, i, p))
        }
      }

      # --- "How you look" with nothing to look at ----------------------------
      # "Turning the plot changes how you look, never what the plot claims"
      # leaves the reader to supply what is looked at, and read literally it is
      # about the reader's appearance. The book means "how you look at the plot"
      # and writes the object in everywhere else. Read across the line break,
      # like the pattern above.
      if (starts_here("how you\\s+look(?!\\s+at\\b)"))
        bad_look <- c(bad_look, where(i))

      # --- An argument named without a value is written `name = )` ----------
      # The book names a setting without its value as `style(size = )`, with the
      # space, a hundred times over. A span that drops it reads as a second
      # spelling of the same thing. A span naming two, `theme(width =, height =)`,
      # is written both ways in the book and is left alone.
      for (span in regmatches(line, gregexpr("`[^`]*`", line))[[1]]) {
        if (grepl("\\S =\\)", span) && !grepl("=,", span, fixed = TRUE))
          bad_arg <- c(bad_arg, sprintf("  %s:%d  %s", short, i, span))
      }

      # --- A bold label that runs on with a comma -----------------------------
      # A list item may open with a bold label in two shapes: `**Label.**`, the
      # period inside the bold, or a glossary's `**term**:`. A label run on with
      # a comma, `- **Continuous**, any numeric column`, is neither: the bold
      # ends no sentence and introduces no definition, and a reader cannot tell
      # whether the words after it describe the term or continue a list. The
      # bold-length rule below cannot see it, since the label is short.
      if (!is_note && grepl("^\\s*([-*+]|[0-9]+\\.)\\s+\\*\\*[^*]+\\*\\*[,;]", line))
        bad_label <- c(bad_label, where(i))

      # --- Bolded sentences -------------------------------------------------
      # A short bold run-in label may open a *list item*, with the terminal
      # period inside the bold. That is a layout device, and it is the only
      # carve-out: a bold label opening an ordinary paragraph is emphasis, and
      # goes. Anything longer, or anywhere else, is a sentence wearing bold, and
      # a bolded sentence reads as a box, which is what the 33 callouts were
      # removed for.
      if (is_note) next                      # a bullet's bold lead is the form
      if (!nzchar(trimws(line))) {           # a blank line ends a paragraph, so
        b_open <- FALSE; b_text <- ""        # an unmatched `**` cannot run away
      } else {
        # `strsplit` drops trailing empty fields, so a line *ending* in `**`
        # comes back one segment short and the closing delimiter is never seen.
        # The run then stays open and swallows the next line. Count the
        # delimiters and pad instead of trusting the split.
        ndelim <- if (grepl("**", line, fixed = TRUE))
          length(gregexpr("**", line, fixed = TRUE)[[1]]) else 0L
        segs <- strsplit(line, "**", fixed = TRUE)[[1]]
        if (length(segs) < ndelim + 1L)
          segs <- c(segs, rep("", ndelim + 1L - length(segs)))
        nseg <- length(segs)
        for (j in seq_len(nseg)) {
          if (b_open) b_text <- paste0(b_text, segs[j])
          if (j < nseg) {                    # a `**` delimiter follows
            if (b_open) {
              n <- nwords(b_text)
              punct <- grepl("[.!?]\\s+[A-Z]", b_text) ||
                (grepl("[.!?]$", trimws(b_text)) && n > 3L)
              if ((n > MAX_BOLD || punct) && !(b_item && n <= MAX_BOLD))
                bad_bold <- c(bad_bold, sprintf("  %s:%d  [%dw] **%s**",
                                                short, b_start, n, trimws(b_text)))
              b_open <- FALSE; b_text <- ""
            } else {
              b_open <- TRUE; b_start <- i; b_text <- ""
              # A run-in label is the first bold on a list-item line.
              b_item <- (j == 1L) && grepl("^\\s*([-*+]|[0-9]+\\.)\\s+$", segs[1])
            }
          }
        }
        if (b_open) b_text <- paste0(b_text, " ")   # the run crosses a line break
      }
    }
  }

  # --- The English a table draws ------------------------------------------
  # A text column of a shared table reaches the page through `label()`, and its
  # values stay English in every edition, like a title. The `milestones` notes
  # read "income takes off" and "the long plateau", drawn in three chapters,
  # while every check here read only the chapters. So each value with more than
  # one word, in each table the book's `R/data.R` builds, is read against the
  # idiom list. A directory without that file has no tables, which is the site.
  bad_data <- character(0)
  for (d in dirs) {
    src <- file.path(d, "R", "data.R")
    if (!file.exists(src)) next
    tables <- new.env()
    sys.source(src, envir = tables)
    for (nm in sort(ls(tables))) {
      df <- get(nm, envir = tables)
      if (!is.data.frame(df)) next
      for (cn in names(df)) {
        v <- df[[cn]]
        if (!(is.character(v) || is.factor(v))) next
        v <- unique(as.character(v))
        for (t in v[!is.na(v) & grepl(" ", v, fixed = TRUE)]) {
          for (p in idioms) {
            if (grepl(p, tolower(t), fixed = TRUE))
              bad_data <- c(bad_data, sprintf("  %s$%s  \"%s\" in \"%s\"", nm, cn, p, t))
          }
        }
      }
    }
  }

  total <- length(bad_bold) + length(bad_dash) + length(bad_head) +
    length(bad_case) + length(bad_call) + length(bad_idiom) + length(bad_r) +
    length(bad_kind) + length(bad_verb) + length(bad_jargon) +
    length(bad_spelling) + length(bad_look) + length(bad_arg) + length(bad_label) +
    length(bad_announce) + length(bad_retired) + length(bad_data)

  report <- function(items, headline, advice) {
    if (!length(items)) return(invisible(NULL))
    cat(headline, "\n", sep = "")
    cat(paste(items, collapse = "\n"), "\n", sep = "")
    cat("  ", advice, "\n", sep = "")
  }

  if (total) {
    report(bad_bold, "FAIL: a whole sentence is set in bold",
           "Bold introduces a term; it does not emphasize a sentence. Set it plain.")
    report(bad_dash, "FAIL: em dash in text a reader sees",
           "Use a comma, a colon, a semicolon, parentheses, or two sentences.")
    report(bad_head, "FAIL: heading is a sentence, not a label",
           "A short noun phrase, eight words at most. The argument goes in the paragraph.")
    report(bad_case, "FAIL: heading is in Title Case",
           "Sentence case: 'Kernel density estimate', not 'Kernel Density Estimate'.")
    report(bad_call, "FAIL: callout box",
           "Weave the point into the prose, or let the plot show it.")
    report(bad_idiom, "FAIL: idiom does not translate",
           "Say the literal thing. This book is planned in every major language.")
    report(bad_r, "FAIL: R-only wording in prose that speaks for four languages",
           "Say table, session, the colors themselves. R is one of four; the bindings part is where it is R.")
    report(bad_kind, "FAIL: two names for one kind of column",
           "Say continuous or categorical, and a categorical axis. When what a column holds is the point, say a column of text, or a column that holds numbers.")
    report(bad_verb, "FAIL: a plot is drawn, a sentence is written",
           "You write a sentence, or a specification; the engine draws the plot. Say which.")
    report(bad_spelling, "FAIL: not the American spelling",
           "The book is one spelling: usable, center, behavior, normalize, labeled, arrowhead, partway.")
    report(bad_look, "FAIL: \"how you look\" with nothing to look at",
           "Say what is looked at: \"how you look at the plot\", or \"at it\".")
    report(bad_arg, "FAIL: an argument named without a value is written `name = )`",
           "Keep the space the book writes everywhere else: `theme(width = )`.")
    report(bad_label, "FAIL: a bold label opens a list item and runs on with a comma",
           "Write `**Label.**`, the period inside the bold, or a glossary's `**term**:`.")
    report(bad_announce, "FAIL: a clause announces the point instead of stating it",
           "State the point itself. If the announcement carried a reason, keep the reason.")
    report(bad_retired, "FAIL: a second name for something the book names one way",
           "Write the book's word, shown after the arrow.")
    report(bad_data, "FAIL: idiom in a table's text, which a plot draws",
           "A plot's text stays English in every edition. Say the literal thing in the table.")
    report(bad_jargon, "FAIL: jargon where a description would do",
           paste("A polyline is one stroke of straight pieces, from one row's point to the next.",
                 "A tread is the flat part of a staircase and a riser is the jump;",
                 "in the cube the jump is a vertical face. The jamo are Hangeul's",
                 "consonants and vowels. Say those."))
    stop("check_prose: ", total, " prose inconsistency(ies)")
  }

  cat("PASS: prose is consistent (", length(qmds), "files",
      if (length(notes)) paste0("and the newest section of ", paste(basename(notes), collapse = " and ")),
      if (length(help)) paste0(", and the help text in ", length(help), " package files"),
      ")\n")
  invisible(TRUE)
}
