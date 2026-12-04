# tables.jl — the book's example tables, fetched by name.
#
# Not a word of the grammar, and deliberately so. This is the same category as
# `render_svg`: something the binding needs and the vocabulary does not.
#
# It exists because every example in the manual begins with a table, and a
# reader who wants to run one should not have to write a CSV reader first. The
# tables are not shipped with the package; they are fetched from the book's own
# site, so one copy serves all four languages and nothing goes stale inside a
# registered version.
#
# `Downloads` and `DelimitedFiles` are both standard library, so this adds no
# dependency — the same discipline `json.jl` keeps for the wire format.
#
# The name carries the package's, and that is the whole of why it is no longer
# `book_table()`. This package and `god` are built to be loaded together, so
# `gog_table()` and `god_table()` stand side by side at a prompt and read as one
# idea in two spellings. They still differ by the one letter that separates the
# two projects everywhere else, so neither masks the other.
#
# The old name is gone rather than deprecated. An alias would have been the
# careful move on a package with a readership, and this one does not have one
# yet: the window where a rename costs nobody anything is open now and closes
# for good. Two spellings of one function is a debt Law 3 would have carried
# until someone finally removed it, so it was not taken on.

using Downloads, DelimitedFiles

const BOOK_DATA_URL = "https://psychometrician.github.io/gog-book/data/"
const BOOK_DATA_CHAPTER = "https://psychometrician.github.io/gog-book/book-data.html"

"""
    _table_names()

The names of the tables, read from the site rather than carried.

A list shipped inside the registered version would be fixed at the version it
shipped with, so the day a table is added an installed copy would deny a table
that exists. That is the worst kind of refusal: confident and wrong. The site
publishes the list beside the tables themselves, generated from the directory,
so the answer is always the one the site can actually serve.

Read only when a name has already failed, so the cost falls on the error path
and never on a plot. Returns nothing rather than failing, because a diagnostic
that can itself fail is not a diagnostic. It reads into a buffer rather than a
temporary file, so unlike `gog_table` it leaves nothing behind to remove.
"""
function _table_names()
    body = try
        io = IOBuffer()
        Downloads.download(BOOK_DATA_URL * "tables.txt", io)
        String(take!(io))
    catch
        return String[]
    end
    filter(!isempty, strip.(split(body, '\n')))
end

"""
    _edit_distance(a, b)

Levenshtein distance, two-row variant — the engine's, in Julia.

`Base.min` is spelled out. This package exports `min` as a transform, so inside
the module the bare name is gog's atom and not the arithmetic: the same collision
`max`, `sum` and `map` carry, and here it is a plain function call that resolves
to the wrong function rather than a syntax error.
"""
function _edit_distance(a, b)
    a, b = collect(a), collect(b)
    previous = collect(0:length(b))
    current = zeros(Int, length(b) + 1)
    for i in 1:length(a)
        current[1] = i
        for j in 1:length(b)
            substitute = a[i] == b[j] ? 0 : 1
            current[j + 1] = Base.min(previous[j + 1] + 1, current[j] + 1,
                                      previous[j] + substitute)
        end
        previous, current = current, previous
    end
    previous[end]
end

"""
    _nearest_table(name, known)

The closest name, or `nothing`.

The rule is the engine's, which suggests a color the same way: within two edits,
and fewer edits than the candidate has letters, so a short name cannot match
everything. Deliberately conservative — a wrong suggestion sends the reader to a
second wall, which is worse than sending them to the chapter.
"""
function _nearest_table(name, known)
    lower = lowercase(strip(name))
    best, shortest = nothing, typemax(Int)
    for candidate in known
        distance = _edit_distance(lower, candidate)
        if distance <= 2 && distance < length(candidate) && distance < shortest
            best, shortest = candidate, distance
        end
    end
    best
end

"""
    _unknown_table(name, known)

What to say about a name the site does not have.

A near-miss is named on its own, because it is the whole answer. Without one the
chapter is the answer, and the full list of names is not printed here: the engine
declines a color the same way, naming the one candidate or pointing at the
vocabulary, never reciting it.
"""
function _unknown_table(name, known)
    near = _nearest_table(name, known)
    near === nothing || return "gog: there is no table called \"$name\". " *
                               "Did you mean \"$near\"?"
    "gog: there is no table called \"$name\". The table names are listed in " *
    "the book's data chapter: " * BOOK_DATA_CHAPTER
end

"""
    _unreachable(name)

The site answered nothing at all — a different problem, said differently.

Kept apart from the unknown-name refusal because the two ask opposite things of
the reader: one is a name to correct, the other is a connection to check. Telling
someone their table does not exist when the network is down is the
confidently-wrong refusal this whole path exists to avoid.
"""
_unreachable(name) =
    "gog: could not reach the book's data site to read \"$name\". " *
    "The tables are fetched from " * BOOK_DATA_URL * ", so this needs a " *
    "network connection."

"""
    _columns(raw, header, text)

Turn a parsed CSV into columns with the right types. A CSV is text, so every
value arrives as text. A column becomes numbers when every value in it parses as
one, `true` and `false` when every value is `TRUE` or `FALSE`, and stays text
otherwise. In a column of numbers a blank cell or `NA` is a
missing value, as R's `read.csv` reads it; either one turned the whole column
into text. A cell of nothing but spaces is blank too: R reads it as missing, and
reading it as text here drew a different plot from the same file. `NA` is
matched whole, as R matches it. Naming a column in `text` keeps it text no matter
what it looks like.
"""
function _columns(raw, header, text)
    table = Dict{String,Any}()
    for (i, column) in enumerate(header)
        key = strip(String(column), '"')
        values = raw[:, i]
        if key in text
            table[key] = values
            continue
        end
        parsed = [_missing_cell(v) ? missing : tryparse(Float64, String(v)) for v in values]
        table[key] = if !any(isnothing, parsed)
            any(ismissing, parsed) ? Union{Missing,Float64}[p for p in parsed] :
                                     Float64[p for p in parsed]
        elseif all(v -> _missing_cell(v) || haskey(LOGICAL_CELLS, String(v)), values)
            flags = [_missing_cell(v) ? missing : LOGICAL_CELLS[String(v)] for v in values]
            any(ismissing, flags) ? Union{Missing,Bool}[f for f in flags] :
                                    Bool[f for f in flags]
        else
            values
        end
    end
    table
end

_missing_cell(v) = v == "NA" || isempty(strip(v))

# The four spellings R's `read.csv` reads as a logical value, matched whole. A
# column of them comes back as Julia's own `true` and `false`, as R reads the
# same column as its `TRUE` and `FALSE`, so each language reads a yes-or-no
# column as its own true and false (ruled 2026-12-03). `true` or `TRUE ` keeps
# the column text in R, and here.
const LOGICAL_CELLS = Dict("TRUE" => true, "FALSE" => false, "T" => true, "F" => false)

"""
    gog_table(name; text = String[])

Read one of the example tables from gog's online manual.

The tables are not stored in the package. Each one is downloaded from the
manual's website when it is asked for, so this needs a network connection. The
full list of names is in the manual's chapter on these tables, "The book's
data". A name the website does not have is refused, and the message suggests
the nearest name when one is close.

A column becomes numbers when every value in it reads as a number, and Julia's
own `true` and `false` when every value is `TRUE` or `FALSE`, as R reads the same
file; any other column stays text. In a column of numbers or of `true` and
`false`, an empty cell or `NA` is a missing value.

# Arguments
- `name`: the table's name without the extension, such as `"gapminder_2007"`.
- `text`: more columns to keep as text, a vector of names (or one name). The
  manual lists, for its own tables, the columns that are text, the declared order
  of each categorical column, and the columns of dates, and `gog_table` applies
  them without this argument, so the name alone reads a table as the manual
  draws it. A
  CSV file stores every value as characters and does not record its type, so a
  column of `01`, `02`, `03` would come back as the numbers 1, 2, 3. A name that
  is not a column of the table is refused.

Returns the table as a `Dict{String,Any}` of columns, which [`data`](@ref)
takes.

# Examples
This example downloads a table, so it needs a network connection.

```julia-repl
julia> gapminder_2007 = gog_table("gapminder_2007");

julia> p = data(gapminder_2007) + point + x(:gdp, scale = "log") + y(:life);
```
"""
function gog_table(name::AbstractString; text = String[])
    # One name on its own is a column, not the letters of one: `key in "session"`
    # is an error in Julia, and it was the one this function raised.
    text isa AbstractString && (text = [text])
    if !(text isa Union{AbstractVector,Tuple}) || !all(c -> c isa AbstractString, text)
        throw(GogError(
            "gog: `gog_table(name, text = )` takes the names of columns to keep as " *
            "text, as in `gog_table(\"sessions\", text = [\"session\"])`."))
    end
    # A misspelt name is the commonest mistake this function has, and until the
    # refusal below it was answered by whichever words the host language happened
    # to use for a failed request. Julia said `RequestError`, which names neither
    # the table nor the fix, and which `catch err; err isa GogError` does not
    # catch — so a session that wraps the grammar's refusals missed this one.
    # The two cases are told apart by the response rather than by the message:
    # an HTTP status arrives with `code` zero, a network failure with a curl one.
    path = try
        Downloads.download(BOOK_DATA_URL * name * ".csv")
    catch err
        err isa Downloads.RequestError || rethrow()
        status = err.response === nothing ? 0 : err.response.status
        throw(GogError(status == 404 ? _unknown_table(name, _table_names()) :
                       _unreachable(name)))
    end
    # The download is a temporary file and this function is its only holder, so
    # it is removed on the way out — a session that fetches many tables must
    # not leave one file per call in the temp directory.
    try
        raw, header = readdlm(path, ',', String; header = true)
        _unknown_text(name, text, [strip(String(c), '"') for c in vec(header)], "text = ")
        # The columns kept as text: any the caller names, and the ones the manual
        # lists for this table. Only the caller's are checked against the table.
        types = _published_types(name)
        keep = unique(vcat(String.(collect(text)), [f[2] for f in types]))
        _apply_column_types(_columns(raw, header, keep), types)
    finally
        rm(path; force = true)
    end
end

# The columns of the manual's own tables whose type a CSV cannot record. A CSV
# stores every value as characters and records no type, no category order and no
# date, so a table read from one is not the table the manual drew: `gm_eras`'s
# `era` ("1957", "2007") came back as numbers and a facet on it was refused,
# `nightingale`'s months fell into row order, and dates came back as text. The
# manual publishes beside its tables what it declares about their columns
# (`column-types.txt`, generated from the code it reads its own tables with), and
# `gog_table` applies it, so the name alone reads a table as the manual draws it.
# One line per column, separated by tabs: the table, the column, the kind, and
# for an `order` its levels. A kind this version does not know is passed over, so
# the list can grow without breaking an installed copy. Read once a session; a
# list that cannot be reached counts as empty, and `text` still works.
const _COLUMN_TYPES = Ref{Union{Nothing,Vector{String}}}(nothing)
const _KNOWN_KINDS = ("text", "order", "date", "datetime")

function _published_types(name::AbstractString)
    if _COLUMN_TYPES[] === nothing
        body = try
            io = IOBuffer()
            Downloads.download(BOOK_DATA_URL * "column-types.txt", io)
            String(take!(io))
        catch
            return Vector{String}[]
        end
        _COLUMN_TYPES[] = String.(split(body, '\n'))
    end
    _types_for(_COLUMN_TYPES[], name)
end

"""
    _types_for(lines, name)

The lines listed for one table whose kind this version knows, as fields.
"""
function _types_for(lines, name::AbstractString)
    found = Vector{String}[]
    for line in lines
        fields = String.(split(rstrip(String(line), '\r'), '\t'))
        if length(fields) >= 3 && fields[1] == name && fields[3] in _KNOWN_KINDS
            push!(found, fields)
        end
    end
    found
end

"""
    _text_columns(lines, name)

Every column a table's lines name, read as text first: a label written as a
number has to arrive as written before it can be ordered, and a date is parsed
from its text.
"""
_text_columns(lines, name::AbstractString) = unique([f[2] for f in _types_for(lines, name)])

# A column with a declared category order, read the way a `CategoricalArray` is
# (its levels), so `gog_table` can return the manual's order without
# CategoricalArrays, which is not a dependency.
struct _OrderedColumn <: AbstractVector{Union{Missing,String}}
    values::Vector{Union{Missing,String}}
    levels::Vector{String}
end
# `Base.size` on the right too: inside this module `size` is the channel.
Base.size(c::_OrderedColumn) = Base.size(c.values)
Base.getindex(c::_OrderedColumn, i::Int) = c.values[i]
Base.IndexStyle(::Type{_OrderedColumn}) = IndexLinear()

# The declared order, and the dates, applied once the table is read. An empty cell
# is a missing value, as the manual reads it.
function _apply_column_types(table::AbstractDict, types)
    for fields in types
        column, kind = fields[2], fields[3]
        (haskey(table, column) && kind != "text") || continue
        values = Union{Missing,String}[v isa AbstractString && !isempty(v) ? String(v) : missing
                                       for v in table[column]]
        table[column] = if kind == "order"
            _OrderedColumn(values, fields[4:end])
        elseif kind == "date"
            Union{Missing,Dates.Date}[ismissing(v) ? missing : Dates.Date(v) for v in values]
        else
            Union{Missing,Dates.DateTime}[ismissing(v) ? missing :
                                          Dates.DateTime(v, Dates.dateformat"yyyy-mm-dd HH:MM:SS")
                                          for v in values]
        end
    end
    table
end

# Anything that is not a string falls through the typed method above and lands
# here, so the refusal is gog's sentence rather than a bare `MethodError` — the
# same words Python, JavaScript and R use.
gog_table(name; text = String[]) = throw(GogError(
    "gog: `gog_table()` takes one table name, as in `gog_table(\"gapminder_2007\")`. " *
    "The names are listed in the book's data chapter."))

# A column named in `text` that the table does not have was a typo with no
# consequence anyone could see: the column it meant came back as numbers, the
# way it would have with no `text` at all. The same sentence in all four
# bindings; only the spelling of the argument inside the backticks differs.
function _unknown_text(name, text, columns, spelled)
    missing_ = unique([c for c in text if !(c in columns)])
    isempty(missing_) && return nothing
    quoted(names) = join(("`$n`" for n in names), ", ")
    which = length(missing_) == 1 ? ", which is not a column of that table. " :
                                    ", which are not columns of that table. "
    throw(GogError("gog: `gog_table(\"$name\", $spelled)` names $(quoted(missing_))" *
                   which * "Its columns are $(quoted(columns))."))
end
