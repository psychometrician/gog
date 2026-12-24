# GrammarOfGraphics.jl

Draw a plot by describing it. You name a table, a mark to draw (points, bars,
lines and so on), and which column goes to which part of the picture. That is
a specification, and `GrammarOfGraphics` draws it as an SVG. It is gog's Julia
package. In R and Python the package is named `gog`, and on npm
`grammar-of-graphics`.

One engine, written in Rust, does the drawing for R, Python, Julia and
JavaScript. You write the specification in your language's own syntax, and the
engine draws the same picture from it in all four, byte for byte.

## Why you might want this

**One vocabulary instead of many chart types.** There is no `histogram()`
function, so there are no arguments that belong to a histogram alone. The
whole vocabulary fits on one page, and each chart type is a combination of
words from it. A histogram is `bar * bin`: the `bar` mark joined to the `bin` transform,
which counts the rows in each interval. Keep `bin` and change `bar` to
`line`, `area` or `step`, and the same counts are drawn as a line, a filled
area or a staircase. You learn each word once, and it works the same way in
every plot.

**It says no, and says what to write instead.** If you write something the
grammar has no meaning for, the package refuses it, and the message says what to
write instead. It never accepts part of what you wrote and then ignores it, so
a plot that is drawn shows everything you wrote.

**The same picture from four languages.** A colleague who works in R,
Python or JavaScript writes the same specification in that language's syntax, and
gets the same file, byte for byte. So a team that uses different programming
languages can still work on one plot.

**A plot is a specification, not drawing code.** What you build is a
specification, and the engine draws it. So you can save one to a file, compare
two of them, create one from another program, or send one over a network. That is harder in a library where a plot exists only as an object
in your running session.

**Things that usually need a second package are already here.** Three
dimensions, animation, brushing (selecting rows and dimming the rest),
circular layouts, maps, networks, treemaps, flow diagrams and contour maps are
all part of the same vocabulary. None of them is an add-on with a syntax of
its own.

## Install

```julia
using Pkg; Pkg.add("GrammarOfGraphics")
```

The package is in the [General registry][registration], so this one command
installs everything.

**The engine comes with the package.** A plot is drawn by a compiled Rust
program, the engine. `Pkg.add` downloads the engine built for your computer as
an [artifact][artifacts], which is how a Julia package delivers a program it
needs. You do not build anything or set any environment variable. The same
artifact holds a copy of the engine compiled for web browsers. In a notebook,
that copy lets you turn a 3-D plot and drag a brush.

If you want to change the engine rather than use it, the book's
[Julia chapter][jl-chapter] shows how to work from a copy of the source
repository.

[artifacts]: https://pkgdocs.julialang.org/v1/artifacts/

[registration]: https://github.com/JuliaRegistries/General/tree/master/G/GrammarOfGraphics

## Your first plot

```julia
using GrammarOfGraphics

gm = (gdp = [1000.0, 8000.0, 30000.0],
      life = [52.0, 68.0, 79.0],
      continent = ["Africa", "Asia", "Europe"])

p = data(gm) + point + x(:gdp, scale = "log") + y(:life) + color(:continent)
save_svg(p, "life.svg")
```

Read that aloud: *"Given gm: points, x is gdp on a log scale, y is life, color
by continent."* gog calls a line of code like this a sentence, and each part of
it becomes one phrase of what you read aloud. So you can say a plot in words
first, and then type it.

A table is a named tuple of columns, as above, or any object that supports
the `Tables.jl` interface. So a `DataFrame` works, but the package does not need
DataFrames.jl.

`save_svg()` writes an SVG, which stays sharp at any size. For a document or a
slide, `save_png(p, "life.png")` saves the same plot as a PNG picture of 1600
by 1200 pixels.

Every name has help with an example that runs, such as `?point` or
`?save_png`.

When a plot does not draw as you expect, `save_json(p, "plot.json")` saves what
the engine reads to draw it: the sentence, and every value of each column the
sentence names. The engine draws the same plot from that file, so attach the
file to a bug report. Read it before you share it, because it holds your data.

## The cheatsheet

The words you use most often fit on one two-page sheet, with every example
written in Julia. Every plot on the sheet is drawn by the engine from the code
beside it. Click the picture to download the whole sheet as a PDF, for US
Letter paper in landscape.

<a href="https://github.com/psychometrician/gog/raw/main/cheatsheets/gog-cheatsheet-julia.pdf"><img src="https://raw.githubusercontent.com/psychometrician/gog/main/images/cheatsheets/julia.png" alt="The first page of the Julia cheatsheet: a column on how a sentence is written, then three columns of small plots, each beside the Julia code that draws it." width="480"></a>

The same sheet is written in [R](https://github.com/psychometrician/gog/raw/main/cheatsheets/gog-cheatsheet-r.pdf), [Python](https://github.com/psychometrician/gog/raw/main/cheatsheets/gog-cheatsheet-python.pdf) and [JavaScript](https://github.com/psychometrician/gog/raw/main/cheatsheets/gog-cheatsheet-javascript.pdf).

## Five plots, five sentences

Each picture below was drawn from the code under it. Each example downloads
its table from the website of [the book][book], gog's online manual, with
`gog_table()`. So the code runs without changes on a computer that is
online. Click a picture to open its page in the book, where you can turn the
3-D plots with the pointer.

The examples assume you have already run `using GrammarOfGraphics`.

### Storms of hurricane strength, by calendar month

<a href="https://psychometrician.github.io/gog-book/play.html#frames-on-the-globe"><img src="https://raw.githubusercontent.com/psychometrician/gog/main/images/showcase/hurricanes.gif" alt="An animated globe, dark blue, turned toward the western Pacific. Each frame is one calendar month, from January to December. It draws the track of every storm of hurricane strength in that month, in any year from 1980 to 2025, colored by strength category: 1 or 2, 3 or 4, and 5." width="720"></a>

```julia
using CategoricalArrays

cyclones = gog_table("cyclones")
cyclones["month"] = CategoricalArray(cyclones["month"];
                                     levels = ["Jan", "Feb", "Mar", "Apr", "May", "Jun",
                                               "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"])
world_borders = gog_table("world_borders")

p = data(world_borders) + zone + x(:lon) + y(:lat) + group(:country) +
    style(color = "#36486a") +
    data(cyclones) + path + x(:lon) + y(:lat) + group(:storm) + color(:category) +
    palette(["mediumvioletred", "darkorange", "gold"]) + style(opacity = 0.6) +
    play(:month) + globe(turn = 135, tilt = 10) +
    theme(background = "#050a14", grid = "none") +
    title("Every storm of hurricane strength, 1980 to 2025, by month")
save_gif(p, "hurricanes.gif")
```

### A volcano in three dimensions

<a href="https://psychometrician.github.io/gog-book/marks/surface.html#color-by-height-per-face"><img src="https://raw.githubusercontent.com/psychometrician/gog/main/images/showcase/volcano.png" alt="Maunga Whau, a volcano in Auckland, drawn as a 3-D surface in a cube. East and north run along the floor, and elevation goes up. The color goes from dark purple at the base to yellow at the summit." width="720"></a>

```julia
maunga_whau = gog_table("maunga_whau")

p = data(maunga_whau) + surface + x(:east) + y(:north) + z(:elevation) +
    color(:elevation) + palette("viridis") +
    z_label("Elevation (m)") + title("Maunga Whau, a volcano in Auckland")
save_svg(p, "volcano.svg")
```

### Trade between countries, as a chord diagram

<a href="https://psychometrician.github.io/gog-book/flow.html#the-chord-diagram"><img src="https://raw.githubusercontent.com/psychometrician/gog/main/images/showcase/chord.png" alt="A chord diagram: countries around a ring, each joined to its trading partners by bands as wide as the trade between them, colored by the exporting country." width="720"></a>

```julia
trade_partners = gog_table("trade_partners")

p = data(trade_partners) + x(:billions) +
    ribbon * flow(:exporter, :importer, same_places = true) + color(:exporter) +
    zone * flow(:exporter, :importer, same_places = true) +
    text * flow(:exporter, :importer, same_places = true) + label(:name) +
    polar() + title("Trade between countries, as a chord diagram")
save_svg(p, "chord.svg")
```

### Life expectancy against GDP per person

<a href="https://psychometrician.github.io/gog-book/play.html"><img src="https://raw.githubusercontent.com/psychometrician/gog/main/images/showcase/gapminder.gif" alt="An animated scatter plot of countries, with GDP per person on the x axis, on a log scale, and life expectancy on the y axis. There is one frame for every five years from 1952 to 2007. Points are colored by continent and sized by population." width="720"></a>

```julia
using GrammarOfGraphics: size   # `size` is also a function in Base

gm_all = gog_table("gm_all")

p = data(gm_all) + point + x(:gdp, scale = "log") + y(:life) +
    color(:continent) + size(:population) + play(:year) +
    x_label("GDP per person") + y_label("Life expectancy") +
    title("Life expectancy and GDP per person, 1952 to 2007")
save_gif(p, "gapminder.gif")
```

### A household's money, as a Sankey diagram

<a href="https://psychometrician.github.io/gog-book/flow.html#links-in-layers"><img src="https://raw.githubusercontent.com/psychometrician/gog/main/images/showcase/sankey.png" alt="A Sankey diagram of one month's money. Salary and side work flow into income, and income divides into taxes, housing, food, transport, leisure and savings. Housing, food, transport and leisure each divide again into smaller costs." width="720"></a>

```julia
budget = gog_table("budget")

p = data(budget) + y(:amount) +
    ribbon * flow(:source, :target, layered = true) + color(:source) +
    zone * flow(:source, :target, layered = true) +
    text * flow(:source, :target, layered = true) + label(:name) +
    title("A month of a household's money")
save_svg(p, "sankey.svg")
```

## What you can draw

**Marks** — points, lines, bars, areas, steps, error bars, boxes, ribbons,
text, paths, reference lines, shaded regions, surfaces in three dimensions, and
the links of a network.

**Ways to show a column** — position, color, size, shape, texture,
transparency, a text label, or a split into one series per group.

**Transforms, written into the sentence** — binning, counting, shares, sums,
averages, medians, quantiles, running totals, ranges, confidence intervals,
smoothing curves, least-squares lines, density estimates and the contour lines
of a value measured on a grid, and the layouts of treemaps, flow diagrams,
networks and cluster trees. The engine computes them,
so you do not compute them before you plot.

**Panels, spaces and animation** — small multiples in rows or columns, several
plots side by side or one above another, a circular (polar) space, a
three-dimensional cube, maps and globes, and animation with one frame for each
value of a column.

**Selection** — a brush selects the rows inside a range you give. Those rows
keep their full color, and the other rows are dimmed. In a web browser you can
also drag the brush with the pointer. On a flat plot, resting the pointer on a
point, a bar or a text label shows the values of its row, with or without a
brush. A mark that a transform moves or summarizes shows none.

**Words and numbers** — a title, a subtitle and a caption, a name for each
axis, and three ways to write a number: as a percent, short with K, M, B or T,
or with the number of decimal places you choose.

Chart types come from these words too: a pie chart is a stacked bar chart in
polar space, and a violin plot is a density drawn as a ribbon.

## Two things to know in Julia

**A column is written `:gdp`.** The colon tells the package that `:gdp` is a
column. A plain string is a value, as in `style(color = "tomato")`.

**Ten words share a name with Julia's `Base`.** They are `count`, `sum`,
`min`, `max`, `range`, `size`, `step`, `stack`, `map` and `floor`. In this package they
are words of the grammar. If you use one without importing it, Julia cannot
tell which one you mean and stops with an error. So import the ones you use:

```julia
using GrammarOfGraphics: count, sum, min, max, range, size, step, stack, map, floor
```

The import line also makes `?count` show this package's help. Without it,
`?count` finds no help at all; `?GrammarOfGraphics.count` works either way.

`mean`, `median` and `quantile` have the same problem if your session also
loads the `Statistics` standard library. Add them to the same import line to
say which one you mean.

## The book

The book is gog's full manual, free online. The engine draws every plot in it
each time the book is built, so no picture in it is a screenshot.

**<https://psychometrician.github.io/gog-book/>**

It is also in [Korean](https://psychometrician.github.io/gog-book/ko/).

If you prefer to learn by watching, [gog on YouTube](https://www.youtube.com/@gogmanager)
has video lectures and short videos with tips.

The book shows its examples in R, Python, Julia and JavaScript. To run an
example that uses one of the book's tables, read the table first, for example
`gapminder_2007 = gog_table("gapminder_2007")`. The book's
[Julia chapter][jl-chapter] lists what is particular to Julia.

## License

Apache License 2.0. See
[LICENSE](https://github.com/psychometrician/gog/blob/main/jl-pkg/GrammarOfGraphics/LICENSE)
and [NOTICE](https://github.com/psychometrician/gog/blob/main/jl-pkg/GrammarOfGraphics/NOTICE).

[jl-chapter]: https://psychometrician.github.io/gog-book/bindings/julia.html
[book]: https://psychometrician.github.io/gog-book/
