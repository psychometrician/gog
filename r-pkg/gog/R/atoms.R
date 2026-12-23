# atoms.R — Mark constants and channel-encoding functions
#
# Marks are pre-built singleton objects (consonants in the grammar).
# Channel functions create atoms that bind to the most recent mark.

# ---------------------------------------------------------------------------
# Masked base-R names — one helper, used by every atom that can prove the mistake
# ---------------------------------------------------------------------------
# Twenty-two of this package's exports are also names in the attached base
# packages, and they divide in two. Nine are *objects* (`floor`, `line`, `max`,
# `mean`, `median`, `min`, `step`, `sum`, `text`: mark and transform constants),
# and R skips a non-function binding when it resolves a call, so `mean(x)` still
# reaches `base::mean` and those nine cannot break anything. Thirteen are
# *functions* and do take over: `box`, `contour`, `data`, `density`, `jitter`,
# `layout`, `order`, `palette`, `quantile`, `range`, `smooth`, `stack`, `title`.
#
# For those thirteen the collision costs one thing only — not knowing which
# function answered. So where the argument shape proves the caller meant the
# base one, the refusal names it. A whole column, or a table, arriving where an
# atom wants a single setting is that proof.
masked_hint <- function(value, qualified) {
  if (length(value) > 1L || is.data.frame(value) || is.list(value)) {
    paste0(" Data arrived where one setting belongs, so the call you want is ",
           "probably `", qualified, "()`, the function this atom's name masks.")
  } else {
    ""
  }
}

# ---------------------------------------------------------------------------
# A channel takes a column, never a value — the capture-side check
# ---------------------------------------------------------------------------
# `color("red")` deparses to the five characters `"red"`, quotes included, and
# used to travel to the engine as a column of that name — whose missing-column
# refusal then blamed the reader for what the binding lost. The other three
# bindings refuse a value where a channel wants a column; R's bare names simply
# move the check from an accessor to the capture. Only a *literal* is caught: a
# bare name is a column whatever the workspace holds under it, which is Law 4's
# whole point, and a call (`x(a + b)`) still deparses as written.
column_name <- function(sub, atom, settable = FALSE) {
  # A missing argument: `y(limits = c(0, 60))`. It deparsed to an empty name, which
  # the engine read as naming nothing under `bar * count` and drew, and as a column
  # called nothing everywhere else. The other three bindings cannot write it, so it
  # is refused here, where the fix can still be said: a setting describes the axis
  # of the column it sits beside, so the column is named first (ruled 2026-10-09).
  if (identical(sub, quote(expr = ))) {
    if (atom %in% c("x", "y", "z")) {
      stop("gog: `", atom, "()` names no column. A position maps a column, and its ",
           "settings describe that column's axis, so name the column first: `", atom,
           "(life, limits = c(0, 90))`. Where a transform makes the measure, the name ",
           "is the transform's own, such as `count` or `density`: `", atom,
           "(count, limits = c(0, 60))`. With nothing to set, leave `", atom, "()` out.",
           call. = FALSE)
    }
    stop("gog: `", atom, "()` names no column. It takes a column of the table: `",
         atom, "(<column>)`.", call. = FALSE)
  }
  if (is.character(sub) && length(sub) == 1L && !is.na(sub)) {
    shown <- deparse(sub)
    direction <- if (grepl("^[A-Za-z.][A-Za-z0-9._]*$", sub)) {
      paste0("`", atom, "(", sub, ")` maps the column called `", sub, "`")
    } else {
      paste0("a column's bare name maps it, as in `", atom, "(gdp)`")
    }
    setting <- if (settable) {
      paste0("\n  To fix one value for the whole layer instead \u2014 no ",
             "legend, nothing to decode \u2014 that is a setting: `style(",
             atom, " = ", shown, ")`.")
    } else {
      ""
    }
    stop("gog: `", atom, "(", shown, ")` binds a *value*, and a channel takes ",
         "a *column*: ", direction, ".", setting, call. = FALSE)
  }
  if (is.numeric(sub) || is.logical(sub)) {
    stop("gog: `", atom, "(", deparse(sub), ")` binds a *value*, and a channel ",
         "takes a *column* \u2014 the bare name of one of the table's columns, ",
         "as in `", atom, "(gdp)`.", call. = FALSE)
  }
  # An expression, `x(gdp / 1000)` or `x(log(gdp))`, is a computed channel, which
  # gog does not have. Deparsed, it reached the engine as a column called
  # "gdp/1000" and was refused as a misspelling. Python refuses the arithmetic
  # itself, with this direction.
  if (is.call(sub)) {
    stop("gog: `", atom, "(", paste(deparse(sub), collapse = " "), ")` binds an ",
         "expression, and `", atom, "()` takes a column name \u2014 gog has no ",
         "computed channels. Compute the column in R first and bind the result: ",
         "`df$ratio <- df$a / df$b`, then `", atom, "(ratio)`.", call. = FALSE)
  }
  deparse(sub)
}

# A viewing angle is one finite number of degrees — checked at the line the
# caller wrote, as Julia and JavaScript check it, so `space(turn = "left")` is
# refused here rather than shipped to the wire as a string. The engine checks
# too; a rule implemented in one binding is a rule the other three get wrong.
# The three atoms that take an angle, each with its own call to show. JavaScript
# has carried these examples since it was written and the other three did not,
# which is four copies of one rule drifting rather than four idioms.
DEGREE_EXAMPLES <- c(space = "space(45, 20)", polar = "polar(90)",
                     globe = "globe(178, -18)")

degrees <- function(value, atom, name) {
  if (!is.numeric(value) || length(value) != 1L || !is.finite(value)) {
    stop("gog: `", atom, "(", name, " = )` needs a single number of degrees, e.g. `",
         DEGREE_EXAMPLES[[atom]], "`.", call. = FALSE)
  }
  as.numeric(value)
}

# A label is one string — the check the other three bindings already run, so
# `x_label(42)` is refused where it was typed rather than drawn as text.
text_value <- function(value, atom) {
  if (!is.character(value) || length(value) != 1L || is.na(value)) {
    stop("gog: `", atom, "()` needs a string, e.g. `", atom,
         "(\"Life expectancy\")`.", call. = FALSE)
  }
  value
}

# ---------------------------------------------------------------------------
# Mark atoms — geometric forms
# ---------------------------------------------------------------------------

#' Marks -- the shapes a plot draws
#'
#' A **mark** is the shape a layer draws. Each layer has exactly one, and a plot
#' needs at least one. A mark
#' carries no data of its own: it is combined with **channels** that say which
#' column goes to which part of the picture, and the engine decides every stroke
#' from there.
#'
#' Marks are plain objects rather than functions, so they are written bare in a
#' sentence:
#'
#' `data(table) + point + x(column) + y(column)`
#'
#' A mark and its required positions together are the smallest thing that draws;
#' neither renders alone. Which channels a mark accepts is a property of the mark,
#' and asking for one it cannot carry is refused with a direction rather than
#' silently ignored.
#'
#' @section The marks:
#' \describe{
#'   \item{`point`}{One dot (or another symbol, see [shape()]) per row. How one
#'     measurement changes with another.}
#'   \item{`line`}{Connects rows in **x order**. How one value changed over time.
#'     With a category on `y`, it is read down the page instead, one value per
#'     category.}
#'   \item{`path`}{Connects rows in **data order** rather than x order, so the
#'     path can turn back and cross itself.}
#'   \item{`area`}{Fills the region between the line and the baseline.}
#'   \item{`bar`}{A rectangle from the baseline to the value. How large each
#'     category is. On a [globe()], and in [space()] when `x` or `y` holds
#'     numbers that no transform cuts into cells, it is a spike: a line from the
#'     floor to the value, as wide as `size` sets.}
#'   \item{`step`}{A line of horizontal and vertical pieces: each value stays
#'     level until the next row, then the line goes straight up or down. Along a
#'     category it draws the outline of the bars: each value stays level across
#'     its own category, and the outline starts and ends at 0.}
#'   \item{`interval`}{A segment from a low value to a high one. Needs a pair, so
#'     it is usually written with `range` or `confidence`.}
#'   \item{`ribbon`}{A band between two values across a span.}
#'   \item{`text`}{Draws the string given by `label` at each position. A label is
#'     dark, or white where white is easier to read on what is under it.
#'     `color` and `style(color = )` set another color. Where the data set the
#'     end of an axis, that end moves out to hold a label that would pass the
#'     panel's edge, by up to about a quarter of the panel. A label that the edge
#'     still cuts is named in a message. On a `map()` or a `globe()`, `group()`
#'     writes one label in each region of a boundary, such as each country.}
#'   \item{`rule`}{A reference line across the panel -- the threshold everything
#'     else is compared against. Joined to a statistic that gives one value
#'     (`mean`, `median`, `sum`, `max`, `min`, `quantile` or `count`), it marks
#'     that value for each group: beside a category, as a short line across the
#'     category's slot, and with one number alone, as one line across the
#'     panel.}
#'   \item{`zone`}{Shades a rectangular region of the panel. Its sides come
#'     from `bounds`, from a cut such as `zone * bin`, or from the axes: a
#'     category, a date, or a number whose values are evenly spaced, as a
#'     measured grid's are, each give a cell. So
#'     `zone + x(east) + y(north) + color(elevation)` draws one cell per row of a
#'     grid.}
#'   \item{`surface`}{A sheet over a grid of samples, for three-dimensional data.
#'     On a [globe()] it draws only `surface * density(levels = 6)`, the bands
#'     of a density raised along the radius.}
#'   \item{`edge`}{One stroke for each row of a table of links, between the two
#'     things the row names. It takes no `x` or `y`: `layout()` places each
#'     thing once, and the edges are drawn inside `network()`. Two rows that
#'     join the same two things are drawn apart, as curves;
#'     `style(two_way = "parallel")` draws them as straight strokes side by side.}
#' }
#'
#' `box` is a mark too, but takes an argument, so it is documented separately.
#'
#' @format Each is a `gog_atom` object, used bare rather than called.
#' @seealso [box()] for the box-and-whisker mark; [x()] and [y()] for positions;
#'   [style()] for settings that do not vary with the data.
#' @examples
#' # A mark plus its positions is the smallest sentence that draws.
#' p <- data(pressure) + point + x(temperature) + y(pressure)
#'
#' # The same data, a different shape: one atom is all that changes.
#' q <- data(pressure) + line + x(temperature) + y(pressure)
#'
#' # A grid of heights measured every 10 m: one cell per row.
#' heights <- expand.grid(east = c(10, 20, 30), north = c(10, 20))
#' heights$height <- c(5, 7, 6, 8, 9, 7)
#' r <- data(heights) + zone + x(east) + y(north) + color(height)
#'
#' # The points of each dose, and a short line at each dose's mean.
#' trial <- data.frame(dose = rep(c("low", "high"), each = 3),
#'                     growth = c(4.2, 5.0, 4.6, 7.1, 6.5, 6.9))
#' s <- data(trial) + x(dose) + y(growth) + point + rule * mean
#'
#' @return A `gog_atom`: a mark. Add it to a plot with `+`, or join a transform to it with `*`.
#' @name marks
NULL

#' @rdname marks
#' @export
point <- structure(list(type = "mark", mark = "point"), class = "gog_atom")

#' @rdname marks
#' @export
line  <- structure(list(type = "mark", mark = "line"),  class = "gog_atom")

# `path` is `line`'s twin, parting from it on one question: which order the
# vertices are visited in.  A line sorts by x, because it draws a function -- one
# y per x, read along a domain.  A path visits row 1, then row 2, and may double
# back, cross itself, or return where it started: the connected scatterplot, a
# trajectory over time, a route.  Two consequences.  Its two axes are the same
# kind of thing (two positions, neither a domain), so unlike `line` it takes
# either type on both.  And it takes almost no transform: a statistic replaces the
# rows, and the row order a path is does not survive that -- `path * mean` is
# refused toward `line`.
#
# The one exception is `density`, and it is an exception to that sentence rather
# than to the rule.  A path has no measure axis, so `density` on it cuts *both*
# axes (the rule that makes `zone * bin` a heatmap), and a field's iso-lines are
# not one summary per key -- they are vertices in the order they were traced, which
# is exactly what a path draws.  `path * density + x(a) + y(b)` is the contour
# plot; `density(levels = )` says how many.
#
# It is also the only mark that can carry `style(arrow = )`, because only a path
# has a direction: a line's last vertex is wherever the domain ends.
#' @rdname marks
#' @export
path  <- structure(list(type = "mark", mark = "path"),  class = "gog_atom")

# `rule` is placed by *one* position and spans the other axis, which the panel
# supplies -- the reference line at a threshold, and the rug tick at each
# observation.  One mark rather than ggplot2's three (`vline`/`hline`/`abline`),
# because a vertical and a horizontal reference line differ only in which axis
# carries the position, and the grammar reads that off the bindings the way it
# reads a bar's orientation.  One mark rather than two (rule + rug), because a
# rug tick is the same geometry reaching a shorter way: `style(reach = "edge")`,
# or `"far_edge"` for the rug on the other side, along the top or up the right.
#
# Its position is a *column*, never a bare number, which is the rule the whole
# grammar keeps -- and it pays: one table of thresholds draws every line at once.
# Which axis it lands on is read off which of the plot's two position columns the
# rule's own table holds, so a table with both (the plot's own data) is refused
# with direction rather than guessed at.
#
# It takes the statistics that give one value per group (ruled 2026-12-21):
# `rule * mean + x(dose) + y(growth)` is a short line at each dose's mean, as
# wide as a bar there, and `rule * mean + y(life)` alone is one line across the
# panel at the mean of every row.  `dodge` sets a split's lines side by side.
#' @rdname marks
#' @export
rule  <- structure(list(type = "mark", mark = "rule"),  class = "gog_atom")

# `zone` shades a rectangle -- `rule`'s sibling one dimension up.  Where a rule
# takes one position and spans the axis it does not name, a zone takes a *pair*
# and spans the axis it is not given a pair for; give it both pairs and it is a
# box.  Its sides ride `bounds`: `zone * bounds(lo, hi)` is a band across the
# panel, `zone * bounds(start = a, end = b)` a band up it, all four a box.
#
# A rectangle bounded on both axes already draws as `ribbon * bounds` over a
# two-row table.  What only a zone does is **reach the panel** on the axis you do
# not bound -- a ribbon stops at the numbers it was given, and padding them
# outward widens the axis instead, changing the plot in order to decorate it.
#
# One row is one rectangle, so one table of recessions draws every band at once --
# `rule`'s payoff for taking columns rather than numbers.
#
# It takes two other transforms, and they are the same question answered the other
# way: `bounds` *names* the sides, `bin` and `density` *cut* them.  `zone * bin +
# x(a) + y(b)` cuts both axes into cells and colors each by how many rows fell in
# it, which is the heatmap; `zone * density` estimates a value at each cell instead
# of counting, and `zone * density(levels = 6)` fills the bands between six contours
# of that estimate -- whose edges are the curves `path * density(levels = 6)` draws.
# A cell is a zone rather than a second bar-like mark because a bar's identity is a
# length from a baseline and a cell measures nothing by length: its measure is
# `color`, its extent its slot on each axis.  Rectangularity was never this mark's
# identity either -- a band is bounded by a curve, and `zone` is the region mark.
#' @rdname marks
#' @export
zone  <- structure(list(type = "mark", mark = "zone"),  class = "gog_atom")

# A filled region between the data and a baseline at zero.  Both axes measure,
# so there is no orientation question and no categorical form -- an area always
# fills downward to its baseline.
#' @rdname marks
#' @export
area  <- structure(list(type = "mark", mark = "area"),  class = "gog_atom")

#' @rdname marks
#' @export
bar   <- structure(list(type = "mark", mark = "bar"),   class = "gog_atom")

# `step` is the line family's staircase: it holds each value until it changes,
# then jumps.  `step * bin` draws a histogram as a silhouette outline; `step + x
# + y` draws a step function (a CDF, a survival curve, a rate that steps on the
# day it changed).  Along a category it outlines the bars.  Same channels as `line`.
#' @rdname marks
#' @export
step  <- structure(list(type = "mark", mark = "step"),  class = "gog_atom")

# `interval` spans from a low value to a high one at each x -- the error-bar /
# range whisker.  Unlike `bar` (baseline to value) it floats between two extents,
# so it needs a range transform to supply them: its minimum syllable is
# `interval * range`.  Without one the engine refuses with direction.
#' @rdname marks
#' @export
interval <- structure(list(type = "mark", mark = "interval"), class = "gog_atom")

# `box` draws the box-and-whisker of y's distribution within each x group -- a box
# from the lower quartile to the upper, a line at the median, whiskers to the data,
# and (by default) the extreme points beyond 1.5*IQR drawn as outliers.  Unlike
# `interval` (which needs a range transform), `box` carries its own summary:
# `box + x(group) + y(value)` is its whole minimum syllable, no `*`.
#
# `box` is a *function* so it can take its one knob -- the whisker rule -- the way
# `bin`/`confidence` take theirs.  Called bare (`box + x + y`) the `+` operator
# invokes it with the default, so bare `box` and `box(whiskers = "range")` reach
# the same code path.  Masks `graphics::box` (a frame around a base plot); load gog
# after graphics -- the default -- so its name wins, or qualify `gog::box`.
#
# Being a function costs it one thing the other marks have, and the class below
# gives it back. `*` dispatches on a class, and a bare function has none, so with
# a function on *both* sides -- `box * jitter`, since most transforms are
# functions for the reason `box` is -- R never reached gog's operator and ran its
# own arithmetic instead: "non-numeric argument to binary operator", where the
# other three bindings refuse with the collision modifier that fits. The class
# shares `*.gog_atom` (see `*.gog_callable`), so the sentence reaches the engine.
#' Box-and-whisker mark.
#'
#' @param whiskers  `"tukey"` (default) runs the whiskers to the most extreme
#'   value no more than 1.5 times the interquartile range beyond the box, and
#'   draws the values past that as outliers -- the standard box plot.
#'   `"range"` runs them to the true minimum and maximum with no outliers (the
#'   plain five-number summary).
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # One box for each species: the median, the quartiles and the whiskers.
#' b <- data(iris) + box + x(Species) + y(Sepal.Length)
#'
#' # Whiskers that reach the smallest and the largest value.
#' r <- data(iris) + box(whiskers = "range") + x(Species) + y(Sepal.Length)
#' @export
box <- structure(function(whiskers = NULL) {
  if (!is.null(whiskers) && (!is.character(whiskers) || length(whiskers) != 1 ||
                             !whiskers %in% c("tukey", "range"))) {
    stop("gog: `box(whiskers = )` is either \"tukey\" (the default \u2014 whiskers to ",
         "1.5*IQR, points beyond drawn as outliers) or \"range\" (whiskers to the ",
         "true min and max, no outliers).", call. = FALSE)
  }
  structure(
    list(type = "mark", mark = "box",
         box = if (is.null(whiskers)) NULL else list(whiskers = whiskers)),
    class = "gog_atom"
  )
}, class = c("gog_callable", "function"))

# `ribbon` draws a filled band from a low boundary to a high one across x -- the
# confidence / spread band.  It is `area`'s fill (one region, no stroke, `opacity`
# a setting, `color` splits it) fed by `interval`'s machinery: it floats between
# two extents a range transform supplies, so its minimum syllable is `ribbon *
# range` (or `ribbon * confidence`).  Without one the engine refuses with
# direction, exactly as `interval` does.  x stays continuous -- a band has no gap
# to fill between categories.
#' @rdname marks
#' @export
ribbon <- structure(list(type = "mark", mark = "ribbon"), class = "gog_atom")

# `text` draws a string at each (x, y) -- a glyph mark whose glyph is the value
# of the `label` column, `point`'s sibling.  Its minimum syllable includes
# `label`: without it there is nothing to draw and the engine refuses with
# direction.  Masks base R's `graphics::text` (as gog already masks `data`,
# `range`, `order`); load gog after graphics -- the default -- so its name wins
# inside a spec, or qualify `gog::text`.
#' @rdname marks
#' @export
text  <- structure(list(type = "mark", mark = "text"),  class = "gog_atom")

# `surface` is a sheet through the samples, drawn in the cube, and on a globe only
# as the raised bands of a density.  Its rows are *nodes*: the grid the two position columns describe is
# recovered rather than declared, and a face is drawn wherever all four corners of
# a cell are there.  So the table it wants is one row per (x, y) crossing -- the
# shape `expand.grid()` makes -- and a scatter is refused with direction rather
# than drawn as an empty panel.
#
# Three positions, all required and all numeric.  Required because a sheet with no
# height is not a surface, which also means it needs no `space()`: binding `z` is
# what puts a plot in the cube.  Numeric because a face asserts every value
# *between* two nodes, and between two categories there is nothing to assert --
# where a 3-D `bar` may stand in a categorical slot, because a column claims
# nothing about the space between cells.  For a mesh over categories that is the
# mark: `bar * bin + x(a) + y(b) + space()`.
#
# It takes one transform, `density`, and that makes it the third geometry of one
# field: `zone * density` paints it as cells, `path * density` traces its contours,
# `surface * density` raises it -- with the estimate becoming the height, so
# `surface * density + x(a) + y(b) + space()` needs no `z()`.  `bin` is refused,
# because it leaves empty cells out and a sheet cannot span a gap it cannot see.
#
# `style(border_color = )` draws the mesh lines over the sheet, and a measured
# `color` ramps it face by face -- which a `zone` can do and an `area` cannot,
# a face being small enough to hold one value where a region would need a gradient.
#' @rdname marks
#' @export
surface <- structure(list(type = "mark", mark = "surface"), class = "gog_atom")

# The stroke whose two endpoints the layout supplies -- one row is one edge of a
# graph.  It parts from every other stroke on where its ends come from: a `path`
# chains consecutive rows, an `interval` spans one axis from one slot, and this
# mark reads two computed points per row.  No positions bind to it; its minimum
# syllable is `edge * layout(from, to)` inside `network()`, and like `surface`
# it does not draw flat -- a stroke whose ends mean nothing on data axes has
# nowhere to stand outside the space that abolishes them.
#
# `color` maps per row over any column the edge table carries, `opacity` maps a
# number -- fading by weight is how a dense network stays legible -- and
# `style(size = )` sets the stroke width for the layer.
#' @rdname marks
#' @export
edge <- structure(list(type = "mark", mark = "edge"), class = "gog_atom")

# ---------------------------------------------------------------------------
# Transform atoms — statistical and spatial derivations
# Used with the * operator:  bar * bin,  line * smooth, etc.
# ---------------------------------------------------------------------------

# `bin` is the one transform that takes a parameter, so unlike its bare siblings
# it is a *function*. Called bare (`bar * bin`) it still works: `*.gog_atom`
# calls an un-called transform function with its defaults. Positional arg is the
# bin *count* (the common intent); a width is said out loud, `bin(width = 5)`.
#
# How many dimensions it cuts is read off the *mark*, not asked for: `bar * bin`
# cuts the one axis a bar leaves free, `zone * bin` cuts both, because a zone has
# no measure axis and needs an extent on each.  Same transform, same parameters.
#
# `tiling` is the mesh: how the plane is partitioned, not how a cell is painted.
# It belongs to `bin` rather than to the mark because a different mesh puts
# different rows in different cells, so it changes the counts (spec §5).  It
# means nothing to a one-dimensional bin, whose cells are intervals, and the
# engine refuses it there naming `zone`.
#
# `...` exists only to refuse: without it an unknown argument gets R's "unused
# argument", which says nothing about what gog does take.
#' Bin a continuous variable into equal-width buckets (the histogram transform).
#'
#' Each bar counts the rows in its bin. With `density` after it, each bar is
#' its bin's count divided by the number of rows and the bin's width, so the
#' bars have an area of 1 and a `line * density` curve draws on the same axis.
#'
#' @param bins  Number of bins — one positive whole number. Positional: `bin(30)`.
#' @param width Bin width in the data's own units, e.g. `bin(width = 5)`.
#'   Mutually exclusive with `bins`.
#' @param tiling How the plane is partitioned when both axes are cut:
#'   `"rect"` (the default) or `"hex"`. Two-dimensional bins only —
#'   `zone * bin(tiling = "hex")`. In the cube, where `bar * bin` cuts the
#'   floor, only `"rect"` is drawn.
#' @param ...   Not used. Any argument here is refused with direction.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # A histogram: each bar counts the rows that fall in its bin.
#' h <- data(faithful) + bar * bin + x(eruptions)
#'
#' # Twenty bins, or bins a quarter of a minute wide.
#' h20 <- data(faithful) + bar * bin(20) + x(eruptions)
#' hw <- data(faithful) + bar * bin(width = 0.25) + x(eruptions)
#'
#' # The histogram drawn as a density: the bars have an area of 1.
#' hd <- data(faithful) + bar * bin * density + x(eruptions)
#' @export
bin <- function(bins = NULL, width = NULL, tiling = NULL, ...) {
  dots <- list(...)
  if (length(dots)) {
    nm <- names(dots)
    nm <- if (is.null(nm)) rep("", length(dots)) else nm
    stop("gog: `bin()` takes `bins`, `width` or `tiling` \u2014 `bin(30)` for a bin ",
         "count, `bin(width = 5)` for a bin width, `bin(tiling = \"hex\")` for a ",
         "hexagonal mesh. Got: `",
         paste(ifelse(nzchar(nm), nm, "<unnamed>"), collapse = "`, `"), "`.",
         call. = FALSE)
  }
  if (!is.null(tiling)) {
    if (!is.character(tiling) || length(tiling) != 1L || is.na(tiling)) {
      stop("gog: `bin(tiling = )` needs one name, `\"rect\"` or `\"hex\"`.",
           call. = FALSE)
    }
  }
  if (!is.null(bins) && !is.null(width)) {
    stop("gog: `bin()` takes either `bins` or `width`, not both. ",
         "Write `bin(30)` for a bin count or `bin(width = 5)` for a bin width.",
         call. = FALSE)
  }
  if (!is.null(bins)) {
    if (!is_whole(bins) || bins < 1) {
      stop("gog: `bin(bins = )` needs one positive whole number, e.g. `bin(30)`.",
           call. = FALSE)
    }
    bins <- as_count(bins)
  }
  if (!is.null(width)) {
    if (!is.numeric(width) || length(width) != 1L || is.na(width) || width <= 0) {
      stop("gog: `bin(width = )` needs one positive number, e.g. `bin(width = 5)`.",
           call. = FALSE)
    }
    width <- as.numeric(width)
  }
  structure(
    list(type = "transform", transform = "bin", bins = bins, width = width,
         tiling = tiling),
    class = "gog_atom"
  )
}

#' Transforms -- statistics computed before the mark is drawn
#'
#' A **transform** replaces the rows with a summary of them, and the mark then
#' draws that summary. It is joined to a mark with `*`, which reads as
#' derivation: `bar * count` is a bar of counts, and a histogram is built that
#' way, from a mark and a transform, not chosen from a list of chart types.
#'
#' The same transform behaves identically on every mark it is legal on. Keep the
#' statistic and change the shape and the same numbers draw a line, an area or a
#' step -- that is the point of separating the two.
#'
#' @section The transforms:
#' \describe{
#'   \item{`count`}{The number of rows for each value of the position, such as
#'     `x(cyl)`.}
#'   \item{`proportion`}{Each group's share of the total, rather than its count.}
#'   \item{`sum`, `mean`, `median`, `max`, `min`}{The aggregate of the measure
#'     within each group.}
#' }
#'
#' Transforms that take an argument are documented on their own pages:
#' [bin()], [density()], [smooth()], [straight()], [quantile()], [range()],
#' [deviation()],
#' [confidence()], [smooth_band()], [straight_band()], [bounds()],
#' [partition()], [cumulative()], [flow()], [layout()] and [cluster()].
#' [stack()], [dodge] and [jitter()] are a different kind of atom -- they resolve
#' the *overlap* of marks rather than computing a statistic. [repel()], which
#' moves text labels apart, has its own page too.
#'
#' @format Each is a `gog_atom` object, used bare rather than called.
#' @seealso [marks] for the shapes these are drawn with; [stack()] for resolving
#'   overlap.
#' @examples
#' # A bar of counts for each number of cylinders: derived, not a chart type.
#' h <- data(mtcars) + bar * count + x(cyl)
#'
#' # The same statistic, a different shape.
#' l <- data(mtcars) + line * count + x(cyl)
#'
#' # An aggregate of a measure within each group.
#' m <- data(mtcars) + bar * mean + x(cyl) + y(mpg)
#'
#' @return A `gog_atom` joined to a mark with `*`.
#' @name transforms
NULL

# One whole number, written as R holds it: `is.na()` alone lets `Inf` through, and
# `as.integer()` turns a count past 2,147,483,647 into `NA` with only a warning, so
# `bin(1e20)` used to draw the default histogram. A count too large for an integer
# is sent as the number it is, and the engine refuses it against its own ceiling,
# naming the most it takes.
is_whole <- function(value) {
  is.numeric(value) && length(value) == 1L && is.finite(value) && value == round(value)
}
as_count <- function(value) {
  if (abs(value) <= .Machine$integer.max) as.integer(value) else as.numeric(value)
}

# A count of places, checked here only for *shape*: one whole number, at least one.
# How many each reading takes is the engine's question (`legality::check_places`),
# so a count out of range gets one message, naming its reading's default, in all
# four bindings rather than four.
places_arg <- function(places, what) {
  if (is.null(places)) return(NULL)
  if (!is_whole(places) || places < 1) {
    stop("gog: `", what, "(places = )` needs one positive whole number, ",
         "e.g. `", what, "(places = 200)`.", call. = FALSE)
  }
  as_count(places)
}

# A span, checked here only for *shape*: one finite number. Whether it is a share
# of the rows, above 0 and at most 1, and whether it leaves each local fit enough
# rows, is the engine's question (`legality::check_span`), so a span out of range
# gets one message in all four bindings rather than four.
span_arg <- function(span, what) {
  if (is.null(span)) return(NULL)
  if (!is.numeric(span) || length(span) != 1L || !is.finite(span)) {
    stop("gog: `", what, "(span = )` needs one number above 0 and at most 1, ",
         "e.g. `", what, "(span = 0.5)`.", call. = FALSE)
  }
  as.numeric(span)
}

# `smooth` and `straight` take their arguments by name: `smooth(200)` would read
# as a span, a degree or a count of places. Anything unnamed is refused here with
# the spellings that work, and a vector names the function this atom masks
# (`stats::smooth`, Tukey's running medians). `straight` has no span, since its
# line reads every row, and a span written on it is refused with the transform
# that takes one.
fit_dots <- function(what, n, first, masks = NULL, names = NULL) {
  if (n == 0L) return(invisible())
  if ("span" %in% names) {
    stop("gog: `", what, "(span = )` has no span to set: `", what, "` fits one ",
         "straight line through every row. `span` belongs to the LOESS curve, ",
         "`line * smooth(span = 0.5)`.", call. = FALSE)
  }
  spans <- if (identical(what, "smooth")) {
    paste0("`smooth(span = 0.5)` sets the share of the rows each local fit reads, and ")
  } else ""
  stop("gog: `", what, "()` takes its arguments by name: ", spans, "`", what,
       "(places = 200)` sets how many places the fitted line is computed at. ",
       "Used bare, `line * ", what, "`, it computes 100",
       if (identical(what, "smooth")) " at a span of 0.75." else ".",
       if (!is.null(masks)) masked_hint(first, masks) else "", call. = FALSE)
}

# Like `density`, `smooth` carries a parameter, so it is a *function*, and called
# bare (`line * smooth`) `*.gog_atom` calls it with its defaults: 100 places.
#' A fitted trend through the points (a LOESS curve).
#'
#' `smooth` draws a fitted trend through the points rather than the points
#' themselves: a local regression, which may bend. It is computed at evenly
#' spaced places from the smallest `x` to the largest, and the mark draws it
#' there: a `line` joins the places, a `point` puts a dot at each. `smooth_band`
#' is the band around it, and `straight` the straight line.
#'
#' A curve needs three rows in each group, and three different values of `x`.
#' With two, such as a survey's two years, use `line * straight`.
#'
#' @param ...    Not used. An unnamed argument is refused with direction, since
#'   `span` and `places` are said by name.
#' @param places How many evenly spaced places the line is computed at, one
#'   whole number from 2 to 4096; 100 when not given. More places draw a smoother
#'   line and a larger file. Fewer show where the line was computed:
#'   `point * smooth(places = 10)` draws ten dots.
#' @param span   The share of the rows each local fit reads, one number above 0
#'   and at most 1; 0.75 when not given. A smaller span follows the rows more
#'   closely, and a larger one draws a smoother curve: `smooth(span = 0.3)`. Each
#'   local fit needs at least three rows and more than one value of `x`, so a
#'   span too small for that is refused, and the message names the smallest that
#'   works.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # The trend through the points.
#' p <- data(faithful) + x(eruptions) + y(waiting) + point + line * smooth
#'
#' # A curve that follows the points more closely.
#' q <- data(faithful) + x(eruptions) + y(waiting) + point + line * smooth(span = 0.3)
#'
#' # The same trend, computed at ten places and drawn as dots.
#' r <- data(faithful) + x(eruptions) + y(waiting) + point * smooth(places = 10)
#' @export
smooth <- function(..., places = NULL, span = NULL) {
  fit_dots("smooth", ...length(), if (...length()) tryCatch(..1, error = function(e) NULL),
           "stats::smooth")
  structure(
    list(type = "transform", transform = "smooth", places = places_arg(places, "smooth"),
         span = span_arg(span, "smooth")),
    class = "gog_atom"
  )
}

#' The least-squares line through the points.
#'
#' `straight` is the least-squares line of `y` on `x`: a straight fit, where
#' `smooth` may bend. It is computed at evenly spaced places from the smallest
#' `x` to the largest, the same places `smooth` uses, so the two can be drawn
#' together. It is refused on a log `y` axis, where the line would be drawn as a
#' curve. `straight_band` is the band around it.
#'
#' @param ...    Not used. An unnamed argument is refused with direction, since
#'   `places` is said by name.
#' @param places How many evenly spaced places the line is computed at, one
#'   whole number from 2 to 4096; 100 when not given. A `line` looks the same at
#'   any count, since the places lie on one straight line; the count shows where
#'   each place is drawn as a glyph, as in `point * straight(places = 10)`.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # The least-squares line through the points.
#' p <- data(faithful) + x(eruptions) + y(waiting) + point + line * straight
#'
#' # Ten places on the line, drawn as dots.
#' q <- data(faithful) + x(eruptions) + y(waiting) + point * straight(places = 10)
#' @export
straight <- function(..., places = NULL) {
  fit_dots("straight", ...length(), NULL, names = names(list(...)))
  structure(
    list(type = "transform", transform = "straight", places = places_arg(places, "straight")),
    class = "gog_atom"
  )
}

#' @rdname transforms
#' @export
count   <- structure(list(type = "transform", transform = "count"),   class = "gog_atom")

# Like `bin`, `density` carries a parameter, so it is a *function*. Called bare
# (`line * density`) it still works: `*.gog_atom` calls the un-called transform
# function with its defaults → Silverman's automatic bandwidth. Positional arg is
# the *adjust* multiplier (the common intent — "twice as smooth"); an absolute
# bandwidth is said out loud, `density(bandwidth = 5)`.
#' Estimate the smooth probability density of a continuous variable (a kernel
#' density estimate).
#'
#' With a number on both positions it is a field over the plane: `path * density`
#' traces its contour lines, `zone * density(levels = 8)` fills the bands between
#' them, and `surface * density` raises it in the cube. Those lines show where the
#' rows are crowded. For a value the rows measure on a grid, such as a height, use
#' [contour()]. The levels take their colors from a ramp, with a key, and
#' `style(color = "black")` draws every line in that one color, with no key.
#' A category on `color()` estimates the field once for each category, and each
#' category's lines and bands take its color, every band see-through;
#' `group()` splits the rows the same way and keeps the levels' colors.
#'
#' After `bin`, `density` reads the bins instead of a smooth window: each bin's
#' height is its count divided by the number of rows and the bin's width. The
#' bars then have an area of 1, the histogram drawn as a density, and a
#' `line * density` curve draws on the same axis. With `color()`, each group's
#' bars have an area of 1, as each group's curve does. The settings below shape
#' the smooth curve, so gog refuses them after `bin`; give `bin` a width or a
#' number of bins instead.
#'
#' On a `map()` or a `globe()`, the two positions are a place on the earth, so a
#' two-dimensional density is estimated over distance along the earth's surface,
#' in rows per square degree of the earth. On both, `zone * bin * density`
#' divides each cell's count by the cell's area on the earth.
#'
#' @param adjust    Multiplier on the automatically-chosen bandwidth: `density(2)`
#'   doubles the bandwidth, so the curve is smoother; `density(0.5)` halves it.
#'   Positional: `density(2)`.
#' @param bandwidth Absolute bandwidth in the data's own units, e.g.
#'   `density(bandwidth = 5)`. Mutually exclusive with `adjust`. On a
#'   two-dimensional density, such as `zone * density`, the two axes measure
#'   different things, so one width cannot fit both. gog refuses it there and
#'   points you to `adjust`.
#' @param levels    How many levels to cut a two-dimensional density into:
#'   `path * density(levels = 8)` traces their boundaries,
#'   `zone * density(levels = 8)` fills between them, and
#'   `surface * density(levels = 8)` raises each band to the lower of its two
#'   levels, in the cube or on a [globe()]. Refused on a density *curve*, which is
#'   one line with nothing to cut into.
#' @param compare   What a **violin**'s width means from one slot to the next:
#'   `"count"` (the default) scales each violin by its group's row count, so a thin
#'   violin is a small group and the widths mean one thing across the panel;
#'   `"shape"` draws every violin to the same area, comparing shapes and nothing
#'   else. Meaningful only in a violin
#'   (`ribbon * density + x(<category>) + y(<measure>)`), and refused on a curve
#'   and on a two-dimensional density, which have no slots to compare.
#' @param reach     How far each violin reaches from its category's line,
#'   measured in slots (the space one category takes on its axis). The default,
#'   `0.4`, keeps each shape inside its slot, leaving a gap as bars do. Above
#'   `0.5`, shapes overlap their neighbors: that is the ridgeline plot,
#'   `area * density(reach = 2.5) + x(<measure>) + y(<category>)`. A `ribbon`
#'   reaches this far on each side and an `area` on one, so a half violin is
#'   exactly half a violin. Like `compare`, it needs a category to give it
#'   slots.
#' @param places    How many evenly spaced places the estimate is computed at.
#'   The default depends on the reading: 256 along a curve, 128 along each
#'   violin, and 64 along each axis of a two-dimensional density, which is a
#'   64 by 64 grid. A curve or a violin takes 2 to 4096, and a two-dimensional
#'   density 2 to 256 on each axis. The grid's size is the square of the count,
#'   so a filled field (`zone * density`) or a `surface` grows fast: at 128 the
#'   file is four times the default's size, at 256 sixteen times.
#'   `text * density(places = 12)` prints twelve values along the curve.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # A smooth estimate of how eruption times are spread.
#' d <- data(faithful) + line * density + x(eruptions)
#'
#' # Twice the bandwidth: a smoother curve.
#' d2 <- data(faithful) + line * density(2) + x(eruptions)
#'
#' # The curve computed at twelve places, drawn as dots.
#' d3 <- data(faithful) + point * density(places = 12) + x(eruptions)
#'
#' # A histogram drawn as a density, with the smooth curve over it.
#' d4 <- data(faithful) + bar * bin * density + line * density + x(eruptions)
#' @export
density <- function(adjust = NULL, bandwidth = NULL, levels = NULL, compare = NULL,
                    reach = NULL, places = NULL) {
  if (!is.null(adjust) && !is.null(bandwidth)) {
    stop("gog: `density()` takes either `adjust` or `bandwidth`, not both. ",
         "Write `density(2)` to scale the automatic bandwidth, or ",
         "`density(bandwidth = 5)` to set it in the data's own units.",
         call. = FALSE)
  }
  if (!is.null(adjust)) {
    if (!is.numeric(adjust) || length(adjust) != 1L || is.na(adjust) || adjust <= 0) {
      stop("gog: `density(adjust = )` needs one positive number, e.g. `density(2)`.",
           masked_hint(adjust, "stats::density"), call. = FALSE)
    }
    adjust <- as.numeric(adjust)
  }
  if (!is.null(bandwidth)) {
    if (!is.numeric(bandwidth) || length(bandwidth) != 1L || is.na(bandwidth) ||
        bandwidth <= 0) {
      stop("gog: `density(bandwidth = )` needs one positive number, ",
           "e.g. `density(bandwidth = 5)`.", call. = FALSE)
    }
    bandwidth <- as.numeric(bandwidth)
  }
  # A count of contours, so the same shape of check `bin(bins = )` makes: one
  # positive whole number. Which *readings* it is legal in is the engine's
  # question, not the binding's — `legality::check_density_params` refuses it on a
  # curve with direction, so this only rejects what could never be a count.
  if (!is.null(levels)) {
    if (!is_whole(levels) || levels < 1) {
      stop("gog: `density(levels = )` needs one positive whole number, ",
           "e.g. `path * density(levels = 8)`.", call. = FALSE)
    }
    levels <- as_count(levels)
  }
  # One of two words, checked here only for *shape* — one string — since which
  # readings it means anything in is the engine's question, as with `levels`. The
  # word itself is the engine's too: `check_density_params` refuses an unknown one
  # by name, so a typo gets the same message in all four bindings rather than four.
  if (!is.null(compare)) {
    if (!is.character(compare) || length(compare) != 1L || is.na(compare)) {
      stop("gog: `density(compare = )` takes one word \u2014 \"shape\" or \"count\".",
           call. = FALSE)
    }
  }
  # A positive number of slots. Which *readings* it is legal in is the engine's
  # question, as with `levels` and `compare`; this only rejects what could never
  # be a distance.
  if (!is.null(reach)) {
    if (!is.numeric(reach) || length(reach) != 1L || is.na(reach) || reach <= 0) {
      stop("gog: `density(reach = )` needs one positive number of slots, ",
           "e.g. `density(reach = 2.5)` for overlapping ridges.", call. = FALSE)
    }
    reach <- as.numeric(reach)
  }
  structure(
    list(type = "transform", transform = "density", adjust = adjust,
         bandwidth = bandwidth, levels = levels, compare = compare, reach = reach,
         places = places_arg(places, "density")),
    class = "gog_atom"
  )
}

#' Contour lines of a value measured on a grid
#'
#' Trace the lines where a value the table holds crosses round numbers, or the
#' levels you list in `at`, as a map's contour lines cross 100 m, 120 m and 140 m. The rows must lie on a grid: one
#' row at each crossing of the distinct `x` and `y` values, as for a `surface`.
#'
#' In a flat plot the value is named by `color()`; in a cube, by `z()`. The mark
#' draws the levels: `path` strokes them, `zone` fills the bands between them, and
#' `surface` raises each band to its level. `path * contour * floor` draws the
#' lines on the floor of a cube, under the sheet the same table draws. In a cube a
#' category on `color()` draws one set of lines for each category, in its color.
#'
#' `density` also draws contour lines, but of a different field: it estimates how
#' crowded the rows are, and ignores any value they carry. On rows spaced evenly
#' over a grid, every place is equally crowded, so `path * density` draws nearly
#' the same rounded rectangle at every level, while `path * contour` draws the
#' value. Use `density` to ask where the rows are, and `contour` to ask where the
#' value is high or low.
#'
#' A value exactly on a level counts as at or above it. Where the grid has a gap,
#' a line stops; a `zone` or a `surface` goes around the gap.
#'
#' Each level takes its color from a ramp, with a key. `style(color = "black")`
#' draws every line, or every plateau of a `surface`, in that one color, with no
#' key; in a flat plot `color()` still names the value the lines trace. A `zone`
#' shows its bands only by their colors, so gog refuses one color there.
#'
#' gog's `contour` masks R's `graphics::contour()`, as `density` masks
#' `stats::density()`. Write `graphics::contour(volcano)` for R's own.
#'
#' @param levels About how many lines to trace. The levels fall at round numbers
#'   strictly inside the value's range, at a step near the count you give: the
#'   default, about 6, cuts the volcano's 94 m to 195 m at 100, 120, 140, 160 and
#'   180 m, and `contour(levels = 10)` cuts it every 10 m.
#' @param ... Not used. A second value by position is refused with direction,
#'   since `at` is written by name.
#' @param at The levels to trace, in the units of the measure: `contour(at = 150)`
#'   draws the lines where the volcano is 150 m high, and `contour(at = 0)` over a
#'   grid of a function's values draws the curve where the function is zero. Each
#'   level must be above the lowest value in the table and below the highest, and
#'   is listed once. Write the name `at`: a number given by position is `levels`.
#'   Give `levels` or `at`, not both.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # A topographic map: the volcano's height, traced every 20 m.
#' # `volcano`'s rows run east to west and its columns south to north.
#' t <- data.frame(north = rep(seq(10, 870, 10), times = 61),
#'                 east = rep(seq(10, 610, 10), each = 87),
#'                 height = as.vector(volcano))
#' p <- data(t) + path * contour + x(east) + y(north) + color(height)
#'
#' # Ten lines instead of five, as filled bands.
#' p2 <- data(t) + zone * contour(levels = 10) + x(east) + y(north) + color(height)
#'
#' # The mountain in a cube, with its map on the floor.
#' p3 <- data(t) + surface + path * contour * floor +
#'   x(east) + y(north) + z(height, limits = c(0, 200)) + space()
#'
#' # Black lines over the colored bands.
#' p4 <- data(t) + zone * contour + color(height) +
#'   path * contour + color(height) + style(color = "black") +
#'   x(east) + y(north)
#'
#' # Two chosen heights, 120 m and 170 m.
#' p5 <- data(t) + path * contour(at = c(120, 170)) + x(east) + y(north) + color(height)
#' @export
contour <- function(levels = NULL, ..., at = NULL) {
  # `...` sits before `at`, as in `brush()`, so `at` is written by name: a second
  # value by position would otherwise read as the values, which `contour(5, 150)`
  # does not say.
  if (...length()) {
    stop("gog: `contour()` takes one value by position, `levels`, and `at` by name: ",
         "`path * contour(at = c(120, 170))`.", call. = FALSE)
  }
  # A count of lines, so the same shape of check `density(levels = )` makes: one
  # positive whole number. Data here is a call meant for `graphics::contour()`,
  # which this name masks, and `masked_hint` says so.
  if (!is.null(levels)) {
    if (!is_whole(levels) || levels < 1) {
      stop("gog: `contour(levels = )` needs one positive whole number, ",
           "e.g. `path * contour(levels = 8)`.",
           masked_hint(levels, "graphics::contour"), call. = FALSE)
    }
    levels <- as_count(levels)
  }
  # The values to trace, in the measure's units (ruled 2026-12-12). The engine
  # refuses `at` beside `levels`, a repeat, and a value outside the range the
  # table measures; here only that they are numbers.
  if (!is.null(at)) {
    if (!is.numeric(at) || length(at) == 0 || any(!is.finite(at))) {
      stop("gog: `contour(at = )` needs one or more numbers, the values of the measure ",
           "to trace, e.g. `path * contour(at = 0)`.", call. = FALSE)
    }
    at <- as.numeric(at)
  }
  structure(list(type = "transform", transform = "contour", levels = levels, at = at),
            class = "gog_atom")
}

#' @rdname transforms
#' @export
sum     <- structure(list(type = "transform", transform = "sum"),     class = "gog_atom")

#' @rdname transforms
#' @export
mean    <- structure(list(type = "transform", transform = "mean"),    class = "gog_atom")

#' @rdname transforms
#' @export
median  <- structure(list(type = "transform", transform = "median"),  class = "gog_atom")

#' @rdname transforms
#' @export
max     <- structure(list(type = "transform", transform = "max"),     class = "gog_atom")

#' @rdname transforms
#' @export
min     <- structure(list(type = "transform", transform = "min"),     class = "gog_atom")

#' @rdname transforms
#' @export
proportion <- structure(list(type = "transform", transform = "proportion"), class = "gog_atom")

# `cumulative` is the running total: each position's value added to the ones before
# it, along the axis the mark is measured against.  `sum` adds a category's rows into
# one number; this keeps every position, which is why it reads the axis's order and
# no statistic does.  It measures nothing itself -- it adds up what the layer
# already measures, the column on `y` or what a statistic before it made
# (`bar * bin * cumulative`, `bar * sum * cumulative`) -- and every mark draws the
# total as it draws any measure: a bar or an area from zero, a line, step or point
# at the value.  Each `color`/`group` split runs its own total.
#
# `cumulative(share = TRUE)` ends every group's total at 1, which is
# `stack(share = TRUE)`'s twin one axis over and what `proportion` cannot say: it
# divides by the whole plot's total, so a split's curve would end at that split's
# share.  `start_from = "previous"` draws each row from the total before it to the
# total after, which is the waterfall: a bar's length is its own step (2026-11-06).
# A *function* for those knobs; `*.gog_atom` invokes it bare, so
# `line * cumulative` reads as a plain atom does.  It masks nothing in base R.
#' The running total of a measure, along its axis.
#'
#' `cumulative` adds each position's value to the values before it, in the order
#' the axis draws its positions: left to right on a number, and in the order the
#' categories are drawn in on a category. It adds up what the layer already measures -- the
#' column named on `y`, or what a transform before it made -- and every mark draws
#' the total as it draws any measure. The total is the column `cumulative`, while
#' the measure's own column keeps each row's value, so `label(count)` and
#' `label(cumulative)` print the two.
#'
#' Each group made by `color` or `group` adds up its own total. A categorical axis
#' is added up in the order it is drawn in, so `order()` sorts the totals too:
#' `bar + line * cumulative + order(share, desc = TRUE)` is the Pareto chart. Only
#' `order(cumulative)` is refused, because the totals depend on the order. A column
#' named `direction` is written too, `increase` or `decrease`
#' for each row and `total` for the closing bar, for `color()`.
#'
#' @param share `TRUE` divides each group's total by its last, so every curve ends
#'   at 1: the empirical distribution function of each group. Defaults to `FALSE`.
#' @param start_from Where each row is drawn from. `"zero"`, the default, draws the
#'   running total itself. `"previous"` draws each row from the total before it to
#'   the total after it, so a bar's length is its own step: the waterfall. A `bar`
#'   draws it, and a `text` is placed at the middle of each step.
#' @param total `TRUE` adds a closing bar after the last item, in a category
#'   named `total`, drawn from zero to the final running total. It needs
#'   `start_from = "previous"` and a position that holds categories.
#' @return A `gog_atom` joined to a mark with `*`.
#' @seealso [transforms] for the measures it adds up; [stack()], which adds up the
#'   groups at one position instead of the positions of one group.
#' @examples
#' # Each year's sales added to the years before it.
#' sales <- data.frame(year = 2019:2023, sales = c(120, 135, 128, 150, 162))
#' r <- data(sales) + line * cumulative + x(year) + y(sales)
#'
#' # The cumulative histogram, and one distribution function per species.
#' h <- data(iris) + step * bin * cumulative + x(Sepal.Length)
#' e <- data(iris) + step * bin * cumulative(share = TRUE) + x(Sepal.Length) +
#'   color(Species)
#'
#' # A waterfall: each item's bar starts from the total before it.
#' items <- c("Revenue", "Costs", "Tax")
#' income <- data.frame(item = factor(items, levels = items),
#'                      amount = c(500, -290, -50))
#' w <- data(income) + x(item) + y(amount) +
#'   bar * cumulative(start_from = "previous", total = TRUE) + color(direction) +
#'   text * cumulative(start_from = "previous", total = TRUE) + label(amount)
#'
#' @export
cumulative <- function(share = NULL, start_from = NULL, total = NULL) {
  if (!is.null(share)) {
    if (!is.logical(share) || length(share) != 1L || is.na(share)) {
      stop("gog: `cumulative(share = )` is true or false \u2014 true ends every ",
           "group's total at 1, false adds the values themselves.", call. = FALSE)
    }
    share <- as.logical(share)
  }
  if (!is.null(start_from)) {
    if (!is.character(start_from) || length(start_from) != 1L || is.na(start_from)) {
      stop("gog: `cumulative(start_from = )` is \"zero\" or \"previous\" \u2014 ",
           "\"zero\" draws each running total from zero, \"previous\" draws each row ",
           "from the total before it to the total after it (the waterfall).", call. = FALSE)
    }
  }
  if (!is.null(total)) {
    if (!is.logical(total) || length(total) != 1L || is.na(total)) {
      stop("gog: `cumulative(total = )` is true or false \u2014 true adds a ",
           "closing bar, from zero to the final running total.", call. = FALSE)
    }
    total <- as.logical(total)
  }
  structure(
    list(type = "transform", transform = "cumulative", share = share,
         start_from = start_from, total = total),
    class = "gog_atom"
  )
}

# `quantile` is the aggregation family's seventh member, and the only one whose
# parameter is required rather than defaulted: the sensible default would be the
# middle, and that already has a plain name.  It masks `stats::quantile`, and the
# refusal splits by what it was given for the reason `range`'s does -- a vector
# where a probability belongs is that other function being reached.
#' The p-th quantile of `y` per group.
#'
#' @param p The quantile probability, one number between 0 and 1.  Positional:
#'   `quantile(0.9)` is the 90th percentile.  There is no default; at 0, 0.5 and
#'   1 the plot draws and says that `min`, `median` and `max` are the plain names
#'   for the same numbers.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # The 90th percentile and the median of the chicks' weights at each age.
#' p <- data(ChickWeight) + x(Time) + y(weight) +
#'   line * quantile(0.9) +
#'   line * median
#' @export
quantile <- function(p = NULL) {
  if (!is.null(p)) {
    if (!is.numeric(p) || length(p) != 1L || is.na(p)) {
      stop("gog: `quantile()` takes one number between 0 and 1, the probability ",
           "it reduces to, e.g. `quantile(0.9)`. For the quantiles of a vector, ",
           "gog masks that name: use `stats::quantile()`.", call. = FALSE)
    }
    if (p < 0 || p > 1) {
      stop("gog: `quantile(", p, ")` is not a probability \u2014 a quantile is ",
           "between 0 and 1. `quantile(0.9)` is the 90th percentile, ",
           "`quantile(0.5)` the middle.", call. = FALSE)
    }
    p <- as.numeric(p)
  }
  structure(list(type = "transform", transform = "quantile", p = p),
            class = "gog_atom")
}

# `range` reduces y to a band within each x group -- the two extents an `interval`
# spans.  It carries the band's two ends, so like `bin`/`density`/`confidence` it
# is a *function*: called bare (`interval * range`) the band is the whole group,
# its minimum to its maximum, which is what `range` has always drawn.
# `range(0.25, 0.75)` is the interquartile band instead.
#
# Like `sum`/`mean`/`min`/`max` it masks the base function of the same name; use
# `base::range()` for that.  A reading transform: it needs `y()`.
#' Quantile band per group, for marks that draw from a low value to a high one,
#' such as `interval` and `ribbon`.
#'
#' @param low,high The band's two ends, as quantile probabilities from 0 to 1.
#'   Positional: `range(0.25, 0.75)` is the middle half.  An unset end is
#'   that side's extreme, so bare `range` is the whole group and
#'   `range(high = 0.9)` runs from the minimum to the 90th percentile.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # The middle half of each species, from the 25th to the 75th percentile.
#' p <- data(iris) + interval * range(0.25, 0.75) + x(Species) + y(Petal.Length)
#' @export
range <- function(low = NULL, high = NULL) {
  # A number apiece, and nothing else.  Two different mistakes reach here and
  # they want different directions, so the message splits.  A scalar out of
  # 0..1 is a mistyped quantile.  Anything else -- a vector, a string -- is
  # almost always `base::range(x)` landing on gog's name, and telling *that*
  # caller about quantiles would answer a question they did not ask.
  for (nm in c("low", "high")) {
    v <- get(nm)
    if (is.null(v)) next
    quantile_shaped <- is.numeric(v) && length(v) == 1L && !is.na(v)
    if (!quantile_shaped) {
      stop("gog: `range()` takes the band's two ends, each one number between 0 ",
           "and 1, e.g. `range(0.25, 0.75)`. It was given ",
           if (is.numeric(v)) paste(length(v), "numbers") else "something that is not a number",
           ". For the smallest and largest of a vector, gog masks that name: use ",
           "`base::range()`.", call. = FALSE)
    }
    if (v < 0 || v > 1) {
      stop("gog: `range(", nm, " = ", v, ")` is not a probability \u2014 the band's ",
           "ends are quantiles, so each is between 0 and 1. `range(0.25, 0.75)` ",
           "is the middle half, `range(0.1, 0.9)` the middle 80 percent, and bare ",
           "`range` the whole group.", call. = FALSE)
    }
    assign(nm, as.numeric(v))
  }
  structure(
    list(type = "transform", transform = "range", low = low, high = high),
    class = "gog_atom"
  )
}

# `confidence` carries a level, so like `bin`/`density` it is a *function*.
# Called bare (`interval * confidence`) it uses 0.95; `confidence(0.99)` widens
# it.  Computes the mean's confidence interval (mean +/- t * se) per group, with
# the mean as the center.  A reading transform: it needs `y()`.
# `deviation` is `confidence`'s twin: the same low/high pair with a center, and a
# different question.  `confidence` says how well the mean is pinned down;
# `deviation` says how spread the data is.  Drawing them as the same whisker is
# the error the `interval` chapter exists to name, so both are written out.
#' Spread band per group: the mean, plus and minus a number of standard
#' deviations (`multiplier`).
#'
#' @param multiplier How many standard deviations reach each side of the mean;
#'   default 1.  Positional: `deviation(2)`.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # The mean of each species, plus and minus one standard deviation.
#' p <- data(iris) + interval * deviation + x(Species) + y(Petal.Length)
#'
#' # Two standard deviations.
#' q <- data(iris) + interval * deviation(2) + x(Species) + y(Petal.Length)
#' @export
deviation <- function(multiplier = NULL) {
  if (!is.null(multiplier)) {
    if (!is.numeric(multiplier) || length(multiplier) != 1L || is.na(multiplier) ||
        multiplier <= 0) {
      stop("gog: `deviation(multiplier = )` needs one positive number \u2014 it counts ",
           "standard deviations out from the mean. `deviation` is one, ",
           "`deviation(2)` is two.", call. = FALSE)
    }
    multiplier <- as.numeric(multiplier)
  }
  structure(
    list(type = "transform", transform = "deviation", multiplier = multiplier),
    class = "gog_atom"
  )
}

# `standard_error` is `deviation`'s twin with the spread divided by the square
# root of the group's size: how well the mean is known, without the t multiplier
# `confidence` puts on the same standard error.
#' Standard-error band per group: the mean, plus and minus a number of standard
#' errors of the mean (`multiplier`).
#'
#' The standard error is the group's standard deviation divided by the square
#' root of its number of rows. `confidence` multiplies the same standard error by
#' Student's t, so a 95% confidence interval is about twice as long. A standard
#' error a model computed (a coefficient's, an adjusted mean's) is drawn from two
#' columns with `bounds`.
#'
#' @param multiplier How many standard errors reach each side of the mean;
#'   default 1.  Positional: `standard_error(2)`.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # The mean of each species, plus and minus one standard error.
#' p <- data(iris) + interval * standard_error + x(Species) + y(Petal.Length)
#'
#' # Two standard errors.
#' q <- data(iris) + interval * standard_error(2) + x(Species) + y(Petal.Length)
#' @export
standard_error <- function(multiplier = NULL) {
  if (!is.null(multiplier)) {
    if (!is.numeric(multiplier) || length(multiplier) != 1L || is.na(multiplier) ||
        multiplier <= 0) {
      stop("gog: `standard_error(multiplier = )` needs one positive number \u2014 it ",
           "counts standard errors out from the mean. `standard_error` is one, ",
           "`standard_error(2)` is two.", call. = FALSE)
    }
    multiplier <- as.numeric(multiplier)
  }
  structure(
    list(type = "transform", transform = "standard_error", multiplier = multiplier),
    class = "gog_atom"
  )
}

#' The confidence interval of the mean in each group, for a mark that draws a
#' low and a high value, such as `interval` or `ribbon`.
#'
#' @param level Confidence level, one number strictly between 0 and 1; default
#'   0.95.  Positional: `confidence(0.99)`.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # The mean of each species, with its 95% confidence interval.
#' p <- data(iris) + interval * confidence + x(Species) + y(Petal.Length)
#'
#' # A wider interval, at 99%.
#' q <- data(iris) + interval * confidence(0.99) + x(Species) + y(Petal.Length)
#' @export
confidence <- function(level = NULL) {
  if (!is.null(level)) {
    if (!is.numeric(level) || length(level) != 1L || is.na(level) ||
        level <= 0 || level >= 1) {
      stop("gog: `confidence(level = )` needs one number strictly between 0 and 1, ",
           "e.g. `confidence(0.95)`.", call. = FALSE)
    }
    level <- as.numeric(level)
  }
  structure(
    list(type = "transform", transform = "confidence", level = level),
    class = "gog_atom"
  )
}

#' The band around a `smooth` line: the fit's confidence band.
#'
#' At each point of `smooth`'s curve (a LOESS fit), `smooth_band` gives the low
#' and high ends of the confidence band around it, so
#' `ribbon * smooth_band + line * smooth` draws the trend with its band.
#' It needs five rows in each group, and three different values of `x`.
#'
#' @param level Confidence level, one number strictly between 0 and 1; default
#'   0.95.  Positional: `smooth_band(0.99)`.
#' @param places How many evenly spaced places the band is computed at, one
#'   whole number from 2 to 4096; 100 when not given, the same count its line
#'   takes, so the band and the line meet. Give both the same count:
#'   `ribbon * smooth_band(places = 200) + line * smooth(places = 200)`.
#' @param span The share of the rows each local fit reads, one number above 0
#'   and at most 1; 0.75 when not given, the span its line takes. Give the band
#'   the span of its line, so its center is that line:
#'   `ribbon * smooth_band(span = 0.5) + line * smooth(span = 0.5)`. Each local
#'   fit of the band needs at least five rows.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # The trend, and how precisely it is known.
#' p <- data(faithful) + x(eruptions) + y(waiting) + point +
#'   ribbon * smooth_band + line * smooth
#'
#' # A closer curve, with the band of the same span.
#' q <- data(faithful) + x(eruptions) + y(waiting) + point +
#'   ribbon * smooth_band(span = 0.5) + line * smooth(span = 0.5)
#' @export
smooth_band <- function(level = NULL, places = NULL, span = NULL) {
  if (!is.null(level)) {
    if (!is.numeric(level) || length(level) != 1L || is.na(level) ||
        level <= 0 || level >= 1) {
      stop("gog: `smooth_band(level = )` needs one number strictly between 0 and 1, ",
           "e.g. `smooth_band(0.95)`.", call. = FALSE)
    }
    level <- as.numeric(level)
  }
  structure(
    list(type = "transform", transform = "smooth_band", level = level,
         places = places_arg(places, "smooth_band"), span = span_arg(span, "smooth_band")),
    class = "gog_atom"
  )
}

#' The band around a `straight` line: the interval of the fitted line's mean.
#'
#' At each point of `straight`'s least-squares line, `straight_band` gives the
#' low and high ends of the confidence interval for the line's mean, the band
#' R's `predict(lm(...), interval = "confidence")` gives,
#' so `ribbon * straight_band + line * straight` draws the line with its band.
#' It needs three rows in each group, and two different values of `x`.
#'
#' @param level Confidence level, one number strictly between 0 and 1; default
#'   0.95.  Positional: `straight_band(0.99)`.
#' @param places How many evenly spaced places the band is computed at, one
#'   whole number from 2 to 4096; 100 when not given, the same count its line
#'   takes, so the band and the line meet. Give both the same count:
#'   `ribbon * straight_band(places = 200) + line * straight(places = 200)`.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # The least-squares line, with its 95% confidence band.
#' p <- data(faithful) + x(eruptions) + y(waiting) + point +
#'   ribbon * straight_band + line * straight
#'
#' # A wider band, at 99%.
#' q <- data(faithful) + x(eruptions) + y(waiting) + point +
#'   ribbon * straight_band(0.99) + line * straight
#' @export
straight_band <- function(level = NULL, places = NULL) {
  if (!is.null(level)) {
    if (!is.numeric(level) || length(level) != 1L || is.na(level) ||
        level <= 0 || level >= 1) {
      stop("gog: `straight_band(level = )` needs one number strictly between 0 and 1, ",
           "e.g. `straight_band(0.95)`.", call. = FALSE)
    }
    level <- as.numeric(level)
  }
  structure(
    list(type = "transform", transform = "straight_band", level = level,
         places = places_arg(places, "straight_band")),
    class = "gog_atom"
  )
}

# `bounds(lower, upper)` reshapes two *pre-computed* columns into the low/high pair
# the span marks (`interval`, `ribbon`) read -- the non-computing counterpart to
# `range`.  It computes nothing: the two columns you already have (a model's SE, a
# psychometric CSEM, a bootstrap interval) *are* the extents, so a confidence band
# whose bounds came from upstream draws with no `ymin`/`ymax` channels.  Column
# names are bare, like a channel's: `ribbon * bounds(lo, hi) + x(score)`.
#
# `start`/`end` are the *second* pair, for the other axis: a `zone` takes them as a
# rectangle's other two sides, and an `interval` as a whisker along that axis
# (ruled 2026-12-12), where a band spans the measure at each position and has no
# extent on the other axis at all.  They are
# deliberately not called "left"/"right" -- that would bake in horizontality, and
# this grammar reads orientation off the bindings.  Every pair is optional here
# because which ones a mark needs is the mark's question: a band requires
# lower/upper, a zone requires at least one complete pair and takes the axis it is
# not given from the panel, and an interval draws each pair it is given.
#
# The first pair is written by position and the second by name, in all four
# bindings: `bounds(lo, hi, start = a, end = b)`.  Two columns without names
# always fill `lower` and `upper`, so a third and a fourth by position would be
# read as the other axis only by counting, which is the order a reader forgets.
# `...` sits before `start` and `end` so that R matches them by exact name
# alone, and anything that lands in it is refused with that spelling.
#' Draw low and high values you computed yourself.
#'
#' @param lower,upper  The two columns that give each row's low and high value on
#'   the measured axis.  Required by `ribbon`/`line`/`step`; an `interval` takes
#'   this pair, the other pair, or both.
#' @param ...  Not used. A third or fourth column written by position is
#'   refused with direction, since `start` and `end` are written by name.
#' @param start,end  The two columns that give each row's start and end on the
#'   other axis, written by name: `bounds(lo, hi, start = a, end = b)`.  On a
#'   `zone` they give a rectangle its other two sides; omit a pair and a `zone`
#'   spans the panel on that axis.  On an `interval` they draw a whisker along
#'   the other axis, at each row's place on the measured axis, so with both pairs
#'   each row has a whisker along each axis.  The other axis must hold numbers or
#'   dates, not categories.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # Intervals computed before the plot, here from a fitted model.
#' fit <- lm(mpg ~ wt + am + qsec, data = mtcars)
#' ci <- confint(fit)[-1, ]
#' coefs <- data.frame(term = rownames(ci), lo = ci[, 1], hi = ci[, 2])
#' p <- data(coefs) + interval * bounds(lo, hi) + y(term)
#'
#' # Error bars in both directions: each point's spread on y and on x.
#' e <- data.frame(a = c(100, 200, 300), b = c(1, 2, 3),
#'                 alo = c(80, 170, 260), ahi = c(130, 220, 330),
#'                 blo = c(0.6, 1.7, 2.5), bhi = c(1.5, 2.4, 3.3))
#' q <- data(e) + point + x(a) + y(b) +
#'   interval * bounds(blo, bhi, start = alo, end = ahi)
#' @export
bounds <- function(lower, upper, ..., start, end) {
  if (...length()) {
    unknown <- names(substitute(list(...)))[-1]
    unknown <- unknown[nzchar(unknown)]
    if (length(unknown)) {
      stop("gog: `bounds()` has no `", unknown[1], "` \u2014 it takes `lower`, ",
           "`upper`, `start`, `end`.", call. = FALSE)
    }
    stop("gog: `bounds()` takes at most two columns by position, `lower` and ",
         "`upper`. The other pair is written by name: ",
         "`bounds(lo, hi, start = a, end = b)`.", call. = FALSE)
  }
  lo <- if (missing(lower)) NULL else deparse(substitute(lower))
  hi <- if (missing(upper)) NULL else deparse(substitute(upper))
  st <- if (missing(start)) NULL else deparse(substitute(start))
  en <- if (missing(end))   NULL else deparse(substitute(end))
  if (is.null(lo) && is.null(hi) && is.null(st) && is.null(en)) {
    stop("gog: `bounds()` needs column names \u2014 `bounds(lower, upper)` bounds the ",
         "measure axis, and on a `zone` or an `interval` `bounds(start = a, end = b)` ",
         "bounds the other axis.", call. = FALSE)
  }
  structure(
    list(type = "transform", transform = "bounds",
         lower = lo, upper = hi, start = st, end = en),
    class = "gog_atom"
  )
}

#' Divide a whole among nested parts — one ring per level of a hierarchy.
#'
#' The hierarchy is given as **columns**, outermost first: one row of the table is
#' one leaf, and `partition(group, item, detail)` says which columns spell the
#' path down to it.  A missing value (`NA` or `""`) ends that branch early, so the
#' branches of a real hierarchy can end at different rings.
#'
#' `zone * partition(...)` on its own is the **icicle**; the same sentence
#' `+ polar()` is the **sunburst**, and that one atom is the whole difference.
#' `text * partition(...) + label(name)` writes each part's name at the center
#' of its region, from the same layout.
#'
#' The size of each branch comes from the column on `x`: `+ x(amount)` sizes each
#' part by that column, and with no `x` every leaf counts as 1.  Compose with
#' `proportion` for shares.  `y(depth, limits = c(0, 4))` puts the hole in the
#' middle: `depth` is the column the transform writes, each part's ring number.
#' A partition's axes have no numbers, so its positions refuse `ticks`,
#' `tick_count`, `decimals`, `short` and `percent`.
#'
#' Every number belongs to a **leaf**.  A part that has children cannot have a
#' number of its own: gog could not tell whether its arc is the children's total
#' or its own number beside them, so it refuses.
#'
#' `cross = TRUE` turns the levels across each other instead of down one axis:
#' the first divides the width, the second divides the height *within* each of
#' those columns.  That is the **mosaic**.  Both directions are then used for
#' the hierarchy, so there are no rings, and only the leaves are drawn.
#'
#' @param ...   The hierarchy's columns, bare names, outermost first.
#' @param cross Cross the levels rather than nesting them down one axis —
#'   `partition(decade, theme, cross = TRUE)` is the mosaic.  Must be written
#'   out in full; it comes after `...`, so R will not match it by prefix.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' titanic <- as.data.frame(Titanic)
#'
#' # Rings: the people aboard the Titanic by class, and within each class by
#' # survival.
#' r <- data(titanic) + zone * partition(Class, Survived) + x(Freq) +
#'   color(Class) + polar()
#'
#' # A mosaic: each class is as wide as its count, and split by survival.
#' m <- data(titanic) + zone * partition(Class, Survived, cross = TRUE) + x(Freq) +
#'   color(Survived) + style(border_color = "white", border_size = 2)
#' @export
partition <- function(..., cross = FALSE) {
  # A setting written after `...` is matched by its whole name only, so a
  # misspelled one arrives here as one more column, and is refused here. A
  # column written with a name is still a column, as it always drew.
  given <- not_a_column(as.list(substitute(list(...)))[-1L])
  if (length(given)) {
    stop("gog: `partition()` takes `cross` \u2014 `partition(decade, theme, cross = TRUE)` ",
         "is the mosaic. Got: `", paste(given, collapse = "`, `"), "`.", call. = FALSE)
  }
  levels <- vapply(as.list(substitute(list(...)))[-1L], deparse, character(1))
  if (!length(levels)) {
    stop("gog: `partition()` needs the hierarchy's columns, outermost first \u2014 ",
         "`partition(group, item, detail)` puts `group` on the innermost ring and ",
         "`detail` on the rim.", call. = FALSE)
  }
  if (!is.logical(cross) || length(cross) != 1L || is.na(cross)) {
    stop("gog: `partition(cross = )` is true or false \u2014 true crosses the levels ",
         "(the mosaic: the first divides the width, the second the height within ",
         "each column), false nests them down one axis (the icicle, and the ",
         "sunburst in `polar()`).", call. = FALSE)
  }
  structure(
    list(type = "transform", transform = "partition", levels = levels,
         cross = cross),
    class = "gog_atom"
  )
}

#' Draw how an amount moves through a series of stages — the flow diagram.
#'
#' The stages are given as **columns**, in reading order: one row of the table is
#' one path through all of them, and `flow(class, sex, survived)` runs each row
#' from its `class` to its `survived`.  Rows sharing a path add together, and any
#' column `flow()` does not name is ignored.
#'
#' Three marks can draw it.  `ribbon * flow(...)` draws the **bands**, a path's
#' amount carried between neighboring stages; `zone * flow(...)` draws each
#' stage's **slots**, stacked with no gaps, so lengths on the count axis stay
#' exact; `text * flow(...) + label(name)` writes each slot's name on the slot.
#' Layer any two or all three.
#'
#' The size of each path comes from the column on `y`: `+ y(n)` uses that
#' column, and with no `y` every row counts as 1.  Bound to `x` instead, the
#' count runs the stages from top to bottom.  On a table with no `count`
#' column, `count` names the number of rows on each path, so `+ x(count)` runs
#' a table of one row per person from top to bottom.  On the band layer,
#' `color(<stage>)` colors every band by the category its path holds at that
#' stage.  `color()` of any other categorical column splits each band by its
#' values.  The slots take their color from `style()`.
#'
#' The stage axis comes from the columns given to `flow()`, so `x()` or `y()`
#' carries only the count, never a stage.  To reorder the stages, reorder the
#' arguments.
#'
#' **Two columns that name the same places** take `same_places = TRUE`:
#' `flow(exporter, importer, same_places = TRUE)` reads each row as an amount leaving
#' one place and arriving at another, gives each place one slot whichever column
#' names it, and lays every slot on the one count axis.  On its own, that draws
#' the arc diagram, each band arching from one place to the other; in [polar()]
#' the count goes around the circle and it draws the chord diagram.  Each slot
#' is in two parts with no line between them.  The first part, in the slot's
#' color, holds the bands that leave the place; the second, a shade darker,
#' holds the bands that arrive at it.  So `flow(importer, exporter, same_places = TRUE)` shades
#' the exports instead of the imports.  The panel is white and has no frame
#' unless [theme()] says otherwise, since the plot has no numbers to read.
#' Under the axis the names turn to read upward when they are too close, and
#' around the circle each points outward; `style(angle = )` on the `text` layer
#' sets one angle for all of them.
#'
#' **A list of links, drawn in layers,** takes `layered = TRUE`:
#' `flow(source, target, layered = TRUE)` reads each row as an amount moving
#' from one place to another, and puts each place in the first layer after
#' every place that sends to it.  That draws the Sankey diagram: a band may
#' skip a layer, and a flow may stop before the last layer.  Each layer is
#' sorted by where its places' partners are, the places of a layer are a gap
#' apart, and each name is written beside its slot.  Links that form a cycle have
#' no layers and are refused.
#'
#' With either setting the plot draws no axis, so `x_label()`, `y_label()`,
#' `ticks` and `tick_count` are refused; say what the bands measure in
#' [title()] or [subtitle()].  Each name stays beside the place it names, so
#' `style(nudge = )` and [repel] are refused there too.
#'
#' @param ... The stage columns, bare names, in reading order.  At least two,
#'   since a flow goes from one stage to the next.
#' @param same_places `TRUE` when the two columns name the same places, the place
#'   each amount leaves and the place it arrives at, laid on one axis.
#'   `FALSE`, the default, runs the columns as stages side by side.
#' @param layered `TRUE` when each row is a link between two places, and the
#'   places are put in layers computed from the links: the Sankey diagram.
#'   `same_places = TRUE` beside it changes nothing, since the two columns
#'   name the same places too.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # The people aboard the Titanic, from class to survival. Each band is as
#' # wide as its count.
#' titanic <- as.data.frame(Titanic)
#' p <- data(titanic) + ribbon * flow(Class, Survived) + y(Freq)
#' @export
flow <- function(..., same_places = FALSE, layered = FALSE) {
  # As in `partition()`: a misspelled setting would otherwise be one more stage.
  given <- not_a_column(as.list(substitute(list(...)))[-1L])
  if ("shared" %in% given) {
    stop("gog: `flow()` calls this setting `same_places`: ",
         "`flow(exporter, importer, same_places = TRUE)` lays two columns that ",
         "name the same places on one axis.", call. = FALSE)
  }
  if (length(given)) {
    stop("gog: `flow()` takes `same_places` and `layered` \u2014 ",
         "`flow(exporter, importer, same_places = TRUE)` lays two columns that name ",
         "the same places on one axis, and `flow(source, target, layered = TRUE)` ",
         "puts them in layers worked out from the links. Got: `",
         paste(given, collapse = "`, `"), "`.", call. = FALSE)
  }
  stages <- vapply(as.list(substitute(list(...)))[-1L], deparse, character(1))
  if (length(stages) < 2L) {
    stop("gog: `flow()` needs at least two stage columns, in reading order \u2014 ",
         "`flow(class, sex, survived)` runs each row from its `class` to its ",
         "`survived`. One column has no between.", call. = FALSE)
  }
  if (!is.logical(same_places) || length(same_places) != 1L || is.na(same_places)) {
    stop("gog: `flow(same_places = )` is true or false \u2014 true lays two columns that ",
         "name the same places on one axis, `flow(exporter, importer, same_places = TRUE)`; ",
         "false runs the columns as stages side by side.", call. = FALSE)
  }
  if (!is.logical(layered) || length(layered) != 1L || is.na(layered)) {
    stop("gog: `flow(layered = )` is true or false \u2014 true reads each row as a ",
         "link and puts the places in layers worked out from the links, ",
         "`flow(source, target, layered = TRUE)`; false runs the columns as ",
         "stages side by side.", call. = FALSE)
  }
  structure(
    list(type = "transform", transform = "flow", stages = stages, same_places = same_places,
         layered = layered),
    class = "gog_atom"
  )
}

# The names in `...` given to something other than a bare column: a setting
# misspelled, since every setting of `flow()` and `partition()` takes a value.
not_a_column <- function(args) {
  given <- names(args)
  if (is.null(given)) return(character(0))
  given[nzchar(given) & !vapply(args, is.name, logical(1))]
}

#' Place the nodes of a network, computed from a table of links.
#'
#' The two columns name each row's endpoints, and one row of the table is one
#' edge between its two values.  gog makes one node for every name in either
#' column.  Each node has a `name` and a `degree`, the number of rows that name
#' it.  The engine computes every position, the same from any of the four
#' languages, so one table is one picture wherever it is drawn.
#'
#' Three marks can draw this placement, inside [network()].  `edge * layout(from,
#' to)` draws the connections, `point * layout(...)` the nodes, and `text *
#' layout(...) + label(name)` names them.  On the node layers, `size(degree)`
#' and `color(degree)` show that count.
#'
#' With one column, `layout` reads a node table instead: one row per node, and
#' the column holds each node's name, spelled as the edge table spells it.  Give the node
#' layer its own table with [data()], as in `data(edges) + edge * layout(from,
#' to) + data(nodes) + point * layout(name) + color(group)`.  The nodes stand
#' where the edges place them, and any column of the node table can go on
#' `color`, `size` or `label`, beside `degree`.  A row that no edge names is
#' drawn too, apart from the rest.  Every name the edges state needs a row in
#' the node table, or gog refuses the plot and lists the missing names.
#'
#' The positions mean nothing as quantities -- the picture can be mirrored
#' without changing what the graph says -- so nothing binds to `x`, `y` or `z`.
#' For three dimensions, draw it in the cube: `space()` in place of
#' `network()`.
#'
#' @param from The column naming each edge's first endpoint, bare.  Given
#'   alone, the column of a node table that names each node.
#' @param to   The column naming each edge's second endpoint, bare.  Leave it
#'   out to read a node table.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # Who sends work to whom: the links, the people as points, and their names.
#' links <- data.frame(from = c("Ann", "Ann", "Bob", "Cy", "Dee"),
#'                     to   = c("Bob", "Cy", "Cy", "Dee", "Ann"))
#' p <- data(links) +
#'   edge * layout(from, to) +
#'   point * layout(from, to) +
#'   text * layout(from, to) * repel + label(name) +
#'   network()
#'
#' # The same people from a table with one row each, colored by their team.
#' people <- data.frame(person = c("Ann", "Bob", "Cy", "Dee"),
#'                      team   = c("Sales", "Sales", "Design", "Design"))
#' p <- data(links) +
#'   edge * layout(from, to) +
#'   data(people) + point * layout(person) + color(team) +
#'   data(people) + text * layout(person) * repel + label(person) +
#'   network()
#' @export
layout <- function(from, to) {
  if (missing(from)) {
    stop("gog: `layout()` takes the two endpoint columns of an edge table, ",
         "in order \u2014 `layout(from, to)`, where one row is one edge \u2014 ",
         "or the one column of a node table that names each node \u2014 ",
         "`layout(name)`, where one row is one node.", call. = FALSE)
  }
  if (missing(to)) {
    if (is.matrix(tryCatch(from, error = function(e) NULL))) {
      stop("gog: `layout()` takes the columns of a table, as `layout(from, to)` ",
           "for an edge table or `layout(name)` for a node table. A matrix ",
           "arrived instead, so the call you want is probably ",
           "`graphics::layout()`, the function this atom's name masks.",
           call. = FALSE)
    }
    return(structure(
      list(type = "transform", transform = "layout",
           node = deparse(substitute(from))),
      class = "gog_atom"
    ))
  }
  ends <- vapply(as.list(substitute(list(from, to)))[-1L], deparse, character(1))
  structure(
    list(type = "transform", transform = "layout",
         from = ends[[1L]], to = ends[[2L]]),
    class = "gog_atom"
  )
}

#' Join the closest leaves, one pair at a time -- the cluster tree.
#'
#' The leaves are the categories of the position you give a column, such as
#' `y(car)`, and each one is described by a profile: its `value` at every level
#' of the `over` column.  The engine measures the distance between every pair of
#' profiles, joins the closest two, and keeps joining until one tree holds them
#' all.  Leave the other position empty: it shows the distance at which branches
#' join, and gog names that axis Distance.
#'
#' Two marks can draw the tree.  `path * cluster(amount, over = nutrient) +
#' x(food)` draws it: each join is drawn at the distance where its branches met,
#' so the reader can see which leaves are close and where the groups separate.
#' `y(food)` instead draws the same tree horizontally.  `zone * cluster(over =
#' nutrient)` is the other reading: the tile plot unchanged, with the leaf
#' axis's slots reordered to the tree's leaf order, so similar rows are next to
#' each other.
#' On a tile plot the values are already on `color`, which is why `value` is
#' omitted there.
#'
#' Composed with `|` and `/`, a clustered panel decides the order of any axis
#' it shares, so a tree drawn beside a tile plot lines up with its rows.
#'
#' The statistic is fixed: distances are Euclidean on the values as given, and
#' branches join at their average distance.  If the units of the value column
#' should not affect the distances, rescale it in your table first.
#'
#' @param value The continuous column distances are measured on, bare.  Omit it on
#'   a tile plot, where `color()` already names the values.
#' @param over  The profile column, bare: each leaf holds one value at every
#'   level of it.  Omit it only when the table has one row per leaf.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # Eight cars, each measured three ways, ordered so that similar cars are
#' # next to each other.
#' cars8 <- head(mtcars, 8)
#' long <- data.frame(
#'   car = rep(rownames(cars8), 3),
#'   measure = rep(c("mpg", "hp", "wt"), each = 8),
#'   value = c(scale(cars8$mpg), scale(cars8$hp), scale(cars8$wt))
#' )
#' p <- data(long) + path * cluster(value, over = measure) + y(car)
#' @export
cluster <- function(value, over) {
  val <- if (missing(value)) NULL else deparse(substitute(value))
  ovr <- if (missing(over)) NULL else deparse(substitute(over))
  structure(
    Filter(Negate(is.null),
           list(type = "transform", transform = "cluster",
                value = val, over = ovr)),
    class = "gog_atom"
  )
}

# `dodge` is the first *collision modifier* (not a statistic): where a `color`
# split would stack several marks at one shared position, it sets them side by
# side within that position's slot.  Legal on the width-bearing marks it can
# subdivide — `bar`, `box`, `interval` — and on `point`, where it moves each point
# across its slot by the least distance that clears its neighbors (the beeswarm);
# refused with direction on `line`/`area` (-> `stack`).  It carries no parameter
# (the width comes from the slot), so like `count`/`smooth` it is a bare atom, and it
# rides the `*` slot uniformly: `bar * count * dodge`, `box * dodge`,
# `interval * range * dodge`.  A common English word, masking nothing in base R.
#' Resolving overlap -- `stack`, `dodge` and `jitter`
#'
#' When several marks land in the same place, something has to decide where they
#' go. These are **collision modifiers**: they do not compute a statistic, they
#' move marks that would otherwise cover each other. Like transforms they are
#' joined with `*`, so they compose with a statistic rather than replacing it --
#' `bar * count * stack` counts the rows, and then piles the counts.
#'
#' \describe{
#'   \item{`stack`}{Piles the marks of each group end to end, so the total is the
#'     height of the pile. A `text` layer with the same `stack` prints each
#'     group's own value in the middle of its segment. A `line` or `step` layer
#'     with the same `stack` is drawn along the top of each group's pile, which
#'     gives each band of a stacked area an edge.}
#'   \item{`dodge`}{Places them side by side instead, so each is measured from the
#'     same baseline and they can be compared directly. On `point` it moves each
#'     point across its category only as far as needed so that no two points
#'     overlap: the beeswarm. In a cube, a cell of the floor has two directions,
#'     so `dodge(along = "x")` or `dodge(along = "y")` says which way to set the
#'     groups side by side.}
#' }
#'
#' Both need groups: a `color`, `pattern` or `group` binding that says which mark
#' belongs to which group. Without one there is nothing to stack or dodge, and
#' the engine says so. `point * dodge` needs none, since the points in one
#' category already overlap. `box` and `interval` take `dodge` but not `stack`.
#'
#' @param share `TRUE` fills every pile to the same height, so the plot shows each
#'   group's share rather than its amount. Defaults to `FALSE`.
#' @param baseline Where the pile starts: `"zero"` (the default), `"center"` for a
#'   stream centered on its own middle, or `"wiggle"` to minimize the movement of
#'   the bands.
#' @param along For `dodge` in a cube, the floor axis each cell is divided along:
#'   `"x"` or `"y"`. A bare `dodge` in a cube is refused, since a cell has two
#'   directions, and `along` is refused on a flat plot, where the axis that holds
#'   the categories already fixes the direction. The axis must hold categories or
#'   cut numbers, so that each cell has a width to divide.
#' @return A `gog_atom` joined to a mark with `*`.
#' @seealso [jitter()], which resolves overlap by displacing marks slightly rather
#'   than by arranging them; [transforms] for the statistics these compose with.
#' @examples
#' titanic <- as.data.frame(Titanic)
#'
#' # Piled: the height of the pile is the total.
#' s <- data(titanic) + bar * sum * stack + x(Class) + y(Freq) + color(Survived)
#'
#' # Side by side: each bar measured from the same baseline.
#' d <- data(titanic) + bar * sum * dodge + x(Class) + y(Freq) + color(Survived)
#'
#' # Every pile the same height, so the plot shows shares.
#' f <- data(titanic) + bar * sum * stack(share = TRUE) + x(Class) + y(Freq) +
#'   color(Survived)
#'
#' # In a cube: each cell of the floor divided along `x`, one bar for each sex.
#' g <- data(titanic) + bar * sum * dodge(along = "x") + x(Class) + y(Survived) +
#'   z(Freq) + color(Sex)
#'
#' @name stack
#' @rdname stack
#' @export
dodge <- function(along = NULL) {
  if (!is.null(along)) {
    if (!is.character(along) || length(along) != 1L || is.na(along)) {
      stop("gog: `dodge(along = )` is \"x\" or \"y\" \u2014 the floor axis each cell of a ",
           "cube is divided along, e.g. `bar * sum * dodge(along = \"x\")`. On a flat plot ",
           "`dodge` takes no argument.", call. = FALSE)
    }
  }
  structure(list(type = "transform", transform = "dodge", along = along), class = "gog_atom")
}

# `stack` is `dodge`'s sibling — the collision modifier that accumulates along the
# *measure* axis.  It hands every mark the same span, from a foot to a top, and
# each mark draws that span as its own geometry: `bar` and `area` fill it (each
# group sitting on the cumulative height of the ones below), and `point`, having
# no length to stretch, spends it on how many dots there are — the dot plot,
# `point * bin * stack`; `line` and `step` draw the span's top, the edge of a
# stacked area's band (ruled 2026-12-04).  Refused with direction elsewhere
# (`box`/`interval` -> `dodge`).  Used bare it takes no parameter:
# `bar * count * stack`, `area * sum * stack`, `point * bin * stack`.  What it
# needs beside itself differs by mark for one reason — a bar element *is* a
# quantity, so a `color` split is what piles; a point element is a *row*, so a
# counting transform (`bin`/`count`) is, and no split is needed.  It masks
# `utils::stack` (the data-frame reshaper), the same way `range`/`max`/`min`
# already mask their base-R namesakes — a DSL keeps its own vocabulary.
#
# `stack(share = TRUE)` fills every pile to 1 — the 100% stacked bar.  A
# parameter here rather than a fourth collision modifier or a second reading of
# `proportion`, because filling is a *position* adjustment: it changes where the
# marks sit and what the scale reads, never what was counted.  That is also why
# it composes with any measurement — `bar * sum * stack(share = TRUE)` is a
# share of summed revenue, which `proportion` could not say, having no column to
# sum.  The two normalizers part on the denominator: `proportion` divides by the
# whole frame's total and so still says how big each slot is, this divides by
# the slot's own and deliberately throws that away.
#
# `stack(baseline = )` says where each pile *hangs*, which is the other free
# choice once the heights are fixed.  `"zero"` starts every pile at the axis (the
# plain stacked bar, and the default), `"center"` hangs each so its middle is at
# zero, `"wiggle"` chooses the foot that makes the bands as flat as it can — the
# streamgraph.  Orthogonal to `share`, which scales the heights rather than
# placing them, so the two compose.
#
# A *function*, as `dodge` is, because each takes a knob: `spec.R` invokes a
# bare transform for exactly this case, so `bar * count * stack` still reads as
# it always did. `dodge(along = )` is the direction a cell of a cube's floor is
# divided along (ruled 2026-12-12); flat, `dodge` takes none, and the engine
# refuses `along` there.
#' @rdname stack
#' @export
stack <- function(share = NULL, baseline = NULL) {
  if (!is.null(share)) {
    if (!is.logical(share) || length(share) != 1L || is.na(share)) {
      stop("gog: `stack(share = )` is true or false \u2014 true fills every pile to 1 ",
           "(the 100% stacked bar), false piles the values themselves. For shares ",
           "of the whole plot rather than of each slot, `proportion` is the ",
           "transform you want.", masked_hint(share, "utils::stack"), call. = FALSE)
    }
    share <- as.logical(share)
  }
  if (!is.null(baseline)) {
    if (!is.character(baseline) || length(baseline) != 1L || is.na(baseline)) {
      stop("gog: `stack(baseline = )` is one of \"zero\", \"center\" or \"wiggle\" \u2014 ",
           "\"zero\" starts every pile at the axis, \"center\" hangs each pile so its ",
           "middle is at zero, \"wiggle\" chooses the foot that makes the bands as ",
           "flat as it can (the streamgraph).", call. = FALSE)
    }
  }
  structure(
    list(type = "transform", transform = "stack", share = share,
         baseline = baseline),
    class = "gog_atom"
  )
}

# `jitter` is the trio's third collision modifier — the offset for a mark with no
# width to subdivide (`dodge`), along an axis with no magnitude to spend: `point`
# on a *category*.  (Along a *measure* axis the same mark takes `stack` instead,
# which piles its points into countable dots.)  A strip plot's coincident points
# land on one line; `jitter` spreads them apart at random, where `point * dodge`
# moves each only as far as it must to clear its neighbors (the beeswarm).
# It nudges *only* a categorical position axis, never one carrying a measured
# value (moving that would falsify it), and it needs no `color` split — it
# resolves same-position overlap of individual points.  Legal on `point` alone;
# every other mark is refused with direction (the width marks -> `dodge`).
#
# `amount` scales the spread: a dimensionless multiple of the slot-derived
# default, like `density`'s `adjust` — `jitter(0.5)` half, bare `jitter` =
# `jitter(1)`, and at most `jitter(2.5)`, where a point reaches its slot's edge
# (the engine refuses more, since a point past it reads as the next category).  It takes a knob (where `dodge` does not) because
# the spread is a free legibility choice with no single right value, unlike
# `dodge`'s width, which the group count determines.  It masks `base::jitter`
# (the numeric-vector jitterer), the way `stack`/`range` mask their base-R
# namesakes — a DSL keeps its own vocabulary.
#' Move points that fall on the same place apart, along the categorical axis only.
#'
#' A point moves only along an axis of categories, never along one that
#' measures, so no value is changed. In a cube whose floor holds categories, a
#' point spreads inside its cell along each of them, and its height on `z` stays
#' exact.
#'
#' @param amount Spread as a multiple of the default, one number from 0 to 2.5;
#'   default 1.  Positional: `jitter(0.5)` for half the spread. At 2.5 a point
#'   reaches the edge of its category's slot, and more is refused.
#' @return A `gog_atom` joined to a mark with `*`.
#' @examples
#' # Points moved a little sideways, so that they do not hide each other.
#' p <- data(iris) + point * jitter + x(Species) + y(Sepal.Length)
#' @export
jitter <- function(amount = NULL) {
  if (!is.null(amount)) {
    if (!is.numeric(amount) || length(amount) != 1L || is.na(amount) || amount < 0) {
      stop("gog: `jitter(amount = )` needs one non-negative number \u2014 the spread as a ",
           "multiple of the default, e.g. `jitter(0.5)` for half, up to `jitter(2.5)`, the widest ",
           "spread that keeps every point in its own category.",
           masked_hint(amount, "base::jitter"), call. = FALSE)
    }
    amount <- as.numeric(amount)
  }
  structure(
    list(type = "transform", transform = "jitter", amount = amount),
    class = "gog_atom"
  )
}

# `repel` is the fourth collision modifier, and the one whose collision is made of
# ink.  The other three answer "two marks landed on one position"; a label is as
# wide as the word it draws, so two labels overlap at positions their points never
# shared.  Legal on `text` alone — the only mark whose glyph is a word — and
# refused with direction elsewhere (`point` -> `jitter`, the width marks ->
# `dodge`).
#
# It is the data-derived counterpart to `style(nudge = )`: a nudge shifts every
# label the same way, which clears a label off its own dot and does nothing for a
# crowd overlapping itself.  The two compose, the nudge naming the side a label
# prefers.  Bare, like `dodge` and for the same reason: a label moves as far as the
# overlap requires and no further, so there is no free spread to put a knob on.
# It masks nothing in base R.
#' Move overlapping labels apart until they can be read.
#'
#' `text * repel` finds where the labels and the points are drawn and moves each
#' label in a different direction until none overlap. When a label has moved
#' away from its point, a thin line joins them. When the labels cannot all be
#' placed apart, every label is still drawn, and the plot reports how many still
#' overlap.
#'
#' @return A `gog_atom` joined to a mark with `*`.
#' @seealso [style()]'s `nudge`, which moves every label the same distance in
#'   one direction, where `repel` chooses a direction for each label;
#'   [jitter()], which moves points apart along a categorical axis.
#' @examples
#' # Each car's name, pushed away from the others so that no two overlap.
#' models <- data.frame(car = rownames(mtcars), wt = mtcars$wt, mpg = mtcars$mpg)
#' p <- data(models) + point + text * repel + x(wt) + y(mpg) + label(car)
#' @export
repel <- structure(list(type = "transform", transform = "repel"), class = "gog_atom")

# `floor` lays a layer on the cube's floor, its bottom face, the plane of `x` and
# `y` (spec §15, ruled 2026-12-10).  It computes nothing, like the collision
# modifiers, and keeps every row; the engine draws the layer at the bottom of the
# cube, painted under everything when the view is from above.  The floor is a
# place, not a value: the layer leaves the `z` range alone, and a gap between a
# sheet and its floor comes from `z(<column>, limits = )`.  Bare, since the floor
# is one place.  `base::floor` is a function and this is an object, so R skips it
# when resolving a call and `floor(2.5)` still rounds down.
#' Lay a layer on the floor of the cube.
#'
#' `floor` computes nothing and keeps every row: it moves a whole layer down to
#' the floor of the cube. Like a transform, it is joined to a mark with `*`,
#' after any statistic: `path * density * floor`.
#'
#' `point * floor`, `path * floor`, `text * floor` and `zone * floor` draw the
#' layer flat on the floor of a three-dimensional plot: the bottom face of the
#' cube, the plane of `x` and `y`. `point + point * floor` draws a cloud of
#' points and its shadow, and `surface * density + path * density * floor` draws
#' a density as a sheet with its contour lines underneath. The floor is at the
#' bottom of the `z` axis, and a layer on the floor does not change the axis's
#' range; for a gap between a sheet and its floor, set the range with
#' `z(<column>, limits = )`. When you look from below, with a negative
#' `space(tilt = )`, the floor is drawn over the rest of the plot.
#'
#' Only a plot with a cube has a floor, so another layer must be drawn at a
#' height, from `z()` or a computed height. A `z()` written after the floor
#' layer is the plot's height, as any position is. A `bar`, `box` or `interval`
#' already has its place on the floor, and a flat `surface` is drawn with
#' `zone`.
#'
#' Base R also has a `floor()`. gog's `floor` is an object rather than a
#' function, and R skips an object when it looks up a call, so `floor(2.5)`
#' still rounds down with base R's function.
#'
#' @return A `gog_atom` joined to a mark with `*`.
#' @seealso [space()], which sets the angle you view the cube from;
#'   [repel()] and [jitter()], which also move marks without computing anything.
#' @examples
#' # Each flower in three measurements, and its shadow on the floor.
#' p <- data(iris) + point + x(Sepal.Length) + y(Sepal.Width) + z(Petal.Length) +
#'   point * floor + style(color = "lightgray")
#' @export
floor <- structure(list(type = "transform", transform = "floor"), class = "gog_atom")

# ---------------------------------------------------------------------------
# Coordinate atoms — always plot-scoped (shared by all marks)
# ---------------------------------------------------------------------------

# The scales a binding may name.  Kept beside the atoms that accept it rather
# than duplicated into each one.
SCALE_NAMES <- c("linear", "log", "power", "time", "category")

# Validate here rather than in Rust, for the same reason `style()` does: the
# caller gets the error at the line that wrote it, and a misspelling never
# reaches the wire as an enum serde cannot decode.
check_scale <- function(scale) {
  # `scale` is a channel's second argument, so a second column written there, as in
  # `group(continent, country)`, arrives here as a bare name. R would evaluate it
  # and say only "object 'country' not found", so a name that does not hold a
  # scale's name is answered as the second column it is. Read from the calling
  # channel's frame, since that is where the reader's own expression is.
  given <- eval(quote(substitute(scale)), parent.frame())
  if (is.name(given)) {
    value <- tryCatch(scale, error = function(e) NULL)
    if (!is.character(value) || length(value) != 1L) {
      stop(second_column(given, parent.frame(), sys.call(sys.parent())), call. = FALSE)
    }
  }
  if (is.null(scale)) return(NULL)
  if (!is.character(scale) || length(scale) != 1L) {
    stop("gog: `scale = ` needs a single string, e.g. `x(gdp, scale = \"log\")`.",
         call. = FALSE)
  }
  if (!scale %in% SCALE_NAMES) {
    stop("gog: `scale = \"", scale, "\"` is not a scale. gog has ",
         paste0("\"", SCALE_NAMES, "\"", collapse = ", "), ".", call. = FALSE)
  }
  scale
}

# A channel takes one column. The second goes to a channel of its own, which splits
# the rows by the pair just as one column would (a `line` with `group(a)` and
# `color(b)` draws a line for each pair), or to a facet. The offer is made before
# the mark is known, so it names only what draws on every mark: `color`, which
# every mark takes, and for `color` itself `shape` on a point and `pattern` on a
# line, a bar or a filled shape. Both offers split by categories, as the reader
# means to; a numeric column is answered by the engine, which says to store it as
# text.
second_column <- function(given, frame, call) {
  fn <- call[[1L]]
  if (is.call(fn)) fn <- fn[[length(fn)]]
  channel <- if (is.name(fn)) as.character(fn) else "color"
  first <- paste(deparse(eval(quote(substitute(field)), frame)), collapse = "")
  second <- as.character(given)
  own <- if (channel == "color") {
    paste0(": `shape(", second, ")` on a point, or `pattern(", second,
           ")` on a line, a bar or a filled shape")
  } else {
    paste0(", such as `color(", second, ")`")
  }
  paste0("gog: `", channel, "()` takes one column, so `", second,
         "` cannot come second, after `", first, "`. To split the rows by both, keep `",
         channel, "(", first, ")` and give `", second, "` a channel of its own", own,
         ". Or split the plot into panels with `| facet(", second, ")`.")
}

# The base is a plain number, not a name: `base = 2`, not `scale = "log2"`.
# Enumerating "log2"/"log10"/"ln" is the shape this package argues against —
# one parameter derives all of them.  R has no `e` constant, so natural log is
# `base = exp(1)`, and the tick labels switch to e, e², e³ because 2.718 and
# 7.389 are not numbers anyone reads off an axis.
check_base <- function(base) {
  if (is.null(base)) return(NULL)
  if (!is.numeric(base) || length(base) != 1L || !is.finite(base)) {
    stop("gog: `base = ` needs a single number, e.g. `x(bits, scale = \"log\", base = 2)`.",
         call. = FALSE)
  }
  if (base <= 1) {
    stop("gog: `base = ", base, "` is not a base a logarithm can have \u2014 it must be ",
         "greater than 1. Use 10 (the default), 2 for doublings, or `exp(1)` ",
         "for e-foldings.", call. = FALSE)
  }
  as.numeric(base)
}

# The exponent of a power scale, a plain number like the base: `exponent = 0.5`
# is the square root, and one parameter derives every power rather than a
# `"sqrt"` scale beside a `"square"` one.  Required with `scale = "power"`, which
# the engine says, since no one power is the obvious default the way base 10 is
# (ruled 2026-12-02).
check_exponent <- function(exponent) {
  if (is.null(exponent)) return(NULL)
  if (!is.numeric(exponent) || length(exponent) != 1L || !is.finite(exponent)) {
    stop("gog: `exponent = ` needs a single number, e.g. ",
         "`x(n, scale = \"power\", exponent = 0.5)` for a square root.", call. = FALSE)
  }
  if (exponent <= 0) {
    stop("gog: `exponent = ", exponent, "` is not an exponent a power scale can use ",
         "\u2014 it must be a number greater than 0. Use 0.5 for a square root, ",
         "or 2 for a square.", call. = FALSE)
  }
  as.numeric(exponent)
}

# The domain the channel runs over, when the data is not the authority (spec
# §10).  Two numbers, either of which may be `NA` on its own to leave that end
# to the data: `limits = c(0, NA)` pins a baseline and lets the top follow.
#
# `NA` crosses the wire as JSON `null` (`na = "null"` in `toJSON`), which is
# exactly the engine's shape for an unstated end — so the R spelling and the
# wire agree without a special case.  Validated here, like `scale` and `base`,
# so the caller gets the error at the line that wrote it; the engine checks it
# again because the other three bindings reach it too.
check_limits <- function(limits, position = FALSE) {
  if (is.null(limits)) return(NULL)
  # A domain on a temporal axis is written in dates, not in epoch arithmetic:
  # `limits = c(as.Date("2024-01-01"), as.Date("2024-12-31"))`.  Converted here
  # by the same rule `df_to_wire` converts the *column* by — the engine's one
  # temporal unit is seconds since 1970 — because representation is the
  # binding's job.  Without this the two disagree silently: a `Date` is days, so
  # the limits would arrive 86400x too small and exclude every row.
  limits <- epoch_seconds(limits)
  if (!is.numeric(limits) || length(limits) != 2L) {
    stop("gog: `limits = ` needs two numbers, e.g. `x(hour, limits = c(0, 24))`. ",
         "On a date axis use dates: `c(as.Date(\"2024-01-01\"), as.Date(\"2024-12-31\"))`. ",
         "Use `NA` for an end the data should decide: `c(0, NA)`.", call. = FALSE)
  }
  lo <- limits[[1]]; hi <- limits[[2]]
  if (!is.na(lo) && !is.na(hi) && !(lo < hi)) {
    turn <- if (position && lo > hi) paste0(
      " To run the axis from high to low, keep the low end first and add ",
      "`reverse = TRUE`.") else ""
    stop("gog: `limits = c(", lo, ", ", hi, ")` runs backwards or has no width \u2014 ",
         "the first number is the low end. Write `c(", min(lo, hi), ", ",
         max(lo, hi), ")`.", turn, call. = FALSE)
  }
  as.numeric(limits)
}

# How many ticks an axis should aim for (spec §10).  A *target*, not a promise:
# the count picks a step and the step is then rounded to a human number, so 8 on a
# 0..100 axis gets a step of 10 and nine ticks.  Two is the floor — one tick shows
# a place but no direction — and the engine says so as well, because a binding is
# not the only way in.
# `free = TRUE` — fit this axis from each panel's own rows (spec §11).
#
# Which axis is freed is not stated: it is whichever channel this was written
# on. A flag rather than a value for the same reason — there is one thing to
# ask for, and the rest of the question was answered by where you asked it.
#
# Every channel takes it and forwards it, as every channel does `legend`, and
# the engine decides where it means something: only a position draws an axis
# in each panel, and on any other channel the engine refuses it with that
# direction. Without the argument `color(continent, free = TRUE)` would meet R's
# "unused argument", which names no fix. Only the shape is checked here.
check_free <- function(free, axis = "y") {
  if (is.null(free) || isFALSE(free)) return(NULL)
  if (!isTRUE(free)) {
    stop("gog: `free = ` is true or false \u2014 it says whether this axis is fitted ",
         "per panel. Which axis is up to which binding you write it on: ",
         "`", axis, "(<name>, free = TRUE)` frees ", axis, ".",
         call. = FALSE)
  }
  TRUE
}

# `legend = FALSE` — leave this column's legend out of the plot (spec §10).
#
# Every binding takes it and forwards it, positions included, and the engine
# decides where it means something: a legend is drawn for `color`, `size`, `shape`,
# `pattern` and `opacity`, and on any other channel the engine refuses it with
# that direction. Deciding here would be a rule the other three bindings get
# wrong, and without the argument `x(gdp, legend = FALSE)` would meet R's
# "unused argument", which names no fix. Only the shape is checked here, so the
# error lands on the line that wrote it.
check_legend <- function(legend) {
  if (is.null(legend)) return(NULL)
  if (!isTRUE(legend) && !isFALSE(legend)) {
    stop("gog: `legend = ` is true or false \u2014 false leaves this column's legend out ",
         "of the plot, e.g. `color(continent, legend = FALSE)` when the names are ",
         "written on the plot instead. To choose the side of the plot the legends are ",
         "drawn on, write `theme(legend = \"bottom\")`.", call. = FALSE)
  }
  legend
}

# `axis = FALSE` -- leave this position's axis out of the plot (spec §10): its
# tick marks, its numbers and its name.
#
# `legend`'s rule one guide over: every binding takes it and forwards it, and the
# engine decides where it means something. Only `x`, `y` and `z` draw an axis,
# and on any other channel the engine refuses it with that direction, in all four
# bindings at once. Only the shape is checked here.
check_axis <- function(axis) {
  if (is.null(axis)) return(NULL)
  if (!isTRUE(axis) && !isFALSE(axis)) {
    stop("gog: `axis = ` is true or false \u2014 false leaves this position's axis out ",
         "of the plot, its numbers and its name, e.g. `x(lon, axis = FALSE)` on a map. ",
         "To remove the gridlines as well, write `theme(grid = \"none\")`.", call. = FALSE)
  }
  axis
}

# `reverse` follows `axis`: every binding takes it and forwards it, and the
# engine refuses it on any channel but a position, and on a categorical one.
check_reverse <- function(reverse) {
  if (is.null(reverse)) return(NULL)
  if (!isTRUE(reverse) && !isFALSE(reverse)) {
    stop("gog: `reverse = ` is true or false \u2014 true runs this position from its ",
         "high end to its low end, e.g. `y(depth, reverse = TRUE)` puts 0 at the top.",
         call. = FALSE)
  }
  reverse
}

# `outside`, what becomes of a value outside `limits`. Every binding takes it and
# forwards it, as `reverse`, and the engine refuses it where nothing measures.
check_outside <- function(outside) {
  if (is.null(outside)) return(NULL)
  if (!is.character(outside) || length(outside) != 1L || !outside %in% c("end", "drop")) {
    stop("gog: `outside = ` is \"end\" or \"drop\" \u2014 \"end\" paints a value outside the ",
         "limits in the color of the end it passed, e.g. `color(life, limits = c(50, 75), ",
         "outside = \"end\")`, and \"drop\", the default, leaves it out.", call. = FALSE)
  }
  outside
}

# `levels` and `at`, a color, a size or an opacity in classes (ruled 2026-12-23):
# about how many classes, or the values the scale is cut at. `contour()` takes the
# same two words. Every binding takes them and forwards them, as `reverse`, and the
# engine refuses them where there is no scale to cut. Only the shape is checked here.
check_class_levels <- function(levels) {
  if (is.null(levels)) return(NULL)
  if (!is_whole(levels) || levels < 1) {
    stop("gog: `levels = ` needs one positive whole number, about how many classes to cut ",
         "the scale into, e.g. `color(poverty, levels = 5)`.", call. = FALSE)
  }
  as_count(levels)
}
check_class_cuts <- function(at) {
  if (is.null(at)) return(NULL)
  at <- epoch_seconds(at)
  if (!is.numeric(at) || !length(at) || any(!is.finite(at))) {
    stop("gog: `at = ` needs one or more numbers, the values to cut the scale at, e.g. ",
         "`color(poverty, at = c(10, 15, 20, 30))`. On a column of dates use dates: ",
         "`color(day, at = as.Date(\"2024-03-15\"))`.", call. = FALSE)
  }
  as.numeric(at)
}

# A date or a moment as the engine's one temporal unit, seconds since 1970, read on
# the value's own clock; anything else unchanged. Shared by `limits` and `ticks`,
# which are written in dates on a date axis, by the rule `df_to_wire` converts the
# column by.
epoch_seconds <- function(v) {
  if (inherits(v, "Date")) {
    as.numeric(v) * 86400
  } else if (inherits(v, "POSIXt")) {
    as.numeric(as.POSIXct(format(v, "%Y-%m-%d %H:%M:%S"), tz = "UTC"))
  } else {
    v
  }
}

# `ticks`: the tick positions the caller chooses (ruled 2026-12-03), or, on a
# categorical axis, the names of the categories to label (ruled 2026-12-22). The
# binding checks the shape it can see, with none missing; the column's kind, the
# repeats, the scale and the axis's own range are the engine's to judge.
check_ticks <- function(ticks) {
  if (is.null(ticks)) return(NULL)
  if (is.factor(ticks)) ticks <- as.character(ticks)
  if (is.character(ticks) && length(ticks)) {
    if (anyNA(ticks)) {
      stop("gog: `ticks = ` holds a missing name. Leave that one out.", call. = FALSE)
    }
    return(ticks)
  }
  ticks <- epoch_seconds(ticks)
  if (!is.numeric(ticks) || !length(ticks)) {
    stop("gog: `ticks = ` needs numbers, e.g. `x(year, ticks = c(1952, 1972, 1992, 2007))`. ",
         "On a date axis use dates: ",
         "`x(day, ticks = as.Date(c(\"2024-03-01\", \"2024-03-15\")))`. On a categorical axis ",
         "list the categories to label: `x(continent, ticks = c(\"Asia\", \"Europe\"))`.",
         call. = FALSE)
  }
  if (any(!is.finite(ticks))) {
    stop("gog: `ticks = ` holds a missing or infinite value. Every tick is a place on ",
         "the axis, so leave that one out.", call. = FALSE)
  }
  as.numeric(ticks)
}

check_tick_count <- function(tick_count) {
  if (is.null(tick_count)) return(NULL)
  if (!is.numeric(tick_count) || length(tick_count) != 1L || is.na(tick_count)) {
    stop("gog: `tick_count = ` needs one number, e.g. `x(gdp, tick_count = 8)`. ",
         "It is how many ticks the axis aims for.", call. = FALSE)
  }
  if (!is_whole(tick_count)) {
    stop("gog: `tick_count = ", tick_count, "` is not a whole number \u2014 an axis ",
         "cannot have a fraction of a tick. Try `tick_count = ",
         round(tick_count), "`.", call. = FALSE)
  }
  if (tick_count < 2) {
    stop("gog: `tick_count = ", tick_count, "` \u2014 an axis needs at least two ticks ",
         "to show a direction as well as a place. Ask for 2 or more, or leave ",
         "`tick_count` off for the default of 5.", call. = FALSE)
  }
  as_count(tick_count)
}

# How many decimal places a label's numbers are printed with (spec §10): fixed
# places, so a column of labels reads as one column of figures. Checked here as a
# count; the engine says where it is drawn and refuses it on a column of text.
check_decimals <- function(decimals) {
  if (is.null(decimals)) return(NULL)
  if (!is.numeric(decimals) || length(decimals) != 1L || is.na(decimals)) {
    stop("gog: `decimals = ` needs one number, e.g. `label(life, decimals = 1)`. ",
         "It is how many decimal places each number is printed with.", call. = FALSE)
  }
  if (!is_whole(decimals) || decimals < 0) {
    stop("gog: `decimals = ", decimals, "` is not a count of decimal places. ",
         "Write a whole number from 0 up, e.g. `decimals = 1`.", call. = FALSE)
  }
  as_count(decimals)
}

# Whether a label's large numbers are written short, with K, M, B or T
# (spec §10): `label(population, short = TRUE)` prints 3.81B. Checked here as true
# or false; the engine says where it is drawn and refuses it on a column of text.
check_short <- function(short) {
  if (is.null(short)) return(NULL)
  if (!isTRUE(short) && !isFALSE(short)) {
    stop("gog: `short = ` is true or false \u2014 true writes a large number short, ",
         "with K, M, B or T, e.g. `label(population, short = TRUE)` prints ",
         "3811953827 as 3.81B.", call. = FALSE)
  }
  short
}

# Whether a channel's numbers are written as percents (spec §10):
# `y(proportion, percent = TRUE)` prints 0.25 as 25%. Checked here as true or
# false; the engine says where it is drawn and refuses it beside `short`.
check_percent <- function(percent) {
  if (is.null(percent)) return(NULL)
  if (!isTRUE(percent) && !isFALSE(percent)) {
    stop("gog: `percent = ` is true or false \u2014 true writes a number as a ",
         "percent, e.g. `y(proportion, percent = TRUE)` prints 0.25 as 25%.",
         call. = FALSE)
  }
  percent
}

# How fast a `play` sequence runs, as a multiple of the normal pace (spec §15).
#
# The fourth binding parameter and the narrowest: `limits` needs a domain,
# `tick_count` needs an axis, and this needs a duration — which only `play` has.
# The engine refuses it on any other channel; this only catches the shapes that
# are not a number at all, so `play(year, speed = "fast")` fails where the user
# wrote it rather than as JSON the engine has to interpret.
check_speed <- function(speed) {
  if (is.null(speed)) return(NULL)
  if (!is.numeric(speed) || length(speed) != 1L || !is.finite(speed)) {
    stop("gog: `speed = ` needs a single number, e.g. `play(year, speed = 2)`. ",
         "It is how many times faster than normal the frames run.", call. = FALSE)
  }
  if (speed <= 0) {
    stop("gog: `speed = ", speed, "` \u2014 a speed is a multiple of the normal pace, ",
         "so it has to be above zero. `speed = 2` is twice as fast, ",
         "`speed = 0.5` half.", call. = FALSE)
  }
  as.numeric(speed)
}

# Which glyph or pattern each category takes (spec §10), on `shape` and
# `pattern`: named, `c(setosa = "triangle", versicolor = "square")`, or listed,
# `c("triangle", "square")` and handed out in the column's order. Which names
# are categories, and which values fit the mark, are the engine's questions,
# since only the table and the mark can answer them; this checks the shape of
# what was written, as `palette()` does. A named vector travels as a named list,
# because jsonlite drops a vector's names, and a listed one with `I()`, so a
# single value is still an array. Every other channel is refused by the engine,
# in the same words in all four bindings.
check_values <- function(values) {
  if (is.null(values)) return(NULL)
  if (is.list(values) && !all(lengths(values) == 1L)) {
    stop("gog: `values = ` takes one glyph or pattern for each category, e.g. ",
         "`shape(species, values = c(setosa = \"triangle\", versicolor = \"square\"))`.",
         call. = FALSE)
  }
  flat <- unlist(values, use.names = FALSE)
  if (length(values) && (!is.character(flat) || anyNA(flat))) {
    stop("gog: `values = ` takes the names of glyphs or patterns as text, e.g. ",
         "`shape(species, values = c(setosa = \"triangle\", versicolor = \"square\"))` ",
         "or `pattern(team, values = c(\"solid\", \"dotted\"))`.", call. = FALSE)
  }
  flat <- as.character(flat)
  keys <- names(values)
  if (is.null(keys)) return(I(flat))
  if (anyNA(keys) || !all(nzchar(keys))) {
    stop("gog: `values = ` names some values and not others. Name every one with ",
         "the category it belongs to, e.g. `c(setosa = \"triangle\", versicolor = ",
         "\"square\")`, or name none to hand them out in the column's order.",
         call. = FALSE)
  }
  # A name given twice is refused here, for the reason `palette()` refuses it
  # here: jsonlite makes an object's keys unique on the way out, so the second
  # `setosa` would arrive as `setosa.1` and be refused as a category that does
  # not exist.
  if (anyDuplicated(keys)) {
    twice <- keys[duplicated(keys)][[1]]
    given <- paste0("\"", flat[keys == twice], "\"")
    n <- length(given)
    as_list <- if (n == 2) paste(given, collapse = " or ")
               else paste0(paste(given[-n], collapse = ", "), ", or ", given[[n]])
    stop("gog: `values = ` names \"", twice, "\" ",
         if (n == 2) "twice" else paste(n, "times"), ", as ", as_list,
         ". A category has one glyph or pattern, so keep one of them.", call. = FALSE)
  }
  out <- as.list(flat)
  names(out) <- keys
  out
}

#' Bind the x-axis to a column.
#'
#' @param field  Column to bind (bare name).
#' @param scale  \code{"linear"} (the default), \code{"log"} or \code{"power"}.  \code{"time"}
#'   and \code{"category"} are accepted only when the column already holds
#'   dates or categories, and there they change nothing; to show numbers as
#'   categories, store them as text or as a factor first.  A log scale
#'   leaves the data in its own units and labels the ticks 1, 10, 100 — it is
#'   not the same as plotting \code{log(x)}, which would run the axis 0, 1, 2,
#'   and the reader would have to convert each number back.
#' @param base   Base of a \code{"log"} scale; 10 unless given.  Use 2 when
#'   each step doubles, and \code{exp(1)} for the natural logarithm.  The base
#'   does not move the data.  It changes only where the gridlines fall and how
#'   the ticks are labeled.
#' @param exponent  The exponent of a \code{"power"} scale, a number greater
#'   than 0, and required with it.  Each value is placed at its power: 0.5 is
#'   the square root, which spreads out the small values, and 2 is the square,
#'   which spreads out the large ones.  The ticks are still labeled in the
#'   column's own units.  Zero has a place on a power axis; a value below zero
#'   has none.
#'
#' @param limits  The two ends of the axis, as `c(low, high)`. `NA` on either
#'   end leaves that end fitted to the data. Rows outside the limits are left
#'   out, and gog says how many. A line breaks where a value is left out, and a
#'   fitted curve is cut at the limit. On a `map()`, a region or an outline is cut at the edge
#'   of the map instead.
#' @param tick_count  About how many ticks to draw, 2 or more. The axis may
#'   draw a few more or fewer, because it rounds the tick values to readable
#'   numbers.
#' @param ticks  Where the axis's ticks go, in the column's own units, as
#'   `c(1952, 1972, 1992, 2007)`, or dates on a date axis. Each tick is drawn and
#'   labeled the way the axis labels its own. The axis does not move to reach a
#'   tick, so widen it with `limits` if one falls outside. Not together with
#'   `tick_count`. On a categorical axis, the names of the categories to label,
#'   as `c("Asia", "Europe")`: the other categories keep their places, with no
#'   name.
#' @param free  When the plot is faceted, `TRUE` lets each panel fit this axis
#'   to its own rows instead of sharing one scale across all of them.
#' @param legend  Not taken by a position, which is read off its axis rather
#'   than from a legend; gog refuses it here and names the five channels that draw
#'   a legend: `color`, `size`, `shape`, `pattern` and `opacity`.
#' @param speed  Not taken: only `play` changes the plot over time, so only
#'   `play` has a speed. gog refuses it and says to write it in `play()`.
#' @param axis  `FALSE` leaves this axis out of the plot: its tick marks, its
#'   numbers and its name, and the margin they used. The scale is unchanged,
#'   so the gridlines and the frame stay; `theme(grid = "none")` and
#'   `theme(frame = "none")` remove those.
#' @param reverse  `TRUE` runs this axis from its high end to its low end: on
#'   `y`, the largest value is at the bottom; in `polar()`, at the center. The
#'   values, `limits` and the ticks are unchanged. Only on a continuous axis;
#'   a categorical one is ordered with `order(column, desc = TRUE)`.
#' @param decimals  How many decimal places each number on the axis is printed
#'   with, a whole number from 0 to 10. Large numbers keep the letter the axis
#'   already uses (K, M, B or T). If rounding would print two ticks as the same
#'   number, the axis draws fewer ticks.
#' @param short  `TRUE` writes each number on the axis short, with its own K, M,
#'   B or T. With it, an axis that reads 1000K, 1500K reads 1M, 1.5M.
#' @param percent  `TRUE` writes each number on the axis as a percent: 0.25 is
#'   25%. `limits` stays in the column's own units. Not with `short`.
#' @param values  Not taken: only `shape` and `pattern` choose a glyph or a
#'   pattern for each category. gog refuses it here, and on `color` it points
#'   to `palette()`, which names each category's color.
#' @param outside  Not taken: a mark drawn at the end of an axis would show a
#'   value it does not have. gog refuses it here; it belongs on a `color`,
#'   `size` or `opacity` that measures a number.
#' @param levels,at  Not taken: only a `color`, `size` or `opacity` that measures a
#'   number is drawn in classes. gog refuses each of them here. To group the values along an axis, use [bin()].
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' p <- data(mtcars) + point + x(wt) + y(mpg)
#'
#' # A logarithmic axis, in powers of 10 or of 2.
#' q <- data(mtcars) + point + x(hp, scale = "log") + y(mpg)
#' r <- data(mtcars) + point + x(hp, scale = "log", base = 2) + y(mpg)
#'
#' # The axis turned around: the heaviest cars on the left.
#' v <- data(mtcars) + point + x(wt, reverse = TRUE) + y(mpg)
#'
#' # A square-root axis: the small values spread out, and zero keeps its place.
#' w <- data(mtcars) + point + x(hp, scale = "power", exponent = 0.5) + y(mpg)
#' @export
x <- function(field, scale = NULL, base = NULL, limits = NULL, tick_count = NULL,
              speed = NULL, free = FALSE, legend = NULL, axis = NULL,
                  decimals = NULL, short = NULL, percent = NULL, reverse = NULL,
                  exponent = NULL, ticks = NULL, values = NULL, outside = NULL,
                  levels = NULL, at = NULL) {
  structure(list(type = "coord_x", field = column_name(substitute(field), "x"),
                 scale = check_scale(scale), base = check_base(base),
                 limits = check_limits(limits, position = TRUE),
                 tick_count = check_tick_count(tick_count), speed = check_speed(speed),
                 free = check_free(free, "x"), legend = check_legend(legend), axis = check_axis(axis),
                 decimals = check_decimals(decimals), short = check_short(short),
                 percent = check_percent(percent), reverse = check_reverse(reverse),
                 exponent = check_exponent(exponent),
                 ticks = check_ticks(ticks), values = check_values(values),
                 outside = check_outside(outside),
                 levels = check_class_levels(levels), at = check_class_cuts(at)),
            class = "gog_atom")
}

#' Bind the y-axis to a column.
#'
#' @inheritParams x
#' @param limits  The two ends of the axis, as `c(low, high)`. `NA` on either
#'   end leaves that end fitted to the data. Rows outside the limits are left
#'   out, and gog says how many. A line breaks where a value is left out, and a
#'   fitted curve is cut at the limit. On a `map()`, a region or an outline is cut at the edge
#'   of the map instead.
#' @param tick_count  About how many ticks to draw, 2 or more. The axis may
#'   draw a few more or fewer, because it rounds the tick values to readable
#'   numbers.
#' @param ticks  Where the axis's ticks go, in the column's own units, as
#'   `c(1952, 1972, 1992, 2007)`, or dates on a date axis. Each tick is drawn and
#'   labeled the way the axis labels its own. The axis does not move to reach a
#'   tick, so widen it with `limits` if one falls outside. Not together with
#'   `tick_count`. On a categorical axis, the names of the categories to label,
#'   as `c("Asia", "Europe")`: the other categories keep their places, with no
#'   name.
#' @param free  When the plot is faceted, `TRUE` lets each panel fit this axis
#'   to its own rows instead of sharing one scale across all of them.
#' @param legend  Not taken by a position, which is read off its axis rather
#'   than from a legend; gog refuses it here and names the five channels that draw
#'   a legend: `color`, `size`, `shape`, `pattern` and `opacity`.
#' @param speed  Not taken: only `play` changes the plot over time, so only
#'   `play` has a speed. gog refuses it and says to write it in `play()`.
#' @param axis  `FALSE` leaves this axis out of the plot: its tick marks, its
#'   numbers and its name, and the margin they used. The scale is unchanged,
#'   so the gridlines and the frame stay; `theme(grid = "none")` and
#'   `theme(frame = "none")` remove those.
#' @param reverse  `TRUE` runs this axis from its high end to its low end: on
#'   `y`, the largest value is at the bottom; in `polar()`, at the center. The
#'   values, `limits` and the ticks are unchanged. Only on a continuous axis;
#'   a categorical one is ordered with `order(column, desc = TRUE)`.
#' @param decimals  How many decimal places each number on the axis is printed
#'   with, a whole number from 0 to 10. Large numbers keep the letter the axis
#'   already uses (K, M, B or T). If rounding would print two ticks as the same
#'   number, the axis draws fewer ticks.
#' @param short  `TRUE` writes each number on the axis short, with its own K, M,
#'   B or T. With it, an axis that reads 1000K, 1500K reads 1M, 1.5M.
#' @param percent  `TRUE` writes each number on the axis as a percent: 0.25 is
#'   25%. `limits` stays in the column's own units. Not with `short`.
#' @param outside  Not taken: a mark drawn at the end of an axis would show a
#'   value it does not have. gog refuses it here; it belongs on a `color`,
#'   `size` or `opacity` that measures a number.
#' @param levels,at  Not taken: only a `color`, `size` or `opacity` that measures a
#'   number is drawn in classes. gog refuses each of them here. To group the values along an axis, use [bin()].
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' p <- data(mtcars) + point + x(wt) + y(mpg)
#'
#' # A logarithmic axis.
#' q <- data(mtcars) + point + x(wt) + y(hp, scale = "log")
#'
#' # An axis that starts at zero.
#' r <- data(mtcars) + point + x(wt) + y(mpg, limits = c(0, 40))
#' @export
y <- function(field, scale = NULL, base = NULL, limits = NULL, tick_count = NULL,
              speed = NULL, free = FALSE, legend = NULL, axis = NULL,
                  decimals = NULL, short = NULL, percent = NULL, reverse = NULL,
                  exponent = NULL, ticks = NULL, values = NULL, outside = NULL,
                  levels = NULL, at = NULL) {
  structure(list(type = "coord_y", field = column_name(substitute(field), "y"),
                 scale = check_scale(scale), base = check_base(base),
                 limits = check_limits(limits, position = TRUE),
                 tick_count = check_tick_count(tick_count), speed = check_speed(speed),
                 free = check_free(free, "y"), legend = check_legend(legend), axis = check_axis(axis),
                 decimals = check_decimals(decimals), short = check_short(short),
                 percent = check_percent(percent), reverse = check_reverse(reverse),
                 exponent = check_exponent(exponent),
                 ticks = check_ticks(ticks), values = check_values(values),
                 outside = check_outside(outside),
                 levels = check_class_levels(levels), at = check_class_cuts(at)),
            class = "gog_atom")
}

#' Bind the z-axis to a column.
#'
#' @inheritParams x
#' @param limits  The two ends of the axis, as `c(low, high)`. `NA` on either
#'   end leaves that end fitted to the data. Rows outside the limits are left
#'   out, and gog says how many. A line breaks where a value is left out, and a
#'   fitted curve is cut at the limit.
#' @param tick_count  About how many ticks to draw, 2 or more. The axis may
#'   draw a few more or fewer, because it rounds the tick values to readable
#'   numbers.
#' @param ticks  Where the axis's ticks go, in the column's own units, as
#'   `c(1952, 1972, 1992, 2007)`, or dates on a date axis. Each tick is drawn and
#'   labeled the way the axis labels its own. The axis does not move to reach a
#'   tick, so widen it with `limits` if one falls outside. Not together with
#'   `tick_count`. On a categorical axis, the names of the categories to label,
#'   as `c("Asia", "Europe")`: the other categories keep their places, with no
#'   name.
#' @param free  When the plot is faceted, `TRUE` lets each panel fit this axis
#'   to its own rows instead of sharing one scale across all of them.
#' @param legend  Not taken by a position, which is read off its axis rather
#'   than from a legend; gog refuses it here and names the five channels that draw
#'   a legend: `color`, `size`, `shape`, `pattern` and `opacity`.
#' @param speed  Not taken: only `play` changes the plot over time, so only
#'   `play` has a speed. gog refuses it and says to write it in `play()`.
#' @param axis  `FALSE` leaves this axis out of the plot: its tick marks, its
#'   numbers and its name, and the margin they used. The scale is unchanged,
#'   so the gridlines and the frame stay; `theme(grid = "none")` and
#'   `theme(frame = "none")` remove those.
#' @param reverse  `TRUE` runs this axis from its high end to its low end: on
#'   `y`, the largest value is at the bottom; in `polar()`, at the center. The
#'   values, `limits` and the ticks are unchanged. Only on a continuous axis;
#'   a categorical one is ordered with `order(column, desc = TRUE)`.
#' @param decimals  How many decimal places each number on the axis is printed
#'   with, a whole number from 0 to 10. Large numbers keep the letter the axis
#'   already uses (K, M, B or T). If rounding would print two ticks as the same
#'   number, the axis draws fewer ticks.
#' @param short  `TRUE` writes each number on the axis short, with its own K, M,
#'   B or T. With it, an axis that reads 1000K, 1500K reads 1M, 1.5M.
#' @param percent  `TRUE` writes each number on the axis as a percent: 0.25 is
#'   25%. `limits` stays in the column's own units. Not with `short`.
#' @param outside  Not taken: a mark drawn at the end of an axis would show a
#'   value it does not have. gog refuses it here; it belongs on a `color`,
#'   `size` or `opacity` that measures a number.
#' @param levels,at  Not taken: only a `color`, `size` or `opacity` that measures a
#'   number is drawn in classes. gog refuses each of them here. To group the values along an axis, use [bin()].
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # A third position puts the plot in a cube, which can be turned on a web page.
#' p <- data(iris) + point + x(Sepal.Length) + y(Sepal.Width) + z(Petal.Length) +
#'   color(Species)
#' @export
z <- function(field, scale = NULL, base = NULL, limits = NULL, tick_count = NULL,
              speed = NULL, free = FALSE, legend = NULL, axis = NULL,
                  decimals = NULL, short = NULL, percent = NULL, reverse = NULL,
                  exponent = NULL, ticks = NULL, values = NULL, outside = NULL,
                  levels = NULL, at = NULL) {
  structure(list(type = "coord_z", field = column_name(substitute(field), "z"),
                 scale = check_scale(scale), base = check_base(base),
                 limits = check_limits(limits, position = TRUE),
                 tick_count = check_tick_count(tick_count), speed = check_speed(speed),
                 free = check_free(free, "z"), legend = check_legend(legend), axis = check_axis(axis),
                 decimals = check_decimals(decimals), short = check_short(short),
                 percent = check_percent(percent), reverse = check_reverse(reverse),
                 exponent = check_exponent(exponent),
                 ticks = check_ticks(ticks), values = check_values(values),
                 outside = check_outside(outside),
                 levels = check_class_levels(levels), at = check_class_cuts(at)),
            class = "gog_atom")
}

#' View a 3-D plot from an angle.
#'
#' Giving `z` a column makes a plot three-dimensional: it is one more channel,
#' not a different chart type. `space()` sets the angle that plot is *viewed*
#' from. The angle belongs to the space, as `polar()`'s start angle does. It maps
#' no column, so it is not a channel. Omit it and a 3-D
#' plot takes a default view from above and to one side that shows all three
#' axes.
#'
#' A network whose nodes `layout()` places is drawn in the cube the same way:
#' `space()` in place of `network()` computes the placement in three directions.
#' Its box has no numbers, because the positions are the graph's, not the data's.
#'
#' @param turn Degrees the scene is turned around the vertical axis — which side
#'   you view the scene from. Default 30.
#' @param tilt Degrees the eye is lifted above the floor — how steeply you look
#'   down. Default 25.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # Three measurements of each flower, in a cube turned 60 degrees.
#' p <- data(iris) + point + x(Sepal.Length) + y(Sepal.Width) + z(Petal.Length) +
#'   color(Species) + space(turn = 60)
#'
#' # A network in the cube.
#' links <- data.frame(from = c("Ann", "Ann", "Bob", "Cy"), to = c("Bob", "Cy", "Cy", "Dee"))
#' q <- data(links) + edge * layout(from, to) + point * layout(from, to) + space()
#' @export
space <- function(turn = 30, tilt = 25) {
  structure(list(type = "coord_space",
                 turn = degrees(turn, "space", "turn"),
                 tilt = degrees(tilt, "space", "tilt")),
            class = "gog_atom")
}

#' Bend the plane into a circle.
#'
#' The polar coordinate space. `x` becomes the **angle** and `y` the **radius**,
#' so the categories along the bottom of a bar chart go around the circle in a
#' rose chart. Nothing else about the sentence changes: `bar * count +
#' x(month)` draws a bar chart on its own and a rose chart with `polar()`, from
#' the same words.
#'
#' The angular axis is *periodic* — one turn spans exactly the fitted range of
#' `x`, so the end of the range meets its start with no gap. Angles run
#' clockwise from twelve o'clock.
#'
#' @param start Degrees clockwise from the top where the circle begins. `0`
#'   (the default) starts the axis at twelve o'clock; `-22.5` centers the first
#'   of eight categories there instead of starting it there.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # Counts of cars by number of cylinders, bent into a circle.
#' p <- data(mtcars) + bar * count + x(cyl) + polar()
#' @export
polar <- function(start = 0) {
  structure(list(type = "coord_polar", start = degrees(start, "polar", "start")),
            class = "gog_atom")
}

#' Pack the panel with nested regions.
#'
#' The nested coordinate space, and the treemap is what it draws. Every row's
#' measure becomes an **area** rather than a length, and the areas partition the
#' panel: a region's share of the picture is its share of the total.
#'
#' The mark, the statistic and the channels stay the same, which is what makes
#' this a space and not a chart type. `bar * sum * stack + y(revenue) +
#' color(region)` is a stacked bar on its own, and a pie with `polar()`. Here the
#' same sentence without `stack` is a treemap: the packing gives every region its
#' own place, so `stack` has nothing to do and is refused.
#'
#' A packed panel has **no axes**: its two directions carry no variable, and two
#' neighboring regions are not near each other in the data. So there is nothing
#' to label and nothing to tick, and the color legend is what decodes the
#' regions. Bind a position to split the packing one level further — each
#' category gets a region of its own and its rows are packed inside it. The bar
#' may be written upright or on its side: `x(region) + y(revenue)` and
#' `x(revenue) + y(region)` draw the same packing, because a packing has no
#' direction. Only the two jobs remain: the category a bar belongs to, and how
#' much it measures.
#'
#' `dodge`, `stack` and `jitter` are refused here: they decide what happens when
#' two marks land in the same place, and in a packing none can.
#'
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # Each class aboard the Titanic as an area in proportion to its people.
#' titanic <- as.data.frame(Titanic)
#' p <- data(titanic) + bar * sum + y(Freq) + color(Class) + nest()
#' @export
nest <- function() {
  structure(list(type = "coord_nest"), class = "gog_atom")
}

#' View the sphere itself.
#'
#' The globe coordinate space. `x` is **longitude** and `y` is **latitude**,
#' both in degrees, and each mark is drawn at its place on the sphere's surface.
#' The marks that draw on a [map()] draw here. `point` is a place, `path` is a
#' route bending along great circles, and `text` is a name at a place. `rule`
#' draws a line at one coordinate (a meridian from pole to pole, or a parallel
#' all the way around), and `zone` with `group()` fills each region of a
#' boundary. `bar` with `z()` also draws here, as a spike at each place. The
#' graticule, the grid of meridians and parallels, is the panel grid, turned off
#' like any other with `theme(grid = "none")`.
#'
#' A globe shows one half of the earth. `turn` and `tilt` name the place the
#' view faces, in the words `space()` already uses: `globe(turn = 178,
#' tilt = -18)` puts Fiji at the center of the disk. Any `turn` is accepted:
#' 538 faces the same place as 178. `tilt` is a latitude and stops at the
#' poles. Rows on the far half are hidden behind the sphere, and gog says how
#' many rather than dropping them in silence. On a web page, dragging the globe
#' turns it.
#'
#' A region with no value in the column on `color()` is drawn in light gray, and
#' the legend names that gray "no data". `text` with `group()` writes one label
#' in each region, as it does on a `map()`.
#'
#' Both positions are used for the place. A `bar` can still measure along the
#' radius with `z()`, one spike for each row; any other quantity goes on
#' `size()` or `color()`. A spike's length is its value, measured from the
#' surface. `z(<column>, scale = "power", exponent = 0.5)` sets the length
#' in proportion to the square root of the value instead, which shortens the
#' longest spikes the most. A log scale is refused on a spike: the surface stands for zero, and a
#' log scale has no zero. A spike is 2.5 pixels wide: `style(size = 1)` sets
#' another width, and `size(<column>)` gives each spike the width of its row.
#'
#' Where many rows share one place, `zone * bin` cuts the globe into cells of
#' longitude and latitude, the same cells it cuts on a flat plot and on a
#' [map()], and colors each cell by the number of rows in it. `zone * density`
#' estimates the density along the earth's surface. `bar * bin` draws a spike
#' in each cell instead, its length the number of rows there, and
#' `bar * bin * mean + z(<column>)` draws the mean of a column. A spike is one
#' line, so it holds one value: a `color()` split and `* stack` are refused,
#' and `| facet()` or `play()` draws each group on its own globe or in its own
#' frame. `surface * density(levels = 6)` raises the bands of the density
#' along the radius instead, each to the lower of its two levels; turn the globe so
#' the bands are near its edge to see their height. Hexagons,
#' `bin(tiling = "hex")`, are refused on a globe.
#'
#' @param turn Degrees of longitude the view faces. Default 0.
#' @param tilt Degrees of latitude the view faces, -90 to 90. Default 0.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # Earthquakes near Fiji, on a globe turned to face them.
#' p <- data(quakes) + point + x(long) + y(lat) + globe(turn = 178, tilt = -18)
#' # The same earthquakes, counted in cells of longitude and latitude.
#' q <- data(quakes) + zone * bin + x(long) + y(lat) + globe(turn = 178, tilt = -18)
#' # A spike for each earthquake, its length in proportion to the square root
#' # of the stations that recorded it.
#' s <- data(quakes) + bar + x(long) + y(lat) +
#'   z(stations, scale = "power", exponent = 0.5) + globe(turn = 178, tilt = -18)
#' @export
globe <- function(turn = 0, tilt = 0) {
  structure(list(type = "coord_globe",
                 turn = degrees(turn, "globe", "turn"),
                 tilt = degrees(tilt, "globe", "tilt")),
            class = "gog_atom")
}

#' The network space, where the nodes that `layout()` places are drawn flat.
#'
#' A layout's positions are the graph's, not the data's, so this space draws no
#' axes, no ticks and no grid: there is nothing there for them to number.  A
#' `layout` is the only thing drawn in it.
#'
#' To draw the network in three dimensions, write `space()` in place of
#' `network()`: `space(turn = 30, tilt = 25)` computes the placement in a cube and
#' draws it from that angle.  On a web page, dragging turns the cube.
#'
#' @param turn Not taken: `network()` is flat, so it has no angle to view it
#'   from. gog refuses it and names `space(turn = , tilt = )`, the cube.
#' @param tilt Not taken, for the same reason.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' links <- data.frame(from = c("Ann", "Ann", "Bob", "Cy", "Dee"),
#'                     to   = c("Bob", "Cy", "Cy", "Dee", "Ann"))
#' p <- data(links) + edge * layout(from, to) + point * layout(from, to) + network()
#'
#' # The same network in a cube, turned and tilted to give it depth.
#' q <- data(links) + edge * layout(from, to) + point * layout(from, to) +
#'   space(turn = 35, tilt = 20)
#' @export
network <- function(turn = NULL, tilt = NULL) {
  # `network()` is flat, and its cube is written `space()`. A number given here
  # is sent on, and the engine refuses it toward `space()` with the same angles,
  # in the one message all four bindings show; anything else is refused here,
  # toward the same place, since it cannot be sent.
  for (angle in list(turn, tilt)) {
    if (!is.null(angle) && !(is.numeric(angle) && length(angle) == 1L)) {
      stop("gog: `network()` draws the network flat and takes no viewing angle. For the cube, write `space()` in its place, as in `space(30, 25)`.", call. = FALSE)
    }
  }
  structure(list(type = "coord_network", turn = turn, tilt = tilt),
            class = "gog_atom")
}

#' Flatten the sphere onto the page.
#'
#' The cartographic coordinate space. `x` is **longitude** and `y` is
#' **latitude**, both in degrees, and the projection decides where each place
#' lands. Nothing else about the sentence changes: `point` is a place, `path` is a
#' route through places in the table's order, `text` is a name at a place, and
#' `rule` spans the axis it does not name, which on a map is a meridian or a
#' parallel.
#'
#' Both positions are used for the place, so a mark that measures along an axis
#' has none left. Carry a quantity on another channel instead. `size(<column>)` gives
#' the proportional-symbol map and `color(<column>)` shades each place, which is
#' what cartography does once the two axes are gone.
#'
#' A sphere cannot be laid flat without giving something up, and area and angle
#' cannot both survive. `preserve` names which one does:
#'
#' * `"area"` -- every region is drawn with an area in proportion to its true
#'   size. The
#'   default, because a map is usually read by area: a projection that inflates
#'   Greenland says something false about the number inside it. Reaches both
#'   poles.
#' * `"angle"` -- every small shape keeps its true form, and areas are distorted
#'   instead. Uses Mercator, so Greenland is drawn as large as Africa, which is
#'   fourteen times larger. On Mercator the poles are infinitely far away, so the
#'   map stops at 85.05 degrees of latitude. A row beyond that is drawn at the
#'   edge, and gog says how many were.
#'
#' With `"area"`, a map of 180 degrees of longitude or less is centered on the
#' middle of the part it shows, so a country or a continent is drawn upright. It
#' uses the Lambert azimuthal equal-area projection. A wider map uses the Equal
#' Earth projection.
#'
#' With "area", a map of the world shows the whole earth inside its own edge,
#' with a line every 30 degrees. On a smaller part of the earth, the frame is a
#' rectangle. The axis labels give each direction
#' as a letter, N, S, E or W, so the axes have no names unless `x_label()` or
#' `y_label()` writes them. A longitude may be counted past 180, so 190 is the
#' place at -170. An image that holds only maps is no taller than the
#' maps need, unless `theme(height = )` sets its height.
#'
#' `limits` on `x` and `y`, in degrees, chooses the part of the earth to draw. A
#' region or an outline that crosses the edge of the map is cut there and keeps
#' its shape. The ones outside the map are left out, and gog says how many.
#' Longitude `limits` that cover 360 degrees draw the whole earth with their middle
#' in the middle of the map: `limits = c(-30, 330)` puts the Pacific there.
#'
#' `zone` with `group()` fills each region of a boundary, such as a country.
#' When it has no color of its own and other layers are drawn with it, it is
#' light gray, as land under their marks. A region with no value in the column
#' on `color()` is drawn in the same gray, and the legend names that gray "no
#' data". `text` with `group()` writes one label in each region, at the place
#' where the region is widest. gog leaves out a label that would cover a larger
#' region's label or be cut by the edge of the map, and a message counts them.
#'
#' The panel is shaped by the projection rather than by the page, so
#' `theme(ratio = )` is refused here: an equal-area map stretched to fit a box is
#' no longer equal-area, though it still looks like a map. `free = TRUE` on `x`
#' or `y` is refused for the same reason. Draw one map for each part instead, and
#' join them with `|`.
#'
#' Where many rows share one place, `zone * bin` cuts the map into cells of
#' longitude and latitude, the same cells it cuts on a flat plot, and colors each
#' cell by the number of rows in it. The projection bends each cell as it bends a
#' border. `zone * bin * density` divides each count by the cell's area on the
#' earth, so a cell near a pole can be compared with one at the equator, and
#' `zone * density` estimates the density along the earth's surface. Hexagons,
#' `bin(tiling = "hex")`, are refused on a map.
#'
#' @param preserve What the flattening keeps: `"area"` or `"angle"`.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # Earthquakes near Fiji, at their longitude and latitude.
#' p <- data(quakes) + point + x(long) + y(lat) + map()
#'
#' # The same earthquakes, counted in cells of longitude and latitude.
#' q <- data(quakes) + zone * bin + x(long) + y(lat) + map(preserve = "angle")
#'
#' # A map of a wider part of the earth than the places cover.
#' r <- data(quakes) + point + x(long, limits = c(160, 195)) +
#'   y(lat, limits = c(-45, -5)) + map()
#' @export
map <- function(preserve = "area") {
  # Validated at the line the caller wrote, rather than at the wire. The engine
  # checks it too — a rule implemented in one binding is a rule the other three
  # get wrong — but a reader is owed the error where they typed it.
  if (!is.character(preserve) || length(preserve) != 1L ||
      !preserve %in% c("area", "angle")) {
    stop("gog: `map(preserve = )` takes \"area\" or \"angle\". ",
         "\"area\" keeps every region's true size, which is what a map read by ",
         "area needs; \"angle\" keeps every small shape's true form and pays for ",
         "it in area. A sphere cannot do both.", call. = FALSE)
  }
  structure(list(type = "coord_map", preserve = preserve), class = "gog_atom")
}

# ---------------------------------------------------------------------------
# Layer-scoped channel atoms — bind to the nearest preceding mark
# ---------------------------------------------------------------------------

#' Map fill/stroke color to a column.
#'
#' On a `map()` or a `globe()`, a region that `zone` fills stays on the map when
#' it has no value in this column. It is drawn in light gray, and the legend
#' names that gray "no data".
#'
#' @param limits  For a continuous column, the two ends of the color scale,
#'   as `c(low, high)`. `NA` on either end leaves that end fitted to the data.
#'   A row outside the limits is left out before any transform runs. A value a
#'   transform computes, such as a mean or a count, is compared with the limits
#'   after it is computed. Either way a message says how many are left out.
#'   Layers that map the same column share one scale, fitted over all of them,
#'   so their bindings give the same `limits`, `outside`, `scale`, `reverse`,
#'   `levels` and `at`.
#' @param field  Column to bind (bare name).  Text picks colors from the
#'   palette; a number runs along a sequential ramp.
#' @inheritParams x
#' @param scale  `"linear"` (the default), `"log"` or `"power"`. `"time"` and `"category"`
#'   are accepted only when the column already holds dates or categories, and
#'   there they change nothing; to color numbers as categories, store them as
#'   text or as a factor first. On a log scale, equal ratios get equal steps of
#'   color (1 to 10 is the same step as 10 to 100), and the legend still shows
#'   the column's own values.
#' @param base  Base of a `"log"` scale; 10 unless given. The base does not
#'   change the picture: the scale is fitted to its own range, and the legend
#'   shows the same values whatever the base.
#' @param exponent  The exponent of a `"power"` scale, a number greater than 0,
#'   and required with it. Each value is read at its power: 0.5 is the square
#'   root, which tells the small values apart. The legend still shows the
#'   column's own values.
#' @param legend  `FALSE` leaves this column's legend out of the plot. The column
#'   is still mapped; only the legend that decodes it is not drawn, for a plot that
#'   says the same thing another way, such as names written at the ends of the
#'   lines.
#' @param tick_count  Not taken: only a position, `x`, `y` or `z`, has an axis
#'   with ticks to count. gog refuses it here.
#' @param ticks  Not taken: only a position, `x`, `y` or `z`, has an axis with
#'   ticks to place. gog refuses it here.
#' @param speed  Not taken: only `play` changes the plot over time, so only
#'   `play` has a speed. gog refuses it and says to write it in `play()`.
#' @param free  Not taken: `free` fits an axis to each panel's own rows, and only
#'   a position, `x`, `y` or `z`, has an axis. gog refuses it here and says to
#'   write it on a position.
#' @param axis  Not taken: only a position, `x`, `y` or `z`, draws an axis. gog
#'   refuses it here and names the three positions.
#' @param reverse  `TRUE` runs the scale from its high end to its low end: the
#'   largest value takes the ramp's first color, is drawn smallest, or is drawn
#'   faintest. The legend still lists the values in their own order. Only on a
#'   column of numbers; to choose the colors of categories, name them in
#'   `palette()`.
#' @param decimals  How many decimal places each number in the legend is
#'   printed with, a whole number from 0 to 10.
#' @param short  `TRUE` writes each number in the legend short, with K, M, B or
#'   T, as `label()` does.
#' @param percent  `TRUE` writes each number in the legend as a percent: 0.25 is
#'   25%. Not with `short`.
#' @param values  Not taken: a color is chosen with `palette()`, which can name
#'   each category's color, as `palette(c(Asia = "tomato", Europe = "steelblue"))`.
#'   gog refuses it here and points there.
#' @param outside  What becomes of a value outside `limits`. `"drop"`, the
#'   default, leaves it out. `"end"` keeps it, painted in the color of the end it
#'   passed, and the legend writes "less than or equal to" or "greater than or
#'   equal to", as a sign, before that end's value. Only with `limits`.
#' @param levels  About how many classes to cut the color scale into, a whole
#'   number from 2 to 26: `levels = 5`. The cuts fall on round numbers, so there can
#'   be a few classes more or fewer. Every value in a class takes one color, and the
#'   legend is drawn in steps, with each value where the color changes. Only on a
#'   column of numbers or dates, and not together with `at`.
#' @param at  The values to cut the color scale at: `at = c(10, 15, 20, 30)` makes
#'   five classes. A value on a cut belongs to the class above it. On a column of
#'   dates, give dates. Not together with `levels`. When `size` or `opacity` cuts the
#'   same column at the same values, one legend shows both.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # A category: one color for each species, and a legend.
#' p <- data(iris) + point + x(Sepal.Length) + y(Petal.Length) + color(Species)
#'
#' # A number: colors that run from low to high.
#' q <- data(mtcars) + point + x(wt) + y(mpg) + color(hp)
#'
#' # The same numbers in classes, cut at round numbers or where you say.
#' r <- data(mtcars) + point + x(wt) + y(mpg) + color(hp, levels = 4)
#' s <- data(mtcars) + point + x(wt) + y(mpg) + color(hp, at = c(100, 200))
#' @export
color <- function(field, scale = NULL, base = NULL, limits = NULL, tick_count = NULL,
                  speed = NULL, free = FALSE, legend = NULL, axis = NULL,
                  decimals = NULL, short = NULL, percent = NULL, reverse = NULL,
                  exponent = NULL, ticks = NULL, values = NULL, outside = NULL,
                  levels = NULL, at = NULL) {
  structure(list(type = "color", field = column_name(substitute(field), "color", settable = TRUE),
                 scale = check_scale(scale), base = check_base(base),
                 limits = check_limits(limits), tick_count = check_tick_count(tick_count),
                 speed = check_speed(speed), free = check_free(free),
                 legend = check_legend(legend), axis = check_axis(axis),
                 decimals = check_decimals(decimals), short = check_short(short),
                 percent = check_percent(percent), reverse = check_reverse(reverse),
                 exponent = check_exponent(exponent),
                 ticks = check_ticks(ticks), values = check_values(values),
                 outside = check_outside(outside),
                 levels = check_class_levels(levels), at = check_class_cuts(at)),
            class = "gog_atom")
}

#' The British spelling of \code{color()}, refused with direction.
#'
#' gog writes American English and accepts one spelling of each word.  ggplot2
#' accepts both \code{colour} and \code{color}, so a ggplot2 user may type
#' \code{colour}.  If gog did not export it, R would answer "could not find
#' function", which does not say what to write.  So \code{colour()} exists only
#' to refuse, and its error names \code{color()}.
#'
#' @param ... Ignored.  The call is always refused.
#' @return Nothing: it always signals an error that names `color()`.
#' @examples
#' # gog spells it `color`, and the error says so.
#' try(colour(Species))
#' @export
colour <- function(...) {
  stop("gog: there is no `colour()` channel. gog spells it `color(<column>)`: ",
       "American English is the grammar's only spelling, and unlike ggplot2 ",
       "there is no British alternative.", call. = FALSE)
}

#' Split a layer into groups without coloring them.
#'
#' \code{group()} splits the rows by a column.  A \code{line} or \code{path}
#' then draws one stroke for each group, and \code{stack} or \code{dodge} has
#' groups to place.  Unlike \code{color()}, it draws every group the same way
#' and adds no legend.
#'
#' It takes one column.  To split the rows by two, give the second a channel of
#' its own: \code{group(country) + color(era)} draws one line for each country
#' in each era.
#'
#' On a `map()` or a `globe()`, the rows of one group are the outline of one
#' region: `zone` fills it, and `text` writes one label in it.
#'
#' @param field  Column to group by, as a bare name.
#' @param legend  Not taken: `group` splits without encoding anything, so it
#'   draws no legend. gog refuses it here and names the five channels that do.
#' @param scale,base,limits,exponent  Not taken: this channel distinguishes categories
#'   rather than measuring them, so there is no scale or range along it. gog
#'   refuses each of them here.
#' @param tick_count  Not taken: only a position, `x`, `y` or `z`, has an axis
#'   with ticks to count. gog refuses it here.
#' @param ticks  Not taken: only a position, `x`, `y` or `z`, has an axis with
#'   ticks to place. gog refuses it here.
#' @param speed  Not taken: only `play` changes the plot over time, so only
#'   `play` has a speed. gog refuses it and says to write it in `play()`.
#' @param free  Not taken: `free` fits an axis to each panel's own rows, and only
#'   a position, `x`, `y` or `z`, has an axis. gog refuses it here and says to
#'   write it on a position.
#' @param values  Not taken: only `shape` and `pattern` choose a glyph or a
#'   pattern for each category. gog refuses it here.
#' @param outside  Not taken: only a `color`, `size` or `opacity` that measures a
#'   number has a range for a value to be outside of. gog refuses it here.
#' @param levels,at  Not taken: only a `color`, `size` or `opacity` that measures a
#'   number is drawn in classes. gog refuses each of them here.
#' @return A `gog_atom` added to a plot with `+`.
#' @param axis  Not taken: only a position, `x`, `y` or `z`, draws an axis. gog
#'   refuses it here and names the three positions.
#' @param reverse  Not taken: only a position, or a `color`, `size` or `opacity`
#'   that measures a number, has a scale to turn around. gog refuses it here.
#' @param decimals  Not taken: this channel tells categories apart and prints
#'   no numbers. gog refuses it when the plot is drawn.
#' @param short  Not taken, for the same reason.
#' @param percent  Not taken, for the same reason.
#' @examples
#' # One line for each tree, all drawn in one color.
#' p <- data(Orange) + line + x(age) + y(circumference) + group(Tree)
#' @export
group <- function(field, scale = NULL, base = NULL, limits = NULL, tick_count = NULL,
                  speed = NULL, free = FALSE, legend = NULL, axis = NULL,
                  decimals = NULL, short = NULL, percent = NULL, reverse = NULL,
                  exponent = NULL, ticks = NULL, values = NULL, outside = NULL,
                  levels = NULL, at = NULL) {
  structure(list(type = "group", field = column_name(substitute(field), "group"),
                 scale = check_scale(scale), base = check_base(base),
                 limits = check_limits(limits), tick_count = check_tick_count(tick_count),
                 speed = check_speed(speed), free = check_free(free),
                 legend = check_legend(legend), axis = check_axis(axis),
                 decimals = check_decimals(decimals), short = check_short(short),
                 percent = check_percent(percent), reverse = check_reverse(reverse),
                 exponent = check_exponent(exponent),
                 ticks = check_ticks(ticks), values = check_values(values),
                 outside = check_outside(outside),
                 levels = check_class_levels(levels), at = check_class_cuts(at)),
            class = "gog_atom")
}

#' Map a continuous column to the size of a point, a text label or a stroke.
#'
#' On `point` it is the radius, and on `text` the size of the letters. On
#' `edge`, `interval` and `rule`, which draw one stroke for each row, it is the
#' width of each stroke, and so it is on a `bar` drawn as a spike, which is a
#' line: on a `globe()`, and in `space()` when `x` or `y` holds numbers that no
#' transform cuts into cells. A solid bar refuses it. On `line`, `step` and `path`, which join many rows into
#' one stroke, the width changes along the stroke, each piece taking the width of
#' the rows it joins. A larger value draws a larger mark, and a legend decodes
#' the sizes. To give every mark of a layer one size instead, write the setting
#' `style(size = 6)`.
#'
#' @inheritParams x
#' @param base  Base of a `"log"` scale; 10 unless given. The base does not
#'   change the picture: the scale is fitted to its own range, and the legend
#'   shows the same values whatever the base.
#' @param exponent  The exponent of a `"power"` scale, a number greater than 0,
#'   and required with it. Each value is read at its power: 0.5 is the square
#'   root, which tells the small values apart. The legend still shows the
#'   column's own values.
#' @param scale  `"linear"` (the default), `"log"` or `"power"`. `"time"` is accepted only
#'   on a column of dates, where it changes nothing. `"category"` is refused,
#'   since this channel needs numbers.
#' @param limits  The two ends of the size scale, as `c(low, high)`. `NA` on
#'   either end leaves that end fitted to the data. A row outside the limits is
#'   left out before any transform runs. A value a transform computes, such as a
#'   mean or a count, is compared with the limits after it is computed. Either
#'   way a message says how many are left out. Layers that map the same
#'   column share one scale, fitted over all of them, so their bindings give the
#'   same `limits`,
#'   `outside`, `scale`, `reverse`, `levels` and `at`.
#' @param legend  `FALSE` leaves this column's legend out of the plot. The column
#'   is still mapped; only the legend that decodes it is not drawn, for a plot that
#'   says the same thing another way, such as names written at the ends of the
#'   lines.
#' @param tick_count  Not taken: only a position, `x`, `y` or `z`, has an axis
#'   with ticks to count. gog refuses it here.
#' @param ticks  Not taken: only a position, `x`, `y` or `z`, has an axis with
#'   ticks to place. gog refuses it here.
#' @param speed  Not taken: only `play` changes the plot over time, so only
#'   `play` has a speed. gog refuses it and says to write it in `play()`.
#' @param free  Not taken: `free` fits an axis to each panel's own rows, and only
#'   a position, `x`, `y` or `z`, has an axis. gog refuses it here and says to
#'   write it on a position.
#' @param axis  Not taken: only a position, `x`, `y` or `z`, draws an axis. gog
#'   refuses it here and names the three positions.
#' @param reverse  `TRUE` runs the scale from its high end to its low end: the
#'   largest value takes the ramp's first color, is drawn smallest, or is drawn
#'   faintest. The legend still lists the values in their own order. Only on a
#'   column of numbers; to choose the colors of categories, name them in
#'   `palette()`.
#' @param decimals  How many decimal places each number in the legend is
#'   printed with, a whole number from 0 to 10.
#' @param short  `TRUE` writes each number in the legend short, with K, M, B or
#'   T, as `label()` does.
#' @param percent  `TRUE` writes each number in the legend as a percent: 0.25 is
#'   25%. Not with `short`.
#' @param outside  What becomes of a value outside `limits`. `"drop"`, the
#'   default, leaves it out. `"end"` keeps it, drawn at the size of the end it
#'   passed, and the legend writes "less than or equal to" or "greater than or
#'   equal to", as a sign, before that end's value. Only with `limits`.
#' @param levels  About how many classes to cut the size scale into, a whole
#'   number from 2 to 26: `levels = 5`. The cuts fall on round numbers, so there can
#'   be a few classes more or fewer. Every value in a class takes one size, and the
#'   legend shows each class with its range of values beside it. Only on a column of
#'   numbers or dates, and not together with `at`.
#' @param at  The values to cut the size scale at: `at = c(100, 200)` makes three
#'   classes. A value on a cut belongs to the class above it, so 100 is in the class
#'   the legend writes as "100 to 200". On a column of dates, give dates. Not together
#'   with `levels`. When `color` cuts the same column at the same values, one legend
#'   shows both.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # Cars with more horsepower are drawn larger.
#' p <- data(mtcars) + point + x(wt) + y(mpg) + size(hp)
#'
#' # The same numbers in classes, cut where you say.
#' q <- data(mtcars) + point + x(wt) + y(mpg) + size(hp, at = c(100, 200))
#' @export
size <- function(field, scale = NULL, base = NULL, limits = NULL, tick_count = NULL,
                 speed = NULL, free = FALSE, legend = NULL, axis = NULL,
                  decimals = NULL, short = NULL, percent = NULL, reverse = NULL,
                  exponent = NULL, ticks = NULL, values = NULL, outside = NULL,
                  levels = NULL, at = NULL) {
  structure(list(type = "size", field = column_name(substitute(field), "size", settable = TRUE),
                 scale = check_scale(scale), base = check_base(base),
                 limits = check_limits(limits), tick_count = check_tick_count(tick_count),
                 speed = check_speed(speed), free = check_free(free),
                 legend = check_legend(legend), axis = check_axis(axis),
                 decimals = check_decimals(decimals), short = check_short(short),
                 percent = check_percent(percent), reverse = check_reverse(reverse),
                 exponent = check_exponent(exponent),
                 ticks = check_ticks(ticks), values = check_values(values),
                 outside = check_outside(outside),
                 levels = check_class_levels(levels), at = check_class_cuts(at)),
            class = "gog_atom")
}

#' Map a categorical column to the shape of each point.
#'
#' \code{shape()} draws each category with a different symbol: a circle, a
#' square, a triangle and so on.  A \code{scale} is refused, because there is no
#' distance between a circle and a square to measure.
#'
#' @param field  Column to bind to the glyph shape, as a bare name.
#' @param legend  `FALSE` leaves this column's legend out of the plot. The column
#'   is still mapped; only the legend that decodes it is not drawn, for a plot that
#'   says the same thing another way, such as names written at the ends of the
#'   lines.
#' @param scale,base,limits,exponent  Not taken: this channel distinguishes categories
#'   rather than measuring them, so there is no scale or range along it. gog
#'   refuses each of them here.
#' @param tick_count  Not taken: only a position, `x`, `y` or `z`, has an axis
#'   with ticks to count. gog refuses it here.
#' @param ticks  Not taken: only a position, `x`, `y` or `z`, has an axis with
#'   ticks to place. gog refuses it here.
#' @param speed  Not taken: only `play` changes the plot over time, so only
#'   `play` has a speed. gog refuses it and says to write it in `play()`.
#' @param free  Not taken: `free` fits an axis to each panel's own rows, and only
#'   a position, `x`, `y` or `z`, has an axis. gog refuses it here and says to
#'   write it on a position.
#' @param outside  Not taken: only a `color`, `size` or `opacity` that measures a
#'   number has a range for a value to be outside of. gog refuses it here.
#' @param levels,at  Not taken: only a `color`, `size` or `opacity` that measures a
#'   number is drawn in classes. gog refuses each of them here.
#' @return A `gog_atom` added to a plot with `+`.
#' @param axis  Not taken: only a position, `x`, `y` or `z`, draws an axis. gog
#'   refuses it here and names the three positions.
#' @param reverse  Not taken: only a position, or a `color`, `size` or `opacity`
#'   that measures a number, has a scale to turn around. gog refuses it here.
#' @param decimals  Not taken: this channel tells categories apart and prints
#'   no numbers. gog refuses it when the plot is drawn.
#' @param short  Not taken, for the same reason.
#' @param percent  Not taken, for the same reason.
#' @param values  Which glyph each category takes. Name each category's
#'   glyph, as `c(setosa = "triangle", versicolor = "square", virginica =
#'   "circle")`, or list the glyphs, as `c("triangle", "square")`, to hand them
#'   out in the column's order. The glyphs are `"circle"`, `"square"`,
#'   `"triangle"`, `"diamond"`, `"cross"`, `"star"` and `"wye"`. Once names are
#'   given, every category drawn needs one, and two categories may share a glyph.
#' @examples
#' # A different shape for each species.
#' p <- data(iris) + point + x(Sepal.Length) + y(Petal.Length) + shape(Species)
#'
#' # The glyph each species takes, chosen by name.
#' q <- data(iris) + point + x(Sepal.Length) + y(Petal.Length) +
#'   shape(Species, values = c(setosa = "triangle", versicolor = "square",
#'                             virginica = "circle"))
#' @export
shape <- function(field, scale = NULL, base = NULL, limits = NULL, tick_count = NULL,
                  speed = NULL, free = FALSE, legend = NULL, axis = NULL,
                  decimals = NULL, short = NULL, percent = NULL, reverse = NULL,
                  exponent = NULL, ticks = NULL, values = NULL, outside = NULL,
                  levels = NULL, at = NULL) {
  structure(list(type = "shape", field = column_name(substitute(field), "shape", settable = TRUE),
                 scale = check_scale(scale), base = check_base(base),
                 limits = check_limits(limits), tick_count = check_tick_count(tick_count),
                 speed = check_speed(speed), free = check_free(free),
                 legend = check_legend(legend), axis = check_axis(axis),
                 decimals = check_decimals(decimals), short = check_short(short),
                 percent = check_percent(percent), reverse = check_reverse(reverse),
                 exponent = check_exponent(exponent),
                 ticks = check_ticks(ticks), values = check_values(values),
                 outside = check_outside(outside),
                 levels = check_class_levels(levels), at = check_class_cuts(at)),
            class = "gog_atom")
}

#' Map texture to a categorical column --- like \code{shape}, for fills and
#' strokes.
#'
#' \code{pattern} tells categories apart by \emph{texture} rather than hue: on a
#' filled region (\code{bar}/\code{box}/\code{area}/\code{ribbon}/\code{zone})
#' each category gets its own fill texture, and on a stroke
#' (\code{line}/\code{step}/\code{interval}/\code{path}/\code{rule}/\code{edge})
#' its own stroke pattern.  It separates categories without color, so they stay distinct in a
#' gray printout or for a color-blind reader.  Using \code{pattern} and
#' \code{color} on the same column shows each category two ways, which is the
#' usual advice for accessible plots.  A \code{scale}
#' is refused: like \code{shape} it answers "which one?", not "how much?".
#'
#' Distinct from the \code{style(pattern = )} \emph{setting}, which fixes one
#' texture for the whole layer; \code{pattern()} \emph{maps} a column to several.
#' @param field  Column to bind to the texture, as a bare name.
#' @param legend  `FALSE` leaves this column's legend out of the plot. The column
#'   is still mapped; only the legend that decodes it is not drawn, for a plot that
#'   says the same thing another way, such as names written at the ends of the
#'   lines.
#' @param scale,base,limits,exponent  Not taken: this channel distinguishes categories
#'   rather than measuring them, so there is no scale or range along it. gog
#'   refuses each of them here.
#' @param tick_count  Not taken: only a position, `x`, `y` or `z`, has an axis
#'   with ticks to count. gog refuses it here.
#' @param ticks  Not taken: only a position, `x`, `y` or `z`, has an axis with
#'   ticks to place. gog refuses it here.
#' @param speed  Not taken: only `play` changes the plot over time, so only
#'   `play` has a speed. gog refuses it and says to write it in `play()`.
#' @param free  Not taken: `free` fits an axis to each panel's own rows, and only
#'   a position, `x`, `y` or `z`, has an axis. gog refuses it here and says to
#'   write it on a position.
#' @param outside  Not taken: only a `color`, `size` or `opacity` that measures a
#'   number has a range for a value to be outside of. gog refuses it here.
#' @param levels,at  Not taken: only a `color`, `size` or `opacity` that measures a
#'   number is drawn in classes. gog refuses each of them here.
#' @return A `gog_atom` added to a plot with `+`.
#' @param axis  Not taken: only a position, `x`, `y` or `z`, draws an axis. gog
#'   refuses it here and names the three positions.
#' @param reverse  Not taken: only a position, or a `color`, `size` or `opacity`
#'   that measures a number, has a scale to turn around. gog refuses it here.
#' @param decimals  Not taken: this channel tells categories apart and prints
#'   no numbers. gog refuses it when the plot is drawn.
#' @param short  Not taken, for the same reason.
#' @param percent  Not taken, for the same reason.
#' @param values  Which pattern each category takes. Name each category's
#'   pattern, as `c(North = "solid", South = "dotted")`, or list the patterns,
#'   as `c("solid", "dotted")`, to hand them out in the column's order. A stroke
#'   (`line`, `step`, `interval`, `path`, `rule`, `edge`) takes `"solid"`,
#'   `"dashed"`, `"dotted"`, `"dotdash"` and `"longdash"`; a fill (`bar`, `box`,
#'   `area`, `ribbon`, `zone`) takes `"solid"`, `"hatch"`, `"crosshatch"`,
#'   `"stripes"`, `"grid"` and `"dots"`. Once names are given, every category
#'   drawn needs one, and two categories may share a pattern.
#' @examples
#' # A different hatch for each species, so the bars differ without color.
#' p <- data(iris) + bar * mean + x(Species) + y(Petal.Length) + pattern(Species)
#'
#' # The texture each species takes, chosen by name.
#' q <- data(iris) + bar * mean + x(Species) + y(Petal.Length) +
#'   pattern(Species, values = c(setosa = "solid", versicolor = "stripes",
#'                               virginica = "dots"))
#' @export
pattern <- function(field, scale = NULL, base = NULL, limits = NULL, tick_count = NULL,
                    speed = NULL, free = FALSE, legend = NULL, axis = NULL,
                  decimals = NULL, short = NULL, percent = NULL, reverse = NULL,
                  exponent = NULL, ticks = NULL, values = NULL, outside = NULL,
                  levels = NULL, at = NULL) {
  structure(list(type = "pattern", field = column_name(substitute(field), "pattern", settable = TRUE),
                 scale = check_scale(scale), base = check_base(base),
                 limits = check_limits(limits), tick_count = check_tick_count(tick_count),
                 speed = check_speed(speed), free = check_free(free),
                 legend = check_legend(legend), axis = check_axis(axis),
                 decimals = check_decimals(decimals), short = check_short(short),
                 percent = check_percent(percent), reverse = check_reverse(reverse),
                 exponent = check_exponent(exponent),
                 ticks = check_ticks(ticks), values = check_values(values),
                 outside = check_outside(outside),
                 levels = check_class_levels(levels), at = check_class_cuts(at)),
            class = "gog_atom")
}

#' Map opacity to a continuous column.
#'
#' A larger value draws a more solid mark, and a smaller one a fainter mark. On
#' `line`, `step` and `path`, which join many rows into one stroke, the opacity
#' changes along the stroke. To set one opacity for the whole layer instead,
#' write the setting `style(opacity = 0.5)`.
#'
#' @inheritParams x
#' @param base  Base of a `"log"` scale; 10 unless given. The base does not
#'   change the picture: the scale is fitted to its own range, and the legend
#'   shows the same values whatever the base.
#' @param exponent  The exponent of a `"power"` scale, a number greater than 0,
#'   and required with it. Each value is read at its power: 0.5 is the square
#'   root, which tells the small values apart. The legend still shows the
#'   column's own values.
#' @param scale  `"linear"` (the default), `"log"` or `"power"`. `"time"` is accepted only
#'   on a column of dates, where it changes nothing. `"category"` is refused,
#'   since this channel needs numbers.
#' @param limits  The two ends of the scale, as `c(low, high)`. `NA` on either
#'   end leaves that end fitted to the data. A row outside the limits is left out
#'   before any transform runs. A value a transform computes, such as a mean or a
#'   count, is compared with the limits after it is computed. Either way a
#'   message says how many are left out. Layers that map the same column
#'   share one scale, fitted over all of them, so their bindings give the same
#'   `limits`,
#'   `outside`, `scale`, `reverse`, `levels` and `at`.
#' @param legend  `FALSE` leaves this column's legend out of the plot. The column
#'   is still mapped; only the legend that decodes it is not drawn, for a plot that
#'   says the same thing another way, such as names written at the ends of the
#'   lines.
#' @param tick_count  Not taken: only a position, `x`, `y` or `z`, has an axis
#'   with ticks to count. gog refuses it here.
#' @param ticks  Not taken: only a position, `x`, `y` or `z`, has an axis with
#'   ticks to place. gog refuses it here.
#' @param speed  Not taken: only `play` changes the plot over time, so only
#'   `play` has a speed. gog refuses it and says to write it in `play()`.
#' @param free  Not taken: `free` fits an axis to each panel's own rows, and only
#'   a position, `x`, `y` or `z`, has an axis. gog refuses it here and says to
#'   write it on a position.
#' @param axis  Not taken: only a position, `x`, `y` or `z`, draws an axis. gog
#'   refuses it here and names the three positions.
#' @param reverse  `TRUE` runs the scale from its high end to its low end: the
#'   largest value takes the ramp's first color, is drawn smallest, or is drawn
#'   faintest. The legend still lists the values in their own order. Only on a
#'   column of numbers; to choose the colors of categories, name them in
#'   `palette()`.
#' @param decimals  How many decimal places each number in the legend is
#'   printed with, a whole number from 0 to 10.
#' @param short  `TRUE` writes each number in the legend short, with K, M, B or
#'   T, as `label()` does.
#' @param percent  `TRUE` writes each number in the legend as a percent: 0.25 is
#'   25%. Not with `short`.
#' @param outside  What becomes of a value outside `limits`. `"drop"`, the
#'   default, leaves it out. `"end"` keeps it, drawn at the opacity of the end it
#'   passed, and the legend writes "less than or equal to" or "greater than or
#'   equal to", as a sign, before that end's value. Only with `limits`.
#' @param levels  About how many classes to cut the opacity scale into, a whole
#'   number from 2 to 26: `levels = 5`. The cuts fall on round numbers, so there can
#'   be a few classes more or fewer. Every value in a class takes one opacity, and the
#'   legend shows each class with its range of values beside it. Only on a column of
#'   numbers or dates, and not together with `at`.
#' @param at  The values to cut the opacity scale at: `at = c(100, 200)` makes three
#'   classes. A value on a cut belongs to the class above it, so 100 is in the class
#'   the legend writes as "100 to 200". On a column of dates, give dates. Not together
#'   with `levels`. When `color` cuts the same column at the same values, one legend
#'   shows both.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # Cars with more horsepower are drawn more opaque.
#' p <- data(mtcars) + point + x(wt) + y(mpg) + opacity(hp)
#'
#' # The same numbers in classes, cut where you say.
#' q <- data(mtcars) + point + x(wt) + y(mpg) + opacity(hp, at = c(100, 200))
#' @export
opacity <- function(field, scale = NULL, base = NULL, limits = NULL, tick_count = NULL,
                    speed = NULL, free = FALSE, legend = NULL, axis = NULL,
                  decimals = NULL, short = NULL, percent = NULL, reverse = NULL,
                  exponent = NULL, ticks = NULL, values = NULL, outside = NULL,
                  levels = NULL, at = NULL) {
  structure(list(type = "opacity", field = column_name(substitute(field), "opacity", settable = TRUE),
                 scale = check_scale(scale), base = check_base(base),
                 limits = check_limits(limits), tick_count = check_tick_count(tick_count),
                 speed = check_speed(speed), free = check_free(free),
                 legend = check_legend(legend), axis = check_axis(axis),
                 decimals = check_decimals(decimals), short = check_short(short),
                 percent = check_percent(percent), reverse = check_reverse(reverse),
                 exponent = check_exponent(exponent),
                 ticks = check_ticks(ticks), values = check_values(values),
                 outside = check_outside(outside),
                 levels = check_class_levels(levels), at = check_class_cuts(at)),
            class = "gog_atom")
}

#' Draw a column's values as text labels — the \code{text} mark's content.
#'
#' \code{label} supplies the string a \code{text} mark draws, the way \code{x}
#' and \code{y} supply its position: \code{text + x(a) + y(b) + label(name)}.  A
#' column of text is drawn as it is, and a column of numbers is formatted.  It is \code{text}'s
#' required channel — no other mark accepts it, so a scatter plot with labels
#' is two layers: \code{point + text}.  A \code{scale} is refused: a label is
#' content, like \code{shape}, not a magnitude to run a scale along.
#' @param field  Column whose values are drawn as the text, as a bare name.
#' @param legend  Not taken: a label is read where it is written, so it draws
#'   no legend. gog refuses it here and names the five channels that do.
#' @param scale,base,limits,exponent  Not taken: `label` writes each value as text rather
#'   than measuring it, so there is no scale or range along it. gog refuses each
#'   of them here.
#' @param tick_count  Not taken: only a position, `x`, `y` or `z`, has an axis
#'   with ticks to count. gog refuses it here.
#' @param ticks  Not taken: only a position, `x`, `y` or `z`, has an axis with
#'   ticks to place. gog refuses it here.
#' @param speed  Not taken: only `play` changes the plot over time, so only
#'   `play` has a speed. gog refuses it and says to write it in `play()`.
#' @param free  Not taken: `free` fits an axis to each panel's own rows, and only
#'   a position, `x`, `y` or `z`, has an axis. gog refuses it here and says to
#'   write it on a position.
#' @param values  Not taken: only `shape` and `pattern` choose a glyph or a
#'   pattern for each category. gog refuses it here.
#' @param outside  Not taken: only a `color`, `size` or `opacity` that measures a
#'   number has a range for a value to be outside of. gog refuses it here.
#' @param levels,at  Not taken: only a `color`, `size` or `opacity` that measures a
#'   number is drawn in classes. gog refuses each of them here.
#' @return A `gog_atom` added to a plot with `+`.
#' @param axis  Not taken: only a position, `x`, `y` or `z`, draws an axis. gog
#'   refuses it here and names the three positions.
#' @param reverse  Not taken: only a position, or a `color`, `size` or `opacity`
#'   that measures a number, has a scale to turn around. gog refuses it here.
#' @param decimals  How many decimal places each number is printed with, a
#'   whole number from 0 to 10: `label(life, decimals = 1)` prints 70.72848 as
#'   70.7. The places are fixed, so 77 prints as 77.0 and a column of labels
#'   reads as one column of figures. A column of text has nothing to round.
#' @param short  `TRUE` writes a large number short, with K for thousands, M for
#'   millions, B for billions and T for trillions:
#'   `label(population, short = TRUE)` prints 3811953827 as 3.81B. It keeps three
#'   significant digits unless `decimals` gives the places after the point, so
#'   `decimals = 1` prints 3.8B. A column of text has no number to write short.
#' @param percent  `TRUE` prints each number as a percent:
#'   `label(proportion, percent = TRUE)` prints 0.25 as 25%. With `decimals` it
#'   gives the places after the point. Not with `short`.
#' @examples
#' # Each car's name, written at its weight and mileage.
#' models <- data.frame(car = rownames(mtcars), wt = mtcars$wt, mpg = mtcars$mpg)
#' p <- data(models[1:10, ]) + text + x(wt) + y(mpg) + label(car)
#' @export
label <- function(field, scale = NULL, base = NULL, limits = NULL, tick_count = NULL,
                  speed = NULL, free = FALSE, legend = NULL, axis = NULL,
                  decimals = NULL, short = NULL, percent = NULL, reverse = NULL,
                  exponent = NULL, ticks = NULL, values = NULL, outside = NULL,
                  levels = NULL, at = NULL) {
  structure(list(type = "label", field = column_name(substitute(field), "label"),
                 scale = check_scale(scale), base = check_base(base),
                 limits = check_limits(limits), tick_count = check_tick_count(tick_count),
                 speed = check_speed(speed), free = check_free(free),
                 legend = check_legend(legend), axis = check_axis(axis),
                 decimals = check_decimals(decimals), short = check_short(short),
                 percent = check_percent(percent), reverse = check_reverse(reverse),
                 exponent = check_exponent(exponent),
                 ticks = check_ticks(ticks), values = check_values(values),
                 outside = check_outside(outside),
                 levels = check_class_levels(levels), at = check_class_cuts(at)),
            class = "gog_atom")
}

#' Cut the plot into frames and play them — the time dimension.
#'
#' \code{play} works like \code{facet}, but in time.  Both split the rows by the
#' values of a column.  \code{| facet(continent)} shows the pieces side by side;
#' \code{play(year)} shows them one after another, as frames.
#'
#' Every scale, the color map and every legend are fitted across the whole
#' sequence, never per frame — a scale that re-fitted would move the axis under
#' the data and make a still point look like a moving one.  A layer that does not
#' bind \code{play} is drawn in every frame, so a reference line stays in place
#' behind the marks that move.
#'
#' Unlike \code{facet}, \code{play} accepts a column of \strong{numbers}.  A
#' hundred panels on one page are too small to read, but a hundred frames only
#' make the animation longer.
#'
#' \code{speed} is how many times faster than normal the frames run --- 2 is
#' twice as fast, 0.5 half.  Where an SVG converter makes a still image of the
#' plot, the first frame is what it shows.  \code{save_png()} refuses a plot
#' that plays more than one frame; \code{save_gif()} writes every frame.
#' @param field  Column whose distinct values become the frames, as a bare name.
#' @param speed  A multiple of the normal pace: `2` is twice as fast.
#' @param legend  Not taken: each frame is named in the strip above the panel
#'   as it is shown, so `play` draws no legend. gog refuses it here and names the
#'   five channels that do.
#' @param scale,base,limits,exponent  Not taken: `play` shows each value as a frame of
#'   its own rather than measuring it, so there is no scale or range along it.
#'   gog refuses each of them here.
#' @param tick_count  Not taken: only a position, `x`, `y` or `z`, has an axis
#'   with ticks to count. gog refuses it here.
#' @param ticks  Not taken: only a position, `x`, `y` or `z`, has an axis with
#'   ticks to place. gog refuses it here.
#' @param free  Not taken: `free` fits an axis to each panel's own rows, and only
#'   a position, `x`, `y` or `z`, has an axis. gog refuses it here and says to
#'   write it on a position.
#' @param values  Not taken: only `shape` and `pattern` choose a glyph or a
#'   pattern for each category. gog refuses it here.
#' @param outside  Not taken: only a `color`, `size` or `opacity` that measures a
#'   number has a range for a value to be outside of. gog refuses it here.
#' @param levels,at  Not taken: only a `color`, `size` or `opacity` that measures a
#'   number is drawn in classes. gog refuses each of them here.
#' @return A `gog_atom` added to a plot with `+`.
#' @param axis  Not taken: only a position, `x`, `y` or `z`, draws an axis. gog
#'   refuses it here and names the three positions.
#' @param reverse  Not taken: only a position, or a `color`, `size` or `opacity`
#'   that measures a number, has a scale to turn around. gog refuses it here.
#' @param decimals  Not taken: the strip above the panel writes each frame's
#'   name in its own way. gog refuses it when the plot is drawn.
#' @param short  Not taken, for the same reason.
#' @param percent  Not taken, for the same reason.
#' @examples
#' # One frame for each tree. On a web page, the plot shows them in turn.
#' p <- data(Orange) + point + x(age) + y(circumference) + play(Tree)
#' @export
play <- function(field, speed = NULL, scale = NULL, base = NULL, limits = NULL,
                 tick_count = NULL, free = FALSE, legend = NULL, axis = NULL,
                  decimals = NULL, short = NULL, percent = NULL, reverse = NULL,
                  exponent = NULL, ticks = NULL, values = NULL, outside = NULL,
                  levels = NULL, at = NULL) {
  structure(list(type = "play", field = column_name(substitute(field), "play"),
                 speed = check_speed(speed), scale = check_scale(scale),
                 base = check_base(base), limits = check_limits(limits),
                 tick_count = check_tick_count(tick_count), free = check_free(free),
                 legend = check_legend(legend), axis = check_axis(axis),
                 decimals = check_decimals(decimals), short = check_short(short),
                 percent = check_percent(percent), reverse = check_reverse(reverse),
                 exponent = check_exponent(exponent),
                 ticks = check_ticks(ticks), values = check_values(values),
                 outside = check_outside(outside),
                 levels = check_class_levels(levels), at = check_class_cuts(at)),
            class = "gog_atom")
}

# What `at = ` was given, and which of the two readings it is.
#
# One argument rather than two, because the *value* answers the question the way
# a column answers it everywhere else in this grammar: numbers are a range,
# names are a set of slots. `at = c("Asia")` beside `at = c(1200, 45000)` would
# be two argument names for one idea, which is the silent letter Law 2 refuses.
check_brush_at <- function(at) {
  if (is.null(at)) return(NULL)
  if (is.character(at) || is.factor(at)) {
    at <- as.character(at)
    if (length(at) < 1L || anyNA(at)) {
      stop("gog: `at = ` on a column of categories is the names to select, ",
           "e.g. `brush(continent, at = c(\"Asia\", \"Europe\"))`.", call. = FALSE)
    }
    return(list(levels = at))
  }
  if (!is.numeric(at) || length(at) != 2L || !all(is.finite(at))) {
    stop("gog: `at = ` is where the selection opens: two numbers on a column ",
         "that measures, e.g. `brush(gdp, at = c(1200, 45000))`, or the names ",
         "to select on a column of categories.", call. = FALSE)
  }
  list(at = as.numeric(at))
}

# A brush takes one column by position, and `at` by name, in all four bindings
# (ruled 2026-12-11). A second value by position is then always a mistake, and
# the commonest one is a second column, which gets the sentence that works: one
# brush for each column, since a row is selected when it is inside every brush.
# The same words in all four, each with its own spelling of the fix.
refuse_brush_extras <- function(first, extras) {
  given <- as.list(extras)[-1L]
  given_names <- names(given)
  if (is.null(given_names)) given_names <- rep("", length(given))
  named <- given_names[nzchar(given_names)]
  if (length(named)) {
    stop("gog: `brush()` has no `", named[1], "` \u2014 it takes `field` and `at`.",
         call. = FALSE)
  }
  first <- if (is.name(first)) deparse(first) else "<name>"
  column <- Find(is.name, given)
  if (!is.null(column)) {
    column <- deparse(column)
    stop("gog: `brush()` takes one column, and was also given `", column, "`. ",
         "Write a second brush for it: `brush(", first, ", at = \u2026) + brush(",
         column, ", at = \u2026)`. A row is selected when it is inside both.",
         call. = FALSE)
  }
  stop("gog: `brush()` takes one column by position, and `at` is written by ",
       "name: `brush(", first, ", at = \u2026)`.", call. = FALSE)
}

#' Let the reader select rows, and dim the rest.
#'
#' \code{brush} selects rows by one column's values: a range of numbers, or some
#' of its categories.  Rows inside the selection keep the plot's colors; rows
#' outside it are dimmed, so the reader sees the selected rows beside all the
#' others.  Where the page can run the engine, dragging moves the selection; in a
#' still picture, such as an SVG file or a PNG, it stays where the
#' sentence put it.
#'
#' \strong{A brush highlights.  It never removes rows.}  Removing rows before
#' the statistics run is what \code{limits} does, on the binding, and it counts
#' what it dropped.  The two look alike and do different things: with
#' \code{limits}, a histogram bins only the rows that are left; with a brush,
#' every row stays and the selected ones are drawn in full color.
#'
#' One column per \code{brush}.  Write two for a rectangle:
#' \code{brush(gdp, at = c(1200, 45000)) + brush(life, at = c(55, 78))}.
#'
#' A mark can be brushed when one row is one shape: \code{point}, \code{bar},
#' \code{text}, \code{rule}, \code{zone}, \code{interval * bounds} and
#' \code{ribbon * flow}.  A \code{line} draws one shape through many rows,
#' so there is no single row to select, and gog says so rather than guessing.
#' A summarized layer, such as \code{bar * bin}, has no single row to select
#' either.  Alone it is refused.  Beside a layer that can be brushed, it is drawn
#' whole, because one bar cannot show twelve of its forty rows as selected.
#' @param field  The column the selection is made on, as a bare name.
#' @param ...  Not used. A second column written by position is refused with
#'   direction, since each brush bounds one column; write a second `brush`.
#' @param at  Where the selection opens, written by name: two numbers on a
#'   column that measures, or the names to select on a categorical column.
#'   Left out, nothing is selected and the plot draws exactly as it would with
#'   no `brush` at all.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # On a web page, a drag across the plot selects rows by weight.
#' p <- data(mtcars) + point + x(wt) + y(mpg) + brush(wt)
#'
#' # A selection written in the sentence: the cars from 20 to 30 miles per gallon.
#' q <- data(mtcars) + point + x(wt) + y(mpg) + brush(mpg, at = c(20, 30))
#' @export
brush <- function(field, ..., at = NULL) {
  # `...` sits before `at`, as in `bounds()`, so `at` is matched by its whole
  # name and anything that lands in `...` is refused with direction (ruled
  # 2026-12-11). Without it, `brush(gdp, life, at = c(1, 2))` met R's "unused
  # argument", which named neither gog nor the fix, and `brush(gdp, life)`
  # read `life` as the range.
  if (...length()) refuse_brush_extras(substitute(field), substitute(list(...)))
  # Bare `brush` — `+` calls an uncalled atom with its defaults, the same way
  # `bar * bin` calls `bin`. No column means the positions this plot binds, so
  # the reader draws a region instead of moving a bound the author chose.
  field <- if (missing(field)) "" else deparse(substitute(field))
  structure(c(list(type = "brush", field = field), check_brush_at(at)),
            class = "gog_atom")
}

#' Add columns to the card a pointer shows.
#'
#' On a web page, resting the pointer on a mark shows a small card with that
#' row's values.  The card lists the columns the sentence binds.  \code{card}
#' adds more, after those, in the order written:
#' \code{card(country, population)} puts each row's country and population on
#' its card.  The same columns appear on the stamp a click leaves on a brushed
#' plot, and in the row table of what a brush selects.
#'
#' The columns are read, not drawn.  A still picture, such as an SVG file or a
#' PNG, is the same with or without \code{card}.  A row with a missing value in
#' one of these columns is still drawn, and that value is left empty on its
#' card.
#'
#' A plot that shows no card refuses \code{card}, because the columns would
#' never appear.  A \code{line} alone is one: it draws one shape through many
#' rows, so the pointer finds no single row.  So is a polar plot without a
#' \code{brush}.
#' @param ...  The columns to add, as bare names.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # On a web page, each car's card also lists its cylinders and gears.
#' p <- data(mtcars) + point + x(wt) + y(mpg) + card(cyl, gear)
#' @export
card <- function(...) {
  args <- as.list(substitute(list(...)))[-1L]
  if (!length(args)) {
    stop("gog: `card()` names the columns to add to the card, bare: ",
         "`card(country, population)`. Without them the card lists the columns ",
         "the sentence binds, so leave `card` out.", call. = FALSE)
  }
  given <- names(args)
  if (!is.null(given) && any(nzchar(given))) {
    named <- nzchar(given)
    stop("gog: `card()` takes only columns, bare: `card(country, population)`. Got `",
         paste0(given[named], " = ", vapply(args[named], deparse, character(1)),
                collapse = "`, `"), "`.", call. = FALSE)
  }
  quoted <- vapply(args, is.character, logical(1))
  if (any(quoted)) {
    v <- args[[which(quoted)[1L]]]
    stop("gog: `card(\"", v, "\")` is quoted, so it is a value, not a column. ",
         "Column names are written bare: `card(", v, ")`.", call. = FALSE)
  }
  # A name keeps its own spelling, so a column with a space in it, written in
  # backticks, arrives as the table spells it.
  fields <- vapply(args, function(a) if (is.name(a)) as.character(a) else deparse(a),
                   character(1), USE.NAMES = FALSE)
  structure(list(type = "card", fields = fields), class = "gog_atom")
}

# ---------------------------------------------------------------------------
# Constant settings — set, not mapped
# ---------------------------------------------------------------------------

# The British spelling of a setting, and what gog spells it instead.  One entry
# per gog word that has a British form; there are three, and `colour()` the
# channel is the fourth word in the grammar with one.
BRITISH_SETTINGS <- c(colour = "color", border_colour = "border_color",
                      centre = "center")

# Refuse a name `style()` does not have.  Split out so the British spelling and
# the ordinary typo part on the *message* and not on the check: one names the
# word to write, the other lists what exists.
reject_setting <- function(name) {
  if (!nzchar(name)) {
    stop("gog: `style()` takes named settings, e.g. `style(color = \"tomato\")`.",
         call. = FALSE)
  }
  if (name %in% names(BRITISH_SETTINGS)) {
    stop("gog: `style(", name, " = )` is not a setting. gog spells it `",
         BRITISH_SETTINGS[[name]], "`: American English is the grammar's only ",
         "spelling, and unlike ggplot2 there is no British alternative.",
         call. = FALSE)
  }
  stop("gog: `style(", name, " = )` is not a setting. gog sets: ",
       paste(sort(setdiff(names(formals(style)), "...")), collapse = ", "), ".",
       call. = FALSE)
}

#' Set constant visual properties on a layer.
#'
#' A channel maps a column: \code{color(species)} gives each species its own
#' color and draws a legend.  \code{style()} sets one value for the whole layer
#' instead.  It maps no column and draws no legend.
#'
#' @param color   CSS color name (\code{"steelblue"}) or hex (\code{"#4e79a7"}).
#'   With no color set, a `text` label is dark, or white where white is easier
#'   to read on what is under it.
#' @param opacity Number in 0–1.  Set literally — unlike the \code{opacity}
#'   channel there is no data range to rescale from.
#' @param size    Pixels: a point's radius (default 4.5), a line's stroke width
#'   (default 2), a spike's width (default 2.5), or the font size of a
#'   \code{text} label (default 13).
#' @param shape   One of \code{"circle"}, \code{"square"}, \code{"triangle"},
#'   \code{"diamond"}, \code{"cross"}, \code{"star"}, \code{"wye"} (a Y
#'   shape).
#'
#' @param border_color  The outline color of a closed shape or a filled region.
#'   On `text`, setting `border_color` or `border_size` draws a halo around each
#'   label. Its color is the panel's background unless `border_color` names
#'   one, and its width is 3 unless `border_size` gives one. A label in a box
#'   (see `background`) has the box outlined instead.
#' @param border_size   The outline width of a closed shape or a filled region;
#'   on `text`, the width of the halo, or of the box's outline (see
#'   `border_color`).
#' @param caps    `TRUE` (default) draws the end caps on an interval; `FALSE`
#'   leaves it bare.
#' @param center  `TRUE` (default) draws the dot at the center of an `interval`
#'   whose transform gives one, such as `confidence`; `FALSE` leaves it out.
#' @param nudge   Which side of its point a `text` label is moved to: `"up"`,
#'   `"down"`, `"left"` or `"right"`. The distance comes from the size of the
#'   letters. The names of a [flow()] with `same_places` or `layered` are
#'   already beside what they name, and refuse it.
#' @param pattern A stroke pattern on a stroke: `"solid"`, `"dashed"`,
#'   `"dotted"`, `"dotdash"` or `"longdash"`. Or a fill texture on a fill:
#'   `"solid"`, `"hatch"`, `"crosshatch"`, `"stripes"`, `"grid"` or `"dots"`.
#' @param arrow   Which end of a `path` or an `edge` carries an arrowhead:
#'   `"end"`, `"start"` or `"both"`.
#' @param reach   How far a `rule` reaches across the axis it does not name:
#'   `"panel"` (the default, a line all the way across), `"edge"` (a short tick
#'   at the start of that axis, which makes a rug) or `"far_edge"` (the same tick
#'   at the end of that axis: a rug along the top, or up the right).
#' @param angle   Degrees to turn a `text` label, counterclockwise from
#'   horizontal: `90` reads upward. Each label turns about the point it names.
#' @param gap     The share of the space each category or date gives a `bar`, a `box` or a
#'   `zone` that is left empty beside it, from 0 (neighbors touch) to just under 1. On a
#'   dodged mark it is a share of the mark's part of that space. Unset, a
#'   category bar leaves 0.2, a binned bar 0, a box keeps its usual width, and a
#'   zone fills its slot (0), as a tile-plot cell does. A zone also takes a slot
#'   from a number whose values are evenly spaced, as a measured grid's are. In a
#'   mosaic, `zone * partition(a, b, cross = TRUE)`, it is the share of the plot's
#'   width left empty between two parts of the first level; each level after it
#'   leaves half as much, and the default is 0.02.
#' @param two_way How an `edge` draws two or more rows that join the same two
#'   nodes, in either direction: `"curved"` (the default, strokes that curve
#'   away from each other) or `"parallel"` (straight strokes side by side). A row
#'   alone between its two nodes is a straight stroke with either value.
#' @param background The color of a filled box drawn behind each `text` label,
#'   such as `"white"`, so that the label is easy to read over what is under it.
#'   Unset, a label has no box. With a box, `border_color` and `border_size` draw
#'   its outline: in the letters' color unless `border_color` names one, and 1
#'   wide unless `border_size` gives a width.
#' @param ...     Further settings; an unknown one is refused by name rather
#'   than ignored.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # One color and opacity for every point: settings, not mappings.
#' p <- data(mtcars) + point + x(wt) + y(mpg) + style(color = "tomato", opacity = 0.5)
#'
#' # A thin gray line.
#' q <- data(Orange) + line + x(age) + y(circumference) + group(Tree) +
#'   style(color = "gray", size = 1)
#'
#' # Two rows join China and Germany, one each way: two straight strokes side
#' # by side.
#' trade <- data.frame(exporter = c("China", "Germany", "Germany"),
#'                     importer = c("Germany", "China", "France"))
#' r <- data(trade) + edge * layout(exporter, importer) +
#'   style(two_way = "parallel") + network()
#' @export
style <- function(color = NULL, opacity = NULL, size = NULL, shape = NULL,
                  border_color = NULL, border_size = NULL, caps = NULL,
                  center = NULL, nudge = NULL, pattern = NULL, arrow = NULL,
                  reach = NULL, angle = NULL, gap = NULL, two_way = NULL,
                  background = NULL, ...) {
  # `...` exists only to be refused.  Without it R answers an unknown setting
  # with "unused argument (colour = ...)", which names neither the fix nor even
  # the package — the one message in the four bindings that taught nothing.
  dots <- list(...)
  if (length(dots)) {
    nms <- names(dots)
    if (is.null(nms)) nms <- rep("", length(dots))
    reject_setting(nms[[1L]])
  }

  props <- list(color = color, opacity = opacity, size = size, shape = shape,
                border_color = border_color, border_size = border_size, caps = caps,
                center = center, nudge = nudge, pattern = pattern, arrow = arrow,
                reach = reach, angle = angle, gap = gap, two_way = two_way,
                background = background)
  props <- props[!vapply(props, is.null, logical(1))]

  if (length(props) == 0L) {
    stop("gog: `style()` sets nothing. Name at least one property, ",
         "e.g. `style(color = \"tomato\")`.", call. = FALSE)
  }

  # Type-check here rather than in Rust: the R caller gets the error at the
  # line that wrote it, and a length-2 vector never reaches the wire as an
  # array where a scalar is expected. `border_color` is the outline color of a
  # filled mark (the fill is `color`); `border_size` its width. `background` is the
  # color of the box behind a `text` label.
  string_eg <- c(color = "\"tomato\"", shape = "\"square\"", border_color = "\"black\"",
                 background = "\"white\"")
  for (nm in c("color", "shape", "border_color", "background")) {
    v <- props[[nm]]
    if (!is.null(v) && (!is.character(v) || length(v) != 1L)) {
      stop("gog: `style(", nm, " = )` needs a single string, e.g. ",
           "`style(", nm, " = ", string_eg[[nm]], ")`.", call. = FALSE)
    }
  }
  number_eg <- c(opacity = "0.3", size = "6", border_size = "1.5", angle = "90", gap = "0.2")
  for (nm in c("opacity", "size", "border_size", "angle", "gap")) {
    v <- props[[nm]]
    if (!is.null(v) && (!is.numeric(v) || length(v) != 1L)) {
      stop("gog: `style(", nm, " = )` needs a single number, e.g. ",
           "`style(", nm, " = ", number_eg[[nm]], ")`.", call. = FALSE)
    }
    if (!is.null(v)) props[[nm]] <- as.numeric(v)
  }

  # `caps` is a flag, not a color or a size: TRUE draws an interval's end caps
  # (an error bar), FALSE a bare linerange.
  if (!is.null(props$caps) && (!is.logical(props$caps) || length(props$caps) != 1L ||
                               is.na(props$caps))) {
    stop("gog: `style(caps = )` needs true or false \u2014 `caps = FALSE` draws a bare ",
         "linerange, `caps = TRUE` (the default) an error bar.", call. = FALSE)
  }

  # `center` is a flag too: TRUE draws a confidence interval's center dot (a
  # pointrange), FALSE hides it (a bare error bar).
  if (!is.null(props$center) && (!is.logical(props$center) || length(props$center) != 1L ||
                                 is.na(props$center))) {
    stop("gog: `style(center = )` needs true or false \u2014 `center = FALSE` hides a ",
         "confidence interval's center dot, `center = TRUE` (the default) draws it.", call. = FALSE)
  }

  # `nudge` moves a text label off its point so a superposed dot shows through:
  # one of four plain directions.
  if (!is.null(props$nudge) &&
      (!is.character(props$nudge) || length(props$nudge) != 1L ||
       !props$nudge %in% c("up", "down", "left", "right"))) {
    stop("gog: `style(nudge = )` needs one of \"up\", \"down\", \"left\", \"right\" ",
         "\u2014 which way a text label is moved from its point.", call. = FALSE)
  }

  # `pattern` is the texture of a mark's paint, realized per geometry (spec §4):
  # on a stroke (`line`/`step`/`interval`) a stroke pattern (`dashed`/`dotted`/
  # `dotdash`/`longdash`), on a fill (`bar`/`box`/`area`/`ribbon`) a fill texture
  # (`hatch`/`crosshatch`/`stripes`/`grid`/`dots`);
  # `solid` is the shared no-texture default. Here we only check the value is one of
  # the union; the engine, which knows the mark, refuses a stroke pattern on a
  # fill (or a fill texture on a stroke) with direction.
  pattern_values <- c("solid", "dashed", "dotted", "dotdash", "longdash",
                      "hatch", "crosshatch", "stripes", "grid", "dots")
  if (!is.null(props$pattern) &&
      (!is.character(props$pattern) || length(props$pattern) != 1L ||
       !props$pattern %in% pattern_values)) {
    stop("gog: `style(pattern = )` needs a stroke pattern ",
         "(\"solid\", \"dashed\", \"dotted\", \"dotdash\", \"longdash\") ",
         "or a fill texture ",
         "(\"hatch\", \"crosshatch\", \"stripes\", \"grid\", \"dots\").",
         call. = FALSE)
  }

  # `arrow` puts a head on a `path`'s end -- the one mark with a direction to
  # point in, since a `line` sorts its vertices and its last point is wherever
  # the domain ends.  A value rather than a flag, so a double-headed arrow says
  # so in one word.
  if (!is.null(props$arrow) &&
      (!is.character(props$arrow) || length(props$arrow) != 1L ||
       !props$arrow %in% c("end", "start", "both"))) {
    stop("gog: `style(arrow = )` needs one of \"end\", \"start\", \"both\" ",
         "\u2014 which end of a `path` carries the head.", call. = FALSE)
  }

  # `reach` is how far a `rule` crosses the axis it does not name: all the way
  # (a reference line), or a short tick at that axis's start or its end (a rug).
  # There is no distance argument -- the tick length comes from the panel, the
  # way a nudge's comes from the font size.
  if (!is.null(props$reach) &&
      (!is.character(props$reach) || length(props$reach) != 1L ||
       !props$reach %in% c("panel", "edge", "far_edge"))) {
    stop("gog: `style(reach = )` needs \"panel\" (the default \u2014 a `rule` all the ",
         "way across, a reference line), \"edge\" (a short tick at the start of ",
         "that axis, a rug) or \"far_edge\" (the same tick at the end of that axis).",
         call. = FALSE)
  }

  # `two_way` is how an `edge` draws the rows that join the same two nodes: bowed
  # apart (the default) or straight and side by side. No value draws them on top
  # of each other, since the stroke drawn second hid the first (ruled 2026-12-11).
  if (!is.null(props$two_way) &&
      (!is.character(props$two_way) || length(props$two_way) != 1L ||
       !props$two_way %in% c("curved", "parallel"))) {
    stop("gog: `style(two_way = )` needs \"curved\" (the default \u2014 strokes that ",
         "curve away from each other) or \"parallel\" (straight strokes side by side) ",
         "\u2014 how an `edge` draws two rows that join the same two nodes.",
         call. = FALSE)
  }

  structure(list(type = "style", props = props), class = "gog_atom")
}

# ---------------------------------------------------------------------------
# Plot-level annotation atoms
# ---------------------------------------------------------------------------

#' Order the categorical axis by a column.
#'
#' \code{order()} sorts the categories on a categorical axis by the values of a
#' column: \code{order(gold)} puts the categories in order of \code{gold}. A
#' running total on the axis (\code{cumulative}) is added up in the sorted order,
#' which draws the Pareto chart.
#'
#' Masks \code{base::order}, as \code{data}, \code{title}, and \code{palette}
#' mask theirs.  Use \code{base::order()} for the base function.
#'
#' @param field  Column to order by (bare name). Use a continuous column, such as
#'   the column on `y`, to order by value, which overrides a factor's levels.
#'   Use the categorical column itself to ask for that column's own order:
#'   alphabetical for plain text, and the declared levels for a factor.
#' @param desc   Logical. \code{TRUE} = descending (largest first / Z→A).
#'
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # Bars in order of their height, lowest first.
#' models <- data.frame(car = rownames(mtcars), mpg = mtcars$mpg)[1:8, ]
#' p <- data(models) + bar + x(car) + y(mpg) + order(mpg)
#'
#' # Highest first.
#' q <- data(models) + bar + x(car) + y(mpg) + order(mpg, desc = TRUE)
#' @export
order <- function(field, desc = FALSE) {
  # `order` is one of the eleven gog functions that mask a base *function* rather
  # than a base object, and it is the one measured to fail worst. A reader doing
  # ordinary host arithmetic beside a gog sentence writes `df[order(key), ]`, gets
  # this atom, and dies at `invalid subscript type 'list'` inside `[.data.frame` —
  # a message naming neither `order` nor gog, several frames from the line that
  # wrote it. This atom names a *column*, so an operand that is not a bare name is
  # that mistake, refused here where the fix can still be said.
  #
  # **A column is required.** `order(desc = TRUE)` alone was read as a way to run
  # a categorical axis backward, and it never was: it sent an empty column, which
  # the engine then reported as a column named nothing. The spelling that does it
  # names the category column itself, so the refusal says that.
  if (missing(field)) {
    if (!missing(desc)) check_desc(desc)
    written <- if (missing(desc)) "order()" else
      paste0("order(desc = ", if (isTRUE(desc)) "TRUE" else "FALSE", ")")
    tail <- if (isTRUE(desc)) ", desc = TRUE" else ""
    stop("gog: `", written, "` names no column to order by. Name the categorical ",
         "column itself to sort the axis by its own categories, `order(<category>",
         tail, ")`, or a column of values to sort them by, `order(<value>", tail, ")`.",
         call. = FALSE)
  }
  if (!is.name(substitute(field))) {
    expr <- substitute(field)
    bad  <- paste(deparse(expr), collapse = " ")
    minus <- is.call(expr) && identical(expr[[1L]], as.name("-"))
    stop("gog: `order(", bad, ")` is not a column name. gog's `order()` takes a ",
         "bare column, as in `order(population, desc = TRUE)`. To sort a vector, ",
         "the base function is still there as `base::order(", bad, ")`.",
         if (minus) paste0(" For descending order write `desc = TRUE`; a minus ",
                           "sign reverses a vector, not an axis.") else "",
         call. = FALSE)
  }
  check_desc(desc)
  structure(
    list(type        = "order",
         order_field = column_name(substitute(field), "order"),
         descending  = isTRUE(desc)),
    class = "gog_atom"
  )
}

# `desc` was read with `isTRUE()`, so anything but `TRUE` sorted the axis upward
# without a word: `desc = "yes"` drew smallest first, the opposite of what it
# asked for. A second vector here is `base::order()`'s tie-breaker, which is the
# hint's case.
check_desc <- function(desc) {
  if (!isTRUE(desc) && !isFALSE(desc)) {
    stop("gog: `order(desc = )` is true or false \u2014 true reverses the order, so ",
         "the largest value comes first, and false keeps it, smallest first.",
         masked_hint(desc, "base::order"), call. = FALSE)
  }
  invisible(desc)
}

#' Name the column that splits the plot into panels — small multiples.
#'
#' \code{facet()} is joined to a plot with \code{|} or \code{/}, not with
#' \code{+}.  Details shows the forms.
#'
#' \preformatted{
#' plot | facet(continent)               one panel per category, side by side
#' plot / facet(era)                     one panel per category, stacked
#' plot / facet(era) | facet(continent)  crossed into a grid (rows x columns)
#' }
#'
#' The panels share one scale — that is what makes them comparable — and any
#' transform in the plot runs within each panel's rows. The facet column must
#' be a categorical column: a number is a position along an axis, not a name for
#' a panel.
#'
#' A facet splits the whole plot, so only what describes the whole plot can
#' follow it: a label atom such as \code{title()} or \code{x_label()},
#' \code{palette()}, \code{theme()}, a space, \code{brush()}, \code{card()} or
#' \code{order()}.  A mark, \code{data()}, \code{style()} or any channel,
#' positions included, written after a facet is refused (\code{label()} is a
#' channel).
#' Write it before the facet: after the mark it belongs to, or before the marks
#' to reach every layer.
#'
#' \code{wrap} breaks a long line of panels into several lines: twelve countries
#' side by side make twelve narrow panels, and \code{wrap = 4} makes them a
#' 4 x 3 grid.  The number is \strong{how many panels go in each line}, and the
#' operator gives the direction, not \code{wrap}:
#'
#' \preformatted{
#' plot | facet(country, wrap = 4)  levels run across, 4 to a row
#' plot / facet(country, wrap = 4)  levels run down, 4 to a column
#' }
#'
#' That is one number where ggplot2 has \code{nrow} and \code{ncol}, and it
#' cannot contradict itself.  Wrapping a *crossed* facet is refused: a crossing
#' already fills a rectangle.
#'
#' \code{within} nests the facet's column in another: each value of
#' \code{within} gets its own line of panels, holding only the values that occur
#' with it, and its name is written once across that line.  Crossing two columns
#' draws every pair, so a hierarchy, such as countries in continents, leaves most
#' panels empty; nesting draws the pairs that exist.
#'
#' \preformatted{
#' plot | facet(country, within = continent)  one row per continent
#' plot / facet(country, within = continent)  one column per continent
#' }
#'
#' @param field  Column to facet by (bare name).
#' @param wrap   How many panels go in each line. \code{NULL} (the default)
#'   leaves the panels in one line.
#' @param within The column \code{field} is nested in (bare name), such as the
#'   continent each country is in.  \code{NULL} (the default) does not nest.
#'   Each value of \code{field} must occur with one value of \code{within}.
#' @return A `gog_atom` joined to a plot with `|` or `/`.
#' @examples
#' # One panel for each species, side by side.
#' p <- data(iris) + point + x(Sepal.Length) + y(Petal.Length) | facet(Species)
#'
#' # The same panels, one above the other.
#' q <- data(iris) + point + x(Sepal.Length) + y(Petal.Length) / facet(Species)
#'
#' # Two panels in each row.
#' w <- data(iris) + point + x(Sepal.Length) + y(Petal.Length) |
#'   facet(Species, wrap = 2)
#'
#' # A title may follow the facet, since it describes the whole plot.
#' t <- data(iris) + point + x(Sepal.Length) + y(Petal.Length) |
#'   facet(Species) + title("Petals grow with sepals")
#'
#' # Each country in the line of its own continent.
#' towns <- data.frame(country = c("Chile", "Peru", "Kenya"),
#'                     continent = c("Americas", "Americas", "Africa"),
#'                     year = c(2000, 2000, 2000), life = c(77, 71, 52))
#' n <- data(towns) + point + x(year) + y(life) |
#'   facet(country, within = continent)
#' @export
facet <- function(field, wrap = NULL, within = NULL) {
  # `wrap` is evaluated once, here, so a name that is not an object gets gog's
  # refusal rather than R's own "object not found".
  second <- substitute(wrap)
  value <- tryCatch(wrap, error = function(e) NULL)
  # A second argument written by position, and not a number, is a second column
  # rather than a count: `facet(continent, country)` failed with R's "object not
  # found" (or, for a name R already uses, such as `class`, handed a function to
  # the count). Two columns are a crossing, which is one `facet()` for each.
  call <- sys.call()
  by_position <- length(call) >= 3 && (is.null(names(call)) || !nzchar(names(call)[3]))
  if (by_position && !is.null(second) && !is.numeric(value)) {
    shown <- if (is.character(second)) second else deparse(second)
    stop("gog: `facet()` splits the plot by one column, and `", shown, "` is a ",
         "second one. To cross two columns, give each its own `facet()`: `| facet(",
         deparse(substitute(field)), ") / facet(", shown, ")`.", call. = FALSE)
  }
  if (!is.null(second) &&
      !is_whole(value)) {
    stop("gog: `facet(wrap = )` takes the number of panels to draw before the ",
         "line of them turns \u2014 one whole number, e.g. `wrap = 4`.", call. = FALSE)
  }
  outer <- substitute(within)
  structure(list(type = "facet", field = column_name(substitute(field), "facet"),
                 wrap = if (is.null(value)) NULL else as_count(value),
                 within = if (is.null(outer)) NULL else column_name(outer, "facet")),
            class = "gog_atom")
}

#' Choose the colors that `color()` uses.
#'
#' @param pal A palette name, or a character vector of colors. For a column of
#'   categories the names are `"gog"` (the default), `"okabe"` and `"soft"`; for
#'   a column of numbers they are the ramps `"blue"`, `"viridis"`, `"magma"`,
#'   `"inferno"`, `"plasma"`, `"cividis"` and `"gray"`, which run one way, and
#'   `"blue_red"` and `"brown_teal"`, which diverge from a center. Unnamed
#'   colors go to the categories in order: a factor's declared order, or, for
#'   plain text, the order in which the values first appear. On numbers, they
#'   are the stops of a ramp. If there are more categories than colors, more are
#'   made so that no two categories share one, and gog says so.
#'   Name the colors to bind each one to a level instead, as in
#'   `palette(c(Asia = "tomato", Europe = "steelblue"))`: a level then keeps its
#'   color whatever the order of the rows. On a column of `TRUE` and `FALSE`,
#'   the names are those two values, written in quotes, since R takes neither
#'   as a name without them: `palette(c("FALSE" = "gray", "TRUE" =
#'   "darkorange"))`. Every name must be a level of the column mapped to
#'   `color`, and every level drawn must have a name.
#' @details Where `palette()` is written decides which column it colors.
#'   Written after a mark, it chooses the colors of the column that mark is
#'   colored by, on every layer colored by that column. Written before the
#'   marks, or after a facet, it colors every column that has no palette of its
#'   own. So two layers colored by two columns can each take their own palette,
#'   and each column draws its own legend. One column takes one palette: a
#'   second one for the same column is refused. A column of numbers with no
#'   palette takes the ramp `"blue"`, or `"gray"` when another layer draws
#'   categories on `color`, so that no category's color reads as a
#'   value on the ramp.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # The Okabe-Ito colors, chosen to stay distinct for colorblind readers.
#' p <- data(iris) + point + x(Sepal.Length) + y(Petal.Length) + color(Species) +
#'   palette("okabe")
#'
#' # A palette for each column: a ramp for the points, and the Okabe-Ito
#' # colors for the line through each species.
#' q <- data(iris) + x(Sepal.Length) + y(Petal.Length) +
#'   point + color(Petal.Width) + palette("viridis") +
#'   line * straight + color(Species) + palette("okabe")
#' @export
palette <- function(pal) {
  # A no-argument call is `grDevices::palette()`, which reads the current base
  # palette back. gog's always names one, so the bare call can only be the masked
  # function, and R's own "argument is missing" says nothing about either.
  if (missing(pal)) {
    stop("gog: `palette()` names the palette to use, as in `palette(\"soft\")` or ",
         "`palette(c(\"#1b9e77\", \"#d95f02\"))`. To read base R's own palette, ",
         "that is `grDevices::palette()`, the function this atom's name masks.",
         call. = FALSE)
  }
  # Names bind a color to a level (spec §10). Checked first, because a named
  # vector of one is also a character vector of one, which would otherwise be
  # read as a palette *name*: `palette(c(Asia = "tomato"))` asking for a palette
  # called "tomato". Which names are levels is the engine's question, since only
  # the table can answer it; this checks the shape of what was written.
  if (!is.null(names(pal))) {
    level_names <- names(pal)
    if (anyNA(level_names) || !all(nzchar(level_names))) {
      stop("gog: `palette()` names some colors and not others. Name every color ",
           "with the level it belongs to, e.g. `palette(c(Asia = \"tomato\", ",
           "Europe = \"steelblue\"))`, or name none to hand the colors out in order.",
           call. = FALSE)
    }
    if (is.list(pal) && !all(lengths(pal) == 1L)) {
      stop("gog: `palette()` takes one color for each name, e.g. ",
           "`palette(c(Asia = \"tomato\", Europe = \"steelblue\"))`.", call. = FALSE)
    }
    colors <- as.character(unlist(pal, use.names = FALSE))
    if (anyNA(colors)) {
      stop("gog: `palette()` gives `", level_names[is.na(colors)][[1]], "` no color. ",
           "Every name takes one, e.g. `palette(c(Asia = \"tomato\"))`.", call. = FALSE)
    }
    # A name given twice has to be refused here rather than by the engine, which
    # refuses it for the other bindings: jsonlite makes an object's keys unique on
    # the way out, so the second `Asia` would arrive as `Asia.1` and be refused as
    # a level that does not exist. Same words as the engine's refusal.
    if (anyDuplicated(level_names)) {
      twice <- level_names[duplicated(level_names)][[1]]
      given <- paste0("\"", colors[level_names == twice], "\"")
      n <- length(given)
      as_list <- if (n == 2) paste(given, collapse = " or ")
                 else paste0(paste(given[-n], collapse = ", "), ", or ", given[[n]])
      stop("gog: `palette()` names \"", twice, "\" ",
           if (n == 2) "twice" else paste(n, "times"), ", as ", as_list,
           ". A level has one color, so keep one of them.", call. = FALSE)
    }
    by_level <- as.list(colors)
    names(by_level) <- level_names
    return(structure(list(type = "palette", value = list(levels = by_level)),
                     class = "gog_atom"))
  }
  # The same sentence in all four bindings, and only the examples spelled in
  # each. `as.character()` used to turn a number into a color's name, which the
  # engine then refused as a color it had never heard of.
  if (!is.character(pal) || !length(pal) || anyNA(pal)) {
    stop("gog: `palette()` takes a palette name, a list of colors, or a color for ",
         "each level by name, e.g. `palette(\"okabe\")`, ",
         "`palette(c(\"#1b9e77\", \"#d95f02\"))` or `palette(c(Asia = \"tomato\"))`.",
         call. = FALSE)
  }
  value <- if (length(pal) == 1) {
    list(named = pal)
  } else {
    list(custom = as.list(pal))
  }
  structure(list(type = "palette", value = value), class = "gog_atom")
}

#' Set the parts of the plot that are not data: gridlines, background, frame,
#' text size and legends.
#'
#' Everything here maps no column, so each is a *setting*; but none of it
#' belongs to a mark either, which is why it is not `style()`. `style()` sets how
#' a mark is drawn and `theme()` sets everything around the marks, apart from
#' `sketch`, which draws the whole plot, marks included, as if by hand. The two
#' never set the same property, so a setting means the same thing wherever you
#' write it.
#'
#' A named preset comes first and anything named after it adjusts it, so a preset
#' can always be changed in part: `theme("bw", grid = "none")`.
#'
#' @param preset One of `"gog"` (the default look), `"minimal"` (no gridlines),
#'   `"bw"` (a white panel inside a full rectangle, with white facet strips: the
#'   journal look. Only the parts around the data change; the data keep their
#'   colors) or `"sketch"` (drawn as if by hand on a white panel with no
#'   gridlines: `sketch = TRUE`, `grid = "none"` and `background = "white"`).
#' @param grid Which gridlines are drawn: `"both"`, `"x"`, `"y"` or `"none"`,
#'   named by the *axis* whose ticks they mark — so the setting means the same
#'   in `polar()`, where the y axis's gridlines are rings.
#' @param ratio The panel's width divided by its height. `1` is a square.
#'   `"units"` takes the shape from the axes instead: one unit on `x` is drawn as
#'   long as one unit on `y`, so the line y = x runs at 45 degrees. Both axes must
#'   hold numbers, or both dates, and a panel too thin to read is refused.
#' @param tick_angle Degrees to turn the x tick labels through, between -90 and
#'   90. Category names that do not fit side by side are turned to 90 without
#'   it, and some are left out when even that is not enough, so state an angle
#'   only to choose one. At a stated angle, the names keep that angle: when they
#'   do not fit side by side, some are left out, and a message says how many.
#' @param font_size How many pixels a tick label is — and, through it, the size
#'   of every other piece of text the plot draws. One number rather than three,
#'   because the axis names and the title grow from it by a fixed ratio, 1.2
#'   for each step, rounded: `11` (the default) gives 11, 13 and 16, and `16`
#'   gives 16, 19 and 23. With `sketch = TRUE` the default is `16`. The
#'   value is a measurement, not a multiplier, so `font_size = 1.5` is refused. It names no
#'   typeface — the engine measures text with its own width table and has none to
#'   choose.
#' @param background The panel's fill — any color the rest of the grammar
#'   accepts, including `"transparent"`.
#' @param strip The facet strip's fill: the band above a panel that names the
#'   level it holds. Same colors as `background`. `theme("bw")` sets it white,
#'   because a gray band reproduces poorly in print, which is the one place that
#'   preset is for.
#' @param strip_text The color of the strip's text. Left out, gog picks whichever
#'   of its two text colors is easier to read on the strip's fill, so
#'   `theme(strip = "black")` already gives white text. Set it only to choose a
#'   color yourself, such as gold text on a navy strip.
#' @param frame How the panel is bounded: `"full"` (a rectangle, which is what
#'   `theme("bw")` sets and what a journal usually asks for), `"axes"` (the
#'   default, bottom and left only) or `"none"`.
#' @param axis_label Where each axis's name is written: `"beside"` (the default,
#'   centered along its own axis, which turns the y name through 90 degrees) or
#'   `"end"` (at the axis's far end, horizontal, so nothing is read sideways).
#' @param legend The side of the plot where the legends are drawn: `"right"`
#'   (the default), `"left"`, `"top"` or `"bottom"`. Above or below the plot the
#'   legend entries are written in a row, so the panel can use the full width. To
#'   leave one legend out, write `legend = FALSE` on its channel instead, as in
#'   `color(continent, legend = FALSE)`.
#' @param sketch `TRUE` draws the plot as if by hand: every line and outline
#'   bends a little and is drawn thicker, shapes are filled with solid color
#'   inside a black outline, and the words are written in handwritten capitals.
#'   An `opacity`, a `border_color` or a `font_size` that you set is kept. A
#'   title or a label with a character that has no handwritten form, such as a Korean
#'   letter, is written entirely in the reader's system font. `theme("sketch")` sets it with no gridlines on a
#'   white panel, the look matplotlib calls `plt.xkcd()`.
#' @param width,height How many pixels the plot asks for; 800 by 600 unless
#'   given, and a map takes only the height it needs. For a plot on its own,
#'   this is the size of the image. In an arrangement made with `|` or `/`, it is
#'   the size of the plot's cell, and plots that give no size share the space
#'   that is left. So a small histogram beside a larger plot can be made narrow
#'   by giving it a width. Not to be confused with `ratio`, which shapes the *panel* inside
#'   whatever room the plot was given and never resizes the image.
#' @param panel_width,panel_height How many pixels each panel takes, at least
#'   20. The image grows or shrinks around the panels to fit, so two plots with
#'   different legends or tick labels draw panels of one size, and each panel
#'   of a faceted plot is this size. A plot states the panel's size or the
#'   image's along each side, so `width` with `panel_width` is refused, and so
#'   is `height` with `panel_height`. With `ratio`, one of the two gives the
#'   other.
#' @param gap The space between an arrangement's plots, in pixels, 0 or more;
#'   20 when unset. An arrangement's own setting, like its size: write it on the
#'   arrangement, `(a | b) + theme(gap = 8)`. A single plot refuses it, and the
#'   engine spaces a plot's own panels, a facet's included.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # A square panel, with no gridlines.
#' p <- data(mtcars) + point + x(wt) + y(mpg) + theme(ratio = 1, grid = "none")
#'
#' # A smaller picture.
#' q <- data(mtcars) + point + x(wt) + y(mpg) + theme(width = 400, height = 300)
#'
#' # A panel 300 pixels wide and 200 tall; the image is as big as it needs to be.
#' s <- data(mtcars) + point + x(wt) + y(mpg) +
#'   theme(panel_width = 300, panel_height = 200)
#'
#' # Drawn as if by hand.
#' r <- data(mtcars) + point + x(wt) + y(mpg) + theme("sketch")
#' @export
theme <- function(preset = NULL, grid = NULL, ratio = NULL, tick_angle = NULL,
                  font_size = NULL, background = NULL, strip = NULL,
                  strip_text = NULL, frame = NULL, axis_label = NULL,
                  legend = NULL, sketch = NULL, width = NULL, height = NULL,
                  panel_width = NULL, panel_height = NULL, gap = NULL) {
  if (!is.null(preset) && !(is.character(preset) && length(preset) == 1)) {
    stop("gog: `theme()` takes a preset name first \u2014 `theme(\"minimal\")` \u2014 and ",
         "everything else by name: `theme(grid = \"none\")`.", call. = FALSE)
  }
  if (is.null(preset) && is.null(grid) && is.null(ratio) && is.null(tick_angle) &&
      is.null(font_size) && is.null(background) && is.null(strip) &&
      is.null(strip_text) && is.null(frame) && is.null(axis_label) &&
      is.null(legend) && is.null(sketch) && is.null(width) && is.null(height) &&
      is.null(panel_width) && is.null(panel_height) && is.null(gap)) {
    stop("gog: `theme()` sets nothing. Name a preset or a property, e.g. ",
         "`theme(\"minimal\")` or `theme(grid = \"none\", ratio = 1)`.", call. = FALSE)
  }
  # The values are checked in the engine too (`check_theme`), which is what makes
  # the rule the grammar's rather than this binding's. Checking here as well is
  # what puts the error on the line that wrote it.
  if (!is.null(grid) && !(is.character(grid) && length(grid) == 1 &&
                          grid %in% c("both", "x", "y", "none"))) {
    stop("gog: `theme(grid = )` is one of \"both\", \"x\", \"y\" or \"none\".",
         call. = FALSE)
  }
  if (!is.null(ratio) && !identical(ratio, "units") &&
      !(is.numeric(ratio) && length(ratio) == 1 && is.finite(ratio) && ratio > 0)) {
    stop("gog: `theme(ratio = )` is the panel's width divided by its height, one ",
         "positive number, or `\"units\"`, which draws one unit on `x` as long as one ",
         "unit on `y`. `ratio = 1` is a square.", call. = FALSE)
  }
  if (!is.null(tick_angle) && !(is.numeric(tick_angle) && length(tick_angle) == 1 &&
                                is.finite(tick_angle) && abs(tick_angle) <= 90)) {
    stop("gog: `theme(tick_angle = )` turns the x tick labels between -90 and 90 ",
         "degrees. Names that do not fit side by side are turned without it, so ",
         "state an angle only to choose one, such as `tick_angle = 45`.",
         call. = FALSE)
  }
  if (!is.null(font_size) && !(is.numeric(font_size) && length(font_size) == 1 &&
                               is.finite(font_size) && font_size >= 4)) {
    stop("gog: `theme(font_size = )` is how many pixels a tick label is, not a ",
         "multiplier, so it needs one number of at least 4. The default is 11, ",
         "and the axis names and the title are derived from it.", call. = FALSE)
  }
  if (!is.null(frame) && !(is.character(frame) && length(frame) == 1 &&
                           frame %in% c("full", "axes", "none"))) {
    stop("gog: `theme(frame = )` is one of \"full\" (a rectangle round the panel), ",
         "\"axes\" (bottom and left only) or \"none\".", call. = FALSE)
  }
  if (!is.null(background) && !(is.character(background) && length(background) == 1)) {
    stop("gog: `theme(background = )` needs a single color, e.g. ",
         "`theme(background = \"white\")` or `\"transparent\"`.", call. = FALSE)
  }
  if (!is.null(strip) && !(is.character(strip) && length(strip) == 1)) {
    stop("gog: `theme(strip = )` needs a single color for the band above each ",
         "panel, e.g. `theme(strip = \"white\")`.", call. = FALSE)
  }
  if (!is.null(axis_label) &&
      !(is.character(axis_label) && length(axis_label) == 1 &&
        axis_label %in% c("end", "beside"))) {
    stop("gog: `theme(axis_label = )` is \"end\" or \"beside\" \u2014 where each ",
         "axis's name is written: at the axis's far end, or centered along it.",
         call. = FALSE)
  }

  # `legend = FALSE` is how a channel leaves its own key out, so it is the likeliest
  # thing to be written here too; the refusal points at the channel.
  if (is.logical(legend)) {
    stop("gog: `theme(legend = )` says which side of the plot the legends are drawn on: ",
         "\"right\", \"left\", \"top\" or \"bottom\". To leave a legend out, write ",
         "`legend = FALSE` on the channel it decodes, as in ",
         "`color(continent, legend = FALSE)`.", call. = FALSE)
  }
  if (!is.null(legend) && !(is.character(legend) && length(legend) == 1 &&
                            legend %in% c("right", "left", "top", "bottom"))) {
    stop("gog: `theme(legend = )` is one of \"right\", \"left\", \"top\" or ",
         "\"bottom\": the side of the plot its legends are drawn on. To leave a legend out, ",
         "write `legend = FALSE` on its channel.", call. = FALSE)
  }
  if (!is.null(sketch) && !(is.logical(sketch) && length(sketch) == 1 && !is.na(sketch))) {
    stop("gog: `theme(sketch = )` is true or false \u2014 true draws the plot as if by ",
         "hand, and `theme(\"sketch\")` adds no gridlines and a white panel.",
         call. = FALSE)
  }
  if (!is.null(strip_text) && !(is.character(strip_text) && length(strip_text) == 1)) {
    stop("gog: `theme(strip_text = )` needs a single color for the strip's label. ",
         "Leave it out and gog picks the one that reads on the band.", call. = FALSE)
  }
  # One loop for both, because they are one property asked twice — see the
  # engine's `check_theme`, which states the same rule for every binding.
  for (side in c("width", "height")) {
    v <- get(side)
    if (!is.null(v) && !(is.numeric(v) && length(v) == 1 && is.finite(v) && v >= 40)) {
      stop("gog: `theme(", side, " = )` is how many pixels the plot asks for, so it ",
           "needs one number of at least 40. On its own it sizes the image; ",
           "composed with `|` or `/` it sizes the plot's cell in the arrangement.",
           call. = FALSE)
    }
  }
  for (side in c("panel_width", "panel_height")) {
    v <- get(side)
    if (!is.null(v) && !(is.numeric(v) && length(v) == 1 && is.finite(v) && v >= 20)) {
      stop("gog: `theme(", side, " = )` is how many pixels each panel takes, so it ",
           "needs one number of at least 20.", call. = FALSE)
    }
  }
  if (!is.null(gap) && !(is.numeric(gap) && length(gap) == 1 && is.finite(gap) && gap >= 0)) {
    stop("gog: `theme(gap = )` is how many pixels apart an arrangement's plots are drawn, so it ",
         "needs one number of 0 or more, e.g. `theme(gap = 8)`.", call. = FALSE)
  }
  structure(list(type = "theme", preset = preset, grid = grid,
                 ratio = ratio, tick_angle = tick_angle, font_size = font_size,
                 background = background, strip = strip,
                 strip_text = strip_text, frame = frame,
                 axis_label = axis_label, legend = legend, sketch = sketch,
                 width = width, height = height, panel_width = panel_width,
                 panel_height = panel_height, gap = gap),
            class = "gog_atom")
}

#' Set the plot title.
#'
#' A bold line above the plot. A title wider than the plot is written on two
#' or more lines, broken between words.
#' @param text  The title, as a character string.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' p <- data(mtcars) + point + x(wt) + y(mpg) +
#'   title("Heavier cars go fewer miles on a gallon")
#' @export
title <- function(text) {
  # Only the bare call is catchable here, and it is worth catching because R's own
  # "argument is missing" names neither `title()`. Two other spellings are not:
  # `title(main = "...")` is rejected by argument matching before this body runs
  # (R says `unused argument`, which at least names the argument), and
  # `title("...")` is well formed in both readings, so nothing can tell the plot's
  # title from a line written onto a base R plot. Catching those would mean a
  # `...` in the signature, which would swallow every mistyped argument name to
  # buy one message, so they are documented instead. `box()` is the same ruling.
  if (missing(text)) {
    stop("gog: `title()` takes the title as one string, as in `title(\"Life ",
         "expectancy\")`. To write on a base R plot, that is ",
         "`graphics::title(main = )`, the function this atom's name masks.",
         call. = FALSE)
  }
  structure(list(type = "title", value = text_value(text, "title")),
            class = "gog_atom")
}

#' Set a subtitle, a second line under the title.
#'
#' It is smaller and lighter than the title. Use it for detail that would make
#' the title too long, such as which years the numbers cover. A subtitle wider
#' than the plot is written on two or more lines, broken between words.
#' @param text  The subtitle, as a character string.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' p <- data(mtcars) + point + x(wt) + y(mpg) +
#'   title("Heavier cars go fewer miles on a gallon") +
#'   subtitle("32 cars from 1973 and 1974")
#' @export
subtitle <- function(text) {
  structure(list(type = "subtitle", value = text_value(text, "subtitle")),
            class = "gog_atom")
}

#' Set a caption, a line at the bottom of the plot.
#'
#' A small line at the bottom of the picture, lined up with the left side of
#' the panel: the source of the numbers, as a printed figure carries one. A
#' caption wider than the plot is written on two or more lines, broken
#' between words.
#'
#' A whisker or a band looks the same whether it shows a confidence interval, a
#' standard deviation or a standard error. So when a plot has no caption and
#' draws `confidence`, `deviation`, `standard_error`, `smooth_band`,
#' `straight_band`, or `range` between two percentiles, gog writes a caption
#' that says what the interval measures, such as "95% confidence interval of
#' the mean". A caption you write replaces it, and `caption(FALSE)` leaves the
#' plot with no caption.
#' @param text  The caption, as a character string, or `FALSE` for no caption.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' p <- data(mtcars) + point + x(wt) + y(mpg) +
#'   title("Heavier cars go fewer miles on a gallon") +
#'   caption("Source: Motor Trend, 1974")
#'
#' # No caption, where gog would write one naming the standard error.
#' p <- data(iris) + interval * standard_error + x(Species) + y(Petal.Length) +
#'   caption(FALSE)
#' @export
caption <- function(text) {
  # `FALSE` is sent as an empty caption, which draws none (ruled 2026-12-21).
  if (isFALSE(text)) {
    return(structure(list(type = "caption", value = ""), class = "gog_atom"))
  }
  if (!is.character(text) || length(text) != 1L || is.na(text)) {
    stop("gog: `caption()` needs a string, e.g. `caption(\"Source: Gapminder\")`, ",
         "or `FALSE` for no caption.", call. = FALSE)
  }
  structure(list(type = "caption", value = text), class = "gog_atom")
}

#' Set the name written on the x axis.
#'
#' By default it is the column's name.
#' @param text  The label, as a character string.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' p <- data(mtcars) + point + x(wt) + y(mpg) + x_label("Weight (1000 lb)")
#' @export
x_label <- function(text) {
  structure(list(type = "x_label", value = text_value(text, "x_label")),
            class = "gog_atom")
}

#' Set the name written on the y axis.
#'
#' By default it is the column's name.
#' @param text  The label, as a character string.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' p <- data(mtcars) + point + x(wt) + y(mpg) + y_label("Miles per gallon")
#' @export
y_label <- function(text) {
  structure(list(type = "y_label", value = text_value(text, "y_label")),
            class = "gog_atom")
}

#' Set the name written on the z axis.
#'
#' Sets the name of the z axis, as `x_label()` and `y_label()` do for the other
#' two.  It is used only in a 3-D plot, where the axis names are written along
#' the edges of the cube.  Without `z()`, gog warns that the label is ignored.
#' @param text  The label, as a character string.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' # A hill from R's volcano table, one point in every 30 m.
#' v <- volcano[seq(1, 87, by = 3), seq(1, 61, by = 3)]
#' hill <- data.frame(north = rep(seq_len(nrow(v)), ncol(v)) * 30,
#'                    east = rep(seq_len(ncol(v)), each = nrow(v)) * 30,
#'                    elevation = as.vector(v))
#' p <- data(hill) + surface + x(east) + y(north) + z(elevation) +
#'   z_label("Elevation (m)")
#' @export
z_label <- function(text) {
  structure(list(type = "z_label", value = text_value(text, "z_label")),
            class = "gog_atom")
}

#' Set the name written on a legend.
#'
#' A legend is named after its column: `color(gearbox)` draws a legend named
#' "Gearbox". These five words give a legend a name of your own, as `x_label()`
#' names the x axis. There is one word for each channel that draws a legend. An
#' empty name, `color_label("")`, leaves the name out, and the legend's entries
#' stay.
#'
#' Three pairs of channels share one legend when they map the same column:
#' `color` with `shape`, `color` with `pattern`, and `size` with `opacity`.
#' Either channel's word names that legend, and two different names for it are
#' refused. A name is also refused when the plot draws no such legend: when
#' nothing is mapped to the channel, or when the channel sets `legend = FALSE`.
#'
#' Where the word is written decides which legend it names. Written after a
#' mark, it names the legend of the column that mark maps. Written before the
#' marks, it names the plot's legend for that channel. A plot draws a legend for
#' each column, so when two layers map one channel to two columns, write each
#' name after the mark whose legend it names; a name written before the marks
#' is refused there.
#' @param text  The name, as a character string. `""` leaves the name out.
#' @return A `gog_atom` added to a plot with `+`.
#' @examples
#' cars <- data.frame(wt = c(2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19),
#'                    mpg = c(21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4),
#'                    hp = c(110, 110, 93, 110, 175, 105, 245, 62),
#'                    gearbox = c("manual", "manual", "manual", "automatic",
#'                                "automatic", "automatic", "automatic", "automatic"))
#' named <- data(cars) + point + x(wt) + y(mpg) + color(gearbox) +
#'   color_label("Transmission")
#' unnamed <- data(cars) + point + x(wt) + y(mpg) + color(gearbox) + color_label("")
#' sized <- data(cars) + point + x(wt) + y(mpg) + size(hp) + size_label("Horsepower")
#' shaped <- data(cars) + point + x(wt) + y(mpg) + shape(gearbox) +
#'   shape_label("Transmission")
#' counted <- data(cars) + bar * count + x(gearbox) + pattern(gearbox) +
#'   pattern_label("Transmission")
#' faded <- data(cars) + point + x(wt) + y(mpg) + opacity(hp) +
#'   opacity_label("Horsepower")
#' # Two columns on color, a name after each mark for its own legend.
#' both <- data(cars) + x(wt) + y(mpg) +
#'   point + color(hp) + color_label("Horsepower") +
#'   line * straight + color(gearbox) + color_label("Transmission")
#' @export
color_label <- function(text) legend_label_atom("color_label", text)

#' @rdname color_label
#' @export
size_label <- function(text) legend_label_atom("size_label", text)

#' @rdname color_label
#' @export
shape_label <- function(text) legend_label_atom("shape_label", text)

#' @rdname color_label
#' @export
pattern_label <- function(text) legend_label_atom("pattern_label", text)

#' @rdname color_label
#' @export
opacity_label <- function(text) legend_label_atom("opacity_label", text)

# The five words share one form: the name, checked to be one string.
legend_label_atom <- function(type, text) {
  structure(list(type = type, value = text_value(text, type)), class = "gog_atom")
}

# The words that name a legend, and the channel each names, in the order the
# book lists the channels that draw a legend.
LEGEND_LABELS <- c(color_label = "color", size_label = "size", shape_label = "shape",
                   pattern_label = "pattern", opacity_label = "opacity")
