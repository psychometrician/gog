# A geographic object as a table: one row for each position, in the order the
# object stores them (§8, "The table may be geographic"). gog has no geometry
# type, on the wire or in the engine, so the object is turned into the columns a
# map sentence already reads (`lon`, `lat`, `piece`) before anything else sees
# it. Two forms are read: an sf object, walked through its documented classes
# without calling sf, and a GeoJSON object as `jsonlite::read_json()` returns it.
#
# R converts inside `data()`, where the other three bindings check there and
# convert at the wire: R compares tables by value, so `data(x) + ... + data(x)`
# is one table either way, while the others compare by identity (ruled
# 2026-12-05).

# GeoJSON's types (RFC 7946): two that hold features, and seven geometries.
geo_geometry_types <- c("Point", "MultiPoint", "LineString", "MultiLineString",
                        "Polygon", "MultiPolygon", "GeometryCollection")

# Which kind of geographic object `x` is: "sf", "geojson", or NULL for a table.
# A list counts as GeoJSON when its `type` names a feature container, or names a
# geometry and the list has the member that geometry needs, so a one-row table
# with a column called `type` is not mistaken for one.
geo_kind <- function(x) {
  if (inherits(x, "sf")) return("sf")
  if (!is.list(x) || is.data.frame(x)) return(NULL)
  type <- x[["type"]]
  if (!is.character(type) || length(type) != 1L || is.na(type)) return(NULL)
  if (type %in% c("FeatureCollection", "Feature")) return("geojson")
  if (type == "GeometryCollection" && !is.null(x[["geometries"]])) return("geojson")
  if (type %in% geo_geometry_types && !is.null(x[["coordinates"]])) return("geojson")
  NULL
}

# The file a string names, when it looks like a geographic file. `data()` takes
# a table already in the session; reading a file stays the language's job.
geo_file_refusal <- function(x, arg) {
  if (!is.character(x) || length(x) != 1L || is.na(x)) return(NULL)
  ext <- tolower(sub(".*\\.", "", x))
  if (!grepl(".", x, fixed = TRUE) ||
      !ext %in% c("shp", "geojson", "json", "gpkg", "kml", "topojson")) return(NULL)
  read <- sprintf("`data(sf::st_read(\"%s\"))`", x)
  if (ext %in% c("geojson", "json")) {
    read <- sprintf("%s, or `data(jsonlite::read_json(\"%s\"))` without sf", read, x)
  }
  paste0("gog: `data(", arg, ")` is the name of a file, and `data()` takes a table ",
         "already in your session. Read the file first, as in ", read, ".")
}

# One refusal, said in the words of the `data()` the reader wrote.
geo_stop <- function(...) stop(paste0("gog: ", ...), call. = FALSE)

# The columns gog makes, and what each holds, for the refusal of a property
# that has one of their names.
geo_made_columns <- c(
  lon      = "the longitude of each position",
  lat      = "the latitude of each position",
  piece    = "one label for each ring, line or place",
  altitude = "the third number of each position",
  id       = "each feature's `id`"
)

# The family each geometry belongs to. One table holds one family, because no
# one sentence draws rows meant for two marks: a region is drawn with `zone` or
# `path`, a line with `path`, a place with `point`.
#
# The names are exact: GeoJSON's are written `Polygon` (RFC 7946) and sf's
# `POLYGON`, and a name in the other case is no geometry either reads, so it is
# refused rather than matched and then drawn as no rows.
geo_family <- function(type, sf) {
  families <- c(point = "place", multipoint = "place", linestring = "line",
                multilinestring = "line", polygon = "region", multipolygon = "region")
  known <- if (sf) toupper(c("Point", "MultiPoint", "LineString", "MultiLineString",
                             "Polygon", "MultiPolygon"))
           else c("Point", "MultiPoint", "LineString", "MultiLineString", "Polygon",
                  "MultiPolygon")
  if (type %in% known) families[[tolower(type)]] else NA_character_
}

geo_check_families <- function(types, arg, split_for, sf = FALSE) {
  families <- vapply(types, geo_family, character(1), sf = sf)
  odd <- which(is.na(families))
  if (length(odd)) {
    type <- types[[odd[[1L]]]]
    if (toupper(type) == "GEOMETRYCOLLECTION") {
      geo_stop("feature ", odd[[1L]], " of `data(", arg, ")` is a ", type, ". gog ",
               "reads Point, LineString and Polygon and their Multi forms, one kind ",
               "for each feature, so split it into features of one kind first.")
    }
    six <- c("Point", "MultiPoint", "LineString", "MultiLineString", "Polygon", "MultiPolygon")
    if (sf) six <- toupper(six)
    geo_stop("feature ", odd[[1L]], " of `data(", arg, ")` is a ", type, ", which is ",
             "not one of the six geometry types gog reads: ",
             paste(sprintf("`%s`", six[1:5]), collapse = ", "), " and `", six[[6L]], "`.")
  }
  found <- unique(families)
  if (length(found) > 1L) {
    words <- c(region = "(Polygon or MultiPolygon)",
               line   = "(LineString or MultiLineString)",
               place  = "(Point or MultiPoint)")
    counts <- vapply(found, function(f) {
      n <- sum(families == f)
      sprintf("%d %s%s %s", n, f, if (n == 1L) "" else "s", words[[f]])
    }, character(1))
    geo_stop("`data(", arg, ")` holds ", paste(counts, collapse = " and "),
             ", and one table holds one kind: a region is drawn with `zone` or ",
             "`path`, a line with `path`, a place with `point`. Give each kind a ",
             "table and a layer of its own, as in `", split_for(found[[1L]]), "`.")
  }
  found
}

# The start of the refusal of features with no geometry, which says how many and
# which is first.
geo_no_geometry <- function(empty, arg) {
  n <- sum(empty)
  first <- which(empty)[[1L]]
  if (n == 1L) {
    return(paste0("feature ", first, " of `data(", arg, ")` has no geometry, so its ",
                  "properties would have no row. Remove it first: "))
  }
  paste0(n, " features of `data(", arg, ")` have no geometry (the first is feature ",
         first, "), so their properties would have no row. Remove them first: ")
}

# A table built from the parts: `parts` is a list, one element per feature, each
# a list of matrices (one per ring, line or place) with two or three columns.
geo_frame <- function(parts, ids, props, arg) {
  rows <- vapply(parts, function(p) sum(vapply(p, nrow, integer(1))), integer(1))
  flat <- unlist(parts, recursive = FALSE)
  pos <- if (length(flat)) do.call(rbind, lapply(flat, function(m) {
    if (ncol(m) == 2L) cbind(m, NA_real_) else m
  })) else matrix(numeric(), 0L, 3L)
  n_pieces <- length(flat)
  piece <- rep(sprintf("p%0*d", nchar(as.character(n_pieces)), seq_len(n_pieces)),
               vapply(flat, nrow, integer(1)))
  out <- data.frame(lon = as.numeric(pos[, 1L]), lat = as.numeric(pos[, 2L]),
                    piece = piece, stringsAsFactors = FALSE)
  if (any(!is.na(pos[, 3L]))) out$altitude <- as.numeric(pos[, 3L])
  if (!is.null(ids)) out$id <- rep(ids, rows)
  made <- names(out)
  clash <- intersect(names(props), made)
  if (length(clash)) {
    geo_stop("`data(", arg, ")` has a property named `", clash[[1L]], "`, and the ",
             "table gog makes from it has a column `", clash[[1L]], "` of its own (",
             geo_made_columns[[clash[[1L]]]], "). Rename the property first, as in `",
             attr(props, "rename")(clash[[1L]]), "`.")
  }
  if (length(props)) {
    idx <- rep(seq_along(rows), rows)
    for (col in names(props)) out[[col]] <- props[[col]][idx]
  }
  out
}

# ---------------------------------------------------------------------------
# sf
# ---------------------------------------------------------------------------

geo_from_sf <- function(x, arg) {
  column <- attr(x, "sf_column")
  geometry <- x[[column]]
  crs <- attr(geometry, "crs")
  wkt <- if (is.list(crs)) crs[["wkt"]] else NULL
  if (is.character(wkt) && length(wkt) == 1L && !is.na(wkt) &&
      !grepl("^\\s*(GEOGCRS|GEOGCS|GEODCRS|GEOGRAPHICCRS)\\[", wkt)) {
    label <- crs[["input"]]
    if (!is.character(label) || is.na(label)) label <- "a projected system"
    geo_stop("`data(", arg, ")` is stored on a flat map (", label, "), not in ",
             "longitude and latitude degrees. A map reads `lon` and `lat` as ",
             "degrees, so convert it first: `data(sf::st_transform(", arg, ", 4326))`.")
  }
  dims <- vapply(geometry, function(g) class(g)[[1L]], character(1))
  if (any(dims %in% c("XYM", "XYZM"))) {
    geo_stop("`data(", arg, ")` holds a measure (M) with each position, which the ",
             "table gog makes has no column for. Drop it first: ",
             "`data(sf::st_zm(", arg, ", drop = TRUE, what = \"M\"))`.")
  }
  types <- vapply(geometry, function(g) class(g)[[2L]], character(1))
  empty <- vapply(geometry, function(g) {
    length(g) == 0L || (is.numeric(g) && all(is.na(g))) ||
      (is.matrix(g) && nrow(g) == 0L)
  }, logical(1))
  if (any(empty)) {
    geo_stop(geo_no_geometry(empty, arg), "`data(", arg,
             "[!sf::st_is_empty(", arg, "), ])`.")
  }
  sf_types <- c(region = "c(\"POLYGON\", \"MULTIPOLYGON\")",
                line   = "c(\"LINESTRING\", \"MULTILINESTRING\")",
                place  = "c(\"POINT\", \"MULTIPOINT\")")
  geo_check_families(types, arg, function(f) {
    sprintf("data(%s[sf::st_geometry_type(%s) %%in%% %s, ])", arg, arg, sf_types[[f]])
  }, sf = TRUE)

  props <- x
  class(props) <- "data.frame"
  props[[column]] <- NULL
  for (col in names(props)) {
    if (is.list(props[[col]])) {
      geo_stop("column `", col, "` of `data(", arg, ")` holds a list in each row, ",
               "not one value, and a table cell holds one value. Make it one value ",
               "first, or drop the column.")
    }
  }
  rownames(props) <- NULL
  attr(props, "rename") <- function(old) {
    sprintf("names(%s)[names(%s) == \"%s\"] <- \"%s_name\"", arg, arg, old, old)
  }

  keep <- function(m) {
    if (!is.matrix(m)) m <- matrix(m, nrow = 1L)
    m <- m[, seq_len(min(ncol(m), 3L)), drop = FALSE]
    storage.mode(m) <- "double"
    m
  }
  parts <- lapply(geometry, function(g) {
    type <- class(g)[[2L]]
    g <- unclass(g)
    switch(type,
           POINT = list(keep(g)),
           MULTIPOINT = lapply(seq_len(nrow(g)), function(i) keep(g[i, , drop = FALSE])),
           LINESTRING = list(keep(g)),
           MULTILINESTRING = , POLYGON = lapply(g, keep),
           MULTIPOLYGON = lapply(unlist(g, recursive = FALSE), keep))
  })
  geo_frame(parts, NULL, props, arg)
}

# ---------------------------------------------------------------------------
# GeoJSON, as jsonlite::read_json() returns it
# ---------------------------------------------------------------------------

geo_from_geojson <- function(x, arg) {
  type <- x[["type"]]
  crs <- x[["crs"]]
  if (is.list(crs)) {
    named <- crs[["properties"]][["name"]]
    if (is.character(named) && length(named) == 1L &&
        !grepl("CRS84$|EPSG::?4326$", named)) {
      geo_stop("`data(", arg, ")` names its coordinate system as `", named, "`, not ",
               "longitude and latitude in degrees. Convert it to degrees first, as ",
               "in `data(sf::st_transform(sf::st_read(\"<file>\"), 4326))`.")
    }
  }
  features <- switch(type,
    FeatureCollection = {
      f <- x[["features"]]
      if (is.data.frame(f)) {
        geo_stop("`data(", arg, ")` is a FeatureCollection read with ",
                 "`jsonlite::fromJSON()`, which turns its features into a data frame ",
                 "and loses their structure. Read the file with ",
                 "`jsonlite::read_json()` instead, which keeps it.")
      }
      if (!is.list(f)) {
        geo_stop("`data(", arg, ")` has `type` FeatureCollection but no list of ",
                 "`features`, so it is not GeoJSON gog can read.")
      }
      f
    },
    Feature = list(x),
    list(list(type = "Feature", geometry = x, properties = NULL)))

  geometries <- lapply(seq_along(features), function(i) {
    f <- features[[i]]
    if (!is.list(f) || !identical(f[["type"]], "Feature")) {
      geo_stop("item ", i, " of the features of `data(", arg, ")` is not a Feature, ",
               "so it is not GeoJSON gog can read.")
    }
    f[["geometry"]]
  })
  empty <- vapply(geometries, function(g) {
    is.null(g) || (is.null(g[["coordinates"]]) && is.null(g[["geometries"]])) ||
      (!is.null(g[["coordinates"]]) && length(g[["coordinates"]]) == 0L)
  }, logical(1))
  if (any(empty) && type != "FeatureCollection") {
    geo_stop("`data(", arg, ")` is a ", type, " with no ",
             if (type == "Feature") "geometry" else "positions", ", so there is nothing ",
             "to draw.")
  }
  if (any(empty)) {
    geo_stop(geo_no_geometry(empty, arg), "`", arg,
             "$features <- Filter(function(f) ",
             "length(f$geometry$coordinates) > 0, ", arg, "$features)`.")
  }
  types <- vapply(geometries, function(g) {
    t <- g[["type"]]
    if (is.character(t) && length(t) == 1L) t else "geometry with no type"
  }, character(1))
  json_types <- c(region = "c(\"Polygon\", \"MultiPolygon\")",
                  line   = "c(\"LineString\", \"MultiLineString\")",
                  place  = "c(\"Point\", \"MultiPoint\")")
  geo_check_families(types, arg, function(f) {
    sprintf("%s$features <- Filter(function(f) f$geometry$type %%in%% %s, %s$features)",
            arg, json_types[[f]], arg)
  })

  parts <- lapply(seq_along(geometries), function(i) {
    g <- geometries[[i]]
    coords <- g[["coordinates"]]
    position <- function(p) {
      v <- unlist(p)
      if (!is.list(p) && !is.numeric(p) || length(p) < 2L || length(p) > 3L ||
          length(v) != length(p) || !is.numeric(v)) {
        geo_stop("feature ", i, " of `data(", arg, ")` has a position that is not ",
                 "two or three numbers. A position is a longitude, a latitude, and ",
                 "an optional altitude.")
      }
      c(as.numeric(v), rep(NA_real_, 3L - length(v)))
    }
    line <- function(ps) {
      if (!is.list(ps) || length(ps) == 0L) {
        geo_stop("feature ", i, " of `data(", arg, ")` has a ring or a line with no ",
                 "positions, so it is not GeoJSON gog can read.")
      }
      matrix(unlist(lapply(ps, position)), ncol = 3L, byrow = TRUE)
    }
    switch(types[[i]],
           Point = list(line(list(coords))),
           MultiPoint = lapply(coords, function(p) line(list(p))),
           LineString = list(line(coords)),
           MultiLineString = , Polygon = lapply(coords, line),
           MultiPolygon = lapply(unlist(coords, recursive = FALSE), line))
  })
  bare <- which(vapply(parts, length, integer(1)) == 0L)
  if (length(bare)) {
    geo_stop("feature ", bare[[1L]], " of `data(", arg, ")` has a geometry with no ",
             "positions, so it is not GeoJSON gog can read.")
  }

  ids <- lapply(features, function(f) f[["id"]])
  ids <- if (all(vapply(ids, is.null, logical(1)))) NULL else
    geo_column(ids, "id", arg, "`id`")

  keys <- unique(unlist(lapply(features, function(f) names(f[["properties"]]))))
  props <- stats::setNames(lapply(keys, function(k) {
    geo_column(lapply(features, function(f) f[["properties"]][[k]]), k, arg,
               sprintf("property `%s`", k))
  }), keys)
  props <- structure(props, rename = function(old) {
    if (type == "Feature") {
      return(sprintf("names(%s$properties)[names(%s$properties) == \"%s\"] <- \"%s_name\"",
                     arg, arg, old, old))
    }
    sprintf(paste0("%s$features <- lapply(%s$features, function(f) { ",
                   "names(f$properties)[names(f$properties) == \"%s\"] <- \"%s_name\"; f })"),
            arg, arg, old, old)
  })
  geo_frame(parts, ids, props, arg)
}

# One value for each feature, as a column of one kind: numbers, text or TRUE and
# FALSE, with a missing value where a feature has none.
geo_column <- function(values, key, arg, what) {
  missing <- vapply(values, is.null, logical(1))
  single <- vapply(values, function(v) is.null(v) || (is.atomic(v) && length(v) == 1L),
                   logical(1))
  if (!all(single)) {
    geo_stop(what, " of `data(", arg, ")` holds a list in feature ",
             which(!single)[[1L]], ", not one value, and a table cell holds one value. ",
             "Make it one value first, or remove it.")
  }
  kind <- vapply(values, function(v) {
    if (is.null(v)) NA_character_ else if (is.logical(v)) "logical"
    else if (is.numeric(v)) "number" else "text"
  }, character(1))
  kinds <- unique(kind[!missing])
  if (length(kinds) > 1L) {
    first <- vapply(kinds, function(k) which(kind == k)[[1L]], integer(1))
    said <- c(number = "numbers", text = "text", logical = "TRUE and FALSE")
    geo_stop(what, " of `data(", arg, ")` holds ", said[[kinds[[1L]]]], " in some ",
             "features and ", said[[kinds[[2L]]]], " in others (features ", first[[1L]],
             " and ", first[[2L]], "). A column holds one kind of value, so make ",
             "them one kind first.")
  }
  na <- switch(if (length(kinds)) kinds else "text",
               logical = NA, number = NA_real_, text = NA_character_)
  values[missing] <- list(na)
  out <- unlist(values, use.names = FALSE)
  if (identical(kinds, "number")) as.numeric(out) else out
}

# The table a geographic object becomes, or the object unchanged when it is not
# one.
geo_table <- function(x, arg) {
  kind <- geo_kind(x)
  if (is.null(kind)) return(x)
  if (kind == "sf") geo_from_sf(x, arg) else geo_from_geojson(x, arg)
}
