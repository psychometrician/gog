# geo.jl — a geographic object as a table
#
# One row for each position, in the order the object stores them (§8, "The table
# may be geographic"). gog has no geometry type, on the wire or in the engine, so
# a parsed GeoJSON object is turned into the columns a map sentence already reads
# (`lon`, `lat`, `piece`) before the engine sees it.
#
# `data()` checks the object at once, so a refusal names the `data()` that was
# written, and keeps the object as given; `to_wire` converts it, as a `query()`
# runs at render. A plot knows its tables by identity (`Plot.names` is an
# `IdDict`), so converting inside `data()` would make `data(x) + ... + data(x)`
# two tables with one name (ruled 2026-12-05). `to_wire` is the one function that
# reads a table's columns, so every route to the engine passes through here.
#
# Keys are read as strings or as symbols: `JSON.parsefile` gives the first and
# `JSON3.read` the second. A JSON `null` is `nothing`. Julia's GeoInterface
# objects are a later stage.
#
# Inside this module `count`, `map`, `sum`, `size` and the rest of the nine are
# gog's words, so Base's are written out where they are meant.

# GeoJSON's types (RFC 7946): two that hold features, and seven geometries.
const GEO_GEOMETRY_TYPES = ("Point", "MultiPoint", "LineString", "MultiLineString",
                            "Polygon", "MultiPolygon", "GeometryCollection")

# The names a string may end in when it names a geographic file.
const GEO_FILE_EXTENSIONS = ("shp", "geojson", "json", "gpkg", "kml", "topojson")

# The columns gog makes, and what each holds, for the refusal of a property that
# has one of their names.
const GEO_MADE_COLUMNS = Dict(
    "lon"      => "the longitude of each position",
    "lat"      => "the latitude of each position",
    "piece"    => "one label for each ring, line or place",
    "altitude" => "the third number of each position",
    "id"       => "each feature's `id`")

# The geometry types of each family, as a split writes them.
const GEO_FAMILY_TYPES = Dict(
    "region" => "(\"Polygon\", \"MultiPolygon\")",
    "line"   => "(\"LineString\", \"MultiLineString\")",
    "place"  => "(\"Point\", \"MultiPoint\")")

const GEO_FAMILY_WORDS = Dict(
    "region" => "(Polygon or MultiPolygon)",
    "line"   => "(LineString or MultiLineString)",
    "place"  => "(Point or MultiPoint)")

# A member of a GeoJSON object, under a string key or a symbol key, or `nothing`
# when it is absent. A JSON `null` reads the same as an absent member, as R reads
# them.
function geo_member(object, key::String)
    object isa AbstractDict || return nothing
    K = keytype(object)
    String <: K && haskey(object, key) && return object[key]
    Symbol <: K && haskey(object, Symbol(key)) && return object[Symbol(key)]
    nothing
end

"""
    is_geographic(object)

Whether `object` is a parsed GeoJSON object. A dictionary counts when its `type`
names a feature container, or names a geometry and the dictionary has the member
that geometry needs, so a `Dict` of columns with a column called `type` stays a
table.
"""
function is_geographic(object)
    object isa AbstractDict || return false
    type = geo_member(object, "type")
    type isa AbstractString || return false
    type in ("FeatureCollection", "Feature") && return true
    type == "GeometryCollection" && return geo_member(object, "geometries") !== nothing
    type in GEO_GEOMETRY_TYPES && geo_member(object, "coordinates") !== nothing
end

"""
    geo_file_refusal(object)

The refusal of a string that names a geographic file, or `nothing`. `data()`
takes a table already in the session; reading a file stays the language's job,
as a CSV file's does.
"""
function geo_file_refusal(object)
    object isa AbstractString || return nothing
    occursin('.', object) || return nothing
    file = String(object)
    ext = lowercase(String(Base.split(file, '.')[end]))
    ext in GEO_FILE_EXTENSIONS || return nothing
    said = "gog: `data($(repr(file)))` is the name of a file, and `data()` takes a " *
           "table already in your session. "
    ext in ("geojson", "json") &&
        return said * "Read the file first, as in `data(JSON.parsefile($(repr(file))))`."
    converted = replace(file, r"\.[^.]*$" => ".geojson")
    said * "Convert it to GeoJSON first, as with `ogr2ogr -f GeoJSON $converted $file` " *
    "in a shell, then read that: `data(JSON.parsefile($(repr(converted))))`."
end

# How the refusals name the object. Julia cannot see the variable a table was
# passed in, so `data()` names it by the `name` given, as the other refusals of a
# named table do, and as `x` otherwise. A line of code in a direction spells the
# keys the way the object holds them.
struct GeoSpeech
    written::String   # the call, as "`data(x)`"
    object::String    # the object, in a line of code
    symbols::Bool     # the object's keys are symbols
end

function GeoSpeech(object, name)
    shown = name === nothing ? "x" : String(name)
    code = name !== nothing && occursin(IDENTIFIER, shown) && shown != "data" ? shown : "x"
    symbols = !(String <: keytype(object) && haskey(object, "type"))
    GeoSpeech("`data($shown)`", code, symbols)
end

geo_key(say::GeoSpeech, key::AbstractString) = say.symbols ? ":$key" : repr(String(key))

# The features of the object, as `f`, kept or dropped by `test`.
geo_filter(say::GeoSpeech, test::AbstractString) =
    "filter!(f -> $test, $(say.object)[$(geo_key(say, "features"))])"

geo_stop(parts...) = throw(GogError("gog: " * string(parts...)))

# The family each geometry belongs to. One table holds one family, because no one
# sentence draws rows meant for two marks: a region is drawn with `zone` or
# `path`, a line with `path`, a place with `point`.
function geo_family(type::AbstractString)
    type in ("Point", "MultiPoint") && return "place"
    type in ("LineString", "MultiLineString") && return "line"
    type in ("Polygon", "MultiPolygon") && return "region"
    nothing
end

function geo_check_families(types::Vector{String}, say::GeoSpeech)
    families = [geo_family(t) for t in types]
    odd = findfirst(isnothing, families)
    if odd !== nothing
        types[odd] == "GeometryCollection" && geo_stop(
            "feature $odd of $(say.written) is a GeometryCollection. gog reads Point, " *
            "LineString and Polygon and their Multi forms, one kind for each feature, so " *
            "split it into features of one kind first.")
        # The names are exact, as RFC 7946 writes them: "polygon" is not one.
        geo_stop("feature $odd of $(say.written) is a $(types[odd]), which is not one of ",
                 "the six geometry types gog reads: `Point`, `MultiPoint`, `LineString`, ",
                 "`MultiLineString`, `Polygon` and `MultiPolygon`.")
    end
    found = unique(families)
    length(found) > 1 || return nothing
    counts = String[]
    for family in found
        n = Base.count(==(family), families)
        push!(counts, "$n $family$(n == 1 ? "" : "s") $(GEO_FAMILY_WORDS[family])")
    end
    type = "f[$(geo_key(say, "geometry"))][$(geo_key(say, "type"))]"
    geo_stop(say.written, " holds ", join(counts, " and "), ", and one table holds one ",
             "kind: a region is drawn with `zone` or `path`, a line with `path`, a place ",
             "with `point`. Give each kind a table and a layer of its own, as in `",
             geo_filter(say, "$type in $(GEO_FAMILY_TYPES[found[1]])"), "`.")
end

# The start of the refusal of features with no geometry, which says how many and
# which is first.
function geo_no_geometry(empty::Vector{Bool}, written::String)
    n = Base.count(empty)
    first = findfirst(empty)
    n == 1 && return "feature $first of $written has no geometry, so its properties " *
                     "would have no row. Remove it first: "
    "$n features of $written have no geometry (the first is feature $first), so their " *
    "properties would have no row. Remove them first: "
end

# The rows as they are read: one position at a time, and one count for each ring,
# line or place. When only checking, nothing is kept but the counts.
mutable struct GeoRows
    lon::Vector{Float64}
    lat::Vector{Float64}
    altitude::Vector{Union{Missing,Float64}}
    has_altitude::Bool
    pieces::Vector{Int}
    keep::Bool
end

GeoRows(keep::Bool) = GeoRows(Float64[], Float64[], Union{Missing,Float64}[], false, Int[], keep)

geo_items(value) = value isa AbstractVector ? value : Any[value]

is_position(p) = p isa Union{AbstractVector,Tuple} && 2 <= length(p) <= 3 &&
                 all(v -> v isa Real && !(v isa Bool), p)

# One ring, line or place: a list of positions. Returns how many rows it adds.
function geo_piece!(rows::GeoRows, positions, feature::Int, written::String)
    (positions isa AbstractVector && !isempty(positions)) || geo_stop(
        "feature $feature of $written has a ring or a line with no positions, so it is ",
        "not GeoJSON gog can read.")
    for p in positions
        is_position(p) || geo_stop(
            "feature $feature of $written has a position that is not two or three ",
            "numbers. A position is a longitude, a latitude, and an optional altitude.")
        length(p) == 3 && (rows.has_altitude = true)
        if rows.keep
            push!(rows.lon, Float64(p[1]))
            push!(rows.lat, Float64(p[2]))
            push!(rows.altitude, length(p) == 3 ? Float64(p[3]) : missing)
        end
    end
    push!(rows.pieces, length(positions))
    length(positions)
end

# The rows of one geometry, in the order it stores them: each point of a
# MultiPoint is a place, and each ring of a Polygon is a piece, holes too.
function geo_parts!(rows::GeoRows, type::String, coordinates, feature::Int, written::String)
    added = 0
    if type == "Point"
        added += geo_piece!(rows, Any[coordinates], feature, written)
    elseif type == "MultiPoint"
        for p in geo_items(coordinates)
            added += geo_piece!(rows, Any[p], feature, written)
        end
    elseif type == "LineString"
        added += geo_piece!(rows, coordinates, feature, written)
    elseif type in ("MultiLineString", "Polygon")
        for positions in geo_items(coordinates)
            added += geo_piece!(rows, positions, feature, written)
        end
    else
        for polygon in geo_items(coordinates), ring in geo_items(polygon)
            added += geo_piece!(rows, ring, feature, written)
        end
    end
    added
end

# One value for each feature, as a column of one kind: numbers, text, or `true`
# and `false`, with `missing` where a feature has none.
function geo_column(values::Vector{Any}, what::String, written::String)
    for (i, v) in enumerate(values)
        v isa Union{AbstractVector,AbstractDict,Tuple} && geo_stop(
            what, " of ", written, " holds a list in feature $i, not one value, and a ",
            "table cell holds one value. Make it one value first, or remove it.")
    end
    kind(v) = v === nothing || v === missing ? "" :
              v isa Bool ? "logical" : v isa Real ? "number" : "text"
    kinds = String[kind(v) for v in values]
    found = unique(filter(!isempty, kinds))
    if length(found) > 1
        said = Dict("number" => "numbers", "text" => "text",
                    "logical" => "`true` and `false`")
        a = findfirst(==(found[1]), kinds)
        b = findfirst(==(found[2]), kinds)
        geo_stop(what, " of ", written, " holds ", said[found[1]], " in some features and ",
                 said[found[2]], " in others (features $a and $b). A column holds one ",
                 "kind of value, so make them one kind first.")
    end
    one = isempty(found) ? "text" : found[1]
    one == "number" &&
        return Union{Missing,Float64}[k == "" ? missing : Float64(v) for (v, k) in zip(values, kinds)]
    one == "logical" &&
        return Union{Missing,Bool}[k == "" ? missing : v for (v, k) in zip(values, kinds)]
    Union{Missing,String}[k == "" ? missing : string(v) for (v, k) in zip(values, kinds)]
end

"""
    geo_table(object, name; keep = true)

The table a geographic object becomes, or `object` unchanged when it is not one.

Columns `lon`, `lat` and `piece`, then `altitude` when some position has a third
number, then `id` when some feature has one, then every property in the order
the features first name them; one row for each position. `name` is the `name`
given to `data()`, or `nothing`, and says how the refusals name the object. With
`keep = false` every refusal is checked and no table is built, which is what
`data()` asks for.
"""
function geo_table(object, name; keep::Bool = true)
    is_geographic(object) || return object
    say = GeoSpeech(object, name)
    written = say.written

    named = geo_member(geo_member(geo_member(object, "crs"), "properties"), "name")
    if named isa AbstractString && !occursin(r"CRS84$|EPSG::?4326$", named)
        geo_stop(written, " names its coordinate system as `", named, "`, not longitude ",
                 "and latitude in degrees. Convert it to degrees first, as with ",
                 "`ogr2ogr -t_srs EPSG:4326 degrees.geojson <file>` in a shell, then read ",
                 "`degrees.geojson`.")
    end

    type = geo_member(object, "type")
    features = if type == "FeatureCollection"
        listed = geo_member(object, "features")
        listed isa AbstractVector || geo_stop(
            written, " has `type` FeatureCollection but no list of `features`, so it is ",
            "not GeoJSON gog can read.")
        listed
    elseif type == "Feature"
        Any[object]
    else
        Any[Dict{String,Any}("type" => "Feature", "geometry" => object)]
    end

    geometries = Any[]
    for (i, f) in enumerate(features)
        geo_member(f, "type") == "Feature" || geo_stop(
            "item $i of the features of $written is not a Feature, so it is not GeoJSON ",
            "gog can read.")
        push!(geometries, geo_member(f, "geometry"))
    end

    function no_geometry(g)
        coordinates = geo_member(g, "coordinates")
        g === nothing ||
            (coordinates === nothing && geo_member(g, "geometries") === nothing) ||
            (coordinates isa AbstractVector && isempty(coordinates))
    end
    empty = Bool[no_geometry(g) for g in geometries]
    # A filter is written over a collection's features; one Feature, or one bare
    # geometry, has nothing to keep once its geometry is gone.
    if any(empty) && type != "FeatureCollection"
        type == "Feature" && geo_stop(written, " is a Feature with no geometry, so there ",
                                      "is nothing to draw.")
        geo_stop(written, " is a $type with no positions, so there is nothing to draw.")
    end
    if any(empty)
        geometry = "f[$(geo_key(say, "geometry"))]"
        test = all(isnothing, geometries[empty]) ? "$geometry !== nothing" :
            "$geometry !== nothing && !isempty(get($geometry, " *
            "$(geo_key(say, "coordinates")), []))"
        geo_stop(geo_no_geometry(empty, written), "`", geo_filter(say, test), "`.")
    end

    types = String[]
    for g in geometries
        t = geo_member(g, "type")
        push!(types, t isa AbstractString ? String(t) : "geometry with no type")
    end
    geo_check_families(types, say)

    rows = GeoRows(keep)
    feature_rows = Int[]
    for (i, g) in enumerate(geometries)
        added = geo_parts!(rows, types[i], geo_member(g, "coordinates"), i, written)
        # A MultiPolygon of polygons with no rings has positions nowhere, and its
        # feature would vanish from the table without a word.
        added > 0 || geo_stop("feature $i of $written has a geometry with no positions, ",
                              "so it is not GeoJSON gog can read.")
        push!(feature_rows, added)
    end

    ids = Any[geo_member(f, "id") for f in features]
    id_column = all(isnothing, ids) ? nothing : geo_column(ids, "`id`", written)

    property_names = String[]
    seen = Set{String}()
    for f in features
        properties = geo_member(f, "properties")
        properties isa AbstractDict || continue
        for key in keys(properties)
            k = string(key)
            k in seen || (push!(seen, k); push!(property_names, k))
        end
    end
    property_columns = [geo_column(Any[geo_member(geo_member(f, "properties"), k)
                                       for f in features],
                                   "property `$k`", written)
                        for k in property_names]

    made = ["lon", "lat", "piece"]
    rows.has_altitude && push!(made, "altitude")
    id_column === nothing || push!(made, "id")
    clash = findfirst(k -> k in made, property_names)
    if clash !== nothing
        k = property_names[clash]
        # Over a collection's features, or on one Feature's own properties. A
        # bare geometry has no properties to clash.
        rename = if type == "FeatureCollection"
            properties = "f[$(geo_key(say, "properties"))]"
            "foreach(f -> $properties[$(geo_key(say, k * "_name"))] = " *
            "pop!($properties, $(geo_key(say, k)), nothing), " *
            "$(say.object)[$(geo_key(say, "features"))])"
        else
            properties = "$(say.object)[$(geo_key(say, "properties"))]"
            "$properties[$(geo_key(say, k * "_name"))] = pop!($properties, $(geo_key(say, k)))"
        end
        geo_stop(written, " has a property named `$k`, and the table gog makes from it has ",
                 "a column `$k` of its own (", GEO_MADE_COLUMNS[k], "). Rename the property ",
                 "first, as in `", rename, "`.")
    end
    keep || return object

    # Each ring, line or place gets one label, numbered across the table and
    # padded to the width of the last number, as `world_borders`' `p001` ... `p269`.
    width = ndigits(length(rows.pieces))
    piece = Vector{String}(undef, length(rows.lon))
    r = 0
    for (j, n) in enumerate(rows.pieces)
        tag = "p" * lpad(string(j), width, '0')
        for _ in 1:n
            r += 1
            piece[r] = tag
        end
    end
    owner = Vector{Int}(undef, length(rows.lon))
    r = 0
    for (i, n) in enumerate(feature_rows), _ in 1:n
        r += 1
        owner[r] = i
    end

    names = Symbol[:lon, :lat, :piece]
    columns = Any[rows.lon, rows.lat, piece]
    if rows.has_altitude
        push!(names, :altitude)
        push!(columns, rows.altitude)
    end
    if id_column !== nothing
        push!(names, :id)
        push!(columns, id_column[owner])
    end
    for (k, column) in zip(property_names, property_columns)
        push!(names, Symbol(k))
        push!(columns, column[owner])
    end
    NamedTuple{Tuple(names)}(Tuple(columns))
end
