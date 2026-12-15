# book/check_links.R
# A link to a section says where it goes twice: in its text, and in its anchor.
#
# The render checks neither half. Quarto resolves a link's *file* and warns when
# it is missing, but an anchor that reaches no section is written into the page
# as it stands, and the build exits 0: the reader's click lands at the top of the
# chapter, or nowhere. And an anchor that does reach a section can still reach
# the wrong one. `selection.qmd` sent "What can be brushed" to the section on
# stamping, because the text was written for one section and the anchor copied
# from a neighbor. Both are true or false of the source, so both are checked
# here: every anchor must reach something, and a link whose text names a section
# of the target chapter must reach that section.
#
# Run from the repo root; sourced by r-pkg/gog/tests/test_basic.R.

if (!exists("english_qmds", mode = "function")) source("book/check_common.R")

check_links <- function(book = "book") {
  # Paths inside the book, so a chapter is named as the book names it and the
  # rule below reads only the book's own folders. The English book only: a
  # translation keeps the English links and ids, which its own check compares.
  rel <- english_qmds(book, full.names = FALSE)
  qmds <- file.path(book, rel)

  # `stringify` and `auto_id` are `check_common.R`'s, shared with the tool that
  # wrote every heading's id.

  # For comparing a link's text with a heading: case and closing punctuation
  # are not what makes two names different.
  same_name <- function(s) sub("[.:,;!?]+$", "", tolower(stringify(s)))

  # Every place a link can land in one chapter: its headings, each with the
  # text a reader sees, and every other identifier the page carries (a div or
  # a span given `{#id}`, a chunk's label, an `id=` in raw HTML).
  read_targets <- function(f) {
    lines <- readLines(f, warn = FALSE)
    in_chunk <- FALSE; in_yaml <- FALSE
    heads <- data.frame(id = character(0), text = character(0), level = integer(0))
    other <- character(0)
    seen <- list()
    for (i in seq_along(lines)) {
      line <- lines[i]
      if (i == 1L && grepl("^---\\s*$", line)) { in_yaml <- TRUE; next }
      if (in_yaml) { if (grepl("^---\\s*$", line)) in_yaml <- FALSE; next }
      if (grepl("^\\s*```", line)) { in_chunk <- !in_chunk; next }
      if (in_chunk) {
        lab <- sub("^\\s*#\\|\\s*label:\\s*", "", line)
        if (!identical(lab, line)) other <- c(other, trimws(lab))
        next
      }
      m <- regmatches(line, regexec("^(#{1,6})\\s+(.*?)\\s*$", line))[[1]]
      if (length(m)) {
        text <- m[3]
        attrs <- regmatches(text, regexec("\\{([^}]*)\\}\\s*$", text))[[1]]
        explicit <- NA_character_
        if (length(attrs)) {
          text <- trimws(sub("\\{[^}]*\\}\\s*$", "", text))
          given <- regmatches(attrs[2], regexec("#([^\\s}]+)", attrs[2], perl = TRUE))[[1]]
          if (length(given)) explicit <- given[2]
        }
        id <- explicit
        if (is.na(id)) {
          base <- auto_id(text)
          n <- seen[[base]] %||% 0L
          seen[[base]] <- n + 1L
          id <- if (n == 0L) base else paste0(base, "-", n)
        }
        # A chapter's title carries no id on the page: Quarto renders it in the
        # title block, whose id is `title-block-header`. An anchor naming the
        # title's own id reached nothing, and this check passed it.
        if (nchar(m[2]) == 1L) id <- "title-block-header"
        heads <- rbind(heads, data.frame(id = id, text = text, level = nchar(m[2])))
        next
      }
      for (g in regmatches(line, gregexpr("\\{#[^\\s}]+", line, perl = TRUE))[[1]])
        other <- c(other, sub("^\\{#", "", g))
      for (g in regmatches(line, gregexpr("\\bid=\"[^\"]+\"", line, perl = TRUE))[[1]])
        other <- c(other, sub("^id=\"(.*)\"$", "\\1", g))
    }
    list(heads = heads, ids = c(heads$id, other))
  }

  targets <- list()
  targets_of <- function(f) {
    key <- normalizePath(f, mustWork = FALSE)
    if (is.null(targets[[key]])) targets[[key]] <<- read_targets(f)
    targets[[key]]
  }

  lost <- character(0)
  misnamed <- character(0)

  # **Every section heading states its id** (2026-10-17, for the translated
  # editions). An id pandoc derives from the heading's words changes when the
  # words do, so a translated heading would move its anchor and strand every
  # link to it. Stated once, `{#…}` survives translation. A chapter's title
  # (level 1) is not a link target, so it is exempt. Each id is also unique in
  # its chapter, since pandoc would renumber a second one silently.
  unstated <- character(0)
  for (k0 in seq_along(qmds)) {
    lines <- readLines(qmds[k0], warn = FALSE)
    ids <- character(0)
    for (i in prose_lines(lines)) {
      h <- parse_heading(lines[i])
      if (is.null(h) || h$level < 2L) next
      if (is.na(h$id)) {
        unstated <- c(unstated, sprintf("  %s:%d  %s   add {#%s}", rel[k0], i,
                                        trimws(lines[i]), auto_id(h$text)))
      } else if (h$id %in% ids) {
        unstated <- c(unstated, sprintf("  %s:%d  {#%s} is used twice in this chapter",
                                        rel[k0], i, h$id))
      }
      ids <- c(ids, h$id)
    }
  }
  if (length(unstated)) {
    cat("FAIL: a section heading states no id, or repeats one\n")
    cat(paste(unstated, collapse = "\n"), "\n", sep = "")
    stop("check_links: ", length(unstated), " heading(s) without a stated, unique id")
  }

  for (k0 in seq_along(qmds)) {
    f <- qmds[k0]
    short <- rel[k0]
    lines <- readLines(f, warn = FALSE)
    # The prose alone, with the code blanked rather than dropped so that a link's
    # line number is still its line. A link's text is hard-wrapped like the rest
    # of the prose, so links are read across line breaks, from the whole text.
    in_chunk <- FALSE
    for (i in seq_along(lines)) {
      if (grepl("^\\s*```", lines[i])) { in_chunk <- !in_chunk; lines[i] <- ""; next }
      if (in_chunk) lines[i] <- ""
    }
    text <- paste(lines, collapse = "\n")
    hits <- gregexpr("(?<!!)\\[((?:[^][]|\\[[^]]*\\])+)\\]\\(([^)\\s]+)(?:\\s+\"[^\"]*\")?\\)",
                     text, perl = TRUE)[[1]]
    if (hits[1] < 0) next
    starts <- attr(hits, "capture.start")
    lens <- attr(hits, "capture.length")
    newlines <- gregexpr("\n", text, fixed = TRUE)[[1]]
    for (k in seq_along(hits)) {
      label <- substr(text, starts[k, 1], starts[k, 1] + lens[k, 1] - 1L)
      href <- substr(text, starts[k, 2], starts[k, 2] + lens[k, 2] - 1L)
      if (grepl("^[a-z]+:", href) || !grepl("#", href, fixed = TRUE)) next
      page <- sub("#.*$", "", href)
      anchor <- sub("^[^#]*#", "", href)
      if (!nzchar(anchor)) next
      dest <- if (nzchar(page)) file.path(dirname(f), page) else f
      if (!grepl("[.]qmd$", dest) || !file.exists(dest)) next   # the render's half
      at <- sum(newlines > 0 & newlines < hits[k]) + 1L
      where <- sprintf("  %s:%d  [%s](%s)", short, at, stringify(label), href)
      t <- targets_of(dest)
      if (!(anchor %in% t$ids)) {
        lost <- c(lost, where)
        next
      }
      # The text names a section of the target when it *is* one of its
      # headings. Most link text is a phrase ("the one every plot carries") and
      # names no section, so it is left alone. A chapter's own title is not a
      # section: "[Play](play.qmd#what-the-page-adds)" names the chapter and
      # sends the reader into it, which is how the book cites a chapter's part.
      sections <- t$heads[t$heads$level >= 2L, , drop = FALSE]
      named <- sections[vapply(sections$text, same_name, "") == same_name(label), , drop = FALSE]
      if (nrow(named) && !(anchor %in% named$id)) {
        reached <- t$heads$text[match(anchor, t$heads$id)]
        misnamed <- c(misnamed, sprintf("%s\n      names \"%s\", reaches %s", where,
          stringify(named$text[1]),
          if (is.na(reached)) paste0("#", anchor) else sprintf("\"%s\"", stringify(reached))))
      }
    }
  }

  if (length(lost) || length(misnamed)) {
    if (length(lost)) {
      cat("FAIL: a link's anchor reaches no section of its chapter\n")
      cat(paste(lost, collapse = "\n"), "\n", sep = "")
      cat("  The render writes the link anyway and exits 0. Point it at a heading's",
          "anchor, or give the target an explicit {#id}.\n")
    }
    if (length(misnamed)) {
      cat("FAIL: a link's text names one section and its anchor reaches another\n")
      cat(paste(misnamed, collapse = "\n"), "\n", sep = "")
      cat("  Make the anchor the named section's, or the text the reached one's.\n")
    }
    stop("check_links: ", length(lost) + length(misnamed), " link(s) reach the wrong place")
  }
  cat("PASS: every link to a section reaches it, and every section heading states its id (", length(qmds), "files )\n")
  invisible(TRUE)
}

`%||%` <- function(a, b) if (is.null(a)) b else a

# **A link to a place says which kind of place it is** (ruled 2026-12-14). A link
# that points the reader to a section or a chapter names it by the heading's
# text and says `section`, `chapter` or `appendix` beside it: "The
# [Faceting](faceting.qmd) chapter explains", "see the section [Setting vs
# mapping](#setting-vs-mapping)". Before the rule, about 700 links read as the subject of a sentence or
# after "see" with nothing to say what they were, and "The [three steps
# below](#three-steps-to-run-any-example) show how" left a reader to click before
# knowing whether the words named a section, a chapter or a thing.
#
# What a machine can tell, and so what fails: a link that is the subject of a
# verb a document does ("shows", "explains", "lists"), a link after "see" or
# "read", and a heading's own text after "in", "under" or "from" in the middle
# of a sentence, each with no `section`, `chapter`, `part` or `appendix` beside
# it. What stays: a link on a word that names a thing (code, or a word in its own
# sentence), a citation in parentheses, a table cell, and a list of links after a
# word that already says what they are ("Owning chapters: …"). The word's place
# is checked too: before a section's title, and before a chapter's when the
# title begins with "The", "A" or "An" or holds a comma, a colon or a question
# mark. A description
# written as link text, with no such verb, is past what a guard can tell from a
# word link, so a reader's pass looks for it.
check_link_places <- function(book = "book") {
  rel <- english_qmds(book, full.names = FALSE)
  qmds <- file.path(book, rel)

  # Each chapter's title and its sections' headings, by id, read once.
  known <- list()
  title_of <- function(dest, anchor) {
    key <- normalizePath(dest, mustWork = FALSE)
    if (is.null(known[[key]])) {
      lines <- readLines(dest, warn = FALSE)
      t <- NA_character_; h <- character(0)
      for (i in prose_lines(lines)) {
        p <- parse_heading(lines[i])
        if (is.null(p)) next
        if (p$level == 1L) { if (is.na(t)) t <- p$text }
        else if (!is.na(p$id)) h[p$id] <- p$text
      }
      known[[key]] <<- list(title = t, heads = h)
    }
    e <- known[[key]]
    if (nzchar(anchor)) unname(e$heads[anchor]) else e$title
  }
  # A title is the heading's words as written, capitals included: "Faceting"
  # in a sentence is a title, "faceting" is the operation.
  as_written <- function(s) sub("[.:,;!?]+$", "", stringify(s))

  link_rx <- "(?<!!)\\[((?:[^][]|\\[[^]]*\\])+)\\]\\(([^)\\s]+)(?:\\s+\"[^\"]*\")?\\)"
  list_of_links <- "(?:\\[(?:[^][]|\\[[^]]*\\])+\\]\\([^)\\s]+\\))"
  kind <- "(?:sections?|chapters?|parts?|appendix|appendices|preface)\\b"
  lead <- "^(?:,?\\s*(?:below|above|later|earlier|next)\\s*,?)?\\s*"
  # Verbs a section or a chapter does, and a thing seldom does.
  strong <- paste0("(?:shows?|showed|explains?|explained|lists?|listed|sets? out|covers?|",
                   "covered|describes?|described|gives?|gave|compares?|answers?|",
                   "walks? through|teach(?:es)?|says|introduces?|takes? up|collects?|",
                   "gathers?|tells?|go(?:es)? through|discuss(?:es)?|spells? out|draws?|",
                   "drew|turns? to|returns? to|works? through)\\b")
  # Verbs a thing does as often: a link is a place before them only when its
  # words are the heading's.
  weak <- paste0("(?:has|have|holds?|does|did|uses?|reads?|starts?|begins?|opens?|",
                 "adds?|treats?|names?|is about|are about|is where|is for)\\b")

  bad <- character(0)
  for (k0 in seq_along(qmds)) {
    f <- qmds[k0]
    lines <- readLines(f, warn = FALSE)
    keep <- logical(length(lines)); keep[prose_lines(lines)] <- TRUE
    # A table cell is a reference by its place in the table.
    lines[!keep | grepl("^\\s*\\|", lines)] <- ""
    text <- paste(lines, collapse = "\n")
    hits <- gregexpr(link_rx, text, perl = TRUE)[[1]]
    if (hits[1] < 0) next
    starts <- attr(hits, "capture.start"); lens <- attr(hits, "capture.length")
    ends <- hits + attr(hits, "match.length") - 1L
    newlines <- gregexpr("\n", text, fixed = TRUE)[[1]]
    paras <- c(0L, gregexpr("\n[ \t]*\n", text, perl = TRUE)[[1]])
    for (k in seq_along(hits)) {
      label <- substr(text, starts[k, 1], starts[k, 1] + lens[k, 1] - 1L)
      href <- substr(text, starts[k, 2], starts[k, 2] + lens[k, 2] - 1L)
      if (grepl("^[a-z]+:", href)) next
      page <- sub("#.*$", "", href)
      anchor <- if (grepl("#", href, fixed = TRUE)) sub("^[^#]*#", "", href) else ""
      dest <- if (nzchar(page)) file.path(dirname(f), page) else f
      if (!grepl("[.]qmd$", dest) || !file.exists(dest)) next
      words <- stringify(label)
      if (grepl("^\\s*`[^`]+`\\s*$", label)) next                 # a code word
      if (grepl(paste0("\\b(?:Part|Parts|", kind, ")"), words, perl = TRUE)) next
      # Inside parentheses: a citation.
      p0 <- max(paras[paras < hits[k]])
      before_para <- gsub(link_rx, "L", substr(text, p0 + 1L, hits[k] - 1L), perl = TRUE)
      depth <- 0L
      for (ch in strsplit(gsub("[^()]", "", before_para), "")[[1]])
        depth <- if (ch == "(") depth + 1L else max(0L, depth - 1L)
      if (depth > 0L) next
      before <- gsub("\\s+", " ", substr(text, max(1L, hits[k] - 200L), hits[k] - 1L))
      after <- gsub("\\s+", " ", substr(text, ends[k] + 1L, ends[k] + 120L))
      after_list <- sub(paste0("^(?:\\s*(?:,|and|or|, and|, or)\\s*", list_of_links, ")*"),
                        "", after, perl = TRUE)
      before_list <- sub(paste0("(?:", list_of_links, "\\s*(?:,|and|or|, and|, or)\\s*)+$"),
                         "", before, perl = TRUE)
      # Where the word goes (ruled 2026-12-15). A section's title is often a
      # question, a clause, or holds a comma or a colon, and a word after it
      # joins the title's last words: "the [Two questions, not one] section
      # shows" reads as "not one section shows". So a section takes its word
      # before the title, and so does a chapter or an appendix whose title
      # begins with "The", "A" or "An", or holds a comma, a colon or a question
      # mark. A section in another chapter names the chapter first, "the Bar
      # chapter's section [What it refuses]", since "of the Bar chapter" after
      # the title joins its last noun.
      order <- if (grepl("^\\s*sections?\\b", after_list, perl = TRUE))
        "the word \"section\" after the title"
      else if (grepl("^\\s*(?:chapters?|appendix|appendices)\\b", after_list, perl = TRUE) &&
               grepl("^(?:The|A|An)\\b|[,:?]", words, perl = TRUE))
        "the word after a title that needs it before"
      else if (grepl("\\bsections?\\s*$", before_list, perl = TRUE) &&
               grepl("^\\s*of the [A-Z][^.!?]{0,40}?\\bchapter\\b", after_list, perl = TRUE))
        "the chapter named after its section"
      else NA_character_
      if (!is.na(order)) {
        at <- sum(newlines > 0 & newlines < hits[k]) + 1L
        bad <- c(bad, sprintf("  %s:%d  [%s](%s), %s", rel[k0], at, words, href, order))
        next
      }
      if (grepl(paste0("^\\s*", kind), after_list, perl = TRUE) ||
          grepl(paste0("\\b", kind, "[^.!?]{0,40}$"), before_list, perl = TRUE)) next
      t <- title_of(dest, anchor)
      is_title <- !is.na(t) && identical(as_written(label), as_written(t))
      tail <- sub("\\s+$", "", substr(text, p0 + 1L, hits[k] - 1L))
      opens <- !nzchar(tail) || grepl("[.!?:][\"')*_]*$", tail) ||
        grepl("(^|\n)\\s*(?:[-*]|\\d+[.])$", tail)
      why <- if (grepl(paste0(lead, strong), after_list, perl = TRUE)) "the subject of a verb"
        else if (is_title && grepl(paste0(lead, weak), after_list, perl = TRUE)) "the subject of a verb"
        else if (grepl("\\b(?:see|See|read|Read)\\s+(?:the\\s+)?$", before, perl = TRUE)) "after \"see\""
        else if (is_title && !opens &&
                 grepl("\\b(?:in|under|from|at)\\s+(?:the\\s+)?$", before, perl = TRUE)) "a heading after a preposition"
        else NA_character_
      if (is.na(why)) next
      at <- sum(newlines > 0 & newlines < hits[k]) + 1L
      bad <- c(bad, sprintf("  %s:%d  [%s](%s), %s", rel[k0], at, words, href, why))
    }
  }
  if (length(bad)) {
    cat("FAIL: a link to a section or a chapter does not say which it is\n")
    cat(paste(bad, collapse = "\n"), "\n", sep = "")
    cat("  Write the heading's text and say what it is. A section takes the word before",
        "its title, \"the section [Horizontal bars](#horizontal-bars)\", and one in another",
        "chapter names the chapter first, \"the Bar chapter's section [What it refuses](...)\".",
        "A chapter or an appendix takes the word after, \"the [Faceting](faceting.qmd) chapter\",",
        "unless its title begins with \"The\", \"A\" or \"An\" or holds a comma, a colon or a",
        "question mark: \"the chapter [The grammar](grammar.qmd)\".\n")
    stop("check_link_places: ", length(bad), " link(s) name a place without saying what it is")
  }
  cat("PASS: every link to a section or a chapter says which it is (", length(qmds), "files )\n")
  invisible(TRUE)
}
