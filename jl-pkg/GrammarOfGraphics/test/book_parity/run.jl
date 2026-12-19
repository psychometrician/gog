# Run the manual's sentences through the Julia binding and compare with R.
#
#     julia --project=jl-pkg/GrammarOfGraphics jl-pkg/GrammarOfGraphics/test/book_parity/run.jl
#
# The counterpart of `run.py` and `run.mjs`, held to the same bar. The book is 49
# chapters of R that the engine draws live, so it is the best corpus of real gog
# sentences in existence; `extract.R` records each one with the SVG R got for it,
# and this runs the same sentence in Julia and asks whether the two bindings said
# the same thing.
#
# Three outcomes count as agreement, and they are reported apart because they mean
# different things:
#
#   * the same plot        byte-identical SVG — the engine saw the same spec
#   * the same refusal     word-identical diagnostic — an engine refusal, which
#                          must not depend on who asked
#   * the same refusal,
#     said in Julia        a *binding* refusal, whose message teaches the
#                          caller's own syntax; the two texts differ on purpose

using JSON
using SHA
using Dates
using CategoricalArrays
using GrammarOfGraphics
using GrammarOfGraphics: bin, count, sum, min, max, range, size, step, stack, map, floor

const HERE = @__DIR__
const ROOT = abspath(joinpath(HERE, "..", "..", "..", ".."))
# The corpus is R's recording and language-neutral. It lives beside the Python
# harness because that is where `extract.R` was built; with a third consumer it
# should move somewhere neutral, which is an open thread rather than something
# this file does silently.
const CORPUS = joinpath(ROOT, "py-pkg", "gog", "tests", "book_parity", "corpus")
const STAMP = joinpath(ROOT, "py-pkg", "gog", "tests", "book_parity", "corpus_stamp.py")
const TRANSLATOR = joinpath(HERE, "translate.R")
const TRANSLATIONS = joinpath(HERE, "translations.json")

# jsonlite writes a scalar as a one-element array unless told otherwise.
scalar(v) = v isa AbstractVector ? v[1] : v

# ---------------------------------------------------------------------------
# A table in Julia, from the wire form R sent for it
# ---------------------------------------------------------------------------

function rebuild(wire)
    table = Dict{String,Any}()
    dates = get(wire, "dates", Dict())
    for (name, values) in get(wire, "floats", Dict())
        unit = haskey(dates, name) ? scalar(dates[name]) : nothing
        if unit == "day"
            # Julia is the only binding besides R with both types, so the corpus's
            # unit maps onto a Julia type rather than onto a convention.
            table[name] = Any[v === nothing ? missing : Date(unix2datetime(Float64(v)))
                              for v in values]
        elseif unit == "second"
            table[name] = Any[v === nothing ? missing : unix2datetime(Float64(v))
                              for v in values]
        else
            table[name] = Any[v === nothing ? missing : Float64(v) for v in values]
        end
    end
    for (name, values) in get(wire, "strings", Dict())
        plain = Any[v === nothing ? missing : String(v) for v in values]
        levels = get(get(wire, "levels", Dict()), name, nothing)
        # A declared order is Julia's own `CategoricalArray`; gog has no
        # `ordered()` in Julia (spec §9, 2026-10-20).
        table[name] = levels === nothing ? plain :
                      CategoricalArray(Union{Missing,String}[v for v in plain];
                                       levels = String[String(l) for l in levels])
    end
    # A logical column crossed as R's "TRUE" and "FALSE", and `extract.R` names
    # it. Julia's own `true` and `false` are what `gog_table()` gives for it, in
    # the same vector type.
    for name in get(wire, "logicals", [])
        flags = [v === nothing ? missing : v == "TRUE" for v in wire["strings"][name]]
        table[name] = any(ismissing, flags) ? Union{Missing,Bool}[f for f in flags] :
                                              Bool[f for f in flags]
    end
    table
end

# ---------------------------------------------------------------------------
# The book's shared tables, as the engine reads them from this binding
#
# The pictures cannot see a number one step off: in 0.6.6 R wrote 15 digits,
# the engine read 16- and 17-digit numbers inexactly, and R on Apple silicon read
# the book's CSVs one step off, and no picture moved for any of them. So each
# table is rebuilt as the sentences get it, sent with every column named on a
# `card`, and read back as the engine returns it (`save_json()`, which asks
# `gog-cli --prune`). A number must be the double its CSV text names; a text, the
# text; a truth value, the same truth in the binding's spelling; a date, the
# moment R recorded. That covers R's reading of the CSV, the recording, this
# binding's writer and the engine's reader and writer.
# ---------------------------------------------------------------------------

# RFC 4180: a quoted field may hold commas, quotes (doubled) and line breaks.
function csv_rows(text::AbstractString)
    rows = Vector{Vector{String}}()
    row = String[]
    field = IOBuffer()
    quoted = false
    chars = collect(text)
    i = 1
    while i <= length(chars)
        c = chars[i]
        if quoted
            if c == '"' && i < length(chars) && chars[i + 1] == '"'
                write(field, '"'); i += 1
            elseif c == '"'
                quoted = false
            else
                write(field, c)
            end
        elseif c == '"'
            quoted = true
        elseif c == ','
            push!(row, String(take!(field)))
        elseif c == '\n' || c == '\r'
            c == '\r' && i < length(chars) && chars[i + 1] == '\n' && (i += 1)
            push!(row, String(take!(field))); push!(rows, row); row = String[]
        else
            write(field, c)
        end
        i += 1
    end
    rest = String(take!(field))
    (!isempty(rest) || !isempty(row)) && (push!(row, rest); push!(rows, row))
    rows
end

same_double(a, b) = reinterpret(UInt64, Float64(a)) == reinterpret(UInt64, Float64(b))

function tables_as_sent(wire_tables, wires)
    data_dir = joinpath(ROOT, "book", "data")
    tables = 0
    values = 0
    differ = Any[]
    scratch = mktempdir()
    try
        for (key, index) in wire_tables
            startswith(key, "/") || continue
            name = key[2:end]
            wire = wires[scalar(index)]
            table = rebuild(wire)
            file = joinpath(scratch, name * ".json")
            save_json(data(table) + point + card(Symbol.(collect(keys(table)))...), file)
            sent = first(values_of(JSON.parsefile(file)["data"]))
            header, rows... = csv_rows(read(joinpath(data_dir, name * ".csv"), String))
            floats = get(sent, "floats", Dict()); strings = get(sent, "strings", Dict())
            dates = get(sent, "dates", Dict()); logicals = Set(get(wire, "logicals", []))
            tables += 1
            for (j, column) in enumerate(header)
                text = [row[j] for row in rows]
                pairs = if haskey(floats, column) && haskey(dates, column)
                    [(got, want, got === nothing ? want === nothing :
                                 want !== nothing && same_double(got, want))
                     for (got, want) in zip(floats[column], wire["floats"][column])]
                elseif haskey(floats, column)
                    [(got, want, isempty(want) ? got === nothing :
                                 got !== nothing && tryparse(Float64, want) !== nothing &&
                                 same_double(got, parse(Float64, want)))
                     for (got, want) in zip(floats[column], text)]
                elseif haskey(strings, column)
                    fold = column in logicals ? lowercase : identity
                    [(got, want, fold(got === nothing ? "" : got) == fold(want))
                     for (got, want) in zip(strings[column], text)]
                else
                    push!(differ, (name, column, "not sent", ""))
                    continue
                end
                length(pairs) == length(text) ||
                    push!(differ, (name, column, "$(length(pairs)) values sent", "$(length(text)) rows"))
                values += length(pairs)
                for (got, want, same) in pairs
                    same || push!(differ, (name, column, got, want))
                end
            end
        end
    finally
        rm(scratch; recursive = true, force = true)
    end
    tables, values, differ
end
values_of(d::AbstractDict) = collect(Base.values(d))
commas(n::Integer) = replace(string(n), r"(?<=\d)(?=(\d{3})+$)" => ",")

# ---------------------------------------------------------------------------
# Evaluating one translated sentence
#
# A fresh module per sentence, so a chapter that redefines a table name between
# two sentences leaves no residue in the next one — which the manual does,
# deliberately.
# ---------------------------------------------------------------------------

function evaluate(source::AbstractString, tables::Dict{String,Any})
    sandbox = Module(:Sentence)
    Core.eval(sandbox, :(using GrammarOfGraphics))
    Core.eval(sandbox, :(using CategoricalArrays))
    # A date in a sentence (`ticks`, `limits`) is written `Date(2024, 3, 1)`.
    Core.eval(sandbox, :(using Dates: Date, DateTime))
    # The ten kernel words Base also exports, and `bin`. Without this the sentence
    # would die on an ambiguity that is Julia's, not the grammar's.
    Core.eval(sandbox, :(using GrammarOfGraphics: bin, count, sum, min, max,
                                                  range, size, step, stack, map, floor))
    for (name, table) in tables
        Core.eval(sandbox, Expr(:(=), Symbol(name), table))
    end
    Core.eval(sandbox, Meta.parse(source))
end

function outcome_of(source::AbstractString, tables::Dict{String,Any})
    plot = try
        evaluate(source, tables)
    catch error
        error isa GogError && return (:refused, "REFUSED\n" * error.msg)
        error isa UndefVarError && return (:missing, sprint(showerror, error))
        # A LoadError wrapping one of the above — `Core.eval` of a parsed
        # expression can arrive either way depending on where it threw.
        if error isa LoadError
            error.error isa GogError && return (:refused, "REFUSED\n" * error.error.msg)
            error.error isa UndefVarError &&
                return (:missing, sprint(showerror, error.error))
        end
        return (:crash, sprint(showerror, error))
    end
    try
        # Hashed exactly as rendered — see `extract.R`, which records R's side
        # the same way. The `rstrip` that used to be here existed only because R
        # returned one byte less than this does.
        svg = render_svg(plot)
        (:drew, "SVG " * bytes2hex(sha256(svg)))
    catch error
        error isa GogError && return (:refused, "REFUSED\n" * error.msg)
        (:crash, sprint(showerror, error))
    end
end

# ---------------------------------------------------------------------------

function main()
    cli = try
        find_gog_cli()
    catch
        ""
    end

    # **Is the corpus still about this book and this engine?** Asked before any
    # comparison, because a stale corpus does not fail here — it *narrows*. This
    # loop iterates the corpus, so a sentence the manual gained since the last
    # recording is not a disagreement, it is absent, and the run reports a clean
    # pass over a book that no longer exists. One implementation of that question
    # lives in `corpus_stamp.py`; re-deriving its hashes here would be the drift
    # it exists to catch.
    stamp = IOBuffer()
    ok = success(pipeline(`python3 $STAMP check $ROOT $cli`; stdout = stamp,
                          stderr = devnull))
    if !ok
        println("The corpus is not current, so this run would not mean what it says:\n")
        for complaint in split(strip(String(take!(stamp))), "\n")
            println("  * ", complaint, "\n")
        end
        return 1
    end

    # One R process for the whole corpus. The emitter is R because R's parser is
    # what supplies the tree; for Julia it only has to re-emit it.
    driver = "source(\"$TRANSLATOR\"); " *
             "r <- write_julia_translations(\"$CORPUS\", \"$TRANSLATIONS\"); " *
             "cat(paste(r\$gaps, collapse = \"\\n\"))"
    gaps_buffer = IOBuffer()
    if !success(pipeline(`Rscript -e $driver`; stdout = gaps_buffer, stderr = devnull))
        println("The translator failed, so there is nothing to compare.")
        return 1
    end
    gaps = strip(String(take!(gaps_buffer)))

    sentences = JSON.parsefile(joinpath(CORPUS, "sentences.json"))
    wire_tables = JSON.parsefile(joinpath(CORPUS, "tables.json"))
    wires = JSON.parsefile(joinpath(CORPUS, "pool.json"))
    pool = [rebuild(w) for w in wires]
    checked_tables, checked_values, numbers_differ = tables_as_sent(wire_tables, wires)
    translations = Dict{String,Any}()
    for t in JSON.parsefile(TRANSLATIONS)
        translations[scalar(t["id"])] = t
    end

    # `chapter/name` first, then the shared `/name` — the same nearest-wins order
    # the chapters themselves resolve in.
    by_chapter = Dict{String,Dict{String,Any}}()
    for (key, index) in wire_tables
        cut = findlast('/', key)
        chapter = cut === nothing ? "" : key[1:cut-1]
        name = cut === nothing ? key : key[cut+1:end]
        get!(by_chapter, chapter, Dict{String,Any}())[name] = pool[scalar(index)]
    end

    tally = Dict{String,Int}()
    bump(name) = tally[name] = get(tally, name, 0) + 1
    failures = Tuple{String,String,String,String}[]
    binding_refusals = Tuple{String,String,String}[]
    language_specific = Tuple{String,String,String}[]
    untranslated = Tuple{String,String}[]

    for sentence in sentences
        id = scalar(sentence["id"])
        translation = get(translations, id, nothing)

        if translation !== nothing && get(translation, "blocked", nothing) !== nothing
            bump("language-specific (not translated)")
            push!(language_specific, (id, scalar(translation["blocked"]),
                                      first(split(sentence["source"], "\n"))))
            continue
        end
        if translation === nothing || get(translation, "julia", nothing) === nothing
            bump("THE SURFACE COULD NOT EXPRESS")
            push!(untranslated, (id, first(split(sentence["source"], "\n"))))
            continue
        end

        tables = Dict{String,Any}()
        merge!(tables, get(by_chapter, "", Dict{String,Any}()))
        merge!(tables, get(by_chapter, scalar(sentence["chapter"]), Dict{String,Any}()))
        # An empty R list is `[]` in JSON, not `{}` — the sentence refused before
        # a spec existed, so it has no tables of its own.
        own = get(sentence, "tables", nothing)
        if own isa AbstractDict
            for (name, index) in own
                tables[name] = pool[scalar(index)]
            end
        end

        # Drawn with the refusals turned into warnings, as the book draws it
        # (see `extract.R`).
        lenient = scalar(get(sentence, "strict", "")) == "0"
        kind, text = withenv("GOG_STRICT" => (lenient ? "0" : nothing)) do
            outcome_of(scalar(translation["julia"]), tables)
        end
        source = scalar(translation["julia"])

        if kind === :missing
            bump("table or name missing from the corpus")
            push!(failures, (id, "UndefVarError", text, source))
            continue
        elseif kind === :crash
            bump("CRASHED")
            push!(failures, (id, "crash", text, source))
            continue
        end

        # A sentence that draws a logical column is compared with R's picture of
        # it spelled as Julia spells the column, `true` and `false` (see
        # `extract.R`); every other sentence with R's own.
        spelled = get(sentence, "spelled", nothing)
        expected = scalar(spelled isa AbstractDict ? spelled["true"] : sentence["outcome"])
        if text == expected
            bump(kind === :refused ? "identical refusal" : "identical plot")
        elseif kind === :refused && startswith(expected, "REFUSED")
            bump("refused in both, worded per binding")
            push!(binding_refusals, (id, expected[9:end], text[9:end]))
        else
            bump("DISAGREED")
            how = kind === :refused ? "R drew, Julia refused" :
                  startswith(expected, "REFUSED") ? "R refused, Julia drew" :
                  "both drew, different SVG"
            detail = kind === :refused ? text[9:end] :
                     startswith(expected, "REFUSED") ? expected[9:end] :
                     "R $expected vs Julia $text"
            push!(failures, (id, how, detail, source))
        end
    end

    println("$checked_tables shared tables, $(commas(checked_values)) values sent to the " *
            "engine; $(length(numbers_differ)) differ from the CSV")
    for (name, column, got, want) in numbers_differ[1:Base.min(12, end)]
        println("  $name.$column: sent $(repr(got)), the CSV has $(repr(want))")
    end
    println()
    println("$(length(sentences)) sentences from the manual\n")
    for (name, n) in sort(collect(tally), by = last, rev = true)
        println("  ", lpad(n, 4), "  ", name)
    end

    if !isempty(gaps)
        println("\nconstructs the emitter does not handle:")
        for gap in split(gaps, "\n")
            println("  * ", gap)
        end
    end

    if !isempty(binding_refusals)
        println("\n$(length(binding_refusals)) refusals worded per binding (expected — a " *
                "message teaches the caller's own syntax):")
        for (id, r, jl) in binding_refusals[1:Base.min(6, end)]
            println("  $id\n      R : ", first(split(r, "\n"))[1:Base.min(104, end)])
            println("      jl: ", first(split(jl, "\n"))[1:Base.min(104, end)])
        end
    end

    if !isempty(language_specific)
        println("\n$(length(language_specific)) sentences that do not carry over:")
        for (id, why, source) in language_specific
            println("  ", rpad(id, 24), source[1:Base.min(64, end)], "\n      ", why)
        end
    end

    if !isempty(untranslated)
        println("\n$(length(untranslated)) the surface could not express:")
        for (id, source) in untranslated
            println("  ", rpad(id, 24), source[1:Base.min(78, end)])
        end
    end

    if !isempty(failures)
        println("\n$(length(failures)) to look at:")
        for (id, kind, detail, source) in failures[1:Base.min(25, end)]
            println("  ", rpad(id, 24), kind, "\n      ", detail[1:Base.min(200, end)])
            println("      ", first(split(source, "\n"))[1:Base.min(110, end)])
        end
    end

    (get(tally, "DISAGREED", 0) + get(tally, "CRASHED", 0) +
     get(tally, "THE SURFACE COULD NOT EXPRESS", 0) + length(numbers_differ)) > 0 ? 1 : 0
end

exit(main())
