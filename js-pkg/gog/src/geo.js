// geo.js — a geographic object as a table
//
// A parsed GeoJSON object (`JSON.parse`, `await (await fetch(url)).json()`)
// becomes one row for each position, in the order the object stores them (§8,
// "The table may be geographic"). gog has no geometry type, on the wire or in the
// engine, so the object is turned into the columns a map sentence already reads
// (`lon`, `lat`, `piece`) before anything else sees it. R, Python and Julia read
// the same three files in their suites and send the same table.
//
// `data()` checks the object and keeps it as given, and `to_wire` converts it,
// because JavaScript compares tables by identity: converted inside `data()`,
// `data(x)` written twice would be two tables with one name (ruled 2026-12-05).
// No conversion is cached, so a table drawn twice is read twice and an object
// changed between the two is read as it now stands.

import { GogError } from "./errors.js";

// GeoJSON's seven geometry types (RFC 7946). Each of the first six belongs to one
// family, and one table holds one family, because no one sentence draws rows
// meant for two marks: a region is drawn with `zone` or `path`, a line with
// `path`, a place with `point`. A GeometryCollection belongs to none.
const FAMILY = new Map([
  ["Point", "place"], ["MultiPoint", "place"],
  ["LineString", "line"], ["MultiLineString", "line"],
  ["Polygon", "region"], ["MultiPolygon", "region"],
]);

// The geometries of each family, as the refusal of a mixed table names them and
// as the line that keeps one family filters on them.
const FAMILY_TYPES = {
  region: ["Polygon", "MultiPolygon"],
  line: ["LineString", "MultiLineString"],
  place: ["Point", "MultiPoint"],
};

// The columns gog makes, and what each holds, for the refusal of a property that
// has one of their names.
const MADE_COLUMNS = {
  lon: "the longitude of each position",
  lat: "the latitude of each position",
  piece: "one label for each ring, line or place",
  altitude: "the third number of each position",
  id: "each feature's `id`",
};

// The file extensions a geographic file is written with.
const FILE_EXTENSIONS = ["shp", "geojson", "json", "gpkg", "kml", "topojson"];

// JavaScript cannot read the name of the object handed to `data()`, so each
// direction that edits the object names it `geo`.
const OBJECT = "geo";

const refusal = (text) => new GogError(`gog: ${text}`);

// Whether `x` is a geographic object rather than a table. An object counts as
// GeoJSON when its `type` names a feature container, or names a geometry and the
// object has the member that geometry needs, so a table with a column called
// `type` is never mistaken for one: a column is an array, never one string.
export function isGeographic(x) {
  if (x === null || typeof x !== "object" || Array.isArray(x) || ArrayBuffer.isView(x)) return false;
  const type = x.type;
  if (typeof type !== "string") return false;
  if (type === "FeatureCollection" || type === "Feature") return true;
  if (type === "GeometryCollection") return x.geometries != null;
  return FAMILY.has(type) && x.coordinates != null;
}

// The refusal of a string that names a geographic file, or `null`. `data()` takes
// a table already in the session; reading a file stays the language's job, as a
// CSV file's does.
export function geoFileRefusal(x) {
  if (typeof x !== "string" || !x.includes(".")) return null;
  const dot = x.lastIndexOf(".");
  const ext = x.slice(dot + 1).toLowerCase();
  if (!FILE_EXTENSIONS.includes(ext)) return null;
  const read = (file) => `\`data(JSON.parse(fs.readFileSync(${JSON.stringify(file)}, "utf8")))\``;
  const start = `\`data(${JSON.stringify(x)})\` is the name of a file, and \`data()\` takes a ` +
    "table already in your session. ";
  if (ext === "geojson" || ext === "json") {
    return `gog: ${start}Read the file first, as in ${read(x)}.`;
  }
  const geojson = `${x.slice(0, dot)}.geojson`;
  const shell = (file) => (/^[\w./\\:-]+$/.test(file) ? file : JSON.stringify(file));
  return `gog: ${start}Convert it to GeoJSON first, as with ` +
    `\`ogr2ogr -f GeoJSON ${shell(geojson)} ${shell(x)}\`, then read that, as in ${read(geojson)}.`;
}

// The start of the refusal of features with no geometry, which says how many and
// which is first.
function noGeometry(empty, label) {
  const n = empty.filter(Boolean).length;
  const first = empty.indexOf(true) + 1;
  if (n === 1) {
    return `feature ${first} of ${label} has no geometry, so its properties would have no ` +
      "row. Remove it first: ";
  }
  return `${n} features of ${label} have no geometry (the first is feature ${first}), so ` +
    "their properties would have no row. Remove them first: ";
}

// The one family the features hold, or a refusal naming each family and how many
// features hold it.
function checkFamilies(types, label) {
  const families = types.map((type) => FAMILY.get(type));
  const odd = families.indexOf(undefined);
  if (odd >= 0 && types[odd] === "GeometryCollection") {
    throw refusal(
      `feature ${odd + 1} of ${label} is a ${types[odd]}. gog reads Point, LineString and ` +
        "Polygon and their Multi forms, one kind for each feature, so split it into " +
        "features of one kind first."
    );
  }
  if (odd >= 0) {
    // A name written in another case is no geometry GeoJSON has (RFC 7946 spells
    // them `Polygon`), so it gets the six names rather than a direction to split.
    throw refusal(
      `feature ${odd + 1} of ${label} is a ${types[odd]}, which is not one of the six ` +
        "geometry types gog reads: `Point`, `MultiPoint`, `LineString`, " +
        "`MultiLineString`, `Polygon` and `MultiPolygon`."
    );
  }
  const found = [...new Set(families)];
  if (found.length > 1) {
    const counts = found.map((family) => {
      const n = families.filter((f) => f === family).length;
      return `${n} ${family}${n === 1 ? "" : "s"} (${FAMILY_TYPES[family].join(" or ")})`;
    });
    const keep = JSON.stringify(FAMILY_TYPES[found[0]]).replace(",", ", ");
    throw refusal(
      `${label} holds ${counts.join(" and ")}, and one table holds one kind: a region is ` +
        "drawn with `zone` or `path`, a line with `path`, a place with `point`. Give each " +
        "kind a table and a layer of its own, as in " +
        `\`${OBJECT}.features = ${OBJECT}.features.filter((f) => ${keep}.includes(f.geometry.type))\`.`
    );
  }
}

// What kind of value one cell holds: a number, text, true or false, a date, or
// `null` for a missing value. An array or an object is not one value.
function kindOf(value) {
  if (value === null || value === undefined) return null;
  if (typeof value === "number" || typeof value === "bigint") return "number";
  if (typeof value === "string") return "text";
  if (typeof value === "boolean") return "logical";
  if (value instanceof Date) return "date";
  return Array.isArray(value) ? "array" : "object";
}

const SAID = { number: "numbers", text: "text", logical: "true and false", date: "dates" };

// One value for each feature, as a column of one kind, with `null` where a
// feature has none.
function geoColumn(values, label, what) {
  const kinds = values.map(kindOf);
  const many = kinds.findIndex((kind) => kind === "array" || kind === "object");
  if (many >= 0) {
    throw refusal(
      `${what} of ${label} holds an ${kinds[many]} in feature ${many + 1}, not one value, ` +
        "and a table cell holds one value. Make it one value first, or remove it."
    );
  }
  const found = [...new Set(kinds.filter((kind) => kind !== null))];
  if (found.length > 1) {
    const first = found.map((kind) => kinds.indexOf(kind) + 1);
    throw refusal(
      `${what} of ${label} holds ${SAID[found[0]]} in some features and ${SAID[found[1]]} ` +
        `in others (features ${first[0]} and ${first[1]}). A column holds one kind of ` +
        "value, so make them one kind first."
    );
  }
  return values.map((value) => (value === undefined ? null : value));
}

// A feature's own properties, or `null` when it has none to read.
function propertiesOf(feature) {
  const props = feature.properties;
  return props !== null && typeof props === "object" && !Array.isArray(props) ? props : null;
}

// The table a geographic object becomes, as an object of columns. `label` names
// the object in a refusal: "`data()`" when `data()` checks it, the table's name
// when it is turned into the wire's form.
export function geoTable(x, label) {
  const crs = x.crs;
  if (crs !== null && typeof crs === "object") {
    const named = crs.properties?.name;
    if (typeof named === "string" && !/CRS84$|EPSG::?4326$/.test(named)) {
      throw refusal(
        `${label} names its coordinate system as \`${named}\`, not longitude and latitude ` +
          "in degrees. Convert the file to degrees first, as with " +
          "`ogr2ogr -t_srs EPSG:4326 out.geojson in.geojson`."
      );
    }
  }

  let features;
  if (x.type === "FeatureCollection") {
    if (!Array.isArray(x.features)) {
      throw refusal(
        `${label} has \`type\` FeatureCollection but no array of \`features\`, so it is ` +
          "not GeoJSON gog can read."
      );
    }
    features = x.features;
  } else if (x.type === "Feature") {
    features = [x];
  } else {
    features = [{ type: "Feature", geometry: x, properties: null }];
  }

  const geometries = [];
  for (let i = 0; i < features.length; i += 1) {
    const f = features[i];
    if (f === null || typeof f !== "object" || Array.isArray(f) || f.type !== "Feature") {
      throw refusal(
        `item ${i + 1} of the features of ${label} is not a Feature, so it is not GeoJSON ` +
          "gog can read."
      );
    }
    geometries.push(f.geometry);
  }

  const empty = geometries.map((g) =>
    g === null || g === undefined ||
    (g.coordinates == null && g.geometries == null) ||
    (g.coordinates != null && g.coordinates.length === 0));
  if (empty.includes(true) && x.type !== "FeatureCollection") {
    throw refusal(
      `${label} is a ${x.type} with no ${x.type === "Feature" ? "geometry" : "positions"}, ` +
        "so there is nothing to draw."
    );
  }
  if (empty.includes(true)) {
    throw refusal(
      noGeometry(empty, label) +
        `\`${OBJECT}.features = ${OBJECT}.features.filter((f) => f.geometry?.coordinates?.length)\`.`
    );
  }
  const types = geometries.map((g) => (typeof g.type === "string" ? g.type : "geometry with no type"));
  checkFamilies(types, label);

  // Each feature as its pieces, and each piece as its positions: one piece for
  // each ring of a region, each line, and each place.
  const parts = geometries.map((g, i) => {
    const feature = i + 1;
    const position = (p) => {
      if (!Array.isArray(p) || p.length < 2 || p.length > 3 ||
          !p.every((v) => typeof v === "number")) {
        throw refusal(
          `feature ${feature} of ${label} has a position that is not two or three numbers. ` +
            "A position is a longitude, a latitude, and an optional altitude."
        );
      }
      return p;
    };
    const line = (ps) => {
      if (!Array.isArray(ps) || ps.length === 0) {
        throw refusal(
          `feature ${feature} of ${label} has a ring or a line with no positions, so it is ` +
            "not GeoJSON gog can read."
        );
      }
      return ps.map(position);
    };
    const each = (v) => (Array.isArray(v) ? v : [v]);
    const coords = g.coordinates;
    switch (types[i]) {
      case "Point": return [line([coords])];
      case "MultiPoint": return each(coords).map((p) => line([p]));
      case "LineString": return [line(coords)];
      case "MultiLineString":
      case "Polygon": return each(coords).map(line);
      default: return each(coords).flatMap(each).map(line); // MultiPolygon
    }
  });

  const hollow = parts.findIndex((p) => p.length === 0);
  if (hollow >= 0) {
    throw refusal(
      `feature ${hollow + 1} of ${label} has a geometry with no positions, so it is not ` +
        "GeoJSON gog can read."
    );
  }

  const pieces = parts.flat();
  const width = String(pieces.length).length;
  const lon = [];
  const lat = [];
  const altitude = [];
  const piece = [];
  let elevated = false;
  pieces.forEach((positions, k) => {
    const name = `p${String(k + 1).padStart(width, "0")}`;
    for (const p of positions) {
      lon.push(p[0]);
      lat.push(p[1]);
      altitude.push(p.length === 3 ? p[2] : null);
      if (p.length === 3 && !Number.isNaN(p[2])) elevated = true;
      piece.push(name);
    }
  });
  // A value for each feature, repeated on each of its rows.
  const rows = parts.map((p) => p.reduce((n, positions) => n + positions.length, 0));
  const repeated = (values) => {
    const column = [];
    rows.forEach((n, i) => {
      for (let r = 0; r < n; r += 1) column.push(values[i]);
    });
    return column;
  };

  const table = { lon, lat, piece };
  if (elevated) table.altitude = altitude;

  const ids = features.map((f) => f.id);
  if (!ids.every((v) => v === null || v === undefined)) {
    table.id = repeated(geoColumn(ids, label, "`id`"));
  }

  const keys = [];
  const seen = new Set();
  for (const f of features) {
    const props = propertiesOf(f);
    if (!props) continue;
    for (const key of Object.keys(props)) {
      if (!seen.has(key)) {
        seen.add(key);
        keys.push(key);
      }
    }
  }
  const props = keys.map((key) =>
    geoColumn(features.map((f) => {
      const own = propertiesOf(f);
      return own && Object.hasOwn(own, key) ? own[key] : null;
    }), label, `property \`${key}\``));

  const clash = keys.find((key) => Object.hasOwn(table, key));
  if (clash !== undefined) {
    throw refusal(
      `${label} has a property named \`${clash}\`, and the table gog makes from it has a ` +
        `column \`${clash}\` of its own (${MADE_COLUMNS[clash]}). Rename the property ` +
        "first, as in " +
        (x.type === "Feature"
          ? `\`${OBJECT}.properties.${clash}_name = ${OBJECT}.properties.${clash}; ` +
            `delete ${OBJECT}.properties.${clash};\`.`
          : `\`for (const f of ${OBJECT}.features) { f.properties.${clash}_name = ` +
            `f.properties.${clash}; delete f.properties.${clash}; }\`.`)
    );
  }

  // Each property repeated on its feature's rows. Defined rather than assigned,
  // so a property named `__proto__` is a column like any other.
  keys.forEach((key, k) => {
    Object.defineProperty(table, key, {
      value: repeated(props[k]), enumerable: true, writable: true, configurable: true,
    });
  });
  return table;
}
