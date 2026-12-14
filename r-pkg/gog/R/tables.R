# tables.R — the book's example tables, fetched by name.
#
# Not a word of the grammar, and deliberately so. This is the same category as
# `render_svg`: something the binding needs and the vocabulary does not, which
# is why `book/check_vocabulary.R` excludes both from the kernel block.
#
# It exists because every example in the manual begins with a table, and a
# reader who wants to run one should not have to write a CSV reader first. R
# gets off lightly here (`read.csv` does the work in one call), but JavaScript
# has no CSV parser in its standard library, so the same function there is
# thirty-three lines of quote handling — needed because one country in
# `gapminder_2007.csv` is "Congo, Dem. Rep." and its name holds a comma.
# Asking a reader to copy that before drawing anything is what moved this out
# of the book and into the four packages.
#
# The tables are not shipped. They are fetched from the book's own site, so one
# copy serves all four languages and nothing goes stale inside a tarball.
#
# The name carries the package's, and that is the whole of why it is no longer
# `book_table()`. This package and `god` are built to be loaded together, so
# `gog_table()` and `god_table()` stand side by side at a prompt and read as one
# idea in two spellings. They still differ by the one letter that separates the
# two projects everywhere else, so neither masks the other; what changed is that
# the difference is now a visible parallel rather than one name picked from an
# unrelated word.
#
# The old name is gone rather than deprecated. An alias would have been the
# careful move on a package with a readership, and this one does not have one
# yet: the window where a rename costs nobody anything is open now and closes
# for good. Two spellings of one function is a debt Law 3 would have carried
# until someone finally removed it, so it was not taken on.

book_data_url <- "https://psychometrician.github.io/gog-book/data/"
book_data_chapter <- "https://psychometrician.github.io/gog-book/book-data.html"

# The columns of the manual's own tables whose type a CSV cannot record.
#
# A CSV stores every value as characters and records no type, no category order
# and no date, so a table read from one is not the table the manual drew. A label
# written as a number came back as a number: `gm_eras$era` holds "1957" and
# "2007", and a facet on it was refused, because a facet names its panels. An
# order came back as the order of the rows: `nightingale`'s months fell into the
# order the rows arrived in. A date came back as text. A reader who copied a
# sentence from the manual and read its table with `gog_table()` could not draw
# the same plot, and nothing on that page said why. The manual now publishes,
# beside its tables, what it declares about their columns (`column-types.txt`,
# generated from the code it reads its own tables with), and `gog_table()`
# applies it, so the name alone reads a table as the manual draws it.
#
# One line per column, separated by tabs: the table, the column, the kind, and
# for an `order` its levels. The kinds are `text`, `order`, `date` and `datetime`.
# A kind this version does not know is passed over, so the list can grow without
# breaking an installed copy. It is read once a session. A list that cannot be
# reached counts as empty, and `text =` still works.
column_types <- new.env(parent = emptyenv())
known_kinds <- c("text", "order", "date", "datetime")

published_types <- function(name) {
  if (is.null(column_types$lines)) {
    lines <- tryCatch(
      suppressWarnings(readLines(paste0(book_data_url, "column-types.txt"), warn = FALSE)),
      error = function(e) NULL
    )
    if (is.null(lines)) return(list())
    column_types$lines <- lines
  }
  types_for(column_types$lines, name)
}

# The lines listed for one table whose kind this version knows, each split into
# its fields.
types_for <- function(lines, name) {
  fields <- strsplit(sub("\r$", "", lines), "\t")
  Filter(function(f) length(f) >= 3L && identical(f[[1L]], name) &&
           f[[3L]] %in% known_kinds, fields)
}

# Every column a table's lines name is read as text first: a label written as a
# number has to arrive as written before it can be ordered, and a date is parsed
# from its text.
text_columns <- function(lines, name) {
  unique(vapply(types_for(lines, name), function(f) f[[2L]], character(1)))
}

# The declared order, and the dates, applied once the table is read. An empty
# cell is a missing value, as the manual reads it.
apply_column_types <- function(table, types) {
  for (f in types) {
    column <- f[[2L]]
    if (!column %in% names(table) || f[[3L]] == "text") next
    v <- as.character(table[[column]])
    v[!is.na(v) & v == ""] <- NA
    table[[column]] <- switch(f[[3L]],
      order    = factor(v, levels = f[-(1:3)]),
      date     = as.Date(v),
      datetime = as.POSIXct(v, tz = "UTC"))
  }
  table
}

# The names of the tables, read from the site rather than carried.
#
# A list shipped inside the package would be fixed at the version it shipped
# with, so the day a table is added an installed copy would deny a table that
# exists. That is the worst kind of refusal: confident and wrong. The site
# publishes the list beside the tables themselves, generated from the directory,
# so the answer is always the one the site can actually serve.
#
# It is read only when a name has already failed, so the cost falls on the error
# path and never on a plot. It returns nothing rather than failing, because a
# diagnostic that can itself fail is not a diagnostic.
table_names <- function() {
  found <- tryCatch(
    suppressWarnings(readLines(paste0(book_data_url, "tables.txt"), warn = FALSE)),
    error = function(e) character()
  )
  found <- trimws(found)
  found[nzchar(found)]
}

# The closest name, or nothing. `adist()` is base R's Levenshtein distance.
#
# The rule is the engine's, which suggests a color the same way: within two
# edits, and fewer edits than the candidate has letters, so a short name cannot
# match everything. Deliberately conservative — a wrong suggestion sends the
# reader to a second wall, which is worse than sending them to the chapter.
nearest_table <- function(name, known) {
  if (!length(known)) return(NULL)
  distance <- as.integer(utils::adist(tolower(trimws(name)), known))
  close <- distance <= 2L & distance < nchar(known)
  if (!any(close)) return(NULL)
  known[close][which.min(distance[close])]
}

# What to say about a name the site does not have.
#
# A near-miss is named on its own, because it is the whole answer. Without one
# the chapter is the answer, and the full list of names is not printed here: the
# engine declines a color the same way, naming the one candidate or pointing at
# the vocabulary, never reciting it.
unknown_table <- function(name, known) {
  near <- nearest_table(name, known)
  if (!is.null(near)) {
    return(paste0("gog: there is no table called \"", name, "\". ",
                  "Did you mean \"", near, "\"?"))
  }
  paste0("gog: there is no table called \"", name, "\". The table names are ",
         "listed in the book's data chapter: ", book_data_chapter)
}

# A column named in `text` that the table does not have was a typo with no
# consequence anyone could see: the column it meant came back as numbers, the
# way it would have with no `text` at all. The same sentence in all four
# bindings; only the spelling of the argument inside the backticks differs.
unknown_text <- function(name, text, columns, spelled) {
  missing <- setdiff(text, columns)
  if (!length(missing)) return(invisible(NULL))
  quoted <- function(x) paste0("`", x, "`", collapse = ", ")
  stop("gog: `gog_table(\"", name, "\", ", spelled, ")` names ", quoted(missing),
       if (length(missing) == 1L) ", which is not a column of that table. " else
         ", which are not columns of that table. ",
       "Its columns are ", quoted(columns), ".", call. = FALSE)
}

# A table as `read.csv` reads it, with each column of numbers read exactly. R
# reads a number's text with its own parser, and on a machine with no long
# double (`capabilities("long.double")` is FALSE, as on an Apple-silicon Mac)
# that parser can land a number of 16 or 17 significant digits one step off:
# 41 of the 340 `east` values of `thermals`, so its 270 distinct values came
# back as 264, where the other three bindings, and R elsewhere, read 270. A
# binding converts every number exactly (ruled 2026-12-13), so there each
# column of numbers is read again from its text by jsonlite, whose reader is
# exact (ruled 2026-12-14). Elsewhere `read.csv` is exact, and is all there is.
read_published <- function(url, classes) {
  if (capabilities("long.double")) return(utils::read.csv(url, colClasses = classes))
  lines <- readLines(url, warn = FALSE)
  exact_numbers(utils::read.csv(text = lines, colClasses = classes), lines)
}

# Each column of numbers in `table`, read again from its text in `lines` by
# jsonlite. A column whose text is not plain numbers (`Inf`, `1.`) keeps what
# `read.csv` read, as does one whose missing cells do not match.
exact_numbers <- function(table, lines) {
  doubles <- names(table)[vapply(table, is.double, logical(1))]
  if (!length(doubles)) return(table)
  raw <- utils::read.csv(text = lines, colClasses = "character")
  for (f in doubles) {
    v <- raw[[f]]
    if (is.null(v) || length(v) != nrow(table)) next
    gap <- is.na(table[[f]])
    read <- tryCatch(
      jsonlite::parse_json(paste0("[", paste(ifelse(gap, "null", v), collapse = ","), "]"),
                           simplifyVector = TRUE),
      error = function(e) NULL)
    if (is.numeric(read) && length(read) == length(v) && identical(is.na(read), gap)) {
      table[[f]] <- as.double(read)
    }
  }
  table
}

#' Read one of the example tables from gog's online manual
#'
#' Fetches a table published beside the manual and returns it ready to plot.
#' The full list of names is in the manual's chapter on these tables, "The
#' book's data" (\url{https://psychometrician.github.io/gog-book/book-data.html}).
#' A column whose every value reads as a number comes back as numbers, and a
#' column whose every value is `TRUE` or `FALSE` as R's own `TRUE` and `FALSE`;
#' the other three languages read the same column as their own true and false.
#'
#' @param name The table's name without the extension, such as
#'   `"gapminder_2007"`.
#' @param text More columns to keep as text. A CSV file stores every value as
#'   characters and records no type, so a column of `01`, `02`, `03` would come
#'   back as the numbers 1, 2, 3. The manual lists, for its own tables, the
#'   columns that are text, the declared order of each categorical column, and
#'   the columns of dates, and `gog_table()` applies them without this argument,
#'   so the name alone reads a table as the manual draws it.
#' @return A data frame.
#' @examples
#' \donttest{
#' # Fetches one of the manual's tables over the network.
#' gapminder_2007 <- gog_table("gapminder_2007")
#' p <- data(gapminder_2007) + point + x(gdp, scale = "log") + y(life)
#' }
#' @export
gog_table <- function(name, text = character()) {
  if (!is.character(name) || length(name) != 1L || is.na(name)) {
    stop("gog: `gog_table()` takes one table name, as in ",
         "`gog_table(\"gapminder_2007\")`. The names are listed in the ",
         "book's data chapter.", call. = FALSE)
  }
  if (!is.character(text) || anyNA(text)) {
    stop("gog: `gog_table(name, text = )` takes the names of columns to keep as ",
         "text, as in `gog_table(\"sessions\", text = \"session\")`.", call. = FALSE)
  }
  # The columns this table keeps as text: the ones the manual lists for it, and
  # any the caller names. Only the caller's are checked against the table below.
  types <- published_types(name)
  keep <- unique(c(text, vapply(types, function(f) f[[2L]], character(1))))
  classes <- rep("character", length(keep))
  names(classes) <- keep

  # A misspelt name is the commonest mistake this function has, and until the
  # refusal below it was answered by whichever words the host language happened
  # to use for a failed connection. R said `cannot open the connection`, which
  # names neither the table nor the fix. The status has to be read from the
  # warning: base R reports the HTTP code there and then raises a connection
  # error that has forgotten it. Only the URL warning is caught, so a real
  # complaint about the file's contents still reaches the reader.
  status <- NULL
  table <- withCallingHandlers(
    tryCatch(
      read_published(paste0(book_data_url, name, ".csv"), classes),
      error = function(e) e
    ),
    warning = function(w) {
      if (grepl("cannot open URL", conditionMessage(w), fixed = TRUE)) {
        status <<- conditionMessage(w)
        invokeRestart("muffleWarning")
      }
      # A name in `text` that is not a column is refused below, in gog's words
      # and the same ones the other three bindings use.
      if (grepl("not all columns named in 'colClasses' exist",
                conditionMessage(w), fixed = TRUE)) {
        invokeRestart("muffleWarning")
      }
    }
  )
  if (!inherits(table, "error")) {
    unknown_text(name, text, names(table), "text = ")
    return(apply_column_types(table, types))
  }

  if (!is.null(status) && grepl("404", status, fixed = TRUE)) {
    stop(unknown_table(name, table_names()), call. = FALSE)
  }
  stop("gog: could not reach the book's data site to read \"", name, "\". ",
       "The tables are fetched from ", book_data_url, ", so this needs a ",
       "network connection.", call. = FALSE)
}
