# json.jl — the wire, written out
#
# Julia's standard library has no JSON, and the ecosystem's `JSON.jl` would be a
# perfectly ordinary dependency to take. This is ~60 lines instead, for one
# reason that is worth stating: **the binding only ever writes JSON.** It hands
# `{spec, data}` to the engine on stdin and the engine answers with an SVG, so
# there is nothing to parse and none of the hard half of a JSON library is
# needed. A dependency the package would owe compat bounds for, in exchange for
# the easy half, is a bad trade — and the engine's own dependency-free discipline
# is the reason this project can claim its bindings are thin.
#
# (The *test* harness does parse JSON, because the parity corpus is JSON. That is
# test code and takes whatever it needs; the package stays clean.)
#
# One answer is read: the engine's list of the columns a plot reads (`gog-cli
# --columns`), a JSON array of strings, read by `read_names` at the end of this
# file. Nothing else the engine writes is parsed.

json_escape(io::IO, s::AbstractString) = begin
    print(io, '"')
    for c in s
        if c == '"'
            print(io, "\\\"")
        elseif c == '\\'
            print(io, "\\\\")
        elseif c == '\n'
            print(io, "\\n")
        elseif c == '\r'
            print(io, "\\r")
        elseif c == '\t'
            print(io, "\\t")
        elseif c < ' '
            # Every other control character, which JSON forbids raw. Non-ASCII is
            # written through as UTF-8, which JSON permits and which keeps a
            # Hangeul column name readable in the payload.
            print(io, "\\u", lpad(string(UInt16(c), base = 16), 4, '0'))
        else
            print(io, c)
        end
    end
    print(io, '"')
end

to_json(io::IO, ::Nothing) = print(io, "null")
to_json(io::IO, ::Missing) = print(io, "null")
to_json(io::IO, value::Bool) = print(io, value ? "true" : "false")
to_json(io::IO, value::AbstractString) = json_escape(io, value)
to_json(io::IO, value::Symbol) = json_escape(io, String(value))

function to_json(io::IO, value::Real)
    # A NaN or an Inf would be written as a bare token that is not JSON, and
    # serde rejects it with a byte offset naming nothing the caller can act on.
    # Every missing value has already become `nothing` in `to_wire`, so this can
    # only fire on a bug — and failing loudly beats handing the engine something
    # it must guess at.
    isfinite(value) || throw(GogError(
        "gog: $value cannot be written to the engine — a scale has nowhere to put " *
        "it. Use `missing` for a missing value."))
    print(io, value isa Integer ? string(value) : string(Float64(value)))
end

function to_json(io::IO, values::AbstractVector)
    print(io, '[')
    for (i, value) in enumerate(values)
        i == 1 || print(io, ',')
        to_json(io, value)
    end
    print(io, ']')
end

function to_json(io::IO, mapping::AbstractDict)
    print(io, '{')
    first = true
    for (key, value) in mapping
        first || print(io, ',')
        first = false
        json_escape(io, key isa Symbol ? String(key) : string(key))
        print(io, ':')
        to_json(io, value)
    end
    print(io, '}')
end

"""
The level → color pairs of a named palette, written as one JSON object **in the
order they were given**.

A `Dict` would do for the engine, which reads the legend's order off the column
rather than the palette; the order is kept for the refusals, which quote the names
back as typed, and so that a name given twice reaches the engine as two entries
and is refused there instead of collapsing into whichever came last.
"""
struct LevelColors
    pairs::Vector{Pair{String,String}}
end

function to_json(io::IO, colors::LevelColors)
    print(io, '{')
    for (i, (level, color)) in enumerate(colors.pairs)
        i == 1 || print(io, ',')
        json_escape(io, level)
        print(io, ':')
        json_escape(io, color)
    end
    print(io, '}')
end

to_json(io::IO, value::Dates.Date) = to_json(io, Dates.datetime2unix(Dates.DateTime(value)))
to_json(io::IO, value::Dates.DateTime) = to_json(io, Dates.datetime2unix(value))

function to_json(value)
    io = IOBuffer()
    to_json(io, value)
    String(take!(io))
end

# **The engine's answer to `--columns`**: a JSON array of strings, read as one, or
# `nothing` for anything else, such as an older engine's drawing. The caller then
# sends every column. A column name may hold any character, so a string is read
# with all of JSON's escapes, `\uXXXX` and its surrogate pairs included.
function read_names(text::AbstractString)
    chars = collect(text)
    n = length(chars)
    i = 1
    space() = while i <= n && isspace(chars[i])
        i += 1
    end
    hex4(at) = at + 3 <= n && all(isxdigit, chars[at:at+3]) ?
        parse(UInt32, String(chars[at:at+3]); base = 16) : nothing
    names = String[]
    space()
    (i <= n && chars[i] == '[') || return nothing
    i += 1
    space()
    if i <= n && chars[i] == ']'
        i += 1
        space()
        return i > n ? names : nothing
    end
    while true
        (i <= n && chars[i] == '"') || return nothing
        i += 1
        io = IOBuffer()
        while true
            i <= n || return nothing
            c = chars[i]
            i += 1
            if c == '"'
                break
            elseif c == '\\'
                i <= n || return nothing
                e = chars[i]
                i += 1
                if e in ('"', '\\', '/')
                    print(io, e)
                elseif e in ('b', 'f', 'n', 'r', 't')
                    print(io, Dict('b' => '\b', 'f' => '\f', 'n' => '\n', 'r' => '\r', 't' => '\t')[e])
                elseif e == 'u'
                    code = hex4(i)
                    code === nothing && return nothing
                    i += 4
                    if 0xD800 <= code <= 0xDBFF
                        (i + 1 <= n && chars[i] == '\\' && chars[i+1] == 'u') || return nothing
                        low = hex4(i + 2)
                        (low === nothing || !(0xDC00 <= low <= 0xDFFF)) && return nothing
                        i += 6
                        code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00)
                    elseif 0xDC00 <= code <= 0xDFFF
                        return nothing
                    end
                    print(io, Char(code))
                else
                    return nothing
                end
            elseif c < ' '
                return nothing
            else
                print(io, c)
            end
        end
        push!(names, String(take!(io)))
        space()
        i <= n || return nothing
        if chars[i] == ','
            i += 1
            space()
        elseif chars[i] == ']'
            i += 1
            space()
            return i > n ? names : nothing
        else
            return nothing
        end
    end
end
