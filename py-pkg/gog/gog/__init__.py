"""gog — A Grammar of Graphics, spoken from Python.

A plot is a sentence: a table, a mark, and the channels that bind the mark to
the table's columns.

    from gog import *

    gapminder = {"gdp": [...], "life": [...], "continent": [...]}
    p = data(gapminder) + point + x(col.gdp, scale="log") + y(col.life) + color(col.continent)
    save_svg(p, "life.svg")

The same sentence in R is `data(gapminder) + point + x(gdp) + y(life) +
color(continent)`. One engine reads both: this package builds a
specification, and `gog-cli` draws it. Nothing about *what a plot means* is
decided in this package.

Two things are specific to Python.

**A column is `col.name`.** In Python a bare name such as `gdp` is a
variable, and in this grammar a plain string is a *value*
(`style(color="tomato")`, `title("...")`), so the accessor is what keeps
"which column?" and "which value?" apart — see
`gog/columns.py` for why the four characters earn their place.

**`from gog import *` shadows six builtins** — `bin`, `sum`, `min`, `max` and
`range` are transforms here, and `map` is the projected coordinate space. That
is the same ruling the R package makes when it masks `base::range` and
`base::sum`: a DSL keeps its own vocabulary, and the
alternative is a grammar that reads `gog.bar * gog.bin + gog.x(...)`. Where a
module needs both, import the package instead (`import gog`) and spell the
sentence with the prefix, or re-import the builtin you need
(`from builtins import sum`).
"""

from .atoms import (
    area,
    bar,
    bin,
    bounds,
    box,
    caption,
    brush,
    card,
    cluster,
    color,
    colour,
    confidence,
    count,
    cumulative,
    density,
    contour,
    deviation,
    dodge,
    edge,
    facet,
    floor,
    flow,
    globe,
    group,
    interval,
    jitter,
    label,
    layout,
    line,
    map,
    max,
    mean,
    median,
    min,
    nest,
    network,
    opacity,
    order,
    palette,
    partition,
    path,
    pattern,
    play,
    point,
    polar,
    proportion,
    quantile,
    range,
    repel,
    ribbon,
    rule,
    shape,
    size,
    smooth,
    smooth_band,
    space,
    stack,
    standard_error,
    step,
    straight,
    straight_band,
    style,
    subtitle,
    sum,
    surface,
    text,
    theme,
    title,
    x,
    x_label,
    y,
    y_label,
    z,
    z_label,
    zone,
    color_label,
    size_label,
    shape_label,
    pattern_label,
    opacity_label,
)
from .columns import col
from .errors import GogError
from .render import render_svg, save_gif, save_json, save_png, save_svg
from .spec import Arrangement, Plot, data, query
from .tables import gog_table

# The seventh place a version is declared, and the one that hides: the other six
# are manifests a release process reads, this one is *code a user reads*. It sat
# at `0.0.0.dev0` while `pyproject.toml` said `0.0.1`, so every built wheel
# carried metadata and a `__version__` that disagreed — caught only because an
# upgrade in a venv reported the old number back. `test_basic.R`'s drift guard
# now covers this file too; it did not at first, because the guard enumerated
# manifests and this is source.
__version__ = "0.6.8"

__all__ = [
    # the table
    "data",
    "query",
    "col",
    # marks
    "point",
    "line",
    "path",
    "rule",
    "zone",
    "area",
    "bar",
    "step",
    "interval",
    "box",
    "brush",
    "card",
    "ribbon",
    "surface",
    "text",
    # transforms
    "bin",
    "smooth",
    "smooth_band",
    "straight",
    "straight_band",
    "count",
    "density",
    "contour",
    "deviation",
    "standard_error",
    "sum",
    "mean",
    "median",
    "max",
    "min",
    "proportion",
    "cumulative",
    "quantile",
    "range",
    "confidence",
    "bounds",
    "partition",
    "cluster",
    "dodge",
    "stack",
    "jitter",
    "repel",
    "floor",
    # positions and spaces
    "x",
    "y",
    "z",
    "space",
    "polar",
    "nest",
    "network",
    "globe",
    "map",
    # channels
    "color",
    # exported only to be refused: the British spelling names its fix
    "colour",
    "group",
    "size",
    "shape",
    "opacity",
    "label",
    "layout",
    "pattern",
    "play",
    # settings and plot-level atoms
    "style",
    "theme",
    "order",
    "edge",
    "facet",
    "flow",
    "palette",
    "title",
    "subtitle",
    "caption",
    "x_label",
    "y_label",
    "z_label",
    "color_label",
    "size_label",
    "shape_label",
    "pattern_label",
    "opacity_label",
    # rendering
    "render_svg",
    "save_gif",
    "save_json",
    "save_png",
    "save_svg",
    "Arrangement",
    "Plot",
    # the book's example tables
    "gog_table",
    "GogError",
]
