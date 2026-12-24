# spec.py — the plot under construction, and the four operators that build it
#
# The mirror of `r-pkg/gog/R/spec.R`. A `Plot` holds the in-progress
# specification plus the actual tables; `+` accumulates atoms left to right,
# `*` derives a layer from a mark and a transform, `|` and `/` facet.
#
# Python's operator precedence is R's for the four gog uses — `*` binds tighter
# than `+`, `+` tighter than `|`, and `/` sits with `*` — so the sentences read
# the same in both languages and mean the same thing, including the two places
# the precedence does real work:
#
#     data(df) + bar * bin + x(col.height)     `bar * bin` resolves first
#     plot | facet(col.a) / facet(col.b)       `/` resolves first, into a pair
#
# That is not luck, and it is worth stating because it is the part of the
# grammar most likely to be assumed rather than checked: `|` is the lowest of
# the four in both languages, which is what lets a whole plot sit to its left
# without parentheses.
#
# One thing R gives away that Python must do by hand: **`+` returns a new plot
# and never touches the old one.** R's copy-on-modify makes that free; here the
# spec is a mutable dict, so a shared `base` plot would grow a layer every time
# a variant was built from it, and `base + color(...)` would silently change
# what `base + size(...)` meant.

import copy
import sys
from typing import Any, Dict, List, Optional, Set, Tuple

from ._help import Help
from .columns import Column
from .errors import GogError
from .geo import check as check_geo, file_refusal
from .render import Query, html_of, refusal_block, render_svg, save, show, svg_block

# ---------------------------------------------------------------------------
# Atoms
# ---------------------------------------------------------------------------


# The five transforms whose names Python already uses for something else. R has
# a longer list against base R, twenty names such as `range`, `sum`, `data`,
# `text` and `order`, and answers it the same way: a DSL keeps its own
# vocabulary. What differs is that Python's are *builtins*, so the
# shadowing follows a star-import into the whole module rather than sitting in
# the search path — which makes saying so, at the moment it bites, part of the
# binding's job.
#
# `map` is the sixth: not a transform but the projected coordinate space, and
# the one whose shadowing Python reported itself, as a wrong number of
# arguments. So the list is kept once, in the order a message names it, and
# every message that names the shadowing reads it from here, which is what
# keeps a message from naming five of the six.
_SHADOWED_IN_ORDER = ("bin", "sum", "min", "max", "range", "map")
_SHADOWED_BUILTINS = frozenset(_SHADOWED_IN_ORDER)


def _shadowed(name: str, what: str, use: str) -> str:
    """The message for a builtin reached as gog's: what it is here, the whole
    list of names the star import shadows, and how to reach either one."""
    names = ", ".join(f"`{n}`" for n in _SHADOWED_IN_ORDER[:-1])
    return (
        f"gog: `{name}` here is {what}, not Python's builtin — "
        f"`from gog import *` shadows {names} and `{_SHADOWED_IN_ORDER[-1]}`. "
        f"For Python's: `from builtins import {name}`, or call "
        f"`builtins.{name}(...)`. For gog's, {use}."
    )


# What each mark needs to draw (ruled 2026-12-13): an offer a refusal makes is a
# sentence that draws, and `point + x(<column>)` was refused for twelve of the
# fourteen marks. Most need `x` and `y`; these need something else as well, or
# less. Each is drawn by a test in every binding. `box` is absent: it takes
# `whiskers`, so it is never called bare.
_MARK_USE = {
    "interval": "interval * range + x(<category>) + y(<column>)",
    "ribbon": "ribbon * range + x(<column>) + y(<column>)",
    "text": "text + x(<column>) + y(<column>) + label(<column>)",
    "rule": "rule + x(<column>)",
    "zone": "zone + x(<category>)",
    "surface": "surface + x(<column>) + y(<column>) + z(<column>)",
    "edge": "edge * layout(<from>, <to>) + network()",
}


def _bare_use(atom: "Atom") -> str:
    """A sentence that uses a bare atom as it is written. A transform joins a mark
    that takes it: `bar` refuses `repel` (a label's) and `floor` (a bar already
    has its place on the floor). A mark joins a plot with `+` and the positions it
    needs, and `bar * point`, offered for every mark until 2026-12-13, is refused."""
    if atom.kind == "mark":
        mark = atom.fields["mark"]
        return f"`{_MARK_USE.get(mark, f'{mark} + x(<column>) + y(<column>)')}`"
    name = atom.fields.get("transform") or atom.kind
    example = {"repel": "text", "floor": "point"}.get(name, "bar")
    return f"`{example} * {name}`"


class Atom:
    """An atom: one word of gog's grammar, such as a mark, a channel, a transform or a setting."""

    # `_help` is the text `help()` shows for one exported atom (`_help.py`): an
    # instance of a class with `__slots__` has no `__doc__` of its own to set.
    __slots__ = ("kind", "fields", "_help")

    def __init__(self, kind: str, **fields: Any) -> None:
        self.kind = kind
        self.fields = fields

    def __init_subclass__(cls, **kwargs: Any) -> None:
        # Each callable atom's class reads its instance's help the same way.
        super().__init_subclass__(**kwargs)
        cls.__doc__ = Help(cls.__dict__.get("__doc__"))

    def __repr__(self) -> str:
        if self.kind == "block":
            shown = ", ".join(_block_shown(a) for a in self.fields["atoms"])
            return (f"<gog block of {len(self.fields['atoms'])} atoms: {shown}. Join it to "
                    f"a plot to draw it: data(df) + point + x(col.a) + y(col.b) + block>")
        # A position or a space is held as `coord_x` or `coord_polar`, and is
        # named as it is written; `help(space)` prints this line first.
        name = (self.fields.get("mark") or self.fields.get("transform")
                or self.kind.removeprefix("coord_"))
        field = self.fields.get("field")
        return f"<gog {name}({field})>" if field else f"<gog {name}>"

    # -- `*` — derive a layer from a mark and a transform -------------------

    def __mul__(self, other: Any) -> "Atom":
        if not isinstance(other, Atom):
            raise GogError(
                f"gog: `*` combines a mark with a transform — `bar * bin`, "
                f"`line * smooth`. Got {type(other).__name__} on the right."
            )

        if self.kind == "mark" and other.kind == "transform":
            layer = Atom(
                "layer",
                mark=self.fields["mark"],
                transforms=[other.fields["transform"]],
                encodings={},
            )
            if self.fields.get("box") is not None:
                layer.fields["box"] = self.fields["box"]
            _carry(layer, other)
            return layer

        if self.kind == "layer" and other.kind == "transform":
            layer = Atom("layer", **copy.deepcopy(self.fields))
            layer.fields["transforms"] = list(layer.fields["transforms"]) + [
                other.fields["transform"]
            ]
            _carry(layer, other)
            return layer

        raise GogError(
            f"gog: `*` is not defined for {self.kind} * {other.kind}. "
            f"Use `*` to combine a mark with a transform, e.g. `bar * bin`."
        )

    # -- `+` — an atom with no plot to join --------------------------------

    def __add__(self, other: Any) -> "Plot":
        # `plot | facet(col.g) + title('t')`: `+` binds before `|`, so the atom
        # written after the facet reaches the facet first. It rides with the facet,
        # as `atom_then_facet` carries the mirror case, and the `|` that brings the
        # facet to its plot adds it after the facet: left to right, as written,
        # which is the sentence Julia and JavaScript already read. This refused,
        # saying where the atom went, while the other two bindings drew it. A table
        # rides along too, so that `| facet(col.g) + data(t)` is refused for where
        # it was written (`_after_facet_free`), not for having no plot.
        if self.kind in ("facet", "facet_pair") and isinstance(other, (Atom, Plot)):
            return Atom("facet_then_atom", facet=self, atoms=[other])
        if self.kind == "facet_then_atom" and isinstance(other, (Atom, Plot)):
            return Atom("facet_then_atom", facet=self.fields["facet"],
                        atoms=self.fields["atoms"] + [other])
        # Atoms joined with no table make a block, which joins a plot later.
        if isinstance(other, Plot):
            raise GogError(_block_with_data())
        if isinstance(other, Atom):
            return _block_join(self, other)
        raise GogError(
            "gog: these atoms have no plot to join — the sentence starts with the "
            "data: `data(df) + point + x(col.a) + y(col.b)`."
        )

    def __radd__(self, other: Any) -> "Plot":
        # `df + point`: a table on the left. Python asked the atom because a
        # dict and a DataFrame both decline `+` with an unknown type, which is
        # what lets the answer say what to write instead of Python's
        # "unsupported operand type(s)".
        raise GogError(
            "gog: a plot starts with `data()`, which names the table — columns are "
            "`col.<name>` and the nearest named table wins, so the name matters. "
            "Write `data(df) + " + str(self.fields.get("mark", "...")) + " + ...`."
        )

    # -- `|` and `/` — facet -----------------------------------------------

    def __or__(self, other: Any) -> "Atom":
        return _facet_join(self, other, "col", "|")

    def __truediv__(self, other: Any) -> "Atom":
        return _facet_join(self, other, "row", "/")

    # -- calling an atom that takes no parameters ---------------------------

    def __call__(self, *_args: Any, **_kwargs: Any) -> "Atom":
        """A bare atom is not a function — and one such mistake is Python's own.

        `from gog import *` puts five transforms over five builtins, so a module
        that speaks the grammar and then writes `range(10)` reaches gog's
        transform and gets "'Atom' object is not callable", which names neither
        the cause nor the fix. Since the atom knows its own name, it can say
        both. (`bin(30)` is the one that cannot be caught: it is a legal call on
        gog's transform, so the shadowing is silent there — the cost stated in
        the package docstring.)
        """
        name = self.fields.get("transform") or self.fields.get("mark") or self.kind
        if name in _SHADOWED_BUILTINS:
            raise GogError(_shadowed(name, "gog's transform", f"use it bare: `bar * {name}`"))
        # `floor` is not a builtin but `math`'s, and `from gog import *` replaces
        # one imported from `math` before it, so a number here meant Python's
        # (ruled 2026-12-13, as R's `contour(volcano)` names `graphics::contour()`).
        if name == "floor" and (_args or _kwargs):
            raise GogError(
                "gog: `floor` here is gog's transform, not `math.floor` — "
                "`from gog import *` replaces a `floor` imported from `math` before "
                "it. For Python's: `math.floor(...)`. For gog's, use it bare: "
                f"{_bare_use(self)}."
            )
        raise GogError(
            f"gog: `{name}` takes no parameters — use it bare, e.g. {_bare_use(self)}."
        )


Atom.__doc__ = Help(Atom.__dict__["__doc__"])


class CallableAtom(Atom):
    """An atom that is usable bare and also takes parameters.

    `bar * bin` and `bar * bin(30)` have to reach the same code path, the way
    they do in R — where a transform used bare arrives as the function itself
    and `*` calls it with its defaults. Python has no such hook, so the atom
    carries its own defaults and calling it returns a configured copy. The atom
    *is* the bare form; `__call__` is the parameterized one.
    """

    __slots__ = ()

    def __call__(self, *args: Any, **kwargs: Any) -> Atom:  # pragma: no cover
        raise NotImplementedError


def _carry(layer: Atom, transform: Atom) -> None:
    """Move a transform's parameters onto the layer, where the engine reads them.

    `bin`'s count, `density`'s bandwidth, `range`'s two band ends,
    `confidence`'s level, `smooth`'s and `straight`'s count of places, `jitter`'s
    amount, `stack`'s share flag and baseline, `dodge`'s direction, `cumulative`'s share and start_from, and `bounds`'
    column names ride the *layer*
    on the wire
    (`layer.bin`, `layer.density`, …), not the transform list — the transform
    list is names only. Absent parameters attach nothing, so a bare
    `bar * bin` stays on Sturges' rule and a bare `interval * range` on the
    extremes.
    """
    name = transform.fields["transform"]
    if name not in ("bin", "density", "contour", "range", "confidence", "smooth", "straight",
                    "smooth_band", "straight_band", "deviation", "standard_error",
                    "quantile", "jitter", "stack", "dodge", "cumulative", "bounds", "partition",
                    "flow", "layout", "cluster"):
        return
    params = {
        key: value
        for key, value in transform.fields.items()
        if key != "transform" and value is not None
    }
    if params:
        layer.fields[name] = params


# ---------------------------------------------------------------------------
# data() — the table, and its name
# ---------------------------------------------------------------------------


def _name_in_caller(frame_object: Any, depth: int) -> Optional[str]:
    """The variable the caller passed, found by identity in its own frame.

    Law 4 rests on the table having a name: "nearest table wins" resolves *by
    name*, so a table whose name was lost cannot be referred to again and two
    that lost theirs collide. R reads the name off the expression with
    `substitute()`; Python has no expression to read, but it does have the
    caller's frame, and the object the caller just handed over is almost always
    in it under the name they typed. Same mechanism, one level down:
    ask the caller what it calls this thing.

    It answers for `data(gapminder)` and declines for `data(read_csv(...))`,
    which is the honest split — the second genuinely has no name, and §12's
    omission rule makes that an Assumption said out loud rather than a silent
    default.
    """
    frame = sys._getframe(depth)
    while frame is not None:
        for scope in (frame.f_locals, frame.f_globals):
            for name, value in list(scope.items()):
                if value is frame_object and not name.startswith("_"):
                    return name
        # A wrapper function (a plotting helper of the user's own) puts one more
        # frame between us and the name; walk out until the name appears.
        frame = frame.f_back
    return None


def data(frame: Any, name: Optional[str] = None) -> "Plot":
    """Start a plot with a table.

    Every plot begins by naming its table. Its columns are then written as
    `col.name` in the channels that follow. A plot can hold more than one
    table: a later `data()` gives its table to the mark written directly
    after it, `+ data(notes) + text + ...`, and the marks before it keep
    theirs.

    A table is a dict of columns, each a list of values, so a first plot
    needs no other package. Any object with a `.columns` attribute that can
    be indexed by column name is a table too, which covers pandas and
    polars, and a pyarrow `Table` is one as well. A column of numbers is
    read as continuous, and a column of text as categories; a pandas
    `Categorical` or a polars `Enum` declares the order of the categories. A column of
    `date` or `datetime` values is drawn on a calendar axis. `None` and
    `NaN` are missing values: a row with one in a column the plot uses is
    left out, and gog says how many rows it left out.

    Parameters
    ----------
    frame : dict, table or geographic object
        The table: a dict of lists, or a pandas, polars or pyarrow table.
        Or a geographic object: a GeoDataFrame, anything with
        `__geo_interface__` (a GeoSeries, a shapely geometry, a fiona
        feature), or GeoJSON as `json.load()` returns it. A geographic
        object becomes one row for each position, with columns `lon` and
        `lat` in degrees, `piece` (one label for each ring, line or place),
        `altitude` and `id` when the object has them, and then its
        properties. A GeoDataFrame on a flat map is refused with the
        `to_crs()` call that converts it to degrees, and so is an object
        mixing regions, lines and places, which one table cannot hold.
    name : str, optional
        What to call the table. By default it is the name of the variable
        passed, so `data(cars)` is called `cars`, and a message about the
        table uses that name. Give a name when the table is built in the call
        itself, or when two different tables would otherwise share one name.
        A table built in the call with no name is called `data`, and gog
        says so on stderr.

    Returns
    -------
    Plot
        The start of a sentence (the plot written as `data()` + a mark +
        channels), extended with `+`.

    Examples
    --------
    >>> cars = {"wt": [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
    ...         "mpg": [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4]}
    >>> p = data(cars) + point + x(col.wt) + y(col.mpg)

    Naming the table explicitly, which matters when a plot has more than one.

    >>> q = data(cars, name="motor_trend") + point + x(col.wt) + y(col.mpg)

    A geographic object becomes the table of its positions.

    >>> import json
    >>> square = json.loads('{"type": "Polygon", "coordinates": '
    ...                     '[[[0, 0], [4, 0], [4, 4], [0, 4], [0, 0]]]}')
    >>> m = data(square) + zone + x(col.lon) + y(col.lat) + group(col.piece) + map()
    """
    if isinstance(frame, Atom):
        raise GogError(
            "gog: `data()` takes a table, not an atom — `data(df) + point + "
            "x(col.a) + y(col.b)`."
        )
    if isinstance(frame, Column):
        raise GogError(
            "gog: `data()` takes the table itself, not a column — `data(df)`, "
            "then the columns are bare inside the plot: `+ x(col.gdp)`."
        )

    if name is not None and not isinstance(name, str):
        raise GogError('gog: `data(df, name=)` takes a string — `data(df, name="notes")`.')

    # A file's name is refused with the reader to write. A geographic object is
    # checked here, so a refusal points at this `data()`, and kept as given: it
    # becomes the table of its positions at the wire (`to_wire`), since a table
    # is known by identity and `data(x) + ... + data(x)` must stay one table.
    file = file_refusal(frame)
    if file is not None:
        raise GogError(file)

    if name is None:
        name = _name_in_caller(frame, depth=2)
    check_geo(frame, name or "data")
    if name is None:
        # The ambiguous case §12 reserves the Assumption for: only the caller
        # knows what this table should be called, so the default is announced
        # with the direction rather than taken in silence.
        #
        # The name is only ever used to *distinguish* one table from another, so
        # a second anonymous table is given `data2` rather than refused — the
        # counting happens where two of them meet, since a plot built on its own
        # has nothing to count against.
        #
        # Printed to stderr, where the engine's own Assumptions go, rather than
        # through `warnings`: Python writes a warning as `file.py:8: UserWarning:
        # gog: …`, so this was the one gog sentence that did not lead its line.
        print(
            "gog: this table was built in the call rather than passed as a "
            "variable, so it has no name to take, and it is called `data`. Name "
            "it with `data(df, name='...')` if a message about it should say "
            "something you recognize.",
            file=sys.stderr,
        )
        return Plot(_new_spec("data"), {"data": frame}, anonymous={"data"})

    return Plot(_new_spec(name), {name: frame})


def _new_spec(name: str) -> Dict[str, Any]:
    """The empty sentence, given the name of the table it is about.

    One skeleton, shared by every atom that can open a plot — `data()` and
    `query()` today. Two copies of this dict is how a field gets added to one
    data source and not the other.
    """
    return {
        "data": name,
        "layers": [],
        "coord": "flat",
        "title": None,
        # `AxisSpec` is the axis's furniture, which is only its name: `tick_count`
        # moved to the channel binding 2026-07-26, beside `scale` and `limits`,
        # because how many ticks an axis gets is a property of the scale (§10).
        "x_axis": {"label": None},
        "y_axis": {"label": None},
        "z_axis": {"label": None},
        "x": None,
        "y": None,
        "z": None,
        "channels": {},  # plot-scoped channels — those written before any mark
    }


def query(connection: Any, sql: Optional[str] = None, name: Optional[str] = None) -> "Plot":
    """Start a plot with a table from a database.

    `query()` is written exactly where `data()` is written, and nothing after
    it changes: the same operators, channels, column names and transforms.

        data(orders)                              + bar + x(col.status)
        query(con, "SELECT * FROM main.orders")   + bar + x(col.status)

    The SQL stays inside this one argument, and the rest of the sentence is
    the same grammar: `x(col.status)` still names a column of the result, not
    a piece of SQL.

    The connection is your own; gog opens none and depends on no database
    package. It is a connection that follows Python's database standard,
    DB-API (PEP 249), such as one from `sqlite3`, DuckDB, `psycopg`,
    `pyodbc` or the Databricks SQL connector. A Spark session works too; its
    `.sql()` reads a table by its full name, such as `main.sales.orders`.

    The query is not run here. It runs when the plot is drawn.

    Parameters
    ----------
    connection : connection or Spark session
        The open connection the query runs against. It comes first, so that
        the sentence says which database the query reads.
    sql : str
        A single SELECT, as a string.
    name : str, optional
        What to call the table; "query" when not given. A second query in one
        sentence needs its own name, since a layer reads its columns from the
        table it names, and two tables with one name are refused.

    Returns
    -------
    Plot
        The start of a sentence, extended with `+`.

    Examples
    --------
    A table written into a database held in memory, then read back.

    >>> import sqlite3
    >>> cars = {"wt": [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
    ...         "mpg": [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4]}
    >>> con = sqlite3.connect(":memory:")
    >>> cursor = con.execute("CREATE TABLE cars (wt REAL, mpg REAL)")
    >>> cursor = con.executemany("INSERT INTO cars VALUES (?, ?)",
    ...                          zip(cars["wt"], cars["mpg"]))
    >>> p = query(con, "SELECT wt, mpg FROM cars") + point + x(col.wt) + y(col.mpg)
    >>> svg = render_svg(p)
    >>> con.close()
    """
    # `sql` defaults so that `query("SELECT ...")` — the mistake `data(df)`
    # invites, since that atom takes one argument — reaches this refusal instead
    # of Python's own "missing 1 required positional argument", which names the
    # parameter and not the fix.
    if sql is None:
        if isinstance(connection, str):
            raise GogError(
                "gog: `query()` takes the connection first, then the SELECT — "
                "`query(con, 'SELECT ...')`. A query on its own cannot say which "
                "database it runs against, which is why the connection is written "
                "out loud. If the rows are already in hand, that is `data(df)`."
            )
        raise GogError(
            "gog: `query()` takes a connection and a SELECT — "
            f"`query(con, 'SELECT ...')`. Got {type(connection).__name__} and no query."
        )
    if isinstance(connection, str):
        raise GogError(
            "gog: `query()` takes the connection first, then the SELECT — "
            "`query(con, 'SELECT ...')`. A query on its own cannot say which "
            "database it runs against, which is why the connection is written "
            "out loud. If the rows are already in hand, that is `data(df)`."
        )
    if not isinstance(sql, str):
        raise GogError(
            "gog: `query()` takes a SELECT as text — "
            f"`query(con, 'SELECT ...')`. Got {type(sql).__name__} for the query."
        )
    if name is not None and not isinstance(name, str):
        raise GogError(
            "gog: `query(con, sql, name=)` takes a string — "
            '`query(con, sql, name="orders")`.'
        )

    return Plot(_new_spec(name or "query"), {name or "query": Query(connection, sql)})


# ---------------------------------------------------------------------------
# Plot — the sentence so far
# ---------------------------------------------------------------------------


class Plot:
    """A plot: the sentence written so far.

    `data()` and `query()` return a `Plot`, and every `+` returns a new one,
    so a plot is never made by calling `Plot` itself. `+` never changes the
    plot on its left: `base + color(col.a)` and `base + size(col.b)` are two
    plots, and `base` is unchanged.

    An atom is one word of gog's grammar, such as a mark, a channel, a
    transform or a setting. Four operators build a sentence:

        +   adds an atom, or a second table: `data(cars) + point + x(col.wt)`
        *   joins a mark and a transform into one layer: `bar * count`
        |   splits the plot into panel columns, `p | facet(col.g)`, or sets
            another plot beside it, `p | q`
        /   splits it into panel rows, `p / facet(col.g)`, or sets another
            plot below it, `p / q`

    `*` and `/` group first, then `+`, then `|`, as in R. A sentence written
    over several lines goes in parentheses, which is Python's rule about
    lines rather than gog's.

    Atoms joined with no table make a *block*: atoms kept together in a
    variable and added to any number of plots, such as one style for every
    figure of a report, `house = theme("bw") + palette("okabe")`. A block means
    the same in every plot it joins, so it holds the words about the whole
    plot, and layers that start with their own mark, as in
    `point * mean + color(col.g)`. A channel or a `style()` before the block's
    first mark is refused, and so are `data()` and a facet.

    In a Jupyter notebook, a plot on the last line of a cell is drawn below
    it. Elsewhere, `render_svg(p)` or `p.render()` returns the SVG,
    `save_svg()`, `save_png()`, `save_gif()` and `save_json()` write a file,
    and `p.show()` opens the plot in a web browser. Printing a plot gives one
    line, naming its marks and its table.

    Examples
    --------
    A plot is built one atom at a time.

    >>> cars = {"wt": [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
    ...         "mpg": [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4]}
    >>> p = data(cars) + point
    >>> p = p + x(col.wt) + y(col.mpg)
    >>> svg = p.render()

    A block, written once and added to every figure.

    >>> house = theme("bw") + caption("Data: Motor Trend, 1974.")
    >>> styled = p + house
    """

    __slots__ = ("spec", "frames", "current_layer", "pending_data", "anonymous")

    def __init__(
        self,
        spec: Dict[str, Any],
        frames: Dict[str, Any],
        current_layer: Optional[Dict[str, Any]] = None,
        pending_data: Optional[str] = None,
        anonymous: Optional[Set[str]] = None,
    ) -> None:
        self.spec = spec
        self.frames = frames
        self.current_layer = current_layer
        self.pending_data = pending_data
        # Which of these names the binding invented rather than read from the
        # caller. Only a name the *author* wrote can clash: a generated one
        # means nothing to them, so it can be renamed to make room.
        self.anonymous = set(anonymous) if anonymous else set()

    # -- copying: `+` never edits the plot on its left ----------------------

    def _copy(self) -> "Plot":
        return Plot(
            copy.deepcopy(self.spec),
            dict(self.frames),  # the tables themselves are shared, not copied
            copy.deepcopy(self.current_layer),
            self.pending_data,
            self.anonymous,
        )

    # -- `+` ----------------------------------------------------------------

    def __add__(self, other: Any) -> "Plot":
        """`plot + atom`: a new plot with the atom added; `plot` is unchanged."""
        if isinstance(other, Atom) and other.kind == "block":
            return _block_splice(self, other)
        _after_facet_free(self, other)
        plot = self._copy()

        # A second table joins mid-sentence: `... + data(notes) + text + ...`
        if isinstance(other, Plot):
            new_name = next(iter(other.frames))

            # This path keeps the table and returns, so anything else the right
            # operand is carrying would go no further. That is fine for a bare
            # `data(df)`, which carries nothing, and silent loss for a
            # parenthesized group, whose marks, positions and titles simply stop
            # existing. Refuse instead: a dropped binding is never acceptable
            # (§12), and a sub-expression that means one thing alone and nothing
            # at all in context breaks Compositional Invariance (Law 6).
            if (
                other.spec != _new_spec(new_name)
                or other.current_layer is not None
                or other.pending_data is not None
            ):
                # The example is built from the marks inside the parentheses, so
                # it reads as the reader's own sentence rather than one about
                # `point` and `area`.
                marks = [layer["mark"] for layer in other.spec.get("layers", [])]
                if other.current_layer is not None:
                    marks.append(other.current_layer["mark"])
                if marks:
                    example = " ".join(f"+ data({new_name}) + {m}" for m in marks)
                    raise GogError(
                        f"gog: parentheses that hold a `data()` do not group marks, so everything inside these "
                        f"would be dropped. Write the marks in sequence instead, and repeat "
                        f"`data()` before each one that reads that table: `{example}`. "
                        f"Parentheses compose whole plots, with `|` and `/`, and without a `data()` "
                        f"they group atoms into a block."
                    )
                raise GogError(
                    f"gog: parentheses that hold a `data()` do not group the parts of a plot, so everything "
                    f"inside these would be dropped. Write them in sequence instead, each "
                    f"after its own `+`, beginning with `+ data({new_name})`. "
                    f"Parentheses compose whole plots, with `|` and `/`, and without a `data()` "
                    f"they group atoms into a block."
                )

            existing = plot.frames.get(new_name)
            if existing is not None and existing is not other.frames[new_name]:
                if new_name in other.anonymous:
                    # The binding invented this name, so it can move. Nothing refers
                    # to it yet — a bare `data()` carries no layers — so giving it a
                    # free one is the whole rename.
                    fresh = _free_name(plot.frames)
                    plot.frames[fresh] = other.frames[new_name]
                    plot.anonymous.add(fresh)
                    plot.pending_data = fresh
                    return plot
                if new_name in plot.anonymous:
                    # The author wrote the incoming name, and the binding invented the
                    # one already here, so that is the one that moves, as it does on a
                    # arrangement (`_merge_frames`). Refused instead, an unnamed table
                    # followed by `data(df, name='data')` was two tables with one name
                    # while the other order drew.
                    _rename_plot_table(plot, new_name, _free_name(plot.frames))
                    plot.frames[new_name] = other.frames[new_name]
                    plot.pending_data = new_name
                    return plot
                raise GogError(
                    f"gog: two different tables are both called `{new_name}` — a layer "
                    f"resolves its columns against the nearest table by name, so one of "
                    f"these can never be reached. Give them distinct names: "
                    f"`data(df, name='...')`."
                )
            plot.frames.update(other.frames)
            plot.anonymous |= other.anonymous
            plot.pending_data = new_name
            return plot

        if not isinstance(other, Atom):
            if callable(other):
                label = getattr(other, "__name__", "that atom")
                raise GogError(
                    f"gog: `{label}` needs its argument — it is a function, and adding "
                    f"it bare adds the function itself. Write `{label}(...)`."
                )
            raise GogError(
                "gog: `+` joins gog atoms to a plot — a mark, a channel, a setting. "
                f"Got {type(other).__name__}. A table joins through `data()`: "
                "`+ data(notes)`."
            )

        kind = other.kind

        if kind == "mark":
            plot._open_layer(
                {
                    "mark": other.fields["mark"],
                    "encodings": {},
                    "transforms": [],
                    "data": plot.pending_data,
                }
            )
            if other.fields.get("box") is not None:
                plot.current_layer["box"] = other.fields["box"]

        elif kind == "layer":
            layer = {
                "mark": other.fields["mark"],
                "encodings": copy.deepcopy(other.fields.get("encodings", {})),
                "transforms": list(other.fields["transforms"]),
                "data": plot.pending_data,
            }
            for param in ("bin", "density", "contour", "range", "confidence", "smooth", "straight",
                          "smooth_band", "straight_band", "deviation", "standard_error",
                          "quantile", "jitter", "stack", "dodge", "cumulative", "bounds", "partition",
                          "flow", "layout", "cluster", "box"):
                if other.fields.get(param) is not None:
                    layer[param] = copy.deepcopy(other.fields[param])
            plot._open_layer(layer)

        elif kind in ("coord_x", "coord_y", "coord_z"):
            plot._set_position(kind[-1], other)

        elif kind == "coord_space":
            _space_free(plot, "space")
            plot.spec["coord"] = {
                "space": {"turn": other.fields["turn"], "tilt": other.fields["tilt"]}
            }

        elif kind == "coord_polar":
            _space_free(plot, "polar")
            plot.spec["coord"] = {"polar": {"start": other.fields["start"]}}

        # Nest carries no view parameter, so it crosses as the bare string
        # "nest" — the one unit variant left in `CoordSpace`.
        elif kind == "coord_nest":
            _space_free(plot, "nest")
            plot.spec["coord"] = "nest"

        # A globe carries the place its view faces, in space's own two words:
        # {"globe": {"turn": 0, "tilt": 0}} matches `CoordSpace::Globe(GlobeView)`,
        # and a bare "globe" is not a legal form.
        elif kind == "coord_network":
            _space_free(plot, "network")
            view = {
                key: other.fields[key]
                for key in ("turn", "tilt")
                if other.fields.get(key) is not None
            }
            plot.spec["coord"] = {"network": view}

        elif kind == "coord_globe":
            _space_free(plot, "globe")
            plot.spec["coord"] = {
                "globe": {"turn": other.fields["turn"], "tilt": other.fields["tilt"]}
            }

        # A map carries what the flattening must preserve, the same way space and
        # polar carry theirs: {"map": {"preserve": "area"}} matches
        # `CoordSpace::Map(MapView)`, and a bare "map" is not a legal form.
        elif kind == "coord_map":
            _space_free(plot, "map")
            plot.spec["coord"] = {"map": {"preserve": other.fields["preserve"]}}

        elif kind in ("color", "group", "size", "shape", "opacity", "label", "pattern",
                      "play"):
            plot._set_channel(kind, other)

        # Plot-scoped, like `palette`: a predicate over rows is a fact about the
        # data, so every layer reading that column answers to it.
        elif kind == "brush":
            entry = {"field": other.fields["field"]}
            for key in ("at", "levels"):
                if other.fields.get(key) is not None:
                    entry[key] = other.fields[key]
            plot.spec.setdefault("brush", []).append(entry)

        # Plot-scoped, like `brush`: the card reads the plot's table. A second
        # `card` adds to the first, in the order written.
        elif kind == "card":
            plot.spec.setdefault("card", []).extend(other.fields["fields"])

        elif kind == "style":
            plot._set_style(other.fields["props"])

        elif kind == "palette":
            # Written after a mark, a palette chooses the colors of the column
            # that layer colors by; before the marks, or after a facet, it is the
            # plot's (ruled 2026-12-12). Sent only when written, so a plot with no
            # palette after a mark sends no key an older engine does not know.
            if _writes_to_layer(plot):
                layer = plot.current_layer
                if layer.get("palette") is not None:
                    raise GogError(
                        f"gog: this `{layer['mark']}` already has a palette, and a second "
                        "`palette()` after it would replace it. Keep one. To give several "
                        "categories their own colors, name them all in one `palette()`."
                    )
                layer["palette"] = other.fields["value"]
            else:
                if plot.spec.get("palette") is not None:
                    raise GogError(
                        "gog: this plot already has a palette, and a second `palette()` "
                        "would replace it. Keep one. To give several categories their own "
                        "colors, name them all in one `palette()`."
                    )
                plot.spec["palette"] = other.fields["value"]

        elif kind == "theme":
            # Merged rather than replaced, so two `theme()` calls accumulate the
            # way two `style()` calls on one mark do. Only the properties named
            # are written, keeping "said nothing" apart from "asked for the
            # default" (spec §7).
            theme = plot.spec.setdefault("theme", {})
            keys = ("preset", "grid", "ratio", "tick_angle", "font_size", "background", "strip", "strip_text",
                    "frame", "axis_label", "legend", "sketch", "width", "height",
                    "panel_width", "panel_height", "gap")
            _theme_free(theme, other.fields, keys, "plot")
            for key in keys:
                if other.fields.get(key) is not None:
                    theme[key] = other.fields[key]

        elif kind in ("title", "subtitle", "caption"):
            _text_free(kind, plot.spec.get(kind), other.fields["value"])
            plot.spec[kind] = other.fields["value"]

        elif kind in ("x_label", "y_label", "z_label"):
            axis = plot.spec[f"{kind[0]}_axis"]
            _text_free(kind, axis["label"], other.fields["value"])
            axis["label"] = other.fields["value"]

        elif kind in _LEGEND_LABELS:
            # The name written on a legend (ruled 2026-12-04), keyed by the
            # channel it names. Written only when set, so a plot that names no
            # legend sends no key an older engine does not know.
            # After a mark it names the legend of the column that layer maps
            # (ruled 2026-12-12).
            channel = _LEGEND_LABELS[kind]
            owner = plot.current_layer if _writes_to_layer(plot) else plot.spec
            labels = owner.get("legend_labels") or {}
            _text_free(kind, labels.get(channel), other.fields["value"],
                       owner["mark"] if owner is plot.current_layer else None)
            owner["legend_labels"] = {**labels, channel: other.fields["value"]}

        elif kind == "order":
            if plot.spec.get("order") is not None:
                raise GogError(
                    f"gog: this plot is already ordered by `{plot.spec['order']['field']}`, "
                    f"and a second `order()` would replace it with "
                    f"`{other.fields['field']}`. A plot takes one `order()`: keep one. "
                    f"On a plot with categories on both axes, sort the other axis by "
                    f"declaring the order of its column in the table."
                )
            plot.spec["order"] = {
                "field": other.fields["field"],
                "descending": other.fields["descending"],
            }

        elif kind == "facet":
            raise GogError(
                f"gog: `facet()` joins with `|` (panels side by side) or `/` (panels "
                f"stacked), not `+`. Write `plot | facet(col.{other.fields['field']})` "
                f"or `plot / facet(col.{other.fields['field']})`."
            )

        elif kind == "atom_then_facet":
            # `... + y(col.b) / facet(col.g)`: `/` binds tighter than `+`, so it
            # took the atom written just before it. Apply the atom, then the
            # facet — left to right, as written.
            plot = plot + other.fields["atom"]
            plot.spec.setdefault("facet", {"col": None, "row": None})
            _facet_slot_free(plot, other.fields["slot"])
            plot.spec["facet"][other.fields["slot"]] = other.fields["facet"]
            if other.fields.get("wrap") is not None:
                plot.spec["facet"]["wrap"] = other.fields["wrap"]
            if other.fields.get("within") is not None:
                plot.spec["facet"]["within"] = other.fields["within"]

        else:
            raise GogError(f"gog: unknown atom `{kind}`.")

        return plot

    def __radd__(self, other: Any) -> "Plot":
        raise GogError(
            "gog: a plot starts with `data()`, and everything joins it with `+` from "
            "there. A table joins through `data()`: `data(df) + point + x(col.a)`."
        )

    # -- `|` and `/` — facet -------------------------------------------------

    def __or__(self, other: Any) -> "Plot":
        """`plot | facet(col.g)` splits into panel columns; `plot | other` sets
        two plots side by side."""
        return _facet_join(self, other, "col", "|")

    def __truediv__(self, other: Any) -> "Plot":
        """`plot / facet(col.g)` splits into panel rows; `plot / other` sets
        one plot above the other."""
        return _facet_join(self, other, "row", "/")

    # -- helpers -------------------------------------------------------------

    def _open_layer(self, layer: Dict[str, Any]) -> None:
        if self.current_layer is not None:
            self.spec["layers"].append(self.current_layer)
        self.current_layer = layer
        self.pending_data = None

    def _set_position(self, channel: str, atom: Atom) -> None:
        """A position is scoped by position, like every other channel.

        Written before any mark it is the plot's; written after one it is that
        layer's, which is what lets a second `data()` say where its own rows go
        (`+ data(notes) + text + x(col.at)`). One axis with two column names,
        never two axes — the scale, the ticks and the space stay the plot's.
        """
        definition = _channel_def(atom)
        if self.current_layer is None:
            self._channel_free(channel, self.spec.get(channel), definition)
            self.spec[channel] = definition
        else:
            self._channel_free(channel, self.current_layer["encodings"].get(channel), definition)
            self.current_layer["encodings"][channel] = definition

    def _set_channel(self, channel: str, atom: Atom) -> None:
        definition = _channel_def(atom)
        if self.current_layer is None:
            self._channel_free(channel, self.spec["channels"].get(channel), definition)
            self.spec["channels"][channel] = definition
        else:
            self._channel_free(channel, self.current_layer["encodings"].get(channel), definition)
            self.current_layer["encodings"][channel] = definition

    def _channel_free(self, channel: str, taken: Any, definition: Dict[str, Any]) -> None:
        """A scope holds one column for each channel, so a second binding of the
        same channel in the same scope would replace the first. It did, in silence:
        `point + x(col.population) + x(col.gdp)` drew `point + x(col.gdp)`, and the
        dropped column was never checked. The wire carries one binding per channel,
        so the engine cannot see this, and each binding refuses it (spec §12)."""
        if taken is None:
            return
        mark = None if self.current_layer is None else self.current_layer["mark"]
        raise GogError(_channel_twice(channel, taken["field"], definition["field"], mark))

    def _set_style(self, props: Dict[str, Any]) -> None:
        if self.current_layer is None:
            raise GogError(
                "gog: `style()` has no mark to style. Put it after a mark, e.g. "
                "`point + style(color='tomato')`."
            )
        style = self.current_layer.setdefault("style", {})
        # A setting written twice for one mark would replace the first value, which
        # it did in silence. Two `style()` calls that set different things combine.
        for name in props:
            if name in style:
                raise GogError(
                    f"gog: `{self.current_layer['mark']}` already sets `{name}` in "
                    f"`style()`, and a second `{name}` would replace it. Keep one."
                )
        style.update(props)

    def _wire(self) -> Tuple[Dict[str, Any], Dict[str, Any]]:
        """The sealed spec and its tables, ready for the bridge.

        A table still waiting for its mark is refused rather than dropped: a later
        `data()` gives its table to the mark written after it, and at the end of
        the sentence there is none, so the plot drew as though the table had never
        been written, and said nothing.
        """
        if self.pending_data is not None:
            name = self.pending_data
            raise GogError(_trailing_data(None if name in self.anonymous else name))
        return self._layers_closed(), self.frames

    def _layers_closed(self) -> Dict[str, Any]:
        """The spec with its last open layer closed, and nothing refused: what a
        one-line description of the plot reads, which must not stop to object."""
        spec = copy.deepcopy(self.spec)
        if self.current_layer is not None:
            spec["layers"].append(copy.deepcopy(self.current_layer))
        return spec

    # -- display -------------------------------------------------------------

    def render(self) -> str:
        """Draw the plot and return the SVG as a string, as `render_svg()` does."""
        return render_svg(self)

    def save(self, path: str) -> str:
        """Retired: write `save_svg(plot, path)` instead. A call is refused,
        and nothing is written."""
        return save(self, path)

    def show(self) -> None:
        """Draw the plot and open it in the default web browser."""
        show(self)

    def _repr_html_(self) -> str:
        # Jupyter asks for a mime bundle, and this is the method that puts a
        # plot in the cell rather than a repr line.
        #
        # A refusal is the author's mistake, not a fault in the program, so it
        # is shown as the sentence the engine wrote rather than raised into the
        # frontend, which presents it as a traceback through this file and
        # IPython's internals. `render_svg()` and `save()` still raise.
        try:
            return html_of(self)
        except GogError as refusal:
            return refusal_block(str(refusal))

    def __repr__(self) -> str:
        spec = self._layers_closed()
        marks = " + ".join(layer["mark"] for layer in spec["layers"])
        return f"<gog plot: {marks or 'no mark'} on {spec['data']}>"


# ---------------------------------------------------------------------------
# Arrangement — separate plots arranged together
#
#   plot_a | plot_b        side by side
#   plot_a / plot_b        one above the other
#   top / (main | right)   nested: the marginal plot
#
# Faceting is one plot split by a variable and sharing everything; composition is
# several plots in one picture, each keeping its own coordinate space (spec §11).
# The two wear the same operators and are told apart by the operand types.
#
# What relates the composed plots is one rule, and the engine owns it: the same
# column on the same axis in two of them, read the same way, is one axis — one
# scale, one panel extent, drawn once (`render::page`). Nothing about it is decided here.
#
# **`/` binds tighter than `|` in Python too**, so `a | b / c` reads as
# `a | (b / c)`. Parenthesize when the reading matters; the marginal plot does.
# ---------------------------------------------------------------------------


# The theme properties that describe a *panel*, and so cannot be said about a
# arrangement. The engine holds the same list in `check_page_theme`; this copy is what
# puts the refusal on the line that wrote it.
PANEL_THEME = ("preset", "grid", "ratio", "tick_angle", "font_size",
               "background", "strip", "strip_text", "frame", "axis_label",
               "legend", "sketch", "panel_width", "panel_height")


class Arrangement:
    """Plots set side by side, or one above another.

    `p | q` sets two plots side by side, and `p / q` sets `p` above `q`. Both
    return an `Arrangement`, and an arrangement composes again:
    `top / (main | right)` puts one plot above a row of two. A facet splits
    one plot by a column; an arrangement places separate plots, and each
    keeps its own coordinate space. The same column on the same axis in two
    of the plots, read the same way, is drawn as one axis, with one scale.

    Put each plot in its own parentheses. `/` groups before `+`, so without
    them it would join one plot's last atom to the next plot's `data()`,
    and gog refuses that with a direction. Inside an arrangement, `/` groups
    before `|`, so `a | b / c` is read as `a | (b / c)`.

    Three settings can be added to an arrangement with `+`:
    `theme(width=)`, `theme(height=)` and `theme(gap=)`, which say how big
    the figure is and how far apart its plots are. Anything else belongs
    to one of the plots, before they are arranged. An arrangement draws,
    saves and shows through the same functions and methods a plot does.

    Examples
    --------
    >>> flowers = {"species": ["setosa"] * 4 + ["versicolor"] * 4 + ["virginica"] * 4,
    ...            "sepal_length": [5.1, 4.9, 4.7, 4.6, 7, 6.4, 6.9, 5.5,
    ...                             6.3, 5.8, 7.1, 6.3],
    ...            "petal_length": [1.4, 1.4, 1.3, 1.5, 4.7, 4.5, 4.9, 4,
    ...                             6, 5.1, 5.9, 5.6]}
    >>> p = data(flowers) + point + x(col.sepal_length) + y(col.petal_length)
    >>> q = data(flowers) + bar * count + x(col.species)

    Two plots side by side, and one above the other.

    >>> side = p | q
    >>> stacked = p / q

    A wider figure, with its plots closer together.

    >>> wide = (p | q) + theme(width=1000, gap=8)
    """

    __slots__ = ("arrange", "cells", "frames", "theme", "anonymous")

    def __init__(self, arrange: str, cells: List[Dict[str, Any]],
                 frames: Dict[str, Any],
                 theme: Optional[Dict[str, Any]] = None,
                 anonymous: Optional[Set[str]] = None) -> None:
        self.arrange = arrange
        self.cells = cells
        self.frames = frames
        self.theme = dict(theme) if theme else {}
        # Which names the binding invented — carried onward so an arrangement composed
        # into a larger one can still give way to an author's name.
        self.anonymous = set(anonymous) if anonymous else set()

    def __or__(self, other: Any) -> "Arrangement":
        return _facet_join(self, other, "col", "|")

    def __truediv__(self, other: Any) -> "Arrangement":
        return _facet_join(self, other, "row", "/")

    def __add__(self, other: Any) -> "Arrangement":
        # An arrangement is plots arranged, and an atom belongs to one of them — with
        # the one exception whose subject is the figure rather than a panel.
        # `theme(width=, height=)` says how big this arrangement is, which is the same
        # sentence a plot writes about itself. When the plots on an arrangement ask for
        # no size, the arrangement is the one place the figure's size can be written.
        if isinstance(other, Atom) and other.kind == "theme":
            named = [k for k in PANEL_THEME if other.fields.get(k) is not None]
            if named:
                # The value the reader wrote is shown when it is one plain value,
                # so the offered sentence is theirs (ruled 2026-12-13).
                v = other.fields[named[0]]
                shown = (repr(v) if isinstance(v, (bool, int, float))
                         else f'"{v}"' if isinstance(v, str) else "")
                written = (f'theme("{other.fields["preset"]}")'
                           if "preset" in named else f"theme({named[0]}={shown})")
                raise GogError(
                    f"gog: `{written}` describes a panel, and an arrangement is plots placed "
                    f"together rather than a panel of its own. On an arrangement, `theme()` "
                    f"states how "
                    f"big the figure is and how far apart its plots are — "
                    f"`theme(width=)`, `theme(height=)` and `theme(gap=)` — and "
                    f"nothing else. Write this into the plot it describes, before "
                    f"composing: `(plot + {written}) | other_plot`."
                )
            theme = dict(self.theme)
            _theme_free(theme, other.fields, ("width", "height", "gap"), "arrangement")
            for key in ("width", "height", "gap"):
                if other.fields.get(key) is not None:
                    theme[key] = other.fields[key]
            return Arrangement(self.arrange, copy.deepcopy(self.cells), self.frames, theme,
                        self.anonymous)

        # A plot on the right is placed on the arrangement, not added to it.
        if isinstance(other, Plot):
            raise GogError(
                "gog: `+` adds atoms to one plot, and the left side is an arrangement of "
                "them. To place another plot in the arrangement, write "
                "`arrangement | other_plot` or `arrangement / other_plot`."
            )
        if isinstance(other, Atom) and other.kind == "block":
            raise GogError(
                "gog: a block holds atoms for one plot, and the left side is an arrangement "
                "of them. Join it to each plot it describes, before composing: "
                "`(plot + house) | (other_plot + house)`."
            )
        # Everything else belongs one level down. A title for the arrangement as a whole
        # is real and not built — designed, not implemented. The atom is named as
        # it is written, and so is the example: every atom was shown as
        # `title('...')`, and a mark as `mark()`.
        if isinstance(other, Atom):
            raise GogError(
                f"gog: `{_atom_shown(other)}` belongs to a plot, and the left side is an "
                f"arrangement of them. Write it into the plot it describes, before composing: "
                f"`(plot + {_atom_example(other)}) | other_plot`."
            )
        raise GogError(
            "gog: that belongs to a plot, and the left side is an arrangement of them. "
            "Write it into the plot it describes, before composing: "
            "`(plot + title('...')) | other_plot`."
        )

    def _wire(self) -> Tuple[Dict[str, Any], Dict[str, Any]]:
        """The sealed arrangement and its tables — the same pair a plot hands over."""
        wire: Dict[str, Any] = {
            "arrange": self.arrange,
            "cells": copy.deepcopy(self.cells),
        }
        if self.theme:
            wire["theme"] = dict(self.theme)
        return wire, self.frames

    # -- display: an arrangement draws through exactly what a plot draws through -----

    def render(self) -> str:
        """Draw the arrangement and return the SVG as a string, as `render_svg()` does."""
        return render_svg(self)

    def save(self, path: str) -> str:
        """Retired: write `save_svg(arrangement, path)` instead. A call is
        refused, and nothing is written."""
        return save(self, path)

    def show(self) -> None:
        """Draw the arrangement and open it in the default web browser."""
        show(self)

    def _repr_html_(self) -> str:
        # An arrangement is a figure like any other, and a refusal reaches a cell the
        # same way — shown, not raised. See `Plot._repr_html_`.
        try:
            return html_of(self)
        except GogError as refusal:
            return refusal_block(str(refusal))

    def __repr__(self) -> str:
        return f"<gog arrangement: {len(self.cells)} cells, {self.arrange}>"


# ---------------------------------------------------------------------------
# Blocks: atoms joined with no table
# ---------------------------------------------------------------------------

# **A block is atoms joined with no table, a value that joins any plot later**
# (ruled 2026-12-21). `house = theme("bw") + palette("okabe")` is written once and
# added to every figure of a report with `+ house`. A block means the same wherever
# it is joined (Law 6), so it holds only what keeps its meaning in any position: the
# words that describe the whole plot, and layers that start with their own mark,
# whose channels and settings bind that mark wherever it lands. A channel, a
# position or `style()` before the block's first mark is refused: joined after a
# plot's marks it would bind the last of them, and before them, every mark. A table
# and a facet stay out, since the first starts a plot and the second splits one.
# Nothing reaches the engine: a block dissolves into the sentence it joins.
_BLOCK_WHOLE_PLOT = frozenset((
    "theme", "palette", "title", "subtitle", "caption", "x_label", "y_label", "z_label",
    "color_label", "size_label", "shape_label", "pattern_label", "opacity_label",
    "coord_space", "coord_polar", "coord_nest", "coord_globe", "coord_network",
    "coord_map", "order", "brush", "card",
))
_BLOCK_MARKS = frozenset(("mark", "layer"))
_FACET_KINDS = frozenset(("facet", "facet_pair", "atom_then_facet", "facet_then_atom"))


def _block_atoms(atom: Atom) -> List[Atom]:
    return list(atom.fields["atoms"]) if atom.kind == "block" else [atom]


def _block_join(left: Atom, right: Atom) -> Atom:
    atoms = _block_atoms(left) + _block_atoms(right)
    marked = False
    for i, a in enumerate(atoms):
        if a.kind in _FACET_KINDS:
            raise GogError(_block_with_facet())
        if a.kind in _BLOCK_MARKS:
            marked = True
        elif not marked and a.kind not in _BLOCK_WHOLE_PLOT:
            raise GogError(_block_unanchored(a, atoms[i + 1:]))
    return Atom("block", atoms=atoms)


def _block_shown(a: Atom) -> str:
    """An atom of a block as it is written: a mark as a word, a channel with its
    column, and every other atom as a call."""
    if a.kind in _BLOCK_MARKS:
        return _atom_shown(a)
    if a.kind == "style":
        return "style(…)"
    if a.kind == "transform":
        return a.fields["transform"]
    field = a.fields.get("field")
    name = a.kind.removeprefix("coord_")
    return f"{name}(col.{field})" if isinstance(field, str) else f"{name}()"


def _block_unanchored(a: Atom, after: list = ()) -> str:
    """A channel or a setting with no mark before it in the block. The example
    starts with the block's own mark when one follows, so it reads as the reader's
    block: `line + color(col.continent)`, not one about `point`."""
    written = _block_shown(a)
    marks = [b for b in after if b.kind in _BLOCK_MARKS]
    lead = _atom_shown(marks[0]) if marks else "point"
    if a.kind != "transform":
        example = f"{lead} + {written}"
    elif marks and marks[0].kind == "mark":
        example = f"{lead} * {written}"
    else:
        example = f"point * {written}"
    return (
        f"gog: `{written}` comes before any mark in this block, so the block cannot say "
        f"which marks it belongs to: joined after a plot's marks it would bind the last "
        f"of them, and before them, every mark. Start the block with its mark, as in "
        f"`{example}`, or write `{written}` into the plot itself."
    )


def _block_with_facet() -> str:
    return (
        "gog: a facet splits a whole plot, so it cannot be part of a block. Join "
        "the block to the plot, then facet it: `data(df) + point + house | "
        "facet(col.g)`."
    )


def _block_with_data() -> str:
    return (
        "gog: `data()` starts a plot, so it cannot be part of a block. A block joins a "
        "plot after its table: `data(df) + point + x(col.a) + y(col.b) + house`."
    )


def _block_splice(plot: "Plot", block: Atom) -> "Plot":
    """Joined to a plot, a block is its atoms written there, in order. A palette or
    a legend's name at the head of the block, before its first mark, is the plot's
    wherever the block lands: written after a mark it would choose that layer's
    colors, and alone, the block has no mark for it to follow."""
    head = True
    for a in block.fields["atoms"]:
        if a.kind in _BLOCK_MARKS:
            head = False
        if head and (a.kind == "palette" or a.kind in _LEGEND_LABELS):
            held = plot.current_layer
            plot = plot._copy()
            plot.current_layer = None
            plot = plot + a
            plot.current_layer = held
        else:
            plot = plot + a
    return plot


def _atom_shown(atom: Atom) -> str:
    """How an atom is named in a message: a mark and a transform are bare words
    (`point`, `mean`), and every other atom is a call (`color()`). A mark with its
    transforms is held as a `layer`, a word only JavaScript has, so it is named
    the way it was written: `bar * count`."""
    if atom.kind == "mark":
        return atom.fields["mark"]
    if atom.kind == "transform":
        return atom.fields["transform"]
    if atom.kind == "layer":
        return _compound_shown(atom)
    # A position or a space is held as `coord_x` or `coord_polar`.
    return f"{atom.kind.removeprefix('coord_')}()"


def _compound_shown(atom: Atom) -> str:
    return " * ".join([atom.fields["mark"], *atom.fields["transforms"]])


def _only_a_table(figure: Any) -> bool:
    """A plot that is only its table: `data(t)`, with nothing joined to it yet."""
    return (
        isinstance(figure, Plot)
        and figure.current_layer is None
        and figure.pending_data is None
        and figure.spec == _new_spec(figure.spec.get("data"))
    )


def _atom_example(atom: Atom) -> str:
    """The atom written into a sentence, for an example: a transform joins a mark,
    a label holds text, and every other atom takes something."""
    if atom.kind == "mark":
        return atom.fields["mark"]
    if atom.kind == "layer":
        return _compound_shown(atom)
    if atom.kind == "transform":
        return f"<mark> * {atom.fields['transform']}"
    if atom.kind in ("title", "subtitle", "caption", "x_label", "y_label", "z_label",
                     *_LEGEND_LABELS):
        return f"{atom.kind}('...')"
    return f"{atom.kind.removeprefix('coord_')}(...)"


def _rename_plot_table(plot: "Plot", old: str, new: str) -> None:
    """Move a table the binding named, inside one plot, and every reference to it:
    the plot's own table, each layer's, the open layer's and a pending one. An
    arrangement rewrites its cells the same way (`_rename_table`)."""
    plot.frames[new] = plot.frames.pop(old)
    if plot.spec.get("data") == old:
        plot.spec["data"] = new
    for layer in plot.spec.get("layers", []):
        if layer.get("data") == old:
            layer["data"] = new
    if plot.current_layer is not None and plot.current_layer.get("data") == old:
        plot.current_layer["data"] = new
    if plot.pending_data == old:
        plot.pending_data = new
    plot.anonymous = {new if name == old else name for name in plot.anonymous}


def _figure_cells(figure: Any, arrange: str) -> List[Dict[str, Any]]:
    """The cells `figure` contributes to an arrangement running `arrange`.

    An arrangement already running that way is *flattened* into it, so `a | b | c` is
    one row of three rather than a row of (a row of two, and one) — the reading the eye
    gives it. An arrangement running the other way stays a cell of its own, which is
    what makes `top / (main | right)` two rows, the second holding two plots.

    An arrangement that has stated its own size does not flatten either, whichever way
    it runs: flattening keeps the cells and drops the node, and the node is where the
    size was written.
    """
    if isinstance(figure, Arrangement) and figure.arrange == arrange and not figure.theme:
        return list(figure.cells)
    wire, _ = figure._wire()
    return [wire]


def _trailing_data(name: Optional[str]) -> str:
    """Named as the author wrote it, or not at all: a name the binding invented
    for an unnamed table is one they never wrote and would not recognize."""
    said = "the last `data()`" if name is None else f"`data({name})`"
    shown = "..." if name is None else name
    return (
        f"gog: {said} ends the sentence, so no mark comes after it to read its table. "
        f"A later `data()` gives its table to the mark written directly after it: "
        f"write that mark next, as in `+ data({shown}) + point`, or remove "
        f"{'that `data()`' if name is None else said}."
    )


def _free_name(taken: Any) -> str:
    """The next generated table name that nothing is using: `data`, `data2`, …"""
    if "data" not in taken:
        return "data"
    n = 2
    while f"data{n}" in taken:
        n += 1
    return f"data{n}"


def _rename_table(cells: List[Dict[str, Any]], old: str, new: str) -> None:
    """Rewrite every reference to a table, through nested arrangements.

    A name reaches the wire in exactly two places — the plot's own table and a
    layer that reads a different one — so this is the whole rewrite.
    """
    for cell in cells:
        if cell.get("data") == old:
            cell["data"] = new
        for layer in cell.get("layers", []) or []:
            if layer.get("data") == old:
                layer["data"] = new
        if cell.get("cells"):
            _rename_table(cell["cells"], old, new)


def _merge_frames(
    left: Any, right: Any,
    left_cells: List[Dict[str, Any]], right_cells: List[Dict[str, Any]],
) -> Tuple[Dict[str, Any], Set[str]]:
    """Two figures' tables, under Law 4's rule: one name, one table.

    A name the author wrote is theirs and cannot be moved, so two different
    tables under one of those is still refused. A generated name is the
    binding's own and means nothing to them, so it is renamed to make room
    instead — which is what keeps an arrangement of two anonymous tables legal, the way
    a plot of two already is.
    """
    frames = dict(left.frames)
    anonymous = set(left.anonymous)
    for name, frame in right.frames.items():
        existing = frames.get(name)
        if existing is not None and existing is not frame:
            taken = set(frames) | set(right.frames)
            if name in right.anonymous:
                fresh = _free_name(taken)
                _rename_table(right_cells, name, fresh)
                frames[fresh] = frame
                anonymous.add(fresh)
                continue
            if name in anonymous:
                # The author wrote the incoming one; the binding invented the one
                # already here, so that is the one that moves.
                fresh = _free_name(taken)
                _rename_table(left_cells, name, fresh)
                frames[fresh] = frames.pop(name)
                anonymous.discard(name)
                anonymous.add(fresh)
                frames[name] = frame
                continue
            raise GogError(
                f"gog: two different tables in one arrangement are both called `{name}` — a "
                f"layer resolves its columns against the nearest table by name, so one "
                f"of these can never be reached. Give them distinct names: "
                f"`data(df, name='...')`."
            )
        frames[name] = frame
        if name in right.anonymous:
            anonymous.add(name)
    return frames, anonymous


def _compose(left: Any, right: Any, arrange: str) -> Arrangement:
    left_cells = _figure_cells(left, arrange)
    right_cells = _figure_cells(right, arrange)
    frames, anonymous = _merge_frames(left, right, left_cells, right_cells)
    return Arrangement(arrange, left_cells + right_cells, frames, anonymous=anonymous)


def _channel_def(atom: Atom) -> Dict[str, Any]:
    """A binding: the column, plus optionally how its numbers become positions.

    ``limits`` is the domain the channel runs over when the data is not the
    authority (spec §10) — two numbers with ``None`` for an end the data should
    decide, which is already the engine's ``[0, null]``.
    """
    out = {
        "field": atom.fields["field"],
        "scale": atom.fields.get("scale"),
        "base": atom.fields.get("base"),
        "limits": atom.fields.get("limits"),
        "tick_count": atom.fields.get("tick_count"),
        "speed": atom.fields.get("speed"),
        "free": atom.fields.get("free", False),
        # Whether the channel's legend is drawn; `None` is the default, which draws it.
        "legend": atom.fields.get("legend"),
        # Whether a position's axis is drawn; `None` is the default, which draws it.
        "axis": atom.fields.get("axis"),
        # How many decimal places the channel's numbers are printed with.
        "decimals": atom.fields.get("decimals"),
        # Whether the channel's large numbers are written short (3.81B).
        "short": atom.fields.get("short"),
        # Whether the numbers are written as percents (25%).
        "percent": atom.fields.get("percent"),
    }
    # Whether a position runs from its high end to its low end (0.6.4). Sent only
    # when it is set: an older engine refuses a key it does not know, so a `None`
    # sent with every binding would stop it drawing anything.
    if atom.fields.get("reverse") is not None:
        out["reverse"] = atom.fields["reverse"]
    # The exponent of a power scale, by the same rule.
    if atom.fields.get("exponent") is not None:
        out["exponent"] = atom.fields["exponent"]
    # The stated tick positions, by the same rule.
    if atom.fields.get("ticks") is not None:
        out["ticks"] = atom.fields["ticks"]
    # The glyph or pattern each category takes, by the same rule. `is not None`,
    # so an empty `{}` or `[]` still reaches the engine and is refused there.
    if atom.fields.get("values") is not None:
        out["values"] = atom.fields["values"]
    # What becomes of a value past `limits`, by the same rule.
    if atom.fields.get("outside") is not None:
        out["outside"] = atom.fields["outside"]
    # A scale in classes, about how many or where it is cut, by the same rule.
    if atom.fields.get("levels") is not None:
        out["levels"] = atom.fields["levels"]
    if atom.fields.get("at") is not None:
        out["at"] = atom.fields["at"]
    return out


# ---------------------------------------------------------------------------
# facet — `|` puts panels side by side, `/` stacks them
# ---------------------------------------------------------------------------


def _space_free(plot: "Plot", kind: str) -> None:
    """A plot is drawn in one coordinate space. Each space atom wrote its own and
    replaced whatever was there, so the engine only ever saw the last one written:
    `space() + polar()` drew polar and dropped the cube, and `map() + polar()` drew
    polar, in silence. Restating the same space replaces its view, which is how an
    angle is changed."""
    coord = plot.spec.get("coord")
    was = coord if isinstance(coord, str) else (next(iter(coord)) if coord else "flat")
    if was in ("flat", kind):
        return
    raise GogError(
        f"gog: this plot is already drawn in `{was}()`, and `{kind}()` asks for a "
        f"second space. A plot is drawn in one coordinate space: keep one, or draw the "
        f"plot twice side by side, `(p + {was}()) | (p + {kind}())`."
    )


def _theme_free(was: Dict[str, Any], fields: Dict[str, Any], keys: Any, whose: str) -> None:
    """Two `theme()` calls combine, as two `style()` calls on one mark do, but a
    setting written in both replaced the first value in silence."""
    for key in keys:
        if fields.get(key) is None or was.get(key) is None:
            continue
        if key == "preset":
            raise GogError(
                f"gog: this {whose} already has the theme `{was['preset']}`, and a second "
                f"preset would replace it with `{fields['preset']}`. Keep one."
            )
        raise GogError(
            f"gog: this {whose} already sets `{key}` in `theme()`, and a second `{key}` "
            f"would replace it. Keep one."
        )


# The words that name a legend, and the channel each names.
_LEGEND_LABELS = {"color_label": "color", "size_label": "size", "shape_label": "shape",
                  "pattern_label": "pattern", "opacity_label": "opacity"}


def _writes_to_layer(plot: "Plot") -> bool:
    """Does a word written now belong to the open layer? After a mark and before
    any facet: a facet splits the whole plot, so what follows it describes the
    plot."""
    facet = plot.spec.get("facet") or {}
    return plot.current_layer is not None and facet.get("col") is None and facet.get("row") is None


def _text_free(kind: str, was: Any, now: Any, mark: Optional[str] = None) -> None:
    """A plot has one title, one subtitle, one caption and one label for each
    axis, and a second one replaced the first in silence, as a second channel did.
    One saved plot is shown under several titles by saving it without one and
    giving each where it is drawn. A legend's name after a mark is that layer's
    legend's (ruled 2026-12-12), and a second one there would replace it too."""
    if was is None:
        return
    what = {"title": "title", "subtitle": "subtitle", "caption": "caption",
            "x_label": "x axis label", "y_label": "y axis label",
            "z_label": "z axis label",
            **{word: f"{channel} legend label" for word, channel in _LEGEND_LABELS.items()}}[kind]
    if mark is not None:
        raise GogError(
            f"gog: this `{mark}` already has the {what} `{was}`, and a second `{kind}()` "
            f"after it would replace it with `{now}`. Keep one."
        )
    raise GogError(
        f"gog: this plot already has the {what} `{was}`, and a second `{kind}()` "
        f"would replace it with `{now}`. Keep one. To show one plot with a different "
        f"{what} each time, save it without one and add the {what} where the plot "
        f"is drawn."
    )


def _channel_twice(channel: str, was: Any, now: Any, mark: Optional[str]) -> str:
    """What to write instead depends on the channel. A position, `group` or
    `label` can read the other column in a layer of its own. A channel with a
    legend cannot: a legend names one column, so the other column needs a channel
    of its own."""
    if channel in ("color", "size", "shape", "pattern", "opacity"):
        other: Optional[str] = "show the other column with another channel"
    elif channel == "play":
        other = None
    elif mark is None:
        other = "write each after the mark that should read it"
    else:
        other = "write the other after a second mark"
    way = "." if other is None else f", or {other}."
    if mark is None:
        return (f"gog: this plot already maps `{was}` to `{channel}` before its marks, "
                f"and a second `{channel}()` would replace it with `{now}`. Keep one{way}")
    return (f"gog: `{mark}` already maps `{was}` to `{channel}`, and a second "
            f"`{channel}()` would replace it with `{now}`. A layer maps one column to "
            f"each channel: keep one{way}")


# A facet splits the whole plot, so only what describes the whole plot can follow
# it (ruled 2026-12-11). A layer atom written after it bound to the last layer
# alone, or opened a layer of its own, while its place after the facet reads as
# the whole plot's: `point + line * smooth | facet(col.continent) + play(col.year)` drew
# with only the line played. So a mark, a table, `style()` or any channel,
# positions included, after a facet is refused, toward the place that says which
# layer it means. A label atom such as `title()`, `palette()`, `theme()`, a space,
# `brush()`, `card()` and `order()` describe the whole plot and stay legal there.
_AFTER_FACET_REFUSED = ("mark", "layer", "coord_x", "coord_y", "coord_z", "color",
                        "group", "size", "shape", "opacity", "label", "pattern",
                        "play", "style")


def _after_facet_free(plot: "Plot", other: Any) -> None:
    facet = plot.spec.get("facet") or {}
    if facet.get("col") is None and facet.get("row") is None:
        return
    is_table = isinstance(other, Plot)
    if not is_table and not (isinstance(other, Atom) and other.kind in _AFTER_FACET_REFUSED):
        return
    written = " ".join(
        ([f"| facet(col.{facet['col']})"] if facet.get("col") is not None else [])
        + ([f"/ facet(col.{facet['row']})"] if facet.get("row") is not None else [])
    )
    shown = "data()" if is_table else _atom_shown(other)
    if is_table:
        place = "before the facet, before the mark that reads its table"
    elif other.kind in ("mark", "layer"):
        place = "before the facet"
    else:
        place = ("before the facet: after the mark it belongs to, or before the marks "
                 "to reach every layer")
    raise GogError(
        f"gog: `{shown}` is written after `{written}`. A facet splits the whole plot, so "
        f"only what describes the whole plot can follow it, such as `title()`, "
        f"`palette()` or `theme()`. Write `{shown}` {place}."
    )


def _facet_slot_free(plot: "Plot", slot: str) -> None:
    """A plot splits once across and once down, so a second facet in a direction
    already split would replace the first. It did, in silence:
    `plot | facet(col.continent) | facet(col.era)` kept only `era`. Refused, with
    the crossing that keeps both."""
    field = plot.spec["facet"].get(slot)
    if field is None:
        return
    way, op = ("panel columns", "|") if slot == "col" else ("panel rows", "/")
    raise GogError(
        f"gog: this plot is already split into {way} by `{field}`, and a second "
        f"`{op} facet()` would replace it. A plot splits once across and once down: "
        f"cross two columns with `plot | facet(col.a) / facet(col.b)`, or split by one."
    )


def _facet_join(left: Any, right: Any, slot: str, operator: str) -> Any:
    other = "row" if slot == "col" else "col"

    # Two figures: composition, not faceting. The operators tell the two apart by
    # what is on their right — a facet split takes an atom, an arrangement takes another
    # plot — which is the door the design left open when `plot | plot` still
    # refused (spec §11).
    if isinstance(left, (Plot, Arrangement)) and isinstance(right, (Plot, Arrangement)):
        # `(a) / data(t) + bar + x(col.b)`: `/` groups before `+`, so it joined the
        # second plot's table before `+` could add the rest of that plot. Each atom
        # after it then reached the arrangement and was refused there, as if it belonged
        # to a plot on the left. Said here instead, where the parentheses are
        # missing. Only `/` can arrive this way in Python: `+` groups before `|`,
        # so a table alone on the right of `|` was written that way, and the
        # engine's refusal of a plot with no mark says what is missing. Julia
        # groups `|` with `+`, so it checks both.
        if operator == "/" and _only_a_table(right):
            raise GogError(
                "gog: `/` places one plot below another, and the plot below holds "
                "nothing but its table. `/` groups before `+`, so it joined that table "
                "before `+` could add the rest of its plot. Put each plot in "
                "parentheses: `(data(df) + point + ...) / (data(df) + bar + ...)`."
            )
        return _compose(left, right, "beside" if slot == "col" else "below")

    if isinstance(left, Arrangement):
        raise GogError(
            f"gog: `{operator}` faceted an arrangement of plots, and a facet splits *one* plot "
            f"by a column. Facet the plots before composing them: "
            f"`(plot {operator} facet(col.g)) {operator} other_plot`."
        )

    if isinstance(left, Atom):
        # The operator reached an atom instead of the plot. Two legitimate ways
        # in: an inner pair (`facet(a) / facet(b)`), whose slots the *outer*
        # operator assigns; and `y(col.b) / facet(col.g)`, where `/` bound
        # tighter than `+` and took the atom written just before it.
        if isinstance(right, Atom) and right.kind == "facet":
            if left.kind == "facet":
                return Atom(
                    "facet_pair",
                    first=left.fields["field"],
                    second=right.fields["field"],
                    wrap=left.fields.get("wrap") or right.fields.get("wrap"),
                    within=left.fields.get("within") or right.fields.get("within"),
                )
            if left.kind == "facet_pair":
                raise GogError(
                    "gog: a plot crosses at most two facet columns — one for the panel "
                    "rows, one for the columns."
                )
            # **An atom before `|` was put there by parentheses** (ruled 2026-12-24):
            # `+` groups before `|`, so a sentence without them hands `|` the whole
            # plot. So `(point | facet(col.g))` is a block holding a facet, and is
            # refused as one. `/` groups before `+`, so `y(col.b) / facet(col.g)` is
            # the sentence itself, and draws.
            if operator == "|":
                raise GogError(_block_with_facet())
            return Atom(
                "atom_then_facet",
                atom=left,
                facet=right.fields["field"],
                slot=slot,
                wrap=right.fields.get("wrap"),
                within=right.fields.get("within"),
            )
        # A plot on the right means two plots were being placed, and the operator,
        # which Python evaluates before `+`, caught the atom written just before it.
        # Only `/` groups before `+`, so only `/` says so; an atom before `|` and a
        # plot after it can only have been written that way.
        if isinstance(right, (Plot, Arrangement)):
            where = "below" if operator == "/" else "beside"
            why = "it groups before `+`, so " if operator == "/" else ""
            raise GogError(
                f"gog: `{operator}` places one plot {where} another, and {why}here it "
                f"joined `{_atom_shown(left)}` to the plot after it. Put each plot in "
                f"parentheses: `(data(df) + point + ...) {operator} "
                f"(data(df) + bar + ...)`."
            )
        raise GogError(
            f"gog: `{operator}` facets a *plot* — build the plot first, then facet it: "
            f"`data(df) + point + x(col.a) + y(col.b) {operator} facet(col.g)`."
        )

    if not isinstance(left, Plot):
        raise GogError(
            f"gog: `{operator}` facets a gog plot, and the left side is not one. Start "
            f"the sentence with `data()`: `data(df) + point + x(col.a) + y(col.b) "
            f"{operator} facet(col.g)`."
        )

    # The atoms written after the facet ride with it (`Atom.__add__`): the facet
    # first, then each atom, as written.
    if isinstance(right, Atom) and right.kind == "facet_then_atom":
        plot = _facet_join(left, right.fields["facet"], slot, operator)
        for atom in right.fields["atoms"]:
            plot = plot + atom
        return plot

    if not isinstance(right, Atom) or right.kind not in ("facet", "facet_pair"):
        raise GogError(
            f"gog: the right side of `{operator}` must be `facet(col.<name>)`."
        )

    plot = left._copy()
    plot.spec.setdefault("facet", {"col": None, "row": None})
    for taken in ([slot] if right.kind == "facet" else [slot, other]):
        _facet_slot_free(plot, taken)
    if right.kind == "facet":
        plot.spec["facet"][slot] = right.fields["field"]
    else:
        # `plot | facet(a) / facet(b)`: the operator's own slot takes the first
        # column written, the other slot the second — left to right, as read.
        plot.spec["facet"][slot] = right.fields["first"]
        plot.spec["facet"][other] = right.fields["second"]
    # The count rides with the column it was written on; which way the line runs
    # is the operator's, already settled. Carried even onto a crossing, where the
    # engine refuses it with the reason — dropping a binding in silence is what
    # spec §12 forbids.
    if right.fields.get("wrap") is not None:
        plot.spec["facet"]["wrap"] = right.fields["wrap"]
    # `within` the same way: it nests one column, and on a crossing the engine
    # says why it cannot.
    if right.fields.get("within") is not None:
        plot.spec["facet"]["within"] = right.fields["within"]
    return plot
