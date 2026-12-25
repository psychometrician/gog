# Changelog

All four packages share one version number and are released together: `gog` on
CRAN-style repositories and PyPI, `GrammarOfGraphics` on Julia's General, and
`grammar-of-graphics` on npm. A version means the same grammar in every one.

## 0.6.8 (2026-12-23)

### Added

- **`levels` and `at` cut a color scale into classes.** `color(poverty, levels =
  5)` asks for about five classes, each with one color, cut at round numbers,
  and `color(poverty, at = c(10, 20))` cuts at the values you name. The legend
  is a strip with one block of color for each class, and each cut's value where
  the color changes. They work on every mark that takes a column of numbers on
  `color`, on dates, on a log scale, and with `limits`, `outside` and `reverse`.
  A value equal to a cut belongs to the class above it. A sentence with both
  `levels` and `at` is refused. So is either one on a column of text, on a
  position, or on a channel for categories such as `shape`.
- **`levels` and `at` cut a size or an opacity into classes too.**
  `size(population, at = c(1e7, 1e8))` draws three sizes, and
  `opacity(population, levels = 5)` asks for about five opacities. The legend
  draws one sample for each class and writes the class's range of values beside
  it, such as `10M to 100M`. When `color` and `size`, or `color` and `opacity`,
  cut one column at the same values, one legend shows both.
- **`text` writes a region's name once on a map.** On a `map()` or a
  `globe()`, `text + group(country) + label(country)` on a table of boundaries
  writes each country's name once, where the country is widest. A name that would
  cover a larger region's name, or that the edge of the map would cut, is left out,
  and a message counts them and names the largest. `text * repel` writes every name,
  moved off the others. A label or a color that changes along one region's outline
  is refused, and so is a `group()` whose rows are not outlines. `group()` on a
  `text` of a map was refused before.
- **`theme(ratio = "units")` draws equal units on both axes.** One unit on `x`
  is drawn as long as one unit on `y`, so a circle in the data is drawn round and
  the line y = x runs at 45 degrees. The panel takes the shape the two axes need,
  and each axis keeps its range. It works on numbers, on dates and on two log
  axes, in every panel of a facet, and with one of `panel_width` and
  `panel_height`. It is refused when the two axes have no unit in common, such as
  a category or a date beside a number, and when the panel would be too thin to
  read. A number, as in `ratio = 1.5`, still sets the panel's width divided by its
  height.
- **`style(background = )` draws a box behind each label.** On `text`,
  `style(background = "white")` puts a filled box in that color behind every
  label, in every space. With a box, `border_color` and `border_size` draw the
  box's outline, and not a halo around the letters. With `border_color` alone, the
  outline is 1 pixel wide. With `border_size` alone, it has the letters' color.
  `repel` and `nudge` move the box with its label, and the axis leaves room for it.
  `background` is refused on every other mark, and a transparent box with no
  outline is refused too.
- **`outside = "end"` keeps the values past the limits.** On `color`, `size` and
  `opacity`, `color(life, limits = c(50, 75), outside = "end")` paints a value
  above 75 in the color of 75 and a value below 50 in the color of 50. Before,
  both were always left out. The legend marks each end that a value passed, as
  `≥ 75` and `≤ 50`. `"drop"` is the default and still leaves them out. On a log
  scale, a zero below a stated low end is drawn as that end. `outside` is
  refused with no `limits`, on a position, on a channel for categories such as
  `shape`, and on a column of text. The message that counts the values left out
  now names `outside`.
- **`style(gap = )` sets the space between a mosaic's cells.** On `zone *
  partition(a, b, cross = TRUE)`, it is the share of the plot's width left empty
  between two parts of the first level, and each level after it leaves half as
  much. `gap = 0` draws the cells touching, which reads better when a level has
  many parts. The default is 0.02, as before, and names written in the cells by
  a `text` layer move with them. A nested partition refuses `gap` and suggests
  `style(border_color = "white")`.
- **`ticks` names the categories to label.** On a categorical axis,
  `y(country, ticks = c("China", "India"))` labels only those categories, and
  every other category keeps its place. One name is enough. With `free`, each
  panel labels the names it holds. A name that is not on the axis is refused,
  and the message suggests one that is close to it. `ticks` on a categorical
  axis was refused before. When an axis has no room for all its names, the
  message about it now says that `ticks` chooses which ones are drawn.
- **A new transform, `standard_error`, draws the mean and its standard error.**
  `interval * standard_error` draws each group's mean with one standard error on
  each side, and `standard_error(2)` draws two standard errors on each side. It
  works on the same marks as `deviation`: as a whisker, a band or two lines, and
  in the cube.
- **A rule beside a category spans that category's slot.** `rule + x(species) +
  y(petal_length)` draws a short line across the slot for each row. Before, it
  was refused for naming two positions. In `polar()`, on a `globe()` or a
  `map()`, and with `style(reach = )`, such a rule is refused.
- **A rule marks a statistic.** `rule` takes `mean`, `median`, `sum`, `max`,
  `min`, `quantile` and `count`. `rule * mean + x(species) + y(petal_length)`
  draws a short line at each species' mean, and `rule * mean * dodge` sets the
  lines of a `color()` split side by side. With one number alone, `rule * mean +
  y(life)` draws one line across the panel at the mean of all the rows. `rule *
  mean + x(species)` is refused, because it names no column of numbers, and the
  message shows where to write one. A rule with `bin`, `density`, `proportion`, a
  fit such as `smooth` or an interval such as `range` is refused, and the message
  names the statistics a rule takes. It also suggests a `line` with the same
  transform, when that sentence draws.
- **`theme(panel_width = , panel_height = )` sets the size of a panel.**
  `theme(panel_width = 300, panel_height = 200)` makes each panel 300 by 200
  pixels, and the image grows or shrinks to hold the axes, the legend and the
  title around it. Two plots with different legends draw panels of one size,
  each panel of a faceted plot takes the size, and a plot in an arrangement
  keeps it. With `ratio`, give one of the two sizes, and the ratio gives the
  other; `ratio` with both is refused, as are `width` with `panel_width` and
  `height` with `panel_height`. A `map()` takes only one of the two panel sizes,
  and an arrangement's own `theme()` takes neither.
- **Atoms can be kept in a variable, as a block.** Atoms joined with `+` and no
  table make a block, as in `house <- theme("bw") + palette("okabe")`, and
  `+ house` gives the same plot as writing those atoms there. There is one
  difference: a `palette()` or a legend's name before the block's first mark
  applies to the whole plot, wherever the block is added. In JavaScript a block is
  an array given to `plot()`. A block can hold atoms for the whole plot, such as
  `theme()`, and layers that start with their own mark, such as `bar * mean +
  style(opacity = 0.5)`. A channel or `style()` before a block's first mark is
  refused, and so is a facet inside a block. A sentence such as
  `data(df) + (point + x(a)) + y(b)` now draws the plot it draws without the
  parentheses. Before, it was refused. Parentheses that add a second `data()` to a
  plot, as in `+ (data(df) + line)`, are still refused, and the message now says
  that parentheses with no `data()` make a block.
- **The book has a chapter on the results of an experiment.** The new cookbook
  chapter, *The results of an experiment*, draws four experiments whose results
  are included with R. It draws each group's mean with its error bar over the
  measurements, the three intervals an error bar can show, one line for each
  patient measured under two drugs, an interaction plot, chicks on four diets
  over time, and stars from a significance test. Its five tables, `plants`,
  `plant_tests`, `tooth_growth`, `sleep_trial` and `chicks`, are read with
  `gog_table()`, as the book's other tables are.
- **The book has a Korean edition.** Every chapter is translated, at
  <https://psychometrician.github.io/gog-book/ko/>. The code, the data and the
  plots are the same in both editions, and a menu above the list of chapters
  opens the same page in the other language.
- **The book standardizes a heatmap, and adds a strip of colors to it.** The
  Cluster chapter draws its clustered heatmap on standard scores, so that
  nutrients measured in different units can be compared, and names each food's
  group in a strip of colors below the tiles. Its two new tables are
  `nutrient_scores` and `food_groups`.

### Changed

- **A mark and its facet in parentheses are refused.** R, Python and Julia drew
  `data(df) + x(a) + y(b) + (point | facet(g))` before. A facet splits the whole
  plot, so the message now says to write it after the plot, as in `data(df) + x(a) +
  y(b) + point | facet(g)`. JavaScript never drew it.
- **A plot of an interval gets a caption that names the interval.** A plot with
  no `caption()` that draws `confidence`, `deviation`, `standard_error`,
  `smooth_band`, `straight_band`, or `range` between two percentiles now has a
  caption that names the statistic, such as "95% confidence interval of the mean"
  or "Mean ± 1 standard error". The caption makes the panel 18 pixels shorter at
  the default size. A caption you write replaces it, and `caption(FALSE)` leaves
  the plot with no caption. For a plot with no title, the name a screen reader
  reads ends with the statistic's name, even with `caption(FALSE)`. An empty
  caption, `caption("")`, now leaves the plot with no caption too. Before, it kept
  the room for one.
- **A map of part of the earth is centered on that part.** With `map(preserve =
  "area")`, the default, a map of 180 degrees of longitude or less is drawn
  around its own middle, so a country such as Korea is upright. Before, every
  equal-area map was centered on longitude 0, so Korea and the United States
  were drawn slanted. The map keeps the area of every region, as before. The
  gridlines of such a map bend in both directions, and a `rule` at a longitude
  or a latitude bends with them.
- **A world map shows the whole earth inside its own edge.** With
  `map(preserve = "area")`, a map of more than 180 degrees of longitude has the
  earth's own curved edge as its frame, and gridlines every 30 degrees. Before,
  it was drawn in a rectangle, with empty corners. Longitude `limits` of less than
  360 degrees still draw a rectangle.
- **Map axes are labeled `60°N` and `120°W`, and have no names.** Before, the
  labels were `60°` and `-120°`, and the axes were named after their columns, such
  as `Lon` and `Lat`. Longitude 185 is labeled `175°W`. `x_label()` and `y_label()`
  still write a name.
- **A map takes only the height it needs.** An image that holds only maps, on
  their own or arranged together, is no taller than they need, so a wide map has no
  empty space above and below it. `theme(height = )` still sets a height.
- **Countries under other marks are light gray.** A `zone` with `group()` and
  no color of its own is light gray on a `map()` or a `globe()` when the plot has
  another layer. Before, it was blue, or nearly black beside a layer with a color
  legend, so the marks over it were hard to see. A `style(color = )` or a `color()`
  you write is used as before, and a `zone` drawn alone is still blue.
- **A region with no value stays on the map.** Where the column on `color()` is
  missing, a `zone` with `group()` is drawn in light gray, and the legend names that
  gray "no data". Before, the region was left out, and a message counted its points.
- **`limits` on a map cut a region at the map's edge.** A country or an outline
  that crosses the edge of the map keeps its shape up to the edge. Before, its
  points past the limits were removed and the points on either side were joined,
  which gave the country a false shape. A message counts the regions or the paths
  left out, and not their points, and the legend and the color scale cover only the
  ones the map shows. Limits that no region reaches are refused. A place drawn with
  `point` or `text` is still left out as one row.
- **Two numbers for one longitude are drawn at one place.** On a map, 182 and
  -178 are the same longitude, so a map with `limits` from 163 to 195 shows a place
  that the table writes as -178. Before, that place was left out. On a map of the
  whole earth, a point at 190 is drawn at `170°W`. `limits` that cover 360 degrees
  draw the whole earth with their middle in the middle of the map, so
  `x(lon, limits = c(-30, 330))` is a world map centered on the Pacific. Before,
  that sentence left the Americas out.
- **`free` on a map is refused.** Before, `free` stretched each panel by itself, so
  areas could not be compared, and the numbers on the axis were not degrees. The
  message suggests one map for each part instead.
- **`theme("sketch")` looks drawn with a pen.** Lines are thicker and stay smooth
  at any zoom, shapes are filled with solid color inside a black outline, dots
  are round, and the words are written in handwritten capitals. Before, the lines
  were thin, with uneven edges, and the words kept the usual font. An `opacity`, a
  `border_color` or a `font_size` that you set is kept.
  - The letters are part of the drawing, so no font has to be installed, and the
    plot looks the same on a page, in a PDF and in a PNG. The words cannot be
    selected on a page.
  - The default `font_size` of a sketch is 16 and not 11, because handwritten
    capitals are shorter than printed ones of the same size.
  - A title or a label with a character that has no handwritten form, such as a
    Korean letter, is written entirely in the reader's system font.
  - Very small shapes have no outline, so their colors still show. Dots have none
    when most of them are covered by other dots.
  - Plots without the sketch are unchanged.
  - The book now says that gog takes this style from matplotlib's `plt.xkcd()`,
    which follows the web comic *xkcd*.
- **`smooth` and `smooth_band` need three different values of `x`.** Over two,
  such as a table with two years, `line * smooth` drew two flat lines and a jump
  between them. It is now refused, and the message suggests `line * straight`,
  which draws one straight line. When only some groups have two values, the
  others are drawn, and a message names the groups that get no curve.
  - A `span` too small to reach a second value of `x` drew flat lines with jumps
    between them. It is now refused, and the message names the smallest span
    that works.
  - The rows are counted after `limits` leaves some out, and in each frame of a
    `play()`. When too few are left for a `smooth` or a `straight`, the plot is
    now refused. When that is true of only some frames, those frames have no
    line, and a message names them. Before, the plot was drawn without the line,
    and no message said why.
- **A flow that draws no axis refuses `x_label()`, `y_label()` and
  `tick_count`.** With `same_places = TRUE` or `layered = TRUE`, `flow()` draws no
  axis, but all three were accepted and not drawn. They are now refused. For
  `x_label()` and `y_label()`, the message suggests saying what the bands measure
  in `title()` or `subtitle()`. `ticks` was refused already, and its message no
  longer suggests `tick_count`. `style(nudge = )` on the names of these flows was
  accepted and moved nothing. It is refused too, because each name is already
  beside its place. `decimals`, `short` and `percent` on the amount are refused
  as well.
- **A label that the panel's edge cuts is named in a message.** A label past an
  end you stated with `limits`, one that needs more than about a quarter of the
  panel, and one past the rim in `polar()` were cut, and no message said so. The
  message now names them and says which change prints them whole: `limits` that reach
  further, smaller letters, or a larger plot.
- **A label is printed in white where white is easier to read.** With no color
  set, `text` printed every label in one dark color, so a number on a dark cell
  or bar was hard to read. Each label is now dark or white, whichever is easier
  to read on what is under it: a shape, the panel, or the label's own halo or
  box. Under a see-through fill, gog uses the color you see: the fill mixed with
  what is behind it. A label partly on a dark bar and partly on a light panel
  stays dark. `style(color = )` and a mapped `color` are used as before.
- **Plots that run one axis in opposite directions share its scale.** Before, when
  two plots of an arrangement named the same column on the same axis and one had
  `reverse = TRUE`, each axis had its own range. In a population pyramid, a bar of
  38,900 people and a bar of 45,800 could have the same length. Both axes now cover
  one range, and each plot still shows its own axis. The same holds for two plots
  that differ in `ticks` or `tick_count`. Two plots with different `limits`, or a
  different `scale`, keep a scale each, as before.
- **A misspelled category is answered only with a close one.** A refusal that
  ends with "Did you mean" no longer suggests a short name that shares only a
  letter or two, such as `Cuba` for `USA`.
- **A long title, subtitle or caption is written on two or more lines.**
  Before, a title, subtitle or caption wider than the plot went past the
  plot's edges, and the words outside them were not shown. This happened most
  in a row of plots side by side. Now it is broken between words, onto as few
  lines as it needs. Each extra line makes the panel shorter by the height of
  that line. Words inside parentheses, such as `density(places = 24)`, stay on
  one line. A title, subtitle or caption that fits is drawn exactly as
  before.
- **A `step` along categories draws the outline of the bars.** With a category
  on `x` or `y`, each value is held across its own category, and the outline
  starts and ends at 0, as `step * bin` outlines a histogram. Before, a value
  was held from the middle of its category to the middle of the next one, so
  the outline did not match the bars, and the last category had no flat part.
  `bar + step` now draws bars with one outline around all of them. A `step` along
  numbers or dates is drawn exactly as before.
  - The measured axis now reaches 0, as it does for bars, unless you give it
    `limits`. The two lines of `step * range` and the other transforms that
    give a low and a high value are held across each category too, but they do
    not go down to 0.
  - A category that a series has no row for leaves a gap in the outline.
    Before, the previous category's value was drawn across the gap.
  - A category alone in its series draws, so `step * mean + x(continent) +
    y(life) + color(continent)` outlines each continent in its own color. Before,
    it was refused, as was a `step` split by `facet()` or `play()` on the category
    it runs along.
  - In `polar()`, each value is an arc centered on its category, and the radius
    starts at 0.

### Fixed

- **A plot whose size is not a whole number of pixels fits its column.** In a
  notebook or a Quarto document, a plot wider than its column is drawn smaller, to
  fit. Before, a plot whose width or height was not a whole number, such as one with
  `theme(width = 900.5)`, kept its full width and was cut off, with a scroll bar
  under it.
- **A legend's box is as tall as its samples.** Before, when a line and a point
  shared a `size` legend, the largest circle was drawn past the bottom of the
  box.
- **A map with empty space around it no longer shrinks the plots beside it in an
  arrangement.** A map keeps its shape, so it often has empty space around it, and
  the other plots were made smaller to line up with its edges. In
  `(map_a / scatter) | map_b`, the scatterplot was 26 pixels tall, and it is now 231.
  Plots in one column, or in one row, still line up with a map there. When a map's
  legend takes up the empty space, a plot above or below the legend can still be
  made narrower.
- **The name of a `y` axis is no longer cut in an arrangement.** When plots
  shared a scale whose numbers were longer than a plot's own, the axis name of
  that plot could be drawn past the left edge.
- **A missing value in one table no longer drops a row because of another table's
  layer.** Before, in a plot of two tables with a column of the same name, a missing
  value in that column dropped the row even when only the other table's layer used
  the column.
- **A map across the 180th meridian is drawn in one piece.** Russia alone, or the
  countries of Oceania, is now one piece. Before, it was drawn at the two ends of a
  map of the whole earth. A path that crosses the Pacific is one line on such a
  map, and is still cut at the edge of a map of the whole earth.
- **Contour lines on two sides of a world map are not joined.** On `map()`,
  `path * density` and `path * contour` drew straight lines from one ring to the
  next, across the edge of the map, when the two were more than 180 degrees of
  longitude apart.
- **An outline that touches its own first point is closed.** A county made of two
  parts that meet at one corner was reported as an outline that never returns to
  where it started. The message named 11 counties of the United States, and none of
  them was open.
- **A map makes room for the names at its edge.** On `map()`, a name past the
  last place was cut at the panel's side, so "Busan Metropolitan City" printed
  as "Bu". The map is now widened to hold it, as an axis is. An end stated with
  `limits` stays where it is.
- **A `zone` with a statistic that a `map()` or a `globe()` cannot draw now gets one
  message about it, not several.** So does a `bar` on a `globe()`. Before, `zone *
  count + map()` got two messages: that a number owns no cell, and that a map does
  not draw it. For a statistic of a column, such as `mean`, the message suggests
  `zone * bin * mean + color(<column>)`. It suggests the same plot without `map()`
  or `globe()` only when that plot draws.
- **The names on an arc diagram stay on the image.** With `style(size = )` or
  `style(angle = )` on `text * flow(from, to, same_places = TRUE)`, the image
  left room for small, level names, so a larger name lost its first letters, and
  a turned name lost most of its letters. The room is now measured from the
  names as drawn, and names under the axis turn when they would otherwise touch.
  A name turned to a negative angle was drawn over the slots. It is now drawn
  outside them.
- **Every panel of a faceted arc diagram shows its names in full.** In stacked
  panels, the panel below cut off the names in every panel except the lowest. In
  panels side by side, with the amount on `y`, the names covered the panel to
  their left. Each panel now has room for its own names. When the names under the
  axis touch in one panel, the names in every panel are turned.
- **`style(angle = )` turns the names of a chord diagram.** It was accepted and
  changed nothing. Every name is now written at that angle, outside the ring, and
  `style(angle = 0)` writes the names horizontally. With no angle, each name
  points outward, as before.
- **`style(border_size = )` draws a halo on the names of every flow.** On
  `text * flow(from, to, same_places = TRUE)` and on `text * flow(from, to,
  layered = TRUE)` it was accepted and drew nothing. Both now draw it, as a flow
  between stages already does.
- **`ticks` places the ticks of a flow's count axis.** On a flow between stages,
  `ticks` was always refused when the count was on `x`. When it was on `y`, a tick
  at 0 or at the total was refused in many plots, and the message gave a wrong range
  for the axis. On either axis, gog now draws every tick from 0 to the total. A tick
  past the total is refused, and the message gives the range the axis covers.
- **`ticks` reaches the outer edges of a histogram and of binned tiles.** A tick
  at the outer edge of the first or last bar of `bar * bin`, or of the tiles of
  `zone * bin`, was refused as outside the axis. It is now drawn.
- **An axis that holds a count, a share or a density refuses settings it cannot
  follow.** With `bar * count`, some settings on `y(count)` were accepted and
  not followed. They are: one tick alone, the same tick twice, `ticks` together
  with `tick_count`, `base` with no log scale, `scale = "category"`, `scale =
  "time"`, and `free` on a plot with one panel. Each is now refused with its
  reason, as on any other continuous axis. `ticks` together with `free` drew the
  ticks in every panel, and it is now refused too, as it is elsewhere. The `y`
  of a flow is checked this way as well, as its `x` already was.
- **A partition refuses the settings for an axis's numbers.** An icicle chart, a
  sunburst and a mosaic write no numbers on their axes, so `tick_count`,
  `decimals`, `short` and `percent` on a position changed nothing. They are now
  refused. `ticks` was refused already, and its message now gives this reason.
- **A tall plot fits the page in a PDF made from R.** In an R Markdown or Quarto
  document rendered to PDF, a plot was made as wide as the text whatever its
  height, so plots arranged in a column could continue past the bottom of the page. A
  plot too tall for the page is now made smaller to fit on it. Every other plot
  is the size it was.
- **A label beyond the data no longer touches the panel's edge.** A label past
  the largest or smallest value, such as a star set above a group's highest
  point with `style(nudge = "up")`, could touch the top of the panel. The axis
  now extends past such a label, leaving a space half as wide as the axis's
  margin. A plot whose labels are farther from the edge than that is drawn
  exactly as before.
- **More refusals suggest a sentence that draws.** Before, when the plot had a
  `color()` of its own, some refusals suggested a sentence that gog also refused:
  - For `path * mean + x(continent) + color(continent)`, the message suggested a
    `line`, which joins nothing because each color has one position. It now
    suggests `point * mean + y(<column>)`, or an `interval` for a pair such as
    `range`. The messages for `line * count + y(life)`, `line * proportion +
    y(life)` and `line * bin` over a category name the `point` that draws, too.
  - In the cube, a message suggests bars for a fit, for `bar * mean` or
    `bar * count` over two numbers, and for a `text` that counts. When a
    `color()` splits them, the suggestion now has `* dodge(along = "x")`, which
    draws the groups side by side.
  - The colored floor suggested for `surface * floor` is `zone * density *
    floor + color(density)`, and `zone * count` is suggested without the
    `color()` it cannot read.
  - `density` over categories suggests `text * proportion` to a `text` with a
    `label()`, and `point * proportion` to a `point` with a `shape()`, where
    `bar * proportion` cannot draw them.
  - "Use a mark that maps it" no longer names a `line` that would have one
    position for each group.
- **A missing value no longer moves a category.** In a table with no declared
  order, a category whose first row had a missing value was placed after the
  categories that follow it, so `a b c` was drawn `a c b` on the axis, in the
  legend and across the panels. Categories now keep the order of your table.
  - A `line`, `area`, `step` or `path` with no transform keeps a category with no
    value in its own place on the axis, and breaks there. Before, that category
    was at the end of the axis, and a `line`, `area` or `step` joined the two
    categories it belongs between. A `path` already broke there.
  - A `path` breaks at a row whose category itself is missing. Before, it was drawn
    through a place with no name at the end of the axis.
  - `order()` puts a category with no value to sort by last, in ascending and in
    descending order. Before, its missing value was sorted as 0.
- **`limits` on `color`, `size` and `opacity` applies to a computed value.** In
  `zone * mean + x(a) + y(b) + color(v, limits = c(0, 60))`, rows with a `v`
  above 60 were left out before the mean was computed, so a cell whose mean is
  40 could be drawn in the color of 20. The mean is now computed from all the
  rows of the cell and then compared with the limits.
  - A computed value outside the limits is left out, and a message says how
    many. A count of 12 under `color(count, limits = c(4, 8))` was drawn in the
    color of 8, with no message.
  - A limit on a column of your table with no transform is unchanged: rows
    outside it are left out, with the same message.
  - When every computed value is outside the limits, the plot is refused, and
    the message gives the range the values cover. The same is true of `limits` on
    `x` and `y`. Before, they drew an empty panel.
- **A line breaks where `limits` leaves out a value.** In `line + x(day) + y(v,
  limits = c(0, 50))`, a row with a `v` above 50 was left out and the line
  joined the values beside it, so a day that reached 90 looked flat. In `line *
  mean`, the line ran past the panel's edge and was cut there, with no message.
  Both now break at the value left out, as they break at a missing value, and a
  message says how many are left out. `area`, `step`, `ribbon` and `path` break
  in the same way, and so do limits on `color`, `size` and `opacity`.
  - A curve such as `line * smooth`, `line * straight` or `area * density` does
    not break. It is drawn up to the limit and cut there, as before. In
    `polar()` it is now cut at the circle. Before, it continued outside the
    circle.
  - A value with a break on each side has no neighbor to join, so nothing is
    drawn for it. A message now says so, at a missing value too, and suggests
    `+ point`.
- **A legend beside a log axis shows the column's own values.** With
  `y(v, scale = "log") + color(v)`, the legend showed logarithms, 1.7 to 3.3 for
  values from 50 to 2,000, and `limits` on `color` did not match them. `size`
  and `opacity` had the same error, as did an axis with `scale = "power"`. The
  color scale is now linear in the values, as it is without the log axis, unless
  `color` has a `scale` of its own.
- **`color(proportion)` colors the bars of a cube.** `bar * sum * proportion +
  x(a) + y(b) + z(v) + color(proportion)` drew every bar in one color, and
  `point` drew every point in one color.
- **A refusal for a missing `y()` suggests `count` in more plots.** `line * mean +
  x(continent) + play(year)` is refused, and the message now suggests `line *
  count`. Before, a `play()`, a facet or a color removed that suggestion for `line`,
  `step` and `area`, even when the count draws. Where the count would draw nothing,
  the message names the mark that draws.
- **Suggestions for `box`, `interval` and `ribbon` show where your columns go.**
  `box + x(group) + y(value)` read as columns of your table; it is now
  `box + x(<category>) + y(<measure>)`.

## 0.6.7 (2026-12-20)

### Added

- **A card on a point, a label or a bar that `jitter`, `dodge`, `stack` or
  `repel` moves.** On a web page, the pointer now shows a row's card on a point
  moved by `jitter` or `dodge`, a label moved by `dodge`, `stack` or `repel`,
  and a bar moved by `dodge` or `stack`. The pointer finds each mark where it is
  drawn after the move, and anywhere inside a bar. `card()` adds columns to the
  card on these plots, so `data(gapminder_2007) + point * jitter +
  x(continent) + y(life) + card(country)` shows the country of each point. On a
  brushed plot, a click on a dodged or stacked bar leaves a stamp: the bar's
  values stay on the plot. A saved SVG or PNG file is unchanged. A brush still
  does not select the marks of a layer that `jitter`, `repel` or a swarm
  (`point * dodge`) moves. When the plot also has a layer that can draw a
  selection, the moved layer is drawn whole, with no mark dimmed, and a note
  says so. When it has none, the brush is refused.
- **The book has a matplotlib and seaborn phrasebook.** A new appendix gives
  the gog sentence, in Python, for the matplotlib, seaborn, seaborn.objects and
  pandas calls you already write. It also says what behaves differently:
  seaborn's intervals come from resampling, and it sets bars and boxes side by
  side by default. gog reads the pandas table that seaborn reads, so both work
  in one notebook. The book's `llms.txt`, a plain-text file for AI assistants,
  holds the new appendix too.
- **The book compares gog's coverage with matplotlib and seaborn.** A second new
  appendix, beside the one for ggplot2, names the plots gog draws that
  matplotlib and seaborn have no function for. It sorts what they draw that gog
  does not by reason: refused with a written decision, Python's job, missing
  with the direction already settled, or not decided either way.
- **Each package's page shows its cheatsheet.** The README shows the first
  page of the sheet written in that package's language, and a click on it
  downloads the PDF. The sheets are built again for this release. The sheets
  at 0.6.6 still said gog 0.6.5 at the foot of each page.

### Changed

- **A plot's accessible name says every channel that maps a column.** The name a
  screen reader says for a plot with no title gave its positions and its `color`
  columns only. So `line + x(month) + y(deaths) + color(cause) + group(period)`
  and the same sentence with `pattern(period)`, two different plots, were both
  named "Lines, x is month, y is deaths, color by cause". The name now adds
  "size by", "shape by", "opacity by", "pattern by", "label by", "grouped by"
  and "played by", in the words of the book's read-aloud sentences. A `group`
  column that `color`, `pattern` or `shape` already maps changes nothing in the
  picture, so the name does not say it.
- **The refusals of `card()` on stacked and dodged marks give a new reason.**
  `area * stack` with `card()` was refused because "`stack` moves each mark".
  Now the message says that an `area` draws one shape through many rows. For
  `box * dodge`, it says that the box draws one shape for many rows. For a
  `bar * stack` pile with no `x()`, it says that the page finds a moved mark
  only on a layer that reads the plot's own table and binds both `x` and `y`.
- **Every refusal of a sentence the grammar allows calls that sentence valid
  grammar.** Those two words show that the sentence is not one the grammar
  forbids. Some refusals did not use them. `play(year, decimals = 1)` was
  refused with "gog does not round the numbers `play` prints yet", and is now
  refused with "`play(year, decimals = 1)` is valid grammar, but this engine
  does not round the numbers `play` prints". These messages no longer say "yet",
  since gog promises no date. These refusals changed the same way:
  - `decimals`, `short` and `percent` on `play`, on a map's axes and on a log
    axis
  - `ticks` on a partition or a flow
  - a column a transform writes, named on a channel or in `order()`
  - two layers in one cube that each compute a height of their own
  - a PNG of a plot that plays

  `rule * floor` was refused with "cannot lie on the cube's floor", which read
  as a rule of the grammar. Its message now says it is valid grammar
  that this engine does not draw, and it still offers `path * floor` through
  the rule's two ends.
- **In the Combinations appendix, a `zone` shows ✅ (combines) under `count` and
  `proportion`, not ● (required).** On a `zone`, ● marks a transform that gives
  the zone its sides. `count` and `proportion` do not: they count the rows in
  slots that the positions already own, the same way `sum` adds up a column in
  each slot. A category, a date or evenly spaced numbers own those cells. The
  refusal of `group()` on a flat `zone` no longer lists `count` and `proportion`
  among the transforms that give a zone its sides. It now says that a category,
  a date or evenly spaced numbers own a slot. Before, it named only a category.
  Every plot draws as before.
- **A point that a dragged box or free shape touches is selected.** On a web
  page, a box selected a point only when the point's center was inside the
  box. A point whose center was outside the box stayed dimmed, even when the
  box covered part of it. Now a point is selected as soon as the box touches
  it. In an arrangement, every plot that brushes the same column selects the
  same rows. A free shape
  also selects a point that its outline touches.

### Fixed

- **A label on a log or power axis writes the data's value.** A `label()` of a
  column on a log or power axis printed its place on the axis instead: `text *
  mean + y(v, scale = "log") + label(v)`, on a column `v` of numbers, wrote
  1.568 for a mean of 37, and 0, 1 and 2 for the values 1, 10 and 100. It writes
  37, and 1, 10 and 100, on a flat plot, in `polar()`, in a facet and in the
  cube. A stacked label on a log axis writes its own segment's value, and the
  first segment, which starts at 0, now has its label too.
- **A longitude beyond a whole turn is refused on a map and on a globe.**
  `data(gapminder_2007) + point + x(gdp) + y(life) + map()` was refused because
  "the panel would be 1 px tall", and with `globe()` it drew each country at a
  longitude read from its GDP. Both are now refused. The message says that `x`
  is longitude, from -180 to 180 or from 0 to 360. It counts the rows whose
  value is above 360 or below -360, and gives the first one. It says to convert
  a table in meters to degrees, and to drop `map()` or `globe()` if the column
  is not a place. The refusal of a latitude past a pole now also says to drop
  `map()` or `globe()` if the column is not a place. A longitude from 0 to 360
  still draws, and so does a track that crosses the date line and continues to a
  value such as -200.
- **When a mark refuses `dodge` or `jitter`, the message says what to write
  instead.**
  `step * dodge` said only that a `step` has no width to subdivide, and
  `jitter` on a `line`, a `step` or an `area` said only that the mark is one
  shape. Each now says that `area * stack` piles the groups as filled bands,
  but only when that sentence draws. When it does not, for example when
  nothing splits the rows, the message says to drop `* dodge` or `* jitter`.
- **A `line`, `step` or `text` pile is refused when a group has several rows at
  one position.** `line * stack` and `step * stack` piled each such row on the
  ones before it. So `data(gm_eras) + line * stack + x(year) + y(life) +
  color(continent)` drew its lines far above every value in the table. A `text`
  piled its labels the same way. Each is now refused, as a `bar` and an `area`
  are. A `line` is offered `line * sum * stack`, and a `step` `step * sum *
  stack`. All three are offered a split by a column whose value differs for each
  row at one position, such as `+ group(country)`. On an `area`, a `line` or a
  `step`, each offer is made only when every band or line it draws runs through
  at least two positions.
- **A second column in one channel is refused with a way to use it.**
  `group(continent, country)` failed with R's "object 'country' not found", with
  Python's and JavaScript's "`scale` needs a single string", and with Julia's
  `MethodError`. Every channel, the positions included, now says that it takes
  one column. It offers a channel of its own for the second column, such as
  `color(country)` beside `group(continent)`, or a split of the plot into panels
  with `facet(country)`. For a second column in `color()`, it offers `shape()`
  on a point and `pattern()` on a line or on a filled region such as a bar.
  `group`'s help says how to split the rows by two columns.
- **Names along the bottom of a faceted plot are not printed over each other.**
  In a plot with several panel columns, a name that would reach past its panel
  is moved toward the middle of the panel, and a moved name could land on its
  neighbor. So in narrow panels, `bar + x(country) | facet(g)`, on a table with
  columns `country` and `g`, printed "United Kingdom" over "Peru", and a mosaic
  with one panel for each department printed "Male" over "Female". A panel's
  only name, when wider than the panel, was printed over the next panel's name.
  Names that would be printed over each other now turn to 90 degrees, as other
  crowded names do. A faceted mosaic leaves out the name that would overlap, and
  says so in a note. With `x(country, free = TRUE)`, each panel's own names were
  never checked for overlap. They now turn as a shared axis's names do. Where
  they do not fit, even turned, each panel shows only some of its names, evenly
  spaced along the axis, and a note says how many were left out. Every plot in
  the book draws as before.
- **Turned names get the room they need.** With `theme(tick_angle = 90)` and a
  freed axis such as `x(country, free = TRUE)`, or in a faceted mosaic, each
  panel left too little room under it, so the turned names went past the bottom
  edge of the image and over the axis label, and with `wrap =` into the strips
  of the next row of panels. Each panel now keeps as much room as its names take
  at their angle. At angles under 90 degrees a turned name is drawn down and to
  the left of its tick. So a long name at the left end of the axis, such as
  "Bosnia and Herzegovina" at `tick_angle = 45`, began outside the image, with
  or without a facet. The left margin now widens to fit it. A faceted mosaic
  also measured its turned names as if they were not turned, so it left out
  names that had room. Every plot in the book draws as before.
- **A name too wide for its panel is left out, and a note says so.** With
  `theme(tick_angle = 0)` and several panel columns, a name wider than its panel
  was printed over the next panel's names. In `data(t) + bar + x(country) +
  y(v) + theme(tick_angle = 0, width = 420) | facet(g)`, on a table `t` with one
  country's bar in each panel, the shared axis writes every country's name under
  every panel, and "Central African Republic" was printed over the next panel's
  names. A faceted mosaic did the same at its default angle: a long name, such
  as "Male applicants of the year", was printed over the next department's
  names. Such a name and its tick are now left out. A note says how many were
  left out and how to make room for them. The help for `theme()` now says this
  under `tick_angle`, in all four languages.
- **A mosaic's names along the top stay inside their panel.** They were
  centered over their cells, so a name wider than its cell could reach past
  the panel's edge. Over a narrow first column of a mosaic with one panel, it
  started outside the image. Names along the top now stay inside their panel,
  as a faceted mosaic's names along the bottom do. In the Partition chapter,
  one "Yes" moves a little to the right in two plots.
- **A name or number that `text * partition()` writes on a flat plot stays
  inside its rectangle.** It was written at full size, so a name in a narrow
  rectangle, such as one of a mosaic's narrow cells, was printed over the
  neighboring rectangles. A name that does not fit is now drawn smaller, at
  the size that fits, as a treemap's names already were. Five plots in the
  book change. In the Partition chapter: Millbrook's Bus or tram, three items
  in the crossed budget, and the 4, the 13 and the 25 of the Titanic counts.
  In the Zone chapter: Water in both icicle charts, and Subscriptions in the
  one weighed on `y`.
- **A long name at the left end of an axis stays on the image at
  `tick_angle = 0` too.** The left margin made room for the y axis's numbers
  and its label, but not for the first name along the x axis. In `bar +
  x(country) + y(v) + theme(tick_angle = 0, width = 240, height = 240) +
  y_label("")`, with "Central African Republic" as the first country, that
  name started outside the image. So did the first name under a narrow first
  column of a mosaic with one panel. The left margin now widens to fit the
  name, as it does for a turned one.
- **A mosaic with one panel says when it leaves out names.** It left out,
  with no note, a name that would be printed over another, such as "Female
  applicants of the year" under a narrow column. It now prints the note a
  faceted mosaic prints. That note is reworded so it reads correctly for one
  name. When names along the bottom are left out, it also suggests
  `theme(tick_angle = 90)`.
- **`tick_count` on a freed axis says when it draws fewer ticks.** In narrow
  panels, `x(gdp, free = TRUE, tick_count = 20)` drew fewer ticks in each
  panel than it asked for, with no message. Without `free`, the same axis
  says how many ticks it drew. A freed axis now says so too, in one note for
  all its panels.
- **More refusals offer a sentence that draws.** Each of these offered a
  sentence that gog also refused, or printed a message that did not apply:
  - `interval * density + x(continent) + y(life)` offered `interval * density +
    x(<category>) + y(<measure>)` for a violin plot, which is the sentence being
    refused. It now offers `ribbon * density`.
  - Over rows that make a grid, `data(maunga_whau) + path * contour + x(east)`
    offered `path * contour + x(<column>) + y(<column>)`, which is refused
    because it binds no value to trace. The
    offer now adds `color(<value>)` on a flat plot and `z(<value>)` in the cube
    or on a `surface`. The second message about the missing `y()` is gone.
  - A flat `surface * contour`, or a flat `surface` with a summary such as
    `mean`, was offered the cube with `space()` alone. The sentence offered in
    the cube now binds `z()` as well, to the `color()` column when it holds
    numbers.
  - A fitted curve on `interval`, `box`, `path` or `zone` in the cube offered
    the same mark with `mean` and `space()`, and none of these draws. It now
    offers `bar * mean` when `x` and `y` both hold categories. When `x` or `y`
    holds numbers, as in `data(thermals) + point + path * smooth + x(east) +
    y(north) + z(altitude)`, it offers `bar * bin * mean`, since a number owns
    no cell of the floor until `bin` cuts one. `point * smooth` is offered
    `point * bin * mean`.
  - `point * cumulative * floor` in the cube offered a flat sentence that kept
    `* floor`. The flat sentence now leaves it out.
  - A flat `surface * floor + x(gdp) + y(life)` offered the same sentence with
    `space()`, which the cube refuses too. The refusal of a flat `surface` with
    a transform it does not take, or with a category on an axis, no longer
    offers `space()`, since the cube draws neither.
  - `rule * density + y(life)` and `ribbon * density + y(life)` were also told
    to move `life` to `x`, which the same marks refuse. That second message is
    gone.
  - `surface * density + x(gdp) + y(life) + z(population)` was told to write
    `population` on `x`, dropping both columns the estimate reads. It is now
    told to leave `z` out.
  - A summary with no column of numbers to summarize offered to count the rows
    instead. On a `surface` it offered `surface * count`, which a `surface`
    does not take, and it now offers `surface * bin`. In the cube it offered
    `point * count` without `space()`, and now it keeps `space()`.
  - When `ribbon * count * floor` in the cube was refused, gog also printed a
    note that offered `ribbon * bin`. The note is gone.
  - `path * mean + x(continent)`, with no `y()`, offered `line * mean`, which
    is refused because it has no `y()` either. It now offers
    `line * mean + y(<column>)`. `path * quantile + x(east)`, with no `y()`
    and no probability, offered `line * quantile`. It now offers
    `line * quantile + y(<column>)`, and a second message still asks for the
    probability, such as `quantile(0.9)`.
  - A contour over rows that are a scatter, with no value named, such as
    `path * contour + x(gdp) + y(life)`, offered to name the value on `color`,
    or on `z` in the cube. A contour over a scatter is refused whatever value
    it names. The message now says that the rows are a scatter rather than a
    grid, and it offers `path * density`, `zone * density(levels = 6)` or, for
    a `surface`, `surface * density + space()`. In the cube, beside layers
    with a height on `z`, it offers a density on the cube's floor, so those
    layers keep their height: `path * density * floor`, or
    `zone * density(levels = 6) * floor` for a `surface`. When every other
    layer already lies on the floor, it offers the sheet,
    `surface * density + space()`, with no `z()`. The cube refuses a plot in
    which every layer lies on the floor.
  - A flat `surface * contour` over a scatter, such as
    `data(thermals) + surface * contour + x(east) + y(north) + color(altitude)`,
    was offered the same contour drawn in the cube, which is refused there too.
    It now offers `surface * density + x(east) + y(north) + space()`.
  - A contour with one axis over rows that make no grid, such as
    `data(thermals) + path * contour + x(east)`, offered to write both axes. A
    contour over those rows is refused whichever axes it names. The message
    still says a contour needs both axes, and it now also says that no two
    columns of the table make a grid. It offers
    `path * density + x(<a>) + y(<b>)`.
  - `surface * contour + x(east) + y(north) + space()`, with no `z()`, was
    also told to add `space()`, which the sentence already has. That second
    message is gone.
  - `path * cumulative` in the cube, such as `path * cumulative * floor` beside
    a layer with a height in `z()`, offered `line * cumulative`, which the cube
    refuses too. The message now says to draw the total in a flat plot, with no
    `space()`. `zone`, `interval` and the other marks that have no total to draw
    are told the same in the cube. On a `map()` plot the message says to leave
    out `map()` instead of `space()`, and the same holds for `nest()`, `globe()`
    and `network()`.
  - `line * dodge` offered `area * stack`, and `path * stack` offered
    `area * stack` and `line * stack`, even where those are refused. One case
    is `data(gapminder_2007) + path * stack + x(gdp) + y(life)`, where nothing
    splits the rows. Each is now offered only where it draws, and it keeps the
    sentence's statistic, as in `area * sum * stack`. Otherwise the message
    says to drop `* dodge` or `* stack`.
  - A `dodge` or `stack` with no groups asked for `color(<field>)` and the other
    channels that split, with `<field>` left for the reader to fill in. When the
    sentence had a continuous `color`, it asked for "a categorical
    `color(<field>)`". Both now name a column of the table, chosen so that the
    offered sentence draws. For example, `data(gm_eras) + bar * mean * dodge +
    x(continent) + y(life)` is told to add `color(era)`, `pattern(era)` or
    `group(era)`. A column that another layer already splits by is chosen first,
    so `data(titanic) + bar * sum * stack + x(class) + y(n) + color(survived) +
    text * sum * stack + label(n)` is told to add `color(survived)`. When each
    group has several rows at a position, the split alone is still refused, so
    the message also offers the sum: `data(titanic) + bar * stack + x(class) +
    y(n)` is told to add `color(age)` and write `bar * sum * stack`. When no
    column gives a sentence that draws, the message says to drop `* dodge` or `*
    stack`.
  - `point * stack` with no count, such as
    `point * mean * stack + x(continent) + y(life)`, offered both
    `point * bin * stack` and `point * count * stack`. `bin` is refused on a
    categorical column, and either one beside `y(life)` is refused, since the
    count is drawn on `y`. It now offers one whole sentence that fits the
    column being counted: `point * count * stack + x(continent)` for a
    categorical column, and `point * bin * stack` for a continuous one.
  - A contour on a mark that does not draw one, with a category on an axis,
    such as `line * contour + x(continent) + y(life)`, offered
    `path * contour` or, on some marks, `zone * contour`, which are refused
    there too. The message now says only that `path` draws a contour's lines
    and `zone` its bands. Over a grid of numbers it still offers the mark that
    draws there, such as `path * contour` for a `line`.
  - `text * mean` in the cube offered `bar * mean` in its place, which left
    the sentence's `label()` in, and a `bar` refuses `label()`. It now offers
    a whole sentence, `bar * mean + x(<a>) + y(<b>) + z(<column>) + space()`.
  - `bar * count` draws its count on `y`, so
    `bar * count + x(country) + y(continent)` is refused. Its message offered
    `color(continent)` and `/ facet(continent)` but kept `y(continent)`, so
    the offer was refused too. The message now says to leave `y(continent)`
    out.
  - A fitted curve over two categories, such as
    `data(titanic) + point * smooth + x(class) + y(sex)`, offered `bar * mean`
    (or `point * mean`), which is refused with a category on both axes. It now
    offers `bar * mean + x(class) + y(<measure>)`.
  - An offer that replaced only the mark and its transform left the sentence's
    continuous `color` in place, and the new mark refuses it. `line *
    smooth_band + x(class) + y(n) + color(n)` offered `interval * confidence`,
    and now offers `interval * confidence + x(class) + y(n)`. When a `zone`
    refused a transform, the message offered `ribbon * range`, and it now offers
    `ribbon * range + x(<a>) + y(<measure>)`.
  - A `surface` over two categories with a transform it does not take, such as
    `surface * count + x(continent) + y(era) + space()`, offered
    `surface * density` and `surface * bin * mean`, which refuse categories.
    It now offers a bar in each cell, with the same `count`:
    `bar * count + x(continent) + y(era) + space()`.
  - `text * contour` with a `label()` also got a second message naming the
    columns a contour's rows could print, though a `text` does not take
    `contour`. That second message is gone.
  - A refused `brush()`, or any `play()` with `decimals`, `short` or
    `percent`, could remove the sentence that another refusal offered. So
    `data(gapminder_2007) + line * mean + x(continent) + brush(continent)` lost
    "To count the rows in each slot instead, write `line * count`", which the
    same sentence without `brush()` gets. gog now checks each offer without the
    `brush()` and without those three settings, since each has its own
    message. The `play()` column stays, since it splits the rows into frames.
  - When your sentence has a `card()` or a `brush()` that the offered sentence
    does not take, a final message now says to leave it out of the offered
    sentence. For example, `bar * sum * stack` shows no card. The refusal of
    `point * dodge` over two categories offers `zone * count`, and it now says
    that `zone * count` shows no card.
  - Some offers named columns that are in no table, or a placeholder that a
    column of the wrong kind could fill. A zone's refusal wrote
    `zone * bounds(lo, hi)` and `zone * bounds(start = a, end = b)`, and now
    writes `zone * bounds(<low>, <high>)` and
    `zone * bounds(start = <start>, end = <end>)`. A running total offered
    `y(<b>)`, and now offers `y(<measure>)`. When a zone's `color()` has
    nothing to read, the message said "Drop the binding", and now names it,
    such as "Drop `color(population)`".
- **A layer that reads another layer's column is told so.** A layer that leaves
  out a position, such as `z`, reads that position's column from another layer.
  When its own table had no such column, gog said "Check the spelling", though
  the name was spelled correctly. In `data(world_borders) + path + x(lon) +
  y(lat) + group(piece) + data(quakes_fiji) + point + x(east) + y(north) +
  z(magnitude) + space()`, the message now says that the `path` layer reads
  `z(magnitude)` from the `point` layer, and that its table `world_borders` has
  no `magnitude`. It offers `path * floor`, which lays the country outlines on
  the cube's floor, or `z()` with a column of `world_borders`.
- **A message no longer names `box` twice.**
  `point + box * count + x(gdp) + y(life) + space()` was told that
  `box * count * box` draws counts on `z`. It now writes `box * count`.
- **Each plot in an arrangement shows its own cards.** On a web page, two plots
  in an arrangement that named the same columns on `x` and `y` could show the
  wrong card. If they read different tables, the pointer over one plot could
  show a card for a row of the other plot's table, often over empty space. In
  `(data(gapminder_2007) + point + x(gdp) + y(life)) | (data(gm_europe) +
  point + x(gdp) + y(life))`, the `gm_europe` plot showed cards for countries on
  other continents. If they read one table, the second plot's card left out the
  columns named only in that plot's `card()`. The card now comes from the plot
  under the pointer. A saved SVG or PNG file is unchanged.

## 0.6.6 (2026-12-13)

### Added

- **A legend for each column, and a palette for each.** Two layers can map
  `color` to two columns, and each column gets its own legend, named after it:
  `line + color(country) + point + color(population)` draws a Country legend
  and a Population legend. The same holds for `size`, `shape`, `pattern` and
  `opacity`. `palette()`, and `color_label()` with the other words that name a
  legend, now follow the scope rule. Written after a mark, they choose the colors and the name of
  the legend of the column that mark maps, so
  `point + color(continent) + palette("okabe") + line * straight + color(landlocked) + palette(c("FALSE" = "gray", "TRUE" = "black"))`
  colors each column from its own palette. Written before the marks, or after a
  facet, they belong to the plot, as before. Columns that share a palette, or
  the default one, take its colors in turn, so no two categories share a color.
  A column of numbers with no palette takes a gray ramp instead of the blue
  one when another layer draws categories on `color`, so that no category's
  color reads as a value on the ramp. A plot's accessible name, which a screen
  reader says, names every column on `color`: "color by country and by
  population".
- **A network's nodes can come from a table of their own.** When `layout()` is
  given one column, it reads a node table: one row for each node, the column
  holding each node's name, spelled as the edge table spells it. The book's new
  `trade_countries` table holds the 15 countries of `trade_partners`, from
  gapminder, so `data(trade_partners) + edge * layout(exporter, importer) +
  data(trade_countries) + point * layout(country) + color(continent) +
  network()` draws each row of `trade_countries` where the edges place its
  name. Any column of the node table can go on `color`, `size` or `label`,
  beside `degree`. A row that no edge names is drawn too, as a dot on its own:
  `more_countries` holds the same 15 and four more countries that had more than
  100 million people in 2007, which no row of `trade_partners` names. A name the
  edges use with no row in the node table is refused, naming up to five of
  them. So are a name on two rows, a node table with no edges beside it or with
  two different sets of edges, a node table's own `degree` column, and
  `label(name)` there (`name` is the column `layout` writes from an edge table),
  whose message offers the node table's own column, such as `label(country)`.
  On a node layer drawn from the edge table, the refusal of any column other
  than `name` and `degree` now points to the node table.
- **`style(two_way = "parallel")` draws two rows that join the same two nodes as
  two straight strokes side by side**, instead of two curves. `"curved"` is the
  default. It is a setting of `edge` only; on any other mark it
  is refused, and so is any other value.

- **JavaScript plots in a Jupyter notebook.** In a notebook whose kernel is
  tslab, a Jupyter kernel that runs JavaScript, `show(plot)` puts the plot under the cell, with its buttons, as R,
  Python and Julia notebooks do by themselves, and returns nothing. Outside a
  notebook it still writes a page and returns its path. After
  `npm install tslab grammar-of-graphics` in a folder, the new command
  `npx grammar-of-graphics jupyter` in the same folder sets up that kernel. The
  kernel starts tslab with `node`, so it also starts on Windows, where the kernel that
  `tslab install` makes stops with `spawn EINVAL`, and it needs no global
  install of tslab.
- **A hand-drawn look, `theme("sketch")`.** `theme(sketch = TRUE)` bends every
  line and every outline a little, as if drawn by hand: the marks, the frame,
  the tick marks, the gridlines, the strips, and the legend's box and swatches.
  No text bends, the text keeps its usual font, and no line moves more than a
  few pixels. The preset `theme("sketch")` also turns the gridlines off and
  draws the panel white, the look matplotlib draws with `plt.xkcd()`. `save_png()` and
  `save_gif()` draw the same bend as the page. An arrangement refuses it, as it
  refuses every property of a single plot.
- **`floor` lays a layer on the floor of a cube.** `point`, `path`, `text` and
  `zone` take it: `point + point * floor` draws a cloud of points and its shadow,
  and `surface * density + path * density * floor` draws a surface with its
  contour lines under it. A layer on the floor does not change the range of the
  `z` axis, so `z(…, limits = )` sets the gap between the floor and the layers
  above it. A `z()` written after the floor layer is shared, as every position
  is: the layers above the floor draw at it. When the cube is seen from below,
  with a negative `tilt` or after a drag on a web page, the floor layer is drawn
  in front. It is refused on a flat plot, and in `polar()`,
  `nest()`, `map()`, `globe()` and `network()`. It is refused on the other
  marks, and each message says what to write instead. It is also refused on a
  layer whose own `z()` differs from the plot's, with `partition`, `flow`,
  `layout` or `cluster`, and when every layer lies on the floor.
- **`contour` draws the contour lines of a value the rows measure.** Over a
  table that measures a value on a grid, such as a height at each crossing of
  `east` and `north`, `path * contour` draws a line where the value crosses each
  round number, `zone * contour` fills the bands between the lines, and
  `surface * contour` raises each band into a plateau. In a flat plot `color()`
  names the value, and in a cube `z()` does, so `path * contour * floor` draws a
  surface's contour lines on the floor under it. In a cube a category on
  `color()` draws one set of lines for each category. `contour(levels = 10)`
  asks for about ten levels, and the levels are round numbers. `style(color = "black")`
  draws every line, or every plateau, in that one color with no legend, and in
  a flat plot `color()` still names the value. A grid with gaps draws,
  with a note that counts the crossings found: the lines stop at a gap, and the
  bands go around it. `density` still answers a different question, where the
  rows are crowded. On a grid every row is equally crowded, so `path * density`
  traces the edges of the grid and not the value. Each of these is refused, with
  what to write instead. In the data: a plot that names no value, a category as
  the value, and rows that are not a grid (a scatter, or two rows at one
  crossing). In the sentence: `contour` on a mark other than `path`, `zone` and
  `surface`, and `contour` with `density`, `bin` or `proportion`. In a space: a
  `zone` on a map or a globe, and a `surface` on a globe. And one color set on
  the bands of `zone * contour`, which show the value only by color.
- **An `interval` can draw a whisker along the other axis, or along both.**
  Before, only a `zone` took `start` and `end` in `bounds()`. On an `interval`
  they now draw a whisker along the other axis, at each row's place on the
  measure axis. `data(species_means) + x(petal_length) + y(sepal_length) +
  point + interval * bounds(start = petal_lo, end = petal_hi)` draws each
  point's spread along `x`, and `bounds(sepal_lo, sepal_hi, start = petal_lo,
  end = petal_hi)` draws a whisker along each axis. `start` and `end` need a
  continuous axis, one that holds numbers or dates, and a category on that axis
  is refused. So are `start` without `end`, a layer with no position on the
  measure axis, and `dodge`. Each message offers a sentence that draws. The
  refusal of `start` and `end` on a `ribbon`, `line` or `step` now names
  `interval` as well as `zone`. The book's new `species_means` table holds each
  iris species' mean petal length and mean sepal length, with one standard
  deviation below and above each.
- **A `zone` draws a grid of numbers as cells.** A column of evenly spaced
  numbers, such as the `east` and `north` of a table measured on a grid, now
  gives a plain `zone` its sides, as a category or a date does. Each value owns
  a slot as wide as the smallest gap between two neighboring values. A grid may
  have holes: a column still owns slots when at least half of the evenly spaced
  values in its range appear in it. So `data(maunga_whau) + zone + x(east) +
  y(north) + color(elevation)` draws the image plot, one cell for each measured
  point. This works in a flat plot and in `polar()`. On a map, on a globe or in
  the cube such a number is refused as before. A number whose values are not
  evenly spaced still gives no sides, and its refusal now says so.
- **A tally or a summary on a `zone` groups rows by dates and by evenly spaced
  numbers**, as it groups them by categories. `data(gm_all) + zone * mean +
  x(year) + y(continent) + color(life)` draws one mean per continent and year,
  and `count`, `proportion`, `sum`, `median`, `max`, `min` and `quantile` group
  the same way. In 0.6.5 each was refused. A plain zone whose cells hold rows
  with different values on `color` was already refused on two categorical
  positions. That refusal now covers dates and evenly spaced numbers too, and
  offers `zone * mean`. When the numbers are not evenly spaced, the refusal of a
  tally or a summary now names what owns cells: a category, a date or an evenly
  spaced number. For a tally it offers `zone * bin`, and for a summary a column
  that owns cells on both positions, or `zone * bin * mean`. `style(gap = )`
  works on these cells.
- **A bar in the cube on a floor of numbers is a spike.** When `x` or `y` holds
  numbers or dates that no transform cuts into cells, `data(thermals) + bar +
  x(east) + y(north) + z(altitude)` draws one line for each row, from the floor
  up to its value, as a bar on a globe does. With a category on the other
  position, the spike is drawn at the middle of the category's slot. Adding
  `+ point` puts a dot on each spike, a 3-D stem plot. In 0.6.5 such a bar drew
  an empty cube, or was refused as solids drawn inside one another. A spike
  refuses `pattern`, `border_color`, `border_size`, `gap` and `* stack`, each
  with a message, and `* dodge` in the cube no longer offers `bar * mean` on such
  a floor.
- **A spike takes a width, in the cube and on a globe.** `style(size = 1)` sets
  the width of every spike, 2.5 pixels by default, and `size(<column>)` gives
  each spike the width of its row, with a legend that draws each width as a
  line. In 0.6.5 `size` on a globe's spike was refused.
- **`interval * range` in the cube on a floor of numbers draws an upright
  whisker at each place.** The rows are grouped by their place on the floor,
  `x` and `y` together, so `data(gm_all) + interval * range + x(year) +
  y(continent) + z(life)` draws one whisker for each continent and year. When no
  two rows share a place, it draws with a note that says so. In 0.6.5 it drew an
  empty cube. `interval * bin * range` there also drew an empty cube in 0.6.5.
  It is refused now, and the message offers `interval * range`.
- **`order()` and `cumulative` work together: the running total is added up in
  the sorted order, which draws the Pareto chart.** `data(gapminder_2007) +
  x(continent) + order(count, desc = TRUE) + bar * count + line * count *
  cumulative` draws each continent's count, largest first, under the running
  count. In 0.6.5 any `order()` beside `cumulative` on a categorical axis was
  refused, with a message to declare the order in the table. `order(cumulative)`
  is refused, because the running totals depend on the order, so they cannot
  decide it. A sorted waterfall still ends on the total bar that `total = TRUE`
  adds.
- **`contour(at = )` draws the lines at the levels you choose.**
  `data(maunga_whau) + path * contour(at = 160) + x(east) + y(north) +
  color(elevation)` draws only the line at 160 m, and `zone` and `surface` draw
  their bands between the same levels. When a table holds a function's value at
  each crossing of a grid, `contour(at = 0)` draws the curve where the function
  is zero. Each level must be above the smallest value in the table and below the
  largest, and is listed once. `at` must be written with its name, because a
  number without one is `levels`, and `at` together with `levels` is refused.
- **In the cube, `dodge(along = )` sets the groups of a cell side by side, and
  `point * jitter` spreads the points that share a cell.** A cell of the floor
  has two directions, so `dodge` there names the one it divides along:
  `data(titanic) + bar * sum * dodge(along = "y") + x(class) + y(survived) +
  z(n) + color(sex)` draws the men and the women of each cell side by side. It
  works on `bar`, `box` and `interval`. A bare `dodge` in the cube is refused,
  and its message offers each direction, as a sentence that draws; `along` is
  refused on a flat plot and in `polar()`, and so is `along` naming `"z"` or an
  axis of numbers that nothing cuts. `point * jitter` moves each point inside its cell along every floor axis
  that holds a category, and never along `z`. In 0.6.5 both were refused in the
  cube. The swarm, `point * dodge`, is still refused there, and its message now
  offers `point * jitter`. The messages for a cell that holds more than one row
  and for a bar's `jitter` in the cube now offer `dodge(along = )` too.

### Changed

- **Two columns on one legend channel draw instead of being refused.** In 0.6.5,
  `line + color(country) + point + color(population)` was refused; it now draws
  a legend for each column. The colors that `zone * density` and `zone * bin`
  give their cells beside another layer's `color()` now get a legend of their
  own too: `point + color(species) + zone * density(levels = 6)` draws a legend
  of the species and one of the levels, where 0.6.5 drew the species alone.
  `legend = FALSE` now leaves out the legend of its own column only;
  before, it was the one way to draw two columns, and it left out every legend
  of that channel. A second `palette()` or legend name after the same mark is
  refused ("this `point` already has a palette"). So are two palettes for one
  column, two for the whole plot, and a palette for the whole plot when every
  column has its own. A palette given by name or by named colors, such as
  `palette("okabe")`, is refused when it is written for the whole plot over a
  categorical column and a continuous column. So is a `color_label()` for the
  whole plot over two legends. Each message says what to write instead. The refusal of a `legend` that is
  not true or false now says that false leaves out "this column's legend".
- **`size` on a solid bar says why.** `bar + size(gold)` and `bar + style(size =
  3)` are refused as before. The message now says that a bar is a line only
  where it is a spike, offers `style(gap = )` for the bar's width, and offers
  `opacity()` or `color()` to show the column.

- **A `zone` refusal counts the slots it offers.** When a number beside a
  category gives a `zone` no sides, the message offers to store the number as a
  categorical column, and now says how many slots that makes:
  `data(gm_all) + zone + x(gdp) + y(continent) + color(life)` says `gdp` holds
  1704 different values, so that is 1704 slots. A refused `facet()` already
  counted its panels the same way.
- **Only what describes the whole plot can follow a facet.** A mark, `data()`,
  `style()` or any channel, positions included, written after `| facet()` or
  `/ facet()` (in JavaScript, after `across()` or `down()`) is refused. The
  message says to write it before the facet: after the mark it belongs to, or
  before the marks to reach every layer. Before, a channel or `style()` there
  was joined to the last layer alone, with no message:
  `… + point + line * smooth | facet(continent) + play(year)` played only the
  line, though it was written where the whole plot's atoms go. A mark there drew
  as a layer of its own. A `data()` with no mark after it was refused, by a
  message that did not mention the facet; with a mark after it, R and Python
  refused it and Julia and JavaScript drew it. `title()` and the other label
  atoms such as `x_label()`, `palette()`, `theme()`, a space, `brush()`, `card()`
  and `order()` still follow a facet. `label()` is a channel, so it is refused
  there.

- **`brush()` takes one column, and `at` only by name, in every binding.** A
  second column is refused, and the message gives the sentence with two
  brushes. For `brush(gdp, life, at = c(20000, 60000))` it says to write
  `brush(gdp, at = …) + brush(life, at = …)`, because a row is selected when it
  is inside both. Before, R answered with its own "unused argument", Python
  with "got multiple values for argument 'at'", and JavaScript drew the plot
  with `life` dropped. `at` written by position, as in
  `brush(gdp, c(20000, 60000))`, is refused, with the named form
  `brush(gdp, at = …)` shown. This drew before in R, Python and JavaScript.
  Julia already took `at` by name only.

- **Two rows of an `edge` that join the same two nodes are drawn apart.** In
  `data(trade_partners) + edge * layout(exporter, importer) + network()`, China
  to Germany and Germany to China were two straight strokes in one place, the
  later row covering the earlier one, so a pair with two colors showed a mix
  that no legend key has. Now the two strokes curve away from each other, flat
  and in the cube, so all 22 rows can be seen, and an arrowhead points along its
  curve. Three or more rows between two nodes spread out the same way. A row
  alone between its two nodes draws as before.

- **A category on `color` splits a density's contour lines and bands.**
  `path * density + color(species)` and
  `zone * density(levels = 6) + color(species)` were refused. They now
  estimate the density once for each species, as `color` splits a line or a
  density curve, and each species' lines or bands take its color. Every band is
  see-through, so a species' color is darkest where its density is highest, and
  where two species overlap, both are visible; `style(opacity = )` sets how
  see-through. A `color(species)` written before the marks reaches the bands
  too. `group(species)` on `zone * density(levels = 6)`, which
  was refused, splits the same way and keeps the level colors. Without
  `levels`, `zone * density` draws cells, as `zone * bin` does, and cells still
  refuse a category. The message now says why: each cell holds one measurement.
  It suggests a facet by that column, such as `| facet(species)`.

- **Contour lines and plateaus of a density take one color.**
  `path * density + style(color = "black")` and
  `surface * density(levels = 8) + style(color = "tan")` were refused, because
  the levels color themselves. A line shows its level by where it runs, and a
  plateau by its height, so both now draw in the color set, with no legend. The
  bands of `zone * density(levels = )` still refuse it, and the message now
  names `path * density` with `style(color = )` for lines of one color.

- **The note about rows that share one value says where they go.** When rows of
  a `line`, `area` or `step` share one value of the axis it is read along, the
  note said the stroke "zigzags inside that value". On a bump chart drawn with
  `line`, the rows that share one rank lie on one horizontal line, so the stroke
  does not zigzag there. The note now says that the stroke passes through all of
  them, in the order the table holds them, before it moves to the next value.
- **A brush refused on moved marks names the transform to leave out.** On a
  `point * jitter`, a swarmed `point * dodge` or a `text * repel`, the message
  said to brush a `point` or a `text` layer, which is the mark it had just
  refused. It now says to draw the layer without `jitter`, `dodge` or `repel`,
  or to drop the brush.
- **Three messages about `play` use plainer words.** The refusal for a `line`
  whose `x` is also played says to give `play` a different column. The refusal
  for one column on both `play` and `facet` says to facet by one column and play
  another. The note on a long loop says to give `play` a column with fewer values.
- **`card` refused on a `box` names the mark once**: "a `box` draws one shape
  for many rows", where it said "`box * box`".
- **`floor` is now a gog word, and a script that uses the language's own
  `floor` may need one change.** In R, `floor(2.5)` and `sapply(x, floor)` still
  reach base R, but `do.call(floor, …)` and `purrr::map(x, floor)` now receive
  gog's word; write `base::floor` there. In Python, a script that imports
  `floor` from `math` and then writes `from gog import *` now reads gog's
  `floor`; call `math.floor` there. In Julia, `floor` is the tenth word `Base`
  also has, so after `using GrammarOfGraphics` a call to `floor(2.5)` fails as
  ambiguous; write `Base.floor(2.5)`. The line that imports all ten is now
  `using GrammarOfGraphics: count, sum, min, max, range, size, step, stack,
  map, floor`.
- **The refusal of a layer with no height in a cube now offers `* floor`.** When
  a transform computes the cube's height, as `surface * density` does, a
  `point`, `path`, `text` or `zone` layer that names no `z` is still refused. The
  message now offers `* floor` first, whenever the sentence with `* floor` added
  draws.
- **`contour` is now a gog word too.** In R, `contour(volcano)` stops with a
  message that names `graphics::contour()`, the function that gog's word now masks;
  write `graphics::contour(volcano)` for R's own. In Julia, the plotting packages
  Plots and Makie each export a `contour`, so a session that loads one of them
  writes `GrammarOfGraphics.contour` or imports it by name. Python and
  JavaScript have no other `contour`.
- **The messages that list the transforms giving a `zone` its sides, or tiling
  a `surface`'s floor, now name `contour`** with `bin` and `density`. Their
  example with a category on each axis now reads `zone + x(<category>) +
  y(<category>) + color(<column>)`. In 0.6.5 it read `zone + x(method) +
  y(dataset) + color(score)`, names that look like columns of your table.
- **The refusal of a panel's `theme()` on an arrangement now repeats its
  value.** `(p | p) + theme(grid = "none")` is refused as before, and the message
  now offers `(plot + theme(grid = "none")) | other_plot`, where 0.6.5 left the
  value out: `theme(grid = )`. In JavaScript it offers
  `beside(plot(…, theme({ grid: "none" })), …)`, where 0.6.5 also wrote
  `data(df)`, a table the plot does not have.
- **A word that takes no arguments, written with parentheses, now suggests a
  form gog accepts.** In Python, Julia and JavaScript, `repel()` said to write
  `bar * repel`, which is refused. It now says `text * repel`, and `floor()`
  says `point * floor` (in JavaScript, `layer(text, repel)` and
  `layer(point, floor)`). A mark written with parentheses, such as `point()`,
  said to write `bar * point`. It now names the positions the mark needs:
  `point + x(<column>) + y(<column>)`, `rule + x(<column>)`, or
  `edge * layout(<from>, <to>) + network()`, and in JavaScript
  `plot(…, point, x(<column>), y(<column>))`. Given a value, as in
  `floor(2.5)`, the message also names the language's own `floor`:
  `math.floor` in Python, `Base.floor` in Julia. In Julia the same holds for
  `count`, `sum`, `min`, `max` and `step` when you import them by name.
- **A call meant for Python's own `range`, or for Julia's `range` or `map`, now
  names that function.** In Python, `range(1, 10, 2)` stopped with Python's own
  `TypeError`. It now says that gog's `range` takes a band's two ends, and names
  `builtins.range`. In Julia, `range(1, 3; length = 3)` stopped with a
  `MethodError`, and `range(1, 10, 3)` and `map(sqrt, [4.0])` were told only
  how gog's word takes its arguments. Each now names `Base.range` or `Base.map`.
- **A categorical `color` with `reverse` set to true is refused in plain words,
  not in R code.** In every language, the message said to write
  `palette(c(name = "tomato", …))`, which is R code. It now says to name every
  category and its color in `palette()`, such as Asia as "tomato" and Europe as
  "steelblue", as the other messages about `palette()` do.
- **A `path` given `bin`, `count` or `proportion` is offered a sentence that
  draws.** `path * bin + x(east) + y(north)` said to use `line * bin`, which is
  refused too: it draws a count on `y` and never reads `north`. It now offers
  `line * bin * mean`,
  which averages `north` in each bin. `path * count` with a `y()` is offered
  `line * mean`. In a cube, where no `line` is drawn, the message says to leave
  out the statistic: `point + path * bin + x(east) + y(north) + z(altitude)`
  offers `path`, which joins the rows in the order the table gives them. The
  offer keeps the rest of the layer, such as `* floor`.

### Fixed

- **In the cube, `tiling = "rect"` draws, and `"hex"` has its own refusal.** In
  the cube, `bar * bin` cuts the floor into square cells. A tiling there was
  refused as on a flat histogram, with the reason that a `bar` bins one axis,
  and `tiling = "rect"` was refused too, although square cells are what the
  plot draws without a tiling. `"rect"` now draws the same plot as no tiling, on
  a `bar`, `point` or `surface` in the cube. On a cube's floor of two
  continuous columns, `"hex"` is refused because `bin` cuts that floor into
  square cells; the message offers square cells, or flat hexagons with
  `zone * bin(tiling = "hex")`.

- **When a legend is too tall to draw, the panel takes the legend's width.** A
  legend too tall for the plot was left out, but the width kept for it stayed
  empty. With `color(country)` on the 142 countries of `gapminder_2007`, more
  than a quarter of the plot's width was blank. The panel now takes that width,
  as it already did when a legend was too wide. The note that says a legend was
  left out now also says how to leave it out without a note: set `legend` to
  false in the channel it names, such as `color(country)`. It mentions the
  arrangement only when the plot is in one, where more room for one plot leaves
  less for the others.

- **In two ridgeline plots side by side, each ridge is drawn at the height of
  its name.** When two plots shared a categorical axis and one drew taller
  ridges with `density(reach = )`, that plot's axis grew to hold them while the
  other's did not. The names were drawn once, so the ridges on one side were
  not at the height of their names. Both plots now use the wider axis, so the one with shorter ridges
  also leaves room above its top row.

- **A `step * bin` outline shows both of its outer edges.** Its axis was fitted
  to the bins' centers, so the panel cut off the outline's first and last
  vertical edges, where it rises from zero and drops back to it. The axis now
  holds the outer bin edges, as it holds a histogram's bars, with a small margin
  past them, so neither outer edge is drawn on the panel edge. An ogive,
  `step * bin * cumulative`, ends at its total at the last edge.

- **JavaScript refuses an argument it ignored before.** When one value was
  given twice, by position and in the trailing object (`bin(10, { bins: 20 })`)
  or in two trailing objects, JavaScript kept the last one with no message. It
  is refused now. So is an extra argument, one more than the function takes:
  `render_svg(p, { width: 900 })` drew at the default width, `title("A", "B")`
  kept only "A", and `style({ color: "red" }, { size: 2 })` dropped the size.
  So is a value that is not an object, written where the trailing object goes,
  as in `cluster(col.value, 5)`. R, Python and Julia already refused all of
  these, in their own words. For `render_svg(p, { width: 900 })`, the message
  points to `theme({ width: 900 })`.

- **Plateaus split by a category reach down to their own level below.** With
  `surface * density(levels = 6) + color(species)`, each plateau's vertical
  faces reached down only to the next level of any species, so a species'
  plateaus were thin slabs with gaps under them. Each plateau's vertical faces
  now reach down to the next level of the same species, and the lowest to the
  floor.

- **`card` on a plot drawn by rules alone is refused.** `rule + x(gdp) +
  card(country)` drew with no message, and the page showed no card, because a
  `rule` has one position and the page finds the row under the pointer by two
  positions. It now says so and
  offers a layer with both `x` and `y`, such as `point`, beside the rule.
- **A box in the cube on a floor of numbers is refused.** `box + x(year) +
  y(continent) + z(life)` drew an empty cube with no message, because a box is
  drawn on a cell of the floor and a number that nothing cuts owns no cell. The
  same held with a date on `x` or `y`, even with a category on the other. It is
  refused now, and the message offers the column stored as text, or `point`.
  `interval * bounds(lo, hi)` in the cube drew nothing on any floor. It is
  refused too, and the message offers the whiskers flat, with one panel for each
  category through `| facet()`. When neither position holds categories, it
  offers the second column as the whiskers' opacity.
- **`opacity(<column>)` on a globe's spikes draws.** It was accepted and every
  spike was drawn at one opacity. Each spike now takes its row's.
- **`z(density)` on plateaus draws them.** `surface * density(levels = 8)
  + z(density)`, the spelling the message for `z(level)` suggests, drew an empty
  cube with no message. It now draws the plateaus, and `z(density, limits = )`
  sets the axis.
- **Layers that map one column of numbers read one scale.** With `v` from 0 to 4 in
  one table and 0 to 100 in another, `data(a) + point + color(v) + data(b) +
  point + color(v)` drew the 4 and the 100 in the same darkest color under one
  legend. The range is now fitted over every layer that maps the column, for
  `color`, `size` and `opacity`. The contour lines of a value and of a density
  join the scale of the column they trace, so under `surface + color(elevation)` the lines of
  `path * contour * floor` take the colors the legend gives their heights.
- **Two bindings of one legend column state its scale alike.** `color(v, limits
  = c(0, 200))` on one layer and `color(v)` on another drew two scales under one
  legend. It is refused now, and the message asks for the same `limits`, `scale`
  and `reverse` in both bindings, or for none in either.
- **`text * cumulative` and `point * cumulative` add up along a categorical `y`.**
  In 0.6.5, with the categories on `y`, `data(income) + y(item) + x(amount) +
  bar + text * cumulative + label(cumulative)` printed each row's own amount,
  and `point * cumulative` put each dot at that amount. Both now draw the
  running totals, as the same plots with the categories on `x` already did.
- **In R, two numbers that differ only after the fifteenth significant digit
  stay two numbers.** R wrote 15 significant digits, and a number can need 17,
  so such values reached the engine as one. The book's `thermals` table holds
  such positions. In 0.6.5, R refused `data(thermals) + bar + x(east) +
  y(north) + z(altitude)` because "79 of its 225 cells hold more than one
  row", where Python, Julia and JavaScript counted 2 of 338. R now sends the
  same values as the other three. A column whose values are exact at 15 digits
  is sent as before.
- **The engine reads every number as the number it was sent.** It read some
  numbers of 16 or 17 significant digits as a slightly different number, so two
  different values could be drawn as one. `save_json()` writes the numbers the
  engine read. In 0.6.5 it wrote 151 of the 1,020 numbers in the `east`,
  `north` and `altitude` columns of the book's `thermals` table as slightly
  different numbers (measured in Python). `save_json()` now writes each number
  as the table holds it, and every plot is drawn from those exact numbers.
- **In R on a Mac with Apple silicon, `gog_table()` reads every number exactly
  as the table's file holds it.** There, R's own reader reads some numbers of 16
  or 17 significant digits as a slightly different number. In `thermals` it
  changed 41 of the 340 `east` values, so the column's 270 distinct values
  became 264. `gog_table()` now reads such numbers exactly, as Python, Julia and
  JavaScript do, and as R does elsewhere. A table you read with `read.csv()`
  is still read by R's own reader.
- **`bin` over a category on an `interval` or a `ribbon` is refused.**
  `data(gapminder_2007) + interval * bin * range + x(continent) + y(life)` drew
  an empty panel with an axis from 0 to 1 and no message, while `point`, `line`,
  `area` and `bar` refuse `bin` on a category. The message offers the span without `bin`:
  `interval * range + x(continent) + y(life)` draws one span for each continent.

## 0.6.5 (2026-12-06)

No word of the grammar needs a new spelling in existing code, but a sentence
that reads `quakes_fiji` may: its column `slab` is now `depth_class`. Some plots
draw differently. `smooth` gives the curve of `loess(surface = "direct")`, and
the default palette's fifth color is a darker green. A ramp of your own blends
its colors evenly for the eye, and the named ramps such as `viridis` match their
published colors. The angle of `polar()` is labeled at equal fractions of the
turn, and a density on a map or a globe measures distance along the earth's
surface. Some sentences that drew before are now refused, each with a message.
On a map or a globe, a `y` beyond -90 or 90 is refused. On a map, a `scale` on a
position and `zone * bin` with a `group` are refused, and on a globe, a column
of dates on a spike's `z`. So are a summary on a `point` over two categories, a
span too short for a band, an `opacity` beside a color that paints nothing, and
a layer with no height in a cube where a transform computes the height.

### Added

- **A legend can be named.** `color_label("World region")` writes "World region"
  at the top of the color legend in place of the column's name, as `x_label()`
  does for an axis. `size_label`, `shape_label`, `pattern_label` and
  `opacity_label` name the other four legends. `color_label("")` leaves out the
  name, and the legend's entries stay. When `color` and `shape` map one column
  and share one legend, `color_label` or `shape_label` names it. A name is
  refused on a plot that draws no such legend, on a channel with `legend =
  FALSE`, and when one legend is given two different names.
- **`card` adds columns to the card a pointer shows.** On a web page, the card
  beside the mark under the pointer lists the columns the sentence binds.
  `card(country, population)` adds those two columns after the bound ones, in
  the order written. They appear on the card, on a stamp and in the row table of
  a brushed plot. It draws nothing, so a still picture is the same with or
  without it, and a missing value is left empty on the card. A plot that shows
  no card, such as a `line` alone or a polar plot without a `brush`, refuses it.
  A plot that names `card` puts its whole table into the web page, however many
  rows it has, as a brushed plot does.
- **`data()` takes a map file that your language has read.** It takes an sf
  object in R, a GeoDataFrame or anything with `__geo_interface__` in Python,
  and the GeoJSON that `jsonlite::read_json()` in R, `json.load()` in Python,
  `JSON.parsefile()` in Julia and `JSON.parse()` in JavaScript return. It makes
  a table with one row for each point. Its columns are `lon`, `lat`, `piece`
  (one label for each ring, line or place), `altitude` and `id` when the file
  has them, and then the file's own columns. `data(counties) + zone + x(lon) +
  y(lat) + group(NAME) + map()` draws a shapefile that the sf package has read
  into `counties`. The same table draws on a `globe()`. A file whose coordinates
  are on a flat projection, not in degrees, is refused, and the message gives
  the code that converts them to degrees. A file that mixes regions, lines and
  places is refused, and the message gives the code that keeps one kind.
  `data("counties.shp")` is refused, and the message names the function that
  reads the file. Before, none of these drew a map: an sf object or a
  GeoDataFrame had its outlines in one column of text, and GeoJSON was refused
  or read as the wrong columns.
- **A map can be cut into cells.** `zone * bin + x(east) + y(north) + map()`
  cuts longitude and latitude into the same cells it cuts without `map()`, and
  colors each cell by the number of rows in it. The projection bends each cell
  as it bends a border. Near a pole a cell covers less of the earth, so `zone *
  bin * density` divides each count by the number of rows and by the cell's area
  on the earth. A cell near a pole can then be compared with one at the equator.
  `zone * bin * mean + color(magnitude)` colors each cell by a mean, and `zone *
  density` fills the density estimate, in bands with `levels`. Before, gog
  refused all of these, because the engine did not draw them. Hexagons,
  `bin(tiling = "hex")`, are still refused on a map, now with the reason: a
  hexagon cut from degrees follows no line of the earth. The refusal of `point *
  bin` on a map now suggests these cells as well as `path * density`.
- **A globe can be cut into cells, and can raise a spike in each.** `zone * bin
  + x(east) + y(north) + globe()` cuts the same cells as on a map and draws each
  one on the sphere, cut at the edge of the disk as a country is. `zone * bin *
  density`, `zone * bin * mean` and `zone * density` draw there as they do on a
  map. `bar * bin` draws a spike at the center of each cell that holds at least
  one row, and its length is the cell's count. With `bar * bin * mean +
  z(magnitude)`, its length is the cell's mean. Every spike is drawn the same
  width, whatever the size of the cells. Before, gog refused all of these,
  because the engine did not draw them. A spike shows one number, so a `color()`
  split of a cell's spike and `* stack` are refused, and the message suggests `|
  facet()` or `play()`. Hexagons are refused on a globe, as on a map.
- **A spike on a globe takes a power scale.** `bar + x(lon) + y(lat) + z(people,
  scale = "power", exponent = 0.5) + globe()` sets each spike's length in
  proportion to the square root of its value, as the same binding places a value
  along the `z` axis of the cube. Every `scale` on a spike was refused before,
  and the message said to compute the column in the host language. A log scale
  is still refused, with a new reason in its message: a spike measures from the
  surface, which stands for zero, and a log scale has no zero. A time or a
  category scale is refused too, because a date or a category is not a length,
  and so is a column of dates with no `scale` written, which drew each spike as
  long as its number of days since 1970. `limits`, `tick_count` and `free` are
  still refused, `ticks` is refused too, and each message now names the power
  scale.
- **A surface raises the bands of a density as plateaus.** `surface *
  density(levels = 8) + x(petal_length) + y(sepal_length) + space()` cuts the
  density at eight levels, as `zone * density(levels = 8)` does. Each band
  between two levels becomes a flat plateau at the height of its lower level,
  outlined by contour lines and colored by its level, with vertical faces down
  to the plateau below. On a `globe()` the plateaus rise along the radius, as a
  spike does. It was refused before. On a globe, a surface draws only these
  plateaus; any other surface there is refused, and the message suggests the
  plateaus or the cube. Contour lines from the same density, `path *
  density(levels = )`, draw with the plateaus, each at its level. A smooth sheet
  (`surface * density` without `levels`) and the plateaus in one cube are
  refused, and the message suggests two plots, one below the other.
- **A bar in the cube piles its groups with `* stack`.** `bar * sum * stack +
  x(class) + y(survived) + z(n) + color(sex)` starts each group's piece where
  the one below it ends, in each cell of the floor and along `z`, as a stacked
  bar does on a flat plot. `stack(share = TRUE)` makes every pile reach 1 and
  titles the axis Share. Before, gog refused it, because the engine did not draw
  it. `dodge` and `jitter` are still refused in the cube.
- **A point in the cube draws one dot in each cell of the floor.** `point * mean
  + x(continent) + y(era) + z(life)` draws each cell's mean as a dot at its
  height, as `bar * mean` draws a bar. With `space()`, `point * count` and
  `point * bin` draw each cell's count as a dot at that height. A thin bar under
  each dot, `bar * mean + style(gap = 0.99)`, makes a 3-D lollipop chart.
  Before, gog refused it, because the engine did not draw it. The dot plot's
  pile, `point * stack`, is still refused in the cube, and so is a summary on a
  `text`, whose message now names `point`.
- **A pie carries a label in each slice.** When a `text` layer is stacked and
  split in the same way as the bar, each label uses the same slot as its slice.
  So `bar * proportion * stack + color(direction) + text * proportion * stack +
  group(direction) + label(proportion, percent = TRUE) + polar()` writes each
  slice's share in its middle, halfway between the center and the rim. Without
  `polar()` each label is in its own segment of the one stacked column. Before,
  a `text` with no `x` was refused. Without a split, it is still refused.
- **A rug can be drawn on the top or the right.** `style(reach = "far_edge")`
  draws a rule's short ticks on the opposite edge: down from the top for `rule +
  x(gdp)`, in from the right for `rule + y(life)`. `"edge"` still draws them on
  the bottom and the left, so one axis can carry two rugs, one on each side. In
  `polar()` the ticks of a rule on `x` are drawn at the rim. A globe refuses it,
  as it refuses `"edge"`.
- **A power scale, such as the square root.** `x(population, scale = "power",
  exponent = 0.5)` places each value at its square root, and any exponent above
  0 works the same way: `exponent = 2` is the square. Zero has a place on the
  axis, and the ticks are labeled in the column's own units. It works on `x`,
  `y`, `z`, `color`, `size` and `opacity`, wherever a log scale does. The
  exponent is required and must be above 0, and a column with a value below zero
  is refused, with its smallest value named. A flow and a `nest()` refuse it, as
  they refuse a log scale.
- **`reverse = TRUE` reverses a color ramp, a size or an opacity.** `color(life,
  reverse = TRUE) + palette("viridis")` paints the longest lives dark purple and
  the shortest yellow, and on `blue_red` it swaps the two ends, so negative
  values are red. The legend still lists the largest value at the top, beside
  the color it now has. `size` and `opacity` reverse the same way. A categorical
  `color` is refused, with direction to name its colors in `palette()`; `shape`,
  `pattern`, `group`, `label` and `play` still refuse it.
- **A histogram can be drawn as a density, with a density curve over it.** `bar
  * bin * density + line * density + x(life)` divides each bin's count by the
  number of rows and the bin's width, so the bars together have an area of 1 and
  share the curve's y axis, titled Density. When `color` splits the bars, each
  group's heights are divided by that group's number of rows, as each group's
  curve is. `dodge` sets the groups' bars side by side. `bar * density * bin`
  draws the same. `line`, `area`, `step` and `point` take `bin * density` too,
  and `zone * bin * density` divides each cell's count by the number of rows and
  the cell's area, on rectangles or hexagons. Before, `bin * density` was
  refused, with the reason that it measured each bin twice, so the histogram and
  the curve could share no axis. `bar * bin + line * density` is still refused,
  and its message now offers `bar * bin * density`, as does the refusal of
  `y(density)` on a histogram. In `bin * density`, gog refuses `density`'s
  parameters for a curve (`adjust`, `bandwidth` and the rest), a statistic of a
  column such as `mean`, a second rescaling (`proportion`, `cumulative`,
  `stack(share = TRUE)`), a pile with `stack`, and a category on either axis of
  a `zone`.
- **A palette can name its colors by the values true and false.** In Python,
  `palette({False: "gray", True: "darkorange"})` colors a column of `True` and
  `False`; in Julia it is `palette(false => "gray", true => "darkorange")`, and
  in JavaScript a `Map` keyed by `false` and `true` reads as `{ false: "gray",
  true: "darkorange" }` does. Each was refused as a name that is not text, and
  the names had to be written `"False"` or `"false"`. In R, write
  `palette(c("FALSE" = "gray", "TRUE" = "darkorange"))`, since R takes no `TRUE`
  or `FALSE` as a name without quotes.
- **`ticks` places an axis's ticks at the values you list.** `x(year, ticks =
  c(1952, 1972, 1992, 2007))` draws a tick and its gridline at each value
  listed, and nowhere else. Each tick is labeled in the same way as the ticks
  the axis chooses by itself. On a log axis `ticks = c(300, 1000, 3000)` gives
  places no `tick_count` can, and on a date axis the ticks are dates. It is
  written on `x`, `y` or `z`. A tick never widens the axis: a tick outside it is
  refused, the message gives the axis's range, and `limits` can widen the axis
  to include it. `ticks` with `tick_count` is refused, as are a categorical
  axis, a legend channel, one tick, more than 26, a repeated tick and a missing
  one. On a flat axis every stated tick is drawn, even when the labels crowd
  each other, and a message says so. `ticks` sets only where the ticks go: their
  labels still come from the axis and from `percent`, `short` and `decimals`.
- **A bar takes a column of numbers on `color`.** Each bar gets one color from
  the ramp, with a legend for the ramp, on a flat plot, in `polar()` and in the
  cube: `bar * count + x(continent) + color(count)`, or a diverging bar chart
  colored by each bar's own value, `color(gap, limits = c(-11, 11)) +
  palette("blue_red")`. Before, it was refused, and the message suggested
  `opacity`. A number on `color` does not split the bars, so `stack` or `dodge`
  with only a continuous `color` is refused, and the message asks for a
  categorical column.
- **`shape` and `pattern` take `values`, the glyph or pattern each category
  gets.** `shape(species, values = c(setosa = "triangle", versicolor = "square",
  virginica = "circle"))` names each category's glyph, and `pattern(team, values
  = c(North = "solid", South = "dotted"))` each category's stroke pattern, as
  `palette()` names each category's color. The legend shows the same glyphs and
  patterns. Without names, `values = c("dotted", "solid")` gives them to the
  categories in the column's order. Once names are given, every category drawn
  needs one, and a name that is not a category is refused with the nearest one.
  Each value must fit the mark: a glyph on `point`, a stroke pattern on a line,
  a fill texture on a bar. Other channels refuse `values`, and `color` points to
  `palette()`.
- **A stacked area can take an edge: `line * stack` and `step * stack` draw.** A
  line piled with the same `stack` is drawn along the top of each group's pile,
  so `area * stack + color(country) + line * stack + group(country) +
  style(color = "black", size = 1.5)` outlines every band, in any color, width
  or dash, on every baseline and as shares. Both were refused before, with a
  suggestion of `area`, so a stacked area could take no edge at all: a plain
  `line` traces each group's own value, not its band. A pair is not piled: `line
  * range * stack` is refused, because each group has a low and a high at a
  position and no one height for the next group to start from. The same holds
  for `confidence`, `deviation` and `bounds`.
- **The book has a file for AI assistants.**
  [`llms.txt`](https://psychometrician.github.io/gog-book/llms.txt) is one
  plain-text file: the whole vocabulary, how to install gog and read the book's
  tables in each language, four of the book's sentences in all four languages,
  and the ggplot2 phrasebook. If an assistant writes ggplot2 when you ask for
  gog, give it this file.

### Changed

- **A message that suggests a second plot now shows the arrangement as code.**
  It says `(…) | (…)` for two plots side by side and `(…) / (…)` for one above
  the other, each plot in its own parentheses. Before, it said "with `|`" or
  "with `/`", which could be read as `| facet()`. This covers the globe's note
  on hidden rows, which now says to draw the plot again with another `turn`, and
  the refusals of two directions in one plot, two kinds of number on one axis,
  one channel mapping two columns, `facet` under `cluster`, and a `brush` with
  no `at` on a plot that takes no drag.
- **A `surface` drawn without the cube gets one message.** `surface *
  density(levels = 5) + x(a) + y(b)` was answered by four, two of which
  disagreed about `levels`. It now gets the one that says a surface needs the
  cube, and that message offers the sentence itself with `+ space()`, its
  columns and its `levels` kept. It offered `x(a) + y(b)` and dropped `levels`.
- **A plot of a large table draws sooner.** Once the tables hold 50,000 values
  or more (rows times columns), only the columns the plot reads are sent to the
  engine. At a million rows with two columns the plot does not read, R drew in
  2.9 s instead of 4.3 s, and Python in 1.8 s instead of 2.8 s. The picture is
  the same.
- **In Python, Julia and JavaScript, a column the plot does not read no longer
  causes a refusal.** A column that mixes numbers and text, or a JavaScript
  `Invalid Date`, was refused even when the sentence never named it. Such a
  column is now ignored, as a column holding an infinite value already was. A
  column the plot reads is still refused.
- **A refusal of two collision modifiers suggests only what the mark takes.**
  The refusal of `bar * stack * jitter` suggested `bar * stack` or `bar *
  jitter`, but a bar refuses `jitter`. It now suggests `bar * stack` alone, and
  the refusal of `path * stack` suggests `area * stack` and `line * stack`.


- **A density on a map or a globe measures distance along the earth's surface.**
  `path * density + x(lon) + y(lat) + map()` measures the distance between rows
  along the earth's surface, not across a flat plane of degrees, and smooths the
  same distance in every direction. A cluster that is round on the earth is now
  drawn round. Before, each axis had its own smoothing, so rows spread far apart
  in latitude stretched every contour from north to south. The same rows now
  give the same contours on every projection and on a globe, and rows on both
  sides of the meridian at 180 degrees are now smoothed together.
- **A globe's message about hidden rows counts the rows of the table.** Under a
  `density`, it counted the points of the contour lines: `path * density` of
  `quakes_fiji` on a `globe()` reported "485 of 485 row(s)" for a table of 1,000
  rows. It now counts the rows of the table whose place is on the far side of
  the globe. A spike just behind the edge of the disk still shows its top, so
  its rows are not counted as hidden. A layer drawn in every panel of a facet,
  such as a borders table without the facet's column, is counted once, not once
  in each panel.
- **On a map or a globe, the refusal of a mark that measures along an axis now
  says "a channel that is not a position".** The messages said "a channel
  instead of an axis", but `x` and `y` are channels too: the position channels.
  The help for `map()` now says "another channel".
- **A refused pattern is named as a fill texture or a stroke pattern.**
  `style(pattern = "hatch")` on a `line` said only that `"hatch"` is not a
  stroke pattern; it now says that `"hatch"` is a fill texture, not a stroke
  pattern. On a bar, `"dotdash"` and `"longdash"` are called stroke patterns, as
  `"dashed"` and `"dotted"` already were.
- **In R, when a package attached after gog masks a gog name, the message names
  that package.** MASS, which comes with R, exports `area()`; attached after
  gog, `data(df) + area + x(year) + y(sales)` failed inside MASS with 'argument
  "b" is missing', naming neither package. It now says that `area` is MASS's,
  and to attach gog last or write `gog::area`. The same holds for any bare atom
  another package's function masks, such as dplyr's `count()` and lubridate's
  `interval()`.
- **R's `data()` refuses the arguments of `utils::data()`, R's dataset loader,
  which it masks.** `data(Boston, package = "MASS")` was answered by R's "unused
  argument", naming neither function; it is now refused with the call that loads
  the dataset, `utils::data(Boston, package = "MASS")`, and a note that, once a
  package is attached, its datasets can often be used by name. `data(package =
  "datasets")` gets the call that lists them, and any other argument past the
  table and `name =` is refused with what `data()` takes. `data(Boston)` before
  the package is attached now says to attach it with `library()`, or to write
  `utils::data(Boston, package = "<package>")`; it said `utils::data(Boston)`,
  which in a fresh session finds nothing.
- **`gog_table()` reads a column of `TRUE` and `FALSE` as the language's own
  true and false.** A column whose every value is `TRUE`, `FALSE`, `T` or `F` (a
  blank cell or `NA` is read as missing) comes back as `True` and `False` in
  Python and `true` and `false` in JavaScript and Julia, as R's `read.csv` makes
  it R's `TRUE` and `FALSE`. Each binding labels the legend in its own spelling,
  so `gog_table("gm_landlocked")` with `color(col.landlocked)` reads `True` and
  `False` in Python, and its palette is `palette({False: "gray", True:
  "darkorange"})`. It was read as the text `TRUE` and `FALSE`.
- **The angle of `polar()` is labeled at equal fractions of the turn.** A day of
  0 to 24 hours reads 0, 6, 12 and 18, where it read 0, 10 and 20, and
  `x(bearing, limits = c(0, 360))` reads 0, 90, 180 and 270, where it read 0,
  100, 200 and 300. `tick_count` picks the division: 8 gives eighths, 12
  twelfths. When the equal fractions are not round numbers, as for values from 1
  to 22, the ticks stay at round numbers. `limits` sets the values that one
  whole turn covers.
- **A fit is drawn in every panel and group it can be fitted to.** `smooth`,
  `straight` and their bands refused the whole plot when one facet panel or one
  group had too few rows or a single value of `x`. Now every panel and group
  that can be fitted draws its fit, the others draw none, and a note names each
  of the others: `line * straight` over `mpg`, faceted by class and
  manufacturer, draws 28 lines and names the 4 panels where every car has the
  same `displ`. A plot is refused only when no group can be fitted. `smooth` now
  needs two different values of `x` in a group, as `straight` always did.
- **The default categorical palette's fifth color is a darker green.** It is
  `#22720c` in place of `#59a14f`. To a reader with deuteranopia, a red-green
  color blindness, the old green looked the same as the palette's third color,
  its red. So in a plot of five categories, two of them looked alike. Every plot
  of five or more categories on the default palette changes its fifth color.
  `palette("okabe")` is still the palette made for colorblind readers.
- **A ramp of your own no longer turns gray or violet between its colors.**
  `palette(c("yellow", "blue"))` passed through gray at its middle and now
  passes through a light blue, and `palette(c("white", "navy"))` stays blue all
  the way, where it turned slightly violet. The colors between two stops are
  blended in OKLab, a color space in which equal steps look equally different to
  the eye, so the lightness also changes evenly. The legend's strip shows the
  same colors as the marks. The named ramps change very little.
- **`viridis`, `magma`, `inferno`, `plasma` and `cividis` match the published
  colormaps.** Each was drawn from six of its colors, and the colors between
  them differed visibly from the published map, most of all in `cividis`. Each
  is now drawn from seventeen of its colors.
- **`smooth` fits a small parabola at each place, as R's `loess()` does.** It
  fitted a straight line, so its curve differed from `loess()` and from
  `geom_smooth()` where the data curve and at the ends: by up to 7.7 miles per
  gallon on `mpg`. `smooth` and `smooth_band` now give the curve and band of
  `loess(surface = "direct")`. R's default `loess()`, which `geom_smooth()` uses
  for groups of fewer than 1,000 rows, computes the exact fit at only a few
  places and estimates the rest, so its curve can differ slightly from gog's.
  Each local fit reads `n × span` rows rounded down, as `loess()` counts them,
  where it rounded up. A `span` you set is refused when it leaves each local fit
  of a band fewer than five rows; the limit was four. So `ribbon *
  smooth_band(span = 0.03)` on the 142 rows of `gapminder_2007`, which drew, is
  refused: each fit reads 4 rows, where it read 5. The default span still draws
  every group it drew before.
- **`quakes_fiji` groups depth as seismologists do.** As `gog_table()` reads it,
  its column `slab`, eight bands of 90 km, is replaced by `depth_class`, the
  three classes of depth used in seismology: shallow (0 to 70 km), intermediate
  (70 to 300 km) and deep (300 to 700 km), declared in that order. A sentence
  with `facet(slab)`, `color(slab)` or `play(slab)` names a column the table no
  longer has; write `depth_class`. `elevation` is unchanged.

### Fixed

- **A route across the meridian at 180 degrees on a map keeps its arrowheads at
  its own ends.** A `path` that crosses the meridian at 180 degrees is drawn as
  two strokes, cut at the map's two edges. With `style(arrow = "end")`, the
  stroke before the cut also got a head at the map's edge, so a route from Tokyo
  to Los Angeles seemed to end in the middle of the Pacific. A head is now drawn
  only at the route's first or last row.
- **The book's country and county outlines leave no gaps between neighbors.**
  `world_borders`, `us_counties` and `ohio_turnout`, as `gog_table()` reads
  them, had each outline simplified on its own. Two neighbors kept different
  points along their border, and thin gaps showed between them when a filled map
  was zoomed in. Each shared border is now simplified once, so both sides keep
  the same points. `world_borders` has 4,014 rows and 281 rings, where it had
  4,150 and 269; the country names and continents are unchanged.
- **In a cube whose height a transform computes, a layer with no height is
  refused, not left out.** The height is computed in sentences such as `surface
  * density`, `surface * bin`, `bar * bin` and `bar * count`. In such a cube, a
  layer that names no `z` and computes no height was left out of the picture
  with no message. Examples are `point`, `text`, world borders, and contour
  lines with a smooth sheet. It is now refused, and the message suggests drawing
  that layer as its own plot, below the cube: `(…) / (…)`.
- **`save_png()` and `save_gif()` say why they refuse a plot of more than a
  million shapes.** Such a plot, one point for each row of a million-row table,
  was refused with "SVG data parsing failed cause nodes limit reached". The
  message now says what happened and suggests `zone * bin`, which counts the
  rows in cells. A `save_gif()` refused partway no longer leaves part of a GIF
  at the path: a file already there stays as it was, as with `save_png()`. The
  limit counts all of a GIF's frames together, and the message now says so.
  Before, it said that frame 1 drew more than a million shapes, whatever that
  frame showed.
- **Python: an editor shows the help text of gog's words.** With the pointer on
  `point`, `bin` or `col`, VS Code and Positron now show the opening of that
  word's help. The editor also shows the type of a sentence that uses `bin`;
  before, it showed `Any`. The package now carries a `py.typed` file, so mypy
  checks code that uses gog. Before, mypy stopped at `import gog` with an error.
- **Neighboring regions of a choropleth meet without a light line between
  them.** `zone + group(country)` filled each region on its own, and the
  softened edges of two neighbors let a thin line of the panel show along every
  shared border. Each region is now edged in its own color, half a pixel wide,
  unless it has a `border_color` or an `opacity` below 1.
- **A nested facet keeps its outer column on a page and in a saved file.** A web
  page and a `save_json()` file left out the column named by `within`, so
  `facet(country, within = continent)` was refused when the page's engine redrew
  a brushed plot, and when a saved file was drawn again. Both now carry
  `continent` and draw the plot.
- **A legend that fits to within a pixel is drawn.** A legend less than a pixel
  short of its room was left out, under a note that it needed 137px of height
  and had room for 137. It is now drawn. A legend that is still left out is
  short by at least a whole pixel, so its note always shows a needed height
  larger than the room.
- **A `y` beyond -90 or 90 is refused on a map and on a globe.** On `map()` and
  `globe()`, `y` is latitude, which runs from -90 to 90. A row beyond that was
  drawn on a map with no message, and a globe said such rows were left out while
  it drew them. Now gog refuses the whole sentence if even one row is beyond
  them, and nothing is drawn. The message names the column, the number of rows
  and the first value, and says to swap `x` and `y` or to convert a table in
  meters to degrees. A whole table in meters on a map was refused before, but
  with a message about the panel's size. -90 and 90 still draw, and longitude is
  not checked.
- **A map refuses a `scale` on its positions.** `x(lon, scale = "log") + y(lat)
  + map()`, on longitudes all above 0, drew each longitude at its logarithm,
  under an axis still labeled in degrees, with no message. A map's positions are
  places in degrees, so `scale` is now refused there, as a globe already refuses
  it. `limits` still choose which degrees the map shows.
- **`zone * bin` with a `group` on a map is refused.** `zone * bin + x(lon) +
  y(lat) + group(side) + map()` read the rows as the corners of regions and drew
  a few shapes, under a note about rings that do not close. A `zone` takes its
  sides from the cells or from a boundary, so the pair is now refused, and the
  message says to drop `group`, or to write `| facet(side)` to draw the cells
  once for each value. The same holds for `zone * density`. `zone +
  group(country)` still fills each region.
- **A density curve drawn for each category takes the pattern `pattern()` gives
  it.** `line * density + x(species) + y(petal_length) + pattern(species)` drew
  every species' curve solid while the legend showed a different stroke pattern
  for each. Each curve now has its species' stroke pattern.
- **A `y` limit on a plane cut into cells now removes rows, as an `x` limit
  does.** In `zone * bin * mean + x(carat) + y(depth, limits = c(50, 70)) +
  color(price)`, the diamonds deeper than 70 were still cut into cells with the
  rest, and no note said a row was left out. Now those rows are left out before
  the cells are cut, and a note says how many. The same holds for `zone * bin`,
  `zone * density` and `path * density`.
- **A legend prints all its rows to one precision, the one its largest row
  needs.** A `size`, `opacity` or color legend gave each row three significant
  digits of its own, so a density whose smallest value is 8.97e-23 printed that
  row as 0.0000000000000000000000897. It now prints 0, beside 0.0185 and 0.0369.
  Legends over small numbers can lose a last digit: 0.163, 0.0816 and 0 now read
  0.163, 0.082 and 0.
- **A legend of one value prints it once.** When every value a `color`, `size`
  or `opacity` legend shows is the same, as in `point * count + x(class) +
  color(count)` on `titanic`, where each class has 8 rows, the legend printed 8,
  8 and 8 beside a strip of colors no point took. It now prints 8 once, in the
  color the points have, and draws no strip.
- **A `group` for the whole plot is no longer refused when the plot also has
  points.** `data(Oxboys) + x(age) + y(height) + group(Subject) + point + line`
  was refused, because the `group` reached the points, which have nothing to
  split. It now splits the line into one line per boy and leaves the points
  unchanged, with a message, and draws as `point + line + group(Subject)` does.
  With only points in the plot, the `group` is still refused.
- **Arranged plots that state different tick counts keep their own axes.** Two
  plots sharing a column on one axis drew that axis once, with one plot's
  `tick_count`, while the other plot's gridlines followed its own count, so the
  labels and the gridlines did not match. A different `tick_count` (or `ticks`)
  now gives each plot its own axis, as a different `limits` or `reverse` does.
- **A fully transparent hex color paints nothing, as `"transparent"` does.** An
  eight-digit hex color ending in `00`, such as `"#00000000"`, or a four-digit
  one ending in `0`, is now read as `"transparent"`. An `opacity` beside it
  faded nothing and was accepted in silence. It is now refused, and the message
  gives the `border_color` that carries the transparency, such as `"#4682b44d"`
  for steelblue at 30%. In `theme(background = )` it kept a white margin around
  the panel and now lets the page show through. In `theme(strip = )` it was read
  as black, so the strip's label was white; the label is now dark.
- **A summary on a `point` over two categories is refused.** In `point * mean +
  x(continent) + y(era)` no axis holds a number to take the mean of, and the
  plot drew every row with the mean left out. It now says that one axis must
  hold a continuous column, or in the cube that `z(<column>)` is missing, as
  `bar` and `line` already did.
- **Each piece of a stacked bar on a log axis starts where the one below it
  ends.** On a log `y`, every piece above the first started at a height computed
  in the data's units, not on the log scale, so it was drawn far up the axis and
  cut off at the top of the panel.
- **The message about a crowded cell in the cube names the column that crowds
  it.** With `color(survived) + pattern(sex)` over a floor of `class` and
  `survived`, the message suggested `facet(survived)`, a column the floor
  already places. It now names `sex`, and for a bar it also offers `* stack`.
  When a plain bar's `color` maps the same column as a position, the message
  suggests `bar * sum` or `bar * mean`, not a facet, which would leave every
  cell as crowded as before.
- **On a map, on a globe and in the cube, a refusal no longer suggests what is
  refused there.** In the cube, "No groups to pile up" suggested `stack(baseline
  = "center")`, and `bar * sum * jitter` suggested `dodge`. The second now
  suggests `* stack`, which piles a bar's `color` groups in each cell of the
  floor. `text * mean + x(continent) + y(era) + z(life) + label(country)` was
  told that `label(era)` prints each mean, though the means are of `life`, and
  to drop `z()` to draw it flat. It now gets only the cube's own refusal, which
  names `point`. So does `point * stack`, which was sent to `point * count *
  stack`. A `* dodge`, `* jitter` or `* stack` that the cube does not draw was
  told to give each group its own cube with `| facet()`, but the sentence still
  held the arrangement, so the facet was refused too. The message now says to
  drop the arrangement and the split it arranges, such as `color()`. When `|
  facet()` would leave a cell still holding several rows, the message also
  offers `bar * sum`. On a map or a globe, `point * bin` now says to drop `y()`
  with the space to draw it flat.
- **The cube's note about names it cannot fit now reads "has no room".** It
  reads "the cube's `x` axis has no room for …", where it said "have" when
  several names were left off.
- **In R on Windows, a line through many points is drawn correctly to its end.**
  A line or an area through several hundred points, such as a daily series over
  four years, was drawn correctly for its first part. It then jumped back to the
  left and drew every later point with its `x` and `y` swapped. A brushed plot's
  page and a file from `save_json()` could carry a broken table for the same
  reason. R on macOS and Linux, and the other three languages, drew these plots
  correctly.

## 0.6.4 (2026-11-28)

One change needs a new spelling in existing code: `flow(shared = TRUE)` is now
`flow(same_places = TRUE)`, in all four languages, and the old name is refused
with a message that names the new one. Some sentences that drew before are now
refused, each with a message. Most wrote one value twice in one place: a
channel, a setting, a title, a `palette()` or an `order()`. The others set a
cluster tree's `distance`, ordered an axis that a clustered panel orders, or
gave a flow a log scale, a misspelled weight, or layers that disagree.

### Added

- **`reverse = TRUE` runs a position from its high end to its low end.** It is
  written on the binding, beside `scale` and `limits`, in all four languages:
  `y(depth, reverse = TRUE)` draws an icicle chart's first level at the top. The
  values, the ticks and `limits` stay the same, and only the direction changes.
  This works on flat axes, in the cube, and in `polar()`, where a reversed `y`
  puts the high end at the center and a reversed `x` runs the angle
  counterclockwise. It is refused on a channel that has no axis, on a
  categorical axis (where `order(continent, desc = TRUE)` runs the categories
  the other way), and in `globe()`, `nest()`, `network()` and `map()`. Two plots
  arranged with `|` or `/` that read one column in opposite directions each draw
  their own axis.
- **A cluster tree draws in `polar()`.** A join's horizontal segment becomes an
  arc at its distance, and the vertical segments run straight out from the
  center. `path * cluster(amount, over = nutrient) + x(food) + y(distance,
  reverse = TRUE) + polar()` puts the leaves on the rim. On its side, `y(food) +
  polar()` names the leaves along the radius and numbers the distance around
  the rim. It was refused.
- **`size` and `opacity` map a column on `line`, `step` and `path`, and change
  along the stroke.** These marks join many rows into one stroke. gog draws each
  straight piece of the stroke on its own, halfway in width and opacity between
  the two rows it joins, as it already did for a color. On a `step`, each flat
  part takes its own row's value, and each jump is between the two. `line + x(year) + y(life) + group(country) +
  size(gdp)` draws each country's line wider where it was richer, and
  `path + x(gdp) + y(life) + color(country) + opacity(year)` draws each route
  faint at its start and dark at its end. A mapped width runs from 1 to 6
  pixels, as on `edge`, `interval` and `rule`, and the legend draws a short line
  at each width and opacity. It works flat, in `polar()`, on a globe, and for a
  `path` in the cube. Over a pair transform, `line * range + size(life)` widens
  each boundary by its own row. A categorical `color` or `group` still splits
  the rows into one stroke for each group. A width or an opacity from a column that a summary replaced, such as
  `line * mean + size(population)`, is refused, as on `point * mean`. A plot-wide
  `size()` or `opacity()` written before the marks now reaches a line too.
- **A `line`, a `step` or an `area` that counts lies on its side with its column
  on `y`, as a `bar` does.** With `bin`, `count`, `density` or `proportion` and a
  column of numbers on `y`, the transform's result goes on `x`, and the mark runs
  up the page. `line * density + y(life)` draws the density curve on its side,
  `area * density + y(life)` fills it from zero on `x`, and `step * bin +
  y(life)` draws the histogram outline on its side. These sentences were refused,
  with the direction to move the column to `x`. A density can now be drawn to the
  right of a scatter in a marginal plot, sharing its `y` axis. Turned this way, a
  line does not bend into `polar()`, and the message gives the upright sentence,
  which does.
- **`smooth(span = )` sets how closely the LOESS curve follows the rows.** The
  span is the share of the rows each local fit reads, a number above 0 and at
  most 1, and 0.75 when it is not given, as before. `line * smooth(span = 0.3)`
  follows the rows more closely, and `smooth(span = 1)` draws a smoother curve.
  `smooth_band` takes the same `span`, so a band can match its line. A span
  outside that range is refused, and so is one that leaves a group's local fit
  fewer than 3 rows (4 for a band); the message names the smallest span that
  works. `straight` fits one line through every row and refuses a span.
- **An arrowhead takes the width and the opacity of the row it points at.** On a
  `path` whose width changes, the stroke stops at the base of the head, so the
  two meet instead of one covering the other.
- **A partition weighed on `y` lies on its side.** `zone * partition(city, mode,
  cross = TRUE) + y(people)` draws the mosaic with the cities dividing the height,
  from the top down, named down the left; nested, the icicle's levels run from
  left to right. Its direction follows from the bindings, as a bar's does.
  Weighing one partition on both `x` and `y` is refused, and a partition weighed
  on `y` in `polar()` is refused as valid grammar the engine does not draw, with
  `x` named for the sunburst.
- **`facet(within = )` nests one facet column in another.** `| facet(country,
  within = continent)` gives each continent a row of panels for only its own
  countries, with the continent's name written once above the row. With `/`, each
  continent gets a column. A crossing, `| facet(country) / facet(continent)`,
  still draws every pair, empty or not. Every panel has the same size, so a
  continent with fewer countries has a shorter row. In JavaScript the option is
  `across(col.country, { within: col.continent })`. A value of the facet column
  found with two values of `within` is refused, and the message names all three
  and offers the crossing. `within` is also refused on a crossing, together with
  `wrap`, on the facet's own column, and on a column of numbers.

### Changed

- **`flow(shared = TRUE)` is now `flow(same_places = TRUE)`.** The setting
  says that the two columns name the same places, as an exporter and an
  importer both name countries. Elsewhere "shared" describes an axis or a table
  that several plots use, and `shared` was one letter from `stack(share = )`,
  which means something else. Code that writes `shared` is refused with a
  message that names `same_places`. The same in all four languages:
  `same_places=True` in Python, `{ same_places: true }` in JavaScript,
  `same_places = true` in Julia.
- **`same_places = TRUE` beside `layered = TRUE` draws the Sankey diagram.** The
  two columns of a Sankey diagram name the same places, so the pair is a true
  statement and draws the same picture as `layered = TRUE` alone. It used to be
  refused as a contradiction.
- **Flow messages name the setting, not a made-up kind of flow.** Where a
  message said "a layered flow", it now says "a flow with `layered` set to
  true".
- **`gog_table()` reads the book's tables from their name alone.** A CSV records
  no type, no category order and no date, so a table read from the book
  differed from the one its plots drew. Labels written as numbers, such as
  `gm_eras`'s `era` (`1957`, `2007`), came back as numbers, and a facet on them
  was refused. `nightingale`'s months fell into the order of the rows, and dates
  came back as text. The book now lists, beside its tables, the columns that
  hold text, the declared order of 29 categorical columns and the 6 date
  columns, and `gog_table()` applies them in all four languages. The `text`
  argument of `gog_table()` still keeps any other column as text.
- **Plots arranged with `|` and `/` get panels of the same size.** An arrangement
  used to give each plot the same share of the page, so the room a plot needed
  beside its panel was taken from its own share. Where two plots share an axis,
  only one draws it, so the other had a wider panel, and a plot with a legend had
  a narrower one. Now each
  plot first gets the room for its axes, its title and its legend, and only the
  rest is split evenly between the panels. Two plots of the same table side by
  side, or one above the other, have panels of one size, and `theme(width = )`
  is no longer needed to match them. A plot that asks for a size with
  `theme(width =, height =)` still gets it. A plot with a stated `ratio`, a `map`,
  a freed axis or a wrapped facet is placed as before.
- **One legend key decodes every layer that shares its column.** When layers of
  different marks map one column to `size` or `opacity`, such as a line and a
  point both sized by `population`, each key row draws the keys of every layer,
  one over the other: a short line at that width with a dot of that radius on
  it. The key used to draw only the first layer's, so the other layer's sizes had
  no key.
- **A legend over a column of whole numbers names a whole number in the middle.**
  A continuous key shows the column's smallest value, its middle and its
  largest. Over years from 1952 to 2007 the middle read 1979.5, a year no row
  can hold; it now reads 1980, drawn at 1980's own place on the scale. The same
  holds for counts and every other column of whole numbers, on `size`,
  `opacity` and `color`.

- **A mosaic names its sides, and a partition prints no numbers.**
  `zone * partition(a, b, cross = TRUE)` writes `a`'s categories along the
  bottom and `b`'s down the left, each side titled with its column, and a third
  and a fourth level along the top and down the right. The icicle and the
  sunburst draw no ticks either. A place on these axes was a running total, and
  a height deep in a mosaic a share of a share, so a reader has no use for those
  numbers. A name written with `x_label()` or `y_label()` is still drawn.
- **A mosaic leaves a gap between its parts, narrower at each level.** The gap
  between two columns is the widest, and each deeper level's gap is narrower
  than the one above it, so the gaps alone show the levels, with no color or
  border. An empty combination takes no gap, and a mosaic draws no gridlines.
- **A faceted mosaic names the sides of every panel.** Each panel has its own
  columns (the Titanic's children have no crew column), so each names its own,
  on all four sides: a third level's names are written along each panel's top,
  under its strip, and a fourth level's down its right. Each side's title is
  written once. Without `* proportion`, a panel is as wide as its total, so the
  children's panel is narrow; `* proportion` makes each panel fill its width. On
  every side, a name that would run into the one before it is left out, and one
  note says how many.
- **Two refusals give their direction in plainer words.** `facet()` on a
  continuous column offered named groups "such as small and large", even for a
  column of years. It now says to cut the column into named groups, with each
  row's group name in a column of text. `stack`, `dodge` or `jitter` in a `nest()`
  plot now ends by saying the word works on a flat plot and in `polar()`, which
  holds for all three. It spoke of pieces laid end to end, which is `stack`'s
  alone.
- **`limits` written high end first on a position now point to `reverse`.**
  `y(life, limits = c(90, 30))` is still refused, and the message now adds:
  keep the low end first and add `reverse = TRUE`. `order(life, desc = TRUE)` on
  a plot with no categorical axis points there too.

### Fixed

- **A flow refuses a log scale on its amount.** `y(n, scale = "log")` on a flow
  drew the linear bands under ticks from 10^101 upward, and a flow with
  `same_places` or `layered` set to true ignored the scale. A slot's edges are running totals, which a log scale
  cannot show, so the message says to drop it.
- **The layers of one flow name one flow.** A `zone * flow()` or `text * flow()`
  naming other stages, or the same stages in another order, drew a stage with no
  bands or took the bands' order in silence; it is now refused. So is a flow with
  `same_places = TRUE` whose two columns declare different orders, which
  dropped one of them.
- **Settings on a cluster tree's `distance` are checked.** `y(distance, scale =
  "log")` drew linear positions under ticks from 1 to 10^52; it is refused, since
  every leaf is at distance 0. `scale = "time"` and `"category"`, `free` on a
  plot with one panel, and `limits` that would cut the tree's joins were ignored
  or cut joins in silence; each is refused with what to write instead. The same
  holds on `color`, `size` and `opacity`.
- **Cluster messages say what works.** `color(food)` on a tree is named, not
  printed as `color(...)`, and points to `color(distance)`. With several rows per
  leaf and no `over`, the message names the column that indexes them, as in
  `cluster(amount, over = nutrient)`. `distance` on both positions, and
  `color(distance)` on a clustered tile plot, each get one message that says
  what to write. The messages say "join" where they said "elbow" and "merge
  distance".
- **`style(angle = )` turns a Sankey diagram's names.** On a flow with
  `layered = TRUE`, the setting was accepted and ignored, while the other flows
  honored it. Each name now turns around the edge of its slot and points away from
  it, so `x(amount)` with `style(angle = 90)` on the `text` layer draws a Sankey
  diagram from top to bottom whose names hang below their slots.
- **A flow refuses a misspelled weight on `y`.** `data(titanic) + y(nn) +
  ribbon * flow(class, survived)`, with a typo for `n`, drew every row as one
  person with no message, while the same typo on `x` was refused. Both are
  refused now. `count` is the one name the table need not hold: on a table with
  no `count` column it is the number of rows on each path, on either axis. On a
  table with one row per person, `x(count)` draws a flow from top to bottom. Off the
  axes, `label(count)` says to write `label(name)`, and `color(count)` on the
  bands says that a band's color takes a category, where both said to check the
  spelling.
- **Three flow messages say what works.** `order()` on a flow points only to
  declaring the column's order, not to binding a category, which a flow refuses.
  `polar()` on a stage flow offers the chord diagram with the sentence's own
  columns only when they name one set of places. For a color written before a
  flow's marks, the message says that a slot or a name takes its color from
  `style()`.
- **A label or a color that names a partition's weight reads the weight.**
  `text * partition(city, mode, cross = TRUE) + label(people)` printed each
  column's position, the same number in every cell of a column, and
  `color(people)` on the `zone` colored by those positions, with no message. Each
  cell now prints its own people, and a nested group its total, with or without
  `* proportion` and in `polar()`.
- **A treemap written on its side draws the same treemap.** In `nest()`,
  `bar * sum + x(amount) + y(group) + color(item)` drew an empty panel, and so
  did `bar * sum + x(amount) + color(group)`, with only a note about `sum`
  that pointed the wrong way. A packing has no direction, so a bar on its side
  now packs exactly as the upright one does: the category gives each bar its
  region and the measure its area. `bar + x(population) + nest()` no longer asks
  for a `y`, as `bar + y(population) + nest()` never asked for an `x`.
- **An empty panel's freed axis has no numbers.** A crossing draws a panel for every
  pair, so a pair with no rows is an empty panel, and a freed axis on it printed
  0 to 1, a range fitted to nothing. It now has no numbers and no gridlines.
- **Freeing one axis no longer crowds the other one's labels.** With `y` freed,
  the shared `x` labels of narrow panels were not thinned and overlapped
  ("10K20K30K40K50K"); they are thinned as they are when nothing is freed.
- **An `order()` on an axis that a clustered panel orders is refused in an
  arrangement too.** Composed with a `cluster` tree, a panel's `order()` on the
  axis they share was dropped in silence, and the tree's order drawn; inside one
  plot the same two orders were already refused. The message says to drop the
  `order()`, or to drop the `cluster` and keep the sort. Sorting the axis the
  tree does not order, such as the other axis of a tile plot, still draws.
- **A freed axis's own numbers are thinned when they crowd.** Each panel of a
  freed axis prints its own numbers, and in narrow panels they were printed over
  one another, as "6008001000" under `x(gdp, free = TRUE)`. Each panel now leaves
  some of them out, as a shared axis does, so the ones it draws can be read.
- **A channel bound twice in one place is refused, not dropped.** A second
  `x()`, `color()` or any other channel written after the same mark, or before
  the marks, replaced the first in silence: `point + x(population) + x(gdp)` drew
  `point + x(gdp)`, and a misspelled column in the first was never checked. Now
  the sentence is refused, and the message says to keep one or write the other
  after a second mark, or, for a channel with a legend, to show the other column
  with another channel. A setting written twice for one mark, as in `style(size = 3) +
  style(size = 5)`, is refused the same way. A layer's own column beside the
  plot's, and two `style()` calls that set different things, are unchanged.
- **A second `title()`, `subtitle()`, `caption()` or axis label is refused.** A
  plot has one of each, and a second one replaced the first in silence. The
  message names both texts. Two plots arranged with `|` or `/` are two sentences,
  and each still takes a title of its own.
- **A second `palette()` or `order()`, and a `theme()` setting written twice,
  are refused.** Each replaced the first in silence. On a tile plot, whose two
  axes both hold categories, `order(col) + order(row)` sorted only the rows; the
  message now says to sort the other axis by declaring its column's order. Two
  `theme()` calls still combine when they set different things, on a plot and on
  an arrangement; a setting written in both, or a second preset, is refused.
- **A partition draws `x(depth)` instead of dropping it.** The binding was
  dropped in silence and every leaf weighed 1; it now names the depth axis, so
  the partition lies on its side, and each leaf counts as one.
- **A partition read as shares keeps its own axis when it is arranged beside
  another plot of the same column.** `zone * partition(…) * proportion` placed
  with `|` or `/` beside a plain partition shared one axis with it, running to
  the total, so the shares filled the first pixel and the panel looked empty.
- **A line colored by a column, under `style(opacity = )`, no longer shows a
  darker dot at each vertex.** The pieces of each color overlapped where they met,
  and the overlap was painted twice. Each line is now faded once, as a line of one
  color is. A `path` in the cube under a set opacity had the same dots at every
  vertex; its pieces now meet without overlapping.
- **`style(size = 0)` on a stroke names the stroke's own default width.** Every
  mark but `line` was told "the point radius, default 4.5"; a `step`, an
  `interval`, a `rule` and an `edge` are now told their default width of 1.5, a
  `path` 2, and a `text` its font size of 13.
- **`cumulative` beside `proportion`, or beside a `stack` asked for shares, is
  refused for its real reason.** The message said one of the two would be
  discarded, and neither is. It now says a sentence rescales its measurement
  once, and that plain `cumulative` draws the running shares of the whole plot
  as the same lines, in the measurement's own units.
- **`center` is refused toward the layer that draws it, with no "yet".** The
  middle value of `confidence`, `deviation`, `smooth_band` and `straight_band`
  is kept for the dot an `interval` draws. Naming it in `y()`, `label()` or
  `order()` said gog did not draw it there yet; it now says it is not a column a
  sentence names, and gives the layer that computes the same value: `line * mean`,
  `text * mean` with a `label()`, `line * smooth`, `line * straight`, or
  `order()` by the measured column.
- **A sunburst's `color(name)` is refused toward the colorings that work, with
  no "yet".** One legend would have mixed every level of the hierarchy. The
  message now names the first level for each branch, the last level for each
  part, and `color(depth)` for each ring. On a flow's slots, `color(name)` gets
  the same refusal as any other color there: a slot takes its color from
  `style()`.

## 0.6.3 (2026-11-12)

Python and Julia no longer have `ordered()`. Declare a category order with the
type that each language, or its table package, already has for categories; gog
reads that type.

Four changes need a new spelling in existing code. `ordered()` in Python or
Julia: write the language's own categorical type instead. `network(turn = ,
tilt = )`: write the same angles in `space()`. A third or fourth column given to
`bounds()` by position: name it `start =` or `end =`. And in R, `smooth(x)` on a
vector with gog attached: write `stats::smooth(x)`. Some sentences that drew
before are now refused, each with a message: a position that no layer reads,
and `bin` or `density(levels = )` past the most gog draws.

### Added

- **`cumulative(start_from = "previous")` draws a waterfall.** Each row's bar
  starts at the running total before it and ends at the total after it, so its
  length is the row's own amount.
  `bar * cumulative(start_from = "previous") + x(item) + y(amount)` draws an
  income statement from its items, with no extra column in the table, and
  `text * cumulative(start_from = "previous") + x(item) + y(amount) +
  label(amount)`, as a second layer, prints each item's
  amount at the middle of its bar. `total = TRUE` adds one more bar after the
  last item, in a category named `total`, drawn from zero to the final running
  total, which gog computes. It is refused without `start_from = "previous"`, on
  a layer with no categories on either position, and when the column of items
  already holds a category named `total`. The default, `start_from = "zero"`, is
  the running total as before. A `line`, `step`, `point` or `area` refuses
  `"previous"`, since none of them has a start to move, and `"previous"` is
  refused beside `stack`, which already starts each bar on the groups below it.
  `cumulative` also writes a column, `direction`, which holds `increase` or
  `decrease` for each row and `total` for the closing bar, so `color(direction)`
  gives the increases, the decreases and the closing bar a color each. A table
  that already has a `direction` column keeps its own. Colors can be named for
  those values, as in `palette(c(increase = "seagreen",
  decrease = "indianred", total = "steelblue"))`, and are checked as on a column
  of the table: a value drawn with no color named for it is refused, and so is a
  name that is none of the three.
- **A zone in a slot takes `style(gap = )`, as a bar does.** Where one of a
  zone's sides comes from a category's slot, `gap` leaves that share of the slot
  empty, so the bars of a schedule or the bodies of a candlestick are apart from
  each other as bars are, with no extra columns in the table for their sides.
  Without `gap`, a zone still fills its slot, as a cell of a tile plot does. A zone that takes
  no side from a slot refuses `gap`.
- **A zone on a date axis takes a slot, as a bar does.** The slot is the
  smallest distance between two of the zone's dates, so `zone * bounds(open,
  close) + x(day) + style(gap = 0.4)` draws a candlestick's bodies on a calendar
  axis: each body is 0.6 of a day wide, and a weekend is left empty. Over
  `y(day)` the bodies are horizontal, and `zone + x(day) + y(weekday)` draws a
  cell one day wide for each day, in its weekday's row. Before, a date gave a
  zone no slot: each body spanned the panel, and `gap` was refused. The messages
  that list what gives a zone its sides now list a date among them.
- **A funnel is a centered stack.** `stack(baseline = "center")` accepts a pile
  of one bar, so `bar * sum * stack(baseline = "center") + y(stage) + x(n)` draws
  a funnel straight from a table of stages and counts, with no extra column in
  the table. It was refused with "no groups to pile up" unless a split was
  added. `color(<group>)` splits each stage the way it splits any stacked bar.
  The `"zero"` and `"wiggle"` baselines still ask for a split, and that refusal
  now also names `stack(baseline = "center")` for centering each pile of one.
- **A profile can run down the page.** `line`, `step`, `area` and `ribbon` read
  a category as the axis they run along, on either axis, as a bar reads its
  categories. So `line * mean + x(life) + y(continent)` joins one mean per
  continent from top to bottom, where it was refused before, and
  `line + x(cm) + y(measurement) + group(flower)` draws one profile per flower
  down the page. With two numbers, as before, the line runs along `x`, even when
  `y` holds dates. A category on both axes is refused. A turned profile in
  `polar()` is refused, and the message names the radar. So is a plot whose
  layers read in two directions, such as a line over bars that a date on `y`
  draws horizontally.
  That message offers `path` to join the bars' outer ends day by day.
- **`places` sets how many evenly spaced places a curve, a violin, a field or a
  fitted line is computed at.** `density()`, `smooth()`, `straight()`,
  `smooth_band()` and `straight_band()` take it, as in `density(places = 12)`.
  The defaults are unchanged: 256 along a density curve, 128 along each violin,
  64 along each axis of a field (a two-dimensional density), and 100 for the
  fitted lines and their bands. Every count is at least 2. A field takes at most
  256 along each axis, because the SVG file grows with the square of the count;
  everything else takes at most 4,096. `text * density(places = 12) + x(life) + label(density)` prints
  twelve values, where the default prints 256 on top of each other.
- **`smooth` and `straight` can be called**, to give them `places`. Used bare
  they draw as before. In JavaScript, `smooth()` with no options no longer
  throws.
- **Stacked bars can be labeled.** `text * stack`, refused before, now prints
  each segment's own value in the middle of that segment, as `text * dodge`
  labels dodged bars. Over the `titanic` table, `bar * sum * stack + x(class) +
  y(n) + color(survived) + text * sum * stack + group(survived) + label(n)`
  prints, in each class's bar, how many survived and how many did not. Like
  `bar * stack`, it needs a split, such as `color` or `group`, and the message
  for `group` on a `text` now names `stack` as well. A third layer, `text * sum`
  with no split, prints each bar's total. Labels go in the middle of each segment,
  on upright bars and on horizontal bars.
- **`size` and `opacity` can be mapped on `edge`, `interval` and `rule`.** These
  marks draw one whole stroke for each row, so each stroke takes its width and
  its opacity from its own row, as a point takes its radius.
  `edge * layout(exporter, importer) + size(billions) + network()` draws a wider
  stroke for a pair that trades more. A mapped width runs from 1 to 6 pixels,
  and the legend draws a short line at each width and opacity. An `interval`
  takes them when it is drawn from your own rows with `bounds`. After `range`,
  `confidence`, `deviation`, `smooth_band` or `straight_band` a mapped column is
  refused, the measured column included: those transforms replace the rows, and
  each interval they draw holds a low and a high value rather than one. `line`,
  `step` and `path` still take one width and one opacity for the whole layer.
- **`z` takes a log scale.** `z(population, scale = "log")` spaces 1M, 10M, 100M
  and 1B evenly up the cube, and `base` sets another base, as on `x` and `y`. It was refused before. A bar in the cube starts at the bottom of a log
  `z` axis, as a bar does on a log `y`.

### Removed

- **`ordered()` is gone from Python, and `ordered()` and `Ordered` from Julia.** In Python,
  declare an order with a pandas `Categorical`, as in
  `pd.Categorical(values, categories=["Low", "Medium", "High"])`, or with a
  polars `Enum`. In Julia, use a `CategoricalArray` from the CategoricalArrays
  package: `CategoricalArray(values; levels = ["Low", "Medium", "High"])`. gog
  reads both, and the plot is the same as before when the levels list every
  value in the column. JavaScript keeps `ordered()`,
  because the language has no type for categories. R is unchanged: a factor
  declares the order.

### Changed

- **Network plots look different: `layout()` now places nodes by stress
  majorization. Your code does not change.** Two nodes named in one row are one
  step apart, and the layout makes each distance match the number of steps as
  closely as it can. Graphviz's `neato` uses the same method by default. The old
  placement put three nodes almost on one straight line, so their three strokes
  looked like one. Korea was 5 px from the stroke between Vietnam and China in
  the book's first `trade_partners` network, and it is now 135 px away. A binary
  tree of 31 nodes is now drawn with no two strokes crossing. As before, every
  language draws the same positions, every time.
- **A fitted line on a log `y` axis is fitted to the logarithms, and
  `straight` on a log `y` is no longer refused.** `smooth`, `straight`,
  `smooth_band` and `straight_band` fit the points as they are drawn, so
  `line * straight + x(year) + y(population, scale = "log")` draws a straight line on the
  page: growth by a fixed percentage. ggplot2 fits the same line. A summary such
  as `sum` or `mean` still computes in your data's units and is placed on the log
  axis after.
- **In R, `smooth` is now a function, so `smooth(x)` on a vector no longer reaches
  `stats::smooth()`.** At 0.6.2 gog's `smooth` was not a function, so R skipped it
  and called `stats::smooth()`. Now `smooth(x)` without `stats::` is refused
  while gog is attached, and the message names `stats::smooth()`. Write
  `stats::smooth(x)`.
- **A network in three dimensions is written with `space()`, and `network()` is
  always flat.** `edge * layout(exporter, importer) + space(turn = 35, tilt = 20)`
  draws the cube that `network(turn = 35, tilt = 20)` drew, from the same angles, and bare
  `space()` gives it the cube's default view. An angle written on `network()` is
  now refused, and the message names the `space()` call with the same angles.
  Code that wrote `network(turn = , tilt = )` must change. A viewing angle now
  only sets the view, as it does in `space()` and `globe()`; it no longer
  chooses between the plane and the cube.
- **An edge's opacity legend draws short lines, not squares.** A key is drawn
  the way its mark is, so `opacity(billions)` on an `edge` shows a line at each
  opacity, as the width key does.
- **The message for a `size` or `opacity` a mark takes only as a setting names
  another mark only when that mark would draw the rows.** `line + x(year) +
  y(life) + group(country) + size(gdp)` used to say "or use a mark that maps
  `size`: `point` or `text`", and both of those refuse the sentence. It now says
  to set one width with `style(size = )`. `line + x(year) + y(life) + size(gdp)`
  still names `point`. The message
  for a channel written before the marks follows the same rule.
- **`bounds()` takes `start` and `end` only by name, in every language.**
  `bounds(lo, hi, start = a, end = b)` is the one spelling: the first two
  columns by position, the second pair by name. A third or fourth column by
  position is refused with that spelling shown, as Julia already did; R, Python
  and JavaScript used to read it as `start` and `end`. In R, a shortened name
  such as `st = a` is refused as well, with the four names listed.
- **Julia: a one-column table written in place without its comma is refused
  with the comma shown.** `data((life = [67.0]))` reads in Julia as a named
  argument, which stopped with a `MethodError`. gog now says that a named tuple
  of one column needs a comma, `data((life = [67.0],))`. `data(name = "notes")`
  with no table says that `data()` needs one.
- **Messages about `limits` say "limits" and "range", not "domain".** The
  message that reports rows left out by `limits` now says "Stating limits is
  what removes them", and the refusal of `limits` under a summary in `nest()`
  says it "states the range an axis covers". The book keeps the word *domain* for
  the axis a line or an area runs along.
- **A pointrange's center dot is smaller.** The dot an `interval` draws at the
  mean or the fitted value now has a radius of 2.5 pixels, down from a point's
  4.5, so it no longer covers a short whisker and its caps. A `point` keeps its
  size.
- **Messages use the book's words for the kinds of column.** Every message now
  calls a column *continuous* or *categorical*, and the axis that holds
  categories a *categorical axis*, as the book does; some used other words for
  the same things, and so does the help text in all four languages. An example
  written `y(<number>)` is now `y(<measure>)`. A `box` with a statistic is also
  told that `dodge` is the one transform it takes.
- **Messages and help call `pattern`'s two groups of values stroke patterns and
  fill textures.** They called them "a dash" and "a hatch", but `"hatch"` is one
  of the values and `"solid"` is neither. The new names are in every message
  that refuses a `pattern` value, in the refusal on a `point`, a `text` and a
  `surface`, and in the note printed when a column has more categories than
  there are stroke patterns or fill textures.
- **A `point`, `bar` or `text` with `density`, a category and a number now gets
  one message for it, which offers the violin.** `point * density +
  x(continent) + y(life)` was told there is no number line for the curve, and
  then that `y(life)` is never read. Neither is true: `density` reads `life`
  within each continent, and only a mark that draws one connected curve
  (`ribbon`, `area`, `line`, `step`) can draw the result. The message now says
  so, and offers `ribbon * density` for one violin per category and
  `line * density` with `color()` for one curve per category.
- **The note about rows that share one `x` counts within each series.** A
  `line`, `area` or `step` whose `color`, `group` or `pattern` still leaves
  several rows at one `x` in a series is now told so, with the split named and
  `group(<field>)` suggested: `color(species)` over a long table of measurements
  joins every flower of a species at each measurement. Before, any split
  silenced the note. A `line` read down a categorical `y` whose series each hold
  one row per `x`, such as a rank stored as text over the years, is offered
  `path` instead, which joins the rows in the order the table holds them.
- **Messages say where a mark is drawn, in the book's words.** A bar is drawn
  horizontally rather than laid on its side, a 3-D bar is drawn in its
  cell, a legend is drawn on a side of the plot, and `stack(baseline = "zero")`
  starts every pile at the axis. The help text in all four languages says the
  same.
- **`jitter` spreads half as wide by default.** A bare `jitter` now moves a
  point at most 0.2 of its category's slot, not 0.4, so each category stays a
  column of its own with clear space before the next. `jitter(n)` still
  multiplies the default, so the widest amount is now `jitter(2.5)`, and
  `jitter(2)` draws the old default's spread.
- **Two refusals say "pair transform", the book's name.** An `interval` or
  `ribbon` with no transform, and a pair transform on a `bar` with no `x()`,
  used to say "range transform".
- **`bin` cuts at most 1,000,000 bins, and `density(levels = )` at most 1,000.**
  A bin is kept in memory whether or not a row falls in it, so `bin(1e9)` could
  use up the computer's memory instead of answering. A width that asks for more
  bins than that, such as `bin(width = 0.000001)` over fifty years, is refused
  the same way. Each refusal names the most gog draws.
- **Asking for a declared order names each language's own type.** The `order()`
  refusal for a plot with no categorical position, the `order()` refusal on a
  running total, and the `play()` note for a column with no stated order now say
  "a factor in R, a pandas `Categorical` or polars `Enum` in Python, a
  `CategoricalArray` in Julia, `ordered()` in JavaScript".

### Fixed

- **An interval's center dot is drawn on a log axis.** With `confidence`
  or `deviation` on a log `y`, the mean was placed far outside the panel and did
  not show.
- **An interval that reaches to zero or below on a log axis is drawn.** Oceania's
  95% interval over `gdp` runs below zero, which a log axis cannot place, and the
  whole interval went, center dot included, with a note to filter rows the reader
  never wrote. Its whisker now runs to the edge of the panel, or the cube's
  floor, with no cap at that end, and the note names the transform and the
  groups.
- **A box plot on a log axis shows the box between its quartiles.** The
  whiskers were placed by the log scale and the quartiles were not, so the box
  was drawn far outside the panel and did not show.
- **A share of a summary now draws in the cube.**
  `bar * sum * proportion + x(class) + y(survived) + z(n) + space()` drew an
  empty cube with no message, and titled the `y` axis Proportion. The bars now
  rise along `z` as shares of the whole table, and `z` is titled Proportion, as
  the axis a flat bar measures along already was.
- **Bars in the cube start at zero.** A summary drawn as bars in `space()`, such
  as `bar * mean + x(continent) + y(era) + z(life) + space()`, put the bottom of
  every bar at the lowest value instead of at zero, so the Life axis began at 40
  and a bar's height was not its value. The `z` axis now reaches zero whenever a
  bar measures along it, as a flat bar's axis does. A limit stated in `z()` is
  kept.
- **A color split no longer reorders a categorical axis.** Under `color()`,
  `interval` and `ribbon` with `bounds` or `range` put all the categories of one
  color first, then those of the next. A candlestick whose dates were text drew
  its rising sessions before its falling ones. The axis now keeps the order in
  which the values first appear in the table, as it already did for a `point`, a
  `bar` or a `zone`.
- **A position that no layer reads is refused instead of drawing an empty
  axis.** A `zone` with `bounds()` reads a position only as the slots of a
  categorical column or a column of dates, or as one of its own sides. A `rule`
  reads one position. A plot made only of such layers drew without a message:
  `zone * bounds(lower, upper) + x(score)` drew one strip per row across the
  whole panel and placed nothing by `score`, and a zone given the plot's
  `x(year)` from a table with no `year` drew a `year` axis from 0 to 1. The
  message now names the position and the reason, and says to leave the
  position out or write a mark that draws along it.
- **Histograms placed side by side or one above the other count every row.**
  Two plots that both used `bin` on one column, composed with `|` or `/`, cut
  their bins over a narrower range than either plot alone. The rows past it were
  left out, with no message. `bar * bin + x(life)` beside itself counted 140 of
  the 142 countries in `gapminder_2007`, and its first bar held 12 instead of 8. Each binned plot in an arrangement now draws the bins and counts it draws
  alone. Limits you state with `limits =` still leave out the rows outside them,
  as before.
- **The help for `style(size = )` says what it sets on `text`**: the font size
  of each label, in pixels, 13 when unset. It named only a point's radius and a
  line's width before, in all four languages.
- **Radars faceted side by side keep their spoke names apart.** A circle left a
  fixed space beside it for the name at its right or left side, so a long name ran
  into the next panel's. Panels in a row now leave room for the widest name; a
  radar alone in its row draws as before.
- **Faceted violins keep their widths relative to each other.** With `facet()`,
  each panel scaled its violin or half violin to fill the panel, so a group of
  two rows drew as wide as a group of fifty and the default `compare = "count"`
  was lost across panels. The widest violin is now measured over every panel and
  every frame of `play()`, as in a single panel.
- **A faceted `area` is no longer told its regions overlap when each panel holds
  one.** `area * density + x(life) + color(continent) / facet(continent)` printed
  that it "draws 5 regions on top of one another". The note now counts the
  regions in each panel.
- **A text label or a dot at the end of a shared axis is no longer cut off.** A
  plot alone widens the end of an axis to fit its labels and dots. When composed
  plots share that axis, the shared end could cut a label, or the highest dot of
  a `point * max` beside a `point * min`, in half; the arrangement now widens it
  for every plot's labels and dots.
- **`cluster` on `text` is refused once, with its own reason.** It gave two
  refusals: the first treated it as a pair transform, the second gave the right
  reason.
- **A summary on a surface over two numbers is offered only `bin`.** The
  refusal also offered putting a category on both positions, which a surface
  refuses.
- **The contour sentence a density message offers keeps each column on its
  axis.** Beside two numbers, the offered `path * density` writes each column on
  the axis it was written on.
- **A bare `ribbon` or `interval` is offered a whole `bounds` sentence.** The
  message offered `ribbon * bounds(lo, hi)`, which is refused for having no
  `x()`. It now reads `ribbon * bounds(lo, hi) + x(t)`, and for an `interval`,
  `interval * bounds(lo, hi) + x(group)`.
- **The `style(arrow = )` refusal names `edge` too.** It called `arrow` "a
  `path` setting", but `edge` takes it as well.
- **A facet on a continuous column counts the panels before offering text.** The
  message led with "Store `population` as text", which draws 142 panels, one
  for each country. It now offers cutting the column into named groups first,
  and says how many panels text would draw.
- **A `box` over two categories no longer speaks of a five-number summary.** A
  default box stops its whiskers at the fences, so its ends are not the minimum
  and maximum. The message now asks for the column whose quartiles the box
  draws.
- **`repel` on a `line`, `step` or `ribbon` is no longer offered `stack`.** The
  refusal suggested `stack` for all four strokes and bands, but only `area`
  takes it.
- **A count too large to hold is refused in gog's own words.** `bin(1e20)`,
  `density(places = 1e20)`, `x(v, tick_count = 1e20)` and the like failed with a
  JSON parse error about the engine's internals, and in Julia with
  `InexactError`. In R, `bin(1e20)` and `density(levels = 1e20)` became a
  missing value with only a warning, and the default was drawn. Each is now
  refused, naming the most it takes.
- **A tick under a bar prints that bar's value.** Bars on 20 or fewer distinct
  numbers get a tick each, and its label was rounded to the spacing between the
  bars: bars at 277 and 2,857 read `0K` and `3K`, and bars at 1.25 and 1.75 read
  `1.2` and `1.8`.
- **Settings for a transform the layer does not have are refused.** No package
  sends them, but JSON written by hand or by another tool could, and the plot was
  drawn as if they were not there.
- **A heatmap's cells meet exactly.** Each cell's edges were rounded
  separately, so two neighbors could miss each other by a hundredth of a pixel,
  and at some zoom levels a thin white line ran through a `zone * density` or
  `zone * bin` heatmap.
- **In Python, `bin(bins=)` and `density(levels=)` refuse NaN and infinity
  with gog's message**, instead of Python's own `ValueError` or
  `OverflowError`.
- **In Python, a `pd.Categorical` in a dict of lists keeps its order.** A
  pandas `Categorical` was read only as a column of a DataFrame. Written
  directly into a dict, as `{"level": pd.Categorical(...)}`, its categories were
  ignored and the axis followed the order of the rows, with no message.

## 0.6.2 (2026-10-16)

A plot can be saved as a PNG and given a subtitle and a caption. An axis or a
legend can write its numbers as a percent. On a web page, resting the pointer on
a point, a bar or a text label of a flat plot shows the values of its row. Every
name now has help in all four languages. Some sentences that drew
under 0.6.1 are now refused, because what they drew was not what they asked for.
Among them are a brush that no drag can set, and an infinite number or a
duration in a column the sentence names. In JavaScript, a misspelled option and
a `BigInt` too large for a number are refused too. Each refusal says what to
change, and each is listed under *Changed* or *Fixed*.

### Added

- **New function: `save_png()`, which saves a plot as a PNG file.**
  `save_png(p, "plot.png")` saves the plot at twice its size: 1600 by 1200
  pixels for a plot of 800 by 600, the size a plot has unless its theme says
  otherwise. That is sharp in a document or on a slide. `scale = 1` saves it at
  800 by 600. The picture is the SVG the engine draws, converted by the engine,
  so no other program has to be installed. A PNG holds one picture, so a plot
  that plays more than one frame is refused, and the message names `save_gif()`,
  which writes every frame. The letters are drawn with the fonts installed on the
  computer that saves the file, and a computer with no fonts gets a warning that
  the picture has no text.
- **New label words: `subtitle()` and `caption()`.** `subtitle("…")` adds a
  smaller, lighter line under the title, and `caption("…")` adds a line at the
  bottom of the picture, lined up with the left side of the panel, for the
  source of the numbers. Each makes the panel shorter by the height of its line.
  Like `title()`, each belongs to one plot, and an arrangement refuses it. A plot
  without them draws as before.
- **An axis and a legend can write their numbers as a percent, with K, M, B
  and T, or to a set number of places.** A new argument, `percent = TRUE`, writes a number as a
  percent: `y(proportion, percent = TRUE)` writes a share axis as 0% to 30%
  instead of 0.0 to 0.3. `decimals` and `short`, which worked only on `label()`,
  now work on an axis (`x`, `y`, `z`) and on the legend of `color`, `size` and
  `opacity`. On an axis, `short = TRUE` chooses each tick's letter by that
  tick's own value, so an axis that writes 60000K, 60500K and 61000K without it
  writes 60M, 60.5M and 61M. `decimals` sets the number of places and keeps the
  letter the axis chose. If two ticks would print as the same number, the axis
  draws fewer ticks. If that would leave fewer than two, the plot is refused.
  `label(proportion, percent = TRUE)` prints a share as 22.5%. A plot that uses
  none of the three draws as before.
- **On a web page, the pointer shows a row's values on a plot without `brush`
  too.** Rest the pointer on a `point`, a `text` label, or anywhere on a `bar`
  or a `zone` tile, and a card shows the values of its row. The mark must be
  drawn with no transform, and the card lists only the columns the sentence
  names. The card writes a number the way the sentence asks
  (`percent`, `short`, `decimals`) and a date as a date. To do this, the page
  carries the table, with only the columns the sentence names. A plot without
  `brush` whose table has more than 20,000 rows carries none and shows no card.
  No card shows for a mark that a transform moves away from its row's values
  (`jitter`, `dodge`, `stack`, `repel`), or for a summary (`bar * count`,
  `bar * mean`). Nor does one show for a `rule`, for a shape drawn through many
  rows (`line`, `step`, `path`, `area`, `box`), or for a plot in polar, in the
  cube, on a map or on a globe. A saved SVG or PNG file is unchanged.
- **A cube can show the selection of a brushed flat plot beside it.** Join a
  plot in the cube to a flat plot with `|` or `/`. Both must read the same
  table, and the flat plot must name a brush. Give the cube a bare `brush`. A
  drag on the flat plot selects rows, and while you drag, the same rows keep
  their color in the cube. A drag on the cube still turns it. A plot on a globe
  and a polar plot work the same way. Alone, each still refuses a bare `brush`,
  or `brush(gdp)` with no `at`, and the message now also suggests a flat plot
  beside it.
- **New transforms: `straight` and `straight_band`, the least-squares line and
  its band.** `line * straight` draws the simple linear regression line, the one
  R's `lm(y ~ x)` fits, one for each group when a channel splits the rows, at
  the 100 positions `smooth` uses. `ribbon * straight_band` draws the confidence
  interval for the mean of `y` at each `x`, the band R's `predict(interval =
  "confidence")` gives, at 0.95 unless you name another level:
  `straight_band(0.99)`. Every mark that draws `smooth` and `smooth_band` draws
  these two. They are refused wherever those are, and also on a log `y` axis,
  because a line fitted in the data's own units would be drawn there as a curve.
  On a log `x` axis the line is fitted to the logarithm of `x` and stays
  straight. A group needs two rows with two different values of `x` for the
  line, and three rows for the band.

- **Every R help page for a word of the grammar or a function you call has an
  example that runs.** `?bin`, `?flow`, `?save_png`
  and the other pages each build a plot from one of R's own tables, such as
  `mtcars`, `iris` or `faithful`, and each page says what its function returns.
  No example needs the network except `gog_table()`'s, which fetches a table.
  The example on `?stack`, which gog refused, now draws.
- **Every name in Python, Julia and JavaScript has help, with an example that
  runs.** `help(bin)` in Python, `?bin` in Julia, and the text a JavaScript
  editor shows for `bin` now say what each mark, transform, channel and function
  does, name every argument it takes, and say what it returns. Each example
  builds its own small table, the same tables in all three languages, so no
  example needs the network except `gog_table()`'s.
- **The JavaScript package includes TypeScript types.** A TypeScript project
  with `strict` on now gets the type of every name and the same help on hover
  that a JavaScript project gets. A misspelled option, such as
  `x(col.wt, { scal: "log" })`, or a string where a column belongs, as in
  `x("wt")`, is an error before the code runs.

### Changed

- **`decimals`, `short` and `percent` are refused where no plain number is
  written.** That is a log axis, which writes powers of its base, and a date
  axis. It is also an axis or a legend that is left out, a map's degrees, a
  space with no axis, and `play`'s strip. On a partition's `depth` column,
  `short` and `percent` are refused. `percent` with `short` is refused as two
  ways to write one number. Two layers, or two plots of an arrangement that share
  an axis, are refused when they write that axis's numbers differently. On a
  categorical column, the refusal of all three now says the column "is read as
  categories".
- **A brush that no drag can ever set is refused on a flat plot too.**
  `brush(gdp)` with no `at`, on a plot whose axes do not show `gdp`, could never
  select a row: no drag there sets its bound. Before, the plot drew and never
  selected a row. When the plot is alone, gog now refuses it, as it already
  refused the same brush in the cube, on a globe and on a polar plot. The
  message names two fixes: write the bound, `brush(gdp, at = ...)`, or compose
  the plot beside a plot of the same table whose brush can select rows. Beside
  such a plot it is accepted and shows that plot's selection. A written bound
  and a bare `brush` are not affected.
- **In Python, Julia and JavaScript, calling the retired `save()` with a path
  ending in `.png` now suggests `save_png()`.** Before, it suggested `save_svg()`
  for every path.
- **A page with many plots starts gog's browser engine once.** Each plot used
  to start its own copy. With three or more notebooks open, the browser ran out
  of memory, and the cubes stopped turning and the brushes stopped selecting,
  with no message on the page.
  Now the plots on a page share one copy. A notebook saved with an earlier
  version keeps one copy per plot until it is run again.
- **A plot whose browser engine cannot start says so.** A note under the
  picture reads "A still picture: this page could not start gog's engine, so
  the plot cannot be turned or brushed here." The buttons under the plot still
  work. Before, the plot stayed still and only the browser's console said why.
- **In the cube, a brushed plot keeps its dots in depth order.** The dots a
  brush leaves out were all drawn first and the selected ones over them, so
  with the far half selected, the far half looked nearer. Now each dot is drawn
  in its place from far to near, and a left-out dot is dimmed in its place.
- **An infinite number in a column the sentence names is refused in every
  binding.** In R, a column holding `Inf` or `-Inf` reached the engine as a
  missing value: the row was dropped and the message called it missing. Python
  stopped with its own `ValueError`. Now every binding refuses the plot and
  names the column and its table. In R the message reads "column `a` of `t`
  holds Inf, which is not a number a scale can place". To mark a value as missing, write `NA` in R, `None`
  in Python, `missing` in Julia or `null` in JavaScript. JavaScript and Julia
  refused one already, but in any column of the table. In every binding, an
  infinite number in a column the sentence does not name is now ignored, as a
  missing value there is.
- **A column of durations is refused.** R's `difftime`, Python's `timedelta`
  (also as a pandas, polars or numpy column) and Julia's `Dates.Period` were
  drawn as categories, with labels written differently in each language. R also
  dropped the unit, so 90 minutes and 90 seconds were both the category "90".
  gog has no scale for a length of time, so the column is refused, and the
  message shows how to make it a number in the unit you mean, such as hours. A
  column of durations that the sentence never names changes nothing. A time of
  day (R's `hms`, Python's `time`, Julia's `Time`) is still a category.

- **An engine refuses a setting it does not know, instead of drawing without
  it.** A package sends the engine its plot as a request. When the package is
  newer than the engine it finds, such as a stale build or an older `gog-cli` on
  `PATH`, the request can hold a setting the engine does not know. An engine from
  0.6.2 on refuses it, and an older engine still draws without it. The message
  names the setting, states the engine's version, and says how to use the engine
  that came with the package. In R and Python, an engine the package finds by
  itself is now named once a session when its version is not the package's, as
  in JavaScript and Julia.

### Fixed

- **R's help pages describe gog as it works.**
  - `?style` gave four settings the wrong meaning. `center` is the dot on an
    `interval`, not a box plot's median line. `nudge` is a direction, `"up"`,
    `"down"`, `"left"` or `"right"`, not a distance in pixels. `reach` is
    `"panel"` or `"edge"` on a `rule`, not a length for a density curve. And
    `arrow` names which end of a `path` or an `edge` carries the head; it is
    not a switch that draws an arrow.
  - `?brush` named four marks that can be brushed; seven can. It also said a
    histogram keeps its bars under a brush, but a brush on `bar * bin` alone is
    refused.
  - `?nest` said `bar * sum` is a stacked column on a flat plot. It needs
    `stack`, which `nest()` refuses.
  - `?globe` said no mark can measure along an axis on a globe. A `bar` can,
    with `z()`.
  - `?x` offered `scale = "time"` and `"category"` for any column. Each is
    accepted only on a column that already holds dates or text, and `?size`
    and `?opacity` no longer offer `"category"`.
  - `?palette` named 2 of the 12 palettes. `?pattern` left out the marks
    `zone`, `path`, `rule` and `edge`. `?map` said Mercator leaves out the rows
    past 85 degrees, which it draws at the edge. `?play` now says that
    `save_png()` refuses a plot that plays.
  - `?range` printed one argument as a broken list, and `?marks` left out
    `edge`.
  - `?group` said it groups lines and paths; it splits the rows of any layer,
    and draws no legend. `?size` left out `text`, `?confidence` named only
    `interval`, and `?render_svg` left out an arrangement of plots.
  - The titles of `?knit_print.gog_spec` and `?network` printed broken, and
    `?facet` showed `facet(cyl)`, which is refused on a column of numbers.
- **In JavaScript, a misspelled option is refused.** `data()`, `query()`,
  `cluster()`, `save_png()` and `save_gif()` ignored an option they do not take,
  so `save_png(p, "plot.png", { scal: 1 })` saved the picture at the default
  size and said nothing. Each now names the option and the ones it takes, as
  the other functions already did.
- **In R, a misspelled setting of `flow()` or `partition()` is refused.**
  `flow(class, survived, sharde = TRUE)` read `sharde = TRUE` as one more stage,
  and the plot was then refused for a column named `TRUE`. That message did not
  name the setting. Now `flow()` names `shared` and `layered`, and `partition()`
  names `cross`, as soon as the function is called. A column written with a
  name, as in `flow(from = exporter, to = importer)`, is still a stage.
- **In Python, the refusal of a misspelled setting of `map()` names it.** The
  refusal of `map(preserv="angle")` said how to call Python's built-in `map`. It
  now says that `map()` has no `preserv` and takes `preserve`, as in JavaScript.
- **In Python, a channel prints the way it is written.** `x(col.wt)` printed as
  `<gog coord_x(wt)>`, and now prints as `<gog x(wt)>`.
- **In Python and JavaScript, the refusal of a column written as a plain
  string says why more accurately.** It said the language "has no bare names";
  it now says that a bare name is a variable, so a column is written with `col`.
- **On a web page, a brushed flat plot beside a cube can be dragged to
  select.** Before, every drag on an arrangement with a cube turned the cube,
  whether or not the cube named a brush, so a drag could not change the flat
  plot's selection. Now a drag that starts inside the flat plot's panel selects,
  and any other drag turns the cube. Under the arrangement are three lines of
  controls: the view's buttons, the line that shows the cube's angle, and the
  line a brush adds.
- **On a web page, a drag no longer seems to select on a plot whose axes do
  not show the brushed column.** An example is `brush(gdp, at = c(0, 10000))` on
  a plot of population against life. The pointer was a crosshair and a box followed
  the drag, but the selection did not change. Now the pointer stays a plain arrow and no box
  is drawn there, and such a plot alone shows no `drag:` buttons. The card and
  stamps still work, and once you zoom in, a drag moves the picture. In an
  arrangement where another plot brushes one of this plot's columns, a drag on
  it still selects.
- **`label()` on a column of dates prints the date.** It printed the number of
  seconds since 1970: `label(day)` wrote 1709251200 where it now writes
  2024-03-01, and a column of date-times adds the hour and minute.
- **The row table under `show rows` prints a value holding `<` or `&` as it
  is.** Such a value was read as part of the page's HTML, so a cell could
  lose its text or break the table.
- **A value holding a control character no longer breaks the SVG file.** A
  character such as U+0001, which can come from a file, made an SVG that no XML
  reader could open. It is now drawn as U+FFFD, the replacement character, in
  the title, the axes, the legend, the strips and the labels.
- **`import gog` works on Python 3.9.** The package says it supports Python 3.9,
  but it failed to import there with a `TypeError`.
- **In Python, numpy's `datetime64` draws a calendar axis, whatever its time
  unit.** A `datetime64[ns]` array in a dict was drawn as an axis of plain
  numbers, with ticks such as 1704000T. It now draws dates, as a pandas column
  does.
- **In Python, a pyarrow `Table` draws, and a polars `LazyFrame` is refused
  with a message that names the call that runs it.** A pyarrow `Table` failed
  with pyarrow's own `KeyError`; it now draws, and a dictionary-encoded column,
  pyarrow's form of a category, keeps its order, as a pandas category does. A
  `LazyFrame` failed with polars' own `TypeError`; the message now says to pass
  `frame.collect()`.
- **In JavaScript, a typed array is a column, and a `BigInt` is a number.**
  `Float64Array`, `Int32Array` and the other typed arrays were refused as "not a
  column". A `BigInt` was read as text, so a column of whole numbers drew as
  categories. A `BigInt` too large for a JavaScript `Number` to hold exactly is
  refused in a column the sentence names, and changes nothing in one it never
  names.
- **In Julia, a `CategoricalArray` keeps its order.** Its declared levels were
  ignored, and the categories were drawn in the order of the rows. They now
  keep their declared order, as R's factor does.
- **In Julia, `?render_svg`, `?save_svg`, `?facet` and `?theme` show their
  help.** Each printed "No documentation found".
- **An internal error in the engine now says it is a bug in gog.** A crash in
  the engine reached you as Rust's own message, naming a source file. It now
  says the error is in gog, not in your sentence, and asks you to report it
  with the file that `save_json()` writes.
- **The NOTICE file in each package credits the Rust libraries (crates) built
  into the engine.** It holds the copyright and license text that each of their
  licenses requires.


## 0.6.1 (2026-10-14)

Some sentences that drew under 0.6.0 are now refused, because what they drew was
not what they asked for. Each refusal says what to change, and most name a
sentence that draws. The refusals are listed under *Changed*.

### Added

- **New function: `save_json()`, which saves the file to attach to a bug
  report.** `save_json(p, "plot.json")` saves what the engine reads to draw the
  plot `p`: the sentence, and every value of each column the sentence names. The
  engine needs only that file to draw the same plot, byte for byte.
  `save_json()` writes the file even for a plot gog refuses. Read the file
  before you share it. The form for reporting a bug on GitHub now asks for this
  file.

### Changed

- **`style(center = TRUE)` is refused on an `interval` whose transform computes
  no center.** `range` and `bounds` compute only the two ends of each span.
  Before, gog drew such a plot without its center dot and said nothing. Leaving
  `center` out draws as before. When the plot names a column to average, the
  message names `interval * confidence` and `interval * deviation`, which
  compute the mean as the center. It also names `point * mean`, a second layer
  that draws the mean, once the setting is removed. Otherwise it says to remove
  the setting.
- **The refusal for a border on a `ribbon` names the `line` that draws its
  edges.** On a ribbon drawn by a pair transform (one that gives a low and a
  high), the message now writes out the `line` that traces both edges, with the
  same transform: `line * range`, or `line * bounds(lower, upper)`. A violin
  (`ribbon * density`) keeps the old advice, "layer a `line`".
- **A `surface` refuses two rows at one crossing.** A crossing is where one `x`
  value meets one `y` value, and a sheet has one height at each. Before, gog
  kept the later row, dropped the earlier one and said nothing. When the plot
  has no `group()` and a column of text would split the rows into sheets, the
  message names it as `group(<column>)`. When `surface * bin * mean` would draw,
  the message names it too: it cuts the floor into cells and averages the rows
  in each. Rows in different `play()` frames or `facet()` panels are drawn as
  separate sheets, so they may share a crossing.
- **A `ribbon` with no height is refused.** Under `range`, `confidence` or
  `deviation`, the low and the high at each `x` come from the rows there, so one
  row gives a low equal to its high. When that was true at every `x`, the panel
  was empty except for its legend, and gog printed only a note. When a split
  such as `color(country)` is what leaves one row at each `x`, the message names
  it.
- **An axis that no column is bound to has no numbers.** A plot with only a
  `rule`, or with a `zone` that spans one axis, drew the spanned axis from 0 to
  1, with ticks for a quantity the plot does not have. The mark still spans it,
  but the axis now has no ticks, numbers or gridlines. On `map()`, such an axis
  spans the world instead, with its meridians or parallels (see *Fixed*).
- **`stack` refuses two rows of one group at one position.** A pile holds one
  value for each group. Before, `bar * stack + x(continent) + y(population) +
  color(era)`, on a table with one row for each country in each era, drew all
  the rows of one era from the same height, over one another. The era above
  started from the sum of them all. The message names the first such pile. To
  draw one segment for each group, it offers `bar * sum * stack`. When the layer
  has no `group()` and a column of text has a different value in every row of a
  pile, it also offers `group(<column>)`, to draw one segment for each row. Rows
  in different `facet()` panels or `play()` frames are in different piles.
- **A sentence with both `bin` and `bounds` is refused.** After `bin`, a
  transform such as `mean` measures each bin by reducing its rows to one value.
  `bounds` reduces nothing: it draws each row's own low and high. Before, `line *
  bin * bounds(lower, upper) + x(score)` drew every row's pair at its bin's
  center, on an axis titled "Count". The message offers `line * bounds(...)` for
  each row's span, and `line * bin * range` for the span within each bin.
- **`stack` and `dodge` are refused with `density`, `smooth` and
  `smooth_band`.** Each computes a group's curve at points along that group's
  own range, and the groups' points do not line up. Before, `area * density *
  stack + x(life) + color(era)` drew the same overlap as without `stack`, and
  `bar * smooth * stack` the same plot as without `stack`. The message offers
  partly transparent fills with `style(opacity = 0.5)`, or a panel for each
  group with `| facet()`.
- **A dot plot refuses a summary or a running count.** `point * bin * stack`
  piles one dot for each row of a bin. A summary after `bin`, such as `mean`,
  measures each bin instead, so `point * bin * mean * stack` piled one bin's
  mean GDP as 31307 dots. `point * mean * stack` was already refused for this. A
  running count counts every earlier row again in each later bin: `point * bin *
  cumulative * stack + color(era)` drew one era's dots and left out the other
  era's. Each message offers the dot plot, `point * bin * stack`, and the same
  sentence without `stack` for one point at each value.
- **In the cube, `dodge`, `stack` and `jitter` are refused.** They arrange marks
  that share a slot, and in the cube a slot is a cell of the floor, which the
  engine does not arrange. Before, `bar * dodge` and `bar * stack` drew the
  plain bars and `point * jitter` the plain points. The message offers `|
  facet()` or `play()` for each group, and for a bar a statistic such as `bar *
  mean`.
- **In the cube, bars that share a cell of the floor are refused.** Bars there
  are solids, so two in one cell are drawn inside one another and only the
  taller shows. `bar + x(food) + y(nutrient) + z(amount) + color(method)`, on a
  table with several cooking methods for each food and nutrient, showed one
  method in each cell. A `box` or an `interval` split into groups is refused the
  same way. The message offers a statistic, `| facet()` or `play()`.
- **In the cube, a statistic on a `point` or a `text` is refused.** `point *
  mean + x(continent) + y(era) + z(life)` drew every row, and with a number on
  both `x` and `y` it drew an empty cube. `point * bin + x(life) + space()` put
  the count on two axes. The message points to `bar`, which summarizes each cell
  of the floor, or to the flat plot.
- **In the cube, `path * density` with a `z()` is refused.** The contours are of
  `x` against `y`, so `z` named a column nothing read, and the cube was empty.
- **On a map or a globe, a `point` or `text` whose transform computes a measure,
  such as `count`, is refused.** There `x` and `y` are longitude and latitude,
  so `point * count + x(lon) + map()` drew each count as a latitude. The message
  offers the flat plot, and `path * density` for where most rows are on the map.
- **A `zone` with a transform on a map gets its own refusal.** `zone * bin +
  x(lon) + y(lat) + map()` was told to add a `group()`, which would not make it
  draw. It is now refused as valid grammar that gog does not draw: a bin of
  longitude and latitude is not a rectangle once the map is projected.
- **`pattern` on a `bar` or a `box` in the cube is refused.** Before, the legend
  showed the textures and every solid was plain. The projection shrinks each
  face differently, so one hatch would look denser on some faces. The message
  offers `color()`.
- **On a globe, `pattern`, `border_color`, `border_size` and `gap` on a `bar`
  are refused.** A bar there is a spike, a line with no fill and no slot, so
  each of them changed nothing. The message offers `color()`.
- **In `nest()`, a `play()` that belongs to one layer only is refused.** A
  `text` names the regions a `bar` packs, so the layers have to play the same
  frames. Before, the names of one frame's rows were drawn in other rows'
  regions. Written before the marks, `play()` belongs to every layer, and the
  plot draws.
- **Under `partition`, a column of text on `color`, `pattern` or `opacity` must
  be one of the levels.** The partition draws one region for each node of the
  hierarchy, and a node keeps only its level and its size, not the table's other
  columns. Before, `zone * partition(group) + color(item)` filled every region
  one color. The message offers `partition(group, item)`, or `color(group)`.
- **A `group()` on the column that already places the marks on an axis prints a
  note.** `bar * mean + x(continent) + group(continent)` makes each continent
  one group, the slot it already was, so the split changes nothing.
- **`proportion` on a `bar` in `nest()` prints a note.** A packing already sizes
  each region by its share, so the regions are the same with or without it.
- **`jitter` on a point placed by `bin` or `density` is refused.** Such a point
  has a number on both axes, its value and the count or density, so there is no
  category slot to spread it in. Before, `point * bin * jitter + x(life)` drew
  the points unmoved and said nothing.

### Fixed

- **`order()` sorts only the axis whose column it names.** When both `x` and `y`
  hold categories, the other axis keeps its own order. Under `count` it was
  sorted by how many rows each of its categories had: `zone * count + x(month) +
  y(category) + color(count) + order(category, desc = TRUE)` reversed the
  categories and also put the months in order of their counts.
- **The Combinations grid marks `play` on `edge` as not drawn.** An `edge` is
  drawn with `layout`, and gog already refuses `play` under `layout`, as valid
  grammar it does not draw yet, and points to `| facet()` instead. But `gog-cli
  --rules` listed the pair as drawn, so the grid marked it ✅. It now marks it ◌,
  not drawn.
- **`group` on a `surface` draws one sheet for each group.** Before, a table
  holding two sheets over the same crossings drew as one sheet, even with
  `group()`. At each crossing the later row replaced the earlier one, and gog
  said nothing. See *Changed* for the same table without `group()`.
- **`facet()` and `play()` no longer reorder a categorical axis.** An axis whose
  column the split does not name took its order from the first panel or frame:
  in `zone + x(exporter) + y(importer) + play(exporter)`, the `y` axis began
  with the countries that China, the first exporter, exports to. The axis now
  has the order it has without the split. When the column has a declared order,
  or the plot has `order()`, that order still decides.
- **On `map()`, a `path` that crosses the 180th meridian is cut there.** On a
  world map, 180°E at the right and 180°W at the left are one meridian. A storm
  track from 175°E to 175°W was drawn as a stroke across the whole map. It now
  ends at 180°E and continues from 180°W, at the latitude where it crosses. A
  table whose longitudes run from 0 to 360 is cut at 0° and 360° instead.
- **On `map()`, an axis that no column is bound to spans the whole world.** A
  plot with only `rule + y(lat)` had no longitudes to measure, so the panel had
  almost no width. Its longitude now spans 180°W to 180°E, with the world's
  meridians, and `rule + x(lon)` alone spans the world's latitudes.
- **A single pile refuses a negative group, as a row of piles does.** In a
  single stacked column or a pie, such as `bar * stack + y(amount) +
  color(kind)`, a negative group in a pile of positive ones was drawn inside the
  groups below it, and gog said nothing. A plot with one pile at each `x` was
  already refused for this, and a single pile is now refused the same way.
- **A bar is at least one pixel thick.** On a continuous axis without `bin`, a
  bar's slot is the smallest distance between two neighboring values. `bar +
  x(gdp) + y(life)` drew 142 bars 0.00 pixels thick, so the panel looked empty
  and gog said nothing. A bar thinner than one pixel is now drawn one pixel
  thick, at its value. In `polar()` a bar is a wedge, and keeps its own width.
- **The grid in Combinations' *Transforms and transforms* section no longer
  shows `deviation * proportion` as composing.** Every mark refused it ("cannot
  take a share of a span"), but the grid read its own list of the transforms
  that leave a low and a high, and that list left out `deviation`. Pairs covered
  by three new refusals in *Changed* (`bin` with `bounds`, `stack` or `dodge`
  with `density`, `smooth` or `smooth_band`, and `jitter` on a point placed by
  `bin` or `density`) are now marked as refused as well. The grid also has a new
  symbol, ∅, for the 19 pairs that compose but that no mark takes together, such
  as `range` and `stack`.
- **With `flow`, `layout` or `cluster`, a refused second transform no longer
  suggests a fix that fails.** Before, `text * flow * dodge` asked for
  `color()`, and `point * layout * stack` for `bin`, and either sentence was
  still refused with it added.
- **The refusal of `cumulative` with `flow` or `layout` describes the sentence
  you wrote.** The refusal described a `stack(share = TRUE)` the sentence did
  not have, and suggested `text * flow * cumulative * stack`, which is refused
  too. Under `layout` it also suggested a flat plot whose sentence still had
  `layout`.
- **A running total has a value at every position, for every group.** Where a
  group has no rows, its total is the total so far, or 0 before its first row.
  Before, `bar * bin * sum * cumulative * stack + color(era)` started 2007's bar
  in the last bin at 0, because 1957 had no countries there, so that pile showed
  2007's total alone. Lines split by `color()` now run across the whole axis: in
  `step * count * cumulative(share = TRUE) + color(species)`, each species stays
  at 1 after its longest petal and is at 0 before its shortest.
- **The engine no longer crashes on `bar * count + x(<category>) + space()`.**
  The refusal offered a sentence with one more `count` in it, checked that
  sentence, and offered another, until the engine crashed. The sentence is now
  refused once, for its missing `y()`.
- **In the cube, `interval * deviation` draws the mean and one standard
  deviation around it.** It drew each cell's range instead, the lowest value to
  the highest, with no center.
- **In the cube, `style(border_color =, border_size =)` draws the border of a
  `bar` or a `box`.** Every face kept its thin edge in its own shade whatever
  was set.
- **A `zone` drawn from a boundary takes its `pattern`.** On a map or a globe,
  `pattern(continent)` drew the legend's textures and filled every country
  solid. `style(pattern = )` was dropped the same way.
- **In the cube, `pattern()` on an `interval` dashes its whiskers.** Only the
  legend showed the dashes before; `style(pattern = )` already worked.
- **A thin segment of a pile is drawn.** A segment shorter than half a pixel was
  left out, but the segments above it kept their places, so the column showed a
  white line where the thin segment should have been. A pile now draws every
  segment that has a value, at its true length. A bar with nothing stacked on it
  is still left out under half a pixel. Two stacked roses in the book gain a few
  thin wedges near the center.
- **A refused brush on a summary gives one instruction, not two.** `bar * count +
  brush(count)` printed two refusals. The first said to brush a column of the
  table, and the second refused every brush on `bar * count`. When no layer of a
  plot can be brushed, the message about the brushed column now states only what
  is wrong with it, and the refusal of the layer says what to do. `bar * mean +
  brush(mean)` is fixed the same way.
- **A summary with no column to read is told to count the rows only when gog can
  draw the result.** The refusal of `line * mean + x(continent) +
  color(continent)`, which has no `y()`, suggested `line * count`. gog refused
  that sentence too, because each line then held one point. Each suggestion is
  now checked before it is offered. `bar * bin * mean + x(<category>)` is no
  longer told to drop `mean`: that would leave a `bin` over a category, which
  gog refuses. When the layer is a `text`, the suggestion also says to print
  each count with `label(count)`. When a split such as `color(continent)` leaves
  each line one position, the message says so and offers `point * mean`, since
  adding `y()` alone would still draw nothing.
- **The refusal of a `box` with no `y()` quotes the sentence you wrote.** The
  message read "`box * box` needs `y()`", because a box adds its own summary,
  which you do not write. It now reads "`box` needs `y()`". On `box *
  proportion`, a second refusal about `box * box * proportion` is gone, and the
  box's own refusal of `proportion` remains.
- **In Julia, a table given to `save_json()`, `save_svg()`, `save_gif()` or
  `render_svg()` is refused in gog's words.** It raised Julia's own
  `MethodError`. R, Python and JavaScript already said "this is not a plot", and
  Julia now says the same.

## 0.6.0 (2026-10-12)

One change breaks code written for 0.5.2: an arrangement's type is
`Arrangement` in Python, Julia and JavaScript, and `Page` is gone. In R the
class is `gog_arrangement`, where it was `gog_page`. The sentences you write do
not change. See *Changed*.

### Added

- **New transform: `cumulative`, the running total.** It adds each position's
  value to the ones before it, along the axis: `line * cumulative + x(year) +
  y(sales)` draws the sales so far. It adds up what the layer measures, the
  column on `y` or a transform's measurement before it, so `step * bin *
  cumulative + x(life)` is the cumulative frequency curve and `bar * count *
  cumulative` a running count. When `color` or `group` splits the rows, each
  group adds up its own total. `cumulative(share = TRUE)` ends every group's
  total at 1, so `step * count * cumulative(share = TRUE) + x(life)` draws the
  empirical cumulative distribution function (ECDF), with a rise at each
  distinct value. The total is a column named `cumulative`, so
  `label(cumulative)` prints it, while `label(count)` still prints each bin's
  own count. Each refusal names the sentence to write instead. The marks that do
  not draw one value per position refuse it (`interval`, `ribbon`, `box`,
  `zone`, `path`, `rule`, `edge`, `surface`). So do `density`, `smooth`,
  `partition` and the pair transforms, which give a low and a high value, such
  as `range`: their values do not add up. Beside `proportion` or `stack(share =
  TRUE)`, the message suggests `cumulative(share = TRUE)`. `order()` on the
  category axis that the total is added along is refused too, and the message
  asks you to declare the order in the table. A total is added along one axis,
  so it is drawn flat and in `polar()`. `space()`, `map()`, `globe()` and
  `network()` have no one axis to add along, and `nest()` would pack the totals
  again, so all five refuse it, each naming the same sentence drawn flat.

- **Labels on dodged bars.** `text` takes `dodge`, so
  `bar * mean * dodge + x(continent) + y(life) + color(era) + text * mean * dodge + group(era) + label(life)`
  prints each era's mean on its own bar, on vertical bars, on horizontal bars or
  in `polar()`.
  `group` on `text` splits the labels without coloring them, as it does on `bar`
  and `point`, and it needs `dodge` or a statistic to act on. Before, both
  `text * dodge` and `group` on `text` were refused. A dodged `text` layer with
  nothing to split it is refused, as a dodged bar is.

- **New argument: `decimals`, the number of decimal places in a label.**
  `label(life, decimals = 1)` prints a mean of 70.72848 as 70.7. Every label gets
  exactly that many places, so 77 prints as 77.0, and `decimals = 0` rounds 2.3
  to 2. It matters most for a number gog computes, such as the mean in
  `text * mean`, because your table never holds it. Only `label` draws it today.
  An axis, a legend and a `play` strip each choose how to write their numbers,
  so there it is refused as not drawn yet. On `shape`, `pattern` and `group`,
  which print no numbers, there is nothing to round, so it is refused. gog reads
  a categorical column as names, not numbers, so `decimals` on a categorical
  column is refused.

- **New argument: `short`, a large number written short in a label.**
  `label(population, short = TRUE)` prints 3811953827 as 3.81B, with K for
  thousands, M for millions, B for billions (a thousand millions) and T for
  trillions (a million millions). It keeps three significant digits, and
  `decimals` sets the number of decimal places instead:
  `label(population, short = TRUE, decimals = 1)` prints 3.8B. A label without it
  prints the number in full, as before. Only `label` draws it. An axis, a
  legend and a `play` strip choose their own way of writing numbers, so `short`
  is refused there, as `decimals` is. `shape`, `pattern`, `group` and a
  categorical column have no number to write short.

- **Count labels, and points sized by their count.** The number that a counting
  transform or `proportion` writes is a column you can name on another channel.
  `bar * count + x(continent) + text * count + label(count)` prints the count on
  each bar, `point * count + size(count)` sizes each point by its count, and
  `opacity(count)` shows each bar's count by how faint it is. The same works for
  `bin`, `proportion` and `density`, on the channels of `point`, `bar`, `line`,
  `step` and `text` that take a continuous column, each with its legend. On a
  `text` layer derived by `count`, each row is one bar, so `label()` takes only a
  column those rows hold: `count`, the category, or the column given to the
  layer's `color`.
  `label(country)` is refused there, because each of those rows is a whole
  continent.

- **Each ring of a sunburst can have its own color.**
  `zone * partition(group, item, detail) + x(amount) + color(depth) + polar()`
  gives each ring its own color. Its legend has one swatch for each ring,
  numbered 1, 2 and 3 from the center, rather than a ramp, because each ring is
  one color. `label(depth)` on a `text` layer derived by `partition` prints
  that number on each node. Before, both were refused as not in the data.

- **A cluster tree can be colored by its distance.**
  `path * cluster(amount, over = nutrient) + x(food) + color(distance)` colors
  each straight segment of the tree by the distance at its middle, with a legend.
  The horizontal line at a join takes that join's distance. Before, it was
  refused.

- **Labels on a summary, and on horizontal bars.** `text` now takes `sum`,
  `mean`, `median`, `max`, `min` and `quantile`, so `bar * mean + x(continent) +
  y(life) + text * mean + label(life)` prints each continent's mean life
  expectancy on its bar. `label()` can take the column the summary reads, the
  category, or the column given to the layer's `color`. Before, the sentence was
  refused with "no label to draw". A `text` layer that counts or summarizes now
  takes its direction from the axis that holds the category, as a bar does, so
  `bar * count + y(continent) + text * count + label(count)` labels horizontal
  bars. Before, that sentence was refused. `text * smooth` and `text * range`
  are still refused, now for their own reasons: a fitted curve is drawn at
  points the fit computes, which hold no value of your table, and a range is two
  numbers where a label prints one. For a range, the message points to `text *
  max` and `text * min`.

- **`text` maps `size` and `opacity`, and draws in the cube.** `size()` on a
  `text` layer draws each label at a font size from 8 to 24 pixels, and
  `opacity()` sets how faint each label is, as both do on `point`. Their legends
  show the letter "a" at three sizes or opacities. With `z()`, each label is
  drawn at its row's place in the cube, and a nearer label is drawn over a
  farther one. `repel` moves the labels apart there too, so a network laid out in
  a cube with `network(turn = , tilt = )` can name its nodes. Before, all of
  these were refused as valid grammar that was not drawn.

- **A limit stated on the axis of a density curve stops the curve there.** A
  density curve continues past the smallest and largest values until it is
  nearly zero. On a column that cannot go below zero, such as income, it used to
  reach negative values. `x(gdp, limits = c(0, NA))` now starts the curve at 0
  and corrects the estimate there: the part of each row's kernel that would fall
  below zero is mirrored back above it. An upper limit works the same way, on a
  curve and on a violin. Every limit you write on that axis is used, including
  one that only narrows the view, so such a curve now looks different near its
  limits. A range shared by composed plots is not. A density over two
  columns is still cut at a limit.

- **New setting: `style(gap = )`, the share of a bar's or a box's slot left
  empty**, from 0 (the bars touch) to just under 1. On dodged bars it is a share
  of each bar's part of the slot, and the space between categories does not
  change. Dodged bars now leave a fifth of their part empty by default, so two
  bars that differ only in `pattern` no longer merge into one block. Plain bars,
  histograms and boxes draw as before unless you set it. `interval` and a violin
  (`ribbon * density`) refuse it: an interval takes no width from its slot, and
  a violin's width is set by `density(reach = )`.

- **New arrangement setting: `theme(gap = )`, the space between an
  arrangement's plots, in pixels** (20 unless set). Written on the outermost
  arrangement, it also sets the gaps inside each nested arrangement that sets
  none. A single plot refuses it. A plot whose
  shared axis is drawn by its neighbor now keeps no empty margin for that axis,
  so the histogram beside a scatter sits nearly as close to it as the histogram
  above it does.

### Changed

- **`order()` sorts by the column that `count` or `proportion` writes.**
  `bar * count + x(continent) + order(count, desc = TRUE)` puts the continent with
  the most countries first, and `order(proportion, desc = TRUE)` does the same
  after `bar * proportion`. In 0.5.2 both were refused as not in the table. With
  `bar * sum * proportion`, `order(proportion)` sorts by the shares. After `count`
  or `proportion`, `order()` with another column of numbers, such as
  `order(gdp)`, is now refused. It drew the bars sorted by their counts and never
  read `gdp`. The message offers `order(count)`, or
  `bar * mean + y(gdp) + order(gdp)` to sort by each continent's mean `gdp`.

- **`group`, `play`, `facet` and `brush` refuse a column that a transform
  writes, and say why.** These four read your table's rows before any transform
  runs, so a column such as `count` does not exist yet for them. In 0.5.2, each of
  the four was told to check the spelling of `count`. All four now say that the
  column is written after the rows are split or selected, and ask for a column of
  your table.

- **A facet with a free axis no longer keeps an empty margin for the shared
  axis.** With `y(population, free = TRUE)`, every panel prints its own numbers.
  The left margin also kept room for a shared axis's numbers, which no panel
  draws. That margin is gone, so the panels are wider. With a free `x`, the
  margin under the last row is gone too, so the panels are taller.

- **One continuous column on `size` and `opacity` draws one legend.**
  `size(population) + opacity(population)` drew two legends, both titled
  Population, with the same three values. It now draws one legend of circles,
  each at the size and the opacity of its value, as `color` and `shape` share one
  legend for a category. On `color` and `size`, a continuous column still gets
  two legends, because a ramp is shown as a strip.

- **After a summary such as `sum` or `mean`, the shares are named
  `proportion`, as after a count.** `bar * sum * proportion + x(continent) +
  y(population)` titled its axis Population, although the axis showed shares from
  0 to 0.6, and `size(proportion)` was refused as not in the data. The axis is
  now titled Proportion. `label(proportion)` prints the shares, and
  `size(proportion)` on `point * sum * proportion` maps them. `y(population)`
  still names the column that `sum` adds up. A heatmap such as `zone * sum *
  proportion + color(n)` titles its legend Proportion in the same way. The bars
  show the shares, while the column that `sum` adds up still holds each sum, so
  `label(population)` prints each continent's population on its bar.

- **One stacked bar can be horizontal.** `bar * sum * stack + x(population) +
  color(continent)` draws one horizontal bar divided by continent, as
  `y(population)` draws one vertical bar. It was refused because `sum` had no
  `y()` to read. With `polar()`, one pile is a pie only when its column is on
  `y`, so the horizontal form is refused there, and the message suggests
  `y(population)` for the pie.

- **Bars on a date axis can be horizontal.** `bar + x(orders) + y(day)` was
  refused because the date became the bar's length. A bar never measures a
  date, so gog now places the bars along the dates, on whichever axis they are
  written, as it does for a category. `box`, `interval` and a summary such as
  `point * mean + x(orders) + y(day)` read a date the same way. With dates on one
  axis and a category on the other, a bar is still refused. The message used to
  tell you to move the date to the other axis. It now asks for a column of
  numbers in place of the category.

- **`limits` and `scale` on `label` or `play` give the correct reason.** Both
  were refused with the reason that the channel "distinguishes categories
  rather than measuring them", which is not true of `label(gold)` or
  `play(year)`. The message now says that `label` prints each value as text, and
  that `play` shows each value as a frame. For `limits`, it suggests filtering
  the table to print fewer labels or show fewer frames.

- **A channel that no mark in the plot takes gets the same advice wherever it is
  written.** Written before the marks, `size(gold) + bar` said only that no mark
  here has a size feature. Written after, it named `point`, the mark that took
  `size`. Both now say that `bar` has no size feature, and name `point` and
  `text`, the marks that take it. For a mark that takes one value for the whole
  layer, both say so and suggest `style()`. Written before the marks, the
  message also says where `style()` goes: `opacity(gold) + line` suggests
  `style(opacity = )` after `line`. The message for a channel that only some
  marks take no longer says a line "has no opacity feature".

- **A count that `proportion` turned into a share is no longer called a
  misspelling.** `point * bin * proportion + x(life) + size(count)` said `count`
  was not in the data and asked you to check its spelling. It now says that
  `proportion` turned each count into a share, so the rows hold `proportion` and
  no `count`. It then suggests `size(proportion)` for the share and dropping
  `proportion` for the counts. `label`, `opacity` and `color` get the same
  message, naming their own channel. A bar's `color` takes only a categorical
  column, so there it suggests `opacity(proportion)`.

- **`point * count` and `point * bin` can be horizontal, as a bar can.**
  `point * count + y(continent)` draws one dot per continent, at its count on
  `x`, and `point * bin * stack + y(life)` is the horizontal dot plot. `point`
  with `count`, `bin`, `proportion` or `density` now takes its direction from
  the axis that holds the column, as `bar` and `text` do. Before, these were
  refused for naming `y`. With a number on `x` and a category on `y`, gog reads
  the layer as horizontal, so `point * bin` and `text * bin` would cut the
  category, and are refused, as `bar * bin` is. For all three, the message now
  suggests keeping the number on `x` and writing `color()` in place of `y()`,
  which draws one histogram for each category.

- **Axis ticks a billion apart read `1B, 2B, 3B`, not `1000M, 2000M, 3000M`.**
  On a linear axis, ticks a billion or more apart now use B, and ticks a
  trillion (10¹²) or more apart use T, the letters a legend and
  `label(x, short = TRUE)` use. Ticks 500 million apart still read `500M, 1000M,
  1500M`, since `0.5B` would need a decimal. A legend, which already wrote B, now
  writes T. A log axis now writes 1T, 10T and 100T where it wrote `10¹²`,
  `10¹³` and `10¹⁴`, and from 10¹⁵ upward it still writes a power, such as
  `10¹⁵`.

- **Plots joined by `|` and `/` are an *arrangement*, not a page.** Every
  message, printed summary and chapter uses the new word, and "page" is kept for
  the web page and for the flat surface a plot is drawn on. Python, Julia and
  JavaScript export the type as `Arrangement` (it was `Page`), and it prints as
  `<gog arrangement: 2 cells, beside>`. R's class is `gog_arrangement` (it was
  `gog_page`). The image's description for a screen reader says "An arrangement
  of 2 plots". The sentences you write do not change.

- **Two composed plots may read one column on different scales.** An
  arrangement still gives two plots one scale for a column they both name on
  one axis. It now does so only when both read the column the same way: the
  same `scale`, `base` and `limits`.
  A histogram of `gdp` above a scatter of `gdp` on a log scale used to be
  refused, as were different `limits`. Now each plot keeps its own scale and
  draws its own axis. gog does not write the scale into an axis label, so name
  each axis with `x_label()`.

- **On the axis where `bin`, `count`, `density` or `proportion` puts its
  result, `y()` takes only the name the transform gives that axis.** The name is
  `count` for `bin` and `count`, `proportion` for `proportion`, and `density`
  for `density`. You can also leave `y()` out. Before this change, a name the
  table did not hold became the axis label: `y(countries)` labeled the counts
  "Countries", a misspelled `y(cuont)` labeled them "Cuont", and
  `bar * bin + y(density)` labeled counts as a density. Each is now refused, and
  the message says what to write instead. Write the transform's name, which
  still takes settings such as `limits`, or leave `y()` out. To label the axis
  yourself, use `y_label()`, as in `y_label("Countries")`. Horizontal bars
  follow the same rule, with `x()` and `x_label()`. On `stack(share = TRUE)`,
  which fills each pile to one, the name stays the transform's own, such as
  `count`, though the axis is labeled "Share".

- **A `text` layer derived by `partition`, `flow` or `layout` may leave out
  `label()`.** It then shows the `name` of each node or slot, the column those
  transforms write, as `label(name)` does. Before, it was refused for having no
  `label()`.

- **The refusal for a statistic with no column to read names the statistic.**
  `bar * mean + x(continent)` was refused with "`bar` needs `y()`". The message
  now says that `mean` averages the column named in `y()`, and offers
  `bar * count` to count the rows instead. The refusals for `sum`, `median`,
  `smooth` and the other statistics that read a column now name their statistic
  too.

- **A brush with no `at` is refused on a polar plot, in the cube and on a globe.**
  There a drag cannot select: a polar plot bends its axes, and in the cube or on
  a globe the drag turns the view. Such a brush showed a count of zero that no
  reader could change. Name the bound in the sentence, `brush(gdp, at = ...)`.
  A flow drawn in polar still takes a brush with no `at`, because a click on a
  slot selects it.

- **`bar` and `point` accept `group` when the layer has a statistic or `dodge`,
  and `bar` also accepts it with `stack`.** Before, `bar` and `point` refused
  `group` in every case. `bar * mean * dodge + group(era)` draws the same bars as
  `color(era)`, in one color and with no legend. With `stack`, the segments of
  each bar share one color, so a thin line in the panel's background color
  separates them, as it separates a histogram's bars. `point * mean + group(era)`
  draws one point for each era in each slot. With none of these, as in
  `bar + group(era)`, `group` is refused, because each row is already its own bar
  or point and splitting the rows changes nothing. The message offers `dodge`
  first, then a statistic, then `color`. `dodge` alone is enough when the table
  has one row for each bar. On a scatterplot, which has no category axis for
  `dodge`, the message offers `color` or `shape`.

- **A stacked `area` split by `group` alone draws a thin line between its
  regions.** `area * stack + group(channel)` used to draw every region in one
  color with nothing between them, so the stack looked like one filled shape.
  The line is in the panel's background color, like the line between the
  segments of a stacked bar, and no setting removes it. A stack split by `color`
  or `pattern` draws as before.

- **A `bar` that draws one row per bar can be brushed, side by side or not.**
  The brush dims the bars outside its bound, and every bar keeps its width and
  its place. Before, a brush on any bar was refused. A bar with a statistic,
  such as `bar * count` or `bar * mean`, still refuses a brush, because each bar
  stands for many rows. On a stacked bar, a brush on the measure, or a `brush()`
  that names no column, is refused, because `stack` turns the measure into a
  running total. A brush on the category or on the column that splits the bars
  draws. The refusal for a brush on a line now lists `bar` and a flow's
  `ribbon * flow` among the layers that draw a selection.

- **When an R install fails because of Rust, the message gives only the fixes
  for that cause.** When the Rust found is too old, when there is none, or when
  the build fails, the message names the cause and its fix, and then how to use
  an engine built elsewhere, with `GOG_CLI_PATH`. It no longer adds the list of
  five places searched and the general fixes, which suggested installing Rust to
  someone who had it. That list is still printed when there was nothing to build
  from.

- **In Julia, the package says when the engine it found is from another
  version.** `GrammarOfGraphics` can find a `gog-cli` that is not its own
  version: one on `PATH`, an old build, or the previous release's engine in a
  copy of the package made before a release. It then says so once per session,
  names both versions, and says how to choose the right engine. An engine named
  by `GOG_CLI_PATH` is not checked.

- **In JavaScript, the package says when the engine it found is from another
  version.** npm installs the engine as a separate package. So a package built
  with `npm pack` from the source code before a release gets the previous
  release's engine. Until now it drew with that engine and printed nothing. An
  old build or a `gog-cli` on `PATH` can also be from another version. The package now prints a note
  naming both versions, once per session, as Julia does. An installed release
  always gets its own version's engine, and an engine named by `GOG_CLI_PATH` is
  not checked.

- **In Python, the note about a table built inside the `data()` call starts with
  `gog:`.**
  It is now printed to stderr, where gog's other notes go. It was a
  `UserWarning`, which Python prints after a file name and a line number.
  Python's warning filters no longer hide it. Name the table, as in
  `data(df, name="sales")`, and the note is not printed.

- **An R install from source compiles six fewer Rust libraries.** The engine no
  longer builds readers for JPEG, WebP and GIF images embedded in an SVG, and
  gog never embeds one. A GIF written by `save_gif()` is the same as before,
  byte for byte.

- **A set color is refused where a transform already colors the plot.** A
  heatmap (`zone * bin`, `zone * density`, `zone * count`) and a contour
  (`path * density`) color by their count, density or level with no `color()`
  written. That color is a mapping, so `style(color = )` on that layer is now
  refused, as it is beside `color(continent)`. Before, a heatmap drew every cell
  in the set color with a legend that still showed the counts, and a contour
  ignored the setting. To change those colors, use `palette()`.

- **A name a transform writes means the transform's column, even when your table
  has a column of that name.** `bar * count + y(count)` over a table with its own
  `count` column was refused. It now draws the number of rows in each bar and
  prints a message that your column was not read. The message gives
  `bar * sum + y(count)` to add up your column instead. When your table also has
  a column of that name, `color(count)` on a heatmap, `size(degree)`,
  `label(name)` and `y(depth)`, which already drew the transform's column, now
  print the same kind of message. When a sentence uses that name on two or more
  channels, as in `y(count) + size(count)`, one message lists them all. A
  sentence that also reads your column of that name on another
  channel, such as `x(count)` beside `y(count)`, is refused.

- **A continuous column of your table is refused on `color`, `size` and
  `opacity` after a transform replaces the rows.** After
  `point * count + x(continent)` there is one row for each continent, and those
  rows hold no `gdp`. Before, `point * count + x(continent) + size(gdp)` drew
  every point at one size, with no message, but still drew a legend for `gdp`.
  Before, too, `line * mean + x(continent) + y(life) + color(year)` drew an empty
  plot with a legend for `year`. The transforms that
  replace the rows this way are `bin`, `count`, `proportion`, `density`, `sum`,
  `mean`, `median`, `max`, `min`, `quantile`, `smooth`, `smooth_band`, `range`,
  `confidence` and `deviation`. When the transform groups your rows, as `count`
  and `mean` do, the message describes a new table to make in the host language.
  That table has one row for each group, holding what the transform measured and
  a summary of your column. The message also says which axis takes the measured
  value. Six transforms get different advice: `density`, `smooth`,
  `smooth_band`, `range`, `confidence` and `deviation`. For them, the message says
  to draw your own rows in a layer of their own. A categorical column, as in `color(continent)`, still
  splits the rows into groups. The column a statistic reads can still be named
  on another channel: `point * mean + x(continent) + y(life) + size(life)` sizes
  each point by its continent's mean `life`.

- **A column a transform writes, named on a channel that does not draw it, is
  refused for the right reason.** Such a sentence was refused with "not in the
  data. Check the spelling", although the name was spelled correctly. A bar's
  color needs a categorical column, so `bar * count + color(count)` is now
  refused for that reason. When the channel accepts the column but gog does not
  draw it there yet, such as `color(name)` on a sunburst, the message says so.
  This applies to `count`, `proportion`, `density`, `level`, `name`, `depth`,
  `degree`, `distance` and `center`. Naming a node's `degree` or `name` on an
  `edge`, or a flow's `name` on a `ribbon`, is refused with a message that those
  rows have none.

- **`y(distance)` names a cluster tree's distance axis.** Before, it was refused.
  A sentence with `y(distance)` now draws the same tree as one without it, and the
  axis takes its settings, as in `y(distance, limits = c(0, 60))`. On a tree drawn
  sideways, with the leaves on `y`, the distance axis is `x(distance)`.

### Fixed

- **A bar split by `color`, with only a categorical position, is refused, not
  drawn as an empty panel.** `bar * stack + y(continent) + color(continent)`,
  with no `x` and no `count`, read `continent` as the length of one stacked bar,
  found no number to add up, and drew a legend over an empty panel. The same
  happened with `dodge` or no transform in place of `stack`. A categorical
  column cannot be added up, so it is now read as the bars' position, and the
  message asks for the missing measure. When a `bar`, `point` or `text` has a
  categorical position and no measure, the message also names the sentence that
  counts the rows instead, such as `bar * count * stack`, if that sentence
  draws.

- **A line that would draw nothing is refused, not drawn as an empty panel.**
  `line`, `area`, `step`, `path` and `ribbon` need at least two positions in each
  series, counted after any transform. When every series has one and no other
  layer draws, the plot is refused, whichever of `color`, `group`, `pattern`,
  `facet` or `play` split the rows. `line * mean + x(continent) + y(life) +
  color(continent)` is one example: each continent holds one mean. When only some
  series have one position, the others are drawn, and a message names the series
  left out. Nothing is said when a `point` or `text` layer with the same
  positions and transforms, such as `point * mean`, already draws them. An `area`
  whose groups each hold one row no longer gets a message that its regions
  overlap.

- **A label at the end of an axis is now drawn in full, not hidden at the
  panel's edge.** The axis is widened just enough to hold the label's letters,
  so `bar * mean + y(continent) + x(life) + text * mean + label(life, decimals =
  1) + style(nudge = "right")` prints Oceania's whole 80.7, and a scatter of
  European countries labeled by name prints "Bosnia and Herzegovina" in full. An
  end stated with `limits`, a bar's baseline and a category axis stay where they
  are.

- **A `path` is no longer colored by a column just because it is named
  `level`.** Only a contour (`path * density`) colors itself by the level it
  writes. A `path` with no transform, over a table with a continuous `level`
  column, was drawn in a range of colors with no `color()` written and no legend.

- **`color(degree)` on a network draws its legend.** The nodes were colored by
  their degree with no legend beside them.

- **With `GOG_STRICT=0`, a layer that both maps and sets a color keeps the
  mapping.** `line`, `area`, `step`, `ribbon`, `interval`, `box`, `text`, `rule`
  and `zone` drew the set color with a legend for the mapping beside it, while
  `point`, `bar` and `path` kept the mapping. Every mark now keeps it, so the
  legend matches the picture.

- **Two brushed plots of one table now dim the same rows.** When two plots in an
  arrangement read one table and brushed different columns, or one column at
  different bounds, the count of selected rows included only the rows inside
  every bound. But each plot dimmed by its own bound alone, so neither picture
  matched the count or the other picture. Each brushed plot now dims a row that
  falls outside any of the bounds the sentences state, so both pictures match
  the count. A plot of the same table with no `brush` still dims nothing.

- **Composed plots with the same `limits`, one end left open, now share one
  scale.** When two plots in an arrangement both stated `limits = c(0, NA)` for
  one column, the arrangement drew one axis for both, but each plot fitted its
  own upper end. So when the two plots' largest values differed, one plot's
  marks did not match the numbers on the axis. Both plots now keep the stated
  end, and the arrangement fits the other end to the rows of both.

- **Two layers that compute different kinds of number on one axis are
  refused.** `data(gapminder_2007) + bar * bin + line * density + x(life)` drew
  the density curve, less than a pixel tall, on the histogram's "Count" axis, and
  said nothing. A count, a share and a density estimate are different kinds of
  number, so one axis no longer holds two of them. The message says to draw each
  layer in a plot of its own, one below the other with `/`. Two layers that
  compute the same kind, such as two counts, still share the axis. The book's
  chapter on one variable now shows the histogram and the curve drawn that way.

- **A refused `cluster(over = )` no longer stops the engine when drawn anyway.**
  `cluster` refuses an `over` that names a column of numbers, or a column the
  table does not have. Drawn anyway with `GOG_STRICT=0`, the engine crashed
  instead of drawing. It now prints the refusal as a warning and draws the
  layer without a tree.

- **The refusal for an unknown `theme(grid = )` value ends its list with "or".**
  In all four packages it read `is one of "both", "x", "y", "none".`, and it now
  ends `"y" or "none".`

- **`bin` followed by a statistic checks the column the statistic reads.**
  `bar * bin * mean` with a misspelled column on `y`, or with no `y` at all,
  drew an empty panel and said nothing. Both are now refused, the first as a
  column that is not in the table, the second as a statistic with no column to
  read, which names the statistic.

- **In R, a table named again with `data()` is sent to the engine once.** You
  write `data()` before each mark drawn from a second table, so one sentence can
  name a table several times. R sent the whole table again each time. Python,
  Julia and JavaScript already sent it once.

- **A density curve above a scatter no longer widens the scatter's axis.** A
  density curve continues past the smallest and largest values until it is
  nearly zero. In an arrangement that shares the axis with a scatter, those ends
  set the shared axis: in `(... + line * density + x(gdp)) / (... + point +
  x(gdp) + y(life))` the scatter's `gdp` axis ran from about −12K to 62K. The
  shared axis now covers the values in the rows of both plots, not the curve's
  tails, and the curve is drawn only from the smallest to the largest value in
  its rows. A density drawn alone, or in an arrangement of densities only, draws
  as before.

- **A `rule` at one longitude on a map is drawn along its meridian.** Under
  `map(preserve = "area")`, the default, every meridian but the one at 0 degrees
  is a curve, and the map's gridlines were already drawn as curves. The rule was
  a straight vertical line, so it met its meridian only at the equator. Under
  `preserve = "angle"` meridians are straight, and the rule draws as before.

- **A played 3-D plot draws a layer without `play` once, not in every frame.**
  A flat played plot has done this since 0.4.0. In `space()`, a layer that does
  not move, such as the route under a moving dot, was copied into every frame.
  The book's plot of two gliders climbing one thermal is now 69 KB instead of
  828 KB, and each of its 17 frames looks exactly as before.

- **A channel written with no column is refused, in all four packages.** In R,
  `y(limits = c(0, 60))` sent an empty column name. Under `bar * count` it drew
  the counts, and the plot's description for screen readers ended "y is" with
  nothing after it. On other plots, the refusal asked you to check the spelling
  of a column whose name was empty. Python, Julia and JavaScript raised an error
  from the language itself, which did not say what to write. Now every package
  says to name the column first. Where a transform writes the measure, the name
  is the transform's own, such as `count`: `y(count, limits = c(0, 60))`.

- **The thin line between touching shapes takes the panel's background color.**
  A histogram's bars, the cells of a treemap and the parts of a stack split by
  `group` alone are separated by a thin line in the panel's background color,
  so it looks like a gap. Under `theme(background = )` the line stayed the
  default light gray, so on a white panel the gaps showed as gray lines. It now
  has the color the theme sets. A background of `"none"` keeps the light gray.

## 0.5.2 (2026-10-05)

### Changed

- **A line breaks at a missing value.** A `line`, `area` or `step` drawn from a
  table with a missing `y`, or a `path` with a missing `x` or `y`, used to join
  the rows on either side of the gap with a straight segment. It now stops
  before the gap and starts again after it, as most plotting tools do. A layer
  with a transform, such as `line * mean`, draws from the rows that remain.

- **A sunburst's names turn, and are drawn smaller when necessary, to fit their
  sectors.** A name too wide for its sector now runs along the sector's radius
  or along its arc. If it still does not fit, it is drawn smaller. Before, it
  stood upright across its neighbors. A name that fits stays upright at full
  size, and `style(angle = 0)` keeps every name upright and at full size, as
  before.

- **A treemap's names are drawn smaller to fit their regions, as a sunburst's
  are.** A name that does not fit is drawn smaller instead of being left out,
  so every region is named. A message now appears only when a share is too
  small to have a region at all. The refusals of `repel` and `style(nudge = )`
  in a treemap now say that a name is drawn smaller. Before, they said names go
  missing and advised a smaller `style(size = )`.

### Fixed

- **In Python, Julia and JavaScript, a flow keeps the rows of a value left out
  of `ordered()`.** The rows holding a value not in the list given to
  `ordered()` used to vanish from the diagram with no message. Such a value now
  gets a slot after the listed values, as it already did on an axis or in a
  legend.

- **A sector that fills the whole circle has no line from its rim to its
  center.** With a border set, a sunburst's center or a pie of one category
  drew that line. It is now drawn as one circle, or as two circles when it is a
  ring.

- **A sunburst's center is drawn in gray, not in a palette color.** With a level
  above the colored one, as in `partition(whole, group, item) + color(group)`,
  where `whole` holds one value, the center took the palette's first color. No
  legend row named that color, and each group took the palette color after its
  usual one. The center is now drawn in gray, and the groups keep the colors
  the legend shows.

- **The name of the node at a sunburst's center sits at the center.** It used
  to sit below the center, halfway to the rim.

- **A `GOG_CLI_PATH` that names no file, or names a folder, is refused.** All
  four packages, and R's install, used to ignore it and use another engine with
  no message, so a mistyped path drew with an engine nobody chose. The message
  names the path, and in the four packages it gives the command that unsets
  it.

- **In JavaScript, a message about finding the engine no longer starts with an
  extra phrase.** Since 0.4.0 it started with "gog: could not run the engine —",
  and only then explained. It now gives the explanation alone, as the other
  three packages always did.

- **A `zone` with a rectangle wholly outside the slots of a categorical axis is
  refused.** On such an axis, the numbers in the pair of `bounds()` placed on
  it are slot positions. So a pair meant for the other axis drew the zone far
  outside the panel, with no message. For example: life expectancies in
  `bounds(start = lo, end = hi)`, with twelve countries on `y`. When `lower` and
  `upper` are not given, the message suggests them: `bounds(lo, hi)`.

## 0.5.1 (2026-10-04)

### Fixed

- **The R package needs less memory to install.** On Linux it builds its
  engine from source, and the build compiled two parts at a time. On a machine
  with little memory, such as some Posit Cloud projects, that took more memory
  than the machine had. The operating system stopped the compiler, and the
  install failed with a message about the network connection. The build now
  compiles one part at a time, and the largest part alone needs about a quarter
  less memory. If the operating system still stops the compiler, the message
  says the machine most likely did not have enough memory. It also gives the R
  code that downloads the engine already built, from the release. An install
  from that download takes the browser engine beside it as well, so nothing has
  to be compiled. Python, Julia and JavaScript are unchanged, and every plot's
  picture is the same as in 0.5.0.

- **On Linux, the R package's 3-D plots turn and its brushes move.** Before
  0.5.1 the install compiled the browser engine that does both, and compiling
  it needs a Rust that can build for WebAssembly. A Linux distribution's own
  Rust usually cannot, so every plot that turns or has a brush was drawn as a
  still picture. The R source package now carries the browser engine already
  built, from the release, and the install uses it instead of compiling one.

- **An argument given the wrong kind of value is refused in every binding.**
  `order(life, desc = "yes")` drew smallest first in R and largest first in
  Python and JavaScript, and Julia refused it with its own `TypeError`. All four
  now refuse it: `desc` takes only true or false. These are refused as well: a
  table's `name` that is not a string, in `data()` and `query()`, and a `text`
  argument to `gog_table()` that does not name columns. So is a name in `at`
  for a column of numbers, as in `brush(gdp, at = "low")`, which selected
  nothing; that column takes a range. In Julia, `order(desc = )`,
  `facet(wrap = )`, `data(name = )`, `query(name = )`, `save_svg()`'s path,
  `save_gif(scale = )` and `svg_block(id = )` answered a value of the wrong
  kind with Julia's own `TypeError` or `MethodError`. Each now says what it
  takes.

- **`gog_table()` refuses a `text` column the table does not have**, and lists
  the table's columns. A misspelled name used to be ignored, so the column it
  was meant to name was read as numbers.

- **The refusals say the same thing in every binding.** Each message shows code
  in its own binding's language. Apart from that code, the messages differed
  for `limits`, `free`, `density(reach = )`, `palette()`, `theme()`, `query()`,
  the `style()` settings `caps`, `center`, `nudge`, `arrow` and `reach`, and a
  value given to `render_svg()`, `save_svg()` or `save_gif()` that is not a
  plot. Each message now gives the most complete of the four explanations, in
  all four bindings. When `style()` refuses a value, its example is now one
  that setting takes, such as `style(shape = "square")`. Python, JavaScript and
  Julia gave `style(shape = "tomato")`, a color.

- **`repel` on the names of a shared or a layered flow is refused.**
  `text * flow(exporter, importer, shared = TRUE) * repel` was accepted, and
  drew the same picture as without `repel`. So did a layered flow. These names
  are never moved, because each name's position is the only thing that shows
  which place it belongs to. So the message points to a wider plot or to the
  chord diagram for the shared flow, and to a taller plot for the layered one.
  On a flow with stages, `repel` still moves names that overlap.

- **A brushed plot with nothing selected now shows how many rows it has.** The
  count on the line under the plot read `0 of 0 selected`, as if the table had
  no rows. It now reads, for example, `0 of 142 selected`.

- **In Jupyter, a Julia plot prints each note once.** IJulia asks a plot for its
  SVG and its HTML form, so every note the engine wrote was printed twice under
  the cell. Now only the HTML form prints them. Both forms are still saved in
  the notebook.

### Changed

- **In Python and Julia, `facet(wrap = 2.0)` means `wrap = 2`**, as it already
  did in R and JavaScript. Both refused it before.

- **In Julia, `theme(preset = "minimal")` means `theme("minimal")`**, as in the
  other three bindings. It was refused with Julia's own `MethodError`.

## 0.5.0 (2026-10-03)

### Added

- **Two columns that name one set of places draw the arc diagram and the
  chord diagram.** `flow(exporter, importer, shared = TRUE)` gives each place
  one slot, whichever column names it, as long as everything it sends and
  receives, and lays every slot on one axis. Each slot is in two parts with no
  line between them: first the ends where the place is named in the first
  column, then, shaded, the ends where it is named in the second, so a
  country's exports and its imports are told apart where the bands meet it.
  Naming the two columns the other way round shades the other part. Flat, each
  band arches from one place to another: the arc diagram. With `polar()`, the
  amounts go around the circle, the slots make one ring, and each band curves
  toward the center: the chord diagram. Neither axis carries numbers, since
  every amount stands twice on the axis, so the panel is white and has no frame
  unless `theme()` says otherwise, and a `text * flow(...)` layer writes the
  place names where the numbers would stand, turned when they do not fit side
  by side. A shared flow joins two columns, and a third is refused. A
  flow with stages in `polar()` is still refused, and its message now points to
  `shared = TRUE`; it used to call that picture the chord diagram, which it is
  not.

- **A list of links draws the Sankey diagram.** `flow(source, target, layered
  = TRUE)` reads each row as an amount moving from one place to another and
  puts each place in the first layer after every place that sends to it, so a
  band can skip a layer and a flow can stop before the last layer. Each layer
  is sorted by where its places' partners are, the places of a layer stand a
  gap apart, and each name stands beside its slot. Neither axis has numbers,
  and the panel is white with no frame unless `theme()` says otherwise.
  `brush(name, at = ...)` and a click on a slot keep the place's own links, one
  step each way. Links that form a cycle are refused with the cycle named, and
  so are `layered = TRUE` beside `shared = TRUE`, a third column, and
  `polar()`.

- **A flow can be brushed, and a click on a slot selects it.**
  `brush(sex, at = "Female")` on a flow keeps the bands that pass through
  `Female` at full strength and dims the rest. No band is cut, because each
  band holds one place at every stage. At the brushed stage, the slots that are
  not selected dim as well, and the slots at other stages stay as they are.
  `brush(name, at = "China")` brushes the flow's own `name`, which selects a
  place wherever a band meets it: at either end on a shared flow, so China's
  exports and imports both stay, and at whichever stage it stands on a flow
  with stages. In the browser, a click on a slot selects it, on the plane and
  on a chord diagram's ring alike; a second click, or a click away from every
  slot, clears it; and a bare `brush` makes the first click a brush on `name`.
  A drag selects nothing on a flow. `show rows` lists the columns named in
  `flow()` beside the mapped ones, so each selected row shows its place in each
  of them: on a chord diagram, its exporter and its importer. Any other column is refused unless it is a
  stage, a column of a shared flow, or a column given to the bands' `color` or
  `pattern`, with the ways to brush instead. Brushing a flow was refused.

- **A flow's bands take their color from any categorical column.** A stage
  colors each band by its place there, as before. Any other categorical column,
  as in `ribbon * flow(class, sex) + color(survived)`, now splits each band
  into one part for each of its values, side by side, the way a categorical
  color splits a line, and the slots do not change. It was refused. `pattern()`
  splits the same way, and a continuous column is still refused, as it is on
  every `ribbon`.

- **`theme(legend = )` puts a plot's legends on the side it names.** The sides
  are `"right"` (the default), `"left"`, `"top"` and `"bottom"`. Above or below
  the panel, a legend's entries are placed side by side, on more than one line
  if needed, so the panel gets shorter instead of narrower. A continuous
  color's legend is drawn horizontally there. On any side, a legend that does
  not fit is left out, and gog prints a message. On a page, gog refuses the
  setting and asks for it on each plot, which keeps its own legends.
  `theme(legend = FALSE)` is refused too, and the message says to write
  `legend = FALSE` on the channel instead. A channel's `legend =` given
  anything but true or false now names `theme(legend = )`.

- **`style(angle = )` turns text.** On a `text` layer, `style(angle = 90)`
  turns every label by that many degrees, counterclockwise from horizontal, so a
  long name fits a tall, narrow place such as a flow's slot. Each label turns
  around its own position, and its halo turns with it. `repel`, and the check
  in `nest` that a name fits its rectangle, both measure the turned label. gog
  refuses `angle` on any other mark.

- **A flow can run from top to bottom.** Bind the count to `x` instead of `y`,
  as in `x(n)`, and the stages run down the page, the first at the top, with the
  count along the bottom. A category on `x` is still refused, and so is a count
  bound to both axes.

- **`axis = FALSE` leaves a position's axis out.** Written on `x`, `y` or `z`,
  as in `x(lon, axis = FALSE)`, it removes that axis's tick marks, numbers and
  name, and the panel takes their room. The scale does not change, and the
  gridlines and the panel's lines stay until `theme(grid = "none")` and
  `theme(frame = "none")` remove them. It works on flat plots, maps, polar
  plots and the cube. gog refuses it on any other channel, in a globe, nest or
  network, and beside an `x_label()` for the same axis. On a page, an axis
  shared by several plots is left out of all of them.

### Changed

- **A flow's slots are wider**, about twice as wide as before, so the name a
  `text * flow` layer writes fits inside its slot instead of spilling across
  the bands. Every flow diagram draws a little differently.

- **A flow's slots are white with a thin black line around them by
  default.** They were filled with the bands' own blue, solid, with no line
  between one slot and the next, so a flow needed
  `style(color = "white", border_color = "black")` on its `zone` layer to be
  read. That is now what `zone * flow(...)` draws on its own, beside a color
  legend as well. `style()` still sets the fill, the line's color
  and width, the opacity and the pattern, and `border_size = 0` removes the
  line.

- **`bin(width = )` puts one bin edge at zero.** Five-year bins of life
  expectancy run 35 to 40, 40 to 45, and so on, instead of starting at the
  smallest value. The largest value always gets a bin of its own, so a column of
  whole numbers binned one unit wide no longer draws its 35 beside its 33. In
  every histogram, a value exactly on the edge between two bins is counted in
  the bin that starts there. `bin(30)` and the default `bin` still run from the
  smallest value to the largest, and stated `limits` still set where the bins
  start. The Bar chapter explains the rule and how it differs from ggplot2.

- **`bin(width = )` is refused on a date or time axis.** A plain number does not
  say its unit, and gog measures time in seconds, so `bin(width = 7)` on a column
  of dates drew bins seven seconds wide: an empty panel, with no message. gog now
  refuses it and asks for the number of bins instead, such as `bin(30)`.

- **A setting that takes true or false says so in words, in every language.**
  Given anything else, `legend =`, `stack(share = )`, `free =` and the other
  settings of this kind were refused with `TRUE or FALSE` in R and
  `True or False` in Python. All four bindings now write "true or false", as
  Julia and JavaScript did, so the message is the same in every language
  outside its code. In Julia, `partition(cross = )` given anything else
  stopped with Julia's own type error and no direction, and it now says what
  the setting means, as the other three bindings do.

### Fixed

- **Every plot has its buttons, even without the browser engine.** The four
  buttons under every plot (the two magnifiers, the frame button and the
  camera) do not use the browser engine, but a plot got them only where the
  browser engine was installed. So the R package, built from source with a
  Rust that cannot build for WebAssembly, drew every plot without them, flat
  plots included. That Rust is most often the Rust a Linux distribution
  provides. On a web page that could not load the browser engine, every plot
  that needs it had no buttons either. Now every plot has its buttons, and
  without the browser engine a plot that turns or has a brush is drawn as a
  still picture.

- **A tile plot refuses cells whose rows would hide one another.** A plain
  `zone` over categorical positions draws one opaque rectangle for each row, so
  rows sharing a cell were drawn on top of each other and the cell showed only
  the last one, with no message. gog now refuses it when those rows differ in a
  mapped color, opacity or pattern, says how many rows would be hidden, and
  names `zone * mean` for a number. Rows that agree, and rows in different
  panels, draw as before.

- **`style(pattern = )` on a flow's slots draws its hatch.** It was accepted and
  the slots drew plain, as a flow's bands did before 0.4.0.

- **A `flow`, `partition` or `cluster` layer that names no column reads the
  first one written.** That is the rule every other layer follows, and gog
  already checked these layers by it, but drew them without it. So
  `ribbon * flow(a, b) + y(n) + zone * flow(a, b)` drew slots that counted rows
  while the bands summed `n`, `zone * partition(g) + x(v) + text * partition(g)`
  wrote every name at zero, and a second `path * cluster(...)` after one that
  named `x(leaf)` drew nothing. Each now reads the column the first layer
  named. A sentence that writes the column once, before the marks, draws as
  before.

- **A `zone` refuses a number beside a category instead of dropping it.**
  `zone + x(year) + y(country)` with a numeric `year` drew each row as bands
  across the whole panel, and `year` placed nothing. gog now refuses it and
  names three sentences that give the zone sides: `zone * bin * mean` to cut the
  number into ranges, the number stored as categories, or the position left out
  for a highlight across the panel.

- **A measured `zone` colored by a number is pointed to `mean`.**
  `zone * bin + color(life)` is refused, because the cut already colors each
  cell by its count. The message used to suggest a facet on `life`, which is
  refused in turn. It now names `zone * bin * mean + color(life)`, and
  `zone * mean` after `count`. A category on `color` is still offered a facet.

- **A plain `zone` checks the scale written on its positions.**
  `x(year, scale = "category")` on a numeric column is refused on every mark, but
  on a `zone` with no transform it was accepted and ignored. It is refused there
  too now, as are the other position options that do not fit their column.

- **A page written without its parentheses is told to add them.** Julia groups
  `|` together with `+`, so a page joined by `|` with no parentheses was refused
  as if the second plot's mark had been added to the page. R, Python and Julia
  did the same when only the first plot of a `/` page had parentheses. Both
  refusals now say that the second plot held only its table, and that each plot
  goes inside its own parentheses. The refusal of a `/` page with no parentheses
  at all says that `/` *groups* before `+`, the word the book uses. A refusal
  names a mark with its transforms as it was written, `bar * count`, or
  `layer(bar, count)` in JavaScript, instead of `layer()`, which R, Python and
  Julia do not have. The Operators chapter has a new section on where
  parentheses go on a page, and each language's chapter gives that language's
  order.

- **`limits` on a map frames the box it states.** `x(lon, limits = c(-12, 40)) +
  y(lat, limits = c(34, 60)) + map()` drew an empty panel with its degree labels
  piled on one spot, because the limits were read as projected units rather than
  degrees. The stated box is now projected like the data, so the panel covers it
  and is labeled in degrees across it. As before, the rows outside the box are
  removed, and gog says how many.

- **Facet strips stay on their panels, and long names fit.** A panel that keeps a
  fixed shape, such as a map, is centered in its cell, and the strip naming it
  stayed at the top of the plot, far above it. The strip now moves with its
  panel. Names too long for their strips are written at one smaller size, and a
  name still too long at the smallest size is shortened with "…", which gog
  reports. A map's degree labels are thinned when they would run together, as on
  any other axis.

- **A plot of shares keeps its own axis on a page.** Plots composed on a page
  share an axis when they name the same column. A plot with
  `stack(share = TRUE)` or `proportion` turns that column into shares, from 0 to
  1, but it was drawn on the axis of the plot beside it. Beside a plot of counts
  reaching 885, its bars were too short to draw. It now draws an axis of its
  own. The Bar chapter draws `dodge`, `stack` and `stack(share = TRUE)` side by
  side and says which question each answers.

- **A y axis's name at the axis's far end stays just above its panel.** With
  `theme(axis_label = "end")`, the y name stayed at the top of the plot, above
  empty space, when `theme(ratio = )` or a map's shape made the panel shorter
  and centered it. The name now moves down with the panel, as the title does.

## 0.4.1 (2026-10-01)

### Fixed

- **The R package installs on Linux with the Rust that Ubuntu 22.04 and 24.04
  provide.** On Linux, `install.packages()` builds the engine from source with
  the machine's Rust. 0.4.0 needed Rust 1.89, so with Rust 1.75 the build stopped
  at once: `lock file version 4 requires -Znext-lockfile-bump`. The engine now
  builds with Rust 1.75 or newer, and `DESCRIPTION` says so. Plots and GIFs are
  byte for byte the same as 0.4.0's.

- **An R install that cannot build the engine says why.** When every Rust it
  finds is too old, it stops before building, lists each one with its version,
  names the version it needs, and gives the rustup command. When the build itself
  fails, it points at cargo's output rather than at a staging step that had
  worked. An old Rust first on `PATH` no longer hides a current one in
  `~/.cargo/bin`, where rustup puts it: the install now builds with the newer.

- **An R install no longer fails after the engine is built because rustup could
  not add a target**, offline or with a system-wide rustup the user cannot write
  to. The engine that turns 3-D plots in a browser is then left out, and plots
  draw still, as was intended.

## 0.4.0 (2026-09-30)

### Added

- **`save_svg(plot, path)`, in all four languages.** It draws the plot and writes
  the SVG to a file whose name ends in `.svg`, byte for byte as `render_svg()`
  returns it, so the same plot gives the same file in R, Python, Julia and
  JavaScript, and it returns the path. R had no way to write the file but
  `cat()`, and the other three spelled the job three ways. A path with another
  ending is refused, and a plot gog refuses leaves a file already at the path
  unchanged.

- **The beeswarm, `point * dodge`.** Over a category, `dodge` now moves each
  point across its slot only as far as it must to clear the points beside it, so
  no two touch and the swarm's outline shows each group's distribution. Values
  never move along the measure axis. A `color` split gives each group its part of
  the slot first, as it does for bars. When a slot is too crowded, the points
  that do not fit are drawn against its edge, never in the next category, and gog
  says how many. `point * dodge` used to be refused.

- **Colors by name.** `palette(c(Asia = "tomato", Europe = "steelblue"))` gives
  each category the color written beside its name, so a category keeps its
  color whatever order the rows arrive in. Python passes a dict, JavaScript an
  object, and Julia pairs. A name that is not a category, a drawn category left
  without a name, a name given twice, and names on a numeric column are
  refused; a misspelled name is answered with the category it was probably
  meant to be.

- **Leaving a legend out.** `legend = FALSE` on `color`, `size`, `shape`,
  `pattern` or `opacity`, as in `color(continent, legend = FALSE)`, keeps the
  channel mapped and leaves its legend out, and the plot takes the room. It is
  for a plot that already names the categories, on an axis or beside the marks.
  On a position, `group`, `label` or `play`, which draw no legend, it is
  refused. When `color` and `shape` share one legend, turning `color`'s off keeps
  the shapes and draws them in gray.

- **A halo for `text`.** `style(border_color =, border_size =)` now draws on
  `text` as well: a band of color under each label's letters, so a name drawn
  over lines, contours or dense points stays readable. Either setting works
  alone. The color defaults to the panel's background and the width to 3; over
  a transparent panel, name the color. A border on `text` used to be refused.

- **`smooth_band`, the band around a `smooth` line.** It is `smooth`'s pair
  transform, as `confidence` is `mean`'s: at each point of the LOESS curve it
  gives the confidence band of the fit, a low and a high, with the fit as its
  center. `ribbon * smooth_band + line * smooth` draws the trend with its band.
  The level is 0.95 unless you name another, as in `smooth_band(0.99)`. It
  needs five rows in each group, where `smooth` needs three: with fewer, the
  curve passes through every row and nothing is left to measure the band from.

### Changed

- **Messages no longer write R's syntax.** About a dozen refusals, which every
  binding prints, wrote R: `stack(share = TRUE)`, `limits = c(0, 24)` and `NA`,
  `as.Date()`, `as.numeric()`, `factor(year)`, `palette(c("white", "navy"))`,
  `legend = FALSE`. They now say it in words: a `stack` "with its `share` set
  to true", "write 5 to 20, or leave one end missing", "store the column as
  dates", "the colors themselves, such as "white" and "navy"". The settings
  table in each mark's chapter lists `caps` and `center` as "true or false",
  where it printed R's `TRUE` and `FALSE`. The refusal of a `surface` with no
  complete cell, which named `expand.grid()`, now says what a grid is: every
  `x` value paired with every `y` value.

- **In JavaScript, a Promise handed to `data()` is refused with its `await`.**
  `gog_table()` is asynchronous in JavaScript alone, so
  `data(gog_table("medals"))` without `await` is the commonest way to hand
  `data()` a Promise, and it was refused later, for the first column the plot
  could not find, with advice to check a spelling that was right. It is now
  refused at `data()`, which says to write `const df = await gog_table("medals")`.

- **JavaScript's refusal of an atom handed to `beside()` or `below()` reads as
  the other three bindings' refusal of `page + atom`.** It says the atom
  belongs to a plot and the call arranges plots, and to write the atom into the
  plot it describes before composing, with that plot shown.

- **`plot | facet(g) + title("…")` draws in R and Python.** In both, `+` binds
  before `|`, so an atom written after the facet reached the facet first, and it
  was refused with a message saying to write it before the facet, where Julia
  and JavaScript drew it. It now joins the plot, and the sentence draws exactly
  what the atom written before the facet draws, in all four.

- **A `surface` takes `quantile`.** `surface * bin * quantile(0.9)` draws a
  sheet of each cell's 90th percentile, as `sum`, `mean`, `median`, `max` and
  `min` already drew theirs and as a 3-D `bar` and a `zone` take `quantile`. It
  was refused without a reason.

- **A stroke colored by a number is drawn in runs of one color.** A `path`,
  `line` or `step` whose `color` maps a measure was drawn one segment at a
  time, so a stretch where the color did not change was a row of overlapping
  pieces: a darker bead at every vertex under a partial `opacity`, and a faint
  seam at full. Each stretch of one color is now one stroke, the way a stroke
  of one color always was, and a contour plot, whose rings each take one
  level's color, is about a seventh of its size. Where the color changes at
  every vertex, the stroke is drawn as before.

- **A played plot draws a layer that stands still once.** A layer without
  `play`, such as a map's borders under moving points, was copied into every
  moment of the animation. It is now drawn once, under the moments or over
  them as it was written, and a globe played over 53 weeks drops from 2.8 MB
  to 0.8 MB; the picture is the same at every moment. A still layer written
  between two played ones stays in every moment. The note on a played
  globe's hidden rows counts such a layer's rows once, where it counted them
  once for each moment.

- **A crowded `repel` is said once per layer, and names its panels.** Split
  into panels, a plot said it once per panel with nothing to tell the lines
  apart, and a played plot once per moment. The one line now names each
  crowded panel with its count, `Asia` (2 of 33) and so on, and a played plot
  counts its most crowded moment.

- **Four messages that pointed the wrong way point at a spelling that draws.**
  The note for rows dropped over a missing value says they are left out of
  every layer drawn from that table, and how to keep them in another layer;
  it had compared the drop with other plotting tools, some of which drop per
  layer. `line * density + y(life)` with no `x` is pointed at `x(life)`, where
  it was told to drop `y(life)` and was then refused for having no `x`. A
  border on a `flow`'s bands is pointed at the strata, `zone * flow(<a>, <b>) +
  style(border_color = )`, where it was told to layer a `line`, which `flow`
  refuses. And `facet(continent, country)` is refused toward the crossing,
  `| facet(continent) / facet(country)`, in all four bindings: R failed with its
  own "object not found", Python and JavaScript read the second column as a
  count, and Julia raised a `MethodError`, as it did for `facet(:g, 3)`, which
  now names the `wrap` keyword.

- **A cube darkens the edges its numbers are written along.** Of the twelve
  edges drawn around a cube, three are darker. They were the three that meet at
  the cube's back corner, which carry no numbers at any ordinary angle. They are
  now the three edges its axes are numbered along, so each darker edge has a
  scale beside it.

- **An axis that would show only two ticks shows more.** gog picks a round
  step for about five ticks, and on some ranges only two of them fell inside
  the axis: orders from 13 to 34 were ticked at 20 and 30 alone. Such an axis
  now takes the next finer round step, so it reads 15, 20, 25, 30 and 35. An
  axis that already shows three ticks or more is drawn as before, and a
  `tick_count` you state keeps its own rule.

- **A size asked for on a composed plot is pixels.** A page whose plots all
  stated a height was stretched to fill 600 pixels, so two plots that asked for
  230 and 200 pixels were drawn at 310 and 270. A page with no size of its own
  is now exactly as big as its plots ask, plus 20 pixels between each plot and
  the next. A height written into one of two plots side by side is the height of
  both, where it was dropped. gog now counts the space between plots when it
  checks that a page can hold them: two 300 pixel plots on a page stated at 600
  pixels were drawn at 290, and are now refused. It also refuses a page stated at
  a size its plots do not add up to, two plots side by side that ask for
  different heights, and a page that leaves no room for a plot that asks for no
  size.

- **A refusal of something the engine does not draw says so in one wording, and
  promises nothing.** Every such refusal now says that the sentence is valid
  grammar but this engine does not draw it, where some said "yet", "for now",
  "so far" or "wait for the feature", and others did not say which kind of
  refusal they were at all.

- **Every channel takes every channel parameter, and gog refuses the ones that
  mean nothing there.** `speed` off `play`, `tick_count` off `x`, `y` and `z`,
  and `scale`, `base` and `limits` on a channel that tells categories apart
  (`shape`, `pattern`, `group`, `label`, `play`) met the language's own error
  (R's "unused argument", Python's `TypeError`). Each now reaches gog's refusal,
  which says where the parameter belongs, in the same words in all four
  packages.

- **`save()` is retired for `save_svg()`.** In JavaScript and Julia
  `save(plot, path)`, and in Python `plot.save(path)`, now refuse and name
  `save_svg()`, which writes the same drawing and says in its name that the file
  is an SVG. Nothing is written, so a file already at the path is left as it was.

- **JavaScript reads every `Date` on the local clock**, as the other three
  bindings read a date-time's own clock. `new Date(2024, 0, 1, 12)` is 12:00 on
  the axis in every time zone; it drew the UTC clock, 03:00 in Seoul. A column
  whose values all fell on midnight UTC was read as calendar days, so in New
  York a column of 19:00 readings, each a UTC midnight, drew a day late. Every
  `Date` is now read as the local clock shows it, and a column counts as dates
  when every value is midnight in local time. `new Date("2024-01-01")`, which
  JavaScript sets to midnight UTC, draws at that moment on the local clock: the
  evening before west of UTC, and the morning of that day east of it. Write
  `new Date(2024, 0, 1)` or `new Date("2024-01-01T00:00")` for a day.

- **In Python, `map` called as the builtin names the shadowing.** After
  `from gog import *`, `map(str, values)` failed with Python's own error about
  the number of arguments. gog now answers it as it answers `sum([1, 2])`: `map`
  is gog's projected coordinate space here, and the message says how to reach
  Python's builtin. Both messages list all six names the import shadows, where
  they listed five.

- **`order()` ranks a category by its whole statistic.** When a channel split a
  category's bar, `order()` ranked the category by its first piece, so under
  `bar * sum + color(era)` each continent was ranked by its first era's
  subtotal. It now ranks by the layer's statistic over all of the category's
  rows: the total for `sum`, the mean of every row for `mean`, and for rows drawn
  as they are, their sum.

- **A `rule` in a cube takes one position, as on a flat plot.** `z` now counts
  as a rule's position: `rule + z(altitude)` is refused as a horizontal plane at
  each altitude, where it was told it had no position, and
  `rule + x(east) + z(altitude)` is refused for naming two positions, where it
  was read as a plane at each `east` with `altitude` unread. The refusal for a
  plane names the axis that places it and the two axes it spans, and the refusal
  for a `zone` in a cube gives the same reason.

- **`free` on a channel that is not a position is refused by gog.** `color()`,
  `size()`, `opacity()`, `shape()`, `pattern()`, `group()`, `label()` and
  `play()` now take `free` and pass it on, so writing it there meets gog's
  refusal, which says to write it on `x`, `y` or `z`, instead of the language's
  own error, such as R's "unused argument" or Python's `TypeError`. Every
  refusal about `free` now names it without R's spelling, `free = TRUE`, since
  all four packages print the same message.

- **Plots on one page that read one table count each row once.** On a web page,
  the count under a composed figure added every brushed plot's rows, so two plots
  of one table read `66 of 284 selected`, `show rows` listed each row twice, and
  the second plot's values sat under the first plot's column names. Each row
  is now counted once, and only if the bounds of every plot reading it select
  it. The table's header names every column the plots use.

- **A brush reaches a zone or an interval placed by `bounds`.** `zone *
  bounds` and `interval * bounds` refused a brush, saying `bounds` summarizes
  many rows. Each draws one shape per row, so a brush now dims the zones and
  whiskers whose rows fall outside it, as it dims points, and on a web page a
  drag moves it along the axis where the pair is drawn, on either column. The
  refusal for a brushed `line` or `area` now lists `interval * bounds` among the
  layers that draw a selection.

- **A brushed plot in the cube or on the globe reports its selection on a web
  page.** It drew the selection but gave no count and no way to list the rows.
  A line under the plot now gives the count and `show rows`, as under a flat
  brushed plot. The drag still turns the plot, so that line has no `drag:`
  switcher and no `clear`, and pointing at a mark there names no row.

- **The pointer's readout on a brushed plot names only rows the panel drew.**
  On a page of two plots, pointing into the second could name the first plot's
  columns: a panel whose x is `population` read out the row's `gdp`. It could
  also name a row that `limits` had cut, from just inside the panel's edge, and
  a value with no place on a log axis could silence a whole panel. Each plot
  now answers with its own rows and columns, and only for rows inside the
  panel.

- **`clear` is on whenever there is a bound to put back.** On a brushed plot
  in a web page, a click on empty space empties the selection, and a drag
  across the whole panel catches every row. After either one `clear` was
  switched off, though the bound the sentence asked for was gone. It now
  follows the bounds rather than the count.

- **A brushed plot prints no note under it about pointing.** Where the pointer
  cannot name a row (a polar plot, a map, or a layer that moves or summarizes
  its marks), the page showed a line under the plot giving the reason in the
  engine's terms, which readers could not use. Pointing there still names no
  row, and nothing is printed; the selection chapter says why.

- **A drag no longer changes a brushed polar plot's selection.** The page read
  a drag along straight axes while the plot draws `x` as an angle, so a band
  over the right half of the circle selected rows drawn on the left. The
  selection is now the one the sentence names, with its count and `show rows`
  under the plot and no `clear`, as in the cube. Zoomed in, a drag moves the
  picture, as it does on the same plot without a brush.

- **Python's `save()` writes the drawing's bytes on Windows too.** It wrote in
  text mode, which on Windows turns each line break into two bytes. It now
  writes the text as it is, as `save_svg()` does.

- **`gog_table()` reads a blank numeric cell as a missing value in every
  language.** JavaScript read an empty cell as 0, and a cell of spaces too;
  Python and Julia turned the whole column into text, as all three did for a
  cell reading `NA`, and as all three did for a cell of nothing but spaces,
  which R reads as missing, so one file drew two pictures. In a column of
  numbers, a blank cell or `NA` is now missing in all four, as R's `read.csv`
  reads it, and a text column keeps its text.

- **In Python, a polars `Enum` keeps its declared order.** Its categories were
  lost, so the bars fell into row order without a word. They now follow the
  order the `Enum` declares, as a pandas `Categorical` already did.

- **An expression in a channel is refused with direction in R and
  JavaScript.** R read `x(gdp / 1000)` as a column called `gdp/1000` and
  refused it as a misspelling, and JavaScript's `x(col.gdp / 1000)` said "Got
  number". Both now say gog has no computed channels and to compute the column
  first, as Python already did. Julia's `:gdp / 1000` still fails in Julia
  itself, before gog sees it. Python's and JavaScript's advice ended in
  `y(col.ratio)` whichever channel held the expression; it now ends "then
  `col.ratio` where the expression was", since the arithmetic is refused before
  either can see the channel.

- **Julia fetches the browser engine with the package.** A copy installed from
  General drew every plot and turned none: the engine that turns, brushes and
  plays a plot in a notebook, and the two modules that drive it, were in no
  file the package shipped, and a checkout finds the build beside it, so no
  check saw the gap. They now ride in the engine artifact `Pkg.add` fetches,
  beside `gog-cli`, so a released copy turns with the same build it draws with.

- **An invented table name gives way to one you wrote.** In R, Python and
  JavaScript, a table gog had to name for you (piped with `%>%`, or passed
  unnamed) followed by a table you named `data` was refused as two tables with
  one name, while the other order drew. The invented name now moves to the next
  free one, as it already did on a page and in Julia. The `%>%` warning says
  the table is called `data`, or `data2` and on when that name is taken.

- **Julia's README and module help count nine names shared with `Base`.** They
  said ten and told you to import `bin` too. `Base.bin` is not exported, so
  `bin` needs no import; the other nine do, as the Julia chapter already says.

- **Python's `range()` points at `builtins.range` only when the call could be
  Python's own.** `range(0.25, 75)` and `range(high=75)` were told to use
  `builtins.range`, which takes neither a float nor `high=`. They are now told
  that a band's ends are probabilities between 0 and 1. A call of whole numbers
  by position, as in `range(10)`, still gets the builtin's name.

- **The `%>%` warning says what happens to a second piped table.** In R,
  `df %>% data()` warns that the pipe hid the table's name, and it added that
  two tables piped this way collide. They do not: the second is called `data2`
  and the plot draws. The warning now says so.

- **In JavaScript, `data()` takes an array of rows.** An asynchronous database
  driver returns one object per row, and the refusals for `pg` and `mysql2`
  told you to pass those rows as `data(rows)`, which was then refused because a
  table was an object of columns. `data()` now takes an array of row objects,
  so the advice draws; a key a row lacks is a missing value. A `mysql2`
  connection passed to `query()` was told only that its prepared result "has
  no `.all()`"; it now gets the asynchronous-driver refusal, which gives the
  line that awaits the rows for `mysql2` as well as for `pg`.

- **An atom written after `| facet(g)` is told where it went.** In R and
  Python `+` binds before `|`, so `plot | facet(g) + title("t")` added the
  title to the facet, and the refusal said the atoms had no plot to join. It now
  says the atom joined the facet and to write it before: `plot + title("...") |
  facet(g)`. Julia reads `|` as it reads `+`, left to right, and draws the
  sentence, as JavaScript does in either order.

- **A `/` page written without parentheses is told to add them.** `/` binds
  before `+`, so `… + y(b) / data(df) + …` joined `y()` to the next plot. R and
  Python refused it with the advice to facet a plot, and Julia raised a raw
  `MethodError`. The refusal now says `/` places one plot below another, names
  the atom it caught, and shows the plots in parentheses.

- **An atom added to a page is named as it is written.** `(p | q) + color(g)`
  was refused with the example `(plot + title("...")) | other_plot` whatever
  the atom, a mark was called `mark()`, and in JavaScript `beside(p, q,
  color(col.g))` showed `plot(data(df), object, …)`. The refusal now names the
  atom and writes it into the example, as in `(plot + color(...)) |
  other_plot`. A plot added to a page with `+` is told to place it with `|` or
  `/`; in Julia that was a raw `MethodError`.

- **`bounds`, `partition`, `flow` and `layout` on a mark that cannot draw them
  are refused once.** Each already refuses such a mark itself and names the
  marks that draw it. A `path`, `rule`, `text`, `zone` or `surface` refused it a
  second time in its own words, so `surface * bounds` printed two refusals of
  `bounds`, and a `text` was told that `bounds` replaces its rows with one
  summary per key.

- **A `path` is sent to `line` only with a statistic.** `path * flow`, `path *
  layout` and `path * partition` were told "Use `line * <transform>`", and a
  `line` refuses all three; each transform's own refusal, which names the marks
  that draw it, now stands alone, as does the one for `path * bounds`.
  `path * count` is no longer also told to add both axes as a density's
  contours, and a mark with no reading for `layout` in `network()` is refused
  once, not twice.

- **A flow in `polar()` is refused once, in words true of every layer.** The
  refusal said "the bands bent round a rim" for a `zone` and a `text` as well as
  a `ribbon`, once for each layer. It now says "a flow bent round a rim is the
  chord diagram", once for the plot.

- **A transform written twice is told so.** `bar * mean * mean` was offered
  "`bar * mean` or `bar * mean`", as were `count`, `bin` and `density` written
  twice, and `bar * proportion * proportion` was told about
  `stack(share = TRUE)`, which it never wrote. Each now says the transform is
  named twice and to keep one.

- **`line * dodge` is not sent to `stack`.** Its refusal said a connected path
  is offset by accumulating, with `stack`, and `line * stack` is refused as
  well. It now says a line is a thin stroke with no width to subdivide, so
  lines that meet cross rather than cover each other, and that `area * stack`
  piles the groups. `area * dodge` is still pointed at `stack`, which an area
  takes.

- **A channel a mark does not have is refused toward the marks that do.**
  `point + group(country)`, `bar + size(gold)`, `bar + style(size = 3)` and their like
  said to "use a mark that has one" and named none. The refusal now lists them:
  `group` sends a point to `line`, `area`, `step` and the other marks that map it,
  and `style(size = )` sends a bar to the marks that have a width to set. An
  `edge` bound to `x` or `y` is refused by the network alone, which says the
  layout places it, where it was also sent to every flat mark that maps `x`.

- **A column of the wrong type is offered only channels that take it.** The
  offer after a type refusal was the same for every mark: `size(continent)` on a
  `point` suggested `pattern`, which a point refuses, a numeric `pattern` on a
  `bar` suggested `size` and `color`, which a bar refuses, and `bar +
  color(<number>)` suggested nothing. The offer now names the channels that take
  that type on that mark: `color` or `shape` for the point's categories, and
  `opacity` for the bar's numbers.

- **A mark that cannot be brushed is not told to use `group()`.** A brushed
  `line` was told to split it with `group()`, and a grouped line is refused the
  same way. The refusal now names only the marks that draw a selection. Four
  messages also wrote "a" before any mark's name, so they read "a `area`", "a
  `interval`" and "a `edge`"; each now takes "an" where the name needs it.

- **A line faceted by its own `x` is refused once.** `line + x(year) |
  facet(year)` on a number column was refused because every panel holds one
  `year`, and then again because a facet needs a category, with the advice to
  make `year` text. Made text, the first refusal still stood. The first
  refusal now stands alone, for `line`, `step`, `area` and `ribbon`.

- **A played plot is made of frames, in every message.** `save_gif()` on a plot
  with no `play()` said it had "no moments to write", and the note after a GIF
  is written said "wrote 12 moments". Both now say frames, the word every other
  `play()` message and the `save_gif()` help in all four languages use.

- **A network's refusals are said once, and each can be followed.** A network
  drawn as edges, nodes and names printed its self-loop refusal and its
  missing-endpoint note once per layer; each is now said once and names the
  table. The self-loop refusal no longer offers to "carry the fact as a node's
  own column", which a node does not have: it says to remove those rows. A
  `brush` on a network is refused by the network alone, where it was first told
  to add an `x()` or to split an `edge` with `group()`, both refused as well.
  Any message a plot would print twice is now printed once.

- **An `interval` or a `ribbon` in a space that never draws it hears only the
  space.** On `map()`, `globe()` and the other spaces that refuse them, they
  were first told to add a range transform, and `interval * range` was then
  refused by the space. Three globe refusals also use the globe chapter's
  words: a sphere has "no straight side" to write an axis label along, a `z`
  with no spike keeps "the marks drawn on the sphere" rather than "the surface
  marks", and `turn` is a longitude, not a bearing.

- **What a globe hides is said once per table, and names it.** The note that
  rows face away from the view, and the one for spikes below zero, now name the
  layer's table, as in "3192 of 4150 row(s) of `world_borders`". Two tables with
  the same counts printed one line, and a globe split into panels printed one
  line per panel; each table now gets one line, counted over every panel.

- **A log `z` is refused by the cube only in the cube.** "A log `z`-axis is
  not drawn yet" printed in `globe()`, `map()`, `polar()`, `nest()` and
  `network()` as well, first and above each space's own refusal of `z`. It is
  now given only to a plot drawn in the cube.

- **A flat `zone` with `group()` is told every way it gets its sides.** The
  refusal named a category's slot, `bounds`, `bin` and `density`, and left
  out `count`, `proportion`, `partition` and `flow`. It now lists all seven
  transforms that give a zone its sides.

- **Asking for a declared order names every language's way.** The `order()`
  refusal for a plot with no categorical position, and the `play()` note for a
  column with no stated order, said to "set the column's factor levels", R's
  word, in all four languages. Both now say to declare the column's levels in
  the table: a factor in R, `ordered()` in Python, Julia and JavaScript.

- **A bar over two categories is refused toward counts that draw.** `bar +
  x(country) + y(continent)` was told to use `bar * count`, which keeps
  `y(continent)` and is refused as well. The refusal now names counting either
  column, `bar * count + x(country)` or `bar * count + x(continent)`, and
  `bar * count + x(country) + y(continent) + space()`, which stands a bar on
  each pair. `bar * count` over two categories is no longer told there is
  nothing to measure, and its own refusal offers `+ space()`. Inside `space()`
  with no `z`, a `bar`, `box` or `interval` over two categories is asked for
  `z(<column>)`, not told to count. The note that a `space()` plot "is drawn
  flat" is no longer printed beside a refusal, since nothing is drawn.

- **An `edge` or a `layout` outside `network()` is refused once.** Its own
  refusal already names `network()`. A second one was printed beside it and
  offered a fix that was refused as well: `edge + polar()` was also told to
  drop `polar()` and draw the `edge` flat, and `point * layout(from, to) + map()`
  was also told to add `x` and `y`. The same holds in `nest()`, `space()`,
  `map()` and `globe()`.

- **A transform refused on a mark is not followed by "needs `y()`".** `line *
  cluster(...) + x(food)` was refused with the two marks that draw a cluster,
  and then told to add a `y`, which only led to another refusal. The same held
  for `step`, `area`, `point` and `bar`, and for any transform a mark does not
  take.

- **A clustered tile plot's refusals offer only what works.** With one position
  bound, `zone * cluster(over = )` said the leaf axis named ``, a name the table
  does not have; it now says the plot binds `x` but not `y` and that a clustered
  tile plot needs a category on each position. When `over` names neither axis,
  a numeric position is no longer offered as the profile, since naming it is
  refused too.

- **The circular cluster tree's refusal names the tree's horizontal bars**, where
  it said "treads", a word the book does not use.

- **A transform refused on a `zone` or a `surface` is explained by name.** Each
  refusal was one fixed sentence whatever was written: the zone's called
  `bounds` refused, though `zone * bounds` draws, and listed four fewer
  transforms than a zone takes; the surface's explained five of the thirteen
  it refuses. The message now gives the reason for each transform written, and
  its list of what the mark takes is the one the Combinations grid shows.

- **In JavaScript, `save_gif()` reads a leading `~` as the home folder,** as R,
  Python and Julia do; it took the path literally and failed on `~/wave.gif`.

- **`z` on `line`, `step`, `area` and `ribbon` is listed as refused, not as
  unbuilt.** gog refuses these four pairs by rule, but `gog-cli --rules` listed
  them as allowed and not drawn yet, so the Combinations grid marked them ◌. They
  are now `cannot`, drawn `—`. The refusal for `step`, `area` and `ribbon` gives
  each its own direction, where it repeated `line`'s ("A `area`", and `path` as
  "`area` with that sort removed").

- **A title sits over its map, not over the room the map leaves.** A map keeps
  its shape by drawing a smaller panel inside its rectangle, and the title stayed
  at the rectangle's top, as much as 120 px above the map. It now sits just above
  the panel, as the axis names already did, and the same holds for a `ratio` that
  shortens a panel. Over a facet's column strips it stays at the top.

- **On a page, an axis a plot gives up costs it no margin.** In `a / (b | c)`,
  where `c` shares its y axis with `b` and its x axis with `a`, `c` kept a blank
  strip where the y axis it gives up would have been; it now sits where it does
  beside `b` alone. A plot whose x axis a plot below draws no longer keeps room
  for tick labels it does not draw, so such panels are a little wider.

- **A misspelled column on a `zone` that reads its positions is refused.**
  `zone * density`, `zone * bin`, a tally or a partition whose `x` or `y` named
  a column the table does not hold drew an empty panel with no message. It now
  gets the refusal every other mark gives, naming the column. A zone whose sides
  come from `bounds` still takes the other axis from the panel.

- **Filled density bands leave a hole where the density dips.** With
  `zone * density(levels = )`, points spread around a ring filled the middle
  with the ring's own color, so the dip read as the highest band. Each level is
  now filled as one region with its holes, and the lower bands show through, as
  `path * density` draws them. A field with no holes looks the same as before.

- **A computed value outside a stated domain is left out, and said.** On an
  axis a transform computes, `y(count, limits = c(0, 40))` now leaves out a
  count above 40 and says how many values fell outside, as it already did for
  the table's own rows. Such a bar was drawn cut off at the top, as tall as 40,
  and in `polar()` a sunburst's ring past `y(depth, limits = …)` was drawn
  outside the circle. A `line`, `area`, `step`, `ribbon` or `path` that runs
  past a stated end is drawn as before.

- **`bin` cuts on a stated domain.** With `x(v, limits = c(0, 10))`, the bins
  now start at 0 and stop at 10. They started and stopped at the smallest and
  largest values inside the limits. An end left unstated still comes from the
  data. In `polar()`, `x(bearing, limits = c(0, 360))` is now the whole turn: the
  wedges fill it with no gap at the top, and 0 is at the top instead of 16
  degrees round.

- **A step in `polar()` draws its closing jump.** On a categorical angle the
  last value was carried round to the first spoke and stopped there, with no
  jump back to the first category's value. `line`, `area` and `ribbon` already
  closed there.

- **A layer that maps no color is drawn in dark gray beside a color legend.**
  It was drawn in the palette's first color, which the legend gives to the first
  category, so the `smooth` line through points colored by continent read as
  Asia's trend. A plot with no color legend keeps the first color, and a color
  set with `style(color = )` is kept. A texture legend's swatches now take the
  color their marks are drawn in: bars set to firebrick were keyed in blue.

- **Zero is written `0` on an axis counted in thousands or millions.** It read
  `0K` or `0M`, as if zero came in a unit.

- **A cube names every category on its floor.** A category name that met its
  neighbor was dropped, the way crowded numbers are, so the floor of
  `bar * bin(12) + y(continent) + space()` lost "Americas" with no message.
  Names are now moved aside to fit, and a name that still cannot fit is
  reported. Looking straight down (`tilt = 90`), the axis seen end-on no longer
  leaves one stray number behind.

- **A globe's labels are no longer cut at the edge of the sphere.** Labels were
  clipped with everything else a few pixels past the sphere, so a name beside a
  place near the edge lost letters: "Anchorage" read "Anchora". A label may now
  run past the sphere to the edge of its panel.

- **A map's longitude lines follow the projection.** Under the default
  equal-area projection every longitude gridline was drawn straight up from the
  data's southernmost latitude, so it was off by up to 20° elsewhere, and a
  longitude could be labeled outside the panel. Each line is now the curve its
  meridian makes, labeled where it meets the panel's bottom edge.
  `map(preserve = "angle")` draws them straight, as before.

- **Only a flat plot shares its axes on a page.** A map, a globe, a cube or a
  disc places its positions in its own space, but a page lined it up with any
  plot naming the same column: an equal-area map stacked over a Mercator one was
  drawn to the Mercator's longitudes, and two cubes side by side labeled a floor
  range neither had alone. Such a plot now keeps its own axes.

- **A flow's count axis is ticked the same way whatever stages it names.**
  `flow(class, survived)` labeled its count axis 500 / 1000 / 1500 and left out
  0 and 2000, while `flow(class, sex, survived)` over the same total labeled
  0K / 1K / 2K. Every flow's count axis is now ticked over its whole range, as a
  partition's is.

- **A histogram's end bars are drawn whole.** Its axis was fitted to the bin
  centers with a small margin, which below eleven bins is less than half a bin,
  so the panel cut into the first and last bars: a quarter of each at six bins,
  40% at three. The axis now reaches the bins' outer edges, on linear, log and
  calendar axes alike.

- **A legend takes the opacity its marks were set to.** With
  `style(opacity = 1)` or `style(opacity = 0.3)`, the marks changed and their
  key stayed at its default, so a horizon chart's darkest key read paler than its
  band. The color, shape and pattern keys now use the layer's set opacity.

- **Legend numbers drop their trailing zeros.** A count key read
  38.00 / 22.00 / 6.00 and a year key 2007.0 / 1979.5 / 1952.0; they read
  38 / 22 / 6 and 2007 / 1979.5 / 1952. Numbers below 1 keep three significant
  digits, where two decimals printed a share of 0.004 as 0.00.

- **Nodes sized by their `degree` draw a key.** A layout makes the `degree`
  column, so the table does not hold it, and `point * layout(from, to) +
  size(degree)` sized its nodes with no legend to read them by. The key now
  reads the frame the nodes were drawn from, and so does an `opacity` key.

- **A line is told it zigzags only when it does.** Every `line` of more than
  five rows with no `group` or `color` was told its points would be joined in x
  order, so each single series heard it, and so did each panel of
  `facet(country)`. The note is now said only when several rows share one `x`
  in a panel at one moment, as it is for `area` and `step`, and never above a
  refusal.

- **A `nest()` plot refuses a summed layer beside a plain one.** In
  `bar * sum + color(continent) + text + label(continent) + nest()`, the text
  packed its own rows over the summed regions, and most names landed in another
  continent's region. Each layer packs its own rows, so gog now refuses the
  sentence and says to sum the table in the host language first, so both layers
  pack one row per region.

- **`order()` with no column is refused, by name.** `order(desc = TRUE)` alone
  sent an empty column in R and raised a language error in the other three. It
  now says it names no column, and gives the two that work: the category column
  itself, as in `order(continent, desc = TRUE)`, sorts the axis from Z to A, and
  a column of values sorts the categories by value.

- **A `nest()` plot refuses the settings of an axis.** A packing has no axes,
  so `theme(grid =)`, `theme(tick_angle =)`, `theme(axis_label =)`,
  `theme(frame =)`, a position's `tick_count`, and `limits` on the measure under
  a summary such as `bar * sum` changed nothing and were accepted anyway. Each
  is now refused, as `x_label()` already was.

- **A channel written for the whole plot that every mark replaces is refused.**
  In `size(population) + point + size(life)`, the points take their own
  `size(life)`, so `size(population)` reached no mark and the plot drew as
  though it had never been written. The message names each mark's own column.

- **A `data()` at the end of a sentence is refused.** It has no mark after it
  to read its table, and the plot drew as though it had never been written.
  The message names the table and says to write a mark after it, or remove it.

- **Every panel, moment and selection reads one scale.** `size`, `opacity`, a
  numeric `color`, and the order of the `shape` and `pattern` categories were
  fitted again for each facet panel, each moment of a `play` sequence, and each
  pass of a selection. In `size(population) | facet(continent)`, Australia was
  drawn as large as China; a played bubble chart drew each year's most populous
  country at the largest size; and a panel without the first `pattern` category
  gave its texture to the second. Each is now fitted once, over every row the
  layer draws, and that is the scale its legend decodes.

- **Folded facets on a page keep their width.** Two plots folded with
  `facet(g, wrap = 2)` and stacked on a shared column were each squeezed into
  the width of one column, with the rest of the cell left empty. Each now keeps
  its own width, and the shared column still gives them one scale.

- **A y axis's name stays beside its panel on a page.** In `(a | b) / c`, where
  `c` shares a column with `b`, the page moves `c`'s panel to run under `b`, and
  the name of `c`'s y axis stayed at the left edge, 450px from its panel. It now
  moves with the panel. Plots stacked in one column keep their names in one
  column, as before.

- **Plots stacked with a map keep their y names beside their panels.** A map
  takes its panel's shape from its projection, so its panel sits inside its
  cell, and the plots stacked with it line up on it. Their y names stayed at the
  cell's edge, up to 250px from their panels, while the map's own sat beside it,
  so two stacked maps wrote `Lat` in two places. The names now move in with the
  panels, still in one column.

- **A legend too wide for its plot is left out, and said.** A plot narrower
  than its legend drew its panel at a negative width, with no message: a scatter
  colored by continent at `theme(width = 150)`, or a thin marginal plot given a
  `color`. A legend that would leave the panel narrower than itself is now left
  out with a note, as a legend too tall already was, and the panel takes its
  room.

- **A `size` or `opacity` legend under a summary reads the summaries.** In
  `point * mean + x(continent) + y(life) + size(life)`, each dot is sized by its
  continent's mean, but the legend ran over every country's value, so Africa's
  mean of 54.8 read as 39.6. The legend now decodes the means.

- **A pattern key beside another color column is drawn in neutral ink.** With
  `color(sex)` and `pattern(survived)`, the "Survived" key was drawn in the
  first sex's color, as if the two were related. It is now drawn in the neutral
  ink the shape key uses. When `color` maps the same column, the key keeps each
  category's hue.

- **An empty label under `repel` draws nothing.** A label of `""` under
  `text * repel` still drew a leader line from its point to nothing. An empty
  label now draws no text and no leader, so `label = ""` keeps a point as
  something the other labels move around without naming it.

- **A legend keys only the categories the plot colored.** A `flow` that left
  out Crew's rows for a missing stage drew no Crew band, and its legend still
  listed Crew, in 1st class's color. A category left out of the drawing is now
  left out of the legend too.

- **A flow's bands draw the pattern their legend shows.** `ribbon * flow(…) +
  pattern(class)` drew a hatched legend over solid bands. The bands now take
  the hatch, as every other filled mark does.

- **A summarized point lies on its side as a bar does.** `point * median +
  x(life) + y(year)`, the category on `y`, drew every row of the table rather
  than one dot per year, while `bar * median` on the same sentence drew one bar
  per year. `point` with `mean`, `median`, `sum`, `min`, `max` or `quantile` now
  reads its orientation from which axis holds the category, as `bar` does.

- **Crowded numbers no longer print over each other.** In narrow panels, such
  as five facet columns, the numbers on a continuous axis used to run into one
  another at the panel edges. The axis now draws fewer numbers, leaving out the
  ticks and gridlines of the rest, and keeps the ones a larger round step would
  choose, so 0K to 40K by 10K becomes 0K, 20K and 40K. No message is printed,
  unless you stated a `tick_count`; then a message says how many ticks were
  drawn. A map's degree axes keep every tick.

- **Crowded category names no longer print over each other.** When the names
  on a categorical axis do not fit side by side, gog turns them 90 degrees to
  read upward. When even turned names are too close, it draws one name in every
  two or three, each with its tick, and says how to fit them all. Names down a
  `y` axis thin the same way. A `tick_angle` you state is kept, and names are
  thinned at that angle if they need it. The refusal of an angle outside -90 to
  90 now says this, where it recommended 45 for names that overlap. The axis
  name sits below turned names, where it used to be drawn across them. A
  dendrogram's leaf axis no longer draws a gridline for each leaf.

- **An animation keeps time with its column.** When `play` runs through numbers
  or dates that are not evenly spaced, each frame now shows in proportion to the
  gap to the next value, between a quarter of the usual time and four times it,
  so 2000, 2001, 2002, 2020 holds 2002 longest. Evenly spaced and categorical
  columns play exactly as before. The play buttons on the page and the pointer's
  readout follow the uneven frames, and a GIF saved from the plot keeps the same
  times. A GIF also keeps a `speed` written on a `play` before the marks, which
  it used to ignore.

- **A network's layout no longer depends on the order of its rows.** The same
  rows in another order used to move nodes by a fraction of a pixel. Every node
  now lands in the same place whatever order the table's rows are in, which
  moves the network figures by about a pixel once.

- **A network keeps its layout across panels, and packs its separate parts.**
  Under `| facet()` every panel now places each node where the others do, and
  draws only the edges its own rows state, so panels can be compared node by
  node. A graph in several separate parts draws them side by side, each at the
  same scale, where they used to drift to the panel's corners. A connected graph
  draws as before. `play` on a network is still refused; the message now points
  to the facet.

- **A `density` layer smooths all its groups alike.** Where one layer draws
  several estimates (a violin or a ridge per category, a curve per `color`, a
  contour per `group`, one per panel or per animation frame), they now share one
  bandwidth: the average of the bandwidths Silverman's rule gives each group on
  its own. A small group is no longer drawn as a needle beside a smooth large
  one, and shapes can be compared. A freed axis takes one per panel. `adjust`
  multiplies the shared bandwidth, a stated `bandwidth` still replaces it, and
  a plot with one group draws exactly as before.

- **Composed plots line up.** In a row, the panels now share their top and
  bottom edges, and in a column their left and right edges, even when the plots
  share no column. The plot with the narrower margin gives up the difference, so
  above or below a plot with a legend, the other panel is just as narrow.

- **`repel` steps around every dot drawn in the panel.** A label now clears
  the dots of every `point` layer, each at the size it is drawn. So labels from a
  small table of chosen rows no longer land on the dots they do not name, and a
  big bubble's name no longer sits across its own bubble. A dot that no label
  names pushes a label only while the label is next to its own point.

- **An alluvial diagram crosses less.** Where bands share a slot, each stage
  now orders them by the nearest stages, before and after, instead of by the
  first stage. On the Titanic counts the crossing between stages falls by 13%
  on three stages and 16% on four, to the same totals ggalluvial reaches.

- **A treemap packs the rows inside each region largest first.** The regions
  keep the order of their categories, and `order()` still sorts them. Inside a
  region the rows used to keep the table's order, which turned a long tail into
  thin slivers; packed largest first, the tiles come out close to square and the
  large countries have room for their names.

- **A statistic splits by every channel that splits, as a line always did.**
  `color`, `group`, `pattern` and `shape` each split the rows a summary is
  computed in, together. Before, only `color` (or else `group`) did, and the
  rest were merged away: `pattern` under `interval * range` drew solid
  whiskers under a legend of dashes, `shape` under `point * mean` drew circles
  only, and `color` beside `group` under `line * mean` drew an empty panel.
  `dodge` and `stack` split the same way, so `pattern` alone is enough to
  dodge, and a dodge leaves out the column its slots already come from.

- **`pattern` divides a bar that has no `x()`, as `color` does.**
  `bar * count * stack + pattern(era)` draws one bar divided by era. It was
  refused as a bar with no `x()`, while the same sentence with `color(era)`
  drew.

- **`proportion` after a summary works on a `zone`.** `zone * sum * proportion`
  gives each cell's sum as a share of the total over all cells, as
  `bar * sum * proportion` does. It drew exactly `zone * sum` before.

- **A declared order over numbers draws as categories in Python, JavaScript
  and Julia.** `ordered([2019, 2020, 2021], ...)` and a pandas `Categorical` of
  numbers crossed to the engine as numbers, so a year column drew as bars as
  long as the year. They now draw one slot per year, as `factor()` does in R.

- **`tick_count` works on a log axis, a date axis and a map.** On a log axis the
  count picks among a tick at every power, every second or third power and so
  on, or at 1, 2 and 5 times each power; on a date axis among the calendar's
  steps (a day, two days, a week, two weeks, a month and so on). The engine
  takes the spacing whose number of ticks is closest to the count. A map's
  degree ticks take the count too. All three drew their default whatever the
  count said, and said nothing.

- **`pattern` maps on an `edge`**, one dash per category, one per row, as
  `color` does. It was refused as not drawn.

- **`style(arrow = )` works on an `edge`.** `"end"` puts a head at the node in
  the second column of `layout(from, to)`, `"start"` at the first, `"both"` at
  each, and a head stops short of the node's dot. It was refused with a reason
  that said an edge has no direction.

- **`style(caps = )` works on a `box`.** `caps = FALSE` draws the whiskers
  without their crossbars, as on an `interval`. It was refused with a message
  that said a box has none, while every box drew them.

- **`color` and `shape` on one column draw one legend**, each glyph in its
  category's color, as `color` and `pattern` already did. They drew two legends
  with the same title.

- **The axis names and the legend sit beside the plot.** With
  `theme(ratio = )`, on a map, and around a polar circle, the plot is smaller
  than the room it was given, and the y axis name stayed at the image's edge,
  up to 150 pixels from its axis. The names now move in with the plot, and the
  legend's top stays level with the panel's.

- **A composed page ticks a shared axis the way each plot ticks it alone.** The
  page chose the step over a range that included each plot's margin, which can
  double it: `x(gdp, tick_count = 3)` beside `x(gdp, tick_count = 12)` drew 2
  and 6 ticks on the page and draws 3 and 11 now, as each does by itself.

- **R's `opacity()` no longer takes `tick_count`.** It accepted the argument and
  dropped it. A legend takes no tick count, and `color()`, `size()` and the
  other three bindings' `opacity()` never took one.

- **A page carries only the columns its plot names.** A plot that the reader's
  browser redraws, one with `brush()`, in the cube, on the globe, or a network
  given an angle, puts its table into the page. It carried every column of the
  table, including columns the sentence never maps. It now carries every row
  but only the columns the sentence names, so a column you never map stays off
  the page as it stays out of the SVG.

- **Every plot is named for a screen reader.** The `<svg>` carries
  `role="img"` and an `aria-label`: the plot's title, or with none, what it
  draws, such as "Points, x is gdp, y is life". Nothing on the page changes, and
  no tooltip appears. A page of several plots is a group, each plot named.

- **A partition's axes start at 0.** The mosaic, the icicle, the sunburst and
  the donut were ticked across their cells' centers, so a share axis read 0.2
  to 0.8 and a measure axis started at 500 or 1000, wherever the centers fell.
  They are now ticked across the cells: from 0 to the total, or from 0 to 1 for
  shares, as every other measure axis is. A sunburst shows 0 once, at the top,
  where its total would fall on the same line.

- **`proportion` works on a `partition`.** `zone * partition(...) * proportion`
  divides the measurement by its total, so the measure axis runs from 0 to 1.
  Each node's width, or each sector's angle in `polar()`, is its share of the
  total. `text * partition(...) * proportion` places the names on the same axis.
  Before, both were refused: the `zone` layer as a tile plot with no `y()`, the
  `text` layer as a summary with no label to draw.

### Fixed

Each of these sentences was accepted and drew something other than it said.
Each is now refused, with what to write instead.

- **A plot too small for what is drawn around its panel.** A scatter given
  `theme(width = 60)` drew its panel -9 pixels wide, off its own edge, with no
  message. It is refused with the plot's size and the panel's, and the
  `theme()` argument that gives it room.

- **`across(col.g, 3)` and `down(col.g, 3)` in JavaScript.** The count was
  dropped and the panels were not wrapped. The count goes in an options
  object: `across(col.g, { wrap: 3 })`.

- **`jitter(amount)` above 1.25.** At 1.25 a point reaches the edge of its
  category's slot, and past it some points land in the next category.

- **`order()` by a column of text, or by a column the table does not have.**
  The axis stayed in row order. `order()` by another column sorts by its
  numbers.

- **A `rule` layer naming both `x` and `y`.** Only the first was drawn. A rug
  on both axes is two layers, `rule + x(gdp) + rule + y(life)`.

- **`opacity` on a mark whose `color` is `"none"`.** `opacity` fades what
  `color` paints, so a hollow point stayed fully opaque. The refusal gives the
  border color that carries the transparency, such as `"#4682b44d"`.

- **A column named on the axis that `bin`, `count`, `density` or `proportion`
  draws on.** Each draws a number of its own there, so the column was never
  read and only titled the axis: `bar * count + x(continent) + y(life)` drew
  counts under "Life", and `point * bin * stack + x(life) + y(continent)` a dot
  plot under "Continent". The refusal names the statistic that reads the column,
  such as `bar * mean`. A name the table does not hold, such as `y(count)`,
  still titles the axis.

- **A plot with no mark.** `data(gapminder_2007) + x(gdp)` drew an empty panel
  with both axes marked 0 to 1, and so did a table, a `color()` or a `title()`
  with no mark. The refusal names a mark to add, chosen from the positions you
  wrote: `point` for two, `bar * bin` for one number, `bar * count` for one
  category.

- **A category on the axis `bounds` draws.** `ribbon * bounds(zero, height) +
  y(group)` drew one band through every group, with the category as the axis
  title. `bounds` draws that axis from its own two columns, so the category was
  never read. The refusal names the splits that draw a band per group:
  `group()`, `color()` or a facet.

- **A shared axis split into panels differently on one page.** A histogram
  stacked over a scatter faceted by continent stretched across every panel, lost
  its tick labels and lined up with none of them. Two plots that share an axis
  on a page must now be split the same way along it; faceting both by the same
  column lines up one panel over each.

- **A `y` under `partition`, other than `depth`.** It was not read: the mosaic
  was drawn unweighted, and the column's name was printed as the axis title. A
  partition reads its weight from `x`, and the refusal says so. `y(depth)`, the
  column `partition` computes, still states a sunburst's radial domain.

- **A negative weight in a `partition` or a `flow`.** It was counted as 0: its
  leaf was drawn with no width, or its path was left out, and the whole no
  longer summed to the table. `nest()` already refused the same data, and now
  both do, naming the column.

- **Two tables that read one axis as different kinds of value.** When one
  layer's table held a position column as text and another layer's held a
  column of the same name as numbers, the numbers were read as the places of
  the categories, counting from 0: a label at `g = 10` over three bars was drawn
  off the plot, and points under one text label left it too. A column of dates
  against one of numbers went wrong the same way. The refusal names each table
  and what it holds.

- **Two layers that map one channel from two columns.** With `color(country)`
  on one layer and `color(continent)` on another, the second column's colors
  went through the first column's scale, or through a ramp of their own, and
  the one legend named only the first column, so nothing decoded the second.
  `size`, `opacity`, `shape` and `pattern` did the same. The refusal names
  another channel for the second column that draws a legend of its own, such as
  `shape(continent)` on a point or `pattern(continent)` on a line, or a
  `facet()`. The same column on every layer still draws, and so does a plot
  that turns the legend off with `legend = FALSE`.

- **`brush` on a `map()`.** A map moves longitude and latitude to projected
  positions before it draws, and a brush on it could not agree with itself: a
  written range counted the right rows and dimmed the wrong ones, a dragged
  range dimmed the right ones and counted none, and a drag over a choropleth
  cut countries into shapes nobody drew. The refusal points to the same
  columns without `map()`, `point + x(lon) + y(lat) + brush(lon)`.

- **An `edge` with no `layout`.** `data(trade_partners) + edge` drew an empty
  panel with axes marked 0 to 1, flat and in the cube, and with a `color()` a
  legend for nothing. Beside a `layout` on another layer in `network()`, the
  edge was left out. The refusal gives the sentence that draws it,
  `edge * layout(<from>, <to>) + network()`.

- **`point * smooth` with a `z`.** Every point lost its third position, and
  the plot was an empty cube with an axis marked 0 to 1. It is refused as
  `smooth` is on every other mark in the cube, because a curve needs a domain
  and the cube's floor has none. The refusal points to `line * smooth` on the
  plane, or to `bar * mean` for a summary over the floor.

- **A stage named twice in `flow()`.** Stages are placed by their column's
  name, so `zone * flow(class, class)` drew every slot at the first stage, and
  `flow(class, survived, class)` drew its third stage on top of its first.

- **A second facet in one direction.** `plot | facet(continent) | facet(era)`
  kept only `era`, and two `/ facet()` did the same. A plot splits once across
  and once down, so the second is refused, and the refusal gives the crossing
  that keeps both, `plot | facet(a) / facet(b)`. In JavaScript the same holds
  for `across()` or `down()` written twice.

- **Two plots on a page that read one column through different scales.** A
  page reads a column on one scale, so a log scatter of `gdp` under a histogram
  of `gdp` put every point at the panel's edge, under an axis marked from
  10⁵⁸³¹, and `limits` on one of the two was read against the other's axis.
  It is refused, and the refusal asks for the same scale and limits in both,
  or another name for the column in one.

- **A second coordinate space.** Each space replaced the one before it, so
  `space() + polar()` drew polar, `polar() + space()` drew flat axes, and
  `map() + polar()` drew polar, with no message. A plot is drawn in one space,
  so the second is refused, and the refusal shows how to see both: the plot
  twice, side by side. Writing the same space again, as in `space() +
  space(turn = 60)`, still changes its angle.

- **`facet()` with no plot.** `facet(g) | facet(g)` built a pair of facets
  with nothing to split, and failed as a JSON parse error in R, an
  `AttributeError` in Python and a `MethodError` in Julia. It is refused with
  the sentence that facets a plot.

- **Some refusals are reworded.** A `zone` with no sides now lists all five
  ways to give it some, a boundary on a map included. A refusal about both
  axes is printed once and names both, not once per axis. `path * mean`,
  `box * mean` and `zone * density * proportion` print one refusal each, where
  each also printed a second that did not apply.

These still draw, and now say what they drew.

- **An `area` or `step` through rows that share one `x`.** The outline was
  joined in x order and zigzagged inside each value, with nothing said, while
  `line` on the same rows said the points would be connected in x order. Now a
  note says so, and names `color()`, `group()` or a summary such as
  `area * mean`.

- **The message under a bare `space()`.** A plot with no third dimension under
  `space()` is drawn flat, and the message told every reader to add `z()`,
  which a `line`, `step`, `area`, `ribbon` or cluster tree refuses. It now says
  to drop `space()` to draw flat on purpose, or to add `z()` to a mark that
  takes one, such as `point` or `bar`. For a floor of two categories it names
  `bar * count`, where it named only `bar * bin`, which needs numbers.

- **A `tick_count` that asks for more ticks than an axis draws.** An axis
  draws at most 26 ticks, and a count whose step gave more kept the first 26
  and left the rest of the axis bare, with no message:
  `x(gdp, tick_count = 40)` labeled 0K to 25K on an axis that runs to 49K. The
  step is now made larger until the ticks fit, so the axis is labeled from end
  to end, and a message names the step the count asked for and the step drawn.

- **`jitter(0)`.** It moves no point, so it draws the plot that `point` draws
  without `jitter`. A message now says so and names the ways to spread the
  points.

- **A summary whose every group is a single row.** `bar * mean + x(gdp) +
  y(life)` over a column whose values never repeat drew each row's own value,
  one bar per row, under an axis named for the column, with nothing to say the
  means were the rows. A message now says so and names the ways to summarize:
  cut the column into ranges with `bin`, or group by a column whose values
  repeat.

These drew something other than the sentence said, and now draw what it says.

- **A cube's numbers and axis names on a dark `theme(background = )`.** They
  were drawn in dark gray whatever the panel's color, so on a dark panel they
  could not be read. They take a light ink there, as facet strips already do.

- **A cube seen from below, `space(tilt = )` under 0.** The floor's two axes
  were numbered along the floor edges nearest the camera, which from below run
  across the middle of the picture, so their numbers sat on the data. They are
  numbered along the two floor edges lowest in the picture, which are on the
  cube's outline from above and from below.

- **`show()` in JavaScript, called twice in one run.** Two plots with the same
  number of layers were written to the same file, so the second replaced the
  first. Each call now writes a file of its own.

- **A column two tables share, on `color`, `shape` or `pattern`.** Each
  table's categories were ordered on their own, so `shape(k)` drew the second
  table's first category in the first table's first glyph, and a `pattern` gave
  it the first table's first texture: a point of `c` looked like a point of
  `a`. The key listed the first table's categories alone, and `color(k)`
  colored every category but keyed only those. The column is now one set of
  categories across the plot, drawn and keyed in full.

- **A bare `space()` over `bounds`, `partition` or a cluster tree.** Each drew
  an empty cube with a made-up 0 to 1 vertical axis and none of its marks. None
  of them has a height to stand up in the cube, so the plot is drawn flat with a
  message, as `space()` is over every plot with no `z`. `interval * bounds` and
  `flow` under a bare `space()` draw the same way; each was refused before,
  `interval` as missing a `y`.

- **A network row with a missing end.** The row was left out, and a message
  said so, but its named end was still added as a node. It stood alone, and
  every other node moved to make room. A row that draws no edge now adds no
  node.

- **A stacked tally with a column on `y` and no `x`.** `bar * count * stack +
  y(season) + color(dir)` drew one pile of counts and used `season` only to
  title its axis. The column is the key of a bar on its side, as it is in
  `bar * count + y(season)`, so the bars now lie on their side, one per season,
  stacked by `dir`. The same holds for a number on `y` under `count`, `bin` or
  `proportion`. A `y` that a statistic reads, as in `bar * sum * stack +
  y(population)`, still draws one pile.

- **Another table's points past the last `bar`.** The axis was built from the
  bars' positions alone, so a forecast drawn after actual values, such as
  points at 2024 to 2026 beside bars at 2019 to 2023, was placed beyond the
  panel and cut off. The axis now holds every layer, and where the bars stand
  at an even step, a year each, the labels go on at that step.

- **A `rule` on a map from a table with one column.** A parallel at any
  latitude but 0 kept its raw degrees in the projected panel, which stretched
  the map into a thin strip, and a longitude did the same across. The rule is
  projected on the axis it names now: a parallel is placed exactly where the
  same rule with both columns is.

- **A date on `z`.** The cube's third axis labeled it in epoch seconds,
  `1710M`, where the same column on `x` reads `Mar 4`. It is ticked on the
  calendar now.

- **A log axis past a trillion.** A base-10 label grew a digit every power,
  `1000B` at 10^12 and `1000000B` at 10^15. From a trillion up it names the
  power, `10¹²`. A tick at 2 or 5 times a power with no short decimal, such as
  2×10¹² or 2×10⁻⁵, printed thirteen digits or `0.000`, and reads `2×10¹²` and
  `2×10⁻⁵` now.

- **`theme(background = "transparent")`.** Only the panel was transparent: the
  image behind it was painted white, so the whole figure stayed white. Now
  nothing is painted behind the panel, the legend's box is unfilled, and the
  page the figure is placed on shows through. A page of transparent plots
  paints no background either.

- **The spine plot's vertical axis.** `zone * partition(city, cross = TRUE) +
  x(people)` labeled it `-0`, `0` and `2`, and its columns filled only the
  middle half of the panel. The axis now runs from 0 to 1, and the columns fill
  the panel.

- **Five color names in a palette ramp.** `gray`, `grey`, `green`, `maroon`
  and `purple` were mixed from the values an older color list (X11) gives them,
  so `palette(c("white", "green"))` ended at a bright `#00FF00` while
  `style(color = "green")` drew CSS's `#008000`. A ramp now uses the CSS values,
  the same color the name gives everywhere else.

- **A crossed `partition` with no `x()`.** Its cells were drawn outside the
  panel, and its labels along one diagonal line. It now draws inside the panel,
  and each leaf counts as 1.

- **A name written with `y_label()` on an axis that draws no numbers.** A pile
  moved off zero by `stack(baseline = "wiggle")` or `"center"`, and the ring
  axis of a `partition`, draw no numbers and no name of their own. They dropped
  a name written with `y_label()` too, with no message. A written name is now
  drawn.

And these are now refused, with what to write instead.

- **`label()` naming a column of the edge table under `layout`.**
  `text * layout(exporter, importer) + label(exporter)` drew a text layer with
  nothing in it. A node has two columns, `name` and `degree`, and the refusal
  names `label(name)`.

- **`box * jitter`, `box * stack`, `box * bin` and `box * range` in R.** R
  answered with its own error, "non-numeric argument to binary operator". The
  refusal now reaches R as it reaches the other three bindings, naming `dodge`
  or the transform to drop.

- **A border on a `cross` point.** A cross is two strokes with no fill, so
  `style(shape = "cross", border_color = …)` drew the plot without the border,
  byte for byte. The refusal names the glyphs that have a fill. When a mapped
  `shape` draws some categories as crosses, the plot still draws, and a message
  names the categories that go without a border.

These were refused or noted before, and the message now says something
different.

- **A treemap's note about the names it leaves out is reworded.** It called
  every name left out "wider" than its region, even a name that was too tall,
  and it said "1 are". It now says how many "do not fit", in the singular for
  one. When a share is too small to have a region at all, the note no longer
  also says that the packing drew every share.

- **More refusals are reworded.** The gray palette refused on categories names
  the channel the plot's mark takes, `shape` for a `point`, where it named
  `pattern`, which a point refuses. Two `surface` refusals describe what the
  sheet draws: `density` lays flat cells with steps between them, as `bin`
  does, and over two categories the direction is a column in each cell. The
  refusals that list the reductions name all six, `quantile` included.

- **A `line` warning is reworded.** With a `color` of numbers and nothing that
  splits the rows, the warning said the line had "no group or color channel".
  It now names the `color`, says that a color of numbers colors along the one
  stroke instead of splitting it, and points to `group()`.

- **The refusal of `proportion` with `stack(share = TRUE)` is reworded.** It
  named plain `stack`, which divides nothing, so following its advice drew
  counts. For `bar * stack(share = TRUE) * proportion`, it also gave each
  transform the other's total. It now names `stack(share = TRUE)` and gives
  two sentences that draw: `bar * proportion * stack` for shares of the whole
  plot, piled, and `bar * count * stack(share = TRUE)` for shares within each
  pile.

- **`flow`, `layout` and `cluster` with a second transform have a refusal of
  their own.** Each sets the position and the size of every mark in its
  picture, so it takes no other transform. The old refusals spoke of cells and
  piles, which these three do not have. One advised "`flow` for shares of the
  whole plot".

- **The refusal of `bounds` on a mark that draws no low and high pair names
  `zone`**, the fifth mark that takes one, with `ribbon`, `interval`, `line`
  and `step`.

- **The refusal of `bar * dodge` with nothing to split names `color` or
  `pattern`**, the channels that split a bar. It named `group`, which a bar
  refuses.

- **The refusal of parentheses inside a plot names the marks you wrote.** In R,
  Python and Julia, `+ (data(life_bands) + rule)` is refused because
  parentheses do not group marks, and the example it gave named `point` and
  `area` whatever the parentheses held. It now writes out the marks inside
  them, `+ data(life_bands) + rule`. A group with no mark in it, such as
  `(data(life_bands) + x(level))`, is told to write its parts one after
  another.

- **The same plot twice on one web page keeps its own clips, textures and
  controls.** A drawing named its definitions after its own content, so two
  copies of one plot on a page, or in two notebooks JupyterLab holds in one
  page, shared them: textures vanished while the other notebook's tab was
  hidden, identical panels borrowed each other's clip, and in JavaScript the
  second plot's controls landed on the first and left the second with none.
  Each block a binding writes for a page now names them after itself, and so do
  the page's redraws. `render_svg()` and `save_svg()` write the same file as
  before.

This one is in how a binding runs the engine.

- **JavaScript no longer hangs now and then on macOS.** `render_svg()`,
  `save_gif()` and `html_block()` handed the engine its request through Node's
  `spawnSync` pipe, which on macOS can deliver every byte and never the end of
  it: the engine waited for the rest of its request and Node waited for the
  engine, with nothing on the screen. The engine now reads the request from a
  temporary file, which is removed when the call returns.

## 0.3.0 (2026-09-20)

### Changed

- **Axis names follow one convention now, and it is the conventional one.** gog
  drew two at once: the y name sat horizontally at the top of its axis while the
  x name sat centered beside its own. Every plot now centers each name along its
  own axis, so the y name is turned through 90 degrees and the panel gets back
  the band the horizontal one used. `theme(axis_label = "end")` asks for the
  other convention, both names at their axis's far end and horizontal, so
  nothing on the plot is read sideways. **Every plot with a y label looks
  different**, which is the point: one rule a chapter can state, instead of two
  that cancelled out.

### Fixed

- **Installing from GitHub needs `build = FALSE`, and the refusal now says so.**
  `remotes::install_github("psychometrician/gog", subdir = "r-pkg/gog")` never
  installed: by default `remotes` packs the package directory alone into a
  tarball before installing it, and the engine's Rust sources sit beside that
  directory, so `configure` found nothing to build and refused. With
  `build = FALSE` remotes installs from the whole tree and the engine builds
  during the install. A copy that arrives the default way is recognized from
  the fields remotes writes into DESCRIPTION, and the refusal now names the
  argument and the exact call.

- **`style(pattern = )` tells every reader which five values are a stroke's and
  which five are a fill's.** Three of the four packages listed all ten flat, so
  a reader learned the split only by being refused a second time — and the split
  is real, since a dash on a fill and a hatch on a stroke are both refused.

- **The four angle atoms show an example in every language.** `space`, `polar`,
  `globe` and `network` each refuse a non-number with a call you can copy;
  JavaScript had carried those examples and the other three had not.

- **A Julia refusal printed its own template.** `theme(frame = )` told a reader
  the three choices were `"$v"`, `"$v"`, `"$v"`, because an escaped dollar left
  the list uninterpolated. It reached a notebook cell, not only a console.

- **The four packages word the `frame` refusal the same way.** Each had written
  its own sentence for the same rule. How a call is spelled is still each
  language's own; what the sentence says is the grammar's.

- **Two plots on one page no longer borrow each other's ink.** An SVG id is
  resolved against the whole document, and every plot in a notebook is in one
  document. gog minted ids by hashing the element, so two plots using the same
  texture in the same color were handed the same id and the second bound to the
  first's definition. It drew correctly until the host put the owning cell out
  of view, and then a correct plot drew nothing at all. Every id a plot mints is
  now its own.

- **`stripes` and `grid` draw at their full weight.** Both put their rules on
  the edge of the repeating tile, where a pattern clips away the half of each
  rule that falls outside, so they drew at about a third of the weight of the
  diagonal textures they are meant to match and read as a paler shade of the
  fill. The rules now run down the middle of the tile.

- **A refusal names the values that exist.** `style(pattern = )` advised three
  dashes and five textures after the vocabularies grew to five and six, so a
  reader who wrote one wrongly was told the previous release's list. Both
  refusals now read the vocabulary rather than restating it.

- **Python's refusals quote gog's vocabulary the way the other three do.** A
  value like `"end"` is the grammar's, identical in every language, and Python
  alone wrote it as `'end'`. How a call is spelled is still each language's own.

- **A dashed line's key is readable again.** The legend drew each dash in a 16
  pixel run, which is shorter than one `longdash` repeat, so `solid` and
  `longdash` came out as the same line with one slightly longer than the other
  while the plot drew them clearly apart. A dash swatch now gets a wider column
  than the other swatch kinds, enough to show the pattern repeating, because a
  key that cannot show the repeat is not decoding anything.

### Added

- **Two more glyphs, two more dashes and one more fill texture.** `shape` now
  draws seven kinds rather than five, gaining `star` and `wye`, which completes
  d3's symbol family. A stroke's `pattern` gains `dotdash` and `longdash` for
  five, and a fill's gains `stripes` for six. `stripes` fills the hole in the
  family the other five already made: `hatch` is one diagonal, `crosshatch`
  both, `grid` both orthogonals, and nothing drew a single orthogonal until now.
  The counts differ on purpose. A glyph shows its whole silhouette at ten
  pixels, a fill is the largest thing on the panel, and a dash reads only where
  enough uninterrupted line is visible, so each geometry stops where its own
  room runs out.

- **A `shape` or `pattern` column with more categories than kinds now says so.**
  The vocabulary starts over once it runs out, so two categories drew the same
  glyph and looked like one group, silently. gog now names the count, the limit
  and two ways out. The plot still draws: it is legal, and the grammar does not
  forbid it.

### Fixed

- **A refusal that ends in `style()` now says so.** Mapping a column to `size`
  or `opacity` on a mark drawn as one stroke or one region was refused with "a
  line has no size feature", which is not true: a line has a width, it cannot
  vary it row by row, and `style(size = 2.5)` is the value the reader was
  after. Those sixteen refusals now say the mark takes one for the whole layer
  rather than one per row, and hand over the setting. A mark that genuinely has
  no such feature, a `bar`'s `size` or a `text`'s `shape`, still says so.

## 0.2.0 (2026-08-27)

### Added

- **`opacity` maps on a `surface`, face by face.** Bind a column and each face of
  the sheet takes its own transparency, so the mesh thins where its measure is
  small and a reader sees through it to what it was hiding. A face reads its
  opacity where it reads its color, at its own center, which is the mean of its
  four corners — one reading of a face however many channels ask for it. The
  mapping was legal grammar the engine refused, and the refusal argued from an
  `area`'s reason: a region has one interior, so a row there is a vertex of the
  boundary and there is nothing for a per-row value to vary across. That is still
  true of `area` and `ribbon`, and it was never true of a mesh, which has faces.
  `style(opacity = )` still sets one value for a whole sheet.

### Fixed

- **A refusal from the engine now names the column instead of spelling a call.**
  Binding a channel a mark has no feature for used to say `Remove `opacity(life)``,
  which is R's spelling shown to every reader; a Python reader who wrote
  `opacity(col.life)` was told to remove something they had not typed. The engine
  is never told which language called it, so it now writes `Remove the `life`
  mapping from `opacity``, which reads correctly in all four. A refusal a binding
  raises itself still speaks that binding's idiom, because a binding knows its
  reader.

- **`flow()`'s refusal now reads the same in all four bindings, and names a
  column that exists.** Given one stage column, every binding refuses and writes
  its own message. R named the endpoints of its own example, the other three said
  "from its first stage to its last", and the four therefore disagreed on wording
  that carries no idiom. All four now name the endpoints. Python's and
  JavaScript's also pointed at `col.klass`, which names a column called `klass`;
  the table in question has one called `class`, so they now read `col["class"]`
  and `col.class`, each of which resolves to the real column.

- **R: `layout()` handed a matrix now names `graphics::layout()`.** gog's
  `layout` masks the base function that arranges plot panels, and a masked
  name's refusal must say which function answered. A matrix is that proof: it
  is `graphics::layout()`'s first argument and can never be an edge column, so
  the refusal now points there, the way `density()`, `jitter()` and the other
  masked names already do.
- **A treemap's label report now names what it drew, so its numbers close.** A
  packing says how many names it could not fit, and a reader subtracts to learn
  how many are on the plot. The subtraction was wrong wherever a share was too
  small to have a region at all: such a row is not an unfitted label, so it was
  counted in neither number, and the book's own treemap of 142 countries
  reported 116 left out over a plot carrying 25 names. The message leads with
  the drawn count and gives a reason for every row that is missing, so nothing
  has to be worked out and no row goes unaccounted for.

## 0.1.0 (2026-08-18)

### Added

- **JavaScript: `html_block()` returns a plot the reader can turn.** The same
  SVG `render_svg()` writes, wrapped for a page, with the controls beside it
  and the engine that turns a cube or a globe. Write it into a page, a notebook
  cell, or a dashboard panel. It was in the package and reachable from nothing:
  a JavaScript reader could get a turnable plot in a browser window through
  `show()`, and a still picture everywhere else, while R, Python and Julia each
  handed a notebook the turnable one automatically. Those three answer a
  question their host asks an object about how to display itself; JavaScript
  has no such question, so it gets a function.

- **`network()` is a coordinate space, `layout` places a graph in it, and
  `edge` is the fourteenth mark: the network diagram.** `layout(from, to)`
  reads the two endpoint columns of an edge table — one row is one relation —
  and the engine computes a position for every distinct name, the same way in
  every language, so one sentence is one picture to the byte. Three marks read
  the placement: `edge * layout(from, to)` draws the connections, `point *
  layout(...)` the nodes, `text * layout(...) + label(name)` their names, and
  the layout publishes each node's `name` and `degree` so `size(degree)` reads
  its busyness. The space draws no axes, no ticks and no grid, because a
  layout's positions mean nothing as quantities; for the same reason a bound
  position, a brush, or an axis label is refused with its reason rather than
  drawn. Stating a viewing angle states the cube — `network(turn = 35, tilt =
  20)` computes the same layout in three dimensions and draws the glass box
  without numbers, and in the web edition it turns with a drag. A row from a
  node to itself is refused with its count; a row missing an endpoint is left
  out and counted. Edges map `color` by any of their columns and `opacity`
  continuously, the stroke that fades by weight.

- **`flow` lays a magnitude through its stages: the flow diagram.** The stages
  are categorical columns named in the atom, in reading order, and one row of
  the table is one path through all of them — `ribbon * flow(class, sex,
  survived) + y(n)` draws the Titanic's people as bands, each as thick as its
  path's count at both ends. Three marks read the one layout: `ribbon` the
  bands, `zone` each stage's stacked slots, and `text * flow(...) +
  label(name)` their names, so the layers always agree about where everything
  sits. `color(<stage>)` on the band layer colors every band by the category
  its path holds at that stage; a column outside the stages is refused, since
  only a stage holds a value a whole path carries. Bind nothing to `y` and
  every row weighs 1, the same tally `partition` falls back on. The stacks are
  contiguous, so the measure axis keeps its ticks and reads true cumulative
  magnitude, and rows missing a stage value are counted out loud rather than
  dropped in silence. Bending a flow into `polar()` — the chord diagram — is
  valid grammar the engine does not draw yet, and says so.

- **`globe()` is a coordinate space: the earth itself, viewed.** `x` is
  longitude and `y` is latitude, exactly as on `map()`, and the same five marks
  stand on the sphere's facing half — a `point` at a place, a `path` bending
  along great circles, a `text` naming a place, a `rule` holding a whole
  meridian or parallel, and a `zone` with `group()` filling each region of a
  boundary, where a country the horizon cuts is closed again along the edge of
  the disk. `globe(turn =, tilt = )` names the place the view faces, a bearing
  that wraps and a latitude that stops at the poles. Rows on the far half are
  hidden behind the sphere and the plot says how many, never dropping them in
  silence. The graticule is the panel grid, so `theme(grid = )` reaches it, and
  a globe draws no axes at all. In the web edition, dragging turns the globe
  the way it turns the cube. A binned field on the sphere is designed and not
  drawn yet: its correct tiling is hexagonal, and that equal-area grid is not
  built, so `zone` without a boundary refuses with the reason named.

- **A `bar` on the globe is a spike: the measure standing on the radius.** The
  flattened map has no axis to spare, and the sphere has exactly one — the
  radius, pointing away from every place — so `bar + x(<lon>) + y(<lat>) +
  z(<column>) + globe()` stands a spike at each place, measuring outward from
  the surface against the fitted top. The sphere itself is the clip: a spike
  just behind the horizon still peeks over the limb when it is tall enough. A
  value below zero has nowhere to point and is counted out loud, a `bar`
  without `z` is asked for its measure, and `z` with no `bar` to read it is
  refused rather than ignored. Shaping the measure is the host's line of code:
  `z` takes no `scale` here, and the refusal says why and what to write.

- **`cluster` joins the closest leaves one pair at a time: the cluster tree, and
  the clustered heatmap.** The leaves are the levels of the bound categorical
  position, each described by its value at every level of a profile column —
  `path * cluster(amount, over = nutrient) + x(food)` draws the tree, with
  the merge distance on the unbound axis, which names itself; `y(food)` lays
  the same tree on its side. The statistic is fixed and stated: Euclidean
  distance on the values as given, branches joined at their average distance,
  leaves ordered so the closest neighbors sit adjacent. `zone * cluster(over
  = nutrient)` is the second reading: the tile plot unchanged, its slots
  reordered to the tree's leaf order. Composed with `|` and `/`, a clustered
  panel decides the order of any categorical axis it shares, so trees above
  and beside a plain tile plot are the whole clustered heatmap — three plots
  and two operators, no new figure type. A profile with a missing or doubled
  cell is refused with the pair named, `order()` against the tree's own axis
  is refused as two orders for one axis, and two composed panels deriving
  different orders refuse rather than letting one win in silence. Coloring
  subtrees, the circular tree, and clustering both axes in one sentence are
  valid grammar the engine does not draw yet, and each says so.

### Changed

- **A repelled label now rests on whichever side of its point has room.**
  `text * repel` pulled every label back toward its starting place above its
  dot, and moved colliding labels apart only straight up, down, left or right
  — so nearly every name ended up stacked on top of its point, 24 of 26 on the
  fixture that measured it, where ggrepel spreads them wherever there is room.
  The placement now pulls each label toward its own point, pushes it off every
  word and every dot along the line between their centers, and lets the two
  motions settle just clear of the dot on the free side. A lone label still
  rests above its point, `style(nudge = )` still names the side a label
  prefers, the count of labels still touching is still reported, and the
  placement is still deterministic. Reported, measured against ggrepel, and
  prototyped by @lh (#2).

- **`repel` now composes with every transform, `layout` and `flow` included.**
  It was classified as a position modifier and so collided with any transform
  that places its own marks, but repel moves *ink*, at draw time, after every
  computation has run — it decides where a word rests, never where a mark
  sits. `text * layout(from, to) * repel + label(name)` is the network whose
  names step off their dots, and the same composition now works wherever
  `text` reads a computed placement.

- **The boundary refusal on `zone` names both geographic spaces.** Writing
  `zone + group(<column>)` outside them is refused as before, and the
  direction now says to add `map()` or `globe()` if the column names regions
  on a boundary — it named only `map()` while `map` was the one space that
  could read one.

- **A written `space(tilt = )` outside -90 to 90 is now refused.** `tilt` is how
  high your eye is, and height runs out: at 90 you look straight down and at -90
  straight up, so past either end the scene hangs upside down with all three axis
  names piled into one corner. Dragging already stopped at both ends, and writing
  now does too. `space(turn = )` is unaffected and stays silent at any value,
  because a bearing genuinely wraps: 390 is 30, and refusing both angles alike
  would teach a cap the grammar does not have.

- **`smooth` now refuses a group with fewer than three rows.** Two points are a
  straight line and one is a point, so there is no curve to fit. Below three rows
  the curve could not be computed and the rows themselves were drawn instead,
  which put a two-point segment beside a hundred-point curve with nothing to say
  that one was a fit and the other the data. The count is per group and per panel,
  not per table, since a statistic runs inside each group and faceting splits
  before it — so a table of 284 rows split into 142 pairs is refused, and the
  message names the split to give up.

### Fixed

- **Turning a cube past a full circle no longer loses axis labels.**
  `space(turn = -360)` is the same view as `space(turn = 0)` and drew the
  same marks and the same box, but two of eighteen tick numbers went missing: an
  axis silently lost part of its own scale, with every mark in place and nothing
  reported. Equal bearings now draw the same picture to the byte, however many
  laps the number carries.

### Removed

- **Three warnings about a missing `x()` or `y()` are gone.** Each said
  "Rendering empty chart", and each named a plot that was already refused with
  direction, so the message was never the only voice and never the deciding one.
  It also described neither outcome: nothing is rendered when the plot is refused,
  and a chart *is* rendered under `GOG_STRICT=0`. The refusals themselves are
  unchanged.

- **`gog_table()` refuses a table name the book does not have.** It says which
  name it could not find, and when one table is within two letters it names that
  table. JavaScript was the worst of the four: a name that does not exist gets a
  404 page from the site, and that page was parsed as a table, so the caller
  received 88 rows in a column named `<!DOCTYPE html>`. The other three stopped,
  but each with its host language's words for a failed request, which
  `except GogError` and `catch (e instanceof GogError)` do not catch. All four
  now refuse the same way the rest of the grammar refuses, and a site that cannot
  be reached is told apart from a name that does not exist.

- **R's `save_gif()` suggests a path in the directory you asked for.** Given
  `out/sub/wave.png` it answered `save_gif(p, "wave.gif")`, dropping everything
  but the file's name, so following the advice wrote the file into the working
  directory. Python, Julia and JavaScript already kept the directory.

## 0.0.5 (2026-08-12)

### Added

- **A played plot carries a transport: step back, stop or start, step forward.**
  The three buttons sit on the same line as the zoom and the camera, and they move
  the clock rather than the plot. Stepping stops the clock, because a running one
  would carry you off the frame you asked for. The ends join up, so going back
  from the first frame reaches the last, which is what the sequence already does
  when it loops. Stop the clock and the camera saves the frame you stopped on.
  Nothing in the grammar grew a word for any of it: the sentence is unchanged, and
  a printed sequence is the first frame as before.

- **`play` on a column with no stated order says so.** A sequence claims that one
  frame comes after another, and a text column with no declared levels runs in
  whatever order its values happen to appear, which is a fact about how the file
  was sorted. gog now names the order it had to invent and offers the two ways to
  state one. The plot still draws: a column whose levels *are* declared is silent,
  ordered or not, so a category with a real order is unaffected.

### Changed

- **`book_table()` is now `gog_table()`, and the old name is gone.** Change the
  call and nothing else: the arguments, the table names and everything it returns
  are the same. The name now says which package it comes from, which the old one
  did not. It was named after an artifact while every other helper is named after
  what it does, so a reader with `god` loaded saw `book_table` and `god_table`
  side by side with no way to tell they were the same helper doing the same job
  for sibling books. The one-letter distinction that separates the two projects
  everywhere else now separates these two names as well, and neither masks the
  other. There is no alias, deliberately: two spellings of one function is a debt
  that only ever gets paid by removing one of them, and removing it costs less
  today than it ever will again.

- **The hand is gone from the row of controls under every plot**, leaving four:
  zoom out, zoom in, fit, and the camera. It was a label rather than a button, and
  the pointer already says the same thing better, becoming a hand over a plot that
  can be moved. Dragging a magnified plot still moves it, exactly as before.

- **Turning a cube with the mouse now reaches straight down and straight up.**
  The drag stopped one degree short of both, at a tilt of 89, while
  `space(tilt = 90)` was accepted when written, so the gesture could not reach an
  angle the sentence could name. The drag now stops at 90 in both directions.

### Fixed

- **A selection no longer restarts a stopped sequence.** Drawing a selection
  redraws the picture, and the redraw carried the clock's reading across but not
  the fact that it had been stopped, so a played plot started running again with
  its button still saying it was paused.

- **Writing a GIF now says what the engine said.** `save_gif()` and `--gif`
  built every diagnostic and then dropped the list, so an Assumption — or, under
  `GOG_STRICT=0`, a refusal being drawn anyway — wrote the file in silence. The
  same words now reach you there as on every other path.

- **The browser hears every warning the command line prints.** Rows a log axis
  cannot place, a custom palette with the wrong number of colors, and a
  many-row `line` with no `group` all warned on stderr, which a browser does
  not have, so a notebook user was never told. The warnings now travel with the
  drawing. A clean render also clears the previous render's note, a refusal
  still reports the rows a missing value cost, and a request that is not UTF-8
  is a report rather than undefined behavior.

- **One missing value no longer poisons a group's statistic.** A single NaN in
  `bar * mean + x(category)` turned that category's whole bar into nothing,
  while the same transform without an `x` quietly dropped the value. Every
  keying now drops non-finite values the same way, and a group with nothing
  finite draws nothing.

- **A NaN coordinate no longer aborts a surface under `GOG_STRICT=0`.** A zero
  on a log axis, asked to draw anyway, reached the mesh as NaN and crashed the
  render instead of refusing or drawing; the row is now skipped like any other
  row with no place.

- **A value outside its scale is held at the scale's ends.** A transform output
  past a stated `limits` could ask for an opacity above one or a negative point
  radius; both are now clamped, and a NaN gets the least ink rather than an
  attribute nothing renders.

- **R refuses a value where a channel wants a column, as the other three
  bindings always have.** `color("red")` used to reach the engine as a column
  named `"red"`, quotes included, so the error blamed a column the reader never
  meant. The refusal now names both fixes: the bare name to map, `style()` to
  set. The viewing angles (`space()`, `polar()`) must be numbers and a label
  (`title()`, `x_label()` and siblings) one string, each refused in R at the
  line that wrote it.

- **Every refusal in Python and JavaScript is one class.** `map(preserve=)`
  raised a bare `ValueError` and `book_table()` a `TypeError`, so
  `except GogError` missed them. Julia's `book_table()` answered a non-name
  with a bare `MethodError` and now speaks gog's sentence — and it deletes its
  downloaded file when it is done reading it.

- **Julia reads the two browser-asset addresses at load time.**
  `ENV["GOG_WASM_URL"]` and `ENV["GOG_JS_URL"]` were read while the package
  precompiled, so setting them in your own script did nothing until the package
  happened to rebuild. Its missing-engine message also now says the plain
  truth: no installed copy of this binding carries an engine yet.

- **The README's kernel table names all of 0.0.4's atoms** — `quantile`,
  `deviation` and `repel` were missing directly above the sentence claiming
  every word draws — and Python's warning about `from gog import *` now counts
  six shadowed builtins: `map` was absent from the sentence written to warn
  about exactly that.

## 0.0.4 (2026-08-05)

### Added

- **`repel` moves labels off one another when they overlap.** `text * repel` is
  the fourth collision modifier, beside `dodge`, `stack` and `jitter`, and the
  first whose collision is made of ink rather than of position: a label is as wide
  as the word it draws, so two labels overlap where their points never did. Every
  label ends up outside its own dot, and one that moved far keeps a thin line back
  to its point. The placement depends only on the labels and the rows, never on a
  random-number generator, so one specification always draws the same picture.
  Above some number of labels no arrangement fits at all; every label is still
  drawn, and the plot reports how many still overlap. It takes no parameter, and
  it composes with `style(nudge = )`, which names the side a label prefers.

- **`deviation` draws the spread of the data, as `confidence` draws the
  uncertainty of the mean.** `interval * deviation` is the mean plus and minus
  one standard deviation, and `deviation(2)` two. It carries a center, so it
  draws a pointrange the way `confidence` does. The two are drawn as the same
  whisker everywhere else, and on the same fifty rows they differ by a factor of
  three and a half, which is why both are written out rather than left to a
  caption.

- **`quantile(p)` reduces a group to the value at one probability.**
  `line * quantile(0.9)` is the 90th percentile per group, which is the shape of
  a service level, a growth chart and a pay band. There is no default: the only
  sensible one is the middle, and the middle already has a plain name. At 0, 0.5
  and 1 the plot draws and says that `min`, `median` and `max` are the plain
  names for the same numbers, so a program sweeping over deciles does not break
  at the middle.

- **`range` takes the band's two ends.** `interval * range(0.25, 0.75)` draws the
  interquartile band instead of the full spread, and any other pair works the
  same way: `ribbon * range(0.1, 0.9)` is the middle 80 percent, and two of those
  layered at different widths is a fan chart. The two numbers are quantile
  probabilities, so an unset end is that side's extreme and bare `range` is
  unchanged, being the minimum to the maximum it always drew. The quartiles are
  the ones `box` already computes, from the same rule, so a band and a box body
  agree. An end outside 0 to 1 is refused, and so is a band that runs downward.

- **Clicking a mark stamps its values onto the plot.** The row that appears
  while the pointer is over a mark stays there once you click it, so several
  rows can be read at once and compared against each other, which hovering
  cannot do because it forgets the last one. Drag a card and it goes where you
  put it: the line stretches after it, and a long line grows an arrow head at
  the end that means the row, so cards can be moved clear of the crowd they
  name. A card keeps its place beside its point through zoom, pan and every
  redraw. On a plot that plays, a stamp belongs to the frame it was made in: a
  row there is one country in one year, so the stamp waits while the other
  frames run and comes back on its point each time the loop returns, and the
  card names the year it holds. Three things take a stamp off, the `×` on a
  card, a click on a card that did not move, and `unstamp` for all of them at
  once. `clear` leaves them alone, because a stamp is not a selection. A click
  on empty space still clears the selection, as before. The camera saves the
  cards where you put them, which is the camera's own rule rather than a new
  one: it writes what you are looking at, the way it already writes how far you
  have zoomed and the angle a cube is turned to. Nothing about the sentence
  changes and the printed page carries no stamps: this is a way of reading a
  plot, like turning a cube. What it is for is finding the points worth naming,
  and naming them is `text`.

### Changed

- **In R, `range` now masks `base::range`.** A transform that takes a parameter
  has to be a function, and R resolves a call by looking for a function, so
  `range(x)` reaches gog's where it used to fall through to base R's. Write
  `base::range(x)` for the smallest and largest of a vector. gog's `range` says
  so when it is handed something that is not a probability. This affects R only:
  the Python, Julia and JavaScript atoms were already callable.

- **The controls under a plot are two lines, and the first is the same one
  everywhere.** Zoom, fit, the hand and the camera are the only controls every
  plot carries, so they now have a line of their own directly under the picture,
  with whatever the plot adds for itself beneath them. In one line they slid
  along as the controls beside them changed width, so the button you wanted was
  never twice in the same place. A plain plot looks as it did. On a plot in the
  cube this also separates the two words that undo something: the frame returns
  the view, beside the buttons that changed it, and `reset` returns the angle,
  beside the readout stating it.

- **A control with no word on it now says what it does when you rest the pointer
  on it.** Eleven of them are drawings rather than words: the two magnifiers, the
  frame, the hand, the camera, the three drag modes, the two page arrows under a
  table of selected rows, and the cross on a stamp card. A drawing is only
  recognizable to someone who has met it before, and the browser's own tooltip
  answered about a second later in a box the page cannot style. Each control now
  raises its own small label instead, filled with the color the bar already
  inherits from the page and written in whichever of black or white can be read
  on it, so it is legible in a dark editor as well as on a white page. Keyboard
  focus raises it too. A button carrying a word, such as `clear` or `show rows`,
  is left alone.

### Fixed

- In R, the `box(whiskers = )` refusal printed two hyphens where every other
  message in the package, and the same message in the other three bindings,
  printed a dash. R is the one binding that cannot carry the character directly,
  so it has to be written as an escape, and this message was not.

- A table value containing `<` broke the box that reported it. The values under
  the pointer, and the card a click leaves behind, were built by pasting each
  cell into markup, so a column holding something as ordinary as `a < b` or a
  name with an ampersand in it stopped being read as a value. The characters are
  shown as themselves now.

- A frequency polygon was told it might be a tangle. `line * bin` draws one point
  per bin, so connecting them in order is the whole plot, and it was answered
  with the warning meant for a line drawn through raw ungrouped rows. The same
  went for `line * quantile(0.9)` as soon as that transform existed, while
  `line * mean` on the same rows said nothing. A `line` now asks whether anything
  in the sentence leaves one value per x, rather than checking a list of the
  transforms that do, so every summary is treated alike and a new one needs no
  amendment. The warning is unchanged where it was right: a line through many
  rows with nothing grouping them still says so.

- A long `play` sequence asked you to slow it down. The note that reports how
  long the loop will run always offered the same pace, whatever pace the
  sentence already set, so `play(second, speed = 6)` was answered with "run it
  faster with `speed = 4`". It now works out the pace that would bring the loop
  under the length it would not have remarked on at all, and offers that. Where
  the sentence is already at or past that pace it offers no number, and says to
  bind a column with fewer values instead, which is the only thing left that
  would help.

- Pointing at a mark named the wrong row on several kinds of plot. The readout
  works out where each row was drawn instead of asking the picture, which is
  exact only where a mark stands at its own value. On a faceted plot it searched
  the whole table against whichever panel the pointer was over, and because the
  panels share their scales the row it found from a different panel landed
  exactly where an answer belongs. On a plot that plays it searched every moment,
  including the ones not on the screen. It also had no way to know that `jitter`,
  `dodge` and `stack` set a mark beside its value, that a polar plot bends both
  axes, or that a map turns its two columns into places on the page before
  drawing. Panels now say which rows they drew and which moment is showing, so a
  reader gets a row from the panel they are pointing at and the moment in front
  of them. Where the position cannot be worked back out the readout says nothing
  and the line under the plot says why, which is the honest answer where naming
  a row would be a guess.

- A drag across a violin or a ridgeline selected the wrong categories. Where
  `density(reach = )` reaches past half a slot the shapes lean out of their
  slots, so the axis widens to leave room for them, and the browser was reading
  that axis as though it were still exactly as wide as the categories standing
  on it. The pointer landed a slot or more from where it looked, and the reader
  dragged over one category and selected another. Plots whose axis was never
  widened were never affected, because there the two readings give the same
  answer.

## 0.0.3 (2026-08-04)

### Added

- **`save_gif()` writes a played plot as a file that moves.** A plot that binds
  `play()` moves in a browser and shows one still frame everywhere else, so a
  slide, a message or a post got a picture that had stopped.
  `save_gif(plot, "wave.gif")` writes the sequence those places will play, and
  `scale` multiplies the canvas when the file is wanted larger. Nothing has to be
  installed first. The frames come from the one drawing the plot already made, so
  the file cannot disagree with the picture beside it. A plot with no `play()` is
  refused, and so is a path that does not end in `.gif`.
- **A surface can be colored by the estimate it draws.** `surface * density +
  color(density)` ramps the sheet by the same number that gives it its height,
  which a `zone` and a `path` could already do.
- **Composed plots in the cube turn together.** One drag moves every panel on
  the page, and each keeps the angle its own sentence asked for, so a set of
  views stays a set. Reset returns each panel to where it began.
- **A page states how big it is.** `theme(width =, height =)` added to composed
  plots sizes the figure, the way it sizes one plot drawn alone. Plots set side
  by side divide the width and each keep the whole height, so until now nothing
  could say how much height that was, and two cubes on a page came out small
  with empty bands above and below them. Size is the only thing a page can say:
  every other `theme()` property describes a panel, and those refuse and name
  the plot they belong to.

### Changed

- **The name is written `gog` everywhere, in one case.** The documentation used
  to write `GOG` for the grammar and `gog` for the package you install, which
  asked a reader to carry two spellings of one name. It is now lowercase in every
  place a reader meets it, the way ggplot2 and pandas are written, and the way
  the hex sticker has always read. Nothing about the grammar changed, and
  `GOG_STRICT` and the other environment variables keep their capitals.
- **Dragging a cube turns the cube, not the camera.** Drag right and the side
  facing you moves right; drag down and it tips down to show you the top. Both
  directions are reversed from before, and both now match what other 3-D viewers
  do, so the gesture a reader already knows works here.

### Fixed

- A refused plot in a notebook showed a crash instead of the reason. The engine
  writes a sentence naming what it would not do and what to write instead, and
  the cell buried it under twenty or thirty lines of the notebook's own
  internals, none of which is anywhere you can act. The cell now shows the
  message. Nothing else changes: a script still stops on a refusal, and so does
  every check that reads one.
- Two plots whose tables were never given a name could not be set on one page.
  A table is named so that a layer can find it, and where a binding cannot read
  the name it invents one. Two plots each invented the same one, and composing
  them was then refused as though the author had chosen it twice. The invented
  name gives way instead, so the page draws exactly what naming both tables
  would have drawn. A name you wrote is still yours: two different tables under
  one of those is refused, as before. Python was also giving every unnamed table
  the same name inside a single plot, so a second one there is now `data2`.
- The five controls under every plot were drawn in a fixed grey, legible on a
  white page and close to invisible on a dark one, so a reader working in a dark
  editor had five buttons they could not see. They take their color from the
  text beside them now, and are legible wherever the surrounding words are.
- A colored surface read its height at one corner of each face instead of across
  it. A symmetric field came out asymmetric, and the last row and column of a
  grid colored nothing.
- Two maps composed onto one page drew nothing at all.
- A legend was wider than the labels inside it, which took room from the plot
  beside it, most of all when plots were composed.
- A long title could run off the edge of its plot and lose its first letters.
- `palette()` on a plot that maps no `color` was accepted and then ignored. It is
  refused now, and the message names both ways to get what you meant.
- A plot that draws its guides inside the panel held room beside it for half of a
  tick label it never writes. The cube, the circle and the packing each get that
  room back, and so does a plot whose axis another plot on the page is drawing.
  It is 20 pixels, invisible on a full-size plot and a sixth of what was left of
  a composed cell's panel.

## 0.0.2 (2026-08-03)

### Added

- **`query()`** binds a table that lives in a database instead of in memory.
  Pass a connection your language already knows how to open. The sentence you
  write does not change; only where the rows come from does.
- **`brush()`** selects rows by dragging across a plot. One drag reaches every
  plot on the page that names the same column.
- **`map()`** is a coordinate space for longitude and latitude, with a
  projection under it. Give a region a value and you have a choropleth.
- **`book_table()`** fetches any of the manual's example tables by name, so you
  can run an example without writing a data reader first.
- **Controls under every plot** in a browser: zoom in, zoom out, fit, grab to
  pan, and save as a PNG. A plot in the cube turns under the mouse.
- **Hover** reads the row beneath the pointer.

### Fixed

- A `group` written beside a `color` was discarded, so five marks drew one
  series too few.
- A bound on a logarithmic axis was compared against logged values, so it
  matched nothing.
- Dragging a selection along a categorical axis never found its slots.
- Two coordinate spaces were accepted and then drawn flat without a word.
- Parentheses around a run of marks dropped them silently. They are refused now.
- R returned one byte less than the other three bindings drew.

### Installing

- All four packages are on their registries and install with one command.
- An installed package carries the browser engine, so a 3-D plot turns without
  building anything separately.
- `gog-cli --version` reports which engine a package is using.

### Known limits

- Julia installs the package but not the engine. Build `gog-cli` yourself until
  that ships.
- A plot moves in a browser. In print it is still.
