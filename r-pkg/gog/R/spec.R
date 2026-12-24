# spec.R — gog_spec construction and the + operator
#
# A gog_spec holds the in-progress plot specification plus the actual data
# frames.  The + operator accumulates atoms left to right.

# ---------------------------------------------------------------------------
# * operator — derive (bind a mark to a transform, creating a combined atom)
#
# mark * transform  →  a pre-built layer atom carrying both
# layer * transform →  adds another transform to an existing layer atom
#
# R evaluates * before +, so in:
#   data(df) + bar * bin + x(height) + y(count)
# the sub-expression  bar * bin  resolves first → a "layer" gog_atom, which
# is then composed into the spec by +.gog_spec.
# ---------------------------------------------------------------------------

# A bin transform carries its count/width/tiling onto the layer — the engine reads
# them from `layer$bin`, not from inside the transform list. Only non-NULL params
# are attached, so a bare `bar * bin` adds nothing and stays on Sturges' rule with
# a rectangular mesh.
carry_bin_params <- function(layer, tr) {
  if (identical(tr$transform, "bin") &&
      (!is.null(tr$bins) || !is.null(tr$width) || !is.null(tr$tiling))) {
    layer$bin <- Filter(Negate(is.null),
                        list(bins = tr$bins, width = tr$width, tiling = tr$tiling))
  }
  layer
}

# A density transform carries its adjust/bandwidth/levels/compare onto the layer —
# the engine reads them from `layer$density`, mirroring `carry_bin_params`. Only
# non-NULL params attach, so a bare `line * density` adds nothing and stays on
# Silverman's automatic bandwidth, a bare `path * density` on the default number of
# contours, and a bare violin on comparing shapes.
carry_density_params <- function(layer, tr) {
  if (identical(tr$transform, "density") &&
      (!is.null(tr$adjust) || !is.null(tr$bandwidth) || !is.null(tr$levels) ||
       !is.null(tr$compare) || !is.null(tr$reach) || !is.null(tr$places))) {
    layer$density <- Filter(Negate(is.null),
                            list(adjust = tr$adjust, bandwidth = tr$bandwidth,
                                 levels = tr$levels, compare = tr$compare,
                                 reach = tr$reach, places = tr$places))
  }
  layer
}

# A contour carries its count of levels, or the values it traces, onto the layer,
# `layer$contour`, mirroring `carry_density_params`. Only what was given attaches,
# so a bare `path * contour` sends nothing and the engine cuts about six
# round-number levels. `at` stays an array when it holds one value.
carry_contour_params <- function(layer, tr) {
  if (identical(tr$transform, "contour") && (!is.null(tr$levels) || !is.null(tr$at))) {
    layer$contour <- Filter(Negate(is.null),
                            list(levels = tr$levels,
                                 at = if (!is.null(tr$at)) I(tr$at)))
  }
  layer
}

# A fit carries its count of places, and `smooth` its span, onto the layer:
# `smooth`'s on `layer$smooth` and `straight`'s on `layer$straight`. Only a non-NULL
# value attaches, so a bare `line * smooth` sends nothing and the engine computes
# its 100 places at a span of 0.75.
carry_fit_params <- function(layer, tr) {
  for (fit in c("smooth", "straight")) {
    if (identical(tr$transform, fit) && (!is.null(tr$places) || !is.null(tr$span))) {
      layer[[fit]] <- Filter(Negate(is.null), list(places = tr$places, span = tr$span))
    }
  }
  layer
}

# A range transform carries its two band ends onto the layer -- the engine reads
# them from `layer$range`.  Only a non-NULL end attaches, so a bare
# `interval * range` sends nothing and the engine reads the extremes, which is
# what keeps the plain sentence's wire format byte-for-byte what it always was.
carry_range_params <- function(layer, tr) {
  if (identical(tr$transform, "range") &&
      (!is.null(tr$low) || !is.null(tr$high))) {
    layer$range <- Filter(Negate(is.null), list(low = tr$low, high = tr$high))
  }
  layer
}

# A deviation transform carries its multiplier onto the layer, and a quantile its
# probability.  Both follow `carry_range_params`: only a non-NULL value attaches,
# so a bare `interval * deviation` sends nothing and the engine reads one standard
# deviation.  `quantile` has no default, but the same rule still holds -- what a
# bare `quantile` sends is nothing, and the engine refuses it by name.
carry_deviation_params <- function(layer, tr) {
  if (identical(tr$transform, "deviation") && !is.null(tr$multiplier)) {
    layer$deviation <- list(multiplier = tr$multiplier)
  }
  if (identical(tr$transform, "standard_error") && !is.null(tr$multiplier)) {
    layer[["standard_error"]] <- list(multiplier = tr$multiplier)
  }
  layer
}

carry_quantile_params <- function(layer, tr) {
  if (identical(tr$transform, "quantile") && !is.null(tr$p)) {
    layer$quantile <- list(p = tr$p)
  }
  layer
}

# A confidence transform carries its level onto the layer — the engine reads it
# from `layer$confidence`. Only a non-NULL level attaches, so a bare
# `interval * confidence` stays on the default 0.95.
carry_confidence_params <- function(layer, tr) {
  if (identical(tr$transform, "confidence") && !is.null(tr$level)) {
    layer$confidence <- list(level = tr$level)
  }
  # `smooth_band` takes a level of the same shape, on a field of its own, and a
  # count of places beside it, which plain `confidence` has no use for, and a span,
  # which only the band around a LOESS curve reads.
  for (band in c("smooth_band", "straight_band")) {
    if (identical(tr$transform, band) &&
        (!is.null(tr$level) || !is.null(tr$places) || !is.null(tr$span))) {
      layer[[band]] <- Filter(Negate(is.null),
                              list(level = tr$level, places = tr$places, span = tr$span))
    }
  }
  layer
}

# A jitter modifier carries its amount onto the layer — the engine reads it from
# `layer$jitter`, mirroring `carry_density_params`. Only a non-NULL amount
# attaches, so a bare `point * jitter` stays on the slot-derived default spread.
carry_jitter_params <- function(layer, tr) {
  if (identical(tr$transform, "jitter") && !is.null(tr$amount)) {
    layer$jitter <- list(amount = tr$amount)
  }
  layer
}

# A stack modifier carries its `share` flag and its `baseline` onto the layer —
# the engine reads both from `layer$stack` (a StackSpec), mirroring
# `carry_jitter_params`. Only a non-NULL field attaches, so a bare
# `bar * count * stack` piles the values themselves, stands them on zero, and
# never mentions either field on the wire.
carry_stack_params <- function(layer, tr) {
  if (!identical(tr$transform, "stack")) return(layer)
  st <- list()
  if (!is.null(tr$share)) st$share <- tr$share
  if (!is.null(tr$baseline)) st$baseline <- tr$baseline
  if (length(st)) layer$stack <- st
  layer
}

# A dodge modifier carries its `along` onto the layer, where the engine reads it
# from `layer$dodge` (a DodgeSpec). Only a set direction attaches, so a bare
# `bar * dodge` never mentions the field on the wire.
carry_dodge_params <- function(layer, tr) {
  if (identical(tr$transform, "dodge") && !is.null(tr$along)) {
    layer$dodge <- list(along = tr$along)
  }
  layer
}

# A cumulative transform carries its `share` flag, its `start_from` and its
# `total` onto the layer, where the engine reads them from `layer$cumulative` (a CumulativeSpec).
# Only what was set attaches, so a bare `line * cumulative` says nothing more.
carry_cumulative_params <- function(layer, tr) {
  if (!identical(tr$transform, "cumulative")) return(layer)
  cu <- list()
  if (!is.null(tr$share)) cu$share <- tr$share
  if (!is.null(tr$start_from)) cu$start_from <- tr$start_from
  if (!is.null(tr$total)) cu$total <- tr$total
  if (length(cu)) layer$cumulative <- cu
  layer
}

# A bounds transform carries its two pre-computed column names onto the layer —
# the engine reads them from `layer$bounds` (a BoundsSpec). Unlike the other carry
# helpers the fields are always present (`bounds` requires both), so no NULL guard.
carry_bounds_params <- function(layer, tr) {
  if (identical(tr$transform, "bounds")) {
    # A NULL half simply does not reach the wire, which is what lets one atom
    # serve a band (lower/upper) and a zone (either pair, or both).
    layer$bounds <- Filter(Negate(is.null), list(
      lower = tr$lower, upper = tr$upper, start = tr$start, end = tr$end))
  }
  layer
}

# A partition carries its level columns onto the layer, the way `bounds` carries
# its four. `I()` keeps a single level a JSON array rather than a bare string:
# `levels` is a sequence in the IR whatever its length, and jsonlite unboxes a
# length-1 vector without it.
carry_partition_params <- function(layer, tr) {
  if (identical(tr$transform, "partition")) {
    layer$partition <- list(levels = I(as.character(tr$levels)))
    # `cross` rides the same list. Sent only when TRUE, so a nested partition's
    # wire form is byte-identical to what it was before this existed — which is
    # what keeps the corpus from re-recording every sunburst.
    if (isTRUE(tr$cross)) layer$partition$cross <- TRUE
  }
  # A flow carries its stage columns the same way, for the same reason.
  if (identical(tr$transform, "flow")) {
    layer$flow <- list(stages = I(as.character(tr$stages)))
    # Sent only when TRUE, as `cross` is, so a stage flow's wire form is the
    # bytes it always was.
    if (isTRUE(tr$same_places)) layer$flow$same_places <- TRUE
    if (isTRUE(tr$layered)) layer$flow$layered <- TRUE
  }
  # And a layout its two endpoints, or a node table's one name column, sent
  # alone so an edge table's request is the bytes it always was.
  if (identical(tr$transform, "layout")) {
    layer$layout <- if (!is.null(tr$node)) list(node = tr$node)
                    else list(from = tr$from, to = tr$to)
  }
  # And a cluster its value and profile columns — either may be absent, and an
  # absent half simply does not reach the wire, `bounds`'s own convention. Both
  # absent still sends an *object*, `setNames` keeping jsonlite from turning an
  # empty list into an array the engine cannot read — the refusal for a bare
  # `cluster` is the engine's to give, with its direction.
  if (identical(tr$transform, "cluster")) {
    layer$cluster <- Filter(Negate(is.null),
                            list(value = tr$value, over = tr$over))
    if (!length(layer$cluster)) {
      layer$cluster <- stats::setNames(list(), character(0))
    }
  }
  layer
}

# An atom that takes arguments is a function, and an operator calls it bare
# with its defaults (`bar * bin`, `+ box`). A function from another package is
# not gog's: attached after gog, MASS's `area()` or lubridate's `interval()` is
# found first, and calling it with no arguments failed inside that package
# ("argument "b" is missing", naming neither package). So a function from
# outside gog's namespace is refused before it is called, naming the package
# that holds it (ruled 2026-12-03).
#
# gog's own functions are the ones defined beside this one: in the namespace
# when the package is installed, and in the one environment the book's setup
# sources the package files into. The namespace's *name* would miss the second.
call_bare <- function(value, expr) {
  if (!is.function(value)) return(value)
  if (identical(environment(value), environment(call_bare))) return(value())
  home <- environmentName(environment(value))
  name <- paste(deparse(expr), collapse = " ")
  whose <- if (identical(home, "R_GlobalEnv")) "a function defined in your session"
           else if (nzchar(home)) paste0(home, "'s `", name, "()`")
           else "another function"
  after <- if (nzchar(home) && !identical(home, "R_GlobalEnv"))
    paste0(" ", home, " was attached after gog, so R finds its name first. ",
           "Attach gog last, with `library(gog)` after `library(", home, ")`, or write ")
  else " Write "
  stop("gog: `", name, "` here is ", whose, ", not gog's `", name, "`.", after,
       "`gog::", name, "` for gog's.", call. = FALSE)
}

#' Join a transform to a mark with `*`, making one layer.
#'
#' @param e1 The mark, or a layer that already carries one or more transforms.
#' @param e2 The transform being joined to it.
#' @return A layer `gog_atom` carrying the mark and its transforms.
#' @examples
#' # A mark joined to a transform is one layer: bars of counts.
#' counts <- bar * count
#' p <- data(mtcars) + counts + x(cyl)
#'
#' # Transforms chain left to right: a cumulative histogram.
#' h <- data(faithful) + step * bin * cumulative + x(eruptions)
#' @export
`*.gog_atom` <- function(e1, e2) {
  # Capture the operand expressions before forcing them, so a masking error can
  # name the offending symbol.
  s1 <- substitute(e1); s2 <- substitute(e2)

  # A transform used bare (`bar * bin`) arrives as the function itself — `bin`
  # is a function because it takes a parameter. Call it with its defaults so
  # `bar * bin` and `bar * bin(30)` reach the same code path.
  if (is.function(e1)) e1 <- call_bare(e1, s1)
  if (is.function(e2)) e2 <- call_bare(e2, s2)

  # A gog name masked by another attached package is the trap here: lubridate's
  # `interval()` (which `library(tidyverse)` loads) shadows the `interval` mark,
  # and the `is.function` call above then *invokes* it, yielding an S4 `Interval`
  # object whose `$type` fails cryptically. Catch a non-gog operand and say what
  # to do rather than failing deep inside on a missing slot.
  if (!inherits(e1, "gog_atom") || !inherits(e2, "gog_atom")) {
    bad <- deparse(if (!inherits(e1, "gog_atom")) s1 else s2)
    stop("gog: `", bad, "` is not a gog atom \u2014 another attached package likely ",
         "masks it (lubridate's `interval()`, loaded by `library(tidyverse)`, is ",
         "the usual culprit). Load gog after it so gog's names win, or qualify it ",
         "as `gog::", bad, "`.", call. = FALSE)
  }

  # mark * transform
  if (e1$type == "mark" && e2$type == "transform") {
    layer <- structure(
      list(type       = "layer",
           mark       = e1$mark,
           transforms = list(e2$transform),
           encodings  = list()),
      class = "gog_atom"
    )
    layer <- carry_bin_params(layer, e2)
    layer <- carry_density_params(layer, e2)
    layer <- carry_contour_params(layer, e2)
    layer <- carry_fit_params(layer, e2)
    layer <- carry_range_params(layer, e2)
    layer <- carry_confidence_params(layer, e2)
    layer <- carry_deviation_params(layer, e2)
    layer <- carry_quantile_params(layer, e2)
    layer <- carry_jitter_params(layer, e2)
    layer <- carry_stack_params(layer, e2)
    layer <- carry_dodge_params(layer, e2)
    layer <- carry_cumulative_params(layer, e2)
    layer <- carry_bounds_params(layer, e2)
    layer <- carry_partition_params(layer, e2)
    return(layer)
  }

  # layer * transform  (chaining: bar * bin * smooth)
  if (e1$type == "layer" && e2$type == "transform") {
    e1$transforms <- c(e1$transforms, list(e2$transform))
    e1 <- carry_bin_params(e1, e2)
    e1 <- carry_density_params(e1, e2)
    e1 <- carry_contour_params(e1, e2)
    e1 <- carry_fit_params(e1, e2)
    e1 <- carry_range_params(e1, e2)
    e1 <- carry_confidence_params(e1, e2)
    e1 <- carry_deviation_params(e1, e2)
    e1 <- carry_quantile_params(e1, e2)
    e1 <- carry_jitter_params(e1, e2)
    e1 <- carry_stack_params(e1, e2)
    e1 <- carry_dodge_params(e1, e2)
    e1 <- carry_cumulative_params(e1, e2)
    e1 <- carry_bounds_params(e1, e2)
    e1 <- carry_partition_params(e1, e2)
    return(e1)
  }

  stop("gog: `*` not defined for ", e1$type, " * ", e2$type,
       ".\nUse `*` to combine a mark with a transform, e.g. bar * bin.")
}

# The same method for a mark R binds to a function (`box`, which takes
# `whiskers`), so that `box * jitter` dispatches with a function on both sides.
# It has to be the *same function object*: when both operands carry a class, R
# uses the method only if the two resolve to the identical function, and `box *
# dodge` has `*.gog_atom` on its right.
#' @rdname times-.gog_atom
#' @export
`*.gog_callable` <- `*.gog_atom`


# Did the caller's expression lose the table's name on the way in?
#
# The name comes from the expression written at the call site, and Law 4 makes it
# matter: "nearest table wins" resolves *by name*, so a table whose name was lost
# cannot be referred to again, and two that lost theirs collide.
#
# Almost every expression survives. A *call* is kept verbatim, so
# `data(data.frame(life = 50))` becomes the table `data.frame(life = 50)` — ugly,
# but unique, which is what lets inline literal tables compose (`marks/rule.qmd`
# stacks four of them in one plot). Law 8: guide taste softly, never forbid the
# ugly-but-legal.
#
# Exactly one expression is a real loss, and it is why this function exists:
#
#   df |> data()   fine. The native pipe is a *parser* transformation — `lhs |>
#                  f()` becomes `f(lhs)` before evaluation begins — so
#                  `substitute()` sees `df`, exactly as if it were typed.
#   df %>% data()  lost. magrittr's pipe is an ordinary function, so the argument
#                  arrives as its placeholder `.`. That is not ugly-but-unique:
#                  it is the *same* for every table piped that way, so two of
#                  them silently become one.
is_lost_name <- function(nm) identical(nm, ".")

# The Usage section below is written out by hand rather than generated, because
# `R CMD check` reads a generated `\usage{data(...)}` as base R's dataset loader
# and then reports `df` as a missing dataset. Suppressing the generated one with
# `@usage NULL` is the documented way out; the signature is not lost, only moved.
#' Start a plot with a data frame.
#'
#' Every plot begins by naming its table. The columns are then written as bare
#' names in the channels that follow. Where a plot has more than one table, each
#' column is read from the nearest one.
#'
#' Masks \code{utils::data()}, R's dataset loader; this one binds a table you
#' already have. R's own datasets, such as \code{mtcars}, are ready by name, and
#' so are the datasets of many packages once the package is attached, so
#' \code{data(mtcars)} starts a plot with no \code{utils::data()} call first. Use
#' \code{utils::data()} for a package whose datasets are not ready by name, and
#' to list a package's datasets. From \code{data(mtcars)} alone, gog cannot tell
#' which \code{data()} you meant, so it cannot warn you. This note is the warning.
#'
#' @section Usage:
#' \preformatted{data(df, name = NULL)}
#'
#' @usage NULL
#'
#' @param df  An R data frame, or a geographic object: an sf object, or GeoJSON
#'   as \code{jsonlite::read_json()} returns it. A geographic object becomes one
#'   row for each position, with columns \code{lon} and \code{lat} in degrees,
#'   \code{piece} (one label for each ring, line or place), \code{altitude} and
#'   \code{id} when the object has them, and then its properties. An sf object
#'   on a flat map is refused with the \code{sf::st_transform()} call that
#'   converts it to degrees, and so is an object mixing regions, lines and
#'   places, which one table cannot hold.
#' @param name  Optional table name (auto-derived from the variable name if
#'   omitted).
#' @param ...  Not taken. An argument of \code{utils::data()}, such as
#'   \code{package}, is refused with the \code{utils::data()} call that loads
#'   the dataset.
#' @return A `gog_spec` -- the start of a sentence (the plot written as
#'   `data()` + a mark + channels), extended with `+`.
#' @examples
#' p <- data(mtcars) + point + x(wt) + y(mpg)
#'
#' # Naming the table explicitly, which matters when a plot has more than one.
#' q <- data(mtcars, name = "cars") + point + x(wt) + y(mpg)
#'
#' # A geographic object becomes the table of its positions.
#' square <- jsonlite::parse_json('{"type": "Polygon",
#'   "coordinates": [[[0, 0], [4, 0], [4, 4], [0, 4], [0, 0]]]}')
#' m <- data(square) + zone + x(lon) + y(lat) + group(piece) + map()
#'
#' @export
data <- function(df, name = NULL, ...) {
  # `data` masks `utils::data()`, R's dataset loader, and of the twelve gog
  # functions that mask a base *function* this is the only one whose failure is
  # silent: `data(mtcars)` is a legal sentence in both readings, so a caller who
  # meant to load a dataset gets a `gog_spec` and no complaint. That collision cannot be
  # resolved from in here (both intents are well-formed) and is documented
  # instead. What *is* catchable is the shape, and each case names the loader.
  #
  # The loader's own arguments are the plainest shape of all: `package =` is how
  # `utils::data()` is most often written, and R answered it with "unused
  # argument", naming neither function. So any argument past `df` and `name` is
  # refused here, before `df` is forced, with the loader's call written out
  # (ruled 2026-12-03).
  extra <- match.call(expand.dots = FALSE)$...
  if (length(extra)) stop(data_extra_arguments(sys.call(), extra, missing(df)), call. = FALSE)
  arg <- paste(deparse(substitute(df)), collapse = " ")
  if (missing(df)) {
    stop("gog: `data()` needs the table the plot is about, as in `data(gapminder)`. ",
         "To load one of R's built-in datasets, that is `utils::data()`, which this ",
         "package's `data()` masks.", call. = FALSE)
  }
  # Forced here rather than several lines down, so "there is no such object" can
  # say which of the two `data()`s the caller probably wanted. A package dataset
  # that has to be loaded before use is exactly the case that reaches this.
  missing_object <- tryCatch({ force(df); NULL }, error = function(e) conditionMessage(e))
  if (!is.null(missing_object)) {
    stop("gog: `data(", arg, ")` cannot be built: ", missing_object,
         ". gog's `data()` binds a table that already exists in your session. If `",
         arg, "` is a package's dataset, attach the package with `library()` ",
         "first, since many packages make their datasets ready by name, or load it ",
         "with `utils::data(", arg, ", package = \"<package>\")`, the function this ",
         "package's `data()` masks.", call. = FALSE)
  }
  # A file's name is refused with the reader to write, and a geographic object
  # (sf, or GeoJSON as `jsonlite::read_json()` returns it) becomes the table of
  # its positions here, with each refusal pointing at this `data()`.
  file <- geo_file_refusal(df, arg)
  if (!is.null(file)) stop(file, call. = FALSE)
  frame <- geo_table(df, arg)
  if (!is.data.frame(frame) && !(is.list(frame) && length(frame) > 0L && !is.null(names(frame)))) {
    stop("gog: `data(", arg, ")` is not a table, but a ", class(df)[1L], ". A plot ",
         "begins with a data frame, or a named list of equal-length columns. If ",
         "you meant to load a built-in dataset, that is `utils::data()`, which ",
         "this package's `data()` masks.", call. = FALSE)
  }
  check_table_name(name, "data(df, name = )", "data(df, name = \"notes\")")
  if (is.null(name)) {
    # `deparse` returns one element per line, so a long expression would
    # otherwise make `name` a vector and `setNames` below fail obscurely.
    name <- paste(deparse(substitute(df)), collapse = " ")
    name <- gsub('"', "", name, fixed = TRUE)
    # The name is gone rather than merely ugly. By §12's omission rule this is
    # the *ambiguous* case — only the caller knows what the table should be
    # called — so it is an Assumption, said out loud with the direction, never a
    # silent default. The caller wrote a pipe and has no reason to suspect it ate
    # the name, so the message names the cause, and the fix is a different pipe
    # as much as a different call.
    if (is_lost_name(name)) {
      # It said two tables piped this way "collide", and they do not: `+` and a
      # arrangement's merge move a name gog invented to the next free one,
      # whether a second piped table or one the reader named `data` wants it.
      warning("gog: magrittr's `%>%` replaced this table with its placeholder ",
              "`.` before `data()` could read the name, so gog calls the table ",
              "`data`, or `data2` and on when that name is taken. Either name ",
              "it \u2014 `data(name = \"...\")` \u2014 or use R's native pipe, which ",
              "keeps the name: `df |> data()` reads as `data(df)`.",
              call. = FALSE)
      name <- "data"
      return(new_gog_spec(new_spec(name), name, frame, anonymous = name))
    }
  }
  # `new_spec()` is the shared skeleton, and calling it here rather than writing
  # the fields out again is what the warning beside it asks for: a second copy is
  # how a field gets added to one data source and not the other. It is also what
  # lets `+` tell an empty `data()` from a parenthesized group carrying content,
  # by comparing against a pristine skeleton for the same table.
  new_gog_spec(new_spec(name), name, frame)
}

# The empty sentence, given the name of the table it is about. One skeleton,
# shared by every atom that can open a plot — `data()` and `query()`. Two copies
# of this list is how a field gets added to one data source and not the other.
new_spec <- function(name) {
  list(
    data     = name,
    layers   = list(),
    coord    = "flat",
    title    = NULL,
    # `AxisSpec` is the axis's furniture, which is only its name: `tick_count`
    # moved to the channel binding 2026-07-26, beside `scale` and `limits`,
    # because how many ticks an axis gets is a property of the scale (spec §10).
    x_axis   = list(label = NULL),
    y_axis   = list(label = NULL),
    z_axis   = list(label = NULL),
    x        = NULL,
    y        = NULL,
    z        = NULL,
    channels = list()   # plot-scoped channels — those written before any mark
  )
}

new_gog_spec <- function(spec, name, frame, anonymous = character()) {
  structure(
    list(
      spec          = spec,
      data_frames   = stats::setNames(list(frame), name),
      current_layer = NULL,
      pending_data  = NULL,
      # Which of these names the binding invented rather than read. Only a name
      # the *author* wrote can clash: a generated one means nothing to them, so
      # it can be renamed to make room. R reads a name from the expression
      # itself, so the only one it ever invents is the magrittr placeholder's.
      anonymous     = anonymous
    ),
    class = "gog_spec"
  )
}

# Move a table the binding named, inside one plot, and every reference to it:
# the plot's own table, each layer's, the open layer's and a pending one. An
# arrangement rewrites its cells the same way (`rename_table`).
rename_plot_table <- function(gog, old, new) {
  frames <- gog$data_frames
  names(frames)[names(frames) == old] <- new
  gog$data_frames <- frames
  swap <- function(name) if (identical(name, old)) new else name
  gog$spec$data <- swap(gog$spec$data)
  gog$spec$layers <- lapply(gog$spec$layers, function(layer) {
    if (!is.null(layer$data)) layer$data <- swap(layer$data)
    layer
  })
  if (!is.null(gog$current_layer$data)) gog$current_layer$data <- swap(gog$current_layer$data)
  if (!is.null(gog$pending_data)) gog$pending_data <- swap(gog$pending_data)
  gog$anonymous <- vapply(invented(gog), swap, character(1))
  gog
}

# The names a figure invented, for figures built before the field existed.
invented <- function(figure) {
  found <- figure$anonymous
  if (is.null(found)) character() else found
}

# The next generated table name nothing is using: `data`, `data2`, ...
free_name <- function(taken) {
  if (!("data" %in% taken)) return("data")
  n <- 2L
  while (paste0("data", n) %in% taken) n <- n + 1L
  paste0("data", n)
}

# Rewrite every reference to a table, through nested arrangements. A name
# reaches the wire in exactly two places — the plot's own table, and a layer
# that reads a different one — so this is the whole rewrite.
rename_table <- function(cells, old, new) {
  lapply(cells, function(cell) {
    if (identical(cell$data, old)) cell$data <- new
    if (length(cell$layers)) {
      cell$layers <- lapply(cell$layers, function(layer) {
        if (identical(layer$data, old)) layer$data <- new
        layer
      })
    }
    if (!is.null(cell$cells)) cell$cells <- rename_table(cell$cells, old, new)
    cell
  })
}

#' Plot a table from a database
#'
#' `query()` is written exactly where [data()] is written, and **nothing after
#' it changes** — the same operators, channels, bare column names and
#' transforms.  Details shows the two side by side.
#'
#' ```r
#' data(orders)                             + bar + x(status)
#' query(con, "SELECT * FROM orders")       + bar + x(status)
#' ```
#'
#' The SQL stays inside this one argument, and the rest of the sentence is the
#' same grammar: `x(status)` still names a column of the result, not a piece of
#' SQL.
#'
#' The connection is the caller's own — gog opens none. It is a **DBI**
#' connection, R's database standard, so RSQLite, RPostgres, RMariaDB, odbc and
#' bigrquery all work with it. gog does not require DBI, so a user who never
#' uses SQL need not install database packages.
#'
#' The query is **not run here**. It runs once, when the plot is drawn.
#'
#' @param con A DBI connection.
#' @param sql A single `SELECT`, as a string.
#' @param name What to call the table. Defaults to `"query"`; a second query in
#'   one sentence needs its own name, since a layer resolves its bare columns
#'   against the nearest table *by name*.
#' @return A `gog_spec`.
#' @examples
#' if (requireNamespace("DBI", quietly = TRUE) &&
#'     requireNamespace("RSQLite", quietly = TRUE)) {
#'   con <- DBI::dbConnect(RSQLite::SQLite(), ":memory:")
#'   DBI::dbWriteTable(con, "cars", mtcars)
#'   p <- query(con, "SELECT wt, mpg FROM cars") + point + x(wt) + y(mpg)
#'   svg <- render_svg(p)
#'   DBI::dbDisconnect(con)
#' }
#' @export
query <- function(con, sql, name = NULL) {
  if (missing(con)) {
    stop("gog: `query()` needs a connection and a SELECT \u2014 ",
         "`query(con, \"SELECT ...\")`.", call. = FALSE)
  }
  # Checked before the missing-`sql` branch so that `query("SELECT ...")` — the
  # mistake `data()` invites, that atom taking one argument — is told the fix
  # rather than "argument \"sql\" is missing, with no default".
  if (is.character(con)) {
    stop("gog: `query()` takes the connection first, then the SELECT \u2014 ",
         "`query(con, \"SELECT ...\")`. A query on its own cannot say which ",
         "database it runs against, which is why the connection is written out ",
         "loud. If the rows are already in hand, that is `data(df)`.", call. = FALSE)
  }
  if (missing(sql)) {
    stop("gog: `query()` needs the SELECT as well as the connection \u2014 ",
         "`query(con, \"SELECT ...\")`.", call. = FALSE)
  }
  if (!is.character(sql) || length(sql) != 1L) {
    stop("gog: `query()` takes a SELECT as one string \u2014 ",
         "`query(con, \"SELECT ...\")`. Got ", class(sql)[1L],
         " of length ", length(sql), ".", call. = FALSE)
  }
  check_table_name(name, "query(con, sql, name = )",
                   "query(con, sql, name = \"orders\")")
  if (is.null(name)) name <- "query"

  new_gog_spec(new_spec(name), name, gog_query(con, sql))
}

# A table's name is a string. Anything else reached the engine as the wrong kind
# of value, which refused the whole sentence as malformed input with no word
# about which argument it was.
check_table_name <- function(name, written, example) {
  if (!is.null(name) && (!is.character(name) || length(name) != 1L || is.na(name))) {
    stop("gog: `", written, "` takes a string \u2014 `", example, "`.", call. = FALSE)
  }
  invisible(name)
}

# The unresolved table. Deliberately not executed when it is written: a query
# that ran at that moment would foreclose pushing the transform down to the
# database, because the planner has to see the whole sentence before it can know
# what to ask for. `resolve_query()` runs it once, at render.
gog_query <- function(con, sql) {
  structure(list(con = con, sql = sql), class = "gog_query")
}

resolve_query <- function(q, table) {
  if (!inherits(q, "gog_query")) return(q)
  if (!requireNamespace("DBI", quietly = TRUE)) {
    stop("gog: `query()` needs the DBI package, which is not installed \u2014 ",
         "`install.packages(\"DBI\")`, plus the driver for your database ",
         "(RSQLite, RPostgres, odbc). DBI is Suggests rather than a hard ",
         "dependency, so drawing a plot from a data frame never asks for it.",
         call. = FALSE)
  }
  rows <- tryCatch(
    DBI::dbGetQuery(q$con, q$sql),
    error = function(e) {
      stop("gog: the query for `", table, "` failed: ", conditionMessage(e),
           call. = FALSE)
    }
  )
  if (!is.data.frame(rows)) {
    stop("gog: the query for `", table, "` did not return a table. `query()` ",
         "takes a SELECT \u2014 a statement that produces rows.", call. = FALSE)
  }
  rows
}

# ---------------------------------------------------------------------------
# + operator
# ---------------------------------------------------------------------------

#' Compose plot atoms with \code{+}.
#'
#' Atoms joined with no table make a *block*: atoms kept together in a
#' variable and added to any number of plots, such as one style for every
#' figure of a report, `house <- theme("bw") + palette("okabe")`. A block means
#' the same in every plot it joins, so it holds the words about the whole plot,
#' and layers that start with their own mark, as in `point * mean + color(g)`.
#' A channel or a `style()` before the block's first mark is refused, and so
#' are `data()` and a facet.
#'
#' @param lhs The plot so far, or the first atom of a sentence (the plot written
#'   as `data()` + a mark + channels), or the first atom of a block.
#' @param rhs The atom, layer, block or table being added to it.
#' @return A `gog_spec` carrying both sides, or a block when neither side has
#'   a table.
#' @examples
#' # A plot is built one atom at a time.
#' p <- data(mtcars) + point
#' p <- p + x(wt) + y(mpg)
#'
#' # A block, written once and added to every figure.
#' house <- theme("bw") + palette("okabe")
#' q <- data(iris) + point + x(Sepal.Length) + y(Petal.Length) + color(Species) + house
#' @export
`+.gog_spec` <- function(lhs, rhs) {
  # A mark that takes a knob is a *function* (like `box`), and used bare
  # (`... + box`) it arrives here as the function itself. Call it with its
  # defaults so `+ box` and `+ box(whiskers = "range")` reach the same path —
  # the mirror of what `*.gog_atom` does for a bare transform. Only `box` is a
  # function today, so this is inert for every other atom.
  # Reassigned only when a function: a reassigned argument is no longer a
  # promise, and `substitute()` below must still see the caller's expression.
  if (is.function(lhs)) lhs <- call_bare(lhs, substitute(lhs))
  if (is.function(rhs)) rhs <- call_bare(rhs, substitute(rhs))

  # A bare data frame in the chain could not normally even reach this
  # function: base R owns `Ops.data.frame`, so `df + point` runs base's
  # arithmetic and `spec + df` is a dispatch stalemate ("Incompatible
  # methods") that falls back to the internal `+`. Either way the user got
  # "non-numeric argument to binary operator" — R's error, with no
  # direction. From R 4.3, `chooseOpsMethod()` (defined below) claims those
  # calls for gog, so the mistake lands here and the message can say what
  # to write. `substitute()` still sees the caller's expression inside an
  # Ops method, which is what lets the advice name the actual frame.
  frame_name <- function(expr) {
    nm <- paste(deparse(expr), collapse = " ")
    if (grepl("^[a-zA-Z.][a-zA-Z0-9._]*$", nm)) nm else "df"
  }
  if (is.data.frame(lhs)) {
    tail <- if (inherits(rhs, "gog_atom") && !is.null(rhs$mark)) {
      paste0(rhs$mark, " + ...")
    } else {
      "..."
    }
    stop("gog: a plot starts with `data()`, which names the table \u2014 ",
         "columns are bare names and the nearest named table wins, so the ",
         "name matters. Write `data(", frame_name(substitute(lhs)),
         ") + ", tail, "`.", call. = FALSE)
  }

  # `point + x(gdp)` with no data at all: both operands are atoms, and this
  # function is also `+.gog_atom`, so the missing subject can be said.
  if (inherits(lhs, "gog_atom")) {
    # `plot | facet(g) + title("t")`: `+` binds before `|`, so the atom written
    # after the facet reaches the facet first. It rides with the facet, as
    # `atom_then_facet` carries the mirror case, and the `|` that brings the facet
    # to its plot adds it after the facet: left to right, as written, which is the
    # sentence Julia and JavaScript already read. This refused, saying where the
    # atom went, while the other two bindings drew it. A table rides along too, so
    # that `| facet(g) + data(t)` is refused for where it was written
    # (`after_facet_free`), not for having no plot.
    if (lhs$type %in% c("facet", "facet_pair") &&
        (inherits(rhs, "gog_atom") || inherits(rhs, "gog_spec"))) {
      return(structure(list(type = "facet_then_atom", facet = lhs, atoms = list(rhs)),
                       class = "gog_atom"))
    }
    if (identical(lhs$type, "facet_then_atom") &&
        (inherits(rhs, "gog_atom") || inherits(rhs, "gog_spec"))) {
      lhs$atoms <- c(lhs$atoms, list(rhs))
      return(lhs)
    }
    # Atoms joined with no table make a block, which joins a plot later.
    if (inherits(rhs, "gog_spec")) stop(block_with_data(), call. = FALSE)
    if (inherits(rhs, "gog_atom")) return(block_join(lhs, rhs))
    stop("gog: these atoms have no plot to join \u2014 the sentence starts with ",
         "the data: `data(df) + point + x(gdp) + ...`.", call. = FALSE)
  }

  if (inherits(rhs, "gog_block")) return(block_splice(lhs, rhs))

  after_facet_free(lhs, rhs)

  # mid-expression data(): merge data frames, mark pending table for next mark
  if (inherits(rhs, "gog_spec")) {
    new_name        <- names(rhs$data_frames)[1]

    # This path keeps the table and returns, so anything else the right-hand
    # side is carrying would go no further. That is fine for a bare `data(df)`,
    # which carries nothing, and silent loss for a parenthesized group, which
    # carries marks, positions and titles that simply stop existing. Refuse
    # instead: a dropped binding is never acceptable (§12), and a sub-expression
    # that means one thing alone and nothing at all in context breaks
    # Compositional Invariance (Law 6).
    if (!identical(rhs$spec, new_spec(new_name)) ||
        !is.null(rhs$current_layer) || !is.null(rhs$pending_data)) {
      # The example is built from the marks inside the parentheses, so it reads
      # as the reader's own sentence rather than one about `point` and `area`.
      marks <- c(vapply(rhs$spec$layers, function(l) l$mark, character(1)),
                 rhs$current_layer$mark)
      if (length(marks)) {
        stop("gog: parentheses that hold a `data()` do not group marks, so ",
             "everything inside these ",
             "would be dropped. Write the marks in sequence instead, and repeat ",
             "`data()` before each one that reads that table: `",
             paste0("+ data(", new_name, ") + ", marks, collapse = " "), "`. ",
             "Parentheses compose whole plots, with `|` and `/`, and without a ",
             "`data()` they group atoms into a block.", call. = FALSE)
      }
      stop("gog: parentheses that hold a `data()` do not group the parts of a ",
           "plot, so everything ",
           "inside these would be dropped. Write them in sequence instead, each ",
           "after its own `+`, beginning with `+ data(", new_name, ")`. ",
           "Parentheses compose whole plots, with `|` and `/`, and without a ",
           "`data()` they group atoms into a block.", call. = FALSE)
    }

    # Two *different* tables under one name is Law 4 with its floor removed:
    # "nearest table wins" has nothing to choose between, the first one answers
    # every lookup, and the second one's columns come back reported as
    # misspellings — an error that blames the reader for the binding's loss. The
    # same name carrying the same frame is a harmless restatement, so only a
    # genuine clash refuses.
    if (new_name %in% names(lhs$data_frames) &&
        !identical(lhs$data_frames[[new_name]], rhs$data_frames[[1]])) {
      if (new_name %in% invented(rhs)) {
        # The binding invented this name, so it can move. Nothing refers to it yet
        # — a bare `data()` carries no layers — so a free one is the whole rename.
        fresh <- free_name(names(lhs$data_frames))
        lhs$data_frames[[fresh]] <- rhs$data_frames[[1]]
        lhs$anonymous <- c(invented(lhs), fresh)
        lhs$pending_data <- fresh
        return(lhs)
      }
      if (new_name %in% invented(lhs)) {
        # The author wrote the incoming name, and the binding invented the one
        # already here, so that is the one that moves, as it does on an
        # arrangement (`merge_frames`). Refused instead, `df %>% data() + ... +
        # data(data)` was two tables with one name while the other order drew.
        lhs <- rename_plot_table(lhs, new_name, free_name(names(lhs$data_frames)))
        lhs$data_frames[[new_name]] <- rhs$data_frames[[1]]
        lhs$pending_data <- new_name
        return(lhs)
      }
      stop("gog: two different tables are both called `", new_name,
           "` \u2014 a layer resolves its bare columns against the nearest table ",
           "by name, so one of these can never be reached. Give them ",
           "distinct names: `data(name = \"...\")`.", call. = FALSE)
    }
    # A restatement is kept once. Appended again, the table crossed the wire once
    # for every `data()` that named it, under the same key each time, though the
    # engine reads one.
    if (!new_name %in% names(lhs$data_frames)) {
      lhs$data_frames <- c(lhs$data_frames, rhs$data_frames)
    }
    lhs$anonymous <- unique(c(invented(lhs), invented(rhs)))
    lhs$pending_data <- new_name
    return(lhs)
  }

  # A bare data frame mid-expression: `data(df) + point + df2 + line`.
  if (is.data.frame(rhs)) {
    stop("gog: a data frame joins the plot through `data()` \u2014 write `+ data(",
         frame_name(substitute(rhs)), ")`. The name is what a later layer ",
         "resolves its columns against (nearest table wins), and a bare ",
         "frame has none.", call. = FALSE)
  }

  if (!inherits(rhs, "gog_atom")) {
    stop("Right-hand side of + must be a gog_atom or gog_spec, got: ",
         paste(class(rhs), collapse = "/"))
  }

  switch(rhs$type,

    mark = {
      # Push current open layer to the spec's layer list
      if (!is.null(lhs$current_layer)) {
        lhs$spec$layers <- c(lhs$spec$layers, list(lhs$current_layer))
      }
      lhs$current_layer <- list(
        mark      = rhs$mark,
        encodings = list(),
        transforms = list(),
        data      = lhs$pending_data
      )
      # A `box` mark may carry its one knob (the whisker rule); a NULL adds
      # nothing, so every other mark's layer stays untouched.
      lhs$current_layer$box <- rhs$box
      lhs$pending_data <- NULL
    },

    # Pre-built layer atom from the * operator (e.g. bar * bin)
    layer = {
      if (!is.null(lhs$current_layer)) {
        lhs$spec$layers <- c(lhs$spec$layers, list(lhs$current_layer))
      }
      lhs$current_layer <- list(
        mark       = rhs$mark,
        encodings  = if (length(rhs$encodings) == 0) list() else rhs$encodings,
        transforms = rhs$transforms,
        data       = lhs$pending_data
      )
      # Carry bin/density/range/confidence/jitter/stack parameters if the layer
      # atom has them; a NULL assignment simply adds nothing, so a plain layer
      # stays untouched.
      lhs$current_layer$bin <- rhs$bin
      lhs$current_layer$density <- rhs$density
      lhs$current_layer$contour <- rhs$contour
      lhs$current_layer$range <- rhs$range
      lhs$current_layer$confidence <- rhs$confidence
      lhs$current_layer$smooth_band <- rhs$smooth_band
      lhs$current_layer$straight_band <- rhs$straight_band
      # `[[`, not `$`: `$` matches a partial name, so `rhs$smooth` would hand back
      # `rhs$smooth_band` on a band's layer and send its level as the fit's.
      lhs$current_layer[["smooth"]] <- rhs[["smooth"]]
      lhs$current_layer[["straight"]] <- rhs[["straight"]]
      lhs$current_layer$deviation <- rhs$deviation
      lhs$current_layer[["standard_error"]] <- rhs[["standard_error"]]
      lhs$current_layer$quantile <- rhs$quantile
      lhs$current_layer$jitter <- rhs$jitter
      lhs$current_layer$stack <- rhs$stack
      lhs$current_layer$dodge <- rhs$dodge
      lhs$current_layer$cumulative <- rhs$cumulative
      lhs$current_layer$bounds <- rhs$bounds
      lhs$current_layer$partition <- rhs$partition
      lhs$current_layer$flow <- rhs$flow
      lhs$current_layer$layout <- rhs$layout
      lhs$current_layer$cluster <- rhs$cluster
      lhs$pending_data <- NULL
    },

    coord_x = { lhs <- set_position(lhs, "x", rhs) },
    coord_y = { lhs <- set_position(lhs, "y", rhs) },
    coord_z = { lhs <- set_position(lhs, "z", rhs) },

    # The viewing angle rides on the coordinate space: `{"space":{turn,tilt}}`
    # matches the Rust `CoordSpace::Space(SpaceView)`, while a plain 2-D plot keeps
    # sending `coord = "flat"`.
    coord_space = {
      space_free(lhs, "space")
      lhs$spec$coord <- list(space = list(turn = rhs$turn, tilt = rhs$tilt))
    },

    # Polar carries its one view parameter the same way `space` carries its two:
    # `{"polar":{"start":0}}` matches `CoordSpace::Polar(PolarView)`.
    coord_polar = {
      space_free(lhs, "polar")
      lhs$spec$coord <- list(polar = list(start = rhs$start))
    },

    # Nest carries no view parameter at all, so it crosses as the bare string
    # `"nest"` — the one unit variant left in `CoordSpace`. There is no
    # angle to send because there is nothing underneath to view from an angle: a
    # packing is not a map of the plane.
    coord_nest = {
      space_free(lhs, "nest")
      lhs$spec$coord <- "nest"
    },

    # A globe carries the place its view faces, in `space`'s own two words:
    # `{"globe":{"turn":0,"tilt":0}}` matches `CoordSpace::Globe(GlobeView)`,
    # and a bare `"globe"` is not a legal form.
    coord_globe = {
      space_free(lhs, "globe")
      lhs$spec$coord <- list(globe = list(turn = rhs$turn, tilt = rhs$tilt))
    },

    # A network sends its angles only when they were stated: bare `network()` is
    # the flat form and crosses as `{"network":{}}`. An angle crosses too, and the
    # engine refuses it toward `space()`, where the network's cube is written.
    # The named-empty structure is what makes jsonlite write `{}` rather than `[]`.
    coord_network = {
      space_free(lhs, "network")
      nv <- structure(list(), names = character(0))
      if (!is.null(rhs$turn)) nv$turn <- rhs$turn
      if (!is.null(rhs$tilt)) nv$tilt <- rhs$tilt
      lhs$spec$coord <- list(network = nv)
    },

    # A map carries what the flattening must preserve, the same way `space` and
    # `polar` carry theirs: `{"map":{"preserve":"area"}}` matches
    # `CoordSpace::Map(MapView)`, and a bare `"map"` is not a legal form.
    coord_map = {
      space_free(lhs, "map")
      lhs$spec$coord <- list(map = list(preserve = rhs$preserve))
    },

    color   = { lhs <- set_channel(lhs, "color",   rhs) },
    group   = { lhs <- set_channel(lhs, "group",   rhs) },
    size    = { lhs <- set_channel(lhs, "size",    rhs) },
    shape   = { lhs <- set_channel(lhs, "shape",   rhs) },
    opacity = { lhs <- set_channel(lhs, "opacity", rhs) },
    label   = { lhs <- set_channel(lhs, "label",   rhs) },
    pattern = { lhs <- set_channel(lhs, "pattern", rhs) },
    play    = { lhs <- set_channel(lhs, "play",    rhs) },

    # Plot-scoped, like `palette`: a predicate over rows is a fact about the
    # data, so every layer reading that column answers to it. `I()` keeps a
    # one-name selection an array — `auto_unbox` would otherwise send `"Asia"`
    # where the engine reads a list of names.
    brush = {
      entry <- list(field = rhs$field)
      if (!is.null(rhs$at)) entry$at <- I(rhs$at)
      if (!is.null(rhs$levels)) entry$levels <- I(rhs$levels)
      prior <- if (is.null(lhs$spec$brush)) list() else lhs$spec$brush
      lhs$spec$brush <- c(prior, list(entry))
    },

    # Plot-scoped, like `brush`: the card reads the plot's table. A second
    # `card` adds to the first, in the order written, and `I()` keeps one
    # column an array.
    card = {
      lhs$spec$card <- I(c(as.character(lhs$spec$card), rhs$fields))
    },

    style   = { lhs <- set_style(lhs, rhs$props) },

    # Written after a mark, a palette chooses the colors of the column that layer
    # colors by; before the marks, or after a facet, it is the plot's (ruled
    # 2026-12-12). The engine decides what a palette after a mark that colors by
    # nothing means, since only the resolved layers can say.
    palette = {
      if (writes_to_layer(lhs)) {
        palette_free(lhs$current_layer$palette, lhs$current_layer$mark)
        lhs$current_layer$palette <- rhs$value
      } else {
        palette_free(lhs$spec$palette)
        lhs$spec$palette <- rhs$value
      }
    },

    # Merged rather than replaced, so two `theme()` calls in one sentence
    # accumulate the way two `style()` calls on one mark do. Only the properties
    # actually named are written, which is what keeps "the caller said nothing"
    # distinct from "the caller asked for the default" (`ThemeSpec`, spec §7).
    theme = {
      if (is.null(lhs$spec$theme)) lhs$spec$theme <- list()
      keys <- c("preset", "grid", "ratio", "tick_angle", "font_size",
                "background", "strip", "strip_text", "frame", "axis_label",
                "legend", "sketch", "width", "height", "panel_width",
                "panel_height", "gap")
      theme_free(lhs$spec$theme, rhs, keys, "plot")
      for (key in keys) {
        if (!is.null(rhs[[key]])) lhs$spec$theme[[key]] <- rhs[[key]]
      }
    },

    title   = { text_free("title", lhs$spec$title, rhs$value)
                lhs$spec$title          <- rhs$value },
    subtitle = { text_free("subtitle", lhs$spec$subtitle, rhs$value)
                lhs$spec$subtitle      <- rhs$value },
    caption = { text_free("caption", lhs$spec$caption, rhs$value)
                lhs$spec$caption        <- rhs$value },
    x_label = { text_free("x_label", lhs$spec$x_axis$label, rhs$value)
                lhs$spec$x_axis$label   <- rhs$value },
    y_label = { text_free("y_label", lhs$spec$y_axis$label, rhs$value)
                lhs$spec$y_axis$label   <- rhs$value },
    z_label = { text_free("z_label", lhs$spec$z_axis$label, rhs$value)
                lhs$spec$z_axis$label   <- rhs$value },
    # A legend's name follows the palette's rule: after a mark it names the
    # legend of the column that layer maps (ruled 2026-12-12).
    color_label = , size_label = , shape_label = , pattern_label = ,
    opacity_label = {
      channel <- LEGEND_LABELS[[rhs$type]]
      if (writes_to_layer(lhs)) {
        text_free(rhs$type, lhs$current_layer$legend_labels[[channel]], rhs$value,
                  lhs$current_layer$mark)
        if (is.null(lhs$current_layer$legend_labels)) lhs$current_layer$legend_labels <- list()
        lhs$current_layer$legend_labels[[channel]] <- rhs$value
      } else {
        text_free(rhs$type, lhs$spec$legend_labels[[channel]], rhs$value)
        if (is.null(lhs$spec$legend_labels)) lhs$spec$legend_labels <- list()
        lhs$spec$legend_labels[[channel]] <- rhs$value
      }
    },

    order = {
      order_free(lhs$spec$order, rhs$order_field)
      lhs$spec$order <- list(field = rhs$order_field, descending = rhs$descending)
    },

    facet = stop(
      "gog: `facet()` joins with `|` (panels side by side) or `/` (panels ",
      "stacked), not `+`. Write `plot | facet(", rhs$field, ")` or `plot / facet(",
      rhs$field, ")`.", call. = FALSE
    ),

    # `... + y(b) / facet(g)`: R gave `/` the atom before it (see facet_join).
    # Apply the carried atom first, then the facet — left to right, as written.
    atom_then_facet = {
      lhs <- lhs + rhs$atom
      if (is.null(lhs$spec$facet)) lhs$spec$facet <- list(col = NULL, row = NULL)
      facet_slot_free(lhs, rhs$slot)
      lhs$spec$facet[[rhs$slot]] <- rhs$facet
      if (!is.null(rhs$wrap)) lhs$spec$facet$wrap <- rhs$wrap
      if (!is.null(rhs$within)) lhs$spec$facet$within <- rhs$within
    },

    warning("gog: unknown atom type '", rhs$type, "' \u2014 ignored")
  )

  lhs
}

#' @export
`+.gog_atom` <- `+.gog_spec`

# ---------------------------------------------------------------------------
# Blocks: atoms joined with no table
# ---------------------------------------------------------------------------

# **A block is atoms joined with no table, a value that joins any plot later**
# (ruled 2026-12-21). `house <- theme("bw") + palette("okabe")` is written once
# and added to every figure of a report with `+ house`. A block means the same
# wherever it is joined (Law 6), so it holds only what keeps its meaning in any
# position: the words that describe the whole plot, and layers that start with
# their own mark, whose channels and settings bind that mark wherever it lands.
# A channel, a position or `style()` before the block's first mark is refused:
# joined after a plot's marks it would bind the last of them, and before them,
# every mark. A table and a facet stay out, since the first starts a plot and
# the second splits one. Nothing reaches the engine: a block dissolves into the
# sentence it joins.
BLOCK_WHOLE_PLOT <- c("theme", "palette", "title", "subtitle", "caption",
                      "x_label", "y_label", "z_label", "color_label", "size_label",
                      "shape_label", "pattern_label", "opacity_label",
                      "coord_space", "coord_polar", "coord_nest", "coord_globe",
                      "coord_network", "coord_map", "order", "brush", "card")
BLOCK_MARKS <- c("mark", "layer")
FACET_TYPES <- c("facet", "facet_pair", "atom_then_facet", "facet_then_atom")

block_atoms <- function(x) if (inherits(x, "gog_block")) x$atoms else list(x)

block_join <- function(lhs, rhs) {
  atoms <- c(block_atoms(lhs), block_atoms(rhs))
  marked <- FALSE
  for (i in seq_along(atoms)) {
    a <- atoms[[i]]
    if (a$type %in% FACET_TYPES) {
      stop(block_with_facet(), call. = FALSE)
    }
    if (a$type %in% BLOCK_MARKS) marked <- TRUE
    else if (!marked && !(a$type %in% BLOCK_WHOLE_PLOT)) {
      stop(block_unanchored(a, atoms[-seq_len(i)]), call. = FALSE)
    }
  }
  structure(list(type = "block", atoms = atoms), class = c("gog_block", "gog_atom"))
}

# An atom of a block as it is written: a mark as a word, a channel with its
# column, and every other atom as a call.
block_shown <- function(a) {
  name <- sub("^coord_", "", a$type)
  if (a$type %in% BLOCK_MARKS) atom_shown(a)
  else if (identical(a$type, "style")) "style(\u2026)"
  else if (identical(a$type, "transform")) a$transform
  else if (is.character(a$field) && length(a$field) == 1) paste0(name, "(", a$field, ")")
  else paste0(name, "()")
}

# A channel or a setting with no mark before it in the block, as it is written.
# The example starts with the block's own mark when one follows, so it reads as
# the reader's block: `line + color(continent)`, not one about `point`.
block_unanchored <- function(a, after = list()) {
  written <- block_shown(a)
  marks <- Filter(function(b) b$type %in% BLOCK_MARKS, after)
  lead <- if (length(marks)) atom_shown(marks[[1]]) else "point"
  example <- if (!identical(a$type, "transform")) paste0(lead, " + ", written)
             else if (length(marks) && identical(marks[[1]]$type, "mark"))
               paste0(lead, " * ", written)
             else paste0("point * ", written)
  paste0("gog: `", written, "` comes before any mark in this block, so the block ",
         "cannot say which marks it belongs to: joined after a plot's marks it would ",
         "bind the last of them, and before them, every mark. Start the block with ",
         "its mark, as in `", example, "`, or write `", written, "` into the plot ",
         "itself.")
}

block_with_facet <- function() {
  paste0("gog: a facet splits a whole plot, so it cannot be part of a block. Join ",
         "the block to the plot, then facet it: `data(df) + point + house | ",
         "facet(g)`.")
}

block_with_data <- function() {
  paste0("gog: `data()` starts a plot, so it cannot be part of a block. A block ",
         "joins a plot after its table: `data(df) + point + x(a) + y(b) + house`.")
}

# Joined to a plot, a block is its atoms written there, in order. A palette or a
# legend's name at the head of the block, before its first mark, is the plot's
# wherever the block lands: written after a mark it would choose that layer's
# colors, and alone, the block has no mark for it to follow.
block_splice <- function(gog, block) {
  head <- TRUE
  for (a in block$atoms) {
    if (a$type %in% BLOCK_MARKS) head <- FALSE
    if (head && (identical(a$type, "palette") || a$type %in% names(LEGEND_LABELS))) {
      held <- gog$current_layer
      gog$current_layer <- NULL
      gog <- gog + a
      gog$current_layer <- held
    } else {
      gog <- gog + a
    }
  }
  gog
}

#' @export
print.gog_block <- function(x, ...) {
  shown <- vapply(x$atoms, block_shown, character(1))
  cat("A gog block of ", length(x$atoms), " atoms: ", paste(shown, collapse = ", "),
      ".\nJoin it to a plot to draw it: `data(df) + point + x(a) + y(b) + block`.\n",
      sep = "")
  invisible(x)
}

# The theme properties that describe a *panel*, and so cannot be said about a
# arrangement. The engine holds the same list in `check_page_theme`; this copy
# is what puts the refusal on the line that wrote it.
PANEL_THEME <- c("preset", "grid", "ratio", "tick_angle", "font_size",
                 "background", "strip", "strip_text", "frame", "axis_label",
                 "legend", "sketch", "panel_width", "panel_height")

#' @export
`+.gog_arrangement` <- function(lhs, rhs) {
  # An arrangement is plots arranged, and an atom belongs to one of them — with
  # the one exception whose subject is the figure rather than a panel.
  # `theme(width =, height =)` says how big this arrangement is, which is the
  # same sentence a plot writes about itself. When the plots on an arrangement
  # ask for no size, the arrangement is the one place the figure's size can be
  # written.
  if (inherits(rhs, "gog_atom") && identical(rhs$type, "theme")) {
    named <- PANEL_THEME[vapply(PANEL_THEME, function(k) !is.null(rhs[[k]]), logical(1))]
    if (length(named)) {
      written <- if ("preset" %in% named) {
        paste0("theme(\"", rhs$preset, "\")")
      } else {
        # The value the reader wrote is shown when it is one plain value, so the
        # offered sentence is theirs (ruled 2026-12-13).
        v <- rhs[[named[1]]]
        shown <- if (length(v) == 1L && (is.logical(v) || is.numeric(v) || is.character(v)))
          deparse(v) else ""
        paste0("theme(", named[1], " = ", shown, ")")
      }
      stop("gog: `", written, "` describes a panel, and an arrangement is plots placed ",
           "together rather than a panel of its own. On an arrangement, `theme()` ",
           "states how big the ",
           "figure is and how far apart its plots are \u2014 `theme(width = )`, ",
           "`theme(height = )` and `theme(gap = )` \u2014 and nothing ",
           "else. Write this into the plot it describes, before composing: ",
           "`(plot + ", written, ") | other_plot`.", call. = FALSE)
    }
    if (is.null(lhs$page$theme)) lhs$page$theme <- list()
    theme_free(lhs$page$theme, rhs, c("width", "height", "gap"), "arrangement")
    for (key in c("width", "height", "gap")) {
      if (!is.null(rhs[[key]])) lhs$page$theme[[key]] <- rhs[[key]]
    }
    return(lhs)
  }
  # A plot on the right is placed on the arrangement, not added to it.
  if (inherits(rhs, "gog_spec")) {
    stop("gog: `+` adds atoms to one plot, and the left side is an arrangement of ",
         "them. To place another plot in the arrangement, write ",
         "`arrangement | other_plot` or `arrangement / other_plot`.", call. = FALSE)
  }
  # Everything else belongs one level down. Adding a title to the arrangement as
  # a whole is real and not built — designed, not implemented — and saying so
  # beats R's "non-numeric argument to binary operator". The atom is named as it
  # is written, and so is the example: every atom was shown as `title("...")`,
  # and a mark as `mark()`.
  if (inherits(rhs, "gog_block")) {
    stop("gog: a block holds atoms for one plot, and the left side is an arrangement ",
         "of them. Join it to each plot it describes, before composing: ",
         "`(plot + house) | (other_plot + house)`.", call. = FALSE)
  }
  if (inherits(rhs, "gog_atom")) {
    stop("gog: `", atom_shown(rhs), "` belongs to a plot, and the left side is an ",
         "arrangement of them. Write it into the plot it describes, before composing: ",
         "`(plot + ", atom_example(rhs), ") | other_plot`.", call. = FALSE)
  }
  stop("gog: that belongs to a plot, and the left side is an arrangement of them. ",
       "Write it into the plot it describes, before composing: ",
       "`(plot + title(\"...\")) | other_plot`.", call. = FALSE)
}

# How an atom is named in a message: a mark and a transform are bare words
# (`point`, `mean`), and every other atom is a call (`color()`). A position or a
# space is held as `coord_x` or `coord_polar` and written `x()` or `polar()`.
# A mark with its transforms is held as a `layer`, a word only JavaScript has,
# so it is named the way it was written: `bar * count`.
atom_shown <- function(atom) {
  switch(atom$type,
    mark = atom$mark,
    transform = atom$transform,
    layer = compound_shown(atom),
    paste0(sub("^coord_", "", atom$type), "()"))
}

compound_shown <- function(atom) paste(c(atom$mark, unlist(atom$transforms)), collapse = " * ")

# The atom written into a sentence, for an example: a transform joins a mark,
# a label holds text, and every other atom takes something.
atom_example <- function(atom) {
  if (identical(atom$type, "mark")) return(atom$mark)
  if (identical(atom$type, "layer")) return(compound_shown(atom))
  if (identical(atom$type, "transform")) return(paste0("<mark> * ", atom$transform))
  if (atom$type %in% c("title", "subtitle", "caption", "x_label", "y_label", "z_label",
                       names(LEGEND_LABELS)))
    return(paste0(atom$type, "(\"...\")"))
  paste0(sub("^coord_", "", atom$type), "(...)")
}

# From R 4.3, when the two operands of a binary operator carry *different* S3
# methods, `chooseOpsMethod()` is consulted before R gives up with an
# "Incompatible methods" warning and the internal operator. gog always
# volunteers: an expression mixing a gog object with anything else is gog's
# mistake to explain, and the internal `+` could only ever say "non-numeric
# argument". On R older than 4.3 these are simply never consulted and the
# base behavior stands.
#' @export
chooseOpsMethod.gog_spec <- function(x, y, mx, my, cl, reverse) TRUE

#' @export
chooseOpsMethod.gog_atom <- chooseOpsMethod.gog_spec

# ---------------------------------------------------------------------------
# | and / operators — facet (small multiples)
#
#   plot | facet(cyl)                one panel per category, side by side
#   plot / facet(drv)                one panel per category, stacked
#   plot | facet(cyl) / facet(drv)   crossed into a grid
#
# R evaluates `/` before `|`, so in the last line `facet(cyl) / facet(drv)`
# resolves first — to a *pair* atom — and `|` then assigns the pair's first
# column to its own slot and the second to the other. Read left to right, each
# operator applies to the facet written after it, which is what the eye expects.
#
# All four methods are the same two functions on purpose. When both operands
# of an operator carry a class, S3 uses the method only if the two classes
# resolve to the *identical* function — different functions make R warn
# "Incompatible methods" and fall back to the internal operator, which cannot
# handle lists. Sharing the function object is what keeps `plot | facet(g)`
# dispatching cleanly.
# ---------------------------------------------------------------------------

# ---------------------------------------------------------------------------
# Composition — separate plots in one picture
#
#   plot_a | plot_b        side by side
#   plot_a / plot_b        one above the other
#   top / (main | right)   nested: the marginal plot
#
# Faceting is one plot split by a variable and sharing everything; composition
# is several plots in one picture, each keeping its own coordinate space (spec
# §11). The two wear the same operators and are told apart by the operand
# types, which is what the facet design left room for.
#
# What relates the composed plots is one rule, and the engine owns it: the same
# column on the same axis in two of them, read the same way, is one axis — one
# scale, one panel extent, drawn once (`render::page`). Nothing about it is decided here.
#
# **`/` binds tighter than `|` in R**, so `a | b / c` reads as `a | (b / c)`.
# Parenthesize when the reading matters; the marginal plot above does.
# ---------------------------------------------------------------------------

# A plot or an arrangement — the two things composition takes on either side.
is_figure <- function(x) inherits(x, "gog_spec") || inherits(x, "gog_arrangement")

# A plot that is only its table: `data(t)`, with nothing joined to it yet.
only_a_table <- function(x) {
  inherits(x, "gog_spec") && is.null(x$current_layer) && is.null(x$pending_data) &&
    identical(x$spec, new_spec(x$spec$data))
}

# The wire form of one operand: a finalized spec, or an arrangement's own node.
figure_wire <- function(x) {
  if (inherits(x, "gog_arrangement")) x$page else finalize_spec(x)$spec
}

# The cells this operand contributes to an arrangement running `arrange`.
#
# An arrangement already running that way is *flattened* into it, so `a | b | c`
# is one row of three rather than a row of (a row of two, and one) — the reading
# the eye gives it. An arrangement running the other way stays a cell of its
# own, which is what makes `top / (main | right)` two rows, the second holding
# two plots.
#
# An arrangement that has stated its own size does not flatten either, whichever
# way it runs: flattening keeps the cells and drops the node, and the node is
# where the size was written. `(a | b) + theme(height = 300) | c` means the pair
# is 300 tall, and folding it into a row of three would silently lose that.
figure_cells <- function(x, arrange) {
  if (inherits(x, "gog_arrangement") && identical(x$page$arrange, arrange) &&
      is.null(x$page$theme)) {
    return(x$page$cells)
  }
  list(figure_wire(x))
}

# Two figures' tables, under Law 4's rule: one name, one table. A name the
# author wrote is theirs and cannot be moved, so two different tables under one
# of those is still refused. A generated name is the binding's own and means
# nothing to them, so it gives way instead — which is what keeps an arrangement
# of two anonymous tables legal, the way a plot of two already is.
merge_frames <- function(lhs, rhs, lhs_cells = NULL, rhs_cells = NULL) {
  frames <- lhs$data_frames
  anonymous <- invented(lhs)
  incoming <- invented(rhs)
  for (name in names(rhs$data_frames)) {
    if (name %in% names(frames) &&
        !identical(frames[[name]], rhs$data_frames[[name]])) {
      taken <- union(names(frames), names(rhs$data_frames))
      if (name %in% incoming) {
        fresh <- free_name(taken)
        rhs_cells <- rename_table(rhs_cells, name, fresh)
        frames[[fresh]] <- rhs$data_frames[[name]]
        anonymous <- c(anonymous, fresh)
        next
      }
      if (name %in% anonymous) {
        # The author wrote the incoming one; the binding invented the one already
        # here, so that is the one that moves.
        fresh <- free_name(taken)
        lhs_cells <- rename_table(lhs_cells, name, fresh)
        frames[[fresh]] <- frames[[name]]
        anonymous <- c(setdiff(anonymous, name), fresh)
        frames[[name]] <- rhs$data_frames[[name]]
        next
      }
      stop("gog: two different tables in one arrangement are both called `", name,
           "` \u2014 a layer resolves its bare columns against the nearest table by ",
           "name, so one of these can never be reached. Give them distinct ",
           "names: `data(name = \"...\")`.", call. = FALSE)
    }
    frames[[name]] <- rhs$data_frames[[name]]
    if (name %in% incoming) anonymous <- c(anonymous, name)
  }
  list(frames = frames, anonymous = unique(anonymous),
       lhs_cells = lhs_cells, rhs_cells = rhs_cells)
}

arrangement_compose <- function(lhs, rhs, arrange, op) {
  merged <- merge_frames(lhs, rhs,
                         figure_cells(lhs, arrange), figure_cells(rhs, arrange))
  structure(
    list(
      page = list(arrange = arrange,
                  cells   = c(merged$lhs_cells, merged$rhs_cells)),
      data_frames = merged$frames,
      anonymous   = merged$anonymous
    ),
    class = "gog_arrangement"
  )
}

#' Facet a plot into panel columns, or set a plot beside another.
#'
#' @param e1,e2 The plot written first, and the facet or plot joined to it.
#' @return A faceted `gog_spec`, or a `gog_arrangement` when two plots are composed.
#' @examples
#' p <- data(iris) + point + x(Sepal.Length) + y(Petal.Length)
#' q <- data(iris) + bar * count + x(Species)
#'
#' # Two plots side by side, and one above the other.
#' side <- p | q
#' stacked <- p / q
#'
#' # One plot split into panel columns, and into panel rows.
#' f <- p | facet(Species)
#' g <- p / facet(Species)
#' @name facet-operators
#' @rdname facet-operators
#' @export
`|.gog_spec` <- function(e1, e2) facet_join(e1, e2, "col", "|")

#' @description `|` facets into panel columns and sets plots side by side;
#'   `/` facets into panel rows and sets them one above the other.
#' @rdname facet-operators
#' @export
`/.gog_spec` <- function(e1, e2) facet_join(e1, e2, "row", "/")

#' @export
`|.gog_atom` <- `|.gog_spec`

#' @export
`/.gog_atom` <- `/.gog_spec`

#' @export
`|.gog_arrangement` <- `|.gog_spec`

#' @export
`/.gog_arrangement` <- `/.gog_spec`

#' @export
chooseOpsMethod.gog_arrangement <- chooseOpsMethod.gog_spec

facet_join <- function(lhs, rhs, slot, op) {
  other <- if (slot == "col") "row" else "col"

  # Two plots: composition, not faceting. The operators tell the two apart by
  # what is on their right — a facet split takes an atom, an arrangement takes
  # another plot — which is the door the design left open when `plot | plot`
  # still refused (spec §11).
  if (is_figure(lhs) && is_figure(rhs)) {
    # `(a) / data(t) + bar + x(b)`: `/` groups before `+`, so it joined the
    # second plot's table before `+` could add the rest of that plot. Each atom
    # after it then reached the arrangement and was refused there, as if it
    # belonged to a plot on the left. Said here instead, where the parentheses
    # are missing. Only `/` can arrive this way in R: `+` groups before `|`, so
    # a table alone on the right of `|` was written that way, and the engine's
    # refusal of a plot with no mark says what is missing. Julia groups `|` with
    # `+`, so it checks both.
    if (op == "/" && only_a_table(rhs)) {
      stop("gog: `/` places one plot below another, and the plot below holds ",
           "nothing but its table. `/` groups before `+`, so it joined that table ",
           "before `+` could add the rest of its plot. Put each plot in ",
           "parentheses: `(data(df) + point + ...) / (data(df) + bar + ...)`.",
           call. = FALSE)
    }
    return(arrangement_compose(lhs, rhs, if (slot == "col") "beside" else "below", op))
  }
  # An arrangement can only be composed further. `(a | b) | facet(g)` would be
  # faceting an arrangement, which is a split of something that is not one plot.
  if (inherits(lhs, "gog_arrangement")) {
    stop("gog: `", op, "` faceted an arrangement of plots, and a facet splits *one* plot ",
         "by a column. Facet the plots before composing them: ",
         "`(plot ", op, " facet(g)) ", op, " other_plot`.", call. = FALSE)
  }

  # The operator reached an atom instead of the plot. Two legitimate ways in:
  #
  #   facet(a) / facet(b)   — an inner pair, waiting for its plot; which slot
  #                           each column lands in is decided by the *outer*
  #                           operator when the pair reaches it.
  #   y(b) / facet(a)       — R evaluates `/` before `+`, so in
  #                           `data(df) + point + x(a) + y(b) / facet(g)` the
  #                           operator grabs the atom written just before it,
  #                           not the plot. Carry both forward: `+` applies the
  #                           atom and then the facet — exactly what was
  #                           written, read left to right.
  if (inherits(lhs, "gog_atom")) {
    if (inherits(rhs, "gog_atom") && rhs$type == "facet") {
      if (lhs$type == "facet") {
        return(structure(
          list(type = "facet_pair", first = lhs$field, second = rhs$field,
               wrap = if (is.null(lhs$wrap)) rhs$wrap else lhs$wrap,
               within = if (is.null(lhs$within)) rhs$within else lhs$within),
          class = "gog_atom"
        ))
      }
      if (lhs$type == "facet_pair") {
        stop("gog: a plot crosses at most two facet columns \u2014 one for the ",
             "panel rows, one for the columns.", call. = FALSE)
      }
      # **An atom before `|` was put there by parentheses** (ruled 2026-12-24): `+`
      # groups before `|`, so a sentence without them hands `|` the whole plot. So
      # `(point | facet(g))` is a block holding a facet, and is refused as one. `/`
      # groups before `+`, so `y(b) / facet(g)` is the sentence itself, and draws.
      if (op == "|") stop(block_with_facet(), call. = FALSE)
      return(structure(
        list(type = "atom_then_facet", atom = lhs, facet = rhs$field,
             slot = slot, wrap = rhs$wrap, within = rhs$within),
        class = "gog_atom"
      ))
    }
    # A plot on the right means two plots were being placed, and the operator,
    # which R evaluates before `+`, caught the atom written just before it. The
    # facet advice sent that reader to split a plot they never meant to split.
    # Only `/` groups before `+`, so only `/` says so; an atom before `|` and a
    # plot after it can only have been written that way.
    if (inherits(rhs, "gog_spec") || inherits(rhs, "gog_arrangement")) {
      stop("gog: `", op, "` places one plot ", if (op == "/") "below" else "beside",
           " another, and ", if (op == "/") "it groups before `+`, so ",
           "here it joined `", atom_shown(lhs),
           "` to the plot after it. Put each plot in parentheses: ",
           "`(data(df) + point + ...) ", op, " (data(df) + bar + ...)`.", call. = FALSE)
    }
    stop("gog: `", op, "` facets a *plot* \u2014 build the plot first, then facet ",
         "it: `data(df) + point + x(a) + y(b) ", op, " facet(g)`.",
         call. = FALSE)
  }

  # `gm_ae | facet(g)` — a bare data frame is not a plot; the sentence it
  # opens is missing. (Reachable because chooseOpsMethod hands gog the call.)
  if (!inherits(lhs, "gog_spec")) {
    stop("gog: `", op, "` facets a gog plot, and the left side is not one. ",
         "Start the sentence with `data()`: `data(df) + point + x(a) + y(b) ",
         op, " facet(g)`.", call. = FALSE)
  }
  # The atoms written after the facet ride with it (`+.gog_spec`): the facet
  # first, then each atom, as written.
  if (inherits(rhs, "gog_atom") && identical(rhs$type, "facet_then_atom")) {
    lhs <- facet_join(lhs, rhs$facet, slot, op)
    for (atom in rhs$atoms) lhs <- lhs + atom
    return(lhs)
  }
  if (!inherits(rhs, "gog_atom") ||
      !(rhs$type %in% c("facet", "facet_pair"))) {
    stop("gog: the right side of `", op, "` must be `facet(<column>)`.",
         call. = FALSE)
  }

  if (is.null(lhs$spec$facet)) lhs$spec$facet <- list(col = NULL, row = NULL)
  for (s in if (rhs$type == "facet") slot else c(slot, other)) facet_slot_free(lhs, s)
  if (rhs$type == "facet") {
    lhs$spec$facet[[slot]] <- rhs$field
    # The count rides with the column it was written on. Which *way* the line
    # runs is already settled by the operator that brought us here, so nothing
    # about the slot is recorded twice.
    if (!is.null(rhs$wrap)) lhs$spec$facet$wrap <- rhs$wrap
    if (!is.null(rhs$within)) lhs$spec$facet$within <- rhs$within
  } else {
    # `plot | facet(a) / facet(b)`: the operator's own slot takes the first
    # column written, the other slot the second — left to right, as read.
    lhs$spec$facet[[slot]]  <- rhs$first
    lhs$spec$facet[[other]] <- rhs$second
    # A crossing with a `wrap` on either column is refused by the engine, with
    # the reason. Carried rather than dropped: silently ignoring a binding is
    # what spec §12 forbids, and the refusal is more use than a shrug. The same
    # for `within`, which nests one column and cannot nest a crossing.
    if (!is.null(rhs$wrap)) lhs$spec$facet$wrap <- rhs$wrap
    if (!is.null(rhs$within)) lhs$spec$facet$within <- rhs$within
  }
  lhs
}

# A facet splits the whole plot, so only what describes the whole plot can follow
# it (ruled 2026-12-11). A layer atom written after it bound to the last layer
# alone, or opened a layer of its own, while its place after the facet reads as
# the whole plot's: `point + line * smooth | facet(continent) + play(year)` drew
# with only the line played. So a mark, a table, `style()` or any channel,
# positions included, after a facet is refused, toward the place that says which
# layer it means. A label atom such as `title()`, `palette()`, `theme()`, a space,
# `brush()`, `card()` and `order()` describe the whole plot and stay legal there.
AFTER_FACET_REFUSED <- c("mark", "layer", "coord_x", "coord_y", "coord_z", "color",
                         "group", "size", "shape", "opacity", "label", "pattern",
                         "play", "style")

after_facet_free <- function(lhs, rhs) {
  facet <- lhs$spec$facet
  if (is.null(facet$col) && is.null(facet$row)) return(invisible(TRUE))
  is_table <- inherits(rhs, "gog_spec")
  if (!is_table && !(inherits(rhs, "gog_atom") && rhs$type %in% AFTER_FACET_REFUSED))
    return(invisible(TRUE))
  written <- paste(c(if (!is.null(facet$col)) paste0("| facet(", facet$col, ")"),
                     if (!is.null(facet$row)) paste0("/ facet(", facet$row, ")")),
                   collapse = " ")
  shown <- if (is_table) "data()" else atom_shown(rhs)
  place <- if (is_table) {
    "before the facet, before the mark that reads its table"
  } else if (rhs$type %in% c("mark", "layer")) {
    "before the facet"
  } else {
    "before the facet: after the mark it belongs to, or before the marks to reach every layer"
  }
  stop("gog: `", shown, "` is written after `", written, "`. A facet splits the whole ",
       "plot, so only what describes the whole plot can follow it, such as `title()`, ",
       "`palette()` or `theme()`. Write `", shown, "` ", place, ".", call. = FALSE)
}

# A plot splits once across and once down, so a second facet in a direction
# already split would replace the first. It did, in silence:
# `plot | facet(continent) | facet(era)` kept only `era`. Refused, with the
# crossing that keeps both.
# A plot is drawn in one coordinate space. Each space atom wrote its own and
# replaced whatever was there, so the engine only ever saw the last one written:
# `space() + polar()` drew polar and dropped the cube, `polar() + space() + z(speed)`
# drew the cube, and `map() + polar()` drew polar, all in silence. Restating the
# same space replaces its view, which is how an angle is changed.
coord_kind <- function(coord) {
  if (is.null(coord)) return("flat")
  if (is.character(coord)) return(coord[[1]])
  names(coord)[[1]]
}

space_free <- function(lhs, kind) {
  was <- coord_kind(lhs$spec$coord)
  if (was %in% c("flat", kind)) return(invisible(TRUE))
  stop("gog: this plot is already drawn in `", was, "()`, and `", kind, "()` asks ",
       "for a second space. A plot is drawn in one coordinate space: keep one, or ",
       "draw the plot twice side by side, `(p + ", was, "()) | (p + ", kind, "())`.",
       call. = FALSE)
}

facet_slot_free <- function(lhs, slot) {
  field <- lhs$spec$facet[[slot]]
  if (is.null(field)) return(invisible(TRUE))
  way <- if (slot == "col") "panel columns" else "panel rows"
  op <- if (slot == "col") "|" else "/"
  stop("gog: this plot is already split into ", way, " by `", field, "`, and a ",
       "second `", op, " facet()` would replace it. A plot splits once across and ",
       "once down: cross two columns with `plot | facet(a) / facet(b)`, or split by ",
       "one.", call. = FALSE)
}

# ---------------------------------------------------------------------------
# print — auto-render in RStudio viewer / browser
# ---------------------------------------------------------------------------

#' @export
print.gog_spec <- function(x, ...) {
  render_and_display(x)
  invisible(x)
}

#' @export
print.gog_arrangement <- print.gog_spec

# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------

# A binding is a column plus, optionally, how its numbers become positions.
# `scale = NULL` goes over the wire as JSON null, which is what the Rust
# `Option<ScaleType>` already expected — an unscaled binding is unchanged.
# `limits` is the domain the channel runs over when the data is not the
# authority (spec §10). Two numbers with `NA` for an end the data should decide;
# `na = "null"` in `toJSON` turns that into the engine's `[0, null]` without a
# special case here. `I()` keeps it an array at length two — the same guard the
# data columns need, for the same reason. `legend` is whether the channel's legend
# is drawn, and `axis` whether a position's axis is; `NULL` (sent as `null`) is
# the default for both, which draws it.
channel_def <- function(field, scale = NULL, base = NULL, limits = NULL,
                        tick_count = NULL, speed = NULL, free = NULL, legend = NULL,
                        axis = NULL, decimals = NULL, short = NULL, percent = NULL,
                        reverse = NULL, exponent = NULL, ticks = NULL,
                        values = NULL, outside = NULL, levels = NULL, at = NULL) {
  out <- list(field = field, scale = scale, base = base,
              limits = if (is.null(limits)) NULL else I(limits),
              tick_count = tick_count, speed = speed, free = free, legend = legend,
              axis = axis, decimals = decimals, short = short, percent = percent)
  # `reverse` (0.6.4) is sent only when it is set. An engine older than the
  # binding refuses a key it does not know, so a `null` sent with every binding
  # would stop it drawing anything; left out, the older engine still draws every
  # sentence that does not ask for a reversed axis.
  if (!is.null(reverse)) out$reverse <- reverse
  # `exponent`, the power scale's, by the same rule.
  if (!is.null(exponent)) out$exponent <- exponent
  # `ticks` by the same rule, and kept an array at any length with `I()`.
  if (!is.null(ticks)) out$ticks <- I(ticks)
  # `values`, the glyph or pattern each category takes, by the same rule. It
  # arrives already shaped by `check_values()`: a named list, or an `I()` vector.
  if (!is.null(values)) out$values <- values
  # `outside`, what becomes of a value past `limits`, by the same rule.
  if (!is.null(outside)) out$outside <- outside
  # `levels` and `at`, a scale in classes, by the same rule. One cut is still
  # a list of cuts, so `I()` keeps it an array.
  if (!is.null(levels)) out$levels <- levels
  if (!is.null(at)) out$at <- I(at)
  out
}

# A position binding, scoped by position like every other channel.
#
#   x(gdp) + point + line          -> both layers read `gdp`
#   point + data(notes) + text + x(at)
#                                  -> the text layer reads `at`, the point `gdp`
#
# This is one axis with two column names, never two axes: the scale, the ticks
# and the coordinate space are the plot's throughout, and only which column of
# *this layer's* table supplies the values is local. A layer asking for its own
# scale is the secondary axis spec §18 refuses, and `check_layer_position`
# refuses it here too.
#
# `x`/`y`/`z` were plot-scoped unconditionally until 2026-07-25, which read as a
# rule about axes and was really a rule about names — it made a second `data()`
# unable to say where its rows go, and the annotation sentence in spec §8 could
# not run.
set_position <- function(gog, ch, rhs) {
  cd <- channel_def(rhs$field, rhs$scale, rhs$base, rhs$limits, rhs$tick_count,
                    speed = rhs$speed, free = rhs$free, legend = rhs$legend,
                    axis = rhs$axis, decimals = rhs$decimals,
                    short = rhs$short, percent = rhs$percent,
                    reverse = rhs$reverse, exponent = rhs$exponent,
                    ticks = rhs$ticks, values = rhs$values, outside = rhs$outside,
                    levels = rhs$levels, at = rhs$at)
  if (is.null(gog$current_layer)) {
    channel_free(gog, ch, gog$spec[[ch]], rhs$field)
    gog$spec[[ch]] <- cd                    # written before any mark → the plot's
  } else {
    channel_free(gog, ch, gog$current_layer$encodings[[ch]], rhs$field)
    gog$current_layer$encodings[[ch]] <- cd # written after a mark → that layer's
  }
  gog
}

# Position decides scope, and binding is always forward.
#
#   color(g) + line + point   -> plot-scoped: every layer that can take it
#   line + color(g) + point   -> the line only
#
# This replaces a broadcast that also reached *backwards* over layers already
# committed. That was two bugs in one: it made `point + color(g) + line` and
# `line + point + color(g)` mean different things, and it left no way to scope
# a channel that only one mark accepts — `line + color(country) + point +
# size(population)` put `size` on the line, which has none, and refused to
# render. Reaching forward from the plot level covers the useful case without
# either problem, and matches how x/y/z have always worked.
# Every channel atom carries all eight parameters and forwards them, so the
# engine answers each one where it means nothing, in all four bindings at once.
set_channel <- function(gog, ch, rhs) {
  cd <- channel_def(rhs$field, rhs$scale, rhs$base, rhs$limits, rhs$tick_count,
                    speed = rhs$speed, free = rhs$free, legend = rhs$legend,
                    axis = rhs$axis, decimals = rhs$decimals,
                    short = rhs$short, percent = rhs$percent,
                    reverse = rhs$reverse, exponent = rhs$exponent,
                    ticks = rhs$ticks, values = rhs$values, outside = rhs$outside,
                    levels = rhs$levels, at = rhs$at)
  if (is.null(gog$current_layer)) {
    channel_free(gog, ch, gog$spec$channels[[ch]], rhs$field)
    gog$spec$channels[[ch]] <- cd   # written before any mark → plot-scoped
  } else {
    channel_free(gog, ch, gog$current_layer$encodings[[ch]], rhs$field)
    gog$current_layer$encodings[[ch]] <- cd
  }
  gog
}

# A scope holds one column for each channel, so a second binding of the same
# channel in the same scope would replace the first. It did, in silence, in all
# four bindings: `point + x(population) + x(gdp)` drew `point + x(gdp)`, and
# `x(nosuch) + x(gdp)` drew too, because the dropped column was never checked.
# The engine cannot see this, since the wire carries one binding per channel, so
# each binding refuses where the second is written (spec §12). A layer's own
# column beside the plot's is not a second binding: those are two scopes, and the
# layer reads its own.
channel_free <- function(gog, ch, taken, field) {
  if (is.null(taken)) return(invisible(TRUE))
  stop(channel_twice(ch, taken$field, field,
                     if (is.null(gog$current_layer)) NULL else gog$current_layer$mark),
       call. = FALSE)
}

# What to write instead depends on the channel. A position, `group` or `label`
# can read the other column in a layer of its own; before the marks it is each
# column after its own mark, since a plot-wide binding that every mark overrides
# is refused as unused. A channel with a legend cannot: a legend names one
# column, so a second layer mapping another would be refused next, and the other
# column needs a channel of its own instead.
channel_twice <- function(ch, was, now, mark) {
  other <- if (ch %in% c("color", "size", "shape", "pattern", "opacity")) {
    "show the other column with another channel"
  } else if (ch == "play") {
    NULL
  } else if (is.null(mark)) {
    "write each after the mark that should read it"
  } else {
    "write the other after a second mark"
  }
  way <- if (is.null(other)) "." else paste0(", or ", other, ".")
  if (is.null(mark)) {
    paste0("gog: this plot already maps `", was, "` to `", ch, "` before its marks, ",
           "and a second `", ch, "()` would replace it with `", now, "`. Keep one", way)
  } else {
    paste0("gog: `", mark, "` already maps `", was, "` to `", ch, "`, and a second `",
           ch, "()` would replace it with `", now, "`. A layer maps one column to ",
           "each channel: keep one", way)
  }
}

# Apply constant settings to the nearest preceding mark — and only that one.
#
# Deliberately NOT broadcast, unlike set_channel(). The backward reach above is
# already a known divergence from spec §7b ("channels bind to the nearest
# preceding mark") and makes `point + color(g) + line` mean something different
# from `line + point + color(g)`. A new atom should not inherit an asymmetry
# that is queued for removal — and styling is per-layer decoration by nature:
# `line + point + style(color = "gray")` graying the line as a side effect of
# styling the points would be a surprise, not a convenience.
set_style <- function(gog, props) {
  if (is.null(gog$current_layer)) {
    stop("gog: `style()` has no mark to style. Put it after a mark, ",
         "e.g. `point + style(color = \"tomato\")`.", call. = FALSE)
  }
  if (is.null(gog$current_layer$style)) gog$current_layer$style <- list()
  # A setting written twice for one mark would replace the first value, which it
  # did in silence. Two `style()` calls that set different things still combine.
  for (nm in names(props)) {
    if (!is.null(gog$current_layer$style[[nm]])) {
      stop(setting_twice(gog$current_layer$mark, nm), call. = FALSE)
    }
    gog$current_layer$style[[nm]] <- props[[nm]]
  }
  gog
}

# A plot has one title, one subtitle, one caption and one label for each axis,
# and a second one replaced the first in silence, as a second channel did. The
# book writes each once, in the sentence that draws the plot, and that is also how
# one saved plot is shown under several titles: saved without one, and given each
# where it is drawn.
text_free <- function(kind, was, now, mark = NULL) {
  if (is.null(was)) return(invisible(TRUE))
  stop(text_twice(kind, was, now, mark), call. = FALSE)
}

text_twice <- function(kind, was, now, mark = NULL) {
  what <- switch(kind, title = "title", subtitle = "subtitle", caption = "caption",
                 x_label = "x axis label", y_label = "y axis label",
                 z_label = "z axis label",
                 paste(LEGEND_LABELS[[kind]], "legend label"))
  # After a mark the name is that layer's legend's (ruled 2026-12-12), and a
  # second one there would replace it the same way.
  if (!is.null(mark)) {
    return(paste0("gog: this `", mark, "` already has the ", what, " `", was,
                  "`, and a second `", kind, "()` after it would replace it with `",
                  now, "`. Keep one."))
  }
  paste0("gog: this plot already has the ", what, " `", was, "`, and a second `",
         kind, "()` would replace it with `", now, "`. Keep one. To show one plot ",
         "with a different ", what, " each time, save it without one and add the ",
         what, " where the plot is drawn.")
}

# Does a word written now belong to the open layer? After a mark and before any
# facet: a facet splits the whole plot, so what follows it describes the plot.
writes_to_layer <- function(gog) {
  facet <- gog$spec$facet
  !is.null(gog$current_layer) && is.null(facet$col) && is.null(facet$row)
}

# A plot has one palette and one order, and a second of either replaced the first
# in silence. Two `theme()` calls combine, as two `style()` calls on one mark do,
# but a setting written in both replaced the first value the same way. A plot
# whose two axes both carry categories, a tile plot, could lose an axis this way:
# `order(col) + order(row)` sorted only the rows. Such a plot sorts its second
# axis by the declared order of that column, which `order()` leaves alone, so the
# refusal says so.
palette_free <- function(was, mark = NULL) {
  if (is.null(was)) return(invisible(TRUE))
  # A palette after a mark is that layer's column's (ruled 2026-12-12).
  if (!is.null(mark)) {
    stop("gog: this `", mark, "` already has a palette, and a second `palette()` ",
         "after it would replace it. Keep one. To give several categories their own ",
         "colors, name them all in one `palette()`.", call. = FALSE)
  }
  stop("gog: this plot already has a palette, and a second `palette()` would ",
       "replace it. Keep one. To give several categories their own colors, name them ",
       "all in one `palette()`.", call. = FALSE)
}

order_free <- function(was, now) {
  if (is.null(was)) return(invisible(TRUE))
  stop("gog: this plot is already ordered by `", was$field, "`, and a second ",
       "`order()` would replace it with `", now, "`. A plot takes one `order()`: ",
       "keep one. On a plot with categories on both axes, sort the other axis by ",
       "declaring the order of its column in the table.", call. = FALSE)
}

theme_free <- function(was, rhs, keys, whose) {
  for (key in keys) {
    if (is.null(rhs[[key]]) || is.null(was[[key]])) next
    if (key == "preset") {
      stop("gog: this ", whose, " already has the theme `", was$preset, "`, and a ",
           "second preset would replace it with `", rhs$preset, "`. Keep one.",
           call. = FALSE)
    }
    stop("gog: this ", whose, " already sets `", key, "` in `theme()`, and a ",
         "second `", key, "` would replace it. Keep one.", call. = FALSE)
  }
  invisible(TRUE)
}

setting_twice <- function(mark, name) {
  paste0("gog: `", mark, "` already sets `", name, "` in `style()`, and a second `",
         name, "` would replace it. Keep one.")
}

# Push the last open layer into spec$layers and return the sealed spec.
#
# A table still waiting for its mark is refused here rather than dropped. A later
# `data()` gives its table to the mark written after it, and at the end of the
# sentence there is none, so the plot drew as though the table had never been
# written, and said nothing.
finalize_spec <- function(gog) {
  if (!is.null(gog$pending_data)) {
    name <- gog$pending_data
    stop(trailing_data(if (name %in% invented(gog)) NULL else name), call. = FALSE)
  }
  close_layer(gog)
}

# The last open layer pushed into spec$layers, and nothing refused: what a
# one-line description of the plot reads, which must not stop to object.
close_layer <- function(gog) {
  if (!is.null(gog$current_layer)) {
    gog$spec$layers   <- c(gog$spec$layers, list(gog$current_layer))
    gog$current_layer <- NULL
  }
  gog
}

# Named as the author wrote it, or not at all: a name the binding invented for
# an unnamed table is one they never wrote and would not recognize.
trailing_data <- function(name) {
  said <- if (is.null(name)) "the last `data()`" else paste0("`data(", name, ")`")
  shown <- if (is.null(name)) "..." else name
  paste0("gog: ", said, " ends the sentence, so no mark comes after it to read its ",
         "table. A later `data()` gives its table to the mark written directly after ",
         "it: write that mark next, as in `+ data(", shown, ") + point`, or remove ",
         if (is.null(name)) "that `data()`" else said, ".")
}


# What `data()` says to an argument past `df` and `name`. One of the dataset
# loader's (`package`, `lib.loc`, `list`, `envir`, `verbose`, `overwrite`) means
# the caller wanted `utils::data()`, so the message writes that call out; any
# other is refused with what `data()` takes.
data_extra_arguments <- function(call, extra, no_table) {
  loader <- c("package", "lib.loc", "list", "envir", "verbose", "overwrite")
  given <- names(extra)
  if (is.null(given)) given <- rep("", length(extra))
  if (any(given %in% loader)) {
    written <- paste(deparse(call, width.cutoff = 500L), collapse = " ")
    loading <- paste0("utils::", sub("^\\s*(gog::)?", "", written))
    first <- given[given %in% loader][[1L]]
    return(paste0(
      "gog: `", first, " = ` belongs to `utils::data()`, R's dataset loader, which this ",
      "package's `data()` masks. To ", if (no_table) "list or load datasets" else "load the dataset",
      ", write `", loading, "`.",
      if (!no_table) paste0(
        " Many packages need no loading: once the package is attached, its datasets ",
        "are ready by name, and `data(", paste(deparse(call[[2L]]), collapse = " "),
        ")` starts a plot.")))
  }
  named <- given[nzchar(given)]
  paste0("gog: `data()` takes the table and its `name = `, as in ",
         "`data(gapminder, name = \"countries\")`. Got: ",
         if (length(named)) paste0("`", named, " = `", collapse = ", ")
         else "a third argument with no name", ".")
}
