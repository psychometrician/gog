# Basic sanity test for the Julia binding.
#
#     julia --project=jl-pkg/GrammarOfGraphics -e 'using Pkg; Pkg.test()'
#
# The mirror of the other three suites: does a sentence reach the engine, does the
# engine draw it, and do the refusals refuse.
#
# The checks that are *this binding's own* are the ones Julia's own shape decides:
# that all four assembly operators really are spellable (they are, which no other
# binding but R can say), that the precedence table produces R's tree despite not
# being R's table, and that a symbol keeps the column/value distinction the two
# accessor languages had to build.

using Test
using Dates
using GrammarOfGraphics
using GrammarOfGraphics: bin, count, sum, min, max, range, size, step, stack, map, floor

const df = Dict("x" => [1.0, 2.0, 3.0, 4.0, 5.0],
                "y" => [2.5, 3.1, 1.8, 4.0, 3.5],
                "group" => ["A", "B", "A", "B", "A"])
const bars = (category = ["A", "B", "C"], value = [10.0, 25.0, 15.0])
const gaps = (a = [1.0, missing, 3.0, 4.0], b = [2.0, 2.5, missing, 4.5])

"""A sentence the grammar must refuse, whose message must say what to do."""
macro refuses(expr, fragment)
    quote
        thrown = nothing
        try
            $(esc(expr))
        catch error
            thrown = error
        end
        @test thrown isa GogError
        if thrown isa GogError
            @test occursin("gog:", thrown.msg)
            @test occursin($(esc(fragment)), thrown.msg)
        end
    end
end

@testset "the four operators, which Julia can actually spell" begin
    p = data(df) + point + x(:x) + y(:y)
    @test length(p.spec["layers"]) == 0        # still open until sealed
    spec, _ = GrammarOfGraphics.wire(p)
    @test length(spec["layers"]) == 1
    @test spec["layers"][1]["mark"] == "point"
    # Written after the mark, so they are that layer's — position decides scope.
    @test spec["layers"][1]["encodings"]["x"]["field"] == "x"
    @test spec["x"] === nothing

    before = data(df) + x(:x) + y(:y) + point
    @test before.spec["x"]["field"] == "x"

    layered = data(df) + bar * bin + x(:x)
    spec, _ = GrammarOfGraphics.wire(layered)
    @test spec["layers"][1]["transforms"] == ["bin"]

    faceted = data(df) + point + x(:x) + y(:y) | facet(:group)
    @test faceted.spec["facet"] == Dict("col" => "group", "row" => nothing)

    stacked = data(df) + point + x(:x) + y(:y) / facet(:group)
    @test stacked.spec["facet"]["row"] == "group"

    # The cube takes a facet too, one projected box per panel. Refused as "not
    # drawn yet" until 2026-07-28, when it turned out the renderer had always
    # built its scene from the panel's own rectangle and only the check said so.
    cubes = Dict("x" => df["x"], "y" => df["y"], "group" => df["group"],
                 "z" => [1.0, 5.0, 2.0, 6.0, 3.0])
    cube_svg = render_svg(data(cubes) + point + x(:x) + y(:y) + z(:z) | facet(:group))
    @test Base.count("fill=\"#f5f5f8\"", cube_svg) == 2
    @test Base.count("stroke=\"#d8d8de\"", cube_svg) == 2
    # The darker edges are the three the numbers are written along. They were the
    # three from the cube's back corner, which all start at one point.
    solo = render_svg(data(cubes) + point + x(:x) + y(:y) + z(:z))
    dark = match(r"<g stroke=\"#9a9aa4\" stroke-width=\"1.4\".*?</g>"s, solo).match
    starts = [m.match for m in eachmatch(r"x1=\"[0-9.]+\" y1=\"[0-9.]+\"", dark)]
    @test length(starts) == 3 && length(unique(starts)) > 1
    # A log `z` draws in the cube, ticked on the log scheme as `x` and `y` are. It
    # was refused as unbuilt until 2026-11-12. Five values a factor of ten apart put
    # a tick at 100 and at 10K; a linear axis over the same values ticks in thousands.
    logz = Dict("a" => [1.0, 2.0, 3.0, 4.0, 5.0], "b" => [2.0, 4.0, 1.0, 5.0, 3.0],
                "v" => [1.0, 10.0, 100.0, 1000.0, 10000.0])
    logz_svg = render_svg(data(logz) + point + x(:a) + y(:b) + z(:v; scale = "log"))
    @test occursin(">100<", logz_svg) && occursin(">10K<", logz_svg)

    # `wrap` folds the line of panels into a rectangle. The count rides with the
    # column; which way the line runs is the operator's, so nothing says it twice.
    wrapped = data(df) + point + x(:x) + y(:y) | facet(:group, wrap = 4)
    @test wrapped.spec["facet"] == Dict("col" => "group", "row" => nothing, "wrap" => 4)
    @test (data(df) + point + x(:x) + y(:y) / facet(:group, wrap = 4)).spec["facet"]["wrap"] == 4
    # No `wrap` written, nothing on the wire — an unwrapped facet is unmoved.
    @test !haskey((data(df) + point + x(:x) + y(:y) | facet(:group)).spec["facet"], "wrap")
end

@testset "wrap folds the ribbon, and the operator says which way it runs" begin
    levels = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J"]
    wide = Dict("x" => repeat([0.0, 1.0], 10),
                "y" => collect(1.0:20.0),
                "g" => repeat(levels, inner = 2),
                "h" => repeat(["u", "v"], 10))

    svg = render_svg(data(wide) + point + x(:x) + y(:y) | facet(:g, wrap = 4))
    # Ten levels are ten panels, not the 4 x 3 rectangle's twelve cells: the
    # slack the fold left over is not a combination, so nothing is drawn there.
    @test length(collect(eachmatch(r"fill=\"#f5f5f8\"", svg))) == 10
    # A folded ribbon has a different level in every cell, so each panel is named.
    @test all(occursin(">$level</text>", svg) for level in levels)

    down = render_svg(data(wide) + point + x(:x) + y(:y) / facet(:g, wrap = 4))
    @test svg != down

    @refuses render_svg(data(wide) + point + x(:x) + y(:y) |
                        facet(:g, wrap = 2) / facet(:h)) "Drop `wrap`"
    @refuses facet(:g, wrap = true) "whole number"

    # `within` nests one facet column in another: each outer value gets a line of
    # its own and is named once, and only the pairs that exist are drawn. The
    # same two columns crossed are 6 x 3 = 18 panels, twelve of them empty.
    nest = Dict("x" => repeat([0.0, 1.0], 6), "y" => collect(1.0:12.0),
                "g" => repeat(["p", "q", "r", "s", "t", "u"], inner = 2),
                "k" => repeat(["A", "A", "A", "B", "C", "C"], inner = 2))
    nested = render_svg(data(nest) + point + x(:x) + y(:y) | facet(:g, within = :k))
    @test length(collect(eachmatch(r"fill=\"#f5f5f8\"", nested))) == 6
    crossed = render_svg(data(nest) + point + x(:x) + y(:y) | facet(:g) / facet(:k))
    @test length(collect(eachmatch(r"fill=\"#f5f5f8\"", crossed))) == 18
    @test all(length(collect(eachmatch(Regex(">$name</text>"), nested))) == 1
              for name in ("A", "B", "C"))
    # `/` takes the atom written before it, and carries `within` through.
    @test render_svg(data(nest) + point + x(:x) + y(:y) / facet(:g, within = :k)) ==
          render_svg((data(nest) + point + x(:x) + y(:y)) / facet(:g, within = :k))
    @refuses render_svg(data(nest) + point + x(:x) + y(:y) |
                        facet(:k, within = :g)) "occurs with two values"
    @refuses render_svg(data(nest) + point + x(:x) + y(:y) |
                        facet(:g, within = :k) / facet(:k)) "already cross"
end

@testset "a free scale is fitted per panel, and only the axis that asked" begin
    free = Dict("x" => [1.0, 2.0, 1.0, 2.0, 1.0, 2.0],
                "y" => [1.0, 2.0, 100.0, 200.0, 10.0, 20.0],
                "g" => ["a", "a", "b", "b", "c", "c"])
    shared = render_svg(data(free) + point + x(:x) + y(:y) | facet(:g))
    freed  = render_svg(data(free) + point + x(:x) + y(:y, free = true) | facet(:g))
    # Shared, the axis spans 1..200 and never ticks 20; freed, each panel does.
    @test !occursin(">20</text>", shared)
    @test occursin(">200</text>", freed)
    @test occursin(">20</text>", freed)

    @refuses render_svg(data(free) + point + x(:x) + y(:y, free = true)) "one panel"
    # Every channel takes `free` and forwards it, so the engine's refusal is the one
    # a reader meets rather than a `MethodError`, and it names the flag without any
    # one binding's spelling of it.
    @refuses render_svg(data(free) + point + x(:x) + y(:y) + color(:g, free = true) |
                        facet(:g)) "`color(g)` cannot be freed"
    @refuses color(:g, free = "yes") "`y(:<name>, free = true)` frees y"
    @refuses render_svg(data(free) + point + x(:x) +
                        y(:y, limits = (0, 300), free = true) | facet(:g)) "one scale per panel"
    @refuses y(:y, free = "yes") "true or false"
end

@testset "Julia's precedence gives R's tree, though the table differs" begin
    # `|` sits in Julia's *addition* tier, not below it as in R. Left
    # associativity makes the sentence group as written anyway, and `/` binds
    # tighter than `+` in both languages, which is what `y(:b) / facet(:g)`
    # depends on. Asserted on the parse, not on a rendered picture.
    @test Meta.parse("a + b + c | d") == Meta.parse("(a + b + c) | d")
    @test Meta.parse("a | b / c") == Meta.parse("a | (b / c)")
    @test Meta.parse("a * b + c") == Meta.parse("(a * b) + c")
    @test Meta.parse("a + b / c") == Meta.parse("a + (b / c)")
    # The one divergence from R, recorded so a future Julia release changing it
    # would fail here rather than quietly in the manual.
    @test Meta.parse("a | b + c") == Meta.parse("(a | b) + c")

    # And the shape that depends on `/` binding tighter than `+` really works.
    crossed = data(df) + point + x(:x) + y(:y) | facet(:group) / facet(:group)
    @test crossed.spec["facet"] == Dict("col" => "group", "row" => "group")
end

@testset "a symbol is a column, a string is a value" begin
    @refuses x("gdp") "x(:gdp)"
    @refuses color("red") "style(color = \"red\")"
    @refuses color([1, 2, 3]) "values"
    @refuses x(42) "takes a column"
    @refuses style(color = :group) "that is a channel: `color(:group)`"
    @refuses style(nonsense = 1) "is not a setting"
    @refuses style() "sets nothing"
    # One spelling of English, and the refusal has to say which. A reader
    # arriving from ggplot2 types `colour` because there it works.
    @refuses style(colour = "red") "gog spells it `color`"
    @refuses style(colour = "red") "ggplot2"
    @refuses style(border_colour = "red") "gog spells it `border_color`"
    @refuses style(centre = true) "gog spells it `center`"
    @refuses colour(:species) "gog spells it `color(:name)`"
    # A name Julia cannot write as a bare symbol still has a spelling.
    @test x(Symbol("life exp")).fields[:field] == "life exp"
    # The viewing angles are numbers and a label is one string — checked at
    # the line the caller wrote, in every binding.
    @refuses space(turn = "left") "number of degrees"
    @refuses polar(start = "top") "number of degrees"
    @refuses x_label(42) "needs a string"
    @refuses title(42) "needs a string"
end

# An elevation has ends and a bearing does not, and the pair is the test. The drag
# has clamped tilt to plus or minus 90 since 2026-08-06, so a reader turning the
# cube could not reach a turned-over view while a reader *writing* one could:
# `space(tilt = -400)` drew upside-down nonsense without a word. `turn` must stay
# silent, because a bearing genuinely wraps -- refusing both alike would teach a
# cap the grammar does not have.
@testset "tilt has ends, turn wraps, and equal bearings draw alike" begin
    cube = Dict("x" => [1.0, 2.0, 3.0], "y" => [2.0, 1.0, 3.0], "z" => [3.0, 2.0, 1.0])
    turned(; kw...) = data(cube) + point + x(:x) + y(:y) + z(:z) + space(; kw...)

    for tilt in (95, 180, -400)
        @refuses render_svg(turned(tilt = tilt)) "-90 to 90"
        # The refusal must offer the bearing, or it reads as a cap on both angles.
        @refuses render_svg(turned(tilt = tilt)) "space(turn = )"
    end
    for tilt in (90, -90, 0, 25)
        @test startswith(render_svg(turned(tilt = tilt)), "<svg")
    end
    # Equal bearings draw the same bytes, not merely a similar picture.
    # `turn = -360` used to lose two of eighteen tick labels, every mark in place.
    canonical = render_svg(turned(turn = 30))
    for turn in (390, 750, -330, -690)
        @test render_svg(turned(turn = turn)) == canonical
    end
end

# A fit needs rows, and it needs them in the cell the fit runs in. The engine had
# the minimum already -- below three rows the transform returns the frame unchanged
# -- but no gate, so the raw rows reached the page *as* the fitted curve. The split
# is the half that hid: six rows pass any whole-frame count while all three of
# their groups fail.
@testset "smooth needs three rows in every cell it fits" begin
    # Folded rather than splatted: `+ rest...` with nothing to add reaches `+` with
    # an empty tuple, which the binding refuses on its own terms and rightly so.
    function fit(d, rest...)
        p = data(d) + line * smooth + x(:x) + y(:y)
        for atom in rest
            p = p + atom
        end
        render_svg(p)
    end

    for (n, rows) in ((1, [1.0]), (2, [1.0, 2.0]))
        @refuses fit(Dict("x" => rows, "y" => rows)) "at least 3"
        @refuses fit(Dict("x" => rows, "y" => rows)) "has $n."
    end
    @test startswith(fit(Dict("x" => [1.0, 2.0, 3.0], "y" => [1.0, 2.0, 3.0])), "<svg")

    split = Dict("g" => ["a", "a", "b", "b", "c", "c"],
                 "x" => [1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
                 "y" => [1.0, 2.0, 2.0, 1.0, 1.0, 3.0])
    @refuses fit(split, group(:g)) "at least 3"
    @refuses fit(split, group(:g)) "Drop the split"
    @refuses fit(split, group(:g)) "`g`"
end

# Over two values of `x` a curve was two flat lines and a jump. It is refused with the
# line that does fit them, and the refusal reads the rows a `limits` keeps.
@testset "a curve needs three values of x, and the line it offers draws" begin
    twos = (x = repeat([2002, 2007], inner = 4), y = [1, 3, 2, 4, 3, 5, 4, 6])
    years = (x = repeat(1:12, inner = 4), y = repeat(1:12, inner = 4) .+ repeat([0, 2, 1, 3], 12))
    draw(d, block; xs = x(:x)) = render_svg(data(d) + block + xs + y(:y))

    @refuses draw(twos, line * smooth) "needs three different ones"
    @refuses draw(twos, ribbon * smooth_band) "Write `straight_band` in place of `smooth_band`"
    @refuses draw(years, line * smooth, xs = x(:x, limits = (0, 2.5))) "Inside the limits, the rows have two values of `x`."
    @refuses draw(years, line * smooth(span = 0.1)) "Give a span of at least 0.19"
    for block in (line * straight, ribbon * straight_band)
        @test startswith(draw(twos, block), "<svg")
    end
    @test startswith(draw(years, line * smooth(span = 0.19)), "<svg")
end

@testset "arguments are R's, because Julia has real keywords" begin
    @test x(:x, scale = "log").fields[:scale] == "log"
    @test x(:x, scale = "log", base = 2).fields[:base] == 2.0
    @test bin(30).fields[:bins] == 30
    @test bin(bins = 30).fields[:bins] == 30
    @test bin(width = 5).fields[:width] == 5.0
    @test space(45, 20).fields[:tilt] == 20.0
    @test polar(90).fields[:start] == 90.0
    @test box("range").fields[:box]["whiskers"] == "range"
    # The whisker rule is one of two words, and the refusal naming them went
    # untested in all four suites until 0.0.4 -- which is how R's copy of this
    # message shipped for several releases writing `--` where the other three
    # wrote a dash. A message nothing triggers is a message nothing checks.
    @refuses box("middle") "is either"
    # `GOG_STRICT=0` does not reach a refusal raised while the atom is built, and
    # the manual says so, so the claim is pinned rather than left to reasoning.
    # The switch trades a refusal for a picture; there is no picture on offer when
    # the atom was never built, and downgrading could only invent a value gog was
    # not given. What would break this is moving such a check into the engine,
    # where the switch does reach it, which is the refactor the ruling declines.
    let before = get(ENV, "GOG_STRICT", nothing)
        ENV["GOG_STRICT"] = "0"
        try
            @refuses box("middle") "gog:"
            @refuses deviation(-1) "gog:"
        finally
            before === nothing ? delete!(ENV, "GOG_STRICT") :
                                 (ENV["GOG_STRICT"] = before)
        end
    end
    @refuses bin(bins = 10, width = 5) "either `bins` or `width`"
    @refuses x(:x, scale = "logarithmic") "is not a scale"
    @refuses x(:x, scale = "log", base = 0.5) "greater than 1"
    @refuses mean() "takes no parameters"
end

# `category` is the third scale chosen from the column's *type*, and since
# 2026-07-28 the third that may be said out loud for nothing — the allowance
# `linear` has on a number and `time` has on a date (spec §10). It may not
# contradict the column, though: a scale says how a measured column is placed,
# and whether an axis measures at all is the column's type (§18).
@testset "`category` may be said on a text column, and refused on a number" begin
    t = Dict("place" => ["a", "b", "c"], "life" => [4.0, 5.0, 6.0],
             "gdp" => [1.0, 2.0, 3.0])
    plain = render_svg(data(t) + bar * mean + x(:place) + y(:life))
    said = render_svg(data(t) + bar * mean + x(:place, scale = "category") + y(:life))
    @test said == plain

    @refuses render_svg(data(t) + point + x(:gdp, scale = "category") + y(:life)) "Store `gdp` as a categorical column"
end

@testset "`text * repel` separates a label crowd and keeps every label" begin
    # The fourth offset, and the one that moves ink (spec §5). `dodge`, `stack`
    # and `jitter` resolve marks that share a *position*; a label is as wide as
    # the word it draws, so two labels overlap where their points never did.
    crowd = Dict("px" => fill(5.0, 6), "py" => fill(5.0, 6),
                 "who" => ["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot"])
    label_at(svg) = [(parse(Float64, m[1]), parse(Float64, m[2])) for m in
        eachmatch(r"<text x=\"([0-9.-]+)\" y=\"([0-9.-]+)\" fill=\"[^\"]*\" fill-opacity=", svg)]

    plain = label_at(render_svg(data(crowd) + text + x(:px) + y(:py) + label(:who)))
    @test length(unique(plain)) == 1

    spec = data(crowd) + text * repel + x(:px) + y(:py) + label(:who)
    svg = render_svg(spec)
    moved = label_at(svg)
    # Nothing is dropped, however impossible the packing (spec §12).
    @test length(moved) == 6
    # `Base.max`, because this file imports the grammar's `max` at the top — the
    # collision the R and Julia chapters both document, met by its own test suite.
    for i in 1:6, j in (i + 1):6
        @test Base.max(abs(moved[i][1] - moved[j][1]), abs(moved[i][2] - moved[j][2])) > 7
    end
    # One specification is one picture, however the placement anneals.
    @test svg == render_svg(spec)
    # A label pushed clear of its dot keeps a line back to it. Six names ring
    # their shared point at resting distance, so none travels; it takes a deeper
    # crowd, whose outer ranks are held off by the inner ones, to earn the
    # connector.
    deep = Dict("px" => fill(5.0, 14), "py" => fill(5.0, 14),
                "who" => ["crew $(c)" for c in 'A':'N'])
    deep_svg = render_svg(data(deep) + text * repel + x(:px) + y(:py) + label(:who))
    @test occursin("stroke-width=\"0.7\"", deep_svg)
    # It is `text`-only, and each refusal names the offset that fits.
    @refuses render_svg(data(crowd) + point * repel + x(:px) + y(:py)) "jitter"
    @refuses render_svg(data(crowd) + bar * repel + x(:who) + y(:py)) "dodge"
end

@testset "bounds names columns everywhere, and `end` needs Julia's escape" begin
    atom = bounds(:lo, :hi)
    @test atom.fields[:lower] == "lo"
    @test atom.fields[:upper] == "hi"
    # `end` is reserved syntax, so the domain's far edge takes `var"end"`.
    pair = bounds(start = :a, var"end" = :b)
    @test pair.fields[:start] == "a"
    @test pair.fields[:end] == "b"
    @refuses bounds() "needs column names"
    # The first pair by position, the second by name, in all four bindings.
    @refuses bounds(:lo, :hi, :a, :b) "start = :a, var\"end\" = :b"
end

# `style(gap = )` is the share of a bar's or a box's own place left empty: a
# dodged bar's place is its share of the group, so at 0 they fill it and touch.
# `theme(gap = )` is a page's, in pixels, and one plot refuses it.
@testset "a gap is the air beside a bar, and the space between a page's plots" begin
    d = (g = ["A", "A", "B", "B"], c = ["p", "q", "p", "q"], v = [1.0, 2.0, 3.0, 4.0])
    widths(svg) = [parse(Float64, match(r" width=\"([0-9.]+)\"", l)[1])
                   for l in split(svg, "\n") if occursin("<rect x=", l) && occursin("fill-opacity", l)]
    dodged = widths(render_svg(data(d) + bar * dodge + x(:g) + y(:v) + color(:c)))[1]
    touching = widths(render_svg(data(d) + bar * dodge + x(:g) + y(:v) + color(:c) +
                                 style(gap = 0)))[1]
    @test abs(touching - dodged / 0.8) < 0.02
    @refuses render_svg(data(d) + bar + x(:g) + y(:v) + style(gap = 1)) "outside 0 to 1"
    @refuses render_svg(data(d) + interval * range + x(:g) + y(:v) + style(gap = 0.2)) "takes no width from its slot"
    p = data(d) + point + x(:g) + y(:v)
    # The second plot starts 4px after the first ends. Not at a fixed place: the
    # page sizes its cells so the panels match, so the first, which draws the
    # shared y axis, is the wider of the two.
    cells = collect(eachmatch(r"<svg x=\"([\d.]+)\" y=\"[\d.]+\" xmlns=\"[^\"]+\" width=\"([\d.]+)\"",
                              render_svg((p | p) + theme(gap = 4))))
    @test length(cells) == 2
    @test abs(parse(Float64, cells[2][1]) - parse(Float64, cells[1][1]) -
              parse(Float64, cells[1][2]) - 4) < 0.01
    @refuses render_svg(p + theme(gap = 4)) "the space between the plots of an arrangement"
end

@testset "the table, and the name Julia cannot read off a variable" begin
    p = data(df) + point + x(:x) + y(:y)
    @test p.spec["data"] == "data"
    @test collect(keys(p.frames)) == ["data"]

    notes = Dict("at" => [2.0], "value" => [3.0])
    two = data(df) + point + x(:x) + y(:y) + data(notes) + text + x(:at) + y(:value)
    @test Set(keys(two.frames)) == Set(["data", "data2"])
    spec, _ = GrammarOfGraphics.wire(two)
    @test spec["layers"][2]["data"] == "data2"

    # The same table twice is a restatement, not a clash, and it reaches the
    # engine once: R's binding sent the whole table once per repeat.
    again = data(df) + point + x(:x) + y(:y) + data(df) + line
    @test collect(keys(again.frames)) == ["data"]
    forecast = Dict("month" => [3.0, 4.0], "sales" => [13.0, 15.0])
    twice = data(df) + point + x(:x) + y(:y) +
        data(forecast, name = "forecast") + point + x(:month) + y(:sales) +
        data(forecast, name = "forecast") + line
    request = GrammarOfGraphics.wire_payload(twice)
    @test Base.count("\"forecast\":", request) == 1

    named = data(df, name = "series") + point + x(:x) + y(:y)
    @test named.spec["data"] == "series"
end

@testset "a plot starts with its table" begin
    # Atoms with no table make a block, which draws nothing until it joins a plot.
    @refuses render_svg(point + x(:x)) "this is a block"
    @refuses data(point) "not an atom"
    # A one-column named tuple without its comma reaches `data()` as a named
    # argument; the message gives the comma rather than Julia's `MethodError`.
    @refuses data((life = [67.0])) "data((life = [67.0],))"
    @refuses data((life = [67.0]), name = "life_mean") "needs a comma"
    @refuses data(name = "notes") "needs a table"
    @refuses data(df) + point + x(:x) + y(:y) + facet(:group) "joins with `|`"
    @refuses data(df) + style(color = "tomato") "has no mark to style"
end

# ---------------------------------------------------------------------------
# A geographic table: GeoJSON, as `JSON.parsefile` or `JSON3.read` returns it
#
# `data()` turns it into one row for each position (`lon`, `lat`, `piece`,
# `altitude` and `id` when present, then the properties). The three files in
# py-pkg/gog/tests/geo are read by all four suites, and each compares the table
# its binding sends to the engine with the `.wire.json` written by hand beside
# it, so four implementations are held to one table.
#
# JSON is an `[extras]`, as CategoricalArrays is: under `Pkg.test()` the files
# are read with `JSON.parsefile`. A direct run of this file, which is how CI runs
# it, has no JSON package, so the files are read with the small reader below. It
# gives the values `JSON.parsefile` gives (a `Dict` with string keys, a
# `Vector{Any}`, `nothing` for `null`), so the comparison runs either way.
# ---------------------------------------------------------------------------

const HAVE_JSON = try
    @eval using JSON
    true
catch
    false
end

# Enough JSON to read the fixtures and a request: objects, arrays, strings with
# simple escapes, numbers, `true`, `false` and `null`.
function read_fixture_json(s::AbstractString)
    at = Ref(1)
    blank!() = while at[] <= ncodeunits(s) && s[at[]] in (' ', '\n', '\r', '\t')
        at[] += 1
    end
    function value()
        blank!()
        c = s[at[]]
        if c == '{'
            at[] += 1
            out = Dict{String,Any}()
            blank!()
            s[at[]] == '}' && (at[] += 1; return out)
            while true
                blank!()
                key = value()
                blank!()
                s[at[]] == ':' || error("JSON: expected `:` at $(at[])")
                at[] += 1
                out[key] = value()
                blank!()
                c = s[at[]]
                at[] += 1
                c == '}' && return out
                c == ',' || error("JSON: expected `,` at $(at[])")
            end
        elseif c == '['
            at[] += 1
            out = Any[]
            blank!()
            s[at[]] == ']' && (at[] += 1; return out)
            while true
                push!(out, value())
                blank!()
                c = s[at[]]
                at[] += 1
                c == ']' && return out
                c == ',' || error("JSON: expected `,` at $(at[])")
            end
        elseif c == '"'
            buf = IOBuffer()
            j = at[] + 1
            while s[j] != '"'
                if s[j] == '\\'
                    j += 1
                    print(buf, s[j] == 'n' ? '\n' : s[j] == 't' ? '\t' : s[j])
                else
                    print(buf, s[j])
                end
                j = nextind(s, j)
            end
            at[] = j + 1
            return String(take!(buf))
        end
        for (word, meant) in (("null", nothing), ("true", true), ("false", false))
            if startswith(SubString(s, at[]), word)
                at[] += length(word)
                return meant
            end
        end
        m = match(r"-?[0-9]+(\.[0-9]+)?([eE][-+]?[0-9]+)?", s, at[])
        (m === nothing || m.offset != at[]) && error("JSON: no value at $(at[])")
        at[] += length(m.match)
        m.captures[1] === nothing && m.captures[2] === nothing ?
            parse(Int, m.match) : parse(Float64, m.match)
    end
    value()
end

read_geo_json(text::AbstractString) = HAVE_JSON ? JSON.parse(text) : read_fixture_json(text)
read_geo_file(file::AbstractString) = read_geo_json(read(file, String))

@testset "a large table crosses with only the columns the plot reads" begin
    # At a million rows, most of a render was spent writing columns the plot
    # never reads. From 50,000 values the binding asks the engine which columns
    # its plots read (`gog-cli --columns`) and writes only those. A smaller
    # request is sent whole, a table holding none of the named columns is sent
    # whole (so a misspelled name is reported as before), and an engine with no
    # answer gets every column.
    G = GrammarOfGraphics
    rows = 20_000   # 4 columns, 80,000 values
    wide = (a = Float64[i % 97 for i in 1:rows], b = Float64[i % 89 for i in 1:rows],
            unused = Float64.(1:rows), note = fill("p", rows))
    tall = data(wide, name = "wide") + point + x(:a) + y(:b)
    sent(p, table) = read_geo_json(G.wire_payload(p))["data"][table]
    got = sent(tall, "wide")
    @test sort(collect(keys(got["floats"]))) == ["a", "b"]
    @test isempty(get(got, "strings", Dict()))
    spec, _ = G.wire(tall)
    whole = G.to_json(Dict{String,Any}("spec" => spec, "data" => Dict{String,Any}("wide" => to_wire(wide, "wide"))))
    drawn = IOBuffer()
    run(pipeline(Cmd([find_gog_cli()]); stdin = IOBuffer(whole), stdout = drawn))
    @test String(take!(drawn)) == render_svg(tall)
    short = Base.map(column -> column[1:100], wide)
    got = sent(data(short, name = "short") + point + x(:a) + y(:b), "short")
    @test sort(collect(keys(got["floats"]))) == ["a", "b", "unused"]
    @test collect(keys(got["strings"])) == ["note"]
    got = sent(data(wide, name = "wide") + point + x(:aa) + y(:bb), "wide")
    @test sort(collect(keys(got["floats"]))) == ["a", "b", "unused"]
    @test G.columns_read(Dict{String,Any}("layers" => 3)) === nothing
    @test G.read_names("[\"a\\\"b\", \"\\u00e9\\ud83d\\ude00\"]") == ["a\"b", "é😀"]
    @test G.read_names("<svg") === nothing && G.read_names("[\"a\",]") === nothing
end

# The same object with symbol keys, as `JSON3.read` gives it.
symbol_keys(v::AbstractDict) = Dict{Symbol,Any}(Symbol(k) => symbol_keys(e) for (k, e) in v)
symbol_keys(v::AbstractVector) = Any[symbol_keys(e) for e in v]
symbol_keys(v) = v

# The table a plot sends to the engine, read back from the request itself.
sent_table(p, name) = read_geo_json(GrammarOfGraphics.wire_payload(p))["data"][name]

# The line of code a refusal gives, between the last pair of backticks.
direction(message) = Base.strip(split(message, '`')[end - 1])

@testset "a GeoJSON object becomes the table of its positions" begin
    HAVE_JSON || @info "SKIP: JSON.parsefile needs JSON (an [extras]); the geographic " *
                       "files are read with the suite's own reader"
    geo_dir = joinpath(@__DIR__, "..", "..", "..", "py-pkg", "gog", "tests", "geo")
    same(a, b) = a === nothing ? b === nothing : b !== nothing && a == b
    if isdir(geo_dir)
        for f in ("regions", "routes", "places"), keys_as in (:strings, :symbols)
            geo = read_geo_file(joinpath(geo_dir, f * ".geojson"))
            keys_as === :symbols && (geo = symbol_keys(geo))
            sent = sent_table(data(geo; name = "t") + point + x(:lon) + y(:lat), "t")
            want = read_geo_file(joinpath(geo_dir, f * ".wire.json"))
            for part in ("floats", "strings")
                @test Set(keys(sent[part])) == Set(keys(want[part]))
                for (column, values) in want[part]
                    got = get(sent[part], column, Any[])
                    @test length(got) == length(values) && all(same.(got, values))
                end
            end
            @test isempty(sent["levels"]) && isempty(sent["dates"])
        end
        regions = read_geo_file(joinpath(geo_dir, "regions.geojson"))
        @test occursin("<svg", render_svg(data(regions) + zone + x(:lon) + y(:lat) +
                                          group(:name) + map()))
        # Kept as given, so the same object bound twice is one table.
        @test data(regions).frames["data"] === regions
        twice = data(regions) + zone + x(:lon) + y(:lat) + group(:name) +
            data(regions) + point + x(:lon) + y(:lat) + map()
        @test length(twice.frames) == 1
        @test Base.count("\"lon\":", GrammarOfGraphics.wire_payload(twice)) == 1
    else
        @info "SKIP: the shared geographic files are not beside this copy of the package"
    end

    bare = Dict("type" => "Point", "coordinates" => [1, 2])
    @test keys(GrammarOfGraphics.geo_table(bare, nothing)) == (:lon, :lat, :piece)
    wire = to_wire(bare, "p")
    @test wire["floats"] == Dict("lon" => [1.0], "lat" => [2.0])
    @test wire["strings"] == Dict("piece" => ["p1"])
    # A table of columns with one called `type` is still a table.
    columns = Dict("type" => ["Point", "LineString"], "n" => [1.0, 2.0])
    @test data(columns).frames["data"] === columns
    @test to_wire(columns, "t")["strings"]["type"] == ["Point", "LineString"]
    @test occursin("<svg", render_svg(data(columns) + point + x(:n) + y(:type)))

    # Each point of a MultiPoint is a piece, numbered to the width of the last.
    ten = Dict("type" => "MultiPoint", "coordinates" => [[i, i] for i in 1:10])
    @test to_wire(ten, "t")["strings"]["piece"] == ["p" * lpad(string(i), 2, '0') for i in 1:10]
    # `id` and `altitude` are names gog makes only when the object has them, so
    # a property may have either name until then.
    square = Dict{String,Any}("type" => "Polygon",
                              "coordinates" => Any[Any[[0, 0], [4, 0], [4, 4], [0, 0]]])
    feature(g, properties = Dict{String,Any}("name" => "a")) =
        Dict{String,Any}("type" => "Feature", "properties" => properties, "geometry" => g)
    collection(features...) =
        Dict{String,Any}("type" => "FeatureCollection", "features" => Any[features...])
    own = to_wire(collection(feature(square, Dict{String,Any}("id" => "a", "altitude" => 2))), "t")
    @test own["strings"]["id"] == fill("a", 4) && own["floats"]["altitude"] == fill(2.0, 4)
    # A coordinate system in degrees is read; any other is refused.
    crs(name) = Dict("type" => "name", "properties" => Dict("name" => name))
    degrees = collection(feature(square))
    degrees["crs"] = crs("urn:ogc:def:crs:OGC:1.3:CRS84")
    @test to_wire(degrees, "t")["floats"]["lon"] == [0.0, 4.0, 4.0, 0.0]
end

@testset "a GeoJSON object is refused with the line to write" begin
    square = Dict{String,Any}("type" => "Polygon",
                              "coordinates" => Any[Any[[0, 0], [4, 0], [4, 4], [0, 0]]])
    road = Dict{String,Any}("type" => "LineString", "coordinates" => Any[[0, 0], [1, 1]])
    feature(g, properties = Dict{String,Any}("name" => "a")) =
        Dict{String,Any}("type" => "Feature", "properties" => properties, "geometry" => g)
    collection(features...) =
        Dict{String,Any}("type" => "FeatureCollection", "features" => Any[features...])
    message(f) = try
        f()
        ""
    catch err
        err isa GogError ? err.msg : rethrow()
    end
    # A direction is a line of Julia that runs: it is run on a copy, held where
    # the message's name for it points, and the result draws.
    followed(object, name, line) = begin
        sandbox = Module()
        Core.eval(sandbox, :($(Symbol(name)) = $(deepcopy(object))))
        Core.eval(sandbox, Meta.parse(line))
        # Read back by `eval` too: a binding it made is newer than this code.
        Core.eval(sandbox, Symbol(name))
    end

    shapes = collection(feature(square), feature(road))
    @refuses data(shapes; name = "shapes") "`data(shapes)` holds 1 region (Polygon or " *
        "MultiPolygon) and 1 line (LineString or MultiLineString), and one table holds one kind"
    split_line = direction(message(() -> data(shapes; name = "shapes")))
    @test split_line == "filter!(f -> f[\"geometry\"][\"type\"] in (\"Polygon\", " *
                        "\"MultiPolygon\"), shapes[\"features\"])"
    @test data(followed(shapes, "shapes", split_line)) isa Plot
    # Unnamed, the object is `x`; with symbol keys, the line spells symbols.
    @refuses data(symbol_keys(shapes)) "`data(x)` holds 1 region"
    symbol_line = direction(message(() -> data(symbol_keys(shapes))))
    @test occursin("f[:geometry][:type]", symbol_line) && occursin("x[:features]", symbol_line)
    @test data(followed(symbol_keys(shapes), "x", symbol_line)) isa Plot
    places = collection(feature(square), feature(road),
                        feature(Dict("type" => "Point", "coordinates" => [0, 0])),
                        feature(Dict("type" => "Point", "coordinates" => [1, 1])))
    @refuses data(places) "1 region (Polygon or MultiPolygon) and 1 line (LineString or " *
        "MultiLineString) and 2 places (Point or MultiPoint)"

    holes = collection(feature(square), feature(nothing))
    @refuses data(holes; name = "holes") "feature 2 of `data(holes)` has no geometry, so " *
        "its properties would have no row"
    @test data(followed(holes, "holes", direction(message(() -> data(holes; name = "holes"))))) isa Plot
    @refuses data(collection(feature(nothing), feature(nothing), feature(square))) "2 features " *
        "of `data(x)` have no geometry (the first is feature 1)"
    hollow = collection(feature(square), feature(Dict("type" => "Polygon", "coordinates" => [])))
    @test data(followed(hollow, "x", direction(message(() -> data(hollow))))) isa Plot

    clash = collection(feature(square, Dict{String,Any}("piece" => "x")))
    @refuses data(clash; name = "clash") "`data(clash)` has a property named `piece`, and " *
        "the table gog makes from it has a column `piece` of its own (one label for each " *
        "ring, line or place)"
    renamed = followed(clash, "clash", direction(message(() -> data(clash; name = "clash"))))
    @test to_wire(renamed, "t")["strings"]["piece_name"] == fill("x", 4)
    with_id = collection(feature(square, Dict{String,Any}("id" => "x")))
    with_id["features"][1]["id"] = "A"
    @refuses data(with_id) "has a property named `id`"

    @refuses data(collection(feature(square, Dict{String,Any}("tags" => [1, 2]))); name = "listy") "property `tags` of `data(listy)` holds a list in feature 1, not one value"
    @refuses data(collection(feature(square, Dict{String,Any}("code" => 1)),
                             feature(square, Dict{String,Any}("code" => "1A")))) "property " *
        "`code` of `data(x)` holds numbers in some features and text in others (features 1 and 2)"
    @refuses data(Dict("type" => "Point", "coordinates" => [1])) "has a position that is " *
        "not two or three numbers"
    @refuses data(Dict("type" => "Polygon", "coordinates" => [[]])) "has a ring or a line " *
        "with no positions"
    @refuses data(Dict("type" => "FeatureCollection")) "has `type` FeatureCollection but no " *
        "list of `features`"
    @refuses data(collection(square)) "item 1 of the features of `data(x)` is not a Feature"
    mercator = collection(feature(square))
    mercator["crs"] = Dict("type" => "name",
                           "properties" => Dict("name" => "urn:ogc:def:crs:EPSG::3857"))
    @refuses data(mercator) "names its coordinate system as `urn:ogc:def:crs:EPSG::3857`, " *
        "not longitude and latitude in degrees"
    mixed = Dict("type" => "GeometryCollection",
                 "geometries" => [Dict("type" => "Point", "coordinates" => [0, 0])])
    @refuses data(mixed; name = "mixed") "feature 1 of `data(mixed)` is a GeometryCollection. " *
        "gog reads Point, LineString and Polygon and their Multi forms, one kind for each " *
        "feature, so split it into features of one kind first."
    @refuses data("counties.shp") "`data(\"counties.shp\")` is the name of a file, and " *
        "`data()` takes a table already in your session"
    @refuses data("counties.shp") "ogr2ogr -f GeoJSON counties.geojson counties.shp"
    @refuses data("x.geojson") "Read the file first, as in `data(JSON.parsefile(\"x.geojson\"))`"

    # A type is read in RFC 7946's own case, so "polygon" is refused, never read
    # as a region that adds no rows.
    @refuses data(collection(feature(Dict("type" => "polygon",
                                          "coordinates" => square["coordinates"])))) "feature " *
        "1 of `data(x)` is a polygon, which is not one of the six geometry types gog reads: " *
        "`Point`, `MultiPoint`, `LineString`, `MultiLineString`, `Polygon` and `MultiPolygon`."
    # A geometry with no positions anywhere is refused, never left out.
    @refuses data(collection(feature(square),
                             feature(Dict("type" => "MultiPolygon", "coordinates" => [[]])))) "feature " *
        "2 of `data(x)` has a geometry with no positions, so it is not GeoJSON gog can read"
    # One Feature has no features to filter: its own properties are renamed, and
    # with no geometry it has nothing to draw.
    @refuses data(feature(nothing); name = "one") "`data(one)` is a Feature with no geometry, " *
        "so there is nothing to draw."
    @refuses data(Dict("type" => "Polygon", "coordinates" => [])) "`data(x)` is a Polygon " *
        "with no positions, so there is nothing to draw."
    lone = feature(square, Dict{String,Any}("lat" => 1))
    @refuses data(lone; name = "lone") "has a column `lat` of its own"
    lone_line = direction(message(() -> data(lone; name = "lone")))
    @test lone_line == "lone[\"properties\"][\"lat_name\"] = pop!(lone[\"properties\"], \"lat\")"
    @test to_wire(followed(lone, "lone", lone_line), "t")["floats"]["lat_name"] == fill(1.0, 4)
end

@testset "a sentence reaches the engine and comes back an SVG" begin
    svg = render_svg(data(df) + point + x(:x) + y(:y) + color(:group))
    @test startswith(svg, "<svg xmlns=\"http://www.w3.org/2000/svg\"")
    @test occursin("<circle", svg)
end

# `play` is `facet` read in time — the same split, laid out in sequence rather
# than across the page. `speed` is a real keyword argument here, which is this
# binding's idiom for what R writes the same way and JavaScript puts in a
# trailing object.
@testset "play cuts one frame per value and names each" begin
    played = Dict("x" => [1, 2, 3, 10, 20, 30],
                  "y" => [1, 2, 3, 10, 20, 30],
                  "year" => [1957, 1957, 1957, 1962, 1962, 1962])
    frames(s) = length(collect(eachmatch(r"<animate attributeName=\"display\"", s)))

    svg = render_svg(data(played) + point + x(:x) + y(:y) + play(:year))
    # Two moments, once for the marks and once for the strip that names them.
    @test frames(svg) == 4
    @test occursin(">1957</text>", svg)
    @test occursin(">1962</text>", svg)
    @test !occursin(">1957.0<", svg)   # a year is named, not measured

    # The invariant the feature rests on: no play, no timing, no bytes.
    @test !occursin("<animate", render_svg(data(played) + point + x(:x) + y(:y)))

    fast = render_svg(data(played) + point + x(:x) + y(:y) + play(:year, speed = 2))
    @test frames(fast) == 4          # the pace changes, the frames do not
    @test occursin("dur=\"0.800s\"", fast)

    @refuses play(:year, speed = 0) "above zero"
end

# The same sequence written where SVG animation is not read. Checked as a file,
# because everything this adds happens after the SVG above: the header proves it
# is a GIF, the trailer proves it was finished rather than left half-written, and
# NETSCAPE2.0 is what makes it loop instead of freezing on the last moment.
@testset "save_gif writes a played plot where SVG motion is not read" begin
    played = Dict("x" => [1, 2, 3, 10, 20, 30],
                  "y" => [1, 2, 3, 10, 20, 30],
                  "year" => [1957, 1957, 1957, 1962, 1962, 1962])
    moving = data(played) + point + x(:x) + y(:y) + play(:year)

    mktempdir() do folder
        path = save_gif(moving, joinpath(folder, "wave.gif"))
        raw = read(path)
        @test raw[1:6] == Vector{UInt8}("GIF89a")
        @test raw[end] == 0x3b
        @test occursin("NETSCAPE2.0", String(copy(raw[1:200])))

        # A plot with no moments cannot become a sequence, and the refusal says
        # what to write instead rather than leaving a file nobody asked for.
        still = data(played) + point + x(:x) + y(:y)
        err = try
            save_gif(still, joinpath(folder, "still.gif"))
            nothing
        catch e
            sprint(showerror, e)
        end
        @test err !== nothing
        @test occursin("does not play", err)
        @test occursin("play(year)", err)
        # A sequence is made of frames, the word every other `play()` message uses.
        @test occursin("no frames to write", err) && !occursin("moments", err)

        # The name says what the file is, so a path that says otherwise is
        # refused rather than quietly corrected.
        wrong = try
            save_gif(moving, joinpath(folder, "wave.png"))
            nothing
        catch e
            sprint(showerror, e)
        end
        @test wrong !== nothing
        @test occursin("ends in `.gif`", wrong)
        # The correction keeps the directory that was asked for. R dropped it
        # here and the other three did not, so a reader was told to write into
        # the working directory while looking for the file somewhere else. The
        # refusal is worth nothing if the path it hands back is a different path.
        @test occursin(joinpath(folder, "wave.gif"), wrong)
    end
end

@testset "every mark the kernel has draws" begin
    sentences = [
        data(bars) + bar + x(:category) + y(:value),
        data(df) + line + x(:x) + y(:y),
        data(df) + path + x(:x) + y(:y),
        data(df) + area + x(:x) + y(:y),
        data(df) + box + x(:group) + y(:y),
        data(df) + box("range") + x(:group) + y(:y),
        data(df) + bar * count + x(:group),
        data(df) + point + x(:x) + y(:y) + title("A title") + x_label("An axis"),
        # `color` bound because a palette with nothing to color is now its own
        # refusal, and this list is asking whether a palette *draws*.
        data(df) + point + x(:x) + y(:y) + color(:group) + palette("okabe"),
        data(bars) + bar + x(:category) + y(:value) + polar(),
        data(df) + point + x(:x) + y(:y) + z(:y) + space(),
        data(df) + zone * bin + x(:x) + y(:y),
    ]
    for sentence in sentences
        @test startswith(render_svg(sentence), "<svg ")
    end
end

@testset "the wire carries what the engine needs" begin
    # A missing value is dropped and reported, never dropped in silence.
    @test startswith(render_svg(data(gaps) + point + x(:a) + y(:b)), "<svg ")

    # A mixed column is refused where the caller can still see which one.
    @refuses render_svg(data(Dict("a" => [1, "two", 3])) + point + x(:a) + y(:a)) "one type"
    # A mixed column the sentence never names changes nothing, small table or large.
    @test render_svg(data((a = [1.0, 2.0], b = [3.0, 4.0], m = Any[1.0, "two"]), name = "aside") +
                     point + x(:a) + y(:b)) ==
          render_svg(data((a = [1.0, 2.0], b = [3.0, 4.0]), name = "aside") + point + x(:a) + y(:b))

    # A declared category order survives the trip: a `CategoricalArray`'s levels,
    # tested further down where CategoricalArrays (an `[extras]`) is loaded. Julia
    # has no `ordered()` of its own (spec §9, 2026-10-20); JavaScript alone does.
    @test !isdefined(GrammarOfGraphics, :ordered) && !isdefined(GrammarOfGraphics, :Ordered)

    # Julia has both Date and DateTime, so the unit comes off the type.
    days = (when = [Date(2020, 1, 1), Date(2020, 2, 1), Date(2020, 3, 1)],
            value = [1.0, 2.0, 3.0])
    secs = (when = [DateTime(2020, 1, 1, 9, 30), DateTime(2020, 1, 1, 10, 45)],
            value = [1.0, 2.0])
    @test to_wire(days, "days")["dates"]["when"] == "day"
    @test to_wire(secs, "secs")["dates"]["when"] == "second"
    @test startswith(render_svg(data(days) + line + x(:when) + y(:value)), "<svg ")
end

@testset "theme() is the page, style() is the ink" begin
    theme_df = Dict("g" => ["Alpha", "Beta", "Gamma"], "v" => [3.0, 7.0, 5.0],
                    "side" => ["Left", "Right", "Left"])
    lines(atom) = Base.count("<line",
        render_svg(data(theme_df) + bar + x(:g) + y(:v) + atom))

    @test lines(theme(grid = "none")) < lines(style(opacity = 1))
    # The preset resolves in the engine, not here — four bindings expanding one
    # preset is four chances for them to disagree about what "minimal" means.
    @test lines(theme("minimal")) == lines(theme(grid = "none"))

    # A preset a caller cannot adjust sends them back to knobs.
    @test render_svg(data(theme_df) + bar + x(:g) + y(:v) + theme("minimal", ratio = 1)) !=
          render_svg(data(theme_df) + bar + x(:g) + y(:v) + theme("minimal"))

    @test occursin("rotate",
        render_svg(data(theme_df) + bar + x(:g) + y(:v) + theme(tick_angle = 45)))

    # One number, three sizes: the ticks take the number and the axis names and
    # the title are a fixed step above it, so a plot's text is one decision.
    font_sizes(svg) = sort(unique(parse.(Float64,
        [m.captures[1] for m in eachmatch(r"font-size=\"([0-9.]+)\"", svg)])), rev = true)
    typed(atoms...) = render_svg(foldl(+, atoms;
        init = data(theme_df) + bar + x(:g) + y(:v) + title("T")))

    @test font_sizes(typed()) == [16.0, 13.0, 11.0]
    @test font_sizes(typed(theme(font_size = 16))) == [23.0, 19.0, 16.0]
    # Asking for the size you already have must draw the plot you already had, or
    # the default is an approximation of the scale rather than a point on it.
    @test typed(theme(font_size = 11)) == typed()

    @refuses render_svg(data(theme_df) + bar + x(:g) + y(:v) + theme("dark")) "is not a theme"
    @refuses theme(grid = "diag") "is one of \"both\", \"x\", \"y\" or \"none\"."
    @refuses theme(ratio = -1) "positive number"
    @refuses theme(tick_angle = 120) "-90 and 90"
    @refuses theme() "sets nothing"
    @refuses theme(frame = "box") "is one of"
    # The mistake the pixel unit invites: reading the number as a multiplier.
    @refuses theme(font_size = 1.5) "not a"

    # The preset rule, faceted on purpose: it passed for the whole life of
    # `theme("bw")` while the preset left gray strips over its white panels,
    # because an unfaceted plot draws no strip to miss.
    bw_named = render_svg((data(theme_df) + bar + x(:g) + y(:v) + theme("bw")) | facet(:side))
    @test bw_named == render_svg((data(theme_df) + bar + x(:g) + y(:v) +
        theme(background = "white", frame = "full", strip = "white")) | facet(:side))
    @test !occursin("#e4e4ec", bw_named)

    # `theme("sketch")` draws the plot as if by hand, and is its three properties.
    sketch_named = render_svg((data(theme_df) + bar + x(:g) + y(:v) + theme("sketch")) | facet(:side))
    @test sketch_named == render_svg((data(theme_df) + bar + x(:g) + y(:v) +
        theme(sketch = true, grid = "none", background = "white")) | facet(:side))
    @test !occursin("<text", sketch_named) && occursin(" scale(", sketch_named)
    @test !occursin("<line ", sketch_named)
    sketch_bars = data(theme_df) + bar + x(:g) + y(:v)
    @test render_svg(sketch_bars + theme(sketch = false)) == render_svg(sketch_bars)
    @test occursin(">서울</text>", render_svg(sketch_bars + theme("sketch") + title("서울")))
    @test render_svg(sketch_bars + theme("sketch", font_size = 16)) == render_svg(sketch_bars + theme("sketch"))
    @test render_svg(sketch_bars + theme("sketch", font_size = 11)) != render_svg(sketch_bars + theme("sketch"))
    sketch_file = joinpath(mktempdir(), "sketch.json")
    save_json(data(theme_df) + bar + x(:g) + y(:v), sketch_file)
    @test !occursin("sketch", read(sketch_file, String))
    save_json(data(theme_df) + bar + x(:g) + y(:v) + theme(sketch = true), sketch_file)
    @test occursin(r"\"sketch\": ?true", read(sketch_file, String))
    @refuses theme(sketch = "yes") "true or false"
    @test occursin("#e4e4ec", render_svg((data(theme_df) + bar + x(:g) + y(:v)) | facet(:side)))
    @test occursin("seagreen",
        render_svg((data(theme_df) + bar + x(:g) + y(:v) + theme(strip = "seagreen")) | facet(:side)))
    @refuses render_svg((data(theme_df) + bar + x(:g) + y(:v) +
        theme(strip = "whte")) | facet(:side)) "is not a color"

    # The ink derives from the band, so `strip = "black"` is a whole instruction:
    # without it the near-black label would sit on the near-black band.
    @test occursin("fill=\"#ffffff\" text-anchor=\"middle\"",
        render_svg((data(theme_df) + bar + x(:g) + y(:v) + theme(strip = "black")) | facet(:side)))
    @test occursin("fill=\"#3c3c46\" text-anchor=\"middle\"",
        render_svg((data(theme_df) + bar + x(:g) + y(:v)) | facet(:side)))
    @test occursin("gold", render_svg((data(theme_df) + bar + x(:g) + y(:v) +
        theme(strip = "navy", strip_text = "gold")) | facet(:side)))
    @refuses render_svg((data(theme_df) + bar + x(:g) + y(:v) +
        theme(strip_text = "gld")) | facet(:side)) "is not a color"

    # A preset is only a bundle of properties a caller could set themselves.
    @test render_svg(data(theme_df) + bar + x(:g) + y(:v) + theme("bw")) ==
          render_svg(data(theme_df) + bar + x(:g) + y(:v) +
                     theme(background = "white", frame = "full"))
    # The furniture goes black and white; the data does not.
    @test occursin("#",
        render_svg(data(theme_df) + bar + x(:g) + y(:v) + color(:g) + theme("bw")))
end

@testset "the engine's refusals arrive with the engine's own words" begin
    # A legality refusal belongs to the engine's `legality`, not to this binding: every
    # binding must get the same one, which is what makes the rule the engine's.
    @refuses render_svg(data(df) + point + x(:x)) "gog:"
    @refuses render_svg(data(df) + point + x(:nope) + y(:y)) "nope"
end

@testset "limits state the domain when the data is not the authority" begin
    hrs = Dict("hour" => [1.0, 4, 7, 10, 13, 16, 19, 22],
               "n" => [2.0, 5, 9, 14, 20, 15, 8, 3])

    # The forcing case: a periodic axis cannot tell that a variable is periodic,
    # so the period is stated — and a stated end is flush, or the circle would
    # not close on it.
    @test occursin(">0</text>",
        render_svg(data(hrs) + line + x(:hour, limits = (0, 24)) + y(:n) + polar()))

    # Restricting is the instruction, so it draws and reports rather than
    # refusing — the one place this parts from `scale = "log"` at zero.
    @test occursin("<circle",
        render_svg(data(hrs) + point + x(:hour, limits = (0, 10)) + y(:n)))

    # A domain that keeps no row is the empty panel, and that is fatal.
    @refuses render_svg(data(hrs) + point + x(:hour, limits = (100, 200)) + y(:n)) "leaves no rows at all"

    # `limits` reaches every channel that measures, not only the axes (Law 1).
    @test render_svg(data(hrs) + point + x(:hour) + y(:n) + color(:n, limits = (0, 100))) !=
          render_svg(data(hrs) + point + x(:hour) + y(:n) + color(:n, limits = (0, 200)))

    # A category has no range to lie inside; the refusal points at `order`.
    @refuses render_svg(data(Dict("g" => ["a", "b"], "v" => [1.0, 2.0])) +
                        bar + x(:g, limits = (0, 5)) + y(:v)) "order(g)"

    # Caught in the binding, at the line that wrote it. `nothing` is Julia's
    # spelling of an end the data should decide, and `missing` is accepted too,
    # for the reader arriving from R's `NA`.
    @refuses x(:hour, limits = (20, 5)) "runs backwards"
    @refuses x(:hour, limits = (5,)) "needs two numbers"
    @test x(:hour, limits = (0, missing)).fields[:limits] == [0.0, nothing]

    # `shape` measures nothing, so a domain on it is refused, by the engine, in
    # the words all four bindings print.
    @refuses render_svg(data((g = ["a", "b"], v = [1.0, 2.0])) + point + x(:v) + y(:v) +
                        shape(:g, limits = (0, 1))) "`limits` on `shape(g)`"
    # Every channel takes all seven parameters and forwards them, so each lands on
    # the engine's refusal rather than on a `MethodError`.
    two = (g = ["a", "b"], v = [1.0, 2.0])
    @refuses render_svg(data(two) + point + x(:v) + y(:v) + color(:g, speed = 2)) "`speed` on `color(g)`"
    @refuses render_svg(data(two) + point + x(:v) + y(:v) + color(:v, tick_count = 5)) "`tick_count` on `color(v)`"
    @refuses render_svg(data(two) + point + x(:v) + y(:v) + shape(:g, scale = "log")) "`scale` on `shape(g)`"

    # A domain on a temporal axis is written in dates, and the binding converts
    # them the way it converts the column — otherwise the two disagree and every
    # row falls outside.
    days = [Date(2024, 3, 1) + Day(i) for i in 0:19]
    dts = Dict("day" => days, "orders" => Float64.(20:39))
    year = render_svg(data(dts) + line + y(:orders) +
                      x(:day, limits = (Date(2024, 1, 1), Date(2024, 12, 31))))
    @test occursin(">Jan 2024</text>", year)
    @test occursin(">Nov 2024</text>", year)

    # A width has no such conversion: a plain number does not say its unit, and
    # the wire is seconds, so `bin(width = 7)` on dates cut 7-second bins.
    @refuses render_svg(data(dts) + bar * bin(width = 7) + x(:day)) "does not say what unit"
    @test occursin("<rect", render_svg(data(dts) + bar * bin(6) + x(:day)))
end

@testset "the named ramps render as themselves, and limits center a diverging one" begin
    # The ruling: a diverging ramp has no midpoint parameter, because the middle
    # of a stated domain already is one. The data is one-sided (0..40), which is
    # what makes the two readings differ.
    signed = Dict("a" => [1.0, 2, 3, 4, 5], "b" => [1.0, 2, 3, 4, 5],
                  "d" => [0.0, 10, 20, 30, 40])
    fills(svg) = Set(m.captures[1] for m in eachmatch(r"<circle[^>]*fill=\"([^\"]*)\"", svg))

    for (name, dark) in [("magma", "#000004"), ("inferno", "#000004"),
                         ("plasma", "#0d0887"), ("cividis", "#00204d"),
                         ("gray", "#a9a9a9")]
        drawn = fills(render_svg(data(signed) + point + x(:a) + y(:b) +
                                 color(:d) + palette(name)))
        @test dark in drawn
        @test !("#8faed5" in drawn)   # never a silent fall back to the default
    end

    for name in ("blue_red", "brown_teal")
        drawn = fills(render_svg(data(signed) + point + x(:a) + y(:b) +
                                 color(:d, limits = (-40, 40)) + palette(name)))
        @test "#a9a9a9" in drawn      # zero sits on the neutral
        @test !("#004383" in drawn) && !("#6b3d10" in drawn)
    end

    # Unstated, the ramp fits the data instead, low end included.
    @test "#004383" in fills(render_svg(data(signed) + point + x(:a) + y(:b) +
                                        color(:d) + palette("blue_red")))

    # `gray` is in the vocabulary and `grey` is not — the American-English rule
    # enforced at the door rather than merely obeyed inside it.
    @refuses render_svg(data(signed) + point + x(:a) + y(:b) +
                        color(:d) + palette("grey")) "`gray`"

    # `soft` is the muted categorical set, and it reaches a *fill* — which is the
    # geometry it exists for, so testing it on a point would miss the point.
    cats = Dict("g" => ["a", "b", "a", "c"], "v" => [1.0, 2.0, 3.0, 4.0])
    bars = render_svg(data(cats) + bar * count + x(:g) + color(:g) + palette("soft"))
    @test occursin("#66c2a5", bars)
    @test !occursin("#4e79a7", bars)   # never a silent fall back to the default
end

# ---------------------------------------------------------------------------
# A color bound to a level by name, and a legend turned off (spec §10)
# ---------------------------------------------------------------------------

# The column meets its levels Asia, Europe, Africa; the names are written in
# another order, which is the reason to write them at all.
const lvl = Dict("a" => [1.0, 2, 3, 4, 5, 6], "b" => [3.0, 1, 4, 1, 5, 9],
                 "g" => ["Asia", "Europe", "Africa", "Asia", "Europe", "Africa"])

"""The last color written before a legend row's name is that row's swatch."""
function swatch(svg, level)
    before = svg[1:first(findfirst(">$(level)</text>", svg))]
    last(collect(eachmatch(r"fill=\"([^\"]+)\"", before))).captures[1]
end

@testset "palette(\"Asia\" => …) gives each level the color beside its name" begin
    named = palette("Africa" => "seagreen", "Europe" => "steelblue", "Asia" => "tomato")
    # One level → color object on the wire, in the order written.
    @test GrammarOfGraphics.to_json(named.fields[:value]) ==
          "{\"levels\":{\"Africa\":\"seagreen\",\"Europe\":\"steelblue\",\"Asia\":\"tomato\"}}"
    # A Dict and a vector of pairs read the same way, and a name may be a Symbol.
    @test occursin("\"Asia\":\"tomato\"",
                   GrammarOfGraphics.to_json(palette(Dict("Asia" => "tomato")).fields[:value]))
    @test occursin("\"Asia\":\"tomato\"",
                   GrammarOfGraphics.to_json(palette([:Asia => "tomato"]).fields[:value]))

    svg = render_svg(data(lvl) + point + x(:a) + y(:b) + color(:g) + named)
    for (level, want) in [("Asia", "tomato"), ("Europe", "steelblue"), ("Africa", "seagreen")]
        @test swatch(svg, level) == want
    end
    @test first(findfirst(">Asia</text>", svg)) < first(findfirst(">Africa</text>", svg))
end

@testset "a named palette refuses a name that is no level, and a level with no name" begin
    draw(pal, bind = color(:g)) = render_svg(data(lvl) + point + x(:a) + y(:b) + bind + pal)
    typo = palette("Africa" => "seagreen", "Europe" => "steelblue", "Asai" => "tomato")
    @refuses draw(typo) "names \"Asai\", and `g` has no category called that"
    @refuses draw(typo) "Did you mean \"Asia\"?"
    @refuses draw(typo) "\"Asia\", \"Europe\", and \"Africa\""
    @refuses draw(palette("Asia" => "tomato", "Europe" => "steelblue")) "leaves out \"Africa\""
    @refuses draw(palette("Asia" => "tomato"), color(:b)) "numbers have no levels to name"
    # A name given twice reaches the engine as two entries, and is refused there.
    @refuses draw(palette("Asia" => "tomato", "Europe" => "steelblue", "Africa" => "seagreen",
                          "Asia" => "red")) "names \"Asia\" twice"
    @refuses palette("Asia" => 3) "binds a color to each level"
end

# A column of true and false crosses as "true" and "false", and the palette names
# their colors by the two values as Julia writes them (ruled 2026-12-03).
@testset "palette(false => …, true => …) names the colors of a column of true and false" begin
    flag = (a = [1.0, 2, 3, 4], b = [3.0, 1, 4, 1], f = [true, false, false, true])
    pal = palette(false => "gray", true => "darkorange")
    @test GrammarOfGraphics.to_json(pal.fields[:value]) ==
          "{\"levels\":{\"false\":\"gray\",\"true\":\"darkorange\"}}"
    svg = render_svg(data(flag) + point + x(:a) + y(:b) + color(:f) + pal)
    @test swatch(svg, "true") == "darkorange"
    @test swatch(svg, "false") == "gray"
    @test render_svg(data(flag) + point + x(:a) + y(:b) + color(:f) +
                     palette("false" => "gray", "true" => "darkorange")) == svg
    @test occursin("\"true\":\"darkorange\"", GrammarOfGraphics.to_json(
        palette(Dict(false => "gray", true => "darkorange")).fields[:value]))
end

@testset "legend = false leaves the key out, keeps the mapping, and says nothing" begin
    keyed = render_svg(data(lvl) + point + x(:a) + y(:b) + color(:g))
    path, io = mktemp()
    off = redirect_stderr(io) do
        render_svg(data(lvl) + point + x(:a) + y(:b) + color(:g, legend = false))
    end
    close(io)
    @test read(path, String) == ""
    @test occursin(">Asia</text>", keyed) && !occursin(">Asia</text>", off)
    @test occursin("#4e79a7", off) && occursin("#f28e2b", off)
    for atom in (size(:a, legend = false), opacity(:a, legend = false), shape(:g, legend = false))
        @test !occursin("rx=\"4\"", render_svg(data(lvl) + point + x(:a) + y(:b) + atom))
    end
    @test !occursin("rx=\"4\"", render_svg(data(lvl) + bar * count + x(:g) +
                                           pattern(:g, legend = false)))
end

@testset "legend on a channel with no key is refused with direction" begin
    @refuses render_svg(data(lvl) + point + x(:a, legend = false) + y(:b)) "`x(a)` is given `legend` — `x` is read off its axis"
    @refuses render_svg(data(lvl) + line + x(:a) + y(:b) + group(:g, legend = false)) "`group` splits the rows without encoding anything"
    @refuses render_svg(data(lvl) + text + x(:a) + y(:b) + label(:g, legend = false)) "`label` is the text a `text` mark writes"
    @refuses color(:g, legend = "no") "true or false"
end

# The tick numbers an axis wrote, counted in its own group: `middle` under the
# panel for x, `end` beside it for y.
axis_numbers(svg, anchor) = Base.sum(
    (Base.count("<text", first(split(g, "</g>"))) for g in
     split(svg, "fill=\"#3c3c46\" text-anchor=\"$anchor\">")[2:end]); init = 0)

@testset "axis = false leaves out a position's numbers and name, and nothing else" begin
    drawn = render_svg(data(lvl) + point + x(:a) + y(:b))
    path, io = mktemp()
    no_x = redirect_stderr(io) do
        render_svg(data(lvl) + point + x(:a, axis = false) + y(:b))
    end
    close(io)
    @test read(path, String) == ""
    @test axis_numbers(drawn, "middle") > 0 && axis_numbers(no_x, "middle") == 0
    @test axis_numbers(no_x, "end") == axis_numbers(drawn, "end")
    @test !occursin(">A</text>", no_x) && occursin(">B</text>", no_x)
    neither = render_svg(data(lvl) + point + x(:a, axis = false) + y(:b, axis = false))
    @test axis_numbers(neither, "middle") + axis_numbers(neither, "end") == 0
end

@testset "axis off the three positions, or beside the axis's name, is refused" begin
    @refuses render_svg(data(lvl) + point + x(:a) + y(:b) + color(:g, axis = false)) "`color(g)` is given `axis`, and `color` draws no axis"
    @refuses render_svg(data(lvl) + point + x(:a, axis = false) + y(:b) + x_label("A")) "`x_label()` names the x axis, and `x(a)` with its `axis` set to false leaves that axis out"
    @refuses x(:a, axis = "no") "true or false"
end

# A plain zone takes its side on an axis from a category's slot. A number beside
# the category has no width, and it was dropped while each zone spanned the panel.
# Unevenly spaced: a grid's numbers own a slot too (ruled 2026-12-12).
@testset "a plain zone refuses the number it would have dropped" begin
    @refuses render_svg(data((a = [1.0, 2.3, 7.0], g = ["u", "v", "w"])) + zone + x(:a) + y(:g)) "`x(a)` is continuous, and on a `zone` a continuous column is a point"
end

@testset "style(angle = ) turns text, and only text" begin
    turned = render_svg(data(lvl) + text + x(:a) + y(:b) + label(:g) + style(angle = 90))
    @test occursin("rotate(-90.00", turned)
    @refuses render_svg(data(lvl) + point + x(:a) + y(:b) + style(angle = 90)) "`style(angle = )` is a `text` setting"
    @refuses style(angle = "up") "needs a single number"
end

@testset "a flow's count on x runs its stages top to bottom" begin
    fl = Dict("from" => ["a", "a", "b"], "to" => ["x", "y", "x"], "n" => [1.0, 2.0, 3.0])
    tick_y(svg, name) = parse(Float64, match(r" y=\"([0-9.]+)\"",
        first(filter(l -> occursin(">$name</text>", l), split(svg, "\n")))).captures[1])
    down = render_svg(data(fl) + x(:n) + ribbon * flow(:from, :to) + zone * flow(:from, :to))
    @test tick_y(down, "from") < tick_y(down, "to")
    @refuses render_svg(data(fl) + x(:n) + y(:n) + ribbon * flow(:from, :to)) "both `x(n)` and `y(n)` are bound"
end

# Sentences a flow drew wrong or answered wrongly, refused or reworded (2026-11-26).
@testset "a flow refuses a log amount and other stages, and order() points to the declaration" begin
    fl = Dict("from" => ["a", "a", "b", "c"], "to" => ["b", "c", "c", "a"],
              "kind" => ["p", "q", "p", "q"], "n" => [1.0, 2.0, 3.0, 4.0])
    @refuses render_svg(data(fl) + y(:n; scale = "log") + ribbon * flow(:from, :to)) "cannot read a running total"
    @refuses render_svg(data(fl) + y(:n) + ribbon * flow(:from, :to) + zone * flow(:from, :kind)) "share one computation"
    @refuses render_svg(data(fl) + y(:n) + ribbon * flow(:from, :to) + order(:kind)) "a flow has none"
end

# A flow's `y` names its weight, so a misspelled one is refused, as on `x`; and
# `count`, on a table with no such column, runs the flow from top to bottom on
# `x` (2026-11-26).
@testset "a flow refuses a misspelled weight, and x(count) runs one row per path top to bottom" begin
    fl = Dict("from" => ["a", "a", "b", "c"], "to" => ["b", "c", "c", "a"], "n" => [1.0, 2.0, 3.0, 4.0])
    @refuses render_svg(data(fl) + y(:nn) + ribbon * flow(:from, :to)) "`nn`"
    rows = Dict("from" => fl["from"], "to" => fl["to"])
    down = render_svg(data(rows) + x(:count) + ribbon * flow(:from, :to) + zone * flow(:from, :to))
    row_y(svg, name) = parse(Float64, match(r" y=\"([0-9.]+)\"",
        first(filter(l -> occursin(">$name</text>", l), split(svg, "\n")))).captures[1])
    @test row_y(down, "from") < row_y(down, "to")
    @test occursin(">Count</text>", down)
    @refuses render_svg(data(rows) + zone * flow(:from, :to) + text * flow(:from, :to) + label(:count)) "write `label(name)`, not `label(count)`"
    @refuses render_svg(data(rows) + ribbon * flow(:from, :to) + color(:count)) "names the number of rows on each path"
end

# A value the declared order leaves out keeps its slot after the listed ones.
# Julia cannot write that table: a `CategoricalArray` refuses a value its levels
# do not list. The case is JavaScript's, whose `ordered()` keeps the value, and
# its suite tests it.

# Two cells, each holding two rows that differ in `n` and in `who`.
sp = Dict("from" => ["a", "a", "b", "b"], "to" => ["x", "x", "y", "y"],
          "who" => ["p", "q", "p", "q"], "n" => [3.0, 2.0, 4.0, 1.0])

# A zone cell whose rows disagree is refused, with the number of rows it would
# hide.
@testset "a zone cell whose rows disagree is refused" begin
    @refuses render_svg(data(sp) + zone + x(:from) + y(:to) + color(:n)) "rows would be hidden"
end

# A band colored by a column that is not a stage is split by it, one part for
# each of its values.
@testset "a band colored by a column that is not a stage is split by it" begin
    split_svg = render_svg(data(sp) + y(:n) + ribbon * flow(:from, :to) + color(:who))
    @test Base.count(l -> startswith(strip(l), "<path d=\"M ") && occursin(" C ", l),
                     Base.split(split_svg, "\n")) == 4
end

# A brush on a flow's stage selects whole bands. Of the two paths, the one through
# `b` is pushed back, and so is the `b` slot, while the slots of the other stage
# stay at full strength. A flow's pass nests a clipped group per layer, so the
# dimmed group is read to its own closing tag. A brush on the weight would cut
# across the bands, so it is refused toward a stage.
@testset "a brush on a flow's stage selects whole bands and its own slots" begin
    function flow_dimmed(svg)
        rest = Base.split(svg, "<g opacity=\"0.150\">"; limit = 2)[2]
        depth = 1
        kept = String[]
        for line in Base.split(rest, "\n")
            t = strip(line)
            if startswith(t, "</g>")
                depth -= 1
                depth == 0 && break
            elseif startswith(t, "<g") && !endswith(t, "/>")
                depth += 1
            end
            push!(kept, line)
        end
        Base.join(kept, "\n")
    end
    fb = render_svg(data(sp) + y(:n) + ribbon * flow(:from, :to) + zone * flow(:from, :to) +
                    brush(:from, at = "a"))
    pushed = flow_dimmed(fb)
    @test Base.count(" C ", pushed) == 2
    @test Base.count("fill-opacity=\"1.000\"", pushed) == 1
    @test Base.count("data-gog-slot=", fb) == 4
    @refuses render_svg(data(sp) + y(:n) + ribbon * flow(:from, :to) +
                        brush(:n, at = (1.0, 2.0))) "`n` measures"
end

# A brush takes one column by position, and `at` by name (ruled 2026-12-11). A
# second column is refused with the sentence that works, the same words in all
# four bindings; before, the refusal pointed at `brush(field = …)`, which is no
# keyword of `brush`.
@testset "brush takes one column, and at by name" begin
    @refuses brush(:gdp, :life; at = (1, 2)) "Write a second brush for it: `brush(:gdp, at = …) + brush(:life, at = …)`"
    @refuses brush(:gdp, :life) "takes one column, and was also given `:life`"
    @refuses brush(:gdp, (1, 2)) "`at` is written by name: `brush(:gdp, at = …)`"
    @test brush(:gdp; at = (1, 2)).fields[:at] == [1.0, 2.0]
end

# Two columns that name one set of places share one axis: flat it is the arc
# diagram, four arches of two curves each, and in `polar()` the chord diagram,
# each band curving through the center twice. A brush on the flow's own `name`
# keeps what a place sends and what it receives: only the band from b to c steps
# back.
@testset "a shared flow draws the arc diagram flat and the chord diagram in polar" begin
    tp = Dict("from" => ["a", "a", "b", "c"], "to" => ["b", "c", "c", "a"],
              "n" => [3.0, 2.0, 4.0, 1.0])
    shared_flow = data(tp; name = "tp") + y(:n) + ribbon * flow(:from, :to; same_places = true) +
                  zone * flow(:from, :to; same_places = true)
    @test Base.count(" C ", render_svg(shared_flow)) == 8
    chord = render_svg(shared_flow + polar())
    disc = match(r"<circle cx=\"([0-9.]+)\" cy=\"([0-9.]+)\"", chord)
    @test Base.count("Q $(disc[1]) $(disc[2]) ", chord) == 8
    picked = render_svg(shared_flow + brush(:name, at = "a"))
    rest = Base.split(picked, "<g opacity=\"0.150\">"; limit = 2)[2]
    depth = 1
    kept = String[]
    for line in Base.split(rest, "\n")
        t = strip(line)
        if startswith(t, "</g>")
            depth -= 1
            depth == 0 && break
        elseif startswith(t, "<g") && !endswith(t, "/>")
            depth += 1
        end
        push!(kept, line)
    end
    @test Base.count(" C ", Base.join(kept, "\n")) == 2
    # Each slot holds what its place sends and then what it receives, the second
    # part shaded and no line between them. The panel has no frame, since neither
    # axis carries numbers, until the theme asks for one.
    flat = render_svg(shared_flow)
    @test Base.count("fill=\"black\" fill-opacity=\"0.100\"", flat) == 3
    frame_line = "<g stroke=\"#5a5a64\" stroke-width=\"1.5\" fill=\"none\">"
    @test !occursin(frame_line, flat)
    @test occursin(frame_line, render_svg(shared_flow + theme(frame = "axes")))

    # Its names stay beside the places they name, and it draws no axis, so what
    # would move a name or name an axis is refused, where it was accepted and
    # ignored (2026-12-22). `style(angle = )` turns the names, round the ring too.
    names = shared_flow + text * flow(:from, :to; same_places = true) + label(:name)
    @refuses render_svg(names + style(nudge = "up")) "beyond the place it names"
    @refuses render_svg(shared_flow + x_label("Trips")) "Drop `x_label()`"
    @refuses render_svg(data(tp; name = "tp") + y(:n, tick_count = 3) +
                        ribbon * flow(:from, :to; same_places = true)) "Drop `tick_count`"
    @test render_svg(names + style(angle = 0) + polar()) != render_svg(names + polar())
end

# A list of links whose places stand in layers is the Sankey diagram: six links
# are six bands, seven places seven thin slots; a brush on `name` keeps the
# place's own links; links that form a cycle are refused.
@testset "a layered flow draws the Sankey diagram" begin
    links = Dict("source" => ["Salary", "Side", "Income", "Income", "Housing", "Housing"],
                 "target" => ["Income", "Income", "Taxes", "Housing", "Rent", "Repairs"],
                 "amount" => [30.0, 10.0, 15.0, 25.0, 20.0, 5.0])
    sankey = data(links; name = "links") + y(:amount) +
             ribbon * flow(:source, :target; layered = true) +
             zone * flow(:source, :target; layered = true)
    drawn = render_svg(sankey)
    @test Base.count(" C ", drawn) == 12
    @test Base.count("width=\"14.00\"", drawn) == 7
    picked = render_svg(sankey + brush(:name, at = "Income"))
    rest = Base.split(picked, "<g opacity=\"0.150\">"; limit = 2)[2]
    depth = 1
    kept = String[]
    for line in Base.split(rest, "\n")
        t = strip(line)
        if startswith(t, "</g>")
            depth -= 1
            depth == 0 && break
        elseif startswith(t, "<g") && !endswith(t, "/>")
            depth += 1
        end
        push!(kept, line)
    end
    @test Base.count(" C ", Base.join(kept, "\n")) == 4
    both = data(links; name = "links") + y(:amount) +
           ribbon * flow(:source, :target; layered = true, same_places = true) +
           zone * flow(:source, :target; same_places = true, layered = true)
    @test render_svg(both) == drawn
    turned = render_svg(data(links; name = "links") + x(:amount) +
                        ribbon * flow(:source, :target; layered = true) +
                        zone * flow(:source, :target; layered = true) +
                        text * flow(:source, :target; layered = true) + label(:name) +
                        style(angle = 90))
    @test occursin("rotate(-90.00", turned)
    ring = Dict("source" => ["A", "B"], "target" => ["B", "A"], "amount" => [1.0, 2.0])
    @refuses render_svg(data(ring; name = "ring") + y(:amount) +
                        ribbon * flow(:source, :target; layered = true)) "form a cycle"
end

# ---------------------------------------------------------------------------
# tick_count — how many ticks an axis aims for (spec §10)
#
# The last property that was real in the IR, read by the renderer, and reachable
# from no binding. It rides the binding beside `scale` and `limits` because it
# describes the **scale**; `theme()` declined it on that ground (§7).
# ---------------------------------------------------------------------------

@testset "tick_count states how many ticks an axis aims for" begin
    g5 = Dict("a" => [0.0, 25, 50, 75, 100], "b" => [1.0, 2, 3, 4, 5])
    ticks(p) = collect(m.match for m in eachmatch(r">[-0-9.]+</text>", render_svg(p)))

    # A target rather than a promise: the count picks a step and the step is then
    # rounded to a human number, so the claim is monotone rather than exact.
    few = ticks(data(g5) + point + x(:a, tick_count = 3) + y(:b))
    many = ticks(data(g5) + point + x(:a, tick_count = 11) + y(:b))
    @test length(many) > length(few)

    # Thinning the labels is not coarsening the step: a sparse axis's ticks are a
    # subset of a dense one's, so a value read off either is on the same scale.
    @test issubset(Set(few), Set(many))

    # A legend is not a short axis: `limits` reaches all six magnitude channels,
    # `tick_count` only the three that draw an axis, and the engine says so.
    @refuses render_svg(data((a = [1.0, 2.0],)) + point + x(:a) + y(:a) +
                        color(:a, tick_count = 4)) "`tick_count` on `color(a)`"

    # Caught in the binding, at the line that wrote it.
    @refuses x(:a, tick_count = 1) "at least two ticks"
    @refuses x(:a, tick_count = 2.5) "not a whole number"
    @refuses x(:a, tick_count = "8") "needs one number"

    # A category axis has one tick per level, so the count is the data's.
    cats = Dict("g" => ["a", "b"], "v" => [1.0, 2.0])
    @refuses render_svg(data(cats) + bar + x(:g, tick_count = 5) + y(:v)) "order(g)"

    # One axis, one count — a layer stating its own is the plot-scoped-scale rule.
    @refuses render_svg(data(g5) + x(:a, tick_count = 4) + y(:b) +
                        point + x(:a, tick_count = 9)) "its own tick count"
end

@testset "a count past the most one axis draws widens the step, and says so" begin
    # The cut kept the first 26 ticks: 40 on gdp labeled 0K to 25K on an axis
    # that runs to 49K, and said nothing.
    wide = Dict("gdp" => [277.55, 12000.0, 49357.19], "life" => [40.0, 60.0, 82.0])
    function drawn(n)
        path, io = mktemp()
        svg = redirect_stderr(io) do
            render_svg(data(wide) + point + x(:gdp, tick_count = n) + y(:life))
        end
        close(io)
        (svg, read(path, String))
    end
    svg, said = drawn(40)
    labels = [m.captures[1] for m in eachmatch(r">([^<>]*)</text>", svg)]
    @test "48K" in labels
    @test !("25K" in labels)
    @test occursin("a tick every 2K instead", said)
    @test !occursin("ticks on this axis", drawn(26)[2])
end

# ---------------------------------------------------------------------------
# surface — the sheet through the samples (spec §15)
#
# The engine tests pin the mesh against the lattice; these pin the *binding*: that
# `surface` is exported, that a grid table reaches the engine as a grid, and that
# the refusals a reader will actually hit arrive with direction.
# ---------------------------------------------------------------------------

@testset "surface" begin
    # One row per (x, y) crossing is the mark's whole contract with the caller.
    side = [-3.0 + 6.0 * i / 14 for i in 0:14]
    gx = repeat(side, inner = length(side))
    gy = repeat(side, outer = length(side))
    r = [sqrt(a^2 + b^2) + 1e-9 for (a, b) in zip(gx, gy)]
    surf = Dict("gx" => gx, "gy" => gy, "h" => sin.(r) ./ r)
    faces(svg) = Base.count("<path d=\"M", svg)

    sheet = render_svg(data(surf) + surface + x(:gx) + y(:gy) + z(:h))
    @test faces(sheet) == 196   # a 15x15 grid of nodes is 14x14 faces

    # Binding `z` is what puts a plot in the cube, so a surface needs no `space()`
    # — and `space()` still sets the angle, which must change the picture.
    @test sheet != render_svg(data(surf) + surface + x(:gx) + y(:gy) + z(:h) +
                              space(110, 40))

    # A cube's bar piles its groups in the cell (2026-11-29): `stack` stands each
    # group on the one below along `z`, so two groups in every cell draw twice the
    # solids of one bar per cell.
    pile_t = (a = ["p", "p", "q", "q"], b = fill("u", 4), g = ["one", "two", "one", "two"],
              v = [1.0, 2.0, 3.0, 4.0])
    @test faces(render_svg(data(pile_t) + bar * sum * stack + x(:a) + y(:b) + z(:v) + color(:g))) ==
          2 * faces(render_svg(data(pile_t) + bar * sum + x(:a) + y(:b) + z(:v)))

    # A point reads the cube's floor as a bar does (2026-11-29): `point * mean`
    # draws one dot in each cell, and with no number on any axis there is nothing
    # to summarize, so the flat sentence is refused rather than drawing every row.
    @test Base.count("<circle", render_svg(data(pile_t) + point * mean + x(:a) + y(:b) + z(:v))) == 2
    flat_mean = try; render_svg(data(pile_t) + point * mean + x(:a) + y(:b)); "" catch e; e.msg end
    @test occursin("nothing for it to summarize", flat_mean)

    # A polar angle is labeled at the turn's even parts (2026-11-29): a day of
    # hours reads 0, 6, 12, 18, not the straight axis's 0, 10, 20.
    day_t = (hour = collect(0.0:24.0), trips = [150 + 40 * sin(h / 24 * 6.28) for h in 0:24])
    day_svg = render_svg(data(day_t) + line + x(:hour) + y(:trips) + polar())
    @test all(h -> occursin(h, day_svg), (">0<", ">6<", ">12<", ">18<"))
    @test !occursin(">10<", day_svg)

    # A text stands in the pile's one slot by the bar's rule (2026-11-30), so a
    # pie carries a label in each slice; without a split the text still needs `x`.
    pie_t = (g = ["a", "a", "a", "b", "b", "c"],)
    pie_svg = render_svg(data(pie_t) + bar * count * stack + color(:g) +
                         text * count * stack + group(:g) + label(:count) + polar())
    @test all(n -> occursin(n, pie_svg), (">3<", ">2<", ">1<"))
    lone_text = try; render_svg(data(pie_t) + text * count * stack + label(:count)); "" catch e; e.msg end
    @test occursin("`text` needs `x()`", lone_text)

    # A stacked line is drawn along the top of each band (ruled 2026-12-04), so a
    # stacked area takes an edge; with nothing to split, it asks for the split.
    edge_t = (k = [1, 2, 3, 1, 2, 3], v = [1, 2, 1, 3, 1, 2], g = ["a", "a", "a", "b", "b", "b"])
    edge_svg = render_svg(data(edge_t) + x(:k) + y(:v) + area * stack + color(:g) +
                          line * stack + group(:g) + style(color = "black", size = 2))
    @test length(collect(eachmatch(r"<polyline[^>]*stroke=\"black\"", edge_svg))) == 2
    lone_line = try; render_svg(data(edge_t) + line * stack + x(:k) + y(:v)); "" catch e; e.msg end
    @test occursin("no groups to pile up", lone_line) && !occursin("funnel", lone_line)
    # A pair gives a pile no one height: each group has a low and a high.
    @refuses render_svg(data(edge_t) + line * range * stack + x(:k) + y(:v) + color(:g)) "no one height"

    # The mesh lines: the seam hairline each face already carried, handed over.
    @test occursin("stroke=\"white\"",
                   render_svg(data(surf) + surface + x(:gx) + y(:gy) + z(:h) +
                              style(border_color = "white", border_size = 0.6)))

    # A mapped opacity fades the sheet face by face — `color`'s per-face reading,
    # one channel over. A mesh has parts small enough to each hold one value, so it
    # can hold this one, and the sheet then thins where its measure is small.
    faded = render_svg(data(surf) + surface + x(:gx) + y(:gy) + z(:h) + opacity(:h))
    @test length(Set(m.match for m in eachmatch(r"fill-opacity=\"[0-9.]+\"", faded))) >= 20

    # A flat surface is one failure, not two, and the direction names both routes
    # in plus the mark that draws the same field in the plane.
    @refuses render_svg(data(surf) + surface + x(:gx) + y(:gy)) "needs the cube"

    # A scatter is the empty panel this refusal exists to prevent.
    scat = Dict("sx" => [((i * 37) % 101) / 101 for i in 0:59],
                "sy" => [((i * 53) % 97) / 97 for i in 0:59],
                "sh" => [((i * 29) % 89) / 89 for i in 0:59])
    @refuses render_svg(data(scat) + surface + x(:sx) + y(:sy) + z(:sh)) "scatter rather than a grid"

    # And the sentence that refusal advises must draw: the field raised, no `z()`.
    est = render_svg(data(scat) + surface * density + x(:sx) + y(:sy) + space())
    @test faces(est) > 100

    # `bin` cuts the floor into adjacent cells and the sheet lays a flat lid on each —
    # the terraced surface, for a design that measures one value per cell. A 3x3 grid
    # read as *nodes* is 2x2 blocks of four corners, so four faces; read as cells it
    # is nine lids plus the twelve risers that connect them.
    tside = [-2.0, 0.0, 2.0]
    terr = Dict("ta" => [a for a in tside for _ in tside],
                "tb" => [b for _ in tside for b in tside])
    terr["tv"] = [a * a + b * b for (a, b) in zip(terr["ta"], terr["tb"])]
    @test faces(render_svg(data(terr) + surface + x(:ta) + y(:tb) + z(:tv))) == 4
    @test faces(render_svg(data(terr) + surface * bin(3) * mean +
                           x(:ta) + y(:tb) + z(:tv))) == 21

    # What is still refused is a floor of *slots*: categories leave air between them,
    # and tiles that float apart are not a sheet.
    @refuses render_svg(data(scat) + surface * count + x(:sx) + y(:sy) + space()) "surface * bin"

    # A face spans the gap between two samples; two categories have no gap to span.
    cats = merge(surf, Dict("band" => [isodd(i) ? "low" : "high" for i in 1:length(gx)]))
    @refuses render_svg(data(cats) + surface + x(:band) + y(:gy) + z(:h)) "bar * count"
end

# ---------------------------------------------------------------------------
# Polar — every mark that draws flat draws bent (spec §15)
#
# Five marks were refused in this space until 2026-07-26 on one recorded ground,
# *their straight edges would have to become arcs*. Three never needed one. What
# each test pins is the property the refusal was really about: a segment that
# **holds** a value across a span must follow the ring, since a chord falls
# inside the circle and puts the mark where the data is not.
# ---------------------------------------------------------------------------

@testset "polar: every mark that draws flat draws bent" begin
    wind = Dict("dir"    => ["N", "N", "N", "E", "E", "E", "S", "S", "S", "W", "W", "W"],
                "spd"    => [4.0, 5, 6, 8, 9, 11, 6, 7, 5, 3, 4, 2],
                "season" => ["Summer", "Winter", "Summer", "Winter", "Summer", "Winter",
                             "Summer", "Winter", "Summer", "Winter", "Summer", "Winter"])
    band = Dict("dir" => ["N", "E", "S", "W"],
                "lo"  => [2.0, 6, 4, 1], "hi" => [6.0, 11, 8, 5])
    arcs(svg) = length(collect(eachmatch(r" A ", svg)))

    for (name, p) in [
        ("step",     data(wind) + step * mean + x(:dir) + y(:spd) + polar()),
        ("interval", data(wind) + interval * range + x(:dir) + y(:spd) + polar()),
        ("box",      data(wind) + box + x(:dir) + y(:spd) + polar()),
        ("ribbon",   data(band) + ribbon * bounds(:lo, :hi) + x(:dir) + polar()),
        ("zone",     data(wind) + zone * count + x(:dir) + y(:season) + polar()),
    ]
        svg = render_svg(p)
        @test occursin("<svg", svg)
        @test !occursin("NaN", svg)
    end

    # The one genuinely new segment: a tread holds its value across a span of
    # angle, so it follows the ring. Flat, the same mark draws no arc at all.
    @test arcs(render_svg(data(wind) + step * mean + x(:dir) + y(:spd) + polar())) > 0
    @test arcs(render_svg(data(wind) + step * mean + x(:dir) + y(:spd))) == 0

    # A band's two boundaries run through the data's own vertices, which is
    # `line`'s geometry — the correction this made to the recorded refusal.
    @test arcs(render_svg(data(band) + ribbon * bounds(:lo, :hi) + x(:dir) + polar())) == 0

    # `bin(tiling = )`'s third refusal: a plane is what a tiling partitions, and
    # a bent plane has no distance for a hexagon to be regular against.
    mesh = Dict("a" => [Float64(i % 6) for i in 0:35],
                "b" => [Float64(i ÷ 6) for i in 0:35])
    @refuses render_svg(data(mesh) + zone * bin(tiling = "hex") + x(:a) + y(:b) + polar()) "rect"
    @test arcs(render_svg(data(mesh) + zone * bin(tiling = "rect") + x(:a) + y(:b) + polar())) > 0
end

# ---------------------------------------------------------------------------
# Space — the three slot marks stand on the cube's floor (spec §15)
#
# `interval` and `box` joined `bar` in the cube on 2026-07-26 and needed no
# ruling of their own: `is_slot_mark` had grouped the three since orientation
# was decided. The cube's remaining blanks are the other half — four *decided*
# refusals and two blocked on occlusion, and until this change every one of them
# said "not drawn yet".
# ---------------------------------------------------------------------------

@testset "space: the slot marks stand on the cube's floor" begin
    plots = Dict(
        "site"   => vcat(fill("North", 20), fill("Center", 20), fill("South", 20)),
        "season" => [isodd(i) ? "Wet" : "Dry" for i in 1:60],
        "yield"  => [50.0 + (i % 11) + (i <= 20 ? 0 : i <= 40 ? 8 : -4) for i in 1:60])

    for (name, p) in [
        ("interval", data(plots) + interval * range + x(:site) + y(:season) + z(:yield) + space()),
        ("conf",     data(plots) + interval * confidence + x(:site) + y(:season) + z(:yield) + space()),
        ("box",      data(plots) + box + x(:site) + y(:season) + z(:yield) + space()),
    ]
        svg = render_svg(p)
        @test occursin("<svg", svg)
        @test !occursin("NaN", svg)
    end

    # One per **cell**, not one per row: six cells, each a span plus a crossed cap
    # at either end — 6 x 5 = 30 strokes carrying a linecap.
    svg = render_svg(data(plots) + interval * range + x(:site) + y(:season) + z(:yield) + space())
    @test length(collect(eachmatch(r"stroke-linecap", svg))) == 30

    # A decided refusal gives its ruling and does not promise a renderer.
    @refuses render_svg(data(plots) + line + x(:yield) + y(:yield) + z(:yield) + space()) "no left to right"
    err = try
        render_svg(data(plots) + line + x(:yield) + y(:yield) + z(:yield) + space()); ""
    catch e
        sprint(showerror, e)
    end
    @test !occursin("not drawn yet", err)
    @test occursin("path", err)

    # The two blocked on occlusion say *that*, which is a different sentence.
    @refuses render_svg(data(plots) + rule + z(:yield) + space()) "footprint"
    # An Unsupported refusal says, in the shared words, that the grammar allows the
    # sentence and this engine does not draw it, and it promises no future.
    @refuses render_svg(data(plots) + rule + z(:yield) + space()) "valid grammar, but this engine does not draw it"
end

@testset "the composed cut — bin supplies the cells, a statistic measures them" begin
    # Which transform owns the measurement when two are composed (spec §5).
    # `bin` says where the cells are *and* what is in them, and only the first is
    # what makes it a `bin`, so composed with a statistic it keeps the cut and
    # gives the tally up: the binned mean profile, and the summary heatmap one
    # dimension up.
    cut = render_svg(data(df) + bar * bin * mean + x(:x) + y(:y))
    @test occursin("<svg", cut)

    # Order cannot decide anything here — a cell has to exist before anything can
    # be measured in it, so the cut is prior rather than merely earlier.
    @test cut == render_svg(data(df) + bar * mean * bin + x(:x) + y(:y))

    # And the statistic has to reach the plot. Until 2026-07-26 it did not: `bin`
    # overwrote the named column with its own tally, the reduction handed that
    # straight back, and only the axis *title* changed. Geometry settles it, not
    # text — that is exactly what the old bug left untouched.
    strip_text(s) = replace(s, r"<text[^<]*</text>" => "")
    @test strip_text(cut) != strip_text(render_svg(data(df) + bar * bin + x(:x)))

    # The other two measure without cutting, so nothing is left of them to
    # compose — and each is refused for its own reason rather than a shared one.
    @refuses render_svg(data(df) + bar * count * mean + x(:group) + y(:y)) "measures each cell twice"
    @refuses render_svg(data(df) + bar * density * mean + x(:x) + y(:y)) "not a bucket holding rows"
    @refuses render_svg(data(df) + bar * bin * smooth + x(:x) + y(:y)) "asks one question twice"

    # Two synthesizing transforms: neither was handed a column, so neither gives way.
    # `proportion` left this class on 2026-07-26 — it rescales a measurement rather
    # than inventing one — so the pair here is `bin * count`.
    @refuses render_svg(data(df) + bar * bin * count + x(:x)) "neither was handed a column"
end

@testset "proportion normalizes, and stack(share = ) fills" begin
    # Read the drawn heights back as data values through the axis's own two ticks.
    # Comparing the bars *with each other* is the point: the defect behind this
    # session was twelve equal bars at 1/12, and the check that missed it read only
    # the axis range. A range is not a shape.
    function bar_values(svg)
        ticks = [(m[1], parse(Float64, m[2]), parse(Float64, m[3]))
                 for m in eachmatch(r"<text x=\"([0-9.]+)\" y=\"([0-9.]+)\">([0-9.]+)</text>", svg)]
        # The y ticks share an x; the x ticks share a y. Take the commonest x rather
        # than a pixel threshold, which a short x label slips under.
        tally = Dict{String,Int}()
        for t in ticks; tally[t[1]] = get(tally, t[1], 0) + 1; end
        axis = argmax(tally)
        on = filter(t -> t[1] == axis, ticks)
        per_px = (on[2][3] - on[1][3]) / (on[1][2] - on[2][2])
        hs = [parse(Float64, m[1]) for m in
              eachmatch(r"<rect[^>]*height=\"([0-9.]+)\"[^>]*fill-opacity", svg)]
        [h * per_px for h in hs if h != 12.0]      # drop legend swatches
    end

    share = Dict(
        :dir => vcat(fill("N", 6), fill("E", 10), fill("S", 4), fill("W", 20)),
        # Uneven inside each slot as well as between them: an alternating split makes
        # every slot 50/50, which a fill that ignored the values would also draw.
        :season => vcat(fill("Su", 4), fill("Wi", 2), fill("Su", 3), fill("Wi", 7),
                        fill("Su", 1), fill("Wi", 3), fill("Su", 15), fill("Wi", 5)),
        :v => Float64.(1:40))
    # Skewed on purpose: a uniform column binned evenly gives near-equal bars, the
    # one shape this test must be able to tell apart from the 1/12 defect.
    skew = Dict(:v => [round(exp(i * 4.6 / 199)) for i in 0:199])

    # 1. Unchanged: a bare `proportion` sums to 1.
    @test abs(Base.sum(bar_values(render_svg(data(share) + bar * proportion + x(:dir)))) - 1) < 0.01

    # 2. The fix. A `color` split used to give each group its own denominator, so
    #    the plot summed to 2 — two conditional distributions, where §5 had always
    #    said the word means a share of the whole frame (Law 6).
    split = Base.sum(bar_values(render_svg(
        data(share) + bar * proportion + x(:dir) + color(:season))))
    @test abs(split - 1) < 0.01

    # 3. The relative-frequency histogram, refused for one day as two synthesizing
    #    transforms. The bars must *differ* — all-equal is the 1/12 defect itself.
    h = bar_values(render_svg(data(skew) + bar * bin(12) * proportion + x(:v)))
    @test length(h) == 12
    @test abs(Base.sum(h) - 1) < 0.01
    @test length(unique(round.(h, digits = 3))) > 1
    n = bar_values(render_svg(data(skew) + bar * bin(12) + x(:v)))
    @test Base.maximum(abs.(n ./ Base.sum(n) .- h)) < 0.01

    # 4. `stack(share = true)` fills every pile to exactly 1, whatever measured it.
    tops = bar_values(render_svg(data(share) + bar * count * stack(share = true) +
                                 x(:dir) + color(:season)))
    half = length(tops) ÷ 2
    for i in 1:half
        @test abs(tops[i] + tops[i + half] - 1) < 0.01
    end
    @test length(unique(round.(tops, digits = 3))) > 1
    # It composes with any measurement, which is why it is a `stack` parameter and
    # not a second reading of `proportion`: there is no column for `proportion` to sum.
    render_svg(data(share) + bar * sum * stack(share = true) + x(:dir) + y(:v) + color(:season))
    @refuses stack(share = 1) "is true or false"

    # Every setting that takes true or false says so in gog's words, the ones the
    # other three bindings print outside their quotes. `flow`'s two and
    # `partition`'s one were declared `::Bool`, which turned a word away before
    # the body ran, with Julia's own `TypeError` and no direction.
    @refuses flow(:a, :b; same_places = "yes") "is true or false — true lays two columns"
    @refuses flow(:a, :b; shared = true) "calls this setting `same_places`"
    @refuses flow(:a, :b; sharde = true) "Got: `sharde`"
    @refuses flow(:a, :b; layered = "yes") "is true or false — true reads each row as a link"
    @refuses GrammarOfGraphics.partition(:a, :b; cross = "yes") "is true or false — true crosses the levels"
    @refuses color(:g, legend = "no") "is true or false — false leaves this column's legend out of the plot"
    @refuses x(:a, axis = "no") "is true or false — false leaves this position's axis out of the plot"
    @refuses y(:a, free = "yes") "is true or false — it says whether this axis is fitted per panel"
    @refuses style(caps = "yes") "needs true or false — `caps = false` draws a bare linerange"
    @refuses order(:a, desc = "yes") "`order(desc = )` is true or false — true reverses the order"
    @refuses order(desc = "yes") "`order(desc = )` is true or false"

    # The rest of the settings sweep: each argument given a value of the wrong
    # kind. Every one of these raised Julia's `TypeError` or `MethodError`, or
    # said words the other three bindings do not print.
    let t = (a = [1.0, 2, 3, 4], b = [2.0, 1, 4, 3], g = ["x", "y", "x", "y"])
        @refuses facet(:g, wrap = "4") "takes the number of panels to draw"
        @test facet(:g, wrap = 2.0).fields[:wrap] === 2
        @refuses data(t, name = 5) "`data(df, name = )` takes a string"
        @refuses query(:con, "SELECT 1"; name = 5) "`query(con, sql, name = )` takes a string"
        @refuses gog_table("titanic"; text = 5) "takes the names of columns to keep as text"
        @refuses palette([1, 2]) "takes a palette name, a list of colors, or a color for each level by name"
        @refuses palette("Asia" => 5) "both written as text"
        @refuses style(reach = "far") "or \"far_edge\" (the same tick at the end of that axis)"
        @refuses style(arrow = "yes") "needs one of \"end\", \"start\", \"both\" — which end"
        @refuses style(nudge = 5) "which way a text label is moved from its point"
        @refuses style(shape = 5) "`style(shape = \"square\")`"
        @refuses density(reach = "far") "needs one positive number of slots, e.g. `density(reach = 2.5)` for overlapping ridges"
        @refuses x(:a, limits = "wide") "On a date axis use dates"
        @refuses theme(preset = 5) "and everything else by name"
        @refuses theme("minimal"; preset = "bw") "and everything else by name"
        @test theme(preset = "minimal").fields == theme("minimal").fields
        p = data(t) + point + x(:a) + y(:b)
        @refuses svg_block("<svg></svg>"; id = 5) "`svg_block(svg, plot, id = )` takes a string"
        @refuses save_svg(p, 5) "`save_svg()` needs one path"
        @refuses save_svg(point, joinpath(tempdir(), "p.svg")) "this is not a plot"
        @refuses save_gif(p, joinpath(tempdir(), "p.gif"); scale = "big") "needs one positive number"
        @refuses render_svg(p + brush(:a, at = "low")) "`brush(a)` was given names to select, and `a` is a column of numbers"
        @refuses GrammarOfGraphics._unknown_text("sessions", ["sesion", "day"], ["session", "day"], "text = ") "names `sesion`, which is not a column of that table. Its columns are `session`, `day`."
    end

    # `stack(baseline = )` says where the pile hangs — the streamgraph. A displaced
    # pile draws no numbers on the measure axis, because no value on it corresponds
    # to a measurement once the foot has moved.
    flows = (t = repeat(1.0:6.0, 3),
             g = vcat(fill("a", 6), fill("b", 6), fill("c", 6)),
             v = [4.0, 9, 3, 8, 2, 7, 5, 5, 5, 5, 5, 5, 2, 3, 9, 2, 8, 3])
    draw(tr) = render_svg(data(flows) + area * tr + x(:t) + y(:v) + color(:g))
    ticks(s) = filter(t -> occursin(r"^-?[0-9.]+$", t),
                      [m.captures[1] for m in eachmatch(r">([^<>]+)</text>", s)])
    plain, strm = draw(stack), draw(stack(baseline = "wiggle"))
    @test length(ticks(plain)) > length(ticks(strm))
    @test !isempty(ticks(strm))
    # Displacing moves the pile; it never changes a thickness, so the band count holds.
    # `Base.count`, because `count` here is the transform atom — the masking the
    # package's own attach message warns about, met in its own test suite.
    @test Base.count("<polygon", plain) == Base.count("<polygon", strm)
    @refuses stack(baseline = 1) "is one of"
    @refuses draw(stack(baseline = "sym")) "is not a baseline"
    @refuses render_svg(data(flows) + area * stack(baseline = "center") + x(:t) + y(:v) +
                        color(:g) + polar()) "no origin to spare"

    # A centered pile of one bar is a funnel (2026-11-06): no split, each stage's
    # bar hung from its middle. The floor still refuses an unsplit pile. The same
    # block runs in all four bindings.
    funnel = (stage = ["Visit", "Download", "Buy"], n = [10.0, 6.0, 2.0])
    fsvg = render_svg(data(funnel, name = "funnel") + y(:stage) + x(:n) +
                      bar * stack(baseline = "center"))
    fmid = [parse(Float64, m[1]) + parse(Float64, m[2]) / 2 for m in eachmatch(
        r"<rect x=\"([0-9.]+)\" y=\"[0-9.]+\" width=\"([0-9.]+)\" height=\"[0-9.]+\" fill=\"#4e79a7\"", fsvg)]
    @test length(fmid) == 3
    @test maximum(fmid) - minimum(fmid) < 0.01
    @refuses render_svg(data(funnel, name = "funnel") + y(:stage) + x(:n) + bar * stack) "no groups to pile up"

    # A zone in a slot takes `gap` (2026-11-06): the waterfall's air, once two
    # columns computed in the host (k ± 0.35), is the same picture at gap 0.3. A zone
    # with no slot side refuses it. The same block runs in all four bindings.
    gz = (k = ["a", "b", "c"], lo = [0.0, 1.0, 2.0], hi = [1.0, 3.0, 2.5],
          left = [-0.35, 0.65, 1.65], right = [0.35, 1.35, 2.35])
    @test render_svg(data(gz, name = "gz") + zone * bounds(:lo, :hi, start = :left, var"end" = :right) + x(:k)) ==
          render_svg(data(gz, name = "gz") + zone * bounds(:lo, :hi) + x(:k) + style(gap = 0.3))
    @refuses render_svg(data(gz, name = "gz") + zone * bounds(:lo, :hi) + x(:lo) + style(gap = 0.3)) "takes no side from a slot"

    # A zone over dates takes the step between them as its slot, as a bar does
    # (2026-11-07): candle bodies over trading days take `gap` and are one width.
    # And a color split keeps a text axis in the table's order, as `point` always
    # did. The same block runs in all four bindings.
    gd = (day = [Date(2026, 3, 5), Date(2026, 3, 6), Date(2026, 3, 9)],
          open = [1.0, 2.0, 3.0], close = [2.0, 1.0, 4.0])
    svg = render_svg(data(gd, name = "gd") + x(:day) + zone * bounds(:open, :close) +
                     style(gap = 0.4, opacity = 0.987))
    w = [m.captures[1] for m in eachmatch(
        r"width=\"([0-9.]+)\"(?= height=\"[0-9.]+\" fill=\"[^\"]+\" fill-opacity=\"0.987\")", svg)]
    @test length(w) == 3
    @test length(unique(w)) == 1
    gt = (k = ["d", "b", "c", "a"], v = [1.0, 2.0, 3.0, 4.0], g = ["one", "two", "one", "two"])
    svg = render_svg(data(gt, name = "gt") + x(:k) + interval * bounds(:v, :v) + color(:g))
    at = [let r = findfirst(">$(k)</text>", svg); r === nothing ? -1 : first(r) end for k in ["d", "b", "c", "a"]]
    @test minimum(at) > 0
    @test issorted(at)

    # A waterfall is a running total from the previous one (2026-11-06):
    # `cumulative(start_from = "previous")` stands each bar on the total before it, a
    # label at its step's middle, and `direction` is written for the color. A line
    # has no start to move, and a start it does not know is refused. The same block
    # runs in all four bindings.
    wf = (item = ["Revenue", "Costs", "Tax"], amount = [500.0, -290.0, -50.0])
    wfsvg = render_svg(data(wf, name = "wf") + x(:item) + y(:amount) +
                       bar * cumulative(start_from = "previous") + color(:direction) +
                       text * cumulative(start_from = "previous") + label(:amount))
    @test occursin(">-290<", wfsvg) && occursin(">increase<", wfsvg) && occursin(">decrease<", wfsvg)
    @refuses render_svg(data(wf, name = "wf") + x(:item) + y(:amount) +
                        line * cumulative(start_from = "previous")) "has no start to move"
    @refuses render_svg(data(wf, name = "wf") + x(:item) + y(:amount) +
                        bar * cumulative(start_from = "elsewhere")) "is not a place a running total starts from"
    @refuses cumulative(start_from = 1) "\"zero\" or \"previous\""
    wftotal = render_svg(data(wf, name = "wf") + x(:item) + y(:amount) +
                         bar * cumulative(start_from = "previous", total = true) +
                         text * cumulative(start_from = "previous", total = true) + label(:amount))
    @test occursin(">total<", wftotal) && occursin(">160<", wftotal)
    @refuses render_svg(data(wf, name = "wf") + x(:item) + y(:amount) +
                        bar * cumulative(total = true)) "every bar already starts at zero"
    # `direction` takes a named palette as a column of the table does: every level
    # drawn needs a name, the closing bar's included.
    wfnamed = render_svg(data(wf, name = "wf") + x(:item) + y(:amount) +
                         bar * cumulative(start_from = "previous", total = true) +
                         color(:direction) +
                         palette("increase" => "seagreen", "decrease" => "indianred",
                                 "total" => "steelblue"))
    @test occursin("steelblue", wfnamed)
    @refuses render_svg(data(wf, name = "wf") + x(:item) + y(:amount) +
                        bar * cumulative(start_from = "previous", total = true) +
                        color(:direction) +
                        palette("increase" => "seagreen", "decrease" => "indianred")) "leaves out \"total\""

    # A *composed* `proportion` synthesizes nothing, so its `y` names an input
    # column and a misspelling of it must still be caught. Found by a reader
    # looking at a plot: `bar * sum * proportion + y(pop)` — `pop` renamed
    # `population` in the book's own data — drew an empty panel on 0..1 axes.
    @refuses render_svg(data(share) + bar * sum * proportion + x(:dir) + y(:nosuchcolumn)) "not in the data"
    # …while a bare `proportion` still names the column it writes, which since
    # 2026-10-09 is its own name, `proportion`, and no other.
    render_svg(data(share) + bar * proportion + x(:dir) + y(:proportion))
    @refuses render_svg(data(share) + bar * proportion + x(:dir) + y(:whatever)) "Write `y(proportion)`"
end

# --- the violin: the slot reading of `density` (spec §5) ---------------------
#
# Not a new mark, and the test says so by drawing it with the two that already
# exist: `ribbon` closes on its own reflection, `area` on the slot's center line.
@testset "the violin — a density per slot, drawn as a width" begin
    viol = Dict("grp" => vcat(fill("wide", 40), fill("narrow", 10)),
                "v"   => repeat(0.0:9.0, 5))
    # `findall` rather than `count`, which this package deliberately shadows with
    # the transform of that name.
    npolys(spec) = length(findall("<polygon", render_svg(spec)))

    @test npolys(data(viol) + ribbon * density + x(:grp) + y(:v)) == 2
    @test npolys(data(viol) + area * density + x(:grp) + y(:v)) == 2
    # Lying down, the orientation read off the bindings — the form with room for
    # long category names, exactly as `box + x(pay) + y(dept)` is.
    @test npolys(data(viol) + ribbon * density + x(:v) + y(:grp)) == 2

    # `compare` chooses what the widths mean between slots, and must change the plot.
    counted = render_svg(data(viol) + ribbon * density + x(:grp) + y(:v))
    shaped  = render_svg(data(viol) + ribbon * density(compare = "shape") + x(:grp) + y(:v))
    @test counted != shaped
    @refuses render_svg(data(viol) + line * density(compare = "count") + x(:v)) "no slots"
    @refuses render_svg(data(viol) + ribbon * density(compare = "area") +
                        x(:grp) + y(:v)) "not a reading this engine has"
    # The curve is still not a band: a `ribbon` needs two boundaries, and one
    # estimate along a continuous axis gives it one.
    @refuses render_svg(data(viol) + ribbon * density + x(:v)) "violin"
end

@testset "the ridgeline — the half violin laid down, overlapped and traced" begin
    viol = Dict("grp" => vcat(fill("wide", 40), fill("narrow", 10)),
                "v"   => repeat(0.0:9.0, 5))
    npolys(spec) = length(findall("<polygon", render_svg(spec)))

    @test npolys(data(viol) + area * density(reach = 2.5) + x(:v) + y(:grp)) == 2
    traced = render_svg(data(viol) + line * density + x(:v) + y(:grp))
    @test !occursin("<polygon", traced)
    @test occursin("<path", traced)
    @test render_svg(data(viol) + area * density(reach = 2.5) + x(:v) + y(:grp)) !=
          render_svg(data(viol) + area * density + x(:v) + y(:grp))
    @refuses render_svg(data(viol) + line * density(reach = 2) + x(:v)) "no slots"
    @refuses density(reach = -1) "positive number"
end

# `places`: how many places a curve, a violin, a field or a fit is computed at.
# The binding checks only that it is a count; the engine refuses one outside its
# reading's range and names that reading's default. A `point` draws one dot per
# place, so the count is read off the page.
@testset "places sets the count each reading computes, and the engine bounds it" begin
    geyser = (eruptions = [1.8 + 0.11 * i for i in 0:29],
              waiting = [50.0 + 1.2 * i + 4 * sin(i) for i in 0:29])
    # `findall` rather than `count`, which this package shadows with the transform.
    dots(p) = length(findall("<circle", render_svg(p)))

    @test dots(data(geyser) + point * density(places = 12) + x(:eruptions)) == 12
    @test dots(data(geyser) + point * smooth(places = 10) + x(:eruptions) + y(:waiting)) == 10
    @test dots(data(geyser) + point * straight(places = 7) + x(:eruptions) + y(:waiting)) == 7
    @test dots(data(geyser) + point * smooth + x(:eruptions) + y(:waiting)) == 100
    @test dots(data(geyser) + point * density + x(:eruptions)) == 256

    # A bare fit sends no field, so its wire is what it was before `places`.
    bare, _ = GrammarOfGraphics.wire(data(geyser) + line * smooth + x(:eruptions) + y(:waiting))
    @test !haskey(bare["layers"][1], "smooth")
    fit, _ = GrammarOfGraphics.wire(data(geyser) + line * straight(places = 7) +
                                    x(:eruptions) + y(:waiting))
    @test fit["layers"][1]["straight"] == Dict(:places => 7)

    # A band's count rides with its level, on the band's own field and not the fit's.
    spec, _ = GrammarOfGraphics.wire(data(geyser) + ribbon * smooth_band(0.9, places = 50) +
                                     x(:eruptions) + y(:waiting))
    band = spec["layers"][1]
    @test band["smooth_band"] == Dict(:level => 0.9, :places => 50)
    @test band["smooth_band"][:places] isa Int
    @test !haskey(band, "smooth")

    @refuses smooth(200) "`smooth(places = 200)`"
    @refuses straight(200) "`straight(places = 200)`"
    @refuses density(places = 2.5) "one positive whole number"
    @refuses density(places = true) "one positive whole number"
    @refuses smooth_band(places = 0) "`smooth_band(places = 200)`"
    @refuses render_svg(data(geyser) + line * density(places = 1) + x(:eruptions)) "the default for a density curve is 256"
    @refuses render_svg(data(geyser) + zone * density(places = 300) +
                        x(:eruptions) + y(:waiting)) "The default for each axis of a field is 64"
    @refuses render_svg(data(geyser) + ribbon * straight_band(places = 5000) +
                        x(:eruptions) + y(:waiting)) "at most 4096"

    # `span`: the share of the rows each LOESS local fit reads. The binding checks
    # only that it is one number; the engine refuses one outside (0, 1], and one
    # that leaves a group's local fit fewer than 3 rows (4 for a band), naming the
    # smallest span that works, which then draws. The default is 0.75 to the bit,
    # and `straight`, whose line reads every row, has no span. The same block runs
    # in all four.
    curve(; kw...) = data(geyser) + x(:eruptions) + y(:waiting) +
                     line * (isempty(kw) ? smooth : smooth(; kw...))
    @test render_svg(curve()) == render_svg(curve(span = 0.75))
    @test render_svg(curve()) != render_svg(curve(span = 0.3))
    sw, _ = GrammarOfGraphics.wire(curve(span = 0.3))
    @test sw["layers"][1]["smooth"] == Dict(:span => 0.3)
    bw, _ = GrammarOfGraphics.wire(data(geyser) + ribbon * smooth_band(span = 0.4) +
                                   x(:eruptions) + y(:waiting))
    @test bw["layers"][1]["smooth_band"] == Dict(:span => 0.4)
    @refuses render_svg(curve(span = 0)) "is not a share of the rows"
    @refuses render_svg(data(geyser) + ribbon * smooth_band(span = 1.5) +
                        x(:eruptions) + y(:waiting)) "is not a share of the rows"
    @refuses smooth(span = "a") "`smooth(span = )` needs one number"
    @refuses straight(span = 0.5) "has no span to set"
    @refuses smooth(0.5) "`smooth(span = 0.5)`"
    # 30 rows: 0.05 of them, rounded down as R's loess() rounds, is 1, too few; 0.1 is 3.
    @refuses render_svg(curve(span = 0.05)) "Give a span of at least 0.1, or"
    @test occursin("<svg", render_svg(curve(span = 0.1)))
    # A count too large to be an exact integer reaches gog's refusal, not
    # `InexactError`, and so does a width that asks for too many bins.
    @refuses render_svg(data(geyser) + line * density(places = 1e20) + x(:eruptions)) "`density(places = …)`"
    @refuses render_svg(data(geyser) + bar * bin(1e20) + x(:eruptions)) "at most 1,000,000"
    @refuses render_svg(data(geyser) + bar * bin(width = 1e-9) + x(:eruptions)) "at most 1,000,000"
    @refuses render_svg(data(geyser) + text + x(:eruptions) + y(:waiting) +
                        label(:waiting, decimals = 1e20)) "Write a number from 0 to 10"
end

# ---------------------------------------------------------------------------
# Nest — the panel packed with regions (spec §15)
#
# The third answer to what carries a share: length flat, angle in polar, area
# here. What is checked is the property a treemap is read for — the regions are
# the panel and each is its own share of it — plus the refusals the space owns.
# ---------------------------------------------------------------------------

@testset "nest: the measure becomes an area, and the areas are the panel" begin
    sales = Dict("region"  => ["North", "North", "South", "South", "East", "East", "West"],
                 "product" => ["widgets", "gadgets", "widgets", "gadgets",
                               "widgets", "gadgets", "widgets"],
                 "revenue" => [32.0, 14, 25, 8, 19, 11, 6])

    # Every packed cell as (x, y, w, h). The legend's swatches carry `rx=` and the
    # outer region outlines are `fill="none"`; neither is a cell. The leading
    # space in each key matters — without it `width=` also matches `stroke-width=`.
    function cells(svg)
        out = NTuple{4,Float64}[]
        for line in split(svg, "\n")
            (occursin("<rect", line) && occursin("fill-opacity", line)) || continue
            (occursin("rx=", line) || occursin("fill=\"none\"", line)) && continue
            push!(out, Tuple(parse(Float64, split(split(line, " $k=\"")[2], "\"")[1])
                             for k in ("x", "y", "width", "height")))
        end
        out
    end

    one = render_svg(data(sales) + bar * GrammarOfGraphics.sum + y(:revenue) +
                     color(:region) + nest())
    cl = cells(one)
    @test length(cl) == 4
    total = Base.sum(c[3] * c[4] for c in cl)
    shares = sort([c[3] * c[4] / total for c in cl])
    # North 46, South 33, East 30, West 6 — of 115.
    for (got, want) in zip(shares, sort([6, 30, 33, 46] ./ 115))
        @test abs(got - want) < 0.002
    end

    # No axes at all, which is the space's defining property.
    @test !occursin("stroke=\"#5a5a64\"", one)
    flat_one = render_svg(data(sales) + bar * GrammarOfGraphics.sum + x(:region) +
                          y(:revenue) + color(:region))
    @test occursin("stroke=\"#5a5a64\"", flat_one)

    # A bound position packs a second level inside each region.
    two = render_svg(data(sales) + bar * GrammarOfGraphics.sum + x(:region) + y(:revenue) +
                     color(:product) + nest())
    # `Base.count`, not gog's `count` atom — the same masking `sum` above needs
    # qualifying for, and the collision Law 3 accepts by design.
    outlines(s) = Base.count(l -> occursin("<rect", l) && occursin("fill=\"none\"", l), split(s, "\n"))
    @test outlines(two) == 4
    @test outlines(one) == 0

    # A bar written on its side packs as the upright one does: a packing has no
    # direction. The rectangles are compared; the read-aloud label and the ids
    # derived from it name the sentence as written.
    rects(s) = filter(l -> occursin("<rect", l), split(s, "\n"))
    sideways = render_svg(data(sales) + bar * GrammarOfGraphics.sum + x(:revenue) + y(:region) +
                          color(:product) + nest())
    @test rects(sideways) == rects(two)
    one_side = render_svg(data(sales) + bar * GrammarOfGraphics.sum + x(:revenue) +
                          color(:region) + nest())
    @test rects(one_side) == rects(one)

    # The space's own refusals.
    @refuses render_svg(data(sales) + bar * GrammarOfGraphics.sum * stack + y(:revenue) +
                        color(:region) + nest()) "own region"
    @refuses render_svg(data(sales) + bar * GrammarOfGraphics.sum + y(:revenue) +
                        color(:region) + nest() + x_label("Revenue")) "names an axis"
    @refuses render_svg(data(sales) + point + x(:revenue) + y(:revenue) + nest()) "placed by a position"
    @refuses render_svg(data(sales) + bar * GrammarOfGraphics.sum + y(:revenue, scale = "log") +
                        color(:region) + nest()) "share of the total"
    @refuses nest(90) "takes no arguments"

    # A label at the center of its own region — what makes a packing readable
    # once the split is too wide for a legend to decode (2026-07-27). The label
    # layer needs no `x`: a packing places by region, Law 7's third relaxation.
    packed = render_svg(data(sales) + bar + y(:revenue) + color(:region) +
                        text + label(:product) + nest())
    # A mark's label carries `fill-opacity` and the legend's key entries do not —
    # the same discriminator `cells` uses one element over, and needed for the
    # same reason: the key spells out the very strings the labels draw, so
    # counting those would pass whether or not the mark drew anything.
    names = [l for l in split(packed, "\n")
             if startswith(strip(l), "<text") && occursin("fill-opacity", l)]
    @test !isempty(names)
    # Every drawn label sits inside a cell the bar drew, which is the property
    # that makes the mark worth having: the two marks read one packing, so a name
    # cannot land in a rectangle its own row did not get.
    boxes = cells(packed)
    for row in names
        lx = parse(Float64, split(split(row, "<text x=\"")[2], "\"")[1])
        @test any(b -> b[1] <= lx <= b[1] + b[3], boxes)
    end

    @refuses render_svg(data(sales) + bar + y(:revenue) + color(:region) +
                        text + label(:product) + style(nudge = "up") + nest()) "covers no point"
end

# ---------------------------------------------------------------------------
# Composition — separate plots arranged on one page (spec §11)
#
# `|` and `/` between two *plots* is a page; between a plot and `facet()` it is
# still a split. In Julia that distinction is literally multiple dispatch, which
# is the closest any of the four bindings comes to saying the design out loud.
#
# The engine's one rule does the rest: the same column on the same axis in two
# composed plots is one axis — one scale, one panel extent, drawn once.
# ---------------------------------------------------------------------------

@testset "plots compose onto a page, and a shared column is one axis" begin
    cars = Dict(
        "speed" => [4, 4, 7, 7, 8, 9, 10, 10, 10, 11, 11, 12, 12, 12, 12, 13, 13, 13,
                    13, 14, 14, 14, 14, 15, 15, 15, 16, 16, 17, 17, 17, 18, 18, 18,
                    18, 19, 19, 19, 20, 20, 20, 20, 20, 22, 23, 24, 24, 24, 24, 25],
        "dist" => [2, 10, 4, 22, 16, 10, 18, 26, 34, 17, 28, 14, 20, 24, 28, 26, 34,
                   34, 46, 26, 36, 60, 80, 20, 26, 54, 32, 40, 32, 40, 50, 42, 56, 76,
                   84, 36, 46, 68, 32, 48, 52, 56, 64, 66, 54, 70, 92, 93, 120, 85])
    scatter() = data(cars, name = "cars") + point + x(:speed) + y(:dist)
    top_hist() = data(cars, name = "cars") + bar * bin + x(:speed) + theme(height = 120)
    side_hist() = data(cars, name = "cars") + bar * bin + y(:dist) + theme(width = 120)

    page = top_hist() / (scatter() | side_hist())
    @test page isa Arrangement
    svg = render_svg(page)
    @test length(collect(eachmatch(r"<svg", svg))) == 4

    # The panels of the two plots sharing `speed` run over the same pixels — the
    # whole promise of a marginal plot, and the reason it is not just two plots.
    panels = [parse(Float64, m[1]) for m in eachmatch(
        r"<rect x=\"([0-9.]+)\" y=\"[0-9.]+\" width=\"[0-9.]+\"[^>]*fill=\"#f5f5f8\"", svg)]
    @test abs(panels[1] - panels[2]) < 0.01
    # And the shared axis is drawn once, by the plot nearest the edge it lives on.
    @test length(collect(eachmatch(r">Speed<", svg))) == 1

    # Unrelated plots are only arranged.
    apart = render_svg(scatter() | (data(cars, name = "cars") + bar * bin + x(:dist)))
    @test length(collect(eachmatch(r"<svg", apart))) == 3

    # `theme(width =, height =)` sizes the image alone and the cell composed.
    alone = render_svg(data(cars, name = "cars") + point + x(:speed) + y(:dist) +
                       theme(width = 400, height = 300))
    @test occursin("width=\"400\" height=\"300\"", alone)

    # And a *page* states its own size, which is the one sentence no cell can
    # write. Composed side by side, two plots divide the page's width and each
    # keep the whole of its height, so only the page can say how much that is.
    sized_page = render_svg((scatter() | scatter()) + theme(height = 310))
    @test occursin("width=\"800\" height=\"310\"", sized_page)
    @test occursin("width=\"800\" height=\"600\"", render_svg(scatter() | scatter()))

    @refuses theme(width = 10) "at least 40"

    # `theme(panel_width =, panel_height =)` is each panel's size, and the image
    # is what it takes to hold them: a legend widens the image, never the panel,
    # and composed, each plot keeps its panels' size.
    panel_sizes(svg) = [(parse(Float64, match(r" width=\"([0-9.]+)\"", m.match)[1]),
                         parse(Float64, match(r" height=\"([0-9.]+)\"", m.match)[1]))
                        for m in eachmatch(r"<clipPath id=\"[^\"]*\"><rect [^>]*>", svg)]
    image_width(svg) = parse(Float64, match(r" width=\"([0-9.]+)\"", svg)[1])
    sized_scatter() = data(cars, name = "cars") + point + x(:speed) + y(:dist) +
                      theme(panel_width = 300, panel_height = 200)
    sized_keyed() = data(cars, name = "cars") + point + x(:speed) + y(:dist) + color(:dist) +
                    theme(panel_width = 300, panel_height = 200)
    plain_svg, keyed_svg = render_svg(sized_scatter()), render_svg(sized_keyed())
    for svg in (plain_svg, keyed_svg, render_svg(sized_scatter() | sized_keyed()))
        got = panel_sizes(svg)
        @test !isempty(got) && all(abs(w - 300) < 0.5 && abs(h - 200) < 0.5 for (w, h) in got)
    end
    @test image_width(keyed_svg) > image_width(plain_svg) + 20
    @refuses theme(panel_width = 10) "at least 20"
    @refuses render_svg(sized_scatter() + theme(width = 500)) "cannot keep both"
    @refuses (scatter() | scatter()) + theme(panel_width = 200) "describes a panel"

    @refuses (scatter() | scatter()) | facet(:speed) "faceted an arrangement"
    @refuses (scatter() | scatter()) + title("Cars") "belongs to a plot"
    # The size is the only theme property whose subject is the figure. Every
    # other one describes a panel, and a page has none.
    @refuses (scatter() | scatter()) + theme(grid = "none") "describes a panel"
    @refuses (scatter() | scatter()) + theme("minimal") "describes a panel"
    @refuses (scatter() | scatter()) + theme(sketch = true) "describes a panel"
    tall(h) = data(cars, name = "cars") + point + x(:speed) + y(:dist) + theme(height = h)
    @refuses render_svg(((tall(500)) / (tall(500))) + theme(height = 600)) "makes 1020px; the arrangement has 600"
    # An ask is pixels: a page with no size of its own is as big as its plots ask,
    # the gap between them included, and plots side by side share one height.
    @test occursin("width=\"800\" height=\"620\"", render_svg((tall(300)) / (tall(300))))
    @refuses render_svg((tall(100)) | (tall(200))) "share one height"
end

@testset "partition — a hierarchy in columns, one ring per level" begin
    budget = Dict(
        :group => ["A", "A", "A", "B"],
        :item => ["p", "q", "q", "r"],
        :detail => ["", "deep", "also", ""],
        :amount => [4.0, 3.0, 3.0, 10.0],
    )
    sun = render_svg(data(budget, name = "budget") +
                     zone * partition(:group, :item, :detail) +
                     x(:amount) + color(:group) + polar())
    @test occursin("<path", sun)
    # The same sentence flat is the icicle — one coordinate space apart, which is
    # the whole derivation.
    icicle = render_svg(data(budget, name = "budget") +
                        zone * partition(:group, :item, :detail) +
                        x(:amount) + color(:group))
    @test occursin("<rect", icicle)
    @test sun != icicle
    # The second reader: `text` takes the center the same computation published.
    named = render_svg(data(budget, name = "budget") +
                       zone * partition(:group, :item, :detail) + x(:amount) +
                       text * partition(:group, :item, :detail) + label(:name) + polar())
    @test occursin(">deep<", named)

    # A label naming the weight prints each node's weight, not its place.
    amounts(s) = sort([parse(Float64, m.captures[1]) for m in eachmatch(r">([0-9.]+)<", s)])
    crossed = render_svg(data(budget, name = "budget") +
                         zone * partition(:group, :item; cross = true) + x(:amount) +
                         text * partition(:group, :item; cross = true) + label(:amount))
    @test amounts(crossed) == [4.0, 6.0, 10.0]
    nested = render_svg(data(budget, name = "budget") +
                        zone * partition(:group, :item) + x(:amount) +
                        text * partition(:group, :item) + label(:amount))
    @test amounts(nested) == [4.0, 6.0, 10.0, 10.0, 10.0]

    @refuses render_svg(data(budget, name = "budget") +
                        bar * partition(:group, :item) + x(:amount)) "no reading for a region"
    @refuses partition() "outermost first"
    mixed = Dict(:group => ["A", "A"], :item => ["", "p"], :amount => [5.0, 5.0])
    @refuses render_svg(data(mixed, name = "mixed") +
                        zone * partition(:group, :item) + x(:amount)) "value of its own"
end

@testset "flow — a magnitude laid through its stages" begin
    # Three marks read one layout: `ribbon` the bands, `zone` the slots, `text`
    # the names. The band is the renderer's first cubic curve, and two renders
    # of one sentence are one picture.
    voyage = Dict(
        :class => ["First", "First", "Third", "Third"],
        :survived => ["yes", "no", "yes", "no"],
        :n => [203.0, 122.0, 178.0, 528.0],
    )
    alluvial() = render_svg(data(voyage, name = "voyage") + y(:n) +
                            ribbon * flow(:class, :survived) + color(:class) +
                            zone * flow(:class, :survived) +
                            text * flow(:class, :survived) + label(:name))
    first_run = alluvial()
    @test occursin(" C ", first_run)
    @test occursin("<rect", first_run)
    @test occursin(">First<", first_run)
    @test first_run == alluvial()

    @refuses flow(:class) "at least two stage columns"
    # The endpoint clause the four bindings share. Julia could always spell
    # `:class`; what it lacked was the clause naming the example's own ends.
    let msg = try; flow(:class); "" catch e; e.msg end
        @test occursin("`:class` to its `:survived`", msg)
    end
    @refuses render_svg(data(voyage, name = "voyage") + y(:n) +
                        bar * flow(:class, :survived)) "no reading for that"
    @refuses render_svg(data(voyage, name = "voyage") + x(:class) +
                        ribbon * flow(:class, :survived)) "reorder `flow(...)`'s arguments"
    @refuses render_svg(data(voyage, name = "voyage") + y(:n) +
                        ribbon * flow(:class, :survived) + color(:n)) "needs a categorical"
end

@testset "network — a graph placed by its layout" begin
    trade = Dict(
        :exporter => ["Korea", "Korea", "Japan", "China"],
        :importer => ["Japan", "China", "China", "India"],
        :tons => [3.0, 4.0, 3.0, 2.0],
    )
    gsize = GrammarOfGraphics.size
    web() = render_svg(data(trade, name = "trade") +
                       edge * layout(:exporter, :importer) + opacity(:tons) +
                       point * layout(:exporter, :importer) + gsize(:degree) +
                       text * layout(:exporter, :importer) * repel + label(:name) +
                       network())
    first_run = web()
    @test occursin("<line", first_run)
    @test occursin(">Korea<", first_run)
    @test !occursin("tick", first_run)
    @test first_run == web()
    cube = render_svg(data(trade, name = "trade") +
                      edge * layout(:exporter, :importer) +
                      point * layout(:exporter, :importer) +
                      space(turn = 40, tilt = 20))
    @test first_run != cube
    @refuses render_svg(data(trade, name = "trade") +
                        edge * layout(:exporter, :importer) +
                        network(turn = 40, tilt = 20)) "in place of `network(turn = 40, tilt = 20)`"

    @refuses render_svg(data(trade, name = "trade") +
                        edge * layout(:exporter, :importer)) "network()"
    @refuses render_svg(data(trade, name = "trade") +
                        point + network()) "edge * layout(from, to)"
end

# The node table: `layout(:name)` with one column reads one row per node, placed
# by the edges. A row no edge names is drawn too, and an edge table's request
# carries no `node` key.
@testset "node table — one row per node, placed by the edges" begin
    trade = Dict(
        :exporter => ["Korea", "Korea", "Japan", "China"],
        :importer => ["Japan", "China", "China", "India"],
    )
    nations = Dict(
        :nation => ["Korea", "Japan", "China", "India", "Laos"],
        :region => ["East", "East", "East", "South", "South"],
        :people => [52.0, 125.0, 1410.0, 1430.0, 7.0],
    )
    gsize = GrammarOfGraphics.size
    web = render_svg(data(trade, name = "trade") + edge * layout(:exporter, :importer) +
                     data(nations, name = "nations") + point * layout(:nation) +
                     color(:region) + gsize(:people) +
                     data(nations, name = "nations") + text * layout(:nation) +
                     label(:nation) + network())
    @test occursin(">Laos<", web)
    @test occursin(">South<", web)
    wired, _ = GrammarOfGraphics.wire(data(trade, name = "trade") +
                                      edge * layout(:exporter, :importer) +
                                      data(nations, name = "nations") +
                                      point * layout(:nation) + network())
    @test Dict(String(k) => v for (k, v) in wired["layers"][2]["layout"]) ==
          Dict("node" => "nation")
    @test !haskey(wired["layers"][1]["layout"], "node") &&
          !haskey(wired["layers"][1]["layout"], :node)
    short = Dict(k => v[2:end] for (k, v) in nations)
    @refuses render_svg(data(trade, name = "trade") + edge * layout(:exporter, :importer) +
                        data(short, name = "short") + point * layout(:nation) +
                        network()) "(`Korea`)"
    @refuses render_svg(data(nations, name = "nations") + point * layout(:nation) +
                        network()) "which no layer names"
end

# Rows that join the same two nodes are drawn apart (ruled 2026-12-11): bowed by
# default, straight and side by side under `style(two_way = "parallel")`. A row
# alone between its nodes stays straight, and a request that does not set the
# setting carries no `two_way` key.
@testset "two-way rows — drawn apart, curved or parallel" begin
    pair = (exporter = ["China", "Germany", "Germany"],
            importer = ["Germany", "China", "France"])
    bows(svg) = length(collect(eachmatch(r"<path d=\"M[-0-9.]+,[-0-9.]+ Q", svg)))
    strokes(svg) = length(collect(eachmatch(r"<line [^>]*stroke-width=\"1.5\"", svg)))
    curved = render_svg(data(pair, name = "pair") + edge * layout(:exporter, :importer) +
                        network())
    @test (bows(curved), strokes(curved)) == (2, 1)
    parallel = render_svg(data(pair, name = "pair") + edge * layout(:exporter, :importer) +
                          style(two_way = "parallel") + network())
    @test (bows(parallel), strokes(parallel)) == (0, 3)
    wired, _ = GrammarOfGraphics.wire(data(pair, name = "pair") +
                                      edge * layout(:exporter, :importer) +
                                      style(arrow = "end") + network())
    st = wired["layers"][1]["style"]
    @test !haskey(st, "two_way") && !haskey(st, :two_way)
    @refuses style(two_way = "straight") "\"parallel\" (straight strokes side by side)"
    @refuses render_svg(data((a = [1.0, 2.0], b = [3.0, 4.0]), name = "ab") + path +
                        x(:a) + y(:b) + style(two_way = "parallel")) "joins no nodes"
end

@testset "cluster — the tree of merges, and the seriated tile plot" begin
    pantry = Dict(
        :food => ["rice", "rice", "lentils", "lentils",
                  "chicken", "chicken", "oats", "oats"],
        :nutrient => ["protein", "iron", "protein", "iron",
                      "protein", "iron", "protein", "iron"],
        :amount => [2.7, 0.8, 9.0, 3.3, 25.0, 2.6, 3.4, 1.8],
    )
    dendro() = render_svg(data(pantry, name = "pantry") +
                          path * cluster(:amount, over = :nutrient) + x(:food))
    first_run = dendro()
    @test occursin(">Distance<", first_run)
    @test Base.count("<polyline", first_run) == 3
    @test first_run == dendro()
    sideways = render_svg(data(pantry, name = "pantry") +
                          path * cluster(:amount, over = :nutrient) + y(:food))
    @test occursin(">Distance<", sideways)
    plain = render_svg(data(pantry, name = "pantry") + zone +
                       x(:food) + y(:nutrient) + color(:amount))
    sorted = render_svg(data(pantry, name = "pantry") +
                        zone * cluster(over = :nutrient) +
                        x(:food) + y(:nutrient) + color(:amount))
    @test plain != sorted

    @refuses render_svg(data(pantry, name = "pantry") +
                        path * cluster(:amount, over = :nutrient) + x(:food) +
                        y(:distance; scale = "log")) "every leaf is at distance 0"
    @refuses render_svg(data(pantry, name = "pantry") +
                        path * cluster(:amount, over = :nutrient) + x(:food) +
                        y(:distance; limits = (0, 1))) "leaves part of the tree outside"
    @refuses render_svg(data(pantry, name = "pantry") +
                        path * cluster(:amount, over = :nutrient) + x(:food) +
                        color(:food)) "`color(distance)` sets each stroke"
    @refuses render_svg(data(pantry, name = "pantry") +
                        path * cluster(:amount) + x(:food)) "`cluster(amount, over = nutrient)`"
    @refuses render_svg(data(pantry, name = "pantry") +
                        bar * cluster(:amount, over = :nutrient) +
                        x(:food)) "path * cluster"
    @refuses render_svg(data(pantry, name = "pantry") +
                        path * cluster(over = :nutrient) + x(:food)) "value column"
    @refuses render_svg(data(pantry, name = "pantry") +
                        path * cluster(:amount, over = :nutrient) +
                        x(:food) + y(:amount)) "y(distance, limits = "
    # The arrangement gives the shared axis the tree's order, so an `order()` on
    # it in another panel is refused, as the same two orders are inside one plot.
    @refuses render_svg((data(pantry, name = "pantry") +
                         path * cluster(:amount, over = :nutrient) + x(:food)) /
                        (data(pantry, name = "pantry") + zone + x(:food) + y(:nutrient) +
                         color(:amount) + order(:amount))) "orders that axis from its `cluster` tree"
end

@testset "partition(cross = true) is the mosaic" begin
    # One parameter apart from the icicle, and it buys the whole plot: the levels
    # turn across each other instead of running down one axis. The engine pins the
    # arithmetic; here that the sentence draws and that crossing is visible in the
    # output rather than silently ignored.
    counts = (decade = ["1950s", "1950s", "1960s", "1960s"],
              theme  = ["Heartbreak", "Love", "Heartbreak", "Love"],
              n      = [10.0, 10.0, 30.0, 40.0])
    mosaic = render_svg(data(counts, name = "counts") + x(:n) +
                        zone * partition(:decade, :theme; cross = true) + color(:theme))
    nested = render_svg(data(counts, name = "counts") + x(:n) +
                        zone * partition(:decade, :theme) + color(:theme))
    @test occursin("<rect", mosaic)
    @test mosaic != nested
    @test occursin(">1950s<", mosaic) && occursin(">Decade<", mosaic)
    @test !occursin("Share of column", mosaic)

    # The labeling idiom, carried over from the sunburst: a shallower partition
    # of the same table lands its nodes in the same columns.
    labeled = render_svg(data(counts, name = "counts") + x(:n) +
                          zone * partition(:decade, :theme; cross = true) + color(:theme) +
                          text * partition(:decade; cross = true) + label(:name))
    @test occursin(">1960s<", labeled)

    # The settable rule spans a setting across its geometry class, and `zone` joined
    # the closed-glyph fills on 2026-07-27 because a mosaic without cell edges is
    # one blob wherever two neighbors share a color. Refused until that day.
    edged = render_svg(data(counts, name = "counts") + x(:n) +
                       zone * partition(:decade, :theme; cross = true) + color(:theme) +
                       style(border_color = "white", border_size = 2))
    @test occursin("stroke=\"white\"", edged)
    @test !occursin("stroke=\"white\"", mosaic)
end

# ---------------------------------------------------------------------------
# A CategoricalArray declares the order of its categories
#
# CategoricalArrays is an `[extras]`, as SQLite is: it resolves under `Pkg.test()`
# and the package itself does not depend on it. `column_levels` finds the
# package's `levels` by the module's name, so the order is read without it.
# ---------------------------------------------------------------------------

const HAVE_CATEGORICAL = try
    @eval using CategoricalArrays
    true
catch
    false
end

@testset "a CategoricalArray declares the category order" begin
    if HAVE_CATEGORICAL
        axis(t) = [m.captures[1] for m in
                   eachmatch(r">(Low|Mid|High)</text>",
                             render_svg(data(t) + bar + x(Symbol("size")) + y(:value)))]
        levels_ = ["Low", "Mid", "High"]
        declared = (size = CategoricalArray(["Low", "High", "Mid"]; levels = levels_),
                    value = [1.0, 3.0, 2.0])
        plain = (size = ["High", "Low", "Mid"], value = [1.0, 3.0, 2.0])
        @test axis(declared) == levels_
        # The fallback it differs from, so the assertion above cannot pass vacuously.
        @test axis(plain) == ["High", "Low", "Mid"]
        # A `Dict{String,Any}` holds one when it is assigned later.
        loose = Dict{String,Any}("size" => ["High", "Low", "Mid"], "value" => [1.0, 3.0, 2.0])
        loose["size"] = CategoricalArray(loose["size"]; levels = levels_)
        @test axis(loose) == levels_
        # A declared order over numbers draws as categories.
        numbers = (year = CategoricalArray([2019, 2020, 2021]), sales = [3.0, 5.0, 4.0])
        text = (year = CategoricalArray(["2019", "2020", "2021"]), sales = [3.0, 5.0, 4.0])
        @test render_svg(data(numbers) + bar + x(:sales) + y(:year)) ==
              render_svg(data(text) + bar + x(:sales) + y(:year))
    else
        @info "SKIP: a CategoricalArray's order needs CategoricalArrays (an [extras])"
    end
end

# ---------------------------------------------------------------------------
# query() — the table that is not in memory
#
# The guard is the one that matters and it is the same in all four bindings: the
# *same sentence*, over a materialized table and over a query returning the same
# rows, must render byte-identical SVG. If those diverge, `query()` has stopped
# being a way of naming rows and become a second way of drawing them.
#
# SQLite and DBInterface are `[extras]`, so they resolve under `Pkg.test()` and
# not under a direct `julia test/runtests.jl`. The byte-identity half therefore
# skips when they are absent, exactly as R's skips without DBI — the package
# itself depends on neither, and `resolve_query` looks DBInterface up in the
# session rather than importing it.
# ---------------------------------------------------------------------------

const HAVE_DB = try
    @eval using SQLite, DBInterface
    true
catch
    false
end

@testset "query() — a table that lives in a database" begin
    rows = (status  = ["open", "shipped", "shipped", "closed", "open", "refunded"],
            revenue = [120.0, 240.5, 95.25, 310.75, 60.0, 45.0])
    frame = Dict("status" => collect(rows.status), "revenue" => collect(rows.revenue))

    if HAVE_DB
        db = SQLite.DB()
        DBInterface.execute(db, "CREATE TABLE orders (status TEXT, revenue REAL)")
        for (s, r) in zip(rows.status, rows.revenue)
            DBInterface.execute(db, "INSERT INTO orders VALUES (?, ?)", (s, r))
        end
        sql = "SELECT status, revenue FROM orders"

        for (label, sentence) in [
            ("point with two positions", t -> t + point + x(:revenue) + y(:status)),
            ("bar * count",              t -> t + bar * count + x(:status)),
            ("bar with a mapped color",
                t -> t + bar + x(:status) + y(:revenue) + color(:status)),
        ]
            from_table = render_svg(sentence(data(frame, name = "orders")))
            from_query = render_svg(sentence(query(db, sql, name = "orders")))
            @test from_table == from_query
        end
    else
        @info "SKIP: query() byte-identity needs SQLite and DBInterface (both [extras])"
    end

    # The query does not run when the sentence is written. An eager query would
    # foreclose pushing the transform down, since the planner has to see the
    # whole sentence before it knows what to ask the database for.
    lazy = query(nothing, "SELECT nonsense FROM nowhere", name = "orders")
    @test lazy.frames["orders"] isa GrammarOfGraphics.Query

    # `query("SELECT ...")` is the mistake `data()` invites, that atom taking one
    # argument. All four bindings answer it with the fix rather than the host
    # language's own arity error — here Julia's `MethodError`.
    err = try; query("SELECT 1"); catch e; e; end
    @test err isa GogError
    @test occursin("connection first", sprint(showerror, err))

    err = try; query(nothing, 123); catch e; e; end
    @test err isa GogError
    @test occursin("SELECT as text", sprint(showerror, err))
end

@testset "parentheses group plots, never marks" begin
    # `+` with a Plot on its right keeps the table and returns, which is right for
    # a bare `data(df)` and silent loss for `(data(df) + point + area)`: the marks
    # inside stopped existing and the plot rendered as though they were never
    # named. That is the dropped binding §12 forbids, and a sub-expression that
    # means one thing alone and nothing in context breaks Law 6.
    note = Dict("x" => [2.0], "y" => [5.0])
    base() = data(df, name = "df") + x(:x) + y(:y) + line

    @refuses base() + (data(note, name = "note") + point + area) "a `data()` do not group marks"
    @refuses base() + (data(note, name = "note") + point + area) "note"
    @refuses base() + (data(note, name = "note") + point + area) "`|` and `/`"

    # Not only marks: a position or a title inside the parentheses was dropped too.
    # With no mark inside, the refusal names none.
    @refuses base() + (data(note, name = "note") + x(:x)) "a `data()` do not group the parts of a plot"
    @refuses base() + (data(note, name = "note") + title("hi")) "a `data()` do not group the parts of a plot"

    # A bare `data()` carries nothing, so it still joins mid-sentence.
    seq = base() + data(note, name = "note") + point
    @test length(seq.spec["layers"]) + (seq.current_layer === nothing ? 0 : 1) == 2

    # Composition is what this refusal must not break.
    @test (data(df, name = "df") + point + x(:x) + y(:y)) |
          (data(df, name = "df") + line + x(:x) + y(:y)) isa Arrangement
    @test (data(df, name = "df") + point + x(:x) + y(:y)) /
          (data(df, name = "df") + line + x(:x) + y(:y)) isa Arrangement
end

# --- gog_table(): the manual's tables, without a CSV reader to copy ----------
#
# Binding plumbing rather than a word of the grammar, which is why
# `book/check_vocabulary.R` excludes it from the kernel block beside
# `render_svg`. The offline checks always run; the fetch is guarded, because a
# suite has to pass on a laptop with no network.
@testset "gog_table" begin
    @test GrammarOfGraphics.BOOK_DATA_URL ==
          "https://psychometrician.github.io/gog-book/data/"

    # The manual's list of what it declares about its tables' columns, which
    # gog_table() applies so a table's name alone reads it as the manual draws it:
    # tab-separated table, column, kind, and an order's levels. Every column listed
    # is read as text first; an order carries `levels`, a date becomes a `Date`, a
    # date-time a `DateTime`, and an empty cell is missing. A kind this version
    # does not know, another table and a carriage return are passed over. The same
    # block in all four bindings.
    listing = ["gm_eras\tera\ttext", "gm_eras\tera\torder\t1957\t2007",
               "sessions\tsession\ttext\r", "sessions\tday\tdate",
               "monitoring\tat\tdatetime", "gm_eras\tera\tfuture"]
    @test GrammarOfGraphics._text_columns(listing, "gm_eras") == ["era"]
    @test GrammarOfGraphics._text_columns(listing, "sessions") == ["session", "day"]
    @test isempty(GrammarOfGraphics._text_columns(listing, "census"))
    typed = GrammarOfGraphics._apply_column_types(
        Dict{String,Any}("era" => ["2007", "1957", ""], "day" => ["2024-01-05", ""],
                         "at" => ["2024-03-04 06:00:00"]),
        vcat(GrammarOfGraphics._types_for(listing, "gm_eras"),
             GrammarOfGraphics._types_for(listing, "sessions"),
             GrammarOfGraphics._types_for(listing, "monitoring")))
    @test isequal(collect(typed["era"]), ["2007", "1957", missing])
    @test typed["era"].levels == ["1957", "2007"]
    @test typed["day"][1] == Dates.Date(2024, 1, 5) && ismissing(typed["day"][2])
    @test Dates.hour(typed["at"][1]) == 6

    raw = ["1" "01" "x"; "2" "02" "y"]
    typed = GrammarOfGraphics._columns(raw, ["n", "s", "w"], ["s"])
    @test typed["n"] == [1.0, 2.0]          # every value a number, so numbers
    @test typed["s"] == ["01", "02"]        # named in `text`, so left alone
    @test typed["w"] == ["x", "y"]          # not numbers, so text
    # A number of 17 digits is read as the double its text names, as R's reader on
    # a machine with no long double did not (ruled 2026-12-14). The same three
    # values in all four bindings, compared bit for bit.
    exact = GrammarOfGraphics._columns(["247.00854689646334"; "921.0245046817163"; "NA";
                                        "-187.46136642128138";;], ["a"], String[])["a"]
    @test isequal([ismissing(v) ? missing : reinterpret(UInt64, v) for v in exact],
                  [0x406ee0460424195b, 0x408cc8322f82b490, missing, 0xc0676ec383835c09])

    # A non-string name is gog's sentence, not a bare `MethodError` — the same
    # words the other three bindings use, and no network is touched to say them.
    @refuses gog_table(3) "one table name"

    # The near-miss rule, tested where it is deterministic. The list is written
    # here rather than fetched, so this says what the rule does and not what the
    # site currently holds — and it runs on a laptop with no network.
    #
    # The rule is the engine's `nearest_color`: within two edits, and fewer edits
    # than the candidate has letters. The last two probes are the ones that
    # matter, because a suggestion rule is judged by what it declines to say.
    # `penguins` is nothing like any of these, and `gm` is short enough that a
    # loose rule would match half the list.
    known = ["gapminder_2007", "gapminder_asia", "gm_all", "winds", "medals"]
    @test GrammarOfGraphics._nearest_table("gapminder2007", known) == "gapminder_2007"
    @test GrammarOfGraphics._nearest_table("Gapminder_2007", known) == "gapminder_2007"
    @test GrammarOfGraphics._nearest_table("gapmidner_2007", known) == "gapminder_2007"
    @test GrammarOfGraphics._nearest_table("wind", known) == "winds"
    @test GrammarOfGraphics._nearest_table("penguins", known) === nothing
    @test GrammarOfGraphics._nearest_table("gm", known) === nothing
    # No list to read from is the offline case, and it must not be an error.
    @test GrammarOfGraphics._nearest_table("gapminder2007", String[]) === nothing

    # `Base.min` is spelled out inside `_edit_distance` because this package
    # exports `min` as a transform, and the bare name inside the module is the
    # atom. It resolved to the wrong function rather than failing to compile, so
    # the distance is checked against a value and not only against a suggestion.
    @test GrammarOfGraphics._edit_distance("kitten", "sitting") == 3
    @test GrammarOfGraphics._edit_distance("winds", "winds") == 0

    # The two sentences, in full. All four bindings print these words exactly, so
    # a change here is a change every reader of the manual sees four times.
    @test GrammarOfGraphics._unknown_table("gapminder2007", known) ==
          "gog: there is no table called \"gapminder2007\". " *
          "Did you mean \"gapminder_2007\"?"
    @test GrammarOfGraphics._unknown_table("penguins", known) ==
          "gog: there is no table called \"penguins\". The table names are " *
          "listed in the book's data chapter: " *
          "https://psychometrician.github.io/gog-book/book-data.html"

    # The old name is gone rather than deprecated, and this is the assertion
    # that keeps it gone. Both doors have to stay shut: the method could survive
    # in the module and the `export` line could still name it, and either would
    # put two spellings of one function back in the vocabulary quietly.
    @test !isdefined(GrammarOfGraphics, :book_table)
    @test !(:book_table in names(GrammarOfGraphics))

    fetched = try
        gog_table("gapminder_2007")
    catch err
        @info "SKIP: gog_table() live fetch" err = typeof(err)
        nothing
    end
    if fetched !== nothing
        @test length(fetched["country"]) == 142
        @test eltype(fetched["gdp"]) <: Real
        @test eltype(fetched["continent"]) <: AbstractString

        # A name the site does not have. Guarded with the fetch above, because
        # it takes the same network — and it is the assertion the whole refusal
        # exists for: before it, Julia threw `RequestError`, which names neither
        # the table nor the fix and which a `catch err; err isa GogError` does
        # not catch. Only reached when the network is up, so the rule itself is
        # checked offline above.
        @refuses gog_table("gapminder2007") "gapminder2007"
    end
    # -----------------------------------------------------------------------
    # brush — the selection
    #
    # Four claims, and the second is the one the whole feature rests on: a plot
    # that names no brush must be exactly the plot it was before selection
    # existed.
    # -----------------------------------------------------------------------
end

@testset "brush" begin
    d = Dict("v" => [1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
             "w" => [2.0, 4.0, 1.0, 5.0, 3.0, 6.0],
             "kind" => ["a", "a", "b", "b", "c", "c"])
    svg = render_svg(data(d; name = "bt") + point + x(:v) + y(:w) +
                     brush(:v, at = (2.5, 4.5)))
    @test occursin("<g opacity=\"0.150\">", svg)
    # A brush highlights; it never removes rows. That is what separates it
    # from `limits`, and it is the claim a reader is most likely to test.
    @test length(collect(eachmatch(r"<circle", svg))) == 6

    plain = render_svg(data(d; name = "bt") + point + x(:v) + y(:w))
    @test !occursin("data-gog-panel", plain)
    @test !occursin("<g opacity=", plain)

    cat = render_svg(data(d; name = "bt") + point + x(:v) + y(:w) +
                     brush(:kind, at = "b"))
    @test occursin("<g opacity=\"0.150\">", cat)

    # A shape `bounds` places is still one row, so a brush reaches it: the one
    # zone and the one whisker outside the bound are pushed back.
    spans_b = Dict("lo" => [1.0, 3.0, 6.0], "hi" => [2.0, 5.0, 8.0], "g" => ["a", "b", "c"])
    dimmed(s) = split(split(s, "<g opacity=\"0.150\">")[2], "</g>")[1]
    z = render_svg(data(spans_b; name = "spb") + zone * bounds(:lo, :hi) +
                   brush(:lo, at = (0.0, 4.0)))
    @test length(collect(eachmatch(r"<rect", dimmed(z)))) == 1
    w = render_svg(data(spans_b; name = "spb") + interval * bounds(:lo, :hi) + x(:g) +
                   brush(:lo, at = (0.0, 4.0)))
    @test length(collect(eachmatch(r"<line", dimmed(w)))) == 3

    line_msg = try
        render_svg(data(d; name = "bt") + line + x(:v) + y(:w) +
                   brush(:v, at = (2.0, 4.0)))
        ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("one shape through many rows", line_msg)
    # Every layer that draws one row per shape is named, an `interval` under
    # `bounds` with its transform, and `group()` is not: a grouped line is refused
    # the same way, so the advice could not be followed.
    @test occursin("`point`, `bar`, `text`, `rule`, `zone`, `interval * bounds` and `ribbon * flow`", line_msg)
    @test !occursin("group()", line_msg)
    area_msg = try
        render_svg(data(d; name = "bt") + area + x(:v) + y(:w) + brush(:v, at = (2.0, 4.0)))
        ""
    catch e
        sprint(showerror, e)
    end
    @test startswith(area_msg, "gog: an `area` draws")

    @test_throws GogError brush(:v, at = (1, 2, 3))
end

# A composed page of cubes carries the engine. A `Arrangement` writes its list as
# `cells`, and this check read only `plots`, so it answered false for every
# composition of 3-D plots and shipped no engine: the page drew perfectly and
# would not turn. Python had the same gap; R and JavaScript read both spellings,
# which is what made two bindings look right while two were not.
@testset "a composed page of cubes carries the engine" begin
    t = (a = [1.0, 2.0], b = [1.0, 2.0], c = [1.0, 2.0])
    cube() = data(t) + point + x(:a) + y(:b) + z(:c) + space()
    spec, _ = GrammarOfGraphics.wire(cube() | cube())
    @test GrammarOfGraphics.needs_engine(spec)
    @test GrammarOfGraphics.needs_engine(spec["cells"][1])
    @test !GrammarOfGraphics.needs_engine(Dict("cells" => [Dict("layers" => [])]))
end

# The interactive block must reach the browser intact. Not reachable by comparing
# SVG: that path is the CLI's and is perfect, while the browser gets a separate
# payload nothing checked. A `data:` module import is refused by a
# content-security policy, silently, because a blocked import throws nothing.
@testset "interactive block is policy-safe" begin
    t = Dict("gdp" => [1000.0, 20000.0, 40000.0], "life" => [50.0, 70.0, 80.0])
    p = data(t; name = "t") + point + x(:gdp) + y(:life) +
        brush(:gdp, at = [2000, 30000])
    block = svg_block(render_svg(p), p)

    # No browser engine is the normal state in CI, and there is nothing to assert
    # about an engine that was never built. The finder is asked, not the block: a
    # copy without the engine still writes the view's script, so a script proves
    # nothing about the engine.
    if GrammarOfGraphics.find_wasm_assets() === nothing
        @info "SKIP: browser engine not built, so the interactive block cannot be checked"
    else
        @test !occursin("data:text/javascript", block)
        @test !occursin("data:application/wasm", block)
        @test !occursin("from \"./view.js\"", block)
        @test occursin("function mountView", block)   # the module is here, inline
        @test occursin("{ base64: \"", block)        # the engine travels as text
    end
end

# A copy with `view.js` and no browser engine wrote no block at all, because the
# block asked for the engine first, so every plot lost its zoom, fit, grab and
# save buttons, flat plots included. Now each plot gets the view alone, and a
# plot that needs the engine stays still beside its buttons.
@testset "with no browser engine, every plot keeps its view buttons" begin
    t = (a = [1.0, 2.0, 3.0], b = [2.0, 1.0, 3.0], c = [3.0, 2.0, 1.0])
    flat = data(t) + point + x(:a) + y(:b)
    for p in (flat, flat + brush(:a, at = [1, 2]), flat + z(:c))
        block = GrammarOfGraphics.interactive_block(p, "gog-noengine"; assets = nothing)
        @test occursin("mountView(\"gog-noengine\");", block)
        @test occursin("function mountView", block)
        # No engine, so nothing is mounted on it and no table is carried for it.
        @test !occursin("mount(\"gog-noengine\", ", block)
        @test !occursin("base64: \"", block)
    end
end

# A plain plot names the row under the pointer.
#
# A plot whose marks are its rows carries its table into the page and names the
# row the pointer is on, with no engine and no `brush()`. The engine says which
# plots those are, in the drawing: a frame marked `data-gog-place="row"`, written
# only when the page block asks for it, so a saved file stays the same bytes.
# Only the columns the sentence names travel, and a table over 20,000 rows does
# not travel at all.
@testset "a plain plot names the row under the pointer, and carries only what it names" begin
    t = (a = [1.0, 2.0, 3.0], b = [2.0, 1.0, 3.0], email = ["x@y", "z@w", "q@r"])
    p = data(t) + point + x(:a) + y(:b)
    block = GrammarOfGraphics.html_of(p)
    @test occursin("mountReadout(\"gog-", block)
    @test occursin("data-gog-select=\"none\"", block)
    @test !occursin("x@y", block)
    @test !occursin("base64: \"", block)
    # The file written to disk has no frame: the pointer is the page's request.
    @test !occursin("data-gog-panel", render_svg(p))
    # Where a mark is not a row, nothing is carried: a count, a polar plot, a line.
    for q in (data(t) + bar * bin + x(:a),
              data(t) + point + x(:a) + y(:b) + polar,
              data(t) + line + x(:a) + y(:b))
        @test !occursin("mountReadout(\"gog-", GrammarOfGraphics.html_of(q))
    end
    # The limit is the engine's, counted on the table.
    rows(n) = data((a = Float64.(1:n), b = Float64.((1:n) .% 7))) + point + x(:a) + y(:b)
    @test occursin("mountReadout(\"gog-", GrammarOfGraphics.html_of(rows(20000)))
    @test !occursin("mountReadout(\"gog-", GrammarOfGraphics.html_of(rows(20001)))
end

# A moved mark names the row under the pointer (ruled 2026-12-14). A mark
# `jitter`, `dodge`, `stack` or `repel` moved stands where only the engine knows,
# so a page drawing writes where each one went and marks the frame `moved`, and
# the block carries the table as it does for marks at their values. `card()` is
# accepted there, and a saved file stays the same bytes, with no frame and no
# place.
@testset "a moved mark names the row under the pointer, and a saved file is unchanged" begin
    t = (g = ["a", "a", "b", "b"], s = ["p", "q", "p", "q"], v = [1.0, 2.0, 3.0, 4.0],
         u = [4.0, 1.0, 3.0, 2.0], name = ["wren", "xena", "yuri", "zane"])
    for q in (data(t) + point * jitter + x(:g) + y(:v),
              data(t) + point * dodge + x(:g) + y(:v),
              data(t) + bar * stack + x(:g) + y(:v) + color(:s),
              data(t) + bar * dodge + x(:g) + y(:v) + color(:s),
              data(t) + text * repel + x(:u) + y(:v) + label(:name))
        block = GrammarOfGraphics.html_of(q + card(:name))
        @test occursin("mountReadout(\"gog-", block)
        @test occursin("data-gog-place=\"moved\"", block) && occursin("data-gog-at=", block)
        @test occursin("\"xena\"", block)
        @test !occursin("data-gog-", render_svg(q))
    end
end

# Two cells that place the same two columns left the page no way to tell which
# plot drew a panel, so a pointer in the second named the first cell's rows
# (ruled 2026-12-14). A page drawing numbers each panel's cell, in the order the
# cells are written; a saved file stays the same bytes.
@testset "each cell of a page names itself on its frames, and a saved file is unchanged" begin
    t = (a = [1.0, 5.0, 9.0], b = [1.0, 5.0, 9.0], name = ["ann", "bob", "cy"])
    u = (a = [1.0, 9.0], b = [1.0, 9.0], name = ["dee", "eve"])
    page = (data(t) + point + x(:a) + y(:b) + card(:name)) |
           (data(u) + point + x(:a) + y(:b) + card(:name))
    block = GrammarOfGraphics.html_of(page)
    @test [m.match for m in eachmatch(r"data-gog-cell=\"\d+\"", block)] ==
          ["data-gog-cell=\"0\"", "data-gog-cell=\"1\""]
    @test occursin("\"eve\"", block)
    @test !occursin("data-gog-cell", render_svg(page))
end

# `card()` adds columns to the card and draws nothing (ruled 2026-12-04). Its
# columns travel to the page, a still picture is the same bytes, a plain request
# sends no `card` key, naming a card carries a table past the row limit, as
# `brush` does, and what can never appear is refused.
@testset "card() adds columns to the card and draws nothing" begin
    t = (a = [1.0, 2.0, 3.0], b = [2.0, 1.0, 3.0], email = ["x@y", "z@w", "q@r"],
         name = ["one", missing, "three"])
    plain = data(t) + point + x(:a) + y(:b)
    carded = plain + card(:name)
    @test render_svg(carded) == render_svg(plain)
    block = GrammarOfGraphics.html_of(carded)
    @test occursin("mountReadout(\"gog-", block) && occursin("\"three\"", block)
    @test !occursin("x@y", block)
    @test (plain + card(:name) + card(:email)).spec["card"] == ["name", "email"]
    @test !haskey(plain.spec, "card")
    n = 20001
    over = data((a = Float64.(1:n), b = Float64.((1:n) .% 7), k = Float64.(1:n))) +
           point + x(:a) + y(:b) + card(:k)
    @test occursin("mountReadout(\"gog-", GrammarOfGraphics.html_of(over))
    @test_throws GogError card()
    @test_throws GogError card("name")
    @test_throws GogError card(:name; at = 1)
    @test_throws GogError render_svg(data(t) + line + x(:a) + y(:b) + card(:name))
    @test_throws GogError render_svg(plain + card(:nam))
    # A plot drawn by rules alone has one position, and the page finds a row by
    # two, so it shows no card (ruled 2026-12-08); a layer with both is the way out.
    said = try
        render_svg(data(t) + rule + x(:a) + card(:name)); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("a `rule` has one position", said)
    @test occursin("<svg", render_svg(data(t) + rule + x(:a) + point + x(:a) + y(:b) + card(:name)))
end


# The engine beside the package is the package's own.
#
# Eight declarations agreeing says nothing about the binary that draws. They are
# separate artifacts and they went out of step exactly once it mattered: a
# package carried an engine a whole release behind its own manifest, and nothing
# in this repository could see it. Not the version guard, which reads files; not
# the parity harness, which drew all 740 sentences of the manual through both
# engines and found them identical, because two builds a patch apart agree on
# every sentence that did not change between them. Bytes cannot answer it
# either: an engine compiled inside an installed package hashes differently from
# the same sources built in a checkout, because the build path travels in the
# binary.
#
# The version is read out of `Project.toml` with a regular expression rather
# than with `TOML`, to keep the test environment free of a dependency the
# package itself does not carry, and `pkgversion` needs Julia 1.9 while this
# package supports 1.6.
@testset "engine version" begin
    declared = only(match(r"^version *= *\"([^\"]+)\""m,
                          read(joinpath(@__DIR__, "..", "Project.toml"), String)).captures)

    engine = find_gog_cli()

    # `devnull` on stdin is not tidiness. An engine older than the flag does not
    # reject `--version`; it ignores the argument and blocks reading stdin
    # forever, since stdin is how a plot arrives. The obvious spelling of this
    # check hangs on exactly the engine it exists to catch.
    reported = strip(read(pipeline(`$engine --version`, stdin = devnull), String))

    @test occursin(r"^\d+\.\d+\.\d+", reported)
    if occursin(r"^\d+\.\d+\.\d+", reported)
        @test reported == declared
    else
        @info "the engine cannot say which version it is; rebuild it" engine reported
    end
end

@testset "a page of tables the binding had to name itself" begin
    # Julia cannot read the name a table was bound to, so the binding invents
    # `data` for every one. That name is its own and means nothing to the
    # author, so on a page the second gives way rather than colliding — the same
    # rule a plot of two tables already follows.
    left = Dict{String,Any}("x" => [1.0, 2.0], "y" => [3.0, 4.0])
    right = Dict{String,Any}("x" => [3.0, 4.0], "y" => [5.0, 6.0])

    bare = (data(left) + point + x(:x) + y(:y)) | (data(right) + point + x(:x) + y(:y))
    named = (data(left, name = "one") + point + x(:x) + y(:y)) |
            (data(right, name = "two") + point + x(:x) + y(:y))
    @test length(bare.frames) == 2
    # The picture is the test: a rename that pointed both cells at one table
    # would draw too, and only this catches that.
    @test render_svg(bare) == render_svg(named)

    # A name the author wrote still cannot be moved.
    @test_throws GogError (data(left, name = "s") + point + x(:x) + y(:y)) |
                          (data(right, name = "s") + point + x(:x) + y(:y))
end

@testset "a refused plot leaves an existing file alone" begin
    # `save()` used to open the destination before it knew the render had
    # succeeded, and opening for writing truncates — so a refusal emptied
    # whatever was already there. A refusal must cost nothing on disk.
    gm = Dict{String,Any}("gdp" => [1.0, 2.0, 3.0], "life" => [4.0, 5.0, 6.0])
    good = data(gm) + point + x(:gdp) + y(:life)
    bad = data(gm) + point + x(:gdp) + y(:life) + palette("okabe")   # nothing maps color

    path = joinpath(mktempdir(), "plot.svg")
    save_svg(good, path)
    before = read(path, String)
    @test !isempty(before)

    @test_throws GogError save_svg(bad, path)
    @test read(path, String) == before
    # `save()` is retired for `save_svg()`. It refuses, naming the call that
    # replaces it with the reader's own path, and it writes nothing either.
    @refuses save(good, path) "`save()` is retired: `save_svg(p, \"$path\")`"
    @test read(path, String) == before
end

@testset "a refusal in a notebook cell reads as the message, not as a crash" begin
    # Thrown at the frontend, a refusal arrives as twenty-odd frames of
    # `limitstringmime` and `eventloop`, with the one useful line buried. The
    # display hooks show it instead; `render_svg` still throws, so a script and
    # every check that reads an exit code are unaffected.
    frame = Dict{String,Any}("gdp" => [1.0, 2.0], "life" => [3.0, 4.0])
    refused = data(frame) + point + x(:gdp) + y(:life) + palette("okabe")
    drawn = data(frame) + point + x(:gdp) + y(:life)

    html = repr("text/html", refused)
    @test occursin("palette()", html)
    @test !occursin("<div", html)
    # The message contains `color(<column>)`, so an unescaped `<` would be eaten
    # as a tag and the reader would lose the half naming the fix.
    @test occursin("&lt;column&gt;", html)

    # The SVG form answers the question it was asked: a host wanting a picture
    # is handed one, carrying the message.
    svg = repr("image/svg+xml", refused)
    @test startswith(svg, "<svg")
    @test occursin("palette()", svg)

    @test startswith(repr("text/html", drawn), "<div")
    @test_throws GogError render_svg(refused)

    # IJulia asks for the SVG form and then the HTML one, so every note printed
    # twice under one cell. Under IJulia the SVG form is quiet and the HTML form
    # prints them once; anywhere else the SVG form is the only one asked for, so
    # it still prints them.
    noted = data((a = [1.0, 1.0, 2.0], b = [1.0, 2.0, 3.0])) + line + x(:a) + y(:b)
    printed(f) = mktemp() do path, io
        redirect_stderr(f, io)
        flush(io)
        read(path, String)
    end
    @test occursin("share one value", printed(() -> GrammarOfGraphics.draw_svg(noted)))
    @test isempty(printed(() -> GrammarOfGraphics.draw_svg(noted; quiet = true)))
    @test GrammarOfGraphics.in_ijulia() === false
    @test occursin("share one value",
                   printed(() -> show(IOBuffer(), MIME("image/svg+xml"), noted)))
end

# ---------------------------------------------------------------------------
# range() — the band's two ends, as quantile probabilities
# ---------------------------------------------------------------------------

@testset "range takes a quantile band" begin
    frame = (g = fill("a", 10), v = Float64.(1:10))
    band = render_svg(data(frame) + interval * range(0.25, 0.75) + x(:g) + y(:v))
    whole = render_svg(data(frame) + interval * range + x(:g) + y(:v))
    @test band != whole
    # 1..10 by type 7: Q1 = 3.25 and Q3 = 7.75, the numbers `quantile` returns.
    @test occursin(">4</text>", band)
    @test !occursin(">10</text>", band)
    # Bare `range` is the whole group, which is what it has always drawn.
    @test occursin(">10</text>", whole)

    @test_throws GogError range(0.5, 1.5)
    @test_throws GogError range(-0.1)
    @test_throws GogError range("a")
    @test_throws GogError range(0.25, 0.75, 0.9)
    @test_throws GogError render_svg(
        data(frame) + interval * range(0.75, 0.25) + x(:g) + y(:v))
end

# ---------------------------------------------------------------------------
# deviation and quantile — the family's two newest members
# ---------------------------------------------------------------------------

# standard_error is deviation divided by the square root of the group's size. On a
# group of four, two standard errors are one standard deviation exactly, so the two
# sentences draw the same picture: a measured value, not just a different one.
@testset "standard_error is the spread over the square root of n" begin
    four = (g = fill("a", 4), v = Float64[2, 4, 4, 7])
    # The strokes and dots, since the accessible name names each transform.
    drawn(svg) = [m.match for m in eachmatch(r"<(?:line|circle) [^>]*>", svg)]
    se2 = render_svg(data(four) + interval * standard_error(2) + x(:g) + y(:v))
    @test drawn(se2) == drawn(render_svg(data(four) + interval * deviation + x(:g) + y(:v)))
    se1 = render_svg(data(four) + interval * standard_error + x(:g) + y(:v))
    @test se1 != se2
    @test se1 != render_svg(data(four) + interval * confidence + x(:g) + y(:v))
    @test_throws GogError standard_error(0)

    # A whisker looks the same for every statistic, so a plot with no caption
    # says which one it draws, and its accessible name ends with the same words.
    # A written caption replaces them; `caption(false)` leaves the picture
    # without one but the name still says it.
    said = "Mean ± 2 standard errors"
    caption_of(svg) = [m.captures[1] for m in eachmatch(r"text-anchor=\"start\">([^<]*)<", svg)]
    se = data(four) + interval * standard_error(2) + x(:g) + y(:v)
    @test caption_of(render_svg(se)) == [said]
    off = render_svg(se + caption(false))
    @test isempty(caption_of(off))
    @test occursin(". $said\"", off)
    @test caption_of(render_svg(se + caption("Source: a lab"))) == ["Source: a lab"]
    @test caption(false).fields[:value] == ""
    @test_throws GogError caption(true)
end

@testset "a block joins any plot and means the same in each" begin
    # Atoms joined with no table make a block. It draws exactly what the same
    # atoms written out draw, a palette at its head is the plot's wherever it is
    # joined, and a channel or `style()` before its first mark is refused.
    flowers = (species = repeat(["setosa", "versicolor", "virginica"], inner = 3),
               petal_length = [1.4, 1.3, 1.5, 4.7, 4.5, 4.9, 6.0, 5.1, 5.9])
    house = theme("bw") + palette("okabe") + caption("Mean and 95% confidence interval.")
    base() = data(flowers, name = "flowers") + bar * mean + interval * confidence +
             x(:species) + y(:petal_length) + color(:species)
    @test render_svg(base() + house) ==
          render_svg(base() + theme("bw") + palette("okabe") +
                     caption("Mean and 95% confidence interval."))
    @test render_svg(base() + (palette("okabe") + theme("bw"))) ==
          render_svg(data(flowers, name = "flowers") + palette("okabe") + theme("bw") +
                     bar * mean + interval * confidence + x(:species) + y(:petal_length) +
                     color(:species))
    dots() = data(flowers, name = "flowers") + point + x(:species) + y(:petal_length)
    @test render_svg(dots() + (point * mean + color(:species) + style(size = 4))) ==
          render_svg(dots() + point * mean + color(:species) + style(size = 4))
    @test occursin("block of 3 atoms", sprint(show, house))
    @refuses color(:species) + point "comes before any mark in this block"
    @refuses theme("bw") + style(size = 3) "comes before any mark in this block"
    @refuses theme("bw") + data(flowers) "cannot be part of a block"
    # Parentheses around `point | facet(:g)` make a block holding a facet, which the
    # other three refuse too (2026-12-24). `/` groups before `+`, so the same atoms
    # written with it are the sentence itself.
    @refuses point + facet(:species) "a facet splits a whole plot"
    @refuses dots() + (point | facet(:species)) "a facet splits a whole plot"
    @test render_svg(dots() + point / facet(:species)) == render_svg((dots() + point) / facet(:species))
    @refuses render_svg(house) "this is a block"
    @refuses (dots() | dots()) + house "Join it to each plot"
end

@testset "a rule marks each group's mean, or one mean across the panel" begin
    # Beside a category, a short line at each group's mean across its slot; with
    # one number alone, one line across the panel (2026-12-21). Placed by the
    # category alone, the mean has no number and is refused toward one.
    trial = (dose = ["low", "low", "low", "high", "high", "high"],
             growth = [4.2, 5.0, 4.6, 7.1, 6.5, 6.9])
    strokes(svg) = collect(eachmatch(r"<line [^>]*stroke-linecap=\"round\"[^>]*>", svg))
    @test length(strokes(render_svg(data(trial) + x(:dose) + y(:growth) + point + rule * mean))) == 2
    @test length(strokes(render_svg(data(trial) + x(:dose) + point + y(:growth) +
                                    rule * mean + y(:growth)))) == 1
    said = try
        render_svg(data(trial) + y(:growth) + point + x(:dose) + rule * mean + x(:dose)); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("no number to compute", said)
    said = try
        render_svg(data(trial) + x(:dose) + y(:growth) + rule * bin); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("`mean`, `median`, `sum`", said)
end

@testset "deviation bands the spread, quantile needs its probability" begin
    frame = (g = fill("a", 8), v = Float64[2, 4, 4, 4, 5, 5, 7, 9])
    one_sd = render_svg(data(frame) + interval * deviation + x(:g) + y(:v))
    two_sd = render_svg(data(frame) + interval * deviation(2) + x(:g) + y(:v))
    @test one_sd != two_sd
    # A spread band and the mean's interval are different questions and must
    # draw differently, which is the whole reason both atoms exist.
    @test one_sd != render_svg(data(frame) + interval * confidence + x(:g) + y(:v))
    @test_throws GogError deviation(0)

    q90 = render_svg(data(frame) + bar * quantile(0.9) + x(:g) + y(:v))
    @test q90 != render_svg(data(frame) + bar * median + x(:g) + y(:v))
    # No default, because the sensible one is already `median`.
    @test_throws GogError render_svg(data(frame) + bar * quantile + x(:g) + y(:v))
    @test_throws GogError quantile(1.5)
    @test_throws GogError quantile(-0.1)
end

@testset "the globe: the sphere itself, viewed" begin
    places = (lon = [178.44, 139.69, -0.13], lat = [-18.14, 35.69, 51.51])
    svg = render_svg(data(places) + point + x(:lon) + y(:lat) +
                     globe(turn = 178, tilt = -18))
    @test occursin("<circle", svg)      # the disk, and the limb that frames it
    @test occursin("<polyline", svg)    # the graticule is the panel grid
    @test !occursin("<text", svg)       # a globe draws no axes
    # The globe carries the engine for the cube's own reason: an angle worth
    # dragging. Its gate missed this on the day the space shipped.
    gspec, _ = GrammarOfGraphics.wire(data(places) + point + x(:lon) + y(:lat) +
                                      globe(turn = 178, tilt = -18))
    @test GrammarOfGraphics.needs_engine(gspec)
    @refuses render_svg(data(places) + bar + x(:lon) + y(:lat) + globe()) "measures along the radius"
    @refuses render_svg(data(places) + point + x(:lon) + y(:lat) + globe(tilt = 100)) "outside -90 to 90"
    # `levels` cuts a density into bands, and a surface raises each band to the
    # level it was cut at, in the cube and on a globe (ruled 2026-12-06): one flat
    # terrace per level. On a globe that is the only sheet drawn.
    bands = (lon = [10 + (i % 6) * 0.8 + (i >= 30 ? 6 : 0) for i in 0:59],
             lat = [20 + (div(i, 6) % 5) * 0.8 for i in 0:59])
    terraces(svg) = Base.count("fill-rule=\"evenodd\"", svg)
    @test terraces(render_svg(data(bands) + surface * density(levels = 4) + x(:lon) + y(:lat) +
                              space())) == 4
    @test terraces(render_svg(data(bands) + surface * density(levels = 4) + x(:lon) + y(:lat) +
                              globe(turn = 13, tilt = 22))) == 4
    @refuses render_svg(data(bands) + surface * density + x(:lon) + y(:lat) + globe()) "draws one thing"
    # A layer with no height beside a computed one has no place in the cube, and is
    # refused rather than left out (ruled 2026-12-06). Contour lines beside the
    # plateaus carry their levels and still draw.
    @refuses render_svg(data(bands) + x(:lon) + y(:lat) + surface * density(levels = 4) + point +
                        space()) "has no height in this cube"
    traced = render_svg(data(bands) + x(:lon) + y(:lat) + surface * density(levels = 4) +
                        path * density(levels = 4) + space())
    @test Base.count("<line ", traced) >= 100
    # A path cut at the map's seam keeps its arrowheads at the data's own ends
    # (ruled 2026-12-06): Tokyo to Los Angeles is two strokes, and one head. The
    # places around it make the map one of the whole world, which has a seam.
    around = (lon = [-170.0, 0.0, 170.0], lat = [-50.0, 0.0, 60.0])
    flight = (lon = [139.69, -118.24], lat = [35.69, 34.05])
    heads_at(arrow) = length(collect(eachmatch(r"<polygon[^>]*stroke=\"none\"",
        render_svg(data(flight) + path + x(:lon) + y(:lat) + style(arrow = arrow) +
                   data(around) + point + x(:lon) + y(:lat) + map()))))
    @test (heads_at("end"), heads_at("start"), heads_at("both")) == (1, 1, 2)
    # With its measure named, the bar is the spike.
    spiky = (lon = places.lon, lat = places.lat, v = [3.0, 9.0, 5.0])
    spike_svg = render_svg(data(spiky) + bar + x(:lon) + y(:lat) + z(:v) +
                           globe(turn = 178, tilt = -18))
    @test occursin("<line ", spike_svg)
end

# Julia keeps its own copy of `pattern`'s values, so a vocabulary grown in the
# engine and not here fails silently. Each value is drawn rather than compared to
# a second list.
@testset "the grown which-one vocabularies all draw" begin
    tbl = (a = [1.0, 2.0, 3.0], b = [4.0, 5.0, 6.0])
    for s in ("circle", "square", "triangle", "diamond", "cross", "star", "wye")
        @test occursin("<svg", render_svg(data(tbl) + point + x(:a) + y(:b) + style(shape = s)))
    end
    for d in ("solid", "dashed", "dotted", "dotdash", "longdash")
        @test occursin("<svg", render_svg(data(tbl) + line + x(:a) + y(:b) + style(pattern = d)))
    end
    for f in ("solid", "hatch", "crosshatch", "stripes", "grid", "dots")
        @test occursin("<svg", render_svg(data(tbl) + bar + x(:a) + y(:b) + style(pattern = f)))
    end
end

# `theme(axis_label = )` states one convention for both axis names.
@testset "axis_label places both axis names by one rule" begin
    tbl = (a = [1.0, 2.0, 3.0], b = [4.0, 5.0, 6.0])
    base = data(tbl) + point + x(:a) + y(:b) + x_label("A") + y_label("B")
    @test occursin("rotate(-90", render_svg(base))
    @test !occursin("rotate(-90", render_svg(base + theme(axis_label = "end")))
    @refuses theme(axis_label = "sideways") "beside"
end

# `theme(legend = )` names the side of the plot the keys sit on.
@testset "legend sits on the side the theme names" begin
    tbl = (a = [1.0, 2.0, 3.0], b = [4.0, 5.0, 6.0], g = ["p", "q", "r"])
    base = data(tbl) + point + x(:a) + y(:b) + color(:g) + x_label("A")
    # Where a piece of text was written, read off the drawing.
    function y_of(svg, label)
        tag = match(Regex("<text [^>]*>" * label * "</text>"), svg).match
        parse(Float64, match(r" y=\"([0-9.]+)\"", tag).captures[1])
    end
    right, bottom = render_svg(base), render_svg(base + theme(legend = "bottom"))
    @test y_of(right, "G") < y_of(right, "A")
    @test y_of(bottom, "G") > y_of(bottom, "A")
    @refuses theme(legend = false) "`legend = false` on the channel"
    @refuses theme(legend = "none") "\"bottom\""
    @refuses (base | base) + theme(legend = "bottom") "theme(legend = \"bottom\")"
end

# `color_label()` and its four siblings: the name written on a legend, one word per
# channel that draws one, as `x_label()` names an axis. The same block runs in all
# four bindings.
@testset "color_label and its siblings name a legend" begin
    tbl = (a = [1.0, 2.0, 3.0], b = [4.0, 5.0, 6.0], g = ["p", "q", "p"])
    base = data(tbl) + point + x(:a) + y(:b) + color(:g)
    named = render_svg(base + color_label("Group"))
    @test occursin(">G</text>", render_svg(base))
    @test !occursin(">G</text>", named) && occursin(">Group</text>", named)
    bare = render_svg(base + color_label(""))
    @test !occursin(">G</text>", bare) && occursin(">q</text>", bare)
    for (word, channel) in ((size_label, GrammarOfGraphics.size), (opacity_label, opacity))
        @test occursin(">Amount</text>",
                       render_svg(data(tbl) + point + x(:a) + y(:b) + channel(:a) + word("Amount")))
    end
    merged = render_svg(base + shape(:g) + shape_label("Kind"))
    @test occursin(">Kind</text>", merged) && length(findall("rx=\"4\"", merged)) == 1
    @test occursin(">Kind</text>", render_svg(data(tbl) + bar * GrammarOfGraphics.count + x(:g) +
                                              pattern(:g) + pattern_label("Kind")))
    # A plot that names no legend sends no key an older engine does not know.
    @test !haskey(base.spec, "legend_labels")
    @test !haskey(GrammarOfGraphics.wire(base)[1]["layers"][1], "legend_labels")
    @test GrammarOfGraphics.wire(base + color_label("Group"))[1]["layers"][1]["legend_labels"] ==
          Dict("color" => "Group")

    @refuses render_svg(data(tbl) + point + x(:a) + y(:b) + size_label("Big")) "`size_label(\"Big\")` names the size legend, and nothing in this plot is mapped to `size`"
    @refuses render_svg(data(tbl) + point + x(:a) + y(:b) + color(:g, legend = false) + color_label("Group")) "with its `legend` set to false leaves that legend out, its name included"
    @refuses render_svg(base + shape(:g) + color_label("A") + shape_label("B")) "give that legend two names"
    @refuses (data(tbl) + color_label("A") + color_label("B") + point + x(:a) + y(:b) + color(:g)) "this plot already has the color legend label `A`"
    @refuses base + color_label("A") + color_label("B") "this `point` already has the color legend label `A`, and a second `color_label()` after it"
    @refuses opacity_label(3) "`opacity_label()` needs a string"
end

# Two plots in one document may not share an id: a notebook is one document, and
# a second plot borrowing the first's <pattern> draws nothing once a host
# detaches the owning cell.
@testset "two plots in one document mint no id in common" begin
    draw(v) = render_svg(data((g = ["a", "b", "c"], v = v)) + bar + x(:g) + y(:v) +
                         style(pattern = "hatch"))
    a, b = draw([1.0, 2.0, 3.0]), draw([3.0, 1.0, 2.0])
    ids(s) = Set(m.captures[1] for m in eachmatch(r"id=\"([^\"]+)\"", s))
    ia, ib = ids(a), ids(b)
    @test !isempty(ia) && !isempty(ib)
    @test isempty(intersect(ia, ib))
    for s in (a, b)
        refs = Set(m.captures[1] for m in eachmatch(r"url\(#([^)]+)\)", s))
        @test issubset(refs, ids(s))
    end
end

# A refusal must not print its own template. `"\$v"` escapes the dollar, so Julia
# emits a literal `$v` and a reader is told the choices are `"$v", "$v", "$v"`.
# It reached a notebook cell before anything here could see it: every test that
# read the message asserted on a substring that happened to sit before the
# template. Source-level, because the defect is in what is written, not in what
# a particular call happens to raise.
@testset "no refusal prints its own template" begin
    src = read(joinpath(@__DIR__, "..", "src", "atoms.jl"), String)
    @test !occursin("\\\$", src)
end

# Accepted and dropped: each of these sentences drew something other than what it
# said, and said nothing. The same block runs in all four bindings.
const strip = (g = ["A", "A", "A", "A", "B", "B", "B", "B"],
               k = ["p", "q", "p", "q", "p", "q", "p", "q"],
               n = [3.0, 1.0, 4.0, 2.0, 3.0, 1.0, 4.0, 2.0],
               v = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0])
function refusal_of(thunk)
    try
        thunk()
    catch error
        error isa GogError && return error.msg
        rethrow()
    end
    error("the sentence was accepted, and should have been refused")
end

@testset "the refusals of 2026-09-23 refuse once, with direction" begin
    @refuses render_svg(data(strip) + point * jitter(3) + x(:g) + y(:v)) "`jitter(2.5)`"
    @test startswith(render_svg(data(strip) + point * jitter(2.5) + x(:g) + y(:v)), "<svg")
    @refuses render_svg(data(strip) + bar * sum + x(:g) + y(:v) + order(:k)) "holds text"
    @refuses render_svg(data(strip) + point + x(:n) + y(:v) + rule + x(:n) + y(:v)) "`rule + x(n) + rule + y(v)`"
    # In a cube `z` is a position like the other two: a rule takes one, and is
    # refused as the plane that one makes.
    @refuses render_svg(data(strip) + rule + x(:n) + z(:v)) "`rule + x(n)` or `rule + z(v)`"
    @refuses render_svg(data(strip) + rule + z(:v)) "`rule + z(v)` in a cube is a **plane**"
    @refuses render_svg(data(strip) + point + x(:n) + y(:v) +
                        style(color = "none", border_color = "steelblue", opacity = 0.3)) "#4682b44d"
    # A zero-alpha hex is no fill either (ruled 2026-12-02), named as written.
    @refuses render_svg(data(strip) + point + x(:n) + y(:v) +
                        style(color = "#00000000", border_color = "steelblue", opacity = 0.3)) "`color = \"#00000000\"` paints nothing"
    @refuses render_svg(data(strip) + zone * bin + x(:g) + y(:k)) "are both categorical"
    for thunk in (() -> render_svg(data(strip) + path * mean + x(:g) + y(:v)),
                  () -> render_svg(data(strip) + zone * bin + x(:g) + y(:k)))
        @test Base.count("gog: `", refusal_of(thunk)) == 1
    end
end

@testset "a statistic splits by every channel, and a zone takes a share" begin
    summed = render_svg(data(strip) + zone * sum + x(:g) + y(:k) + color(:v))
    shared = render_svg(data(strip) + zone * sum * proportion + x(:g) + y(:k) + color(:v))
    @test summed != shared
    lines = render_svg(data(strip) + line * mean + x(:n) + y(:v) + color(:g) + group(:k))
    @test Base.count("<polyline", lines) == 4
    @test render_svg(data(strip) + interval * range + x(:g) + y(:v) + pattern(:k)) ==
          render_svg(data(strip) + interval * range + x(:g) + y(:v) + pattern(:k) + group(:k))
end

@testset "a tally's axis names no column, and a box's refusal is said once" begin
    @refuses render_svg(data(strip) + bar * count + x(:g) + y(:v)) "names a column it never reads"
    @refuses render_svg(data(strip) + point * bin * stack + x(:n) + y(:g)) "`color(g)`"
    @test startswith(render_svg(data(strip) + bar * count + x(:g) + y(:count)), "<svg")
    @test Base.count("gog: `", refusal_of(() -> render_svg(data(strip) + box * mean + x(:g) + y(:v)))) == 1
end

# A tally's axis takes its measure's own name or none: another transform's word,
# a new name and a misspelling are refused, and `y_label()` sets the label. A `bin`
# handed to a statistic makes no number, so the column it reads must exist.
@testset "a tally's axis takes its measure's name or none, and a binned mean reads a column" begin
    life = (life = [40.0, 52.0, 55.0, 61.0, 64.0, 70.0, 71.0, 78.0],)
    @refuses render_svg(data(life) + bar * bin + x(:life) + y(:density)) "`density` is the name of a transform"
    @refuses render_svg(data(life) + line * density + x(:life) + y(:count)) "Write `y(density)`"
    @test startswith(render_svg(data(life) + bar * bin + x(:life) + y(:count)), "<svg")
    @test startswith(render_svg(data(life) + line * density + x(:life) + y(:density)), "<svg")
    # Any other name is refused too, a title toward `y_label()` and a near miss as
    # a misspelling; the label itself draws.
    @refuses render_svg(data(life) + bar * bin + x(:life) + y(:countries)) "`y_label(\"Countries\")`"
    @refuses render_svg(data(life) + bar * bin + x(:life) + y(:cuont)) "looks like a misspelling of `count`"
    @test startswith(render_svg(data(life) + bar * bin + x(:life) + y_label("Countries")), "<svg")
    @refuses render_svg(data(life) + bar * bin * mean + x(:life) + y(:lfe)) "`y(lfe)` refers to a column that is not in the data"
    @refuses render_svg(data(life) + bar * bin * mean + x(:life)) "`mean` averages the column"
    # A column a transform writes may be left out, and a `text` layer's label over
    # a flow is one: it takes the `name` the flow writes.
    tt = (a = ["x", "x", "y"], b = ["p", "q", "q"])
    @test render_svg(data(tt) + ribbon * flow(:a, :b) + text * flow(:a, :b)) ==
          render_svg(data(tt) + ribbon * flow(:a, :b) + text * flow(:a, :b) + label(:name))
end

# Each of these drew something other than the sentence said, or said nothing where
# it should have spoken: a count a log, calendar or map axis never read, a date on
# `z` in epoch seconds, a page coarsening its plots' ticks, two keys for one
# column, a transparent figure painted white, a name far from its axis, a dash an
# `edge` refused, a label the layout had nowhere to read from.
@testset "counts on every axis, calendar z, shared ticks, one key, and the rest" begin
    labels(svg) = [m.captures[1] for m in eachmatch(r">([^<>]*)</text>", svg)]
    big = (i = collect(0:24), v = [10.0^k for k in 0:24])
    lab = labels(render_svg(data(big) + point + x(:i) + y(:v, scale = "log")))
    # T to 100T, as a short label and the linear axis write it; the power past it.
    @test "1T" in lab && "10¹⁵" in lab
    @test !any(l -> occursin(r"000[BT]", l), lab)

    wide = (gdp = [277.55, 2000.0, 12000.0, 49357.19], life = [40.0, 55.0, 70.0, 82.0])
    logged(; kw...) = labels(render_svg(data(wide) + point + x(:gdp; scale = "log", kw...) + y(:life)))
    @test !("2K" in logged())
    @test all(l -> l in logged(tick_count = 12), ["2K", "5K"])
    # A derived axis left with two ticks takes a finer step: 13 to 34 had only 20
    # and 30, and now reads 15, 20, 25, 30, 35.
    orders = (v = [13.0, 34.0], w = [1.0, 2.0])
    @test all(l -> l in labels(render_svg(data(orders) + point + x(:w) + y(:v))), ["15", "25", "35"])
    days = (day = [Date(2024, 3, 1) + Day(i) for i in 0:41],
            orders = repeat([20.0, 22.0, 24.0, 26.0, 28.0, 30.0, 32.0], 6))
    dated(; width = 800, kw...) = Base.count(l -> occursin(r"^(Feb|Mar|Apr) ", l),
        labels(render_svg(data(days) + line + x(:day; kw...) + y(:orders) + theme(width = width))))
    # Twenty asks the calendar for 22 dates: at 800 pixels they do not fit side
    # by side, so one in every two is drawn; at 1600 all 22 are.
    @test (dated(), dated(tick_count = 3), dated(tick_count = 20),
           dated(tick_count = 20, width = 1600)) == (6, 3, 11, 22)
    @test "Mar 4" in labels(render_svg(data(days) + point + x(:orders) + y(:orders) + z(:day)))

    quakes = (east = [165.0, 170.0, 175.0, 180.0, 185.0], north = [-35.0, -30.0, -25.0, -20.0, -15.0])
    degrees(; kw...) = Base.count(l -> occursin(r"\u00b0[NSEW]?$", l),
                                  labels(render_svg(data(quakes) + point + x(:east; kw...) + y(:north) + map())))
    @test degrees(tick_count = 20) > degrees() + 5

    page = (data(wide) + point + x(:gdp, tick_count = 3) + y(:life)) |
           (data(wide) + point + x(:gdp, tick_count = 12) + y(:life))
    @test all(l -> l in labels(render_svg(page)), ["5K", "15K", "45K"])

    kinds = (x = [1.0, 2.0, 3.0], y = [1.0, 2.0, 3.0], kind = ["a", "b", "c"])
    merged = render_svg(data(kinds) + point + x(:x) + y(:y) + color(:kind) + shape(:kind))
    @test Base.count(==("Kind"), labels(merged)) == 1
    @refuses render_svg(data(kinds) + point + x(:x) + y(:y) + color(:kind) + palette("gray")) "`shape(<column>)`"
    clear = render_svg(data(kinds) + point + x(:x) + y(:y) + theme(background = "transparent"))
    @test !occursin("<rect width=\"800\" height=\"600\" fill=\"white\"/>", clear)
    squared = render_svg(data(kinds) + point + x(:x) + y(:y) + theme(ratio = 1))
    @test parse(Float64, match(r"rotate\(-90 ([0-9.]+) ", squared).captures[1]) > 50

    @refuses render_svg(data(kinds) + point + x(:x) + y(:y) +
                        style(shape = "cross", border_color = "red", border_size = 2)) "a `cross` is two strokes with no fill"

    links = (src = ["a", "a", "b"], dst = ["b", "c", "c"])
    @refuses render_svg(data(links) + text * layout(:src, :dst) + label(:src) + network()) "`label(name)`"
    @test occursin("stroke-dasharray",
                   render_svg(data(links) + edge * layout(:src, :dst) + pattern(:src) + network()))

    # Two rows at every x, which is when a stroke zigzags and the note is said.
    ramp = (x = [0.0, 1.0, 2.0, 3.0, 0.0, 1.0, 2.0, 3.0], y = [1.0, 3.0, 2.0, 4.0, 3.0, 5.0, 4.0, 6.0],
            v = collect(0.0:7.0))
    path, io = mktemp()
    redirect_stderr(io) do
        render_svg(data(ramp) + line + x(:x) + y(:y) + color(:v))
    end
    close(io)
    @test occursin("`color(v)` is continuous", read(path, String))

    boxes = (g = [fill("a", 5); fill("b", 5)], v = [1.0, 2.0, 3.0, 4.0, 5.0, 2.0, 4.0, 6.0, 8.0, 10.0])
    caps(on) = Base.count("stroke-linecap=\"round\"/>",
                          render_svg(data(boxes) + box + x(:g) + y(:v) + style(caps = on)))
    @test (caps(true), caps(false)) == (4, 0)
    @test Base.count("<polygon", render_svg(data(links) + edge * layout(:src, :dst) +
                                           style(arrow = "end") + network())) == 3
end

# A checkout carries `Artifacts.toml` too, and the artifact is the last release's
# engine, so a test run here drew with that and never with the code beside it.
# The checkout's own build comes first now, as it does in R.
@testset "a checkout draws with its own engine, not the published one" begin
    workspace = GrammarOfGraphics.workspace_cli()
    if workspace === nothing
        @info "no engine built in this checkout; skipping the lookup-order test"
    else
        @test occursin(joinpath("target", ""), workspace)
        if isempty(get(ENV, "GOG_CLI_PATH", ""))
            @test find_gog_cli() == workspace
        end
    end
end

# A copy of the package taken before a release publishes its engine finds the
# previous release's engine in `Artifacts.toml`. It drew with it and said nothing;
# it now says which two versions met, once a session per engine.
@testset "an engine whose version is not the package's is named" begin
    ours = GrammarOfGraphics.package_version()
    @test ours !== nothing && occursin(r"^\d+\.\d+\.\d+", ours)
    workspace = GrammarOfGraphics.workspace_cli()
    if workspace !== nothing
        @test GrammarOfGraphics.engine_version_note(workspace) === nothing
    end
    if !Sys.iswindows()
        dir = mktempdir()
        old = joinpath(dir, "gog-cli")
        write(old, "#!/bin/sh\necho 0.0.1\n")
        chmod(old, 0o755)
        note = GrammarOfGraphics.engine_version_note(old, "0.5.2")
        @test note !== nothing && startswith(note, "gog: ")
        @test occursin("GrammarOfGraphics 0.5.2", note) && occursin("is 0.0.1", note)
        @test occursin("GOG_CLI_PATH", note)
        @test GrammarOfGraphics.engine_version_note(old, "0.0.1") === nothing
        # Said once, then not again for the same engine.
        path, io = mktemp()
        redirect_stderr(io) do
            GrammarOfGraphics.checked_engine(old)
            GrammarOfGraphics.checked_engine(old)
        end
        close(io)
        said = read(path, String)
        @test Base.count("gog: this is GrammarOfGraphics", said) ==
              (ours == "0.0.1" ? 0 : 1)
    end
end

# The browser engine and its modules reach a released copy through the engine's
# own artifact, which is the one place a package from General can hold them: it
# tracks no `assets/` and sits in no checkout, so 0.3.0 drew every plot and
# turned none. The artifact route answers last, after a staged `assets/` and the
# checkout's own build, and it answers with the pair or with nothing, never with
# an error: a plot with no browser engine stays static, as it does in print.
@testset "the browser engine is looked for in the engine's artifact" begin
    www = GrammarOfGraphics.artifact_www()
    @test www === nothing || (length(www) == 2 && all(isfile, www))
    if www !== nothing
        @test basename(www[1]) == "gog.wasm" && basename(www[2]) == "interactive.js"
        @test isfile(joinpath(dirname(www[2]), "view.js"))
    end
    # A checkout with the browser engine built answers with its own build, not
    # the artifact's, for the reason the engine lookup does.
    found = GrammarOfGraphics.find_wasm_assets()
    if found !== nothing && www !== nothing
        @test found != www || !isfile(joinpath(dirname(@__DIR__), "..", "..", "gog-wasm",
                                               "target", "wasm32-unknown-unknown",
                                               "release", "gog_wasm.wasm"))
    end
end

# A partition read as proportion names the same sides as the plain mosaic and no
# number; a spine plot names its columns, and a faceted mosaic names them in every
# panel; the refusal of a proportion beside a filled pile names `stack(share = TRUE)` and a
# way out that draws; and `box * jitter` is refused toward `dodge`.
@testset "partition * proportion names its sides, the spine plot's and a faceted mosaic's names, and the filled pile" begin
    labels(svg) = [m.captures[1] for m in eachmatch(r">([^<>]*)</text>", svg)]
    trips = (city = ["A", "A", "B", "B"], mode = ["car", "bus", "car", "bus"],
             people = [30.0, 10.0, 20.0, 40.0])
    lab = labels(render_svg(data(trips) + x(:people) +
                            zone * partition(:city, :mode, cross = true) * proportion + color(:mode)))
    nums = [parse(Float64, l) for l in lab if occursin(r"^-?[0-9.]+$", l)]
    @test "A" in lab && "B" in lab && "City" in lab
    @test !("Share of column" in lab) && !("Proportion" in lab)
    @test isempty(nums)
    lab = labels(render_svg(data(trips) + x(:people) +
                            text * partition(:city, :mode) * proportion + label(:name)))
    @test "A" in lab && "car" in lab
    spine = labels(render_svg(data(trips) + zone * partition(:city, cross = true) +
                              x(:people) + color(:city)))
    @test !any(l -> occursin(r"^-?[0-9.]+$", l), spine)
    @test Base.count(==("A"), spine) == 2
    faceted = labels(render_svg(data(trips) + x(:people) +
                                zone * partition(:mode, cross = true) * proportion | facet(:city)))
    @test Base.count(==("car"), faceted) == 2 && Base.count(==("bus"), faceted) == 2
    # Beside a plain partition of the same column, the shares keep their own axis.
    paged = render_svg((data(trips) + zone * partition(:city, :mode, cross = true) * proportion +
                        x(:people) + color(:mode)) |
                       (data(trips) + zone * partition(:city, cross = true) + x(:people)))
    widths = [parse(Float64, m.captures[1]) for m in eachmatch(r"width=\"([0-9.]+)\"[^>]*fill-opacity", paged)]
    @test Base.count(>(20), widths) >= 6
    @refuses render_svg(data(trips) + bar * stack(share = true) * proportion + x(:city) +
                        color(:mode)) "`bar * count * stack` with its `share` set to true for shares within each pile"
    @refuses render_svg(data(trips) + box * jitter + x(:city) + y(:people)) "`dodge` sets them side by side"
end

# A name written with `y_label()` is drawn where an axis draws no numbers (a moved
# pile, a partition's ring), where it used to be dropped in silence; `jitter(0)`
# draws with a note that it moved nothing; and the `bounds` refusal names `zone`,
# the fifth mark that takes the pair.
@testset "a written name on an axis with no numbers, jitter(0)'s note, and bounds on a bar" begin
    labels(svg) = [m.captures[1] for m in eachmatch(r">([^<>]*)</text>", svg)]
    weeks = (week = [1.0, 2.0, 3.0, 4.0, 1.0, 2.0, 3.0, 4.0],
             plays = [3.0, 4.0, 5.0, 4.0, 2.0, 3.0, 2.0, 4.0],
             genre = ["folk", "folk", "folk", "folk", "jazz", "jazz", "jazz", "jazz"])
    @test "Plays per week" in labels(render_svg(data(weeks) + area * stack(baseline = "wiggle") +
                                                x(:week) + y(:plays) + color(:genre) +
                                                y_label("Plays per week")))
    strip = (g = ["a", "a", "a", "b", "b", "b"], v = [1.0, 2.0, 3.0, 2.0, 3.0, 4.0])
    path, io = mktemp()
    redirect_stderr(io) do
        render_svg(data(strip) + point * jitter(0) + x(:g) + y(:v))
    end
    close(io)
    @test occursin("`jitter(0)` moves no point", read(path, String))
    @refuses render_svg(data(strip) + bar * bounds(:v, :v) + x(:g)) "`zone` shades the region between them"
end

# A partition draws no numbers: its coordinates are running totals, so a mosaic
# names its sides instead and a sunburst prints nothing round its angle.
@testset "a partition draws no numbers" begin
    labels(svg) = [m.captures[1] for m in eachmatch(r">([^<>]*)</text>", svg)]
    trips = (city = ["A", "A", "B", "B"], mode = ["car", "bus", "car", "bus"],
             people = [30.0, 10.0, 20.0, 40.0])
    mosaic = labels(render_svg(data(trips) + zone * partition(:city, :mode, cross = true) +
                               x(:people) + color(:mode)))
    @test !any(l -> occursin(r"^-?[0-9.]+$", l), mosaic)
    @test all(t -> t in mosaic, ["A", "City", "Mode"])
    sunburst = labels(render_svg(data(trips) + zone * partition(:city, :mode) + x(:people) +
                                 color(:city) + polar()))
    @test !any(l -> occursin(r"^-?[0-9.]+$", l), sunburst)
end

# A summary whose every group is one row draws the rows themselves, and now says
# so: a key of numbers that never repeat gives one group per row.
@testset "a summary of one-row groups says so, and a real summary does not" begin
    function said(table)
        path, io = mktemp()
        redirect_stderr(io) do
            render_svg(data(table) + bar * mean + x(:gdp) + y(:life))
        end
        close(io)
        read(path, String)
    end
    spread = said((gdp = [1.5, 2.5, 3.5, 4.5], life = [50.0, 60.0, 70.0, 80.0]))
    @test occursin("every group holds a single row", spread)
    @test occursin("`bar * bin * mean`", spread)
    @test !occursin("every group holds a single row",
                    said((gdp = [1.0, 1.0, 2.0, 2.0], life = [50.0, 60.0, 70.0, 80.0])))
end

# Every plot is a named image for a screen reader: `role="img"` and an
# `aria-label`, the title when there is one, else what the plot draws.
@testset "every plot carries an accessible name" begin
    pts = (gdp = [1.0, 2.0, 3.0], life = [50.0, 60.0, 70.0])
    @test occursin("role=\"img\" aria-label=\"Points, x is gdp, y is life\"",
                   render_svg(data(pts) + point + x(:gdp) + y(:life)))
    @test occursin("aria-label=\"Longer lives\"",
                   render_svg(data(pts) + point + x(:gdp) + y(:life) + title("Longer lives")))
end

# A color name means one color: a palette ramp through "green" ends at CSS's
# green, the one a set `style(color = "green")` shows, not X11's #00FF00.
@testset "a palette's green is CSS's green" begin
    d = (a = [1.0, 2.0, 3.0, 4.0, 5.0], b = [1.0, 2.0, 3.0, 4.0, 5.0], v = [1.0, 2.0, 3.0, 4.0, 5.0])
    svg = render_svg(data(d) + point + x(:a) + y(:b) + color(:v) + palette(["white", "green"]))
    @test occursin("#008000", svg)
    @test !occursin("#00ff00", lowercase(svg))
end

# A page carries only the columns its plot names: the engine prunes the request
# a brushed plot embeds, so an unmapped column never reaches the page.
@testset "a page carries only the columns its plot names" begin
    people = Dict("gdp" => [1000.0, 20000.0, 40000.0], "life" => [50.0, 70.0, 80.0],
                  "email" => ["a@x.org", "b@x.org", "c@x.org"])
    p = data(people; name = "people") + point + x(:gdp) + y(:life) +
        brush(:gdp, at = [2000, 30000])
    block = svg_block(render_svg(p), p)
    # The finder is asked, not the block: without the engine a block still
    # carries the view's script, and no payload to check.
    if GrammarOfGraphics.find_wasm_assets() === nothing
        @info "SKIP: browser engine not built, so the payload cannot be checked"
    else
        @test !occursin("a@x.org", block) && !occursin("\"email\"", block)
        @test occursin("\"gdp\"", block) && occursin("\"life\"", block)
    end
end

# `smooth_band` is the band around a `smooth` line: a ribbon fills it, its level
# reaches the engine, and a level outside (0, 1) is refused.
@testset "smooth_band draws the band around smooth, at its level" begin
    pts = (g = collect(1.0:30.0), v = [sin(i / 5) * 3 + (i % 4) for i in 1:30])
    band(args...) = render_svg(data(pts) + ribbon * smooth_band(args...) + x(:g) + y(:v) +
                               line * smooth + x(:g) + y(:v))
    @test occursin("<polygon", band()) && occursin("Ribbons derived by smooth_band", band())
    @test band(0.5) != band(0.99)
    @refuses smooth_band(1.5) "strictly between 0 and 1"
    # The band needs five rows where its curve needs three: below five every local
    # fit passes through its own points and leaves nothing to measure a width from.
    four = (g = pts.g[1:4], v = pts.v[1:4])
    @refuses render_svg(data(four) + ribbon * smooth_band + x(:g) + y(:v)) "at least 5"
    @refuses render_svg(data(four) + ribbon * smooth_band + x(:g) + y(:v)) "`line * smooth`"
end

# The parentheses refusal is built from the marks inside them, and a group with no
# mark gets advice naming none; the `bar * dodge` refusal names the channels a bar
# takes; and `pattern` divides a one-slot bar as `color` does.
@testset "the parentheses refusal names the reader's marks; a bar is split by what it takes" begin
    a = (g = [1.0, 2.0, 3.0], v = [1.0, 2.0, 3.0])
    lines = (at = [1.5, 2.5],)
    @refuses (data(a; name = "a") + x(:g) + y(:v) + point +
              (data(lines; name = "lines") + rule + x(:at))) "`+ data(lines) + rule`"
    @refuses (data(a; name = "a") + x(:g) + y(:v) + point +
              (data(lines; name = "lines") + x(:at))) "do not group the parts of a plot"
    eras = (continent = ["Asia", "Asia", "Europe", "Europe"], era = ["1957", "2007", "1957", "2007"],
            life = [50.0, 60.0, 65.0, 75.0])
    @refuses render_svg(data(eras) + bar * mean * dodge + x(:continent) + y(:life)) "Add `color(era)`, `pattern(era)`, or `group(era)`"
    @test occursin("<rect", render_svg(data(eras) + bar * count * stack + pattern(:era)))
end

# Law 7's second half: positions with no mark are refused, as a mark with no
# positions always was, and told which mark to add. Each drew an empty panel with
# made-up axes. The same block runs in all four bindings.
@testset "a plot with no mark is refused, with the mark to add" begin
    quiet = (gdp = [1.0, 2.0, 3.0], life = [4.0, 5.0, 6.0],
             continent = ["Asia", "Europe", "Africa"])
    @refuses render_svg(data(quiet) + x(:gdp) + y(:life)) "`point` draws a dot for each row"
    @refuses render_svg(data(quiet) + x(:gdp)) "`bar * bin` shows how the values of `gdp` are spread"
    @refuses render_svg(data(quiet) + y(:continent)) "`bar * count` counts the rows for each value of `continent`"
    @refuses render_svg(data(quiet)) "this plot has no mark"
    @test occursin("<rect", render_svg(data(quiet) + bar * bin + x(:gdp)))
end

# An `edge` with no `layout` has nothing to draw: its geometry is the two nodes a
# layout places. It drew an empty panel with made-up axes, in silence. The same
# block runs in all four bindings.
@testset "an edge with no layout is refused, with the sentence that draws it" begin
    links = (from = ["a", "b", "c"], to = ["b", "c", "a"])
    @refuses render_svg(data(links) + edge) "an `edge` with no `layout` has nothing to draw"
    @refuses render_svg(data(links) + edge + color(:from)) "`edge * layout(<from>, <to>) + network()`"
    @test occursin("<svg", render_svg(data(links) + edge * layout(:from, :to) + network()))
end

# `bounds`, `partition` and a cluster tree place things in the plane, and each
# stood a bare `space()` in an empty cube. It is drawn flat now, and said, as over
# every other flat plot. The same block runs in all four bindings. Its `y` names
# one of the zone's own sides, since a position no layer reads is refused.
@testset "a bare space() over a transform in the plane is drawn flat" begin
    spans = (t = [1.0, 2.0, 3.0, 4.0], lo = [1.0, 2.0, 3.0, 4.0], hi = [2.0, 3.0, 5.0, 6.0])
    flat = render_svg(data(spans) + zone * bounds(:lo, :hi) + y(:lo))
    cube = redirect_stderr(devnull) do
        render_svg(data(spans) + zone * bounds(:lo, :hi) + y(:lo) + space())
    end
    @test cube == flat
end

# A smoothed point in the cube lost its third position and drew an empty cube,
# in silence. It is refused as every smooth in the cube is. The same block runs
# in all four bindings.
@testset "a smoothed point in the cube is refused toward the plane" begin
    drift = (g = [1.5, 2.5, 3.1, 4.2, 5.3, 6.1], h = [3.0, 1.0, 4.0, 1.0, 5.0, 9.0],
             n = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0])
    @refuses render_svg(data(drift) + point * smooth + x(:g) + y(:h) + z(:n)) "`point * bin * mean + x(<a>) + y(<b>) + z(<column>) + space()`"
    @test occursin("<svg", render_svg(data(drift) + point * bin * mean + x(:g) + y(:h) + z(:n) + space()))
    @test occursin("<svg", render_svg(data(drift) + point * smooth + x(:g) + y(:h)))
end

# An offered sentence draws, whatever else the sentence holds (0.6.7's test
# round). A `brush()`, a `play()` label or a `card()` the offer could not take
# changed another refusal's offer; a `quantile` with no probability dropped the
# `y()` from the line it offered; and a contour over scattered rows, with one
# axis or beside a point in the cube, was offered sentences refused in turn.
# The same block runs in all four bindings.
@testset "an offered sentence draws beside the rest of the sentence" begin
    piles = (k = ["a", "a", "a", "a", "b", "b", "b", "b"], s = repeat(["m", "f"], 4),
             g = repeat(["p", "p", "q", "q"], 2), w = repeat([1.0, 2.0], 4),
             v = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0])
    drift = (g = [1.5, 2.5, 3.1, 4.2, 5.3, 6.1], h = [3.0, 1.0, 4.0, 1.0, 5.0, 9.0],
             n = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0])
    @refuses render_svg(data(piles) + path * mean + x(:k) + brush(:v)) "Use `line * mean + y(<column>)`"
    @refuses render_svg(data(piles) + path * mean + x(:k) + play(:w; decimals = 1)) "Use `line * mean + y(<column>)`"
    m = refusal_of(() -> render_svg(data(piles) + bar * stack + x(:k) + y(:v) + card(:s)))
    @test occursin("Add `color(g)`", m) && !occursin("No categorical column", m)
    @test occursin("the sentence offered above shows no card, so leave `card(s)` out", m)
    @refuses render_svg(data(piles) + path * quantile + x(:k)) "Use `line * quantile + y(<column>)`"
    @refuses render_svg(data(drift) + path * contour + x(:g)) "`path * density + x(<a>) + y(<b>)` estimates a field"
    @test occursin("<svg", render_svg(data(drift) + path * density + x(:g) + y(:h)))
    @refuses render_svg(data(drift) + point + surface * contour + x(:g) + y(:h) + z(:n)) "`zone * density(levels = 6) * floor` estimates a field"
    @test occursin("<svg", render_svg(data(drift) + point + zone * density(levels = 6) * floor + x(:g) + y(:h) + z(:n)))
end

# An offered sentence draws under the reader's own split (0.6.7's second test
# round). A color written for the whole plot stays when an offer is followed, so a
# `line` with one position to a series, a cube's bars inside one another and a
# floor with nothing to read the color were offered and then refused; and a
# `play()` took `line * count` away from a line it draws. The same block runs in
# all four bindings.
@testset "an offered sentence draws under the reader's own split" begin
    slots = (k = ["a", "a", "a", "a", "b", "b", "b", "b"], w = repeat([1.0, 2.0], 4),
             v = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0])
    pairs = (g = [1.5, 1.6, 3.1, 3.2, 5.3, 5.4], h = [1.1, 1.2, 4.1, 4.2, 9.1, 9.2],
             n = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0], s = repeat(["m", "f"], 3))
    @refuses render_svg(data(slots) + color(:k) + x(:k) + path * mean) "so use `point * mean + y(<column>)`, which draws each position on its own"
    @test occursin("<svg", render_svg(data(slots) + color(:k) + x(:k) + point * mean + y(:v)))
    @refuses render_svg(data(slots) + line * mean + x(:k) + play(:w)) "write `line * count`"
    @test occursin("<svg", render_svg(data(slots) + line * count + x(:k) + play(:w)))
    @refuses render_svg(data(pairs) + color(:s) + bar * straight + x(:g) + y(:h) + z(:n)) "`bar * bin * mean * dodge(along = \"x\") + x(<a>) + y(<b>) + z(<column>) + space()`"
    @test occursin("<svg", render_svg(data(pairs) + color(:s) + bar * bin * mean * dodge(along = "x") + x(:g) + y(:h) + z(:n) + space()))
    @refuses render_svg(data(pairs) + color(:s) + point + surface * floor + x(:g) + y(:h) + z(:n)) "`zone * density * floor + color(density)`"
    @test occursin("<svg", render_svg(data(pairs) + color(:s) + point + zone * density * floor + color(:density) + x(:g) + y(:h) + z(:n)))
    @refuses render_svg(data(slots) + box * count + x(:k) + y(:v)) "`box + x(<category>) + y(<measure>)`"
end

# A step along categories outlines the bars of the same sentence (ruled
# 2026-12-21): each value is held across its own category, and the outline stands on
# 0 at both ends. It ran from the middle of one category to the middle of the next,
# half a category off the bars. A category with no row leaves a gap, and a category
# alone in its series is outlined, where a `line` has nothing to join. The same block
# runs in all four bindings.
@testset "a step along categories outlines the bars" begin
    held = (g = ["a", "b", "c"], v = [3.0, 5.0, 4.0])
    gap = (g = ["a", "b", "c", "a", "c"], v = [3.0, 5.0, 4.0, 2.0, 1.0],
           s = ["one", "one", "one", "two", "two"])
    outlines(p) = [[parse.(Float64, split(q, ",")) for q in split(m.captures[1])]
                   for m in eachmatch(r"<polyline points=\"([^\"]*)\"", render_svg(p))]
    one = outlines(data(held) + step + x(:g) + y(:v))
    @test length(one) == 1 && length(one[1]) == 8
    foot = maximum(last, one[1])
    @test one[1][1][2] == foot && one[1][end][2] == foot
    @test length(outlines(data(gap) + step + x(:g) + y(:v) + color(:s))) == 3
    @test length(outlines(data(held) + step + x(:g) + y(:v) + color(:g))) == 3
    @refuses render_svg(data(held) + line + x(:g) + y(:v) + color(:g)) "Use `point`"
end

# A missing value moves no category (ruled 2026-12-21). `b`'s first row has no `v`, and
# the categories were listed after that row was dropped, so `b` stood behind `c`. A
# category with no measured row at all keeps its place under a `line`, which breaks
# there, and a `path` breaks at a missing category. The same block runs in all four
# bindings.
@testset "a missing value moves no category" begin
    in_order(svg, names) = issorted([first(something(findfirst(">$n</text>", svg), 0:0)) for n in names]) &&
                           all(n -> occursin(">$n</text>", svg), names)
    t = (g = ["a", "b", "c", "a", "b", "c"], v = [3.0, missing, 4.0, 2.0, 5.0, 1.0])
    @test in_order(render_svg(data(t) + point + x(:g) + y(:v)), ["a", "b", "c"])
    week = (g = ["a", "b", "c", "d", "e"], v = [3.0, 5.0, missing, 4.0, 2.0])
    svg = render_svg(data(week) + line + x(:g) + y(:v))
    @test in_order(svg, week.g)
    @test Base.count("<polyline", svg) == 2
    lost = (g = ["a", "b", missing, "d", "e"], v = [3.0, 5.0, 1.0, 4.0, 2.0])
    @test Base.count("<polyline", render_svg(data(lost) + path + x(:g) + y(:v))) == 2
end

# Stages are placed by their column's name, so a second `class` fell on the first,
# with no message. The same block runs in all four bindings.
@testset "a flow stage named twice is refused" begin
    voyage = (class = ["1st", "2nd", "3rd", "1st"], fate = ["lived", "died", "died", "lived"])
    @refuses render_svg(data(voyage) + zone * flow(:class, :class)) "`class` is named twice in `flow()`"
    @refuses render_svg(data(voyage) + ribbon * flow(:class, :fate, :class)) "Name each column once"
    @test occursin("<svg", render_svg(data(voyage) + zone * flow(:class, :fate)))
end

# A tally's `y`, split and stacked with no `x`, is the key of a bar on its side, as
# it is unsplit. The one-pile rule swallowed it, and the counts were drawn in one
# pile under an axis titled after the column. The same block runs in all four.
@testset "a split tally with a key on y lies on its side" begin
    winds = (dir = ["N", "S", "N", "S"], season = ["win", "win", "sum", "sum"],
             speed = [3.0, 5.0, 2.0, 8.0])
    sideways = render_svg(data(winds) + bar * count * stack + y(:season) + color(:dir))
    @test occursin(">win<", sideways) && occursin(">Count<", sideways)
    @test occursin("<rect", render_svg(data(winds) + bar * sum * stack + y(:speed) + color(:dir)))
end

# A network row with a missing end is left out, and said so, but its named end was
# still added as a node, standing alone. The same block runs in all four bindings.
@testset "a network row left out adds no node" begin
    links = (from = ["a", "a", "b", "c"], to = ["b", "c", "c", "d"])
    extra = (from = ["a", "a", "b", "c", "e"], to = Union{String,Missing}["b", "c", "c", "d", missing])
    draw(t) = redirect_stderr(devnull) do
        render_svg(data(t; name = "links") + edge * layout(:from, :to) + point * layout(:from, :to) + network())
    end
    @test draw(extra) == draw(links)
end

# After a `bar`, a second table's points past the last bar were placed beyond the
# panel and clipped away, in silence. The same block runs in all four bindings.
@testset "a second table's points after a bar are drawn inside the panel" begin
    actuals = (year = [2019.0, 2020.0, 2021.0, 2022.0, 2023.0], sales = [3.0, 4.0, 5.0, 4.0, 6.0])
    forecast = (year = [2024.0, 2025.0, 2026.0], sales = [6.5, 7.0, 7.4])
    svg = render_svg(data(actuals; name = "actuals") + x(:year) + y(:sales) + bar +
                     data(forecast; name = "forecast") + point)
    cx = [parse(Float64, m.captures[1]) for m in eachmatch(r"cx=\"([0-9.]+)", svg)]
    @test length(cx) == 3
    @test all(<=(800), cx)
    @test occursin(">2026<", svg)
end

# A one-column `rule` table on a map kept its raw degrees, and a parallel at 45
# collapsed the map to a sliver. It is placed now exactly as the same rule with both
# columns. The same block runs in all four bindings.
@testset "a one-column rule on a map is projected" begin
    pts = (lon = [-10.0, 0.0, 10.0, 5.0], lat = [30.0, 50.0, 60.0, 40.0])
    par(t) = render_svg(data(pts; name = "pts") + point + x(:lon) + y(:lat) +
                        data(t; name = "par") + rule + y(:lat) + map())
    @test par((lat = [45.0],)) == par((lon = [0.0], lat = [45.0]))
end

# A plot splits once across and once down, so a second facet in one direction
# replaced the first, in silence; and a pair of facets with no plot was a raw
# MethodError. The same block runs in all four bindings.
@testset "a second facet in one direction, and facets with no plot, are refused" begin
    split = (a = [1.0, 2.0, 3.0, 4.0], b = [1.0, 2.0, 3.0, 4.0],
             g = ["p", "q", "p", "q"], h = ["u", "u", "v", "v"])
    @refuses (data(split) + point + x(:a) + y(:b) | facet(:g) | facet(:h)) "already split into panel columns by `g`"
    @refuses (data(split) + point + x(:a) + y(:b) / facet(:g) / facet(:h)) "already split into panel rows by `g`"
    @refuses render_svg(facet(:g) | facet(:g)) "`facet()` with no plot to split"
    @test occursin("<svg", render_svg(data(split) + point + x(:a) + y(:b) | facet(:g) / facet(:h)))
end

# Each space atom replaced the one before it, so the engine saw only the last:
# `space() + polar()` drew polar, in silence. A second, different space is refused
# now; restating one re-angles it. The same block runs in all four bindings.
@testset "a second coordinate space is refused, and a restated one re-angles" begin
    view = (a = [1.0, 2.0, 3.0, 4.0], b = [2.0, 3.0, 1.0, 4.0], c = [1.0, 2.0, 3.0, 4.0])
    @refuses (data(view) + point + x(:a) + y(:b) + space() + polar()) "already drawn in `space()`, and `polar()` asks for a second space"
    @refuses (data(view) + point + x(:a) + y(:b) + polar() + space() + z(:c)) "already drawn in `polar()`, and `space()` asks for a second space"
    @refuses (data(view) + point + x(:a) + y(:b) + map() + polar()) "already drawn in `map()`"
    @test occursin("<svg", render_svg(data(view) + point + x(:a) + y(:b) + z(:c) + space() + space(turn = 60)))
end

# A second binding of the same channel replaced the first, in silence:
# `point + x(:a) + x(:b)` drew `point + x(:b)`. A second binding in one scope is
# refused now, and so is a setting written twice for one mark; a layer's own
# column beside the plot's, and two `style()` calls that set different things,
# still draw. The same block runs in all four bindings.
@testset "a channel bound twice in one scope, and a setting written twice, are refused" begin
    twice = (a = [1.0, 2.0, 3.0], b = [2.0, 3.0, 1.0], g = ["p", "q", "r"], h = ["s", "t", "u"])
    @refuses (data(twice) + point + x(:a) + x(:b) + y(:b)) "`point` already maps `a` to `x`, and a second `x()` would replace it with `b`"
    @refuses (data(twice) + x(:a) + x(:b) + y(:b) + point) "this plot already maps `a` to `x` before its marks"
    @refuses (data(twice) + point + x(:a) + y(:b) + color(:g) + color(:h)) "show the other column with another channel"
    @refuses (data(twice) + point + x(:a) + y(:b) + style(size = 3) + style(size = 5)) "`point` already sets `size` in `style()`"
    @test occursin("<svg", render_svg(data(twice) + x(:a) + y(:b) + point + line + x(:b)))
    @test occursin("<svg", render_svg(data(twice) + point + x(:a) + y(:b) + style(size = 3) + style(color = "gray")))
end

# A plot has one title, one subtitle, one caption and one label for each axis, and
# a second one replaced the first in silence. Each is refused when written twice;
# one of each still draws. The same block runs in all four bindings.
@testset "a title, a subtitle, a caption or an axis label written twice is refused" begin
    plain = data((a = [1.0, 2.0, 3.0], b = [2.0, 3.0, 1.0])) + point + x(:a) + y(:b)
    @refuses (plain + title("A") + title("B")) "this plot already has the title `A`, and a second `title()` would replace it with `B`"
    @refuses (plain + subtitle("A") + subtitle("B")) "already has the subtitle `A`"
    @refuses (plain + caption("A") + caption("B")) "already has the caption `A`"
    @refuses (plain + x_label("A") + x_label("B")) "already has the x axis label `A`"
    @refuses (plain + y_label("A") + y_label("B")) "already has the y axis label `A`"
    @test occursin("<svg", render_svg(plain + title("A") + subtitle("S") + caption("C") + x_label("X") + y_label("Y")))
end

# A legend and a palette for each column (ruled 2026-12-12). Two columns on
# `color` draw two legends. A palette or a legend name written after a mark is
# that layer's column's; before the marks, or after a facet, it is the plot's. The
# same block runs in all four bindings.
@testset "each column on color draws its own legend, and takes the palette written after its mark" begin
    pc = (year = [2000.0, 2001.0, 2000.0, 2001.0], life = [60.0, 61.0, 70.0, 71.0],
          country = ["A", "A", "B", "B"], continent = ["Asia", "Asia", "Europe", "Europe"])
    two = data(pc) + x(:year) + y(:life) + point + color(:continent) + line + color(:country)
    svg = render_svg(two)
    for w in (">Continent</text>", ">Country</text>", ">Asia</text>", ">A</text>")
        @test occursin(w, svg)
    end
    layered = GrammarOfGraphics.wire(data(pc) + x(:year) + y(:life) + point + color(:continent) +
                                     palette("okabe") + color_label("Region"))[1]
    @test layered["layers"][1]["palette"] == Dict("named" => "okabe")
    @test layered["layers"][1]["legend_labels"] == Dict("color" => "Region")
    @test get(layered, "palette", nothing) === nothing
    @test !any(l -> haskey(l, "palette"), GrammarOfGraphics.wire(two)[1]["layers"])
    before = GrammarOfGraphics.wire(data(pc) + palette("okabe") + x(:year) + y(:life) + point +
                                    color(:continent))[1]
    @test before["palette"] == Dict("named" => "okabe")
    @test !haskey(before["layers"][1], "palette")
    own = render_svg(data(pc) + x(:year) + y(:life) + point + color(:continent) + palette("okabe") +
                     color_label("Region") + line + color(:country) + palette(["black", "gray"]) +
                     color_label("Nation"))
    for w in ("stroke=\"black\"", "stroke=\"gray\"", ">Region</text>", ">Nation</text>")
        @test occursin(w, own)
    end
    @refuses render_svg(data(pc) + x(:year) + y(:life) + point + color(:continent) + palette("okabe") +
                        line + color(:continent) + palette("soft")) "`continent` is colored on `point` and `line`, and a palette is written after each"
    @refuses render_svg(data(pc) + color_label("Place") + x(:year) + y(:life) + point + color(:continent) +
                        line + color(:country)) "the plot draws a color legend for each of `continent` and `country`, so it names none of them"
end

# A plot has one palette and one order, and a second of either replaced the first
# in silence; on a tile plot `order(:col) + order(:row)` sorted only the rows. Two
# `theme()` calls still combine, but a setting written in both, or a second
# preset, is refused, on an arrangement too. The same block runs in all four
# bindings.
@testset "a second palette, a second order, and a theme setting written twice are refused" begin
    grid = data((row = ["r1", "r1", "r2", "r2"], col = ["cb", "ca", "cb", "ca"], v = [1.0, 2.0, 3.0, 4.0])) +
           zone + x(:col) + y(:row) + color(:v)
    @refuses (data((row = ["r1"], col = ["cb"], v = [1.0])) + palette("viridis") + palette("magma") +
              zone + x(:col) + y(:row) + color(:v)) "this plot already has a palette, and a second `palette()` would replace it"
    @refuses (grid + palette("viridis") + palette("magma")) "this `zone` already has a palette, and a second `palette()` after it would replace it"
    @refuses (grid + order(:col) + order(:row)) "this plot is already ordered by `col`, and a second `order()` would replace it with `row`"
    @refuses (grid + order(:col) + order(:row)) "sort the other axis by declaring the order of its column in the table"
    @refuses (grid + theme(height = 300) + theme(height = 200)) "this plot already sets `height` in `theme()`"
    @refuses (grid + theme("minimal") + theme("bw")) "this plot already has the theme `minimal`, and a second preset would replace it with `bw`"
    @refuses ((grid | grid) + theme(gap = 8) + theme(gap = 16)) "this arrangement already sets `gap` in `theme()`"
    @test occursin("<svg", render_svg(grid + theme("minimal") + theme(height = 300)))
    @test occursin("<svg", render_svg((grid | grid) + theme(gap = 8) + theme(height = 300)))
end

# A page shares an axis between plots that name the same column and read it the
# same way. Two plots reading `gdp` through different scales each keep their own
# scale and name their own axis. The same block runs in all four bindings.
@testset "a page reads one column two ways as two axes, and one way as one" begin
    wealth = (gdp = [1000.0, 2000.0, 5000.0, 20000.0, 40000.0], life = [50.0, 60.0, 65.0, 72.0, 80.0])
    two = render_svg((data(wealth) + bar * bin + x(:gdp)) /
                     (data(wealth) + point + x(:gdp, scale = "log") + y(:life)))
    @test length(collect(eachmatch(r">Gdp<", two))) == 2
    one = render_svg((data(wealth) + bar * bin + x(:gdp, scale = "log")) /
                     (data(wealth) + point + x(:gdp, scale = "log") + y(:life)))
    @test length(collect(eachmatch(r">Gdp<", one))) == 1
end

# A cluster tree under a bare `space()` is drawn flat, as every plot with no third
# dimension is. The same block runs in all four bindings.
@testset "a tree under a bare space() is drawn flat" begin
    menu = (food = ["a", "a", "b", "b", "c", "c"], nutrient = ["p", "q", "p", "q", "p", "q"],
            amount = [1.0, 2.0, 1.5, 2.5, 5.0, 1.0])
    flat = render_svg(data(menu) + path * cluster(:amount, over = :nutrient) + x(:food))
    cube = redirect_stderr(devnull) do
        render_svg(data(menu) + path * cluster(:amount, over = :nutrient) + x(:food) + space())
    end
    @test cube == flat
end

# A border on `text` is a halo under its letters: the glyph's outline stroked
# beneath its fill, so a name written over a line reads clearly. It was refused
# until 2026-09-26 ("a `text` mark draws glyphs, not a filled shape").
@testset "a border on `text` is a halo under its letters" begin
    halo_t = (x = [1.0, 2.0, 3.0], y = [1.0, 3.0, 2.0], name = ["a", "b", "c"])
    haloed = render_svg(data(halo_t, name = "halo_t") + x(:x) + y(:y) + line + text +
                        label(:name) + style(border_color = "white", border_size = 5))
    @test occursin("fill=\"none\" stroke=\"white\" stroke-width=\"5\"", haloed)
    plain = render_svg(data(halo_t, name = "halo_t") + x(:x) + y(:y) + line + text + label(:name))
    @test !occursin("text-anchor=\"middle\" fill=\"none\" stroke=\"", plain)
end

# `style(background = )` paints a filled box behind each label, every box before any
# letter. A border then outlines the box rather than drawing a halo, and the setting
# is `text`'s alone (ruled 2026-12-22).
@testset "`style(background = )` paints a box behind each label" begin
    box_t = (x = [1.0, 2.0, 3.0], y = [1.0, 3.0, 2.0], name = ["a", "b", "c"])
    boxed(; props...) = render_svg(data(box_t, name = "box_t") + x(:x) + y(:y) + line + text +
                                   label(:name) + style(; props...))
    @test Base.count("\" fill=\"khaki\"/>", boxed(background = "khaki")) == 3
    @test occursin("fill=\"khaki\" stroke=\"tomato\" stroke-width=\"2\"/>",
                   boxed(background = "khaki", border_color = "tomato", border_size = 2))
    @refuses render_svg(data(box_t, name = "box_t") + x(:x) + y(:y) + point +
                        style(background = "white")) "a `point` has no label"
    @refuses boxed(background = "whte") "is not a color"
    @refuses style(background = true) "`style(background = \"white\")`"
end

# One density layer is smoothed by one bandwidth: the mean of the bandwidths its
# groups would each choose alone. So two groups of one shape draw one violin,
# whatever their row counts. Until 2026-09-26 each group took its own, and a
# group with every row written twice was drawn sharper than its twin.
@testset "a density layer smooths every group by one bandwidth" begin
    v = [1.0, 2.0, 2.5, 4.0, 4.2, 5.0, 7.0, 7.5, 9.0, 12.0]
    same_shape = (g = vcat(fill("once", 10), fill("twice", 20)), v = vcat(v, v, v))
    svg = render_svg(data(same_shape, name = "same_shape") + ribbon * density(compare = "shape") +
                     x(:g) + y(:v))
    heights = [[split(p, ",")[2] for p in split(m.captures[1])]
               for m in eachmatch(r"<polygon points=\"([^\"]*)\"", svg)]
    @test length(heights) == 2
    @test heights[1] == heights[2]
end

# `point * dodge` is the beeswarm: each point in a category moves across its slot
# only as far as it must to clear the others, and never along the measure axis.
# Six rows at one value must land at six places. It was refused toward `jitter`
# until 2026-09-26.
@testset "point * dodge sets tied points apart across the slot only" begin
    tied = (g = fill("a", 6), v = fill(1.0, 6))
    svg = render_svg(data(tied, name = "tied") + point * dodge + x(:g) + y(:v))
    dots = [(m.captures[1], m.captures[2]) for m in eachmatch(r"<circle cx=\"([0-9.]+)\" cy=\"([0-9.]+)\"", svg)]
    @test length(dots) == 6
    @test length(unique(first.(dots))) == 6
    @test length(unique(last.(dots))) == 1
end

# A network draws its separate parts at one scale: a pair's one edge is about as
# long as the edges of a large ring beside it. Until 2026-09-26 each part was
# stretched to fill a cell sized by its node count, which drew a pair as a long
# stroke beside short ring edges.
@testset "a network draws its separate parts at one scale" begin
    ring = ["r" * lpad(string(i), 2, '0') for i in 0:23]
    parts = (a = vcat(ring, ["a0", "a1", "a2", "a3"]), b = vcat(ring[2:end], ring[1:1], ["b0", "b1", "b2", "b3"]))
    svg = render_svg(data(parts, name = "parts") + edge * layout(:a, :b) + network())
    ends = [parse.(Float64, m.captures) for m in
            eachmatch(r"<line x1=\"([0-9.]+)\" y1=\"([0-9.]+)\" x2=\"([0-9.]+)\" y2=\"([0-9.]+)\"", svg)]
    len = [hypot(e[3] - e[1], e[4] - e[2]) for e in ends]
    @test length(len) == 28
    ring_mean = Base.sum(len[1:24]) / 24
    @test all(l -> 0.5 < l / ring_mean < 2, len[25:28])
end

# A played column's frames are held in proportion to the gap to the next value:
# 2002 stands for 18 years before 2020 and is held four times the usual 0.8s,
# the longest a frame is held. Until 2026-09-26 every frame held 0.8s.
@testset "a played column's frames are held in proportion to its gaps" begin
    uneven = (a = [1.0, 2.0, 3.0, 4.0], b = [4.0, 3.0, 2.0, 1.0], t = [2000.0, 2001.0, 2002.0, 2020.0])
    svg = render_svg(data(uneven, name = "uneven") + point + x(:a) + y(:b) + play(:t))
    begins = sort(unique([parse(Float64, m.captures[1]) for m in eachmatch(r"begin=\"([0-9.]+)s\"", svg)]))
    @test begins == [0.0, 0.8, 1.6, 4.8]
end

# Category names that do not fit side by side are turned to read upward, and when
# even turned they are too close, one in every few is drawn and the engine says
# how many. Until 2026-09-26 forty names printed over each other, and so did
# three hundred.
@testset "crowded category names turn, then thin, and say so" begin
    crowd(n) = (g = ["name " * lpad(string(i), 3, '0') for i in 1:n], v = Float64.(1:n))
    function draw(n)
        path, io = mktemp()
        svg = redirect_stderr(io) do
            render_svg(data(crowd(n), name = "crowd") + bar + x(:g) + y(:v))
        end
        close(io)
        (svg, read(path, String))
    end
    svg, said = draw(40)
    @test Base.count("rotate(-90.00 ", svg) == 40
    @test said == ""
    svg, said = draw(300)
    drawn = length(collect(eachmatch(r">name [0-9]{3}</text>", svg)))
    @test drawn < 300
    @test occursin("($drawn of 300)", said)
end

# A GOG_CLI_PATH that names no file is refused, naming the path and how to unset
# it, rather than passed over for another engine in silence. A folder is not the
# engine either. The same block runs in all four bindings.
@testset "a GOG_CLI_PATH that names no file is refused, not passed over" begin
    old = get(ENV, "GOG_CLI_PATH", nothing)
    try
        for (p, want) in (("/no/such/gog-cli", "and no file is there"),
                          (tempdir(), "which is a folder, not the engine itself"))
            ENV["GOG_CLI_PATH"] = p
            err = try
                GrammarOfGraphics.find_gog_cli(); nothing
            catch e
                e
            end
            @test err isa GrammarOfGraphics.GogError
            @test occursin("`GOG_CLI_PATH` is set to `$p`, $want", err.msg)
            @test occursin("delete!(ENV, \"GOG_CLI_PATH\")", err.msg)
            # Drawing reaches the author with the sentence as it is, unwrapped.
            drawn = try
                render_svg(data((a = [1.0, 2.0],); name = "t") + point + x(:a) + y(:a)); ""
            catch e
                e isa GrammarOfGraphics.GogError ? e.msg : sprint(showerror, e)
            end
            @test startswith(drawn, "gog: `GOG_CLI_PATH` is set to `$p`, $want")
        end
    finally
        old === nothing ? delete!(ENV, "GOG_CLI_PATH") : (ENV["GOG_CLI_PATH"] = old)
    end
end

# A treemap's names are drawn smaller when they do not fit their regions, the
# rule a sunburst's names follow, so nothing is said about them. The one name
# left out is a share too small to have a region at all, and the report counts
# it in the right number. The same block runs in all four bindings.
@testset "a treemap's names shrink to fit, and a share with no region is counted" begin
    function said_by(p)
        path, io = mktemp()
        svg = redirect_stderr(io) do
            render_svg(p)
        end
        close(io)
        (read(path, String), svg)
    end
    one = (g = ["roomy", "cramped"], v = [240.0, 1.0])
    tiny = (g = ["big", "mid", "gone"], v = [1e9, 5e8, 1.0])
    once, svg = said_by(data(one) + bar + y(:v) + color(:g) + text + label(:g) + nest())
    @test once == ""
    @test occursin(r"font-size=\"[0-9.]+\"[^>]*>cramped</text>", svg)
    lost, _ = said_by(data(tiny) + bar + y(:v) + color(:g) + text + label(:g) + nest())
    @test occursin("2 of 3 labels are drawn — one share is too small to have a region at all", lost)
end

# An axis holds one kind of value: two tables that give one position column two
# kinds are refused, and the message names each table. Each drew its numbers as
# categories' places, off the plot, with nothing said. The same block runs in
# all four bindings.
@testset "an axis holds one kind of value, whichever table a layer reads" begin
    cats = (g = ["a", "b", "c"], v = [1.0, 2.0, 3.0])
    nums = (g = [10.0], v = [2.0], t = ["ten"])
    pts = (g = [1.0, 2.0, 3.0], v = [1.0, 2.0, 3.0])
    lab = (g = ["b"], v = [2.0], t = ["bee"])
    @refuses render_svg(data(cats; name = "cats") + bar + x(:g) + y(:v) +
                        data(nums; name = "nums") + text + label(:t)) "`g` holds text in `cats` (read by `bar`), and `g` holds numbers in `nums` (read by `text`)"
    @refuses render_svg(data(pts; name = "pts") + point + x(:g) + y(:v) +
                        data(lab; name = "lab") + text + label(:t)) "the `x` axis is read two ways"
    @test occursin(">bee</text>", render_svg(data(cats; name = "cats") + bar + x(:g) + y(:v) +
                                             data(lab; name = "lab") + text + label(:t)))
end

# A map is not brushed: it projects longitude and latitude before it draws, so a
# range in degrees is no rectangle on the page, and a selection counted one set
# of rows while it dimmed another. The refusal points at a flat plot of the same
# columns, which draws. The same block runs in all four bindings.
@testset "a map is not brushed, and the flat plot it points to draws" begin
    places = (lon = [-10.0, 0.0, 20.0], lat = [40.0, 50.0, 60.0])
    @refuses render_svg(data(places) + point + x(:lon) + y(:lat) + map() +
                        brush(:lon, at = (-5, 25))) "`brush` cannot select on a `map()`"
    @refuses render_svg(data(places) + point + x(:lon) + y(:lat) + map() +
                        brush) "`point + x(lon) + y(lat) + brush(lon)`"
    @test occursin("<circle", render_svg(data(places) + point + x(:lon) + y(:lat) +
                                         brush(:lon, at = (-5, 25))))
end

# A brush with no bound selects only what a reader drags, and on a polar plot, in
# the cube and on a globe a drag cannot select, so it is refused there. A bound
# written in the sentence draws in all three.
@testset "a brush no drag can move names its bound" begin
    pts = (gdp = [1.0, 2.0, 3.0], life = [50.0, 60.0, 70.0], pop = [5.0, 6.0, 7.0])
    @refuses render_svg(data(pts) + point + x(:gdp) + y(:life) + polar() + brush) "On a polar plot a drag never selects"
    @refuses render_svg(data(pts) + point + x(:gdp) + y(:life) + z(:pop) + brush(:gdp)) "`brush(gdp, at = ...)`"
    @test startswith(render_svg(data(pts) + point + x(:gdp) + y(:life) + polar() + brush(:gdp, at = (1, 2))), "<svg")
    @test startswith(render_svg(data(pts) + point + x(:gdp) + y(:life) + z(:pop) + brush(:gdp, at = (1, 2))), "<svg")
end

# A cube beside a brushed plot of the same table joins its selection with a bare
# `brush`: the plot beside it selects, and the cube dims the rows it leaves out.
# Alone, the same cube is refused, and the refusal names this way out.
@testset "a cube beside a brushed plot joins its selection" begin
    pts = (gdp = [1.0, 2.0, 3.0], life = [50.0, 60.0, 70.0], pop = [5.0, 6.0, 7.0])
    flat = data(pts) + point + x(:gdp) + y(:life) + brush(:gdp, at = (1.5, 3))
    cube = data(pts) + point + x(:gdp) + y(:life) + z(:pop) + brush
    cube_cell = last(split(render_svg(flat | cube), "<svg "))
    @test Base.count("<g opacity=\"0.150\">\n    <circle", cube_cell) == 1
    @refuses render_svg(cube) "beside a plot of the same table"
    # A flat plot is asked the same question: `pop` is on no axis, so no drag
    # sets it. Alone it is refused; beside the plot that selects, it shows it.
    unshown = data(pts) + point + x(:gdp) + y(:life) + brush(:pop)
    @refuses render_svg(unshown) "No axis of this plot shows `pop`"
    @test startswith(render_svg(flat | unshown), "<svg")
end

# Crowded numbers thin as names do: five narrow panels printed 0K to 50K through
# each other, and now keep every other number, the ones a coarser step would
# choose, with nothing said. A `tick_count` the caller wrote that is thinned is
# said out loud. The same block runs in all four bindings.
@testset "crowded numbers thin, and a written tick_count says so" begin
    labels(svg) = [m.captures[1] for m in eachmatch(r">([^<>]*)</text>", svg)]
    crowd = (gdp = [300.0, 12000.0, 25000.0, 49000.0, 900.0, 30000.0],
             life = [45.0, 60.0, 70.0, 80.0, 50.0, 75.0], g = ["a", "b", "c", "d", "e", "a"])
    lab = labels(render_svg(data(crowd) + point + x(:gdp) + y(:life) | facet(:g)))
    @test "20K" in lab && "40K" in lab
    @test !("10K" in lab) && !("30K" in lab)
    path, io = mktemp()
    redirect_stderr(io) do
        render_svg(data(crowd) + point + x(:gdp, tick_count = 12) + y(:life) | facet(:g))
    end
    close(io)
    said = read(path, String)
    @test occursin("tick_count = 12", said) && occursin("so 3 of them are drawn", said)
end

# A negative weight has no share and no thickness, so `partition` and `flow`
# refuse it as `nest()` does. Both clamped it to 0 and drew parts that no longer
# summed to the table, with nothing said. The same block runs in all four
# bindings.
@testset "a negative weight is refused by a partition and a flow" begin
    neg = (a = ["p", "p", "q"], b = ["u", "v", "u"], w = [3.0, -2.0, 4.0])
    @refuses render_svg(data(neg) + zone * partition(:a, :b) + x(:w)) "`x(w)` weighs each branch"
    @refuses render_svg(data(neg) + ribbon * flow(:a, :b) + y(:w)) "`y(w)` weighs each path"
end

# A partition is weighed by one position, either one: `y(people)` turns it, as a
# bar turns, and names the first level down the left. Two weights are refused, and
# a turned partition in polar() is valid grammar gog does not draw. The same block
# runs in all four bindings.
@testset "a partition weighed on y turns; two weights and polar refused" begin
    trips = (city = ["A", "A", "B"], mode = ["car", "bus", "car"], people = [3.0, 2.0, 4.0])
    lab = [m.captures[1] for m in eachmatch(r">([^<>]*)</text>",
           render_svg(data(trips) + zone * partition(:city, :mode, cross = true) + y(:people)))]
    @test all(t -> t in lab, ["A", "B", "City", "Mode"])
    @refuses render_svg(data(trips) + zone * partition(:city, :mode) + x(:people) + y(:people)) "both weigh this partition"
    @refuses render_svg(data(trips) + zone * partition(:city, :mode) + y(:people) + polar()) "weigh it on `x`: `x(people)`"
end

# A shared axis lines up across a page, so two plots sharing it are split into
# panels the same way along it: a histogram over a faceted scatter spanned every
# panel and lined up with none. Both split the same way still draw. The same
# block runs in all four bindings.
@testset "a shared axis is split into panels the same way on a page" begin
    g = (gdp = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0], life = [50.0, 55.0, 60.0, 65.0, 70.0, 75.0],
         continent = ["A", "A", "B", "B", "C", "C"])
    @refuses render_svg((data(g) + bar * bin + x(:gdp)) /
                        (data(g) + point + x(:gdp) + y(:life) | facet(:continent))) "split into panels differently"
    @test occursin("<circle", render_svg((data(g) + bar * bin + x(:gdp) | facet(:continent)) /
                                         (data(g) + point + x(:gdp) + y(:life) | facet(:continent))))
end

# `bounds` draws its axis from its own two columns, so a category named on it
# was never read and one band combed through every group; refused, with the
# splits that draw a band per group. The same block runs in all four bindings.
@testset "a category on the axis bounds draws is refused" begin
    rid = (at = [1.0, 2.0, 1.0, 2.0], zero = zeros(4), height = [1.0, 3.0, 2.0, 1.0], g = ["a", "a", "b", "b"])
    @refuses render_svg(data(rid) + ribbon * bounds(:zero, :height) + x(:at) + y(:g)) "`ribbon * bounds` draws its band"
end

# `area` and `step` join their rows in x order, as `line` does, and the rows
# that share one `x` are all joined there, in table order, before the stroke
# moves on; that is now said, and only when it happens.
# The same block runs in all four bindings.
@testset "an area through rows at one x says it zigzags" begin
    zig = (c = ["a", "a", "a", "b", "b"], v = [1.0, 3.0, 2.0, 4.0, 1.0])
    function said_by(p)
        path, io = mktemp()
        redirect_stderr(io) do
            render_svg(p)
        end
        close(io)
        read(path, String)
    end
    @test occursin("before it moves to the next value", said_by(data(zig) + area + x(:c) + y(:v)))
    @test !occursin("before it moves to the next value", said_by(data(zig) + area * mean + x(:c) + y(:v)))
    # `line` asks the same question, and one long series is not a zigzag.
    @test occursin("before it moves to the next value", said_by(data(zig) + line + x(:c) + y(:v)))
    one = (day = collect(0.0:39.0), v = [Float64(i % 7) for i in 0:39])
    @test said_by(data(one) + line + x(:day) + y(:v)) == ""
    # A split narrows the question rather than ending it: two flowers of one
    # species share each measurement, so `color(species)` alone still zigzags.
    long = (m = repeat(["a", "b"], 4), cm = [1.0, 2.0, 1.5, 2.5, 3.0, 1.0, 3.5, 1.5],
            species = vcat(fill("s", 4), fill("v", 4)),
            flower = ["f1", "f1", "f2", "f2", "f3", "f3", "f4", "f4"])
    @test occursin("within each series `color(species)` makes",
                   said_by(data(long) + line + x(:m) + y(:cm) + color(:species)))
    @test !occursin("before it moves to the next value",
                    said_by(data(long) + line + x(:m) + y(:cm) + color(:species) + group(:flower)))
    # A rank stored as text turns a line, joined rank by rank; with one row per
    # year in each series, the note offers `path`, which keeps the table's order.
    ranks = (year = [1.0, 2.0, 3.0, 1.0, 2.0, 3.0], rank = ["1st", "2nd", "1st", "2nd", "1st", "2nd"],
             country = ["a", "a", "a", "b", "b", "b"])
    bump = said_by(data(ranks) + line + x(:year) + y(:rank) + color(:country))
    @test occursin("in the order the table holds them, use `path`", bump)
    # Turned, the rows at one rank run straight along it, so the note claims no zigzag.
    @test !occursin("zigzag", bump)
end

# A summarized point reads its orientation as a bar does: with the category on
# `y` it summarizes along `x`, one dot per category, where it drew every row.
# The same block runs in all four bindings.
@testset "a summarized point lies on its side as a bar does" begin
    side = (life = [40.0, 50.0, 60.0, 45.0, 55.0, 65.0], year = ["a", "a", "a", "b", "b", "b"])
    @test Base.count("<circle", render_svg(data(side) + point * median + x(:life) + y(:year))) == 2
end

# A flow's bands are fills, so `pattern` hatches them; the legend drew the hatch
# while every band stayed solid. The same block runs in all four bindings.
@testset "a flow band draws the pattern its legend shows" begin
    fl = (a = ["p", "p", "q", "q"], b = ["u", "v", "u", "v"], n = [3.0, 2.0, 4.0, 1.0])
    svg = render_svg(data(fl) + ribbon * flow(:a, :b) + y(:n) + pattern(:a))
    @test occursin(r"<path d=\"M [^\"]*\" fill=\"url\(#", svg)
end

# A flow that leaves a category's rows out for a missing stage draws no band for
# it, so the legend keys it no more. The same block runs in all four bindings.
@testset "a legend keys only the categories the plot colored" begin
    gone = (a = ["p", "p", "q", "gone"], b = ["u", "v", "u", missing], n = [3.0, 2.0, 4.0, 5.0])
    svg = redirect_stderr(devnull) do
        render_svg(data(gone) + ribbon * flow(:a, :b) + y(:n) + color(:a))
    end
    @test !occursin(">gone</text>", svg) && occursin(">q</text>", svg)
end

# Under `repel` an empty label names nothing: no text and no leader line, where
# it drew a leader to nothing. The same block runs in all four bindings.
@testset "an empty label under repel draws no text and no leader" begin
    emp = (x = [Float64(i % 4) for i in 0:11], y = [div(i, 4) * 0.2 for i in 0:11],
           lab = vcat(["named"], fill("", 11)))
    svg = render_svg(data(emp) + point + x(:x) + y(:y) + text * repel + label(:lab))
    @test Base.count("stroke-width=\"0.7\"", svg) <= 1 && !occursin("></text>", svg)
end

# A pattern key over a different `color` column takes neutral ink, not the color
# map's first hue, which read as an association with that category. The same
# block runs in all four bindings.
@testset "a pattern key beside another color column takes neutral ink" begin
    pk = (c = ["a", "a", "b", "b"], sex = ["m", "f", "m", "f"], kept = ["yes", "no", "no", "yes"],
          n = [3.0, 2.0, 4.0, 1.0])
    svg = render_svg(data(pk) + bar * sum * dodge + x(:c) + y(:n) + color(:sex) + pattern(:kept))
    @test occursin("#3c3c46", split(svg, "Kept")[2])
end

# A facet panel draws its share of a layer on the whole layer's size scale, the
# one the legend decodes, so the low panel's largest dot is not drawn at the
# largest size. The same block runs in all four bindings.
@testset "a facet panel reads the whole layer's size scale" begin
    sh = (x = [1.0, 2.0, 3.0, 1.0, 2.0, 3.0], y = [1.0, 2.0, 3.0, 2.0, 3.0, 4.0],
          n = [1.0, 2.0, 3.0, 10.0, 20.0, 30.0], g = ["low", "low", "low", "high", "high", "high"])
    radii(svg) = sort([m.captures[1] for m in eachmatch(r"<circle[^>]* r=\"([^\"]*)\"", svg)])
    whole = radii(render_svg(data(sh) + point + x(:x) + y(:y) + size(:n)))
    faceted = radii(render_svg(data(sh) + point + x(:x) + y(:y) + size(:n) | facet(:g)))
    @test length(whole) == 9
    @test faceted == whole
end

# A dot under a summary is sized by its group's mean, so the size key decodes the
# means rather than the raw column. The same block runs in all four bindings.
@testset "a size key under a summary reads the summaries" begin
    svg = render_svg(data((g = ["a", "a", "b", "b"], v = [10.0, 30.0, 50.0, 70.0])) +
                     point * mean + x(:g) + y(:v) + size(:v))
    # The key's top row and the axis's top tick both read 60; the raw column's
    # ends, 10 and 70, appear nowhere.
    @test Base.count(">60</text>", svg) == 2
    @test !occursin(">10</text>", svg) && !occursin(">70</text>", svg)
end

# A legend that would leave its panel narrower than itself is left out and said,
# where the panel of a thin plot went to a negative width in silence. The same
# block runs in all four bindings.
@testset "a legend too wide for its plot is left out and said" begin
    lw = (x = [1.0, 2.0, 3.0, 4.0], y = [1.0, 2.0, 3.0, 4.0],
          g = ["a long category", "another long one", "a", "b"])
    page = (data(lw) + point + x(:x) + y(:y)) |
           (data(lw) + point + x(:x) + y(:y) + color(:g) + theme(width = 150))
    path, io = mktemp()
    svg = redirect_stderr(io) do
        render_svg(page)
    end
    close(io)
    @test occursin("`G` legend needs", read(path, String))
    @test !occursin(">G</text>", svg)
end

# A legend left out for height gives its width back: the panel takes the whole
# width, as the plot with no key does, and the note names the channel to turn
# off. Only a plot in an arrangement hears about the arrangement. The same block
# runs in all four bindings.
@testset "a legend left out for height gives its width back" begin
    lt = (x = Float64.(1:150), y = Float64.((1:150) .% 7), g = ["place number $i" for i in 1:150])
    clip(svg) = match(r"<clipPath[^>]*><rect([^>]*)>", svg).captures[1]
    path, io = mktemp()
    keyed = redirect_stderr(io) do
        render_svg(data(lt) + point + x(:x) + y(:y) + color(:g))
    end
    close(io)
    said = read(path, String)
    plain = render_svg(data(lt) + point + x(:x) + y(:y))
    @test clip(keyed) == clip(plain)
    @test occursin("Set `legend` to false in `color(g)`", said)
    @test !occursin("arrangement", said)
    @test !occursin(">G</text>", keyed)
end

# A y name goes where its panel went: in `(a | b) / c` with `c` sharing a column
# with `b`, the page moves `c`'s panel to run under `b`, and its name stayed at the
# cell's edge, 450px away. The same block runs in all four bindings.
@testset "a y name follows a panel a shared column moved" begin
    yn = (speed = [4.0, 7.0, 8.0, 12.0, 15.0, 18.0, 20.0, 24.0],
          dist = [2.0, 4.0, 16.0, 24.0, 36.0, 56.0, 64.0, 120.0])
    svg = render_svg(((data(yn) + point + x(:dist) + y(:speed)) |
                      (data(yn) + point + x(:speed) + y(:dist))) /
                     (data(yn) + bar * bin + x(:speed)))
    at = match(r"rotate\(-90 ([0-9.]+) [^)]*\)[^>]*>Count</text>", svg)
    @test at !== nothing && parse(Float64, at.captures[1]) > 300
end

# Two folded facets stacked on a shared column keep their own width: each was
# squeezed into one column's width, the rest of its cell empty. The same block
# runs in all four bindings.
@testset "a folded facet sharing a column keeps its width" begin
    fw = (speed = [4.0, 7.0, 8.0, 12.0, 15.0, 18.0], dist = [2.0, 4.0, 16.0, 24.0, 36.0, 56.0],
          g = ["a", "b", "c", "a", "b", "c"])
    svg = render_svg((data(fw) + point + x(:speed) + y(:dist) | facet(:g, wrap = 2)) /
                     (data(fw) + point + x(:speed) + y(:speed) | facet(:g, wrap = 2)))
    cells = split(svg, "<svg ")[3:end]
    reach = [maximum(parse(Float64, m.captures[1]) + parse(Float64, m.captures[2]) for m in
                 eachmatch(r"<clipPath id=\"[^\"]*\"><rect x=\"([^\"]*)\" y=\"[^\"]*\" width=\"([^\"]*)\"", c))
             for c in cells]
    @test length(reach) == 2
    @test all(>(600), reach)
end

# A `data()` at the end of a sentence has no mark after it to read its table, so
# it is refused, where the plot drew as though it had never been written. A
# description of the plot still prints. The same block runs in all four bindings.
@testset "a trailing data() is refused" begin
    actuals = (year = [2019.0, 2020.0, 2021.0], sales = [1.0, 2.0, 3.0])
    forecast = (year = [2024.0, 2025.0], sales = [6.0, 7.0])
    p = data(actuals) + x(:year) + y(:sales) + line + point + data(forecast; name = "forecast")
    said = try
        render_svg(p); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("`data(forecast)` ends the sentence", said)
    @test occursin("line + point", sprint(show, p))
end

# A plot-wide channel that every mark overrides reaches nothing, so it is refused,
# where it drew as though it had never been written. The same block runs in all
# four bindings.
@testset "a plot-wide channel every mark overrides is refused" begin
    ov = (gdp = [1.0, 2.0, 3.0], life = [4.0, 5.0, 6.0], pop = [7.0, 8.0, 9.0])
    said = try
        render_svg(data(ov) + x(:gdp) + y(:life) + size(:pop) + point + size(:life)); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("`point` maps `size(life)`", said)
    @test occursin("reaches none of them", said)
end

# A `nest()` plot has no axes, so the settings that describe one are refused,
# where each was accepted and drew the same bytes as the sentence without it. The
# same block runs in all four bindings.
@testset "a nest refuses the settings of an axis" begin
    nt = (g = ["a", "b", "c"], v = [3.0, 2.0, 1.0])
    said(p) = try
        render_svg(p); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("`theme(grid = )`",
                   said(data(nt) + bar * sum + y(:v) + color(:g) + nest() + theme(grid = "both")))
    @test occursin("`y(v, tick_count = 3)`",
                   said(data(nt) + bar * sum + y(:v, tick_count = 3) + color(:g) + nest()))
    @test occursin("under `bar * sum`",
                   said(data(nt) + bar * sum + y(:v, limits = (0, 10)) + color(:g) + nest()))
end

# `order()` needs a column: `order(desc = true)` alone raised Julia's
# `MethodError`. The refusal names the spelling that runs a category axis
# backward. The same block runs in all four bindings.
@testset "order() with no column is refused by name" begin
    said(f) = try
        f(); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("`order(desc = true)` names no column", said(() -> order(desc = true)))
    @test occursin("`order(:<category>, desc = true)`", said(() -> order(desc = true)))
    @test occursin("`order()` names no column", said(() -> order()))
end

# A density's tails reach three bandwidths past its rows, and composed over a
# scatter they stretched the scatter's shared axis below zero. Four bindings, one
# block.
@testset "a marginal density keeps the scatter's own extent" begin
    cars = (speed = [4.0, 7.0, 8.0, 12.0, 15.0, 18.0, 20.0, 24.0],
            dist = [2.0, 4.0, 16.0, 24.0, 36.0, 56.0, 64.0, 120.0])
    page = render_svg((data(cars; name = "cars") + line * density + x(:speed)) /
                      (data(cars; name = "cars") + point + x(:speed) + y(:dist)))
    @test occursin(">25</text>", page) && !occursin(">30</text>", page)
    @test !occursin(">-", page) && !occursin(">\u2212", page)
    @test occursin("-rows\"><rect", page)
end

# A meridian `rule` on an Equal Earth map is drawn through the projection, so it
# bends toward the poles as the meridian does; it was a straight vertical line.
# Mercator keeps it straight. Four bindings, one block.
@testset "a meridian rule follows the meridian on an Equal Earth map" begin
    places = (lon = [0.0, 150.0, -150.0, 0.0, 0.0], lat = [0.0, 0.0, 0.0, 60.0, -60.0])
    drawn(p) = render_svg(data(places; name = "places") + point + x(:lon) + y(:lat) +
                          data((lon = [90.0],); name = "mer") + rule +
                          style(color = "firebrick") + map(preserve = p))
    curve = r"<polyline points=\"[^\"]*\" fill=\"none\" stroke=\"firebrick\""
    @test occursin(curve, drawn("area"))
    @test !occursin(curve, drawn("angle"))
end

# A layer that does not play is drawn once in a played cube, as on a flat plot:
# under the moments when written before every played layer. Four bindings, one
# block.
@testset "a still layer in a played cube is drawn once" begin
    dots = (x = [1.0, 2.0, 3.0, 4.0], y = [1.0, 3.0, 2.0, 4.0], z = [2.0, 1.0, 4.0, 3.0],
            year = [1957.0, 1957.0, 1962.0, 1962.0])
    cube = render_svg(data(dots; name = "dots") + x(:x) + y(:y) + z(:z) + space() +
                      point + style(color = "firebrick") + point + play(:year))
    @test Base.count("fill=\"firebrick\"", cube) == 4
end

# `text` maps `size` (8 to 24 px) and `opacity` as `point` does, and stands in the
# cube; the line that parts a group-only pile is the panel's own color. Four
# bindings, one block.
@testset "text maps size and opacity and stands in the cube; a pile's line is the panel's color" begin
    m = (g = [1.0, 2.0, 3.0], s = [3.0, 1.0, 2.0], b = [10.0, 20.0, 30.0], who = ["a", "b", "c"])
    sized = render_svg(data(m; name = "m") + text + x(:g) + y(:s) + label(:who) +
                       GrammarOfGraphics.size(:b))
    @test occursin(r"font-size=\"24.0\" fill=\"[^\"]*\" fill-opacity=\"1.000\">c</text>", sized)
    @test occursin(r"font-size=\"8.0\" fill=\"[^\"]*\" fill-opacity=\"1.000\">a</text>", sized)
    faded = render_svg(data(m; name = "m") + text + x(:g) + y(:s) + label(:who) + opacity(:b))
    @test occursin("fill-opacity=\"0.950\">c</text>", faded)
    cube = render_svg(data(m; name = "m") + point + text + x(:g) + y(:s) + z(:b) +
                      label(:who) + space())
    @test occursin(">b</text>", cube)
    q = (q = ["Q1", "Q1", "Q2", "Q2"], k = ["r", "o", "r", "o"], v = [4.0, 3.0, 5.0, 6.0])
    pile = render_svg(data(q; name = "q") + bar * stack + x(:q) + y(:v) + group(:k) +
                      theme(background = "linen"))
    @test occursin("stroke=\"linen\"", pile)
end

# A stated end of the domain is the density's floor: `limits = (0, nothing)` starts
# the curve at 0, corrected there, where without it the tail runs below 0. Four
# bindings, one block.
@testset "a stated floor starts the density at 0" begin
    d = (v = [0.5, 1.0, 1.5, 2.0, 3.0, 5.0, 8.0],)
    function start(svg)
        zero = parse(Float64, match(r"<text x=\"([0-9.]+)\"[^>]*>0</text>", svg).captures[1])
        first = parse(Float64, match(r"<polyline points=\"([0-9.]+),", svg).captures[1])
        first - zero
    end
    @test abs(start(render_svg(data(d; name = "d") + line * density +
                               x(:v, limits = (0, nothing))))) < 0.01
    @test start(render_svg(data(d; name = "d") + line * density + x(:v))) < -1
end

# A channel needs a column too: `y(limits = (0, 60))` raised Julia's `MethodError`,
# while R's sent an empty name the engine drew. Refused toward the column the
# setting belongs beside. The same block runs in all four bindings.
@testset "a channel with no column is refused by name" begin
    said(f) = try
        f(); ""
    catch e
        sprint(showerror, e)
    end
    m = said(() -> y(limits = (0, 60)))
    @test occursin("`y()` names no column", m)
    @test occursin("`y(:count, limits = (0, 60))`", m)
    @test occursin("leave `y()` out", m)
    @test occursin("`x(:life, limits = (0, 90))`", said(() -> x(scale = "log")))
    for (name, atom) in (("color", color), ("group", group), ("label", label), ("facet", facet))
        @test occursin("`$name()` names no column", said(() -> atom()))
    end
end

# `order()` ranks a category by the layer's statistic over all of its rows, never by
# one piece of a split. `a` totals 11 from a first piece of 1 and `b` totals 6 from
# a first piece of 5, so ranking by the first piece put `b` first.
@testset "order() ranks a split category by its whole statistic" begin
    pieces = (g = ["a", "a", "b", "b"], era = ["e1", "e2", "e1", "e2"], v = [1.0, 10.0, 5.0, 1.0])
    svg = render_svg(data(pieces) + bar * sum + x(:g) + y(:v) + color(:era) + order(:v, desc = true))
    function tick_x(name)
        stop = first(findfirst(">$(name)</text>", svg))
        from = last(findprev("<text x=\"", svg, stop)) + 1
        parse(Float64, Base.split(svg[from:end], '"')[1])
    end
    @test tick_x("a") < tick_x("b")
end

# In a `nest()` every layer packs its own rows, so a summed layer beside a plain
# one lays out two sets of regions, and the names landed in other groups'
# regions. The same block runs in all four bindings.
@testset "a nest refuses layers that pack different rows" begin
    pk2 = (g = ["a", "a", "b", "c"], v = [3.0, 1.0, 2.0, 1.0])
    said = try
        render_svg(data(pk2) + bar * sum + y(:v) + color(:g) + text + label(:g) + nest()); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("`bar * sum` packs one region per group", said)
end

# A layout makes `degree`, so the table does not hold it, and nodes sized by it
# drew no key. The key reads the frame the nodes were drawn from. The same block
# runs in all four bindings.
@testset "a size on a layout's degree draws its key" begin
    hub = (a = fill("Hub", 4), b = ["p", "q", "r", "s"])
    svg = render_svg(data(hub) + edge * layout(:a, :b) + point * layout(:a, :b) +
                     size(:degree) + network())
    @test occursin(">Degree</text>", svg)
end

# A key takes the opacity its layer was set to: areas drawn at 1.0 were keyed at
# 0.82, paler than the bands they name. The same block runs in all four bindings.
@testset "a key takes its layer's set opacity" begin
    op = (x = [1.0, 2.0, 1.0, 2.0], y = [1.0, 2.0, 2.0, 3.0], g = ["a", "a", "b", "b"])
    svg = render_svg(data(op) + area + x(:x) + y(:y) + color(:g) + style(opacity = 1))
    @test occursin("fill-opacity=\"1.000\"", split(svg, ">G</text>")[2])
end

# A histogram's axis reaches its bins' outer edges: at three bins the first bar
# started at x = -78 and the panel cut 40% of it away. The same block runs in all
# four bindings.
@testset "a histogram's end bars are drawn whole" begin
    hv = (v = [(i % 17) * 1.3 for i in 0:39],)
    svg = render_svg(data(hv) + bar * bin(3) + x(:v))
    bars = collect(eachmatch(r"<rect x=\"([-0-9.]+)\" y=\"[-0-9.]+\" width=\"([0-9.]+)\" height=\"[0-9.]+\" fill=\"#4e79a7\"", svg))
    @test length(bars) == 3
    @test all(parse(Float64, m.captures[1]) >= 0 &&
              parse(Float64, m.captures[1]) + parse(Float64, m.captures[2]) <= 800 for m in bars)
end

# A flow's count axis is ticked over its whole range, as a partition's is: two
# stages labeled 500 / 1000 / 1500 and left out 0 and 2000. The same block runs in
# all four bindings.
@testset "a flow's count axis is ticked over its whole range" begin
    ft = (a = ["p", "p", "q", "q"], b = ["u", "v", "u", "v"], n = [900.0, 500.0, 300.0, 500.0])
    svg = render_svg(data(ft) + ribbon * flow(:a, :b) + y(:n))
    @test occursin(">0</text>", svg) && occursin(">2K</text>", svg)
end

# Only a flat plot offers its axes to a page, so two stacked map projections each
# label their own longitude, where the top one was read against the bottom one's.
# The same block runs in all four bindings.
@testset "only a flat plot offers its axes to a page" begin
    mp = (lon = [-150.0, -20.0, 60.0, 150.0], lat = [-40.0, 10.0, 30.0, 60.0])
    svg = render_svg((data(mp) + point + x(:lon) + y(:lat) + map(preserve = "area")) /
                     (data(mp) + point + x(:lon) + y(:lat) + map()))
    @test Base.count(">0\u00b0</text>", svg) == 4
end

# A map's meridians are the curves its projection makes: Equal Earth bends them,
# and Mercator keeps them straight. They were drawn straight in both. The same
# block runs in all four bindings.
@testset "a map's meridians are the curves its projection makes" begin
    mt = (lon = [176.0, 180.0, 186.0, 178.0], lat = [-38.0, -20.0, -15.0, -30.0])
    curve = r"<polyline points=\"[^\"]*\" fill=\"none\"/>"
    @test occursin(curve, render_svg(data(mt) + point + x(:lon) + y(:lat) + map()))
    @test !occursin(curve, render_svg(data(mt) + point + x(:lon) + y(:lat) + map(preserve = "angle")))
end

# A globe's labels are clipped by the panel, not by the disk: a name beside a place
# near the limb lost its last letters. The same block runs in all four bindings.
@testset "a globe's labels are clipped by the panel, not the disk" begin
    gl = (lon = [-150.0, 10.0], lat = [61.0, 50.0], name = ["Anchorage", "Frankfurt"])
    svg = render_svg(data(gl) + point + x(:lon) + y(:lat) + text + label(:name) + globe())
    # Frankfurt faces the default view; Anchorage is behind the sphere.
    @test occursin(">Frankfurt</text>", svg)
    groups = collect(eachmatch(r"<g clip-path=\"url\(#[^)]*\)", split(svg, ">Frankfurt</text>")[1]))
    @test !isempty(groups) && occursin("-labels)", groups[end].match)
end

# A cube's floor names every category: a name that met its neighbor was dropped at
# once, as a number is, and "Americas" went missing. The same block runs in all four
# bindings.
@testset "a cube's floor names every category" begin
    conts = ["Asia", "Europe", "Africa", "Americas", "Oceania"]
    cf = (life = [40.0 + i % 43 for i in 0:59], continent = [conts[i % 5 + 1] for i in 0:59])
    svg = render_svg(data(cf) + bar * bin(12) + x(:life) + y(:continent) + space())
    @test all(occursin(">$k</text>", svg) for k in conts)
end

# Zero is written 0 on an axis counted in thousands or millions: 0K and 0M read as
# a quantity where there is none. The same block runs in all four bindings.
@testset "zero is written 0 on a thousands axis" begin
    svg = render_svg(data((g = ["a", "b", "c"], v = [1200.0, 2500.0, 4100.0])) + bar + x(:g) + y(:v))
    @test occursin(">0</text>", svg) && !occursin(">0K</text>", svg)
end

# An unmapped layer beside a color legend is neutral: in the palette's first hue it
# read as the legend's first category. A texture legend's swatches take the ink
# their marks take. The same block runs in all four bindings.
@testset "an unmapped layer beside a color legend is neutral" begin
    nt = (x = [1.0, 2.0, 3.0, 4.0], y = [1.0, 3.0, 2.0, 4.0], g = ["a", "b", "a", "b"])
    @test occursin(r"<polyline [^>]*stroke=\"#3c3c46\"", render_svg(data(nt) + x(:x) + y(:y) + point + color(:g) + line))
    @test occursin(r"<polyline [^>]*stroke=\"#4e79a7\"", render_svg(data(nt) + x(:x) + y(:y) + point + line))
    nb = (a = ["p", "q", "r"], b = [3.0, 5.0, 4.0], g = ["u", "v", "w"])
    @test !occursin("#4e79a7", render_svg(data(nb) + bar + x(:a) + y(:b) + pattern(:g) + style(color = "firebrick")))
end

# A polar step draws its closing jump: on a wrapped angle the last category is
# adjacent to the first, so the value changes at the first spoke as it does at
# every other. The same block runs in all four bindings.
@testset "a polar step draws its closing jump" begin
    svg = render_svg(data((g = ["a", "b", "c", "d"], v = [1.0, 4.0, 2.0, 3.0])) + step + x(:g) + y(:v) + polar())
    @test occursin("Z\" stroke=", svg)
end

# A stated angle domain is the whole turn: the bins are cut on it and the axis is
# not widened past it, so 0 is at the top. The same block runs in all four bindings.
@testset "a stated angle domain is the whole turn" begin
    svg = render_svg(data((deg = [2.6 + i * 9.2 for i in 0:39],)) + bar * bin + x(:deg, limits = (0, 360)) + polar())
    @test occursin("text-anchor=\"middle\">0</text>", svg)
end

# A written value outside a stated domain is left out: a count of 3 has no place on
# `y(:count, limits = (0, 2))`, where it was drawn cut off at the top. The same block
# runs in all four bindings.
@testset "a written value outside a stated domain is left out" begin
    svg = render_svg(data((g = ["a", "a", "a", "b"],)) + bar * count + x(:g) + y(:count, limits = (0, 2)))
    @test length(collect(eachmatch(r"<rect[^>]*fill=\"#4e79a7\"", svg))) == 1
end

# A limit on `color`, `size` or `opacity` judges the value a transform computes, and
# never the rows behind it: a mean of 40 was drawn as a mean of 20, because a row of
# 100 was cut first. The same block runs in all four bindings.
@testset "a color limit judges the value a transform computes" begin
    rows = (g = ["a", "a", "a", "a", "b", "b"], h = fill("k", 6), v = [10.0, 20.0, 30.0, 100.0, 50.0, 60.0])
    means = (g = ["a", "b"], h = ["k", "k"], v = [40.0, 55.0])
    function cells(sentence)
        path, io = mktemp()
        svg = redirect_stderr(io) do
            render_svg(sentence + x(:g) + y(:h))
        end
        close(io)
        [m.match for m in eachmatch(r"<rect[^>]*crispEdges[^>]*>", svg)], read(path, String)
    end
    drawn, said = cells(data(rows) + zone * mean + color(:v, limits = (0, 60)))
    @test length(drawn) == 2 && said == ""
    @test drawn == cells(data(means) + zone + color(:v, limits = (0, 60)))[1]
    drawn, said = cells(data(rows) + zone * mean + color(:v, limits = (45, 60)))
    @test length(drawn) == 1 && occursin("leaves out 1 of 2 computed values", said)
    @test occursin("leaves nothing to draw",
                   refusal_of(() -> cells(data(rows) + zone * mean + color(:v, limits = (70, 90)))))
end

# `outside = "end"` keeps a value past the limits, painted as the end it passed, and
# the legend marks that end. It needs limits, and a channel that measures. The same
# block runs in all four bindings.
@testset "a value past the limits takes the end it passed, and the legend says so" begin
    four = (a = [1, 2, 3, 4], v = [0.0, 10.0, 100.0, 200.0])
    past = data(four) + point + x(:a) + y(:a)
    svg = render_svg(past + color(:v, limits = (10, 100), outside = "end"))
    inks = [m[1] for m in eachmatch(r"<circle[^>]*fill=\"(#[0-9a-f]{6})\"", svg)]
    @test length(inks) == 4 && inks[1] == inks[2] && inks[3] == inks[4] && inks[2] != inks[3]
    @test occursin(">≤ 10<", svg) && occursin(">≥ 100<", svg)
    @test occursin("so no value is outside",
                   refusal_of(() -> render_svg(past + color(:v, outside = "end"))))
    @test occursin("a value it does not have", refusal_of(() -> render_svg(
        data(four) + point + x(:a, limits = (1, 3), outside = "end") + y(:a))))
    @test occursin("is \"end\" or \"drop\"",
                   refusal_of(() -> color(:v, limits = (1, 2), outside = "clip")))
end

# `levels` and `at` cut a color, a size or an opacity into classes. A color's legend is a
# strip in steps with each cut's value where the color changes, and the other two draw
# each class beside its range of values. One column cut alike on two of them has one
# legend. The same block runs in all four bindings.
@testset "a scale in classes prints its cuts or its ranges, once for one column" begin
    t = (a = [1, 2, 3, 4, 5, 6], v = [3.3, 9.9, 10.0, 18.0, 31.0, 49.6],
         day = [Dates.Date(2024, 1, 10) + Dates.Day(20i) for i in 0:5])
    p = data(t) + point + x(:a) + y(:a)
    inks(svg) = [m[1] for m in eachmatch(r"<circle[^>]*fill=\"(#[0-9a-f]{6})\"", svg)]
    key(svg) = [m[1] for m in eachmatch(r">([^<>]+)</text>", svg)]
    round_cuts = render_svg(p + color(:v, levels = 5))
    ink = inks(round_cuts)
    @test length(unique(ink)) == 4 && ink[1] == ink[2] && ink[2] != ink[3] && ink[3] == ink[4]
    @test key(round_cuts)[end-5:end] == ["50", "40", "30", "20", "10", "0"]
    @test !occursin("linearGradient", round_cuts)
    @test key(render_svg(p + color(:v, at = [10, 30])))[end-2:end] == ["V", "30", "10"]
    @test length(unique(inks(render_svg(p + color(:v, at = 10))))) == 2
    @test key(render_svg(p + color(:day, at = Dates.Date(2024, 3, 1))))[end] == "2024-03-01"
    sized = render_svg(p + GrammarOfGraphics.size(:v, at = [10, 30]))
    r = [m[1] for m in eachmatch(r"<circle[^>]* r=\"([0-9.]+)", sized)]
    @test r[1] == r[2] && r[2] != r[3] && r[3] == r[4] && r[4] != r[5] && r[7:9] == r[[1, 3, 5]]
    ranges = ["V", "&lt; 10", "10 to 30", "≥ 30"]
    @test key(sized)[end-3:end] == ranges
    @test key(render_svg(p + opacity(:v, levels = 5)))[end-4:end] ==
          ["0 to 10", "10 to 20", "20 to 30", "30 to 40", "40 to 50"]
    one = render_svg(p + color(:v, at = [10, 30]) + GrammarOfGraphics.size(:v, at = [10, 30]))
    @test key(one)[end-3:end] == ranges && Base.count(==("V"), key(one)) == 1
    @test inks(one)[7:9] == inks(one)[[1, 3, 5]]
    @test occursin("takes `levels` or `at`, not both",
                   refusal_of(() -> render_svg(p + color(:v, levels = 3, at = 10))))
    @test occursin("nothing to cut into classes",
                   refusal_of(() -> render_svg(data(t) + point + x(:a, levels = 3) + y(:a))))
    @test occursin("no range along it to cut into classes",
                   refusal_of(() -> render_svg(p + play(:a, at = 3))))
    @test occursin("one positive whole number", refusal_of(() -> color(:v, levels = 2.5)))
    @test occursin("one or more numbers", refusal_of(() -> color(:v, at = "ten")))
end

# A banded crater leaves its middle to the bands below: each level is one region
# with its rings under even-odd, so a crater's middle is not painted as its highest
# band. The same block runs in all four bindings.
@testset "a banded crater leaves its middle to the bands below" begin
    i = 0:299
    r = [3 + 0.25 * sin(1.3 * k) for k in i]
    ring = (a = [r[k + 1] * cos(0.37 * k) for k in i], b = [r[k + 1] * sin(0.37 * k) for k in i])
    svg = render_svg(data(ring) + zone * density(levels = 6) + x(:a) + y(:b))
    @test occursin("fill-rule=\"evenodd\"", svg) && !occursin("<polygon", svg)
end

# A zone that reads its positions checks their columns: `zone * density` with a
# misspelled `y` drew an empty panel in silence, where `point` refuses it. The same
# block runs in all four bindings.
@testset "a zone that reads its positions checks their columns" begin
    zt = (a = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0], b = [2.0, 1.0, 4.0, 3.0, 6.0, 5.0])
    said = try
        render_svg(data(zt) + zone * density + x(:a) + y(:bb)); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("`y(bb)` refers to a column that is not in the data", said)
end

# A plot that gives up its y axis keeps no margin under a shared x: in
# `top / (left | right)`, `right` gives its y axis to `left` and shares its x with
# `top`, and it kept a blank strip where the axis would have been. The same block
# runs in all four bindings.
@testset "a plot that gives up its y axis keeps no margin under a shared x" begin
    gt = (u = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0], v = [0.0012, 0.0031, 0.0054, 0.0087, 0.0102, 0.014],
          w = [3.0, 1.0, 4.0, 1.0, 5.0, 9.0])
    left = data(gt) + point + x(:w) + y(:v)
    right = data(gt) + point + x(:u) + y(:v)
    top = data(gt) + bar * bin + x(:u)
    last_panel(svg) = match(r"<clipPath[^>]*><rect x=\"([^\"]*)\"", last(split(svg, "<svg "))).captures[1]
    # To a hundredth of a pixel: the edge is written at full precision, and the room
    # kept for the first x label reaches it by two sums whose last bits can differ.
    @test abs(parse(Float64, last_panel(render_svg(top / (left | right)))) -
              parse(Float64, last_panel(render_svg(left | right)))) < 0.01
end

# The title follows a panel a ratio shortened, as the names beside it do: left at
# the top of the rectangle, it stood far over a map set beside a globe. The same
# block runs in all four bindings.
@testset "the title follows a panel a ratio shortened" begin
    svg = render_svg(data((u = [1.0, 2.0, 3.0, 4.0], v = [1.0, 2.0, 3.0, 4.0])) + point + x(:u) + y(:v) +
                     title("Wide") + theme(ratio = 3))
    m = match(r"<text x=\"[^\"]*\" y=\"([^\"]*)\"[^>]*font-weight=\"600\"", svg)
    @test parse(Float64, m.captures[1]) > 100
end

# An area refused in the cube gets its own direction: it said "A `area`" and called
# `path` "`area` with that sort removed", which is `line`'s sentence. The same block
# runs in all four bindings.
@testset "an area refused in the cube gets its own direction" begin
    t = (a = [1.0, 2.0, 3.0, 4.0], b = [2.0, 1.0, 4.0, 3.0], c = [5.0, 6.0, 7.0, 8.0])
    said = try
        render_svg(data(t) + x(:a) + y(:b) + area + z(:c)); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("An `area` in space", said) && occursin("draw the area's edge with `path`", said)
end

# save_svg writes the drawing byte for byte, returns its path, refuses a path not
# ending in `.svg` toward the same path with that ending, and draws before it writes,
# so a refused plot leaves the file there as it was. The same block runs in all four
# bindings.
@testset "save_svg writes the drawing byte for byte and refuses a wrong ending" begin
    t = (a = [1.0, 2.0], b = [3.0, 4.0])
    p = data(t) + point + x(:a) + y(:b)
    file = joinpath(tempdir(), "gog-save-svg.svg")
    @test save_svg(p, file) == file
    bytes = read(file)
    @test bytes == Vector{UInt8}(render_svg(p))
    said = try
        save_svg(p, joinpath(tempdir(), "life.png")); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("life.svg\")`", said)
    try
        save_svg(data(t) + point + x(:a) + y(:missing_col), file)
    catch
    end
    @test read(file) == bytes
    rm(file)
end

# save_json writes the request the engine reads, holding only the columns the
# sentence names, and the engine draws the plot from that file byte for byte, an
# arrangement as well as a plot. It is written even for a plot the engine refuses,
# since that refusal may be the bug being reported. A path not ending in `.json`
# and a value that is not a plot are refused. The same block runs in all four
# bindings.
@testset "save_json writes what the engine reads, and the engine redraws it byte for byte" begin
    t = (a = [1.0, 2.5], b = [3.0, 4.0], email = ["as@ex.com", "bj@ex.com"])
    p = data(t) + point + x(:a) + y(:b)
    file = joinpath(tempdir(), "gog-save-json.json")
    drawn_from(path) = read(pipeline(`$(find_gog_cli())`; stdin = path), String)
    @test save_json(p, file) == file
    text = read(file, String)
    @test !occursin("email", text) && !occursin("ex.com", text)
    @test endswith(text, "}\n")
    @test drawn_from(file) == render_svg(p)
    page = p | (data(t) + bar + x(:a) + y(:b))
    save_json(page, file)
    @test drawn_from(file) == render_svg(page)
    save_json(data(t) + point + x(:a) + y(:missing_col), file)
    @test occursin("missing_col", read(file, String))
    @refuses save_json(p, joinpath(tempdir(), "life.txt")) "life.json\")`"
    @refuses save_json(point, file) "this is not a plot"
    # A table is not a plot either, and is told so in gog's words rather than
    # Julia's `MethodError`, as the other three bindings tell it.
    for table in (t, Dict("a" => [1.0, 2.5], "b" => [3.0, 4.0]))
        @refuses save_json(table, file) "this is not a plot"
        @refuses save_svg(table, joinpath(tempdir(), "p.svg")) "this is not a plot"
    end
    rm(file)
end

# save_png writes one picture at twice the canvas by default, an arrangement as one
# picture too, and refuses a played plot toward save_gif() without touching the file
# already at the path. The size is read from the file's own header (IHDR), so the
# test measures what was written. The same block runs in all four bindings.
@testset "save_png writes one picture at twice the canvas, and refuses a played plot" begin
    function png_size(path)
        head = read(path, 24)
        @test head[1:8] == UInt8[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]
        word(i) = Int(ntoh(reinterpret(UInt32, head[i:i+3])[1]))
        (word(17), word(21))
    end
    t = (a = [1.0, 2.0, 3.0], b = [4.0, 6.0, 5.0], g = ["x", "y", "z"], yr = [1.0, 2.0, 3.0])
    p = data(t) + point + x(:a) + y(:b) + color(:g)
    file = joinpath(tempdir(), "gog-save-png.png")
    @test save_png(p, file) == file
    @test png_size(file) == (1600, 1200)
    save_png(p, file; scale = 1)
    @test png_size(file) == (800, 600)
    save_png(p | (data(t) + bar + x(:g) + y(:b)), file; scale = 1)
    @test png_size(file) == (800, 600)
    before = read(file)
    said = try
        save_png(p + play(:yr), file); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("a PNG holds one picture, and this plot plays 3 frames of `yr`", said)
    @test occursin("`save_gif()` writes every frame", said)
    @test read(file) == before
    @refuses save_png(p, "out/sub/plot.jpg") "\"out/sub/plot.png\""
    @refuses save_png(p, file; scale = Inf) "needs one positive number"
    @refuses save_png(t, file) "this is not a plot"
    @refuses save_png(point, file) "this is not a plot"
    rm(file)
end

# save_png refuses a plot of more than a million shapes, toward `zone * bin`. The
# reader of the SVG stops at a million parts, and its own words named the parser
# ("nodes limit reached"). Five layers of 210,000 rows draw 1,050,000 points, past
# the limit with a fifth of the table one layer would need. No file is written. The
# same block runs in all four bindings.
@testset "save_png refuses a plot of more than a million shapes, toward zone * bin" begin
    n = 210_000
    t = (a = Float64[i % 1000 for i in 0:n-1], b = Float64[i ÷ 1000 for i in 0:n-1])
    p = data(t) + point + point + point + point + point + x(:a) + y(:b)
    file = joinpath(tempdir(), "gog-million.png")
    isfile(file) && rm(file)
    said = try
        save_png(p, file); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("the plot draws more than a million shapes", said)
    @test occursin("`zone * bin` in place of `point`", said)
    @test occursin("`save_svg()`", said) && !occursin("read back", said)
    @test !isfile(file)
end

# subtitle() and caption(): a second line under the title, a line at the foot.
# The subtitle is the middle size and never bold, so the title stays the first
# bold line; the caption is the smallest size at the canvas's foot. Each is one
# string, written once (a second is refused, tested above), it rides with a
# facet, and on an arrangement it is refused toward the plot it describes. The
# same block runs in all four bindings.
@testset "subtitle() is a quieter line under the title and caption() sits at the foot" begin
    t = (a = [1.0, 2.0, 3.0], b = [4.0, 6.0, 5.0])
    p = data(t) + point + x(:a) + y(:b) + title("Title") +
        subtitle("Sub line") + caption("Source: here")
    svg = render_svg(p)
    line_of(text) = filter(l -> occursin(">$(text)</text>", l), split(svg, "\n"))
    sub = line_of("Sub line")
    @test length(sub) == 1 && occursin("font-size=\"13\"", sub[1]) && !occursin("font-weight", sub[1])
    cap = line_of("Source: here")
    @test length(cap) == 1 && occursin("font-size=\"11\"", cap[1]) && occursin("y=\"592.00\"", cap[1])
    faceted = render_svg(data((a = [1.0, 2.0, 3.0, 4.0], b = [4.0, 3.0, 2.0, 1.0], g = ["u", "u", "v", "v"])) +
                         point + x(:a) + y(:b) | facet(:g) + caption("Source: here"))
    @test occursin(">Source: here</text>", faceted)
    @refuses subtitle(3) "needs a string"
    @refuses caption(nothing) "needs a string"
    @refuses (p | p) + subtitle("x") "`(plot + subtitle(\"...\")) | other_plot`"
end

# decimals, short and percent on an axis and a key: a share axis written as a percent,
# through the measure's own name; an axis written short, each tick with its own
# letter; a key's places; `percent` is true or false; and `percent` with `short` is
# refused. The same block runs in all four bindings.
@testset "an axis and a key write their numbers as decimals, short and percent ask" begin
    texts(svg) = Set(last(split(first(split(l, "</text>")), ">"))
                     for l in split(svg, "\n") if occursin("<text", l) && occursin("</text>", l))
    t = (g = ["a", "a", "b", "b", "b"], k = ["u", "v", "u", "u", "v"])
    shares = texts(render_svg(data(t) + bar * count * stack(share = true) + x(:g) +
                              color(:k) + y(:count, percent = true)))
    @test "0%" in shares && "100%" in shares && !("1.0" in shares)
    w = (a = [0.0, 0.3, 1.6, 0.9], people = [0.0, 4e5, 1.5e6, 9e5])
    short = texts(render_svg(data(w) + point + x(:a) + y(:people, short = true)))
    @test all(v -> v in short, ["500K", "1M", "1.5M"])
    keyed = texts(render_svg(data(w) + point + x(:a) + y(:people) + color(:a, decimals = 1)))
    @test all(v -> v in keyed, ["1.6", "0.8", "0.0"])
    @refuses y(:people, percent = "yes") "`percent = ` is true or false"
    @refuses render_svg(data(w) + point + x(:a) + y(:people, short = true, percent = true)) "asks for both `short` and `percent`"
end

# A zone's transform refusal says why and lists what a zone takes: it was one fixed
# sentence that called `bounds` refused, though `zone * bounds` draws. The same
# block runs in all four bindings.
@testset "a zone's transform refusal says why and lists what a zone takes" begin
    t = (a = [1.0, 2.0, 3.0, 4.0], b = [2.0, 1.0, 4.0, 3.0])
    said = try
        render_svg(data(t) + zone * smooth + x(:a) + y(:b)); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("`smooth` fits a curve along a domain", said) && occursin("A zone takes `bin`", said)
end

# A circular tree draws, and `reverse` turns a position around. The same block
# runs in all four bindings.
@testset "a circular tree draws, and `reverse` turns a position around" begin
    ct = (g = ["a", "a", "b", "b", "c", "c"], k = ["u", "v", "u", "v", "u", "v"],
          v = [1.0, 2.0, 2.0, 1.0, 3.0, 3.0])
    round = render_svg(data(ct) + path * cluster(:v, over = :k) + x(:g) + polar())
    rim = render_svg(data(ct) + path * cluster(:v, over = :k) + x(:g) +
                     y(:distance, reverse = true) + polar())
    @test occursin("<polyline", round) && round != rim
    @test render_svg(data(ct) + point + x(:v) + y(:v, reverse = true)) !=
          render_svg(data(ct) + point + x(:v) + y(:v))
    # A measured color turns around too; a categorical color and a shape are
    # refused, each with direction (ruled 2026-12-02).
    @test render_svg(data(ct) + point + x(:v) + y(:v) + color(:v, reverse = true)) !=
          render_svg(data(ct) + point + x(:v) + y(:v) + color(:v))
    @refuses render_svg(data(ct) + point + x(:v) + y(:v) + color(:g, reverse = true)) "takes the palette's next color"
    # The engine's message names the colors in words, never in R's `c(...)`, since
    # every binding shows it (ruled 2026-12-14).
    @refuses render_svg(data(ct) + point + x(:v) + y(:v) + color(:g, reverse = true)) "such as Asia as \"tomato\""
    let m = try render_svg(data(ct) + point + x(:v) + y(:v) + color(:g, reverse = true)); "" catch e; sprint(showerror, e) end
        @test !occursin("c(", m)
    end
    @refuses render_svg(data(ct) + point + x(:v) + y(:v) + shape(:g, reverse = true)) "has no scale to turn around"
    @refuses render_svg(data(ct) + bar * count + x(:g, reverse = true)) "whose order is set with `order()`"
end

# A request carries `reverse` only when the sentence sets it (0.6.4 round (a)).
@testset "a request carries `reverse` only when it is set" begin
    t = (a = [1.0, 2.0, 3.0], b = [3.0, 1.0, 2.0])
    mktempdir() do d
        f = joinpath(d, "plot.json")
        save_json(data(t) + point + x(:a) + y(:b), f)
        @test !occursin("\"reverse\"", read(f, String))
        save_json(data(t) + point + x(:a) + y(:b, reverse = true), f)
        @test occursin("\"reverse\":true", replace(read(f, String), " " => ""))
    end
end

# A power scale places each value at its power, `exponent = 0.5` for a square
# root, and labels the axis in the column's own units (ruled 2026-12-02). Its
# exponent is required, and a request carries it only when it is set. The same
# block runs in all four bindings.
@testset "a power scale draws, needs its exponent, and sends it only when set" begin
    t = (n = [0.0, 100.0, 400.0, 900.0], v = [1.0, 2.0, 3.0, 4.0])
    root = render_svg(data(t) + point + x(:n, scale = "power", exponent = 0.5) + y(:v))
    @test root != render_svg(data(t) + point + x(:n) + y(:v))
    @test occursin(">400<", root)
    @refuses render_svg(data(t) + point + x(:n, scale = "power") + y(:v)) "needs an exponent"
    @refuses x(:n, scale = "power", exponent = -1) "greater than 0"
    mktempdir() do d
        f = joinpath(d, "plot.json")
        save_json(data(t) + point + x(:n) + y(:v), f)
        @test !occursin("\"exponent\"", read(f, String))
        save_json(data(t) + point + x(:n, scale = "power", exponent = 0.5) + y(:v), f)
        @test occursin("\"exponent\":0.5", replace(read(f, String), " " => ""))
    end
end

# `ticks`: the tick positions the caller chooses (ruled 2026-12-03). Each stated
# tick is drawn and labeled as the axis labels its own; one outside the axis is
# refused, since a tick does not move the axis, and `limits` widens it; the key is
# sent only when set. The same block runs in all four bindings.
@testset "`ticks` places the ticks, refuses what it cannot draw, and is sent only when set" begin
    t = (year = [1952.0, 1957, 1972, 1992, 2007], life = [50.0, 52, 55, 60, 65])
    svg = render_svg(data(t) + line + x(:year, ticks = [1952, 1972, 1992, 2007]) + y(:life))
    @test all(v -> occursin(">$v<", svg), (1952, 1972, 1992, 2007))
    @test !occursin(">1960<", svg)
    d = (day = [Date(2024, 3, 1) + Day(i) for i in 0:41], n = Float64.(0:41))
    svg = render_svg(data(d) + line + x(:day, ticks = [Date(2024, 3, 1), Date(2024, 3, 15)]) + y(:n))
    @test occursin(">Mar 15<", svg)
    g = (gdp = [200.0, 900, 4000, 40000], life = [40.0, 50, 60, 80])
    svg = render_svg(data(g) + point + x(:gdp, scale = "log", ticks = [300, 1000, 3000]) + y(:life))
    @test occursin(">3K<", svg)
    @refuses render_svg(data(t) + line + x(:year, ticks = [1952, 2100]) + y(:life)) "outside the axis"
    @test occursin(">2100<", render_svg(data(t) + line +
                   x(:year, ticks = [1952, 2100], limits = [missing, 2100]) + y(:life)))
    @refuses render_svg(data(t) + line + x(:year, ticks = [1952, 2007], tick_count = 5) + y(:life)) "both `ticks` and `tick_count`"
    @refuses render_svg(data(t) + line + x(:year, ticks = [1952]) + y(:life)) "at least two"
    @refuses render_svg(data(t) + point + x(:year) + y(:life) + color(:life, ticks = [50, 60])) "has no axis"
    @refuses x(:year, ticks = [1952, nothing]) "missing or infinite"
    mktempdir() do dir
        f = joinpath(dir, "plot.json")
        save_json(data(t) + line + x(:year) + y(:life), f)
        @test !occursin("\"ticks\"", read(f, String))
    end
end

# On a categorical axis `ticks` names the categories to label (ruled 2026-12-22).
# Every other category keeps its place, one name is enough, and a name the axis does
# not hold is refused with the nearest one. The same block runs in all four bindings.
@testset "`ticks` on a categorical axis names the categories to label" begin
    three = data((g = ["Asia", "Europe", "Africa"], v = [1, 2, 3]))
    drawn(names) = render_svg(three + bar + x(:g, ticks = names) + y(:v))
    one = drawn(["Europe"])
    @test occursin(">Europe<", one) && !occursin(">Asia<", one) && !occursin(">Africa<", one)
    both = drawn(["Asia", "Africa"])
    @test occursin(">Asia<", both) && occursin(">Africa<", both) && !occursin(">Europe<", both)
    @test occursin("Did you mean \"Asia\"?", refusal_of(() -> drawn(["Asai"])))
    @test occursin("is not a column of text", refusal_of(
        () -> render_svg(three + bar + x(:g) + y(:v, ticks = ["low", "high"]))))
    @test occursin("holds a missing name", refusal_of(() -> x(:g, ticks = ["Asia", nothing])))
end

# Stated ticks reach a flow's whole count axis on either position, and the outer edges
# of a histogram's bars; `y(count)` is checked as a measured axis is; and a partition,
# whose axes carry no numbers, takes no ticks (2026-12-22). The same block runs in all
# four bindings.
@testset "`ticks` reaches a flow's whole axis and a histogram's edges, and a partition takes none" begin
    ends = data((a = ["p", "p", "q", "q"], b = ["u", "v", "u", "v"], n = [5, 3, 4, 4],
                 v = [0, 4, 7, 10]))
    bands = ribbon * flow(:a, :b)
    wrote(svg, want) = all(v -> occursin(">$v</text>", svg), want)
    for axis in (x, y)
        @test wrote(render_svg(ends + axis(:n, ticks = [0, 8, 16]) + bands), (0, 8, 16))
    end
    @test wrote(render_svg(ends + bar * bin(5) + x(:v, ticks = [0, 2, 10])), (0, 2, 10))
    @test occursin("runs from about 0 to 16",
        refusal_of(() -> render_svg(ends + y(:n, ticks = [0, 99]) + bands)))
    @test occursin("the tick at 4 twice", refusal_of(
        () -> render_svg(ends + bar * count + x(:a) + y(:count, ticks = [4, 4]))))
    @test occursin("a partition draws its axes without numbers", refusal_of(
        () -> render_svg(ends + zone * partition(:a, :b) + x(:n, tick_count = 3))))
end

# A whole-plot `group` beside points reaches the line alone, with a note, and
# draws as the line's own `group` does (ruled 2026-12-03). It was copied onto the
# points and refused there. With only points it is still refused. The same block
# runs in all four bindings.
@testset "a whole-plot group passes over points to the line, with a note" begin
    boys = (age = [1.0, 2, 3, 1, 2, 3], height = [140.0, 145, 151, 138, 144, 149],
            boy = ["a", "a", "a", "b", "b", "b"])
    path, io = mktemp()
    whole = redirect_stderr(io) do
        render_svg(data(boys) + x(:age) + y(:height) + group(:boy) + line + point)
    end
    close(io)
    said = read(path, String)
    own = render_svg(data(boys) + x(:age) + y(:height) + line + group(:boy) + point)
    @test whole == own
    @test occursin("`point` already draws each row on its own, with nothing for `group` to split", said)
    @refuses render_svg(data(boys) + x(:age) + y(:height) + group(:boy) + point) "`group` on a `point`"
end

# A numeric `color` gives each bar one color from the ramp (ruled 2026-12-03),
# with the ramp's key; it splits nothing, so `stack` alone with it is refused.
# The same block runs in all four bindings.
@testset "a numeric color gives each bar its own color from the ramp" begin
    cars = (kind = ["a", "a", "a", "b", "b", "c"],)
    svg = render_svg(data(cars) + bar * count + x(:kind) + color(:count))
    @test occursin("linearGradient", svg) && !occursin("#4e79a7", svg)
    @refuses render_svg(data(cars) + bar * count * stack + x(:kind) + color(:count)) "`color(count)` maps numbers"
end

# A clustered tile plot with one position says it needs a category on each: it
# refused the empty leaf axis as "``", a name the table does not have. The same
# block runs in all four bindings.
@testset "a clustered tile plot with one position says it needs a category on each" begin
    tc = (g = ["a", "a", "b", "b"], k = ["u", "v", "u", "v"], v = [1.0, 2.0, 3.0, 4.0])
    said = try
        render_svg(data(tc) + zone * cluster(over = :g) + x(:g) + color(:v)); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("binds `x` but not `y`", said) && !occursin("``", said)
end

# A refused transform is not followed by a missing y: `line * cluster` also said
# "Add `y(<column>)`", and adding one reached only another refusal. The same block
# runs in all four bindings.
@testset "a refused transform is not followed by a missing y" begin
    rt = (g = ["a", "a", "b", "b"], k = ["u", "v", "u", "v"], v = [1.0, 2.0, 3.0, 4.0])
    said = try
        render_svg(data(rt) + line * cluster(:v, over = :k) + x(:g)); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("`cluster` joins the closest leaves", said) && !occursin("but none is set", said)
end

# A layer the graph places is refused once outside `network()`, by the refusal that
# names it. `edge + polar()` also said "Drop `polar()` to draw it flat", and a flat
# `edge` is refused too; `point * layout` in `map()` was also told to add `x`. The same
# block runs in all four bindings.
@testset "a layer the graph places is refused once outside the network" begin
    t = (a = ["u", "v", "w"], b = ["v", "w", "u"])
    said(p) = try
        render_svg(p); ""
    catch e
        sprint(showerror, e)
    end
    for s in (said(data(t) + edge + polar()), said(data(t) + edge + map()),
              said(data(t) + point * layout(:a, :b) + map()))
        @test occursin("network()", s) && !occursin("Drop `", s) && !occursin("but none is set", s)
    end
end

# Two categories under a bar are a floor. `bar * count + x(a) + y(b)` was told there
# was nothing to measure and to use `bar * count`; its own refusal now offers
# `space()`. A floor summary with no `z` is asked for `z`, not told to count, and is not
# also told it "is drawn flat". The same block runs in all four bindings.
@testset "a bar over two categories is sent to the cube, not to count" begin
    t = (g = ["a", "a", "b", "b"], k = ["u", "v", "u", "v"], v = [1.0, 2.0, 3.0, 4.0])
    said(p) = try
        render_svg(p); ""
    catch e
        sprint(showerror, e)
    end
    counted = said(data(t) + bar * count + x(:g) + y(:k))
    @test occursin("`+ space()` draws one bar on each pair", counted) &&
          !occursin("nothing for it to measure", counted)
    asked = said(data(t) + bar * mean + x(:g) + y(:k) + space())
    @test occursin("add `z(<column>)`", asked) && !occursin("drawn flat", asked) &&
          !occursin("bar * count", asked)
end

# A direction to declare an order names how in every language: "set the column's
# factor levels" was R's word, printed to all four. The `order()` refusal and the
# `play()` note now name each language's own way: a factor in R, a pandas Categorical
# or polars Enum in Python, a CategoricalArray in Julia, and `ordered()` in
# JavaScript, which has no categorical type. The same block runs in all four bindings.
@testset "asking for a declared order names all four languages" begin
    t = (g = ["b", "a", "c"], v = [1.0, 2.0, 3.0], w = [4.0, 6.0, 5.0])
    four = "a factor in R, a pandas `Categorical` or polars `Enum` in Python, " *
           "a `CategoricalArray` in Julia, `ordered()` in JavaScript"
    sorted = try
        render_svg(data(t) + point + x(:v) + y(:w) + order(:v)); ""
    catch e
        sprint(showerror, e)
    end
    path, io = mktemp()
    redirect_stderr(io) do
        render_svg(data(t) + point + x(:v) + y(:w) + play(:g))
    end
    close(io)
    for s in (sorted, read(path, String))
        @test occursin(four, s) && !occursin("factor levels", s)
    end
end

# A flat `zone` with `group()` is told every transform that gives a zone its sides.
# The list named `bounds`, `bin` and `density` and left out `partition` and `flow`. A
# tally is not one (ruled 2026-12-16): `count` and `proportion` count into the cells
# the positions own. A zone with no transform asks, since `zone * bin` is now told
# its cells hold one measurement each. The same block runs in all four bindings.
@testset "a flat zone with group() names every transform that gives it sides" begin
    t = (g = ["a", "a", "b"], v = [1.0, 2.0, 3.0], w = [4.0, 6.0, 5.0])
    said = try
        render_svg(data(t) + zone + x(:v) + y(:w) + group(:g)); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("`bin`, `density`, `contour`, `bounds`, `partition` and `flow`", said)
    @test !occursin("`count`", said)
end

# A refusal offers a sentence that runs (ruled 2026-12-06, from the 0.6.5 release
# audit). A date column on a spike is refused as `scale = "time"` is; ticks all outside
# the axis are told its range; a cut zone with a group offers `| facet()`; and in the
# cube a bar's `jitter` is sent to `dodge(along = "x")` and to `* stack`, both of which
# the cube draws (the direction since 2026-12-12). The same block runs in all four
# bindings.
@testset "a refusal offers a sentence that runs" begin
    said(p) = try
        render_svg(p); ""
    catch e
        sprint(showerror, e)
    end
    dated = said(data((lon = [-60.0, 60.0], lat = [0.0, 0.0], when = [Date(2020, 1, 1), Date(2021, 1, 1)])) +
                 bar + x(:lon) + y(:lat) + z(:when) + globe())
    ticked = said(data((year = [1952.0, 1980.0, 2007.0], life = [63.0, 76.0, 82.0])) +
                  line + x(:year, ticks = [1900, 1910]) + y(:life))
    grouped = said(data((east = [178.0, 179.0, 181.0, 182.0], north = [-20.0, -19.0, -18.0, -17.0],
                         side = ["w", "w", "e", "e"])) +
                   zone * bin + x(:east) + y(:north) + group(:side) + map())
    jittered = said(data((k = ["a", "a", "b", "b"], m = ["p", "q", "p", "q"], n = [1.0, 2.0, 3.0, 4.0])) +
                    bar * sum * jitter + x(:k) + y(:m) + z(:n) + color(:m))
    @test occursin("`z(when)` holds dates", dated)
    @test occursin("outside the axis, which runs from about", ticked)
    @test occursin("write `| facet(side)`", grouped)
    @test occursin("`* dodge(along = \"x\")` in place of `* jitter`", jittered) &&
          occursin("`* stack` piles them", jittered)
    @test said(data((k = ["a", "a", "b", "b"], m = ["p", "q", "p", "q"], n = [1.0, 2.0, 3.0, 4.0])) +
               bar * sum * dodge(along = "x") + x(:k) + y(:m) + z(:n) + color(:m)) == ""
end

# An offer draws in the space it was made in (ruled 2026-12-07, from the 0.6.5 test
# round). A pile of spikes drops its split with the pile; a count on a map drops `y`
# with the map; a crowded cell that a facet leaves crowded is also summed; an
# arrangement in the cube is dropped with its split; a surface without the cube is
# offered the reader's own sentence. And a key of one value prints
# it once, with no strip. The same block runs in all four bindings.
@testset "an offer draws in its own space, and a key of one value prints it once" begin
    said(p) = try
        render_svg(p); ""
    catch e
        sprint(showerror, e)
    end
    q = (east = [178.0, 179.0, 181.0, 182.0], north = [-20.0, -19.0, -18.0, -17.0],
         side = ["w", "w", "e", "e"])
    piled = said(data(q) + bar * bin * stack + x(:east) + y(:north) + color(:side) + globe())
    counted = said(data(q) + point * bin + x(:east) + y(:north) + map())
    p = (k = ["a", "a", "a", "a", "b", "b", "b", "b"], m = ["y", "y", "y", "y", "n", "n", "n", "n"],
         sex = ["M", "M", "F", "F", "M", "M", "F", "F"], age = ["A", "C", "A", "C", "A", "C", "A", "C"],
         n = [5.0, 1.0, 4.0, 2.0, 6.0, 3.0, 7.0, 1.0])
    crowded = said(data(p) + bar + x(:k) + y(:m) + z(:n) + color(:sex))
    sheet = said(data(q) + surface * density(levels = 5) + x(:east) + y(:north))
    @test occursin("Drop `* stack` and `color(side)`", piled)
    @test occursin("Drop `map()` and `y(north)` to draw `point * bin` flat", counted)
    @test occursin("summarize the rows left in each cell with `bar * sum`", crowded)
    @test occursin("`surface * density(levels = 5) + x(east) + y(north) + space()`", sheet)
    @test said(data(p) + bar * sum + x(:k) + y(:m) + z(:n) + color(:sex) | facet(:sex)) == ""
    # A bare `dodge` in the cube asks which way (ruled 2026-12-12), and the
    # direction it offers draws.
    @test occursin("`box * dodge(along = \"x\")`",
                   said(data(p) + box * dodge + x(:k) + y(:m) + z(:n) + color(:sex)))
    @test said(data(p) + box * dodge(along = "x") + x(:k) + y(:m) + z(:n) + color(:sex)) == ""
    @test said(data(p) + box + x(:k) + y(:m) + z(:n) | facet(:sex)) == ""
    svg = render_svg(data((k = ["a", "a", "b", "b", "c", "c"],)) + bar * count + x(:k) + color(:count))
    @test Base.count(">2<", svg) == 1
    @test !occursin("linearGradient", svg)
end

# A log `z` draws in the cube (2026-11-12; it was refused as unbuilt). On a globe a
# spike takes a power scale and draws as the square roots do, and a log is refused,
# since the surface stands for zero (ruled 2026-12-06). The same block runs in all
# four bindings.
@testset "a log z draws in the cube; on a globe a power z draws and a log z is refused" begin
    t = (lon = [1.0, 2.0, 3.0], lat = [4.0, 5.0, 6.0], v = [1.0, 25.0, 100.0])
    said(p) = try
        render_svg(p); ""
    catch e
        sprint(showerror, e)
    end
    @test said(data(t) + point + x(:lon) + y(:lat) + z(:v, scale = "log")) == ""
    @test occursin("a log scale has no zero",
                   said(data(t) + bar + x(:lon) + y(:lat) + z(:v, scale = "log") + globe()))
    @test render_svg(data(t) + bar + x(:lon) + y(:lat) +
                     z(:v, scale = "power", exponent = 0.5) + globe()) ==
          # The square roots under the same names, since the plot's description names the column.
          render_svg(data(merge(t, (v = [1.0, 5.0, 10.0],))) + bar + x(:lon) + y(:lat) +
                     z(:v) + globe())
end

# What a globe hides is said once per table, and names it. Two tables with the same
# counts printed one unnamed line. The same block runs in all four bindings.
@testset "a globe's hidden rows are said once per table, and name it" begin
    places = (lon = [-150.0, 10.0, 170.0], lat = [61.0, 50.0, -20.0])
    path, io = mktemp()
    redirect_stderr(io) do
        render_svg(data(places, name = "cities") + point + x(:lon) + y(:lat) +
                   data(places, name = "copy") + point + x(:lon) + y(:lat) + globe())
    end
    close(io)
    said = read(path, String)
    @test occursin("row(s) of `cities` face away", said) && occursin("row(s) of `copy` face away", said)
end

# A span mark on a map is refused by the map alone, not first told to add a range
# transform the map refuses too. On a globe: a sphere has no straight side for an axis
# label, a `z` with no spike keeps the marks drawn on the sphere, and `turn` is a
# longitude. The same block runs in all four bindings.
@testset "the globe and map refusals use the globe chapter's words" begin
    t = (lon = [1.0, 2.0, 3.0], lat = [4.0, 5.0, 6.0], v = [1.0, 2.0, 3.0])
    said(p) = try
        render_svg(p); ""
    catch e
        sprint(showerror, e)
    end
    spanned = said(data(t) + interval + x(:lon) + y(:lat) + map())
    @test !occursin("produces those extents", spanned) && occursin("map()", spanned)
    @test occursin("no straight side to write one along",
                   said(data(t) + point + x(:lon) + y(:lat) + x_label("Longitude") + globe()))
    @test occursin("to keep the marks drawn on the sphere",
                   said(data(t) + point + x(:lon) + y(:lat) + z(:v) + globe()))
    @test occursin("a longitude wraps and a latitude does not",
                   said(data(t) + point + x(:lon) + y(:lat) + globe(tilt = 100)))
end

# A network's refusals are said once, name the table, and can be followed. The
# self-loop refusal printed once per layer and offered to carry the fact as a node's
# own column, which a node does not have; a brush was first told to use `group()` on
# an edge, which an edge refuses. The same block runs in all four bindings.
@testset "a network's refusals are said once and can be followed" begin
    said(p) = try
        render_svg(p); ""
    catch e
        sprint(showerror, e)
    end
    loop = (a = ["u", "v", "w"], b = ["v", "v", "u"])
    looped = said(data(loop, name = "t") + edge * layout(:a, :b) + point * layout(:a, :b) +
                  text * layout(:a, :b) + label(:name) + network())
    @test length(findall("connect a node to itself", looped)) == 1
    @test occursin("row(s) of `t` connect", looped) && !occursin("own column", looped)
    ring = (a = ["u", "v", "w"], b = ["v", "w", "u"])
    brushed = said(data(ring, name = "t") + edge * layout(:a, :b) + point * layout(:a, :b) +
                   brush + network())
    @test occursin("a network's positions are the layout's", brushed) &&
          !occursin("group()", brushed) && !occursin("Give it an `x()`", brushed)
end

# A line cut into panels by its own `x` is refused once, for that. On a number column
# the facet's type refusal followed, saying to make the column text, and its advice led
# straight back to the first refusal. The same block runs in all four bindings.
@testset "a line faceted by its own x is refused once" begin
    t = (year = [2000.0, 2001.0, 2000.0, 2001.0], v = [1.0, 2.0, 3.0, 4.0])
    said = try
        render_svg(data(t) + line + x(:year) + y(:v) | facet(:year)); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("both cuts the plot into panels and supplies `x`", said) &&
          !occursin("splits on a continuous column", said)
end

# A `ribbon` with `z` hears only the cube. It was first told to add a range transform,
# and `ribbon * range` with `z` was then refused by the cube alone. The same block runs
# in all four bindings.
@testset "a ribbon with z hears only the cube" begin
    t = (east = [1.0, 2.0, 3.0], north = [2.0, 3.0, 4.0], altitude = [10.0, 20.0, 30.0])
    said = try
        render_svg(data(t) + ribbon + x(:east) + y(:north) + z(:altitude)); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("a cube has no left to right", said) && !occursin("produces those extents", said)
end

# A type refusal offers only the channels that take the column on that mark.
# `size(<category>)` on a point offered `pattern`, which a point refuses, and a numeric
# `color` on a whisker is sent to `size` or `opacity`. (A bar was the second case until
# 2026-12-03, when its color began to take numbers.) The same block runs in all four
# bindings.
@testset "a type refusal offers only the channels the mark takes" begin
    t = (g = ["a", "b", "c"], v = [1.0, 2.0, 3.0], w = [3.0, 5.0, 4.0])
    said(p) = try
        render_svg(p); ""
    catch e
        sprint(showerror, e)
    end
    sized = said(data(t) + point + x(:v) + y(:w) + size(:g))
    @test occursin("Use `color` or `shape` to distinguish categories", sized) && !occursin("pattern", sized)
    @test occursin("Use `size` or `opacity` to show a continuous column",
                   said(data(t) + interval * range + x(:g) + y(:v) + color(:w)))
    @test said(data(t) + bar + x(:g) + y(:v) + color(:w)) == ""
end

# A channel a mark does not have is refused toward the marks that do. The mapping
# refusal and its `style()` sibling said "use a mark that has one" and named none. The
# same block runs in all four bindings.
@testset "a missing feature is refused toward the marks that have it" begin
    t = (g = ["a", "b", "c"], v = [1.0, 2.0, 3.0], w = [3.0, 5.0, 4.0])
    said(p) = try
        render_svg(p); ""
    catch e
        sprint(showerror, e)
    end
    # Two rows to a group, since a line split into series of one draws nothing and is
    # not named (ruled 2026-12-21).
    twice = (g = ["a", "a", "b", "b", "c", "c"], v = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
             w = [3.0, 5.0, 4.0, 6.0, 2.0, 1.0])
    @test occursin("use a mark that maps it: `line`, `area`, `bar`",
                   said(data(twice) + text + x(:v) + y(:w) + label(:g) + pattern(:g)))
    @test occursin("use a mark that maps it: `bar`",
                   said(data(t) + text + x(:v) + y(:w) + label(:g) + pattern(:g)))
    @test occursin("use a mark that has one: `point`, `line`",
                   said(data(t) + area + x(:v) + y(:w) + style(size = 3)))
    # A bar takes a width only as a spike, so a solid one is told that rather than
    # offered other marks (ruled 2026-12-12).
    @test occursin("a bar is a line only where it is a spike",
                   said(data(t) + bar + x(:g) + y(:v) + style(size = 3)))
    # An edge's positions come from the layout, and the network says so alone.
    edged = said(data(t) + edge + x(:v) + y(:w) + network())
    @test !isempty(edged) && !occursin("cannot be bound to `edge`", edged)
end

# `line * dodge` is not sent to `stack`, which a line refuses too. It is told that
# lines cross rather than cover, and that `area * stack` piles the groups. The same
# block runs in all four bindings.
@testset "line * dodge is not sent to stack" begin
    t = (g = ["a", "a", "b", "b"], yr = [1.0, 2.0, 1.0, 2.0], v = [1.0, 2.0, 3.0, 4.0])
    said = try
        render_svg(data(t) + line * dodge + x(:yr) + y(:v) + color(:g)); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("cross rather than cover each other", said) && occursin("`area * stack`", said) &&
          !occursin("(`stack`)", said)
end

# A transform written twice is told so once. `mean * mean` was offered "`bar * mean` or
# `bar * mean`", and `proportion * proportion` was told about `stack(share = TRUE)`,
# which it never wrote. The same block runs in all four bindings.
@testset "a transform written twice is told so once" begin
    t = (g = ["a", "a", "b", "b"], v = [1.0, 2.0, 3.0, 4.0])
    said(p) = try
        render_svg(p); ""
    catch e
        sprint(showerror, e)
    end
    meaned = said(data(t) + bar * mean * mean + x(:g) + y(:v))
    shared = said(data(t) + bar * proportion * proportion + x(:g))
    @test occursin("names `mean` twice", meaned) && !occursin("or `bar * mean`", meaned)
    @test occursin("names `proportion` twice", shared) && !occursin("stack(share = TRUE)", shared)
end

# A flow in `polar()` is refused once, in words true of every layer. It said "the bands
# bent round a rim" for a zone and a text too, once per layer. The same block runs in
# all four bindings.
@testset "a flow in polar is refused once for every layer" begin
    t = (a = ["u", "u", "v"], b = ["p", "q", "q"])
    said = try
        render_svg(data(t) + ribbon * flow(:a, :b) + zone * flow(:a, :b) + polar()); ""
    catch e
        sprint(showerror, e)
    end
    @test length(findall("chord diagram", said)) == 1
    @test occursin("a flow bent round a rim", said) && !occursin("bands", said)
end

# A path is sent to `line` only with a statistic. `path * flow` was also told "Use
# `line * flow`", which a line refuses too; `path * count` was also told to write
# `path * count + x() + y()`, refused in turn. The same block runs in all four bindings.
@testset "a path is sent to line only with a statistic" begin
    t = (a = ["u", "u", "v"], b = ["p", "q", "q"], v = [1.0, 2.0, 3.0], w = [2.0, 3.0, 4.0])
    said(p) = try
        render_svg(p); ""
    catch e
        sprint(showerror, e)
    end
    flowed = said(data(t) + path * flow(:a, :b))
    counted = said(data(t) + path * count + x(:v) + y(:w))
    @test !occursin("Use `line * flow`", flowed) && occursin("`flow` lays", flowed)
    @test occursin("Use `line * mean`", counted) && !occursin("contours", counted)
    # Each offer draws where the reader's sentence stood, and keeps the reader's
    # chain (ruled 2026-12-14): with `y()` bound, the mean reads it, where
    # `line * count` and `line * bin` left it unread; over a scatter in the cube, a
    # contour's density keeps its `* floor`.
    @test occursin("Use `line * bin * mean`", said(data(t) + path * bin + x(:v) + y(:w)))
    @test said(data(t) + line * mean + x(:v) + y(:w)) == ""
    @test said(data(t) + line * bin * mean + x(:v) + y(:w)) == ""
    sc = (u = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12], s = [7, 3, 11, 1, 9, 5, 12, 2, 8, 4, 10, 6],
          h = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8])
    @test occursin("`path * density * floor` estimates",
        said(data(sc) + point + path * contour * floor + x(:u) + y(:s) + z(:h)))
    @test said(data(sc) + point + path * density * floor + x(:u) + y(:s) + z(:h)) == ""
    # A share of a contour on a `line` is offered the contour on the path, which
    # draws; a line has no reading of `contour`.
    gr = (e = Float64[i % 4 for i in 0:15], n = Float64[i ÷ 4 for i in 0:15],
          h = Float64[(i % 4) * (i ÷ 4) for i in 0:15])
    @test occursin("Draw the contour alone: `path * contour`",
        said(data(gr) + line * contour * proportion + x(:e) + y(:n) + color(:h)))
    @test said(data(gr) + path * contour + x(:e) + y(:n) + color(:h)) == ""
end

# A transform that refuses a mark in its own check is refused once. `surface * bounds`
# printed two refusals of `bounds`, and a text was told that `bounds` "replaces those
# rows with one summary per key". The same block runs in all four bindings.
@testset "a transform that refuses a mark itself is refused once" begin
    t = (a = ["u", "v", "w"], v = [1.0, 2.0, 3.0], w = [2.0, 3.0, 4.0], h = [5.0, 6.0, 7.0])
    said(p) = try
        render_svg(p); ""
    catch e
        sprint(showerror, e)
    end
    surfaced = said(data(t) + surface * bounds(:v, :w) + x(:v) + y(:w) + z(:h))
    @test occursin("`bounds` supplies", surfaced) && !occursin("gives each row two edges", surfaced)
    texted = said(data(t) + text * bounds(:v, :w) + x(:a) + label(:a))
    @test !isempty(texted) && !occursin("replaces those rows", texted)
end

# An atom added to a page is named as it is written, and so is the example: every
# atom was shown with `title("...")`, and a mark as `point()`. A plot added to a page
# is told to place it, where it was a raw `MethodError`. The same block runs in all
# four bindings.
@testset "a page refusal names the atom it was given" begin
    t = (a = [1.0, 2.0], b = [3.0, 4.0], g = ["u", "v"])
    p = data(t) + point + x(:a) + y(:b)
    said(rhs) = try
        (p | p) + rhs; ""
    catch e
        sprint(showerror, e)
    end
    colored = said(color(:g))
    @test occursin("`color()` belongs to a plot", colored) &&
          occursin("`(plot + color(...)) | other_plot`", colored)
    @test occursin("`point` belongs to a plot", said(point))
    @test occursin("`arrangement | other_plot`", said(data(t)))
    # A mark with its transforms is held as a `layer`, JavaScript's word, and was
    # named `layer()` here; it is named as written.
    derived = said(bar * count * proportion)
    @test occursin("`bar * count * proportion` belongs to a plot", derived) &&
          occursin("`(plot + bar * count * proportion) | other_plot`", derived)
end

# A `/` page written without parentheses: `/` binds before `+`, so it joined the atom
# written just before it to the next plot, which was a raw `MethodError`. It names the
# atom as it is written (`y()`, not the `coord_y()` it is held as). The same block runs
# in all four bindings.
@testset "a page written without parentheses is told to add them" begin
    t = (a = [1.0, 2.0], b = [3.0, 4.0])
    p = data(t) + point + x(:a) + y(:b)
    stacked = try
        data(t) + point + x(:a) + y(:b) / data(t) + bar * count + x(:a); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("places one plot below another, and it groups before `+`", stacked)
    @test occursin("joined `y()`", stacked) && !occursin("MethodError", stacked)
    said(f) = try
        f(); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("joined `bar * count`",
                   said(() -> data(t) + point + x(:a) + bar * count / data(t) + bar * count + x(:a)))
    positioned = try
        (p | p) + x(:a); ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("`x()` belongs to a plot", positioned)
    # Only the first plot in parentheses: `/` groups before `+`, so it joins the
    # second plot's table alone, and the atoms after it reached the page.
    alone = said(() -> (data(t) + point + x(:a) + y(:b)) / data(t) + bar * count + x(:a))
    @test occursin("the plot below holds nothing but its table. `/` groups before `+`", alone)
    @test occursin("Put each plot in parentheses", alone)
    # Julia groups `|` with `+`, from left to right, so a `|` page with no
    # parentheses joins the second plot's table alone too. R and Python draw it.
    beside = said(() -> data(t) + point + x(:a) + y(:b) | data(t) + bar * count + x(:a))
    @test occursin("Julia groups `|` with `+`, from left to right", beside)
    @test occursin("Put each plot in parentheses: `(data(df) + point + ...) | ", beside)
end

# An atom written after `| facet(:g)` joins the faceted plot, and the sentence draws the
# same bytes as the one with the atom written first. Julia's `|` binds as `+` does, left
# to right; R and Python, whose `+` binds before `|`, carry the atom with the facet to
# the same result. The same block runs in all four bindings.
@testset "an atom written after a facet draws as one written before it" begin
    t = (a = [1.0, 2.0], b = [3.0, 4.0], g = ["u", "v"])
    after = render_svg(data(t) + point + x(:a) + y(:b) | facet(:g) + title("t"))
    before = render_svg(data(t) + point + x(:a) + y(:b) + title("t") | facet(:g))
    @test after == before
end

# A facet splits the whole plot, so only what describes the whole plot follows
# it. A mark, a table, `style()` or any channel, positions included, written
# after it bound to the last layer alone, in silence; each is refused now,
# toward the place that says which layer it means. The same block runs in all
# four bindings.
@testset "a layer atom written after a facet is refused, toward its place" begin
    t = (a = [1.0, 2.0, 3.0, 4.0], b = [3.0, 4.0, 5.0, 6.0], g = ["u", "u", "v", "v"])
    said(f) = try
        f(); ""
    catch e
        e isa GogError || rethrow()
        sprint(showerror, e)
    end
    p = data(t) + point + line + x(:a) + y(:b)
    m = said(() -> p | facet(:g) + color(:g))
    @test occursin("`color()` is written after `| facet(:g)`", m)
    @test occursin("Write `color()` before the facet: after the mark it belongs to, " *
                   "or before the marks to reach every layer.", m)
    @test occursin("`color()` is written after `| facet(:g)`",
                   said(() -> (p | facet(:g)) + color(:g)))
    @test occursin("Write `line` before the facet.",
                   said(() -> data(t) + point + x(:a) + y(:b) | facet(:g) + line))
    @test occursin("`data()` is written after `| facet(:g)`",
                   said(() -> p | facet(:g) + data(t)))
    @test occursin("`style()` is written after `/ facet(:g)`",
                   said(() -> p / facet(:g) + style(color = "red")))
    @test occursin("`x()` is written after `| facet(:g)`",
                   said(() -> data(t) + point + y(:b) | facet(:g) + x(:a)))
    @test render_svg(p + color(:g) | facet(:g) + title("t")) ==
          render_svg(p + color(:g) + title("t") | facet(:g))
end

# A number whose values are evenly spaced, as a measured grid's are, owns the distance
# between two values as a zone's slot, as a date does, so a grid draws one cell per
# row. A scatter's numbers do not, and rows that share a cell are refused toward
# `zone * mean`, which keys its cells by the grid's lines and draws. The same block
# runs in all four bindings.
@testset "a zone over an evenly spaced grid of numbers draws one cell per row" begin
    said(f) = try
        f(); ""
    catch e
        e isa GogError || rethrow()
        sprint(showerror, e)
    end
    t = (east = [10.0, 20.0, 30.0, 10.0, 20.0, 30.0], north = [10.0, 10.0, 10.0, 20.0, 20.0, 20.0],
         height = [5.0, 7.0, 6.0, 8.0, 9.0, 7.0])
    @test !isempty(render_svg(data(t) + zone + x(:east) + y(:north) + color(:height)))
    s = (a = [1.0, 2.3, 7.0], b = [4.0, 4.7, 9.0])
    @test occursin("a number whose values are evenly spaced",
                   said(() -> render_svg(data(s) + zone + x(:a) + y(:b))))
    twice = (east = vcat(t.east, t.east), north = vcat(t.north, t.north),
             height = vcat(t.height, t.height .+ 1))
    @test occursin("draws each cell's mean",
                   said(() -> render_svg(data(twice) + zone + x(:east) + y(:north) + color(:height))))
    @test !isempty(render_svg(data(twice) + zone * mean + x(:east) + y(:north) + color(:height)))
end

# An invented table name gives way to one the reader wrote. R, Python and JavaScript
# refused an unnamed table followed by one named `data`, while the other order drew;
# Julia already moved the invented name, and this holds it. The same block runs in all
# four bindings.
@testset "an invented table name gives way to one the reader wrote" begin
    a = (year = [1.0, 2.0, 3.0], sales = [4.0, 5.0, 6.0])
    b = (year = [4.0, 5.0], sales = [7.0, 8.0])
    moved = render_svg(data(a) + line + x(:year) + y(:sales) + data(b, name = "data") + point)
    named = render_svg(data(a, name = "data2") + line + x(:year) + y(:sales) +
                       data(b, name = "data") + point)
    @test moved == named
end

# An expression in a channel: R, Python and JavaScript refuse it with direction. In
# Julia `:gdp / 1000` fails in Base before gog sees it, as a `MethodError`, and giving
# it gog's message would mean defining `/` for Base's own `Symbol` (type piracy). This
# holds that it never reaches a plot. The same block runs in all four bindings.
@testset "an expression in a channel never reaches a plot" begin
    @test_throws MethodError x(:gdp / 1000)
end

# A second column in a channel is refused with direction. `group(:continent, :country)`
# was Julia's `MethodError` for a second positional argument. It is sent to a channel
# every mark takes, `color` (and `color` to `shape` on a point or `pattern` on a line or
# a bar), or to a facet; any other value written second is told that a setting is a
# keyword. The same block runs in all four bindings.
@testset "a second column in a channel is refused with direction" begin
    said(f) = (try; f(); ""; catch e; e isa GogError ? sprint(showerror, e) : "not gog's: $(e)"; end)
    text = said(() -> group(:continent, :country))
    @test occursin("`group()` takes one column, so `:country` cannot come second", text)
    @test occursin("keep `group(:continent)` and give `:country` a channel of its own, such as `color(:country)`", text)
    @test occursin("`| facet(:country)`", text)
    @test occursin("`shape(:era)` on a point, or `pattern(:era)` on a line",
                   said(() -> color(:continent, :era)))
    @test occursin("keep `x(:continent)` and give `:era`", said(() -> x(:continent, :era)))
    @test occursin("keep `play(:year)` and give `:era`", said(() -> play(:year, :era)))
    @test occursin("Its settings are keywords", said(() -> x(:gdp, "log")))
    @test x(:gdp, scale = "log").fields[:scale] == "log"
end

# A blank numeric cell is a missing value: gog_table()'s reader turned a column of
# numbers into text over one empty cell or one `NA`. R's read.csv, the reference, reads
# both as missing; a text column keeps its text. A cell of nothing but spaces is blank
# too: R read it as missing while this read the column as text, so one file drew two
# pictures. ` NA ` is not `NA`, in R or here. The same block runs in all four bindings.
@testset "a blank numeric cell is a missing value" begin
    raw = ["1" "x" "1" "1"; "" "" " " " NA "; "NA" "z" "3" "3"; "4" "w" "4" "4"]
    cols = GrammarOfGraphics._columns(raw, ["a" "b" "c" "d"], String[])
    @test isequal(cols["a"], [1.0, missing, missing, 4.0])
    @test eltype(cols["a"]) == Union{Missing,Float64}
    @test cols["b"] == ["x", "", "z", "w"]
    @test isequal(cols["c"], [1.0, missing, 3.0, 4.0])
    @test cols["d"] == ["1", " NA ", "3", "4"]
end

# R's read.csv, the reference, reads a column of only TRUE, FALSE, T and F (a blank or
# `NA` missing) as R's TRUE and FALSE, so gog_table() reads it as Julia's true and false
# (ruled 2026-12-03). `true` and `TRUE ` are not R's spellings, so those columns stay
# text, and a column of 1 and 0 stays numbers. The same block runs in all four bindings.
@testset "a column of TRUE and FALSE is read as true and false, as R reads it" begin
    raw = ["TRUE" "T" "true" "TRUE" "1"; "FALSE" "F" "false" "TRUE " "0";
           "NA" "TRUE" "true" "FALSE" "1"; "" "F" "false" "FALSE" "0"]
    cols = GrammarOfGraphics._columns(raw, ["a" "b" "c" "d" "e"], String[])
    @test isequal(cols["a"], [true, false, missing, missing])
    @test eltype(cols["a"]) == Union{Missing,Bool}
    @test cols["b"] == [true, false, true, false] && eltype(cols["b"]) == Bool
    @test cols["c"] == ["true", "false", "true", "false"]
    @test cols["d"] == ["TRUE", "TRUE ", "FALSE", "FALSE"]
    @test cols["e"] == [1.0, 0.0, 1.0, 0.0]
    svg = render_svg(data((g = cols["a"], v = [1.0, 2, 3, 4])) + point + x(:v) + y(:v) +
                     color(:g) + palette(false => "gray", true => "darkorange"))
    @test occursin(">true</text>", svg) && occursin(">false</text>", svg)
end

# Messages that pointed the wrong way point at a spelling that draws: the missing-value
# drop says it reaches every layer of its table, a density on the axis it draws is sent
# to the axis it reads, a border on a flow's bands is sent to the strata, and a second
# column in `facet()` is sent to the crossing. A count written by position was a raw
# `MethodError`. The same block runs in all four bindings.
@testset "four messages point at a spelling that draws" begin
    path, io = mktemp()
    redirect_stderr(io) do
        render_svg(data((x = [1.0, 2.0, missing, 4.0], y = [1.0, 2.0, 3.0, 4.0]); name = "gaps") +
                   point + x(:x) + y(:y))
    end
    close(io)
    said = read(path, String)
    @test occursin("left out of every layer drawn from `gaps`", said)
    @test !occursin("other plotting tools", said)
    # A density with its column on `y` lies on its side (2026-11-15), as `bar * bin`
    # does: the estimate on `x`, the column turned up `y`. Turned, it does not bend
    # into `polar()`.
    spread = data((v = [1.0, 2.0, 2.0, 3.0, 3.0, 4.0],); name = "spread")
    side = render_svg(spread + line * density + y(:v))
    @test occursin(r"rotate\(-90[^>]*>V</text>", side)
    @test !occursin(r"rotate\(-90[^>]*>Density</text>", side)
    @refuses render_svg(spread + line * density + y(:v) + polar()) "`line * density + x(v) + polar()`"
    stages = (stage_a = ["p", "p", "q"], stage_b = ["u", "v", "u"])
    @refuses render_svg(data(stages; name = "stages") + ribbon * flow(:stage_a, :stage_b) +
                        style(border_color = "white")) "`zone * flow(<a>, <b>) + style(border_color = \"white\")`"
    @refuses facet(:stage_a, :stage_b) "give each its own `facet()`: `| facet(:stage_a) / facet(:stage_b)`"
    @refuses facet(:stage_a, 3) "`facet(:stage_a, wrap = 3)`"
end

# A column two tables share is one set of categories: each table's `k` was ordered on
# its own, so `shape(k)` drew the second table's `c` and `d` in the first table's circle
# and square under a key of `a` and `b`, and `color(k)` colored four and keyed two. The
# same block runs in all four bindings.
@testset "a column two tables share is one set of categories" begin
    ta = (x = [1.0, 2.0], y = [1.0, 2.0], k = ["a", "b"])
    tb = (x = [3.0, 4.0], y = [3.0, 4.0], k = ["c", "d"])
    both(channel) = render_svg(data(ta; name = "ta") + point + x(:x) + y(:y) + channel(:k) +
                               data(tb; name = "tb") + point + x(:x) + y(:y) + channel(:k))
    for svg in (both(color), both(shape)), k in ("a", "b", "c", "d")
        @test occursin(">$k</text>", svg)
    end
    @test Base.count("<polygon", both(shape)) == 4
end

# What `repel` could not separate is said once per layer, naming the panels: a faceted
# plot printed one unnamed line per panel. The same block runs in all four bindings.
@testset "a crowded repel is said once and names its panels" begin
    crowd = (x = [fill(5.0, 200); 1.0; 9.0], y = [fill(5.0, 200); 1.0; 9.0],
             n = [["a rather long label, number $i" for i in 1:200]; "p"; "q"],
             side = [fill("busy", 200); "calm"; "calm"])
    path, io = mktemp()
    redirect_stderr(io) do
        render_svg(data(crowd; name = "crowd") + text * repel + x(:x) + y(:y) + label(:n) |
                   facet(:side))
    end
    close(io)
    said = read(path, String)
    @test occursin("in 1 of 2 panels: `busy` (", said)
    @test !occursin("`calm`", said)
end

# Seen from below, a cube's floor is numbered along its outline, not across the data: the
# floor edges nearest the camera run through the middle of the picture from below, and at
# `tilt = -25` their numbers sat on the points. The same block runs in all four bindings.
@testset "seen from below, a cube is numbered along its outline" begin
    cube = (a = [1.0, 2.0, 3.0, 4.0, 5.0], b = [5.0, 4.0, 3.0, 2.0, 1.0], c = [2.0, 4.0, 1.0, 5.0, 3.0])
    svg = render_svg(data(cube) + point + x(:a) + y(:b) + z(:c) + space(tilt = -25))
    dots = [(parse(Float64, m[1]), parse(Float64, m[2]))
            for m in eachmatch(r"<circle cx=\"([0-9.]+)\" cy=\"([0-9.]+)\"", svg)]
    frame = split(split(svg, "paint-order=\"stroke\"")[2], "</g>")[1]
    labels = [(parse(Float64, m[1]), parse(Float64, m[2]))
              for m in eachmatch(r"<text x=\"([0-9.-]+)\" y=\"([0-9.-]+)\"", frame)]
    xs, ys = first.(dots), last.(dots)
    inside = [(lx, ly) for (lx, ly) in labels
              if minimum(xs) < lx < maximum(xs) && minimum(ys) < ly < maximum(ys)]
    @test !isempty(labels) && isempty(inside)
end

# A cube's numbers read on a dark panel: they were written in the dark defaults whatever
# `theme(background = )` said, dark on dark. The same block runs in all four bindings.
@testset "a cube's labels read on a dark panel" begin
    cube = (a = [1.0, 2.0, 3.0], b = [3.0, 1.0, 2.0], c = [2.0, 3.0, 1.0])
    svg = render_svg(data(cube) + point + x(:a) + y(:b) + z(:c) + theme(background = "black"))
    frame = split(split(svg, "paint-order=\"stroke\"")[2], "</g>")[1]
    @test unique([m[1] for m in eachmatch(r"fill=\"(#[0-9a-f]+)\"", frame)]) == ["#ffffff"]
end

# A layer that stands still in a played plot is drawn once where that keeps its place in
# the order: written before every played layer, once under the moments. It was copied
# into every moment. The same block runs in all four bindings.
@testset "a still layer is drawn once in a played plot" begin
    t = (x = [1.0, 2.0, 3.0, 4.0], y = [1.0, 2.0, 3.0, 4.0], year = [1957.0, 1957.0, 1962.0, 1962.0])
    svg = render_svg(data(t) + rule + y(:y) + point + x(:x) + y(:y) + play(:year))
    @test Base.count(l -> occursin("<line", l) && occursin(" stroke=", l), split(svg, "\n")) == 4
end

# A ramped stroke is drawn as runs of one color: a numeric `color` that does not change
# along a route is one polyline, where it was a `<line>` per segment whose caps
# overlapped at every vertex. The same block runs in all four bindings.
@testset "a ramped stroke is drawn as runs of one color" begin
    t = (x = [1.0, 2.0, 3.0, 4.0, 1.0, 2.0, 3.0, 4.0], y = [1.0, 3.0, 2.0, 4.0, 2.0, 4.0, 3.0, 5.0],
         g = ["a", "a", "a", "a", "b", "b", "b", "b"], band = [1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0])
    lines = split(render_svg(data(t) + path + x(:x) + y(:y) + group(:g) + color(:band)), "\n")
    # A data segment carries its own cap; the legend's divider does not.
    @test Base.count(l -> occursin("<line", l) && occursin("stroke-linecap=", l), lines) == 0
    @test Base.count(l -> occursin("<polyline", l), lines) == 2
end

# A plot too small for what is drawn around its panel is refused: 60 px of width drew a
# panel -9 px wide with no message. The same block runs in all four bindings.
@testset "a plot too small for its axes is refused" begin
    @refuses render_svg(data((x = [1.0, 20000.0], y = [1.0, 80.0])) + point + x(:x) + y(:y) +
                        theme(width = 60)) "with no room to draw in"
end

# A line whose every series has one row draws nothing, so it is refused: one row per color
# drew an empty panel under a legend. The same block runs in all four bindings.
@testset "a line with one row per series is refused" begin
    @refuses render_svg(data((n = [1.0, 2.0, 3.0], m = [4.0, 6.0, 5.0], g = ["p", "q", "r"])) +
                        line + x(:n) + y(:m) + color(:g)) "every series has one, so nothing would be drawn"
end

# A surface takes `quantile` beside `bin`, as it takes the other five reductions and as a
# 3-D `bar` and a `zone` take it. The same block runs in all four bindings.
@testset "a surface takes quantile" begin
    grid = (a = [Float64(i % 5 + 1) for i in 0:19], b = [Float64(i ÷ 5 + 1) for i in 0:19],
            v = [Float64((i + 1) % 7) for i in 0:19])
    @test startswith(render_svg(data(grid) + surface * bin * quantile(0.9) + x(:a) + y(:b) + z(:v)), "<svg")
end

# Two blocks of one plot share no id. Ids come from the drawing, and a page
# resolves an id against the whole document, so the same plot twice on one page,
# or in two notebooks JupyterLab holds in one document, shared its clips and
# textures, and the second copy drew with the first's. Each block names them
# after itself; `render_svg` stays one file.
@testset "two blocks of one plot share no id" begin
    p = data((g = ["a", "b"], v = [1.0, 2.0]); name = "d") + bar + x(:g) + y(:v) + pattern(:g)
    svg_of(h) = match(r"<svg[\s\S]*</svg>", h).match
    ids(s) = [m.captures[1] for m in eachmatch(r" id=\"([^\"]+)\"", s)]
    refs(s) = [m.captures[1] for m in eachmatch(r"url\(#([^)]+)\)", s)]
    a = svg_of(GrammarOfGraphics.html_of(p))
    b = svg_of(GrammarOfGraphics.html_of(p))
    @test !isempty(ids(a))
    @test isempty(intersect(ids(a), ids(b)))
    for s in (a, b)
        @test all(r -> r in ids(s), refs(s))
    end
    @test render_svg(p) == render_svg(p)
end

@testset "a width puts an edge at zero, and the largest value gets its own bin" begin
    # Edges from the smallest value would put 39.6 and 44 in one bin, 39.6 to
    # 44.6; folded into the last bin, 35 would share 34's bar.
    bars(s) = Base.count(l -> occursin("<rect", l) && occursin("fill-opacity", l), split(s, "\n"))
    @test bars(render_svg(data(Dict("v" => [39.6, 44.0, 82.6])) + bar * bin(width = 5) + x(:v))) == 3
    @test bars(render_svg(data(Dict("v" => [34.0, 35.0])) + bar * bin(width = 1) + x(:v))) == 2
end

# `group` on a bar or a point splits what a statistic gathers, or what `dodge`
# and `stack` arrange: `color` without the color. A bare one changes nothing and
# is refused toward a statistic or `color`. The same block runs in all four.
@testset "group splits a bar's or a point's statistic, and a bare one is refused" begin
    t = (cont = ["A", "A", "A", "B", "B", "B"], era = ["p", "q", "q", "p", "q", "p"],
         v = [1.0, 2.0, 4.0, 3.0, 4.0, 5.0])
    bars(s) = [replace(l, r" (fill|stroke)=\"[^\"]*\"" => "") for l in split(s, "\n")
               if occursin("<rect", l) && occursin("fill-opacity", l) && !occursin(" rx=", l)]
    grouped = render_svg(data(t; name = "t") + bar * mean * dodge + x(:cont) + y(:v) + group(:era))
    colored = render_svg(data(t; name = "t") + bar * mean * dodge + x(:cont) + y(:v) +
                         color(:era, legend = false))
    @test length(bars(grouped)) == 4
    @test bars(grouped) == bars(colored)
    @test length(unique(m.match for m in eachmatch(r"fill=\"#[0-9a-f]{6}\" fill-opacity", grouped))) == 1
    @test Base.count("<circle", render_svg(data(t; name = "t") + point * mean + x(:cont) + y(:v) +
                                           group(:era))) == 4
    @refuses render_svg(data(t; name = "t") + bar + x(:cont) + y(:v) + group(:era)) "would change nothing"
    @refuses render_svg(data(t; name = "t") + point + x(:cont) + y(:v) + group(:era)) "would change nothing"
    # Piled, the parts share one fill, so they are parted by a line in the panel color.
    @test Base.count("stroke=\"#f5f5f8\"",
                     render_svg(data(t; name = "t") + bar * count * stack + x(:cont) + group(:era))) == 4
    @test length(collect(eachmatch(r"<polyline[^>]*stroke=\"#f5f5f8\"",
        render_svg(data(t; name = "t") + area * sum * stack + x(:cont) + y(:v) + group(:era))))) == 1
end

# A brushed bar keeps the width and place it has unbrushed: the writer measures
# the whole share and each pass draws its side. On a stacked bar the measure is a
# running total, so a brush on it is refused. The same block runs in all four.
@testset "a brushed bar keeps its width, and a stacked bar's measure is refused" begin
    t = (g = ["A", "A", "B", "B", "C", "C"], c = ["p", "q", "p", "q", "p", "q"],
         v = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0])
    rects(s) = sort([match(r"x=\"[^\"]*\" y=\"[^\"]*\" width=\"[^\"]*\" height=\"[^\"]*\"", l).match
                     for l in split(s, "\n")
                     if occursin("<rect", l) && occursin("fill-opacity", l) && !occursin(" rx=", l)])
    plain = data(t; name = "t") + bar * dodge + x(:g) + y(:v) + color(:c)
    brushed = render_svg(plain + brush(:v, at = (2.5, 4.5)))
    @test occursin("<g opacity=", brushed)
    @test rects(brushed) == rects(render_svg(plain))
    @refuses render_svg(data(t; name = "t") + bar * stack + x(:g) + y(:v) + color(:c) +
                        brush(:v, at = (2.5, 4.5))) "running total"
end

# A histogram's counts and a density curve have no scale in common, so the pair
# is refused toward two plots, or toward the bins drawn as a density. Two
# tallies still share the axis, and so do `bin * density` and `density`, which
# both draw densities; the kernel's settings are refused after `bin`. The same
# block runs in all four.
@testset "an axis holds one kind of number, and two tallies share one" begin
    t = (v = [1.0, 2.0, 2.0, 3.0, 3.0, 3.0, 4.0, 4.0, 5.0],)
    @refuses render_svg(data(t; name = "t") + bar * bin + line * density + x(:v)) "An axis holds one kind of number"
    @refuses render_svg(data(t; name = "t") + bar * bin + line * density + x(:v)) "`bar * bin * density`"
    @test occursin("<svg", render_svg(data(t; name = "t") + bar * bin + line * bin + x(:v)))
    @test occursin(">Density</text>",
        render_svg(data(t; name = "t") + bar * bin * density + line * density + x(:v)))
    @refuses render_svg(data(t; name = "t") + bar * bin * density(2) + x(:v)) "reads the bins"
end

# A color the reading fills by itself is a mapping, so setting it too is refused;
# and a name the transform writes means the transform's column even when the table
# holds one by that name, which draws with a note. The same block runs in all four.
@testset "a reading's own color is a mapping, and a written name over a table's column draws with a note" begin
    t = (gdp = [1.0, 2.0, 3.0, 1.5, 2.5, 3.5], life = [4.0, 5.0, 6.0, 4.5, 5.5, 6.5],
         g = ["a", "b", "a", "b", "a", "b"], count = [9.0, 9.0, 9.0, 9.0, 9.0, 9.0])
    @refuses render_svg(data(t; name = "t") + zone * bin + x(:gdp) + y(:life) +
                        style(color = "black")) "maps color to its `count` by itself"
    path, io = mktemp()
    svg = redirect_stderr(io) do
        render_svg(data(t; name = "t") + bar * count + x(:g) + y(:count))
    end
    close(io)
    @test occursin("<svg", svg)
    @test occursin("not your table's `count` column", read(path, String))
end

# A column a transform writes is a column: a tally sizes its points and writes its
# count on each bar, a pair not drawn yet is refused as not built, never as a
# misspelling, and a cluster tree's distance axis takes its name. The same block
# runs in all four.
@testset "a written column is judged by its channel, and a tree's distance axis takes its name" begin
    t = (food = ["rice", "rice", "rice", "oats"],
         nutrient = ["iron", "protein", "zinc", "iron"],
         amount = [0.8, 2.7, 1.8, 3.4])
    svg = render_svg(data(t; name = "t") + point * count + x(:food) + size(:count))
    r = [parse(Float64, m.captures[1]) for m in eachmatch(r"<circle[^>]* r=\"([0-9.]+)\"", svg)]
    @test length(r) >= 2 && r[1] > r[2]
    svg = render_svg(data(t; name = "t") + bar * count + x(:food) + text * count + label(:count))
    @test occursin(">3<", svg) && occursin(">1<", svg)
    @refuses render_svg(data(t; name = "t") + zone * partition(:food, :nutrient) + x(:amount) +
                        color(:name)) "Color by a level of the hierarchy instead"
    svg = render_svg(data(t; name = "t") + text * partition(:food, :nutrient) + x(:amount) + label(:depth))
    @test occursin("fill-opacity=\"1.000\">1<", svg) && occursin("fill-opacity=\"1.000\">2<", svg) &&
          !occursin(">1.5<", svg)
    svg = render_svg(data(t; name = "t") + zone * partition(:food, :nutrient) + x(:amount) + color(:depth))
    @test !occursin("-ramp", svg) && occursin(">Depth<", svg)
    pantry = (food = ["rice", "rice", "oats", "oats", "beans", "beans"],
              nutrient = ["iron", "protein", "iron", "protein", "iron", "protein"],
              amount = [0.8, 2.7, 1.8, 3.4, 2.1, 8.5])
    svg = render_svg(data(pantry; name = "pantry") + path * cluster(:amount, over = :nutrient) +
                     x(:food) + y(:distance))
    @test occursin("<polyline", svg)
end

# After a tally there is one row per food, which holds no `amount`. The column the
# statistic reads still sizes each mean, and a category is still carried. The same
# block runs in all four.
@testset "a number of your table is refused on rows a transform replaced" begin
    t = (food = ["rice", "rice", "rice", "oats"],
         nutrient = ["iron", "protein", "zinc", "iron"],
         amount = [0.8, 2.7, 1.8, 3.4])
    @refuses render_svg(data(t; name = "t") + point * count + x(:food) + size(:amount)) "which have no `amount`"
    @refuses render_svg(data(t; name = "t") + point * count + x(:food) + size(:amount)) "one row for each `food`, holding its count"
    svg = render_svg(data(t; name = "t") + point * mean + x(:food) + y(:amount) + size(:amount))
    r = [parse(Float64, m.captures[1]) for m in eachmatch(r"<circle[^>]* r=\"([0-9.]+)\"", svg)]
    @test length(r) >= 2 && r[1] < r[2]
    svg = render_svg(data(t; name = "t") + point * count + x(:food) + color(:nutrient))
    @test occursin("<circle", svg)
end

# Under `text * mean`, `label(v)` prints each group's mean, and a text that counts
# or summarizes beside horizontal bars groups by the category on `y`, as the bars
# do. The same block runs in all four.
@testset "a text prints a summary, upright or on its side" begin
    s = (g = ["a", "a", "b"], v = [1.25, 3.25, 7.0])
    svg = render_svg(data(s; name = "t") + bar * mean + x(:g) + y(:v) + text * mean + label(:v))
    @test occursin(">2.25<", svg) && occursin(">7<", svg)
    svg = render_svg(data(s; name = "t") + bar * count + y(:g) + text * count + label(:count))
    @test occursin("fill-opacity=\"1.000\">2<", svg) && occursin("fill-opacity=\"1.000\">1<", svg)
end

# Every vertex holds the distance it is drawn at, so the lines take more than one
# color and a legend decodes them. The same block runs in all four.
@testset "a cluster tree is colored by its distance" begin
    pantry = (food = ["rice", "rice", "oats", "oats", "beans", "beans"],
              nutrient = ["iron", "protein", "iron", "protein", "iron", "protein"],
              amount = [0.8, 2.7, 1.8, 3.4, 2.1, 8.5])
    svg = render_svg(data(pantry; name = "pantry") + path * cluster(:amount, over = :nutrient) +
                     x(:food) + color(:distance))
    colors = Set(m.captures[1] for m in eachmatch(r"<line [^>]*stroke=\"(#[0-9a-f]{6})\"[^>]*stroke-width=\"2\"", svg))
    @test length(colors) >= 2 && occursin(">Distance<", svg)
end

# Fixed places, so a mean of 7 prints as 7.0, and a column of text has no number to
# round. The same block runs in all four.
@testset "a label prints the decimal places it was given" begin
    d = (g = ["a", "a", "b"], v = [1.25, 3.35, 7.0])
    svg = render_svg(data(d; name = "t") + bar * mean + x(:g) + y(:v) + text * mean +
                     label(:v, decimals = 1))
    @test occursin("fill-opacity=\"1.000\">2.3<", svg) && occursin("fill-opacity=\"1.000\">7.0<", svg)
    @refuses render_svg(data(d; name = "t") + text + x(:g) + y(:v) + label(:g, decimals = 1)) "is read as categories, names rather than numbers"
end

# A label on a log axis writes the data's value, not its place on the axis: the
# means of 1, 10, 100 and of 30 print 37 and 30, never 1.568 and 1.477. The same
# block runs in all four.
@testset "a label on a log axis writes the data's value" begin
    d = (g = ["a", "a", "a", "b"], v = [1.0, 10.0, 100.0, 30.0])
    svg = render_svg(data(d; name = "t") + text * mean + x(:g) + y(:v, scale = "log") + label(:v))
    @test occursin("fill-opacity=\"1.000\">37<", svg) && occursin("fill-opacity=\"1.000\">30<", svg)
    @test !occursin(">1.568<", svg)
end

# `text * dodge` with `group(era)` takes each era's label to the tile its bar stands
# in, so the two labels of one slot are drawn at two places, and a dodged text with
# nothing to split is refused. The same block runs in all four.
@testset "the labels of dodged bars stand over their own bars" begin
    d = (g = ["a", "a", "b", "b"], era = ["p", "q", "p", "q"], v = [1.0, 3.0, 2.0, 5.0])
    svg = render_svg(data(d; name = "t") + bar * dodge + x(:g) + y(:v) + color(:era) +
                     text * dodge + group(:era) + label(:v))
    at = Set(m.captures[1] for m in eachmatch(r"<text x=\"([0-9.]+)\"[^>]*fill-opacity=\"1.000\">[0-9]<", svg))
    @test length(at) == 4
    @refuses render_svg(data(d; name = "t") + bar * dodge + x(:g) + y(:v) + color(:era) +
                        text * dodge + label(:v)) "`text * dodge` has no groups to set side by side"
end

# The labels of stacked bars print each segment's own value, in the middle of its
# segment: `text * stack` with `group(era)` prints 1 and 3 in the pile of `a`, never
# the 4 its upper segment reaches, with the 3 above the 1, and a stacked text with
# nothing to split is refused. The same block runs in all four.
@testset "the labels of stacked bars print each segment's own value" begin
    d = (g = ["a", "a", "b", "b"], era = ["p", "q", "p", "q"], v = [1.0, 3.0, 2.0, 5.0])
    svg = render_svg(data(d; name = "t") + bar * stack + x(:g) + y(:v) + color(:era) +
                     text * stack + group(:era) + label(:v))
    at = Dict(m.captures[2] => parse(Float64, m.captures[1]) for m in
              eachmatch(r"<text x=\"[0-9.]+\" y=\"([0-9.]+)\"[^>]*fill-opacity=\"1.000\">([0-9])<", svg))
    @test sort(collect(keys(at))) == ["1", "2", "3", "5"]
    @test at["3"] < at["1"]
    @refuses render_svg(data(d; name = "t") + bar * stack + x(:g) + y(:v) + color(:era) +
                        text * stack + label(:v)) "`text * stack` has no groups to pile up"
    # A card the plot cannot show is refused in its own message and does not hide
    # the split (ruled 2026-12-20).
    msg = try
        render_svg(data(d; name = "t") + bar * sum * stack + x(:g) + y(:v) + color(:era) +
                   text * sum * stack + label(:v) + card(:era))
        "DREW"
    catch e
        sprint(showerror, e)
    end
    @test occursin("Add `color(era)`", msg) && !occursin("drop `* stack`", msg) &&
          occursin("this plot shows no card", msg)
end

# With K, M, B or T: 3811953827 prints as 3.81B, and a column of text has
# no number to write short. The same block runs in all four.
@testset "a label writes its large numbers short when asked" begin
    d = (g = ["a", "b"], v = [3811953827.0, 586098529.0])
    svg = render_svg(data(d; name = "t") + bar + x(:g) + y(:v) + text + label(:v, short = true))
    @test occursin("fill-opacity=\"1.000\">3.81B<", svg) && occursin("fill-opacity=\"1.000\">586M<", svg)
    @refuses render_svg(data(d; name = "t") + text + x(:g) + y(:v) + label(:g, short = true)) "no number to write short"
end

# With the category on `y`, `point * count` draws one dot per category along
# `x`, and the dot plot piles one dot per row. Both were refused for naming `y`.
# The same block runs in all four.
@testset "a point that counts lies on its side" begin
    d = (g = ["a", "a", "a", "b"],)
    @test Base.count("<circle", render_svg(data(d; name = "t") + point * count + y(:g))) == 2
    @test Base.count("<circle", render_svg(data(d; name = "t") + point * count * stack + y(:g))) == 4
end

# `bin` writes `count` and `proportion` replaces it, so `label(count)` is told
# what the rows hold instead. The same block runs in all four.
@testset "a count turned into a share is named, not called a misspelling" begin
    d = (v = [1.0, 2.0, 2.0, 3.0, 5.0],)
    @refuses render_svg(data(d; name = "t") + text * bin * proportion + x(:v) + label(:count)) "names the `count` that `bin` writes"
end

# A box takes one opacity for the whole layer, set with `style()` after it,
# whether the mapping is written before the mark or after it. The same block runs
# in all four.
@testset "a channel written before the marks gets the layer's direction" begin
    d = (g = ["a", "b"], v = [1.0, 2.0])
    @refuses render_svg(data(d; name = "t") + x(:g) + y(:v) + opacity(:v) + box) "`box` takes one opacity for the whole layer"
end

# `group` prints no numbers for `decimals` to round, and a label prints text,
# with no range for `limits` to cut. The same block runs in all four.
@testset "an argument refused on a channel gives that channel's reason" begin
    d = (g = ["a", "b"], v = [1.0, 2.0])
    @refuses render_svg(data(d; name = "t") + line + x(:v) + y(:v) + group(:g, decimals = 1)) "`group` tells categories apart and prints no numbers"
    @refuses render_svg(data(d; name = "t") + text + x(:g) + y(:v) + label(:v, limits = (1, 2))) "`label` prints each value as text rather than measuring it"
end

# Bars with the dates on `y` are horizontal, as with a category; a bar between a
# date and a category has nothing to measure. The same block runs in all four.
@testset "a date against a number is where the bars stand" begin
    d = (day = [Date(2024, 3, 1), Date(2024, 3, 2), Date(2024, 3, 3)],
         orders = [3.0, 5.0, 4.0], shop = ["a", "b", "c"])
    svg = render_svg(data(d; name = "t") + bar + x(:orders) + y(:day))
    w = [round(parse(Float64, m.captures[1])) for m in eachmatch(r"<rect[^>]* width=\"([0-9.]+)\"[^>]*fill-opacity", svg)]
    @test length(w) == 3 && length(unique(w)) == 3
    @refuses render_svg(data(d; name = "t") + bar + x(:day) + y(:shop)) "Write a continuous column on `y` instead"
end

# A statistic reading `x`, with no `y`, draws one bar along `x`, as `y` alone
# draws one upright. The same block runs in all four.
@testset "one stacked bar can be horizontal" begin
    d = (g = ["a", "b", "c"], v = [1.0, 2.0, 3.0])
    svg = render_svg(data(d; name = "t") + bar * sum * stack + x(:v) + color(:g))
    rects = [m.match for m in eachmatch(r"<rect[^>]*fill-opacity[^>]*>", svg) if !occursin(" rx=", m.match)]
    @test length(rects) == 3
    @test length(unique([match(r" y=\"([0-9.]+)\"", r).captures[1] for r in rects])) == 1
end

# The axis is titled Proportion and `label(proportion)` prints each share, as
# after `count`. The same block runs in all four.
@testset "a share of a sum is named proportion" begin
    d = (g = ["a", "a", "b"], v = [1.0, 2.0, 3.0])
    svg = render_svg(data(d; name = "t") + bar * sum * proportion + x(:g) + y(:v) +
                     text * sum * proportion + label(:proportion, decimals = 2))
    @test occursin(">Proportion<", svg) && occursin(">0.50<", svg)
end

# One numeric column on `size` and `opacity` is one key, as one category on
# `color` and `shape` is; a color ramp keeps its strip beside the size key. The
# same block runs in all four.
@testset "one number on size and opacity is one key" begin
    d = (a = [1.0, 2.0, 3.0, 4.0], v = [1.0, 2.0, 3.0, 4.0])
    @test Base.count(">V<", render_svg(data(d; name = "t") + point + x(:a) + y(:a) + size(:v) + opacity(:v))) == 1
    @test Base.count(">V<", render_svg(data(d; name = "t") + point + x(:a) + y(:a) + color(:v) + size(:v))) == 2
end

# After `sum * proportion` the column `sum` read still holds the sums, and the
# shares are `proportion`. A share named where the chain only counts is said so.
# The same block runs in all four.
@testset "sums stay beside their shares, and a share the chain never wrote is named" begin
    d = (g = ["a", "a", "b"], v = [1.0, 2.0, 4.0])
    svg = render_svg(data(d; name = "t") + bar * sum * proportion + x(:g) + y(:v) +
                     text * sum * proportion + label(:v))
    @test occursin("fill-opacity=\"1.000\">3<", svg) && occursin("fill-opacity=\"1.000\">4<", svg)
    @refuses render_svg(data(d; name = "t") + text * count + x(:g) + label(:proportion)) "has no `proportion`: its rows hold `count`"
end

# A tally ranks by how many rows each category has, so `order()` names the column
# the tally writes: `order(count)` puts `b` (three rows) before `a` (two), and a
# number of the table it would never read is refused toward it. `play`, `group`,
# `facet` and `brush` read the table's rows before any transform runs, so a name a
# transform writes is refused there. The same block runs in all four.
@testset "order() reads the column a tally writes, and a written name cannot split the rows" begin
    d = (g = ["a", "a", "b", "b", "b"], v = [1.0, 10.0, 5.0, 1.0, 1.0])
    svg = render_svg(data(d; name = "t") + bar * count + x(:g) + order(:count, desc = true))
    @test findfirst(">b</text>", svg).start < findfirst(">a</text>", svg).start
    svg = render_svg(data(d; name = "t") + bar * proportion + x(:g) + order(:proportion))
    @test findfirst(">a</text>", svg).start < findfirst(">b</text>", svg).start
    @refuses render_svg(data(d; name = "t") + bar * count + x(:g) + order(:v)) "would never read `v`"
    @refuses render_svg(data(d; name = "t") + point * count + x(:g) + play(:count)) "before any transform runs"
end

# `cumulative` adds each position to the ones before it and writes the total to
# `cumulative`, while the column it adds up keeps each row's value. Its `share`
# ends the total at 1, and the two refusals point at the sentences that draw:
# `proportion` beside it, and `order()` on the axis it runs along. The same block
# runs in all four.
@testset "cumulative draws the running total beside each value" begin
    d = (k = ["a", "b", "c"], v = [10.0, 25.0, 40.0])
    svg = render_svg(data(d; name = "t") + bar * cumulative + x(:k) + y(:v) +
                     text * cumulative + label(:cumulative))
    @test occursin(">35</text>", svg) && occursin(">75</text>", svg)
    svg = render_svg(data(d; name = "t") + bar * cumulative(share = true) + x(:k) + y(:v) +
                     text * cumulative(share = true) + label(:cumulative))
    @test occursin(">0.467</text>", svg)
    @refuses render_svg(data(d; name = "t") + bar * proportion * cumulative + x(:k)) "with its `share` set to true"
    # A sorted axis adds up in its own order (the Pareto chart): c, b, a.
    svg = render_svg(data(d; name = "t") + bar * cumulative + x(:k) + y(:v) + order(:v, desc = true) +
                     text * cumulative + label(:cumulative))
    @test occursin(">40</text>", svg) && occursin(">65</text>", svg)
    # On its side, a label adds up down the category axis too.
    svg = render_svg(data(d; name = "t") + bar + y(:k) + x(:v) + text * cumulative + label(:cumulative))
    @test occursin(">35</text>", svg)
    @refuses render_svg(data(d; name = "t") + bar * cumulative + x(:k) + y(:v) + order(:cumulative)) "would sort the categories of `k` by the running totals"
    @refuses render_svg(data(d; name = "t") + bar * cumulative + x(:k) + y(:k) + z(:v) + space()) "no one axis to add the total along"
end

# `center = TRUE` on an interval whose statistic computes no center was drawn
# with no dot and no word; it is refused toward the statistics that compute one.
# A bordered ribbon is handed the line that traces its edges, written out. The
# same block runs in all four.
@testset "center asks for a dot the statistic computes, and a ribbon's border names its line" begin
    d = (g = ["a", "a", "b", "b"], v = [1.0, 3.0, 2.0, 5.0])
    @refuses render_svg(data(d; name = "t") + interval * range + x(:g) + y(:v) + style(center = true)) "asks this interval for its center dot, but `range` computes none"
    @test occursin("<svg", render_svg(data(d; name = "t") + interval * range + x(:g) + y(:v) + style(center = false)))
    @test occursin("<svg", render_svg(data(d; name = "t") + interval * confidence + x(:g) + y(:v) + style(center = true)))
    @refuses render_svg(data(d; name = "t") + ribbon * range + x(:g) + y(:v) + style(border_color = "black")) "add `line * range` to trace both of its edges"
end

# Two sheets over one ground: `group` draws each (two 3 x 3 grids, 4 faces apiece),
# and without it the second sheet's rows no longer overwrite the first's in
# silence; they are refused toward `group()`. The same block runs in all four.
@testset "a surface draws one sheet per group and refuses a crossing stated twice" begin
    two = (east = Float64[1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3], north = Float64[1, 1, 1, 2, 2, 2, 3, 3, 3, 1, 1, 1, 2, 2, 2, 3, 3, 3],
           z = Float64[2, 3, 4, 3, 4, 5, 4, 5, 6, 5, 6, 7, 6, 7, 8, 7, 8, 9], sheet = ["low", "low", "low", "low", "low", "low", "low", "low", "low", "high", "high", "high", "high", "high", "high", "high", "high", "high"])
    svg = render_svg(data(two; name = "two") + surface + x(:east) + y(:north) + z(:z) + group(:sheet))
    @test length(collect(eachmatch(r"<path d=\"M[^\"]*Z\" fill=\"[^\"]*\" fill-opacity", svg))) == 8
    @refuses render_svg(data(two; name = "two") + surface + x(:east) + y(:north) + z(:z)) "crossing that another row already holds"
end

# A ribbon whose every band is one row would draw nothing, and is refused toward
# leaving the split out; an axis nobody bound carries no numbers (a lone rule's
# x was fitted to 0 to 1). The same block runs in all four.
@testset "a ribbon of one-row bands is refused, and an unbound axis has no numbers" begin
    t = (g = ["a", "b", "a", "b"], x = [1.0, 1.0, 2.0, 2.0], v = [60.0, 65.0, 70.0, 80.0])
    @refuses render_svg(data(t; name = "t") + ribbon * range + x(:x) + y(:v) + color(:g)) "the ribbon would draw nothing"
    svg = render_svg(data(t; name = "t") + rule + y(:v))
    @test !occursin(">0.2</text>", svg) && occursin(">70</text>", svg)
end

# On a map, a path crossing the 180th meridian is two strokes, one each side of
# the seam, not one line across the whole map; and a map with no longitude spans
# the world. The same block runs in all four.
@testset "a map cuts a path at the seam, and spans the world with no longitude" begin
    t = (lon = [160.0, 175.0, -175.0, -160.0], lat = [0.0, 5.0, 10.0, 15.0], g = ["a", "a", "a", "a"])
    route = data(t; name = "t") + path + x(:lon) + y(:lat) + group(:g)
    around = (lon = [-170.0, 0.0, 170.0], lat = [-50.0, 0.0, 60.0])
    strokes(p) = length(collect(eachmatch(r"<polyline[^>]*stroke=\"#4e79a7\"", render_svg(p))))
    @test strokes(route + data(around; name = "around") + point + x(:lon) + y(:lat) + map()) == 2
    # Alone, the path is a map of its own part of the earth, which has no seam.
    @test strokes(route + map()) == 1
    svg = render_svg(data((lat = [0.0],); name = "eq") + rule + y(:lat) + map())
    @test occursin(">120\u00b0W</text>", svg)
end

# `stack` piles one value for each group at a position, so two rows of one group
# there are refused, toward a statistic or a split that names each row; and a bar
# on an uneven number axis is at least a pixel thick (it was 0.00 px). The same
# block runs in all four.
@testset "a pile holds one value for each group, and a bar is at least a pixel thick" begin
    t = (q = ["Q1", "Q1", "Q1", "Q1"], kind = ["a", "a", "b", "b"],
         shop = ["north", "south", "north", "south"], v = [1.0, 2.0, 3.0, 4.0])
    @refuses render_svg(data(t; name = "t") + bar * stack + x(:q) + y(:v) + color(:kind)) "`+ group(shop)`"
    @refuses render_svg(data(t; name = "t") + bar * stack + x(:q) + y(:v) + color(:kind)) "`bar * sum * stack`"
    @test occursin("<rect", render_svg(data(t; name = "t") + bar * sum * stack + x(:q) + y(:v) + color(:kind)))
    @test occursin("<rect", render_svg(data(t; name = "t") + bar * stack + x(:q) + y(:v) + color(:kind) + group(:shop)))
    svg = render_svg(data((g = [0.0, 0.00001, 50000.0], v = [10.0, 20.0, 30.0]); name = "u") + bar + x(:g) + y(:v))
    @test length(collect(eachmatch(r"width=\"1.00\" height=\"[^\"]*\" fill=\"[^\"]*\" fill-opacity", svg))) == 3
    # A segment of a pile under half a pixel is drawn, or the pile shows a gap.
    pile = render_svg(data((q = ["Q1", "Q1", "Q1"], g = ["a", "b", "c"], v = [100.0, 0.001, 100.0]); name = "w") +
                      bar * stack + x(:q) + y(:v) + color(:g))
    @test length(collect(eachmatch(r"fill-opacity=\"[^\"]*\" stroke=", pile))) == 3
end

# The chain grid's walk: `bin * bounds`, a pile on an estimate, and `jitter` with
# no category band are refused; under `flow` a second transform gets the one
# refusal that names `flow`. The same block runs in all four.
@testset "the chain walk's refusals: bin * bounds, a pile on an estimate, jitter with no band, one refusal under flow" begin
    b = (s = [1.0, 2.0, 3.0, 4.0], lo = [0.0, 1.0, 2.0, 3.0], hi = [2.0, 3.0, 4.0, 5.0])
    @refuses render_svg(data(b; name = "b") + line * bin * bounds(:lo, :hi) + x(:s)) "`bounds` has nothing to measure in them"
    e = (v = [1.0, 2.0, 3.0, 2.0, 3.0, 4.0], g = ["a", "a", "a", "b", "b", "b"])
    @refuses render_svg(data(e; name = "e") + area * density * stack + x(:v) + color(:g)) "do not line up"
    @refuses render_svg(data(e; name = "e") + point * bin * jitter + x(:v)) "neither axis is categorical"
    @refuses render_svg(data(e; name = "e") + point * bin * mean * stack + x(:v) + y(:v)) "measures each bin instead of counting its rows"
    @refuses render_svg(data(e; name = "e") + point * bin * cumulative * stack + x(:v)) "would draw each row many times"
    f = (cls = ["1st", "2nd"], sx = ["F", "M"])
    for t in (dodge, cumulative)
        msg = try
            render_svg(data(f; name = "f") + text * flow(:cls, :sx) * t + label(:name)); "DREW"
        catch err
            sprint(showerror, err)
        end
        @test occursin("gives `flow` a second transform", msg)
        @test !occursin("no groups", msg) && !occursin("asked for shares", msg)
    end
end

# A running total has a value at every position for every group: `a` has no row at
# t = 3, and its total there is still 30, so the label prints twice. The same block
# runs in all four.
@testset "a running total carries to every position for every group" begin
    t = (t = [1.0, 2.0, 1.0, 2.0, 3.0], g = ["a", "a", "b", "b", "b"], v = [10.0, 20.0, 1.0, 2.0, 3.0])
    svg = render_svg(data(t; name = "t") + text * cumulative + x(:t) + y(:v) + color(:g) + label(:cumulative))
    @test length(collect(eachmatch(r"fill-opacity=\"[^\"]*\">30</text>", svg))) == 2
end

# Transforms against spaces: the cube refuses what it does not draw, a count on a
# map is not a latitude, a latitude past a pole is no place, and a sentence whose
# hint met its own rule no longer crashes the engine. The same block runs in all four.
@testset "the spaces refuse what they do not draw, and a hint's own rule cannot crash the engine" begin
    c3 = (food = ["bread", "bread", "rice", "rice"], nutrient = ["fat", "fat", "fat", "fat"],
          method = ["raw", "fried", "raw", "fried"], amount = [1.0, 2.0, 3.0, 4.0])
    @refuses render_svg(data(c3; name = "c3") + bar + x(:food) + y(:nutrient) + z(:amount) + color(:method)) "draws one solid in each cell"
    @refuses render_svg(data(c3; name = "c3") + bar * dodge + x(:food) + y(:nutrient) + z(:amount) + color(:method)) "does not say which way"
    @test occursin("<circle", render_svg(data(c3; name = "c3") + point * jitter + x(:food) + y(:nutrient) + z(:amount)))
    @refuses render_svg(data(c3; name = "c3") + bar * count + x(:food) + space()) "needs `y()`"
    # A solid in the cube needs a cell of the floor, and a number owns none, so a
    # box there is refused rather than drawn as an empty cube (ruled 2026-12-11). A
    # bar there is a spike, a line as wide as `size` sets, and `range` stands a
    # whisker at each point of the floor; `bounds` stays refused (ruled 2026-12-12).
    n3 = data((a = [1.0, 1.0, 2.0, 2.0], b = [1.0, 2.0, 1.0, 2.0], h = [1.0, 2.0, 3.0, 4.0],
               lo = [0.5, 1.5, 2.5, 3.5], p = ["u", "u", "v", "v"], q = ["s", "t", "s", "t"]); name = "n3")
    spikes = render_svg(n3 + bar + x(:a) + y(:b) + z(:h) + size(:h))
    widths = sort([parse(Float64, m[1]) for m in eachmatch(r"stroke-width=\"([0-9.]+)\" stroke-opacity=\"0.900\" stroke-linecap=\"round\"", spikes)])
    @test widths == [1.0, 2.67, 4.33, 6.0]
    @refuses render_svg(n3 + bar + x(:p) + y(:q) + z(:h) + style(size = 2)) "a bar is a line only where it is a spike"
    @refuses render_svg(n3 + box + x(:a) + y(:q) + z(:h)) "a `box` in the cube needs a cell of the floor"
    whiskers = render_svg(n3 + interval * range + x(:a) + y(:q) + z(:h))
    @test Base.count("stroke=\"#4e79a7\" stroke-width=\"1.5\"", whiskers) >= 4
    @refuses render_svg(n3 + interval * bounds(:lo, :h) + x(:p) + y(:q) + z(:h)) "`interval * bounds` in the cube is valid grammar"
    @test occursin("<path ", render_svg(n3 + bar * bin * mean + x(:a) + y(:b) + z(:h)))
    @refuses render_svg(data((lon = [10.0, 10.0, 50.0], lat = [0.0, 60.0, 30.0]); name = "g") + point * count + x(:lon) + map()) "would be drawn as degrees"
    @refuses render_svg(data((lon = [10.0, 10.0, 50.0], lat = [0.0, 60.0, 30.0]); name = "g") + point + x(:lon; scale = "log") + y(:lat) + map()) "warps an axis"
    # A latitude past a pole is no place, on a map or a globe, in the same words.
    w = data((lon = [120.0, 10.0], lat = [30.0, 60.0]); name = "w")
    @refuses render_svg(w + point + x(:lat) + y(:lon) + map()) "`lon` is beyond that in 1 row(s) of `w` (the first is 120)"
    @refuses render_svg(w + point + x(:lat) + y(:lon) + globe()) "`lon` is beyond that in 1 row(s) of `w` (the first is 120)"
    # A longitude beyond a whole turn is no place either, while 0 to 360 and a track
    # past the date line are ways to write one (ruled 2026-12-16).
    e = data((lon = [277.6, 49357.0], lat = [0.0, 10.0]); name = "e")
    @refuses render_svg(e + point + x(:lon) + y(:lat) + map()) "`lon` is beyond a whole turn in 1 row(s) of `e` (the first is 49357)"
    @refuses render_svg(e + point + x(:lon) + y(:lat) + globe()) "`lon` is beyond a whole turn in 1 row(s) of `e` (the first is 49357)"
    @test occursin("<circle", render_svg(data((lon = [350.0, -200.0], lat = [0.0, 10.0]); name = "r") + point + x(:lon) + y(:lat) + map()))
    # A density on an interval is offered the ribbon's violin, and that sentence draws.
    @refuses render_svg(data(c3; name = "c3") + interval * density + x(:food) + y(:amount)) "`ribbon * density + x(<category>) + y(<measure>)` is the violin"
    @test occursin("<polygon", render_svg(data(c3; name = "c3") + ribbon * density + x(:food) + y(:amount)))
    # A mark refused a collision modifier is told the pile it takes (ruled 2026-12-16).
    # Where the pile draws; split by `food`, each band would have one position,
    # and the modifier is to be dropped (ruled 2026-12-18).
    @refuses render_svg(data(c3; name = "c3") + step * dodge + x(:food) + y(:amount) + color(:method)) "`area * stack` draws each as a filled band"
    @refuses render_svg(data(c3; name = "c3") + area * jitter + x(:food) + y(:amount) + color(:method)) "`area * stack` draws each as a filled band"
    @test occursin("<polygon", render_svg(data(c3; name = "c3") + area * stack + x(:food) + y(:amount) + color(:method)))
    @refuses render_svg(data(c3; name = "c3") + step * dodge + x(:food) + y(:amount) + color(:food)) "Drop `* dodge`"
    @refuses render_svg(data(c3; name = "c3") + area * jitter + x(:food) + y(:amount) + color(:food)) "Drop `* jitter`"
    @refuses render_svg(data((lon = [10.0, 10.0, 50.0], lat = [0.0, 60.0, 30.0], side = ["a", "a", "b"]); name = "g") + zone * bin + x(:lon) + y(:lat) + group(:side) + map()) "cuts the rows into cells"
    # A map draws the cells `bin` cuts, each bent into a ring; hexagons are refused.
    g = data((lon = [10.0, 10.0, 50.0], lat = [0.0, 60.0, 30.0]); name = "g")
    @test occursin("fill-rule=\"evenodd\"", render_svg(g + zone * bin + x(:lon) + y(:lat) + map()))
    @refuses render_svg(g + zone * bin(tiling = "hex") + x(:lon) + y(:lat) + map()) "geodesic grid"
    # The globe draws the same cells, and a spike in each; a spike holds one value.
    @test occursin("fill-rule=\"evenodd\"", render_svg(g + zone * bin + x(:lon) + y(:lat) + globe(turn = 30, tilt = 30)))
    @test occursin("stroke-width=\"2.5\"", render_svg(g + bar * bin + x(:lon) + y(:lat) + globe(turn = 30, tilt = 30)))
    gs = data((lon = [10.0, 10.0, 50.0], lat = [0.0, 60.0, 30.0], side = ["a", "a", "b"]); name = "g")
    @refuses render_svg(gs + bar * bin + x(:lon) + y(:lat) + color(:side) + globe()) "raises one spike in each cell"
    @refuses render_svg(gs + bar * bin * stack + x(:lon) + y(:lat) + color(:side) + globe()) "Drop `* stack`"
    @refuses render_svg(g + bar * bin(tiling = "hex") + x(:lon) + y(:lat) + globe()) "geodesic grid"
end

# An `interval` draws `bounds(start = , end = )` as a whisker along the other axis,
# at each row's place on the measured one, and both pairs draw both (ruled
# 2026-12-12). Before it, a whisker along `x` beside a point layer could not be
# written. The same block runs in all four.
@testset "an interval draws start and end along the other axis, and both pairs along both" begin
    e = data((a = [100.0, 200.0, 300.0], b = [1.0, 2.0, 3.0], alo = [80.0, 170.0, 260.0],
              ahi = [130.0, 220.0, 330.0], blo = [0.6, 1.7, 2.5], bhi = [1.5, 2.4, 3.3],
              g = ["p", "q", "r"]); name = "e")
    function spans(svg)
        v = [parse.(Float64, m.captures) for m in eachmatch(
            r"<line x1=\"([-\d.]+)\" y1=\"([-\d.]+)\" x2=\"([-\d.]+)\" y2=\"([-\d.]+)\" stroke=\"#4e79a7\"", svg)]
        long = filter(t -> hypot(t[3] - t[1], t[4] - t[2]) > 9, v)
        (Base.count(t -> abs(t[2] - t[4]) < 1e-6, long), Base.count(t -> abs(t[1] - t[3]) < 1e-6, long))
    end
    @test spans(render_svg(e + point + x(:a) + y(:b) +
                           interval * bounds(:blo, :bhi, start = :alo, var"end" = :ahi))) == (3, 3)
    @test spans(render_svg(e + point + x(:a) + y(:b) +
                           interval * bounds(start = :alo, var"end" = :ahi))) == (3, 0)
    @refuses render_svg(e + interval * bounds(start = :alo) + x(:a) + y(:b)) "was given `start` but not the other half"
    @refuses render_svg(e + interval * bounds(start = :alo, var"end" = :ahi) + x(:g) + y(:b)) "`x(g)` holds categories"
    @refuses render_svg(e + interval * bounds(start = :alo, var"end" = :ahi) + x(:a)) "this layer has no `y`"
    @refuses render_svg(e + interval * bounds(start = :alo, var"end" = :ahi) * dodge + x(:a) + y(:b) + color(:g)) "`dodge` sets whiskers side by side"
end

# Channels against spaces: a boundary zone takes its pattern, the cube and the
# globe refuse a hatch they cannot draw, and nest's layers play together. The
# same block runs in all four.
@testset "a boundary zone takes its pattern, a hatch the space cannot draw is refused, nest plays together" begin
    r = (lon = [0.0, 10.0, 10.0, 0.0, 0.0, 20.0, 30.0, 30.0, 20.0, 20.0],
         lat = [0.0, 0.0, 10.0, 10.0, 0.0, 0.0, 0.0, 10.0, 10.0, 0.0],
         g = ["a", "a", "a", "a", "a", "b", "b", "b", "b", "b"])
    svg = render_svg(data(r; name = "r") + zone + x(:lon) + y(:lat) + group(:g) + pattern(:g) + map())
    @test length(collect(eachmatch(r"fill-rule=\"evenodd\" fill=\"url\(#", svg))) == 1
    c3 = (a = ["p", "q"], b = ["u", "u"], k = ["one", "two"], v = [1.0, 2.0])
    @refuses render_svg(data(c3; name = "c3") + bar + x(:a) + y(:b) + z(:v) + pattern(:k)) "foreshortens"
    n = (a = ["p", "q", "p"], n = ["x", "y", "z"], v = [1.0, 2.0, 3.0])
    @refuses render_svg(data(n; name = "n") + bar + x(:a) + y(:v) + text + label(:n) + play(:a) + nest()) "before the marks"
end

# Settings against spaces: a cube's bar takes its border, and a globe's spike
# refuses a gap it has no slot for. The same block runs in all four.
@testset "a cube bar takes its border, and a globe spike refuses a gap" begin
    svg = render_svg(data((a = ["p", "q"], b = ["u", "u"], v = [1.0, 2.0]); name = "c3") + bar + x(:a) + y(:b) + z(:v) +
                     style(border_color = "black", border_size = 3))
    @test occursin("stroke=\"black\" stroke-width=\"3\"", svg)
    @refuses render_svg(data((lon = [10.0, 50.0], lat = [0.0, 30.0], h = [1.0, 2.0]); name = "g") + bar + x(:lon) + y(:lat) +
                        z(:h) + style(gap = 0.5) + globe()) "is a spike"
end

# Channels against transforms: under `partition` a color must be a level. The
# same block runs in all four.
@testset "under partition a color must be a level" begin
    sp = (g = ["a", "a", "b"], i = ["x", "y", "z"], v = [1.0, 2.0, 3.0])
    @refuses render_svg(data(sp; name = "sp") + zone * partition(:g) + x(:v) + color(:i)) "`partition(g, i)`"
    @test occursin("fill=\"#e15759\"", render_svg(data(sp; name = "sp") + zone * partition(:g, :i) + x(:v) + color(:i)))
end

# A comment between a docstring and its definition detaches the docstring, and
# `?name` then prints "No documentation found" with no error anywhere. That hid
# the help for `render_svg`, `save_svg`, `facet` and `theme`. Every export not
# in this list must keep its help; the list may only shrink.
@testset "every documented export keeps its help" begin
    undocumented = Set([:GogError, :Plot, :area, :bar, :count, :dodge, :edge, :interval,
                        :line, :max, :mean, :median, :min, :path, :point,
                        :proportion, :repel, :ribbon, :rule, :smooth, :step, :sum,
                        :surface, :text, :zone])
    # `Docs.hasdoc` arrived in Julia 1.11; the docs table is older than 1.6.
    helped(n) = haskey(Base.Docs.meta(GrammarOfGraphics), Base.Docs.Binding(GrammarOfGraphics, n))
    for name in (:render_svg, :save_svg, :facet, :theme)
        @test helped(name)
    end
    lost = [n for n in names(GrammarOfGraphics)
            if n != :GrammarOfGraphics && !(n in undocumented) && !helped(n)]
    @test isempty(lost)
end

# Values a table can hold and a picture cannot. A control character in a
# category is drawn as U+FFFD, so the file stays XML; an infinite number is
# refused where the column has a name; a length of time is refused, and the
# conversion the message names draws. The same block runs in all four.
@testset "a control character is drawn as U+FFFD, and an infinity and a duration are refused" begin
    svg = render_svg(data((a = ["x\x01y", "z"], b = [1.0, 2.0]); name = "cc") + bar + x(:a) + y(:b))
    @test occursin("x�y", svg) && !occursin("\x01", svg)
    @refuses render_svg(data((a = [1.0, Inf], b = [1.0, 2.0]); name = "inf") + point + x(:a) + y(:b)) "column `a` of `inf` holds Inf, which is not a number a scale can place"
    d = (a = [Dates.Hour(1), Dates.Minute(90)], b = [1.0, 2.0])
    @refuses render_svg(data(d; name = "d") + point + x(:a) + y(:b)) "no scale for a duration"
    hours = (a = Dates.value.(Dates.Second.(d.a)) ./ 3600, b = d.b)
    @test occursin("<svg", render_svg(data(hours; name = "d") + point + x(:a) + y(:b)))
    # In a column the sentence never names, either one changes nothing, as a
    # missing value there changes nothing.
    both = (a = [1.0, Inf], d = [Dates.Hour(1), Dates.Minute(90)], b = [1.0, 2.0])
    @test render_svg(data(both; name = "t") + point + x(:b) + y(:b)) ==
          render_svg(data((b = [1.0, 2.0],); name = "t") + point + x(:b) + y(:b))
end

# `straight` is the least-squares line and `straight_band` its band, as `smooth`
# and `smooth_band` are the curve and its band. A ribbon fills the band, its level
# reaches the engine, a level outside (0, 1) is refused, and a log `y` axis is
# refused, where the line would be drawn as a curve. The same block runs in all four.
@testset "straight draws the least-squares line, its band takes a level, and it is straight on a log y axis" begin
    fit = (x = [1.0, 2.0, 3.0, 4.0, 5.0, 7.0], y = [2.1, 3.9, 6.2, 7.8, 10.1, 14.2])
    band(args...) = render_svg(data(fit; name = "fit") + ribbon * straight_band(args...) +
                               line * straight + x(:x) + y(:y))
    @test occursin("<polygon", band()) && occursin("derived by straight_band", band())
    @test band(0.5) != band(0.99)
    @refuses straight_band(1.5) "strictly between 0 and 1"
    # On a log y axis the line is fitted to the logarithms, so it is straight on screen.
    logged = render_svg(data(fit; name = "fit") + line * straight + x(:x) + y(:y, scale = "log"))
    xy = [parse.(Float64, split(p, ",")) for p in split(match(r"<polyline points=\"([^\"]+)\"", logged).captures[1])]
    (x0, y0), (x1, y1) = xy[1], xy[end]
    @test length(xy) > 2 && all(abs(p[2] - (y0 + (p[1] - x0) / (x1 - x0) * (y1 - y0))) < 0.05 for p in xy)
    @test occursin("<svg", render_svg(data(fit; name = "fit") + line * straight + x(:x, scale = "log") + y(:y)))
end

# A request holding a key the engine does not know is refused, and the key is
# named, where an older engine used to draw the plot without it. An engine of
# another version is named by the testset above. The same block runs in all four.
@testset "a key the engine does not know is refused and named" begin
    file = joinpath(mktempdir(), "later.json")
    save_json(data((a = [1.0, 2.0], b = [3.0, 4.0])) + point + x(:a) + y(:b), file)
    request = replace(read(file, String), r"^\{" => "{\"later\":true,")
    err = IOBuffer()
    process = run(pipeline(ignorestatus(`$(find_gog_cli())`); stdin = IOBuffer(request),
                           stdout = devnull, stderr = err))
    message = String(take!(err))
    @test process.exitcode == 2
    @test occursin("does not know `later`", message)
    @test occursin("GOG_CLI_PATH", message)
end

# ---------------------------------------------------------------------------
# Every exported name has help, and every help example draws
#
# `?name` at the REPL reads the name's docstring, so the docstrings are this
# binding's manual pages, and they are held to what R's are held to: every
# exported name has help with an example, every argument a function takes is
# described under `# Arguments`, every function says what it returns, and every
# example runs, prints no gog warning, and each plot it builds draws. R has
# `R CMD check` for the arguments and a test for the drawing; here one test does
# both, reading the names from the module and the text from `Docs.meta`.
#
# Each ```julia block runs alone, in a fresh module that has run only
# `using GrammarOfGraphics`, inside a fresh temporary directory, as a reader's
# script would. So a block that uses one of the ten names `Base` shares
# without the import line fails here as it would for the reader. A ```julia-repl
# block is shown and not run, which is how Julia's own docstrings mark one.
# ---------------------------------------------------------------------------

# The `# Arguments` list of a docstring: every name written in backticks before
# an item's first colon, as in "- `low`, `high`: ...". `var"end"` names `end`.
function documented_arguments(text::AbstractString)
    section = match(r"^# Arguments\n(.*?)(?=^# |\z)"ms, text)
    section === nothing && return Set{String}()
    found = Set{String}()
    for item in eachmatch(r"^- (.*?):"m, section.captures[1])
        for span in eachmatch(r"`([^`]*)`", item.captures[1])
            name = replace(span.captures[1], r"^var\"(.*)\"$" => s"\1")
            push!(found, replace(name, r"\.\.\.$" => ""))
        end
    end
    found
end

help_text(name::Symbol) = begin
    meta = Docs.meta(GrammarOfGraphics)
    binding = Docs.Binding(GrammarOfGraphics, name)
    haskey(meta, binding) ?
        join([string(doc.text...) for doc in values(meta[binding].docs)], "\n") : ""
end

julia_blocks(text::AbstractString) =
    [String(m.captures[1]) for m in eachmatch(r"^```julia\n(.*?)^```$"ms, text)]

# `args...`, `kwargs...` and `kw...` only gather what a call wrote: the
# positional form of a keyword (`bin(30)`), or a call refused with gog's sentence
# rather than a `MethodError`. What they deliver is checked by its own name.
const PLUMBING = ("args", "kwargs", "kw")

# A channel is `(field; kwargs...)` and hands its keywords to `channel_atom`, so
# its keywords are `channel_atom`'s.
const CHANNEL_KEYWORDS = Set(String(k) for k in
    Base.kwarg_decl(only(methods(GrammarOfGraphics.channel_atom))))

function argument_names(value)
    callables = value isa GrammarOfGraphics.Atom ?
        (value.configure === nothing ? () : (value.configure,)) : (value,)
    found = Set{String}()
    for f in callables, m in methods(f)
        m.module === GrammarOfGraphics || continue
        positional = [String(a) for a in Base.method_argnames(m)[2:end]]
        keywords = [replace(String(k), r"\.\.\.$" => "") for k in Base.kwarg_decl(m)]
        # A channel's `args...` only catches a second column, to refuse it.
        positional in (["field"], ["field", "args"]) && keywords == ["kwargs"] &&
            union!(found, CHANNEL_KEYWORDS)
        for name in vcat(positional, keywords)
            isempty(name) || name in PLUMBING || push!(found, name)
        end
    end
    found
end

# The packages a block loads, other than this one: a block that needs a package
# this environment lacks (SQLite.jl, for `query()`) is skipped and said so, as the
# `query()` testset above skips without it.
function missing_packages(code::AbstractString)
    wanted = String[]
    for m in eachmatch(r"^\s*(?:using|import)\s+([A-Za-z0-9_]+(?:\s*,\s*[A-Za-z0-9_]+)*)"m, code)
        # `Base.strip`: a table called `strip` is defined further up this file.
        append!(wanted, Base.strip.(split(m.captures[1], ",")))
    end
    filter(p -> p != "GrammarOfGraphics" && Base.find_package(p) === nothing, wanted)
end

# Run `f` with stdout and stderr each sent to a file, and any log record at
# `Warn` or above collected. The binding writes an engine's note to `stderr`
# with the prefix `gog:` and logs nothing, so both are watched.
function captured(f)
    mktempdir() do dir
        out = joinpath(dir, "stdout")
        err = joinpath(dir, "stderr")
        local logs, value
        open(out, "w") do o
            open(err, "w") do e
                logs, value = Test.collect_test_logs(; min_level = Base.CoreLogging.Warn) do
                    redirect_stdout(o) do
                        redirect_stderr(f, e)
                    end
                end
            end
        end
        # The engine reports a file it wrote, `gog: wrote 1600x1200 to plot.png`,
        # on the stream its warnings use. That report is the one line that is not
        # a warning.
        warnings = [String(line) for line in eachline(err)
                    if occursin("gog:", line) && !startswith(line, "gog: wrote ")]
        append!(warnings, [string(record.message) for record in logs])
        (value, warnings)
    end
end

# Draw every plot and arrangement an example left bound at its top level, and
# return how many drew. Called through `invokelatest`, because the example's
# bindings are newer than the code that asks for them.
function draw_figures(sandbox::Module, name::Symbol, problems::Vector{String})
    drawn = 0
    for binding in names(sandbox; all = true)
        isdefined(sandbox, binding) || continue
        figure = getfield(sandbox, binding)
        figure isa Union{GrammarOfGraphics.Plot, GrammarOfGraphics.Arrangement} || continue
        try
            render_svg(figure)
            drawn += 1
        catch err
            push!(problems, "`$binding` in the example of `$name` does not draw: " *
                            sprint(showerror, err))
        end
    end
    drawn
end

# The names exempt from a check, each with its reason.
const NOT_RUN = Dict(
    :gog_table => "it downloads its table, so its example is a `julia-repl` block")
const NO_CONSTRUCTOR_ARGUMENTS = Dict(
    :Plot => "made by `data()` and `+`; its constructor takes the binding's own state",
    :Arrangement => "made by `|` and `/`; its constructor takes the binding's own state",
    :Atom => "made by the grammar's words; its constructor takes the binding's own state")

@testset "every exported name has help, with its arguments and an example that draws" begin
    problems = String[]
    exported = filter(n -> n !== :GrammarOfGraphics, names(GrammarOfGraphics))
    blocks_run = 0
    plots_drawn = 0
    skipped = String[]
    for name in exported
        text = help_text(name)
        if isempty(text)
            push!(problems, "`$name` has no help")
            continue
        end
        occursin(r"^# Examples$"m, text) || push!(problems, "`$name`'s help has no `# Examples`")
        blocks = julia_blocks(text)
        if haskey(NOT_RUN, name)
            occursin("```julia-repl", text) || push!(problems, "`$name`'s help shows no example")
        elseif isempty(blocks)
            push!(problems, "`$name`'s help has no ```julia example")
        end

        value = getfield(GrammarOfGraphics, name)
        callable = (value isa Function && !(value isa Type)) ||
                   (value isa GrammarOfGraphics.Atom && value.configure !== nothing)
        if callable && !occursin(r"\breturns?\b"i, text)
            push!(problems, "`$name`'s help does not say what it returns")
        end
        if callable || (value isa Type && !haskey(NO_CONSTRUCTOR_ARGUMENTS, name))
            undocumented = setdiff(argument_names(value), documented_arguments(text))
            # `style()` takes its settings as `props...`, so its settings are its
            # arguments, and each one is described.
            name === :style && union!(undocumented,
                setdiff(GrammarOfGraphics.STYLE_PROPS, documented_arguments(text)))
            isempty(undocumented) || push!(problems,
                "`$name`'s help does not describe " * join(sort(collect(undocumented)), ", "))
        end

        for (i, code) in enumerate(blocks)
            lacking = missing_packages(code)
            if !isempty(lacking)
                push!(skipped, "$name (needs $(join(lacking, ", ")))")
                continue
            end
            mktempdir() do dir
                cd(dir) do
                    sandbox = Module(Symbol("help_", name, "_", i))
                    (_, warnings) = captured() do
                        try
                            Core.eval(sandbox, :(using GrammarOfGraphics))
                            include_string(sandbox, code, "help example of $name")
                        catch err
                            push!(problems, "the example of `$name` stopped: " *
                                            sprint(showerror, err))
                            return
                        end
                        blocks_run += 1
                        plots_drawn += Base.invokelatest(draw_figures, sandbox, name, problems)
                    end
                    isempty(warnings) || push!(problems,
                        "the example of `$name` warned: " * join(warnings, " | "))
                end
            end
        end
    end
    isempty(skipped) || @info "SKIP: help examples that need a package this environment lacks: " *
                              join(skipped, "; ")
    foreach(p -> println(stderr, "FAIL: ", p), problems)
    @test isempty(problems)
    @test length(exported) >= 87
    # At least one example ran for every name that has one to run.
    @test blocks_run >= length(exported) - length(NOT_RUN) - length(skipped)
    println("help: $(length(exported)) names, $blocks_run examples run, ",
            "$plots_drawn plots drawn, $(length(skipped)) skipped")
end

@testset "a category on y turns the line down the page (the vertical profile)" begin
    prof = (stage = ["a", "b", "c"], v = [1.0, 3.0, 2.0])
    svg = render_svg(data(prof) + line + x(:v) + y(:stage))
    m = match(r"<polyline points=\"([^\"]+)\"", svg)
    @test m !== nothing
    ys = Set(round(parse(Float64, split(p, ",")[2])) for p in split(m.captures[1]))
    @test length(ys) == 3
end

# `line`, `step` and `path` join many rows into one stroke, and a mapped width or
# opacity changes along it, each piece at the mean of the two rows it joins: over
# three rows the two pieces take a quarter and three quarters of the scale. The
# same block runs in all four.
@testset "a line, a step and a path take a width and an opacity that change along them" begin
    three = (t = [1.0, 2.0, 3.0], v = [1.0, 2.0, 3.0], w = [1.0, 2.0, 3.0])
    for m in (line, GrammarOfGraphics.step, path)
        faded = render_svg(data(three) + m + x(:t) + y(:v) + opacity(:w))
        @test occursin("fill-opacity=\"0.350\"", faded) && occursin("fill-opacity=\"0.750\"", faded)
    end
    sized = render_svg(data(three) + line + x(:t) + y(:v) + size(:w))
    @test Base.count("fill-opacity=\"1.000\" stroke=\"none\"", sized) == 2
end

@testset "a stroke drawn one per row takes its width and its opacity from the row" begin
    # `edge`, `interval` and `rule` draw one whole stroke for each row, so `size`
    # and `opacity` map there as on `point`; three rows run the width scale end
    # to end and through its middle.
    spans = Dict("g" => ["k", "m", "n"], "lo" => [1.0, 2.0, 3.0],
                 "hi" => [4.0, 5.0, 6.0], "w" => [1.0, 2.0, 3.0])
    sized = render_svg(data(spans) + interval * bounds(:lo, :hi) + x(:g) + size(:w))
    widths = Set(m.captures[1] for m in eachmatch(r"stroke-width=\"([0-9.]+)\"", sized))
    @test issubset(Set(["1", "3.5", "6"]), widths)
    faded = render_svg(data(spans) + interval * bounds(:lo, :hi) + x(:g) + opacity(:w))
    @test occursin("stroke-opacity=\"0.150\"", faded) && occursin("stroke-opacity=\"0.950\"", faded)
end

# A computed whisker holds a low and a high of its measure, so a width or an
# opacity from that column has no one value to read, and it is refused.
# On a log axis, an interval whose low end has no place runs to the axis's start:
# both center dots are drawn, where the low one's interval used to go.
@testset "an interval reaching below zero on a log axis runs to the axis's start" begin
    low = (g = ["a", "a", "b", "b", "b"], v = [1.0, 100.0, 10.0, 11.0, 12.0])
    svg = render_svg(data(low) + interval * confidence + x(:g) + y(:v; scale = "log"))
    @test Base.count("<circle ", svg) == 2
end

@testset "a computed whisker takes no width or opacity from its own measure" begin
    wh = (g = ["a", "a", "b", "b"], v = [1.0, 3.0, 2.0, 5.0])
    @refuses render_svg(data(wh) + interval * range + x(:g) + y(:v) + size(:v)) "no one `v`"
    @refuses render_svg(data(wh) + interval * range + x(:g) + y(:v) + opacity(:v)) "no one `v`"
    fit = (a = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0], v = [1.0, 3.0, 2.0, 5.0, 4.0, 6.0])
    @refuses render_svg(data(fit) + interval * smooth_band + x(:a) + y(:v) + size(:v)) "no one `v`"
    @refuses render_svg(data(fit) + interval * straight_band + x(:a) + y(:v) + opacity(:v)) "no one `v`"
end

# `reach = "far_edge"` is the rug on the other side: where `"edge"` stands a rule's
# ticks on the bottom edge, it hangs them from the top, the same length, at the
# same place along x. A panel line runs bottom to top, so its ends are the edges.
@testset "style(reach = \"far_edge\") draws edge's tick on the top edge" begin
    pts = (a = [1.0, 2.0, 3.0], b = [10.0, 30.0, 20.0])
    function rug(reach)
        svg = render_svg(data(pts) + point + x(:a) + y(:b) + rule + x(:a) +
                         style(color = "crimson", reach = reach))
        m = match(r"<line x1=\"([-0-9.]+)\" y1=\"([-0-9.]+)\" x2=\"([-0-9.]+)\" y2=\"([-0-9.]+)\" fill=\"none\" stroke=\"crimson\"", svg)
        @test m !== nothing
        parse.(Float64, m.captures)
    end
    whole, near, far = rug("panel"), rug("edge"), rug("far_edge")
    @test near[2] == whole[2]
    @test far[2] == whole[4]
    @test far[1] == near[1]
    @test abs(abs(far[4] - far[2]) - abs(near[4] - near[2])) < 0.02
end

# A fit is drawn in every group it can be fitted to, and the groups it cannot be
# are named in a note; only when no group can be fitted is the sentence refused
# (ruled 2026-12-02). The same block runs in all four bindings.
@testset "a fit draws in the groups it can be fitted to, names the rest, and refuses when none can" begin
    fg = (x = [1.0, 2.0, 3.0, 2.0, 2.0], y = [1.0, 3.0, 2.0, 4.0, 5.0], g = ["a", "a", "a", "b", "b"])
    path, io = mktemp()
    svg = redirect_stderr(io) do
        render_svg(data(fg) + line * straight + x(:x) + y(:y) + color(:g))
    end
    close(io)
    @test Base.count("<polyline", svg) == 1
    @test occursin("gets no line: `b`.", read(path, String))
    @refuses render_svg(data((x = fill(2.0, 5), y = fg.y, g = fg.g)) + line * straight +
                        x(:x) + y(:y) + color(:g)) "every group has one value of `x`"
end

# `values` chooses the glyph or the pattern each category takes, by name or in
# the column's order (ruled 2026-12-04). A list equal to the default draws the
# same plot, a named form must name every category drawn, a pattern must fit its
# mark, and every other channel refuses it. A request carries `values` only when
# it is set: pairs as an object, one unnamed value as an array. The same block
# runs in all four bindings.
@testset "`values` chooses each category's glyph or pattern, by name or in order" begin
    t = (x = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0], y = [2.0, 4.0, 3.0, 5.0, 1.0, 6.0],
         g = ["a", "a", "b", "b", "c", "c"], k = ["u", "v", "u", "v", "u", "v"])
    pts = data(t) + point + x(:x) + y(:y)
    plain = render_svg(pts + shape(:g))
    named = render_svg(pts + shape(:g, values = ["a" => "star", "b" => "wye", "c" => "star"]))
    @test plain != named && !occursin("<circle", named)
    @test render_svg(pts + shape(:g, values = ["circle", "square", "triangle"])) == plain
    @refuses render_svg(pts + shape(:g, values = ["a" => "star", "b" => "wye"])) "leaves out \"c\""
    @refuses render_svg(pts + shape(:g, values = ["a" => "star", "a" => "wye", "b" => "wye", "c" => "star"])) "names \"a\" twice"
    dotted = render_svg(data(t) + line + x(:x) + y(:y) + pattern(:k, values = Dict("u" => "solid", "v" => "dotted")))
    @test occursin("stroke-dasharray=\"1,4\"", dotted) && !occursin("stroke-dasharray=\"6,4\"", dotted)
    @refuses render_svg(data(t) + bar + x(:g) + y(:y) + pattern(:k, values = ["dots", "dashed"])) "is a stroke pattern, not a fill texture"
    @refuses render_svg(pts + color(:g, values = ["red"])) "belongs on `shape` and `pattern`"
    path, io = mktemp()
    redirect_stderr(io) do
        render_svg(pts + shape(:g, values = ["star", "wye"]))
    end
    close(io)
    @test occursin("so the list starts over", read(path, String))
    @refuses shape(:g, values = [1, 2]) "takes the names of glyphs or patterns as text"
    mktempdir() do d
        f = joinpath(d, "plot.json")
        save_json(pts + shape(:g), f)
        @test !occursin("\"values\"", read(f, String))
        save_json(pts + shape(:g, values = "a" => "star"), f)
        @test occursin("\"values\":{\"a\":\"star\"}", replace(read(f, String), " " => ""))
        save_json(pts + shape(:g, values = "star"), f)
        @test occursin("\"values\":[\"star\"]", replace(read(f, String), " " => ""))
    end
end

# `floor`: a layer laid on the cube's floor (spec §15, ruled 2026-12-10). A
# placement: it computes nothing, joins a mark with `*`, and travels as one more
# transform. The floor is painted under the cube from above and over it from
# below, and a plot with no cube is refused toward one. `Base` also exports
# `floor`, so it is the tenth name the import line carries; without that line a
# script cannot say `floor` at all, and `Base.floor` still rounds down.
@testset "`point * floor` lays a layer on the cube's floor" begin
    t = (a = [0.0, 1.0, 2.0], b = [0.0, 2.0, 1.0], h = [1.0, 5.0, 3.0])
    shadow(tilt) = data(t) + x(:a) + y(:b) + z(:h) + point + style(color = "steelblue") +
                   point * floor + style(color = "firebrick") + space(tilt = tilt)
    mktempdir() do d
        f = joinpath(d, "plot.json")
        save_json(shadow(25), f)
        @test occursin("\"transforms\":[\"floor\"]", replace(read(f, String), " " => ""))
    end
    for (tilt, first) in ((25, true), (-25, false))
        s = render_svg(shadow(tilt))
        under = findfirst("fill=\"firebrick\"", s)
        over = findfirst("fill=\"steelblue\"", s)
        @test under !== nothing && over !== nothing
        @test (Base.first(under) < Base.first(over)) == first
    end
    # A `z()` written after the floor layer is shared, as any position is.
    @test render_svg(data(t) + x(:a) + y(:b) + point + point * floor + z(:h)) ==
          render_svg(data(t) + x(:a) + y(:b) + z(:h) + point + point * floor)
    @refuses render_svg(data(t) + x(:a) + y(:b) + point + point * floor) "this plot has no cube"
    @refuses render_svg(data(t) + x(:a) + y(:b) + z(:h) + point + bar * floor) "cannot lie on the cube's floor"
    @test Base.floor(2.5) == 2.0
    # Called by mistake, it names a mark that takes it; a bar refuses `floor`.
    @refuses floor() "e.g. `point * floor`"
    # A script with only `using GrammarOfGraphics` meets Julia's ambiguity, as the
    # help says; the import line is what settles it.
    plain = Module()
    Core.eval(plain, :(using GrammarOfGraphics))
    @test_throws UndefVarError redirect_stderr(devnull) do
        Core.eval(plain, :(floor))
    end
end

# `contour`: the level sets of a measured grid (spec §5, ruled 2026-12-10). A value
# the table holds, traced where it crosses round numbers: `color` names it in a
# flat plot and `z` in a cube. `levels` travels on the layer only when given, so a
# request from a bare `path * contour` reads on an engine with no such key. Base has
# no `contour`, so a plain `using GrammarOfGraphics` reaches it.
@testset "`contour` traces a measured grid flat and in the cube" begin
    steps = 0:20:200
    hill = (east = repeat(steps, outer = length(steps)),
            north = repeat(steps, inner = length(steps)),
            height = [190 - ((e - 80)^2 + (n - 110)^2) / 300 for n in steps for e in steps])
    wire(p) = mktempdir() do d
        f = joinpath(d, "plot.json")
        save_json(p, f)
        replace(read(f, String), " " => "")
    end
    bare = wire(data(hill) + path * contour + x(:east) + y(:north) + color(:height))
    @test occursin("\"transforms\":[\"contour\"]", bare)
    @test !occursin("\"contour\":{", bare)
    @test occursin("\"contour\":{\"levels\":8}",
                   wire(data(hill) + path * contour(levels = 8) + x(:east) + y(:north) + color(:height)))
    @test occursin("\"contour\":{\"levels\":8}",
                   wire(data(hill) + path * contour(8) + x(:east) + y(:north) + color(:height)))
    lines = render_svg(data(hill) + path * contour + x(:east) + y(:north) + color(:height))
    bands = render_svg(data(hill) + zone * contour + x(:east) + y(:north) + color(:height))
    cube = render_svg(data(hill) + surface + path * contour * GrammarOfGraphics.floor +
                      x(:east) + y(:north) + z(:height, limits = (0, 200)) + space())
    @test occursin("<polyline", lines) && occursin("<path", bands) && occursin("<path", cube)
    @refuses render_svg(data(hill) + path * contour + x(:east) + y(:north)) "in a flat plot that value is named by `color`"
    @refuses render_svg(data(hill) + line * contour + x(:east) + y(:north) + color(:height)) "a `line` has no reading of `contour`"
    scatter = (a = [0.1, 1.7, 2.3, 3.9], b = [0.4, 2.2, 1.1, 3.3], v = [1.0, 2.0, 3.0, 4.0])
    @refuses render_svg(data(scatter) + path * contour + x(:a) + y(:b) + color(:v)) "a scatter rather than a grid"
    @refuses contour(levels = 0) "needs one positive whole number"
    # The values to trace, named (ruled 2026-12-12). `at` travels as an array even
    # when it holds one value, is written by name, and a bare contour sends none.
    named(at) = data(hill) + path * contour(at = at) + x(:east) + y(:north) + color(:height)
    @test occursin(r"\"contour\":\{\"at\":\[150(\.0)?\]\}", wire(named(150)))
    @test Base.count("<polyline", render_svg(named(150))) == 1
    @test Base.count("<polyline", render_svg(named([150, 170]))) == 2
    @refuses render_svg(data(hill) + path * contour(levels = 3, at = 150) + x(:east) + y(:north) +
                        color(:height)) "takes `levels` or `at`, not both"
    @refuses render_svg(named([150, 150])) "names 150 twice"
    @refuses render_svg(named(300)) "not between the lowest and the highest value of `height`"
    @refuses contour(at = "a") "needs one or more numbers"
    @refuses contour(5, 150) "`at` by name"
    plain = Module()
    Core.eval(plain, :(using GrammarOfGraphics))
    @test Core.eval(plain, :(contour)) === GrammarOfGraphics.contour

    # One color for every line or plateau (ruled 2026-12-10): `color()` still names
    # the value, the setting paints, and no key is drawn. Bands keep refusing it.
    legend_box = "stroke=\"#d2d2da\" stroke-width=\"1\" rx=\"4\""
    inks(svg) = Set(match(r" stroke=\"([^\"]+)\"", l)[1]
                    for l in split(svg, "\n") if occursin("stroke-linecap=\"round\"", l))
    black = render_svg(data(hill) + path * contour + x(:east) + y(:north) + color(:height) +
                       style(color = "black"))
    @test inks(black) == Set(["black"]) && !occursin(legend_box, black)
    @test length(inks(lines)) > 1 && occursin(legend_box, lines)
    over = render_svg(data(hill) + zone * contour + color(:height) +
                      path * contour + color(:height) + style(color = "black") + x(:east) + y(:north))
    @test inks(over) == Set(["black"]) && occursin(legend_box, over)
    terraced = render_svg(data(hill) + surface * contour + style(color = "tan") +
                          x(:east) + y(:north) + z(:height) + space())
    @test occursin("fill=\"tan\"", terraced) && !occursin(legend_box, terraced)
    @refuses render_svg(data(hill) + zone * contour + x(:east) + y(:north) + color(:height) +
                        style(color = "black")) "write `path * contour` with `style(color = \"black\")`"
end

# One scale per legend column (ruled 2026-12-10): layers that color by one number
# column read one range, so the 4 of one table is not the 100 of another, and two
# bindings of the column that state its scale differently are refused.
@testset "layers that color by one number column read one range" begin
    a = (x = [1.0, 2.0], y = [1.0, 2.0], v = [0.0, 4.0])
    b = (x = [3.0, 4.0], y = [3.0, 4.0], v = [0.0, 100.0])
    svg = render_svg(data(a) + point + color(:v) + data(b) + point + color(:v) + x(:x) + y(:y))
    fills = [m[1] for m in eachmatch(r"<circle [^>]*fill=\"(#[0-9a-f]{6})\"", svg)]
    @test length(fills) == 4
    @test fills[2] != fills[4] && fills[1] == fills[3]
    @refuses render_svg(data(a) + point + color(:v, limits = (0, 200)) +
                        data(b) + point + color(:v) + x(:x) + y(:y)) "Give both bindings the same `limits`, or leave it out of both"
end

# A category splits a density's rings (ruled 2026-12-11): written before the marks,
# `color(k)` reaches the bands, and each category's bands take its color, each one
# see-through. Written after `point`, the bands color themselves by their density,
# and each column draws a legend of its own (ruled 2026-12-12).
@testset "a category splits a density's bands, and their own density beside it draws its own legend" begin
    at = [(i - 2) * 0.3 for i in 0:4]
    cells = [(cx + i, 2.0 + j, k) for (k, cx) in (("a", 2.0), ("b", 3.0)) for i in at for j in at]
    two = (x = [c[1] for c in cells], y = [c[2] for c in cells], k = [c[3] for c in cells])
    svg = render_svg(data(two) + x(:x) + y(:y) + color(:k) + point + zone * density(levels = 3))
    bands = [m.match for m in eachmatch(r"<path [^>]*fill-rule=\"evenodd\"[^>]*>", svg)]
    inks = Set(match(r"fill=\"(#[0-9a-f]{6})\"", b)[1] for b in bands)
    @test length(bands) >= 3
    @test all(b -> occursin("fill-opacity=\"0.300\"", b), bands)
    @test length(inks) == 2
    beside = render_svg(data(two) + x(:x) + y(:y) + point + color(:k) + zone * density(levels = 3))
    @test occursin(">K</text>", beside) && occursin(">Level</text>", beside)
end

# The cube's `dodge` names the floor axis it divides a cell along, and a point
# spreads there by `jitter` (ruled 2026-12-12). `along` reaches the wire only when
# set; a bare `dodge` in a cube asks which way; `along` is refused on a flat plot;
# and `point * jitter` draws in the cube. The same block runs in all four bindings.
@testset "the cube's dodge names its axis, and a point spreads there by jitter" begin
    people = (travel_class = ["1st", "1st", "2nd", "2nd", "1st", "1st", "2nd", "2nd"],
              sex = ["Male", "Female", "Male", "Female", "Male", "Female", "Male", "Female"],
              fate = ["No", "No", "No", "No", "Yes", "Yes", "Yes", "Yes"],
              n = [118.0, 4.0, 154.0, 13.0, 57.0, 140.0, 14.0, 80.0])
    along = data(people) + bar * sum * dodge(along = "x") + x(:travel_class) + y(:fate) +
            z(:n) + color(:sex)
    bare = data(people) + bar * sum * dodge + x(:travel_class) + y(:n) + color(:sex)
    spec, _ = GrammarOfGraphics.wire(along)
    @test spec["layers"][1]["dodge"] == Dict(:along => "x")
    spec, _ = GrammarOfGraphics.wire(bare)
    @test !haskey(spec["layers"][1], "dodge")
    @test occursin("<svg", render_svg(along))
    @refuses render_svg(data(people) + bar * sum * dodge + x(:travel_class) + y(:fate) + z(:n) +
                        color(:sex)) "`bar * sum * dodge(along = \"y\")`"
    @refuses render_svg(data(people) + bar * sum * dodge(along = "x") + x(:travel_class) + y(:n) +
                        color(:sex)) "this plot is flat"
    @refuses dodge(along = 1) "`dodge(along = )` is \"x\" or \"y\""
    @test occursin("<circle", render_svg(data(people) + point * jitter + x(:travel_class) +
                                         y(:fate) + z(:n)))
end

# Two plots side by side on one category axis spread it over one slot range, so
# a ridgeline's taller ridges leave each row on its name's line in both; a
# `step * bin` outline keeps both outer edges inside the panel; and the ogive,
# `step * bin * cumulative`, ends at its total (ruled 2026-12-12). The same block
# runs in all four bindings.
@testset "ridgelines side by side share one slot range, a step outline keeps its edges, and an ogive ends at its total" begin
    g = (group = ["a", "a", "a", "b", "b", "b", "c", "c", "c"],
         life = [40.0, 50.0, 55.0, 60.0, 62.0, 70.0, 72.0, 75.0, 80.0])
    rows_of(cell) = sort(unique([parse(Float64, m[1]) for m in
        eachmatch(r"<line [^>]*y1=\"([-0-9.]+)\"[^>]*y2=\"([-0-9.]+)\"", cell) if m[1] == m[2]]))
    paged = render_svg((data(g) + area * density + x(:life) + y(:group)) |
                       (data(g) + area * density(reach = 1.5) + x(:life) + y(:group)))
    cells = split(paged, "<svg x=\"")[2:end]
    @test length(cells) == 2
    @test rows_of(cells[1]) == rows_of(cells[2])
    points_of(svg) = [parse.(Float64, split(p, ",")) for p in
        split(match(r"<polyline points=\"([^\"]*)\"", svg)[1], " ")]
    outline = render_svg(data(g) + step * bin + x(:life))
    clip = match(r"<clipPath[^>]*><rect[^>]*>", outline).match
    px = parse(Float64, match(r" x=\"([-0-9.]+)\"", clip)[1])
    pw = parse(Float64, match(r" width=\"([-0-9.]+)\"", clip)[1])
    xs = [p[1] for p in points_of(outline)]
    @test minimum(xs) > px + 1 && maximum(xs) < px + pw - 1
    ys = [p[2] for p in points_of(render_svg(data(g) + step * bin * cumulative + x(:life)))]
    @test ys[end] == minimum(ys) && ys[1] == maximum(ys)
end

# In the cube a binned bar cuts the floor into square cells, so `tiling = "rect"`
# draws the same plot as no tiling, and `"hex"` is refused as a column this engine
# does not draw, never with the interval reason a flat histogram gets. The same
# block runs in all four bindings.
@testset "a tiling in the cube is answered for the square cells it cuts" begin
    tc = (a = Float64.((1:60) .% 9), b = Float64.((1:60) .% 7))
    @test render_svg(data(tc) + bar * bin + x(:a) + y(:b) + space()) ==
          render_svg(data(tc) + bar * bin(tiling = "rect") + x(:a) + y(:b) + space())
    said = try
        render_svg(data(tc) + bar * bin(tiling = "hex") + x(:a) + y(:b) + space())
        ""
    catch error
        sprint(showerror, error)
    end
    @test occursin("square cells", said)
    @test !occursin("bins one axis", said)
end

# A refusal the 0.6.6 audit found offers a sentence that draws. `bin` over a
# category on an `interval` drew an empty panel; it is refused, and the span
# without `bin` draws. `path * contour * bin` gets the contour's message, not
# `line * bin`. A panel's theme on an arrangement shows the value written. The
# same block runs in all four bindings.
@testset "a refusal the 0.6.6 audit found offers a sentence that draws" begin
    said(f) = try
        f()
        ""
    catch error
        sprint(showerror, error)
    end
    ta = (g = repeat(["a", "b", "c"], 4), v = collect(1:12) .* 1.5)
    @test occursin("so drop `bin`",
                   said(() -> render_svg(data(ta) + interval * bin * GrammarOfGraphics.range + x(:g) + y(:v))))
    @test render_svg(data(ta) + interval * GrammarOfGraphics.range + x(:g) + y(:v)) isa String
    grid = (e = Float64[i for j in 1:5 for i in 1:5], n = Float64[j for j in 1:5 for i in 1:5])
    grid = merge(grid, (h = grid.e .* grid.n,))
    m = said(() -> render_svg(data(grid) + path * contour * bin + x(:e) + y(:n) + color(:h)))
    @test occursin("describe the cells twice", m)
    @test !occursin("line * bin", m)
    p = data(ta) + point + x(:v) + y(:v)
    @test occursin("(plot + theme(sketch = true)) | other_plot", said(() -> (p | p) + theme(sketch = true)))
end

# A bare `dodge` in the cube whose strips would hold two rows of a group offers the
# summed way, which draws. Beside `contour`, a statistic is not sent to `line`. A
# number reaches the engine as written: 0.1 + 0.2 and 0.3 are two values. The
# sketch's refusal says "true or false" in words. A bare mark called is offered a
# sentence that draws, and `floor` called on a number names `Base.floor`. The same
# block runs in all four bindings.
@testset "what the 0.6.6 test round found offers a sentence that draws" begin
    said(f) = try
        f()
        ""
    catch error
        sprint(showerror, error)
    end
    rows = [(c, v, s, k) for c in ("First", "Second") for v in ("yes", "no")
            for s in ("female", "male") for k in (1, 2)]
    tt = (class = [r[1] for r in rows], survived = [r[2] for r in rows],
          sex = [r[3] for r in rows], n = [r[4] * 10.0 for r in rows])
    @test occursin("bar * sum * dodge(along = \"x\")",
                   said(() -> render_svg(data(tt) + bar * dodge + x(:class) + y(:survived) +
                                         z(:n) + color(:sex))))
    @test render_svg(data(tt) + bar * GrammarOfGraphics.sum * dodge(along = "x") + x(:class) +
                     y(:survived) + z(:n) + color(:sex)) isa String
    grid = (e = Float64[i for j in 1:5 for i in 1:5], n = Float64[j for j in 1:5 for i in 1:5])
    grid = merge(grid, (h = grid.e .* grid.n,))
    m = said(() -> render_svg(data(grid) + path * contour * proportion + x(:e) + y(:n) + color(:h)))
    @test occursin("Draw the contour alone", m)
    @test !occursin("line * proportion", m)
    exact = (a = [0.1 + 0.2, 0.3], b = [1.0, 2.0])
    mktempdir() do d
        f = joinpath(d, "plot.json")
        save_json(data(exact) + point + x(:a) + y(:b), f)
        @test occursin("\"a\":[0.30000000000000004,0.3]", read(f, String))
    end
    @test occursin("is true or false — true draws", said(() -> theme(sketch = "yes")))
    @test occursin("`point + x(<column>) + y(<column>)`", said(() -> point(1)))
    # Every mark that takes no parameters (all but `box`), called with parentheses,
    # offers a sentence that draws: each placeholder becomes a column of a table
    # that fits it, and the sentence is drawn.
    general = (a = [1.0, 1.0, 2.0, 2.0, 3.0, 3.0], b = [2.0, 1.0, 4.0, 3.0, 6.0, 5.0],
               g = ["p", "p", "q", "q", "r", "r"], n = ["u", "v", "w", "x", "y", "z"])
    surf = (e = Float64[i for j in 1:5 for i in 1:5], f = Float64[j for j in 1:5 for i in 1:5])
    surf = merge(surf, (h = surf.e .* surf.f,))
    links = (f = ["p", "q", "r"], t = ["q", "r", "p"])
    for m in ["point", "line", "area", "bar", "step", "interval", "ribbon",
              "text", "path", "rule", "zone", "surface", "edge"]
        mark = getfield(GrammarOfGraphics, Symbol(m))
        offer = match(r"`([^`]*)`\.$", said(() -> mark(1))).captures[1]
        tbl, cols = m == "surface" ? (surf, ["e", "f", "h"]) : (general, ["a", "b", "n"])
        k = Ref(0)
        s = replace(offer, "<column>" => _ -> ":" * cols[k[] += 1])
        s = replace(s, "<category>" => ":g", "<from>" => ":f", "<to>" => ":t")
        t = m == "edge" ? links : tbl
        put(e) = e === :__t__ ? t : e isa Expr ? Expr(e.head, Base.map(put, e.args)...) : e
        sentence = put(Meta.parse("data(__t__) + " * s))
        @test render_svg(Core.eval(GrammarOfGraphics, sentence)) isa AbstractString
    end
    @test occursin("`Base.floor(...)`", said(() -> GrammarOfGraphics.floor(2.5)))
    # Julia's own `range(1, 3; length = 3)`, `range(1, 10, 3)` and `map(f, xs)` met
    # Julia's `MethodError` or a message about gog's argument; each names Julia's
    # now, and `dodge(1)` offers a sentence, as the other three do (ruled 2026-12-14).
    for call in (() -> GrammarOfGraphics.range(1, 3; length = 3),
                 () -> GrammarOfGraphics.range(1, 10, 3))
        @test occursin("`Base.range`", said(call))
    end
    @test occursin("`range(low = 0.25, high = 0.75)`", said(() -> GrammarOfGraphics.range(lo = 0.2)))
    @test occursin("`Base.map(...)`", said(() -> GrammarOfGraphics.map(sqrt, [4.0])))
    @test GrammarOfGraphics.map("angle") isa GrammarOfGraphics.Atom
    @test occursin("`bar * sum * dodge(along = \"x\")`", said(() -> GrammarOfGraphics.dodge(1)))
end

# A label with no color of its own is dark, or white where white is easier to read on
# the shape under it (ruled 2026-12-22). A color that is written stays, and a halo is
# the ground of its own letters. The same block runs in all four bindings.
@testset "a label is dark or white, whichever reads on the shape under it" begin
    cells = data((g = ["a", "b"], h = ["k", "k"], v = [1, 9], n = ["low", "high"])) + zone +
            x(:g) + y(:h) + color(:v) + palette(["white", "navy"]) + text + label(:n)
    inks(p) = (svg = render_svg(p);
               [match(Regex("<text[^>]*fill=\"([^\"]+)\"[^>]*>$(n)<"), svg)[1] for n in ("low", "high")])
    @test inks(cells) == ["#28283a", "#ffffff"]
    @test inks(cells + style(color = "gold")) == ["gold", "gold"]
    @test inks(cells + style(border_color = "white")) == ["#28283a", "#28283a"]
end

# Two plots that read one column on one scale share its range, whichever way each runs
# it and whichever ticks it draws (ruled 2026-12-22). So bars of equal length show equal
# amounts in two plots back to back. The same block runs in all four bindings.
@testset "two plots that run one column in opposite directions share its scale" begin
    left = data((age = ["a", "b"], people = [10, 40])) + bar + y(:age) + style(color = "tomato")
    right = data((age = ["a", "b"], people = [20, 80])) + bar + y(:age) + x(:people) + style(color = "navy")
    longest(svg, fill) = maximum(parse(Float64, match(r" width=\"([0-9.]+)\"", m.match)[1])
                                 for m in eachmatch(Regex("<rect[^>]*fill=\"$(fill)\"[^>]*>"), svg))
    for bound in (x(:people, reverse = true), x(:people, ticks = [0, 50]), x(:people, tick_count = 3))
        svg = render_svg((left + bound) | right)
        # The two panels may differ by a pixel or two, for the ticks' own margins.
        @test abs(longest(svg, "navy") / longest(svg, "tomato") - 2) < 0.05
    end
end

# A mosaic's gap is the space between its cells (ruled 2026-12-22): 0 makes them touch,
# and a nested partition refuses it. The same block runs in all four bindings.
@testset "a gap sets the space between a mosaic's cells" begin
    counts = data((g = ["a", "a", "b", "b"], h = ["k", "m", "k", "m"], n = [3, 1, 2, 2]))
    function between(; how...)
        svg = render_svg(counts + zone * partition(:g, :h, cross = true) + x(:n) +
                         style(; color = "tomato", how...))
        cells = [m.match for m in eachmatch(r"<rect[^>]*fill=\"tomato\"[^>]*>", svg)]
        at(c, name) = parse(Float64, match(Regex(" $(name)=\"([0-9.]+)\""), c)[1])
        left = [at(c, "x") for c in cells]
        right = [at(c, "x") + at(c, "width") for c in cells]
        round((maximum(left) - minimum(right)) / (maximum(right) - minimum(left)), digits = 3)
    end
    @test [between(), between(gap = 0), between(gap = 0.1)] == [0.02, 0, 0.1]
    @test_throws "this `partition` is nested" render_svg(
        counts + zone * partition(:g, :h) + x(:n) + style(gap = 0.1))
end

# A line breaks at a value the limits leave out (ruled 2026-12-22), as at a missing one,
# and a fitted curve is drawn up to the limit. The same block runs in all four bindings.
@testset "a line breaks at a value the limits leave out, and a fitted curve is cut there" begin
    function strokes(v, mark)
        path, io = mktemp()
        svg = redirect_stderr(io) do
            render_svg(data((day = 1:7, v = v)) + mark + x(:day) + y(:v, limits = (0, 50)))
        end
        close(io)
        length(collect(eachmatch(r"<polyline", svg))), read(path, String)
    end
    past = [10, 20, 30, 90, 30, 20, 10]
    n, said = strokes(past, line)
    @test n == 2 && occursin("excludes 1 of 7 rows", said)
    n, said = strokes(past, line * mean)
    @test n == 2 && occursin("leaves out 1 of 7 computed values", said)
    @test strokes(past, line * smooth)[1] == 1
    n, said = strokes([10, 20, 90, 30, 90, 20, 10], line)
    @test n == 2 && occursin("1 value here has no neighbor", said)
end

# `theme(ratio = "units")` draws one unit on x as long as one unit on y, so 20 units
# up are twice 10 units across, whatever shape the image is. The same block runs in
# all four bindings.
@testset "equal units draw one unit as long on both axes" begin
    t = (u = [0, 10, 0], v = [0, 0, 20], k = ["a", "b", "c"])
    svg = render_svg(data(t) + point + x(:u) + y(:v) + theme(ratio = "units"))
    at = [parse.(Float64, (m[1], m[2])) for m in eachmatch(r"<circle cx=\"([^\"]*)\" cy=\"([^\"]*)\"", svg)]
    across, up = at[2][1] - at[1][1], at[1][2] - at[3][2]
    @test across > 20 && abs(up / across - 2) < 0.01
    @refuses render_svg(data(t) + point + x(:k) + y(:v) + theme(ratio = "units")) "holds categories, which have no unit"
    @refuses theme(ratio = "equal") "or `\"units\"`"
end

# A name at the edge of a map is drawn whole, a label the panel's edge cuts is named in a
# message, and a zone the map cannot draw is refused once (ruled 2026-12-22). The same
# block runs in all four bindings.
@testset "a map makes room for its names, and a label the edge cuts is named" begin
    cities = data((lon = [126.98, 129.08, 126.85, 128.59], lat = [37.57, 35.18, 35.16, 38.2],
                   place = ["Seoul", "Busan Metropolitan City", "Gwangju", "Sokcho"]))
    named(; how...) = cities + point + x(:lon; how...) + y(:lat) + text + label(:place) +
                      style(nudge = "right")
    function told(p)
        path, io = mktemp()
        redirect_stderr(() -> render_svg(p), io)
        close(io)
        read(path, String)
    end
    @test told(named() + map()) == ""
    for p in (named(), named(limits = (nothing, 129.1)) + map())
        @test occursin("the label \"Busan Metropolitan City\" runs past the edge of its panel", told(p))
    end
    @test told(named(limits = (nothing, 130))) == ""
    refused = try
        render_svg(cities + zone * count + x(:lon) + y(:lat) + map())
        ""
    catch e
        sprint(showerror, e)
    end
    fatal = [l for l in split(refused, '\n') if occursin("gog: ", l) && !occursin("nothing was rendered", l)]
    @test length(fatal) == 1 && occursin("`count` cuts none", fatal[1])
end

# A map of part of the earth is centered on it, `limits` cut a region at the edge and
# keep its shape, and `free` on a map is refused (ruled 2026-12-23). The same block runs
# in all four bindings.
@testset "a map is centered on its part of the earth, and `limits` cut a region at the edge" begin
    asia = data((lon = [80.0, 100.0, 100.0, 120.0], lat = [40.0, 30.0, 45.0, 40.0]))
    at = [parse(Float64, m[1]) for m in eachmatch(r"<circle cx=\"([0-9.]+)",
          render_svg(asia + point + x(:lon) + y(:lat) + map()))]
    @test length(at) == 4 && abs(at[2] - at[3]) < 0.02 && abs(at[1] + at[4] - 2at[2]) < 0.02
    lands = data((lon = [0.0, 10, 10, 0, 0, 10, 60, 60, 10, 10, 70, 80, 80, 70],
                  lat = [40.0, 40, 50, 50, 40, 40, 40, 50, 50, 40, 40, 40, 50, 40],
                  land = [fill("near", 5); fill("wide", 5); fill("far", 4)]))
    file, io = mktemp()
    svg = redirect_stderr(io) do
        render_svg(lands + zone + x(:lon, limits = [-5, 20]) + y(:lat, limits = [38, 52]) +
                   group(:land) + color(:land) + map())
    end
    close(io)
    @test occursin("leaves 1 of 3 regions of `land` outside the map", read(file, String))
    @test length(collect(eachmatch(r"fill-rule=\"evenodd\"", svg))) == 2 && !occursin(">far<", svg)
    refused = try
        render_svg(lands + point + x(:lon, free = true) + y(:lat) + map() | facet(:land))
        ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("does not draw it on a `map()`", refused)
end

# A world map is the whole earth inside its own edge, labeled with directions and with
# no axis names; countries under other marks are land; a region with no value is gray
# and said; `text` names each region once (ruled 2026-12-23). The same block runs in all
# four bindings.
@testset "a world map is the whole earth, its land and its missing values are gray, and `text` names each region once" begin
    function told(p)
        file, io = mktemp()
        svg = redirect_stderr(() -> render_svg(p), io)
        close(io)
        svg, read(file, String)
    end
    has(svg, word) = length(collect(eachmatch(Regex("\\Q" * word * "\\E"), svg)))
    lands = data((lon = [-100.0, -40, -40, -100, -100, 10, 90, 90, 10, 10, 100, 104, 104, 100, 100],
                  lat = [0.0, 0, 40, 40, 0, 0, 0, 40, 40, 0, 0, 0, 4, 4, 0],
                  land = [fill("West", 5); fill("East", 5); fill("A long name", 5)],
                  life = [fill(70.0, 5); fill(missing, 5); fill(80.0, 5)]))
    towns = data((lon = [-60.0, 50], lat = [10.0, 20], town = ["Aton", "Beton"]))
    shapes = lands + zone + x(:lon) + y(:lat) + group(:land)
    world, _ = told(shapes + towns + point + x(:lon) + y(:lat) + map())
    @test all(w -> has(world, w) > 0, [">60\u00b0N<", ">120\u00b0W<", ">0\u00b0<"]) && has(world, ">Lon<") == 0
    @test has(world, "fill=\"#cdd0d8\"") == 3 && has(world, "height=\"600\"") == 0
    @test has(told(shapes + map() + x_label("Longitude"))[1], ">Longitude<") == 1
    # Countries drawn alone keep the default color.
    @test has(told(shapes + map())[1], "fill=\"#cdd0d8\"") == 0
    filled, said = told(shapes + color(:life) + map())
    @test has(filled, ">no data<") == 1 && has(filled, "fill=\"#cdd0d8\"") > 0 && said == ""
    names = lands + group(:land) + x(:lon) + y(:lat) + zone + text + label(:land)
    named, _ = told(names + map())
    @test [has(named, w) for w in (">West<", ">East<", ">A long name<")] == [1, 1, 1]
    crowded, said = told(names + style(size = 60) + map())
    @test has(crowded, ">A long name<") == 0 && occursin("1 of 3 regions have no label", said)
    refused = try
        render_svg(towns + text + x(:lon) + y(:lat) + group(:town) + label(:town) + map())
        ""
    catch e
        sprint(showerror, e)
    end
    @test occursin("not the outline of one", refused)
    # Limits that cover the whole earth put their middle in the middle of the map, and
    # longitude is counted in them: -60 is 300.
    pacific = [told(lands + zone + x(:lon, limits = (-30, 330)) + y(:lat) + group(:land) +
                    data((lon = [west, 50.0], lat = [10.0, 20])) + point + x(:lon) + y(:lat) + map())
               for west in (-60.0, 300.0)]
    @test has(pacific[1][1], ">150\u00b0E<") == 1 && has(pacific[1][1], ">90\u00b0W<") == 1
    @test has(pacific[1][1], "<circle") == 2 && pacific[1][2] == ""
    @test pacific[1][1] == pacific[2][1]
    # A map's height follows its shape, so it has decimals, and its block still shrinks
    # to its column.
    @test occursin(r"<svg[^>]* height=\"\d+\.\d+\" style=\"max-width:100%;height:auto;\"",
                   svg_block(pacific[1][1]))
end
