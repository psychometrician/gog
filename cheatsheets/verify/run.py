# Runs one edition's code in Python: draws each card, evaluates each other piece.
import json, os, sys

root, work, jobs_file = sys.argv[1:4]
sys.path.insert(0, os.path.join(root, "py-pkg", "gog"))
import gog
from gog import *  # noqa: F401,F403

scope = {name: getattr(gog, name) for name in dir(gog) if not name.startswith("_")}
for file in os.listdir(work):
    if file.endswith(".json") and file not in ("python.json", "julia.json", "javascript.json"):
        with open(os.path.join(work, file)) as handle:
            scope[file[:-5]] = json.load(handle)
scope["p"] = eval("data(gm) + point + x(col.gdp) + y(col.life)", scope)

out = os.path.join(work, "python")
for job in json.load(open(jobs_file)):
    said = None
    for attempt in job["tries"]:
        try:
            value = eval(attempt, scope)
            if job["draw"]:
                with open(os.path.join(out, job["id"] + ".svg"), "w") as handle:
                    handle.write(render_svg(value))
            else:
                open(os.path.join(out, job["id"] + ".ok"), "w").close()
            said = None
            break
        except Exception as error:  # the message is the report
            said = "%s: %s" % (type(error).__name__, error)
    if said:
        with open(os.path.join(out, job["id"] + ".err"), "w") as handle:
            handle.write(said)
