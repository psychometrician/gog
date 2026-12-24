# gog 0.6.8 (2026-12-23)

A map now fits the part of the earth it shows. A map of 180 degrees of longitude
or less, such as a map of Korea or of Africa, is drawn around its own middle.
Before, the middle was always longitude 0, so a country far from it was drawn
slanted. A map of the whole earth has the earth's own curved edge as its frame,
and `x(lon, limits = c(-30, 330))` puts the Pacific in the middle of it. `text +
group(country) + label(country)` writes a country's name once, where the country
is widest, and leaves out a name that has no room. Countries drawn under points
or names are light gray. A country with no value in the column on `color()` stays
on the map in the same gray, and the legend names that gray "no data".

A color, a size or an opacity can now be drawn in classes. `color(poverty,
levels = 5)` asks for about five classes, cut at round numbers, and
`color(poverty, at = c(10, 20))` makes three, cut at the values you name. All the
values in one class have one color, so a reader can see which class each region
of a map is in. The legend is a strip with one block of color for each class, and
each cut's value where the color changes. `size(population, at = c(1e7, 1e8))`
draws three sizes in the same way, and its legend writes each class's range of
values, such as `10M to 100M`.

The book now has a Korean edition, at
<https://psychometrician.github.io/gog-book/ko/>. Every chapter is translated,
and the code, the data and the plots are the same in both editions. A menu above
the list of chapters opens the same page in the other language.

# gog 0.6.7 (2026-12-20)

A card now shows on a point, a label or a bar that `jitter`, `dodge`, `stack`
or `repel` moves. On a web page, the pointer finds each of these marks where it
is drawn after the move, and anywhere inside a bar. `card()` adds columns to
the card, so `data(gapminder_2007) + point * jitter + x(continent) + y(life) +
card(country)` shows the country of each point. On a brushed plot, a click on a
dodged or stacked bar leaves a stamp: the bar's values stay on the plot.

The book has two new appendices for readers who use matplotlib or seaborn. The
phrasebook gives the gog sentence, in Python, for the matplotlib, seaborn and
pandas calls you already write, and says where gog and seaborn behave
differently. gog reads the pandas table that seaborn reads, so both work in one
notebook. The second appendix compares what gog draws with what matplotlib and
seaborn draw, as the book already does for ggplot2.

# gog 0.6.6 (2026-12-13)

Two new transforms: `contour` draws a value measured on a grid, and `floor`
draws a layer on the floor of the cube. `contour` draws the contour lines of a value that the rows measure, such as a
height at each crossing of `east` and `north`. `data(maunga_whau) + path *
contour + x(east) + y(north) + color(elevation)` draws a line where the
elevation crosses each round number, `zone * contour` fills the bands between
the lines, and `surface * contour` raises each band into a plateau in the cube.
`contour(levels = 10)` asks for about ten levels, and `contour(at = 160)` draws
only the line at 160 meters. A layer with `floor` is drawn flat on the floor,
with no height. With a height in `z()`, `point + point * floor` draws a cloud
of points and its shadow. With `z(elevation)`, `surface + color(elevation) +
path * contour * floor` draws the surface colored by its height, with its
contour lines under it.

JavaScript plots now show in a Jupyter notebook. tslab is a Jupyter kernel that
runs JavaScript, and in a notebook that uses it, `show(plot)` puts the plot under
the cell, with its buttons, as R, Python and Julia notebooks show a plot. To set
up that kernel, run `npm install tslab grammar-of-graphics` in a folder, then
`npx grammar-of-graphics jupyter` in the same folder. The kernel it sets up also
starts on Windows.

# gog 0.6.5 (2026-12-06)

A map or a globe can now draw the boundaries in your own map file, and count
rows in cells of the earth. `data()` takes a map file that your language has
read: an sf object in R, a GeoDataFrame in Python, or the GeoJSON that
`jsonlite::read_json()` in R, `json.load()` in Python, `JSON.parsefile()` in
Julia or `JSON.parse()` in JavaScript returns. It makes a table with one row for
each point of each outline. `zone * bin` on a `map()` colors each cell by the
number of rows in it. A cell of the same degrees covers less of the earth near a
pole, so `zone * bin * density` divides each count by the number of rows and by
the cell's area on the earth. A cell near a pole can then be compared with one
at the equator. On a `globe()`, `bar * bin` raises a spike in each cell, and the
spike's length is the cell's count. With `bar + z(people, scale = "power",
exponent = 0.5)`, a spike's length follows the square root of `people`. A
density on a map or a globe now measures distance along the earth's surface, so
a cluster that is round on the earth is drawn round.

A density can now be drawn as plateaus. `surface * density(levels = 8)` cuts the
density at eight levels, as `zone * density(levels = 8)` does. Each band between
two levels becomes a flat plateau at the height of its lower level, with
vertical faces down to the plateau below. It draws in the cube and on a globe,
where the plateaus rise along the radius as a spike does. A bar in the cube now
piles its groups with `* stack`: `bar * sum * stack + x(class) + y(survived) +
z(n) + color(sex)` starts each group's piece where the one below it ends, as a
stacked bar does on a flat plot.

A legend can now be named. `color_label("World region")` writes "World region"
at the top of the color legend in place of the column's name, as `x_label()`
does for an axis. `size_label`, `shape_label`, `pattern_label` and
`opacity_label` name the other four legends. On a web page, the pointer shows a
card beside a mark, with that mark's values. `card(country, population)` adds
those two columns to it, after the columns the sentence binds.

Three additions concern scales. A power scale places each value at that value
raised to a power. `x(population, scale = "power", exponent = 0.5)` places each
population at its square root, and unlike a log scale it has a place for zero.
`ticks` places an axis's ticks at the values you list: `x(year, ticks = c(1952,
1972, 1992, 2007))` draws a tick at each value listed and nowhere else. And
`reverse = TRUE`, which reversed a position in 0.6.4, now reverses a color ramp,
a size or an opacity as well: `color(life, reverse = TRUE) + palette("viridis")`
paints the longest lives dark purple and the shortest yellow.

# gog 0.6.4 (2026-11-28)

An axis can now run from its high end to its low end. `reverse = TRUE` is
written on the binding, as a scale is, and only the direction changes: the
values, the ticks and the limits stay the same. `y(depth, reverse = TRUE)` draws
an icicle chart's first level at the top. In `polar()` a reversed radius puts
the high end at the center. A cluster tree now draws in `polar()`, its joins
bent into arcs, and `y(distance, reverse = TRUE)` puts its leaves on the rim.

A line, a step or a path can now take its width and its opacity from a column,
as it already took its color. These marks join many rows into one stroke, and
the width and the opacity change along it: each straight piece is drawn halfway
between the two rows it joins. `path + x(gdp) + y(life) + color(country) +
size(population)` draws each country's route wider as its population grows.
`opacity(year)` draws each route faint at its start and dark at its end, so its
direction shows without an arrow.

A line, a step or an area that counts can now lie on its side, as a bar could.
Write the column on `y`, and the count or the density goes on `x`:
`line * density + y(life)` draws the density curve running up the page. So a
marginal plot can draw one density curve above a scatter and another to its
right, each on the axis it shares with the scatter.

A facet can now nest one column in another. Crossing `country` with `continent`
draws a panel for every pair, so the ten most populous countries, in three
continents, make thirty panels. Twenty of them are empty, because each country
is in one continent only. `| facet(country, within = continent)` draws only the
pairs that exist: each continent gets a row of its own countries, with its name
written once above the row. Wilkinson calls this *nesting*, and the plot with
every pair a *crossing*.

# gog 0.6.3 (2026-11-12)

In Python and Julia, gog's own `ordered()` is removed, and Julia's `Ordered`
type is removed as well. A category order is now declared with the type that
each language, or its table package, already has for categories. In Python,
write the column as a pandas `Categorical` or a polars `Enum`; in Julia, as a
`CategoricalArray`. gog reads the order from the column, and when the levels
list every value in it, the plot is the one `ordered()` drew. JavaScript has no
type for categories, so it keeps `ordered()`, and R keeps its factor.

A network in three dimensions is now written with `space()`, as every other
plot in a cube is: `edge * layout(exporter, importer) + space(turn = 35, tilt =
20)` draws the cube that `network(turn = 35, tilt = 20)` drew, from the same
angles. `network()` is always flat. An angle written on it is refused, and the
message gives the `space()` call to write instead, so code that turned a
network with `network()` must change.

A profile can now run down the page as well as across it, as a dot plot or a
bar chart can. With the category on `y`, `line`, `step`, `area` and `ribbon` are
read from top to bottom: `line * mean + x(life) + y(continent)` joins one mean
for each continent, and `line + x(cm) + y(measurement) + group(flower)` draws
one profile for each flower.

A waterfall chart is now one setting of `cumulative`, the running total:
`bar * cumulative(start_from = "previous") + x(item) + y(amount)` starts each
bar at the total before it, so each bar's length is its item's own amount.
`total = TRUE` adds a closing bar after the last item, from zero to the final
running total, which gog computes. The table needs only the items and their
amounts. `cumulative` also writes a column, `direction`, so `color(direction)`
gives the increases, the decreases and the closing bar a color each.
`stack(baseline = "center")` draws a funnel too, directly from a table of
stages and counts.

Three marks now take each stroke's width and opacity from its own row. On
`edge`, `interval` and `rule`, each row is one whole stroke, so `size` and
`opacity` map a column there, as they do on a point:
`edge * layout(exporter, importer) + size(billions) + network()` draws a wider
stroke for a pair that trades more, and the legend shows a short line at each
width. `line`, `step` and `path` keep one width for the whole layer.

Two kinds of plot on a log scale are now drawn instead of refused. A fitted
line on a log `y` is fitted to the logarithms, so
`line * straight + x(year) + y(population, scale = "log")` is a straight line on
the page: growth by a fixed percentage. And `z` takes a log scale in the cube:
`z(population, scale = "log")` spaces 1M, 10M, 100M and 1B evenly up the axis.

# gog 0.6.2 (2026-10-16)

A plot can now be saved as a picture for a report. `save_png(p, "plot.png")`
saves it as a PNG at twice its size, sharp on a slide or in a document, with
no other program installed. Two new label words, `subtitle()` and `caption()`,
add a line under the title and a line at the bottom of the picture for the
source of the numbers. And an axis or a legend can write its numbers as a
percent (`y(proportion, percent = TRUE)`), with each tick's own K, M, B or T
(`short = TRUE`), or to a set number of places (`decimals`).

On a web page, resting the pointer on a point, a bar or a text label of a flat
plot now shows a small card with the values of its row, on a plot without
`brush` too. The card
lists the columns the sentence names, each value written the way the sentence
asks. To do this the page carries the table, if it has 20,000 rows or fewer. A
web page with many plots, or several notebooks open in one JupyterLab window,
now starts gog's browser engine once. Before, the browser could run out of
memory, and the cubes stopped turning with no message. And a cube can show the selection of a flat plot beside it. When
both read the same table and both name a `brush`, a drag across the flat plot
selects rows, and the same rows keep their color in the cube.

Two new transforms fit the least-squares line. `line * straight` draws the
simple linear regression line, the one R's `lm(y ~ x)` fits, one line per group
when a channel splits the rows. `ribbon *
straight_band` draws its confidence band, the band R's `predict(interval =
"confidence")` gives. On a log `x` axis the line is fitted to the logarithm of
`x`, so it stays straight on the page. On a log `y` axis both are refused,
because a line fitted in the data's own units would be drawn there as a curve.

Every function and every word of the grammar now has help in all four
languages, with an example that runs. Ask for it with `?bin` in R and Julia and
`help(bin)` in Python; a JavaScript editor shows it beside `bin`. The JavaScript
package also includes TypeScript types, so a TypeScript project gets the same
help, and a misspelled option is an error before the code runs.

# gog 0.6.1 (2026-10-14)

A new function, `save_json()`, saves what the engine reads to draw a plot: the
sentence, and every value of each column the sentence names. The engine needs
only that file to draw the same plot, byte for byte, so it is the file to attach
to a bug report. `save_json(p, "plot.json")` writes the file even for a plot gog
refuses. Read the file before you share it, because it holds your data. The form
for reporting a bug on GitHub now asks for this file.

Some sentences that 0.6.0 drew are now refused, because the plot they drew was
not the plot they asked for. In the cube, `dodge`, `stack` and `jitter` changed
nothing, and bars that share a cell of the floor were drawn inside one another.
Under `stack`, two rows of one group at one position were drawn over each other.
A `surface` kept only one of two rows at the same crossing. Each refusal says
what to change, and most name a sentence that draws. If a script that ran under
0.6.0 now stops with a refusal, the plot it drew did not show what its sentence
asked for.

# gog 0.6.0 (2026-10-12)

A new transform, `cumulative`, draws a running total: each value added to the
ones before it, along the axis. `line * cumulative + x(year) + y(sales)` draws
the sales so far, `step * bin * cumulative + x(life)` the number of countries up
to each life expectancy, and with `color()` each group adds up its own total.
`cumulative(share = TRUE)` ends every group's total at 1, so
`step * count * cumulative(share = TRUE) + x(life)` draws the empirical
cumulative distribution function (ECDF).

A bar chart that counts its rows can now print each count on its bar. `bar *
count` writes the number of rows in each bar into a column called `count`, and a
`text` layer derived by the same transform prints that column on the bar:
`bar * count + x(continent) + text * count + label(count)`. The same column can
size a point or make a bar fainter, as in `point * count + size(count)`. `bin`
and `proportion` work the same way. `order()` takes the column too:
`order(count, desc = TRUE)` sorts the bars so the most common category comes
first, and `order(proportion)` sorts the bars by their shares.

Plots joined by `|` and `/` now have one name: an *arrangement*. The book used
to call them a page, a word it also uses for the web page and for the flat
surface a plot is drawn on. Every message, printed summary and chapter now says
arrangement, and the type Python, Julia and JavaScript export is `Arrangement`,
where it was `Page`. In R the class is `gog_arrangement`. The sentences you write
do not change.

A brush now works on bars that each draw one row, side by side or not. The brush
dims the bars outside its bound and leaves every bar at its own width, so you
select those bars the way you select points. A bar with a statistic, such as
`bar * mean`, still refuses a brush, because each of its bars stands for many
rows. `bar` and `point` now accept `group` when the layer has a statistic or
`dodge`. `bar * mean * dodge + group(era)` draws one bar for each era without
coloring them, which suits a plot where another layer, such as colored error
bars, already shows the eras.

You can now choose how much empty space a bar leaves beside it. `style(gap = 0)`
makes bars touch, and `style(gap = 0.5)` leaves half of each bar's slot empty.
On dodged bars, `gap` is measured inside each bar's part of the slot, and by
default it is now a fifth, so two dodged bars that differ only in pattern no
longer merge into one block. A box takes the same setting, and keeps its
usual width unless you set it. An arrangement of plots has a gap of its own:
`theme(gap = )` sets the space between its plots, in pixels. The histogram
beside a scatter is also drawn closer to it now, because it no longer keeps
room for an axis that the scatter draws.

Two plots in one arrangement can now show the same column on different scales,
which is the usual way to show what a log scale does. An arrangement used to refuse a linear
`gdp` axis beside or above a log `gdp` axis. Now each plot keeps its own scale
and draws its own axis. Two plots that state different `limits` for one column
do the same. Plots that read a column the same way still share one scale, as
before. Name each axis with `x_label()`, because gog does not write the scale
into an axis label.

# gog 0.5.2 (2026-10-05)

A line now breaks where a value is missing. As before, a row with no `y` value
is left out of the plot. The line used to join the rows on either side of it
with a straight segment, which showed values nobody measured. A `line`, an
`area` and a `step` now stop before the gap and start again after it. A `path`
breaks the same way at a missing `x` or `y`. A row that is missing only its
color is still left out, and the line does not break there.

Every region in a treemap now has its name inside it. A name too large for its
rectangle is drawn smaller, at the size that fits, so the Nest chapter's
treemap of 142 countries names all 142. In a sunburst, a name too wide for its
sector first turns, to run along the sector's radius or along its arc,
whichever fits more of it. A name that still does not fit is drawn smaller.
`style(angle = 0)` keeps every sunburst name upright and at full size, as in
0.5.1.

# gog 0.5.1 (2026-10-04)

The R package now needs less memory to install. On Linux the install compiles
the engine, and it now compiles one part at a time. If the machine still has too
little memory, as some Posit Cloud projects do, the install says so and gives the
R code that downloads the engine already built, so nothing has to be compiled.
The R package also carries the browser engine already built, so on Linux its
3-D plots turn and its brushes move, even with a Rust that cannot build for
WebAssembly. Every plot's picture is the same as in 0.5.0, in all four
languages.

# gog 0.5.0 (2026-10-03)

Two columns that name one set of places now draw the arc diagram and the chord
diagram. `flow(exporter, importer, shared = TRUE)` gives each country one slot,
whichever column names it, as long as everything the country exports and
imports. The slot shows its exports first and its imports after them, shaded,
so a reader can tell the two apart where the bands meet it. Flat, each band
arches from one country to another along one axis, and the countries' names
stand under it. Add `polar()` to the same sentence,
and the axis bends into a ring: each band curves toward the center of the
circle. A flow can also be brushed now.
`brush(name, at = "China")` keeps every band that leaves or reaches China and
dims the rest, and in the browser a click on a country's slot selects that
country instead.

The Sankey diagram is drawn from a table of links.
`flow(source, target, layered = TRUE)` puts each place in a layer computed from
the links, so a band can skip a layer and a flow can stop early: in a
household's budget, taxes come one step after the income while the energy bill
lies three steps on. Click a place, or write `brush(name, at = ...)`, to keep
that place's own links.

A plot's legends can now sit on any side of it. `theme(legend = "bottom")`
places each legend's entries side by side under the plot, so the panel gets
shorter instead of narrower. The legend of a continuous color is drawn
horizontally. `"top"` and `"left"` are the other two sides, and `"right"` is
still the default. `theme(legend = )` only chooses the side: to leave one
legend out, write `legend = FALSE` on its channel, as before.

# gog 0.4.1 (2026-10-01)

On Linux the R package builds its engine from source, using the version of Rust
already installed. It now builds with Rust 1.75 or newer, the version that Ubuntu
22.04 and 24.04 provide, so the usual install command works there as it is. gog
0.4.0 needed Rust 1.89 without saying so, and on those machines the install
stopped with an error about a lock file. If every version of Rust that the
install finds is too old, it now stops before building. The message names each
version found, the version needed, and the command that installs a newer one.
Plots draw exactly as they did in 0.4.0, in all four languages.

# gog 0.4.0 (2026-09-30)

A `smooth` line can now carry its confidence band. `smooth_band` is to `smooth`
what `confidence` is to `mean`, so `ribbon * smooth_band + line * smooth` draws
the fitted curve inside its band. The level is 0.95 unless you name another, as
in `smooth_band(0.99)`. It needs five rows in each group, because with fewer
the curve passes through every row and nothing is left to measure the band
from.

Several sentences gog used to refuse now draw. Over a category, `point * dodge`
is a beeswarm: each point moves across its slot only as far as it must to clear
its neighbors, so the outline of each swarm shows its group's distribution.
`text` takes a halo, a band of color under its letters set with
`style(border_color =, border_size =)`, so a name stays readable over lines and
dense points. A `surface` takes `quantile`, as it already took the other
summaries. An atom written after a facet, as in `plot | facet(g) + title("A
title")`, now draws in all four languages.

Colors and legends follow what you name. `palette(c(Asia = "tomato", Europe =
"steelblue"))` gives each category the color written beside it, whatever order
the rows arrive in, and a misspelled name is answered with the category it was
probably meant to be. `legend = FALSE` on a channel keeps the channel and leaves
its legend out, for a plot that already names its categories on an axis or
beside its marks.

There is one way to write the drawing to a file. `save_svg(plot, "plot.svg")`
writes it in all four languages, byte for byte what `render_svg()` returns, and
a plot gog refuses leaves a file already at that path untouched. It replaces
`save()` in Python, JavaScript and Julia, where `save()` now refuses and names
it.

On a web page, a selection reaches more plots. A brush moves across an
`interval` or a `zone` placed by `bounds`, and a brushed plot in the cube or on
the globe reports what its bound caught. Plots on one page that read one table
count each row once, and the same plot twice on one page keeps its own controls
and textures.

# gog 0.3.0 (2026-09-20)

Every plot with a y axis name looks different, and that is the headline rather
than a side effect. gog had been drawing two conventions at once: the y name sat
horizontally above the panel while the x name sat centered beside its own axis,
so there was no rule a chapter could state. Now one property states it for both.
By default each name is centered along its own axis, which turns the y name
through ninety degrees and gives the panel back the band the horizontal one
used. `theme(axis_label = "end")` asks for the other convention, both names at
their axis's far end and horizontal, so nothing on the plot is read sideways.

The three vocabularies that answer *which one?* grew, and each stopped where its
own geometry runs out. `shape` draws seven glyphs rather than five, gaining a
star and a wye, which completes the symbol family it had been drawing part of. A
stroke's `pattern` gains `dotdash` and `longdash` for five, and a fill's gains
`stripes` for six. `stripes` fills the hole the other five already made: one
diagonal is a hatch, both are a crosshatch, both orthogonals are a grid, and
nothing drew a single orthogonal until now. A glyph shows its whole silhouette
at ten pixels, a fill is the largest thing on the panel, and a dash reads only
where enough uninterrupted line is visible, which is why the three counts
differ.

A vocabulary that runs out now says so. Map a column with more categories than
there are kinds and the set starts over, so two categories draw the same glyph
and look like one group. gog names the count, the limit and two ways out, and
draws the plot anyway, because it is legal and the grammar does not forbid what
it can draw.

Julia installs an engine. A plot is drawn by a compiled binary, and the Julia
package was the one of four that shipped none, so `Pkg.add` used to give a
reader a package that loaded and then refused on their first plot with
instructions to install Rust. It now arrives as an artifact, which is how a
Julia package distributes a binary, so the install is one command and there is
nothing to build.

# gog 0.1.0 (2026-08-18)

The version leaves 0.0.x because the vocabulary grew rather than the count of
things that work. Four families arrived at once, and one of them added the
fourteenth mark, which is the largest change this grammar makes.

A table of relations is now a picture. `edge * layout(from, to) + network()`
reads the two endpoint columns of an edge table, computes a position for every
name in the engine, and draws one stroke per row. Three marks read the one
layout, so the connections, the nodes and their names always agree about where
everything sits, and the layout hands each node its `degree` so `size(degree)`
draws the busiest largest. Nothing in the table says where a node belongs;
saying it is what the layout is for. State a viewing angle and the same layout
is computed in a cube you can turn.

The earth is round again. `globe()` takes the longitude and latitude a map
takes and stands them on a sphere, where a route bends along a great circle, a
rule holds a whole meridian, and a country the horizon cuts is closed along the
edge of the disk. Half the earth faces away from any view, so the plot says how
many rows it hid rather than letting you take what you see for everything. A
bar here stands on the radius, the one axis a sphere has to spare.

A magnitude can be followed through its stages. `ribbon * flow(class, sex,
survived) + y(n)` draws each path as a band as thick as its count at both ends,
which is the picture the world calls a Sankey diagram. One table, one row per
path, and the totals match at every stage because the shape of the input makes
them.

Things that are alike can be put beside each other. `path * cluster(amount,
over = nutrient)` joins the two closest leaves, then the next two, and draws
the tree; `zone * cluster(over = nutrient)` keeps the tiles and takes the
tree's order. Compose them and a clustered heatmap is three plots and two
operators rather than a figure type of its own.

Labels now rest where there is room. `text * repel` pulled every name back
toward a starting place above its dot, so a crowd of them stacked into a column
whatever the picture underneath looked like. Each label now settles on
whichever side of its point has space. The finding, the measurements against
ggrepel, and the shape of the fix came from a reader, and it is the first
outside contribution to this grammar.

JavaScript can hand a page a plot the reader can turn. `html_block()` returns
the picture wrapped for a web page, with the controls under it and the browser
engine that turns a cube or a globe. The other three languages answer that
question through their notebook's own display hook and never needed a name for
it.

# gog 0.0.5 (2026-08-12)

A plot that plays can be stopped and stepped. Three buttons sit on the same line
as the zoom and the camera, and they move the clock rather than the plot: step
back, stop or start, step forward. Stepping stops the clock, because a running
one would carry you off the frame you asked for. The ends join up, so stepping
back from the first frame reaches the last, which is what the sequence already
does when it loops. Stop the clock and the camera saves the frame you stopped
on. The grammar grew no word for any of it, so a sentence is unchanged and a
printed sequence is still its first frame.

The warnings were always written; now you can read them. gog reports what it had
to assume on the way to a picture, and those reports went to standard error,
which a notebook and a browser do not have. Rows a log axis could not place, a
custom palette with the wrong number of colors, and a many-row line with no
`group` all warned into nothing for anyone not working at a command line. The
same words now travel with the drawing. `save_gif()` had the same hole from the
other side, building every diagnostic and then dropping the list, so a written
file was silent about what it assumed.

One missing value no longer erases a bar. A single non-finite value in
`bar * mean + x(category)` turned that whole category into nothing, while the
same transform without an `x` quietly dropped it instead, so the same data gave
two different answers depending on how it was grouped. Every keying now drops
non-finite values the same way, and a group with nothing finite draws nothing
rather than something wrong. A value pushed outside its scale by a transform is
held at the scale's ends now, instead of asking for a negative radius or an
opacity above one.

One thing to know before you upgrade. `book_table()` is now `gog_table()`, and
there is no alias. Change the call and nothing else: the arguments, the table
names and everything it returns are the same. The old name did not say which
package it came from, which mattered once `god` arrived with a helper of its
own doing the same job for its own book.

# gog 0.0.4 (2026-08-05)

Clicking a mark keeps its row on the plot. Hovering reads one row and forgets it
as soon as you move, so two rows could never be compared. A click leaves a card
that stays, and dragging the card moves it clear of the crowd it names while a
line stretches back to the point. On a plot that plays, a card waits for its own
moment and comes back each time the loop returns to it. The camera saves the
cards where you put them.

Labels that overlap move apart. `text * repel` is the fourth collision modifier,
beside `dodge`, `stack` and `jitter`, and the first whose collision is made of
ink rather than of position: two words overlap where their points never did.
Every label ends up outside its own dot, and one that moved far keeps a thin line
back. The placement uses no random numbers, so one specification always draws the
same picture.

Three more statistics have plain names. `deviation` is the spread of the data, as
`confidence` is the uncertainty of the mean. `quantile(p)` reduces a group to the
value at one probability, so `line * quantile(0.9)` is a service level or a
growth chart. And `range(0.25, 0.75)` names a band by its two ends, so an
interval is the middle half and two ribbons at different widths are a fan chart.

One thing to know before you upgrade. In R, `range` now masks `base::range`,
because a transform that takes a parameter has to be a function. Write
`base::range(x)` for the smallest and largest of a vector. Python, Julia and
JavaScript are unaffected.

# gog 0.0.3 (2026-08-04)

A plot that moves can leave the browser. `save_gif(plot, "wave.gif")` writes a
plot that binds `play()` as a file that plays, so a slide, a message or a post
gets the sequence instead of one still frame. Nothing has to be installed first,
and the frames come from the drawing the plot already made, so the file cannot
disagree with the picture beside it.

A page of plots can say how big it is. `theme(width =, height =)` sizes a
composed figure the way it already sizes a single plot, so two cubes set side by
side stop coming out small with bands of nothing above and below them. Cubes on a
page turn as well, and one drag moves every panel while each keeps the angle its
own sentence asked for.

# gog 0.0.2 (2026-08-03)

Four packages, one grammar, and the first release all of them share.

`query()` binds a table that lives in a database rather than in memory, and the
sentence you write does not change. `brush()` selects rows by dragging across a
plot, and one drag reaches every plot on the page that names the same column.
`map()` is a coordinate space for longitude and latitude, so a region with a
value is a choropleth. `book_table()` fetches any of the manual's example tables
by name, so an example runs without writing a data reader first.

Every plot in a browser now carries controls: zoom in, zoom out, fit, grab to
pan, and save as a PNG. A plot in the cube turns under the mouse, and hover reads
the row beneath the pointer.
