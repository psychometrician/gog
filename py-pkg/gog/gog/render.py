# render.py — the bridge: a table to the wire, a spec to the CLI, an SVG back
#
# The mirror of `r-pkg/gog/R/render.R`, and deliberately the same shape: find
# the binary, turn each table into the column-oriented wire form, hand
# `{spec, data}` to `gog-cli` on stdin, read the SVG off stdout and the
# diagnostics off stderr. No policy lives here. Which plots are legal, what a
# missing value does to a row, what `GOG_STRICT` means — all of that is
# `gog-core`'s, because a rule implemented in a binding is a rule the other
# bindings will get wrong (spec §14).

import json
import math
import os
import re
import shutil
import subprocess
import sys
import tempfile
import uuid
import webbrowser
from datetime import date, datetime, timedelta
from typing import Any, Dict, List, Optional, Tuple

from .errors import GogError
from .geo import as_table as as_geo_table

# ---------------------------------------------------------------------------
# Find the gog-cli binary
# ---------------------------------------------------------------------------


def _bundled_cli() -> Optional[str]:
    """The engine shipped inside this wheel, if this is an installed copy.

    A released wheel carries `gog-cli` for its own platform, built by CI, so an
    installed package draws on a machine with no Rust toolchain and no checkout.
    A development copy has no `_bin/` and falls through to the build below.

    The executable bit is restored if it went missing: a zip records the mode,
    but not every tool that repacks or copies a wheel preserves it, and the
    failure that produces (`Permission denied` from a subprocess) says nothing
    about what to do.
    """
    binary = os.path.join(
        os.path.dirname(os.path.abspath(__file__)),
        "_bin",
        "gog-cli.exe" if os.name == "nt" else "gog-cli",
    )
    if not os.path.isfile(binary):
        return None
    if os.name != "nt" and not os.access(binary, os.X_OK):
        try:
            os.chmod(binary, os.stat(binary).st_mode | 0o111)
        except OSError:
            return None
    return binary


def engine_version_note(cli: str, ours: Optional[str] = None) -> Optional[str]:
    """What to say about an engine whose version is not this package's, or None.

    The engine a session finds can come from another release: a stale build in a
    checkout, an unrelated `gog-cli` on PATH. It drew and said nothing, so a plot
    that differed from this release's looked like this release's own, and a key
    this release sends was refused by the older engine with no word about why.
    The same sentence JavaScript and Julia print, with Python's spelling of the fix.

    `--version` is asked with an empty stdin, so an engine too old to know the
    flag fails on the empty request instead of waiting for one. An engine that
    cannot answer at all is left to the render, which reports it in the engine's
    words.
    """
    if ours is None:
        from . import __version__ as ours
    try:
        asked = subprocess.run([cli, "--version"], stdin=subprocess.DEVNULL,
                               capture_output=True, text=True, timeout=30)
    except (OSError, subprocess.SubprocessError):
        return None
    theirs = asked.stdout.strip()
    if asked.returncode != 0 or not theirs or theirs == ours:
        return None
    return (
        f"gog: this is gog {ours}, and the engine it found is {theirs} (`{cli}`), so "
        f"plots draw as {theirs} draws them. Point at the engine for {ours} with "
        "`os.environ['GOG_CLI_PATH'] = '/path/to/gog-cli'`, or in a gog checkout build "
        "it with `cargo build --release -p gog-cli`."
    )


# Each engine is asked once a session, so a mismatch is said once and a match
# costs one extra process, not one per plot. An engine named by `GOG_CLI_PATH` is
# not asked: the reader chose that one.
_ASKED_ENGINES: set = set()


def _checked_engine(cli: str) -> str:
    if cli not in _ASKED_ENGINES:
        _ASKED_ENGINES.add(cli)
        note = engine_version_note(cli)
        if note is not None:
            print(note, file=sys.stderr)
    return cli


def find_gog_cli() -> str:
    """Locate the engine: an override, the shipped one, PATH, then a local build."""
    # A set path that names no file is refused rather than passed over: falling
    # through would draw with an engine nobody chose. The same sentence in all
    # four bindings, each with its own spelling of the fix.
    env_path = os.environ.get("GOG_CLI_PATH", "")
    if env_path:
        if os.path.isfile(env_path):
            return env_path
        what = ("which is a folder, not the engine itself. Point it at the `gog-cli` file inside it,"
                if os.path.isdir(env_path) else
                "and no file is there. Point it at the `gog-cli` file,")
        raise GogError(
            f"gog: `GOG_CLI_PATH` is set to `{env_path}`, {what} or unset it with "
            "`del os.environ['GOG_CLI_PATH']` to use the engine gog finds by itself."
        )

    # Before PATH, because the binary that shipped with this package is the one
    # whose wire format matches it. An unrelated `gog-cli` earlier on PATH would
    # otherwise silently answer for it.
    bundled = _bundled_cli()
    if bundled:
        return _checked_engine(bundled)

    on_path = shutil.which("gog-cli")
    if on_path:
        return _checked_engine(on_path)

    exe = "gog-cli.exe" if os.name == "nt" else "gog-cli"
    # Walk up from this file as well as from the working directory, so a plot
    # drawn from anywhere inside the repo finds the build.
    roots = [os.getcwd()]
    here = os.path.dirname(os.path.abspath(__file__))
    for _ in range(5):
        here = os.path.dirname(here)
        roots.append(here)
    for root in roots:
        for build in ("release", "debug"):
            candidate = os.path.join(root, "target", build, exe)
            if os.path.isfile(candidate):
                return _checked_engine(candidate)

    raise GogError(
        "gog: cannot find the `gog-cli` binary — the engine that draws the plot.\n"
        "  Build it:  cargo build --release -p gog-cli\n"
        "  Or point at one:  os.environ['GOG_CLI_PATH'] = '/path/to/gog-cli'"
    )


# ---------------------------------------------------------------------------
# A Python table → the wire
#
# The wire form is column-oriented and typed by which map a column lands in:
#
#   floats   {"gdp": [1.0, 2.0, null]}      numbers, and temporal values
#   strings  {"continent": ["Asia", null]}  text
#   levels   {"size": ["Low", "High"]}      a declared category order
#   dates    {"day": "day"}                 a column of floats read as time
#
# Two tables are accepted, for one reason each. A dict of lists is Python with
# nothing installed, which is what a smoke test and a first plot should need.
# Anything carrying `.columns` and `df[name]` is pandas (and polars, and
# whatever else adopts the shape) — duck-typed rather than imported, so the
# binding keeps the engine's promise of depending on nothing. A geographic
# object (a GeoDataFrame, `__geo_interface__`, a GeoJSON dict) is turned into a
# table of the first kind before either is read (`geo.py`).
# ---------------------------------------------------------------------------


def _is_missing(value: Any) -> bool:
    """None, NaN, NaT, pandas NA — everything that means 'no value here'."""
    if value is None:
        return True
    try:
        return bool(value != value)
    except Exception:
        # pandas' NA is not even comparable to itself without raising; a value
        # that cannot answer "am I myself" is missing by any useful reading.
        return True


def _as_number(value: Any) -> Optional[float]:
    """The value as a float, or None if it is not a number.

    A bool is deliberately not a number. R's `is.numeric(TRUE)` is FALSE and a
    logical column crosses as text, so a flag is a category in both bindings —
    two colors, a legend with two rows, not an axis running 0 to 1.
    """
    if isinstance(value, bool):
        return None
    if isinstance(value, (int, float)):
        return float(value)
    # numpy scalars are not int/float subclasses on every platform, but they do
    # convert; str/bytes define no __float__, so they cannot slip through here.
    if hasattr(value, "__float__") and not isinstance(value, (str, bytes)):
        try:
            return float(value)
        except (TypeError, ValueError):
            return None
    return None


def _epoch_seconds(value: Any) -> float:
    """Seconds since 1970-01-01, the engine's one temporal unit.

    Timezone-naive on purpose, as in the R binding: the engine draws the clock
    time the reader sees, so an aware datetime contributes its own wall clock
    and no zone survives the trip to disagree with it later.
    """
    if isinstance(value, datetime):
        naive = value.replace(tzinfo=None)
        days = naive.date().toordinal() - date(1970, 1, 1).toordinal()
        seconds = naive.hour * 3600 + naive.minute * 60 + naive.second
        return days * 86400.0 + seconds + naive.microsecond / 1e6
    return (value.toordinal() - date(1970, 1, 1).toordinal()) * 86400.0


def _column_values(frame: Any, name: str, table: str,
                   read: bool = True) -> Tuple[List[Any], Optional[List[str]]]:
    """One column as a plain list, plus its declared category order if it has one."""
    series = frame[name]

    # A pandas Categorical is Python's factor: the categories are a *declared*
    # order, and dropping them is the bug the R binding's `levels` map exists to
    # stop — the chart falls back to the order of the rows and says nothing.
    # Both kinds count, ordered or not: plenty of tables use a categorical
    # purely to fix display order and mean nothing mathematical by it.
    #
    # Python has no `ordered()` of its own (spec §9, 2026-10-20): gog does not
    # manipulate data, and a pandas `Categorical`, a polars `Enum` and a pyarrow
    # dictionary each already declare an order, read below. Only JavaScript,
    # which has no categorical type at all, keeps gog's `ordered()`.
    categories = None
    cat = getattr(series, "cat", None)
    if cat is not None and hasattr(cat, "categories"):
        categories = [str(c) for c in cat.categories]
    # A bare `pd.Categorical`, not wrapped in a Series, is how a dict of lists
    # declares an order, and it has `.categories` but no `.cat`, so it was read
    # as plain text and fell into row order without a word. Read by name, as
    # pandas is not a dependency.
    elif type(series).__name__ == "Categorical" and hasattr(series, "categories"):
        categories = [str(c) for c in series.categories]
    # A polars `Enum` declares its categories on its dtype, in the order they were
    # written, and polars has no `.cat.categories`, so the declared order was lost
    # and the bars fell into row order without a word. Read by name, as polars is
    # not a dependency. A plain polars `Categorical` declares no order, so row
    # order is right for it.
    elif type(getattr(series, "dtype", None)).__name__ == "Enum":
        categories = [str(c) for c in series.dtype.categories]
    # A pyarrow dictionary column is its categorical, and its dictionary is the
    # declared order.
    elif type(getattr(series, "type", None)).__name__ == "DictionaryType":
        categories = [str(c) for c in series.combine_chunks().dictionary.to_pylist()]

    # A numpy array of moments or of lengths of time says so on its dtype, and
    # `tolist()` loses it below a microsecond: a `datetime64[ns]` column came
    # back as integers and drew as a number axis, in silence. A length of time
    # has no scale in gog (see `to_wire`), and it is refused here because this
    # is the last place it is still recognizable.
    kind = getattr(getattr(series, "dtype", None), "kind", None)
    if type(series).__module__ == "numpy" and kind == "m":
        if not read:
            return [None] * len(series), None
        raise GogError(_duration_refusal(name, table))
    if type(series).__module__ == "numpy" and kind == "M" and \
            re.search(r"\[(h|m|s|ms|us|ns|ps|fs|as)\]", series.dtype.str):
        series = series.astype("datetime64[us]")

    if hasattr(series, "tolist"):
        values = series.tolist()
    elif hasattr(series, "to_pylist"):
        values = series.to_pylist()
    elif isinstance(series, (list, tuple)):
        values = list(series)
    else:
        try:
            values = list(series)
        except TypeError:
            raise GogError(
                f"gog: column `{name}` of `{table}` is not a column — a column is a "
                f"list of values, one per row. A single value is a length-1 list: "
                f"`{{'{name}': [{series!r}]}}`."
            ) from None
    return values, categories


def _duration_refusal(name: str, table: str) -> str:
    return (
        f"gog: column `{name}` of `{table}` holds lengths of time, and gog has no "
        f"scale for a duration. Make it a number in the unit you mean, such as hours: "
        f"`{table}['{name}'].dt.total_seconds() / 3600` for a pandas column, or "
        f"`td.total_seconds() / 3600` for each `timedelta`."
    )


def _frame_columns(frame: Any, table: str) -> List[str]:
    if isinstance(frame, dict):
        return list(frame.keys())
    # A polars LazyFrame is a query that has not run, so it has no rows to read,
    # and indexing it failed with polars' own TypeError.
    if type(frame).__name__ == "LazyFrame":
        raise GogError(
            f"gog: `{table}` is a polars LazyFrame, which has not been run, so it has "
            f"no rows to draw yet. Collect it first: `data(frame.collect())`."
        )
    # A pyarrow Table answers `.columns` with the columns themselves, not their
    # names, which failed as a raw KeyError. Its names are `column_names`.
    names = getattr(frame, "column_names", None)
    if isinstance(names, list):
        return [str(c) for c in names]
    columns = getattr(frame, "columns", None)
    if columns is not None:
        return [str(c) for c in columns]
    raise GogError(
        "gog: `data()` takes a table — a dict of columns "
        "(`{'x': [1, 2], 'y': [3, 4]}`) or a DataFrame (pandas, polars). "
        f"Got {type(frame).__name__}."
    )


class Query:
    """A table named by a SQL query instead of held in memory.

    **Deliberately not executed when it is written.** A query that ran at the
    moment the sentence was built would foreclose pushing the transform down to
    the database, because the planner has to see the whole sentence before it can
    know what to ask for. So this holds the connection and the text, and
    `resolve()` runs exactly once, at render.

    The connection is the caller's own object and gog never opens one: no
    credentials, no driver dependency, no socket of its own. That is the same
    duck-typing that lets `data()` take a pandas frame without pandas being a
    dependency, one level out.
    """

    __slots__ = ("connection", "sql")

    def __init__(self, connection: Any, sql: str) -> None:
        self.connection = connection
        self.sql = sql

    def __repr__(self) -> str:
        text = self.sql if len(self.sql) <= 40 else self.sql[:37] + "..."
        return f"query({text!r})"

    def resolve(self, table: str) -> Dict[str, List[Any]]:
        """Run the query and return a dict of columns — a table `to_wire` eats."""
        return _rows_from_connection(self.connection, self.sql, table)


def _rows_from_connection(con: Any, sql: str, table: str) -> Dict[str, List[Any]]:
    """Run `sql` on `con`, as a dict of columns.

    Two protocols, tried in this order, and **the order is not arbitrary**:
    DuckDB satisfies both, and only its PEP 249 side returns rows (its `.sql()`
    hands back a relation, not a frame). A `SparkSession` has no `.cursor` at
    all, so the two cases never overlap — checked rather than assumed.

    1. **PEP 249**, Python's database API — `sqlite3`, DuckDB, `psycopg`,
       `pyodbc`, `databricks-sql-connector`, Snowflake. The standard, so it goes
       first.
    2. **Spark** — a `SparkSession`, whose `.sql()` returns a DataFrame that
       `.toPandas()` collects. This is the Databricks route, where the table is
       a Unity Catalog table and the session is already in the notebook.
    """
    if hasattr(con, "cursor"):
        cursor = con.cursor()
        try:
            cursor.execute(sql)
            if cursor.description is None:
                raise GogError(
                    f"gog: the query for `{table}` returned no columns. `query()` "
                    f"takes a SELECT — a statement that produces a table."
                )
            names = [str(d[0]) for d in cursor.description]
            rows = cursor.fetchall()
        finally:
            close = getattr(cursor, "close", None)
            if close is not None:
                close()
        return {name: [row[i] for row in rows] for i, name in enumerate(names)}

    if hasattr(con, "sql"):
        frame = con.sql(sql)
        collect = getattr(frame, "toPandas", None)
        if collect is None:
            raise GogError(
                f"gog: `query()` ran `{table}` on a Spark-shaped connection, but its "
                f"result has no `toPandas()`, so the rows cannot be collected."
            )
        return collect()

    raise GogError(
        "gog: `query()` takes a database connection and a SELECT — "
        "`query(con, 'SELECT ...')`. The connection must be either a PEP 249 one "
        "(`sqlite3`, DuckDB, `psycopg`, `databricks-sql-connector` — anything with "
        "`.cursor()`) or a Spark session (`.sql()`). "
        f"Got {type(con).__name__}, which is neither. If the rows are already in "
        "hand, that is a table: `data(df)`."
    )


def _spec_words(node: Any, words: Optional[set] = None) -> set:
    """Every word a specification holds, as a value or as a key.

    A column the engine reads is always named in one of its fields, so this is a
    superset of the columns a sentence reads, which is all `to_wire` needs.
    """
    if words is None:
        words = set()
    if isinstance(node, dict):
        for key, value in node.items():
            words.add(str(key))
            _spec_words(value, words)
    elif isinstance(node, (list, tuple)):
        for value in node:
            _spec_words(value, words)
    elif isinstance(node, str):
        words.add(node)
    return words


def to_wire(frame: Any, table: str, reads: Optional[set] = None,
            keep: Optional[set] = None) -> Dict[str, Any]:
    """A table in the engine's column-oriented wire form.

    `reads` is every word the specification holds (`_spec_words`). A value no
    scale can place, a length of time or an infinity, and a column of mixed
    types, are refused only in a column named there. In a column the sentence
    never names they change nothing, as a missing value changes nothing there, so
    the column crosses as missing. `None` refuses them in every column.

    `keep` is the columns the plots read, as the engine names them
    (`_columns_read`), and only those are written. A table holding none of them
    is written whole: its rows are still counted, and a name it lacks is reported
    by the engine as before. `None` writes every column.
    """
    floats: Dict[str, List[Optional[float]]] = {}
    strings: Dict[str, List[Optional[str]]] = {}
    levels: Dict[str, List[str]] = {}
    dates: Dict[str, str] = {}

    # A geographic object becomes the table of its positions here and nowhere
    # else (§8, "The table may be geographic"). This is the one function that
    # reads a table's columns, reached by `_payload` for every drawing and by
    # `_interactive_block` for the page, so neither can see the object's
    # `geometry` where the plot reads `lon`. `data()` already checked it, and
    # kept it as given so that one object bound twice is one table.
    frame = as_geo_table(frame, table)

    names = _frame_columns(frame, table)
    if keep is not None and any(name in keep for name in names):
        names = [name for name in names if name in keep]
    for name in names:
        read = reads is None or name in reads
        values, categories = _column_values(frame, name, table, read)
        present = [v for v in values if not _is_missing(v)]

        # A column is one type — the engine's table has a `Float` column and a
        # `Str` column and nothing that is both. Deciding by majority, or by the
        # first row, would be the silent drop §12 forbids one level down, so a
        # mixed column is refused here where the caller can still see which
        # column it was.
        #
        # A **declared order** is asked first, because it says what the column
        # is whatever its values look like: categories, in that order. Asked
        # after the numbers, it was lost whenever the categories were numbers —
        # a `Categorical` of 2019, 2020 and 2021 crossed as a column of years to
        # measure, and a horizontal bar per year came out as vertical bars as
        # long as the year. R sends a factor's labels plus its levels, so each
        # value is written with the same `str` the levels were.
        if categories is not None:
            strings[name] = [None if _is_missing(v) else str(v) for v in values]
            levels[name] = categories
        elif present and all(isinstance(v, timedelta) for v in present):
            # A length of time has no scale: a `timedelta` crossed as text,
            # "1:00:00", and drew as categories in each binding's own spelling.
            if not read:
                floats[name] = [None] * len(values)
                continue
            raise GogError(_duration_refusal(name, table))
        elif present and all(isinstance(v, datetime) for v in present):
            floats[name] = [None if _is_missing(v) else _epoch_seconds(v) for v in values]
            dates[name] = "second"
        elif present and all(isinstance(v, date) for v in present):
            floats[name] = [None if _is_missing(v) else _epoch_seconds(v) for v in values]
            dates[name] = "day"
        elif all(_is_missing(v) or _as_number(v) is not None for v in values):
            numbers = [None if _is_missing(v) else _as_number(v) for v in values]
            # An infinity is not missing (`inf != inf` is False), and `json.dumps`
            # refused it with a raw ValueError. It is a value no scale can place,
            # and the other three bindings refuse it in the same words.
            infinite = next((v for v in numbers if v is not None and math.isinf(v)), None)
            if infinite is not None and not read:
                numbers = [None if v is not None and math.isinf(v) else v for v in numbers]
            elif infinite is not None:
                raise GogError(
                    f"gog: column `{name}` of `{table}` holds {infinite}, which is not a "
                    f"number a scale can place. Use `None` for a missing value."
                )
            floats[name] = numbers
        elif all(_is_missing(v) or _as_number(v) is None for v in values):
            strings[name] = [None if _is_missing(v) else str(v) for v in values]
        elif not read:
            # A column of mixed types changes nothing in a column the sentence
            # never names, as a length of time does not, so it crosses as
            # missing. Refused there, it was refused for a small table and not
            # for a large one, whose unread columns are not sent at all.
            floats[name] = [None] * len(values)
        else:
            kinds = sorted({type(v).__name__ for v in present})
            raise GogError(
                f"gog: column `{name}` of `{table}` mixes {' and '.join(kinds)} — a "
                f"column is one type, because a scale reads it as one kind of thing. "
                f"Make it numbers (a position, a magnitude) or text (a category)."
            )

    return {"floats": floats, "strings": strings, "levels": levels, "dates": dates}


# ---------------------------------------------------------------------------
# Render to an SVG string
# ---------------------------------------------------------------------------


def _not_a_plot(obj: Any) -> str:
    """What to say when something that is not a plot is asked to draw.

    A facet with no plot is the likely one, reached by `facet(g) | facet(g)`: it
    raised `AttributeError: 'Atom' object has no attribute '_wire'`. The direction
    is the sentence that facets a plot.
    """
    from .spec import Atom  # spec imports this module, so it is reached here

    if isinstance(obj, Atom) and obj.kind == "block":
        return (
            "gog: this is a block, atoms to join to a plot, with no table to draw. Join "
            "it to a plot: `data(df) + point + x(col.a) + y(col.b) + block`."
        )
    if isinstance(obj, Atom) and obj.kind in ("facet", "facet_pair", "atom_then_facet",
                                              "facet_then_atom"):
        return (
            "gog: this is `facet()` with no plot to split. A facet splits a plot by a "
            "column, so build the plot first and facet it: "
            "`data(df) + point + x(col.a) + y(col.b) | facet(col.g)`."
        )
    return (
        "gog: this is not a plot, so there is nothing to draw. A plot starts with "
        "`data()`: `data(df) + point + x(col.a) + y(col.b)`."
    )


# A request is cut to the columns its plots read when its tables hold at least
# this many values (rows times columns, over every table), and is sent whole
# below it. Asking the engine which columns those are starts a second process,
# 3 to 5 ms, about what writing two unread columns of 10,000 rows costs; at
# 100,000 rows the same two columns cost 100 ms, and at a million most of a
# render. A smaller request is sent byte for byte as it always was.
_TRIM_FROM = 50_000


def _value_count(frame: Any, table: str) -> int:
    """Rows times columns, or 0 for a table whose size cannot be read here. Such
    a table is sent whole, and `to_wire` says what is wrong with it."""
    try:
        names = _frame_columns(frame, table)
        return len(names) * len(frame[names[0]]) if names else 0
    except Exception:
        return 0


def _columns_read(spec: Any) -> Optional[set]:
    """The columns the plots read, as the engine names them from the spec alone
    (`gog-cli --columns`), or None when it gave no answer.

    Which columns those are is the engine's to say, as for `--prune`, so the list
    lives in one place. An engine older than the question answers with something
    that is not a list of names, and then every column is sent, as it always was.
    """
    try:
        result = subprocess.run(
            [find_gog_cli(), "--columns"],
            input=json.dumps({"spec": spec}, allow_nan=False),
            capture_output=True,
            text=True,
            encoding="utf-8",
        )
        names = json.loads(result.stdout) if result.returncode == 0 else None
    except (OSError, GogError, ValueError):
        return None
    if isinstance(names, list) and all(isinstance(name, str) for name in names):
        return set(names)
    return None


def _payload(plot: Any, salt: Optional[str] = None, pointer: bool = False) -> str:
    """The engine's input for a plot or an arrangement, as JSON.

    Split out of `render_svg` when `save_gif` became a second caller. Two
    functions serializing the same object is two chances to disagree about a
    number's precision or about what a missing value crosses as, and that
    disagreement would surface as a GIF that does not match the plot beside it.
    """
    if not hasattr(plot, "_wire"):
        raise GogError(_not_a_plot(plot))
    spec, frames = plot._wire()
    # A `query()` table is resolved here and nowhere else — one place, at render,
    # which is what leaves room for the planner to rewrite the sentence before
    # the database is ever asked (the pushdown design).
    #
    # A geographic object becomes its table here as well as in `to_wire`, which
    # leaves a table as it is, so that its rows are counted below.
    frames = {
        name: as_geo_table(frame.resolve(name) if isinstance(frame, Query) else frame, name)
        for name, frame in frames.items()
    }
    # Large tables are cut to the columns the plots read before they are written.
    keep = None
    if sum(_value_count(frame, name) for name, frame in frames.items()) >= _TRIM_FROM:
        keep = _columns_read(spec)
    request = {
        "spec": spec,
        "data": {name: to_wire(frame, name, _spec_words(spec), keep)
                 for name, frame in frames.items()},
    }
    # A drawing embedded in a page names its ids after the block it sits in
    # (`html_of`); a drawing written to a file sends no salt and stays byte for
    # byte the same.
    if salt is not None:
        request["salt"] = salt
    # A page block asks for the frames that let the page read the row under the
    # pointer (`pointer`); a file written to disk never does, and stays byte for
    # byte the same.
    if pointer:
        request["pointer"] = True

    # allow_nan=False is a backstop, not a policy: a NaN reaches the wire as the
    # bare token `NaN`, which is not JSON and which serde rejects with a parse
    # error naming a byte offset. Every missing value has already become `null`
    # in `to_wire`, so this can only fire on a bug here — and failing loudly
    # beats handing the engine something it must guess at.
    return json.dumps(request, allow_nan=False)


def render_svg(plot: Any) -> str:
    """Draw a plot and return the SVG as a string.

    This package turns the plot into one request, the sentence and its tables,
    and gog's engine draws it, so one sentence draws the same SVG from any of
    gog's four languages (R, Python, Julia, JavaScript). A plot the engine
    refuses raises `GogError`, and the message says what to change. A note
    about a plot that draws, such as how many rows with a missing value were
    left out, is printed on stderr.

    gog looks for its engine in four places, in this order: the file named by
    the environment variable `GOG_CLI_PATH`, the copy installed with the
    package, `gog-cli` on your `PATH`, and a build in a checkout of gog's
    source.

    Parameters
    ----------
    plot : Plot or Arrangement
        A plot built with `data() + ...`, or plots arranged with `|` and `/`.

    Returns
    -------
    str
        The SVG.

    Examples
    --------
    >>> cars = {"wt": [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
    ...         "mpg": [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4]}
    >>> p = data(cars) + point + x(col.wt) + y(col.mpg)
    >>> svg = render_svg(p)
    """
    return _draw_svg(plot)


def _draw_svg(plot: Any, salt: Optional[str] = None, pointer: bool = False) -> str:
    """`render_svg`, with the salt and the pointer a page block passes (`html_of`)."""
    payload = _payload(plot, salt, pointer)

    result = subprocess.run(
        [find_gog_cli()],
        input=payload,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )

    messages = result.stderr.strip()
    if result.returncode != 0:
        # The diagnostics *are* the error. Surfacing them as-is rather than
        # wrapping them in an exit-code message keeps the direction the engine
        # wrote (spec §12).
        raise GogError(messages or f"gog-cli exited with status {result.returncode}")

    # Non-fatal diagnostics — an Assumption, a dropped row — belong beside the
    # plot, not inside it: stderr, exactly where the engine put them.
    if messages:
        print(messages, file=sys.stderr)

    return result.stdout


# ---------------------------------------------------------------------------
# Showing the plot — a notebook, a file, a browser
# ---------------------------------------------------------------------------


# Where the browser assets live: the WebAssembly engine, and the module that
# drives it. Overridable the way the CLI path is, and for the same reason — a
# book wants one cached file beside its HTML where a notebook wants the bytes
# carried inside it.
WASM_URL: Optional[str] = os.environ.get("GOG_WASM_URL") or None
JS_URL: Optional[str] = os.environ.get("GOG_JS_URL") or None


def _find_wasm_assets() -> Optional[Tuple[str, str]]:
    """The engine and its runtime, or None — in which case plots stay static.

    Searched the way `find_gog_cli` searches for the binary: an installed copy
    carries its own, and a checkout is *walked up to* rather than counted, since
    the distance to the root differs between a script, a notebook and a test.
    """
    here = os.path.dirname(os.path.abspath(__file__))
    bundled = (os.path.join(here, "_www", "gog.wasm"),
               os.path.join(here, "_www", "interactive.js"))
    if all(os.path.exists(p) for p in bundled):
        return bundled

    for start in (os.getcwd(), here):
        root = os.path.abspath(start)
        for _ in range(7):
            pair = (
                os.path.join(root, "gog-wasm", "target", "wasm32-unknown-unknown",
                             "release", "gog_wasm.wasm"),
                os.path.join(root, "js-pkg", "gog", "src", "interactive.js"),
            )
            if all(os.path.exists(p) for p in pair):
                return pair
            parent = os.path.dirname(root)
            if parent == root:
                break
            root = parent
    return None


def _find_view_module() -> Optional[str]:
    """The view module alone, or None: zoom out, zoom in, fit and save as PNG.

    Every plot carries it and it asks the engine nothing, so it is looked for
    apart from the engine. A wheel ships it on its own terms, as a checkout has
    it beside its source, and found only beside the engine, as it once was, it
    went missing with the engine and took every plot's buttons with it.
    """
    here = os.path.dirname(os.path.abspath(__file__))
    bundled = os.path.join(here, "_www", "view.js")
    if os.path.exists(bundled):
        return bundled

    for start in (os.getcwd(), here):
        root = os.path.abspath(start)
        for _ in range(7):
            view = os.path.join(root, "js-pkg", "gog", "src", "view.js")
            if os.path.exists(view):
                return view
            parent = os.path.dirname(root)
            if parent == root:
                break
            root = parent
    return None


def _inline_modules(paths: List[str]) -> str:
    """The modules' own source, ready to be placed inside `<script type="module">`.

    **A `data:` URL cannot be imported where a page has a content-security
    policy**, and every host that shows a plot outside a plain browser has one:
    JupyterLab, VS Code notebooks, and the Positron and RStudio viewer panes.
    `script-src` there does not list `data:`, so importing the module from one is
    refused, silently, because a blocked module import throws nothing the page
    can catch. The plot still drew, since the SVG is markup, and every control
    was missing. Inlining the source survives that policy: an inline module runs
    under `script-src 'unsafe-inline'`, and needs no URL of any scheme.
    """
    src = "\n".join(open(p, encoding="utf-8").read() for p in paths)
    # `interactive.js` takes its view helpers from the sibling file. Inlined,
    # that specifier has nothing to resolve against, and both files are already
    # in this one scope, so the two statements naming it go.
    return re.sub(r'(?:import|export)\s*\{[^}]*\}\s*from\s*"\./view\.js";?', "", src)


def _wasm_expression(path: str) -> str:
    """The engine as a JavaScript expression: a URL, or `{ base64: "…" }`.

    The bytes as text need no fetch, no scheme, nothing the policy can refuse.
    Text rather than decoded bytes because the page keeps one engine for all its
    plots, keyed by this text, and decodes it only when no plot on the page has
    started one.
    """
    import base64

    if WASM_URL:
        return f'"{WASM_URL}"'
    with open(path, "rb") as handle:
        b64 = base64.b64encode(handle.read()).decode("ascii")
    return f'{{ base64: "{b64}" }}'


def _module_specifier(url: str) -> str:
    """An `import` needs a module specifier, which is stricter than a URL.

    A bare word like `"gog.js"` is reserved for import maps, so a browser
    refuses it outright: the script never runs, no asset is requested, and the
    page shows the static plot with nothing in the console explaining why. That
    silence is why this normalizes rather than documents — a bare filename is
    the natural thing to configure and the one spelling that fails.
    """
    if re.match(r"^(data:|https?:|file:|/|\./|\.\./)", url):
        return url
    return "./" + url


def _needs_engine(spec: Dict[str, Any]) -> bool:
    """Two reasons to carry the engine, not one. A plot in the cube has an angle worth dragging; a plot that names a brush has a bound worth moving. A flat plot with neither stays a still image and pays nothing."""
    return _is_spatial(spec) or bool(spec.get("brush"))


def _is_spatial(spec: Dict[str, Any]) -> bool:
    """Does this spec draw in the cube?

    The twin of `isSpatial` in the browser module and of `space_of` in the
    engine. A bound `z` projects a plot even when the coordinate still reads
    "flat", so naming `space()` is sufficient and not necessary.
    """
    coord = spec.get("coord")
    # The cube's view, or the globe's: both carry an angle worth dragging.
    if isinstance(coord, dict) and (
        coord.get("space") is not None or coord.get("globe") is not None
    ):
        return True
    # A network's cube is written `space()`, so the test above covers it;
    # `network()` is flat and has nothing to drag.
    if spec.get("z") is not None:
        return True
    for layer in spec.get("layers") or []:
        if (layer.get("encodings") or {}).get("z") is not None:
            return True
    # An arrangement: one cell in the cube makes it carry the engine.
    #
    # **Both spellings are read**, and this binding emits the first of them: a
    # `Arrangement` writes its list as `cells`, so looking only for `plots` answered
    # False for every composed cube and shipped no engine at all. The page drew
    # perfectly and would not turn, which is the failure that hides — a picture
    # with a gesture missing looks like a picture.
    cells = spec.get("cells") or spec.get("plots") or []
    return any(_needs_engine(cell) for cell in cells)


def _interactive_block(plot: Any, container_id: str, svg: Optional[str] = None) -> str:
    """The script that upgrades a static cube into a turnable one, or ""."""
    try:
        spec, frames = plot._wire()
    except Exception:
        return ""
    # **`_wire()` hands back raw frames, not wire tables.** `render_svg` converts
    # them with `to_wire` before the engine sees them and this did not, so the
    # browser engine received a bare frame, read each column *name* where a type
    # group belongs, and refused every column. Static drawing was unaffected,
    # because that path goes through `render_svg`, which is why it survived: the
    # SVG harness compares pictures the CLI drew and never reaches this block.
    # It broke 3-D, `brush` and `play` for every Python user.
    data = {name: to_wire(frame, name, _spec_words(spec)) for name, frame in frames.items()}
    # Two questions, not one. Carrying the *engine* has two reasons — an angle
    # worth dragging, a bound worth moving — and both redraw. Carrying the
    # *module* has a third, and it is every plot: looking closer. A zoom scales
    # the SVG's viewBox and recomputes nothing, so it needs this file and not the
    # WebAssembly beside it, 65 KB against 861 KB.
    needs_engine = _needs_engine(spec)

    # **Can the page read the row under the pointer?** The engine says, in the
    # drawing: a panel whose marks stand at their own values carries a frame marked
    # `data-gog-place="row"` when the drawing was asked for one (`html_of`), one
    # whose marks `jitter`, `dodge`, `stack` or `repel` moved is marked `moved` and
    # carries where each was drawn, and both only while the table is short enough
    # to carry. Asked of the drawing rather than worked out here, so the rule lives
    # in the engine alone.
    readable = svg is not None and (
        'data-gog-place="row"' in svg or 'data-gog-place="moved"' in svg)

    def request() -> str:
        return _pruned(json.dumps({"spec": spec, "data": data, "pointer": True}))

    # The buttons and the engine are found apart. Beside the engine, the view
    # module is the one next to it, since the two are inlined together and the
    # engine's module imports from its sibling. With no engine, it is looked for
    # on its own, so a plot that needs the engine keeps its buttons and stays
    # the still picture it already is.
    assets = _find_wasm_assets()
    view_path = (
        _find_view_module()
        if assets is None
        else os.path.join(os.path.dirname(assets[1]), "view.js")
    )
    if view_path is None:
        return ""

    # A flat plot names the smaller module and sends no data: `mountView` takes a
    # container and stops, so the block is one line beside an 8 KB module where
    # naming `interactive.js` inlined 88 KB and the whole table again.
    #
    # A plot whose rows the page can read carries its table, its named columns
    # only, and names the row under the pointer: still no engine, so this works
    # where a host refuses WebAssembly.
    if not needs_engine or assets is None:
        entry = "mountReadout" if readable else "mountView"
        head = (
            f'import {{ {entry} }} from '
            f'"{_module_specifier(JS_URL.replace("interactive.js", "view.js"))}";\n'
            if JS_URL
            else _inline_modules([view_path]) + "\n"
        )
        call = (
            f'mountReadout("{container_id}", {request()});\n'
            if readable
            else f'mountView("{container_id}");\n'
        )
        return '\n<script type="module">\n' f"{head}" f"{call}" "</script>\n"
    wasm_path, js_path = assets

    # The module arrives one of two ways, and the engine likewise. A book names
    # files it serves; everything else carries them, because a notebook cell has
    # no server behind it and a temp page in a viewer pane has no directory.
    head = (
        f'import {{ mount }} from "{_module_specifier(JS_URL)}";\n'
        if JS_URL
        else _inline_modules([view_path, js_path]) + "\n"
    )

    return (
        '\n<script type="module">\n'
        f"{head}"
        f'mount("{container_id}", {request()}, '
        f"{{ wasm: {_wasm_expression(wasm_path)} }});\n"
        "</script>\n"
    )


def _pruned(request: str) -> str:
    """The request holding only the columns its spec names, for a page to carry.

    A plot that needs the engine in the browser carries its request into the page,
    and a column the sentence never maps has no business being published there.
    Which columns the plot reads is the engine's to say (`gog-cli --prune`), so the
    list lives in one place rather than in four bindings. An engine too old to
    answer writes back something that is not a request, and then the whole request
    is carried, as it always was, rather than a page that cannot draw.
    """
    out = _engine_pruned(request)
    return request if out is None else out


def _engine_pruned(request: str) -> Optional[str]:
    """The engine's answer to `--prune`, or None when it gave none.

    `save_json()` needs to tell the two apart: a page may carry the whole
    request, but a file written to be shared must not.
    """
    try:
        result = subprocess.run(
            [find_gog_cli(), "--prune"],
            input=request,
            capture_output=True,
            text=True,
            encoding="utf-8",
        )
    except (OSError, GogError):
        return None
    out = result.stdout.strip()
    return out if result.returncode == 0 and out.startswith("{") else None


def refusal_block(message: str) -> str:
    """A refusal, shown in a cell as the sentence the engine wrote.

    The engine takes trouble over these: every one names what it would not do
    and what to write instead. A display hook that lets the exception through
    buries that sentence under frames from this file and from the frontend's
    internals, and not one of those lines is anywhere the author can act. So the
    hook shows the message and the cell stays readable.

    Only the *display* path does this. `render_svg()` and `save()` still raise,
    so a script still stops, an `error: true` chunk still errors, and every
    check that reads an exit code is unaffected.
    """
    escaped = (
        message.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    )
    return (
        '<pre style="white-space:pre-wrap;word-break:break-word;'
        "border-left:3px solid #c2410c;padding:0.6em 0.9em;margin:0;"
        'font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:0.9em">'
        f"{escaped}</pre>"
    )


def svg_block(svg: str, plot: Any = None, container_id: Optional[str] = None) -> str:
    """The SVG wrapped for an HTML host, sized to fit its column.

    A plot in the cube also gets the script that makes it turnable. The static
    SVG is still what is written, and it is what a reader sees in a PDF, in a
    viewer that strips JavaScript, and before the engine loads — the script only
    upgrades a picture that is already there.

    **The script goes inside the container**, which is a layout rule rather than
    a style choice. Quarto's `layout-ncol` divides a chunk's output into cells by
    counting top-level blocks, so a `<div>` with a sibling `<script>` is two
    cells and two plots become four — wrapping into two rows, each plot alone at
    full width beside an empty cell holding only its script. One element is one
    cell. Nothing else depends on where it is: the container is resolved by id, the
    SVG is still its first element, and a redraw can only remove a module script
    that has already run.
    """
    # **Whatever size the canvas is.** This matched the literal 800x600 for as
    # long as that was the only canvas, so `size()` on a plot quietly opted it
    # out of fitting. Anchored inside the opening `<svg` tag, because `[^>]`
    # cannot cross the tag's own `>` — which keeps it off the background `<rect>`
    # carrying the same two numbers a few characters later. The numbers may have
    # decimals: a map's height follows its shape, 417.11 for the whole earth, and
    # whole numbers alone left every map wider than its column.
    svg = re.sub(
        r'(<svg[^>]*) width="([\d.]+)" height="([\d.]+)"',
        r'\1 width="\2" height="\3" style="max-width:100%;height:auto;"',
        svg,
        count=1,
    )
    container_id = container_id or _block_id()
    block = _interactive_block(plot, container_id, svg) if plot is not None else ""
    if not block:
        return f'<div class="gog-plot" style="text-align:center;">\n{svg}\n</div>'
    return (
        f'<div class="gog-plot" id="{container_id}" style="text-align:center;">\n'
        f"{svg}\n{block}</div>"
    )


def _block_id() -> str:
    """A block's id, unique on the page it lands on."""
    return "gog-" + uuid.uuid4().hex[:10]


def html_of(plot: Any) -> str:
    """The plot as a block for a web page, its ids its own.

    The id is chosen first and the drawing is asked for with it as the salt, so
    every clip and texture the drawing minted is named after this block. Ids come
    from the drawing, and a page resolves an id against the whole document, so
    the same plot twice on one page, or in two notebooks JupyterLab holds in one
    document, shared its definitions, and the second copy drew with the first's.
    `render_svg()` sends no salt, so a saved file stays byte for byte the same.
    """
    container_id = _block_id()
    return svg_block(
        _draw_svg(plot, salt=container_id, pointer=True), plot, container_id
    )


def _retired_save(path: Any) -> str:
    """The direction for a call to the retired `save()`: the same call, as
    `save_svg()`, with the reader's own path when it already ends in `.svg`. A
    path that asks for a picture is answered with `save_png()`, which writes one."""
    if isinstance(path, str) and path.lower().endswith(".png"):
        return (
            f'gog: `save()` is retired: `save_png(p, "{path}")` saves the plot as a '
            "PNG, and its name says so, as `save_svg()`'s says an SVG."
        )
    shown = path if isinstance(path, str) and path.lower().endswith(".svg") else "plot.svg"
    return (
        f'gog: `save()` is retired: `save_svg(p, "{shown}")` writes the same '
        "drawing, and its name says the file is an SVG, as `save_gif()`'s says a GIF."
    )


def save(plot: Any, path: str) -> str:
    """Retired for `save_svg(plot, path)` (ruled 2026-09-28).

    Kept as a name so a call already written is answered with the new one rather
    than with an `AttributeError`, and refused before anything is written, so a
    file already at `path` is left as it was.
    """
    raise GogError(_retired_save(path))


def save_svg(plot: Any, path: str) -> str:
    """Save a plot as an SVG file.

    The drawing `render_svg()` returns, written to `path` byte for byte, so
    the file is the same in every language and on every platform. The plot
    is drawn first and written second, so a plot gog refuses leaves a file
    already at `path` as it was.

    Parameters
    ----------
    plot : Plot or Arrangement
        The plot to draw, or plots arranged with `|` and `/`.
    path : str
        Where to write, ending in `.svg`. A path that ends otherwise is
        refused, and the message gives the path ending in `.svg`.

    Returns
    -------
    str
        The path.

    Examples
    --------
    >>> cars = {"wt": [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
    ...         "mpg": [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4]}
    >>> p = data(cars) + point + x(col.wt) + y(col.mpg)
    >>> file = save_svg(p, "plot.svg")
    """
    if not isinstance(path, str) or not path:
        raise GogError('gog: `save_svg()` needs one path — `save_svg(p, "plot.svg")`.')
    # The name says what the file is, as `save_gif()`'s does: a path that says
    # otherwise is refused, and echoed whole with the extension corrected.
    if not path.lower().endswith(".svg"):
        raise GogError(
            "gog: `save_svg()` writes an SVG, so the path ends in `.svg` — "
            f'`save_svg(p, "{os.path.splitext(path)[0]}.svg")`.'
        )
    svg = render_svg(plot)
    # `newline=""` writes the text as it is. In text mode Windows turns each line
    # ending into two bytes, and the four bindings' files would differ.
    with open(os.path.expanduser(path), "w", encoding="utf-8", newline="") as handle:
        handle.write(svg)
    return path


def save_gif(plot: Any, path: str, scale: float = 1.0) -> str:
    """Write a played plot to an animated GIF.

    A plot that binds `play()` moves in a browser, because the SVG carries
    its own timing. Most other places do not read that: a message to a
    friend, a slide, a post. This writes the same sequence as a GIF, which
    they do read.

    The frames are made by the same engine `render_svg()` uses, so the file
    shows exactly the plot it draws. Every scale, the color map and each legend
    are fitted across the whole sequence at once, and the frames are cut from
    that single drawing rather than drawn again one at a time. Nothing needs to
    be installed: the engine converts and encodes on its own, and says on
    stderr what it wrote: how many frames, at what size, to which file.

    It draws at most a million shapes, counting all its frames together, the
    limit `save_png()` describes. A plot past it is refused, and a file already
    at the path stays as it was.

    Parameters
    ----------
    plot : Plot
        A plot that binds `play()`.
    path : str
        Where to write, ending in `.gif`.
    scale : float, default 1.0
        A multiplier on the plot's canvas, one positive number. A plot is 800
        by 600, and a map is often less tall, unless its theme says otherwise.
        That is small for a post;
        `scale=2` doubles it.

    Returns
    -------
    str
        The path.

    Examples
    --------
    One frame for each tree. The trees are numbered, so the frames run in
    the order of the numbers.

    >>> trees = {"tree": [1] * 4 + [2] * 4 + [3] * 4,
    ...          "age": [118, 484, 664, 1004] * 3,
    ...          "circumference": [30, 58, 87, 115, 33, 69, 111, 156,
    ...                            30, 51, 75, 108]}
    >>> p = (data(trees) + point + x(col.age) + y(col.circumference)
    ...      + play(col.tree))
    >>> file = save_gif(p, "trees.gif")
    """
    if not isinstance(path, str) or not path:
        raise GogError('gog: `save_gif()` needs one path — `save_gif(p, "wave.gif")`.')
    # The name says what the file is, so a path that says otherwise is refused
    # rather than quietly corrected. Writing GIF bytes into `wave.png` is the
    # kind of small lie that is discovered much later, by someone else.
    if not path.lower().endswith(".gif"):
        stem = path.rsplit(".", 1)[0] or path
        raise GogError(
            "gog: `save_gif()` writes a GIF, so the path ends in `.gif` — "
            f'`save_gif(p, "{stem}.gif")`.'
        )
    if (not isinstance(scale, (int, float)) or isinstance(scale, bool)
            or not math.isfinite(scale) or scale <= 0):
        raise GogError(
            "gog: `save_gif(scale=)` needs one positive number, e.g. "
            '`save_gif(p, "wave.gif", scale=2)`.'
        )

    result = subprocess.run(
        [find_gog_cli(), "--gif", os.path.expanduser(path), "--scale", str(scale)],
        input=_payload(plot),
        capture_output=True,
        text=True,
        encoding="utf-8",
    )

    messages = result.stderr.strip()
    if result.returncode != 0:
        raise GogError(messages or f"gog-cli exited with status {result.returncode}")
    if messages:
        print(messages, file=sys.stderr)
    return path


def save_png(plot: Any, path: str, scale: float = 2.0) -> str:
    """Save a plot as a PNG file.

    An SVG is the sharpest file a plot can be, but many places take only a
    picture made of pixels: a word processor, a slide, a message. This saves
    the plot as a PNG, which they do take.

    The picture is the SVG the engine draws, converted, so the file shows
    exactly the plot `render_svg()` draws. A PNG holds one picture, so a plot
    that plays more than one frame is refused: `save_gif()` writes every
    frame. Nothing needs to be installed: the engine converts and encodes on
    its own, and says on stderr what it wrote: the size in pixels, and the
    file.

    It draws at most a million shapes, and each dot of a plot of points is
    one, so a point for each row of a million-row table is refused. The
    message suggests `zone * bin` in place of `point`, which draws one cell
    for many rows, and `save_svg()`, which keeps every shape.

    Parameters
    ----------
    plot : Plot or Arrangement
        The plot to draw, or plots arranged with `|` and `/`.
    path : str
        Where to write, ending in `.png`.
    scale : float, default 2.0
        A multiplier on the plot's canvas, one positive number. A plot is 800
        by 600, and a map is often less tall, unless its theme says otherwise,
        so the default writes 1600 by 1200.

    Returns
    -------
    str
        The path.

    Examples
    --------
    >>> cars = {"wt": [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
    ...         "mpg": [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4]}
    >>> p = data(cars) + point + x(col.wt) + y(col.mpg)
    >>> file = save_png(p, "plot.png")
    """
    if not isinstance(path, str) or not path:
        raise GogError('gog: `save_png()` needs one path — `save_png(p, "plot.png")`.')
    # The whole path is echoed back, directory and all, as `save_svg()` does.
    if not path.lower().endswith(".png"):
        raise GogError(
            "gog: `save_png()` writes a PNG, so the path ends in `.png` — "
            f'`save_png(p, "{os.path.splitext(path)[0]}.png")`.'
        )
    if (not isinstance(scale, (int, float)) or isinstance(scale, bool)
            or not math.isfinite(scale) or scale <= 0):
        raise GogError(
            "gog: `save_png(scale=)` needs one positive number, e.g. "
            '`save_png(p, "plot.png", scale=2)`.'
        )

    cli = find_gog_cli()
    target = os.path.expanduser(path)
    result = subprocess.run(
        [cli, "--png", target, "--scale", str(scale)],
        input=_payload(plot),
        capture_output=True,
        text=True,
        encoding="utf-8",
    )

    messages = result.stderr.strip()
    if result.returncode != 0:
        raise GogError(messages or f"gog-cli exited with status {result.returncode}")
    # An engine older than `--png` ignores the flag, prints the SVG and exits 0,
    # having written nothing. The engine that wrote the file prints its path, so
    # anything else on stdout is an engine that did not.
    if result.stdout.strip() != target:
        raise GogError(
            "gog: `save_png()` needs an engine that writes PNG files, and the "
            f"engine at {cli} wrote nothing. It is older than this package: unset "
            "`GOG_CLI_PATH`, or point it at the engine that came with gog."
        )
    if messages:
        print(messages, file=sys.stderr)
    return path


def save_json(plot: Any, path: str) -> str:
    """Save what the engine reads to draw a plot, as a JSON file.

    Each of gog's packages (R, Python, Julia, JavaScript) turns a plot into
    one request, the sentence and its tables, and the engine draws from that
    request alone. This writes the request to a file. Handed to the engine,
    the file draws the same plot byte for byte, in any language and on any
    machine, so attach it when you report a plot that is drawn wrongly.

    Only the columns the sentence names are written, but every value in each
    of them is, including values the drawing does not show. Read the file
    before you share it.

    The file is written even when the engine refuses the plot, because a
    refusal you believe is wrong is worth reporting too.

    Parameters
    ----------
    plot : Plot or Arrangement
        The plot to save, or plots arranged with `|` and `/`.
    path : str
        Where to write, ending in `.json`.

    Returns
    -------
    str
        The path.

    Examples
    --------
    >>> cars = {"wt": [2.62, 2.875, 2.32, 3.215, 3.44, 3.46, 3.57, 3.19],
    ...         "mpg": [21, 21, 22.8, 21.4, 18.7, 18.1, 14.3, 24.4]}
    >>> p = data(cars) + point + x(col.wt) + y(col.mpg)
    >>> file = save_json(p, "plot.json")
    """
    if not isinstance(path, str) or not path:
        raise GogError('gog: `save_json()` needs one path — `save_json(p, "plot.json")`.')
    if not path.lower().endswith(".json"):
        raise GogError(
            "gog: `save_json()` writes JSON, so the path ends in `.json` — "
            f'`save_json(p, "{os.path.splitext(path)[0]}.json")`.'
        )
    request = _payload(plot)
    # Found first, so an engine that is missing altogether is refused in its own
    # words rather than as a prune that gave no answer.
    cli = find_gog_cli()
    # A page block falls back to the whole request when the engine cannot prune,
    # and that is right for a page. A file written to be shared would then carry
    # every column of the table, so here the fallback is a refusal instead.
    pruned = _engine_pruned(request)
    if pruned is None:
        raise GogError(
            "gog: `save_json()` writes only the columns the plot names, and the "
            f"engine at {cli} did not say which those are, so nothing was written. "
            "It is older than this package: unset `GOG_CLI_PATH`, or point it at "
            "the engine that came with gog."
        )
    # `newline=""` writes the text as it is, as `save_svg()` does, with the one
    # newline a text file ends on.
    with open(os.path.expanduser(path), "w", encoding="utf-8", newline="") as handle:
        handle.write(pruned + "\n")
    return path


def show(plot: Any) -> None:
    """Draw the plot and open it in the default browser (for scripts)."""
    html = (
        "<!DOCTYPE html>\n<html>\n<head><meta charset='utf-8'>"
        "<style>body{margin:0;background:#fff;display:flex;"
        "justify-content:center;padding:16px;}</style></head>\n<body>\n"
        f"{render_svg(plot)}\n</body>\n</html>"
    )
    handle = tempfile.NamedTemporaryFile(
        "w", suffix=".html", delete=False, encoding="utf-8"
    )
    with handle:
        handle.write(html)
    webbrowser.open(f"file://{handle.name}")
