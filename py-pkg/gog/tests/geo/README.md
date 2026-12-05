# Geographic tables, shared by the four suites

Each `.geojson` file here is read by the R, Python, Julia and JavaScript
suites. Each suite binds it with `data()`, builds a plot, and compares the
table its binding sends to the engine with the `.wire.json` file beside it.
The expected tables are written by hand from the GeoJSON, not produced by
any binding, so all four are held to one table.

- `regions.geojson`: a Polygon with a hole and a MultiPolygon of two parts,
  with a top-level `id`, a missing value and a property one feature lacks.
- `routes.geojson`: a LineString with altitudes and a MultiLineString
  without, with numeric ids.
- `places.geojson`: a Point and a MultiPoint, with no ids.

Each ring, line or place becomes one `piece`, numbered across the table
(`p1`, `p2`, ...), and the rows keep the order the file stores them in.
