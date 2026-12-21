# translate.R — one gog sentence, from the book's R spelling to JavaScript's
#
# The counterpart of `py-pkg/gog/tests/book_parity/translate.py`, and written in
# a different language on purpose. Python's translation is a handful of local
# rewrites, which regular expressions do correctly. This one is not: JavaScript
# cannot overload `+`, `*`, `|` or `/` (spec §8), so the sentence has to be
# *reassociated* rather than rewritten in place — and that needs the tree. R's
# own parser supplies it, which means the precedence here is R's actual
# precedence rather than a regex that agrees with it until it doesn't.
#
#   `+`  becomes the comma       data(gm) + point    plot(data(gm), point)
#   `*`  becomes layer(...)      bar * bin           layer(bar, bin)
#   `|`  becomes across(...)     | facet(era)        across(col.era)
#   `/`  becomes down(...)       / facet(era)        down(col.era)
#
# A column is `col.<name>` — the same mandatory accessor Python has, for the
# same reason: JavaScript has no bare names either, and in this grammar a string
# is how a *value* is spelled (spec §8, "JavaScript's surface"). A **named**
# argument joins one trailing options object, the only shape JavaScript has for
# `name = value`; positional arguments stay positional.
#
# Anything the emitter does not recognize is recorded as a **gap** and the
# sentence is dropped from the count rather than guessed at. A coverage number
# produced by guessing is a lie, which is the silent drop this project refuses
# everywhere else.
#
# Two callers, and this file is deliberately definitions only so both can have
# it: `run.mjs` (the parity harness) and `book/R/tabs.R` (the manual's third
# language tab). One emitter, so a tab cannot show syntax the harness never ran.

# Which argument of which atom names a column — the same split `translate.py`
# makes, restated so the two translators cannot disagree about what a column is.
# `colour` is exported only to be refused, but it takes its argument the way
# `color` does, so the accessor must still be added or the sentence fails on the
# *column* name and never reaches the refusal being compared.
JS_COLUMN_ATOMS <- c("x", "y", "z", "color", "size", "shape", "opacity",
                     "label", "pattern", "group", "facet", "order", "play", "brush",
                     "colour")
JS_ALL_COLUMN_ARGS <- c("bounds", "partition", "flow", "layout", "cluster", "card")
# Every positional argument a column, every keyword a setting: `brush` takes
# `at` by name only, so a second positional name is a second column (the book
# shows that sentence refused), as `POSITIONAL_COLUMN_ATOMS` in `translate.py`.
# A channel is the same: `group(cause, period)` is refused as a second column in
# every binding, and a scale written second is a string, never a name.
JS_POSITIONAL_COLUMN_ATOMS <- c("brush", "x", "y", "z", "color", "colour", "size",
                                "shape", "opacity", "label", "pattern", "group",
                                "play")
JS_PAIR_KEYWORDS <- c("lower", "upper", "start", "end")

js_gaps <- new.env(parent = emptyenv())
js_note_gap <- function(what) assign(what, TRUE, envir = js_gaps)
js_reset_gaps <- function() rm(list = ls(js_gaps), envir = js_gaps)
js_seen_gaps <- function() ls(js_gaps)

js_quote <- function(s)
  paste0('"', gsub('"', '\\\\"', gsub("\\\\", "\\\\\\\\", s)), '"')

# `col.gdp`, or `col["life exp"]` when the name is not a JavaScript identifier.
# The escape hatch is Law 8: enforce well-formedness hard, never forbid the
# ugly-but-legal.
#
# A JavaScript identifier is **Unicode**, not ASCII — `col.지역` is legal, and the
# manual has a chapter that names its columns in Hangeul. Testing for ASCII would
# send every one of them through the escape hatch, which reads as though the name
# were malformed when it is simply not English.
js_column <- function(name) {
  if (grepl("^[\\p{L}_$][\\p{L}\\p{N}_$]*$", name, perl = TRUE)) paste0("col.", name)
  else paste0("col[", js_quote(name), "]")
}

# ---- values -------------------------------------------------------------

js_value <- function(v, multiline = FALSE) {
  if (is.character(v)) return(js_quote(v))
  if (is.logical(v))   return(if (is.na(v)) "null" else if (v) "true" else "false")
  if (is.numeric(v))   return(as.character(v))
  if (is.null(v))      return("null")
  if (is.name(v))      return(as.character(v))          # a bare identifier value
  if (is.call(v)) {
    fn <- deparse(v[[1]])
    # A date written in R, `as.Date("2024-03-01")`, is JavaScript's local midnight,
    # `new Date(2024, 2, 1)`, the reading the binding gives a `Date`; `as.Date(c())`
    # is an array of them (ruled 2026-12-03).
    if (fn == "as.Date" && length(v) == 2) {
      days <- tryCatch(as.Date(eval(v[[2]], baseenv())), error = function(e) NULL)
      if (is.null(days) || anyNA(days)) return(NA_character_)
      one <- vapply(days, function(d) {
        p <- as.integer(strsplit(format(as.Date(d, origin = "1970-01-01")), "-")[[1]])
        sprintf("new Date(%d, %d, %d)", p[1], p[2] - 1L, p[3])
      }, "")
      return(if (length(one) == 1 && !(is.call(v[[2]]) && identical(v[[2]][[1]], as.name("c"))))
        one else paste0("[", paste(one, collapse = ", "), "]"))
    }
    parts <- as.list(v)[-1]
    # A refusal has to survive its container. `NA_character_` is how every
    # branch here says "I cannot spell this", but `paste()` renders NA as the
    # two characters `NA`, which JavaScript has no word for — so an element this
    # emitter refused came out the other side as a literal. `data.frame` below
    # checks its columns; `c` did not, and
    # `c(target_band$lower, target_band$upper)` in `marks/zone.qmd` reached the
    # book as `{ sales: [NA, NA] }`: a tab that renders, reports success, and
    # cannot run. Declining is the correct answer, and it has to be returned.
    if (fn == "c") {
      items <- vapply(parts, js_value, "")
      if (any(is.na(items))) return(NA_character_)
      # A **named** vector is a lookup rather than a sequence:
      # `palette(c(Asia = "tomato"))` binds each color to its level, and
      # JavaScript spells that as an object, which is what the binding reads.
      # Emitted as an array, the names were dropped and the colors handed out in
      # order, a tab that ran and drew another plot. A vector naming only some
      # elements is declined, since the R binding refuses it too.
      nms <- names(parts)
      if (!is.null(nms) && any(nzchar(nms))) {
        if (!all(nzchar(nms))) {
          js_note_gap("a vector naming some elements and not others")
          return(NA_character_)
        }
        # R can write a logical column's two values as names only in quotes,
        # `c("FALSE" = "gray")`, and JavaScript reads the same column as its own
        # `false` and `true` (ruled 2026-12-03), so those two names are written
        # as JavaScript writes the values. An object key is text either way.
        keys <- vapply(nms, function(k)
          if (k %in% c("TRUE", "FALSE")) tolower(k)
          else if (grepl("^[\\p{L}_$][\\p{L}\\p{N}_$]*$", k, perl = TRUE)) k else js_quote(k), "")
        return(paste0("{ ", paste(keys, items, sep = ": ", collapse = ", "), " }"))
      }
      return(paste0("[", paste(items, collapse = ", "), "]"))
    }
    if (fn == "-" && length(parts) == 1)
      return(paste0("-", js_value(parts[[1]])))
    if (fn == "exp" && length(parts) == 1 && identical(parts[[1]], 1))
      return("Math.E")
    # `factor(values, levels = l)` is a declared category order. JavaScript has
    # no categorical type, so gog's `ordered(values, levels)` is its one
    # spelling; Python and Julia use their own types (spec §9). `ordered = TRUE`
    # is dropped, since gog follows the order in both of R's factor kinds. A
    # factor without `levels =` would have to compute its order, which is a
    # guess this emitter does not make, so it is declined and counted as a gap.
    if (fn == "factor") {
      nms <- names(parts); if (is.null(nms)) nms <- rep("", length(parts))
      values <- parts[!nzchar(nms)]
      levels <- parts[nms == "levels"]
      if (length(values) != 1 || length(levels) != 1 ||
          !all(nms %in% c("", "levels", "ordered"))) {
        js_note_gap("factor without written-out levels"); return(NA_character_)
      }
      v <- js_value(values[[1]]); l <- js_value(levels[[1]])
      if (is.na(v) || is.na(l)) return(NA_character_)
      if (!startsWith(v, "[")) v <- paste0("[", v, "]")
      if (!startsWith(l, "[")) l <- paste0("[", l, "]")
      return(paste0("ordered(", v, ", ", l, ")"))
    }
    if (fn == "data.frame") {
      nms <- names(parts)
      if (is.null(nms) || any(!nzchar(nms))) {
        js_note_gap("data.frame with unnamed columns"); return(NA_character_)
      }
      cells <- vapply(seq_along(parts), function(i) {
        inner <- js_value(parts[[i]])
        if (is.na(inner)) return(NA_character_)
        # A column is an array at every length — the wire invariant a one-row
        # frame broke once already (`df_to_wire`, and the `I()` that fixed it).
        if (!startsWith(inner, "[") && !startsWith(inner, "ordered("))
          inner <- paste0("[", inner, "]")
        paste0(nms[i], ": ", inner)
      }, "")
      if (any(is.na(cells))) return(NA_character_)
      # The author's layout, kept: one column to a line when the R was written
      # that way. A one-column table has nothing to lay out.
      if (multiline && length(cells) > 1L)
        return(paste0("{\n  ", paste(cells, collapse = ",\n  "), ",\n}"))
      return(paste0("{ ", paste(cells, collapse = ", "), " }"))
    }
    js_note_gap(paste0("value call `", fn, "()`"))
    return(NA_character_)
  }
  js_note_gap(paste0("value of type ", class(v)[1]))
  NA_character_
}

# ---- atoms --------------------------------------------------------------

# `x(gdp, scale = "log")` becomes `x(col.gdp, { scale: "log" })`. A positional
# column argument becomes `col.<name>`; every *named* argument joins one
# trailing options object.
js_atom <- function(e) {
  if (is.name(e)) return(as.character(e))               # a bare mark: point, bar
  if (!is.call(e)) {
    js_note_gap(paste0("bare ", class(e)[1], " where an atom belongs"))
    return(NA_character_)
  }

  fn <- deparse(e[[1]])
  parts <- as.list(e)[-1]
  nms <- names(parts); if (is.null(nms)) nms <- rep("", length(parts))

  every <- fn %in% JS_ALL_COLUMN_ARGS
  positional <- character(); options <- character(); seen <- 0L

  for (i in seq_along(parts)) {
    arg <- parts[[i]]; nm <- nms[i]
    if (nzchar(nm)) {
      if ((every || nm %in% JS_PAIR_KEYWORDS) && is.name(arg)) {
        options <- c(options, paste0(nm, ": ", js_column(as.character(arg))))
      } else {
        v <- js_value(arg); if (is.na(v)) return(NA_character_)
        options <- c(options, paste0(nm, ": ", v))
      }
    } else {
      seen <- seen + 1L
      is_column <- (every || fn %in% JS_POSITIONAL_COLUMN_ATOMS ||
                    (seen == 1L && fn %in% JS_COLUMN_ATOMS)) && is.name(arg)
      if (is_column) {
        positional <- c(positional, js_column(as.character(arg)))
      } else {
        v <- js_value(arg); if (is.na(v)) return(NA_character_)
        positional <- c(positional, v)
      }
    }
  }

  if (length(options))
    positional <- c(positional, paste0("{ ", paste(options, collapse = ", "), " }"))
  paste0(fn, "(", paste(positional, collapse = ", "), ")")
}

# ---- the operator tree --------------------------------------------------

# A `*` chain collects into one `layer(...)`. The tighter binding shows up as
# nesting, which is a stronger signal than a precedence rule the reader has to
# already know.
js_collect_mult <- function(e) {
  if (is.call(e) && identical(deparse(e[[1]]), "*"))
    return(c(js_collect_mult(e[[2]]), js_collect_mult(e[[3]])))
  list(e)
}

# The facet side of `|` and `/`. `a | facet(x) / facet(y)` parses with `/`
# tighter, so the right operand of `|` can itself be a `/` — the crossed grid.
js_facets <- function(e, direction) {
  if (is.call(e)) {
    fn <- deparse(e[[1]])
    if (fn == "/")
      return(c(js_facets(e[[2]], direction), js_facets(e[[3]], "down")))
    # An atom written after the facet, `plot | facet(g) + title(…)`: `+` joined it
    # to the facet first, and it goes to the plot, where JavaScript writes every
    # atom, after the facet's word.
    if (fn == "+" && length(e) == 3)
      return(c(js_facets(e[[2]], direction), js_flatten(e[[3]])))
    if (fn == "facet") {
      inner <- as.list(e)[-1]
      named <- names(inner)
      if (is.null(named)) named <- rep("", length(inner))
      # The column is the argument written bare; `wrap` (a count) and `within`
      # (a column) are the settings `facet()` takes, and JavaScript spells them
      # as a trailing object.
      bare <- inner[named == ""]
      wrap <- if ("wrap" %in% named) inner[[which(named == "wrap")]] else NULL
      within <- if ("within" %in% named) inner[[which(named == "within")]] else NULL
      if (length(bare) == 1 && is.name(bare[[1]]) && (is.null(within) || is.name(within))) {
        column <- js_column(as.character(bare[[1]]))
        options <- c(if (!is.null(wrap)) paste0("wrap: ", deparse(wrap)),
                     if (!is.null(within)) paste0("within: ", js_column(as.character(within))))
        if (!length(options))
          return(paste0(direction, "(", column, ")"))
        return(paste0(direction, "(", column, ", { ", paste(options, collapse = ", "), " })"))
      }
    }
  }
  js_flatten(e)
}

# ---- wrapping ------------------------------------------------------------
#
# JavaScript spells the four operators as four words, so a sentence arrives as
# one nested call however the manual's R was laid out, and nothing put the line
# breaks back. Measured across the rendered book before this existed: 388 of 466
# JavaScript blocks were wider than 80 columns and the widest was 523, against
# zero R blocks over 96. Wide blocks scroll sideways in the HTML, so a reader
# saw the half that fitted.
#
# The break points are the commas, because a newline after a comma inside a call
# is always valid JavaScript, whatever the nesting. `run.mjs` compiles this text
# and compares the drawing with R's, so a break in a place JavaScript will not
# take fails loudly rather than quietly changing a plot.
js_break_points <- function(text) {
  chars <- strsplit(text, "", fixed = TRUE)[[1]]
  pos <- integer(0)
  depth <- integer(0)
  here <- 0L
  in_str <- FALSE
  quote_ch <- ""
  esc <- FALSE
  for (i in seq_along(chars)) {
    ch <- chars[[i]]
    if (esc) { esc <- FALSE; next }
    if (in_str) {
      if (ch == "\\") esc <- TRUE else if (ch == quote_ch) in_str <- FALSE
      next
    }
    if (ch %in% c("\"", "'", "`")) { in_str <- TRUE; quote_ch <- ch; next }
    if (ch %in% c("(", "[", "{")) { here <- here + 1L; next }
    if (ch %in% c(")", "]", "}")) { here <- here - 1L; next }
    if (ch == ",") { pos <- c(pos, i); depth <- c(depth, here) }
  }
  list(pos = pos, depth = depth)
}

# Of the breaks that fit, take the **shallowest**, and the furthest of those, so
# a page breaks between its plots before a plot breaks between its atoms. If
# nothing fits, the first break past the edge beats a line nothing can break.
js_wrap <- function(text, width = 74L, indent = "  ") {
  pts <- js_break_points(text)
  total <- nchar(text)
  if (total <= width || !length(pts$pos)) return(text)
  lines <- character(0)
  start <- 1L
  prefix <- ""
  repeat {
    if (nchar(prefix) + (total - start + 1L) <= width) {
      lines <- c(lines, paste0(prefix, substr(text, start, total)))
      break
    }
    room <- width - nchar(prefix)
    fits <- which(pts$pos >= start & (pts$pos - start + 1L) <= room)
    if (length(fits)) {
      shallow <- fits[pts$depth[fits] == min(pts$depth[fits])]
      cut <- max(pts$pos[shallow])
    } else {
      later <- pts$pos[pts$pos >= start]
      if (!length(later)) {
        lines <- c(lines, paste0(prefix, substr(text, start, total)))
        break
      }
      cut <- later[[1]]
    }
    lines <- c(lines, paste0(prefix, substr(text, start, cut)))
    start <- cut + 1L
    while (start <= total && substr(text, start, start) == " ") start <- start + 1L
    if (start > total) break
    prefix <- indent
  }
  paste(lines, collapse = "\n")
}

# Atoms joined with `+` and no table: a block (ruled 2026-12-21). It names no
# table and arranges no plots, so it holds neither `data()`, `query()` nor a `|`
# or `/`. JavaScript writes a block as an array, which `plot()` reads as its
# atoms written in that place, so a block assigned to a name becomes
# `const house = [theme("bw"), palette("okabe")];` and a parenthesized one
# becomes an array argument.
js_is_block <- function(e) {
  is.call(e) && !any(c("data", "query", "data.frame", "|", "/") %in% all.names(e))
}

js_block_group <- function(e) {
  is.call(e) && identical(deparse(e[[1]]), "(") && is.call(e[[2]]) &&
    identical(deparse(e[[2]][[1]]), "+") && js_is_block(e[[2]])
}

js_operand <- function(e) {
  if (!js_block_group(e)) return(js_flatten(e))
  items <- js_flatten(e[[2]])
  if (any(is.na(items))) return(NA_character_)
  paste0("[", paste(items, collapse = ", "), "]")
}

js_flatten <- function(e) {
  if (is.call(e)) {
    fn <- deparse(e[[1]])
    if (fn == "+") return(c(js_operand(e[[2]]), js_operand(e[[3]])))
    if (fn == "|") return(c(js_flatten(e[[2]]), js_facets(e[[3]], "across")))
    if (fn == "/") return(c(js_flatten(e[[2]]), js_facets(e[[3]], "down")))
    if (fn == "*") {
      pieces <- vapply(js_collect_mult(e), js_atom, "")
      if (any(is.na(pieces))) return(NA_character_)
      return(paste0("layer(", paste(pieces, collapse = ", "), ")"))
    }
    if (fn == "(") return(js_flatten(e[[2]]))
  }
  js_atom(e)
}

# Is this the right-hand side of a *facet* operator rather than a composition?
#
# `plot | facet(g)` splits one plot; `plot | plot` arranges two. R tells them
# apart by the operand's type at run time and this has only the source text, so
# it asks the one question the text can answer: does the right side name
# `facet()` — on its own, as the `facet(a) / facet(b)` pair the crossed grid is
# written with, or with atoms after it, `facet(g) + title(…)`, which R and
# Python group before the `|` because `+` binds tighter.
js_is_facet <- function(e) {
  if (!is.call(e)) return(FALSE)
  fn <- deparse(e[[1]])
  if (fn == "facet") return(TRUE)
  if (fn == "(") return(js_is_facet(e[[2]]))
  if (fn %in% c("|", "/") && length(e) == 3) return(js_is_facet(e[[3]]))
  if (fn == "+" && length(e) == 3) return(js_is_facet(e[[2]]))
  FALSE
}

# Is this expression a *composition* — `|` or `/` between two plots?
js_composition <- function(e) {
  if (!is.call(e)) return(FALSE)
  fn <- deparse(e[[1]])
  if (fn == "(") return(js_composition(e[[2]]))
  fn %in% c("|", "/") && length(e) == 3 && !js_is_facet(e[[3]])
}

# A page with atoms added to it, `(a | b) + theme(height = 260)`: the page and
# its atoms, or NULL. JavaScript writes a page's own atoms as more arguments to
# the page's word, `beside(a, b, theme({ height: 260 }))`, where R and Python add
# them with `+`. A page takes `theme()` alone and refuses every other atom, in
# each binding's own words, so a refused atom translates too.
js_page_atoms <- function(e) {
  atoms <- list()
  while (is.call(e) && deparse(e[[1]]) == "+" && length(e) == 3) {
    if (js_has_composition(e[[3]])) return(NULL)
    atoms <- c(list(e[[3]]), atoms)
    e <- e[[2]]
  }
  if (!length(atoms) || !js_composition(e)) return(NULL)
  list(page = e, atoms = atoms)
}

# Does a page appear where R can put one and JavaScript cannot?
#
# `(a | b) | facet(g)` joins a facet to a page, and this binding has no word for
# that: `across()` and `down()` split one plot, and a page is a value returned by
# `beside()`/`below()`. A `+` that puts a page *inside* a plot, `a + (b | c)`, has
# no JavaScript spelling either. Those sentences are declined the way the R
# chapter's pipes are, rather than mistranslated into a `plot(…)` that draws.
# Atoms added to a page do have one (`js_page_atoms`), so they translate.
js_page_misused <- function(e) {
  if (!is.call(e)) return(FALSE)
  fn <- deparse(e[[1]])
  if (fn == "+" && length(e) == 3 &&
      (js_has_composition(e[[2]]) || js_has_composition(e[[3]]))) {
    added <- js_page_atoms(e)
    if (is.null(added)) return(TRUE)
    return(js_page_misused(added$page) ||
             any(vapply(added$atoms, js_page_misused, logical(1))))
  }
  if (fn %in% c("|", "/") && length(e) == 3 && js_is_facet(e[[3]]) &&
      js_has_composition(e[[2]])) return(TRUE)
  any(vapply(as.list(e)[-1], js_page_misused, logical(1)))
}

# A parenthesized group used as an operand of `+`.
#
# R refuses this shape: parentheses do not group marks, so everything inside them
# would be dropped. **JavaScript never had the shape to refuse.** Its sentence is
# a flat argument list, `plot(a, b, c)`, so the parentheses have nothing to
# translate into and simply vanish — leaving a different sentence, which is
# legal, which then draws. That is not a disagreement between the bindings; it is
# a sentence with no JavaScript form, the same category as an R pipe.
#
# Parentheses around whole *plots* are the opposite case and must keep
# translating: `(…) | (…)` becomes `across(plot(…), plot(…))`, and composition is
# exactly what parentheses are for. So the test is the operator they sit under,
# `+` and not `|` or `/`, rather than the parentheses themselves.
js_plus_group <- function(e) {
  if (!is.call(e)) return(FALSE)
  if (identical(deparse(e[[1]]), "+") && length(e) == 3) {
    # Parentheses around a page that atoms are added to belong to the page, the
    # composition case above: `(a | b) + theme(…)` is the page's argument list.
    added <- js_page_atoms(e)
    if (!is.null(added))
      return(js_plus_group(added$page) || any(vapply(added$atoms, js_plus_group, logical(1))))
    for (side in list(e[[2]], e[[3]])) {
      if (is.call(side) && identical(deparse(side[[1]]), "(") && !js_block_group(side))
        return(TRUE)
    }
  }
  any(vapply(as.list(e)[-1], js_plus_group, logical(1)))
}

js_has_composition <- function(e) {
  if (!is.call(e)) return(FALSE)
  if (js_composition(e)) return(TRUE)
  any(vapply(as.list(e)[-1], js_has_composition, logical(1)))
}

# One R sentence → one JavaScript sentence, `plot(…)` or a page of them.
#
# `beside()`/`below()` are what this binding spells `|`/`/` between two plots
# with, exactly as `across()`/`down()` spell them between a plot and a facet.
js_sentence <- function(expr) {
  if (is.call(expr) && deparse(expr[[1]]) == "(") return(js_sentence(expr[[2]]))
  if (is.call(expr) && deparse(expr[[1]]) %in% c("|", "/") && length(expr) == 3 &&
      !js_is_facet(expr[[3]])) {
    word <- if (deparse(expr[[1]]) == "|") "beside" else "below"
    left <- js_sentence(expr[[2]])
    right <- js_sentence(expr[[3]])
    if (is.na(left) || is.na(right)) return(NA_character_)
    return(paste0(word, "(", left, ", ", right, ")"))
  }
  # A page's own atoms go last in its word's arguments.
  added <- js_page_atoms(expr)
  if (!is.null(added)) {
    page <- js_sentence(added$page)
    extra <- unlist(lapply(added$atoms, js_flatten))
    if (is.na(page) || any(is.na(extra))) return(NA_character_)
    return(sub("\\)$", paste0(", ", paste(extra, collapse = ", "), ")"), page))
  }
  items <- js_flatten(expr)
  if (any(is.na(items))) return(NA_character_)
  paste0("plot(", paste(items, collapse = ", "), ")")
}

# One R sentence → one JavaScript sentence.
#
# Returns `list(js =, blocked =)`. `blocked` distinguishes the two ways a
# translation can be absent: a sentence *about the host language* (the R
# chapter's pipes, which should have no JavaScript spelling) from a sentence the
# emitter could not handle, which is a defect and reports `js = NA` with the gap
# recorded.
translate_js <- function(source) {
  # The R pipes are a host-language idiom the R chapter exists to document;
  # JavaScript has none to answer them with, so they are declined rather than
  # mangled — exactly what `translate.py` does with the same seven sentences.
  if (grepl("\\|>", source) || grepl("%>%", source))
    return(list(js = NA_character_, blocked = "R pipe — a host-language idiom"))

  # `save_gif()` names a file, and naming a file is host bookkeeping rather than
  # grammar: R writes `file.path(tempdir(), …)` and JavaScript spells the same
  # thing its own way. The two the book documents also bind their plot on the
  # line above, so what the extractor records is one line short of standing
  # alone. Declining costs no coverage — a parity run compares the picture a
  # sentence draws, and this call writes a file instead of returning one.
  # `save_svg()` and `save_png()` are the same case: each writes the drawing to a
  # file.
  saved <- regmatches(source, regexpr("\\bsave_(gif|png|svg)(?=[[:space:]]*\\()", source, perl = TRUE))
  if (length(saved))
    return(list(js = NA_character_,
                blocked = paste(saved, "names a file — host bookkeeping, not a sentence")))

  # R's own extractor on a table, as in `df[order(df$pop), ]`, which the R
  # chapter's masked-names section documents. That is host arithmetic rather than
  # a sentence, so JavaScript has nothing to spell it with. Matched as syntax (a
  # name followed by `[`) and not by the characters, because `$` also appears
  # inside a legitimate title string that must keep translating.
  if (grepl("[A-Za-z0-9._)\"][[:space:]]*\\[", source))
    return(list(js = NA_character_, blocked = "R subsetting — a host-language idiom"))

  # An R **formula**, as in `aggregate(life ~ continent, df, mean)`. `~` is R
  # syntax with no counterpart in the other three languages: it captures an
  # unevaluated expression, which is the same host-language category as the pipe
  # and the extractor above. The R chapter uses one to show `mean` reaching base
  # R rather than gog. Matched on a bare `~` after the comments come off, since
  # nothing else in the grammar writes one.
  if (grepl("~", gsub("#[^\n]*", "", source)))
    return(list(js = NA_character_, blocked = "R formula — a host-language idiom"))

  # R's dataset loader, `utils::data()`, which gog's `data()` masks. The R
  # chapter shows gog refusing the loader's `package =` argument; this language
  # loads data its own way, so there is no sentence here to spell.
  if (grepl("\\bdata\\s*\\((?:[^()]|\\([^()]*\\))*\\bpackage\\s*=", source, perl = TRUE))
    return(list(js = NA_character_, blocked = "R's dataset loader — a host-language idiom"))

  # `keep.source` is what lets a table keep its author's layout below: the
  # parse tree has no line breaks, the source reference still does.
  parsed <- tryCatch(parse(text = source, keep.source = TRUE), error = function(e) NULL)
  if (is.null(parsed) || !length(parsed))
    return(list(js = NA_character_, blocked = "did not parse as R"))

  refs <- attr(parsed, "srcref")
  out <- character()
  for (i in seq_along(parsed)) {
    expr <- parsed[[i]]
    # Did the author write this statement over several lines? A table that did
    # comes out one column to a line, so the tab reads like the R beside it.
    multiline <- !is.null(refs) && length(as.character(refs[[i]])) > 1L
    if (js_page_misused(expr))
      return(list(js = NA_character_,
                  blocked = "a facet joined to a page, or a page inside a plot — JavaScript has no word for either"))
    if (js_plus_group(expr))
      return(list(js = NA_character_,
                  blocked = "parentheses grouping marks — JavaScript's argument list has no parentheses to drop"))
    # A table the chunk defines for itself keeps its *name*, because the sentence
    # below is about to use it. Only the spec assignment (`p <- data(…) + …`) is
    # droppable, where the name is R's bookkeeping rather than content.
    # `js_value()` already refuses a table built by R computation. That refusal
    # is a *decline*, not a defect, and it says so — `translate.py` blocks the
    # same tables with the same sentence. It was reported as an unexplained gap
    # until 2026-07-28, which made `tabs.R` count it as an emitter failure and
    # warn on every render: 12 sentences across 6 chapters, none of them
    # actually broken. Nothing is wrong with the emitter when a chunk writes
    # `exp(-(0:5)) * 100`; that is R arithmetic, a host-language idiom exactly
    # like the pipe declined above, and another language would build the table
    # its own way.
    if (is.call(expr) && deparse(expr[[1]]) %in% c("<-", "=") &&
        is.call(expr[[3]]) && identical(deparse(expr[[3]][[1]]), "data.frame")) {
      literal <- js_value(expr[[3]], multiline = multiline)
      if (is.na(literal))
        return(list(js = NA_character_,
                    blocked = "table computed in R, not written out as literal columns"))
      out <- c(out, paste0("const ", deparse(expr[[2]]), " = ", literal, ";"))
      next
    }
    # A block keeps its name, as a table does: the sentence below uses it.
    if (is.call(expr) && deparse(expr[[1]]) %in% c("<-", "=") && js_is_block(expr[[3]])) {
      items <- js_flatten(expr[[3]])
      if (any(is.na(items))) return(list(js = NA_character_, blocked = NA_character_))
      out <- c(out, js_wrap(paste0("const ", deparse(expr[[2]]), " = [",
                                   paste(items, collapse = ", "), "];")))
      next
    }
    if (is.call(expr) && deparse(expr[[1]]) %in% c("<-", "=")) expr <- expr[[3]]
    # `render_svg(<sentence>)` is the book's `error: true` idiom — the host's
    # render call, which every binding spells its own way. Not an atom, and not
    # part of the surface.
    if (is.call(expr) && deparse(expr[[1]]) == "render_svg" && length(expr) == 2)
      expr <- expr[[2]]
    sentence <- js_sentence(expr)
    if (is.na(sentence)) return(list(js = NA_character_, blocked = NA_character_))
    out <- c(out, js_wrap(sentence))
  }
  list(js = paste(out, collapse = "\n"), blocked = NA_character_)
}

# Every sentence in the corpus, translated, written where a caller asked for it.
# `run.mjs` calls this; nothing runs on `source()`.
write_js_translations <- function(corpus, out_path) {
  sentences <- jsonlite::fromJSON(file.path(corpus, "sentences.json"),
                                  simplifyDataFrame = FALSE)
  js_reset_gaps()
  results <- lapply(sentences, function(s) {
    got <- translate_js(s$source)
    list(id = s$id,
         js = if (is.na(got$js)) NULL else got$js,
         blocked = if (is.na(got$blocked)) NULL else got$blocked)
  })
  jsonlite::write_json(results, out_path, auto_unbox = TRUE, null = "null",
                       pretty = FALSE)
  invisible(list(total = length(results), gaps = js_seen_gaps()))
}
