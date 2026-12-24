"""Basic sanity test for the Python binding — plain Python, no test runner.

Run from the project root:

    python3 py-pkg/gog/tests/test_basic.py

The mirror of `r-pkg/gog/tests/test_basic.R`: does a sentence reach the engine,
does the engine draw it, and do the refusals refuse. It loads the package from
source (the binding is not installed anywhere yet) and finds `gog-cli` the way
a user's first plot would.
"""

import builtins
import contextlib
import io
import json
import re
import subprocess
import math
import os
import sys
import tempfile
import warnings
from datetime import date

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.path.insert(0, os.path.join(ROOT, "py-pkg", "gog"))

from gog import *  # noqa: E402  — the grammar is meant to be spoken bare
from gog import GogError  # noqa: E402

passed = 0


def ok(message: str) -> None:
    global passed
    passed += 1
    print(f"PASS: {message}")


def refuses(what: str, thunk) -> None:
    """A sentence the grammar must refuse — and the message must say what to do."""
    try:
        thunk()
    except GogError as error:
        text = str(error)
        assert text.startswith("gog:") or "gog:" in text, f"no `gog:` prefix: {text}"
        ok(f"{what} refused — {text.splitlines()[0][:88]}")
        return
    raise AssertionError(f"FAIL: {what} was accepted, and should have been refused")


# ---------------------------------------------------------------------------
# The tables. A dict of lists is Python with nothing installed.
# ---------------------------------------------------------------------------

df = {
    "x": [1.0, 2.0, 3.0, 4.0, 5.0],
    "y": [2.5, 3.1, 1.8, 4.0, 3.5],
    "group": ["A", "B", "A", "B", "A"],
}

bar_df = {"category": ["A", "B", "C"], "value": [10.0, 25.0, 15.0]}

# Every third value missing, so the engine's drop-and-report path is exercised.
gaps = {"a": [1.0, None, 3.0, 4.0], "b": [2.0, 2.5, None, 4.5]}

# A deterministic spread for the histogram — no random module, so the byte
# output of this test is the same every run. `builtins.range` because the
# star-import above put gog's transform over Python's function: the one real
# cost of speaking the grammar bare, and it is checked as a refusal below.
heights = {"height": [150 + (i * 37) % 45 + (i % 7) for i in builtins.range(120)]}

days = {
    "when": [date(2026, 1, 1), date(2026, 2, 1), date(2026, 3, 1), date(2026, 4, 1)],
    "level": [3.0, 5.0, 4.0, 8.0],
}

# ---------------------------------------------------------------------------
# The sentences
# ---------------------------------------------------------------------------

svg = render_svg(
    data(df)
    + x(col.x)
    + y(col.y)
    + point
    + color(col.group)
    + title("Basic scatter")
    + x_label("X value")
    + y_label("Y value")
)
assert "<svg" in svg, "output does not look like SVG"
ok(f"scatter rendered ({len(svg)} chars)")

svg = render_svg(data(df) + x(col.x) + y(col.y) + line + title("Basic line"))
assert "<polyline" in svg or "<path" in svg, "line drew no stroke"
ok(f"line rendered ({len(svg)} chars)")

# The profile turned: a category on y runs the line down the page.
import re as _re
_prof = {"stage": ["a", "b", "c"], "v": [1, 3, 2]}
_svg_t = render_svg(data(_prof) + line + x(col.v) + y(col.stage))
_pts_t = _re.search(r'<polyline points="([^"]+)"', _svg_t).group(1).split()
assert len({round(float(p.split(",")[1])) for p in _pts_t}) == 3, \
    f"a category on y should put one vertex per category down the page: {_pts_t}"
ok("a category on y turns the line down the page")

svg = render_svg(data(bar_df) + x(col.category) + y(col.value) + bar + title("Bar chart"))
assert "<rect" in svg, "bar drew no rectangle"
ok(f"bar rendered ({len(svg)} chars)")

# `*` — a transform derives a layer from a mark. Bare and parameterized must
# reach the same code path, as they do in R.
svg = render_svg(data(heights) + bar * bin + x(col.height) + y(col.count) + title("Histogram"))
assert "<rect" in svg
ok(f"bar * bin (histogram) rendered ({len(svg)} chars)")

svg = render_svg(data(heights) + bar * bin(12) + x(col.height) + y(col.count))
assert "<rect" in svg
ok(f"bar * bin(12) rendered ({len(svg)} chars)")

# Two layers, the second styled — and `style()` reaches only the mark before it.
svg = render_svg(
    data(df)
    + x(col.x)
    + y(col.y)
    + point
    + style(color="tomato", size=6)
    + line
    + style(color="#999999")
)
assert "tomato" in svg and "#999999" in svg
ok("two layers, each with its own style")

# `|` facets into panel columns, and its precedence lets a whole plot sit left.
svg = render_svg(data(df) + point + x(col.x) + y(col.y) | facet(col.group))
assert svg.count("<rect") >= 1
ok("facet by `|` rendered")

# The cube takes a facet too, one projected box per panel. Refused as "not drawn
# yet" until 2026-07-28, when it turned out the renderer had always built its
# scene from the panel's own rectangle and only the check said otherwise.
# `[1.0, 5.0, ...]` written out rather than built with `range`, which `import *`
# shadows with gog's transform — the suite's own refusal message says so.
_cube_df = dict(df)
_cube_df["z"] = [1.0, 5.0, 2.0, 6.0, 3.0]
svg = render_svg(
    data(_cube_df) + point + x(col.x) + y(col.y) + z(col.z) | facet(col.group)
)
_panels = len(set(df["group"]))
assert svg.count('fill="#f5f5f8"') == _panels, "a faceted cube draws one panel per level"
assert svg.count('stroke="#d8d8de"') == _panels, "and each panel projects its own cube"
ok("`+ z(col.z) | facet(col.group)` draws one projected cube per panel")

# The darker edges are the three the numbers are written along. They were the
# three from the cube's back corner, which all start at one point.
_solo = render_svg(data(_cube_df) + point + x(col.x) + y(col.y) + z(col.z))
_dark = re.search(r'<g stroke="#9a9aa4" stroke-width="1.4".*?</g>', _solo, re.S).group(0)
_starts = re.findall(r'x1="[0-9.]+" y1="[0-9.]+"', _dark)
assert len(_starts) == 3 and len(set(_starts)) > 1, _starts
ok("the cube darkens the three edges its numbers are written along")

# A log `z` draws in the cube, ticked on the log scheme as `x` and `y` are. It was
# refused as unbuilt until 2026-11-12. Five values a factor of ten apart put a
# tick at 100 and at 10K; a linear axis over the same values ticks in thousands.
_logz = {"a": [1.0, 2.0, 3.0, 4.0, 5.0], "b": [2.0, 4.0, 1.0, 5.0, 3.0],
         "v": [1.0, 10.0, 100.0, 1000.0, 10000.0]}
_logz_svg = render_svg(data(_logz) + point + x(col.a) + y(col.b) + z(col.v, scale="log"))
assert ">100<" in _logz_svg and ">10K<" in _logz_svg, "a log z ticks at 100 and 10K"
ok("a log z draws in the cube, ticked on the log scheme")

# `wrap` folds the line of panels into a rectangle. Ten levels wrapped at four
# is a 4 x 3 rectangle holding ten panels: the two cells the fold left over are
# slack, not combinations, so nothing is drawn in them.
_pairs = [(level, k) for level in "ABCDEFGHIJ" for k in (0.0, 1.0)]
wrap_df = {
    "x": [k for _, k in _pairs],
    "y": [float(i) for i, _ in enumerate(_pairs)],
    "g": [level for level, _ in _pairs],
    "h": ["u" if k else "v" for _, k in _pairs],
}
wrapped = render_svg(data(wrap_df) + point + x(col.x) + y(col.y) | facet(col.g, wrap=4))
assert wrapped.count('fill="#f5f5f8"') == 10, "ten levels are ten panels, not twelve cells"
for name in "ABCDEFGHIJ":
    assert f">{name}</text>" in wrapped, f"a wrapped panel carries its own name; missing {name}"
ok("`| facet(col.g, wrap=4)` folds ten panels into a rectangle and names each")

# The direction is the operator's, never the count's.
wrapped_down = render_svg(data(wrap_df) + point + x(col.x) + y(col.y) / facet(col.g, wrap=4))
assert wrapped != wrapped_down, "`|` and `/` must run the levels different ways"
ok("`wrap` says where the line turns; the operator says which way it runs")

refuses(
    "wrapping a crossed facet",
    lambda: render_svg(
        data(wrap_df) + point + x(col.x) + y(col.y) | facet(col.g, wrap=2) / facet(col.h)
    ),
)
refuses("`facet(wrap=)` given something other than a whole number",
        lambda: facet(col.g, wrap="four"))

# `within` nests one facet column in another: each outer value gets a line of its
# own and is named once, and only the pairs that exist are drawn. The same two
# columns crossed are 6 x 3 = 18 panels, twelve of them empty.
nest_df = {"x": [0.0, 1.0] * 6, "y": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0],
           "g": [v for v in "pqrstu" for _ in "ab"],
           "k": [v for v in "AAABCC" for _ in "ab"]}
nested = render_svg(data(nest_df) + point + x(col.x) + y(col.y) | facet(col.g, within=col.k))
assert nested.count('fill="#f5f5f8"') == 6, "six pairs exist, so six panels"
crossed = render_svg(data(nest_df) + point + x(col.x) + y(col.y) | facet(col.g) / facet(col.k))
assert crossed.count('fill="#f5f5f8"') == 18, "the crossing draws every pair"
for name in "ABC":
    assert nested.count(f">{name}</text>") == 1, f"each outer value is named once; {name}"
# `/` takes the atom written before it, and carries `within` through.
assert (render_svg(data(nest_df) + point + x(col.x) + y(col.y) / facet(col.g, within=col.k))
        == render_svg((data(nest_df) + point + x(col.x) + y(col.y)) / facet(col.g, within=col.k)))
ok("`| facet(col.g, within=col.k)` draws the pairs that exist, one line per group")
refuses("an inner value under two outer values",
        lambda: render_svg(data(nest_df) + point + x(col.x) + y(col.y)
                           | facet(col.k, within=col.g)))
refuses("nesting a crossing",
        lambda: render_svg(data(nest_df) + point + x(col.x) + y(col.y)
                           | facet(col.g, within=col.k) / facet(col.k)))

# A free scale fits each panel from its own rows — and only the axis that asked,
# so x stays shared. Three groups three orders of magnitude apart.
free_df = {"x": [1.0, 2.0, 1.0, 2.0, 1.0, 2.0],
           "y": [1.0, 2.0, 100.0, 200.0, 10.0, 20.0],
           "g": ["a", "a", "b", "b", "c", "c"]}
shared_svg = render_svg(data(free_df) + point + x(col.x) + y(col.y) | facet(col.g))
freed_svg = render_svg(data(free_df) + point + x(col.x) + y(col.y, free=True) | facet(col.g))
assert ">20</text>" not in shared_svg, "a shared y spans 1..200 and never ticks 20"
assert ">200</text>" in freed_svg and ">20</text>" in freed_svg
ok("`y(col.v, free=True)` fits each panel from its own rows")

refuses("a free scale with no panels to free it across",
        lambda: render_svg(data(free_df) + point + x(col.x) + y(col.y, free=True)))
refuses("a free scale beside a stated domain",
        lambda: render_svg(data(free_df) + point + x(col.x)
                           + y(col.y, limits=(0, 300), free=True) | facet(col.g)))
refuses("`free=` given something other than true or false",
        lambda: y(col.y, free="yes"))

# Every channel takes `free=` and forwards it, so the engine's refusal is the one
# a reader meets rather than a bare `TypeError`, and it names the flag without
# any one binding's spelling of it.
try:
    render_svg(data(free_df) + point + x(col.x) + y(col.y) + color(col.g, free=True)
               | facet(col.g))
    raise AssertionError("free on a channel that is not a position should refuse")
except GogError as _e:
    assert "`color(g)` cannot be freed" in str(_e) and "Write `free` on a position" in str(_e) \
        and "free = TRUE" not in str(_e), str(_e)
ok("`free=` on a channel that is not a position is the engine's to refuse, with direction")
try:
    color(col.g, free="yes")
    raise AssertionError("a free= that is not true or false should refuse")
except GogError as _e:
    assert "`y(col.<name>, free=True)` frees y" in str(_e), str(_e)
ok("the shape refusal for `free=` names a position even when written on another channel")

# `play` is that same split read in time: one frame per distinct value, laid
# out in sequence instead of across the page.
play_df = {"x": [1.0, 2.0, 3.0, 10.0, 20.0, 30.0],
           "y": [1.0, 2.0, 3.0, 10.0, 20.0, 30.0],
           "year": [1957.0, 1957.0, 1957.0, 1962.0, 1962.0, 1962.0]}
svg = render_svg(data(play_df) + point + x(col.x) + y(col.y) + play(col.year))
# Two moments, once for the marks and once for the strip that names them.
assert svg.count('<animate attributeName="display"') == 4
assert ">1957</text>" in svg and ">1962</text>" in svg
assert ">1957.0<" not in svg, "a year is named, not measured"
ok("`play(year)` cuts one frame per value and names each")

# The invariant the feature rests on: no play, no timing, no bytes.
assert "<animate" not in render_svg(data(play_df) + point + x(col.x) + y(col.y))
ok("a plot that does not play is untouched")

svg = render_svg(data(play_df) + point + x(col.x) + y(col.y) + play(col.year, speed=2))
assert svg.count('<animate attributeName="display"') == 4
assert 'dur="0.800s"' in svg
ok("`speed=2` runs the same frames twice as fast")

# The same sequence written where SVG animation is not read. Checked as a file,
# because everything this adds happens after the SVG above: the header proves it
# is a GIF, the trailer proves it was finished rather than left half-written, and
# NETSCAPE2.0 is what makes it loop instead of freezing on the last moment.
with tempfile.TemporaryDirectory() as folder:
    played = data(play_df) + point + x(col.x) + y(col.y) + play(col.year)
    written = save_gif(played, os.path.join(folder, "wave.gif"))
    raw = open(written, "rb").read()
    assert raw[:6] == b"GIF89a", "save_gif() should write a GIF"
    assert raw[-1:] == b"\x3b", "the GIF should end with its trailer"
    assert b"NETSCAPE2.0" in raw, "the GIF should loop"
    ok("`save_gif()` writes a looping GIF of a played plot")

    # A plot with no moments cannot become a sequence, and the refusal says what
    # to write instead rather than leaving a one-frame file nobody asked for.
    try:
        save_gif(data(play_df) + point + x(col.x) + y(col.y),
                 os.path.join(folder, "still.gif"))
        raise AssertionError("save_gif() on an unplayed plot should refuse")
    except GogError as e:
        assert "does not play" in str(e) and "play(year)" in str(e), str(e)
        # A sequence is made of frames, the word every other `play()` message uses.
        assert "no frames to write" in str(e) and "moments" not in str(e), str(e)
    ok("`save_gif()` refuses a plot with no frames, with direction")

    # The name says what the file is, so a path that says otherwise is refused
    # rather than quietly corrected.
    try:
        save_gif(played, os.path.join(folder, "wave.png"))
        raise AssertionError("save_gif() should refuse a path that is not a .gif")
    except GogError as e:
        assert "ends in `.gif`" in str(e), str(e)
        # The correction keeps the directory that was asked for. R dropped it
        # here and the other three did not, so a reader was told to write into
        # the working directory while looking for the file somewhere else. The
        # refusal is worth nothing if the path it hands back is a different path.
        assert os.path.join(folder, "wave.gif") in str(e), str(e)
    ok("`save_gif()` refuses to write GIF bytes into another name")

# A second table naming its own positions — the per-layer position rule.
notes = {"at": [2.0], "val": [4.0], "what": ["peak"]}
svg = render_svg(
    data(df) + point + x(col.x) + y(col.y) + data(notes) + text + x(col.at) + y(col.val) + label(col.what)
)
assert "peak" in svg
ok("second table with its own positions rendered")

# A polar plot: same sentence, one more atom.
svg = render_svg(data(bar_df) + bar + x(col.category) + y(col.value) + polar)
assert "<path" in svg
ok("polar rendered (bare `polar`, no parentheses)")

# A date column becomes a time axis, not four category labels: `datetime.date`
# crosses the wire as epoch seconds with its resolution declared, exactly as an
# R `Date` does, and the ticks come back as a calendar.
svg = render_svg(data(days) + line + x(col.when) + y(col.level))
assert "Jan" in svg or "Feb" in svg, "a date column did not draw calendar ticks"
ok("date column rendered as a time axis")

# Missing values: the engine drops the row and says so on stderr.
svg = render_svg(data(gaps) + point + x(col.a) + y(col.b))
assert "<svg" in svg
ok("missing values dropped by the engine, plot still drawn")

# ---------------------------------------------------------------------------
# The refusals — a binding that accepts a sentence it cannot draw is worse
# than one that refuses it (spec §12).
# ---------------------------------------------------------------------------

refuses("a string where a column belongs", lambda: x("gdp"))
refuses("a value mapped as a channel", lambda: color("red"))
refuses("a column where a value belongs", lambda: style(color=col.group))
refuses("an arithmetic expression as a channel", lambda: x(col.x + col.y))
refuses("`style()` setting nothing", lambda: style())
refuses("an unknown setting", lambda: style(nonsense=1))

# One spelling of English, and the refusal has to say which. A reader arriving
# from ggplot2 types `colour` because there it works, so the refusal names the
# word to write rather than listing twelve settings to scan.
for british, american in (("colour", "color"), ("border_colour", "border_color"),
                          ("centre", "center")):
    try:
        style(**{british: "red"})
    except GogError as error:
        assert f"gog spells it `{american}`" in str(error), f"not named: {error}"
        assert "ggplot2" in str(error), f"ggplot2's difference unsaid: {error}"
        ok(f"the British spelling of `{american}` names its fix")
    else:
        raise AssertionError(f"FAIL: `style({british}=)` was accepted")
refuses("the British spelling of the color channel", lambda: colour(col.species))
refuses("a table with no `data()`", lambda: df + point)
# Atoms with no table make a block, which draws nothing until it joins a plot.
refuses("atoms with no plot, drawn", lambda: render_svg(point + x(col.x)))
refuses("`facet()` joined with `+`", lambda: data(df) + point + x(col.x) + y(col.y) + facet(col.group))
refuses("a shadowed builtin called as one", lambda: range(120))
# `map` is the sixth shadowed builtin and the one Python used to answer itself,
# with a count of arguments. Called as the builtin is, it gets gog's message, and
# that message and `sum`'s both name all six, read from one list.
for _call in (lambda: map(str, [1, 2]), lambda: sum([1, 2])):
    try:
        _call()
        raise AssertionError("a builtin-shaped call should refuse")
    except GogError as _e:
        assert "shadows `bin`, `sum`, `min`, `max`, `range` and `map`" in str(_e), str(_e)
        assert "`builtins." in str(_e), str(_e)
ok("`map` and `sum` called as builtins name all six shadowed names")
assert map("angle").fields["preserve"] == "angle" and map().fields["preserve"] == "area"
ok("`map` still takes its one argument, positionally or by name")
# A misspelled `preserve` is a call to gog's `map`, not to Python's, so it is
# told the word it wrote rather than how to reach the builtin (0.6.2's round).
try:
    map(preserv="angle")
    raise AssertionError("a misspelled map setting should refuse")
except GogError as _e:
    assert "`map()` has no `preserv`" in str(_e), str(_e)
ok("a misspelled `map` setting is told the word it wrote")
refuses("a bad scale name", lambda: x(col.x, scale="logarithmic"))

# `category` is the third scale chosen from the column's *type*, and since
# 2026-07-28 the third that may be said out loud for nothing — the allowance
# `linear` has on a number and `time` has on a date (spec §10). Byte-identical,
# because "means nothing extra" is a claim about the picture.
_cat = {"place": ["a", "b", "c"], "life": [4.0, 5.0, 6.0], "gdp": [1.0, 2.0, 3.0]}
assert render_svg(data(_cat, name="c") + bar * mean + x(col.place) + y(col.life)) == \
       render_svg(data(_cat, name="c") + bar * mean + x(col.place, scale="category") + y(col.life))
ok("saying `category` on a text column costs nothing")

# And it may not contradict the column: a scale says how a measured column is
# placed, and whether an axis measures at all is the column's type (§18).
refuses("`category` asked of a number column",
        lambda: render_svg(data(_cat, name="c") + point + x(col.gdp, scale="category") + y(col.life)))
refuses("a speed of zero", lambda: play(col.x, speed=0))
refuses(
    "one column naming both the frames and the panels",
    lambda: render_svg(
        data(play_df) + point + x(col.x) + y(col.y) + play(col.year) | facet(col.year)
    ),
)
refuses("a log base of 1", lambda: x(col.x, scale="log", base=1))
refuses("`bin()` given both a count and a width", lambda: bin(10, width=2))
refuses("a mixed-type column", lambda: render_svg(data({"m": [1.0, "two"]}, name="m") + point + x(col.m) + y(col.m)))
# A mixed column the sentence never names changes nothing, small table or large.
_mixed_aside = {"a": [1.0, 2.0], "b": [3.0, 4.0], "m": [1.0, "two"]}
assert render_svg(data(_mixed_aside, name="aside") + point + x(col.a) + y(col.b)) == \
    render_svg(data({"a": [1.0, 2.0], "b": [3.0, 4.0]}, name="aside") + point + x(col.a) + y(col.b))
# The engine's own refusal, arriving through the bridge as a non-zero exit.
refuses("an illegal plot (bar with no y)", lambda: render_svg(data(bar_df) + bar + x(col.category)))

# ---------------------------------------------------------------------------
# `+` returns a new plot — R gets this from copy-on-modify, Python must not
# lose it, or two variants built from one base would silently share a layer.
# ---------------------------------------------------------------------------

base = data(df) + x(col.x) + y(col.y)
one = base + point
two = base + line
assert len(one._wire()[0]["layers"]) == 1
assert two._wire()[0]["layers"][0]["mark"] == "line"
assert base._wire()[0]["layers"] == [], "`+` mutated the plot on its left"
ok("`+` leaves the plot on its left unchanged")

# An unnamed table is an Assumption, said out loud (spec §12's omission rule),
# on stderr where the engine's own go, so `gog:` leads the line rather than
# Python's `file.py:8: UserWarning:`.
_err = io.StringIO()
with warnings.catch_warnings(record=True) as caught, contextlib.redirect_stderr(_err):
    warnings.simplefilter("always")
    anonymous = data({"a": [1.0], "b": [2.0]})
assert _err.getvalue().startswith("gog: ") and "no name" in _err.getvalue(), \
    f"an unnamed table should say so on stderr, led by gog: {_err.getvalue()!r}"
assert not caught, f"an unnamed table should not also warn: {caught}"
assert anonymous._wire()[0]["data"] == "data"
ok("an unnamed table is named `data`, with an Assumption led by gog:")

# And a named variable keeps its name, which is what Law 4 resolves against.
assert (data(df) + point)._wire()[0]["data"] == "df"
ok("`data(df)` captures the table's name from the caller's frame")

# ---------------------------------------------------------------------------
# A geographic table: GeoJSON as `json.load()` returns it, `__geo_interface__`,
# or a GeoDataFrame
# ---------------------------------------------------------------------------

# `data()` turns each into one row for each position (`lon`, `lat`, `piece`,
# `altitude` and `id` when present, then the properties). The three files in
# tests/geo are read by all four suites, and each compares the table its binding
# sends to the engine with the `.wire.json` written by hand beside it, so four
# implementations are held to one table.
from gog import render as _geo_render  # noqa: E402
from gog.geo import geo_kind as _geo_kind  # noqa: E402

_GEO_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "geo")


def _geo_file(name):
    with open(os.path.join(_GEO_DIR, name), encoding="utf-8") as handle:
        return json.load(handle)


def _geo_sent(plot, table):
    """The table a plot sends to the engine, as the request carries it."""
    return json.loads(_geo_render._payload(plot))["data"][table]


def _numbers(values):
    return [None if v is None else float(v) for v in values]


for _f in ("regions", "routes", "places"):
    _sent = _geo_sent(data(_geo_file(f"{_f}.geojson"), name="t") + point + x(col.lon) + y(col.lat), "t")
    _want = _geo_file(f"{_f}.wire.json")
    for _part in ("floats", "strings"):
        assert set(_sent[_part]) == set(_want[_part]), \
            f"FAIL: {_f}.geojson sends {_part} columns {sorted(_sent[_part])}"
        for _col, _expected in _want[_part].items():
            _got = _sent[_part][_col]
            if _part == "floats":
                _got, _expected = _numbers(_got), _numbers(_expected)
            assert _got == _expected, f"FAIL: {_f}.geojson column `{_col}` differs: {_got}"
    assert not _sent["levels"] and not _sent["dates"], _sent
    ok(f"data() reads {_f}.geojson into the shared table")

regions = _geo_file("regions.geojson")
assert "<svg" in render_svg(data(regions) + zone + x(col.lon) + y(col.lat) + group(col.name) + map()), \
    "FAIL: a GeoJSON table should draw on a map"
# Tables are known by identity, so `data()` keeps the object as given and the
# table is made at the wire: the same object bound twice is one table.
_twice = data(regions) + zone + x(col.lon) + y(col.lat) + group(col.name) + \
    data(regions) + point + x(col.lon) + y(col.lat) + map()
assert list(_twice.frames) == ["regions"] and _twice.frames["regions"] is regions, \
    "FAIL: one GeoJSON object bound twice should be one table"
assert "<svg" in render_svg(_twice)
# `to_wire` is the one function that reads a table's columns, for the drawing
# and for the page block alike, so it is the one that knows a geographic object.
assert list(_geo_render.to_wire(regions, "regions")["floats"])[:2] == ["lon", "lat"]
_bare = _geo_sent(data(json.loads('{"type": "Point", "coordinates": [1, 2]}'), name="p")
                  + point + x(col.lon) + y(col.lat), "p")
assert list(_bare["floats"]) == ["lon", "lat"] and list(_bare["strings"]) == ["piece"], _bare
# A dict of columns with a column called `type` is a table, whatever the column holds.
for _columns in ({"type": ["Point", "Line"], "n": [1.0, 2.0]}, {"type": "Point", "n": 1},
                 {"type": ["Feature"], "geometry": [1.0]}):
    assert _geo_kind(_columns) is None, _columns
_typed = _geo_sent(data({"type": ["Point", "Line"], "n": [1.0, 2.0]}, name="typed")
                   + point + x(col.n) + y(col.type), "typed")
assert _typed["strings"] == {"type": ["Point", "Line"]} and _typed["floats"] == {"n": [1.0, 2.0]}
ok("a GeoJSON object draws, binds once, and a table with a `type` column stays a table")


# Anything with `__geo_interface__` is read through it: a shapely geometry hands
# back tuples, a fiona feature a dict with an `id` and its properties.
class _Kite:
    __geo_interface__ = {"type": "Feature", "id": "k", "properties": {"name": "kite"},
                         "geometry": {"type": "LineString", "coordinates": [[0, 0], [1, 1], [2, 0]]}}


class _Ring:
    @property
    def __geo_interface__(self):
        return {"type": "Polygon",
                "coordinates": (((0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 0.0)),)}


kite, ring = _Kite(), _Ring()
_sent = _geo_sent(data(kite) + path + x(col.lon) + y(col.lat), "kite")
assert _sent["floats"] == {"lon": [0.0, 1.0, 2.0], "lat": [0.0, 1.0, 0.0]}, _sent
assert _sent["strings"] == {"piece": ["p1"] * 3, "id": ["k"] * 3, "name": ["kite"] * 3}, _sent
_sent = _geo_sent(data(ring) + zone + x(col.lon) + y(col.lat) + group(col.piece), "ring")
assert _sent["floats"]["lon"] == [0.0, 1.0, 1.0, 0.0] and _sent["strings"] == {"piece": ["p1"] * 4}
assert "<svg" in render_svg(data(ring) + zone + x(col.lon) + y(col.lat) + group(col.piece) + map())
ok("an object with `__geo_interface__` is read through it, tuples and all")


def _geo_refuses(what, thunk, fragment):
    """A refusal that leads with `gog: ` and says `fragment`; returns the message."""
    try:
        thunk()
    except GogError as error:
        text = str(error)
        assert text.startswith("gog: "), f"FAIL: no `gog: ` prefix: {text}"
        assert fragment in text, f"FAIL: {what}: {fragment!r} not in {text!r}"
        ok(f"{what} refused: {text[:88]}")
        return text
    raise AssertionError(f"FAIL: {what} was accepted, and should have been refused")


def _direction(text):
    """The code a refusal says to write: what stands between "as in `" (or ": `")
    and the closing "`." at the end."""
    start = text.rfind("as in `")
    start = start + len("as in `") if start >= 0 else text.rfind(": `") + len(": `")
    return text[start:text.rindex("`.")]


_square = '{"type":"Polygon","coordinates":[[[0,0],[4,0],[4,4],[0,0]]]}'


def _feature(geometry, props='{"name":"a"}', extra=""):
    return f'{{"type":"Feature"{extra},"properties":{props},"geometry":{geometry}}}'


def _collection(*features, extra=""):
    return json.loads(f'{{"type":"FeatureCollection"{extra},"features":[{",".join(features)}]}}')


# Regions and lines in one table, refused toward one table each; the direction
# runs, and what it leaves draws.
shapes = _collection(_feature(_square), _feature('{"type":"LineString","coordinates":[[0,0],[1,1]]}'))
_said = _geo_refuses("regions and lines in one table", lambda: data(shapes),
                     "`data(shapes)` holds 1 region (Polygon or MultiPolygon) and 1 line "
                     "(LineString or MultiLineString), and one table holds one kind")
exec(_direction(_said))
assert "<svg" in render_svg(data(shapes) + zone + x(col.lon) + y(col.lat) + group(col.piece) + map())
places = _collection(*[_feature('{"type":"Point","coordinates":[0,0]}')] * 2,
                     _feature('{"type":"MultiPolygon","coordinates":[[[[0,0],[1,0],[1,1],[0,0]]]]}'))
_geo_refuses("places and a region in one table", lambda: data(places),
             "holds 2 places (Point or MultiPoint) and 1 region (Polygon or MultiPolygon)")

holes = _collection(_feature(_square), _feature("null"))
_said = _geo_refuses("a feature with no geometry", lambda: data(holes),
                     "feature 2 of `data(holes)` has no geometry, so its properties would have no row")
exec(_direction(_said))
assert len(holes["features"]) == 1, "the direction should remove the feature with no geometry"
voids = _collection(_feature('{"type":"Point","coordinates":[]}'), _feature("null"), _feature(_square))
_geo_refuses("features with no geometry", lambda: data(voids),
             "2 features of `data(voids)` have no geometry (the first is feature 1)")
# One Feature, or a bare geometry, has no list of features to filter.
lone = json.loads(_feature("null"))
_geo_refuses("one Feature with no geometry", lambda: data(lone),
             "`data(lone)` is a Feature with no geometry, so there is nothing to draw.")
dot = json.loads('{"type":"Point","coordinates":[]}')
_geo_refuses("a bare geometry with no positions", lambda: data(dot),
             "`data(dot)` is a Point with no positions, so there is nothing to draw.")
# A MultiPolygon whose parts hold no rings gives no row, and is refused rather
# than left out of the table.
hull = _collection(_feature(_square), _feature('{"type":"MultiPolygon","coordinates":[[]]}'))
_geo_refuses("a geometry with no positions",
             lambda: render_svg(data(hull) + zone + x(col.lon) + y(col.lat) + group(col.piece) + map()),
             "feature 2 of `data(hull)` has a geometry with no positions, so it is not GeoJSON")
# A geometry's name is exact (RFC 7946), so `polygon` is no kind gog reads.
lower = _collection(_feature('{"type":"polygon","coordinates":[[[0,0],[4,0],[4,4],[0,0]]]}'))
_geo_refuses("a geometry type in the wrong case", lambda: data(lower),
             "gog: feature 1 of `data(lower)` is a polygon, which is not one of the six geometry "
             "types gog reads: `Point`, `MultiPoint`, `LineString`, `MultiLineString`, `Polygon` "
             "and `MultiPolygon`.")
flat = json.loads('{"type":"Polygon","coordinates":[]}')
_geo_refuses("a bare Polygon with no coordinates", lambda: data(flat),
             "gog: `data(flat)` is a Polygon with no positions, so there is nothing to draw.")

clash = _collection(_feature(_square, '{"piece": "x"}'))
_said = _geo_refuses("a property named like a column gog makes", lambda: data(clash),
                     "`data(clash)` has a property named `piece`, and the table gog makes from "
                     "it has a column `piece` of its own (one label for each ring, line or place)")
exec(_direction(_said))
assert "<svg" in render_svg(data(clash) + zone + x(col.lon) + y(col.lat) + group(col.piece_name) + map())
# One Feature is renamed in its own properties.
single = json.loads(_feature(_square, '{"piece": "x"}'))
_said = _geo_refuses("one Feature's property named like a column gog makes", lambda: data(single),
                     'as in `single["properties"]["piece_name"] = single["properties"].pop("piece")`.')
exec(_direction(_said))
assert "<svg" in render_svg(data(single) + zone + x(col.lon) + y(col.lat) + group(col.piece_name) + map())
_geo_refuses("a property named `id` beside the feature's own", lambda: data(
    _collection(_feature(_square, '{"id": 3}', extra=',"id":"A"'))), "(each feature's `id`)")
high = _collection(_feature('{"type":"Point","coordinates":[1,2,30]}', '{"altitude": "high"}'))
_geo_refuses("a property named `altitude` beside a third number", lambda: data(high),
             "has a column `altitude` of its own (the third number of each position)")
# Only a column gog makes can clash: with no third number, and no feature `id`,
# a property of either name is kept.
_kept = _geo_sent(data(_collection(_feature(_square, '{"altitude": 2, "id": "z"}')), name="kept")
                  + point + x(col.lon) + y(col.lat), "kept")
assert _kept["floats"]["altitude"] == [2.0] * 4 and _kept["strings"]["id"] == ["z"] * 4, _kept

listy = _collection(_feature(_square, '{"tags": [1, 2]}'))
_geo_refuses("a property that is not one value", lambda: data(listy),
             "property `tags` of `data(listy)` holds a list in feature 1, not one value")
nested = _collection(_feature(_square), _feature(_square, '{"name": {"en": "b"}}'))
_geo_refuses("a property holding a dict", lambda: data(nested),
             "property `name` of `data(nested)` holds a dict in feature 2")
kinds = _collection(_feature(_square, '{"code": 1}'), _feature(_square, '{"code": "1A"}'))
_geo_refuses("a property of two kinds", lambda: data(kinds),
             "holds numbers in some features and text in others (features 1 and 2)")
flags = _collection(_feature(_square, '{"wet": true}'), _feature(_square, '{"wet": 0}'))
_geo_refuses("a property of True and False and numbers", lambda: data(flags),
             "holds True and False in some features and numbers in others")

# A position is read when the table is made, so these two are refused when the
# plot is drawn, in the same words.
short = _collection(_feature('{"type":"Point","coordinates":[1]}'))
_geo_refuses("a position of one number",
             lambda: render_svg(data(short) + point + x(col.lon) + y(col.lat)),
             "feature 1 of `data(short)` has a position that is not two or three numbers")
hollow = _collection(_feature('{"type":"Polygon","coordinates":[[]]}'))
_geo_refuses("a ring with no positions",
             lambda: render_svg(data(hollow) + zone + x(col.lon) + y(col.lat)),
             "feature 1 of `data(hollow)` has a ring or a line with no positions")

empty = json.loads('{"type":"FeatureCollection"}')
_geo_refuses("a FeatureCollection with no features", lambda: data(empty), "but no list of `features`")
loose = _collection('{"type":"Point","coordinates":[0,0]}')
_geo_refuses("a feature that is not a Feature", lambda: data(loose),
             "item 1 of the features of `data(loose)` is not a Feature")
mercator = _collection(_feature(_square), extra=(',"crs":{"type":"name","properties":'
                                                 '{"name":"urn:ogc:def:crs:EPSG::3857"}}'))
_geo_refuses("GeoJSON naming another coordinate system", lambda: data(mercator),
             "names its coordinate system as `urn:ogc:def:crs:EPSG::3857`")
_degrees = _collection(_feature(_square), extra=(',"crs":{"type":"name","properties":'
                                                 '{"name":"urn:ogc:def:crs:OGC:1.3:CRS84"}}'))
assert "<svg" in render_svg(data(_degrees, name="degrees") + zone + x(col.lon) + y(col.lat)
                            + group(col.piece) + map())
mixed = json.loads('{"type":"GeometryCollection","geometries":[{"type":"Point","coordinates":[0,0]}]}')
_geo_refuses("a GeometryCollection", lambda: data(mixed),
             "feature 1 of `data(mixed)` is a GeometryCollection")
_geo_refuses("the name of a shapefile", lambda: data("counties.shp"),
             "`data(\"counties.shp\")` is the name of a file, and `data()` takes a table already "
             "in your session. Read the file first, as in "
             "`data(geopandas.read_file(\"counties.shp\"))`.")
_geo_refuses("the name of a GeoJSON file", lambda: data("borders.geojson"),
             ", or `data(json.load(open(\"borders.geojson\")))` without geopandas.")


# Through `__geo_interface__`, a direction first reads the object's dict.
class _Mixed:
    __geo_interface__ = _collection(
        _feature(_square), _feature('{"type":"LineString","coordinates":[[0,0],[1,1]]}'))


odd = _Mixed()
_geo_refuses("regions and lines through `__geo_interface__`", lambda: data(odd),
             'as in `geo = odd.__geo_interface__`, then `geo["features"] = [f for f in geo["features"]')


class _Broken:
    __geo_interface__ = {"type": "Polygon"}


broken = _Broken()
_geo_refuses("a `__geo_interface__` that is not GeoJSON", lambda: data(broken),
             "`data(broken)` has a `__geo_interface__`, but what it returns is not GeoJSON")

# A GeoDataFrame is read as R reads sf: its columns keep their types, and the row
# index is not a column, though its `__geo_interface__` would write it as `id`.
# geopandas is not a dependency, so this block skips without it.
try:
    import geopandas as _gpd
    import pandas as _gpd_pd
    from shapely.geometry import LineString as _LineString, Polygon as _Polygon
except ImportError:
    _gpd = None
if _gpd is None:
    print("SKIP: geopandas not installed, so a GeoDataFrame is not read here")
else:
    counties = _gpd.GeoDataFrame(
        {"kind": _gpd_pd.Categorical(["b", "a"], categories=["b", "a"]),
         "seen": _gpd_pd.to_datetime(["2024-01-01", "2024-02-01"])},
        geometry=[_Polygon([(0, 4), (4, 4), (4, 0), (0, 4)]), _Polygon([(6, 0), (8, 0), (7, 2), (6, 0)])],
        crs=4326)
    _sent = _geo_sent(data(counties) + zone + x(col.lon) + y(col.lat) + group(col.kind) + map(), "counties")
    assert list(_sent["floats"]) == ["lon", "lat", "seen"] and list(_sent["strings"]) == ["piece", "kind"], _sent
    assert _sent["levels"] == {"kind": ["b", "a"]} and "seen" in _sent["dates"], _sent
    assert _sent["strings"]["piece"] == ["p1"] * 4 + ["p2"] * 4, _sent
    assert "<svg" in render_svg(data(counties) + zone + x(col.lon) + y(col.lat) + group(col.kind) + map())
    ok("data() reads a GeoDataFrame by its columns, keeping a categorical and a date, with no `id`")
    meters = counties.to_crs(32119)
    _said = _geo_refuses("a GeoDataFrame on a flat map", lambda: data(meters),
                         "`data(meters)` is stored on a flat map (EPSG:32119), not in longitude "
                         "and latitude degrees")
    assert _direction(_said) == "data(meters.to_crs(4326))", _said
    roads = _gpd.GeoDataFrame({"n": [1, 2]}, geometry=[
        _Polygon([(0, 0), (1, 0), (1, 1), (0, 0)]), _LineString([(0, 0), (1, 1)])], crs=4326)
    _said = _geo_refuses("a GeoDataFrame of regions and lines", lambda: data(roads),
                         'data(roads[roads.geom_type.isin(["Polygon", "MultiPolygon"])])')
    with contextlib.redirect_stderr(io.StringIO()):  # the split table has no name of its own
        assert "<svg" in render_svg(eval(_direction(_said)) + zone + x(col.lon) + y(col.lat)
                                    + group(col.piece) + map())
    ok("a GeoDataFrame's directions run in geopandas")

# ---------------------------------------------------------------------------
# A declared category order is the table's own: a pandas Categorical
# ---------------------------------------------------------------------------

# Python has no `ordered()` (spec §9, 2026-10-20): gog does not manipulate data,
# and pandas, polars and pyarrow each already declare an order, which gog reads.
# A bare `pd.Categorical` in a dict of lists has `.categories` but no `.cat`, and
# a Series of one has `.cat`; both are read. pandas is not a dependency, so this
# block skips without it, as the polars block below does.
import gog as _gog_module  # noqa: E402
assert not hasattr(_gog_module, "ordered") and "ordered" not in _gog_module.__all__ \
    and not hasattr(_gog_module, "Ordered"), "Python has no `ordered()`; JavaScript alone does"
ok("Python exports no `ordered()`, since its own tables declare an order")

# The same table without a declared order, so the assertion below cannot pass
# vacuously: what it proves is a *difference*, and this is the fallback it
# differs from.
plain = {"level": ["High", "Low", "Medium"], "count": [30.0, 10.0, 20.0]}
rows = re.findall(r">(High|Low|Medium)</text>",
                  render_svg(data(plain) + bar + x(col.level) + y(col["count"])))
assert rows == ["High", "Low", "Medium"], f"plain text should read in row order: {rows}"
ok("a plain list still reads in the order the rows arrived")

try:
    import pandas as _pd
except ImportError:
    print("SKIP: pandas not installed")
else:
    _levels = ["Low", "Medium", "High"]
    severity = {"level": _pd.Categorical(["High", "Low", "Medium"], categories=_levels),
                "count": [30.0, 10.0, 20.0]}
    declared = re.findall(r">(High|Low|Medium)</text>",
                          render_svg(data(severity) + bar + x(col.level) + y(col["count"])))
    assert declared == _levels, f"a bare Categorical's order dropped: {declared}"
    _framed = _pd.DataFrame(severity)
    assert render_svg(data(_framed, name="severity") + bar + x(col.level) + y(col["count"])) \
        == render_svg(data(severity) + bar + x(col.level) + y(col["count"])), \
        "a Categorical should draw the same in a dict and in a DataFrame"
    ok("a pandas Categorical sets the category order, bare in a dict or in a DataFrame")

    # A declared order over numbers draws as categories.
    _numbers = dict(year=_pd.Categorical([2019, 2020, 2021], categories=[2019, 2020, 2021]),
                    sales=[3.0, 5.0, 4.0])
    _text_years = dict(year=_pd.Categorical(["2019", "2020", "2021"],
                                            categories=["2019", "2020", "2021"]),
                       sales=[3.0, 5.0, 4.0])
    assert render_svg(data(_numbers, name="as_numbers") + bar + x(col.sales) + y(col.year)) \
        == render_svg(data(_text_years, name="as_numbers") + bar + x(col.sales) + y(col.year)), \
        "a declared order over numbers should draw as categories"
    ok("a declared order over numbers draws as categories")

# ---------------------------------------------------------------------------
# theme() — the page rather than the ink (spec §7)
# ---------------------------------------------------------------------------

theme_df = {"g": ["Alpha", "Beta", "Gamma"], "v": [3.0, 7.0, 5.0],
            "side": ["Left", "Right", "Left"]}


def theme_lines(atom):
    return render_svg(data(theme_df) + bar + x(col.g) + y(col.v) + atom).count("<line")


assert theme_lines(theme(grid="none")) < theme_lines(style(opacity=1))
ok("theme(grid='none') drops the gridlines")

# The preset is resolved in the engine, not here — four bindings expanding one
# preset is four chances for them to disagree about what "minimal" means.
assert theme_lines(theme("minimal")) == theme_lines(theme(grid="none"))
ok("a named preset resolves in the engine")

# A preset a caller cannot adjust sends them back to knobs.
assert render_svg(data(theme_df) + bar + x(col.g) + y(col.v) + theme("minimal", ratio=1)) != \
       render_svg(data(theme_df) + bar + x(col.g) + y(col.v) + theme("minimal"))
ok("a preset can be adjusted")

assert "rotate" in render_svg(data(theme_df) + bar + x(col.g) + y(col.v) + theme(tick_angle=45))
ok("theme(tick_angle=) turns the x labels")

# One number, three sizes: the ticks take the number and the axis names and the
# title are a fixed step above it, so a plot's text is one decision.
def _font_sizes(svg):
    return sorted({float(v) for v in re.findall(r'font-size="([0-9.]+)"', svg)}, reverse=True)


def _typed(*atoms):
    p = data(theme_df) + bar + x(col.g) + y(col.v) + title("T")
    for a in atoms:
        p = p + a
    return render_svg(p)


assert _font_sizes(_typed()) == [16, 13, 11]
assert _font_sizes(_typed(theme(font_size=16))) == [23, 19, 16]
ok("theme(font_size=) is one number and three sizes")

# Asking for the size you already have must draw the plot you already had, or the
# default is an approximation of the scale rather than a point on it.
assert _typed(theme(font_size=11)) == _typed()
ok("theme(font_size=11) draws the untouched default")

refuses("theme('dark')",
        lambda: render_svg(data(theme_df) + bar + x(col.g) + y(col.v) + theme("dark")))
refuses("theme(grid='diag')", lambda: theme(grid="diag"))
# Its list of values ends in "or", as the engine's own lists do.
try:
    theme(grid="diag")
except GogError as _e:
    assert '"x", "y" or "none".' in str(_e), f"theme(grid=) should end its list in or: {_e}"
refuses("theme(ratio=-1)", lambda: theme(ratio=-1))
refuses("theme(tick_angle=120)", lambda: theme(tick_angle=120))
refuses("theme() with nothing set", lambda: theme())
refuses("theme(frame='box')", lambda: theme(frame="box"))
# The mistake the pixel unit invites: reading the number as a multiplier.
refuses("theme(font_size=1.5)", lambda: theme(font_size=1.5))
refuses("theme(background='whte')",
        lambda: render_svg(data(theme_df) + bar + x(col.g) + y(col.v) + theme(background="whte")))

# A preset is only a bundle of properties a caller could set themselves. Faceted
# on purpose: this passed for the whole life of `theme("bw")` while the preset
# left gray strips over its white panels, because an unfaceted plot draws none.
_bw = render_svg((data(theme_df) + bar + x(col.g) + y(col.v) + theme("bw")) | facet(col.side))
assert _bw == render_svg(
    (data(theme_df) + bar + x(col.g) + y(col.v)
     + theme(background="white", frame="full", strip="white")) | facet(col.side))
ok("a preset is only a bundle of properties you could set yourself")

# `theme("sketch")` draws the plot as if by hand, and is its three properties.
_sketch = render_svg((data(theme_df) + bar + x(col.g) + y(col.v) + theme("sketch")) | facet(col.side))
assert _sketch == render_svg(
    (data(theme_df) + bar + x(col.g) + y(col.v)
     + theme(sketch=True, grid="none", background="white")) | facet(col.side))
assert "<text" not in _sketch and " scale(" in _sketch, "its words are written by hand"
assert "<line " not in _sketch, "no line is left straight"
_bars = data(theme_df) + bar + x(col.g) + y(col.v)
assert render_svg(_bars + theme(sketch=False)) == render_svg(_bars)
assert ">서울</text>" in render_svg(_bars + theme("sketch") + title("서울")), \
    "a word the hand has no letters for keeps the reader's font"
assert render_svg(_bars + theme("sketch", font_size=16)) == render_svg(_bars + theme("sketch"))
assert render_svg(_bars + theme("sketch", font_size=11)) != render_svg(_bars + theme("sketch"))
with tempfile.TemporaryDirectory() as _d:
    _p = os.path.join(_d, "plain.json")
    save_json(data(theme_df) + bar + x(col.g) + y(col.v), _p)
    assert "sketch" not in open(_p).read(), "a plain plot sends no sketch key"
    save_json(data(theme_df) + bar + x(col.g) + y(col.v) + theme(sketch=True), _p)
    assert json.load(open(_p))["spec"]["theme"]["sketch"] is True
refuses("theme(sketch='yes')", lambda: theme(sketch="yes"))
ok("theme('sketch') draws the plot by hand and is only its three properties")

# The band above each panel is furniture too, and a gray tint prints badly.
assert "#e4e4ec" not in _bw
assert "#e4e4ec" in render_svg(
    (data(theme_df) + bar + x(col.g) + y(col.v)) | facet(col.side))
assert "seagreen" in render_svg(
    (data(theme_df) + bar + x(col.g) + y(col.v) + theme(strip="seagreen")) | facet(col.side))
ok("theme(strip=) colors the band, and `bw` covers it")

# The ink derives from the band, so `strip='black'` is a whole instruction rather
# than half of one: without this it prints near-black on near-black.
assert 'fill="#ffffff" text-anchor="middle"' in render_svg(
    (data(theme_df) + bar + x(col.g) + y(col.v) + theme(strip="black")) | facet(col.side))
assert 'fill="#3c3c46" text-anchor="middle"' in render_svg(
    (data(theme_df) + bar + x(col.g) + y(col.v)) | facet(col.side))
assert "gold" in render_svg(
    (data(theme_df) + bar + x(col.g) + y(col.v)
     + theme(strip="navy", strip_text="gold")) | facet(col.side))
ok("the strip's ink derives from its band, and a named one wins")
refuses("theme(strip_text='gld')", lambda: render_svg(
    (data(theme_df) + bar + x(col.g) + y(col.v) + theme(strip_text="gld")) | facet(col.side)))
refuses("theme(strip='whte')", lambda: render_svg(
    (data(theme_df) + bar + x(col.g) + y(col.v) + theme(strip="whte")) | facet(col.side)))

assert render_svg(data(theme_df) + bar + x(col.g) + y(col.v) + theme("bw")) == \
       render_svg(data(theme_df) + bar + x(col.g) + y(col.v) +
                  theme(background="white", frame="full"))
ok("a preset is only a bundle of properties you could set yourself")

# The furniture goes black and white; the data does not.
assert "#" in render_svg(data(theme_df) + bar + x(col.g) + y(col.v) + color(col.g) + theme("bw"))
ok("`bw` is the furniture, never the data")

# ---------------------------------------------------------------------------
# limits — the domain, when the data is not the authority (spec §10)
# ---------------------------------------------------------------------------

hrs = {"hour": [1, 4, 7, 10, 13, 16, 19, 22], "n": [2, 5, 9, 14, 20, 15, 8, 3]}

# The forcing case: a periodic axis cannot tell that a variable is periodic, so
# the period is stated — and a stated end is flush, or the circle would not close.
cycle = render_svg(data(hrs, name="hrs") + line + x(col.hour, limits=(0, 24)) + y(col.n) + polar)
assert ">0</text>" in cycle, "a stated cycle should reach its start"
ok("limits hold a polar axis open to its period")

# Extending drops nothing; restricting is the instruction, so it draws and
# reports rather than refusing — the one place this parts from `scale="log"`.
with warnings.catch_warnings(record=True) as caught:
    warnings.simplefilter("always")
    cut = render_svg(data(hrs, name="hrs") + point + x(col.hour, limits=(0, 10)) + y(col.n))
assert "<circle" in cut, "a restricted plot should still draw"
ok("a restricted domain still draws")

# A domain that keeps no row is the empty panel, and that is fatal.
refuses("a domain that keeps no row",
        lambda: render_svg(data(hrs, name="hrs") + point + x(col.hour, limits=(100, 200)) + y(col.n)))

# `limits` reaches every channel that measures, not only the axes (Law 1).
assert render_svg(data(hrs, name="hrs") + point + x(col.hour) + y(col.n) + color(col.n, limits=(0, 100))) != \
       render_svg(data(hrs, name="hrs") + point + x(col.hour) + y(col.n) + color(col.n, limits=(0, 200)))
ok("limits reach the color ramp, not just the axes")

# A category has no range to lie inside; the refusal points at `order`.
refuses("limits on a categorical axis",
        lambda: render_svg(data({"g": ["a", "b"], "v": [1.0, 2.0]}, name="cats") +
                           bar + x(col.g, limits=(0, 5)) + y(col.v)))

# --- the named palettes, and what centers a diverging one -------------------
# `limits` doing double duty is the ruling here: a diverging ramp has no
# midpoint parameter, because the middle of a stated domain already is one.
# The data is one-sided (0..40) so the two readings differ visibly.
signed = {"a": [1.0, 2, 3, 4, 5], "b": [1.0, 2, 3, 4, 5], "d": [0.0, 10, 20, 30, 40]}
fills = lambda s: set(re.findall(r'<circle[^>]*fill="([^"]*)"', s))

for name, dark in [("magma", "#000004"), ("inferno", "#000004"), ("plasma", "#0d0887"),
                   ("cividis", "#00204d"), ("gray", "#a9a9a9")]:
    drawn = fills(render_svg(data(signed, name="signed") + point + x(col.a) + y(col.b)
                             + color(col.d) + palette(name)))
    assert dark in drawn, f"palette({name!r}) did not reach the output: {sorted(drawn)}"
    assert "#8faed5" not in drawn, f"palette({name!r}) fell back to the blue ramp"
ok("the sequential ramps each render as themselves")

for name in ("blue_red", "brown_teal"):
    drawn = fills(render_svg(data(signed, name="signed") + point + x(col.a) + y(col.b)
                             + color(col.d, limits=(-40, 40)) + palette(name)))
    assert "#a9a9a9" in drawn, f"{name} put nothing on the neutral at zero: {sorted(drawn)}"
    assert not {"#004383", "#6b3d10"} & drawn, \
        f"{name} reached its low end on data that never goes negative"
ok("symmetric limits put zero on a diverging ramp's neutral")

assert "#004383" in fills(render_svg(data(signed, name="signed") + point + x(col.a)
                                     + y(col.b) + color(col.d) + palette("blue_red"))), \
    "an unstated domain should fit the ramp to the data, low end included"
ok("without limits the ramp fits the data and zero is not the center")

# `gray` is in the vocabulary and `grey` is not, which is the American-English
# rule enforced at the door rather than merely obeyed inside it.
refuses("the British spelling of a palette",
        lambda: render_svg(data(signed, name="signed") + point + x(col.a) + y(col.b)
                           + color(col.d) + palette("grey")))

# `soft` is the muted categorical set, and it reaches a *fill* — which is the
# geometry it exists for, so testing it on a point would miss the point.
cats = {"g": ["a", "b", "a", "c"], "v": [1.0, 2.0, 3.0, 4.0]}
bars = render_svg(data(cats, name="cats") + bar * count + x(col.g) + color(col.g)
                  + palette("soft"))
assert "#66c2a5" in bars, "palette('soft') did not reach the bars"
assert "#4e79a7" not in bars, "palette('soft') fell back to the default palette"
ok("palette('soft') paints the fills")

# --- a color bound to a level by name, and a legend turned off (spec §10) ----
# The column meets its levels Asia, Europe, Africa; the names are written in
# another order, which is the reason to write them at all.
lvl = {"a": [1.0, 2, 3, 4, 5, 6], "b": [3.0, 1, 4, 1, 5, 9],
       "g": ["Asia", "Europe", "Africa", "Asia", "Europe", "Africa"]}
named_pal = palette({"Africa": "seagreen", "Europe": "steelblue", "Asia": "tomato"})
assert named_pal.fields["value"] == {"levels": {"Africa": "seagreen", "Europe": "steelblue",
                                                "Asia": "tomato"}}, named_pal.fields


def _refusal(thunk) -> str:
    """The refusal's text, for a test that checks what it says."""
    try:
        thunk()
    except GogError as error:
        return str(error)
    raise AssertionError("FAIL: accepted, and should have been refused")


def _swatch(svg: str, level: str) -> str:
    """The last color written before a legend row's name is that row's swatch."""
    before = svg[:svg.index(f">{level}</text>")]
    return re.findall(r'fill="([^"]+)"', before)[-1]


_named = render_svg(data(lvl, name="lvl") + point + x(col.a) + y(col.b) + color(col.g) + named_pal)
for level, want in [("Asia", "tomato"), ("Europe", "steelblue"), ("Africa", "seagreen")]:
    assert _swatch(_named, level) == want, f"{level}: {_swatch(_named, level)}"
assert _named.index(">Asia</text>") < _named.index(">Africa</text>"), \
    "the key should run in the column's order"
ok("palette({'Asia': ...}) gives each level the color beside its name")

_m = _refusal(lambda: render_svg(data(lvl, name="lvl") + point + x(col.a) + y(col.b)
                                 + color(col.g) + palette({"Africa": "seagreen",
                                                           "Europe": "steelblue",
                                                           "Asai": "tomato"})))
for want in ['names "Asai", and `g` has no category called that', 'Did you mean "Asia"?',
             '"Asia", "Europe", and "Africa"']:
    assert want in _m, f"the misspelling refusal should say {want!r}: {_m}"
_m = _refusal(lambda: render_svg(data(lvl, name="lvl") + point + x(col.a) + y(col.b)
                                 + color(col.g) + palette({"Asia": "tomato",
                                                           "Europe": "steelblue"})))
assert 'leaves out "Africa"' in _m, _m
_m = _refusal(lambda: render_svg(data(lvl, name="lvl") + point + x(col.a) + y(col.b)
                                 + color(col.b) + palette({"Asia": "tomato"})))
assert "numbers have no levels to name" in _m, _m
refuses("a named palette whose name is not text", lambda: palette({1: "tomato"}))
ok("a named palette refuses a name that is no level, and a level with no name")

# A column of True and False crosses as "True" and "False", and the palette names
# their colors by the two values as Python writes them (ruled 2026-12-03).
flag = {"a": [1.0, 2, 3, 4], "b": [3.0, 1, 4, 1], "f": [True, False, False, True]}
flag_pal = palette({False: "gray", True: "darkorange"})
assert flag_pal.fields["value"] == {"levels": {"False": "gray", "True": "darkorange"}}, \
    flag_pal.fields
_flagged = render_svg(data(flag, name="flag") + point + x(col.a) + y(col.b) + color(col.f)
                      + flag_pal)
for level, want in [("True", "darkorange"), ("False", "gray")]:
    assert _swatch(_flagged, level) == want, f"{level}: {_swatch(_flagged, level)}"
assert render_svg(data(flag, name="flag") + point + x(col.a) + y(col.b) + color(col.f)
                  + palette({"False": "gray", "True": "darkorange"})) == _flagged, \
    "a palette keyed by True and False should draw what the names written as text draw"
ok("palette({False: ..., True: ...}) names the colors of a column of True and False")

# `legend=False`: the channel still maps, its key is not drawn, and nothing is said.
_keyed = render_svg(data(lvl, name="lvl") + point + x(col.a) + y(col.b) + color(col.g))
with warnings.catch_warnings(record=True) as _said:
    warnings.simplefilter("always")
    _err = io.StringIO()
    with contextlib.redirect_stderr(_err):
        _off = render_svg(data(lvl, name="lvl") + point + x(col.a) + y(col.b)
                          + color(col.g, legend=False))
assert not _said and not _err.getvalue(), f"legend=False should print nothing: {_said} {_err.getvalue()}"
assert ">Asia</text>" in _keyed and ">Asia</text>" not in _off, "legend=False drew the key"
assert "#4e79a7" in _off and "#f28e2b" in _off, "legend=False must not drop the mapping"
for _atom in (size(col.a, legend=False), opacity(col.a, legend=False), shape(col.g, legend=False)):
    _s = render_svg(data(lvl, name="lvl") + point + x(col.a) + y(col.b) + _atom)
    assert 'rx="4"' not in _s, f"{_atom.kind}(legend=False) drew a key"
_s = render_svg(data(lvl, name="lvl") + bar * count + x(col.g) + pattern(col.g, legend=False))
assert 'rx="4"' not in _s, "pattern(legend=False) drew a key"
ok("legend=False leaves the key out of all five channels and keeps the mapping")

_m = _refusal(lambda: render_svg(data(lvl, name="lvl") + point + x(col.a, legend=False)
                                 + y(col.b)))
assert "`x(a)` is given `legend` — `x` is read off its axis" in _m, _m
_m = _refusal(lambda: render_svg(data(lvl, name="lvl") + line + x(col.a) + y(col.b)
                                 + group(col.g, legend=False)))
assert "`group` splits the rows without encoding anything" in _m, _m
_m = _refusal(lambda: render_svg(data(lvl, name="lvl") + text + x(col.a) + y(col.b)
                                 + label(col.g, legend=False)))
assert "`label` is the text a `text` mark writes" in _m, _m
refuses("legend= that is not true or false", lambda: color(col.g, legend="no"))
ok("legend= on a channel with no key is refused with direction")


def _numbers(svg: str, anchor: str) -> int:
    """The tick numbers an axis wrote, counted in its own group: `middle` under
    the panel for x, `end` beside it for y."""
    head = f'fill="#3c3c46" text-anchor="{anchor}">'
    return builtins.sum(g.split("</g>")[0].count("<text") for g in svg.split(head)[1:])


# `axis=False`: the axis's numbers and name go, the other axis and the mapping
# stay, and nothing is said.
_drawn = render_svg(data(lvl, name="lvl") + point + x(col.a) + y(col.b))
with warnings.catch_warnings(record=True) as _said:
    warnings.simplefilter("always")
    _err = io.StringIO()
    with contextlib.redirect_stderr(_err):
        _no_x = render_svg(data(lvl, name="lvl") + point + x(col.a, axis=False) + y(col.b))
assert not _said and not _err.getvalue(), f"axis=False should print nothing: {_said} {_err.getvalue()}"
assert _numbers(_drawn, "middle") > 0 and _numbers(_no_x, "middle") == 0, "x(axis=False) drew x numbers"
assert _numbers(_no_x, "end") == _numbers(_drawn, "end"), "x(axis=False) touched the y numbers"
assert ">A</text>" not in _no_x and ">B</text>" in _no_x, "x(axis=False) kept its name or took y's"
_neither = render_svg(data(lvl, name="lvl") + point + x(col.a, axis=False) + y(col.b, axis=False))
assert _numbers(_neither, "middle") + _numbers(_neither, "end") == 0, "both axes left out drew numbers"
ok("axis=False leaves out a position's numbers and name, and nothing else")

_m = _refusal(lambda: render_svg(data(lvl, name="lvl") + point + x(col.a) + y(col.b)
                                 + color(col.g, axis=False)))
assert "`color(g)` is given `axis`, and `color` draws no axis" in _m, _m
_m = _refusal(lambda: render_svg(data(lvl, name="lvl") + point + x(col.a, axis=False)
                                 + y(col.b) + x_label("A")))
assert "`x_label()` names the x axis, and `x(a)` with its `axis` set to false leaves that axis out" in _m, _m
refuses("axis= that is not true or false", lambda: x(col.a, axis="no"))
ok("axis= off the three positions, or beside the axis's name, is refused")

# The words outside the quotes are the four bindings' shared text, so they are
# English, never one language's literal: Python once wrote `True or False` here
# where Julia and JavaScript wrote the words, and R wrote `TRUE or FALSE`.
for _what, _thunk, _says in [
    ("legend=", lambda: color(col.g, legend="no"),
     "is true or false — false leaves this column's legend out of the plot"),
    ("axis=", lambda: x(col.a, axis="no"),
     "is true or false — false leaves this position's axis out of the plot"),
    ("free=", lambda: y(col.a, free="yes"),
     "is true or false — it says whether this axis is fitted per panel"),
    ("stack(share=)", lambda: stack(share=1), "is true or false — true fills every pile to 1"),
    ("partition(cross=)", lambda: partition(col.a, col.b, cross="yes"),
     "is true or false — true crosses the levels"),
    ("flow(same_places=)", lambda: flow(col.a, col.b, same_places="yes"),
     "is true or false — true lays two columns"),
    ("flow(layered=)", lambda: flow(col.a, col.b, layered="yes"),
     "is true or false — true reads each row as a link"),
    ("style(caps=)", lambda: style(caps="yes"),
     "needs true or false — `caps=False` draws a bare linerange"),
    ("order(desc=)", lambda: order(col.a, desc="yes"),
     "`order(desc=)` is true or false — true reverses the order"),
]:
    _m = _refusal(_thunk)
    assert _says in _m, (_what, _m)
ok("a setting that takes true or false says so in words, as the other three bindings do")

# A plain zone takes its side on an axis from a category's slot. A number beside
# the category has no width, and it was dropped while each zone spanned the panel.
# Unevenly spaced: a grid's numbers own a slot too (ruled 2026-12-12).
_m = _refusal(lambda: render_svg(data({"a": [1.0, 2.3, 7.0], "g": ["u", "v", "w"]}, name="lvl")
                                 + zone + x(col.a) + y(col.g)))
assert "`x(a)` is continuous, and on a `zone` a continuous column is a point" in _m, _m
ok("a plain zone refuses the number it would have dropped")

# `style(angle=)` turns each text label about the point it names.
_turned = render_svg(data(lvl, name="lvl") + text + x(col.a) + y(col.b) + label(col.g)
                     + style(angle=90))
assert "rotate(-90.00" in _turned, "style(angle=90) should turn the labels"
_m = _refusal(lambda: render_svg(data(lvl, name="lvl") + point + x(col.a) + y(col.b)
                                 + style(angle=90)))
assert "`style(angle = )` is a `text` setting" in _m, _m
refuses("angle= that is not a number", lambda: style(angle="up"))
ok("style(angle=) turns text, and only text")

# The settings sweep: each argument given a value of the wrong kind. Every one
# of these drew, or raised Python's own error, or said words the other three
# bindings do not print. The fragments are the shared text outside the quotes.
import math as _math  # noqa: E402
import os as _os  # noqa: E402
import tempfile as _tempfile  # noqa: E402
from gog.tables import _unknown_text  # noqa: E402

for _what, _thunk, _says in [
    ("order(desc=) with no column", lambda: order(desc="yes"), "`order(desc=)` is true or false"),
    ("data(name=)", lambda: data(lvl, name=5), "`data(df, name=)` takes a string"),
    ("query(name=)", lambda: query(object(), "SELECT 1", name=5),
     "`query(con, sql, name=)` takes a string"),
    ("gog_table(text=)", lambda: gog_table("titanic", text=5),
     "takes the names of columns to keep as text"),
    ("palette() of numbers", lambda: palette([1, 2]),
     "takes a palette name, a list of colors, or a color for each level by name"),
    ("style(reach=)", lambda: style(reach="far"),
     'or "far_edge" (the same tick at the end of that axis)'),
    ("style(arrow=)", lambda: style(arrow="yes"),
     'needs one of "end", "start", "both" — which end'),
    ("style(nudge=)", lambda: style(nudge=5), "which way a text label is moved from its point"),
    ("style(shape=)", lambda: style(shape=5), '`style(shape="square")`'),
    ("density(reach=)", lambda: density(reach="far"),
     "needs one positive number of slots, e.g. `density(reach=2.5)` for overlapping ridges"),
    ("limits=", lambda: x(col.a, limits="wide"), "On a date axis use dates"),
    ("save_gif(scale=)", lambda: save_gif(
        data(lvl) + point + x(col.a) + y(col.b),
        _os.path.join(_tempfile.gettempdir(), "p.gif"), scale=_math.inf),
     "needs one positive number"),
    ("save_png(scale=)", lambda: save_png(
        data(lvl) + point + x(col.a) + y(col.b),
        _os.path.join(_tempfile.gettempdir(), "p.png"), scale=_math.inf),
     "needs one positive number"),
    ("brush(at=) names on numbers",
     lambda: render_svg(data(lvl) + point + x(col.a) + y(col.b) + brush(col.a, at="low")),
     "`brush(a)` was given names to select, and `a` is a column of numbers"),
]:
    _m = _refusal(_thunk)
    assert _says in _m, (_what, _m)
_m = _refusal(lambda: _unknown_text("sessions", ("sesion", "day"), ["session", "day"], "text="))
assert _m == ('gog: `gog_table("sessions", text=)` names `sesion`, which is not a column of '
              "that table. Its columns are `session`, `day`."), _m
# The right kind, spelled as the other bindings take it, still draws.
assert facet(col.g, wrap=2.0).fields["wrap"] == 2
ok("each setting refuses a value of the wrong kind, in the four bindings' words")

# A flow with its count on `x` runs its stages top to bottom.
_fl = {"from": ["a", "a", "b"], "to": ["x", "y", "x"], "n": [1.0, 2.0, 3.0]}


def _tick_y(svg: str, name: str) -> float:
    line = next(l for l in svg.splitlines() if f">{name}</text>" in l)
    return float(re.search(r' y="([0-9.]+)"', line).group(1))


_down = render_svg(data(_fl, name="fl") + x(col.n) + ribbon * flow(col["from"], col.to)
                   + zone * flow(col["from"], col.to))
assert _tick_y(_down, "from") < _tick_y(_down, "to"), "x(n) should run the flow top to bottom"
_m = _refusal(lambda: render_svg(data(_fl, name="fl") + x(col.n) + y(col.n)
                                 + ribbon * flow(col["from"], col.to)))
assert "both `x(n)` and `y(n)` are bound" in _m, _m
ok("a flow's count on x runs its stages top to bottom")

# A value the declared order leaves out keeps its slot after the listed ones.
# Python cannot write that table: a pandas Categorical turns an unlisted value
# into a missing one, as R's factor does, and a polars Enum refuses it. The case
# is JavaScript's, whose `ordered()` keeps the value, and its suite tests it.

# Two cells, each holding two rows that differ in `n` and in `who`.
_sp = {"from": ["a", "a", "b", "b"], "to": ["x", "x", "y", "y"],
       "who": ["p", "q", "p", "q"], "n": [3.0, 2.0, 4.0, 1.0]}

# A zone cell whose rows disagree is refused, with the number of rows it would
# hide.
_m = _refusal(lambda: render_svg(data(_sp, name="sp") + zone + x(col["from"]) + y(col.to)
                                 + color(col.n)))
assert "rows would be hidden" in _m, _m
ok("a zone cell whose rows disagree is refused")

# A band colored by a column that is not a stage is split by it, one part for
# each of its values.
_split = render_svg(data(_sp, name="sp") + y(col.n) + ribbon * flow(col["from"], col.to)
                    + color(col.who))
_parts = builtins.sum(1 for _l in _split.split("\n")
                      if _l.strip().startswith('<path d="M ') and " C " in _l)
assert _parts == 4, f"color(who) should split each of the two bands in two, got {_parts}"
ok("a band colored by a column that is not a stage is split by it")

# Caught in the binding, at the line that wrote it.
refuses("a backwards domain", lambda: x(col.hour, limits=(20, 5)))
refuses("one number as a domain", lambda: x(col.hour, limits=5))

# `shape` measures nothing, so a domain on it is refused — the same refusal as
# `scale`, which is what makes it one rule rather than two lists. Every channel
# takes the argument and the engine refuses it, in the words all four print.
try:
    render_svg(data({"g": ["a", "b"], "v": [1.0, 2.0]}, name="two") + point + x(col.v)
               + y(col.v) + shape(col.g, limits=(0, 1)))
    raise AssertionError("shape should refuse limits")
except GogError as _e:
    assert "`limits` on `shape(g)`" in str(_e), str(_e)
    ok("shape refuses limits")

# Every channel takes all seven parameters and forwards them, as `free` and
# `legend` are, so each lands on the engine's refusal rather than a `TypeError`.
_two = {"g": ["a", "b"], "v": [1.0, 2.0]}
for _atom, _said in [(color(col.g, speed=2), "`speed` on `color(g)`"),
                     (color(col.v, tick_count=5), "`tick_count` on `color(v)`"),
                     (shape(col.g, scale="log"), "`scale` on `shape(g)`")]:
    try:
        render_svg(data(_two, name="two") + point + x(col.v) + y(col.v) + _atom)
        raise AssertionError(f"{_said} should refuse")
    except GogError as _e:
        assert _said in str(_e), str(_e)
ok("speed, tick_count and scale where they mean nothing reach the engine's refusal")

# A domain on a temporal axis is written in dates, and the binding converts them
# the way it converts the column — otherwise the two disagree by a factor of
# 86400 and every row falls outside.
dts = {"day": [date(2024, 3, 1 + i) for i in builtins.range(20)],
       "orders": [float(20 + i) for i in builtins.range(20)]}
year = render_svg(data(dts, name="dts") + line + y(col.orders) +
                  x(col.day, limits=(date(2024, 1, 1), date(2024, 12, 31))))
assert ">Jan 2024</text>" in year and ">Nov 2024</text>" in year, \
    "a stated year should tick across the year"
ok("limits on a date axis are written in dates")

# A width has no such conversion: a plain number does not say its unit, and the
# wire is seconds, so `bin(width=7)` on dates cut 7-second bins, an empty panel.
try:
    render_svg(data(dts, name="dts") + bar * bin(width=7) + x(col.day))
    raise AssertionError("a width on a date axis should be refused")
except GogError as error:
    assert "does not say what unit" in str(error) and "bin(30)" in str(error), str(error)
assert render_svg(data(dts, name="dts") + bar * bin(6) + x(col.day)).count("fill-opacity") >= 6, \
    "a count of bins should still cut a date axis"
ok("a plain width cannot cut a date axis, and a count still can")


# ---------------------------------------------------------------------------
# surface — the sheet through the samples (spec §15)
#
# The engine tests pin the mesh against the lattice; these pin the *binding*: that
# `surface` is exported, that a grid table reaches the engine as a grid, and that
# the refusals a reader will actually hit arrive with direction.
# ---------------------------------------------------------------------------

# One row per (x, y) crossing is the mark's whole contract with the caller, and
# writing the grid out by hand is how Python says `expand.grid`.
_side = [-3.0 + 6.0 * i / 14 for i in builtins.range(15)]
surf = {"gx": [x for x in _side for _ in _side],
        "gy": [y for _ in _side for y in _side]}
surf["h"] = [math.sin(math.sqrt(a * a + b * b) + 1e-9) / math.sqrt(a * a + b * b + 1e-9)
             for a, b in zip(surf["gx"], surf["gy"])]

sheet = render_svg(data(surf, name="surf") + surface + x(col.gx) + y(col.gy) + z(col.h))
assert sheet.count('<path d="M') == 196, "a 15x15 grid of nodes is 14x14 faces"
ok("one face per complete cell of the grid")

# Binding `z` is what puts a plot in the cube, so a surface needs no `space()` —
# and `space()` still sets the angle, which must change the picture.
assert sheet != render_svg(data(surf, name="surf") + surface + x(col.gx) + y(col.gy) +
                           z(col.h) + space(turn=110, tilt=40))
ok("`z` is the trigger and `space()` sets the angle")

# A cube's bar piles its groups in the cell (2026-11-29): `stack` stands each group
# on the one below along `z`, so two groups in every cell draw twice the solids.
pile_t = {"a": ["p", "p", "q", "q"], "b": ["u"] * 4, "g": ["one", "two"] * 2,
          "v": [1.0, 2.0, 3.0, 4.0]}
_pile = render_svg(data(pile_t, name="pile_t") + bar * sum * stack + x(col.a) + y(col.b) +
                   z(col.v) + color(col.g)).count('<path d="M')
_single = render_svg(data(pile_t, name="pile_t") + bar * sum + x(col.a) + y(col.b) +
                     z(col.v)).count('<path d="M')
assert _pile == 2 * _single, (_pile, _single)
ok("a cube's bar piles its groups in the cell")

# A point reads the cube's floor as a bar does (2026-11-29): `point * mean` draws
# one dot in each cell, and with no number on any axis there is nothing to summarize.
_dots = render_svg(data(pile_t, name="pile_t") + point * mean + x(col.a) + y(col.b) +
                   z(col.v)).count("<circle")
assert _dots == 2, _dots
ok("a cube's point draws one dot in each cell")
refuses("point * mean over two categories",
        lambda: render_svg(data(pile_t, name="pile_t") + point * mean + x(col.a) + y(col.b)))

# A polar angle is labeled at the turn's even parts (2026-11-29): a day of hours
# reads 0, 6, 12, 18, not the straight axis's 0, 10, 20.
import math as _math
_day = {"hour": [float(h) for h in builtins.range(25)],
        "trips": [150 + 40 * _math.sin(h / 24 * 6.28) for h in builtins.range(25)]}
_day_svg = render_svg(data(_day, name="day") + line + x(col.hour) + y(col.trips) + polar())
assert all(h in _day_svg for h in (">0<", ">6<", ">12<", ">18<")), "the day's quarters"
assert ">10<" not in _day_svg, "no straight-axis step on the turn"
ok("a polar angle is labeled at the turn's even parts")

# A text stands in the pile's one slot by the bar's rule (2026-11-30), so a pie
# carries a label in each slice; without a split the text still needs its `x`.
_pie = {"g": ["a", "a", "a", "b", "b", "c"]}
_pie_svg = render_svg(data(_pie, name="pie") + bar * count * stack + color(col.g) +
                      text * count * stack + group(col.g) + label(col.count) + polar())
assert all(n in _pie_svg for n in (">3<", ">2<", ">1<")), "a label in each slice"
ok("a pie carries a label in each slice")
refuses("an unsplit text with no x",
        lambda: render_svg(data(_pie, name="pie") + text * count * stack + label(col.count)))

# A stacked line is drawn along the top of each band (ruled 2026-12-04), so a
# stacked area takes an edge; with nothing to split, it asks for the split.
_edge = {"k": [1, 2, 3, 1, 2, 3], "v": [1, 2, 1, 3, 1, 2], "g": ["a"] * 3 + ["b"] * 3}
_edge_svg = render_svg(data(_edge, name="edge") + x(col.k) + y(col.v) + area * stack +
                       color(col.g) + line * stack + group(col.g) +
                       style(color="black", size=2))
assert len(re.findall(r'<polyline[^>]*stroke="black"', _edge_svg)) == 2, "an edge per band"
try:
    render_svg(data(_edge, name="edge") + line * stack + x(col.k) + y(col.v))
    raise AssertionError("an unsplit line * stack should be refused")
except GogError as error:
    assert "no groups to pile up" in str(error) and "funnel" not in str(error), str(error)
# A pair gives a pile no one height: each group has a low and a high.
try:
    render_svg(data(_edge, name="edge") + line * range * stack + x(col.k) + y(col.v) + color(col.g))
    raise AssertionError("line * range * stack should be refused")
except GogError as error:
    assert "no one height" in str(error), str(error)
ok("line * stack edges each band; an unsplit one asks for a split, and a pair is not piled")

# The mesh lines: the seam hairline each face already carried, handed to the caller.
assert 'stroke="white"' in render_svg(
    data(surf, name="surf") + surface + x(col.gx) + y(col.gy) + z(col.h) +
    style(border_color="white", border_size=0.6))
ok("style(border_color=) is the wireframe over the sheet")

# A mapped opacity fades the sheet face by face — `color`'s per-face reading, one
# channel over. A mesh has parts small enough to each hold one value, so it can hold
# this one, and the sheet then thins where its measure is small.
_faded = render_svg(data(surf, name="surf") + surface + x(col.gx) + y(col.gy) +
                    z(col.h) + opacity(col.h))
assert len(set(re.findall(r'fill-opacity="([0-9.]+)"', _faded))) >= 20, \
    "a mapped opacity should fade face by face"
ok("opacity maps on a surface, one value per face")

# A flat surface is one failure, not two, and the direction names both routes in.
refuses("a surface with no height",
        lambda: render_svg(data(surf, name="surf") + surface + x(col.gx) + y(col.gy)))

# A scatter is the empty panel this refusal exists to prevent.
scat = {"sx": [(i * 37 % 101) / 101 for i in builtins.range(60)],
        "sy": [(i * 53 % 97) / 97 for i in builtins.range(60)],
        "sh": [(i * 29 % 89) / 89 for i in builtins.range(60)]}
refuses("a scatter drawn as a surface",
        lambda: render_svg(data(scat, name="scat") + surface + x(col.sx) + y(col.sy) + z(col.sh)))

# And the sentence that refusal advises must draw: the field raised, no `z()`.
est = render_svg(data(scat, name="scat") + surface * density + x(col.sx) + y(col.sy) + space)
assert est.count('<path d="M') > 100, "surface * density should raise a mesh"
ok("surface * density raises the estimated field, with no z() bound")

# `levels` cuts that field into bands, and a surface raises each band to the level
# it was cut at, in the cube and on a globe (ruled 2026-12-06): one flat terrace
# per level. On a globe that is the only sheet drawn.
_bands = {"lon": [10 + (i % 6) * 0.8 + (6 if i >= 30 else 0) for i in builtins.range(60)],
          "lat": [20 + (i // 6 % 5) * 0.8 for i in builtins.range(60)]}
_cube_bands = render_svg(data(_bands, name="bands") + surface * density(levels=4)
                         + x(col.lon) + y(col.lat) + space)
_globe_bands = render_svg(data(_bands, name="bands") + surface * density(levels=4)
                          + x(col.lon) + y(col.lat) + globe(turn=13, tilt=22))
assert _cube_bands.count('fill-rule="evenodd"') == 4, "four levels, four terraces in the cube"
assert _globe_bands.count('fill-rule="evenodd"') == 4, "four levels, four terraces on the globe"
ok("surface * density(levels=4) raises four terraces, in the cube and on a globe")
refuses("a whole density sheet on a globe",
        lambda: render_svg(data(_bands, name="bands") + surface * density
                           + x(col.lon) + y(col.lat) + globe()))

# A layer with no height beside a computed one has no place in the cube, and is
# refused rather than left out (ruled 2026-12-06). Contour lines beside the
# plateaus carry their levels and still draw.
try:
    render_svg(data(_bands, name="bands") + surface * density(levels=4) + x(col.lon) + y(col.lat)
               + point + x(col.lon) + y(col.lat) + space)
    raise AssertionError("FAIL: a point beside raised bands was drawn, and should be refused")
except GogError as error:
    assert "has no height in this cube" in str(error) and "below the cube: `(…) / (…)`" in str(error), str(error)
_traced = render_svg(data(_bands, name="bands") + surface * density(levels=4) + x(col.lon) + y(col.lat)
                     + path * density(levels=4) + x(col.lon) + y(col.lat) + space)
assert _traced.count("<line ") >= 100, "contour lines beside raised bands stand at their levels"
ok("a layer with no height beside raised bands is refused; their contours draw")

# A path cut at the map's seam keeps its arrowheads at the data's own ends
# (ruled 2026-12-06): Tokyo to Los Angeles is two strokes, and one head. The places
# around it make the map one of the whole world, which has a seam.
_seam_places = {"lon": [-170, 0, 170], "lat": [-50, 0, 60]}
_flight_seam = {"lon": [139.69, -118.24], "lat": [35.69, 34.05]}
def _heads_at(arrow):
    s = render_svg(data(_flight_seam, name="flight") + path + x(col.lon) + y(col.lat)
                   + style(arrow=arrow) + data(_seam_places, name="places") + point
                   + x(col.lon) + y(col.lat) + map())
    return len(re.findall(r'<polygon[^>]*stroke="none"', s))
assert (_heads_at("end"), _heads_at("start"), _heads_at("both")) == (1, 1, 2), \
    "a path cut at the map's seam carries heads only at its first and last rows"
ok("a path cut at the map's seam keeps its arrowheads at the data's own ends")

# `bin` cuts the floor into adjacent cells and the sheet lays a flat lid on each —
# the terraced surface, for a design that measures one value per cell. A 3x3 grid
# read as *nodes* is 2x2 blocks of four corners, so four faces; read as cells it is
# nine lids plus the twelve risers that connect them.
_t = [-2.0, 0.0, 2.0]
terr = {"ta": [a for a in _t for _ in _t], "tb": [b for _ in _t for b in _t]}
terr["tv"] = [a * a + b * b for a, b in zip(terr["ta"], terr["tb"])]

nodes = render_svg(data(terr, name="terr") + surface + x(col.ta) + y(col.tb) + z(col.tv))
assert nodes.count('<path d="M') == 4, "nine nodes are four faces"
lids = render_svg(data(terr, name="terr") + surface * bin(3) * mean +
                  x(col.ta) + y(col.tb) + z(col.tv))
assert lids.count('<path d="M') == 21, "nine cells are 9 lids + 12 risers"
ok("a cut floor lays one plateau per cell where nodes span the gaps")

# What is still refused is a floor of *slots*: categories leave air between them,
# and tiles that float apart are not a sheet.
refuses("surface * count over categorical slots",
        lambda: render_svg(data(scat, name="scat") + surface * count + x(col.sx) + y(col.sy) + space))

# A face spans the gap between two samples; two categories have no gap to span.
cats = dict(surf)
cats["band"] = ["low" if i % 2 else "high" for i in builtins.range(len(surf["gx"]))]
refuses("a category on a surface's floor",
        lambda: render_svg(data(cats, name="cats") + surface + x(col.band) + y(col.gy) + z(col.h)))


# ---------------------------------------------------------------------------
# tick_count — how many ticks an axis aims for (spec §10)
#
# The last property that was real in the IR, read by the renderer, and reachable
# from no binding. It rides the binding beside `scale` and `limits` because it
# describes the **scale**; `theme()` declined it on that ground (§7).
# ---------------------------------------------------------------------------

grid5 = {"a": [0.0, 25.0, 50.0, 75.0, 100.0], "b": [1.0, 2.0, 3.0, 4.0, 5.0]}


def _ticks(plot):
    svg = render_svg(plot)
    return re.findall(r">([-0-9.]+)</text>", svg)


# A target rather than a promise: the count picks a step and the step is rounded
# to a human number. So the claim is monotone rather than exact.
few = _ticks(data(grid5, name="g5") + point + x(col.a, tick_count=3) + y(col.b))
many = _ticks(data(grid5, name="g5") + point + x(col.a, tick_count=11) + y(col.b))
assert len(many) > len(few), f"tick_count changed nothing: {len(few)} vs {len(many)}"
ok(f"an axis draws more ticks when asked for more ({len(few)} -> {len(many)})")

# Thinning the labels is not coarsening the step: a sparse axis's ticks are a
# subset of a dense one's, so a value read off either is on the same scale.
assert set(few) <= set(many), f"a sparse axis invented labels: {set(few) - set(many)}"
ok("a sparse axis's ticks are a subset of a dense one's")

# A legend is not a short axis: `limits` reaches all six magnitude channels,
# `tick_count` only the three that draw an axis, and the engine says so.
try:
    render_svg(data({"a": [1.0, 2.0]}, name="a") + point + x(col.a) + y(col.a)
               + color(col.a, tick_count=4))
    raise AssertionError("color should refuse a tick_count")
except GogError as _e:
    assert "`tick_count` on `color(a)`" in str(_e), str(_e)
    ok("a legend has no tick count to ask for")

# Caught in the binding, at the line that wrote it.
refuses("a tick count below two", lambda: x(col.a, tick_count=1))
refuses("a fractional tick count", lambda: x(col.a, tick_count=2.5))
refuses("a tick count that is not a number", lambda: x(col.a, tick_count="8"))

# A category axis has one tick per level, so the count is the data's.
refuses("tick_count on a categorical axis",
        lambda: render_svg(data({"g": ["a", "b"], "v": [1.0, 2.0]}, name="cats2") +
                           bar + x(col.g, tick_count=5) + y(col.v)))

# One axis, one count — a layer stating its own is the plot-scoped-scale rule.
refuses("a layer stating its own tick count",
        lambda: render_svg(data(grid5, name="g5") + x(col.a, tick_count=4) + y(col.b) +
                           point + x(col.a, tick_count=9)))

# A count past the most one axis draws (26) widens the step rather than cutting
# the axis short. The cut kept the first 26 ticks: 40 on gdp labeled 0K to 25K on
# an axis that runs to 49K, and said nothing.
wide = {"gdp": [277.55, 12000.0, 49357.19], "life": [40.0, 60.0, 82.0]}
with contextlib.redirect_stderr(io.StringIO()) as said:
    svg = render_svg(data(wide, name="wide") + point + x(col.gdp, tick_count=40) + y(col.life))
labels = re.findall(r">([^<>]*)</text>", svg)
assert "48K" in labels and "25K" not in labels, \
    f"a count past the maximum should widen the step to the far end: {labels}"
assert "a tick every 2K instead" in said.getvalue(), f"a widened step went unreported: {said.getvalue()!r}"
with contextlib.redirect_stderr(io.StringIO()) as quiet:
    render_svg(data(wide, name="wide") + point + x(col.gdp, tick_count=26) + y(col.life))
assert "ticks on this axis" not in quiet.getvalue(), f"a count that fits said: {quiet.getvalue()!r}"
ok("a count past the maximum widens the step to the far end, and says so")

# ---------------------------------------------------------------------------
# Polar — every mark that draws flat draws bent (spec §15)
#
# Five marks were refused in this space until 2026-07-26 on one recorded ground,
# *their straight edges would have to become arcs*. Three never needed one. What
# each check pins is the property the refusal was really about: a segment that
# **holds** a value across a span must follow the ring, since a chord falls
# inside the circle and puts the mark where the data is not.
# ---------------------------------------------------------------------------

wind = {
    "dir": ["N"] * 6 + ["E"] * 6 + ["S"] * 6 + ["W"] * 6,
    "spd": [4.0, 5, 6, 5, 4, 6, 8, 9, 11, 10, 9, 8,
            6, 7, 5, 6, 7, 6, 3, 4, 2, 3, 4, 3],
    "season": ["Summer", "Winter"] * 12,
}
band = {"dir": ["N", "E", "S", "W"], "lo": [2.0, 6, 4, 1], "hi": [6.0, 11, 8, 5]}


def arcs(svg: str) -> int:
    return svg.count(" A ")


for name, plot in [
    ("step",     data(wind, name="wind") + step * mean + x(col.dir) + y(col.spd) + polar),
    ("interval", data(wind, name="wind") + interval * range + x(col.dir) + y(col.spd) + polar),
    ("box",      data(wind, name="wind") + box + x(col.dir) + y(col.spd) + polar),
    ("ribbon",   data(band, name="band") + ribbon * bounds(col.lo, col.hi) + x(col.dir) + polar),
    ("zone",     data(wind, name="wind") + zone * count + x(col.dir) + y(col.season) + polar),
]:
    out = render_svg(plot)
    assert "<svg" in out and "NaN" not in out, f"{name} does not draw in polar"
ok("all five span marks draw in polar")

# A stair's treads become arcs; a flat one draws none. The segment the whole
# space was waiting on, and the only genuinely new geometry in the change.
assert arcs(render_svg(data(wind, name="wind") + step * mean + x(col.dir) + y(col.spd) + polar)) > 0
assert arcs(render_svg(data(wind, name="wind") + step * mean + x(col.dir) + y(col.spd))) == 0
ok("a stair's treads are arcs bent and straight flat")

# A band's boundaries are **chords** — the correction to the recorded refusal.
assert arcs(render_svg(data(band, name="band") + ribbon * bounds(col.lo, col.hi) + x(col.dir) + polar)) == 0
ok("a radar band is drawn with chords, not arcs")

# A hexagonal mesh has no polar reading — `bin(tiling = )`'s third refusal.
# `range` here is gog's transform — the collision this binding warns about, and
# the reason `builtins` is imported at the top of the file.
mesh = {"a": [float(i % 6) for i in builtins.range(36)],
        "b": [float(i // 6) for i in builtins.range(36)]}
refuses("a hex mesh in polar",
        lambda: render_svg(data(mesh, name="mesh") + zone * bin(tiling="hex") +
                           x(col.a) + y(col.b) + polar))
assert arcs(render_svg(data(mesh, name="mesh") + zone * bin(tiling="rect") +
                       x(col.a) + y(col.b) + polar)) > 0
ok("hex is refused in polar and rect bends into sectors")


# ---------------------------------------------------------------------------
# Nest — the panel packed with regions (spec §15)
#
# The third answer to what carries a share: length flat, angle in polar, area
# here. What is checked is the property a treemap is read for — the regions are
# the panel and each is its own share of it — plus the refusals the space owns.
# ---------------------------------------------------------------------------

sales = {"region": ["North", "North", "South", "South", "East", "East", "West"],
         "product": ["widgets", "gadgets", "widgets", "gadgets", "widgets", "gadgets", "widgets"],
         "revenue": [32.0, 14, 25, 8, 19, 11, 6]}


def cells(svg: str) -> list:
    """Every packed cell as (x, y, w, h).

    The legend's swatches carry `rx=` and the outer region outlines are
    `fill="none"`; neither is a cell. The leading space in each key matters —
    without it `width=` also matches `stroke-width=`.
    """
    out = []
    for line in svg.splitlines():
        if "<rect" not in line or "fill-opacity" not in line:
            continue
        if "rx=" in line or 'fill="none"' in line:
            continue
        out.append(tuple(float(line.split(f' {k}="')[1].split('"')[0])
                         for k in ("x", "y", "width", "height")))
    return out


one = render_svg(data(sales, name="sales") + bar * sum + y(col.revenue) + color(col.region) + nest())
cl = cells(one)
assert len(cl) == 4, f"expected one region per region-name, got {len(cl)}"
total = builtins.sum(c[2] * c[3] for c in cl)
shares = sorted(c[2] * c[3] / total for c in cl)
# North 46, South 33, East 30, West 6 — of 115.
for got, want in zip(shares, sorted(v / 115 for v in (46, 33, 30, 6))):
    assert abs(got - want) < 0.002, f"region got {got:.4f} of the panel, wanted {want:.4f}"
ok("every packed region is its share of the panel")

assert 'stroke="#5a5a64"' not in one, "a packed panel drew axis lines"
flat_one = render_svg(data(sales, name="sales") + bar * sum + x(col.region) + y(col.revenue) + color(col.region))
assert 'stroke="#5a5a64"' in flat_one, "the flat sentence drew no axes, so the test proves nothing"
ok("a packed panel draws no axes and the flat one does")

two = render_svg(data(sales, name="sales") + bar * sum + x(col.region) + y(col.revenue) +
                 color(col.product) + nest())
outer = [l for l in two.splitlines() if "<rect" in l and 'fill="none"' in l]
assert len(outer) == 4, f"expected one outline per region, got {len(outer)}"
assert not [l for l in one.splitlines() if "<rect" in l and 'fill="none"' in l], \
    "a one-level packing outlined a region against nothing"
ok("a bound position packs a second level inside each region")

# A bar written on its side packs as the upright one does: a packing has no
# direction. The rectangles are compared; the read-aloud label and the ids
# derived from it name the sentence as written.
def rects(s):
    return [l for l in s.splitlines() if "<rect" in l]
sideways = render_svg(data(sales, name="sales") + bar * sum + x(col.revenue) + y(col.region) +
                      color(col.product) + nest())
assert rects(two) == rects(sideways), "the sideways sentence packed differently"
one_side = render_svg(data(sales, name="sales") + bar * sum + x(col.revenue) + color(col.region) + nest())
assert rects(one) == rects(one_side), "the one-level sideways sentence packed differently"
ok("a packing draws a sentence and its sideways twin alike")

refuses("a collision modifier in a packed panel",
        lambda: render_svg(data(sales, name="sales") + bar * sum * stack + y(col.revenue) +
                           color(col.region) + nest()))
refuses("naming an axis a packed panel does not have",
        lambda: render_svg(data(sales, name="sales") + bar * sum + y(col.revenue) +
                           color(col.region) + nest() + x_label("Revenue")))
refuses("a point in a packed panel",
        lambda: render_svg(data(sales, name="sales") + point + x(col.revenue) + y(col.revenue) + nest()))
refuses("a log scale on a packed measure",
        lambda: render_svg(data(sales, name="sales") + bar * sum + y(col.revenue, scale="log") +
                           color(col.region) + nest()))

# A label at the center of its own region — what makes a packing readable once
# the split is too wide for a legend to decode (2026-07-27). The label layer
# needs no `x`: a packing places by region, which is Law 7's third relaxation.
#
# Every local below is prefixed, and the loop variable is `row` rather than the
# obvious `line`: `line` is a **mark**, and rebinding it here shadows the atom for
# the rest of the file — which is exactly the collision the `text` comment two
# hundred lines down records, caught a second time the day it was written.
packed_svg = render_svg(data(sales, name="sales") + bar + y(col.revenue) + color(col.region) +
                        text + label(col.product) + nest())
# A mark's label carries `fill-opacity` and the legend's key entries do not —
# the same discriminator `cells()` uses one element over, and needed for the same
# reason: the key spells out the very strings the labels draw, so counting them
# as labels would pass whether or not the mark drew anything.
packed_names = [row for row in packed_svg.splitlines()
                if row.strip().startswith("<text") and "fill-opacity" in row]
assert packed_names, "a packed label drew nothing"
# Every drawn label sits inside a cell the bar drew, which is the property that
# makes the mark worth having: the two marks read one packing, so a name cannot
# land in a rectangle its own row did not get.
packed_boxes = cells(packed_svg)
for row in packed_names:
    lx = float(row.split('<text x="')[1].split('"')[0])
    assert any(bx <= lx <= bx + bw for bx, _, bw, _ in packed_boxes), \
        f"a label landed outside every region: {row}"
ok("a packed label sits inside its own region")

refuses("a nudge in a packed panel, where a label covers no point",
        lambda: render_svg(data(sales, name="sales") + bar + y(col.revenue) + color(col.region) +
                           text + label(col.product) + style(nudge="up") + nest()))

# ---------------------------------------------------------------------------
# Space — the three slot marks stand on the cube's floor (spec §15)
#
# `interval` and `box` joined `bar` in the cube on 2026-07-26 and needed no
# ruling of their own: `is_slot_mark` had grouped the three since orientation
# was decided. The cube's remaining blanks are the other half — four *decided*
# refusals and two blocked on occlusion, and until this change every one of them
# said "not drawn yet".
# ---------------------------------------------------------------------------

plots = {
    "site":   ["North"] * 20 + ["Center"] * 20 + ["South"] * 20,
    "season": ["Wet", "Dry"] * 30,
    "yield":  [50.0 + (i % 7) for i in builtins.range(20)]
              + [58.0 + (i % 5) for i in builtins.range(20)]
              + [46.0 + (i % 9) for i in builtins.range(20)],
}

for name, plot in [
    ("interval", data(plots, name="plots") + interval * range + x(col.site) + y(col.season) + z(col["yield"]) + space),
    ("conf",     data(plots, name="plots") + interval * confidence + x(col.site) + y(col.season) + z(col["yield"]) + space),
    ("box",      data(plots, name="plots") + box + x(col.site) + y(col.season) + z(col["yield"]) + space),
]:
    out = render_svg(plot)
    assert "<svg" in out and "NaN" not in out, f"{name} does not stand in the cube"
ok("interval and box stand on the cube's floor")

# One per **cell**, not one per row: six cells, each a span plus a crossed cap at
# either end — 6 x 5 = 30 strokes carrying a linecap.
whiskers = render_svg(data(plots, name="plots") + interval * range
                      + x(col.site) + y(col.season) + z(col["yield"]) + space)
assert whiskers.count("stroke-linecap") == 30, whiskers.count("stroke-linecap")
ok("a pair transform in the cube groups by the floor")

# A decided refusal states its ruling and does not promise a renderer.
try:
    render_svg(data(plots, name="plots") + line + x(col["yield"]) + y(col["yield"]) + z(col["yield"]) + space)
    raise AssertionError("FAIL: a 3-D line should be refused")
except GogError as error:
    # Not `text`: that is a **mark**, and binding it here shadowed the atom for
    # every line below in a module-level `except` block. Found 2026-07-27 by the
    # first sentence in this file to use `text` after line 600, and it is the same
    # class of collision spec §8 records for `order` — a kernel word is a kernel
    # word even in a test.
    said = str(error)
    assert "no left to right" in said, said
    assert "not drawn yet" not in said and "does not draw it yet" not in said, said
    assert "path" in said, said
ok("a 3-D line is refused with its ruling, not with a promise")

# The two blocked on occlusion say *that*, which is a different sentence.
try:
    render_svg(data(plots, name="plots") + rule + z(col["yield"]) + space)
    raise AssertionError("a rule in the cube should refuse")
except GogError as error:
    assert "footprint" in str(error), str(error)
    # An Unsupported refusal says, in the shared words, that the grammar allows
    # the sentence and this engine does not draw it, and it promises no future.
    assert "valid grammar, but this engine does not draw it" in str(error), str(error)
    assert not re.search(r"\byet\b|for now|wait for", str(error)), str(error)
ok("a 3-D rule is refused as a plane with no footprint")


# ---------------------------------------------------------------------------
# The composed cut — which transform owns the measurement (spec §5)
#
# `bin` says where the cells are *and* what is in them, and only the first is
# what makes it a `bin`. Composed with a statistic it keeps the cut and gives
# the tally up: the binned mean profile, and the summary heatmap one dimension
# up. The other three synthesizing transforms measure without cutting, so there
# is nothing left of them to compose.
# ---------------------------------------------------------------------------

cut = render_svg(data(df, name="df") + bar * bin * mean + x(col.x) + y(col.y))
assert "<svg" in cut
ok("the composed cut draws the binned mean profile")

# Order cannot decide anything here: a cell has to exist before it is measured.
assert cut == render_svg(data(df, name="df") + bar * mean * bin + x(col.x) + y(col.y))
ok("the cut runs first wherever it is written")

# And the statistic must reach the plot. Until 2026-07-26 it did not: `bin`
# overwrote the named column with its own tally, the reduction handed that back
# unchanged, and only the axis *title* changed — a histogram labeled `Life`.
import re as _re
_strip = lambda s: _re.sub(r"<text[^<]*</text>", "", s)
assert _strip(cut) != _strip(render_svg(data(df, name="df") + bar * bin + x(col.x)))
ok("the composed statistic changes what is measured, not just the axis label")

refuses("count composed with a statistic",
        lambda: render_svg(data(df, name="df") + bar * count * mean + x(col.group) + y(col.y)))
refuses("density composed with a statistic",
        lambda: render_svg(data(df, name="df") + bar * density * mean + x(col.x) + y(col.y)))
refuses("two synthesizing transforms",
        lambda: render_svg(data(df, name="df") + bar * bin * count + x(col.x)))
refuses("smooth composed with a cut",
        lambda: render_svg(data(df, name="df") + bar * bin * smooth + x(col.x) + y(col.y)))


# ---------------------------------------------------------------------------
# `proportion` is a normalizer, and `stack(share=)` fills a pile (spec §5)
# ---------------------------------------------------------------------------

# Read the drawn heights back as data values through the axis's own two ticks.
# Comparing the bars *with each other* is the point: the defect behind this
# session was twelve equal bars at 1/12, and the check that missed it read only
# the axis range. A range is not a shape.
def bar_values(spec):
    s = render_svg(spec)
    ticks = re.findall(r'<text x="([0-9.]+)" y="([0-9.]+)">([0-9.]+)</text>', s)
    # The y ticks share an x; the x ticks share a y. Take the commonest x rather
    # than a pixel threshold, which a short x label slips under.
    xs = [t[0] for t in ticks]
    axis = builtins.max(set(xs), key=xs.count)
    ticks = [t for t in ticks if t[0] == axis]
    per_px = (float(ticks[1][2]) - float(ticks[0][2])) / (float(ticks[0][1]) - float(ticks[1][1]))
    heights = [float(h) for h in re.findall(r'<rect[^>]*height="([0-9.]+)"[^>]*fill-opacity', s)]
    return [h * per_px for h in heights if h != 12.0]   # drop legend swatches


share = {
    "dir": ["N"] * 6 + ["E"] * 10 + ["S"] * 4 + ["W"] * 20,
    # Uneven inside each slot as well as between them: an alternating split makes
    # every slot 50/50, which a fill that ignored the values would also draw.
    "season": (["Su"] * 4 + ["Wi"] * 2 + ["Su"] * 3 + ["Wi"] * 7 +
               ["Su"] * 1 + ["Wi"] * 3 + ["Su"] * 15 + ["Wi"] * 5),
    "v": [float(i) for i in builtins.range(1, 41)],
}
# Skewed on purpose: a uniform column binned evenly gives near-equal bars, the
# one shape this test must be able to tell apart from the 1/12 defect.
skew = {"v": [float(builtins.round(math.exp(i * 4.6 / 199))) for i in builtins.range(200)]}

# 1. Unchanged: a bare `proportion` sums to 1.
assert abs(builtins.sum(bar_values(data(share, name="share") + bar * proportion + x(col.dir))) - 1) < 0.01

# 2. The fix. A `color` split used to give each group its own denominator, so the
#    plot summed to 2 — two conditional distributions, where §5 had always said
#    the word means a share of the whole frame (Law 6).
split = builtins.sum(bar_values(data(share, name="share") + bar * proportion +
                                x(col.dir) + color(col.season)))
assert abs(split - 1) < 0.01, f"a split `proportion` summed to {split}"
ok("`proportion` normalizes over the whole frame, split or not")

# 3. The relative-frequency histogram, refused for one day as two synthesizing
#    transforms. The bars must *differ* — all-equal is the 1/12 defect itself.
h = bar_values(data(skew, name="skew") + bar * bin(12) * proportion + x(col.v))
assert len(h) == 12, f"expected 12 bars, got {len(h)}"
assert abs(builtins.sum(h) - 1) < 0.01, f"shares summed to {builtins.sum(h)}"
assert len(set(builtins.round(v, 3) for v in h)) > 1, "twelve equal bars — the 1/12 defect is back"
n = bar_values(data(skew, name="skew") + bar * bin(12) + x(col.v))
assert builtins.max(abs(c / builtins.sum(n) - s) for c, s in zip(n, h)) < 0.01
ok("the relative-frequency histogram is the histogram's counts over n")

# 4. `stack(share=True)` fills every pile to exactly 1, whatever measured it.
tops = bar_values(data(share, name="share") + bar * count * stack(share=True) +
                  x(col.dir) + color(col.season))
half = len(tops) // 2
for i in builtins.range(half):
    assert abs(tops[i] + tops[i + half] - 1) < 0.01, f"a filled pile reached {tops[i] + tops[i + half]}"
assert len(set(builtins.round(v, 3) for v in tops)) > 1, "the fill lost the composition"
# It composes with any measurement, which is why it is a `stack` parameter and
# not a second reading of `proportion`: there is no column for `proportion` to sum.
render_svg(data(share, name="share") + bar * sum * stack(share=True) +
           x(col.dir) + y(col.v) + color(col.season))
refuses("stack(share=) with a number", lambda: stack(share=1))
ok("`stack(share=True)` fills every pile to 1, on any measurement")

# `stack(baseline=)` says where the pile hangs — the streamgraph. A displaced pile
# draws no numbers on the measure axis, because no value on it corresponds to a
# measurement once the foot has moved.
flows = {"t": [1.0, 2, 3, 4, 5, 6] * 3,
         "g": ["a"] * 6 + ["b"] * 6 + ["c"] * 6,
         "v": [4.0, 9, 3, 8, 2, 7, 5, 5, 5, 5, 5, 5, 2, 3, 9, 2, 8, 3]}
_plain = render_svg(data(flows, name="flows") + area * stack +
                    x(col.t) + y(col.v) + color(col.g))
_strm = render_svg(data(flows, name="flows") + area * stack(baseline="wiggle") +
                   x(col.t) + y(col.v) + color(col.g))
_ticks = lambda s: [t for t in re.findall(r">([^<>]+)</text>", s)
                    if re.fullmatch(r"-?[0-9.]+", t)]
assert len(_ticks(_plain)) > len(_ticks(_strm)), \
    "a displaced pile should drop its measure-axis numbers"
assert _ticks(_strm), "the domain axis lost its numbers too"
assert _plain.count("<polygon") == _strm.count("<polygon"), \
    "a displaced pile drew a different number of bands"
refuses("stack(baseline=) with a number", lambda: stack(baseline=1))
refuses("a baseline that is not one of the three",
        lambda: render_svg(data(flows, name="flows") + area * stack(baseline="sym") +
                           x(col.t) + y(col.v) + color(col.g)))
refuses("a displaced pile in polar",
        lambda: render_svg(data(flows, name="flows") + area * stack(baseline="center") +
                           x(col.t) + y(col.v) + color(col.g) + polar()))
ok("`stack(baseline=)` hangs the pile, and a displaced axis draws no numbers")

# A centered pile of one bar is a funnel (2026-11-06): no split, each stage's bar
# hung from its middle. The floor still refuses an unsplit pile. The same block
# runs in all four bindings.
_funnel = {"stage": ["Visit", "Download", "Buy"], "n": [10.0, 6.0, 2.0]}
_fsvg = render_svg(data(_funnel, name="funnel") + y(col.stage) + x(col.n)
                   + bar * stack(baseline="center"))
_fmid = [float(m.group(1)) + float(m.group(2)) / 2 for m in re.finditer(
    r'<rect x="([0-9.]+)" y="[0-9.]+" width="([0-9.]+)" height="[0-9.]+" fill="#4e79a7"', _fsvg)]
assert len(_fmid) == 3 and all(abs(m - _fmid[0]) < 0.01 for m in _fmid), _fmid  # gog shadows max/min
refuses("an unsplit pile on the floor",
        lambda: render_svg(data(_funnel, name="funnel") + y(col.stage) + x(col.n) + bar * stack))
ok("a centered stack of one bar per stage draws a funnel")

# A zone in a slot takes `gap` (2026-11-06): the waterfall's air, once two columns
# computed in the host (k ± 0.35), is the same picture at gap 0.3. A zone with no
# slot side refuses it. The same block runs in all four bindings.
_gz = {"k": ["a", "b", "c"], "lo": [0.0, 1.0, 2.0], "hi": [1.0, 3.0, 2.5],
       "left": [-0.35, 0.65, 1.65], "right": [0.35, 1.35, 2.35]}
assert render_svg(data(_gz, name="gz") + zone * bounds(col.lo, col.hi, start=col.left, end=col.right)
                  + x(col.k)) == \
    render_svg(data(_gz, name="gz") + zone * bounds(col.lo, col.hi) + x(col.k) + style(gap=0.3)), \
    "a zone at gap 0.3 should draw the k ± 0.35 sides"
refuses("gap on a zone with no slot side",
        lambda: render_svg(data(_gz, name="gz") + zone * bounds(col.lo, col.hi) + x(col.lo)
                           + style(gap=0.3)))
ok("a zone in a slot leaves its gap empty")

# A zone over dates takes the step between them as its slot, as a bar does
# (2026-11-07): candle bodies over trading days take `gap` and are one width. And
# a color split keeps a text axis in the table's order, as `point` always did. The
# same block runs in all four bindings.
_gd = {"day": [date(2026, 3, 5), date(2026, 3, 6), date(2026, 3, 9)],
       "open": [1.0, 2.0, 3.0], "close": [2.0, 1.0, 4.0]}
_svg = render_svg(data(_gd, name="gd") + x(col.day) + zone * bounds(col.open, col.close)
                  + style(gap=0.4, opacity=0.987))
_w = re.findall(r'width="([0-9.]+)"(?= height="[0-9.]+" fill="[^"]+" fill-opacity="0.987")', _svg)
assert len(_w) == 3 and len(set(_w)) == 1, f"three candle bodies of one width, got {_w}"
_gt = {"k": ["d", "b", "c", "a"], "v": [1.0, 2.0, 3.0, 4.0], "g": ["one", "two", "one", "two"]}
_svg = render_svg(data(_gt, name="gt") + x(col.k) + interval * bounds(col.v, col.v) + color(col.g))
_at = [_svg.find(f">{k}</text>") for k in "dbca"]
assert builtins.min(_at) >= 0 and _at == sorted(_at), f"a color split keeps the table's order, got {_at}"
ok("a zone over dates takes a slot, and a color split keeps the table's order")

# A waterfall is a running total from the previous one (2026-11-06):
# `cumulative(start_from="previous")` stands each bar on the total before it, a
# label at its step's middle, and `direction` is written for the color. A line has
# no start to move, and a start it does not know is refused. The same block runs in
# all four bindings.
_wf = {"item": ["Revenue", "Costs", "Tax"], "amount": [500.0, -290.0, -50.0]}
_wf_svg = render_svg(data(_wf, name="wf") + x(col.item) + y(col.amount)
                     + bar * cumulative(start_from="previous") + color(col.direction)
                     + text * cumulative(start_from="previous") + label(col.amount))
assert ">-290<" in _wf_svg and ">increase<" in _wf_svg and ">decrease<" in _wf_svg, \
    "a waterfall should label each step and key its direction"
# `direction` takes a named palette as a column of the table does: every level
# drawn needs a name, the closing bar's included.
_wf_named = render_svg(data(_wf, name="wf") + x(col.item) + y(col.amount)
                       + bar * cumulative(start_from="previous", total=True)
                       + color(col.direction)
                       + palette({"increase": "seagreen", "decrease": "indianred",
                                  "total": "steelblue"}))
assert "steelblue" in _wf_named, "a named palette should give the closing bar its own color"
for _sentence, _says in [
    (lambda: render_svg(data(_wf, name="wf") + x(col.item) + y(col.amount)
                        + line * cumulative(start_from="previous")), "has no start to move"),
    (lambda: render_svg(data(_wf, name="wf") + x(col.item) + y(col.amount)
                        + bar * cumulative(start_from="elsewhere")),
     "is not a place a running total starts from"),
    (lambda: cumulative(start_from=1), '"zero" or "previous"'),
    (lambda: render_svg(data(_wf, name="wf") + x(col.item) + y(col.amount)
                        + bar * cumulative(total=True)), "every bar already starts at zero"),
    (lambda: render_svg(data(_wf, name="wf") + x(col.item) + y(col.amount)
                        + bar * cumulative(start_from="previous", total=True)
                        + color(col.direction)
                        + palette({"increase": "seagreen", "decrease": "indianred"})),
     'leaves out "total"'),
]:
    try:
        _sentence()
        raise AssertionError(f"should be refused: {_says}")
    except GogError as error:
        assert _says in str(error), str(error)
_wf_total = render_svg(data(_wf, name="wf") + x(col.item) + y(col.amount)
                       + bar * cumulative(start_from="previous", total=True)
                       + text * cumulative(start_from="previous", total=True) + label(col.amount))
assert ">total<" in _wf_total and ">160<" in _wf_total, "total=True closes the waterfall"
ok('bar * cumulative(start_from="previous") draws a waterfall')

# A *composed* `proportion` synthesizes nothing, so its `y` names an input column
# and a misspelling of it must still be caught. Found by a reader looking at a
# plot: `bar * sum * proportion + y(pop)` — `pop` renamed `population` in the
# book's own data — drew an empty panel on fabricated 0..1 axes.
refuses("a misspelled column under a composed proportion",
        lambda: render_svg(data(share, name="share") + bar * sum * proportion +
                           x(col.dir) + y(col.nosuchcolumn)))
# …while a bare `proportion` still names the column it writes, which since
# 2026-10-09 is its own name, `proportion`, and no other.
render_svg(data(share, name="share") + bar * proportion + x(col.dir) + y(col.proportion))
assert "Write `y(proportion)`" in _refusal(
    lambda: render_svg(data(share, name="share") + bar * proportion + x(col.dir)
                       + y(col.whatever)))
ok("a composed `proportion` still checks the column it rescales")


# --- `repel`: the fourth offset, and the one that moves ink (spec §5) --------
#
# What the other three cannot see. `dodge`, `stack` and `jitter` resolve marks
# that share a *position*; a label is as wide as the word it draws, so two labels
# overlap where their points never did.
crowd = {"px": [5.0] * 6, "py": [5.0] * 6,
         "who": ["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot"]}


def label_at(svg):
    """The mark's own labels, which are the `<text>` that carry an opacity."""
    return re.findall(r'<text x="([0-9.-]+)" y="([0-9.-]+)" fill="[^"]*" fill-opacity=', svg)


plain = label_at(render_svg(data(crowd, name="crowd") + text + x(col.px) + y(col.py) +
                            label(col.who)))
spec = (data(crowd, name="crowd") + text * repel + x(col.px) + y(col.py) + label(col.who))
moved_svg = render_svg(spec)
moved = [(float(a), float(b)) for a, b in label_at(moved_svg)]
assert len(set(plain)) == 1, "six coincident rows should draw six labels in one place"
for i in builtins.range(6):
    for j in builtins.range(i + 1, 6):
        apart = builtins.max(abs(moved[i][0] - moved[j][0]), abs(moved[i][1] - moved[j][1]))
        assert apart > 7, f"repel left labels {i} and {j} on top of each other"
# Nothing is dropped, however impossible the packing (spec §12).
assert len(moved) == 6, "repel must draw every label, never leave one out"
# One specification is one picture: the placement anneals, and an annealing that
# reached for a clock would redraw the book differently on every build.
assert moved_svg == render_svg(spec), "repel must render identically every run"
# A label pushed clear of its dot keeps a line back to it. Six names ring their
# shared point at resting distance, so none travels; it takes a deeper crowd,
# whose outer ranks are held off by the inner ones, to earn the connector.
deep = {"px": [5.0] * 14, "py": [5.0] * 14,
        "who": [f"crew {c}" for c in "ABCDEFGHIJKLMN"]}
deep_svg = render_svg(data(deep, name="deep") + text * repel +
                      x(col.px) + y(col.py) + label(col.who))
assert 'stroke-width="0.7"' in deep_svg, "a travelled label should keep its leader"
# It is `text`-only, and each refusal names the offset that fits.
refuses("point * repel", lambda: render_svg(
    data(crowd, name="crowd") + point * repel + x(col.px) + y(col.py)))
refuses("bar * repel", lambda: render_svg(
    data(crowd, name="crowd") + bar * repel + x(col.who) + y(col.py)))
# `style(nudge=)` is the constant counterpart, and the two compose.
render_svg(data(crowd, name="crowd") + text * repel + x(col.px) + y(col.py) +
           label(col.who) + style(nudge="right"))
ok("`text * repel` separates a label crowd, keeps every label, and composes")


# --- the violin: the slot reading of `density` (spec §5) ---------------------
#
# Not a new mark, and the test says so by drawing it with the two that already
# exist: `ribbon` closes on its own reflection, `area` on the slot's center line.
viol = {
    "grp": ["wide"] * 40 + ["narrow"] * 10,
    # Written out rather than built with `range`, which `from gog import *`
    # deliberately shadows with the transform (see the refusal it raises).
    "v": [0, 1, 2, 3, 4, 5, 6, 7, 8, 9] * 5,
}


def npolys(spec) -> int:
    return render_svg(spec).count("<polygon")


assert npolys(data(viol, name="viol") + ribbon * density + x(col.grp) + y(col.v)) == 2, \
    "a violin should draw one shape per category"
assert npolys(data(viol, name="viol") + area * density + x(col.grp) + y(col.v)) == 2, \
    "a half violin should draw one shape per category"
# Lying down, the orientation read off the bindings — the form with room for long
# category names, exactly as `box + x(pay) + y(dept)` is.
assert npolys(data(viol, name="viol") + ribbon * density + x(col.v) + y(col.grp)) == 2, \
    "a sideways violin should draw one shape per category"
ok("`ribbon * density` and `area * density` over a category draw violins")

# `compare` chooses what the widths mean between slots, and must change the plot.
counted = render_svg(data(viol, name="viol") + ribbon * density + x(col.grp) + y(col.v))
shaped = render_svg(data(viol, name="viol") + ribbon * density(compare="shape") +
                    x(col.grp) + y(col.v))
assert counted != shaped, "`density(compare=)` had no effect on the plot"
refuses("compare on a density curve",
        lambda: render_svg(data(viol, name="viol") + line * density(compare="count") + x(col.v)))
refuses("an unknown compare",
        lambda: render_svg(data(viol, name="viol") + ribbon * density(compare="area") +
                           x(col.grp) + y(col.v)))
# The curve is still not a band: a `ribbon` needs two boundaries, and one estimate
# along a continuous axis gives it one.
refuses("a ribbon density curve",
        lambda: render_svg(data(viol, name="viol") + ribbon * density + x(col.v)))
ok("`density(compare=)` reads only in the violin, and by name")


# The ridgeline: the half violin laid down, with overlap and a traced edge.
assert npolys(data(viol, name="viol") + area * density(reach=2.5) + x(col.v) + y(col.grp)) == 2, \
    "an overlapping ridgeline should still draw one shape per category"
traced = render_svg(data(viol, name="viol") + line * density + x(col.v) + y(col.grp))
assert "<polygon" not in traced, "a traced violin should fill nothing"
assert "<path" in traced, "a traced violin should stroke something"
assert render_svg(data(viol, name="viol") + area * density(reach=2.5) + x(col.v) + y(col.grp)) != \
    render_svg(data(viol, name="viol") + area * density + x(col.v) + y(col.grp)), \
    "`density(reach=)` had no effect"
refuses("reach on a density curve",
        lambda: render_svg(data(viol, name="viol") + line * density(reach=2) + x(col.v)))
refuses("a negative reach", lambda: density(reach=-1))
ok("the ridgeline draws, `reach` opens the overlap, and a stroke traces it")


# ---------------------------------------------------------------------------
# Composition — separate plots arranged on one page (spec §11)
#
# `|` and `/` between two *plots* is a page; between a plot and `facet()` it is
# still a split. The engine's one rule does the rest: the same column on the
# same axis in two composed plots is one axis — one scale, one panel extent,
# drawn once. The marginal plot is that rule and nothing else.
# ---------------------------------------------------------------------------

cars = {
    "speed": [4, 4, 7, 7, 8, 9, 10, 10, 10, 11, 11, 12, 12, 12, 12, 13, 13, 13, 13,
              14, 14, 14, 14, 15, 15, 15, 16, 16, 17, 17, 17, 18, 18, 18, 18, 19,
              19, 19, 20, 20, 20, 20, 20, 22, 23, 24, 24, 24, 24, 25],
    "dist": [2, 10, 4, 22, 16, 10, 18, 26, 34, 17, 28, 14, 20, 24, 28, 26, 34, 34,
             46, 26, 36, 60, 80, 20, 26, 54, 32, 40, 32, 40, 50, 42, 56, 76, 84, 36,
             46, 68, 32, 48, 52, 56, 64, 66, 54, 70, 92, 93, 120, 85],
}
scatter = data(cars, name="cars") + point + x(col.speed) + y(col.dist)
top_hist = data(cars, name="cars") + bar * bin + x(col.speed) + theme(height=120)
side_hist = data(cars, name="cars") + bar * bin + y(col.dist) + theme(width=120)

page = top_hist / (scatter | side_hist)
assert isinstance(page, Arrangement), "two plots joined by `/` should be a page"
page_svg = render_svg(page)
assert page_svg.count("<svg") == 4, "a page of three plots is one document holding three"
ok("`top / (main | right)` composes three plots into one page")

# The panels of the two plots sharing `speed` run over the same pixels — the
# whole promise of a marginal plot, and the reason it is not just two plots.
panels = _re.findall(r'<rect x="([0-9.]+)" y="[0-9.]+" width="[0-9.]+"[^>]*fill="#f5f5f8"', page_svg)
assert abs(float(panels[0]) - float(panels[1])) < 0.01, \
    "the marginal histogram's panel should start where the scatter's does"
ok("a shared column gives the two panels one extent")

assert page_svg.count(">Speed<") == 1, \
    "a shared axis should be named once, by the plot nearest its edge"
ok("a shared axis is drawn once, not once per plot")

side_by_side = render_svg(scatter | (data(cars, name="cars") + bar * bin + x(col.dist)))
assert side_by_side.count("<svg") == 3, "two plots side by side are one document holding two"
ok("unrelated plots compose without sharing anything")

alone = render_svg(data(cars, name="cars") + point + x(col.speed) + y(col.dist)
                   + theme(width=400, height=300))
assert 'width="400" height="300"' in alone, "`theme(width=, height=)` should size the image"
ok("`theme(width=, height=)` is the image alone and the cell composed")

# `theme(panel_width=, panel_height=)` is each panel's size, and the image is what
# it takes to hold them: a legend widens the image, never the panel, and composed,
# each plot keeps its panels' size.
def panel_sizes(svg):
    rects = re.findall(r'<clipPath id="[^"]*"><rect [^>]*>', svg)
    return [(float(re.search(r' width="([0-9.]+)"', r).group(1)),
             float(re.search(r' height="([0-9.]+)"', r).group(1))) for r in rects]

def image_width(svg):
    return float(re.search(r' width="([0-9.]+)"', svg).group(1))

sized_scatter = (data(cars, name="cars") + point + x(col.speed) + y(col.dist)
                 + theme(panel_width=300, panel_height=200))
sized_keyed = (data(cars, name="cars") + point + x(col.speed) + y(col.dist) + color(col.dist)
               + theme(panel_width=300, panel_height=200))
plain_svg, keyed_svg = render_svg(sized_scatter), render_svg(sized_keyed)
for svg in (plain_svg, keyed_svg, render_svg(sized_scatter | sized_keyed)):
    got = panel_sizes(svg)
    assert got and all(abs(w - 300) < 0.5 and abs(h - 200) < 0.5 for w, h in got), \
        f"`theme(panel_width=300, panel_height=200)` draws 300 by 200 panels, got {got}"
assert image_width(keyed_svg) > image_width(plain_svg) + 20, \
    "a legend widens the image around a stated panel, not the panel"
refuses("a panel too small to draw in", lambda: theme(panel_width=10))
refuses("the image's width and the panel's at once",
        lambda: render_svg(sized_scatter + theme(width=500)))
refuses("a panel size said about a page",
        lambda: (scatter | scatter) + theme(panel_width=200))
ok("`theme(panel_width=, panel_height=)` sizes each panel, and the image fits round it")

# And a *page* states its own size, which is the one sentence no cell can write.
# Composed side by side, two plots divide the page's width and share one
# height, which the page states, or a plot on it asks for.
sized_page = render_svg((scatter | scatter) + theme(height=310))
assert 'width="800" height="310"' in sized_page, "a page is drawn at the size it states"
assert 'width="800" height="600"' in render_svg(scatter | scatter), \
    "a page that states nothing still takes the canvas"
ok("a page states its own size, and takes the canvas when it does not")

refuses("a size no plot can be drawn at", lambda: theme(width=10))
refuses("a page asked to facet", lambda: (scatter | scatter) | facet(col.speed))
refuses("an atom added to a page", lambda: (scatter | scatter) + title("Cars"))
# The size is the only theme property whose subject is the figure. Every other
# one describes a panel, and a page has none.
refuses("a panel property said about a page", lambda: (scatter | scatter) + theme(grid="none"))
refuses("a preset said about a page", lambda: (scatter | scatter) + theme("minimal"))
refuses("a sketch said about a page", lambda: (scatter | scatter) + theme(sketch=True))

# --- parentheses group plots, never marks ------------------------------------
# `+` with a Plot on its right keeps the table and returns, which is right for a
# bare `data(df)` and silent loss for `(data(df) + point + area)`: the marks
# inside stopped existing and the plot rendered as though they were never named.
# That is the dropped binding §12 forbids, and a sub-expression that means one
# thing alone and nothing in context breaks Law 6. The composition asserts above
# are the other half — a refusal on `+` sits one method away from breaking them.

note = {"speed": [10.0], "dist": [40.0]}
try:
    (data(cars, name="cars") + point + x(col.speed) + y(col.dist)
     + (data(note, name="note") + point + area))
    raise AssertionError("FAIL: a parenthesized group should be refused")
except GogError as error:
    for want in ("a `data()` do not group marks", "into a block", "repeat", "note", "`|` and `/`"):
        assert want in str(error), f"the refusal should say {want!r}; got: {error}"
ok("a parenthesized group refuses, naming the table and the sequence to write")

refuses("a position inside parentheses",
        lambda: (data(cars, name="cars") + point + x(col.speed) + y(col.dist)
                 + (data(note, name="note") + x(col.speed))))
refuses("a title inside parentheses",
        lambda: (data(cars, name="cars") + point + x(col.speed) + y(col.dist)
                 + (data(note, name="note") + title("hi"))))

# A bare `data()` carries nothing, so it still joins mid-sentence.
seq = (data(cars, name="cars") + point + x(col.speed) + y(col.dist)
       + data(note, name="note") + point)
assert len(seq.spec["layers"]) + (1 if seq.current_layer else 0) == 2, \
    "a bare mid-sentence data() should still bind the next mark"
ok("a bare mid-sentence `data()` still binds the next mark")
refuses("an atom added to a page", lambda: (scatter | scatter) + title("Cars"))
def _said(thunk) -> str:
    try:
        thunk()
    except GogError as error:
        return str(error)
    raise AssertionError("the sentence was drawn, and should have been refused")


_cars = lambda h: data(cars, name="cars") + point + x(col.speed) + y(col.dist) + theme(height=h)
assert "makes 1020px; the arrangement has 600" in _said(
    lambda: render_svg(((_cars(500)) / (_cars(500))) + theme(height=600)))
ok("plots asking for more page than the page states are refused")
# An ask is pixels: a page with no size of its own is as big as its plots ask,
# the gap between them included, and plots side by side share one height.
assert 'width="800" height="620"' in render_svg((_cars(300)) / (_cars(300)))
ok("a page with no size of its own is as tall as its plots ask")
assert "share one height" in _said(lambda: render_svg((_cars(100)) | (_cars(200))))
ok("two heights side by side are refused")


# --- partition: a hierarchy in columns, one ring per level -------------------
budget = {
    "group": ["A", "A", "A", "B"],
    "item": ["p", "q", "q", "r"],
    "detail": [None, "deep", "also", None],
    "amount": [4.0, 3.0, 3.0, 10.0],
}
sun = render_svg(
    data(budget, name="budget") + zone * partition(col.group, col.item, col.detail)
    + x(col.amount) + color(col.group) + polar()
)
assert "<path" in sun, "a partition in polar draws sectors"
ok("`zone * partition` in polar draws sectors")
icicle = render_svg(
    data(budget, name="budget") + zone * partition(col.group, col.item, col.detail)
    + x(col.amount) + color(col.group)
)
assert "<rect" in icicle and sun != icicle, "flat, the same sentence is the icicle"
ok("the same sentence flat is the icicle")
named = render_svg(
    data(budget, name="budget") + zone * partition(col.group, col.item, col.detail)
    + x(col.amount)
    + text * partition(col.group, col.item, col.detail) + label(col.name) + polar()
)
assert ">deep<" in named, "`text * partition + label(name)` names each node"
ok("a partition feeds a rectangle and a label at once")

# A label naming the weight prints each node's weight, not its place.
def amounts(s):
    import re
    return sorted(float(v) for v in re.findall(r">([0-9.]+)<", s))
crossed = render_svg(
    data(budget, name="budget") + zone * partition(col.group, col.item, cross=True) + x(col.amount)
    + text * partition(col.group, col.item, cross=True) + label(col.amount)
)
assert amounts(crossed) == [4.0, 6.0, 10.0], f"crossed label(amount) printed {amounts(crossed)}"
nested = render_svg(
    data(budget, name="budget") + zone * partition(col.group, col.item) + x(col.amount)
    + text * partition(col.group, col.item) + label(col.amount)
)
assert amounts(nested) == [4.0, 6.0, 10.0, 10.0, 10.0], f"nested label(amount) printed {amounts(nested)}"
ok("a label naming a partition's weight prints each node's weight")

refuses(
    "a mark with no region reading",
    lambda: render_svg(data(budget, name="budget")
                       + bar * partition(col.group, col.item) + x(col.amount)),
)
refuses("partition with no levels named", lambda: partition())

# --- flow: a magnitude laid through its stages -------------------------------
# Three marks read one layout: `ribbon` the bands, `zone` the slots, `text` the
# names. The band is the renderer's first cubic curve, and two renders of one
# sentence are one picture.
voyage = {
    "klass": ["First", "First", "Third", "Third"],
    "survived": ["yes", "no", "yes", "no"],
    "n": [203.0, 122.0, 178.0, 528.0],
}


def alluvial():
    return render_svg(
        data(voyage, name="voyage") + y(col.n)
        + ribbon * flow(col.klass, col.survived) + color(col.klass)
        + zone * flow(col.klass, col.survived)
        + text * flow(col.klass, col.survived) + label(col.name)
    )


first = alluvial()
assert " C " in first, "a flow's band is a cubic curve"
assert "<rect" in first, "a flow's slots are rectangles"
assert ">First<" in first, "`label(col.name)` names each slot"

# The refusal, which this suite did not exercise at all until the bed found the
# four bindings disagreeing on it. Two claims: the endpoint clause every binding
# has to share, and the spelling Python actually needs. `col.klass` names a
# column called "klass"; the book's table has one called "class", and
# `col["class"]` is the escape hatch `columns.py` documents for exactly this.
refuses("flow with one stage", lambda: flow(col["class"]))
_flow_msg = ""
try:
    flow(col["class"])
except GogError as _e:
    _flow_msg = str(_e)
assert '`col["class"]` to its `col.survived`' in _flow_msg, (
    f"the refusal must name its example's own endpoints: {_flow_msg}")
assert "col.klass" not in _flow_msg, (
    f"the refusal must not send a reader to a column no table has: {_flow_msg}")
assert first == alluvial(), "one flow sentence is one picture, every run"
ok("`ribbon * flow` bands, `zone * flow` slots, `text * flow` names")

refuses("flow with one stage", lambda: flow(col.klass))

# Sentences a flow drew wrong or answered wrongly, refused or reworded (2026-11-26).
_fl = {"from": ["a", "a", "b", "c"], "to": ["b", "c", "c", "a"],
       "kind": ["p", "q", "p", "q"], "n": [1.0, 2.0, 3.0, 4.0]}
def _flow_says(thunk, fragment):
    try:
        thunk()
    except GogError as error:
        assert fragment in str(error), f"expected {fragment!r} in: {error}"
        return
    raise AssertionError(f"FAIL: expected a refusal saying {fragment!r}")
_flow_says(lambda: render_svg(data(_fl, name="fl") + y(col.n, scale="log")
                              + ribbon * flow(col["from"], col.to)), "cannot read a running total")
_flow_says(lambda: render_svg(data(_fl, name="fl") + y(col.n) + ribbon * flow(col["from"], col.to)
                              + zone * flow(col["from"], col.kind)), "share one computation")
_flow_says(lambda: render_svg(data(_fl, name="fl") + y(col.n) + ribbon * flow(col["from"], col.to)
                              + order(col.kind)), "a flow has none")
ok("a flow refuses a log amount and other stages, and order() points to the declaration")
# A flow's `y` names its weight, so a misspelled one is refused, as on `x`; and
# `count`, on a table with no such column, runs the flow from top to bottom on
# `x` (2026-11-26).
_flow_says(lambda: render_svg(data(_fl, name="fl") + y(col.nn)
                              + ribbon * flow(col["from"], col.to)), "`nn`")
_rows = {"from": _fl["from"], "to": _fl["to"]}
_down = render_svg(data(_rows, name="rows") + x(col.count)
                   + ribbon * flow(col["from"], col.to) + zone * flow(col["from"], col.to))
def _tick_y(svg, name):
    line = next(l for l in svg.split("\n") if f">{name}</text>" in l)
    return float(re.search(r' y="([0-9.]+)"', line).group(1))
assert _tick_y(_down, "from") < _tick_y(_down, "to"), "x(count) should run the flow top to bottom"
assert ">Count</text>" in _down, "x(count) should title its axis Count"
_flow_says(lambda: render_svg(data(_rows, name="rows") + zone * flow(col["from"], col.to)
                              + text * flow(col["from"], col.to) + label(col.count)),
           "write `label(name)`, not `label(count)`")
_flow_says(lambda: render_svg(data(_rows, name="rows") + ribbon * flow(col["from"], col.to)
                              + color(col.count)), "names the number of rows on each path")
ok("a flow refuses a misspelled weight, and x(count) runs one row per path top to bottom")
refuses(
    "a mark with no flow reading",
    lambda: render_svg(data(voyage, name="voyage") + y(col.n)
                       + bar * flow(col.klass, col.survived)),
)
refuses(
    "a category on x under flow",
    lambda: render_svg(data(voyage, name="voyage") + x(col.klass)
                       + ribbon * flow(col.klass, col.survived)),
)
refuses(
    "a band colored by a column that is not a stage",
    lambda: render_svg(data(voyage, name="voyage") + y(col.n)
                       + ribbon * flow(col.klass, col.survived) + color(col.n)),
)

# --- network: a graph placed by its layout ----------------------------------
trade = {
    "exporter": ["Korea", "Korea", "Japan", "China"],
    "importer": ["Japan", "China", "China", "India"],
    "tons": [3.0, 4.0, 3.0, 2.0],
}


def web():
    return render_svg(
        data(trade, name="trade")
        + edge * layout(col.exporter, col.importer) + opacity(col.tons)
        + point * layout(col.exporter, col.importer) + size(col.degree)
        + text * layout(col.exporter, col.importer) * repel + label(col.name)
        + network()
    )


first = web()
assert "<line" in first, "a network draws its edges as strokes"
assert ">Korea<" in first, "`label(col.name)` names each node"
assert "tick" not in first, "the graph-theoretic space draws no ticks"
assert first == web(), "one network sentence is one picture, every run"
cube = render_svg(data(trade, name="trade")
                  + edge * layout(col.exporter, col.importer)
                  + point * layout(col.exporter, col.importer)
                  + space(turn=40, tilt=20))
assert first != cube, "the network's cube, written space(), changes the picture"
refuses(
    "an angle on network(), which is flat",
    lambda: render_svg(data(trade, name="trade")
                       + edge * layout(col.exporter, col.importer)
                       + network(turn=40, tilt=20)),
)
ok("`edge`, `point` and `text` read one layout in `network()`")

refuses(
    "a layout outside the network",
    lambda: render_svg(data(trade, name="trade")
                       + edge * layout(col.exporter, col.importer)),
)
refuses(
    "a network with no layout in it",
    lambda: render_svg(data(trade, name="trade") + point + network()),
)

# The node table: `layout(col.name)` with one column reads one row per node,
# placed by the edges. A row no edge names is drawn too, and an edge table's
# request carries no `node` key.
nations = {
    "nation": ["Korea", "Japan", "China", "India", "Laos"],
    "region": ["East", "East", "East", "South", "South"],
    "people": [52.0, 125.0, 1410.0, 1430.0, 7.0],
}
nodes_web = render_svg(
    data(trade, name="trade") + edge * layout(col.exporter, col.importer)
    + data(nations, name="nations") + point * layout(col.nation)
    + color(col.region) + size(col.people)
    + data(nations, name="nations") + text * layout(col.nation) + label(col.nation)
    + network())
assert ">Laos<" in nodes_web, "a node table's row that no edge names is drawn"
assert ">South<" in nodes_web, "a node table's own column keys the legend"
_wired = (data(trade, name="trade") + edge * layout(col.exporter, col.importer)
          + data(nations, name="nations") + point * layout(col.nation)
          + network())._wire()[0]["layers"]
assert _wired[1]["layout"] == {"node": "nation"}, _wired[1]
assert "node" not in _wired[0]["layout"], "an edge table's layout carries no `node` key"
_short = {key: values[1:] for key, values in nations.items()}
refuses(
    "a node table missing an edge's node",
    lambda: render_svg(data(trade, name="trade") + edge * layout(col.exporter, col.importer)
                       + data(_short, name="short") + point * layout(col.nation)
                       + network()),
)
refuses(
    "a node table with no edges beside it",
    lambda: render_svg(data(nations, name="nations") + point * layout(col.nation)
                       + network()),
)
try:
    render_svg(data(trade, name="trade") + edge * layout(col.exporter, col.importer)
               + data(_short, name="short") + point * layout(col.nation) + network())
except GogError as error:
    assert "(`Korea`)" in str(error), f"the missing node is named: {error}"
ok("`layout(col.name)` reads a node table, placed by the edges")

# --- two-way rows: drawn apart, curved or parallel ---------------------------
# Rows that join the same two nodes are drawn apart (ruled 2026-12-11): bowed by
# default, straight and side by side under `style(two_way="parallel")`. A row
# alone between its nodes stays straight, and a request that does not set the
# setting carries no `two_way` key.
_pair = {"exporter": ["China", "Germany", "Germany"],
         "importer": ["Germany", "China", "France"]}
def _bows(svg):
    return len(re.findall(r'<path d="M[-0-9.]+,[-0-9.]+ Q', svg))
def _strokes(svg):
    return len(re.findall(r'<line [^>]*stroke-width="1.5"', svg))
_curved = render_svg(data(_pair, name="pair") + edge * layout(col.exporter, col.importer)
                     + network())
assert (_bows(_curved), _strokes(_curved)) == (2, 1), (_bows(_curved), _strokes(_curved))
_parallel = render_svg(data(_pair, name="pair") + edge * layout(col.exporter, col.importer)
                       + style(two_way="parallel") + network())
assert (_bows(_parallel), _strokes(_parallel)) == (0, 3), (_bows(_parallel), _strokes(_parallel))
_styled = (data(_pair, name="pair") + edge * layout(col.exporter, col.importer)
           + style(arrow="end") + network())._wire()[0]["layers"][0]
assert "two_way" not in _styled.get("style", {}), _styled
try:
    style(two_way="straight")
    raise AssertionError("FAIL: a `two_way` that is not a way was accepted")
except GogError as error:
    assert '"parallel" (straight strokes side by side)' in str(error), str(error)
refuses("`two_way` on a path",
        lambda: render_svg(data({"a": [1.0, 2.0], "b": [3.0, 4.0]}, name="ab") + path
                           + x(col.a) + y(col.b) + style(two_way="parallel")))
ok("rows that join the same two nodes are drawn apart, curved or parallel")

# --- cluster: the tree of merges, and the seriated tile plot -----------------
pantry = {
    "food": ["rice", "rice", "lentils", "lentils",
             "chicken", "chicken", "oats", "oats"],
    "nutrient": ["protein", "iron"] * 4,
    "amount": [2.7, 0.8, 9.0, 3.3, 25.0, 2.6, 3.4, 1.8],
}


def dendro():
    return render_svg(data(pantry, name="pantry")
                      + path * cluster(col.amount, over=col.nutrient)
                      + x(col.food))


first = dendro()
assert ">Distance<" in first, "the unbound axis names itself Distance"
assert first.count("<polyline") == 3, "three merges are three elbow strokes"
assert first == dendro(), "one cluster sentence is one picture, every run"
sideways = render_svg(data(pantry, name="pantry")
                      + path * cluster(col.amount, over=col.nutrient)
                      + y(col.food))
assert ">Distance<" in sideways, "the sideways tree titles its distance axis"
plain = render_svg(data(pantry, name="pantry") + zone
                   + x(col.food) + y(col.nutrient) + color(col.amount))
sorted_tiles = render_svg(data(pantry, name="pantry")
                          + zone * cluster(over=col.nutrient)
                          + x(col.food) + y(col.nutrient) + color(col.amount))
assert plain != sorted_tiles, "the reorder reading must visibly reorder"
_flow_says(lambda: render_svg(data(pantry, name="pantry")
                              + path * cluster(col.amount, over=col.nutrient) + x(col.food)
                              + y(col.distance, scale="log")), "every leaf is at distance 0")
_flow_says(lambda: render_svg(data(pantry, name="pantry")
                              + path * cluster(col.amount, over=col.nutrient) + x(col.food)
                              + y(col.distance, limits=(0, 1))), "leaves part of the tree outside")
_flow_says(lambda: render_svg(data(pantry, name="pantry")
                              + path * cluster(col.amount, over=col.nutrient) + x(col.food)
                              + color(col.food)), "`color(distance)` sets each stroke")
_flow_says(lambda: render_svg(data(pantry, name="pantry") + path * cluster(col.amount)
                              + x(col.food)), "`cluster(amount, over = nutrient)`")
ok("`cluster` draws the tree, lies down, and reorders the tiles")

# The arrangement gives the shared axis the tree's order, so an `order()` on it
# in another panel is refused, as the same two orders are inside one plot.
try:
    render_svg((data(pantry) + path * cluster(col.amount, over=col.nutrient) + x(col.food))
               / (data(pantry) + zone + x(col.food) + y(col.nutrient) + color(col.amount)
                  + order(col.amount)))
    raise AssertionError("an order() on the axis a clustered panel orders should refuse")
except GogError as e:
    assert "orders that axis from its `cluster` tree" in str(e), str(e)
ok("an `order()` on the axis a tree orders is refused in an arrangement too")

refuses(
    "a mark with no cluster reading",
    lambda: render_svg(data(pantry, name="pantry")
                       + bar * cluster(col.amount, over=col.nutrient)
                       + x(col.food)),
)
refuses(
    "a cluster with nothing to measure distance on",
    lambda: render_svg(data(pantry, name="pantry")
                       + path * cluster(over=col.nutrient) + x(col.food)),
)
refuses(
    "a column of the table on the distance axis",
    lambda: render_svg(data(pantry, name="pantry")
                       + path * cluster(col.amount, over=col.nutrient)
                       + x(col.food) + y(col.amount)),
)
mixed = {"group": ["A", "A"], "item": [None, "p"], "amount": [5.0, 5.0]}
refuses(
    "an interior node with a value of its own",
    lambda: render_svg(data(mixed, name="mixed")
                       + zone * partition(col.group, col.item) + x(col.amount)),
)

# --- partition(cross=True): the mosaic ---------------------------------------
# One parameter apart from the icicle, and it buys the whole plot: the levels
# turn across each other instead of running down one axis. The engine pins the
# arithmetic; here that the sentence draws and that crossing is visible in the
# output rather than silently ignored.
counts = {
    "decade": ["1950s", "1950s", "1960s", "1960s"],
    "theme": ["Heartbreak", "Love", "Heartbreak", "Love"],
    "n": [10.0, 10.0, 30.0, 40.0],
}
mosaic = render_svg(data(counts, name="counts") + x(col.n)
                    + zone * partition(col.decade, col.theme, cross=True)
                    + color(col.theme))
nested = render_svg(data(counts, name="counts") + x(col.n)
                    + zone * partition(col.decade, col.theme) + color(col.theme))
assert "<rect" in mosaic, "a crossed partition draws its cells"
assert mosaic != nested, "`cross=True` must change the picture"
assert ">1950s<" in mosaic and ">Decade<" in mosaic and "Share of column" not in mosaic, \
    "a crossed partition names its sides, and draws no numbers"
ok("`partition(cross=True)` is the mosaic")

labeled = render_svg(data(counts, name="counts") + x(col.n)
                      + zone * partition(col.decade, col.theme, cross=True)
                      + color(col.theme)
                      + text * partition(col.decade, cross=True) + label(col.name))
assert ">1960s<" in labeled, "a shallower crossed partition names the columns"
ok("a shallower crossed partition labels the columns")

refuses("cross given something that is not a bool",
        lambda: partition(col.decade, col.theme, cross="yes"))

# --- bounds: the first pair by position, the second by name -----------------
# In all four bindings. A third column by position is refused with the spelling
# that works, and `help()` reports `start` and `end` as keyword-only.
refuses("bounds() given its second pair by position",
        lambda: bounds(col.lo, col.hi, col.a, col.b))
try:
    bounds(col.lo, col.hi, col.a)
    raise AssertionError("FAIL: bounds() with a third column by position was accepted")
except GogError as error:
    assert "start=col.a, end=col.b" in str(error), str(error)
_named = bounds(col.lo, col.hi, start=col.a, end=col.b)
assert [_named.fields[k] for k in ("lower", "upper", "start", "end")] == ["lo", "hi", "a", "b"]
import inspect as _inspect
assert str(_inspect.signature(bounds)) == "(lower=None, upper=None, *, start=None, end=None)"
ok("bounds() takes start and end by name, and help() says so")

# --- a zone takes a border (the closed-glyph fills, spec §4) -----------------
# The settable rule spans a setting across its geometry class, and `zone` joined
# the fills on 2026-07-27 because a mosaic without cell edges is one blob
# wherever two neighbors share a color. Refused until that day, so this is the
# ruling rather than a feature test.
edged = render_svg(data(counts, name="counts") + x(col.n)
                   + zone * partition(col.decade, col.theme, cross=True)
                   + color(col.theme)
                   + style(border_color="white", border_size=2))
assert 'stroke="white"' in edged, "a zone draws the border it was given"
assert 'stroke="white"' not in mosaic, "an unasked-for border must not appear"
ok("a `zone` carries `style(border_color=, border_size=)`")


# ---------------------------------------------------------------------------
# query() — the table that is not in memory
#
# The guard is the one that matters and it is the same in all four bindings: the
# *same sentence*, over a materialized frame and over a query returning the same
# rows, must render byte-identical SVG. If those ever diverge, `query()` has
# stopped being a way of naming rows and become a second way of drawing them.
# ---------------------------------------------------------------------------

import sqlite3

from gog import query
from gog.render import Query

_ROWS = [("open", 120.0), ("shipped", 240.5), ("shipped", 95.25),
         ("closed", 310.75), ("open", 60.0), ("refunded", 45.0)]
_FRAME = {"status": [s for s, _ in _ROWS], "revenue": [r for _, r in _ROWS]}

_con = sqlite3.connect(":memory:")
_con.execute("CREATE TABLE orders (status TEXT, revenue REAL)")
_con.executemany("INSERT INTO orders VALUES (?, ?)", _ROWS)
_SQL = "SELECT status, revenue FROM orders"

for _label, _sentence in (
    ("point with two positions",
     lambda t: t + point + x(col.revenue) + y(col.status)),
    ("bar * count",
     lambda t: t + bar * count + x(col.status)),
    ("bar with a mapped color",
     lambda t: t + bar + x(col.status) + y(col.revenue) + color(col.status)),
):
    _a = render_svg(_sentence(data(_FRAME, name="orders")))
    _b = render_svg(_sentence(query(_con, _SQL, name="orders")))
    assert _a == _b, f"query() and data() disagree on {_label}"
    ok(f"query() draws {_label} byte-identically to data()")

# The query does not run when the sentence is written. An eager query would
# foreclose pushing the transform down, since the planner has to see the whole
# sentence before it can know what to ask the database for.
_lazy = query(_con, "SELECT nonsense FROM nowhere", name="orders")
assert isinstance(_lazy.frames["orders"], Query)
ok("query() holds the SQL rather than running it when the sentence is built")

refuses(
    "query('SELECT ...') with no connection",
    lambda: query(_SQL),
)
refuses(
    "query() given a query that is not text",
    lambda: query(_con, 123),
)
refuses(
    "query() on an object that is neither PEP 249 nor Spark",
    lambda: render_svg(query(object(), _SQL) + bar * count + x(col.status)),
)

# The same guard against other engines. SQLite above is the one that always
# runs, being standard library; these two are skipped when absent rather than
# quietly not run. DuckDB needs no server. Postgres does, so it is reached only
# when `GOG_TEST_POSTGRES` names one — a connection string like
# `postgresql://user:pass@localhost/db`.
#
# What is being checked is not the database. It is that `to_wire` reads whatever
# types that driver returns and still lands every column in the same wire bucket
# SQLite did — which is where a new engine would actually break, since a driver
# is free to hand back Decimal, memoryview, or its own date class.

def _guard_over(label: str, connect, ddl: str) -> None:
    """Assert query() and data() agree byte for byte on one more engine."""
    try:
        con = connect()
    except Exception as exc:                       # driver missing, or no server
        print(f"SKIP: {label} — {type(exc).__name__}: {str(exc)[:60]}")
        return
    try:
        cur = con.cursor()
        cur.execute("DROP TABLE IF EXISTS gog_orders")
        cur.execute(ddl)
        for status, revenue in _ROWS:
            cur.execute(f"INSERT INTO gog_orders VALUES ('{status}', {revenue})")
        if hasattr(con, "commit"):
            con.commit()
        sql = "SELECT status, revenue FROM gog_orders"
        sentence = lambda t: t + bar * count + x(col.status)
        a = render_svg(sentence(data(_FRAME, name="orders")))
        b = render_svg(sentence(query(con, sql, name="orders")))
        assert a == b, f"query() and data() disagree over {label}"
        ok(f"query() over {label} draws byte-identically to data()")
    finally:
        con.close()


def _duckdb():
    import duckdb
    return duckdb.connect()


def _postgres():
    import os
    url = os.environ.get("GOG_TEST_POSTGRES")
    if not url:
        raise RuntimeError("set GOG_TEST_POSTGRES to a connection string to run this")
    try:
        import psycopg
        return psycopg.connect(url)
    except ImportError:
        import psycopg2
        return psycopg2.connect(url)


_guard_over("DuckDB", _duckdb,
            "CREATE TABLE gog_orders (status VARCHAR, revenue DOUBLE)")
_guard_over("PostgreSQL", _postgres,
            "CREATE TABLE gog_orders (status TEXT, revenue DOUBLE PRECISION)")

# --- gog_table(): the manual's tables, without a CSV reader to copy ----------
# Binding plumbing rather than a word of the grammar, which is why
# `book/check_vocabulary.R` excludes it from the kernel block beside
# `render_svg`. The offline checks always run; the fetch is guarded, because a
# suite has to pass on a laptop with no network.
from gog.tables import (  # noqa: E402
    BOOK_DATA_CHAPTER, BOOK_DATA_URL, _apply_column_types, _columns, _nearest_table,
    _text_columns, _types_for, _unknown_table,
)

assert BOOK_DATA_URL == "https://psychometrician.github.io/gog-book/data/"

# The manual's list of what it declares about its tables' columns, which
# gog_table() applies so a table's name alone reads it as the manual draws it:
# tab-separated table, column, kind, and an order's levels. Every column listed is
# read as text first; an order carries its categories, a date becomes a `date`, a
# date-time a `datetime`, and an empty cell is missing. A kind this version does
# not know and another table are passed over. The same block in all four bindings.
_listing = ["gm_eras\tera\ttext", "gm_eras\tera\torder\t1957\t2007",
            "sessions\tsession\ttext", "sessions\tday\tdate",
            "monitoring\tat\tdatetime", "gm_eras\tera\tfuture"]
assert _text_columns(_listing, "gm_eras") == ["era"]
assert _text_columns(_listing, "sessions") == ["session", "day"]
assert _text_columns(_listing, "census") == []
_typed = _apply_column_types(
    {"era": ["2007", "1957", ""], "day": ["2024-01-05", ""], "at": ["2024-03-04 06:00:00"]},
    _types_for(_listing, "gm_eras") + _types_for(_listing, "sessions")
    + _types_for(_listing, "monitoring"))
assert list(_typed["era"]) == ["2007", "1957", None]
assert _typed["era"].cat.categories == ["1957", "2007"]
assert str(_typed["day"][0]) == "2024-01-05" and _typed["day"][1] is None
assert _typed["at"][0].hour == 6
ok("gog_table() applies the manual's text columns, orders and dates, and passes over other kinds")

_rows = [{"n": "1", "s": "01", "w": "x"}, {"n": "2", "s": "02", "w": "y"}]
_typed = _columns(_rows, text=("s",))
assert _typed["n"] == [1.0, 2.0], _typed["n"]
assert _typed["s"] == ["01", "02"], _typed["s"]
assert _typed["w"] == ["x", "y"], _typed["w"]
ok("gog_table() types a column only when every value in it is a number")
# A number of 17 digits is read as the double its text names, as R's reader on a
# machine with no long double did not (ruled 2026-12-14). The same three values in
# all four bindings.
_exact = _columns([{"a": "247.00854689646334"}, {"a": "921.0245046817163"}, {"a": "NA"},
                   {"a": "-187.46136642128138"}])["a"]
assert [None if v is None else v.hex() for v in _exact] == [
    "0x1.ee0460424195bp+7", "0x1.cc8322f82b490p+9", None, "-0x1.76ec383835c09p+7"], _exact
ok("gog_table() reads a number of 17 digits as the number it names")

# `GogError`, not `TypeError`: every refusal in this package is one class, so
# `except GogError` around a session catches the lot — `errors.py` records why.
refuses("`gog_table()` with something that is not a name", lambda: gog_table(42))

# The near-miss rule, tested where it is deterministic. The list is written here
# rather than fetched, so this says what the rule does and not what the site
# currently holds — and it runs on a laptop with no network.
#
# The rule is the engine's `nearest_color`: within two edits, and fewer edits
# than the candidate has letters. The last two probes are the ones that matter,
# because a suggestion rule is judged by what it declines to say. `penguins` is
# nothing like any of these, and `gm` is short enough that a loose rule would
# match half the list.
_known = ["gapminder_2007", "gapminder_asia", "gm_all", "winds", "medals"]
assert _nearest_table("gapminder2007", _known) == "gapminder_2007"
assert _nearest_table("Gapminder_2007", _known) == "gapminder_2007"
assert _nearest_table("gapmidner_2007", _known) == "gapminder_2007"
assert _nearest_table("wind", _known) == "winds"
assert _nearest_table("penguins", _known) is None
assert _nearest_table("gm", _known) is None
# No list to read from is the offline case, and it must not be an error.
assert _nearest_table("gapminder2007", []) is None
ok("nearest_table() suggests a near miss and declines a far one")

# The two sentences, in full. All four bindings print these words exactly, so a
# change here is a change every reader of the manual sees four times.
assert _unknown_table("gapminder2007", _known) == (
    'gog: there is no table called "gapminder2007". '
    'Did you mean "gapminder_2007"?'
), _unknown_table("gapminder2007", _known)
assert _unknown_table("penguins", _known) == (
    'gog: there is no table called "penguins". The table names are listed in '
    f"the book's data chapter: {BOOK_DATA_CHAPTER}"
), _unknown_table("penguins", _known)
ok("gog_table() names the table it could not find")

# The old name is gone rather than deprecated, and this is the assertion that
# keeps it gone. `from gog import *` is how the book writes every example, so a
# name left behind in `__all__` or in the module would be back in the
# vocabulary quietly, as two spellings of one function.
import gog as _gog  # noqa: E402

assert "book_table" not in _gog.__all__, _gog.__all__
assert not hasattr(_gog, "book_table"), "book_table survived on the package"
assert not hasattr(_gog.tables, "book_table"), "book_table survived in tables.py"
ok("book_table() is gone, not deprecated")

# `map(preserve=)` was the one refusal in the package raised as a `ValueError`,
# which `except GogError` missed; now it is the same class as the other hundred.
refuses("`map(preserve=)` beyond its two words", lambda: map(preserve="upside"))

# The viewing angles are numbers and a label is one string — checked at the
# line the caller wrote, in every binding. `float("left")` used to raise a
# bare `ValueError` here.
refuses("a string viewing angle", lambda: space(turn="left"))
refuses("a string polar start", lambda: polar(start="top"))
refuses("`x_label()` with a number", lambda: x_label(42))
refuses("`title()` with a number", lambda: title(42))

# An elevation has ends and a bearing does not, and the pair is the test. The drag
# has clamped tilt to plus or minus 90 since 2026-08-06, so a reader turning the
# cube could not reach a turned-over view while a reader *writing* one could:
# `space(tilt=-400)` drew upside-down nonsense without a word. `turn` must stay
# silent, because a bearing genuinely wraps — refusing both alike would teach a cap
# the grammar does not have.
_cube = {"x": [1.0, 2.0, 3.0], "y": [2.0, 1.0, 3.0], "z": [3.0, 2.0, 1.0]}


def _turned(**kw):
    return (data(_cube, name="cube") + point + x(col.x) + y(col.y) + z(col.z)
            + space(**kw))


for _t in (95, 180, -400):
    try:
        render_svg(_turned(tilt=_t))
        raise AssertionError(f"FAIL: space(tilt={_t}) should be refused")
    except GogError as _e:
        assert "-90 to 90" in str(_e), str(_e)
        # The refusal must offer the bearing, or it reads as a cap on both angles.
        assert "space(turn = )" in str(_e), str(_e)
for _t in (90, -90, 0, 25):
    assert "<svg" in render_svg(_turned(tilt=_t)), f"tilt {_t} is in range"
# Equal bearings draw the same bytes, not merely a similar picture. `turn=-360`
# used to lose two of eighteen tick labels: every mark in place, nothing on stderr.
_canonical = render_svg(_turned(turn=30))
for _t in (390, 750, -330, -690):
    assert render_svg(_turned(turn=_t)) == _canonical, f"turn {_t} is turn 30"
ok("tilt has ends, turn wraps, and equal bearings draw alike")

# A fit needs rows, and it needs them in the cell the fit runs in. The engine had
# the minimum already — below three rows the transform returns the frame unchanged
# — but no gate, so the raw rows reached the page *as* the fitted curve. The split
# is the half that hid: six rows pass any whole-frame count while all three of
# their groups fail.
for _n, _rows in ((1, [1.0]), (2, [1.0, 2.0])):
    # Written out rather than built with `range`, which is gog's transform here —
    # the shadowing this package warns about on import, and its refusal names the
    # fix (`builtins.range`) rather than letting a list comprehension fail oddly.
    _thin = {"x": list(_rows), "y": list(_rows)}
    try:
        render_svg(data(_thin, name="thin") + line * smooth + x(col.x) + y(col.y))
        raise AssertionError(f"FAIL: smooth on {_n} row(s) should be refused")
    except GogError as _e:
        assert "at least 3" in str(_e), str(_e)
        assert f"has {_n}." in str(_e), str(_e)
        assert "Drop the split" not in str(_e), str(_e)
_three = {"x": [1.0, 2.0, 3.0], "y": [1.0, 2.0, 3.0]}
assert "<svg" in render_svg(data(_three, name="three") + line * smooth + x(col.x) + y(col.y))

_split = {"g": ["a", "a", "b", "b", "c", "c"],
          "x": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0], "y": [1.0, 2.0, 2.0, 1.0, 1.0, 3.0]}
try:
    render_svg(data(_split, name="split") + line * smooth + x(col.x) + y(col.y)
               + group(col.g))
    raise AssertionError("FAIL: groups of two should be refused")
except GogError as _e:
    assert "at least 3" in str(_e) and "`g`" in str(_e), str(_e)
    assert "Drop the split" in str(_e), str(_e)
ok("smooth needs three rows in every cell it fits")

# Over two values of `x` a curve was two flat lines and a jump. It is refused with the
# line that does fit them, and the refusal reads the rows a `limits` keeps.
_twos = {"x": [2002] * 4 + [2007] * 4, "y": [1, 3, 2, 4, 3, 5, 4, 6]}
_years = {"x": [i // 4 + 1 for i in builtins.range(48)],
          "y": [i // 4 + 1 + [0, 2, 1, 3][i % 4] for i in builtins.range(48)]}
for _p, _said in (
    (data(_twos, name="twos") + line * smooth + x(col.x) + y(col.y), "needs three different ones"),
    (data(_twos, name="twos") + ribbon * smooth_band + x(col.x) + y(col.y),
     "Write `straight_band` in place of `smooth_band`"),
    (data(_years, name="years") + line * smooth + x(col.x, limits=(0, 2.5)) + y(col.y),
     "Inside the limits, the rows have two values of `x`."),
    (data(_years, name="years") + line * smooth(span=0.1) + x(col.x) + y(col.y), "Give a span of at least 0.19"),
):
    try:
        render_svg(_p)
        raise AssertionError(f"FAIL: should be refused: {_said}")
    except GogError as _e:
        assert _said in str(_e), str(_e)
for _p in (data(_twos, name="twos") + line * straight + x(col.x) + y(col.y),
           data(_twos, name="twos") + ribbon * straight_band + x(col.x) + y(col.y),
           data(_years, name="years") + line * smooth(span=0.19) + x(col.x) + y(col.y)):
    assert "<svg" in render_svg(_p), "the sentence a smooth refusal offers must draw"
ok("a curve needs three values of x, and the line it offers draws")

try:
    _gm = gog_table("gapminder_2007")
except Exception as _error:
    print(f"SKIP: gog_table() live fetch - {type(_error).__name__}: {str(_error)[:50]}")
else:
    assert len(_gm["country"]) == 142, len(_gm["country"])
    assert isinstance(_gm["gdp"][0], float), _gm["gdp"][0]
    assert isinstance(_gm["continent"][0], str), _gm["continent"][0]
    ok("gog_table('gapminder_2007') is 142 typed rows")

    # A name the site does not have. Guarded with the fetch above, because it
    # takes the same network — and it is the assertion the whole refusal exists
    # for: before it, Python raised `HTTPError`, which names neither the table
    # nor the fix and which `except GogError` does not catch. Only reached when
    # the network is up, so the rule itself is checked offline above.
    try:
        gog_table("gapminder2007")
    except GogError as _refusal:
        assert "gapminder2007" in str(_refusal), _refusal
        ok(f"gog_table() refused an unknown name — {_refusal}")
    else:
        raise AssertionError("FAIL: gog_table('gapminder2007') returned a table")


# ---------------------------------------------------------------------------
# brush — the selection
#
# Four claims, and the second is the one the whole feature rests on: a plot that
# names no brush must be exactly the plot it was before selection existed.
# ---------------------------------------------------------------------------

_brush_df = {"v": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
             "w": [2.0, 4.0, 1.0, 5.0, 3.0, 6.0],
             "kind": ["a", "a", "b", "b", "c", "c"]}
_DIM = '<g opacity="0.150">'

_svg = render_svg(data(_brush_df, name="bt") + point + x(col.v) + y(col.w)
                  + brush(col.v, at=(2.5, 4.5)))
assert _DIM in _svg, "brush() drew no dimmed group"
# A brush highlights; it never removes rows. That is what separates it from
# `limits`, and it is the claim a reader is most likely to test.
assert _svg.count("<circle") == 6, "brush() dropped rows — it must dim, not filter"
ok("brush() dims the rows outside the bound and drops none")

_plain = render_svg(data(_brush_df, name="bt") + point + x(col.v) + y(col.w))
assert "data-gog-panel" not in _plain and "<g opacity=" not in _plain
ok("a plot with no brush is untouched by selection")

# A shape `bounds` places is still one row, so a brush reaches it: the one zone
# and the one whisker outside the bound are pushed back.
_spans_b = {"lo": [1.0, 3.0, 6.0], "hi": [2.0, 5.0, 8.0], "g": ["a", "b", "c"]}
def _dimmed(svg):
    return svg.split(_DIM, 1)[1].split("</g>", 1)[0]
_z = render_svg(data(_spans_b, name="spb") + zone * bounds(col.lo, col.hi)
                + brush(col.lo, at=(0, 4)))
assert _dimmed(_z).count("<rect") == 1, "a brush on zone * bounds pushes back one zone"
_w = render_svg(data(_spans_b, name="spb") + interval * bounds(col.lo, col.hi) + x(col.g)
                + brush(col.lo, at=(0, 4)))
assert _dimmed(_w).count("<line") == 3, "a brush on interval * bounds pushes back one whisker"
ok("a brush reaches the shapes bounds places, one row each")


# A brush on a flow's stage selects whole bands. Of the two paths, the one through
# `b` is pushed back, and so is the `b` slot, while the slots of the other stage
# stay at full strength. A flow's pass nests a clipped group per layer, so the
# dimmed group is read to its own closing tag. A brush on the weight would cut
# across the bands, so it is refused toward a stage.
def _flow_dimmed(svg):
    depth, kept = 1, []
    for line in svg.split(_DIM, 1)[1].split("\n"):
        t = line.strip()
        if t.startswith("</g>"):
            depth -= 1
            if depth == 0:
                break
        elif t.startswith("<g") and not t.endswith("/>"):
            depth += 1
        kept.append(line)
    return "\n".join(kept)


_fb = render_svg(data(_sp, name="sp") + y(col.n) + ribbon * flow(col["from"], col.to)
                 + zone * flow(col["from"], col.to) + brush(col["from"], at="a"))
_pushed = _flow_dimmed(_fb)
assert _pushed.count(" C ") == 2 and _pushed.count('fill-opacity="1.000"') == 1, _pushed
assert _fb.count("data-gog-slot=") == 4, "one outline per slot for the page"
# Inline rather than through `_refusal`: an `except ... as _refusal` above
# deletes that name for the rest of the file, until it is defined again below.
try:
    render_svg(data(_sp, name="sp") + y(col.n) + ribbon * flow(col["from"], col.to)
               + brush(col.n, at=(1, 2)))
except GogError as _e:
    assert "`n` measures" in str(_e), str(_e)
else:
    raise AssertionError("FAIL: a brush on a flow's weight was accepted")
ok("a brush on a flow's stage selects whole bands and its own slots")

# Two columns that name one set of places share one axis: flat it is the arc
# diagram, four arches of two curves each, and in `polar()` the chord diagram,
# each band curving through the center twice. A brush on the flow's own `name`
# keeps what a place sends and what it receives: only the band from b to c steps
# back.
_tp = {"from": ["a", "a", "b", "c"], "to": ["b", "c", "c", "a"], "n": [3.0, 2.0, 4.0, 1.0]}
_shared = (data(_tp, name="tp") + y(col.n)
           + ribbon * flow(col["from"], col.to, same_places=True)
           + zone * flow(col["from"], col.to, same_places=True))
assert render_svg(_shared).count(" C ") == 8, "a shared flow draws four arches"
_chord = render_svg(_shared + polar())
_disc = re.search(r'<circle cx="([0-9.]+)" cy="([0-9.]+)"', _chord)
assert _chord.count(f"Q {_disc.group(1)} {_disc.group(2)} ") == 8, "every chord crosses the center"
assert _flow_dimmed(render_svg(_shared + brush(col.name, at="a"))).count(" C ") == 2, \
    "brush(name) keeps both ends of a place"
# Each slot holds what its place sends and then what it receives, the second
# part shaded and no line between them. The panel has no frame, since neither
# axis carries numbers, until the theme asks for one.
_flat = render_svg(_shared)
assert _flat.count('fill="black" fill-opacity="0.100"') == 3, "each second part is shaded"
_frame_line = '<g stroke="#5a5a64" stroke-width="1.5" fill="none">'
assert _frame_line not in _flat, "a shared flow draws no frame by default"
assert _frame_line in render_svg(_shared + theme(frame="axes")), "the theme's frame is drawn"
refuses("flow(same_places=) that is not true or false",
        lambda: flow(col["from"], col.to, same_places="yes"))
_flow_says(lambda: flow(col["from"], col.to, shared=True), "calls this setting `same_places`")
_flow_says(lambda: flow(col["from"], col.to, sharde=True), "Got: `sharde`")
ok("a shared flow draws the arc diagram flat and the chord diagram in polar")

# Its names stay beside the places they name, and it draws no axis, so what
# would move a name or name an axis is refused, where it was accepted and ignored
# (2026-12-22). `style(angle=)` turns the names, round the ring too.
_shared_names = _shared + text * flow(col["from"], col.to, same_places=True) + label(col.name)
_flow_says(lambda: render_svg(_shared_names + style(nudge="up")), "beyond the place it names")
_flow_says(lambda: render_svg(_shared + x_label("Trips")), "Drop `x_label()`")
_flow_says(lambda: render_svg(data(_tp, name="tp") + y(col.n, tick_count=3)
                              + ribbon * flow(col["from"], col.to, same_places=True)),
           "Drop `tick_count`")
assert render_svg(_shared_names + style(angle=0) + polar()) != render_svg(_shared_names + polar()), \
    "style(angle=0) writes a chord diagram's names level"
ok("a flow with no axis refuses an axis's settings, and its names turn but do not move")

# A list of links whose places stand in layers is the Sankey diagram: six links
# are six bands, seven places seven thin slots; a brush on `name` keeps the
# place's own links; links that form a cycle are refused.
_links = {"source": ["Salary", "Side", "Income", "Income", "Housing", "Housing"],
          "target": ["Income", "Income", "Taxes", "Housing", "Rent", "Repairs"],
          "amount": [30.0, 10.0, 15.0, 25.0, 20.0, 5.0]}
_sankey = (data(_links, name="links") + y(col.amount)
           + ribbon * flow(col.source, col.target, layered=True)
           + zone * flow(col.source, col.target, layered=True))
_drawn = render_svg(_sankey)
assert _drawn.count(" C ") == 12, "a layered flow draws six bands"
assert _drawn.count('width="14.00"') == 7, "and seven thin slots"
assert _flow_dimmed(render_svg(_sankey + brush(col.name, at="Income"))).count(" C ") == 4, \
    "brush(name) keeps the place's own links"
_ring = {"source": ["A", "B"], "target": ["B", "A"], "amount": [1.0, 2.0]}
try:
    render_svg(data(_ring, name="ring") + y(col.amount)
               + ribbon * flow(col.source, col.target, layered=True))
    raise AssertionError("FAIL: a layered flow whose links form a cycle was accepted")
except GogError as _cycle:
    assert "form a cycle" in str(_cycle), str(_cycle)
refuses("flow(layered=) that is not true or false",
        lambda: flow(col.source, col.target, layered="yes"))
_both = (data(_links, name="links") + y(col.amount)
         + ribbon * flow(col.source, col.target, layered=True, same_places=True)
         + zone * flow(col.source, col.target, same_places=True, layered=True))
assert render_svg(_both) == _drawn, "same_places=True beside layered=True draws the same Sankey"
_turned = render_svg(data(_links, name="links") + x(col.amount)
                     + ribbon * flow(col.source, col.target, layered=True)
                     + zone * flow(col.source, col.target, layered=True)
                     + text * flow(col.source, col.target, layered=True) + label(col.name)
                     + style(angle=90))
assert "rotate(-90.00" in _turned, "style(angle=90) turns a layered flow's names"
ok("a layered flow draws the Sankey diagram")

_cat = render_svg(data(_brush_df, name="bt") + point + x(col.v) + y(col.w)
                  + brush(col.kind, at="b"))
assert _DIM in _cat, "brush() on a column of categories selected no slots"
ok("brush() on a category column selects slots")

# A brush takes one column by position, and `at` by name (ruled 2026-12-11). A
# second column is refused with the sentence that works, the same words in all
# four bindings; before, Python said "got multiple values for argument 'at'".
for _what, _thunk, _says in [
    ("a second column beside at", lambda: brush(col.gdp, col.life, at=(1, 2)),
     "Write a second brush for it: `brush(col.gdp, at=…) + brush(col.life, at=…)`"),
    ("a second column alone", lambda: brush(col.gdp, col.life),
     "takes one column, and was also given `col.life`"),
    ("at by position", lambda: brush(col.gdp, (1, 2)),
     "`at` is written by name: `brush(col.gdp, at=…)`"),
]:
    try:
        _thunk()
        raise AssertionError(f"FAIL: brush() given {_what} was accepted")
    except GogError as error:
        assert _says in str(error), str(error)
assert brush(col.gdp, at=(1, 2)).fields["at"] == [1.0, 2.0]
assert str(_inspect.signature(brush)) == "(field=None, *, at=None)"
ok("brush() takes one column, and at by name, and help() says so")

try:
    render_svg(data(_brush_df, name="bt") + line + x(col.v) + y(col.w)
               + brush(col.v, at=(2.0, 4.0)))
    raise AssertionError("a brushed line should refuse")
except Exception as _e:
    _t = str(_e)
    # Every layer that draws one row per shape is named, an `interval` under
    # `bounds` with its transform, and `group()` is not: a grouped line is refused
    # the same way, so the advice could not be followed.
    assert "one shape through many rows" in _t \
        and "`point`, `bar`, `text`, `rule`, `zone`, `interval * bounds` and `ribbon * flow`" in _t \
        and "group()" not in _t, _t
try:
    render_svg(data(_brush_df, name="bt") + area + x(col.v) + y(col.w)
               + brush(col.v, at=(2.0, 4.0)))
    raise AssertionError("a brushed area should refuse")
except GogError as _e:
    assert str(_e).startswith("gog: an `area` draws"), str(_e)
ok("refused — a line has no single row to select")

refuses("`at` is two numbers or a set of names",
        lambda: brush(col.v, at=(1, 2, 3)))



_con.close()

# --- a composed page of cubes carries the engine ------------------------------
#
# A `Arrangement` writes its list as `cells`, and this check read only `plots`, so it
# answered False for every composition of 3-D plots and shipped no engine. The
# page drew perfectly and would not turn, which is the failure that hides: a
# picture with a gesture missing still looks like a picture. Julia had the same
# gap; R read both spellings and JavaScript reads both, which is what made two
# bindings look right while two were not.
from gog import render as _R
_c = {"a": [1.0, 2.0], "b": [1.0, 2.0], "c": [1.0, 2.0]}
_cube = lambda n: data(_c, n) + point + x(col.a) + y(col.b) + z(col.c) + space()
_page = _cube("t") | _cube("u")
assert _R._needs_engine({"arrange": _page.arrange, "cells": _page.cells}), \
    "a page holding a cube has an angle to drag"
assert _R._needs_engine(_page.cells[0]), "and so does the cube on its own"
assert not _R._needs_engine({"arrange": "beside", "cells": [{"layers": []}]}), \
    "a page of flat plots still pays nothing"
ok("a composed page of cubes carries the engine")

# The globe carries the engine for the cube's own reason: an angle worth
# dragging. Its gate missed this on the day the space shipped.
_globe_page = (data(_c, "t") + point + x(col.a) + y(col.b) + globe()) | (
    data(_c, "u") + point + x(col.a) + y(col.b) + globe()
)
assert _R._needs_engine(_globe_page.cells[0]), \
    "a globe has an angle to drag, exactly as the cube does"
ok("a globe carries the engine")

# --- the interactive block must reach the browser intact ---------------------
#
# Two defects lived here and neither was reachable by comparing SVG, because both
# bypass `gog-cli` entirely: the static picture is the CLI's and is perfect,
# while the *browser* gets a separate payload that nothing checked.
#
# (1) The data was never converted. `_wire()` returns raw frames; `render_svg`
#     passes them through `to_wire` and this block did not, so the engine read
#     each column *name* where a type group belongs and refused every column.
#     3-D, `brush` and `play` were broken for every Python user.
# (2) The module was imported from a `data:` URL, which a content-security policy
#     refuses — silently, since a blocked module import throws nothing.
from gog import render as _R
_t = {"gdp": [1000.0, 20000.0, 40000.0], "life": [50.0, 70.0, 80.0]}
_p = (data(_t, "t") + point + x(col.gdp) + y(col.life)
      + brush(col.gdp, at=[2000, 30000]))
_block = _R.svg_block(render_svg(_p), _p)

# No browser engine is the normal state in CI, and there is nothing to assert
# about an engine that was never built. The finder is asked, not the block: a
# copy without the engine still writes the view's script, so a script proves
# nothing about the engine.
if _R._find_wasm_assets() is None:
    print("SKIP: browser engine not built, so the interactive block cannot be checked")
else:
    assert "data:text/javascript" not in _block
    assert "data:application/wasm" not in _block
    assert 'from "./view.js"' not in _block
    assert "function mountView" in _block
    assert '{ base64: "' in _block  # the engine travels as text, decoded once a page
    ok("the interactive block names no URL a policy can refuse")

    _sent = json.loads(re.search(r'mount\("[^"]+", (\{.*?\}), \{ wasm:',
                                 _block, re.S).group(1))["data"]
    _spec, _frames = _p._wire()
    assert _sent == {n: _R.to_wire(f, n) for n, f in _frames.items()}
    ok("the browser gets the same wire tables the engine does")

# --- the buttons do not wait for the engine ----------------------------------
# A copy with `view.js` and no browser engine wrote no block at all, because the
# block asked for the engine first, so every plot lost its zoom, fit, grab and
# save buttons, flat plots included. Now each plot gets the view alone, and a
# plot that needs the engine stays still beside its buttons. The engine's finder
# is stood in for, since this checkout may well have one built.
_t = {"a": [1.0, 2.0, 3.0], "b": [2.0, 1.0, 3.0], "c": [3.0, 2.0, 1.0]}
_flat = data(_t, "t") + point + x(col.a) + y(col.b)
_saved = _R._find_wasm_assets
_R._find_wasm_assets = lambda: None
try:
    for _q in (_flat, _flat + brush(col.a, at=[1, 2]), _flat + z(col.c)):
        _block = _R._interactive_block(_q, "gog-noengine")
        assert 'mountView("gog-noengine");' in _block, _block[:200]
        assert "function mountView" in _block
        # No engine, so nothing is mounted on it and no table is carried for it.
        assert 'mount("gog-noengine", ' not in _block
        assert 'base64: "' not in _block
finally:
    _R._find_wasm_assets = _saved
ok("with no browser engine, every plot keeps its view buttons")

# --- a plain plot names the row under the pointer ----------------------------
# A plot whose marks are its rows carries its table into the page and names the
# row the pointer is on, with no engine and no `brush()`. The engine says which
# plots those are, in the drawing: a frame marked `data-gog-place="row"`, written
# only when the page block asks for it, so a saved file stays the same bytes.
# Only the columns the sentence names travel, and a table over 20,000 rows does
# not travel at all.
_t = {"a": [1.0, 2.0, 3.0], "b": [2.0, 1.0, 3.0], "email": ["x@y", "z@w", "q@r"]}
_p = data(_t, "t") + point + x(col.a) + y(col.b)
_block = _R.html_of(_p)
assert 'mountReadout("gog-' in _block, _block[-400:]
assert 'data-gog-select="none"' in _block
assert "x@y" not in _block
assert 'base64: "' not in _block
# The file written to disk has no frame: the pointer is the page's request.
assert "data-gog-panel" not in render_svg(_p)
# Where a mark is not a row, nothing is carried: a count, a polar plot, a line.
for _q in (
    data(_t, "t") + bar * bin + x(col.a),
    data(_t, "t") + point + x(col.a) + y(col.b) + polar,
    data(_t, "t") + line + x(col.a) + y(col.b),
):
    assert 'mountReadout("gog-' not in _R.html_of(_q)


def _rows(n):
    ns = builtins.range(1, n + 1)
    return data({"a": [float(i) for i in ns], "b": [float(i % 7) for i in ns]}, "t") + \
        point + x(col.a) + y(col.b)


# The limit is the engine's, counted on the table.
assert 'mountReadout("gog-' in _R.html_of(_rows(20000))
assert 'mountReadout("gog-' not in _R.html_of(_rows(20001))
ok("a plain plot names the row under the pointer, and carries only what it names")

# --- a moved mark names the row under the pointer ---------------------------
# (ruled 2026-12-14) A mark `jitter`, `dodge`, `stack` or `repel` moved stands
# where only the engine knows, so a page drawing writes where each one went and
# marks the frame `moved`, and the block carries the table as it does for marks
# at their values. `card()` is accepted there, and a saved file stays the same
# bytes, with no frame and no place.
_mt = {"g": ["a", "a", "b", "b"], "s": ["p", "q", "p", "q"], "v": [1.0, 2.0, 3.0, 4.0],
       "u": [4.0, 1.0, 3.0, 2.0], "name": ["wren", "xena", "yuri", "zane"]}
for _q in (
    data(_mt, "t") + point * jitter + x(col.g) + y(col.v),
    data(_mt, "t") + point * dodge + x(col.g) + y(col.v),
    data(_mt, "t") + bar * stack + x(col.g) + y(col.v) + color(col.s),
    data(_mt, "t") + bar * dodge + x(col.g) + y(col.v) + color(col.s),
    data(_mt, "t") + text * repel + x(col.u) + y(col.v) + label(col.name),
):
    _block = _R.html_of(_q + card(col.name))
    assert 'mountReadout("gog-' in _block, _block[-400:]
    assert 'data-gog-place="moved"' in _block and "data-gog-at=" in _block
    assert '"xena"' in _block
    assert "data-gog-" not in render_svg(_q)
ok("a moved mark names the row under the pointer, and a saved file is unchanged")

# --- each cell of a page names itself on its frames --------------------------
# (ruled 2026-12-14) Two cells that place the same two columns left the page no
# way to tell which plot drew a panel, so a pointer in the second named the first
# cell's rows. A page drawing numbers each panel's cell, in the order the cells
# are written; a saved file stays the same bytes.
_ct = {"a": [1.0, 5.0, 9.0], "b": [1.0, 5.0, 9.0], "name": ["ann", "bob", "cy"]}
_cu = {"a": [1.0, 9.0], "b": [1.0, 9.0], "name": ["dee", "eve"]}
_cpage = ((data(_ct, "t") + point + x(col.a) + y(col.b) + card(col.name))
          | (data(_cu, "u") + point + x(col.a) + y(col.b) + card(col.name)))
_cblock = _R.html_of(_cpage)
assert re.findall(r'data-gog-cell="\d+"', _cblock) == ['data-gog-cell="0"', 'data-gog-cell="1"'], \
    re.findall(r'data-gog-cell="\d+"', _cblock)
assert '"eve"' in _cblock
assert "data-gog-cell" not in render_svg(_cpage)
ok("each cell of a page names itself on its frames, and a saved file is unchanged")

# --- card(): more columns on the card, and nothing drawn ---------------------
# (ruled 2026-12-04) The columns `card()` names travel to the page after the bound
# ones, and a still picture is the same bytes. The request is parsed rather than
# searched: a plain plot sends no `card` key, so an engine that predates the word
# still reads it. Naming a card carries a table past the row limit, as `brush`
# does, and what can never appear is refused.
import json as _json, tempfile as _tf2, os as _os2
_ct2 = {"a": [1.0, 2.0, 3.0], "b": [2.0, 1.0, 3.0], "email": ["x@y", "z@w", "q@r"],
        "name": ["one", None, "three"]}
_plain = data(_ct2, "t") + point + x(col.a) + y(col.b)
_carded = _plain + card(col.name)
assert render_svg(_carded) == render_svg(_plain), "a still picture is unchanged"
_block = _R.html_of(_carded)
assert 'mountReadout("gog-' in _block
assert '"three"' in _block and "x@y" not in _block
with _tf2.TemporaryDirectory() as _d:
    _f = _os2.path.join(_d, "plot.json")
    save_json(_carded + card(col.email), _f)
    assert _json.load(open(_f))["spec"]["card"] == ["name", "email"]
    save_json(_plain, _f)
    assert "card" not in _json.load(open(_f))["spec"]
_k = builtins.range(1, 20002)
_over = data({"a": [float(i) for i in _k], "b": [float(i % 7) for i in _k],
              "k": [float(i) for i in _k]}, "t") + point + x(col.a) + y(col.b)
assert 'mountReadout("gog-' in _R.html_of(_over + card(col.k)), "a card carries the table"
for _thunk in (lambda: card(), lambda: card("name"), lambda: card(col.name, at=1),
               lambda: render_svg(data(_ct2, "t") + line + x(col.a) + y(col.b) + card(col.name)),
               lambda: render_svg(_plain + card(col.nam))):
    try:
        _thunk()
    except GogError:
        continue
    raise AssertionError("`card` should have been refused")
# A plot drawn by rules alone has one position, and the page finds a row by
# two, so it shows no card (ruled 2026-12-08); a layer with both is the way out.
try:
    render_svg(data(_ct2, "t") + rule + x(col.a) + card(col.name))
    raise AssertionError("card on a plot drawn by rules alone should be refused")
except GogError as _e:
    assert "a `rule` has one position" in str(_e), str(_e)
render_svg(data(_ct2, "t") + rule + x(col.a) + point + x(col.a) + y(col.b) + card(col.name))
ok("card() adds columns to the card and draws nothing; a card no page shows is refused")

# --- the engine beside the package is the package's own ----------------------
# Eight files agreeing on a version number says nothing about the binary that
# draws. They are separate artifacts and they went out of step exactly once it
# mattered: a source tarball carried an engine a whole release behind its own
# manifest, and nothing in this repository could see it. Not the version guard,
# which reads files; not the parity harness, which drew all 740 sentences of the
# manual through both engines and found them identical, because two builds a
# patch apart agree on every sentence that did not change between them.
#
# Bytes cannot answer it either. An engine compiled inside an installed package
# hashes differently from the same sources built in a checkout, because the
# build path travels in the binary. Asking is the only question with an answer.
#
# `stdin` must be closed. An engine older than the flag does not reject
# `--version`; it ignores the argument and blocks reading stdin forever, since
# stdin is how a plot arrives. The obvious spelling of this check hangs on
# exactly the engine it exists to catch.
from gog import __version__ as _declared

_engine = _R.find_gog_cli()
_reported = subprocess.run(
    [_engine, "--version"], capture_output=True, text=True,
    stdin=subprocess.DEVNULL, timeout=30,
).stdout.strip()
assert re.match(r"^\d+\.\d+\.\d+", _reported), (
    f"the engine at {_engine} cannot say which version it is; it answered "
    f"{_reported!r}. An engine without `--version` predates this check, so it "
    f"is older than the package beside it. Rebuild: cargo build --release -p gog-cli"
)
assert _reported == _declared, (
    f"the package says {_declared} and its engine says {_reported}. "
    f"Engine: {_engine}. A plot drawn now is drawn by the wrong release."
)
ok(f"the engine reports {_reported}, the same as the package")

# --- the air beside a bar, and the space between a page's plots --------------
# `style(gap=)` is the share of a bar's or a box's own place left empty: a dodged
# bar's place is its share of the group, so at 0 they fill it and touch.
# `theme(gap=)` is a page's, in pixels, and one plot refuses it.
_gd = {"g": ["A", "A", "B", "B"], "c": ["p", "q", "p", "q"], "v": [1.0, 2.0, 3.0, 4.0]}


def _bar_widths(svg: str) -> list:
    return [float(w) for line in svg.splitlines() if "<rect x=" in line and "fill-opacity" in line
            for w in re.findall(r' width="([0-9.]+)"', line)]


def _gap_refusal(thunk) -> str:
    try:
        thunk()
    except GogError as error:
        return str(error)
    raise AssertionError("FAIL: accepted, and should have been refused")


_dodged = _bar_widths(render_svg(data(_gd, name="gd") + bar * dodge + x(col.g) + y(col.v)
                                 + color(col.c)))[0]
_touching = _bar_widths(render_svg(data(_gd, name="gd") + bar * dodge + x(col.g) + y(col.v)
                                   + color(col.c) + style(gap=0)))[0]
assert abs(_touching - _dodged / 0.8) < 0.02, (_touching, _dodged)
assert "outside 0 to 1" in _gap_refusal(
    lambda: render_svg(data(_gd, name="gd") + bar + x(col.g) + y(col.v) + style(gap=1)))
assert "takes no width from its slot" in _gap_refusal(
    lambda: render_svg(data(_gd, name="gd") + interval * range + x(col.g) + y(col.v)
                       + style(gap=0.2)))
_gp = data(_gd, name="gd") + point + x(col.g) + y(col.v)
# The second plot starts 4px after the first ends. Not at a fixed place: the page
# sizes its cells so the panels match, so the first, which draws the shared y
# axis, is the wider of the two.
_cells = re.findall(r'<svg x="([\d.]+)" y="[\d.]+" xmlns="[^"]+" width="([\d.]+)"',
                    render_svg((_gp | _gp) + theme(gap=4)))
assert len(_cells) == 2 and abs(
    float(_cells[1][0]) - float(_cells[0][0]) - float(_cells[0][1]) - 4) < 0.01, _cells
assert "the space between the plots of an arrangement" in _gap_refusal(
    lambda: render_svg(_gp + theme(gap=4)))
ok("a gap is the air beside a bar, and the space between a page's plots")

# --- a table named twice reaches the engine once ------------------------------
# A second mark on a second table repeats `data()` before it, which is the scope
# rule. R's binding sent the whole table once per repeat; every binding is held
# to sending it once.
_actuals = {"month": [1.0, 2.0, 3.0], "sales": [10.0, 12.0, 13.0]}
_forecast = {"month": [3.0, 4.0], "sales": [13.0, 15.0]}
_twice = (data(_actuals, name="actuals") + line + x(col.month) + y(col.sales)
          + data(_forecast, name="forecast") + point + x(col.month) + y(col.sales)
          + data(_forecast, name="forecast") + line)
_request = _R._payload(_twice)
assert _request.count('"forecast":') == 1, _request.count('"forecast":')
ok("a table named twice reaches the engine once")

# --- a large table crosses with only the columns the plot reads ---------------
# At a million rows, most of a render was spent writing columns the plot never
# reads. From 50,000 values the binding asks the engine which columns its plots
# read (`gog-cli --columns`) and writes only those. A smaller request is sent
# whole, a table holding none of the named columns is sent whole (so a misspelled
# name is reported as before), and an engine with no answer gets every column.
_rows = 20_000   # 4 columns, 80,000 values
_wide = {"a": [float(i % 97) for i in builtins.range(_rows)],
         "b": [float(i % 89) for i in builtins.range(_rows)],
         "unused": [float(i) for i in builtins.range(_rows)], "note": ["p"] * _rows}
_tall = data(_wide, name="wide") + point + x(col.a) + y(col.b)
_sent = json.loads(_R._payload(_tall))["data"]["wide"]
assert sorted(_sent["floats"]) == ["a", "b"] and not _sent.get("strings"), list(_sent)
_whole = {"spec": json.loads(_R._payload(_tall))["spec"], "data": {"wide": _R.to_wire(_wide, "wide")}}
_drawn = subprocess.run([_R.find_gog_cli()], input=json.dumps(_whole), capture_output=True,
                        text=True, encoding="utf-8")
assert _drawn.returncode == 0 and render_svg(_tall) == _drawn.stdout, "trimming moved the picture"
_short = {name: values[:100] for name, values in _wide.items()}
_sent = json.loads(_R._payload(data(_short, name="short") + point + x(col.a) + y(col.b)))["data"]["short"]
assert sorted(_sent["floats"]) == ["a", "b", "unused"] and list(_sent["strings"]) == ["note"], _sent.keys()
_sent = json.loads(_R._payload(data(_wide, name="wide") + point + x(col.aa) + y(col.bb)))["data"]["wide"]
assert sorted(_sent["floats"]) == ["a", "b", "unused"], list(_sent["floats"])
_finder = _R.find_gog_cli
try:
    _R.find_gog_cli = lambda: sys.executable   # answers with nothing the binding can read
    _sent = json.loads(_R._payload(_tall))["data"]["wide"]
finally:
    _R.find_gog_cli = _finder
assert sorted(_sent["floats"]) == ["a", "b", "unused"], list(_sent["floats"])
ok("a large table crosses with only the columns the plot reads, and draws the same")

# --- a page of tables the binding had to name itself --------------------------
# Neither plot can read a name off the caller, so the binding invents `data` for
# both. That name is its own and means nothing to the author, so the second one
# gives way rather than colliding — the same rule a plot of two tables already
# follows. A name the author *wrote* still cannot be moved.
_left = {"x": [1.0, 2.0], "y": [3.0, 4.0]}
_right = {"x": [3.0, 4.0], "y": [5.0, 6.0]}
with contextlib.redirect_stderr(io.StringIO()):
    _bare = ((data(dict(_left)) + point + x(col.x) + y(col.y))
             | (data(dict(_right)) + point + x(col.x) + y(col.y)))
_named = ((data(_left, name="one") + point + x(col.x) + y(col.y))
          | (data(_right, name="two") + point + x(col.x) + y(col.y)))
assert len(_bare.frames) == 2, _bare.frames
# The picture is the test: a rename that pointed both cells at one table would
# draw too, and only this catches that.
assert render_svg(_bare) == render_svg(_named)
ok("a page of two anonymous tables draws what naming them would draw")

refuses("two different tables on one page under a name the author wrote",
        lambda: (data(_left, name="s") + point + x(col.x) + y(col.y))
        | (data(_right, name="s") + point + x(col.x) + y(col.y)))

# --- a refusal must cost nothing that was already on disk ---------------------
# Julia's `save()` opened the destination before it knew the render had
# succeeded, and opening for writing truncates, so a refused plot emptied
# whatever was there. `save()` is retired for `save_svg()`, whose own test holds
# it to drawing first; the retired name refuses, naming the call that replaces
# it with the reader's own path, and writes nothing either.
_savedir = tempfile.mkdtemp()
_savepath = os.path.join(_savedir, "plot.svg")
_good = data(_left, name="one") + point + x(col.x) + y(col.y)
save_svg(_good, _savepath)
with open(_savepath, encoding="utf-8") as _h:
    _before = _h.read()
assert _before, "save_svg() wrote nothing"
try:
    _good.save(_savepath)
    raise AssertionError("FAIL: the retired save() wrote a file")
except GogError as _retired:
    assert f'`save()` is retired: `save_svg(p, "{_savepath}")`' in str(_retired), _retired
with open(_savepath, encoding="utf-8") as _h:
    assert _h.read() == _before, "the retired save() changed the file already there"
ok("the retired save() refuses toward save_svg() and leaves an existing file alone")

# --- a refusal in a notebook cell reads as the message, not as a crash --------
# Raised into a display host, a refusal arrives as frames through this package
# and IPython's internals, none of which is anywhere the author can act. The
# display hook shows the message instead; `render_svg` still raises, so every
# check that reads an exit code is unaffected.
_frame = {"gdp": [1.0, 2.0], "life": [3.0, 4.0]}
_refused = data(_frame, name="f") + point + x(col.gdp) + y(col.life) + palette("okabe")
_drawn = data(_frame, name="f") + point + x(col.gdp) + y(col.life)

_shown = _refused._repr_html_()
assert "palette()" in _shown, "the refusal message did not reach the cell"
assert "<div" not in _shown, "a refusal displayed as a plot"
# The message contains `color(<column>)`, so an unescaped `<` would be eaten as
# a tag and the reader would lose the half of the sentence naming the fix.
assert "&lt;column&gt;" in _shown, "the message reached the cell unescaped"
ok("a refused plot shows its message in a cell")

assert _drawn._repr_html_().lstrip().startswith("<div"), "a good plot stopped drawing"
try:
    render_svg(_refused)
    raise AssertionError("FAIL: render_svg() stopped raising on a refusal")
except GogError:
    pass
ok("drawing still draws and render_svg() still raises")

# ---------------------------------------------------------------------------
# range() — the band's two ends, as quantile probabilities
# ---------------------------------------------------------------------------

_band_table = {"g": ["a"] * 10, "v": [float(i) for i in builtins.range(1, 11)]}
_band = render_svg(
    data(_band_table, name="b") + interval * range(0.25, 0.75) + x(col.g) + y(col.v)
)
_whole = render_svg(data(_band_table, name="b") + interval * range + x(col.g) + y(col.v))
assert _band != _whole, "range(0.25, 0.75) drew what bare `range` draws"
# 1..10 by type 7: Q1 = 3.25 and Q3 = 7.75, the numbers `quantile()` returns.
assert ">4</text>" in _band and ">10</text>" not in _band, (
    "the interquartile band should span 3.25..7.75, not the extremes"
)
assert ">10</text>" in _whole, "bare `range` should still reach the maximum"
ok("range() takes a quantile band, bare stays the extremes")

refuses("a band end above 1", lambda: range(0.5, 1.5))
refuses("a band end below 0", lambda: range(-0.1))
refuses("a band end that is not a number", lambda: range("a"))
refuses(
    "a band that runs downward",
    lambda: render_svg(
        data(_band_table, name="b") + interval * range(0.75, 0.25) + x(col.g) + y(col.v)
    ),
)

# ---------------------------------------------------------------------------
# deviation and quantile — the family's two newest members
# ---------------------------------------------------------------------------

_spread = {"g": ["a"] * 8, "v": [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0]}
_one_sd = render_svg(data(_spread, name="s") + interval * deviation + x(col.g) + y(col.v))
_two_sd = render_svg(data(_spread, name="s") + interval * deviation(2) + x(col.g) + y(col.v))
assert _one_sd != _two_sd, "deviation(2) drew what bare `deviation` draws"
assert _one_sd != render_svg(
    data(_spread, name="s") + interval * confidence + x(col.g) + y(col.v)
), "a spread band drew the mean's confidence interval"
refuses("a deviation of zero", lambda: deviation(0))
ok("deviation() bands the spread, and is not confidence()")

# standard_error is deviation divided by the square root of the group's size. On a
# group of four, two standard errors are one standard deviation exactly, so the two
# sentences draw the same picture: a measured value, not just a different one.
# The strokes and dots are compared, since the accessible name names each transform.
_four = {"g": ["a"] * 4, "v": [2.0, 4.0, 4.0, 7.0]}
_drawn = lambda svg: re.findall(r"<(?:line|circle) [^>]*>", svg)
_se2 = render_svg(data(_four, name="f") + interval * standard_error(2) + x(col.g) + y(col.v))
assert _drawn(_se2) == _drawn(
    render_svg(data(_four, name="f") + interval * deviation + x(col.g) + y(col.v))
), "two standard errors of four rows should be one standard deviation"
_se1 = render_svg(data(_four, name="f") + interval * standard_error + x(col.g) + y(col.v))
assert _se1 != _se2, "standard_error(2) drew what bare `standard_error` draws"
assert _se1 != render_svg(
    data(_four, name="f") + interval * confidence + x(col.g) + y(col.v)
), "a standard-error band drew the mean's confidence interval"
refuses("a standard error of zero", lambda: standard_error(0))
ok("standard_error() is the spread over the square root of n")

# A whisker looks the same for every statistic, so a plot with no caption says
# which one it draws, and its accessible name ends with the same words. A written
# caption replaces them; `caption(False)` leaves the picture without one but the
# name still says it. `False` goes out as an empty caption.
_said = "Mean ± 2 standard errors"
_caption_of = lambda svg: re.findall(r'text-anchor="start">([^<]*)<', svg)
_se = data(_four, name="f") + interval * standard_error(2) + x(col.g) + y(col.v)
assert _caption_of(render_svg(_se)) == [_said], _caption_of(render_svg(_se))
_off = render_svg(_se + caption(False))
assert _caption_of(_off) == [], "caption(False) still draws a caption"
assert re.search(r'aria-label="[^"]*\. ' + re.escape(_said) + '"', _off), \
    "the accessible name says the statistic under caption(False)"
assert _caption_of(render_svg(_se + caption("Source: a lab"))) == ["Source: a lab"], \
    "a written caption replaces the one gog writes"
assert (data(_four, name="f") + interval * range + x(col.g) + y(col.v)
        + caption(False)).spec["caption"] == "", "caption(False) goes out as an empty caption"
try:
    caption(True)
    raise AssertionError("FAIL: caption(True) was accepted")
except GogError as _e:
    assert "or `False` for no caption" in str(_e), str(_e)
ok("a plot with no caption names the interval it draws; caption(False) leaves it off")

# A rule marks a statistic (2026-12-21): beside a category, a short line at each
# group's mean across its slot; with one number alone, one line across the
# panel. Placed by the category alone, the mean has no number and is refused
# toward the sentence that names one.
_trial = {"dose": ["low", "low", "low", "high", "high", "high"],
          "growth": [4.2, 5.0, 4.6, 7.1, 6.5, 6.9]}
def _strokes(svg):
    return re.findall(r'<line [^>]*stroke-linecap="round"[^>]*>', svg)
assert len(_strokes(render_svg(data(_trial) + x(col.dose) + y(col.growth) + point
                               + rule * mean))) == 2, "rule * mean: one line per dose"
assert len(_strokes(render_svg(data(_trial) + x(col.dose) + point + y(col.growth)
                               + rule * mean + y(col.growth)))) == 1, "one line across the panel"
try:
    render_svg(data(_trial) + y(col.growth) + point + x(col.dose) + rule * mean + x(col.dose))
    raise AssertionError("FAIL: a mean placed by a category alone was drawn")
except GogError as _e:
    assert "rule * mean + x(col.dose) + y(col.growth)" in str(_e) \
        or "rule * mean + x(dose) + y(growth)" in str(_e), str(_e)
try:
    render_svg(data(_trial) + x(col.dose) + y(col.growth) + rule * bin)
    raise AssertionError("FAIL: rule * bin was drawn")
except GogError as _e:
    assert "`mean`, `median`, `sum`" in str(_e), str(_e)
ok("a rule marks each group's mean, or one mean across the panel")

# Atoms joined with no table make a block. It draws exactly what the same atoms
# written out draw, a palette at its head is the plot's wherever it is joined, and
# a channel or `style()` before its first mark is refused.
flowers = {"species": ["setosa"] * 3 + ["versicolor"] * 3 + ["virginica"] * 3,
           "petal_length": [1.4, 1.3, 1.5, 4.7, 4.5, 4.9, 6.0, 5.1, 5.9]}
house = theme("bw") + palette("okabe") + caption("Mean and 95% confidence interval.")
def block_base():
    return (data(flowers, name="flowers") + bar * mean + interval * confidence
            + x(col.species) + y(col.petal_length) + color(col.species))
assert render_svg(block_base() + house) == render_svg(
    block_base() + theme("bw") + palette("okabe") + caption("Mean and 95% confidence interval.")
), "a block draws what its atoms written out draw"
assert render_svg(block_base() + (palette("okabe") + theme("bw"))) == render_svg(
    data(flowers, name="flowers") + palette("okabe") + theme("bw") + bar * mean
    + interval * confidence + x(col.species) + y(col.petal_length) + color(col.species)
), "a palette at a block's head is the plot's"
dots = data(flowers, name="flowers") + point + x(col.species) + y(col.petal_length)
assert render_svg(dots + (point * mean + color(col.species) + style(size=4))) == render_svg(
    dots + point * mean + color(col.species) + style(size=4)
), "a block that starts with its mark binds its channels to that mark"
assert "block of 3 atoms" in repr(house)
refuses("a block that starts with a channel", lambda: color(col.species) + point)
refuses("a style before a block's first mark", lambda: theme("bw") + style(size=3))
refuses("a table in a block", lambda: theme("bw") + data(flowers))
refuses("drawing a block alone", lambda: render_svg(house))
# Parentheses around `point | facet(col.g)` make a block holding a facet, which the
# other three refuse too (2026-12-24). `/` groups before `+`, so the same atoms written
# with it are the sentence itself.
for _made in (lambda: point + facet(col.species), lambda: dots + (point | facet(col.species))):
    try:
        _made()
        raise AssertionError("FAIL: a block holding a facet was accepted")
    except GogError as e:
        assert "a facet splits a whole plot" in str(e), e
assert render_svg(dots + point / facet(col.species)) == render_svg((dots + point) / facet(col.species))
refuses("a block added to an arrangement", lambda: (dots | dots) + house)
ok("a block joins any plot and means the same in each")

# The whisker rule is one of two words, and the refusal naming them went
# untested in all four suites until 0.0.4 -- which is how this message shipped
# for several releases with R writing `--` where the other three wrote a dash.
# The bed compares the refusals it has a sentence for, and nobody had written
# this one, so a message nothing triggers was a message nothing checked.
refuses("a whisker rule that is neither word", lambda: box("middle"))
try:
    box("middle")
except Exception as _e:
    assert "is either" in str(_e), str(_e)
ok("box() names the two whisker rules it takes")

# `GOG_STRICT=0` does not reach a refusal raised while the atom is built, and the
# manual says so, so the claim is pinned here rather than left to reasoning. The
# switch trades a refusal for a picture; there is no picture on offer when the
# atom was never built, and downgrading could only invent a value gog was not
# given. What would break this is moving such a check into the engine, where the
# switch does reach it — which is exactly the refactor the ruling declines.
_before_strict = os.environ.get("GOG_STRICT")
os.environ["GOG_STRICT"] = "0"
try:
    for _probe, _what in ((lambda: box("middle"), 'box("middle")'),
                          (lambda: deviation(-1), "deviation(-1)"),
                          (lambda: color("red"), 'color("red")')):
        try:
            _probe()
        except GogError as _refusal:
            assert "gog:" in str(_refusal), str(_refusal)
        else:
            raise AssertionError(f"FAIL: GOG_STRICT=0 reached {_what}")
finally:
    if _before_strict is None:
        del os.environ["GOG_STRICT"]
    else:
        os.environ["GOG_STRICT"] = _before_strict
ok("GOG_STRICT=0 does not reach a refusal raised as the atom is built")

_q90 = render_svg(data(_spread, name="s") + bar * quantile(0.9) + x(col.g) + y(col.v))
assert _q90 != render_svg(
    data(_spread, name="s") + bar * median + x(col.g) + y(col.v)
), "quantile(0.9) drew the median"
refuses(
    "a bare quantile",
    lambda: render_svg(data(_spread, name="s") + bar * quantile + x(col.g) + y(col.v)),
)
refuses("a quantile above 1", lambda: quantile(1.5))
refuses("a quantile below 0", lambda: quantile(-0.1))
ok("quantile() needs its probability")

print(f"\nAll {passed} checks passed.")

# ---------------------------------------------------------------------------
# The globe: the sphere itself, viewed. The same marks as a map stand on the
# facing hemisphere; the far half is hidden behind the sphere.
# ---------------------------------------------------------------------------
_places = {"lon": [178.44, 139.69, -0.13], "lat": [-18.14, 35.69, 51.51]}
_gsvg = render_svg(
    data(_places) + point + x(col.lon) + y(col.lat) + globe(turn=178, tilt=-18)
)
assert "<circle" in _gsvg, "the globe drew no disk"
assert "<polyline" in _gsvg, "the globe drew no graticule"
assert "<text" not in _gsvg, "a globe grew an axis label"
ok("the globe draws its disk and graticule, and no axes")
refuses(
    "a bar on the globe with no measure",
    lambda: render_svg(data(_places) + bar + x(col.lon) + y(col.lat) + globe()),
)
refuses(
    "a tilt past the pole",
    lambda: render_svg(
        data(_places) + point + x(col.lon) + y(col.lat) + globe(tilt=100)
    ),
)
# With its measure named, the bar is the spike.
_spiky = dict(_places, v=[3.0, 9.0, 5.0])
_spike_svg = render_svg(
    data(_spiky) + bar + x(col.lon) + y(col.lat) + z(col.v)
    + globe(turn=178, tilt=-18)
)
assert "<line " in _spike_svg, "a spike drew no stroke"
ok("a bar with z is a spike on the globe")


# --- the grown *which one?* vocabularies -------------------------------------
# Python keeps its own copy of `pattern`'s values, so a vocabulary grown in the
# engine and not here fails silently. Each value is drawn rather than asserted
# against a second list.
_vocab = dict(a=[1.0, 2.0, 3.0], b=[4.0, 5.0, 6.0])
for _s in ("circle", "square", "triangle", "diamond", "cross", "star", "wye"):
    render_svg(data(_vocab) + point + x(col.a) + y(col.b) + style(shape=_s))
ok("Python draws all seven glyphs")
for _d in ("solid", "dashed", "dotted", "dotdash", "longdash"):
    render_svg(data(_vocab) + line + x(col.a) + y(col.b) + style(pattern=_d))
ok("Python draws all five stroke dashes")
for _f in ("solid", "hatch", "crosshatch", "stripes", "grid", "dots"):
    render_svg(data(_vocab) + bar + x(col.a) + y(col.b) + style(pattern=_f))
ok("Python draws all six fill textures")


# --- `theme(axis_label=)`: one convention for both axis names ----------------
_al = dict(a=[1.0, 2.0, 3.0], b=[4.0, 5.0, 6.0])
_base = data(_al) + point + x(col.a) + y(col.b) + x_label("A") + y_label("B")
assert "rotate(-90" in render_svg(_base), "the default should turn the y name"
assert "rotate(-90" not in render_svg(_base + theme(axis_label="end")), \
    "`end` should leave every name horizontal"
ok("Python places both axis names by one rule")
refuses("an axis_label placement that does not exist",
        lambda: theme(axis_label="sideways"))


# --- `theme(legend=)`: the side of the plot the keys sit on -------------------
_lg = dict(a=[1.0, 2.0, 3.0], b=[4.0, 5.0, 6.0], g=["p", "q", "r"])
_lbase = data(_lg) + point + x(col.a) + y(col.b) + color(col.g) + x_label("A")


def _y_of(svg: str, label: str) -> float:
    """Where a piece of text was written, read off the drawing."""
    tag = re.search(r"<text [^>]*>" + label + "</text>", svg).group(0)
    return float(re.search(r' y="([0-9.]+)"', tag).group(1))


_right, _bottom = render_svg(_lbase), render_svg(_lbase + theme(legend="bottom"))
assert _y_of(_right, "G") < _y_of(_right, "A"), "by default the legend sits beside the plot"
assert _y_of(_bottom, "G") > _y_of(_bottom, "A"), \
    "`theme(legend=\"bottom\")` should put the legend under the x axis's name"
ok("Python moves the legend to the side `theme(legend=)` names")
try:
    theme(legend=False)
    raise AssertionError("FAIL: theme(legend=False) was accepted")
except GogError as error:
    assert "`legend=False` on the channel" in str(error), str(error)
ok("theme(legend=False) points at the channel's own legend=False")
refuses("a legend side that is not one of four", lambda: theme(legend="none"))
refuses("a page's legend, which a page does not draw",
        lambda: (_lbase | _lbase) + theme(legend="bottom"))


# --- `color_label()` and its four siblings: the name written on a legend -------
# One word per channel that draws a legend, as `x_label()` names an axis. The same
# block runs in all four bindings.
_nl = dict(a=[1.0, 2.0, 3.0], b=[4.0, 5.0, 6.0], g=["p", "q", "p"])
_nbase = data(_nl) + point + x(col.a) + y(col.b) + color(col.g)
_named = render_svg(_nbase + color_label("Group"))
assert ">G</text>" in render_svg(_nbase) and ">G</text>" not in _named and ">Group</text>" in _named, \
    "color_label() should replace the column's name on the legend"
_bare = render_svg(_nbase + color_label(""))
assert ">G</text>" not in _bare and ">q</text>" in _bare, \
    'color_label("") should leave the name out and keep the keys'
for _word, _channel in ((size_label, size), (opacity_label, opacity)):
    assert ">Amount</text>" in render_svg(data(_nl) + point + x(col.a) + y(col.b)
                                          + _channel(col.a) + _word("Amount")), _word.__name__
_merged = render_svg(_nbase + shape(col.g) + shape_label("Kind"))
assert ">Kind</text>" in _merged and _merged.count('rx="4"') == 1, \
    "shape_label() should name the one legend color and shape share"
assert ">Kind</text>" in render_svg(data(_nl) + bar * count + x(col.g) + pattern(col.g)
                                     + pattern_label("Kind"))
assert "legend_labels" not in _nbase._wire()[0], "a plot that names no legend sends no key"
assert (_nbase + color_label("Group"))._wire()[0]["layers"][0]["legend_labels"] == {"color": "Group"}
ok('color_label() and its siblings name a legend, and "" leaves the name out')


def _refused_with(what: str, thunk, fragment: str) -> None:
    try:
        thunk()
    except GogError as error:
        assert fragment in str(error), f"{what}: {error}"
        ok(f"{what} refused")
        return
    raise AssertionError(f"FAIL: {what} was accepted, and should have been refused")


_refused_with("a name for a legend the plot does not draw",
              lambda: render_svg(data(_nl) + point + x(col.a) + y(col.b) + size_label("Big")),
              "`size_label(\"Big\")` names the size legend, and nothing in this plot is mapped to `size`")
_refused_with("a legend name beside legend=False",
              lambda: render_svg(data(_nl) + point + x(col.a) + y(col.b)
                                 + color(col.g, legend=False) + color_label("Group")),
              "with its `legend` set to false leaves that legend out, its name included")
_refused_with("two names for one legend",
              lambda: render_svg(_nbase + shape(col.g) + color_label("A") + shape_label("B")),
              "give that legend two names")
_refused_with("a legend name written twice",
              lambda: data(_nl) + color_label("A") + color_label("B") + point + x(col.a) + y(col.b) + color(col.g),
              "this plot already has the color legend label `A`")
_refused_with("a legend name written twice after one mark",
              lambda: _nbase + color_label("A") + color_label("B"),
              "this `point` already has the color legend label `A`, and a second `color_label()` after it")
_refused_with("a legend name that is not a string", lambda: opacity_label(3),
              "`opacity_label()` needs a string")


# --- two plots in one document may not share an id ---------------------------
import re as _re
_p1 = render_svg(data(dict(g=["a", "b", "c"], v=[1.0, 2.0, 3.0]))
                 + bar + x(col.g) + y(col.v) + style(pattern="hatch"))
_p2 = render_svg(data(dict(g=["a", "b", "c"], v=[3.0, 1.0, 2.0]))
                 + bar + x(col.g) + y(col.v) + style(pattern="hatch"))
_ids = lambda s: set(_re.findall(r'id="([^"]+)"', s))
assert _ids(_p1) and _ids(_p2), "both plots must mint ids to compare"
assert not (_ids(_p1) & _ids(_p2)), \
    f"two different plots share an id: {_ids(_p1) & _ids(_p2)}"
for _s in (_p1, _p2):
    assert set(_re.findall(r"url\(#([^)]+)\)", _s)) <= _ids(_s), \
        "a reference points outside its own plot"
ok("two plots in one document mint no id in common")


# --- accepted and dropped: each drew something other than it said -----------
# The same block runs in all four bindings, on the same table.
_strip = dict(g=["A"] * 4 + ["B"] * 4, k=["p", "q"] * 4,
              n=[3.0, 1.0, 4.0, 2.0, 3.0, 1.0, 4.0, 2.0],
              v=[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0])


def _refusal(thunk) -> str:
    try:
        thunk()
    except GogError as error:
        return str(error)
    raise AssertionError("FAIL: the sentence was accepted, and should have been refused")


for _what, _thunk, _fragment in [
    ("jitter past the edge of its slot",
     lambda: render_svg(data(_strip) + point * jitter(3) + x(col.g) + y(col.v)),
     "`jitter(2.5)`"),
    ("order() by a column of text",
     lambda: render_svg(data(_strip) + bar * sum + x(col.g) + y(col.v) + order(col.k)),
     "holds text"),
    ("a rule naming both positions",
     lambda: render_svg(data(_strip) + point + x(col.n) + y(col.v)
                        + rule + x(col.n) + y(col.v)),
     "`rule + x(n) + rule + y(v)`"),
    # In a cube `z` is a position like the other two: a rule takes one, and is
    # refused as the plane that one makes.
    ("a rule naming x and z, in a cube",
     lambda: render_svg(data(_strip) + rule + x(col.n) + z(col.v)),
     "`rule + x(n)` or `rule + z(v)`"),
    ("a rule placed by z alone",
     lambda: render_svg(data(_strip) + rule + z(col.v)),
     "`rule + z(v)` in a cube is a **plane**"),
    ("opacity on a point with no fill",
     lambda: render_svg(data(_strip) + point + x(col.n) + y(col.v)
                        + style(color="none", border_color="steelblue", opacity=0.3)),
     "#4682b44d"),
    # A zero-alpha hex is no fill either (ruled 2026-12-02), named as written.
    ("opacity on a point whose fill has a zero alpha",
     lambda: render_svg(data(_strip) + point + x(col.n) + y(col.v)
                        + style(color="#00000000", border_color="steelblue", opacity=0.3)),
     '`color = "#00000000"` paints nothing'),
    ("zone * bin over two categories",
     lambda: render_svg(data(_strip) + zone * bin + x(col.g) + y(col.k)),
     "are both categorical"),
]:
    _text = _refusal(_thunk)
    assert _fragment in _text, f"{_what}: wanted {_fragment!r} in {_text}"
    ok(f"{_what} refused")
render_svg(data(_strip) + point * jitter(2.5) + x(col.g) + y(col.v))
for _thunk in (lambda: render_svg(data(_strip) + path * mean + x(col.g) + y(col.v)),
               lambda: render_svg(data(_strip) + zone * bin + x(col.g) + y(col.k))):
    assert _refusal(_thunk).count("gog: `") == 1, "a mistake should be refused once"
ok("the refusals of 2026-09-23 refuse once, with direction")

_summed = render_svg(data(_strip) + zone * sum + x(col.g) + y(col.k) + color(col.v))
_shared = render_svg(data(_strip) + zone * sum * proportion + x(col.g) + y(col.k)
                     + color(col.v))
assert _summed != _shared, "`proportion` was dropped on a zone"
_lines = render_svg(data(_strip) + line * mean + x(col.n) + y(col.v)
                    + color(col.g) + group(col.k))
assert _lines.count("<polyline") == 4, "color and group should split a mean into four lines"
assert render_svg(data(_strip) + interval * range + x(col.g) + y(col.v) + pattern(col.k)) \
    == render_svg(data(_strip) + interval * range + x(col.g) + y(col.v) + pattern(col.k)
                  + group(col.k)), "`pattern` alone should split a statistic"
ok("a statistic splits by every channel, and a zone takes a share")


# --- a tally's axis names no column; a box's refusal is said once -------------
_text = _refusal(lambda: render_svg(data(_strip) + bar * count + x(col.g) + y(col.v)))
assert "names a column it never reads" in _text, _text
_text = _refusal(lambda: render_svg(data(_strip) + point * bin * stack + x(col.n) + y(col.g)))
assert "`color(g)`" in _text, _text
render_svg(data(_strip) + bar * count + x(col.g) + y(col.count))
assert _refusal(lambda: render_svg(data(_strip) + box * mean + x(col.g) + y(col.v))) \
    .count("gog: `") == 1, "`box * mean` should be refused once"
ok("a tally's axis names no column, and a box's refusal is said once")


# --- a tally's axis takes its measure's name or none ---------------------------
# Another transform's word, a new name and a misspelling are refused, and
# `y_label()` sets the label. A `bin` handed to a statistic makes no number, so
# the column it reads must exist.
_life = {"life": [40.0, 52.0, 55.0, 61.0, 64.0, 70.0, 71.0, 78.0]}
assert "`density` is the name of a transform" in _refusal(
    lambda: render_svg(data(_life, name="life") + bar * bin + x(col.life) + y(col.density)))
assert "Write `y(density)`" in _refusal(
    lambda: render_svg(data(_life, name="life") + line * density + x(col.life) + y(col.count)))
render_svg(data(_life, name="life") + bar * bin + x(col.life) + y(col.count))
render_svg(data(_life, name="life") + line * density + x(col.life) + y(col.density))
# Any other name is refused too, a title toward `y_label()` and a near miss as a
# misspelling; the label itself draws.
assert '`y_label("Countries")`' in _refusal(
    lambda: render_svg(data(_life, name="life") + bar * bin + x(col.life) + y(col.countries)))
assert "looks like a misspelling of `count`" in _refusal(
    lambda: render_svg(data(_life, name="life") + bar * bin + x(col.life) + y(col.cuont)))
render_svg(data(_life, name="life") + bar * bin + x(col.life) + y_label("Countries"))
assert "`y(lfe)` refers to a column that is not in the data" in _refusal(
    lambda: render_svg(data(_life, name="life") + bar * bin * mean + x(col.life) + y(col.lfe)))
assert "`mean` averages the column" in _refusal(
    lambda: render_svg(data(_life, name="life") + bar * bin * mean + x(col.life)))
# A column a transform writes may be left out, and a `text` layer's label over a
# flow is one: it takes the `name` the flow writes.
_tt = {"a": ["x", "x", "y"], "b": ["p", "q", "q"]}
assert render_svg(data(_tt, name="tt") + ribbon * flow(col.a, col.b) + text * flow(col.a, col.b)) \
    == render_svg(data(_tt, name="tt") + ribbon * flow(col.a, col.b) + text * flow(col.a, col.b)
                  + label(col.name)), "a text over a flow should be labeled by name"

ok("a tally's axis takes its measure's name or none, and a binned mean reads a column")


# --- each of these drew something other than the sentence said ------------------
# A count a log, calendar or map axis never read, a date on `z` in epoch seconds,
# a page coarsening its plots' ticks, two keys for one column, a transparent
# figure painted white, a name far from its axis, a dash an `edge` refused, a
# label the layout had nowhere to read from.
from datetime import timedelta as _timedelta  # noqa: E402


def _labels(svg: str) -> list:
    return re.findall(r">([^<>]*)</text>", svg)


_big = {"i": list(builtins.range(25)), "v": [10.0 ** k for k in builtins.range(25)]}
_lab = _labels(render_svg(data(_big) + point + x(col.i) + y(col.v, scale="log")))
# T to 100T, as a short label and the linear axis write it; the power past it.
assert "1T" in _lab and "10¹⁵" in _lab and not any(re.search("000[BT]", l) for l in _lab), _lab

_wide = {"gdp": [277.55, 2000.0, 12000.0, 49357.19], "life": [40.0, 55.0, 70.0, 82.0]}


def _logged(**kw):
    return _labels(render_svg(data(_wide, name="wide") + point
                              + x(col.gdp, scale="log", **kw) + y(col.life)))


assert "2K" not in _logged() and {"2K", "5K"} <= set(_logged(tick_count=12)), _logged(tick_count=12)
# A derived axis left with two ticks takes a finer step: 13 to 34 had only 20
# and 30, and now reads 15, 20, 25, 30, 35.
_two_ticks = _labels(render_svg(data({"v": [13.0, 34.0], "w": [1.0, 2.0]}, name="orders")
                                + point + x(col.w) + y(col.v)))
assert {"15", "25", "35"} <= set(_two_ticks), _two_ticks
_days = {"day": [date(2024, 3, 1) + _timedelta(days=i) for i in builtins.range(42)],
         "orders": [20.0, 22.0, 24.0, 26.0, 28.0, 30.0, 32.0] * 6}


def _dated(width=800, **kw):
    return builtins.sum(bool(re.match(r"(Feb|Mar|Apr) ", l)) for l in _labels(
        render_svg(data(_days, name="days") + line + x(col.day, **kw) + y(col.orders)
                   + theme(width=width))))


# Twenty asks the calendar for 22 dates: at 800 pixels they do not fit side by
# side, so one in every two is drawn; at 1600 all 22 are.
assert (_dated(), _dated(tick_count=3), _dated(tick_count=20),
        _dated(tick_count=20, width=1600)) == (6, 3, 11, 22), \
    (_dated(), _dated(tick_count=3), _dated(tick_count=20))
assert "Mar 4" in _labels(render_svg(data(_days, name="days") + point + x(col.orders)
                                     + y(col.orders) + z(col.day)))

_quakes = {"east": [165.0, 170.0, 175.0, 180.0, 185.0], "north": [-35.0, -30.0, -25.0, -20.0, -15.0]}


def _degrees(**kw):
    return builtins.sum(bool(re.search("\u00b0[NSEW]?$", l)) for l in _labels(render_svg(
        data(_quakes, name="quakes") + point + x(col.east, **kw) + y(col.north) + map())))


assert _degrees(tick_count=20) > _degrees() + 5, (_degrees(tick_count=20), _degrees())

_page = ((data(_wide, name="wide") + point + x(col.gdp, tick_count=3) + y(col.life))
         | (data(_wide, name="wide") + point + x(col.gdp, tick_count=12) + y(col.life)))
assert {"5K", "15K", "45K"} <= set(_labels(render_svg(_page))), "a page coarsened its ticks"

_kinds = {"x": [1.0, 2.0, 3.0], "y": [1.0, 2.0, 3.0], "kind": ["a", "b", "c"]}
_merged = render_svg(data(_kinds, name="kinds") + point + x(col.x) + y(col.y)
                     + color(col.kind) + shape(col.kind))
assert _labels(_merged).count("Kind") == 1, "color and shape on one column drew two keys"
assert "`shape(<column>)`" in _refusal(lambda: render_svg(
    data(_kinds, name="kinds") + point + x(col.x) + y(col.y) + color(col.kind) + palette("gray")))
_clear = render_svg(data(_kinds, name="kinds") + point + x(col.x) + y(col.y)
                    + theme(background="transparent"))
assert '<rect width="800" height="600" fill="white"/>' not in _clear, "a transparent figure is white"
_squared = render_svg(data(_kinds, name="kinds") + point + x(col.x) + y(col.y) + theme(ratio=1))
assert float(re.search(r"rotate\(-90 ([0-9.]+) ", _squared).group(1)) > 50, \
    "the y name stayed at the image's edge"

assert "a `cross` is two strokes with no fill" in _refusal(lambda: render_svg(
    data(_kinds, name="kinds") + point + x(col.x) + y(col.y)
    + style(shape="cross", border_color="red", border_size=2)))

_links = {"src": ["a", "a", "b"], "dst": ["b", "c", "c"]}
assert "`label(name)`" in _refusal(lambda: render_svg(
    data(_links, name="links") + text * layout(col.src, col.dst) + label(col.src) + network()))
assert "stroke-dasharray" in render_svg(
    data(_links, name="links") + edge * layout(col.src, col.dst) + pattern(col.src) + network())
_boxes = {"g": ["a"] * 5 + ["b"] * 5, "v": [1.0, 2.0, 3.0, 4.0, 5.0, 2.0, 4.0, 6.0, 8.0, 10.0]}


def _caps(on):
    return render_svg(data(_boxes, name="boxes") + box + x(col.g) + y(col.v)
                      + style(caps=on)).count('stroke-linecap="round"/>')


assert (_caps(True), _caps(False)) == (4, 0), "style(caps=False) should leave a box's whiskers bare"
assert render_svg(data(_links, name="links") + edge * layout(col.src, col.dst)
                  + style(arrow="end") + network()).count("<polygon") == 3, \
    "style(arrow='end') should put a head on each edge"
# Two rows at every x, which is when a stroke zigzags and the note is said.
_ramp = {"x": [0.0, 1.0, 2.0, 3.0, 0.0, 1.0, 2.0, 3.0],
         "y": [1.0, 3.0, 2.0, 4.0, 3.0, 5.0, 4.0, 6.0],
         "v": [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]}
with contextlib.redirect_stderr(io.StringIO()) as _said:
    render_svg(data(_ramp, name="ramp") + line + x(col.x) + y(col.y) + color(col.v))
assert "`color(v)` is continuous" in _said.getvalue(), _said.getvalue()
ok("counts on every axis, calendar z, shared ticks, one key, transparent, names beside "
   "the panel, dashed edges, node labels")


# --- a partition read as proportion, the spine plot's axis, the filled pile ------
# A partition read as proportion names the same sides as the plain mosaic and no
# number; a spine plot names its columns, and a faceted mosaic names them in every
# panel;
# the refusal of a proportion beside a filled pile names `stack(share = TRUE)` and a
# way out that draws; and `box * jitter` is refused toward `dodge`.
_trips = {"city": ["A", "A", "B", "B"], "mode": ["car", "bus", "car", "bus"],
          "people": [30.0, 10.0, 20.0, 40.0]}
_lab = _labels(render_svg(data(_trips, name="trips") + x(col.people)
                          + zone * partition(col.city, col.mode, cross=True) * proportion
                          + color(col.mode)))
_nums = [float(l) for l in _lab if re.fullmatch(r"-?[0-9.]+", l)]
assert {"A", "B", "City"} <= set(_lab) and "Share of column" not in _lab \
    and "Proportion" not in _lab and not _nums, f"partition * proportion names its sides: {_lab}"
_lab = _labels(render_svg(data(_trips, name="trips") + x(col.people)
                          + text * partition(col.city, col.mode) * proportion + label(col.name)))
assert {"A", "car"} <= set(_lab), f"text * partition * proportion should name the nodes: {_lab}"
_spine = _labels(render_svg(data(_trips, name="trips") + zone * partition(col.city, cross=True)
                            + x(col.people) + color(col.city)))
assert not [l for l in _spine if re.fullmatch(r"-?[0-9.]+", l)] and _spine.count("A") == 2, \
    f"a spine plot names its columns (and its legend) with no number: {_spine}"
_faceted = _labels(render_svg(data(_trips, name="trips") + x(col.people)
                              + zone * partition(col.mode, cross=True) * proportion
                              | facet(col.city)))
assert _faceted.count("car") == 2 and _faceted.count("bus") == 2, \
    f"a faceted mosaic names its columns in every panel: {_faceted}"
# Beside a plain partition of the same column, the shares keep their own axis.
_paged = render_svg((data(_trips, name="trips")
                     + zone * partition(col.city, col.mode, cross=True) * proportion
                     + x(col.people) + color(col.mode))
                    | (data(_trips, name="trips") + zone * partition(col.city, cross=True)
                       + x(col.people)))
_w = [float(v) for v in re.findall(r'width="([0-9.]+)"[^>]*fill-opacity', _paged)]
assert builtins.sum(1 for v in _w if v > 20) >= 6, \
    f"a partition's shares beside its amounts draw their cells: {_w}"
for _what, _thunk, _fragment in [
    ("proportion beside a filled pile",
     lambda: render_svg(data(_trips, name="trips") + bar * stack(share=True) * proportion
                        + x(col.city) + color(col.mode)),
     "`bar * count * stack` with its `share` set to true for shares within each pile"),
    ("jitter on a box",
     lambda: render_svg(data(_trips, name="trips") + box * jitter + x(col.city) + y(col.people)),
     "`dodge` sets them side by side"),
]:
    assert _fragment in _refusal(_thunk), f"{_what}: {_refusal(_thunk)}"
ok("partition * proportion in shares, the spine plot's axis, the filled-pile refusal, "
   "and box * jitter refused")


# --- a written name on an axis with no numbers, jitter(0), bounds on a bar -------
# A name written with `y_label()` is drawn where an axis draws no numbers (a moved
# pile, a partition's ring), where it used to be dropped in silence; `jitter(0)`
# draws with a note that it moved nothing; and the `bounds` refusal names `zone`,
# the fifth mark that takes the pair.
_weeks = {"week": [1.0, 2.0, 3.0, 4.0] * 2, "plays": [3.0, 4.0, 5.0, 4.0, 2.0, 3.0, 2.0, 4.0],
          "genre": ["folk"] * 4 + ["jazz"] * 4}
_lab = _labels(render_svg(data(_weeks, name="weeks") + area * stack(baseline="wiggle")
                          + x(col.week) + y(col.plays) + color(col.genre)
                          + y_label("Plays per week")))
assert "Plays per week" in _lab, f"a written y_label should be drawn on a moved pile: {_lab}"
_strip3 = {"g": ["a", "a", "a", "b", "b", "b"], "v": [1.0, 2.0, 3.0, 2.0, 3.0, 4.0]}
with contextlib.redirect_stderr(io.StringIO()) as _said:
    render_svg(data(_strip3, name="strip3") + point * jitter(0) + x(col.g) + y(col.v))
assert "`jitter(0)` moves no point" in _said.getvalue(), _said.getvalue()
assert "`zone` shades the region between them" in _refusal(
    lambda: render_svg(data(_strip3, name="strip3") + bar * bounds(col.v, col.v) + x(col.g)))
ok("a written name on an axis with no numbers, jitter(0)'s note, and zone in the bounds refusal")


# --- a partition draws no numbers ---------------------------------------------------
# Its coordinates are running totals, so a mosaic names its sides instead and a
# sunburst prints nothing round its angle.
_lab = _labels(render_svg(data(_trips, name="trips") + zone * partition(col.city, col.mode, cross=True)
                          + x(col.people) + color(col.mode)))
assert not [l for l in _lab if re.fullmatch(r"-?[0-9.]+", l)] and {"A", "City", "Mode"} <= set(_lab), \
    f"a mosaic names its sides and draws no number: {_lab}"
_lab = _labels(render_svg(data(_trips, name="trips") + zone * partition(col.city, col.mode)
                          + x(col.people) + color(col.city) + polar()))
assert not [l for l in _lab if re.fullmatch(r"-?[0-9.]+", l)], f"a sunburst prints no running total: {_lab}"
ok("a partition draws no numbers")


# --- a summary of one-row groups says so ------------------------------------------
_spread = {"gdp": [1.5, 2.5, 3.5, 4.5], "life": [50.0, 60.0, 70.0, 80.0]}
with contextlib.redirect_stderr(io.StringIO()) as _said:
    render_svg(data(_spread, name="spread") + bar * mean + x(col.gdp) + y(col.life))
assert "every group holds a single row" in _said.getvalue() \
    and "`bar * bin * mean`" in _said.getvalue(), _said.getvalue()
_twice = {"gdp": [1.0, 1.0, 2.0, 2.0], "life": [50.0, 60.0, 70.0, 80.0]}
with contextlib.redirect_stderr(io.StringIO()) as _said:
    render_svg(data(_twice, name="twice") + bar * mean + x(col.gdp) + y(col.life))
assert "every group holds a single row" not in _said.getvalue(), _said.getvalue()
ok("a summary of one-row groups says so, and a real summary does not")


# --- every plot is a named image ----------------------------------------------------
_pts = {"gdp": [1.0, 2.0, 3.0], "life": [50.0, 60.0, 70.0]}
_svg = render_svg(data(_pts, name="pts") + point + x(col.gdp) + y(col.life))
assert 'role="img" aria-label="Points, x is gdp, y is life"' in _svg, _svg[:200]
assert 'aria-label="Longer lives"' in render_svg(
    data(_pts, name="pts") + point + x(col.gdp) + y(col.life) + title("Longer lives"))
ok("every plot carries an accessible name")


# --- a color name means one color -------------------------------------------------
_d5 = {"a": [1.0, 2.0, 3.0, 4.0, 5.0], "b": [1.0, 2.0, 3.0, 4.0, 5.0], "v": [1.0, 2.0, 3.0, 4.0, 5.0]}
_svg = render_svg(data(_d5, name="d5") + point + x(col.a) + y(col.b) + color(col.v)
                  + palette(["white", "green"]))
assert "#008000" in _svg and "#00ff00" not in _svg.lower(), "a ramp through green ends at CSS green"
ok("a palette's green is CSS's green")


# --- a page carries only the columns its plot names --------------------------------
_people = {"gdp": [1000.0, 20000.0, 40000.0], "life": [50.0, 70.0, 80.0],
           "email": ["a@x.org", "b@x.org", "c@x.org"]}
_bp = (data(_people, name="people") + point + x(col.gdp) + y(col.life)
       + brush(col.gdp, at=(2000, 30000)))
_block = _R.svg_block(render_svg(_bp), _bp)
if "<script" in _block:
    assert "a@x.org" not in _block and '"email"' not in _block, "an unmapped column was published"
    assert '"gdp"' in _block and '"life"' in _block, "a mapped column was dropped"
    ok("a page carries only the columns its plot names")
else:
    print("SKIP: browser engine not built, so the payload cannot be checked")


# --- smooth_band: the band around a smooth line ------------------------------------
_pts = {"g": [float(i) for i in builtins.range(1, 31)],
        "v": [__import__("math").sin(i / 5) * 3 + (i % 4) for i in builtins.range(1, 31)]}


def _band(*args):
    return render_svg(data(_pts, name="pts") + ribbon * smooth_band(*args) + x(col.g) + y(col.v)
                      + line * smooth + x(col.g) + y(col.v))


assert "<polygon" in _band() and "Ribbons derived by smooth_band" in _band(), "the band did not draw"
assert _band(0.5) != _band(0.99), "smooth_band's level did not reach the engine"
refuses("a smooth_band level outside (0, 1)", lambda: smooth_band(1.5))
# The band needs five rows where its curve needs three: below five every local fit
# passes through its own points and leaves nothing to measure a width from.
try:
    render_svg(data({"g": _pts["g"][:4], "v": _pts["v"][:4]}, name="four")
               + ribbon * smooth_band + x(col.g) + y(col.v))
    raise AssertionError("FAIL: smooth_band on four rows should be refused")
except GogError as _e:
    assert "`smooth_band`" in str(_e) and "at least 5" in str(_e), str(_e)
    assert "`line * smooth`" in str(_e), str(_e)
ok("smooth_band draws the band around smooth, at its level")


# --- the parentheses refusal, and a bar split by what it takes ---------------------
_a = {"g": [1.0, 2.0, 3.0], "v": [1.0, 2.0, 3.0]}
_lines = {"at": [1.5, 2.5]}
try:
    data(_a, name="a") + x(col.g) + y(col.v) + point + (data(_lines, name="lines") + rule + x(col.at))
    raise AssertionError("FAIL: marks in parentheses were accepted")
except GogError as _e:
    assert "`+ data(lines) + rule`" in str(_e) and "area" not in str(_e), str(_e)
try:
    data(_a, name="a") + x(col.g) + y(col.v) + point + (data(_lines, name="lines") + x(col.at))
    raise AssertionError("FAIL: a group with no mark was accepted")
except GogError as _e:
    assert "do not group the parts of a plot" in str(_e), str(_e)
_eras = {"continent": ["Asia", "Asia", "Europe", "Europe"], "era": ["1957", "2007"] * 2,
         "life": [50.0, 60.0, 65.0, 75.0]}
assert "Add `color(era)`, `pattern(era)`, or `group(era)`" in _refusal(
    lambda: render_svg(data(_eras, name="eras") + bar * mean * dodge + x(col.continent) + y(col.life)))
assert "<rect" in render_svg(data(_eras, name="eras") + bar * count * stack + pattern(col.era))
ok("the parentheses refusal names the reader's marks; a bar is split by what it takes")


# --- Law 7's second half: positions with no mark ----------------------------
# Refused, as a mark with no positions always was, and told which mark to add.
# Each drew an empty panel with made-up axes. The same block runs in all four.
_quiet = {"gdp": [1.0, 2.0, 3.0], "life": [4.0, 5.0, 6.0],
          "continent": ["Asia", "Europe", "Africa"]}
for _what, _thunk, _fragment in [
    ("two positions and no mark",
     lambda: render_svg(data(_quiet) + x(col.gdp) + y(col.life)),
     "`point` draws a dot for each row"),
    ("a number and no mark", lambda: render_svg(data(_quiet) + x(col.gdp)),
     "`bar * bin` shows how the values of `gdp` are spread"),
    ("a category and no mark", lambda: render_svg(data(_quiet) + y(col.continent)),
     "`bar * count` counts the rows for each value of `continent`"),
    ("a table and no mark", lambda: render_svg(data(_quiet)), "this plot has no mark"),
]:
    _text = _refusal(_thunk)
    assert _fragment in _text, f"{_what}: wanted {_fragment!r} in {_text}"
render_svg(data(_quiet) + bar * bin + x(col.gdp))
ok("a plot with no mark is refused, with the mark to add")


# --- an edge with no layout has nothing to draw ------------------------------
# Its geometry is the two nodes a layout places. It drew an empty panel with
# made-up axes, in silence. The same block runs in all four bindings.
_links = {"from": ["a", "b", "c"], "to": ["b", "c", "a"]}
assert "an `edge` with no `layout` has nothing to draw" in _refusal(
    lambda: render_svg(data(_links) + edge))
assert "`edge * layout(<from>, <to>) + network()`" in _refusal(
    lambda: render_svg(data(_links) + edge + color(col["from"])))
render_svg(data(_links) + edge * layout(col["from"], col.to) + network())
ok("an edge with no layout is refused, with the sentence that draws it")


# --- a bare space() over a transform in the plane is drawn flat --------------
# `bounds`, `partition` and a cluster tree place things in the plane, and each
# stood a bare `space()` in an empty cube. The same block runs in all four.
# Its `y` names one of the zone's own sides, since a position no layer reads
# is refused.
_spans = {"t": [1.0, 2.0, 3.0, 4.0], "lo": [1.0, 2.0, 3.0, 4.0], "hi": [2.0, 3.0, 5.0, 6.0]}
with contextlib.redirect_stderr(io.StringIO()):
    _cube = render_svg(data(_spans) + zone * bounds(col.lo, col.hi) + y(col.lo) + space())
assert _cube == render_svg(data(_spans) + zone * bounds(col.lo, col.hi) + y(col.lo)), \
    "a bare space() over bounds should draw the flat plot"
ok("a bare space() over a transform in the plane is drawn flat")


# --- a smoothed point in the cube --------------------------------------------
# It lost its third position and drew an empty cube, in silence. It is refused
# as every smooth in the cube is. The same block runs in all four bindings.
_drift = {"g": [1.5, 2.5, 3.1, 4.2, 5.3, 6.1], "h": [3.0, 1.0, 4.0, 1.0, 5.0, 9.0],
          "n": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]}
assert "`point * bin * mean + x(<a>) + y(<b>) + z(<column>) + space()`" in _refusal(
    lambda: render_svg(data(_drift) + point * smooth + x(col.g) + y(col.h) + z(col.n)))
render_svg(data(_drift) + point * bin * mean + x(col.g) + y(col.h) + z(col.n) + space())
render_svg(data(_drift) + point * smooth + x(col.g) + y(col.h))
ok("a smoothed point in the cube is refused toward the plane")


# --- an offered sentence draws beside the rest of the sentence ---------------
# 0.6.7's test round. A `brush()`, a `play()` label or a `card()` the offer could
# not take changed another refusal's offer; a `quantile` with no probability
# dropped the `y()` from the line it offered; and a contour over scattered rows,
# with one axis or beside a point in the cube, was offered sentences refused in
# turn. The same block runs in all four bindings.
_piles = {"k": ["a"] * 4 + ["b"] * 4, "s": ["m", "f"] * 4, "g": ["p", "p", "q", "q"] * 2,
          "w": [1.0, 2.0] * 4, "v": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]}
_line = "Use `line * mean + y(<column>)`"
assert _line in _refusal(lambda: render_svg(data(_piles) + path * mean + x(col.k) + brush(col.v)))
assert _line in _refusal(lambda: render_svg(
    data(_piles) + path * mean + x(col.k) + play(col.w, decimals=1)))
_m = _refusal(lambda: render_svg(data(_piles) + bar * stack + x(col.k) + y(col.v) + card(col.s)))
assert "Add `color(g)`" in _m and "No categorical column" not in _m, _m
assert "the sentence offered above shows no card, so leave `card(s)` out" in _m, _m
assert "Use `line * quantile + y(<column>)`" in _refusal(
    lambda: render_svg(data(_piles) + path * quantile + x(col.k)))
assert "`path * density + x(<a>) + y(<b>)` estimates a field" in _refusal(
    lambda: render_svg(data(_drift) + path * contour + x(col.g)))
render_svg(data(_drift) + path * density + x(col.g) + y(col.h))
assert "`zone * density(levels = 6) * floor` estimates a field" in _refusal(
    lambda: render_svg(data(_drift) + point + surface * contour + x(col.g) + y(col.h) + z(col.n)))
render_svg(data(_drift) + point + zone * density(levels=6) * floor + x(col.g) + y(col.h) + z(col.n))
ok("an offered sentence draws beside the rest of the sentence")


# --- an offered sentence draws under the reader's own split ------------------
# An offered sentence draws under the reader's own split (0.6.7's second test
# round). A color written for the whole plot stays when an offer is followed, so a
# `line` with one position to a series, a cube's bars inside one another and a
# floor with nothing to read the color were offered and then refused; and a
# `play()` took `line * count` away from a line it draws. The same block runs in
# all four bindings.
_slots = {"k": ["a"] * 4 + ["b"] * 4, "w": [1.0, 2.0] * 4, "v": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]}
_pairs = {"g": [1.5, 1.6, 3.1, 3.2, 5.3, 5.4], "h": [1.1, 1.2, 4.1, 4.2, 9.1, 9.2],
          "n": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0], "s": ["m", "f"] * 3}
assert "so use `point * mean + y(<column>)`, which draws each position on its own" in _refusal(
    lambda: render_svg(data(_slots) + color(col.k) + x(col.k) + path * mean))
render_svg(data(_slots) + color(col.k) + x(col.k) + point * mean + y(col.v))
assert "write `line * count`" in _refusal(
    lambda: render_svg(data(_slots) + line * mean + x(col.k) + play(col.w)))
render_svg(data(_slots) + line * count + x(col.k) + play(col.w))
assert '`bar * bin * mean * dodge(along = "x") + x(<a>) + y(<b>) + z(<column>) + space()`' in _refusal(
    lambda: render_svg(data(_pairs) + color(col.s) + bar * straight + x(col.g) + y(col.h) + z(col.n)))
render_svg(data(_pairs) + color(col.s) + bar * bin * mean * dodge(along="x") + x(col.g) + y(col.h) + z(col.n) + space())
assert "`zone * density * floor + color(density)`" in _refusal(
    lambda: render_svg(data(_pairs) + color(col.s) + point + surface * floor + x(col.g) + y(col.h) + z(col.n)))
render_svg(data(_pairs) + color(col.s) + point + zone * density * floor + color(col.density)
           + x(col.g) + y(col.h) + z(col.n))
assert "`box + x(<category>) + y(<measure>)`" in _refusal(
    lambda: render_svg(data(_slots) + box * count + x(col.k) + y(col.v)))
ok("an offered sentence draws under the reader's own split")


# --- a step along categories outlines the bars -------------------------------
# A step along categories outlines the bars of the same sentence (ruled
# 2026-12-21): each value is held across its own category, and the outline stands on
# 0 at both ends. It ran from the middle of one category to the middle of the next,
# half a category off the bars. A category with no row leaves a gap, and a category
# alone in its series is outlined, where a `line` has nothing to join. The same block
# runs in all four bindings.
_held = {"g": ["a", "b", "c"], "v": [3.0, 5.0, 4.0]}
_gap = {"g": ["a", "b", "c", "a", "c"], "v": [3.0, 5.0, 4.0, 2.0, 1.0],
        "s": ["one", "one", "one", "two", "two"]}


def _outlines(p):
    return [[tuple(float(n) for n in q.split(",")) for q in pts.split()]
            for pts in re.findall(r'<polyline points="([^"]*)"', render_svg(p))]


_one = _outlines(data(_held) + step + x(col.g) + y(col.v))
assert len(_one) == 1 and len(_one[0]) == 8, _one
_foot = sorted(q[1] for q in _one[0])[-1]
assert _one[0][0][1] == _foot and _one[0][-1][1] == _foot, _one
assert len(_outlines(data(_gap) + step + x(col.g) + y(col.v) + color(col.s))) == 3
assert len(_outlines(data(_held) + step + x(col.g) + y(col.v) + color(col.g))) == 3
assert "Use `point`" in _refusal(
    lambda: render_svg(data(_held) + line + x(col.g) + y(col.v) + color(col.g)))
ok("a step along categories outlines the bars")

# --- a missing value moves no category ----------------------------------------
# A missing value moves no category (ruled 2026-12-21). `b`'s first row has no `v`, and
# the categories were listed after that row was dropped, so `b` stood behind `c`. A
# category with no measured row at all keeps its place under a `line`, which breaks
# there, and a `path` breaks at a missing category. The same block runs in all four
# bindings.


def _in_order(svg, names):
    at = [svg.find(f">{n}</text>") for n in names]
    return -1 not in at and at == sorted(at)


_t = {"g": ["a", "b", "c", "a", "b", "c"], "v": [3.0, None, 4.0, 2.0, 5.0, 1.0]}
assert _in_order(render_svg(data(_t) + point + x(col.g) + y(col.v)), "abc")
_week = {"g": ["a", "b", "c", "d", "e"], "v": [3.0, 5.0, None, 4.0, 2.0]}
svg = render_svg(data(_week) + line + x(col.g) + y(col.v))
assert _in_order(svg, "abcde") and svg.count("<polyline") == 2
_lost = {"g": ["a", "b", None, "d", "e"], "v": [3.0, 5.0, 1.0, 4.0, 2.0]}
assert render_svg(data(_lost) + path + x(col.g) + y(col.v)).count("<polyline") == 2
ok("a missing value moves no category")


# --- a flow stage named twice ------------------------------------------------
# Stages are placed by their column's name, so a second `class` fell on the
# first, with no message. The same block runs in all four bindings.
_voyage = {"class": ["1st", "2nd", "3rd", "1st"], "fate": ["lived", "died", "died", "lived"]}
assert "`class` is named twice in `flow()`" in _refusal(
    lambda: render_svg(data(_voyage) + zone * flow(col["class"], col["class"])))
assert "Name each column once" in _refusal(
    lambda: render_svg(data(_voyage) + ribbon * flow(col["class"], col.fate, col["class"])))
render_svg(data(_voyage) + zone * flow(col["class"], col.fate))
ok("a flow stage named twice is refused")


# --- a split tally with a key on y lies on its side ---------------------------
# A tally's `y`, split and stacked with no `x`, is the key of a bar on its side, as
# it is unsplit. The one-pile rule swallowed it, and the counts were drawn in one
# pile under an axis titled after the column. The same block runs in all four.
_winds = {"dir": ["N", "S", "N", "S"], "season": ["win", "win", "sum", "sum"],
          "speed": [3.0, 5.0, 2.0, 8.0]}
_sideways = render_svg(data(_winds) + bar * count * stack + y(col.season) + color(col.dir))
assert ">win<" in _sideways and ">Count<" in _sideways, \
    "a stacked tally with a category on y should lie on its side"
render_svg(data(_winds) + bar * sum * stack + y(col.speed) + color(col.dir))
ok("a split tally with a key on y lies on its side")


# --- a network row left out adds no node -------------------------------------
# A row with a missing end is left out, and said so, but its named end was still
# added as a node, standing alone. The same block runs in all four bindings.
_links = {"from": ["a", "a", "b", "c"], "to": ["b", "c", "c", "d"]}
_extra = {"from": ["a", "a", "b", "c", "e"], "to": ["b", "c", "c", "d", None]}


def _network(t):
    with contextlib.redirect_stderr(io.StringIO()):
        return render_svg(data(t, name="links") + edge * layout(col["from"], col.to)
                          + point * layout(col["from"], col.to) + network())


assert _network(_links) == _network(_extra), "a row left out should add no node"
ok("a network row left out adds no node")


# --- a second table's points after a bar are drawn inside the panel ---------
# They were placed beyond the panel and clipped away, in silence. The same block
# runs in all four bindings.
import re as _re2  # noqa: E402
_actuals = {"year": [2019.0, 2020.0, 2021.0, 2022.0, 2023.0], "sales": [3.0, 4.0, 5.0, 4.0, 6.0]}
_forecast = {"year": [2024.0, 2025.0, 2026.0], "sales": [6.5, 7.0, 7.4]}
_svg = render_svg(data(_actuals, name="actuals") + x(col.year) + y(col.sales) + bar
                  + data(_forecast, name="forecast") + point)
_cx = [float(v) for v in _re2.findall(r'cx="([0-9.]+)', _svg)]
assert len(_cx) == 3 and all(v <= 800 for v in _cx), f"a forecast point is off the canvas: {_cx}"
assert ">2026<" in _svg, "the axis should reach 2026"
ok("a second table's points after a bar are drawn inside the panel")


# --- a one-column rule on a map is projected ---------------------------------
# It kept its raw degrees, and a parallel at 45 collapsed the map to a sliver. It
# is placed now exactly as the same rule with both columns. The same block runs
# in all four bindings.
_pts = {"lon": [-10.0, 0.0, 10.0, 5.0], "lat": [30.0, 50.0, 60.0, 40.0]}
_par = lambda t: render_svg(data(_pts, name="pts") + point + x(col.lon) + y(col.lat)  # noqa: E731
                            + data(t, name="par") + rule + y(col.lat) + map())
assert _par({"lat": [45.0]}) == _par({"lon": [0.0], "lat": [45.0]}), \
    "a parallel from one column should be placed as from two"
ok("a one-column rule on a map is projected")


# --- a second facet in one direction, and facets with no plot ----------------
# A plot splits once across and once down, so a second facet in one direction
# replaced the first, in silence; and a pair of facets with no plot raised an
# AttributeError. The same block runs in all four bindings.
_split = {"a": [1.0, 2.0, 3.0, 4.0], "b": [1.0, 2.0, 3.0, 4.0],
          "g": ["p", "q", "p", "q"], "h": ["u", "u", "v", "v"]}
assert "already split into panel columns by `g`" in _refusal(
    lambda: data(_split) + point + x(col.a) + y(col.b) | facet(col.g) | facet(col.h))
assert "already split into panel rows by `g`" in _refusal(
    lambda: data(_split) + point + x(col.a) + y(col.b) / facet(col.g) / facet(col.h))
assert "`facet()` with no plot to split" in _refusal(
    lambda: render_svg(facet(col.g) | facet(col.g)))
render_svg(data(_split) + point + x(col.a) + y(col.b) | facet(col.g) / facet(col.h))
ok("a second facet in one direction, and facets with no plot, are refused")


# --- a second coordinate space -------------------------------------------------
# Each space atom replaced the one before it, so the engine saw only the last:
# `space() + polar()` drew polar, in silence. A second, different space is refused
# now; restating one re-angles it. The same block runs in all four bindings.
_view = {"a": [1.0, 2.0, 3.0, 4.0], "b": [2.0, 3.0, 1.0, 4.0], "c": [1.0, 2.0, 3.0, 4.0]}
assert "already drawn in `space()`, and `polar()` asks for a second space" in _refusal(
    lambda: data(_view) + point + x(col.a) + y(col.b) + space() + polar())
assert "already drawn in `polar()`, and `space()` asks for a second space" in _refusal(
    lambda: data(_view) + point + x(col.a) + y(col.b) + polar() + space() + z(col.c))
assert "already drawn in `map()`" in _refusal(
    lambda: data(_view) + point + x(col.a) + y(col.b) + map() + polar())
render_svg(data(_view) + point + x(col.a) + y(col.b) + z(col.c) + space() + space(turn=60))
ok("a second coordinate space is refused, and a restated one re-angles")


# --- a channel bound twice in one scope ---------------------------------------
# A second binding of the same channel replaced the first, in silence:
# `point + x(col.a) + x(col.b)` drew `point + x(col.b)`. A second binding in one
# scope is refused now, and so is a setting written twice for one mark; a layer's
# own column beside the plot's, and two `style()` calls that set different things,
# still draw. The same block runs in all four bindings.
_twice = {"a": [1.0, 2.0, 3.0], "b": [2.0, 3.0, 1.0], "g": ["p", "q", "r"], "h": ["s", "t", "u"]}
assert "`point` already maps `a` to `x`, and a second `x()` would replace it with `b`" in _refusal(
    lambda: data(_twice) + point + x(col.a) + x(col.b) + y(col.b))
assert "this plot already maps `a` to `x` before its marks" in _refusal(
    lambda: data(_twice) + x(col.a) + x(col.b) + y(col.b) + point)
assert "show the other column with another channel" in _refusal(
    lambda: data(_twice) + point + x(col.a) + y(col.b) + color(col.g) + color(col.h))
assert "`point` already sets `size` in `style()`" in _refusal(
    lambda: data(_twice) + point + x(col.a) + y(col.b) + style(size=3) + style(size=5))
render_svg(data(_twice) + x(col.a) + y(col.b) + point + line + x(col.b))
render_svg(data(_twice) + point + x(col.a) + y(col.b) + style(size=3) + style(color="gray"))
ok("a channel bound twice in one scope, and a setting written twice, are refused")

# A plot has one title, one subtitle, one caption and one label for each axis, and
# a second one replaced the first in silence. Each is refused when written twice;
# one of each still draws. The same block runs in all four bindings.
_plain = data({"a": [1.0, 2.0, 3.0], "b": [2.0, 3.0, 1.0]}) + point + x(col.a) + y(col.b)
assert "this plot already has the title `A`, and a second `title()` would replace it with `B`" in _refusal(
    lambda: _plain + title("A") + title("B"))
assert "already has the subtitle `A`" in _refusal(lambda: _plain + subtitle("A") + subtitle("B"))
assert "already has the caption `A`" in _refusal(lambda: _plain + caption("A") + caption("B"))
assert "already has the x axis label `A`" in _refusal(lambda: _plain + x_label("A") + x_label("B"))
assert "already has the y axis label `A`" in _refusal(lambda: _plain + y_label("A") + y_label("B"))
render_svg(_plain + title("A") + subtitle("S") + caption("C") + x_label("X") + y_label("Y"))
ok("a title, a subtitle, a caption or an axis label written twice is refused")

# --- A legend and a palette for each column (ruled 2026-12-12) ------------------
# Two columns on `color` draw two legends. A palette or a legend name written
# after a mark is that layer's column's; before the marks, or after a facet, it is
# the plot's. The same block runs in all four bindings.
_pc = {"year": [2000.0, 2001.0, 2000.0, 2001.0], "life": [60.0, 61.0, 70.0, 71.0],
       "country": ["A", "A", "B", "B"], "continent": ["Asia", "Asia", "Europe", "Europe"]}
_pc_two = data(_pc) + x(col.year) + y(col.life) + point + color(col.continent) + line + color(col.country)
_svg = render_svg(_pc_two)
for _w in (">Continent</text>", ">Country</text>", ">Asia</text>", ">A</text>"):
    assert _w in _svg, f"two color columns should draw two legends, missing {_w}"
ok("two columns on color draw two legends")

_layered = (data(_pc) + x(col.year) + y(col.life) + point + color(col.continent)
            + palette("okabe") + color_label("Region"))._wire()[0]
assert _layered["layers"][0]["palette"] == {"named": "okabe"}
assert _layered["layers"][0]["legend_labels"] == {"color": "Region"}
assert "palette" not in _layered and "legend_labels" not in _layered
assert "palette" not in json.dumps(_pc_two._wire()[0]), "a plot with no palette sends no palette key"
_before = (data(_pc) + palette("okabe") + x(col.year) + y(col.life) + point + color(col.continent))._wire()[0]
assert _before["palette"] == {"named": "okabe"} and "palette" not in _before["layers"][0]
ok("a palette and a legend name after a mark travel on that layer")

_own = render_svg(data(_pc) + x(col.year) + y(col.life) + point + color(col.continent)
                  + palette("okabe") + color_label("Region")
                  + line + color(col.country) + palette(["black", "gray"]) + color_label("Nation"))
for _w in ('stroke="black"', 'stroke="gray"', ">Region</text>", ">Nation</text>"):
    assert _w in _own, f"each column should take its own palette and name, missing {_w}"
ok("each column takes the palette and the name written after its mark")

assert "`continent` is colored on `point` and `line`, and a palette is written after each" in _refusal(
    lambda: render_svg(data(_pc) + x(col.year) + y(col.life) + point + color(col.continent) + palette("okabe")
                       + line + color(col.continent) + palette("soft")))
assert "the plot draws a color legend for each of `continent` and `country`, so it names none of them" in _refusal(
    lambda: render_svg(data(_pc) + color_label("Place") + x(col.year) + y(col.life) + point
                       + color(col.continent) + line + color(col.country)))
ok("two palettes for one column, and a plot-wide name over two legends, are refused")

# A plot has one palette and one order, and a second of either replaced the first
# in silence; on a tile plot `order(col.col) + order(col.row)` sorted only the rows.
# Two `theme()` calls still combine, but a setting written in both, or a second
# preset, is refused, on an arrangement too. The same block runs in all four
# bindings.
_grid = (data({"row": ["r1", "r1", "r2", "r2"], "col": ["cb", "ca", "cb", "ca"], "v": [1.0, 2.0, 3.0, 4.0]})
         + zone + x(col.col) + y(col.row) + color(col.v))
assert "this plot already has a palette, and a second `palette()` would replace it" in _refusal(
    lambda: data({"row": ["r1"], "col": ["cb"], "v": [1.0]}) + palette("viridis") + palette("magma")
    + zone + x(col.col) + y(col.row) + color(col.v))
assert "this `zone` already has a palette, and a second `palette()` after it would replace it" in _refusal(
    lambda: _grid + palette("viridis") + palette("magma"))
assert "this plot is already ordered by `col`, and a second `order()` would replace it with `row`" in _refusal(
    lambda: _grid + order(col.col) + order(col.row))
assert "sort the other axis by declaring the order of its column in the table" in _refusal(
    lambda: _grid + order(col.col) + order(col.row))
assert "this plot already sets `height` in `theme()`" in _refusal(
    lambda: _grid + theme(height=300) + theme(height=200))
assert "this plot already has the theme `minimal`, and a second preset would replace it with `bw`" in _refusal(
    lambda: _grid + theme("minimal") + theme("bw"))
assert "this arrangement already sets `gap` in `theme()`" in _refusal(
    lambda: (_grid | _grid) + theme(gap=8) + theme(gap=16))
render_svg(_grid + theme("minimal") + theme(height=300))
render_svg((_grid | _grid) + theme(gap=8) + theme(height=300))
ok("a second palette, a second order, and a theme setting written twice are refused")


# --- a page reads one column two ways as two axes ---------------------------
# A page shares an axis between plots that name the same column and read it the
# same way. Two plots reading `gdp` through different scales each keep their own
# scale and name their own axis. The same block runs in all four bindings.
_wealth = {"gdp": [1000.0, 2000.0, 5000.0, 20000.0, 40000.0], "life": [50.0, 60.0, 65.0, 72.0, 80.0]}
_two = render_svg((data(_wealth) + bar * bin + x(col.gdp))
                  / (data(_wealth) + point + x(col.gdp, scale="log") + y(col.life)))
assert _two.count(">Gdp<") == 2, "`gdp` read two ways on a page should be two axes, each named"
_one = render_svg((data(_wealth) + bar * bin + x(col.gdp, scale="log"))
                  / (data(_wealth) + point + x(col.gdp, scale="log") + y(col.life)))
assert _one.count(">Gdp<") == 1, "`gdp` read the same way should be one axis, named once"
ok("a page reads one column two ways as two axes, and one way as one")


# --- a tree under a bare space() is drawn flat ---------------------------------
# As every plot with no third dimension is; the note says to drop `space()` rather
# than to add a `z` the tree would refuse. The same block runs in all four bindings.
_menu = {"food": ["a", "a", "b", "b", "c", "c"], "nutrient": ["p", "q"] * 3,
         "amount": [1.0, 2.0, 1.5, 2.5, 5.0, 1.0]}
with contextlib.redirect_stderr(io.StringIO()):
    _cube = render_svg(data(_menu) + path * cluster(col.amount, over=col.nutrient)
                       + x(col.food) + space())
assert _cube == render_svg(data(_menu) + path * cluster(col.amount, over=col.nutrient)
                           + x(col.food)), "a tree under a bare space() should draw the flat tree"
ok("a tree under a bare space() is drawn flat")

# A border on `text` is a halo under its letters: the glyph's outline stroked
# beneath its fill, so a name written over a line reads clearly. It was refused
# until 2026-09-26 ("a `text` mark draws glyphs, not a filled shape").
_halo_t = {"x": [1.0, 2.0, 3.0], "y": [1.0, 3.0, 2.0], "name": ["a", "b", "c"]}
_haloed = render_svg(data(_halo_t, name="halo_t") + x(col.x) + y(col.y) + line + text
                     + label(col.name) + style(border_color="white", border_size=5))
assert 'fill="none" stroke="white" stroke-width="5"' in _haloed, \
    "style(border_color=, border_size=) on text should draw a halo"
assert 'text-anchor="middle" fill="none" stroke="' not in render_svg(data(_halo_t, name="halo_t") + x(col.x) + y(col.y)
                                       + line + text + label(col.name)), \
    "a label with no border must have no halo"
ok("a border on `text` is a halo under its letters")

# `style(background=)` paints a filled box behind each label, every box before any
# letter. A border then outlines the box rather than drawing a halo, and the
# setting is `text`'s alone (ruled 2026-12-22).
def _boxed(**props):
    return render_svg(data(_halo_t, name="halo_t") + x(col.x) + y(col.y) + line + text
                      + label(col.name) + style(**props))
assert _boxed(background="khaki").count('" fill="khaki"/>') == 3, \
    "style(background=) on text should draw one box for each label"
assert 'fill="khaki" stroke="tomato" stroke-width="2"/>' in _boxed(
    background="khaki", border_color="tomato", border_size=2), \
    "a border on a label in a box should outline the box"
refuses("`background` on a point", lambda: render_svg(
    data(_halo_t, name="halo_t") + x(col.x) + y(col.y) + point + style(background="white")))
refuses("a `background` that is not a color", lambda: _boxed(background="whte"))
refuses("a `background` that is not a string", lambda: style(background=True))
ok("`style(background=)` paints a box behind each label")

# One density layer is smoothed by one bandwidth: the mean of the bandwidths its
# groups would each choose alone. So two groups of one shape draw one violin,
# whatever their row counts. Until 2026-09-26 each group took its own, and a
# group with every row written twice was drawn sharper than its twin.
_v = [1.0, 2.0, 2.5, 4.0, 4.2, 5.0, 7.0, 7.5, 9.0, 12.0]
_same_shape = {"g": ["once"] * 10 + ["twice"] * 20, "v": _v * 3}
_svg = render_svg(data(_same_shape, name="same_shape") + ribbon * density(compare="shape")
                  + x(col.g) + y(col.v))
_heights = [[p.split(",")[1] for p in pts.split()]
            for pts in re.findall(r'<polygon points="([^"]*)"', _svg)]
assert len(_heights) == 2 and _heights[0] == _heights[1], \
    "two groups of one shape should draw one violin, whatever their row counts"
ok("a density layer smooths every group by one bandwidth")

# `point * dodge` is the beeswarm: each point in a category moves across its slot
# only as far as it must to clear the others, and never along the measure axis.
# Six rows at one value must land at six places. It was refused toward `jitter`
# until 2026-09-26.
_tied = {"g": ["a"] * 6, "v": [1.0] * 6}
_svg = render_svg(data(_tied, name="tied") + point * dodge + x(col.g) + y(col.v))
_dots = re.findall(r'<circle cx="([0-9.]+)" cy="([0-9.]+)"', _svg)
assert len(_dots) == 6 and len({cx for cx, _ in _dots}) == 6, \
    "point * dodge should set six tied points at six places"
assert len({cy for _, cy in _dots}) == 1, "point * dodge must not move a point along the measure axis"
ok("point * dodge sets tied points apart across the slot only")

# A network draws its separate parts at one scale: a pair's one edge is about as
# long as the edges of a large ring beside it. Until 2026-09-26 each part was
# stretched to fill a cell sized by its node count, which drew a pair as a long
# stroke beside short ring edges.
_ring_names = [f"r{i:02d}" for i in builtins.range(24)]
_parts = {"a": _ring_names + ["a0", "a1", "a2", "a3"],
          "b": _ring_names[1:] + _ring_names[:1] + ["b0", "b1", "b2", "b3"]}
_svg = render_svg(data(_parts, name="parts") + edge * layout(col.a, col.b) + network())
_ends = [tuple(builtins.map(float, m)) for m in
         re.findall(r'<line x1="([0-9.]+)" y1="([0-9.]+)" x2="([0-9.]+)" y2="([0-9.]+)"', _svg)]
_len = [math.hypot(x2 - x1, y2 - y1) for x1, y1, x2, y2 in _ends]
_ring = builtins.sum(_len[:24]) / 24
assert len(_len) == 28 and all(0.5 < l / _ring < 2 for l in _len[24:]), \
    "a pair's edge should be drawn about as long as the ring's edges"
ok("a network draws its separate parts at one scale")

# A played column's frames are held in proportion to the gap to the next value:
# 2002 stands for 18 years before 2020 and is held four times the usual 0.8s,
# the longest a frame is held. Until 2026-09-26 every frame held 0.8s.
_uneven = {"a": [1.0, 2.0, 3.0, 4.0], "b": [4.0, 3.0, 2.0, 1.0], "t": [2000.0, 2001.0, 2002.0, 2020.0]}
_svg = render_svg(data(_uneven, name="uneven") + point + x(col.a) + y(col.b) + play(col.t))
_begins = sorted({float(b) for b in re.findall(r'begin="([0-9.]+)s"', _svg)})
assert _begins == [0.0, 0.8, 1.6, 4.8], f"frames of an uneven column should begin at 0, 0.8, 1.6, 4.8: {_begins}"
ok("a played column's frames are held in proportion to its gaps")

# Category names that do not fit side by side are turned to read upward, and when
# even turned they are too close, one in every few is drawn and the engine says
# how many. Until 2026-09-26 forty names printed over each other, and so did
# three hundred.
def _crowd(n):
    return {"g": [f"name {i:03d}" for i in builtins.range(1, n + 1)],
            "v": [float(i) for i in builtins.range(1, n + 1)]}
with contextlib.redirect_stderr(io.StringIO()) as _said:
    _svg = render_svg(data(_crowd(40), name="forty") + bar + x(col.g) + y(col.v))
assert _svg.count("rotate(-90.00 ") == 40 and _said.getvalue() == "", \
    "forty crowded names should all be drawn, turned to read upward, in silence"
with contextlib.redirect_stderr(io.StringIO()) as _said:
    _svg = render_svg(data(_crowd(300), name="many") + bar + x(col.g) + y(col.v))
_drawn = len(re.findall(r">name [0-9]{3}</text>", _svg))
assert _drawn < 300 and f"({_drawn} of 300)" in _said.getvalue(), \
    "three hundred names should be thinned, and the message should count the ones drawn"
ok("crowded category names turn, then thin, and say so")


# --- A treemap's names shrink to fit -----------------------------------------
# A name that does not fit its region is drawn smaller, the rule a sunburst's
# names follow, so nothing is said about it. The one name left out is a share too
# small to have a region at all, and the report counts it in the right number.
# The same block runs in all four bindings.
_one = {"g": ["roomy", "cramped"], "v": [240.0, 1.0]}
_tiny = {"g": ["big", "mid", "gone"], "v": [1e9, 5e8, 1.0]}
_said = io.StringIO()
with contextlib.redirect_stderr(_said):
    _svg = render_svg(data(_one) + bar + y(col.v) + color(col.g) + text + label(col.g) + nest())
assert "labels are drawn" not in _said.getvalue(), _said.getvalue()
assert re.search(r'font-size="[0-9.]+"[^>]*>cramped</text>', _svg), "a cramped name is drawn smaller"
_said = io.StringIO()
with contextlib.redirect_stderr(_said):
    render_svg(data(_tiny) + bar + y(col.v) + color(col.g) + text + label(col.g) + nest())
assert "2 of 3 labels are drawn — one share is too small to have a region at all" in _said.getvalue(), \
    _said.getvalue()
ok("a treemap's names shrink to fit, and a share with no region is counted")


# --- A GOG_CLI_PATH that names no file is refused ----------------------------
# It names the path and how to unset it, rather than passing over to another
# engine in silence. A folder is not the engine either. The same block runs in
# all four bindings.
from gog.render import find_gog_cli as _find_gog_cli
_old_cli = os.environ.get("GOG_CLI_PATH")
try:
    for _p, _want in [("/no/such/gog-cli", "and no file is there"),
                      (tempfile.gettempdir(), "which is a folder, not the engine itself")]:
        os.environ["GOG_CLI_PATH"] = _p
        try:
            _find_gog_cli()
            raise AssertionError(f"GOG_CLI_PATH={_p} should be refused")
        except GogError as _e:
            assert f"`GOG_CLI_PATH` is set to `{_p}`, {_want}" in str(_e), str(_e)
            assert "del os.environ['GOG_CLI_PATH']" in str(_e), str(_e)
        # Drawing reaches the author with the sentence as it is, unwrapped.
        _e = _refusal(lambda: render_svg(data({"a": [1.0, 2.0]}, name="t") + point
                                         + x(col.a) + y(col.a)))
        assert _e.startswith(f"gog: `GOG_CLI_PATH` is set to `{_p}`, {_want}"), _e
finally:
    if _old_cli is None:
        os.environ.pop("GOG_CLI_PATH", None)
    else:
        os.environ["GOG_CLI_PATH"] = _old_cli
ok("a GOG_CLI_PATH that names no file is refused, not passed over")


# --- An axis holds one kind of value -----------------------------------------
# Two tables that give one position column two kinds are refused, and the
# message names each table. Each drew its numbers as categories' places, off the
# plot, with nothing said. The same block runs in all four bindings.
_cats = {"g": ["a", "b", "c"], "v": [1.0, 2.0, 3.0]}
_nums = {"g": [10.0], "v": [2.0], "t": ["ten"]}
_pts = {"g": [1.0, 2.0, 3.0], "v": [1.0, 2.0, 3.0]}
_lab = {"g": ["b"], "v": [2.0], "t": ["bee"]}
_text = _refusal(lambda: render_svg(data(_cats, name="cats") + bar + x(col.g) + y(col.v)
                                    + data(_nums, name="nums") + text + label(col.t)))
assert ("`g` holds text in `cats` (read by `bar`), and `g` holds numbers in `nums` "
        "(read by `text`)") in _text, _text
_text = _refusal(lambda: render_svg(data(_pts, name="pts") + point + x(col.g) + y(col.v)
                                    + data(_lab, name="lab") + text + label(col.t)))
assert "the `x` axis is read two ways" in _text, _text
assert ">bee</text>" in render_svg(data(_cats, name="cats") + bar + x(col.g) + y(col.v)
                                   + data(_lab, name="lab") + text + label(col.t))
ok("an axis holds one kind of value, whichever table a layer reads")


# --- A map is not brushed ----------------------------------------------------
# A map projects longitude and latitude before it draws, so a range in degrees
# is no rectangle on the page, and a selection counted one set of rows while it
# dimmed another. The refusal points at a flat plot of the same columns, which
# draws. The same block runs in all four bindings.
_places = {"lon": [-10.0, 0.0, 20.0], "lat": [40.0, 50.0, 60.0]}
assert "`brush` cannot select on a `map()`" in _refusal(
    lambda: render_svg(data(_places, name="places") + point + x(col.lon) + y(col.lat) + map()
                       + brush(col.lon, at=(-5, 25))))
assert "`point + x(lon) + y(lat) + brush(lon)`" in _refusal(
    lambda: render_svg(data(_places, name="places") + point + x(col.lon) + y(col.lat) + map()
                       + brush))
assert "<circle" in render_svg(data(_places, name="places") + point + x(col.lon) + y(col.lat)
                               + brush(col.lon, at=(-5, 25)))
ok("a map is not brushed, and the flat plot it points to draws")


# --- a brush no drag can move names its bound ---------------------------------
# A brush with no bound selects only what a reader drags, and on a polar plot, in
# the cube and on a globe a drag cannot select, so it is refused there. A bound
# written in the sentence draws in all three.
_pts = {"gdp": [1.0, 2.0, 3.0], "life": [50.0, 60.0, 70.0], "pop": [5.0, 6.0, 7.0]}
assert "On a polar plot a drag never selects" in _refusal(
    lambda: render_svg(data(_pts, name="pts") + point + x(col.gdp) + y(col.life) + polar()
                       + brush))
assert "`brush(gdp, at = ...)`" in _refusal(
    lambda: render_svg(data(_pts, name="pts") + point + x(col.gdp) + y(col.life) + z(col.pop)
                       + brush(col.gdp)))
render_svg(data(_pts, name="pts") + point + x(col.gdp) + y(col.life) + polar()
           + brush(col.gdp, at=(1, 2)))
render_svg(data(_pts, name="pts") + point + x(col.gdp) + y(col.life) + z(col.pop)
           + brush(col.gdp, at=(1, 2)))
ok("a brush no drag can move names its bound")


# --- a cube beside a brushed plot joins its selection -------------------------
# A cube beside a brushed plot of the same table joins its selection with a bare
# `brush`: the plot beside it selects, and the cube dims the rows it leaves out.
# Alone, the same cube is refused, and the refusal names this way out.
_flat = data(_pts, name="pts") + point + x(col.gdp) + y(col.life) + brush(col.gdp, at=(1.5, 3))
_cube = data(_pts, name="pts") + point + x(col.gdp) + y(col.life) + z(col.pop) + brush
_cube_cell = render_svg(_flat | _cube).split("<svg ")[-1]
assert _cube_cell.count('<g opacity="0.150">\n    <circle') == 1, _cube_cell
assert "beside a plot of the same table" in _refusal(lambda: render_svg(_cube))
# A flat plot is asked the same question: `pop` is on no axis, so no drag sets it.
# Alone it is refused; beside the plot that selects, it shows the selection.
_unshown = data(_pts, name="pts") + point + x(col.gdp) + y(col.life) + brush(col.pop)
assert "No axis of this plot shows `pop`" in _refusal(lambda: render_svg(_unshown))
render_svg(_flat | _unshown)
ok("a cube beside a brushed plot joins its selection")


# --- Crowded numbers thin as names do ----------------------------------------
# Five narrow panels printed 0K to 50K through each other, and now keep every
# other number, the ones a coarser step would choose, with nothing said. A
# `tick_count` the caller wrote that is thinned is said out loud. The same block
# runs in all four bindings.
_crowd = {"gdp": [300.0, 12000.0, 25000.0, 49000.0, 900.0, 30000.0],
          "life": [45.0, 60.0, 70.0, 80.0, 50.0, 75.0], "g": ["a", "b", "c", "d", "e", "a"]}
_lab = _labels(render_svg(data(_crowd, name="crowd") + point + x(col.gdp) + y(col.life)
                          | facet(col.g)))
assert {"20K", "40K"} <= set(_lab) and not {"10K", "30K"} & set(_lab), _lab
_said = io.StringIO()
with contextlib.redirect_stderr(_said):
    render_svg(data(_crowd, name="crowd") + point + x(col.gdp, tick_count=12) + y(col.life)
               | facet(col.g))
assert "tick_count = 12" in _said.getvalue() and "so 3 of them are drawn" in _said.getvalue(), _said.getvalue()
ok("crowded numbers thin, and a written tick_count says so")


# --- A negative weight in a partition or a flow ------------------------------
# It has no share and no thickness, so both refuse it as `nest()` does. Both
# clamped it to 0 and drew parts that no longer summed to the table, with
# nothing said. The same block runs in all four bindings.
_neg = {"a": ["p", "p", "q"], "b": ["u", "v", "u"], "w": [3.0, -2.0, 4.0]}
assert "`x(w)` weighs each branch" in _refusal(
    lambda: render_svg(data(_neg, name="neg") + zone * partition(col.a, col.b) + x(col.w)))
assert "`y(w)` weighs each path" in _refusal(
    lambda: render_svg(data(_neg, name="neg") + ribbon * flow(col.a, col.b) + y(col.w)))
ok("a negative weight is refused by a partition and a flow")


# --- A partition weighed on `y` -----------------------------------------------
# A partition is weighed by one position, either one: `y(people)` turns it, as a
# bar turns, and names the first level down the left. Two weights are refused, and
# a turned partition in polar() is valid grammar gog does not draw. The same block
# runs in all four.
_trips = {"city": ["A", "A", "B"], "mode": ["car", "bus", "car"], "people": [3.0, 2.0, 4.0]}
_lab = _labels(render_svg(data(_trips, name="trips")
                          + zone * partition(col.city, col.mode, cross=True) + y(col.people)))
assert {"A", "B", "City", "Mode"} <= set(_lab), f"a partition weighed on y names its sides: {_lab}"
assert "both weigh this partition" in _refusal(
    lambda: render_svg(data(_trips, name="trips") + zone * partition(col.city, col.mode)
                       + x(col.people) + y(col.people)))
assert "weigh it on `x`: `x(people)`" in _refusal(
    lambda: render_svg(data(_trips, name="trips") + zone * partition(col.city, col.mode)
                       + y(col.people) + polar()))
ok("a partition weighed on y turns; two weights and polar refused")


# --- A shared axis split into panels differently on a page --------------------
# A histogram over a faceted scatter spanned every panel and lined up with none;
# refused. Both split the same way still draw. The same block runs in all four.
_g = {"gdp": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0], "life": [50.0, 55.0, 60.0, 65.0, 70.0, 75.0],
      "continent": ["A", "A", "B", "B", "C", "C"]}
assert "split into panels differently" in _refusal(
    lambda: render_svg((data(_g, name="g") + bar * bin + x(col.gdp))
                       / (data(_g, name="g") + point + x(col.gdp) + y(col.life) | facet(col.continent))))
assert "<circle" in render_svg((data(_g, name="g") + bar * bin + x(col.gdp) | facet(col.continent))
                               / (data(_g, name="g") + point + x(col.gdp) + y(col.life)
                                  | facet(col.continent)))
ok("a shared axis is split into panels the same way on a page")


# --- A category on the axis `bounds` draws ------------------------------------
# Never read, so one band combed through every group; refused, with the splits
# that draw a band per group. The same block runs in all four bindings.
_rid = {"at": [1.0, 2.0, 1.0, 2.0], "zero": [0.0] * 4, "height": [1.0, 3.0, 2.0, 1.0],
        "g": ["a", "a", "b", "b"]}
assert "`ribbon * bounds` draws its band" in _refusal(
    lambda: render_svg(data(_rid, name="rid") + ribbon * bounds(col.zero, col.height)
                       + x(col.at) + y(col.g)))
ok("a category on the axis bounds draws is refused")


# --- `area` through rows at one `x` -------------------------------------------
# Joined in x order, as `line` is, so the rows at one `x` are all joined there,
# in table order, before the outline moves on; now said, and only when it happens. The same block runs in all four bindings.
_zig = {"c": ["a", "a", "a", "b", "b"], "v": [1.0, 3.0, 2.0, 4.0, 1.0]}
_said = io.StringIO()
with contextlib.redirect_stderr(_said):
    render_svg(data(_zig, name="zig") + area + x(col.c) + y(col.v))
assert "before it moves to the next value" in _said.getvalue(), _said.getvalue()
_said = io.StringIO()
with contextlib.redirect_stderr(_said):
    render_svg(data(_zig, name="zig") + area * mean + x(col.c) + y(col.v))
assert "before it moves to the next value" not in _said.getvalue(), _said.getvalue()
# `line` asks the same question, and one long series is not a zigzag.
_said = io.StringIO()
with contextlib.redirect_stderr(_said):
    render_svg(data(_zig, name="zig") + line + x(col.c) + y(col.v))
assert "before it moves to the next value" in _said.getvalue(), _said.getvalue()
_said = io.StringIO()
with contextlib.redirect_stderr(_said):
    render_svg(data({"day": [float(i) for i in builtins.range(40)],
                     "v": [float(i % 7) for i in builtins.range(40)]}, name="one")
               + line + x(col.day) + y(col.v))
assert _said.getvalue() == "", _said.getvalue()
# A split narrows the question rather than ending it: two flowers of one
# species share each measurement, so `color(species)` alone still zigzags.
_long = {"m": ["a", "b"] * 4, "cm": [1.0, 2.0, 1.5, 2.5, 3.0, 1.0, 3.5, 1.5],
         "species": ["s"] * 4 + ["v"] * 4,
         "flower": ["f1", "f1", "f2", "f2", "f3", "f3", "f4", "f4"]}
_said = io.StringIO()
with contextlib.redirect_stderr(_said):
    render_svg(data(_long, name="long") + line + x(col.m) + y(col.cm) + color(col.species))
assert "within each series `color(species)` makes" in _said.getvalue(), _said.getvalue()
_said = io.StringIO()
with contextlib.redirect_stderr(_said):
    render_svg(data(_long, name="long") + line + x(col.m) + y(col.cm) + color(col.species)
               + group(col.flower))
assert "before it moves to the next value" not in _said.getvalue(), _said.getvalue()
# A rank stored as text turns a line, joined rank by rank; with one row per
# year in each series, the note offers `path`, which keeps the table's order.
_ranks = {"year": [1.0, 2.0, 3.0] * 2, "rank": ["1st", "2nd", "1st", "2nd", "1st", "2nd"],
          "country": ["a"] * 3 + ["b"] * 3}
_said = io.StringIO()
with contextlib.redirect_stderr(_said):
    render_svg(data(_ranks, name="ranks") + line + x(col.year) + y(col.rank) + color(col.country))
assert "in the order the table holds them, use `path`" in _said.getvalue(), _said.getvalue()
# Turned, the rows at one rank run straight along it, so the note claims no zigzag.
assert "zigzag" not in _said.getvalue(), _said.getvalue()
ok("an area through rows at one x says it zigzags")


# --- A summarized point on its side ------------------------------------------
# With the category on `y` it summarizes along `x`, one dot per category, where
# it drew every row. The same block runs in all four bindings.
_side = {"life": [40.0, 50.0, 60.0, 45.0, 55.0, 65.0], "year": ["a", "a", "a", "b", "b", "b"]}
assert render_svg(data(_side, name="side") + point * median + x(col.life)
                  + y(col.year)).count("<circle") == 2
ok("a summarized point lies on its side as a bar does")


# --- A flow band draws the pattern its legend shows --------------------------
# The legend drew the hatch while every band stayed solid. The same block runs
# in all four bindings.
_fl = {"a": ["p", "p", "q", "q"], "b": ["u", "v", "u", "v"], "n": [3.0, 2.0, 4.0, 1.0]}
_svg = render_svg(data(_fl, name="fl") + ribbon * flow(col.a, col.b) + y(col.n) + pattern(col.a))
assert re.search(r'<path d="M [^"]*" fill="url\(#', _svg), "no band takes a hatch"
ok("a flow band draws the pattern its legend shows")


# --- A legend keys only the categories the plot colored ----------------------
# A flow that left a category's rows out drew no band for it, and keyed it
# anyway. The same block runs in all four bindings.
_gone = {"a": ["p", "p", "q", "gone"], "b": ["u", "v", "u", None], "n": [3.0, 2.0, 4.0, 5.0]}
with contextlib.redirect_stderr(io.StringIO()):
    _svg = render_svg(data(_gone, name="gone") + ribbon * flow(col.a, col.b) + y(col.n) + color(col.a))
assert ">gone</text>" not in _svg and ">q</text>" in _svg
ok("a legend keys only the categories the plot colored")


# --- An empty label under `repel` ---------------------------------------------
# It names nothing: no text and no leader line, where it drew a leader to
# nothing. The same block runs in all four bindings.
_emp = {"x": [float(i % 4) for i in builtins.range(12)],
        "y": [(i // 4) * 0.2 for i in builtins.range(12)],
        "lab": ["named"] + [""] * 11}
_svg = render_svg(data(_emp, name="emp") + point + x(col.x) + y(col.y) + text * repel + label(col.lab))
assert _svg.count('stroke-width="0.7"') <= 1 and "></text>" not in _svg
ok("an empty label under repel draws no text and no leader")


# --- A pattern key beside another color column --------------------------------
# It takes neutral ink, not the color map's first hue. The same block runs in
# all four bindings.
_pk = {"c": ["a", "a", "b", "b"], "sex": ["m", "f", "m", "f"], "kept": ["yes", "no", "no", "yes"],
       "n": [3.0, 2.0, 4.0, 1.0]}
_svg = render_svg(data(_pk, name="pk") + bar * sum * dodge + x(col.c) + y(col.n) + color(col.sex)
                  + pattern(col.kept))
assert "#3c3c46" in _svg.split("Kept")[1]
ok("a pattern key beside another color column takes neutral ink")


# --- A facet panel reads the whole layer's size scale ----------------------------
# The one the legend decodes, so the low panel's largest dot is not drawn at the
# largest size. The same block runs in all four bindings.
_sh = {"x": [1.0, 2.0, 3.0, 1.0, 2.0, 3.0], "y": [1.0, 2.0, 3.0, 2.0, 3.0, 4.0],
       "n": [1.0, 2.0, 3.0, 10.0, 20.0, 30.0], "g": ["low"] * 3 + ["high"] * 3}
def _radii(svg):
    return sorted(re.findall(r'<circle[^>]* r="([^"]*)"', svg))
_whole = _radii(render_svg(data(_sh, name="sh") + point + x(col.x) + y(col.y) + size(col.n)))
_faceted = _radii(render_svg(data(_sh, name="sh") + point + x(col.x) + y(col.y) + size(col.n)
                             | facet(col.g)))
assert len(_whole) == 9 and _whole == _faceted, (_whole, _faceted)
ok("a facet panel reads the whole layer's size scale")


# --- A size key under a summary reads the summaries -----------------------------
# A dot is sized by its group's mean, so the key decodes the means rather than the
# raw column. The same block runs in all four bindings.
_sk = render_svg(data({"g": ["a", "a", "b", "b"], "v": [10.0, 30.0, 50.0, 70.0]}, name="sk")
                 + point * mean + x(col.g) + y(col.v) + size(col.v))
# The key's top row and the axis's top tick both read 60; the raw column's ends,
# 10 and 70, appear nowhere.
assert _sk.count(">60</text>") == 2 and ">10</text>" not in _sk and ">70</text>" not in _sk
ok("a size key under a summary reads the summaries")


# --- A legend too wide for its plot --------------------------------------------
# Left out and said, where the panel of a thin plot went to a negative width in
# silence. The same block runs in all four bindings.
_lw = {"x": [1.0, 2.0, 3.0, 4.0], "y": [1.0, 2.0, 3.0, 4.0],
       "g": ["a long category", "another long one", "a", "b"]}
_said = io.StringIO()
with contextlib.redirect_stderr(_said):
    _svg = render_svg((data(_lw, name="lw") + point + x(col.x) + y(col.y))
                      | (data(_lw, name="lw") + point + x(col.x) + y(col.y) + color(col.g)
                         + theme(width=150)))
assert "`G` legend needs" in _said.getvalue() and ">G</text>" not in _svg, _said.getvalue()
ok("a legend too wide for its plot is left out and said")

# --- A legend left out for height gives its width back -------------------------
# The panel takes the whole width, as the plot with no key does, and the note
# names the channel to turn off. Only a plot in an arrangement hears about the
# arrangement. The same block runs in all four bindings.
_lt = {"x": [float(i) for i in builtins.range(1, 151)],
       "y": [float(i % 7) for i in builtins.range(1, 151)],
       "g": [f"place number {i}" for i in builtins.range(1, 151)]}
_said = io.StringIO()
with contextlib.redirect_stderr(_said):
    _keyed = render_svg(data(_lt, name="lt") + point + x(col.x) + y(col.y) + color(col.g))
_plain = render_svg(data(_lt, name="lt") + point + x(col.x) + y(col.y))
_clip = lambda svg: re.search(r"<clipPath[^>]*><rect([^>]*)>", svg).group(1)
assert _clip(_keyed) == _clip(_plain), (_clip(_keyed), _clip(_plain))
assert "Set `legend` to false in `color(g)`" in _said.getvalue(), _said.getvalue()
assert "arrangement" not in _said.getvalue() and ">G</text>" not in _keyed, _said.getvalue()
ok("a legend left out for height gives its width back")


# --- A y name follows a panel a shared column moved ------------------------------
# In `(a | b) / c` with `c` sharing a column with `b`, the page moves `c`'s panel
# to run under `b`; its name stayed at the cell's edge, 450px away. The same block
# runs in all four bindings.
_yn = {"speed": [4.0, 7.0, 8.0, 12.0, 15.0, 18.0, 20.0, 24.0],
       "dist": [2.0, 4.0, 16.0, 24.0, 36.0, 56.0, 64.0, 120.0]}
_svg = render_svg(((data(_yn, name="yn") + point + x(col.dist) + y(col.speed))
                   | (data(_yn, name="yn") + point + x(col.speed) + y(col.dist)))
                  / (data(_yn, name="yn") + bar * bin + x(col.speed)))
_at = re.search(r'rotate\(-90 ([0-9.]+) [^)]*\)[^>]*>Count</text>', _svg)
assert _at and float(_at.group(1)) > 300, _at
ok("a y name follows a panel a shared column moved")


# --- A folded facet sharing a column keeps its width ----------------------------
# Two of them stacked on a shared column were each squeezed into one column's
# width, the rest of the cell empty. The same block runs in all four bindings.
_fw = {"speed": [4.0, 7.0, 8.0, 12.0, 15.0, 18.0], "dist": [2.0, 4.0, 16.0, 24.0, 36.0, 56.0],
       "g": ["a", "b", "c", "a", "b", "c"]}
_svg = render_svg((data(_fw, name="fw") + point + x(col.speed) + y(col.dist) | facet(col.g, wrap=2))
                  / (data(_fw, name="fw") + point + x(col.speed) + y(col.speed)
                     | facet(col.g, wrap=2)))
_reach = [builtins.max(float(a) + float(w) for a, w in re.findall(
              r'<clipPath id="[^"]*"><rect x="([^"]*)" y="[^"]*" width="([^"]*)"', cell))
          for cell in _svg.split("<svg ")[2:]]
assert len(_reach) == 2 and builtins.min(_reach) > 600, _reach
ok("a folded facet sharing a column keeps its width")


# --- A trailing data() is refused --------------------------------------------------
# No mark comes after it to read its table, where the plot drew as though it had
# never been written. A description of the plot still prints. The same block runs
# in all four bindings.
_actuals = {"year": [2019.0, 2020.0, 2021.0], "sales": [1.0, 2.0, 3.0]}
_forecast = {"year": [2024.0, 2025.0], "sales": [6.0, 7.0]}
_trailing = (data(_actuals, name="actuals") + x(col.year) + y(col.sales) + line + point
             + data(_forecast, name="forecast"))
try:
    render_svg(_trailing)
    raise AssertionError("a trailing data() drew")
except GogError as refusal:
    assert "`data(forecast)` ends the sentence" in str(refusal), refusal
assert "line + point" in repr(_trailing)
ok("a trailing data() is refused")


# --- A plot-wide channel every mark overrides is refused ---------------------------
# It reaches nothing, where it drew as though it had never been written. The same
# block runs in all four bindings.
_ov = {"gdp": [1.0, 2.0, 3.0], "life": [4.0, 5.0, 6.0], "pop": [7.0, 8.0, 9.0]}
try:
    render_svg(data(_ov, name="ov") + x(col.gdp) + y(col.life) + size(col.pop) + point
               + size(col.life))
    raise AssertionError("a plot-wide channel every mark overrides drew")
except GogError as refusal:
    assert "`point` maps `size(life)`" in str(refusal) and "reaches none of them" in str(refusal), \
        refusal
ok("a plot-wide channel every mark overrides is refused")


# --- A nest refuses the settings of an axis ------------------------------------------
# It has no axes, where each setting was accepted and drew the same bytes as the
# sentence without it. The same block runs in all four bindings.
_nt = {"g": ["a", "b", "c"], "v": [3.0, 2.0, 1.0]}
def _nest_said(p):
    try:
        render_svg(p)
        return ""
    except GogError as refusal:
        return str(refusal)
assert "`theme(grid = )`" in _nest_said(
    data(_nt, name="nt") + bar * sum + y(col.v) + color(col.g) + nest() + theme(grid="both"))
assert "`y(v, tick_count = 3)`" in _nest_said(
    data(_nt, name="nt") + bar * sum + y(col.v, tick_count=3) + color(col.g) + nest())
assert "under `bar * sum`" in _nest_said(
    data(_nt, name="nt") + bar * sum + y(col.v, limits=(0, 10)) + color(col.g) + nest())
ok("a nest refuses the settings of an axis")


# --- order() with no column is refused by name -------------------------------------
# `order(desc=True)` alone raised Python's missing-argument error. The refusal names
# the spelling that runs a category axis backward. The same block runs in all four
# bindings.
for _call, _said in [(lambda: order(desc=True), "`order(desc=True)` names no column"),
                     (lambda: order(), "`order()` names no column")]:
    try:
        _call()
        raise AssertionError("order() with no column built")
    except GogError as refusal:
        assert _said in str(refusal) and "col.<category>" in str(refusal), refusal
ok("order() with no column is refused by name")

# --- a channel with no column is refused by name -----------------------------------
# `y(limits=(0, 60))` raised Python's missing-argument error, while R's sent an empty
# name the engine drew. Refused toward the column the setting belongs beside. The
# same block runs in all four bindings.
def _said(call):
    try:
        call()
    except GogError as refusal:
        return str(refusal)
    raise AssertionError("a channel with no column built")
_text = _said(lambda: y(limits=(0, 60)))
assert "`y()` names no column" in _text and "`y(col.count, limits=(0, 60))`" in _text \
    and "leave `y()` out" in _text, _text
assert "`x(col.life, limits=(0, 90))`" in _said(lambda: x(scale="log"))
for _atom, _call in [("color", color), ("group", group), ("label", label), ("facet", facet)]:
    assert f"`{_atom}()` names no column" in _said(_call), _atom
ok("a channel with no column is refused by name")

# --- a marginal density keeps the scatter's own extent ------------------------------
# A density's tails reach three bandwidths past its rows, and composed over a scatter
# they stretched the scatter's shared axis below zero. Four bindings, one block.
_cars = {"speed": [4.0, 7.0, 8.0, 12.0, 15.0, 18.0, 20.0, 24.0],
         "dist": [2.0, 4.0, 16.0, 24.0, 36.0, 56.0, 64.0, 120.0]}
_page = render_svg((data(_cars, name="cars") + line * density + x(col.speed))
                   / (data(_cars, name="cars") + point + x(col.speed) + y(col.dist)))
assert ">25</text>" in _page and ">30</text>" not in _page, "the axis was stretched"
assert ">-" not in _page and ">\u2212" not in _page, "the axis was stretched below zero"
assert '-rows"><rect' in _page, "the curve should be drawn over its rows alone"
ok("a marginal density keeps the scatter's own extent")

# --- a stated floor starts the density at 0 -----------------------------------------
# `x(col.v, limits=(0, None))` is the floor: the curve starts at 0, corrected there,
# where without it the tail runs below 0. Four bindings, one block.
import re as _re2
def _start(svg):
    zero = float(_re2.search(r'<text x="([0-9.]+)"[^>]*>0</text>', svg).group(1))
    first = float(_re2.search(r'<polyline points="([0-9.]+),', svg).group(1))
    return first - zero
_d = {"v": [0.5, 1.0, 1.5, 2.0, 3.0, 5.0, 8.0]}
assert abs(_start(render_svg(data(_d, name="d") + line * density + x(col.v, limits=(0, None))))) < 0.01
assert _start(render_svg(data(_d, name="d") + line * density + x(col.v))) < -1
ok("a stated floor starts the density at 0")

# --- a meridian rule follows the meridian on an Equal Earth map ----------------------
# Drawn through the projection, so it bends toward the poles as the meridian does; it
# was a straight vertical line. Mercator keeps it straight. Four bindings, one block.
import re as _re
_places = {"lon": [0.0, 150.0, -150.0, 0.0, 0.0], "lat": [0.0, 0.0, 0.0, 60.0, -60.0]}
def _meridian(p):
    return render_svg(data(_places, name="places") + point + x(col.lon) + y(col.lat)
                      + data({"lon": [90.0]}, name="mer") + rule
                      + style(color="firebrick") + map(preserve=p))
_curve = r'<polyline points="[^"]*" fill="none" stroke="firebrick"'
assert _re.search(_curve, _meridian("area")), "the meridian should bend"
assert not _re.search(_curve, _meridian("angle")), "a Mercator meridian is straight"
ok("a meridian rule follows the meridian on an Equal Earth map")

# --- a still layer in a played cube is drawn once ------------------------------------
# Under the moments when written before every played layer, as on a flat plot. Four
# bindings, one block.
_dots = {"x": [1.0, 2.0, 3.0, 4.0], "y": [1.0, 3.0, 2.0, 4.0], "z": [2.0, 1.0, 4.0, 3.0],
         "year": [1957.0, 1957.0, 1962.0, 1962.0]}
_cube = render_svg(data(_dots, name="dots") + x(col.x) + y(col.y) + z(col.z) + space()
                   + point + style(color="firebrick") + point + play(col.year))
assert _cube.count('fill="firebrick"') == 4, "the still layer should be drawn once"
ok("a still layer in a played cube is drawn once")

# --- text maps size and opacity and stands in the cube --------------------------------
# A mapped size runs from 8 to 24 px, as `point`'s radius runs from 3 to 12; the line
# that parts a group-only pile is the panel's own color. Four bindings, one block.
_m = {"g": [1.0, 2.0, 3.0], "s": [3.0, 1.0, 2.0], "b": [10.0, 20.0, 30.0], "who": ["a", "b", "c"]}
_sized = render_svg(data(_m, name="m") + text + x(col.g) + y(col.s) + label(col.who) + size(col.b))
assert _re.search(r'font-size="24.0" fill="[^"]*" fill-opacity="1.000">c</text>', _sized)
assert _re.search(r'font-size="8.0" fill="[^"]*" fill-opacity="1.000">a</text>', _sized)
_faded = render_svg(data(_m, name="m") + text + x(col.g) + y(col.s) + label(col.who) + opacity(col.b))
assert 'fill-opacity="0.950">c</text>' in _faded
_cube = render_svg(data(_m, name="m") + point + text + x(col.g) + y(col.s) + z(col.b)
                   + label(col.who) + space())
assert ">b</text>" in _cube, "text should stand in the cube"
_q = {"q": ["Q1", "Q1", "Q2", "Q2"], "k": ["r", "o", "r", "o"], "v": [4.0, 3.0, 5.0, 6.0]}
_pile = render_svg(data(_q, name="q") + bar * stack + x(col.q) + y(col.v) + group(col.k)
                   + theme(background="linen"))
assert 'stroke="linen"' in _pile, "the pile's line should be the panel's color"
ok("text maps size and opacity and stands in the cube; a pile's line is the panel's color")

# `order()` ranks a category by the layer's statistic over all of its rows, never by
# one piece of a split. `a` totals 11 from a first piece of 1 and `b` totals 6 from a
# first piece of 5, so ranking by the first piece put `b` first.
_split = {"g": ["a", "a", "b", "b"], "era": ["e1", "e2", "e1", "e2"],
          "v": [1.0, 10.0, 5.0, 1.0]}


def _tick_x(svg: str, name: str) -> float:
    end = svg.index(f">{name}</text>")
    start = svg.rindex('<text x="', 0, end) + len('<text x="')
    return float(svg[start:].split('"')[0])


_split_svg = render_svg(data(_split, name="split") + bar * sum + x(col.g) + y(col.v)
                        + color(col.era) + order(col.v, desc=True))
assert _tick_x(_split_svg, "a") < _tick_x(_split_svg, "b"), "ranked by one piece of the split"
ok("order() ranks a split category by its whole statistic")


# --- A nest refuses layers that pack different rows --------------------------------
# A summed layer beside a plain one lays out two sets of regions, and the names
# landed in other groups' regions. The same block runs in all four bindings.
_pk2 = {"g": ["a", "a", "b", "c"], "v": [3.0, 1.0, 2.0, 1.0]}
try:
    render_svg(data(_pk2, name="pk2") + bar * sum + y(col.v) + color(col.g) + text
               + label(col.g) + nest())
    raise AssertionError("a summed layer beside a plain one drew")
except GogError as refusal:
    assert "`bar * sum` packs one region per group" in str(refusal), refusal
ok("a nest refuses layers that pack different rows")


# --- A size on a layout's degree draws its key -------------------------------------
# A layout makes `degree`, so the table does not hold it, and nodes sized by it drew
# no key. The same block runs in all four bindings.
_hub = {"a": ["Hub"] * 4, "b": ["p", "q", "r", "s"]}
assert ">Degree</text>" in render_svg(data(_hub, name="hub") + edge * layout(col.a, col.b)
                                      + point * layout(col.a, col.b) + size(col.degree) + network())
ok("a size on a layout's degree draws its key")


# --- A key takes its layer's set opacity -------------------------------------------
# Areas drawn at 1.0 were keyed at 0.82, paler than the bands they name. The same
# block runs in all four bindings.
_op = {"x": [1.0, 2.0, 1.0, 2.0], "y": [1.0, 2.0, 2.0, 3.0], "g": ["a", "a", "b", "b"]}
_svg = render_svg(data(_op, name="op") + area + x(col.x) + y(col.y) + color(col.g) + style(opacity=1))
assert 'fill-opacity="1.000"' in _svg.split(">G</text>")[1]
ok("a key takes its layer's set opacity")


# --- A histogram's end bars are drawn whole -----------------------------------------
# At three bins the first bar started at x = -78 and the panel cut 40% of it away.
# The same block runs in all four bindings.
_hv = {"v": [float(i % 17) * 1.3 for i in builtins.range(40)]}
_bars = re.findall(r'<rect x="([-0-9.]+)" y="[-0-9.]+" width="([0-9.]+)" height="[0-9.]+" fill="#4e79a7"',
                   render_svg(data(_hv, name="hv") + bar * bin(3) + x(col.v)))
assert len(_bars) == 3 and all(float(a) >= 0 and float(a) + float(w) <= 800 for a, w in _bars), _bars
ok("a histogram's end bars are drawn whole")


# --- A flow's count axis is ticked over its whole range ------------------------------
# Two stages labeled 500 / 1000 / 1500 and left out 0 and 2000. The same block runs
# in all four bindings.
_ft = {"a": ["p", "p", "q", "q"], "b": ["u", "v", "u", "v"], "n": [900.0, 500.0, 300.0, 500.0]}
_svg = render_svg(data(_ft, name="ft") + ribbon * flow(col.a, col.b) + y(col.n))
assert ">0</text>" in _svg and ">2K</text>" in _svg
ok("a flow's count axis is ticked over its whole range")


# --- Only a flat plot offers its axes to a page ---------------------------------------
# Two stacked map projections each label their own longitude, where the top one was
# read against the bottom one's. The same block runs in all four bindings.
_mp = {"lon": [-150.0, -20.0, 60.0, 150.0], "lat": [-40.0, 10.0, 30.0, 60.0]}
_svg = render_svg((data(_mp, name="mp") + point + x(col.lon) + y(col.lat) + map(preserve="area"))
                  / (data(_mp, name="mp") + point + x(col.lon) + y(col.lat) + map()))
assert _svg.count(">0\u00b0</text>") == 4, _svg.count(">0\u00b0</text>")
ok("only a flat plot offers its axes to a page")


# --- A map's meridians are the curves its projection makes ----------------------------
# Equal Earth bends them and Mercator keeps them straight; both were drawn straight.
# The same block runs in all four bindings.
_mt = {"lon": [176.0, 180.0, 186.0, 178.0], "lat": [-38.0, -20.0, -15.0, -30.0]}
_curve = re.compile(r'<polyline points="[^"]*" fill="none"/>')
assert _curve.search(render_svg(data(_mt, name="mt") + point + x(col.lon) + y(col.lat) + map()))
assert not _curve.search(render_svg(data(_mt, name="mt") + point + x(col.lon) + y(col.lat)
                                    + map(preserve="angle")))
ok("a map's meridians are the curves its projection makes")


# --- A globe's labels are clipped by the panel, not the disk --------------------------
# A name beside a place near the limb lost its last letters. The same block runs in
# all four bindings.
_gl = {"lon": [-150.0, 10.0], "lat": [61.0, 50.0], "name": ["Anchorage", "Frankfurt"]}
_svg = render_svg(data(_gl, name="gl") + point + x(col.lon) + y(col.lat) + text + label(col.name)
                  + globe())
# Frankfurt faces the default view; Anchorage is behind the sphere.
assert ">Frankfurt</text>" in _svg
_groups = re.findall(r'<g clip-path="url\(#[^)]*\)', _svg.split(">Frankfurt</text>")[0])
assert _groups and "-labels)" in _groups[-1], _groups[-1:]
ok("a globe's labels are clipped by the panel, not the disk")


# --- A cube's floor names every category ----------------------------------------------
# A name that met its neighbor was dropped at once, as a number is, and "Americas"
# went missing. The same block runs in all four bindings.
_conts = ["Asia", "Europe", "Africa", "Americas", "Oceania"]
_cf = {"life": [40.0 + i % 43 for i in builtins.range(60)],
       "continent": [_conts[i % 5] for i in builtins.range(60)]}
_svg = render_svg(data(_cf, name="cf") + bar * bin(12) + x(col.life) + y(col.continent) + space())
assert all(f">{k}</text>" in _svg for k in _conts), [k for k in _conts if f">{k}</text>" not in _svg]
ok("a cube's floor names every category")


# --- Zero is written 0 on a thousands axis ---------------------------------------------
# 0K and 0M read as a quantity where there is none. The same block runs in all four
# bindings.
_zk = render_svg(data({"g": ["a", "b", "c"], "v": [1200.0, 2500.0, 4100.0]}, name="zk")
                 + bar + x(col.g) + y(col.v))
assert ">0</text>" in _zk and ">0K</text>" not in _zk
ok("zero is written 0 on a thousands axis")


# --- An unmapped layer beside a color legend is neutral --------------------------------
# In the palette's first hue it read as the legend's first category. A texture
# legend's swatches take the ink their marks take. The same block runs in all four
# bindings.
_nt = {"x": [1.0, 2.0, 3.0, 4.0], "y": [1.0, 3.0, 2.0, 4.0], "g": ["a", "b", "a", "b"]}
_svg = render_svg(data(_nt, name="nt") + x(col.x) + y(col.y) + point + color(col.g) + line)
assert re.search(r'<polyline [^>]*stroke="#3c3c46"', _svg)
_svg = render_svg(data(_nt, name="nt") + x(col.x) + y(col.y) + point + line)
assert re.search(r'<polyline [^>]*stroke="#4e79a7"', _svg)
_nb = {"a": ["p", "q", "r"], "b": [3.0, 5.0, 4.0], "g": ["u", "v", "w"]}
_svg = render_svg(data(_nb, name="nb") + bar + x(col.a) + y(col.b) + pattern(col.g)
                  + style(color="firebrick"))
assert "#4e79a7" not in _svg
ok("an unmapped layer beside a color legend is neutral")


# --- A polar step draws its closing jump ------------------------------------------------
# On a wrapped angle the last category is adjacent to the first, so the value
# changes at the first spoke as it does at every other. The same block runs in all
# four bindings.
_svg = render_svg(data({"g": ["a", "b", "c", "d"], "v": [1.0, 4.0, 2.0, 3.0]}, name="ps")
                  + step + x(col.g) + y(col.v) + polar())
assert 'Z" stroke=' in _svg
ok("a polar step draws its closing jump")


# --- A stated angle domain is the whole turn -------------------------------------------
# The bins are cut on it and the axis is not widened past it, so 0 is at the top.
# The same block runs in all four bindings.
_svg = render_svg(data({"deg": [2.6 + i * 9.2 for i in builtins.range(40)]}, name="sd")
                  + bar * bin + x(col.deg, limits=(0, 360)) + polar())
assert 'text-anchor="middle">0</text>' in _svg
ok("a stated angle domain is the whole turn")


# --- A written value outside a stated domain is left out -------------------------------
# A count of 3 has no place on `y(count, limits = (0, 2))`, where it was drawn cut
# off at the top. The same block runs in all four bindings.
_svg = render_svg(data({"g": ["a", "a", "a", "b"]}, name="wo") + bar * count + x(col.g)
                  + y(col.count, limits=(0, 2)))
assert len(re.findall(r'<rect[^>]*fill="#4e79a7"', _svg)) == 1
ok("a written value outside a stated domain is left out")


# --- A color limit judges the value a transform computes --------------------------------
# On `color`, `size` and `opacity` as on an axis, and never the rows behind it: a mean
# of 40 was drawn as a mean of 20, because a row of 100 was cut first. The same block
# runs in all four bindings.
_rows = data({"g": ["a", "a", "a", "a", "b", "b"], "h": ["k"] * 6,
              "v": [10.0, 20.0, 30.0, 100.0, 50.0, 60.0]}, name="cl")
_means = data({"g": ["a", "b"], "h": ["k"] * 2, "v": [40.0, 55.0]}, name="cm")
def _cells(p):
    heard = io.StringIO()
    with warnings.catch_warnings(record=True) as told, contextlib.redirect_stderr(heard):
        warnings.simplefilter("always")
        svg = render_svg(p + x(col.g) + y(col.h))
    return (re.findall(r"<rect[^>]*crispEdges[^>]*>", svg),
            heard.getvalue() + " ".join(str(w.message) for w in told))
_drawn, _told = _cells(_rows + zone * mean + color(col.v, limits=(0, 60)))
assert len(_drawn) == 2 and _told == "", _told
assert _drawn == _cells(_means + zone + color(col.v, limits=(0, 60)))[0]
_drawn, _told = _cells(_rows + zone * mean + color(col.v, limits=(45, 60)))
assert len(_drawn) == 1 and "leaves out 1 of 2 computed values" in _told, _told
try:
    _cells(_rows + zone * mean + color(col.v, limits=(70, 90)))
    raise AssertionError("color limits no mean meets should be refused")
except GogError as refusal:
    assert "leaves nothing to draw" in str(refusal), refusal
ok("a color limit judges the value a transform computes")


# --- A value past the limits takes the end it passed ------------------------------------
# `outside="end"` keeps it, painted as that end, and the legend marks the end. It needs
# limits, and a channel that measures. The same block runs in all four bindings.
_four = data({"a": [1, 2, 3, 4], "v": [0.0, 10.0, 100.0, 200.0]}, name="ov")
_past = _four + point + x(col.a) + y(col.a)
_svg = render_svg(_past + color(col.v, limits=(10, 100), outside="end"))
_inks = re.findall(r'<circle[^>]*fill="(#[0-9a-f]{6})"', _svg)
assert len(_inks) == 4 and _inks[0] == _inks[1] != _inks[2] == _inks[3], _inks
assert ">≤ 10<" in _svg and ">≥ 100<" in _svg
for _call, _words in [
        (lambda: render_svg(_past + color(col.v, outside="end")), "so no value is outside"),
        (lambda: render_svg(_four + point + x(col.a, limits=(1, 3), outside="end") + y(col.a)),
         "a value it does not have"),
        (lambda: color(col.v, limits=(1, 2), outside="clip"), 'is "end" or "drop"')]:
    try:
        _call()
        raise AssertionError(f"should be refused: {_words}")
    except GogError as refusal:
        assert _words in str(refusal), refusal
ok("a value past the limits takes the end it passed, and the legend says so")


# --- A scale in classes -------------------------------------------------------------------
# `levels` and `at` cut a color, a size or an opacity. A color's legend is a strip in steps
# with each cut's value where the color changes, and the other two draw each class beside
# its range of values. One column cut alike on two of them has one legend. The same block
# runs in all four bindings.
import datetime as _dt
_t = data({"a": [1, 2, 3, 4, 5, 6], "v": [3.3, 9.9, 10.0, 18.0, 31.0, 49.6],
           "day": [_dt.date(2024, 1, 10) + _dt.timedelta(days=d) for d in (0, 20, 40, 60, 80, 100)]}, name="cl")
_cut = _t + point + x(col.a) + y(col.a)
_ink = lambda svg: re.findall(r'<circle[^>]*fill="(#[0-9a-f]{6})"', svg)
_key = lambda svg: re.findall(r">([^<>]+)</text>", svg)
_round = render_svg(_cut + color(col.v, levels=5))
_inks = _ink(_round)
assert len(set(_inks)) == 4 and _inks[0] == _inks[1] != _inks[2] == _inks[3], _inks
assert _key(_round)[-6:] == ["50", "40", "30", "20", "10", "0"], _key(_round)
assert "linearGradient" not in _round
assert _key(render_svg(_cut + color(col.v, at=[10, 30])))[-3:] == ["V", "30", "10"]
assert len(set(_ink(render_svg(_cut + color(col.v, at=10))))) == 2
assert _key(render_svg(_cut + color(col.day, at=_dt.date(2024, 3, 1))))[-1] == "2024-03-01"
_sized = render_svg(_cut + size(col.v, at=[10, 30]))
_r = re.findall(r'<circle[^>]* r="([0-9.]+)', _sized)
assert _r[0] == _r[1] != _r[2] == _r[3] != _r[4] and _r[6:] == [_r[0], _r[2], _r[4]], _r
_ranges = ["V", "&lt; 10", "10 to 30", "≥ 30"]
assert _key(_sized)[-4:] == _ranges, _key(_sized)
assert _key(render_svg(_cut + opacity(col.v, levels=5)))[-5:] == \
    ["0 to 10", "10 to 20", "20 to 30", "30 to 40", "40 to 50"]
_one = render_svg(_cut + color(col.v, at=[10, 30]) + size(col.v, at=[10, 30]))
_inks = _ink(_one)
assert _key(_one)[-4:] == _ranges and _key(_one).count("V") == 1, _key(_one)
assert _inks[6:] == [_inks[0], _inks[2], _inks[4]], _inks
for _call, _words in [
        (lambda: render_svg(_cut + color(col.v, levels=3, at=10)), "takes `levels` or `at`, not both"),
        (lambda: render_svg(_t + point + x(col.a, levels=3) + y(col.a)), "nothing to cut into classes"),
        (lambda: render_svg(_cut + play(col.a, at=3)), "no range along it to cut into classes"),
        (lambda: color(col.v, levels=2.5), "one positive whole number"),
        (lambda: color(col.v, at="ten"), "one or more numbers")]:
    try:
        _call()
        raise AssertionError(f"should be refused: {_words}")
    except GogError as refusal:
        assert _words in str(refusal), refusal
ok("a scale in classes prints its cuts or its ranges, once for one column")


# --- A banded crater leaves its middle to the bands below ------------------------------
# Each level is one region with its rings under even-odd, so a crater's middle is not
# painted as its highest band. The same block runs in all four bindings.
_r = [3 + 0.25 * math.sin(1.3 * i) for i in builtins.range(300)]
_ring = {"a": [_r[i] * math.cos(0.37 * i) for i in builtins.range(300)],
         "b": [_r[i] * math.sin(0.37 * i) for i in builtins.range(300)]}
_svg = render_svg(data(_ring, name="ring") + zone * density(levels=6) + x(col.a) + y(col.b))
assert 'fill-rule="evenodd"' in _svg and "<polygon" not in _svg
ok("a banded crater leaves its middle to the bands below")


# --- A zone that reads its positions checks their columns ------------------------------
# `zone * density` with a misspelled `y` drew an empty panel in silence, where `point`
# refuses it. The same block runs in all four bindings.
_zt = {"a": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0], "b": [2.0, 1.0, 4.0, 3.0, 6.0, 5.0]}
try:
    render_svg(data(_zt, name="zt") + zone * density + x(col.a) + y(col.bb))
    raise AssertionError("a zone * density with a missing column drew")
except GogError as refusal:
    assert "`y(bb)` refers to a column that is not in the data" in str(refusal), refusal
ok("a zone that reads its positions checks their columns")


# --- A plot that gives up its y axis keeps no margin under a shared x ------------------
# In `top / (left | right)`, `right` gives its y axis to `left` and shares its x with
# `top`, and it kept a blank strip where the axis would have been. The same block runs
# in all four bindings.
_gt = {"u": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0], "v": [0.0012, 0.0031, 0.0054, 0.0087, 0.0102, 0.014],
       "w": [3.0, 1.0, 4.0, 1.0, 5.0, 9.0]}
_left = data(_gt, name="gt") + point + x(col.w) + y(col.v)
_right = data(_gt, name="gt") + point + x(col.u) + y(col.v)
_top = data(_gt, name="gt") + bar * bin + x(col.u)
def _last_panel(svg):
    return re.search(r'<clipPath[^>]*><rect x="([^"]*)"', svg.split("<svg ")[-1]).group(1)
# To a hundredth of a pixel: the edge is written at full precision, and the room
# kept for the first x label reaches it by two sums whose last bits can differ.
assert abs(float(_last_panel(render_svg(_top / (_left | _right))))
           - float(_last_panel(render_svg(_left | _right)))) < 0.01
ok("a plot that gives up its y axis keeps no margin under a shared x")


# --- The title follows a panel a ratio shortened ----------------------------------------
# Left at the top of the rectangle, it stood far over a map set beside a globe. The
# same block runs in all four bindings.
_svg = render_svg(data({"u": [1.0, 2.0, 3.0, 4.0], "v": [1.0, 2.0, 3.0, 4.0]}, name="tw")
                  + point + x(col.u) + y(col.v) + title("Wide") + theme(ratio=3))
assert float(re.search(r'<text x="[^"]*" y="([^"]*)"[^>]*font-weight="600"', _svg).group(1)) > 100
ok("the title follows a panel a ratio shortened")


# --- An area refused in the cube gets its own direction ---------------------------------
# It said "A `area`" and called `path` "`area` with that sort removed", which is
# `line`'s sentence. The same block runs in all four bindings.
try:
    render_svg(data({"a": [1.0, 2.0, 3.0, 4.0], "b": [2.0, 1.0, 4.0, 3.0], "c": [5.0, 6.0, 7.0, 8.0]},
                    name="az") + x(col.a) + y(col.b) + area + z(col.c))
    raise AssertionError("an area in the cube drew")
except GogError as refusal:
    assert "An `area` in space" in str(refusal) and "draw the area's edge with `path`" in str(refusal), refusal
ok("an area refused in the cube gets its own direction")


# --- save_svg writes the drawing byte for byte ------------------------------------------
# It returns its path, refuses a path not ending in `.svg` toward the same path with
# that ending, and draws before it writes, so a refused plot leaves the file there as
# it was. The same block runs in all four bindings.
_ss = {"a": [1.0, 2.0], "b": [3.0, 4.0]}
_sp = data(_ss, name="ss") + point + x(col.a) + y(col.b)
_spath = os.path.join(tempfile.gettempdir(), "gog-save-svg.svg")
assert save_svg(_sp, _spath) == _spath
with open(_spath, "rb") as _f:
    _sbytes = _f.read()
assert _sbytes == render_svg(_sp).encode("utf-8")
try:
    save_svg(_sp, os.path.join(tempfile.gettempdir(), "life.png"))
    raise AssertionError("a .png path was written")
except GogError as refusal:
    assert 'life.svg")`' in str(refusal), refusal
try:
    save_svg(data(_ss, name="ss") + point + x(col.a) + y(col.missing_col), _spath)
except GogError:
    pass
with open(_spath, "rb") as _f:
    assert _f.read() == _sbytes, "a refused plot changed the file"
os.remove(_spath)
ok("save_svg writes the drawing byte for byte and refuses a wrong ending")


# --- save_json writes what the engine reads ---------------------------------------------
# Only the columns the sentence names, and the engine draws the plot from that file
# byte for byte, an arrangement as well as a plot. It is written even for a plot the
# engine refuses, since that refusal may be the bug being reported. A path not ending
# in `.json` and a value that is not a plot are refused. The same block runs in all
# four bindings.
from gog.render import find_gog_cli as _find_gog_cli  # noqa: E402

_sj = {"a": [1.0, 2.5], "b": [3.0, 4.0], "email": ["as@ex.com", "bj@ex.com"]}
_jp = data(_sj, name="sj") + point + x(col.a) + y(col.b)
_jpath = os.path.join(tempfile.gettempdir(), "gog-save-json.json")


def _drawn_from(path):
    with open(path, "rb") as handle:
        return subprocess.run([_find_gog_cli()], stdin=handle, capture_output=True).stdout


assert save_json(_jp, _jpath) == _jpath
with open(_jpath, "rb") as _f:
    _jbytes = _f.read()
assert b"email" not in _jbytes and b"ex.com" not in _jbytes, "an unnamed column was written"
assert _jbytes.endswith(b"}\n"), "the file should end on one newline"
assert _drawn_from(_jpath) == render_svg(_jp).encode("utf-8")
_jpage = _jp | (data(_sj, name="sj") + bar + x(col.a) + y(col.b))
save_json(_jpage, _jpath)
assert _drawn_from(_jpath) == render_svg(_jpage).encode("utf-8")
save_json(data(_sj, name="sj") + point + x(col.a) + y(col.missing_col), _jpath)
with open(_jpath, "rb") as _f:
    assert b"missing_col" in _f.read(), "a plot the engine refuses was not written"
try:
    save_json(_jp, os.path.join(tempfile.gettempdir(), "life.txt"))
    raise AssertionError("a .txt path was written")
except GogError as refusal:
    assert 'life.json")`' in str(refusal), refusal
try:
    save_json(point, _jpath)
    raise AssertionError("an atom was written as a plot")
except GogError as refusal:
    assert "this is not a plot" in str(refusal), refusal
# A table is not a plot either, for `save_json` and `save_svg` alike.
for _call in (lambda: save_json(_sj, _jpath),
              lambda: save_svg(_sj, os.path.join(tempfile.gettempdir(), "p.svg"))):
    try:
        _call()
        raise AssertionError("a table was written as a plot")
    except GogError as refusal:
        assert "this is not a plot" in str(refusal), refusal
os.remove(_jpath)
ok("save_json writes what the engine reads, and the engine redraws it byte for byte")


# --- save_png writes one picture, and refuses a plot that plays several -----------------
# The size is read from the file's own header (IHDR, bytes 17 to 24), so the test
# measures what was written rather than what was asked for. The same block runs in
# all four bindings.
def _png_size(path):
    with open(path, "rb") as handle:
        head = handle.read(24)
    assert head[:8] == b"\x89PNG\r\n\x1a\n", f"save_png() should write a PNG: {path}"
    return int.from_bytes(head[16:20], "big"), int.from_bytes(head[20:24], "big")


_pt = {"a": [1.0, 2.0, 3.0], "b": [4.0, 6.0, 5.0], "g": ["x", "y", "z"], "yr": [1.0, 2.0, 3.0]}
_pp = data(_pt) + point + x(col.a) + y(col.b) + color(col.g)
_ppath = os.path.join(tempfile.gettempdir(), "gog-save-png.png")
assert save_png(_pp, _ppath) == _ppath
assert _png_size(_ppath) == (1600, 1200), _png_size(_ppath)
save_png(_pp, _ppath, scale=1)
assert _png_size(_ppath) == (800, 600), _png_size(_ppath)
save_png(_pp | (data(_pt) + bar + x(col.g) + y(col.b)), _ppath, scale=1)
assert _png_size(_ppath) == (800, 600), "an arrangement should be one picture"
# A PNG is one picture: a played plot is refused, and the file already at the path
# is left as it was.
with open(_ppath, "rb") as _f:
    _before = _f.read()
try:
    save_png(_pp + play(col.yr), _ppath)
    raise AssertionError("a played plot was written as one picture")
except GogError as refusal:
    assert "a PNG holds one picture, and this plot plays 3 frames of `yr`" in str(refusal), refusal
    assert "`save_gif()` writes every frame" in str(refusal), refusal
with open(_ppath, "rb") as _f:
    assert _f.read() == _before, "a refused save_png() damaged the file already there"
try:
    save_png(_pp, "out/sub/plot.jpg")
    raise AssertionError("a .jpg path was written")
except GogError as refusal:
    assert '"out/sub/plot.png"' in str(refusal), refusal
try:
    save_png(_pt, _ppath)
    raise AssertionError("a table was written as a plot")
except GogError as refusal:
    assert "this is not a plot" in str(refusal), refusal
os.remove(_ppath)
ok("save_png writes one picture at twice the canvas, and refuses a played plot")

# --- save_png refuses a plot of more than a million shapes, toward `zone * bin` ---
# The reader of the SVG stops at a million parts, and its own words named the parser
# ("nodes limit reached"). Five layers of 210,000 rows draw 1,050,000 points, past the
# limit with a fifth of the table one layer would need. No file is written. The same
# block runs in all four bindings.
_mt = {"a": [float(i % 1000) for i in builtins.range(210_000)],
       "b": [float(i // 1000) for i in builtins.range(210_000)]}
_mp = data(_mt) + point + point + point + point + point + x(col.a) + y(col.b)
_mpath = os.path.join(tempfile.gettempdir(), "gog-million.png")
if os.path.exists(_mpath):
    os.remove(_mpath)
try:
    save_png(_mp, _mpath)
    raise AssertionError("a plot of more than a million shapes was written")
except GogError as refusal:
    assert "the plot draws more than a million shapes" in str(refusal), refusal
    assert "`zone * bin` in place of `point`" in str(refusal), refusal
    assert "`save_svg()`" in str(refusal) and "read back" not in str(refusal), refusal
assert not os.path.exists(_mpath), "a refused save_png() wrote a file"
ok("save_png refuses a plot of more than a million shapes, toward `zone * bin`")


# --- subtitle() and caption(): a second line under the title, a line at the foot -------
# The subtitle is the middle size and never bold, so the title stays the first bold
# line; the caption is the smallest size at the canvas's foot. Each is one string,
# written once (a second is refused, tested above), it rides with a facet, and on an
# arrangement it is refused toward the plot it describes. The same block runs in all
# four bindings.
_st = {"a": [1.0, 2.0, 3.0], "b": [4.0, 6.0, 5.0]}
_sp = (data(_st) + point + x(col.a) + y(col.b) + title("Title")
       + subtitle("Sub line") + caption("Source: here"))
_ssvg = render_svg(_sp)


def _line_of(svg, text):
    return [line for line in svg.split("\n") if f">{text}</text>" in line]


_sub = _line_of(_ssvg, "Sub line")
assert len(_sub) == 1 and 'font-size="13"' in _sub[0] and "font-weight" not in _sub[0], _sub
_cap = _line_of(_ssvg, "Source: here")
assert len(_cap) == 1 and 'font-size="11"' in _cap[0] and 'y="592.00"' in _cap[0], _cap
_faceted = render_svg(data({"a": [1.0, 2.0, 3.0, 4.0], "b": [4.0, 3.0, 2.0, 1.0],
                            "g": ["u", "u", "v", "v"]})
                      + point + x(col.a) + y(col.b) | facet(col.g) + caption("Source: here"))
assert ">Source: here</text>" in _faceted, "a caption written after a facet should ride with it"
for _call in (lambda: subtitle(3), lambda: caption(None)):
    try:
        _call()
        raise AssertionError("a subtitle or caption that is not one string was accepted")
    except GogError as refusal:
        assert "needs a string" in str(refusal), refusal
try:
    (_sp | _sp) + subtitle("x")
    raise AssertionError("a subtitle on an arrangement was accepted")
except GogError as refusal:
    assert "`(plot + subtitle('...')) | other_plot`" in str(refusal), refusal
ok("subtitle() is a quieter line under the title and caption() sits at the foot")


# --- decimals, short and percent on an axis and a key ------------------------------------
# A share axis written as a percent, through the measure's own name; an axis written
# short, each tick with its own letter; a key's places; `percent` is true or false;
# and `percent` with `short` is refused. The same block runs in all four bindings.
def _texts(svg):
    return {line.rsplit("</text>", 1)[0].rsplit(">", 1)[1]
            for line in svg.split("\n") if "<text" in line and "</text>" in line}


_ft = {"g": ["a", "a", "b", "b", "b"], "k": ["u", "v", "u", "u", "v"]}
_shares = _texts(render_svg(data(_ft, name="ft") + bar * count * stack(share=True) + x(col.g)
                            + color(col.k) + y(col.count, percent=True)))
assert {"0%", "100%"} <= _shares and "1.0" not in _shares, _shares
_fw = {"a": [0.0, 0.3, 1.6, 0.9], "people": [0.0, 4e5, 1.5e6, 9e5]}
_short = _texts(render_svg(data(_fw, name="fw") + point + x(col.a) + y(col.people, short=True)))
assert {"500K", "1M", "1.5M"} <= _short, _short
_keyed = _texts(render_svg(data(_fw, name="fw") + point + x(col.a) + y(col.people)
                           + color(col.a, decimals=1)))
assert {"1.6", "0.8", "0.0"} <= _keyed, _keyed
try:
    y(col.people, percent="yes")
    raise AssertionError("percent took a string")
except GogError as refusal:
    assert "`percent=` is true or false" in str(refusal), refusal
try:
    render_svg(data(_fw, name="fw") + point + x(col.a) + y(col.people, short=True, percent=True))
    raise AssertionError("percent with short was drawn")
except GogError as refusal:
    assert "asks for both `short` and `percent`" in str(refusal), refusal
ok("an axis and a key write their numbers as decimals, short and percent ask")


# --- A zone's transform refusal says why and lists what a zone takes -------------------
# It was one fixed sentence that called `bounds` refused, though `zone * bounds`
# draws. The same block runs in all four bindings.
try:
    render_svg(data({"a": [1.0, 2.0, 3.0, 4.0], "b": [2.0, 1.0, 4.0, 3.0]}, name="zr")
               + zone * smooth + x(col.a) + y(col.b))
    raise AssertionError("a zone * smooth drew")
except GogError as refusal:
    assert "`smooth` fits a curve along a domain" in str(refusal) and "A zone takes `bin`" in str(refusal), refusal
ok("a zone's transform refusal says why and lists what a zone takes")


# --- A circular tree draws, and `reverse` turns a position around -----------------------
# The same block runs in all four bindings.
_ct = {"g": ["a", "a", "b", "b", "c", "c"], "k": ["u", "v", "u", "v", "u", "v"],
       "v": [1.0, 2.0, 2.0, 1.0, 3.0, 3.0]}
_round = render_svg(data(_ct, name="ct") + path * cluster(col.v, over=col.k) + x(col.g) + polar())
_rim = render_svg(data(_ct, name="ct") + path * cluster(col.v, over=col.k) + x(col.g)
                  + y(col.distance, reverse=True) + polar())
assert "<polyline" in _round and _round != _rim, "a circular tree draws, and turns around"
assert render_svg(data(_ct, name="ct") + point + x(col.v) + y(col.v, reverse=True)) != \
    render_svg(data(_ct, name="ct") + point + x(col.v) + y(col.v)), "reverse turns the axis"
# A measured color turns around too; a categorical color and a shape are refused,
# each with direction (ruled 2026-12-02).
assert render_svg(data(_ct, name="ct") + point + x(col.v) + y(col.v) + color(col.v, reverse=True)) != \
    render_svg(data(_ct, name="ct") + point + x(col.v) + y(col.v) + color(col.v)), "reverse turns a ramp"
_flow_says(lambda: render_svg(data(_ct, name="ct") + point + x(col.v) + y(col.v)
                              + color(col.g, reverse=True)), "takes the palette's next color")
# The engine's message names the colors in words, never in R's `c(...)`, since
# every binding shows it (ruled 2026-12-14).
try:
    render_svg(data(_ct, name="ct") + point + x(col.v) + y(col.v) + color(col.g, reverse=True))
    raise AssertionError("reverse on a categorical color should be refused")
except GogError as _e:
    assert 'such as Asia as "tomato"' in str(_e) and "c(" not in str(_e), str(_e)
_flow_says(lambda: render_svg(data(_ct, name="ct") + point + x(col.v) + y(col.v)
                              + shape(col.g, reverse=True)), "has no scale to turn around")
_flow_says(lambda: render_svg(data(_ct, name="ct") + bar * count + x(col.g, reverse=True)),
           "whose order is set with `order()`")
ok("a circular tree draws, and `reverse` turns a position around")

# A request carries `reverse` only when the sentence sets it (0.6.4 round (a)).
import tempfile as _tf, os as _os
with _tf.TemporaryDirectory() as _d:
    _f = _os.path.join(_d, "plot.json")
    save_json(data(_ct, name="ct") + point + x(col.v) + y(col.v), _f)
    assert '"reverse"' not in open(_f).read(), "no reversed axis, no `reverse` key"
    save_json(data(_ct, name="ct") + point + x(col.v) + y(col.v, reverse=True), _f)
    assert '"reverse":true' in open(_f).read().replace(" ", ""), "a reversed axis says so"
ok("a request carries `reverse` only when it is set")

# A power scale places each value at its power, `exponent=0.5` for a square root,
# and labels the axis in the column's own units (ruled 2026-12-02). Its exponent
# is required, and a request carries it only when it is set. The same block runs
# in all four bindings.
_pw = {"n": [0.0, 100.0, 400.0, 900.0], "v": [1.0, 2.0, 3.0, 4.0]}
_root = render_svg(data(_pw, name="t") + point + x(col.n, scale="power", exponent=0.5) + y(col.v))
assert _root != render_svg(data(_pw, name="t") + point + x(col.n) + y(col.v)), "the points move"
assert ">400<" in _root, "the ticks are in the column's own units"
try:
    render_svg(data(_pw, name="t") + point + x(col.n, scale="power") + y(col.v))
    raise AssertionError("a power scale with no exponent drew")
except GogError as refusal:
    assert "needs an exponent" in str(refusal), refusal
try:
    x(col.n, scale="power", exponent=-1)
    raise AssertionError("a negative exponent was taken")
except GogError as refusal:
    assert "greater than 0" in str(refusal), refusal
with _tf.TemporaryDirectory() as _d:
    _f = _os.path.join(_d, "plot.json")
    save_json(data(_pw, name="t") + point + x(col.n) + y(col.v), _f)
    assert '"exponent"' not in open(_f).read(), "no power scale, no `exponent` key"
    save_json(data(_pw, name="t") + point + x(col.n, scale="power", exponent=0.5) + y(col.v), _f)
    assert '"exponent":0.5' in open(_f).read().replace(" ", ""), "a power scale sends its exponent"
ok("a power scale draws, needs its exponent, and sends it only when set")

# `ticks`: the tick positions the caller chooses (ruled 2026-12-03). Each stated
# tick is drawn and labeled as the axis labels its own; one outside the axis is
# refused, since a tick does not move the axis, and `limits` widens it; the key is
# sent only when set. The same block runs in all four bindings.
_tk = {"year": [1952.0, 1957.0, 1972.0, 1992.0, 2007.0], "life": [50.0, 52.0, 55.0, 60.0, 65.0]}
_svg = render_svg(data(_tk, name="t") + line + x(col.year, ticks=[1952, 1972, 1992, 2007]) + y(col.life))
assert all(f">{v}<" in _svg for v in (1952, 1972, 1992, 2007)), "each stated tick is labeled"
assert ">1960<" not in _svg, "stated ticks replace the chosen ones"
_days = {"day": [date(2024, 3, 1) + _timedelta(days=i) for i in builtins.range(42)],
         "n": [float(i) for i in builtins.range(42)]}
_svg = render_svg(data(_days, name="d") + line
                  + x(col.day, ticks=[date(2024, 3, 1), date(2024, 3, 15)]) + y(col.n))
assert ">Mar 15<" in _svg, "a date tick reads as its date"
_lg = {"gdp": [200.0, 900.0, 4000.0, 40000.0], "life": [40.0, 50.0, 60.0, 80.0]}
_svg = render_svg(data(_lg, name="g") + point + x(col.gdp, scale="log", ticks=[300, 1000, 3000]) + y(col.life))
assert ">3K<" in _svg, "a log axis takes a stated tick at 3000"


def _said(thunk) -> str:
    try:
        thunk()
    except GogError as refusal:
        return str(refusal)
    return ""


assert "outside the axis" in _said(lambda: render_svg(
    data(_tk, name="t") + line + x(col.year, ticks=[1952, 2100]) + y(col.life)))
assert ">2100<" in render_svg(data(_tk, name="t") + line
                              + x(col.year, ticks=[1952, 2100], limits=[None, 2100]) + y(col.life))
assert "both `ticks` and `tick_count`" in _said(lambda: render_svg(
    data(_tk, name="t") + line + x(col.year, ticks=[1952, 2007], tick_count=5) + y(col.life)))
assert "at least two" in _said(lambda: render_svg(
    data(_tk, name="t") + line + x(col.year, ticks=[1952]) + y(col.life)))
assert "has no axis" in _said(lambda: render_svg(
    data(_tk, name="t") + point + x(col.year) + y(col.life) + color(col.life, ticks=[50, 60])))
assert "missing or infinite" in _said(lambda: x(col.year, ticks=[1952, None]))
with _tf.TemporaryDirectory() as _d:
    _f = _os.path.join(_d, "plot.json")
    save_json(data(_tk, name="t") + line + x(col.year) + y(col.life), _f)
    assert '"ticks"' not in open(_f).read(), "no stated ticks, no `ticks` key"
ok("`ticks` places the ticks, refuses what it cannot draw, and is sent only when set")

# On a categorical axis `ticks` names the categories to label (ruled 2026-12-22).
# Every other category keeps its place, one name is enough, and a name the axis does
# not hold is refused with the nearest one. The same block runs in all four bindings.
_three = data({"g": ["Asia", "Europe", "Africa"], "v": [1, 2, 3]}, name="tn")
_svg = render_svg(_three + bar + x(col.g, ticks=["Europe"]) + y(col.v))
assert ">Europe<" in _svg and ">Asia<" not in _svg and ">Africa<" not in _svg
_svg = render_svg(_three + bar + x(col.g, ticks=["Asia", "Africa"]) + y(col.v))
assert ">Asia<" in _svg and ">Africa<" in _svg and ">Europe<" not in _svg
for _call, _words in [
        (lambda: render_svg(_three + bar + x(col.g, ticks=["Asai"]) + y(col.v)), 'Did you mean "Asia"?'),
        (lambda: render_svg(_three + bar + x(col.g) + y(col.v, ticks=["low", "high"])),
         "is not a column of text"),
        (lambda: x(col.g, ticks=["Asia", None]), "holds a missing name")]:
    try:
        _call()
        raise AssertionError(f"should be refused: {_words}")
    except GogError as refusal:
        assert _words in str(refusal), refusal
ok("`ticks` on a categorical axis names the categories to label")

# Stated ticks reach a flow's whole count axis on either position, and the outer edges
# of a histogram's bars; `y(count)` is checked as a measured axis is; and a partition,
# whose axes carry no numbers, takes no ticks (2026-12-22). The same block runs in all
# four bindings.
_ends = data({"a": ["p", "p", "q", "q"], "b": ["u", "v", "u", "v"], "n": [5, 3, 4, 4],
              "v": [0, 4, 7, 10]}, name="ends")
_bands = ribbon * flow(col.a, col.b)
for _axis in (x, y):
    _svg = render_svg(_ends + _axis(col.n, ticks=[0, 8, 16]) + _bands)
    assert all(f">{_v}</text>" in _svg for _v in (0, 8, 16)), "a flow should draw its stated ticks"
_svg = render_svg(_ends + bar * bin(5) + x(col.v, ticks=[0, 2, 10]))
assert all(f">{_v}</text>" in _svg for _v in (0, 2, 10)), "a tick at each outer edge"
for _call, _words in [
        (lambda: render_svg(_ends + y(col.n, ticks=[0, 99]) + _bands), "runs from about 0 to 16"),
        (lambda: render_svg(_ends + bar * count + x(col.a) + y(col.count, ticks=[4, 4])),
         "the tick at 4 twice"),
        (lambda: render_svg(_ends + zone * partition(col.a, col.b) + x(col.n, tick_count=3)),
         "a partition draws its axes without numbers")]:
    try:
        _call()
        raise AssertionError(f"should be refused: {_words}")
    except GogError as refusal:
        assert _words in str(refusal), refusal
ok("`ticks` reaches a flow's whole axis and a histogram's edges, and a partition takes none")

# A whole-plot `group` beside points reaches the line alone, with a note, and
# draws as the line's own `group` does (ruled 2026-12-03). It was copied onto the
# points and refused there. With only points it is still refused. The same block
# runs in all four bindings.
_boys = {"age": [1.0, 2.0, 3.0, 1.0, 2.0, 3.0],
         "height": [140.0, 145.0, 151.0, 138.0, 144.0, 149.0],
         "boy": ["a", "a", "a", "b", "b", "b"]}
_err = io.StringIO()
with warnings.catch_warnings(record=True) as _said, contextlib.redirect_stderr(_err):
    warnings.simplefilter("always")
    _whole = render_svg(data(_boys, name="boys") + x(col.age) + y(col.height) + group(col.boy)
                        + line + point)
_own = render_svg(data(_boys, name="boys") + x(col.age) + y(col.height) + line
                  + group(col.boy) + point)
_note = _err.getvalue() + "".join(str(w.message) for w in _said)
assert _whole == _own, "a whole-plot group beside points should draw as the line's own group"
assert "`point` already draws each row on its own, with nothing for `group` to split" in _note, _note
try:
    render_svg(data(_boys, name="boys") + x(col.age) + y(col.height) + group(col.boy) + point)
    raise AssertionError("a whole-plot group with only points should still be refused")
except GogError as _e:
    assert "`group` on a `point`" in str(_e), str(_e)
ok("a whole-plot group passes over points to the line, with a note")

# A numeric `color` gives each bar one color from the ramp (ruled 2026-12-03),
# with the ramp's key; it splits nothing, so `stack` alone with it is refused.
# The same block runs in all four bindings.
_cars = {"kind": ["a", "a", "a", "b", "b", "c"]}
_svg = render_svg(data(_cars, name="cars") + bar * count + x(col.kind) + color(col.count))
assert "linearGradient" in _svg and "#4e79a7" not in _svg, "a numeric color on a bar should ramp"
try:
    render_svg(data(_cars, name="cars") + bar * count * stack + x(col.kind) + color(col.count))
    raise AssertionError("a numeric color should give stack no groups")
except GogError as _e:
    assert "`color(count)` maps numbers" in str(_e), str(_e)
ok("a numeric color gives each bar its own color from the ramp")


# --- A clustered tile plot with one position says it needs a category on each ---------
# It refused the empty leaf axis as "``", a name the table does not have. The same
# block runs in all four bindings.
try:
    render_svg(data({"g": ["a", "a", "b", "b"], "k": ["u", "v", "u", "v"], "v": [1.0, 2.0, 3.0, 4.0]},
                    name="tc") + zone * cluster(over=col.g) + x(col.g) + color(col.v))
    raise AssertionError("a one-position clustered tile plot drew")
except GogError as refusal:
    assert "binds `x` but not `y`" in str(refusal) and "``" not in str(refusal), refusal
ok("a clustered tile plot with one position says it needs a category on each")


# --- A refused transform is not followed by a missing y ---------------------------------
# `line * cluster` also said "Add `y(<column>)`", and adding one reached only another
# refusal. The same block runs in all four bindings.
try:
    render_svg(data({"g": ["a", "a", "b", "b"], "k": ["u", "v", "u", "v"], "v": [1.0, 2.0, 3.0, 4.0]},
                    name="rt") + line * cluster(col.v, over=col.k) + x(col.g))
    raise AssertionError("line * cluster drew")
except GogError as refusal:
    assert "`cluster` joins the closest leaves" in str(refusal) and "but none is set" not in str(refusal), refusal
ok("a refused transform is not followed by a missing y")


# --- A layer the graph places is refused once outside the network -----------------------
# `edge + polar()` also said "Drop `polar()` to draw it flat", and a flat `edge` is
# refused too; `point * layout` in `map()` was also told to add `x`. The same block runs
# in all four bindings.
_net = data({"a": ["u", "v", "w"], "b": ["v", "w", "u"]}, name="t")
for _p in (_net + edge + polar(), _net + edge + map(), _net + point * layout(col.a, col.b) + map()):
    try:
        render_svg(_p)
        raise AssertionError("a layer the graph places drew outside the network")
    except GogError as refusal:
        _s = str(refusal)
        assert "network()" in _s and "Drop `" not in _s and "but none is set" not in _s, _s
ok("a layer the graph places is refused once outside the network")


# --- A bar over two categories is sent to the cube, not to count ------------------------
# `bar * count + x(a) + y(b)` was told there was nothing to measure and to use
# `bar * count`; its own refusal now offers `space()`. A floor summary with no `z` is
# asked for `z`, not told to count, and is not also told it "is drawn flat". The same
# block runs in all four bindings.
_floor = data({"g": ["a", "a", "b", "b"], "k": ["u", "v", "u", "v"], "v": [1.0, 2.0, 3.0, 4.0]},
              name="t")
try:
    render_svg(_floor + bar * count + x(col.g) + y(col.k))
    raise AssertionError("bar * count over two categories drew")
except GogError as refusal:
    _s = str(refusal)
    assert "`+ space()` draws one bar on each pair" in _s and "nothing for it to measure" not in _s, _s
try:
    render_svg(_floor + bar * mean + x(col.g) + y(col.k) + space())
    raise AssertionError("a floor summary with no z drew")
except GogError as refusal:
    _s = str(refusal)
    assert "add `z(<column>)`" in _s and "drawn flat" not in _s and "bar * count" not in _s, _s
ok("a bar over two categories is sent to the cube, not to count")


# --- Asking for a declared order names all four languages -------------------------------
# "Set the column's factor levels" was R's word, printed to all four. The `order()`
# refusal and the `play()` note now name each language's own way: a factor in R, a
# pandas Categorical or polars Enum in Python, a CategoricalArray in Julia, and
# `ordered()` in JavaScript, which has no categorical type. The same block runs in
# all four bindings.
_lv = data({"g": ["b", "a", "c"], "v": [1.0, 2.0, 3.0], "w": [4.0, 6.0, 5.0]}, name="t")
_four = ("a factor in R, a pandas `Categorical` or polars `Enum` in Python, "
         "a `CategoricalArray` in Julia, `ordered()` in JavaScript")
try:
    render_svg(_lv + point + x(col.v) + y(col.w) + order(col.v))
    raise AssertionError("order() with no categorical axis drew")
except GogError as refusal:
    _sorted = str(refusal)
with contextlib.redirect_stderr(io.StringIO()) as _said:
    render_svg(_lv + point + x(col.v) + y(col.w) + play(col.g))
for _s in (_sorted, _said.getvalue()):
    assert _four in _s and "factor levels" not in _s, _s
ok("asking for a declared order names all four languages")


# --- A flat zone with group() names every transform that gives it sides -----------------
# The list named `bounds`, `bin` and `density` and left out `partition` and `flow`. A
# tally is not one (ruled 2026-12-16): `count` and `proportion` count into the cells
# the positions own. A zone with no transform asks, since `zone * bin` is now told
# its cells hold one measurement each. The same block runs in all four bindings.
try:
    render_svg(data({"g": ["a", "a", "b"], "v": [1.0, 2.0, 3.0], "w": [4.0, 6.0, 5.0]}, name="t")
               + zone + x(col.v) + y(col.w) + group(col.g))
    raise AssertionError("a flat zone with group() drew")
except GogError as refusal:
    assert "`bin`, `density`, `contour`, `bounds`, `partition` and `flow`" in str(refusal), refusal
    assert "`count`" not in str(refusal), refusal
ok("a flat zone with group() names every transform that gives it sides")


# --- A refusal offers a sentence that runs ----------------------------------------------
# Ruled 2026-12-06, from the 0.6.5 release audit. A date column on a spike is refused as
# `scale = "time"` is; ticks all outside the axis are told its range; a cut zone with a
# group offers `| facet()`; and in the cube a bar's `jitter` is sent to
# `dodge(along="x")` and to `* stack`, both of which the cube draws (the direction since
# 2026-12-12). The same block runs in all four bindings.
def _said(p):
    try:
        render_svg(p)
        return ""
    except GogError as refusal:
        return str(refusal)
_dated = _said(data({"lon": [-60.0, 60.0], "lat": [0.0, 0.0],
                     "when": [date(2020, 1, 1), date(2021, 1, 1)]}, name="s")
               + bar + x(col.lon) + y(col.lat) + z(col.when) + globe())
_ticked = _said(data({"year": [1952.0, 1980.0, 2007.0], "life": [63.0, 76.0, 82.0]}, name="y")
                + line + x(col.year, ticks=[1900, 1910]) + y(col.life))
_grouped = _said(data({"east": [178.0, 179.0, 181.0, 182.0], "north": [-20.0, -19.0, -18.0, -17.0],
                       "side": ["w", "w", "e", "e"]}, name="q")
                 + zone * bin + x(col.east) + y(col.north) + group(col.side) + map())
_jittered = _said(data({"k": ["a", "a", "b", "b"], "m": ["p", "q", "p", "q"], "n": [1.0, 2.0, 3.0, 4.0]},
                       name="b")
                  + bar * sum * jitter + x(col.k) + y(col.m) + z(col.n) + color(col.m))
assert "`z(when)` holds dates" in _dated, _dated
assert "outside the axis, which runs from about" in _ticked, _ticked
assert "write `| facet(side)`" in _grouped, _grouped
assert ('`* dodge(along = "x")` in place of `* jitter`' in _jittered
        and "`* stack` piles them" in _jittered), _jittered
assert _said(data({"k": ["a", "a", "b", "b"], "m": ["p", "q", "p", "q"], "n": [1.0, 2.0, 3.0, 4.0]},
                  name="b")
             + bar * sum * dodge(along="x") + x(col.k) + y(col.m) + z(col.n) + color(col.m)) == ""
ok("a refusal offers a sentence that runs (a dated spike, ticks off the axis, a cut zone's group, the cube's jitter)")


# --- An offer draws in the space it was made in -----------------------------------------
# Ruled 2026-12-07, from the 0.6.5 test round. A pile of spikes drops its split with the
# pile; a count on a map drops `y` with the map; a crowded cell that a facet leaves crowded
# is also summed; an arrangement in the cube is dropped with its split; a surface without
# the cube is offered the reader's own sentence. And a key of one value prints it once,
# with no strip. The same block runs in all four bindings.
_q = {"east": [178.0, 179.0, 181.0, 182.0], "north": [-20.0, -19.0, -18.0, -17.0],
      "side": ["w", "w", "e", "e"]}
_piled = _said(data(_q, name="q") + bar * bin * stack + x(col.east) + y(col.north)
               + color(col.side) + globe())
_counted = _said(data(_q, name="q") + point * bin + x(col.east) + y(col.north) + map())
_p = {"k": list("aaaabbbb"), "m": list("yyyynnnn"), "sex": list("MMFFMMFF"),
      "age": list("ACACACAC"), "n": [5.0, 1.0, 4.0, 2.0, 6.0, 3.0, 7.0, 1.0]}
_crowded = _said(data(_p, name="p") + bar + x(col.k) + y(col.m) + z(col.n) + color(col.sex))
_sheet = _said(data(_q, name="q") + surface * density(levels=5) + x(col.east) + y(col.north))
assert "Drop `* stack` and `color(side)`" in _piled, _piled
assert "Drop `map()` and `y(north)` to draw `point * bin` flat" in _counted, _counted
assert "summarize the rows left in each cell with `bar * sum`" in _crowded, _crowded
assert "`surface * density(levels = 5) + x(east) + y(north) + space()`" in _sheet, _sheet
assert _said(data(_p, name="p") + bar * sum + x(col.k) + y(col.m) + z(col.n) + color(col.sex)
             | facet(col.sex)) == "", "the crowded cell's offer draws"
# A bare `dodge` in the cube asks which way (ruled 2026-12-12), and the direction it
# offers draws.
_arranged = _said(data(_p, name="p") + box * dodge + x(col.k) + y(col.m) + z(col.n) + color(col.sex))
assert '`box * dodge(along = "x")`' in _arranged, _arranged
assert _said(data(_p, name="p") + box * dodge(along="x") + x(col.k) + y(col.m) + z(col.n)
             + color(col.sex)) == "", "the direction offered draws"
assert _said(data(_p, name="p") + box + x(col.k) + y(col.m) + z(col.n) | facet(col.sex)) == "", \
    "an arrangement's offer draws"
_svg = render_svg(data({"k": list("aabbcc")}, name="k") + bar * count + x(col.k) + color(col.count))
assert _svg.count(">2<") == 1 and "linearGradient" not in _svg, "a key of one value prints it once"
ok("an offer draws in its own space, and a key of one value prints it once")


# --- A log z draws in the cube; on a globe a power z draws and a log z is refused --------
# The cube refused a log `z` as unbuilt until 2026-11-12. On a globe a spike takes a
# power scale and draws as the square roots do, and a log is refused, since the
# surface stands for zero (ruled 2026-12-06). The same block runs in all four bindings.
_lz = data({"lon": [1.0, 2.0, 3.0], "lat": [4.0, 5.0, 6.0], "v": [1.0, 25.0, 100.0]}, name="t")
render_svg(_lz + point + x(col.lon) + y(col.lat) + z(col.v, scale="log"))
try:
    render_svg(_lz + bar + x(col.lon) + y(col.lat) + z(col.v, scale="log") + globe())
    raise AssertionError("a log z drew on a globe")
except GogError as refusal:
    assert "a log scale has no zero" in str(refusal), refusal
_powered = render_svg(_lz + bar + x(col.lon) + y(col.lat)
                      + z(col.v, scale="power", exponent=0.5) + globe())
# The square roots under the same names, since the plot's description names the column.
_rooted = render_svg(data({"lon": [1.0, 2.0, 3.0], "lat": [4.0, 5.0, 6.0], "v": [1.0, 5.0, 10.0]},
                          name="t") + bar + x(col.lon) + y(col.lat) + z(col.v) + globe())
assert _powered == _rooted, "a power z on a globe should draw as the square roots do"
ok("a log z draws in the cube; on a globe a power z draws and a log z is refused")


# --- A globe's hidden rows are said once per table, and name it -------------------------
# Two tables with the same counts printed one unnamed line. The same block runs in all
# four bindings.
_places = {"lon": [-150.0, 10.0, 170.0], "lat": [61.0, 50.0, -20.0]}
with contextlib.redirect_stderr(io.StringIO()) as _said:
    render_svg(data(_places, name="cities") + point + x(col.lon) + y(col.lat)
               + data(_places, name="copy") + point + x(col.lon) + y(col.lat) + globe())
assert "row(s) of `cities` face away" in _said.getvalue() and \
    "row(s) of `copy` face away" in _said.getvalue(), _said.getvalue()
ok("a globe's hidden rows are said once per table, and name it")


# --- The globe and map refusals use the globe chapter's words ---------------------------
# A span mark on a map is refused by the map alone, not first told to add a range
# transform the map refuses too. On a globe: a sphere has no straight side for an axis
# label, a `z` with no spike keeps the marks drawn on the sphere, and `turn` is a
# longitude. The same block runs in all four bindings.
_g = data({"lon": [1.0, 2.0, 3.0], "lat": [4.0, 5.0, 6.0], "v": [1.0, 2.0, 3.0]}, name="t")
def _refusal(p):
    try:
        render_svg(p)
    except GogError as refusal:
        return str(refusal)
    raise AssertionError("drew")
_spanned = _refusal(_g + interval + x(col.lon) + y(col.lat) + map())
assert "produces those extents" not in _spanned and "map()" in _spanned, _spanned
assert "no straight side to write one along" in _refusal(
    _g + point + x(col.lon) + y(col.lat) + x_label("Longitude") + globe())
assert "to keep the marks drawn on the sphere" in _refusal(
    _g + point + x(col.lon) + y(col.lat) + z(col.v) + globe())
assert "a longitude wraps and a latitude does not" in _refusal(
    _g + point + x(col.lon) + y(col.lat) + globe(tilt=100))
ok("the globe and map refusals use the globe chapter's words")


# --- A network's refusals are said once and can be followed -----------------------------
# The self-loop refusal printed once per layer and offered to carry the fact as a
# node's own column, which a node does not have; a brush was first told to use
# `group()` on an edge, which an edge refuses. The same block runs in all four bindings.
_loop = data({"a": ["u", "v", "w"], "b": ["v", "v", "u"]}, name="t")
try:
    render_svg(_loop + edge * layout(col.a, col.b) + point * layout(col.a, col.b)
               + text * layout(col.a, col.b) + label(col.name) + network())
    raise AssertionError("a self-loop drew")
except GogError as refusal:
    _s = str(refusal)
    assert _s.count("connect a node to itself") == 1 and "row(s) of `t` connect" in _s \
        and "own column" not in _s, _s
_ring = data({"a": ["u", "v", "w"], "b": ["v", "w", "u"]}, name="t")
try:
    render_svg(_ring + edge * layout(col.a, col.b) + point * layout(col.a, col.b) + brush + network())
    raise AssertionError("a brush on a network drew")
except GogError as refusal:
    _s = str(refusal)
    assert "a network's positions are the layout's" in _s and "group()" not in _s \
        and "Give it an `x()`" not in _s, _s
ok("a network's refusals are said once and can be followed")


# --- A line faceted by its own x is refused once ----------------------------------------
# On a number column the facet's type refusal followed, saying to make the column text,
# and its advice led straight back to the first refusal. The same block runs in all four
# bindings.
try:
    render_svg(data({"year": [2000.0, 2001.0, 2000.0, 2001.0], "v": [1.0, 2.0, 3.0, 4.0]}, name="t")
               + line + x(col.year) + y(col.v) | facet(col.year))
    raise AssertionError("a line faceted by its own x drew")
except GogError as refusal:
    _s = str(refusal)
    assert "both cuts the plot into panels and supplies `x`" in _s \
        and "splits on a continuous column" not in _s, _s
ok("a line faceted by its own x is refused once")


# --- A ribbon with z hears only the cube ------------------------------------------------
# It was first told to add a range transform, and `ribbon * range` with `z` was then
# refused by the cube alone. The same block runs in all four bindings.
try:
    render_svg(data({"east": [1.0, 2.0, 3.0], "north": [2.0, 3.0, 4.0], "altitude": [10.0, 20.0, 30.0]},
                    name="t") + ribbon + x(col.east) + y(col.north) + z(col.altitude))
    raise AssertionError("a ribbon with z drew")
except GogError as refusal:
    assert "a cube has no left to right" in str(refusal) \
        and "produces those extents" not in str(refusal), refusal
ok("a ribbon with z hears only the cube")


# --- A type refusal offers only the channels the mark takes -----------------------------
# `size(<category>)` on a point offered `pattern`, which a point refuses, and a numeric
# `color` on a whisker is sent to `size` or `opacity`. (A bar was the second case until
# 2026-12-03, when its color began to take numbers.) The same block runs in all four
# bindings.
_ty = data({"g": ["a", "b", "c"], "v": [1.0, 2.0, 3.0], "w": [3.0, 5.0, 4.0]}, name="t")
def _typed(p):
    try:
        render_svg(p)
    except GogError as refusal:
        return str(refusal)
    raise AssertionError("drew")
_sized = _typed(_ty + point + x(col.v) + y(col.w) + size(col.g))
assert "Use `color` or `shape` to distinguish categories" in _sized and "pattern" not in _sized, _sized
assert "Use `size` or `opacity` to show a continuous column" in _typed(
    _ty + interval * range + x(col.g) + y(col.v) + color(col.w))
render_svg(_ty + bar + x(col.g) + y(col.v) + color(col.w))  # a bar takes a numeric color
ok("a type refusal offers only the channels the mark takes")


# --- A missing feature is refused toward the marks that have it -------------------------
# The mapping refusal and its `style()` sibling said "use a mark that has one" and named
# none. The same block runs in all four bindings.
_ft = data({"g": ["a", "b", "c"], "v": [1.0, 2.0, 3.0], "w": [3.0, 5.0, 4.0]}, name="t")
def _feature(p):
    try:
        render_svg(p)
    except GogError as refusal:
        return str(refusal)
    raise AssertionError("drew")
# Two rows to a group, since a line split into series of one draws nothing and is
# not named (ruled 2026-12-21).
_twice_each = data({"g": ["a", "a", "b", "b", "c", "c"], "v": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
                    "w": [3.0, 5.0, 4.0, 6.0, 2.0, 1.0]}, name="t")
assert "use a mark that maps it: `line`, `area`, `bar`" in _feature(
    _twice_each + text + x(col.v) + y(col.w) + label(col.g) + pattern(col.g))
assert "use a mark that maps it: `bar`" in _feature(
    _ft + text + x(col.v) + y(col.w) + label(col.g) + pattern(col.g))
assert "use a mark that has one: `point`, `line`" in _feature(_ft + area + x(col.v) + y(col.w) + style(size=3))
# A bar takes a width only as a spike, so a solid one is told that rather than
# offered other marks (ruled 2026-12-12).
assert "a bar is a line only where it is a spike" in _feature(_ft + bar + x(col.g) + y(col.v) + style(size=3))
# An edge's positions come from the layout, and the network says so alone.
assert "cannot be bound to `edge`" not in _feature(_ft + edge + x(col.v) + y(col.w) + network())
ok("a missing feature is refused toward the marks that have it")


# --- line * dodge is not sent to stack --------------------------------------------------
# A line refuses `stack` too. It is told that lines cross rather than cover, and that
# `area * stack` piles the groups. The same block runs in all four bindings.
try:
    render_svg(data({"g": ["a", "a", "b", "b"], "yr": [1.0, 2.0, 1.0, 2.0], "v": [1.0, 2.0, 3.0, 4.0]},
                    name="t") + line * dodge + x(col.yr) + y(col.v) + color(col.g))
    raise AssertionError("line * dodge drew")
except GogError as refusal:
    _s = str(refusal)
    assert "cross rather than cover each other" in _s and "`area * stack`" in _s and "(`stack`)" not in _s, _s
ok("line * dodge is not sent to stack")


# --- A transform written twice is told so once ------------------------------------------
# `mean * mean` was offered "`bar * mean` or `bar * mean`", and `proportion * proportion`
# was told about `stack(share = TRUE)`, which it never wrote. The same block runs in all
# four bindings.
_tw = data({"g": ["a", "a", "b", "b"], "v": [1.0, 2.0, 3.0, 4.0]}, name="t")
def _twice(p):
    try:
        render_svg(p)
    except GogError as refusal:
        return str(refusal)
    raise AssertionError("drew")
_meaned = _twice(_tw + bar * mean * mean + x(col.g) + y(col.v))
_shared = _twice(_tw + bar * proportion * proportion + x(col.g))
assert "names `mean` twice" in _meaned and "or `bar * mean`" not in _meaned, _meaned
assert "names `proportion` twice" in _shared and "stack(share = TRUE)" not in _shared, _shared
ok("a transform written twice is told so once")


# --- A flow in polar is refused once for every layer ------------------------------------
# It said "the bands bent round a rim" for a zone and a text too, once per layer. The
# same block runs in all four bindings.
try:
    render_svg(data({"a": ["u", "u", "v"], "b": ["p", "q", "q"]}, name="t")
               + ribbon * flow(col.a, col.b) + zone * flow(col.a, col.b) + polar())
    raise AssertionError("a flow in polar drew")
except GogError as refusal:
    _s = str(refusal)
    assert _s.count("chord diagram") == 1 and "a flow bent round a rim" in _s and "bands" not in _s, _s
ok("a flow in polar is refused once for every layer")


# --- A path is sent to line only with a statistic ---------------------------------------
# `path * flow` was also told "Use `line * flow`", which a line refuses too; `path * count`
# was also told to write `path * count + x() + y()`, refused in turn. The same block runs
# in all four bindings.
_pa = data({"a": ["u", "u", "v"], "b": ["p", "q", "q"], "v": [1.0, 2.0, 3.0], "w": [2.0, 3.0, 4.0]},
           name="t")
def _pathed(p):
    try:
        render_svg(p)
    except GogError as refusal:
        return str(refusal)
    raise AssertionError("drew")
_flowed = _pathed(_pa + path * flow(col.a, col.b))
_counted = _pathed(_pa + path * count + x(col.v) + y(col.w))
assert "Use `line * flow`" not in _flowed and "`flow` lays" in _flowed, _flowed
assert "Use `line * mean`" in _counted and "contours" not in _counted, _counted
# Each offer draws where the reader's sentence stood, and keeps the reader's chain
# (ruled 2026-12-14): with `y()` bound, the mean reads it, where `line * count` and
# `line * bin` left it unread; over a scatter in the cube, a contour's density keeps
# its `* floor`.
_binned = _pathed(_pa + path * bin + x(col.v) + y(col.w))
assert "Use `line * bin * mean`" in _binned, _binned
render_svg(_pa + line * mean + x(col.v) + y(col.w))
render_svg(_pa + line * bin * mean + x(col.v) + y(col.w))
_sc = data({"u": [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12], "s": [7, 3, 11, 1, 9, 5, 12, 2, 8, 4, 10, 6],
            "h": [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8]}, name="sc")
_traced = _pathed(_sc + point + path * contour * floor + x(col.u) + y(col.s) + z(col.h))
assert "`path * density * floor` estimates" in _traced, _traced
render_svg(_sc + point + path * density * floor + x(col.u) + y(col.s) + z(col.h))
# A share of a contour on a `line` is offered the contour on the path, which draws; a
# line has no reading of `contour`.
_gr = data({"e": [float(i % 4) for i in builtins.range(16)], "n": [float(i // 4) for i in builtins.range(16)],
            "h": [float((i % 4) * (i // 4)) for i in builtins.range(16)]}, name="gr")
_shared = _pathed(_gr + line * contour * proportion + x(col.e) + y(col.n) + color(col.h))
assert "Draw the contour alone: `path * contour`" in _shared, _shared
render_svg(_gr + path * contour + x(col.e) + y(col.n) + color(col.h))
ok("a path is sent to line only with a statistic")


# --- A transform that refuses a mark itself is refused once -----------------------------
# `surface * bounds` printed two refusals of `bounds`, and a text was told that `bounds`
# "replaces those rows with one summary per key". The same block runs in all four
# bindings.
_bd = data({"a": ["u", "v", "w"], "v": [1.0, 2.0, 3.0], "w": [2.0, 3.0, 4.0], "h": [5.0, 6.0, 7.0]},
           name="t")
def _bounded(p):
    try:
        render_svg(p)
    except GogError as refusal:
        return str(refusal)
    raise AssertionError("drew")
_surfaced = _bounded(_bd + surface * bounds(col.v, col.w) + x(col.v) + y(col.w) + z(col.h))
assert "`bounds` supplies" in _surfaced and "gives each row two edges" not in _surfaced, _surfaced
assert "replaces those rows" not in _bounded(_bd + text * bounds(col.v, col.w) + x(col.a) + label(col.a))
ok("a transform that refuses a mark itself is refused once")


# --- A page refusal names the atom it was given -----------------------------------------
# Every atom was shown with `title('...')`, and a mark as `mark()`. A plot added to a page
# is told to place it. The same block runs in all four bindings.
_pt = data({"a": [1.0, 2.0], "b": [3.0, 4.0], "g": ["u", "v"]}, name="t")
_pp = _pt + point + x(col.a) + y(col.b)
def _paged(rhs):
    try:
        (_pp | _pp) + rhs
    except GogError as refusal:
        return str(refusal)
    raise AssertionError("a page took it")
_colored = _paged(color(col.g))
assert "`color()` belongs to a plot" in _colored and "`(plot + color(...)) | other_plot`" in _colored, _colored
assert "`point` belongs to a plot" in _paged(point)
assert "`arrangement | other_plot`" in _paged(_pt)
# A mark with its transforms is held as a `layer`, JavaScript's word, and was named
# `layer()` here; it is named as written.
_derived = _paged(bar * count * proportion)
assert "`bar * count * proportion` belongs to a plot" in _derived \
    and "`(plot + bar * count * proportion) | other_plot`" in _derived, _derived
ok("a page refusal names the atom it was given")


# --- A page written without parentheses is told to add them -----------------------------
# `/` binds before `+`, so it joined the atom written just before it to the next plot,
# and the refusal sent the reader to facet a plot. It names the atom as it is written
# (`y()`, not the `coord_y()` it is held as). The same block runs in all four bindings.
_st = data({"a": [1.0, 2.0], "b": [3.0, 4.0]}, name="t")
_sp = _st + point + x(col.a) + y(col.b)
try:
    _st + point + x(col.a) + y(col.b) / _st + bar * count + x(col.a)
    raise AssertionError("an unparenthesized page was taken")
except GogError as refusal:
    _s = str(refusal)
    assert "places one plot below another, and it groups before `+`" in _s and "joined `y()`" in _s \
        and "facets a *plot*" not in _s, _s
try:
    _st + point + x(col.a) + bar * count / _st + bar * count + x(col.a)
    raise AssertionError("an unparenthesized page was taken")
except GogError as refusal:
    assert "joined `bar * count`" in str(refusal), refusal
try:
    (_sp | _sp) + x(col.a)
    raise AssertionError("a page took x()")
except GogError as refusal:
    assert "`x()` belongs to a plot" in str(refusal), refusal
# Only the first plot in parentheses: `/` groups before `+`, so it joins the second
# plot's table alone, and the atoms after it reached the page.
try:
    (_st + point + x(col.a) + y(col.b)) / _st + bar * count + x(col.a)
    raise AssertionError("a half-parenthesized page was taken")
except GogError as refusal:
    _s = str(refusal)
    assert "the plot below holds nothing but its table. `/` groups before `+`" in _s \
        and "Put each plot in parentheses" in _s, _s
# `+` groups before `|` in Python, so the same page with `|` draws as written in
# parentheses.
assert render_svg(_st + point + x(col.a) + y(col.b) | _st + bar * count + x(col.a)) == \
    render_svg((_st + point + x(col.a) + y(col.b)) | (_st + bar * count + x(col.a)))
ok("a page written without parentheses is told to add them")


# --- An atom written after a facet draws as one written before it -------------------------
# `+` binds before `|`, so the atom reaches the facet first. It rides with the facet and
# joins the plot after it, as it does in Julia and JavaScript; it was refused here. The
# same block runs in all four bindings.
_ft2 = {"a": [1.0, 2.0], "b": [3.0, 4.0], "g": ["u", "v"]}
_after = render_svg(data(_ft2, name="t") + point + x(col.a) + y(col.b)
                    | facet(col.g) + title("t") + x_label("A"))
_before = render_svg(data(_ft2, name="t") + point + x(col.a) + y(col.b) + title("t")
                     + x_label("A") | facet(col.g))
assert _after == _before, "an atom after a facet draws as one written before it"
ok("an atom written after a facet draws as one written before it")


# --- A layer atom written after a facet is refused, toward its place ----------------------
# A facet splits the whole plot, so only what describes the whole plot follows
# it. A mark, a table, `style()` or any channel, positions included, written
# after it bound to the last layer alone, in silence; each is refused now,
# toward the place that says which layer it means. The same block runs in all
# four bindings.
def _after_facet(thunk) -> str:
    try:
        thunk()
    except GogError as refusal:
        return str(refusal)
    return ""
_ft3 = {"a": [1.0, 2.0, 3.0, 4.0], "b": [3.0, 4.0, 5.0, 6.0], "g": ["u", "u", "v", "v"]}
_fp = data(_ft3, name="t") + point + line + x(col.a) + y(col.b)
_m = _after_facet(lambda: _fp | facet(col.g) + color(col.g))
assert "`color()` is written after `| facet(col.g)`" in _m, _m
assert ("Write `color()` before the facet: after the mark it belongs to, or before the marks "
        "to reach every layer.") in _m, _m
assert "`color()` is written after `| facet(col.g)`" in \
    _after_facet(lambda: (_fp | facet(col.g)) + color(col.g))
assert "Write `line` before the facet." in _after_facet(
    lambda: data(_ft3, name="t") + point + x(col.a) + y(col.b) | facet(col.g) + line)
assert "`data()` is written after `| facet(col.g)`" in _after_facet(
    lambda: _fp | facet(col.g) + data(_ft3, name="t"))
assert "`style()` is written after `/ facet(col.g)`" in _after_facet(
    lambda: _fp / facet(col.g) + style(color="red"))
assert "`x()` is written after `| facet(col.g)`" in _after_facet(
    lambda: data(_ft3, name="t") + point + y(col.b) | facet(col.g) + x(col.a))
assert render_svg(_fp + color(col.g) | facet(col.g) + title("t")) == \
    render_svg(_fp + color(col.g) + title("t") | facet(col.g))
ok("a layer atom written after a facet is refused, toward its place")


# --- A zone over an evenly spaced grid of numbers draws one cell per row ------------------
# A number whose values are evenly spaced, as a measured grid's are, owns the
# distance between two values as a zone's slot, as a date does, so a grid draws
# one cell per row. A scatter's numbers do not, and rows that share a cell are
# refused toward `zone * mean`, which keys its cells by the grid's lines and
# draws. The same block runs in all four bindings.
_gt = {"east": [10.0, 20.0, 30.0, 10.0, 20.0, 30.0], "north": [10.0, 10.0, 10.0, 20.0, 20.0, 20.0],
       "height": [5.0, 7.0, 6.0, 8.0, 9.0, 7.0]}
assert render_svg(data(_gt, name="t") + zone + x(col.east) + y(col.north) + color(col.height))
assert "a number whose values are evenly spaced" in _after_facet(
    lambda: render_svg(data({"a": [1.0, 2.3, 7.0], "b": [4.0, 4.7, 9.0]}, name="s")
                       + zone + x(col.a) + y(col.b)))
_gt2 = {k: v + v for k, v in _gt.items()}
_gt2["height"] = _gt["height"] + [h + 1 for h in _gt["height"]]
assert "draws each cell's mean" in _after_facet(
    lambda: render_svg(data(_gt2, name="t") + zone + x(col.east) + y(col.north) + color(col.height)))
assert render_svg(data(_gt2, name="t") + zone * mean + x(col.east) + y(col.north) + color(col.height))
ok("a zone over an evenly spaced grid of numbers draws one cell per row")


# --- range() points at builtins.range only for a call Python's own could be -------------
# `range(high=75)` and `range(0.25, 75)` were told to use `builtins.range`, and Python's
# `range` takes neither a float nor `high=`. Only an all-integer call by position is
# pointed there now; the others are told a band's ends are probabilities. (Python alone:
# the other three have no builtin `range` for gog's to shadow.)
from gog import range as _grange
def _ranged(*args, **kwargs):
    try:
        _grange(*args, **kwargs)
    except GogError as refusal:
        return str(refusal)
    raise AssertionError("range() took it")
assert "builtins.range" in _ranged(10) and "builtins.range" in _ranged(2, 5)
# A third value by position is Python's `range(start, stop, step)`, and met Python's own
# `TypeError` (ruled 2026-12-14).
assert "builtins.range" in _ranged(1, 10, 2), _ranged(1, 10, 2)
for _s in (_ranged(0.25, 75), _ranged(high=75)):
    assert "builtins.range" not in _s and "`range(high=75)` is not a probability" in _s, _s
ok("range() points at builtins.range only for a call Python's own could be")


# --- An invented table name gives way to one the reader wrote ---------------------------
# An unnamed table followed by `data(df, name='data')` was refused as two tables with one
# name, while the other order drew. The invented name moves, as it does on a page. The
# same block runs in all four bindings.
_ia = {"year": [1.0, 2.0, 3.0], "sales": [4.0, 5.0, 6.0]}
_ib = {"year": [4.0, 5.0], "sales": [7.0, 8.0]}
_moved = render_svg(data(_ia) + line + x(col.year) + y(col.sales) + data(_ib, name="data") + point)
_as_named = render_svg(data(_ia, name="data2") + line + x(col.year) + y(col.sales)
                       + data(_ib, name="data") + point)
assert _moved == _as_named
ok("an invented table name gives way to one the reader wrote")


# --- An expression in a channel is refused with direction -------------------------------
# Python refuses the arithmetic on a column itself; R now refuses the call in the
# channel, and JavaScript the number a column was coerced to. The same block runs in all
# four bindings.
try:
    x(col.gdp / 1000)
    raise AssertionError("an expression reached a channel")
except GogError as refusal:
    assert "not an expression" in str(refusal) and "Compute the column in Python first" in str(refusal)
ok("an expression in a channel is refused with direction")


# --- A second column in a channel is refused with direction -------------------------------
# `group(col.continent, col.country)` reached `scale` and was told only that a scale needs
# a string. It is sent to a channel every mark takes, `color` (and `color` to `shape` on a
# point or `pattern` on a line or a bar), or to a facet, and a scale's name in second
# place still works. The same block runs in all four bindings.
try:
    group(col.continent, col.country)
    raise AssertionError("a second column reached a channel")
except GogError as refusal:
    _said = str(refusal)
    assert "`group()` takes one column, so `col.country` cannot come second" in _said, _said
    assert "keep `group(col.continent)` and give `col.country` a channel of its own, such as `color(col.country)`" in _said, _said
    assert "`| facet(col.country)`" in _said, _said
try:
    color(col.continent, col.era)
    raise AssertionError("a second column reached `color()`")
except GogError as refusal:
    assert "`shape(col.era)` on a point, or `pattern(col.era)` on a line" in str(refusal), str(refusal)
assert x(col.gdp, "log").fields["scale"] == "log"
ok("a second column in a channel is refused with direction")


# --- A polars Enum keeps its declared order ---------------------------------------------
# polars declares an Enum's categories on its dtype and has no `.cat.categories`, so the
# order was lost and the bars fell into row order without a word. (Python alone: polars
# is Python's; R's factor, Julia's CategoricalArray and JavaScript's `ordered()` declare
# the same order.)
try:
    import polars as _pl
except ImportError:
    print("SKIP: polars not installed")
else:
    _lv = _pl.DataFrame({"level": ["High", "Low", "Medium", "Low"], "n": [3.0, 1.0, 2.0, 1.5]}) \
        .with_columns(_pl.col("level").cast(_pl.Enum(["Low", "Medium", "High"])))
    _svg = render_svg(data(_lv, name="t") + bar * sum + x(col.level) + y(col.n))
    _order = [l for l in re.findall(r">([^<>]+)</text>", _svg) if l in ("Low", "Medium", "High")]
    assert _order == ["Low", "Medium", "High"], _order
    ok("a polars Enum keeps its declared order")


# --- A blank numeric cell is a missing value --------------------------------------------
# gog_table()'s reader turned a column of numbers into text over one empty cell or one
# `NA`; R's read.csv, the reference, reads both as missing. A text column keeps its text.
# A cell of nothing but spaces is blank too: R read it as missing while this read the
# column as text, so one file drew two pictures. ` NA ` is not `NA`, in R or here.
# (JavaScript read the empty cell as 0; R needs no test, being the reference.)
from gog.tables import _columns as _csv_columns
_cols = _csv_columns([{"a": "1", "b": "x", "c": "1", "d": "1"}, {"a": "", "b": "", "c": " ", "d": " NA "},
                      {"a": "NA", "b": "z", "c": "3", "d": "3"}, {"a": "4", "b": "w", "c": "4", "d": "4"}])
assert _cols["a"] == [1.0, None, None, 4.0] and _cols["b"] == ["x", "", "z", "w"], _cols
assert _cols["c"] == [1.0, None, 3.0, 4.0] and _cols["d"] == ["1", " NA ", "3", "4"], _cols
ok("a blank numeric cell is a missing value")

# --- A column of TRUE and FALSE is the language's own True and False -----------------
# R's read.csv, the reference, reads a column of only TRUE, FALSE, T and F (a blank or
# `NA` missing) as R's TRUE and FALSE, so gog_table() reads it as Python's True and False
# (ruled 2026-12-03). `true` and `TRUE ` are not R's spellings, so those columns stay
# text, and a column of 1 and 0 stays numbers. The same block runs in all four bindings.
_cols = _csv_columns([{"a": "TRUE", "b": "T", "c": "true", "d": "TRUE", "e": "1"},
                      {"a": "FALSE", "b": "F", "c": "false", "d": "TRUE ", "e": "0"},
                      {"a": "NA", "b": "TRUE", "c": "true", "d": "FALSE", "e": "1"},
                      {"a": "", "b": "F", "c": "false", "d": "FALSE", "e": "0"}])
assert _cols["a"] == [True, False, None, None] and _cols["b"] == [True, False, True, False], _cols
assert all(type(v) is bool for v in _cols["b"]), _cols["b"]
assert _cols["c"] == ["true", "false", "true", "false"], _cols["c"]
assert _cols["d"] == ["TRUE", "TRUE ", "FALSE", "FALSE"], _cols["d"]
assert _cols["e"] == [1.0, 0.0, 1.0, 0.0], _cols["e"]
_flags = {"g": _cols["a"], "v": [1.0, 2.0, 3.0, 4.0]}
_flagged = render_svg(data(_flags) + point + x(col.v) + y(col.v) + color(col.g)
                      + palette({False: "gray", True: "darkorange"}))
assert ">True</text>" in _flagged and ">False</text>" in _flagged, "the key should read True and False"
ok("a column of TRUE and FALSE is read as True and False, as R reads it")



# --- Messages that pointed the wrong way point at a spelling that draws ----------------
# The missing-value drop says it reaches every layer of its table, a density on the
# axis it draws is sent to the axis it reads, a border on a flow's bands is sent to the
# strata, and a second column in `facet()` is sent to the crossing. The same block runs
# in all four bindings.
with contextlib.redirect_stderr(io.StringIO()) as _said:
    render_svg(data({"x": [1.0, 2.0, None, 4.0], "y": [1.0, 2.0, 3.0, 4.0]}, name="gaps")
               + point + x(col.x) + y(col.y))
assert ("left out of every layer drawn from `gaps`" in _said.getvalue()
        and "other plotting tools" not in _said.getvalue()), _said.getvalue()


def _refused_with(thunk, fragment):
    try:
        thunk()
    except GogError as error:
        assert fragment in str(error), str(error)
        return
    raise AssertionError(f"should have been refused with: {fragment}")


# A density with its column on `y` lies on its side (2026-11-15), as `bar * bin`
# does: the estimate on `x`, the column turned up `y`. Turned, it does not bend
# into `polar()`.
_spread = data({"v": [1.0, 2.0, 2.0, 3.0, 3.0, 4.0]}, name="spread")
_side = render_svg(_spread + line * density + y(col.v))
assert re.search(r"rotate\(-90[^>]*>V</text>", _side) and not re.search(
    r"rotate\(-90[^>]*>Density</text>", _side), "a density on y lies on its side"
_refused_with(lambda: render_svg(_spread + line * density + y(col.v) + polar()),
              "`line * density + x(v) + polar()`")
_stages = {"stage_a": ["p", "p", "q"], "stage_b": ["u", "v", "u"]}
_refused_with(lambda: render_svg(data(_stages, name="stages") + ribbon * flow(col.stage_a, col.stage_b)
                                 + style(border_color="white")),
              '`zone * flow(<a>, <b>) + style(border_color = "white")`')
_refused_with(lambda: facet(col.stage_a, col.stage_b),
              "give each its own `facet()`: `| facet(col.stage_a) / facet(col.stage_b)`")
ok("four messages point at a spelling that draws")

# --- A column two tables share is one set of categories ----------------------------------
# Each table's `k` was ordered on its own, so `shape(k)` drew the second table's `c` and
# `d` in the first table's circle and square under a key of `a` and `b`, and `color(k)`
# colored four and keyed two. The same block runs in all four bindings.
_ta = {"x": [1.0, 2.0], "y": [1.0, 2.0], "k": ["a", "b"]}
_tb = {"x": [3.0, 4.0], "y": [3.0, 4.0], "k": ["c", "d"]}
_colored = render_svg(data(_ta, name="ta") + point + x(col.x) + y(col.y) + color(col.k)
                      + data(_tb, name="tb") + point + x(col.x) + y(col.y) + color(col.k))
_shaped = render_svg(data(_ta, name="ta") + point + x(col.x) + y(col.y) + shape(col.k)
                     + data(_tb, name="tb") + point + x(col.x) + y(col.y) + shape(col.k))
for _svg in (_colored, _shaped):
    assert all(f">{k}</text>" in _svg for k in "abcd"), "a shared column keys all four"
assert _shaped.count("<polygon") == 4, "`c` and `d` take their own glyphs"
ok("a column two tables share is one set of categories")

# --- What `repel` could not separate is said once, naming the panels -----------------------
# A faceted plot printed one unnamed line per panel. The same block runs in all four
# bindings.
_crowd = {"x": [5.0] * 200 + [1.0, 9.0], "y": [5.0] * 200 + [1.0, 9.0],
          "n": [f"a rather long label, number {i}" for i in builtins.range(1, 201)] + ["p", "q"],
          "side": ["busy"] * 200 + ["calm", "calm"]}
with contextlib.redirect_stderr(io.StringIO()) as _said:
    render_svg(data(_crowd, name="crowd") + text * repel + x(col.x) + y(col.y) + label(col.n)
               | facet(col.side))
assert ("in 1 of 2 panels: `busy` (" in _said.getvalue()
        and "`calm`" not in _said.getvalue()), _said.getvalue()
ok("a crowded repel is said once and names its panels")

# --- Seen from below, a cube's floor is numbered along its outline -----------------------
# The floor edges nearest the camera run through the middle of the picture from below, and
# at `tilt = -25` their numbers sat on the points. The same block runs in all four bindings.
_below = render_svg(data({"a": [1.0, 2.0, 3.0, 4.0, 5.0], "b": [5.0, 4.0, 3.0, 2.0, 1.0],
                          "c": [2.0, 4.0, 1.0, 5.0, 3.0]}, name="cube")
                    + point + x(col.a) + y(col.b) + z(col.c) + space(tilt=-25))
_dots = [(float(a), float(b)) for a, b in re.findall(r'<circle cx="([0-9.]+)" cy="([0-9.]+)"', _below)]
_frame = _below.split('paint-order="stroke"', 1)[1].split("</g>", 1)[0]
_labels = [(float(a), float(b)) for a, b in re.findall(r'<text x="([0-9.-]+)" y="([0-9.-]+)"', _frame)]
_xs, _ys = [d[0] for d in _dots], [d[1] for d in _dots]
assert _labels and not any(builtins.min(_xs) < lx < builtins.max(_xs)
                           and builtins.min(_ys) < ly < builtins.max(_ys) for lx, ly in _labels), \
    "seen from below, a cube's numbers sit outside the data"
ok("seen from below, a cube is numbered along its outline")

# --- A cube's numbers read on a dark panel -------------------------------------------------
# They were written in the dark defaults whatever `theme(background=)` said, dark on dark.
# The same block runs in all four bindings.
_night = render_svg(data({"a": [1.0, 2.0, 3.0], "b": [3.0, 1.0, 2.0], "c": [2.0, 3.0, 1.0]}, name="cube")
                    + point + x(col.a) + y(col.b) + z(col.c) + theme(background="black"))
_night_frame = _night.split('paint-order="stroke"', 1)[1].split("</g>", 1)[0]
assert set(re.findall(r'fill="(#[0-9a-f]+)"', _night_frame)) == {"#ffffff"}, _night_frame[:300]
ok("a cube's labels read on a dark panel")

# --- A still layer is drawn once in a played plot ------------------------------------------
# Written before every played layer, it is drawn once under the moments; it was copied
# into every moment. The same block runs in all four bindings.
_still = render_svg(data({"x": [1.0, 2.0, 3.0, 4.0], "y": [1.0, 2.0, 3.0, 4.0],
                          "year": [1957.0, 1957.0, 1962.0, 1962.0]}, name="t")
                    + rule + y(col.y) + point + x(col.x) + y(col.y) + play(col.year))
assert builtins.sum(1 for _l in _still.splitlines() if "<line" in _l and " stroke=" in _l) == 4, \
    "a still layer is drawn once in a played plot"
ok("a still layer is drawn once in a played plot")

# --- A ramped stroke is drawn as runs of one color -----------------------------------------
# A numeric `color` that does not change along a route is one polyline, where it was a
# `<line>` per segment whose caps overlapped at every vertex. The same block runs in all
# four bindings.
_ramped = render_svg(data({"x": [1.0, 2.0, 3.0, 4.0] * 2, "y": [1.0, 3.0, 2.0, 4.0, 2.0, 4.0, 3.0, 5.0],
                           "g": ["a"] * 4 + ["b"] * 4, "band": [1.0] * 4 + [2.0] * 4}, name="t")
                     + path + x(col.x) + y(col.y) + group(col.g) + color(col.band))
_lines = _ramped.splitlines()
# A data segment carries its own cap; the legend's divider does not.
assert builtins.sum(1 for _l in _lines if "<line" in _l and "stroke-linecap=" in _l) == 0, "no segments"
assert builtins.sum(1 for _l in _lines if "<polyline" in _l) == 2, "one polyline per route"
ok("a ramped stroke is drawn as runs of one color")

# --- A plot too small for what is drawn around its panel is refused ------------------------
# 60 px of width drew a panel -9 px wide with no message. The same block runs in all four
# bindings.
_refused_with(lambda: render_svg(data({"x": [1.0, 20000.0], "y": [1.0, 80.0]}, name="t")
                                 + point + x(col.x) + y(col.y) + theme(width=60)),
              "with no room to draw in")
ok("a plot too small for its axes is refused")

# --- A line whose every series has one row is refused ----------------------------------------
# It draws nothing: one row per color drew an empty panel under a legend. The same block runs
# in all four bindings.
_refused_with(lambda: render_svg(data({"n": [1.0, 2.0, 3.0], "m": [4.0, 6.0, 5.0],
                                       "g": ["p", "q", "r"]}, name="t")
                                 + line + x(col.n) + y(col.m) + color(col.g)),
              "every series has one, so nothing would be drawn")
ok("a line with one row per series is refused")

# --- A surface takes `quantile` ---------------------------------------------------------------
# Beside `bin`, as it takes the other five reductions and as a 3-D `bar` and a `zone` take
# it. The same block runs in all four bindings.
_grid = {"a": [float(i % 5 + 1) for i in builtins.range(20)],
         "b": [float(i // 5 + 1) for i in builtins.range(20)],
         "v": [float((i + 1) % 7) for i in builtins.range(20)]}
assert render_svg(data(_grid, name="grid") + surface * bin * quantile(0.9)
                  + x(col.a) + y(col.b) + z(col.v)).startswith("<svg")
ok("a surface takes quantile")

# Two blocks of one plot share no id. Ids come from the drawing, and a page
# resolves an id against the whole document, so the same plot twice on one page,
# or in two notebooks JupyterLab holds in one document, shared its clips and
# textures, and the second copy drew with the first's. Each block names them
# after itself; `render_svg()` stays one file.
import re as _re
from gog import render as _R2
_sp = data({"g": ["a", "b"], "v": [1.0, 2.0]}, "d") + bar + x(col.g) + y(col.v) + pattern(col.g)
_svg_of = lambda h: _re.search(r"<svg[\s\S]*</svg>", h).group(0)
_ids = lambda s: _re.findall(r' id="([^"]+)"', s)
_refs = lambda s: _re.findall(r"url\(#([^)]+)\)", s)
_sa, _sb = _svg_of(_R2.html_of(_sp)), _svg_of(_R2.html_of(_sp))
assert _ids(_sa), "the premise: a textured bar mints ids"
assert not set(_ids(_sa)) & set(_ids(_sb)), "two blocks of one plot share an id"
for _s in (_sa, _sb):
    assert set(_refs(_s)) <= set(_ids(_s)), "a reference left its own block"
assert render_svg(_sp) == render_svg(_sp), "render_svg() is no longer one file"
print("PASS: two blocks of one plot share no id; render_svg() stays one file")

# A width puts an edge at zero, and the largest value gets a bin of its own.
# Edges from the smallest value would put 39.6 and 44 in one bin, 39.6 to 44.6;
# folded into the last bin, 35 would share 34's bar.
def drawn_bars(svg):
    return builtins.sum(1 for l in svg.splitlines() if "<rect" in l and "fill-opacity" in l)

assert drawn_bars(render_svg(data({"v": [39.6, 44.0, 82.6]}) + bar * bin(width=5) + x(col.v))) == 3, \
    "bin(width=5) should cut at 35, 40, 45, so 39.6 and 44 fall in two bins"
assert drawn_bars(render_svg(data({"v": [34.0, 35.0]}) + bar * bin(width=1) + x(col.v))) == 2, \
    "bin(width=1) should give 35 a bin of its own, not fold it into 34's"
print("PASS: a width puts an edge at zero, and the largest value gets its own bin")

# `group` on a bar or a point splits what a statistic gathers, or what `dodge`
# and `stack` arrange: `color` without the color. A bare one changes nothing and
# is refused toward a statistic or `color`. The same block runs in all four.
_t = {"cont": ["A", "A", "A", "B", "B", "B"], "era": ["p", "q", "q", "p", "q", "p"],
      "v": [1.0, 2.0, 4.0, 3.0, 4.0, 5.0]}


def _bars(svg):
    return [_re.sub(r' (fill|stroke)="[^"]*"', "", l) for l in svg.splitlines()
            if "<rect" in l and "fill-opacity" in l and " rx=" not in l]


_grouped = render_svg(data(_t, name="t") + bar * mean * dodge + x(col.cont) + y(col.v) + group(col.era))
_colored = render_svg(data(_t, name="t") + bar * mean * dodge + x(col.cont) + y(col.v)
                      + color(col.era, legend=False))
assert len(_bars(_grouped)) == 4, "group should dodge one mean per era: four bars"
assert _bars(_grouped) == _bars(_colored), "group should place the bars where color does"
assert len(set(_re.findall(r'fill="#[0-9a-f]{6}" fill-opacity', _grouped))) == 1, \
    "group separates, it does not color"
assert render_svg(data(_t, name="t") + point * mean + x(col.cont) + y(col.v)
                  + group(col.era)).count("<circle") == 4, \
    "point * mean + group(era) should draw one mean per era: four points"
for _bare in (data(_t, name="t") + bar + x(col.cont) + y(col.v) + group(col.era),
              data(_t, name="t") + point + x(col.cont) + y(col.v) + group(col.era)):
    try:
        render_svg(_bare)
        _msg = "DREW"
    except GogError as _e:
        _msg = str(_e)
    assert "would change nothing" in _msg, f"a bare group on a bar or a point should be refused: {_msg}"
# Piled, the parts share one fill, so they are parted by a line in the panel color.
assert render_svg(data(_t, name="t") + bar * count * stack + x(col.cont)
                  + group(col.era)).count('stroke="#f5f5f8"') == 4, \
    "a group-only pile should part its four pieces with the panel color"
# A stacked area split the same way has its one seam traced in the panel color
# (summed: the table holds two rows of one era at a position, which a pile refuses).
assert len(_re.findall(r'<polyline[^>]*stroke="#f5f5f8"', render_svg(
    data(_t, name="t") + area * sum * stack + x(col.cont) + y(col.v) + group(col.era)))) == 1, \
    "a group-only stacked area should trace its one seam in the panel color"
print("PASS: group splits a bar's or a point's statistic, and a bare one is refused")

# A brushed bar keeps the width and place it has unbrushed: the writer measures
# the whole share and each pass draws its side. On a stacked bar the measure is a
# running total, so a brush on it is refused. The same block runs in all four.
_t = {"g": ["A", "A", "B", "B", "C", "C"], "c": ["p", "q", "p", "q", "p", "q"],
      "v": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]}


def _rects(svg):
    return sorted(_re.search(r'x="[^"]*" y="[^"]*" width="[^"]*" height="[^"]*"', l).group(0)
                  for l in svg.splitlines()
                  if "<rect" in l and "fill-opacity" in l and " rx=" not in l)


_plain = data(_t, name="t") + bar * dodge + x(col.g) + y(col.v) + color(col.c)
_brushed = render_svg(_plain + brush(col.v, at=(2.5, 4.5)))
assert "<g opacity=" in _brushed, "a brushed bar should dim the rest"
assert _rects(_brushed) == _rects(render_svg(_plain)), "a brush should not move or resize a bar"
try:
    render_svg(data(_t, name="t") + bar * stack + x(col.g) + y(col.v) + color(col.c)
               + brush(col.v, at=(2.5, 4.5)))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "running total" in _msg, f"a brush on a stacked bar's measure should be refused: {_msg}"
print("PASS: a brushed bar keeps its width, and a stacked bar's measure is refused")

# Layers whose transforms invent their measure on one axis must invent the same
# one: a histogram's counts and a density curve have no scale in common, so the
# pair is refused toward two plots, or toward the bins drawn as a density. Two
# tallies still share the axis, and so do `bin * density` and `density`, which
# both draw densities; the kernel's settings are refused after `bin`. The same
# block runs in all four.
_t = {"v": [1.0, 2.0, 2.0, 3.0, 3.0, 3.0, 4.0, 4.0, 5.0]}
try:
    render_svg(data(_t, name="t") + bar * bin + line * density + x(col.v))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "An axis holds one kind of number" in _msg and "`bar * bin * density`" in _msg, \
    f"counts and a density on one axis should be refused toward `bin * density`: {_msg}"
assert "<svg" in render_svg(data(_t, name="t") + bar * bin + line * bin + x(col.v)), \
    "two tallies should share their axis"
assert ">Density</text>" in render_svg(
    data(_t, name="t") + bar * bin * density + line * density + x(col.v)), \
    "the bins drawn as a density should share the curve's axis"
try:
    render_svg(data(_t, name="t") + bar * bin * density(2) + x(col.v))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "reads the bins" in _msg, f"a kernel setting after `bin` should be refused: {_msg}"
print("PASS: an axis holds one kind of number, and two tallies share one")

# A color the reading fills by itself is a mapping, so setting it too is refused;
# and a name the transform writes means the transform's column even when the table
# holds one by that name, which draws with a note. The same block runs in all four.
_t = {"gdp": [1.0, 2.0, 3.0, 1.5, 2.5, 3.5], "life": [4.0, 5.0, 6.0, 4.5, 5.5, 6.5],
      "g": ["a", "b", "a", "b", "a", "b"], "count": [9.0, 9.0, 9.0, 9.0, 9.0, 9.0]}
try:
    render_svg(data(_t, name="t") + zone * bin + x(col.gdp) + y(col.life) + style(color="black"))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "maps color to its `count` by itself" in _msg, \
    f"a set color over a heatmap's count should be refused: {_msg}"
with contextlib.redirect_stderr(io.StringIO()) as said:
    svg = render_svg(data(_t, name="t") + bar * count + x(col.g) + y(col.count))
assert "<svg" in svg and "not your table's `count` column" in said.getvalue(), \
    f"a tally named over a table's own count should draw with a note: {said.getvalue()!r}"
print("PASS: a reading's own color is a mapping, and a written name over a table's column draws with a note")

# A column a transform writes is a column: a tally sizes its points and writes its
# count on each bar, a pair not drawn yet is refused as not built, never as a
# misspelling, and a cluster tree's distance axis takes its name. The same block
# runs in all four.
_t = {"food": ["rice", "rice", "rice", "oats"],
      "nutrient": ["iron", "protein", "zinc", "iron"],
      "amount": [0.8, 2.7, 1.8, 3.4]}
svg = render_svg(data(_t, name="t") + point * count + x(col.food) + size(col.count))
_r = [float(v) for v in re.findall(r'<circle[^>]* r="([0-9.]+)"', svg)]
assert len(_r) >= 2 and _r[0] > _r[1], f"rice, counted three times, should get the larger point: {_r}"
svg = render_svg(data(_t, name="t") + bar * count + x(col.food) + text * count + label(col.count))
assert ">3<" in svg and ">1<" in svg, "each bar's count should be written on it"
try:
    render_svg(data(_t, name="t") + zone * partition(col.food, col.nutrient) + x(col.amount)
               + color(col.name))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "Color by a level of the hierarchy instead" in _msg and "not in the data" not in _msg, \
    f"a node's name on color should be refused toward the colorings that work: {_msg}"
svg = render_svg(data(_t, name="t") + text * partition(col.food, col.nutrient) + x(col.amount)
                 + label(col.depth))
assert 'fill-opacity="1.000">1<' in svg and 'fill-opacity="1.000">2<' in svg and ">1.5<" not in svg, \
    "each node should print its ring's number"
svg = render_svg(data(_t, name="t") + zone * partition(col.food, col.nutrient) + x(col.amount)
                 + color(col.depth))
assert "-ramp" not in svg and ">Depth<" in svg, "a sunburst colored by its ring should have one swatch per ring"
_pantry = {"food": ["rice", "rice", "oats", "oats", "beans", "beans"],
           "nutrient": ["iron", "protein", "iron", "protein", "iron", "protein"],
           "amount": [0.8, 2.7, 1.8, 3.4, 2.1, 8.5]}
svg = render_svg(data(_pantry, name="pantry") + path * cluster(col.amount, over=col.nutrient)
                 + x(col.food) + y(col.distance))
assert "<polyline" in svg, "a cluster tree should draw with its distance axis named"
print("PASS: a written column is judged by its channel, and a tree's distance axis takes its name")

# A number of your table is refused on rows a transform replaced: after a tally
# there is one row per food, which holds no `amount`. The column the statistic
# reads still sizes each mean, and a category is still carried. The same block
# runs in all four.
try:
    render_svg(data(_t, name="t") + point * count + x(col.food) + size(col.amount))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "which have no `amount`" in _msg and "one row for each `food`, holding its count" in _msg, \
    f"a number the tally's rows do not hold should be refused: {_msg}"
svg = render_svg(data(_t, name="t") + point * mean + x(col.food) + y(col.amount) + size(col.amount))
_r = [float(v) for v in re.findall(r'<circle[^>]* r="([0-9.]+)"', svg)]
assert len(_r) >= 2 and _r[0] < _r[1], f"the column a mean reads should size each mean, oats the larger: {_r}"
svg = render_svg(data(_t, name="t") + point * count + x(col.food) + color(col.nutrient))
assert "<circle" in svg, "a category beside a tally should still draw"
print("PASS: a number of your table is refused on rows a transform replaced")

# A text prints a summary: under `text * mean`, `label(v)` prints each group's
# mean, and a text that counts or summarizes beside horizontal bars groups by the
# category on `y`, as the bars do. The same block runs in all four.
_s = {"g": ["a", "a", "b"], "v": [1.25, 3.25, 7.0]}
svg = render_svg(data(_s, name="t") + bar * mean + x(col.g) + y(col.v) + text * mean + label(col.v))
assert ">2.25<" in svg and ">7<" in svg, "each bar's mean should be printed on it"
svg = render_svg(data(_s, name="t") + bar * count + y(col.g) + text * count + label(col.count))
assert 'fill-opacity="1.000">2<' in svg and 'fill-opacity="1.000">1<' in svg, \
    "horizontal bars should be labeled with their counts"
print("PASS: a text prints a summary, upright or on its side")

# A cluster tree colored by its distance: every vertex holds the distance it is
# drawn at, so the lines take more than one color and a legend decodes them. The
# same block runs in all four.
svg = render_svg(data(_pantry, name="pantry") + path * cluster(col.amount, over=col.nutrient)
                 + x(col.food) + color(col.distance))
_colors = set(re.findall(r'<line [^>]*stroke="(#[0-9a-f]{6})"[^>]*stroke-width="2"', svg))
assert len(_colors) >= 2 and ">Distance<" in svg, \
    f"a tree colored by distance should ramp its lines and draw a legend: {_colors}"
print("PASS: a cluster tree is colored by its distance")

# `decimals` rounds what a label prints: fixed places, so a mean of 7 prints as
# 7.0, and a column of text has no number to round. The same block runs in all four.
_d = {"g": ["a", "a", "b"], "v": [1.25, 3.35, 7.0]}
svg = render_svg(data(_d, name="t") + bar * mean + x(col.g) + y(col.v) + text * mean
                 + label(col.v, decimals=1))
assert 'fill-opacity="1.000">2.3<' in svg and 'fill-opacity="1.000">7.0<' in svg, \
    "label(v, decimals=1) should print 2.3 and 7.0"

# A label on a log axis writes the data's value, not its place on the axis: the
# means of 1, 10, 100 and of 30 print 37 and 30, never 1.568 and 1.477. The same
# block runs in all four.
_lg = {"g": ["a", "a", "a", "b"], "v": [1.0, 10.0, 100.0, 30.0]}
svg = render_svg(data(_lg, name="t") + text * mean + x(col.g) + y(col.v, scale="log")
                 + label(col.v))
assert ('fill-opacity="1.000">37<' in svg and 'fill-opacity="1.000">30<' in svg
        and ">1.568<" not in svg), "a label on a log axis should print 37 and 30"
print("PASS: a label on a log axis writes the data's value")
try:
    render_svg(data(_d, name="t") + text + x(col.g) + y(col.v) + label(col.g, decimals=1))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "is read as categories, names rather than numbers" in _msg, f"decimals on text should be refused: {_msg}"
print("PASS: a label prints the decimal places it was given")

# The labels of dodged bars stand over their own bars: `text * dodge` with
# `group(era)` takes each era's label to the tile its bar stands in, so the two
# labels of one slot are drawn at two places, and a dodged text with nothing to
# split is refused. The same block runs in all four.
_d = {"g": ["a", "a", "b", "b"], "era": ["p", "q", "p", "q"], "v": [1.0, 3.0, 2.0, 5.0]}
svg = render_svg(data(_d, name="t") + bar * dodge + x(col.g) + y(col.v) + color(col.era)
                 + text * dodge + group(col.era) + label(col.v))
_at = set(re.findall(r'<text x="([0-9.]+)"[^>]*fill-opacity="1.000">[0-9]<', svg))
assert len(_at) == 4, f"the four labels of dodged bars should stand at four places: {_at}"
try:
    render_svg(data(_d, name="t") + bar * dodge + x(col.g) + y(col.v) + color(col.era)
               + text * dodge + label(col.v))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "`text * dodge` has no groups to set side by side" in _msg, \
    f"a dodged text with nothing to split should be refused: {_msg}"
print("PASS: the labels of dodged bars stand over their own bars")

# The labels of stacked bars print each segment's own value, in the middle of its
# segment: `text * stack` with `group(era)` prints 1 and 3 in the pile of `a`,
# never the 4 its upper segment reaches, with the 3 above the 1, and a stacked
# text with nothing to split is refused. The same block runs in all four.
svg = render_svg(data(_d, name="t") + bar * stack + x(col.g) + y(col.v) + color(col.era)
                 + text * stack + group(col.era) + label(col.v))
_at = {v: float(y) for y, v in re.findall(
    r'<text x="[0-9.]+" y="([0-9.]+)"[^>]*fill-opacity="1.000">([0-9])<', svg)}
assert sorted(_at) == ["1", "2", "3", "5"], f"stacked labels should print 1, 2, 3 and 5: {_at}"
assert _at["3"] < _at["1"], "the upper segment's label should be drawn above the lower one's"
try:
    render_svg(data(_d, name="t") + bar * stack + x(col.g) + y(col.v) + color(col.era)
               + text * stack + label(col.v))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "`text * stack` has no groups to pile up" in _msg, \
    f"a stacked text with nothing to split should be refused: {_msg}"
# A card the plot cannot show is refused in its own message and does not hide
# the split (ruled 2026-12-20).
try:
    render_svg(data(_d, name="t") + bar * sum * stack + x(col.g) + y(col.v) + color(col.era)
               + text * sum * stack + label(col.v) + card(col.era))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "Add `color(era)`" in _msg and "drop `* stack`" not in _msg \
    and "this plot shows no card" in _msg, \
    f"a refused card should not hide the split a stacked text is offered: {_msg}"
print("PASS: the labels of stacked bars print each segment's own value")

# `short` writes a label's large numbers short, with K, M, B or T:
# 3811953827 prints as 3.81B, and a column of text has no number to write short.
# The same block runs in all four.
_d = {"g": ["a", "b"], "v": [3811953827.0, 586098529.0]}
svg = render_svg(data(_d, name="t") + bar + x(col.g) + y(col.v) + text + label(col.v, short=True))
assert 'fill-opacity="1.000">3.81B<' in svg and 'fill-opacity="1.000">586M<' in svg, \
    "label(v, short=True) should print 3.81B and 586M"
try:
    render_svg(data(_d, name="t") + text + x(col.g) + y(col.v) + label(col.g, short=True))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "no number to write short" in _msg, f"short on a column of text should be refused: {_msg}"
print("PASS: a label writes its large numbers short when asked")

# A point that counts lies on its side as a bar does: with the category on `y`,
# `point * count` draws one dot per category along `x`, and the dot plot piles one
# dot per row. Both were refused for naming `y`. The same block runs in all four.
_d = {"g": ["a", "a", "a", "b"]}
assert render_svg(data(_d, name="t") + point * count + y(col.g)).count("<circle") == 2, \
    "point * count + y(g) should draw one dot per category"
assert render_svg(data(_d, name="t") + point * count * stack + y(col.g)).count("<circle") == 4, \
    "point * count * stack + y(g) should draw one dot per row"
print("PASS: a point that counts lies on its side")

# A count the chain turned into a share is named, not called a misspelling:
# `bin` writes `count` and `proportion` replaces it, so `label(count)` is told
# what the rows hold instead. The same block runs in all four.
_d = {"v": [1.0, 2.0, 2.0, 3.0, 5.0]}
try:
    render_svg(data(_d, name="t") + text * bin * proportion + x(col.v) + label(col.count))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "names the `count` that `bin` writes" in _msg and "`label(proportion)` reads the share" in _msg, \
    f"label(count) after bin * proportion should name what replaced it: {_msg}"
print("PASS: a count turned into a share is named, not called a misspelling")

# A channel written before a mark that cannot take it gets the reason and the
# direction it gets written after the mark: a box takes one opacity for the whole
# layer, set with `style()` after it. The same block runs in all four.
_d = {"g": ["a", "b"], "v": [1.0, 2.0]}
try:
    render_svg(data(_d, name="t") + x(col.g) + y(col.v) + opacity(col.v) + box)
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "`box` takes one opacity for the whole layer" in _msg and "`style(opacity = )` after `box`" in _msg, \
    f"a plot-wide opacity no mark takes should get the layer's direction: {_msg}"
print("PASS: a channel written before the marks gets the layer's direction")

# An argument refused on a channel gives that channel's own reason: `group`
# prints no numbers for `decimals` to round, and a label prints text, with no
# range for `limits` to cut. The same block runs in all four.
_d = {"g": ["a", "b"], "v": [1.0, 2.0]}
def _why(thunk):
    try:
        thunk()
        return "DREW"
    except GogError as e:
        return str(e)
_m1 = _why(lambda: render_svg(data(_d, name="t") + line + x(col.v) + y(col.v) + group(col.g, decimals=1)))
_m2 = _why(lambda: render_svg(data(_d, name="t") + text + x(col.g) + y(col.v) + label(col.v, limits=(1, 2))))
assert "`group` tells categories apart and prints no numbers" in _m1, f"decimals on group: {_m1}"
assert "`label` prints each value as text rather than measuring it" in _m2, f"limits on label: {_m2}"
print("PASS: an argument refused on a channel gives that channel's reason")

# A date against a number is the axis the bars stand on, as a category is: bars
# with the dates on `y` are horizontal. A bar between a date and a category has
# nothing to measure and is refused. The same block runs in all four.
_d = {"day": [date(2024, 3, 1), date(2024, 3, 2), date(2024, 3, 3)],
      "orders": [3.0, 5.0, 4.0], "shop": ["a", "b", "c"]}
_svg = render_svg(data(_d, name="t") + bar + x(col.orders) + y(col.day))
_w = [float(m) for m in re.findall(r'<rect[^>]* width="([0-9.]+)"[^>]*fill-opacity', _svg)]
assert len(_w) == 3 and len({round(v) for v in _w}) == 3, \
    f"bar + x(orders) + y(day) should draw three bars of three lengths along x: {_w}"
try:
    render_svg(data(_d, name="t") + bar + x(col.day) + y(col.shop))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "Write a continuous column on `y` instead, `bar + x(day) + y(<measure>)`" in _msg, f"date against a category: {_msg}"
print("PASS: a date against a number is where the bars stand")

# One stacked bar can be horizontal: a statistic reading `x`, with no `y`, draws
# one bar along `x`, as `y` alone draws one upright. The same block runs in all four.
_d = {"g": ["a", "b", "c"], "v": [1.0, 2.0, 3.0]}
_svg = render_svg(data(_d, name="t") + bar * sum * stack + x(col.v) + color(col.g))
_r = [s for s in re.findall(r'<rect[^>]*fill-opacity[^>]*>', _svg) if " rx=" not in s]
assert len(_r) == 3 and len({re.search(r' y="([0-9.]+)"', s).group(1) for s in _r}) == 1, \
    "bar * sum * stack + x(v) should draw three segments in one band"
print("PASS: one stacked bar can be horizontal")

# A share of a sum is named `proportion`, as a share of a count is: the axis is
# titled Proportion and `label(proportion)` prints each share. The same block runs
# in all four.
_d = {"g": ["a", "a", "b"], "v": [1.0, 2.0, 3.0]}
_svg = render_svg(data(_d, name="t") + bar * sum * proportion + x(col.g) + y(col.v)
                  + text * sum * proportion + label(col.proportion, decimals=2))
assert ">Proportion<" in _svg and ">0.50<" in _svg, \
    "bar * sum * proportion should title its axis Proportion and label 0.50"
print("PASS: a share of a sum is named proportion")

# One numeric column on `size` and `opacity` is one key, as one category on
# `color` and `shape` is; a color ramp keeps its strip beside the size key. The
# same block runs in all four.
_d = {"a": [1.0, 2.0, 3.0, 4.0], "v": [1.0, 2.0, 3.0, 4.0]}
assert render_svg(data(_d, name="t") + point + x(col.a) + y(col.a) + size(col.v)
                  + opacity(col.v)).count(">V<") == 1, "size and opacity: one key"
assert render_svg(data(_d, name="t") + point + x(col.a) + y(col.a) + color(col.v)
                  + size(col.v)).count(">V<") == 2, "a color ramp keeps its strip"
print("PASS: one number on size and opacity is one key")

# After `sum * proportion` the column `sum` read still holds the sums, and the
# shares are `proportion`: bars stand at the shares and `label(v)` prints each sum.
# A share named where the chain only counts is said so, not called a misspelling.
# The same block runs in all four.
_d = {"g": ["a", "a", "b"], "v": [1.0, 2.0, 4.0]}
_svg = render_svg(data(_d, name="t") + bar * sum * proportion + x(col.g) + y(col.v)
                  + text * sum * proportion + label(col.v))
assert 'fill-opacity="1.000">3<' in _svg and 'fill-opacity="1.000">4<' in _svg, "the sums 3 and 4"
try:
    render_svg(data(_d, name="t") + text * count + x(col.g) + label(col.proportion))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "has no `proportion`: its rows hold `count`" in _msg, _msg
print("PASS: sums stay beside their shares, and a share the chain never wrote is named")

# A tally ranks by how many rows each category has, so `order()` names the column
# the tally writes: `order(count)` puts `b` (three rows) before `a` (two), and a
# number of the table it would never read is refused toward it. `play`, `group`,
# `facet` and `brush` read the table's rows before any transform runs, so a name a
# transform writes is refused there. The same block runs in all four.
_d = {"g": ["a", "a", "b", "b", "b"], "v": [1.0, 10.0, 5.0, 1.0, 1.0]}
_svg = render_svg(data(_d, name="t") + bar * count + x(col.g) + order(col.count, desc=True))
assert _svg.index(">b</text>") < _svg.index(">a</text>"), "order(count, desc) puts b first"
_svg = render_svg(data(_d, name="t") + bar * proportion + x(col.g) + order(col.proportion))
assert _svg.index(">a</text>") < _svg.index(">b</text>"), "order(proportion) puts a first"
for _sentence, _says in [
    (lambda: render_svg(data(_d, name="t") + bar * count + x(col.g) + order(col.v)),
     "would never read `v`"),
    (lambda: render_svg(data(_d, name="t") + point * count + x(col.g) + play(col.count)),
     "before any transform runs"),
]:
    try:
        _sentence()
        _msg = "DREW"
    except GogError as _e:
        _msg = str(_e)
    assert _says in _msg, _msg
print("PASS: order() reads the column a tally writes, and a written name cannot split the rows")

# `cumulative` adds each position to the ones before it and writes the total to
# `cumulative`, while the column it adds up keeps each row's value. Its `share`
# ends the total at 1, and the two refusals point at the sentences that draw:
# `proportion` beside it, and `order()` on the axis it runs along. The same block
# runs in all four.
_d = {"k": ["a", "b", "c"], "v": [10.0, 25.0, 40.0]}
_svg = render_svg(data(_d, name="t") + bar * cumulative + x(col.k) + y(col.v)
                  + text * cumulative + label(col.cumulative))
assert ">35</text>" in _svg and ">75</text>" in _svg, "label(cumulative) prints the totals"
_svg = render_svg(data(_d, name="t") + bar * cumulative(share=True) + x(col.k) + y(col.v)
                  + text * cumulative(share=True) + label(col.cumulative))
assert ">0.467</text>" in _svg, "cumulative(share=True) ends the total at 1"
# A sorted axis adds up in its own order (the Pareto chart): c, b, a.
_svg = render_svg(data(_d, name="t") + bar * cumulative + x(col.k) + y(col.v)
                  + order(col.v, desc=True) + text * cumulative + label(col.cumulative))
assert ">40</text>" in _svg and ">65</text>" in _svg, "order(v, desc=True) adds up as 40, 65, 75"
# On its side, a label adds up down the category axis too.
_svg = render_svg(data(_d, name="t") + bar + y(col.k) + x(col.v)
                  + text * cumulative + label(col.cumulative))
assert ">35</text>" in _svg, "text * cumulative on its side prints the total 35"
for _sentence, _says in [
    (lambda: render_svg(data(_d, name="t") + bar * proportion * cumulative + x(col.k)),
     "with its `share` set to true"),
    (lambda: render_svg(data(_d, name="t") + bar * cumulative + x(col.k) + y(col.v)
                        + order(col.cumulative)),
     "would sort the categories of `k` by the running totals"),
    (lambda: render_svg(data(_d, name="t") + bar * cumulative + x(col.k) + y(col.k) + z(col.v)
                        + space()),
     "no one axis to add the total along"),
]:
    try:
        _sentence()
        _msg = "DREW"
    except GogError as _e:
        _msg = str(_e)
    assert _says in _msg, _msg
print("PASS: cumulative draws the running total beside each value")

# `center = TRUE` on an interval whose statistic computes no center was drawn
# with no dot and no word; it is refused toward the statistics that compute one.
# A bordered ribbon is handed the line that traces its edges, written out. The
# same block runs in all four.
_d = {"g": ["a", "a", "b", "b"], "v": [1.0, 3.0, 2.0, 5.0]}
for _sentence, _says in [
    (lambda: render_svg(data(_d, name="t") + interval * range + x(col.g) + y(col.v) + style(center=True)),
     "asks this interval for its center dot, but `range` computes none"),
    (lambda: render_svg(data(_d, name="t") + ribbon * range + x(col.g) + y(col.v)
                        + style(border_color="black")),
     "add `line * range` to trace both of its edges"),
]:
    try:
        _sentence()
        _msg = "DREW"
    except GogError as _e:
        _msg = str(_e)
    assert _says in _msg, _msg
render_svg(data(_d, name="t") + interval * range + x(col.g) + y(col.v) + style(center=False))
render_svg(data(_d, name="t") + interval * confidence + x(col.g) + y(col.v) + style(center=True))
print("PASS: center asks for a dot the statistic computes, and a ribbon's border names its line")

# Two sheets over one ground: `group` draws each (two 3 x 3 grids, 4 faces apiece),
# and without it the second sheet's rows no longer overwrite the first's in
# silence; they are refused toward `group()`. The same block runs in all four.
import re as _re
_two = {"east": [1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3], "north": [1, 1, 1, 2, 2, 2, 3, 3, 3, 1, 1, 1, 2, 2, 2, 3, 3, 3],
        "z": [2, 3, 4, 3, 4, 5, 4, 5, 6, 5, 6, 7, 6, 7, 8, 7, 8, 9], "sheet": ["low", "low", "low", "low", "low", "low", "low", "low", "low", "high", "high", "high", "high", "high", "high", "high", "high", "high"]}
_svg = render_svg(data(_two, name="two") + surface + x(col.east) + y(col.north) + z(col.z)
                  + group(col.sheet))
_faces = len(_re.findall(r'<path d="M[^"]*Z" fill="[^"]*" fill-opacity', _svg))
assert _faces == 8, f"group on a surface should draw two sheets of 4 faces; drew {_faces}"
try:
    render_svg(data(_two, name="two") + surface + x(col.east) + y(col.north) + z(col.z))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "crossing that another row already holds" in _msg and "`group(sheet)`" in _msg, _msg
print("PASS: a surface draws one sheet per group and refuses a crossing stated twice")

# A ribbon whose every band is one row would draw nothing, and is refused toward
# leaving the split out; an axis nobody bound carries no numbers (a lone rule's
# x was fitted to 0 to 1). The same block runs in all four.
_t = {"g": ["a", "b", "a", "b"], "x": [1.0, 1.0, 2.0, 2.0], "v": [60.0, 65.0, 70.0, 80.0]}
try:
    render_svg(data(_t, name="t") + ribbon * range + x(col.x) + y(col.v) + color(col.g))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "the ribbon would draw nothing" in _msg and "Leave out `color(g)`" in _msg, _msg
_svg = render_svg(data(_t, name="t") + rule + y(col.v))
assert ">0.2</text>" not in _svg and ">70</text>" in _svg, "a lone rule's unbound x has no numbers"
print("PASS: a ribbon of one-row bands is refused, and an unbound axis has no numbers")

# On a map, a path crossing the 180th meridian is two strokes, one each side of
# the seam, not one line across the whole map; and a map with no longitude spans
# the world. The same block runs in all four.
_t = {"lon": [160.0, 175.0, -175.0, -160.0], "lat": [0.0, 5.0, 10.0, 15.0], "g": ["a"] * 4}
_route = data(_t, name="t") + path + x(col.lon) + y(col.lat) + group(col.g)
_around = data({"lon": [-170, 0, 170], "lat": [-50, 0, 60]}, name="around")
_strokes = [len(_re.findall(r'<polyline[^>]*stroke="#4e79a7"', render_svg(_p)))
            for _p in (_route + _around + point + x(col.lon) + y(col.lat) + map(), _route + map())]
# Alone, the path is a map of its own part of the earth, which has no seam.
assert _strokes == [2, 1], f"a path across the seam should be two strokes, and one alone; drew {_strokes}"
_svg = render_svg(data({"lat": [0.0]}, name="eq") + rule + y(col.lat) + map())
assert ">120\u00b0W</text>" in _svg, "a map with no longitude spans the world"
print("PASS: a map cuts a path at the seam, and spans the world with no longitude")

# `stack` piles one value for each group at a position, so two rows of one group
# there are refused, toward a statistic or a split that names each row; and a bar
# on an uneven number axis is at least a pixel thick (it was 0.00 px). The same
# block runs in all four.
_t = {"q": ["Q1"] * 4, "kind": ["a", "a", "b", "b"],
      "shop": ["north", "south", "north", "south"], "v": [1.0, 2.0, 3.0, 4.0]}
try:
    render_svg(data(_t, name="t") + bar * stack + x(col.q) + y(col.v) + color(col.kind))
    _msg = "DREW"
except GogError as _e:
    _msg = str(_e)
assert "one value for each group" in _msg and "`bar * sum * stack`" in _msg \
    and "`+ group(shop)`" in _msg, _msg
render_svg(data(_t, name="t") + bar * sum * stack + x(col.q) + y(col.v) + color(col.kind))
render_svg(data(_t, name="t") + bar * stack + x(col.q) + y(col.v) + color(col.kind) + group(col.shop))
_svg = render_svg(data({"g": [0.0, 0.00001, 50000.0], "v": [10.0, 20.0, 30.0]}, name="u")
                  + bar + x(col.g) + y(col.v))
_thin = len(_re.findall(r'width="1.00" height="[^"]*" fill="[^"]*" fill-opacity', _svg))
assert _thin == 3, f"bars on an uneven axis should each be one pixel wide; found {_thin}"
# A segment of a pile under half a pixel is drawn, or the pile shows a gap.
_svg = render_svg(data({"q": ["Q1"] * 3, "g": ["a", "b", "c"], "v": [100.0, 0.001, 100.0]}, name="w")
                  + bar * stack + x(col.q) + y(col.v) + color(col.g))
_segs = len(_re.findall(r'fill-opacity="[^"]*" stroke=', _svg))
assert _segs == 3, f"a pile should draw its thin middle segment; drew {_segs}"
print("PASS: a pile holds one value for each group, and a bar is at least a pixel thick")

# The chain grid's walk: `bin * bounds`, a pile on an estimate, and `jitter` with
# no category band are refused; under `flow` a second transform gets the one
# refusal that names `flow`. The same block runs in all four.
def _refused(thunk, want):
    try:
        render_svg(thunk())
        msg = "DREW"
    except GogError as e:
        msg = str(e)
    assert want in msg, f"expected {want!r}; got: {msg}"
    return msg
_b = {"s": [1.0, 2.0, 3.0, 4.0], "lo": [0.0, 1.0, 2.0, 3.0], "hi": [2.0, 3.0, 4.0, 5.0]}
_refused(lambda: data(_b, name="b") + line * bin * bounds(col.lo, col.hi) + x(col.s),
         "`bounds` has nothing to measure in them")
_e = {"v": [1.0, 2.0, 3.0, 2.0, 3.0, 4.0], "g": ["a"] * 3 + ["b"] * 3}
_refused(lambda: data(_e, name="e") + area * density * stack + x(col.v) + color(col.g), "do not line up")
_refused(lambda: data(_e, name="e") + point * bin * jitter + x(col.v), "neither axis is categorical")
_refused(lambda: data(_e, name="e") + point * bin * mean * stack + x(col.v) + y(col.v),
         "measures each bin instead of counting its rows")
_refused(lambda: data(_e, name="e") + point * bin * cumulative * stack + x(col.v), "would draw each row many times")
_f = {"cls": ["1st", "2nd"], "sx": ["F", "M"]}
for _t in (dodge, cumulative):
    _msg = _refused(lambda: data(_f, name="f") + text * flow(col.cls, col.sx) * _t + label(col.name),
                    "gives `flow` a second transform")
    assert "no groups" not in _msg and "asked for shares" not in _msg, _msg
print("PASS: the chain walk's refusals: bin * bounds, a pile on an estimate, jitter with no band, one refusal under flow")

# A running total has a value at every position for every group: `a` has no row at
# t = 3, and its total there is still 30, so the label prints twice. The same block
# runs in all four.
_t = {"t": [1.0, 2.0, 1.0, 2.0, 3.0], "g": ["a", "a", "b", "b", "b"], "v": [10.0, 20.0, 1.0, 2.0, 3.0]}
_svg = render_svg(data(_t, name="t") + text * cumulative + x(col.t) + y(col.v) + color(col.g)
                  + label(col.cumulative))
assert len(_re.findall(r'fill-opacity="[^"]*">30</text>', _svg)) == 2, \
    "a group's running total should carry past its last row"
print("PASS: a running total carries to every position for every group")

# Transforms against spaces: the cube refuses what it does not draw, a count on a
# map is not a latitude, a latitude past a pole is no place, and a sentence whose
# hint met its own rule no longer crashes the engine. The same block runs in all four.
_c3 = {"food": ["bread", "bread", "rice", "rice"], "nutrient": ["fat"] * 4,
       "method": ["raw", "fried", "raw", "fried"], "amount": [1.0, 2.0, 3.0, 4.0]}
_refused(lambda: data(_c3, name="c3") + bar + x(col.food) + y(col.nutrient) + z(col.amount)
         + color(col.method), "draws one solid in each cell")
_refused(lambda: data(_c3, name="c3") + bar * dodge + x(col.food) + y(col.nutrient) + z(col.amount)
         + color(col.method), "does not say which way")
assert "<circle" in render_svg(data(_c3, name="c3") + point * jitter + x(col.food) + y(col.nutrient)
                               + z(col.amount))
_refused(lambda: data(_c3, name="c3") + bar * count + x(col.food) + space(), "needs `y()`")
# A solid in the cube needs a cell of the floor, and a number owns none, so a
# box there is refused rather than drawn as an empty cube (ruled 2026-12-11). A
# bar there is a spike, a line as wide as `size` sets, and `range` stands a
# whisker at each point of the floor; `bounds` stays refused (ruled 2026-12-12).
_n3 = {"a": [1.0, 1.0, 2.0, 2.0], "b": [1.0, 2.0, 1.0, 2.0], "h": [1.0, 2.0, 3.0, 4.0],
       "lo": [0.5, 1.5, 2.5, 3.5], "p": ["u", "u", "v", "v"], "q": ["s", "t", "s", "t"]}
_spikes = render_svg(data(_n3, name="n3") + bar + x(col.a) + y(col.b) + z(col.h) + size(col.h))
_widths = sorted(float(w) for w in re.findall(
    r'stroke-width="([0-9.]+)" stroke-opacity="0.900" stroke-linecap="round"', _spikes))
assert _widths == [1.0, 2.67, 4.33, 6.0], f"a spike on a numeric floor should take its row's width, got {_widths}"
_refused(lambda: data(_n3, name="n3") + bar + x(col.p) + y(col.q) + z(col.h) + style(size=2),
         "a bar is a line only where it is a spike")
_refused(lambda: data(_n3, name="n3") + box + x(col.a) + y(col.q) + z(col.h),
         "a `box` in the cube needs a cell of the floor")
_whiskers = render_svg(data(_n3, name="n3") + interval * range + x(col.a) + y(col.q) + z(col.h))
assert _whiskers.count('stroke="#4e79a7" stroke-width="1.5"') >= 4, \
    "`interval * range` on a numeric floor should stand a whisker at each point"
_refused(lambda: data(_n3, name="n3") + interval * bounds(col.lo, col.h) + x(col.p) + y(col.q) + z(col.h),
         "`interval * bounds` in the cube is valid grammar")
assert "<path " in render_svg(data(_n3, name="n3") + bar * bin * mean + x(col.a) + y(col.b) + z(col.h)), \
    "`bar * bin * mean` on a numeric floor should draw its bars"
_refused(lambda: data({"lon": [10.0, 10.0, 50.0], "lat": [0.0, 60.0, 30.0]}, name="g") + point * count
         + x(col.lon) + map(), "would be drawn as degrees")
_refused(lambda: data({"lon": [10.0, 10.0, 50.0], "lat": [0.0, 60.0, 30.0]}, name="g") + point
         + x(col.lon, scale="log") + y(col.lat) + map(), "warps an axis")
# A latitude past a pole is no place, on a map or a globe, in the same words.
_w = {"lon": [120.0, 10.0], "lat": [30.0, 60.0]}
_refused(lambda: data(_w, name="w") + point + x(col.lat) + y(col.lon) + map(),
         "`lon` is beyond that in 1 row(s) of `w` (the first is 120)")
_refused(lambda: data(_w, name="w") + point + x(col.lat) + y(col.lon) + globe(),
         "`lon` is beyond that in 1 row(s) of `w` (the first is 120)")
# A longitude beyond a whole turn is no place either, while 0 to 360 and a track
# past the date line are ways to write one (ruled 2026-12-16).
_e = {"lon": [277.6, 49357.0], "lat": [0.0, 10.0]}
_refused(lambda: data(_e, name="e") + point + x(col.lon) + y(col.lat) + map(),
         "`lon` is beyond a whole turn in 1 row(s) of `e` (the first is 49357)")
_refused(lambda: data(_e, name="e") + point + x(col.lon) + y(col.lat) + globe(),
         "`lon` is beyond a whole turn in 1 row(s) of `e` (the first is 49357)")
assert "<circle" in render_svg(data({"lon": [350.0, -200.0], "lat": [0.0, 10.0]}, name="r") + point
                               + x(col.lon) + y(col.lat) + map())
# A density on an interval is offered the ribbon's violin, and that sentence draws.
_refused(lambda: data(_c3, name="c3") + interval * density + x(col.food) + y(col.amount),
         "`ribbon * density + x(<category>) + y(<measure>)` is the violin")
assert "<polygon" in render_svg(data(_c3, name="c3") + ribbon * density + x(col.food) + y(col.amount))
# A mark refused a collision modifier is told the pile it takes (ruled 2026-12-16),
# where the pile draws, and to drop the modifier where it does not (ruled
# 2026-12-18): split by `food`, each band would have one position.
_refused(lambda: data(_c3, name="c3") + step * dodge + x(col.food) + y(col.amount) + color(col.method),
         "`area * stack` draws each as a filled band")
_refused(lambda: data(_c3, name="c3") + area * jitter + x(col.food) + y(col.amount) + color(col.method),
         "`area * stack` draws each as a filled band")
assert "<polygon" in render_svg(data(_c3, name="c3") + area * stack + x(col.food) + y(col.amount) + color(col.method))
_refused(lambda: data(_c3, name="c3") + step * dodge + x(col.food) + y(col.amount) + color(col.food),
         "Drop `* dodge`")
_refused(lambda: data(_c3, name="c3") + area * jitter + x(col.food) + y(col.amount) + color(col.food),
         "Drop `* jitter`")
_refused(lambda: data({"lon": [10.0, 10.0, 50.0], "lat": [0.0, 60.0, 30.0], "side": ["a", "a", "b"]}, name="g")
         + zone * bin + x(col.lon) + y(col.lat) + group(col.side) + map(), "cuts the rows into cells")
# A map draws the cells `bin` cuts, each bent into a ring; hexagons are refused.
_g = {"lon": [10.0, 10.0, 50.0], "lat": [0.0, 60.0, 30.0]}
assert 'fill-rule="evenodd"' in render_svg(data(_g, name="g") + zone * bin + x(col.lon) + y(col.lat) + map()), \
    "a map draws its cells as rings"
_refused(lambda: data(_g, name="g") + zone * bin(tiling="hex") + x(col.lon) + y(col.lat) + map(), "geodesic grid")
# The globe draws the same cells, and a spike in each; a spike holds one value.
assert 'fill-rule="evenodd"' in render_svg(data(_g, name="g") + zone * bin + x(col.lon) + y(col.lat)
                                           + globe(turn=30, tilt=30)), "a globe draws its cells as rings"
assert 'stroke-width="2.5"' in render_svg(data(_g, name="g") + bar * bin + x(col.lon) + y(col.lat)
                                          + globe(turn=30, tilt=30)), "a globe draws a spike in each cell"
_gs = {"lon": [10.0, 10.0, 50.0], "lat": [0.0, 60.0, 30.0], "side": ["a", "a", "b"]}
_refused(lambda: data(_gs, name="g") + bar * bin + x(col.lon) + y(col.lat) + color(col.side) + globe(),
         "raises one spike in each cell")
_refused(lambda: data(_gs, name="g") + bar * bin * stack + x(col.lon) + y(col.lat) + color(col.side) + globe(),
         "Drop `* stack`")
_refused(lambda: data(_g, name="g") + bar * bin(tiling="hex") + x(col.lon) + y(col.lat) + globe(), "geodesic grid")
print("PASS: the spaces refuse what they do not draw, and a hint's own rule cannot crash the engine")

# An `interval` draws `bounds(start = , end = )` as a whisker along the other axis,
# at each row's place on the measured one, and both pairs draw both (ruled
# 2026-12-12). Before it, a whisker along `x` beside a point layer could not be
# written. The same block runs in all four.
_e = {"a": [100.0, 200.0, 300.0], "b": [1.0, 2.0, 3.0], "alo": [80.0, 170.0, 260.0],
      "ahi": [130.0, 220.0, 330.0], "blo": [0.6, 1.7, 2.5], "bhi": [1.5, 2.4, 3.3],
      "g": ["p", "q", "r"]}


def _spans(svg):
    found = _re.findall(r'<line x1="([-\d.]+)" y1="([-\d.]+)" x2="([-\d.]+)" y2="([-\d.]+)" '
                        r'stroke="#4e79a7"', svg)
    v = [tuple(float(n) for n in f) for f in found]
    long = [t for t in v if ((t[2] - t[0]) ** 2 + (t[3] - t[1]) ** 2) ** 0.5 > 9]
    return (len([t for t in long if abs(t[1] - t[3]) < 1e-6]),
            len([t for t in long if abs(t[0] - t[2]) < 1e-6]))


_both = render_svg(data(_e, name="e") + point + x(col.a) + y(col.b)
                   + interval * bounds(col.blo, col.bhi, start=col.alo, end=col.ahi))
assert _spans(_both) == (3, 3), "both pairs draw a whisker each way per row"
_across = render_svg(data(_e, name="e") + point + x(col.a) + y(col.b)
                     + interval * bounds(start=col.alo, end=col.ahi))
assert _spans(_across) == (3, 0), "start and end alone draw whiskers along x"
_refused(lambda: data(_e, name="e") + interval * bounds(start=col.alo) + x(col.a) + y(col.b),
         "was given `start` but not the other half")
_refused(lambda: data(_e, name="e") + interval * bounds(start=col.alo, end=col.ahi) + x(col.g) + y(col.b),
         "`x(g)` holds categories")
_refused(lambda: data(_e, name="e") + interval * bounds(start=col.alo, end=col.ahi) + x(col.a),
         "this layer has no `y`")
_refused(lambda: data(_e, name="e") + interval * bounds(start=col.alo, end=col.ahi) * dodge + x(col.a)
         + y(col.b) + color(col.g), "`dodge` sets whiskers side by side")
print("PASS: an interval draws start and end along the other axis, and both pairs along both")

# Channels against spaces: a boundary zone takes its pattern, the cube and the
# globe refuse a hatch they cannot draw, and nest's layers play together. The
# same block runs in all four.
_r = {"lon": [0.0, 10.0, 10.0, 0.0, 0.0, 20.0, 30.0, 30.0, 20.0, 20.0],
      "lat": [0.0, 0.0, 10.0, 10.0, 0.0, 0.0, 0.0, 10.0, 10.0, 0.0], "g": ["a"] * 5 + ["b"] * 5}
_svg = render_svg(data(_r, name="r") + zone + x(col.lon) + y(col.lat) + group(col.g) + pattern(col.g) + map())
assert len(_re.findall(r'fill-rule="evenodd" fill="url\(#', _svg)) == 1, "the second region is hatched"
_c3 = {"a": ["p", "q"], "b": ["u", "u"], "k": ["one", "two"], "v": [1.0, 2.0]}
_refused(lambda: data(_c3, name="c3") + bar + x(col.a) + y(col.b) + z(col.v) + pattern(col.k), "foreshortens")
_n = {"a": ["p", "q", "p"], "n": ["x", "y", "z"], "v": [1.0, 2.0, 3.0]}
_refused(lambda: data(_n, name="n") + bar + x(col.a) + y(col.v) + text + label(col.n) + play(col.a) + nest(),
         "before the marks")
print("PASS: a boundary zone takes its pattern, a hatch the space cannot draw is refused, nest plays together")

# Settings against spaces: a cube's bar takes its border, and a globe's spike
# refuses a gap it has no slot for. The same block runs in all four.
_svg = render_svg(data({"a": ["p", "q"], "b": ["u", "u"], "v": [1.0, 2.0]}, name="c3") + bar + x(col.a)
                  + y(col.b) + z(col.v) + style(border_color="black", border_size=3))
assert 'stroke="black" stroke-width="3"' in _svg, "a cube bar takes its border"
_refused(lambda: data({"lon": [10.0, 50.0], "lat": [0.0, 30.0], "h": [1.0, 2.0]}, name="g") + bar + x(col.lon)
         + y(col.lat) + z(col.h) + style(gap=0.5) + globe(), "is a spike")
print("PASS: a cube bar takes its border, and a globe spike refuses a gap")

# Channels against transforms: under `partition` a color must be a level. The
# same block runs in all four.
_sp = {"g": ["a", "a", "b"], "i": ["x", "y", "z"], "v": [1.0, 2.0, 3.0]}
_refused(lambda: data(_sp, name="sp") + zone * partition(col.g) + x(col.v) + color(col.i), "`partition(g, i)`")
render_svg(data(_sp, name="sp") + zone * partition(col.g, col.i) + x(col.v) + color(col.i))
print("PASS: under partition a color must be a level")

# Values a table can hold and a picture cannot. A control character in a
# category is drawn as U+FFFD, so the file stays XML; an infinite number is
# refused, where `json.dumps` raised a raw ValueError; a length of time is
# refused, and the conversion the message names draws. The same block runs in
# all four.
import datetime as _dt
_svg = render_svg(data({"a": ["x\x01y", "z"], "b": [1.0, 2.0]}, name="cc") + bar + x(col.a) + y(col.b))
assert "x�y" in _svg and "\x01" not in _svg, "a control character is drawn as U+FFFD"
_refused(lambda: data({"a": [1.0, float("inf")], "b": [1.0, 2.0]}, name="inf") + point + x(col.a) + y(col.b),
         "column `a` of `inf` holds inf, which is not a number a scale can place")
_refused(lambda: data({"a": [_dt.timedelta(hours=1), _dt.timedelta(hours=2)], "b": [1.0, 2.0]}, name="d")
         + point + x(col.a) + y(col.b), "no scale for a duration")
render_svg(data({"a": [_dt.timedelta(hours=1).total_seconds() / 3600, 2.0], "b": [1.0, 2.0]}, name="d")
           + point + x(col.a) + y(col.b))
# In a column the sentence never names, either one changes nothing, as a missing
# value there changes nothing.
_both = {"a": [1.0, float("inf")], "d": [_dt.timedelta(hours=1)] * 2, "b": [1.0, 2.0]}
assert render_svg(data(_both, name="t") + point + x(col.b) + y(col.b)) == \
    render_svg(data({"b": [1.0, 2.0]}, name="t") + point + x(col.b) + y(col.b)), \
    "an infinity or a duration in a column the sentence never names changes nothing"
print("PASS: a control character is drawn as U+FFFD, and an infinity and a duration are refused")

# The tables Python's libraries hand over. numpy's `datetime64[ns]` lost its unit
# in `tolist()` and drew as a number axis; a pyarrow Table failed with a raw
# KeyError; a polars LazyFrame with polars' own TypeError. (Python alone: these
# are Python's types.)
_plain = render_svg(data({"a": [1.0, 2.0], "b": [3.0, 4.0]}, name="lib") + point + x(col.a) + y(col.b))
try:
    import numpy as _np
except ImportError:
    print("SKIP: numpy not installed")
else:
    _days = render_svg(data({"a": _np.array(["2024-01-01", "2024-03-01"], dtype="datetime64[D]"),
                             "b": [3.0, 4.0]}, name="lib") + point + x(col.a) + y(col.b))
    _nanos = render_svg(data({"a": _np.array(["2024-01-01", "2024-03-01"], dtype="datetime64[ns]"),
                              "b": [3.0, 4.0]}, name="lib") + point + x(col.a) + y(col.b))
    assert ">Mar 4<" in _days and ">Mar 4<" in _nanos, "a datetime64 column draws a calendar axis at any unit"
    _refused(lambda: data({"a": _np.array([1, 2], dtype="timedelta64[h]"), "b": [3.0, 4.0]}, name="lib")
             + point + x(col.a) + y(col.b), "no scale for a duration")
    print("PASS: numpy datetime64 draws dates at every unit, and timedelta64 is refused")
try:
    import pyarrow as _pa
except ImportError:
    print("SKIP: pyarrow not installed")
else:
    assert render_svg(data(_pa.table({"a": [1.0, 2.0], "b": [3.0, 4.0]}), name="lib")
                      + point + x(col.a) + y(col.b)) == _plain, "a pyarrow Table draws as a dict does"
    _levels = _pa.DictionaryArray.from_arrays(_pa.array([2, 0, 1]), _pa.array(["low", "mid", "high"]))
    _svg = render_svg(data(_pa.table({"a": _levels, "b": [3.0, 4.0, 5.0]}), name="lib") + bar + x(col.a) + y(col.b))
    assert _svg.index(">low<") < _svg.index(">mid<") < _svg.index(">high<"), "a dictionary keeps its order"
    print("PASS: a pyarrow Table draws, and a dictionary column keeps its declared order")
try:
    import polars as _pl
except ImportError:
    print("SKIP: polars not installed")
else:
    _refused(lambda: data(_pl.LazyFrame({"a": [1.0, 2.0], "b": [3.0, 4.0]}), name="lib")
             + point + x(col.a) + y(col.b), "Collect it first")
    print("PASS: a polars LazyFrame is refused with the call that runs it")

# `straight` is the least-squares line and `straight_band` its band, as `smooth`
# and `smooth_band` are the curve and its band. A ribbon fills the band, its level
# reaches the engine, a level outside (0, 1) is refused, and a log `y` axis is
# refused, where the line would be drawn as a curve. The same block runs in all four.
_fit = {"x": [1.0, 2.0, 3.0, 4.0, 5.0, 7.0], "y": [2.1, 3.9, 6.2, 7.8, 10.1, 14.2]}


def _straight_band(*args):
    return render_svg(data(_fit, name="fit") + ribbon * straight_band(*args) + line * straight
                      + x(col.x) + y(col.y))


assert "<polygon" in _straight_band() and "derived by straight_band" in _straight_band()
assert _straight_band(0.5) != _straight_band(0.99), "the band's level did not reach the engine"
refuses("straight_band(1.5)", lambda: straight_band(1.5))
# On a log y axis the line is fitted to the logarithms, so it is straight on screen.
_logged = render_svg(data(_fit, name="fit") + line * straight + x(col.x) + y(col.y, scale="log"))
_xy = [tuple(float(v) for v in p.split(",")) for p in
       re.search(r'<polyline points="([^"]+)"', _logged).group(1).split()]
(_x0, _y0), (_x1, _y1) = _xy[0], _xy[-1]
assert len(_xy) > 2 and all(abs(y - (_y0 + (x - _x0) / (_x1 - _x0) * (_y1 - _y0))) < 0.05 for x, y in _xy)
render_svg(data(_fit, name="fit") + line * straight + x(col.x, scale="log") + y(col.y))
print("PASS: straight draws the least-squares line, its band takes a level, and it is straight on a log y axis")

# `places`: how many places a curve, a violin, a field or a fit is computed at.
# The binding checks only that it is a count; the engine refuses one outside its
# reading's range and names that reading's default. A `point` draws one dot per
# place, so the count is read off the page. The same block runs in all four.
_geyser = {
    "eruptions": [3.6, 1.8, 3.333, 2.283, 4.533, 2.883, 4.7, 3.6, 1.95, 4.35,
                  1.833, 3.917, 4.2, 1.75, 4.7, 2.167, 1.75, 4.8, 1.6, 4.25,
                  1.8, 1.75, 3.45, 3.067, 4.533, 3.6, 1.967, 4.083, 3.85, 4.433],
    "waiting": [79, 54, 74, 62, 85, 55, 88, 85, 51, 85, 54, 84, 78, 47, 83,
                52, 62, 84, 52, 79, 51, 47, 78, 69, 74, 83, 55, 76, 78, 79],
}


def _dots_of(p) -> int:
    return render_svg(p).count("<circle")


for _p, _want in (
    (data(_geyser, name="geyser") + point * density(places=12) + x(col.eruptions), 12),
    (data(_geyser, name="geyser") + point * smooth(places=10) + x(col.eruptions) + y(col.waiting), 10),
    (data(_geyser, name="geyser") + point * straight(places=7) + x(col.eruptions) + y(col.waiting), 7),
    (data(_geyser, name="geyser") + point * smooth + x(col.eruptions) + y(col.waiting), 100),
    (data(_geyser, name="geyser") + point * density + x(col.eruptions), 256),
):
    assert _dots_of(_p) == _want, f"`places` should draw {_want} dots; got {_dots_of(_p)}"
# A bare fit, and one called with no count, send nothing: the wire is what it
# was before `places` existed.
for _p in (data(_geyser, name="geyser") + line * smooth + x(col.eruptions) + y(col.waiting),
           data(_geyser, name="geyser") + line * straight() + x(col.eruptions) + y(col.waiting)):
    _layer = _p._wire()[0]["layers"][0]
    assert "smooth" not in _layer and "straight" not in _layer, _layer
# A band's count rides with its level, and on the band's own field alone.
_band_layer = (data(_geyser, name="geyser") + ribbon * smooth_band(0.9, places=50)
               + x(col.eruptions) + y(col.waiting))._wire()[0]["layers"][0]
assert _band_layer["smooth_band"] == {"level": 0.9, "places": 50} and "smooth" not in _band_layer, \
    _band_layer
assert (data(_geyser, name="geyser") + ribbon * straight_band(places=50) + x(col.eruptions)
        + y(col.waiting))._wire()[0]["layers"][0]["straight_band"] == {"places": 50}
_refused_with(lambda: smooth(200), "`smooth(places=200)`")
_refused_with(lambda: straight(7), "Used bare, `line * straight`, it computes 100")
_refused_with(lambda: density(places=2.5), "one positive whole number")
_refused_with(lambda: smooth(places=True), "one positive whole number")
_refused_with(lambda: smooth_band(places=float("nan")), "one positive whole number")
_refused(lambda: data(_geyser, name="geyser") + line * density(places=1) + x(col.eruptions),
         "the default for a density curve is 256")
_refused(lambda: data(_geyser, name="geyser") + zone * density(places=300) + x(col.eruptions)
         + y(col.waiting), "The default for each axis of a field is 64")
_refused(lambda: data(_geyser, name="geyser") + ribbon * straight_band(places=5000)
         + x(col.eruptions) + y(col.waiting), "at most 4096")

# `span`: the share of the rows each LOESS local fit reads. The binding checks only
# that it is one number; the engine refuses one outside (0, 1], and one that leaves
# a group's local fit fewer than 3 rows (4 for a band), naming the smallest span
# that works, which then draws. The default is 0.75 to the bit, and `straight`,
# whose line reads every row, has no span. The same block runs in all four.
def _geyser_curve(**kw):
    return (data(_geyser, name="geyser") + x(col.eruptions) + y(col.waiting)
            + line * (smooth(**kw) if kw else smooth))


assert render_svg(_geyser_curve()) == render_svg(_geyser_curve(span=0.75))
assert render_svg(_geyser_curve()) != render_svg(_geyser_curve(span=0.3))
assert _geyser_curve(span=0.3)._wire()[0]["layers"][0]["smooth"] == {"span": 0.3}
assert (data(_geyser, name="geyser") + ribbon * smooth_band(span=0.4) + x(col.eruptions)
        + y(col.waiting))._wire()[0]["layers"][0]["smooth_band"] == {"span": 0.4}
_refused(lambda: _geyser_curve(span=0), "is not a share of the rows")
_refused(lambda: data(_geyser, name="geyser") + ribbon * smooth_band(span=1.5)
         + x(col.eruptions) + y(col.waiting), "is not a share of the rows")
_refused_with(lambda: smooth(span="a"), "`smooth(span=)` needs one number")
_refused_with(lambda: straight(span=0.5), "has no span to set")
_refused_with(lambda: smooth(0.5), "`smooth(span=0.5)`")
# 30 rows: 0.05 of them, rounded down as R's loess() rounds, is 1, too few; 0.1 is 3.
_refused(lambda: _geyser_curve(span=0.05), "Give a span of at least 0.1, or")
render_svg(_geyser_curve(span=0.1))
print("PASS: `smooth(span=)` sets the share of the rows each local fit reads")
# A count too large to hold, and a width that asks for too many bins, reach gog's
# refusal: each used to fail as a JSON parse error naming the figure enum.
_refused(lambda: data(_geyser, name="geyser") + line * density(places=10**20)
         + x(col.eruptions), "`density(places = …)`")
_refused(lambda: data(_geyser, name="geyser") + bar * bin(10**20) + x(col.eruptions),
         "at most 1,000,000")
_refused(lambda: data(_geyser, name="geyser") + bar * bin(width=1e-9) + x(col.eruptions),
         "at most 1,000,000")
_refused(lambda: data(_geyser, name="geyser") + text + x(col.eruptions) + y(col.waiting)
         + label(col.waiting, decimals=10**20), "Write a number from 0 to 10")
print("PASS: `places` sets the count each reading computes, and the engine bounds it")

# A request holding a key the engine does not know is refused, and the key is
# named, where an older engine used to draw the plot without it. And an engine
# whose version is not the package's is named once a session, as in the other
# three bindings. The same block runs in all four.
from gog.render import engine_version_note as _engine_version_note
_path = os.path.join(tempfile.mkdtemp(), "later.json")
save_json(data({"a": [1.0, 2.0], "b": [3.0, 4.0]}, name="t") + point + x(col.a) + y(col.b), _path)
_request = json.loads(open(_path).read())
_request["later"] = True
_run = subprocess.run([_find_gog_cli()], input=json.dumps(_request), capture_output=True, text=True)
assert _run.returncode == 2 and "does not know `later`" in _run.stderr \
    and "GOG_CLI_PATH" in _run.stderr, _run.stderr
if os.name != "nt":
    assert _engine_version_note(_find_gog_cli()) is None, "the engine this checkout finds is not the package's"
    _old = os.path.join(tempfile.mkdtemp(), "gog-cli")
    with open(_old, "w") as _f:
        _f.write("#!/bin/sh\necho 0.0.1\n")
    os.chmod(_old, 0o755)
    _note = _engine_version_note(_old, "0.5.2")
    assert "this is gog 0.5.2, and the engine it found is 0.0.1" in _note and "GOG_CLI_PATH" in _note, _note
    assert _engine_version_note(_old, "0.0.1") is None
print("PASS: a key the engine does not know is refused and named, and another engine version is noted")

# Every exported name has help of its own, with an example, as R's help pages
# do. Every argument a function takes is named in its help, and a callable
# atom's help starts with its real call signature, since `help()` prints none
# for an instance. Every example runs under doctest after `from gog import *`,
# inside an empty folder, and prints nothing, so `python -m doctest` agrees;
# no gog message reaches stderr, no warning is raised, and every plot or
# arrangement the example leaves behind draws. The same block runs in all four.
import doctest as _doctest  # noqa: E402
import inspect as _inspect  # noqa: E402

import gog as _gog  # noqa: E402
from gog.atoms import _STYLE_PROPS  # noqa: E402
from gog.render import Query as _Query  # noqa: E402
from gog.spec import Atom as _Atom, CallableAtom as _CallableAtom  # noqa: E402

# The arguments are checked on every function and every callable atom. The
# other exports take none a reader writes: `data()` and the operators build a
# Plot and an Arrangement, gog raises GogError, and calling `col` or a bare
# atom such as `point` is refused. Their help and examples are still checked.
_NOT_CALLED = {"Plot", "Arrangement", "GogError", "col"}
# The one example shown and not run, because it reads a table over the network.
_SKIPPED = {"gog_table"}
# What `save_png()` and `save_gif()` print on stderr when the file is written:
# a report of the file, not a warning about the plot.
_WROTE = re.compile(r"^gog: wrote .* to \S+$")


def _parameters_named(doc):
    """The names a NumPy-style Parameters section gives entries for:
    `scale, base, limits : ...` names three, `*levels : ...` names `*levels`."""
    lines = doc.splitlines()
    if "Parameters" not in lines:
        return set()
    start = lines.index("Parameters") + 2
    named = set()
    for i in builtins.range(start, len(lines)):
        line = lines[i]
        following = lines[i + 1] if i + 1 < len(lines) else ""
        if following.startswith("---"):  # the next section's heading
            break
        if line and not line[0].isspace():
            named.update(part.strip() for part in line.split(" : ")[0].split(","))
    return named


def _unannotated(sig):
    return sig.replace(
        parameters=[p.replace(annotation=_inspect.Parameter.empty) for p in sig.parameters.values()],
        return_annotation=_inspect.Signature.empty,
    )


_help_failures = []
_examples = 0
_drawn = 0
_skipped_in = set()
_parser = _doctest.DocTestParser()
_home = os.getcwd()
for _name in _gog.__all__:
    _obj = getattr(_gog, _name)
    _doc = _inspect.getdoc(_obj) or ""
    _own = _inspect.isclass(_obj) or _inspect.isroutine(_obj) or \
        _doc != (_inspect.getdoc(type(_obj)) or "")
    if not _own or "Examples\n--------\n" not in _doc or ">>> " not in _doc:
        _help_failures.append(f"`{_name}` has no help of its own with an example")
        continue

    # Every argument named, and nothing named that is not an argument.
    _called = isinstance(_obj, _CallableAtom) or _inspect.isfunction(_obj)
    _bare = isinstance(_obj, _Atom) and not isinstance(_obj, _CallableAtom)
    if _called == (_name in _NOT_CALLED or _bare):
        _help_failures.append(f"`{_name}` should be a function or a callable atom, or one of "
                              f"the exports that take no arguments, and only one of these")
    if _called:
        _sig = _inspect.signature(_obj.__call__ if isinstance(_obj, _CallableAtom) else _obj)
        if isinstance(_obj, _CallableAtom) and _doc.splitlines()[0] != f"{_name}{_unannotated(_sig)}":
            _help_failures.append(f"`{_name}`'s help does not start with `{_name}{_unannotated(_sig)}`")
        _wanted = {("*" if p.kind is p.VAR_POSITIONAL else "**" if p.kind is p.VAR_KEYWORD else "")
                   + p.name for p in _sig.parameters.values()}
        _named = _parameters_named(_doc)
        # `style(**props)` lists each setting it takes as an entry of its own.
        _extra = set(_STYLE_PROPS) if _name == "style" else set()
        if _wanted - _named:
            _help_failures.append(f"`{_name}`'s help does not name {sorted(_wanted - _named)}")
        if _named - _wanted - _extra or _extra - _named:
            _help_failures.append(f"`{_name}`'s help names {sorted((_named - _wanted) ^ _extra)}, "
                                  f"which it does not take")

    # Every example run, in an empty folder, with stderr and warnings caught.
    _globs = {}
    exec("from gog import *", _globs)
    _test = _parser.get_doctest(_doc, _globs, _name, None, 0)
    _examples += len(_test.examples)
    if any(_doctest.OPTIONFLAGS_BY_NAME["SKIP"] in e.options for e in _test.examples):
        _skipped_in.add(_name)
    _report = []
    _runner = _doctest.DocTestRunner(verbose=False)
    _err = io.StringIO()
    os.chdir(tempfile.mkdtemp())
    try:
        with warnings.catch_warnings(record=True) as _warned, contextlib.redirect_stderr(_err):
            warnings.simplefilter("always")
            _result = _runner.run(_test, out=_report.append, clear_globs=False)
            for _value in list(_test.globs.values()):
                # A `query()` table is read when the plot is drawn, and its
                # example draws it before closing the connection.
                if isinstance(_value, (Plot, Arrangement)) and not any(
                        isinstance(t, _Query) for t in _value.frames.values()):
                    try:
                        render_svg(_value)
                        _drawn += 1
                    except GogError as _refusal:
                        _help_failures.append(f"a plot in `{_name}`'s example does not draw: {_refusal}")
    finally:
        os.chdir(_home)
    if _result.failed:
        _help_failures.append(f"`{_name}`'s example failed:\n" + "".join(_report))
    _said = [line for line in _err.getvalue().splitlines() if not _WROTE.match(line)]
    if _said:
        _help_failures.append(f"`{_name}`'s example wrote to stderr: " + "\n".join(_said))
    if _warned:
        _help_failures.append(f"`{_name}`'s example raised a warning: {_warned[0].message}")

if _skipped_in != _SKIPPED:
    _help_failures.append(f"examples are skipped in {sorted(_skipped_in)}, and only "
                          f"{sorted(_SKIPPED)} may be")
assert not _help_failures, "FAIL: the help text\n  " + "\n  ".join(_help_failures)
assert len(_gog.__all__) >= 80 and _drawn >= 100, (len(_gog.__all__), _drawn)
print(f"PASS: every one of the {len(_gog.__all__)} exported names has help with an example, "
      f"every argument is named in it, and its {_examples} example lines run, print nothing "
      f"and draw {_drawn} plots")

# An editor reads the source without running it, so the help `_helped` and
# `with_help` attach at import is invisible to it. It shows instead the string
# written after each exported object's assignment, which tools/docstrings.py
# copies from the help; this fails when one is stale or missing. `with_help`
# hands back its argument's own type, since an `Any` there made every sentence
# using `bin` an `Any` in the editor too. And `py.typed` is what lets mypy read
# gog at all: without it, `import gog` is an error under mypy.
import subprocess as _subprocess  # noqa: E402
import typing as _typing  # noqa: E402

from gog._help import with_help as _with_help  # noqa: E402

_tool = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "tools", "docstrings.py")
_run = _subprocess.run([sys.executable, _tool, "--check"], capture_output=True, text=True)
assert _run.returncode == 0, "FAIL: " + _run.stdout + _run.stderr
_returns = _typing.get_type_hints(_with_help)["return"]
assert _returns is not _typing.Any and isinstance(_returns, _typing.TypeVar), _returns
assert os.path.exists(os.path.join(os.path.dirname(_gog.__file__), "py.typed"))
print("PASS: an editor shows each exported object's help, `with_help` keeps its type, "
      "and the package is marked typed")


# `edge`, `interval` and `rule` draw one whole stroke for each row, so `size` and
# `opacity` map there as on `point`; three rows run the width scale end to end and
# through its middle.
_spans = {"g": ["k", "m", "n"], "lo": [1.0, 2.0, 3.0], "hi": [4.0, 5.0, 6.0], "w": [1.0, 2.0, 3.0]}
_sized = render_svg(data(_spans, name="spans") + interval * bounds(col.lo, col.hi) + x(col.g) + size(col.w))
_widths = set(re.findall(r'stroke-width="([0-9.]+)"', _sized))
assert {"1", "3.5", "6"} <= _widths, _widths
_faded = render_svg(data(_spans, name="spans") + interval * bounds(col.lo, col.hi) + x(col.g) + opacity(col.w))
assert 'stroke-opacity="0.150"' in _faded and 'stroke-opacity="0.950"' in _faded
ok("a stroke drawn one per row takes its width and its opacity from the row")

# `line`, `step` and `path` join many rows into one stroke, and a mapped width or
# opacity changes along it, each piece at the mean of the two rows it joins: over
# three rows the two pieces take a quarter and three quarters of the scale. The
# same block runs in all four.
_three = {"t": [1.0, 2.0, 3.0], "v": [1.0, 2.0, 3.0], "w": [1.0, 2.0, 3.0]}
for _m in (line, step, path):
    _faded = render_svg(data(_three, name="t") + _m + x(col.t) + y(col.v) + opacity(col.w))
    assert 'fill-opacity="0.350"' in _faded and 'fill-opacity="0.750"' in _faded, _faded
_sized = render_svg(data(_three, name="t") + line + x(col.t) + y(col.v) + size(col.w))
assert _sized.count('fill-opacity="1.000" stroke="none"') == 2, _sized
ok("a line, a step and a path take a width and an opacity that change along them")

# A computed whisker holds a low and a high of its measure, so a width or an
# opacity from that column has no one value to read, and it is refused.
_wh = {"g": ["a", "a", "b", "b"], "v": [1.0, 3.0, 2.0, 5.0]}
_refused(lambda: data(_wh, name="wh") + interval * range + x(col.g) + y(col.v) + size(col.v), "no one `v`")
_refused(lambda: data(_wh, name="wh") + interval * range + x(col.g) + y(col.v) + opacity(col.v), "no one `v`")
_fit = {"a": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0], "v": [1.0, 3.0, 2.0, 5.0, 4.0, 6.0]}
_refused(lambda: data(_fit, name="fit") + interval * smooth_band + x(col.a) + y(col.v) + size(col.v), "no one `v`")
_refused(lambda: data(_fit, name="fit") + interval * straight_band + x(col.a) + y(col.v) + opacity(col.v), "no one `v`")
ok("a computed whisker takes no width or opacity from its own measure")

# On a log axis, an interval whose low end has no place runs to the axis's start:
# both center dots are drawn, where the low one's interval used to go.
_low = {"g": ["a", "a", "b", "b", "b"], "v": [1.0, 100.0, 10.0, 11.0, 12.0]}
_svg = render_svg(data(_low, name="low") + interval * confidence + x(col.g) + y(col.v, scale="log"))
assert _svg.count("<circle ") == 2, "both center dots"
ok("an interval reaching below zero on a log axis runs to the axis's start")

# `reach="far_edge"` is the rug on the other side: where `"edge"` stands a rule's
# ticks on the bottom edge, it hangs them from the top, the same length, at the
# same place along x. A panel line runs bottom to top, so its ends are the edges.
_pts = {"a": [1.0, 2.0, 3.0], "b": [10.0, 30.0, 20.0]}


def _rug(reach):
    svg = render_svg(data(_pts, name="pts") + point + x(col.a) + y(col.b)
                     + rule + x(col.a) + style(color="crimson", reach=reach))
    m = re.search(r'<line x1="([-0-9.]+)" y1="([-0-9.]+)" x2="([-0-9.]+)" y2="([-0-9.]+)" '
                  r'fill="none" stroke="crimson"', svg)
    assert m, "a crimson rule is drawn"
    return [float(v) for v in m.groups()]


_whole, _near, _far = _rug("panel"), _rug("edge"), _rug("far_edge")
assert _near[1] == _whole[1] and _far[1] == _whole[3], (_whole, _near, _far)
assert _far[0] == _near[0], (_near, _far)
assert abs(abs(_far[3] - _far[1]) - abs(_near[3] - _near[1])) < 0.02, (_near, _far)
ok('style(reach="far_edge") draws edge\'s tick on the top edge')

# A fit is drawn in every group it can be fitted to, and the groups it cannot be
# are named in a note; only when no group can be fitted is the sentence refused
# (ruled 2026-12-02). The same block runs in all four bindings.
_fg = {"x": [1.0, 2.0, 3.0, 2.0, 2.0], "y": [1.0, 3.0, 2.0, 4.0, 5.0], "g": ["a", "a", "a", "b", "b"]}
_said = io.StringIO()
with contextlib.redirect_stderr(_said):
    _svg = render_svg(data(_fg, name="fg") + line * straight + x(col.x) + y(col.y) + color(col.g))
assert _svg.count("<polyline") == 1 and "gets no line: `b`." in _said.getvalue(), _said.getvalue()
_refused(lambda: render_svg(data(dict(_fg, x=[2.0] * 5), name="fg") + line * straight
                            + x(col.x) + y(col.y) + color(col.g)),
         "every group has one value of `x`")
ok("a fit draws in the groups it can be fitted to, names the rest, and refuses when none can")

# `values` chooses the glyph or the pattern each category takes, by name or in
# the column's order (ruled 2026-12-04). A list equal to the default draws the
# same plot, a named form must name every category drawn, a pattern must fit its
# mark, and every other channel refuses it. A request carries `values` only when
# it is set: a dict as an object, one unnamed value as an array. The same block
# runs in all four bindings.
_vt = {"x": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0], "y": [2.0, 4.0, 3.0, 5.0, 1.0, 6.0],
       "g": ["a", "a", "b", "b", "c", "c"], "k": ["u", "v", "u", "v", "u", "v"]}
_vp = data(_vt, name="t") + point + x(col.x) + y(col.y)
_plain = render_svg(_vp + shape(col.g))
_named = render_svg(_vp + shape(col.g, values={"a": "star", "b": "wye", "c": "star"}))
assert _plain != _named and "<circle" not in _named, "named glyphs should replace the circles"
assert render_svg(_vp + shape(col.g, values=["circle", "square", "triangle"])) == _plain, \
    "a list equal to the default sequence should draw the same plot"
_refused(lambda: render_svg(_vp + shape(col.g, values={"a": "star", "b": "wye"})), 'leaves out "c"')
_dotted = render_svg(data(_vt, name="t") + line + x(col.x) + y(col.y)
                     + pattern(col.k, values={"u": "solid", "v": "dotted"}))
assert 'stroke-dasharray="1,4"' in _dotted and 'stroke-dasharray="6,4"' not in _dotted
_refused(lambda: render_svg(data(_vt, name="t") + bar + x(col.g) + y(col.y)
                            + pattern(col.k, values=["dots", "dashed"])),
         "is a stroke pattern, not a fill texture")
_refused(lambda: render_svg(_vp + color(col.g, values=["red"])), "belongs on `shape` and `pattern`")
_said = io.StringIO()
with contextlib.redirect_stderr(_said):
    render_svg(_vp + shape(col.g, values=["star", "wye"]))
assert "so the list starts over" in _said.getvalue(), _said.getvalue()
_refused(lambda: shape(col.g, values=[1, 2]), "takes the names of glyphs or patterns as text")
assert "values" not in (_vp + shape(col.g))._wire()[0]["layers"][0]["encodings"]["shape"]
assert (_vp + shape(col.g, values={"a": "star"}))._wire()[0]["layers"][0]["encodings"]["shape"]["values"] == {"a": "star"}
assert (_vp + shape(col.g, values="star"))._wire()[0]["layers"][0]["encodings"]["shape"]["values"] == ["star"]
ok("`values` chooses each category's glyph or pattern, by name or in order")

# --- `floor`: a layer laid on the cube's floor (spec §15, ruled 2026-12-10) -----
# A placement: it computes nothing, joins a mark with `*`, and travels as one more
# transform. The floor is painted under the cube from above and over it from
# below, and a plot with no cube is refused toward one. Python's `floor` lives in
# `math`, so the star import takes no builtin.
_ft = {"a": [0.0, 1.0, 2.0], "b": [0.0, 2.0, 1.0], "h": [1.0, 5.0, 3.0]}


def _shadow(tilt):
    return (data(_ft, name="t") + x(col.a) + y(col.b) + z(col.h)
            + point + style(color="steelblue")
            + point * floor + style(color="firebrick") + space(tilt=tilt))


assert _shadow(25)._wire()[0]["layers"][1]["transforms"] == ["floor"], \
    "`point * floor` should travel as the transform \"floor\""
for _tilt, _first in [(25, True), (-25, False)]:
    _s = render_svg(_shadow(_tilt))
    _under, _over = _s.find('fill="firebrick"'), _s.find('fill="steelblue"')
    assert _under >= 0 and _over >= 0, "both layers of the floor plot should draw"
    assert (_under < _over) == _first, f"at tilt {_tilt} the floor is painted in the wrong order"
# A `z()` written after the floor layer is shared, as any position is.
assert (render_svg(data(_ft, name="t") + x(col.a) + y(col.b) + z(col.h) + point + point * floor)
        == render_svg(data(_ft, name="t") + x(col.a) + y(col.b) + point + point * floor + z(col.h))), \
    "a z() written after the floor layer should be the plot's height"
_refused(lambda: render_svg(data(_ft, name="t") + x(col.a) + y(col.b) + point + point * floor),
         "this plot has no cube")
_refused(lambda: render_svg(data(_ft, name="t") + x(col.a) + y(col.b) + z(col.h) + point + bar * floor),
         "cannot lie on the cube's floor")
assert not hasattr(builtins, "floor") and math.floor(2.5) == 2
# Called by mistake, it names a mark that takes it; a bar refuses `floor`.
_refused(lambda: floor(), "e.g. `point * floor`")
ok("`floor` lays a layer on the cube's floor, first from above and last from below")

# --- `contour`: the level sets of a measured grid (spec §5, ruled 2026-12-10) --
# A value the table holds, traced where it crosses round numbers: `color` names it
# in a flat plot and `z` in a cube. `levels` travels on the layer only when given,
# so a request from a bare `path * contour` reads on an engine with no such key.
_steps = [0, 20, 40, 60, 80, 100, 120, 140, 160, 180, 200]
_grid = [(e, n) for n in _steps for e in _steps]
_hill = {"east": [e for e, n in _grid], "north": [n for e, n in _grid],
         "height": [190 - ((e - 80) ** 2 + (n - 110) ** 2) / 300 for e, n in _grid]}
_bare = (data(_hill, name="hill") + path * contour + x(col.east) + y(col.north)
         + color(col.height))._wire()[0]["layers"][0]
assert _bare["transforms"] == ["contour"] and "contour" not in _bare, \
    "a bare `path * contour` should travel as the transform alone"
_set = (data(_hill, name="hill") + path * contour(levels=8) + x(col.east) + y(col.north)
        + color(col.height))._wire()[0]["layers"][0]
assert _set["contour"] == {"levels": 8}, "`contour(levels=8)` should travel as `contour: {levels: 8}`"
assert contour(8).fields["levels"] == 8, "`contour(8)` gives the count by position"
_lines = render_svg(data(_hill, name="hill") + path * contour + x(col.east) + y(col.north) + color(col.height))
_bands = render_svg(data(_hill, name="hill") + zone * contour + x(col.east) + y(col.north) + color(col.height))
_cube = render_svg(data(_hill, name="hill") + surface + path * contour * floor + x(col.east) + y(col.north)
                   + z(col.height, limits=[0, 200]) + space())
assert "<polyline" in _lines and "<path" in _bands and "<path" in _cube, "a contour plot should draw its levels"
assert _lines != _bands, "`zone * contour` should fill what `path` strokes"
_refused(lambda: render_svg(data(_hill, name="hill") + path * contour + x(col.east) + y(col.north)),
         "in a flat plot that value is named by `color`")
_refused(lambda: render_svg(data(_hill, name="hill") + line * contour + x(col.east) + y(col.north)
                            + color(col.height)),
         "a `line` has no reading of `contour`")
_refused(lambda: render_svg(data({"a": [0.1, 1.7, 2.3, 3.9], "b": [0.4, 2.2, 1.1, 3.3], "v": [1, 2, 3, 4]},
                                 name="s") + path * contour + x(col.a) + y(col.b) + color(col.v)),
         "a scatter rather than a grid")
_refused(lambda: contour(levels=0), "needs one positive whole number")
ok("`contour` traces a measured grid flat and in the cube, and refuses with a direction")

# The values to trace, named (ruled 2026-12-12). `at` travels as an array even when
# it holds one value, is written by name, and a bare contour sends none.
def _hill_at(**settings):
    return data(_hill, name="hill") + path * contour(**settings) + x(col.east) + y(col.north) + color(col.height)


assert _hill_at(at=150)._wire()[0]["layers"][0]["contour"] == {"at": [150.0]}, \
    "`contour(at=150)` should travel as `contour: {at: [150]}`"
assert render_svg(_hill_at(at=150)).count("<polyline") == 1 \
    and render_svg(_hill_at(at=[150, 170])).count("<polyline") == 2, \
    "`contour(at=)` should draw one line for each value it names"
_refused(lambda: render_svg(_hill_at(levels=3, at=150)), "takes `levels` or `at`, not both")
_refused(lambda: render_svg(_hill_at(at=[150, 150])), "names 150 twice")
_refused(lambda: render_svg(_hill_at(at=300)), "not between the lowest and the highest value of `height`")
_refused(lambda: contour(at="a"), "needs one or more numbers")
_refused(lambda: contour(5, 150), "`at` by name")
ok("`contour(at=)` traces each value it names, once, inside the measured range")

# One color for every line or plateau (ruled 2026-12-10): `color()` still names the
# value, the setting paints, and no key is drawn. Bands keep refusing it.
_legend_box = 'stroke="#d2d2da" stroke-width="1" rx="4"'


def _inks(svg):
    return {re.search(r' stroke="([^"]+)"', l).group(1)
            for l in svg.splitlines() if 'stroke-linecap="round"' in l}


_black = render_svg(data(_hill, name="hill") + path * contour + x(col.east) + y(col.north)
                    + color(col.height) + style(color="black"))
assert _inks(_black) == {"black"} and _legend_box not in _black, "every contour line black, with no key"
assert len(_inks(_lines)) > 1 and _legend_box in _lines, "unset, each line takes its level's color, with a key"
_over = render_svg(data(_hill, name="hill") + zone * contour + color(col.height)
                   + path * contour + color(col.height) + style(color="black") + x(col.east) + y(col.north))
assert _inks(_over) == {"black"} and _legend_box in _over, "black lines over bands keep the bands' key"
_terraced = render_svg(data(_hill, name="hill") + surface * contour + style(color="tan")
                       + x(col.east) + y(col.north) + z(col.height) + space())
assert 'fill="tan"' in _terraced and _legend_box not in _terraced, "tan plateaus, with no key"
_refused(lambda: render_svg(data(_hill, name="hill") + zone * contour + x(col.east) + y(col.north)
                            + color(col.height) + style(color="black")),
         'write `path * contour` with `style(color = "black")`')
ok("contour lines and plateaus take one color, and bands refuse it toward the lines")


# One scale per legend column (ruled 2026-12-10): layers that color by one number
# column read one range, so the 4 of one table is not the 100 of another, and two
# bindings of the column that state its scale differently are refused.
_one_a = data({"x": [1.0, 2.0], "y": [1.0, 2.0], "v": [0.0, 4.0]}, name="a")
_one_b = data({"x": [3.0, 4.0], "y": [3.0, 4.0], "v": [0.0, 100.0]}, name="b")
_one = render_svg(_one_a + point + color(col.v) + _one_b + point + color(col.v) + x(col.x) + y(col.y))
_one_fills = re.findall(r'<circle [^>]*fill="(#[0-9a-f]{6})"', _one)
assert len(_one_fills) == 4 and _one_fills[1] != _one_fills[3] and _one_fills[0] == _one_fills[2], \
    f"`color(v)` over two tables should read one range: {_one_fills}"
_refused(lambda: render_svg(_one_a + point + color(col.v, limits=(0, 200)) + _one_b + point + color(col.v)
                            + x(col.x) + y(col.y)),
         "Give both bindings the same `limits`, or leave it out of both")
ok("layers that color by one number column read one range")


# A category splits a density's rings (ruled 2026-12-11): written before the marks,
# `color(k)` reaches the bands, and each category's bands take its color, each one
# see-through. Written after `point`, the bands color themselves by their density,
# and each column draws a legend of its own (ruled 2026-12-12).
_at = [(i - 2) * 0.3 for i in builtins.range(5)]
_two = data({"x": [cx + i for cx in (2.0, 3.0) for i in _at for j in _at],
             "y": [2.0 + j for cx in (2.0, 3.0) for i in _at for j in _at],
             "k": [k for k in ("a", "b") for i in _at for j in _at]}, name="two")
_split = render_svg(_two + x(col.x) + y(col.y) + color(col.k) + point + zone * density(levels=3))
_bands = re.findall(r'<path [^>]*fill-rule="evenodd"[^>]*>', _split)
_inks = {re.search(r'fill="(#[0-9a-f]{6})"', b).group(1) for b in _bands}
assert len(_bands) >= 3 and all('fill-opacity="0.300"' in b for b in _bands) and len(_inks) == 2, \
    f"`color(k)` before the marks should split the bands, one see-through color each: {_inks}"
_beside = render_svg(_two + x(col.x) + y(col.y) + point + color(col.k) + zone * density(levels=3))
assert ">K</text>" in _beside and ">Level</text>" in _beside, \
    "a density's own color beside another column should draw a legend for each"
ok("a category splits a density's bands, and their own density beside it draws its own legend")


# --- The cube's `dodge` names the floor axis it divides a cell along -----------------------
# Ruled 2026-12-12. `along` reaches the wire only when set; a bare `dodge` in a cube asks
# which way; `along` is refused on a flat plot; and `point * jitter` draws in the cube. The
# same block runs in all four bindings.
_people = {"travel_class": ["1st", "1st", "2nd", "2nd"] * 2, "sex": ["Male", "Female"] * 4,
           "fate": ["No"] * 4 + ["Yes"] * 4, "n": [118.0, 4.0, 154.0, 13.0, 57.0, 140.0, 14.0, 80.0]}
_along = (data(_people, name="people") + bar * sum * dodge(along="x") + x(col.travel_class)
          + y(col.fate) + z(col.n) + color(col.sex))
_bare = data(_people, name="people") + bar * sum * dodge + x(col.travel_class) + y(col.n) + color(col.sex)
assert _along._wire()[0]["layers"][0]["dodge"] == {"along": "x"}
assert "dodge" not in _bare._wire()[0]["layers"][0]
assert "<svg" in render_svg(_along)
_refused(lambda: data(_people, name="people") + bar * sum * dodge + x(col.travel_class) + y(col.fate)
         + z(col.n) + color(col.sex), '`bar * sum * dodge(along = "y")`')
_refused(lambda: data(_people, name="people") + bar * sum * dodge(along="x") + x(col.travel_class)
         + y(col.n) + color(col.sex), "this plot is flat")
try:
    dodge(along=1)
    raise AssertionError("`dodge(along=1)` was accepted")
except GogError as e:
    assert '`dodge(along=)` is "x" or "y"' in str(e), str(e)
assert "<circle" in render_svg(data(_people, name="people") + point * jitter + x(col.travel_class)
                               + y(col.fate) + z(col.n))
ok("the cube's dodge names its axis, and a point spreads there by jitter")

# Two plots side by side on one category axis spread it over one slot range, so
# a ridgeline's taller ridges leave each row on its name's line in both; a
# `step * bin` outline keeps both outer edges inside the panel; and the ogive,
# `step * bin * cumulative`, ends at its total (ruled 2026-12-12). The same block
# runs in all four bindings.
_g = {"group": ["a", "a", "a", "b", "b", "b", "c", "c", "c"],
      "life": [40.0, 50.0, 55.0, 60.0, 62.0, 70.0, 72.0, 75.0, 80.0]}


def _rows_of(cell):
    flat = [float(a) for a, b in re.findall(r'<line [^>]*y1="([-0-9.]+)"[^>]*y2="([-0-9.]+)"', cell)
            if a == b]
    return sorted(set(flat))


_paged = render_svg((data(_g, name="g") + area * density + x(col.life) + y(col.group))
                    | (data(_g, name="g") + area * density(reach=1.5) + x(col.life) + y(col.group)))
_cells = _paged.split('<svg x="')[1:]
assert len(_cells) == 2 and _rows_of(_cells[0]) == _rows_of(_cells[1]), \
    "two ridgelines on one category axis should put each row at one height"


def _points_of(svg):
    pts = re.search(r'<polyline points="([^"]*)"', svg).group(1).split()
    return [tuple(float(v) for v in p.split(",")) for p in pts]


_outline = render_svg(data(_g, name="g") + step * bin + x(col.life))
_clip = re.search(r'<clipPath[^>]*><rect[^>]*>', _outline).group(0)
_px = float(re.search(r' x="([-0-9.]+)"', _clip).group(1))
_pw = float(re.search(r' width="([-0-9.]+)"', _clip).group(1))
_xs = [p[0] for p in _points_of(_outline)]
assert builtins.min(_xs) > _px + 1 and builtins.max(_xs) < _px + _pw - 1, \
    f"a step * bin outline should keep both outer edges inside the panel: {_xs} in {_px}+{_pw}"
_ys = [p[1] for p in _points_of(render_svg(data(_g, name="g") + step * bin * cumulative + x(col.life)))]
assert _ys[-1] == builtins.min(_ys) and _ys[0] == builtins.max(_ys), \
    f"an ogive should start on the baseline and end at its total: {_ys}"
ok("ridgelines side by side share one slot range, a step outline keeps its edges, and an ogive "
   "ends at its total")

# --- A tiling in the cube --------------------------------------------------------
# In the cube a binned bar cuts the floor into square cells, so `tiling="rect"`
# draws the same plot as no tiling, and `"hex"` is refused as a column this engine
# does not draw, never with the interval reason a flat histogram gets. The same
# block runs in all four bindings.
_tc = {"a": [float(i % 9) for i in builtins.range(1, 61)],
       "b": [float(i % 7) for i in builtins.range(1, 61)]}
assert render_svg(data(_tc, name="tc") + bar * bin + x(col.a) + y(col.b) + space()) == \
    render_svg(data(_tc, name="tc") + bar * bin(tiling="rect") + x(col.a) + y(col.b) + space()), \
    'tiling="rect" in the cube should draw as no tiling does'
try:
    render_svg(data(_tc, name="tc") + bar * bin(tiling="hex") + x(col.a) + y(col.b) + space())
    raise AssertionError("a hexagonal column in the cube should be refused")
except GogError as _e:
    assert "square cells" in str(_e) and "bins one axis" not in str(_e), str(_e)
ok("a tiling in the cube is answered for the square cells it cuts")

# --- A refusal the 0.6.6 audit found offers a sentence that draws ----------------
# `bin` over a category on an `interval` drew an empty panel; it is refused, and the
# span without `bin` draws. `path * contour * bin` gets the contour's message, not
# `line * bin`. A panel's theme on an arrangement shows the value written. The same
# block runs in all four bindings.
_ta = {"g": ["a", "b", "c"] * 4, "v": [i * 1.5 for i in builtins.range(1, 13)]}
try:
    render_svg(data(_ta, name="ta") + interval * bin * range + x(col.g) + y(col.v))
    raise AssertionError("`interval * bin * range` over a category should be refused")
except GogError as _e:
    assert "so drop `bin`" in str(_e), str(_e)
render_svg(data(_ta, name="ta") + interval * range + x(col.g) + y(col.v))
_grid = {"e": [float(i) for j in builtins.range(1, 6) for i in builtins.range(1, 6)],
         "n": [float(j) for j in builtins.range(1, 6) for i in builtins.range(1, 6)]}
_grid["h"] = [a * b for a, b in zip(_grid["e"], _grid["n"])]
try:
    render_svg(data(_grid, name="grid") + path * contour * bin + x(col.e) + y(col.n) + color(col.h))
    raise AssertionError("`path * contour * bin` should be refused")
except GogError as _e:
    assert "describe the cells twice" in str(_e) and "line * bin" not in str(_e), str(_e)
_pa = data(_ta, name="ta") + point + x(col.v) + y(col.v)
try:
    (_pa | _pa) + theme(sketch=True)
    raise AssertionError("a panel's theme on an arrangement should be refused")
except GogError as _e:
    assert "(plot + theme(sketch=True)) | other_plot" in str(_e), str(_e)
ok("a refusal the 0.6.6 audit found offers a sentence that draws")

# --- What the 0.6.6 test round found ----------------------------------------------
# A bare `dodge` in the cube whose strips would hold two rows of a group offers the
# summed way, which draws. Beside `contour`, a statistic is not sent to `line`. A
# number reaches the engine as written: 0.1 + 0.2 and 0.3 are two values. The
# sketch's refusal says "true or false" in words. A bare mark called is offered a
# sentence that draws, and `floor` called on a number names `math.floor`. The same
# block runs in all four bindings.
_tt = {"class": [], "survived": [], "sex": [], "n": []}
for _c in ["First", "Second"]:
    for _v in ["yes", "no"]:
        for _s in ["female", "male"]:
            for _k in (1, 2):
                _tt["class"].append(_c); _tt["survived"].append(_v)
                _tt["sex"].append(_s); _tt["n"].append(_k * 10.0)
try:
    render_svg(data(_tt, name="tt") + bar * dodge + x(col["class"]) + y(col.survived)
               + z(col.n) + color(col.sex))
    raise AssertionError("a bare `dodge` in the cube should be refused")
except GogError as _e:
    assert 'bar * sum * dodge(along = "x")' in str(_e), str(_e)
render_svg(data(_tt, name="tt") + bar * sum * dodge(along="x") + x(col["class"])
           + y(col.survived) + z(col.n) + color(col.sex))
try:
    render_svg(data(_grid, name="grid") + path * contour * proportion + x(col.e) + y(col.n)
               + color(col.h))
    raise AssertionError("`path * contour * proportion` should be refused")
except GogError as _e:
    assert "Draw the contour alone" in str(_e) and "line * proportion" not in str(_e), str(_e)
_exact = {"a": [0.1 + 0.2, 0.3], "b": [1.0, 2.0]}
with tempfile.TemporaryDirectory() as _d:
    _f = os.path.join(_d, "plot.json")
    save_json(data(_exact, name="t") + point + x(col.a) + y(col.b), _f)
    with open(_f) as _h:
        assert '"a":[0.30000000000000004,0.3]' in _h.read(), "0.1 + 0.2 and 0.3 are two values"
try:
    theme(sketch="yes")
    raise AssertionError("a sketch that is not true or false should be refused")
except GogError as _e:
    assert "is true or false — true draws" in str(_e), str(_e)
for _call, _said in [(lambda: point(1), "`point + x(<column>) + y(<column>)`"),
                     (lambda: floor(2.5), "`math.floor(...)`")]:
    try:
        _call()
        raise AssertionError(f"should be refused: {_said}")
    except GogError as _e:
        assert _said in str(_e), str(_e)
# Every mark that takes no parameters (all but `box`), called with parentheses, offers
# a sentence that draws: each placeholder becomes a column of a table that fits
# it, and the sentence is drawn.
import re as _re
_general = {"a": [1.0, 1.0, 2.0, 2.0, 3.0, 3.0], "b": [2.0, 1.0, 4.0, 3.0, 6.0, 5.0],
            "g": ["p", "p", "q", "q", "r", "r"], "n": ["u", "v", "w", "x", "y", "z"]}
_five = [1.0, 2.0, 3.0, 4.0, 5.0]
_surf = {"e": [i for j in _five for i in _five], "f": [j for j in _five for i in _five]}
_surf["h"] = [e * f for e, f in zip(_surf["e"], _surf["f"])]
_links = {"f": ["p", "q", "r"], "t": ["q", "r", "p"]}
for _m in ["point", "line", "area", "bar", "step", "interval", "ribbon",
           "text", "path", "rule", "zone", "surface", "edge"]:
    try:
        globals()[_m](1)
        raise AssertionError(f"`{_m}(1)` should be refused")
    except GogError as _e:
        _offer = _re.search(r"e\.g\. `([^`]*)`", str(_e)).group(1)
    _tbl, _cols = (_surf, ["e", "f", "h"]) if _m == "surface" else (_general, ["a", "b", "n"])
    _it = iter(_cols)
    _s = _re.sub(r"<column>", lambda _: "col." + next(_it), _offer)
    _s = _s.replace("<category>", "col.g").replace("<from>", "col.f").replace("<to>", "col.t")
    _t = _links if _m == "edge" else _tbl
    render_svg(eval("data(_t) + " + _s, globals(), {"_t": _t}))
ok("what the 0.6.6 test round found offers a sentence that draws, and a number "
   "reaches the engine as written")

# The matplotlib and seaborn phrasebook writes its gog sentences as code in table
# cells, which no render runs. So every cell's code that begins with `data(`, or
# with `(data(` for an arrangement, and adds to it with `+`, is drawn here over the four tables the
# appendix reads, under the names it gives them. A sentence the engine refuses,
# or one that names a word the binding lacks, fails the suite. The tables are
# read from `book/data` on disk, so this runs without a network, and only in a
# checkout that holds the book.
_page = os.path.join(ROOT, "book", "phrasebook-matplotlib.qmd")
if os.path.exists(_page):
    import gog.tables as _tables
    _url = _tables.BOOK_DATA_URL
    _tables.BOOK_DATA_URL = "file://" + os.path.join(ROOT, "book", "data") + "/"
    try:
        _env = {name: globals()[name] for name in _gog.__all__}
        _env.update(df=gog_table("gapminder_2007"), gm=gog_table("gm_all"),
                    titanic=gog_table("titanic"), maunga_whau=gog_table("maunga_whau"))
    finally:
        _tables.BOOK_DATA_URL = _url
    with open(_page, encoding="utf-8") as _f:
        _cells = [_l for _l in _f if _l.startswith("|")]
    _spoken = [_s for _l in _cells for _s in re.findall(r"`([^`]+)`", _l)
               if _s.startswith(("data(", "(data(")) and " + " in _s]
    assert len(_spoken) > 100, len(_spoken)
    for _s in _spoken:
        with contextlib.redirect_stderr(io.StringIO()), warnings.catch_warnings():
            warnings.simplefilter("ignore")
            try:
                render_svg(eval(_s, dict(_env)))
            except Exception as _e:
                raise AssertionError(f"the matplotlib phrasebook's `{_s}` does not draw: {_e}")
    ok(f"every gog sentence in the matplotlib and seaborn phrasebook draws ({len(_spoken)})")

# A label with no color of its own is dark, or white where white is easier to read on
# the shape under it (ruled 2026-12-22). A color that is written stays, and a halo is
# the ground of its own letters. The same block runs in all four bindings.
_cells = (data({"g": ["a", "b"], "h": ["k", "k"], "v": [1, 9], "n": ["low", "high"]}, name="ink")
          + zone + x(col.g) + y(col.h) + color(col.v) + palette(["white", "navy"]) + text + label(col.n))


def _inks(p):
    svg = render_svg(p)
    return [re.search(rf'<text[^>]*fill="([^"]+)"[^>]*>{n}<', svg).group(1) for n in ("low", "high")]


assert _inks(_cells) == ["#28283a", "#ffffff"], _inks(_cells)
assert _inks(_cells + style(color="gold")) == ["gold", "gold"]
assert _inks(_cells + style(border_color="white")) == ["#28283a", "#28283a"]
ok("a label is dark or white, whichever reads on the shape under it")

# Two plots that read one column on one scale share its range, whichever way each runs
# it and whichever ticks it draws (ruled 2026-12-22). So bars of equal length show equal
# amounts in two plots back to back. The same block runs in all four bindings.
_left = {"age": ["a", "b"], "people": [10, 40]}
_right = {"age": ["a", "b"], "people": [20, 80]}
def _longest(svg, fill):
    bars = re.findall(rf'<rect[^>]*fill="{fill}"[^>]*>', svg)
    return sorted(float(re.search(r' width="([0-9.]+)"', b).group(1)) for b in bars)[-1]
for _bound in (x(col.people, reverse=True), x(col.people, ticks=[0, 50]), x(col.people, tick_count=3)):
    _svg = render_svg((data(_left) + bar + y(col.age) + _bound + style(color="tomato"))
                      | (data(_right) + bar + y(col.age) + x(col.people) + style(color="navy")))
    # The two panels may differ by a pixel or two, for the ticks' own margins.
    assert abs(_longest(_svg, "navy") / _longest(_svg, "tomato") - 2) < 0.05, _bound
ok("two plots that run one column in opposite directions share its scale")

# A mosaic's gap is the space between its cells (ruled 2026-12-22): 0 makes them touch,
# and a nested partition refuses it. The same block runs in all four bindings.
_counts = {"g": ["a", "a", "b", "b"], "h": ["k", "m", "k", "m"], "n": [3, 1, 2, 2]}
def _between(**how):
    svg = render_svg(data(_counts) + zone * partition(col.g, col.h, cross=True) + x(col.n)
                     + style(color="tomato", **how))
    cells = re.findall(r'<rect[^>]*fill="tomato"[^>]*>', svg)
    left = [float(re.search(r' x="([0-9.]+)"', c).group(1)) for c in cells]
    right = [a + float(re.search(r' width="([0-9.]+)"', c).group(1)) for a, c in zip(left, cells)]
    left, right = sorted(left), sorted(right)
    return round((left[-1] - right[0]) / (right[-1] - left[0]), 3)
assert [_between(), _between(gap=0), _between(gap=0.1)] == [0.02, 0, 0.1]
try:
    render_svg(data(_counts) + zone * partition(col.g, col.h) + x(col.n) + style(gap=0.1))
    raise AssertionError("a gap on a nested partition should be refused")
except GogError as _e:
    assert "this `partition` is nested" in str(_e), _e
ok("a gap sets the space between a mosaic's cells")

# A line breaks at a value the limits leave out (ruled 2026-12-22), as at a missing one,
# and a fitted curve is drawn up to the limit. The same block runs in all four bindings.
def _strokes(v, layer):
    heard = io.StringIO()
    with warnings.catch_warnings(record=True) as told, contextlib.redirect_stderr(heard):
        warnings.simplefilter("always")
        svg = render_svg(data({"day": [1, 2, 3, 4, 5, 6, 7], "v": v}) + layer
                         + x(col.day) + y(col.v, limits=(0, 50)))
    return svg.count("<polyline"), heard.getvalue() + " ".join(str(w.message) for w in told)
_past = [10, 20, 30, 90, 30, 20, 10]
_n, _told = _strokes(_past, line)
assert _n == 2 and "excludes 1 of 7 rows" in _told, (_n, _told)
_n, _told = _strokes(_past, line * mean)
assert _n == 2 and "leaves out 1 of 7 computed values" in _told, (_n, _told)
assert _strokes(_past, line * smooth)[0] == 1
_n, _told = _strokes([10, 20, 90, 30, 90, 20, 10], line)
assert _n == 2 and "1 value here has no neighbor" in _told, (_n, _told)
ok("a line breaks at a value the limits leave out, and a fitted curve is cut there")

# `theme(ratio="units")` draws one unit on x as long as one unit on y, so 20 units
# up are twice 10 units across, whatever shape the image is. The same block runs in
# all four bindings.
_t = data({"u": [0, 10, 0], "v": [0, 0, 20], "k": ["a", "b", "c"]})
_svg = render_svg(_t + point + x(col.u) + y(col.v) + theme(ratio="units"))
_at = [(float(cx), float(cy)) for cx, cy in re.findall(r'<circle cx="([^"]*)" cy="([^"]*)"', _svg)]
_across, _up = _at[1][0] - _at[0][0], _at[0][1] - _at[2][1]
assert _across > 20 and abs(_up / _across - 2) < 0.01, (_across, _up)
for _write, _words in [
    (lambda: render_svg(_t + point + x(col.k) + y(col.v) + theme(ratio="units")),
     "holds categories, which have no unit"),
    (lambda: theme(ratio="equal"), 'or `"units"`'),
]:
    try:
        _write()
        raise AssertionError(f"this should be refused: {_words}")
    except GogError as _e:
        assert _words in str(_e), _e
ok("equal units draw one unit as long on both axes")

# A name at the edge of a map is drawn whole, a label the panel's edge cuts is named in a
# message, and a zone the map cannot draw is refused once (ruled 2026-12-22). The same
# block runs in all four bindings.
_cities = data({"lon": [126.98, 129.08, 126.85, 128.59], "lat": [37.57, 35.18, 35.16, 38.2],
                "place": ["Seoul", "Busan Metropolitan City", "Gwangju", "Sokcho"]})
def _named(**how):
    return (_cities + point + x(col.lon, **how) + y(col.lat) + text + label(col.place)
            + style(nudge="right"))
def _heard(plot_):
    heard = io.StringIO()
    with warnings.catch_warnings(record=True) as told, contextlib.redirect_stderr(heard):
        warnings.simplefilter("always")
        render_svg(plot_)
    return heard.getvalue() + "".join(str(w.message) for w in told)
assert _heard(_named() + map()) == "", _heard(_named() + map())
for _p in (_named(), _named(limits=(None, 129.1)) + map()):
    assert 'the label "Busan Metropolitan City" runs past the edge of its panel' in _heard(_p), _heard(_p)
assert _heard(_named(limits=(None, 130))) == ""
try:
    render_svg(_cities + zone * count + x(col.lon) + y(col.lat) + map())
    raise AssertionError("`zone * count` on a map should be refused")
except GogError as _e:
    _fatal = [l for l in str(_e).splitlines() if l.startswith("gog: ") and "nothing was rendered" not in l]
    assert len(_fatal) == 1 and "`count` cuts none" in _fatal[0], _e
ok("a map makes room for its names, and a label the edge cuts is named")

# A map of part of the earth is centered on it, `limits` cut a region at the edge and
# keep its shape, and `free` on a map is refused (ruled 2026-12-23). The same block runs
# in all four bindings.
_asia = data({"lon": [80, 100, 100, 120], "lat": [40, 30, 45, 40]})
_at = [float(v) for v in re.findall(r'<circle cx="([0-9.]+)', render_svg(
    _asia + point + x(col.lon) + y(col.lat) + map()))]
assert len(_at) == 4 and abs(_at[1] - _at[2]) < 0.02 and abs(_at[0] + _at[3] - 2 * _at[1]) < 0.02, _at
_lands = data({"lon": [0, 10, 10, 0, 0, 10, 60, 60, 10, 10, 70, 80, 80, 70],
               "lat": [40, 40, 50, 50, 40, 40, 40, 50, 50, 40, 40, 40, 50, 40],
               "land": ["near"] * 5 + ["wide"] * 5 + ["far"] * 4})
_window = (_lands + zone + x(col.lon, limits=[-5, 20]) + y(col.lat, limits=[38, 52])
           + group(col.land) + color(col.land) + map())
_shown = _heard(_window)
assert "leaves 1 of 3 regions of `land` outside the map" in _shown, _shown
with warnings.catch_warnings(), contextlib.redirect_stderr(io.StringIO()):
    warnings.simplefilter("ignore")
    _svg = render_svg(_window)
assert _svg.count('fill-rule="evenodd"') == 2 and ">far<" not in _svg
try:
    render_svg(_lands + point + x(col.lon, free=True) + y(col.lat) + map() | facet(col.land))
    raise AssertionError("`free` on a map should be refused")
except GogError as _e:
    assert "does not draw it on a `map()`" in str(_e), _e
ok("a map is centered on its part of the earth, and `limits` cut a region at the edge")


# A world map is the whole earth inside its own edge, labeled with directions and with
# no axis names; countries under other marks are land; a region with no value is gray
# and said; `text` names each region once (ruled 2026-12-23). The same block runs in all
# four bindings.
def _quiet(p):
    with warnings.catch_warnings(), contextlib.redirect_stderr(io.StringIO()):
        warnings.simplefilter("ignore")
        return render_svg(p)


_lands = data({"lon": [-100, -40, -40, -100, -100, 10, 90, 90, 10, 10, 100, 104, 104, 100, 100],
               "lat": [0, 0, 40, 40, 0, 0, 0, 40, 40, 0, 0, 0, 4, 4, 0],
               "land": ["West"] * 5 + ["East"] * 5 + ["A long name"] * 5,
               "life": [70.0] * 5 + [None] * 5 + [80.0] * 5})
_towns = data({"lon": [-60, 50], "lat": [10, 20], "town": ["Aton", "Beton"]})
_shapes = _lands + zone + x(col.lon) + y(col.lat) + group(col.land)
_world = _quiet(_shapes + _towns + point + x(col.lon) + y(col.lat) + map())
assert all(w in _world for w in (">60\u00b0N<", ">120\u00b0W<", ">0\u00b0<")) and ">Lon<" not in _world
assert _world.count('fill="#cdd0d8"') == 3 and 'height="600"' not in _world
assert ">Longitude<" in _quiet(_shapes + map() + x_label("Longitude"))
assert 'fill="#cdd0d8"' not in _quiet(_shapes + map()), "countries drawn alone keep the default color"
_filled = _shapes + color(col.life) + map()
assert ">no data<" in _quiet(_filled) and 'fill="#cdd0d8"' in _quiet(_filled) and _heard(_filled) == "", _heard(_filled)
_names = _lands + group(col.land) + x(col.lon) + y(col.lat) + zone + text + label(col.land)
_named = _quiet(_names + map())
assert [_named.count(w) for w in (">West<", ">East<", ">A long name<")] == [1, 1, 1]
_crowded = _names + style(size=60) + map()
assert ">A long name<" not in _quiet(_crowded) and "1 of 3 regions have no label" in _heard(_crowded), _heard(_crowded)
try:
    render_svg(_towns + text + x(col.lon) + y(col.lat) + group(col.town) + label(col.town) + map())
    raise AssertionError("`group()` on `text` should need outlines")
except GogError as _e:
    assert "not the outline of one" in str(_e), _e
# Limits that cover the whole earth put their middle in the middle of the map, and
# longitude is counted in them: -60 is 300.
_pacific = [_lands + zone + x(col.lon, limits=[-30, 330]) + y(col.lat) + group(col.land)
            + data({"lon": [_w, 50], "lat": [10, 20]}) + point + x(col.lon) + y(col.lat) + map()
            for _w in (-60, 300)]
assert all(_quiet(_pacific[0]).count(w) == n for w, n in ((">150\u00b0E<", 1), (">90\u00b0W<", 1), ("<circle", 2)))
assert _heard(_pacific[0]) == "", _heard(_pacific[0])
assert _quiet(_pacific[0]) == _quiet(_pacific[1])
# A map's height follows its shape, so it has decimals, and its block still shrinks to
# its column.
assert re.search(r'<svg[^>]* height="\d+\.\d+" style="max-width:100%;height:auto;"',
                 _R.svg_block(_quiet(_pacific[0]))), "a map should shrink to the width of its column"
ok("a world map is the whole earth, its land and its missing values are gray, and `text` names each region once")
