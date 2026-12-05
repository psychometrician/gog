# geo.py — a geographic object as a table: one row for each position
#
# The mirror of `r-pkg/gog/R/geo.R` (§8, "The table may be geographic"). gog has
# no geometry type, on the wire or in the engine, so a geographic object is
# turned into the columns a map sentence already reads (`lon`, `lat`, `piece`)
# before the engine sees it. Three forms are read, each duck-typed, so the
# package still depends on nothing: a GeoDataFrame or a GeoSeries (read as R
# reads sf, from its columns and each geometry's own `__geo_interface__`),
# anything else with `__geo_interface__` (a shapely geometry, a fiona feature),
# and a GeoJSON dict as `json.load()` returns it.
#
# Python checks in `data()` and converts at the wire (ruled 2026-12-05). Tables
# are compared by identity here, so `data(x) + ... + data(x)` stays one table
# only if `data()` keeps the object as given; a dict cannot be weakly referenced,
# so a converted copy could not be cached against it either. `check()` runs in
# `data()`, so a refusal points at the `data()` written, and `as_table()` runs in
# `to_wire`, the one place every table becomes a wire table.

import math
import re
from collections.abc import Mapping
from typing import Any, Callable, Dict, List, Optional, Tuple

from .errors import GogError

# GeoJSON's types (RFC 7946): two that hold features, and seven geometries.
_GEOMETRY_TYPES = ("Point", "MultiPoint", "LineString", "MultiLineString",
                   "Polygon", "MultiPolygon", "GeometryCollection")

# The family each geometry belongs to. One table holds one family, because no
# one sentence draws rows meant for two marks: a region is drawn with `zone` or
# `path`, a line with `path`, a place with `point`.
_FAMILY = {"Point": "place", "MultiPoint": "place",
           "LineString": "line", "MultiLineString": "line",
           "Polygon": "region", "MultiPolygon": "region"}
_FAMILY_WORDS = {"region": "(Polygon or MultiPolygon)",
                 "line": "(LineString or MultiLineString)",
                 "place": "(Point or MultiPoint)"}
_FAMILY_TYPES = {"region": '["Polygon", "MultiPolygon"]',
                 "line": '["LineString", "MultiLineString"]',
                 "place": '["Point", "MultiPoint"]'}

# The columns gog makes, and what each holds, for the refusal of a property that
# has one of their names.
_MADE_COLUMNS = {
    "lon": "the longitude of each position",
    "lat": "the latitude of each position",
    "piece": "one label for each ring, line or place",
    "altitude": "the third number of each position",
    "id": "each feature's `id`",
}

# The files a string can name that `data()` is asked to read.
_GEO_FILES = ("shp", "geojson", "json", "gpkg", "kml", "topojson")


def _stop(*parts: str) -> None:
    raise GogError("gog: " + "".join(parts))


# ---------------------------------------------------------------------------
# Which kind of object this is
# ---------------------------------------------------------------------------


def _has_protocol(x: Any) -> bool:
    """Whether `x` carries `__geo_interface__`, asked without reading it.

    A GeoDataFrame's `__geo_interface__` is a property that builds the whole
    FeatureCollection, so asking `hasattr(x, ...)` would build it once only to
    learn that it exists. The class is asked instead, and the instance's own
    attributes for an object that sets it in `__init__`.
    """
    return hasattr(type(x), "__geo_interface__") or \
        "__geo_interface__" in getattr(x, "__dict__", {})


def _is_geojson(x: Any) -> bool:
    """A dict counts as GeoJSON when its `type` names a feature container, or
    names a geometry and the dict has the member that geometry needs, so a dict
    of columns with a column called `type` is not mistaken for one."""
    if not isinstance(x, Mapping):
        return False
    kind = x.get("type")
    if not isinstance(kind, str):
        return False
    if kind in ("FeatureCollection", "Feature"):
        return True
    if kind == "GeometryCollection":
        return x.get("geometries") is not None
    return kind in _GEOMETRY_TYPES and x.get("coordinates") is not None


def geo_kind(x: Any) -> Optional[str]:
    """"frame", "series", "json" or "protocol", or None for a table."""
    if isinstance(x, dict):
        return "json" if _is_geojson(x) else None
    if not _has_protocol(x):
        return None
    # A GeoDataFrame and a GeoSeries are read from their columns, as R reads sf,
    # because their `__geo_interface__` writes the row index as each feature's
    # `id`, a column the table never had.
    if hasattr(x, "crs") and hasattr(x, "columns") and hasattr(x, "geometry"):
        return "frame"
    if hasattr(x, "crs") and hasattr(x, "geom_type") and not hasattr(x, "columns"):
        return "series"
    return "protocol"


def file_refusal(x: Any) -> Optional[str]:
    """The refusal of a string naming a geographic file, or None.

    `data()` takes a table already in the session; reading a file stays the
    language's job, as it does for a CSV.
    """
    if not isinstance(x, str) or "." not in x:
        return None
    ext = x.rsplit(".", 1)[1].lower()
    if ext not in _GEO_FILES:
        return None
    read = f'`data(geopandas.read_file("{x}"))`'
    if ext in ("geojson", "json"):
        read += f', or `data(json.load(open("{x}")))` without geopandas'
    return (f'gog: `data("{x}")` is the name of a file, and `data()` takes a table '
            f"already in your session. Read the file first, as in {read}.")


# ---------------------------------------------------------------------------
# What every form shares
# ---------------------------------------------------------------------------


def _check_families(types: List[str], label: str, split_for: Callable[[str], str]) -> None:
    families = [_FAMILY.get(t) for t in types]
    for i, family in enumerate(families, 1):
        if family is None and types[i - 1].upper() == "GEOMETRYCOLLECTION":
            _stop(f"feature {i} of `data({label})` is a {types[i - 1]}. gog reads Point, "
                  "LineString and Polygon and their Multi forms, one kind for each "
                  "feature, so split it into features of one kind first.")
        if family is None:
            # The names are exact (RFC 7946, and shapely writes them the same), so
            # `polygon` is no type gog reads, rather than a Polygon with no rows.
            six = [f"`{t}`" for t in _GEOMETRY_TYPES[:6]]
            _stop(f"feature {i} of `data({label})` is a {types[i - 1]}, which is not one "
                  f"of the six geometry types gog reads: {', '.join(six[:5])} and {six[5]}.")
    found = list(dict.fromkeys(families))
    if len(found) > 1:
        counts = []
        for family in found:
            n = families.count(family)
            counts.append(f"{n} {family}{'' if n == 1 else 's'} {_FAMILY_WORDS[family]}")
        _stop(f"`data({label})` holds {' and '.join(counts)}, and one table holds one "
              "kind: a region is drawn with `zone` or `path`, a line with `path`, a "
              "place with `point`. Give each kind a table and a layer of its own, as "
              f"in `{split_for(found[0])}`.")


def _no_geometry(empty: List[bool], label: str) -> str:
    """The start of the refusal of features with no geometry, which says how
    many and which is first."""
    n = sum(empty)
    first = empty.index(True) + 1
    if n == 1:
        return (f"feature {first} of `data({label})` has no geometry, so its properties "
                "would have no row. Remove it first: ")
    return (f"{n} features of `data({label})` have no geometry (the first is feature "
            f"{first}), so their properties would have no row. Remove them first: ")


def _is_number(v: Any) -> bool:
    if isinstance(v, bool) or type(v).__name__ == "bool_":
        return False
    if isinstance(v, (int, float)):
        return True
    # A numpy number converts; text defines no `__float__`.
    if hasattr(v, "__float__") and not isinstance(v, (str, bytes)):
        try:
            float(v)
            return True
        except (TypeError, ValueError):
            return False
    return False


def _sequence(v: Any) -> Any:
    """A numpy array as the nested lists it holds; anything else unchanged."""
    if not isinstance(v, (list, tuple)) and hasattr(v, "tolist"):
        return v.tolist()
    return v


def _parts(geometry: Mapping, i: int, label: str) -> List[List[Any]]:
    """The rings, lines or places of one geometry, each a list of positions."""
    kind = geometry.get("type")
    coords = _sequence(geometry.get("coordinates"))

    def position(p: Any) -> Any:
        p = _sequence(p)
        if not isinstance(p, (list, tuple)) or not 2 <= len(p) <= 3 or \
                not all(_is_number(v) for v in p):
            _stop(f"feature {i} of `data({label})` has a position that is not two or "
                  "three numbers. A position is a longitude, a latitude, and an "
                  "optional altitude.")
        return p

    def line(ps: Any) -> List[Any]:
        if not isinstance(ps, (list, tuple)) or len(ps) == 0:
            _stop(f"feature {i} of `data({label})` has a ring or a line with no "
                  "positions, so it is not GeoJSON gog can read.")
        return [position(p) for p in ps]

    def lines(cs: Any) -> List[List[Any]]:
        return [line(c) for c in cs] if isinstance(cs, (list, tuple)) else [line(cs)]

    if kind == "Point":
        parts = [line([coords])]
    elif kind == "MultiPoint":
        if not isinstance(coords, (list, tuple)):
            position(coords)
        parts = [line([p]) for p in coords]
    elif kind == "LineString":
        parts = [line(coords)]
    elif kind in ("MultiLineString", "Polygon"):
        parts = lines(coords)
    elif not isinstance(coords, (list, tuple)):
        parts = [line(coords)]
    else:
        # MultiPolygon: every ring of every part, in order.
        parts = [ring for part in coords for ring in lines(_sequence(part))]
    return parts


def _all_parts(geometries: List[Any], label: str) -> List[List[List[Any]]]:
    """Every feature's parts, read in order. A geometry that gives no position at
    all, such as a MultiPolygon whose parts hold no rings, is refused once every
    feature has been read, since its feature would leave the table without a
    word."""
    parts = [_parts(g, i, label) for i, g in enumerate(geometries, 1)]
    bare = next((i for i, p in enumerate(parts, 1) if not p), None)
    if bare is not None:
        _stop(f"feature {bare} of `data({label})` has a geometry with no positions, so it "
              "is not GeoJSON gog can read.")
    return parts


def _third(p: Any) -> bool:
    """Whether a position carries an altitude: a third number that is not NaN."""
    return len(p) == 3 and not (isinstance(p[2], float) and math.isnan(p[2]))


def _made(parts: List[List[List[Any]]], ids: bool) -> List[str]:
    made = ["lon", "lat", "piece"]
    if any(_third(p) for feature in parts for piece in feature for p in piece):
        made.append("altitude")
    if ids:
        made.append("id")
    return made


def _clash(keys: List[str], made: List[str], label: str, rename: Callable[[str], str]) -> None:
    clash = next((k for k in keys if k in made), None)
    if clash is not None:
        _stop(f"`data({label})` has a property named `{clash}`, and the table gog makes "
              f"from it has a column `{clash}` of its own ({_MADE_COLUMNS[clash]}). Rename "
              f"the property first, as in `{rename(clash)}`.")


def _positions(parts: List[List[List[Any]]]) -> Tuple[Dict[str, List[Any]], List[int]]:
    """The columns of the positions, and how many rows each feature has."""
    lon: List[Any] = []
    lat: List[Any] = []
    alt: List[Any] = []
    piece: List[str] = []
    rows: List[int] = []
    count = sum(len(feature) for feature in parts)
    width = len(str(count))
    k = 0
    for feature in parts:
        n = 0
        for one in feature:
            k += 1
            label = f"p{k:0{width}d}"
            for p in one:
                lon.append(p[0])
                lat.append(p[1])
                alt.append(p[2] if len(p) == 3 else None)
                piece.append(label)
            n += len(one)
        rows.append(n)
    out: Dict[str, List[Any]] = {"lon": lon, "lat": lat, "piece": piece}
    if any(_third(p) for feature in parts for one in feature for p in one):
        out["altitude"] = alt
    return out, rows


def _repeat(values: List[Any], rows: List[int]) -> List[Any]:
    return [v for v, n in zip(values, rows) for _ in range(n)]


# ---------------------------------------------------------------------------
# A GeoDataFrame or a GeoSeries, read as R reads sf
# ---------------------------------------------------------------------------


def _crs_label(crs: Any) -> str:
    try:
        epsg = crs.to_epsg()
    except Exception:
        epsg = None
    if epsg:
        return f"EPSG:{epsg}"
    name = getattr(crs, "name", None)
    return name if isinstance(name, str) and name else "a projected system"


def _from_frame(x: Any, label: str, convert: bool, series: bool) -> Optional[Dict[str, Any]]:
    crs = getattr(x, "crs", None)
    if crs is not None and getattr(crs, "is_geographic", True) is False:
        _stop(f"`data({label})` is stored on a flat map ({_crs_label(crs)}), not in "
              "longitude and latitude degrees. A map reads `lon` and `lat` as degrees, "
              f"so convert it first: `data({label}.to_crs(4326))`.")
    geometry = x if series else x.geometry
    column = None if series else geometry.name
    geometries = list(geometry)
    if any(getattr(g, "has_m", False) for g in geometries if g is not None):
        drop = (f"data({label}.force_2d())" if series else
                f"data({label}.set_geometry({label}.force_2d()))")
        _stop(f"`data({label})` holds a measure (M) with each position, which the table "
              f"gog makes has no column for. Drop it first: `{drop}`.")
    empty = [g is None or bool(getattr(g, "is_empty", False)) for g in geometries]
    if any(empty):
        missing = f"{label}.isna()" if series else f"{label}.geometry.isna()"
        _stop(_no_geometry(empty, label),
              f"`data({label}[~({label}.is_empty | {missing})])`.")
    types = [getattr(g, "geom_type", None) or
             (g.__geo_interface__.get("type") if _has_protocol(g) else None) or
             "geometry with no type" for g in geometries]
    _check_families(types, label, lambda f: (
        f"data({label}[{label}.geom_type.isin({_FAMILY_TYPES[f]})])"))

    names = [] if series else [c for c in x.columns if c != column]
    for c in names:
        values = x[c]
        if getattr(getattr(values, "dtype", None), "name", None) == "geometry":
            _stop(f"column `{c}` of `data({label})` holds a geometry in each row, not one "
                  "value, and a table cell holds one value. Make it one value first, or "
                  "drop the column.")
        if getattr(getattr(values, "dtype", None), "kind", None) == "O" and any(
                isinstance(v, (list, tuple, set, frozenset, Mapping)) for v in values):
            _stop(f"column `{c}` of `data({label})` holds a list in each row, not one "
                  "value, and a table cell holds one value. Make it one value first, or "
                  "drop the column.")

    keys = [str(c) for c in names]
    rename = lambda old: f'data({label}.rename(columns={{"{old}": "{old}_name"}}))'  # noqa: E731
    if not convert and "altitude" not in keys:
        # The column `altitude` is made only when a position has a third number,
        # which only the positions can say, so they are read here only when a
        # column could clash with it.
        _clash(keys, ["lon", "lat", "piece"], label, rename)
        return None
    parts = _all_parts([g.__geo_interface__ for g in geometries], label)
    _clash(keys, _made(parts, False), label, rename)
    if not convert:
        return None
    out, rows = _positions(parts)
    for c, key in zip(names, keys):
        values = x[c]
        # pandas repeats a column with its dtype kept, so a categorical keeps its
        # declared order and a date stays a date.
        out[key] = values.repeat(rows) if hasattr(values, "repeat") else \
            _repeat(list(values), rows)
    return out


# ---------------------------------------------------------------------------
# GeoJSON, as `json.load()` returns it or `__geo_interface__` gives it
# ---------------------------------------------------------------------------


def _from_json(x: Mapping, label: str, convert: bool, source: str) -> Optional[Dict[str, Any]]:
    """`source` is how a direction names the dict: the table itself, or, for an
    object read through `__geo_interface__`, a dict the reader takes from it."""
    # A direction for an object that is not a dict starts by reading its dict.
    if source == label:
        said = lambda make: make(label)  # noqa: E731
    else:
        said = lambda make: f"geo = {source}`, then `{make('geo')}"  # noqa: E731

    crs = x.get("crs")
    if isinstance(crs, Mapping):
        properties = crs.get("properties")
        named = properties.get("name") if isinstance(properties, Mapping) else None
        if isinstance(named, str) and not re.search(r"CRS84$|EPSG::?4326$", named):
            _stop(f"`data({label})` names its coordinate system as `{named}`, not "
                  "longitude and latitude in degrees. Convert it to degrees first, as "
                  'in `data(geopandas.read_file("<file>").to_crs(4326))`.')

    kind = x.get("type")
    if kind == "FeatureCollection":
        features = _sequence(x.get("features"))
        if not isinstance(features, (list, tuple)):
            _stop(f"`data({label})` has `type` FeatureCollection but no list of "
                  "`features`, so it is not GeoJSON gog can read.")
    elif kind == "Feature":
        features = [x]
    else:
        features = [{"type": "Feature", "geometry": x, "properties": None}]

    geometries = []
    for i, f in enumerate(features, 1):
        if not isinstance(f, Mapping) or f.get("type") != "Feature":
            _stop(f"item {i} of the features of `data({label})` is not a Feature, so it "
                  "is not GeoJSON gog can read.")
        geometries.append(f.get("geometry"))

    def is_empty(g: Any) -> bool:
        if g is None:
            return True
        if not isinstance(g, Mapping):
            return False
        coords = g.get("coordinates")
        if coords is None:
            return g.get("geometries") is None
        try:
            return len(coords) == 0
        except TypeError:
            return False

    empty = [is_empty(g) for g in geometries]
    # One Feature, or a bare geometry, has no other feature to keep, so there is
    # no list of features to filter and nothing left to draw.
    if any(empty) and kind != "FeatureCollection":
        _stop(f"`data({label})` is a {kind} with no "
              f"{'geometry' if kind == 'Feature' else 'positions'}, so there is nothing to draw.")
    if any(empty):
        _stop(_no_geometry(empty, label), "`", said(lambda d: (
            f'{d}["features"] = [f for f in {d}["features"] '
            'if f["geometry"] and f["geometry"].get("coordinates")]')), "`.")

    types = []
    for g in geometries:
        t = g.get("type") if isinstance(g, Mapping) else None
        types.append(t if isinstance(t, str) else "geometry with no type")
    _check_families(types, label, lambda f: said(lambda d: (
        f'{d}["features"] = [f for f in {d}["features"] '
        f'if f["geometry"]["type"] in {_FAMILY_TYPES[f]}]')))

    parts = _all_parts(geometries, label) if convert else None

    ids: Optional[List[Any]] = [f.get("id") for f in features]
    if all(v is None for v in ids):
        ids = None
    else:
        _column(ids, label, "`id`")

    keys: List[Any] = []
    for f in features:
        props = f.get("properties")
        if isinstance(props, Mapping):
            keys.extend(props)
    keys = list(dict.fromkeys(keys))
    columns = {}
    for k in keys:
        values = []
        for f in features:
            props = f.get("properties")
            values.append(props.get(k) if isinstance(props, Mapping) else None)
        _column(values, label, f"property `{k}`")
        columns[str(k)] = values

    def rename(old: str) -> str:
        if kind == "Feature":
            return said(lambda d: (f'{d}["properties"]["{old}_name"] = '
                                   f'{d}["properties"].pop("{old}")'))
        return said(lambda d: (f'for f in {d}["features"]: f["properties"]["{old}_name"] = '
                               f'f["properties"].pop("{old}", None)'))

    names = list(columns)
    if not convert and "altitude" in names:
        # Only the positions say whether gog makes `altitude` (see `_from_frame`).
        parts = _all_parts(geometries, label)
    if parts is None:
        _clash(names, ["lon", "lat", "piece"] + (["id"] if ids is not None else []),
               label, rename)
        return None
    _clash(names, _made(parts, ids is not None), label, rename)
    if not convert:
        return None
    out, rows = _positions(parts)
    if ids is not None:
        out["id"] = _repeat(ids, rows)
    for key, values in columns.items():
        out[key] = _repeat(values, rows)
    return out


def _column(values: List[Any], label: str, what: str) -> None:
    """Refuse a property that is not one value for each feature, or that holds
    two kinds of value; a feature with none has a missing value."""
    for i, v in enumerate(values, 1):
        if isinstance(v, (list, tuple, set, frozenset, Mapping)) or \
                getattr(v, "ndim", 0) > 0:
            noun = "a dict" if isinstance(v, Mapping) else "a list"
            _stop(f"{what} of `data({label})` holds {noun} in feature {i}, not one "
                  "value, and a table cell holds one value. Make it one value first, "
                  "or remove it.")

    def kind(v: Any) -> Optional[str]:
        if v is None:
            return None
        if isinstance(v, bool) or type(v).__name__ == "bool_":
            return "logical"
        return "number" if _is_number(v) else "text"

    kinds = [kind(v) for v in values]
    found = list(dict.fromkeys(k for k in kinds if k is not None))
    if len(found) > 1:
        said = {"number": "numbers", "text": "text", "logical": "True and False"}
        first = [kinds.index(k) + 1 for k in found[:2]]
        _stop(f"{what} of `data({label})` holds {said[found[0]]} in some features and "
              f"{said[found[1]]} in others (features {first[0]} and {first[1]}). A column "
              "holds one kind of value, so make them one kind first.")


# ---------------------------------------------------------------------------
# The two entry points
# ---------------------------------------------------------------------------


def _read(x: Any, label: str, convert: bool) -> Optional[Dict[str, Any]]:
    kind = geo_kind(x)
    if kind in ("frame", "series"):
        return _from_frame(x, label, convert, kind == "series")
    if kind == "json":
        return _from_json(x, label, convert, label)
    # Anything else with the protocol: a shapely geometry, a fiona feature.
    if getattr(x, "has_m", False):
        _stop(f"`data({label})` holds a measure (M) with each position, which the table "
              f"gog makes has no column for. Drop it first: "
              f"`data(shapely.force_2d({label}))`.")
    read = x.__geo_interface__
    if not _is_geojson(read):
        _stop(f"`data({label})` has a `__geo_interface__`, but what it returns is not "
              "GeoJSON gog can read.")
    return _from_json(read, label, convert, f"{label}.__geo_interface__")


def check(x: Any, label: str) -> None:
    """Refuse a geographic object gog cannot read, at the `data()` that names it.

    Everything that needs no positions is checked here, which is everything but
    a position that is not two or three numbers or a ring with none; those are
    refused where the object becomes a table. Anything that is not a geographic
    object passes untouched.
    """
    if geo_kind(x) is not None:
        _read(x, label, convert=False)


def as_table(x: Any, label: str) -> Any:
    """The table a geographic object becomes, or the object unchanged when it
    is not one: columns `lon`, `lat`, `piece`, then `altitude` and `id` when the
    object has them, then its properties, one row for each position in the
    order the object stores them."""
    if geo_kind(x) is None:
        return x
    return _read(x, label, convert=True)
