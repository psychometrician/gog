# Runs one edition's code in Julia: draws each card, evaluates each other piece.
using GrammarOfGraphics
using GrammarOfGraphics: count, sum, min, max, range, size, step, stack, map, floor
import JSON

work, jobs_file = ARGS[1:2]

narrow(v) = all(x -> x isa Number, v) ? Float64.(v) : identity.(v)
for file in readdir(work)
    (endswith(file, ".json") && !(file in ("python.json", "julia.json", "javascript.json"))) || continue
    columns = JSON.parsefile(joinpath(work, file))
    table = Dict{String,Any}(name => narrow(values) for (name, values) in columns)
    Core.eval(Main, :($(Symbol(file[1:end-5])) = $table))
end
Core.eval(Main, Meta.parse("p = data(gm) + point + x(:gdp) + y(:life)"))

out = joinpath(work, "julia")
for job in JSON.parsefile(jobs_file)
    said = nothing
    for attempt in job["tries"]
        try
            value = Core.eval(Main, Meta.parse(attempt))
            if job["draw"]
                write(joinpath(out, job["id"] * ".svg"), render_svg(value))
            else
                touch(joinpath(out, job["id"] * ".ok"))
            end
            said = nothing
            break
        catch error
            said = sprint(showerror, error)
        end
    end
    said === nothing || write(joinpath(out, job["id"] * ".err"), said)
end
