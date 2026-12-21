"""
    GrammarOfGraphics

One graphics engine written in Rust, spoken here in Julia. A plot is a
*specification*, not drawing code.

```julia
using GrammarOfGraphics
using GrammarOfGraphics: count, sum, min, max, range, size, step, stack, map, floor

gm = (gdp = [1000.0, 2000.0, 3000.0], life = [60.0, 70.0, 80.0])
render_svg(data(gm) + point + x(:gdp) + y(:life))
```

**Julia writes R's sentence.** It is the only language besides R that can spell all
four assembly operators — `+`, `*`, `|` and `/` are ordinary overloadable
functions — and its symbols give the column/value distinction for free, the way R's
bare names do. So a sentence differs from the manual's R by one colon:

```
data(gm) + bar * bin + x(life) | facet(era)     R
data(gm) + bar * bin + x(:life) | facet(:era)   here
```

The precedence is not R's table, and it was checked rather than trusted: Julia
puts `|` in the *addition* tier where R puts it below. Left associativity makes
every sentence in the manual parse identically anyway, and the one shape that
would differ (`a | b + c`) appears in none of them and is refused by R regardless.

**The second line of that example is Julia's one wrinkle.** Ten of the kernel
words are also Base exports — `count`, `sum`, `min`, `max`, `range`, `size`,
`step`, `stack`, `map`, `floor` — and Julia will not silently pick a winner between two
modules exporting one name. (`Base.bin` exists but is not exported, so `bin`
needs no import.) Importing them explicitly says which you meant, and
`Base.sum` stays reachable. It is the third spelling of a problem R has against
base R and Python has against its builtins; a grammar keeps its own vocabulary,
and each language has its own way of saying so.
"""
module GrammarOfGraphics

using Dates
using Artifacts: artifact_hash, artifact_path
using Base64: base64encode
using Random: randstring

include("errors.jl")
include("json.jl")
include("columns.jl")
include("geo.jl")
include("spec.jl")
include("atoms.jl")
include("render.jl")
include("tables.jl")

# The environment is read at load time, never at the top level of a file: a
# top-level `get(ENV, …)` runs during *precompilation*, and the value the
# precompiling session saw is serialized into the cache — so a user setting
# `ENV["GOG_JS_URL"]` in their own script would be silently ignored until the
# package happened to recompile. `__init__` runs in the session that is
# actually using the package, which is the one whose environment counts.
function __init__()
    WASM_URL[] = get(ENV, "GOG_WASM_URL", "")
    JS_URL[] = get(ENV, "GOG_JS_URL", "")
end

export GogError, Plot, Arrangement, Atom
export data, query, render_svg, save, save_gif, save_json, save_png, save_svg, svg_block, find_gog_cli, to_wire
export gog_table

# marks — the "consonants"
export point, line, path, rule, zone, area, bar, step, interval, box, ribbon, text,
       surface, edge
# transforms
export bin, smooth, smooth_band, straight, straight_band, count, density, contour, sum, mean,
       median,
       max, min, proportion,
       cumulative, range, confidence, deviation, standard_error, quantile, bounds, partition, flow, layout,
       cluster, dodge, stack, jitter, repel, floor
# positions and spaces
export x, y, z, space, polar, nest, globe, map, network
# channels — the "vowels"
export color, group, size, shape, opacity, label, pattern, play
export brush, card
# exported only to be refused: the British spelling names its fix
export colour
# settings and plot-level atoms
export style, theme, order, facet, palette, title, subtitle, caption, x_label, y_label, z_label
export color_label, size_label, shape_label, pattern_label, opacity_label

end # module
