"""Write the string an editor shows for each of gog's exported words.

Most of gog's words are objects, not functions: `point` is an `Atom`, `bin` a
small callable class, `col` the one column accessor. Their help is attached
when gog is imported (`_helped` and `with_help`), so `help(point)` has it, but
an editor reads the source without running it and found nothing to show when
the pointer rested on `point`. An editor does read a string written on the line
after an assignment, so this writes one there: the opening of the word's help,
and the call signature before it for a word that is called.

The help stays the one source. This script copies its opening into the source
files, and the Python suite runs it with `--check` and fails until it is run
again, as the TypeScript declarations follow JSDoc in the JavaScript package.

    python3 py-pkg/gog/tools/docstrings.py           # rewrite the strings
    python3 py-pkg/gog/tools/docstrings.py --check   # exit 1 if any is stale
"""

import ast
import glob
import inspect
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PACKAGE = os.path.dirname(HERE)
sys.path.insert(0, PACKAGE)

import gog  # noqa: E402

def opening(doc):
    """The first paragraph of a help text, and the second as well when the
    first is the call signature, which says nothing by itself."""
    paragraphs = doc.split("\n\n")
    first = paragraphs[0]
    if first.rstrip().endswith(")") and "(" in first and len(paragraphs) > 1:
        return first + "\n\n" + paragraphs[1]
    return first


def literal(text):
    if '"""' in text or "\\" in text:
        raise SystemExit(f"cannot write this help's opening as a plain string: {text[:60]!r}")
    return '"""' + text + '"""'


def plan(path):
    """The (first line, last line, new text) edits one source file needs."""
    source = open(path, encoding="utf-8").read()
    tree = ast.parse(source)
    edits = []
    for i, node in enumerate(tree.body):
        if not (isinstance(node, ast.Assign) and len(node.targets) == 1
                and isinstance(node.targets[0], ast.Name)):
            continue
        name = node.targets[0].id
        if name not in gog.__all__:
            continue
        # An exported object: a function or a class has a docstring an editor
        # reads already.
        obj = getattr(gog, name)
        if inspect.isroutine(obj) or inspect.isclass(obj):
            continue
        # Read through `__doc__`: `col` answers any other attribute with a column.
        wanted = literal(opening(obj.__doc__ or ""))
        following = tree.body[i + 1] if i + 1 < len(tree.body) else None
        if (isinstance(following, ast.Expr) and isinstance(following.value, ast.Constant)
                and isinstance(following.value.value, str)):
            current = "\n".join(source.splitlines()[following.lineno - 1:following.end_lineno])
            if current != wanted:
                edits.append((following.lineno, following.end_lineno, wanted, name))
        else:
            edits.append((node.end_lineno + 1, node.end_lineno, wanted, name))
    return edits


def main(argv):
    check = "--check" in argv
    stale = []
    for path in sorted(glob.glob(os.path.join(PACKAGE, "gog", "*.py"))):
        edits = plan(path)
        if not edits:
            continue
        stale.extend(f"{os.path.relpath(path, PACKAGE)}: `{name}`" for *_, name in edits)
        if check:
            continue
        lines = open(path, encoding="utf-8").read().split("\n")
        # From the bottom up, so each edit's line numbers still hold.
        for first, last, text, _ in sorted(edits, reverse=True):
            lines[first - 1:last] = text.split("\n")
        with open(path, "w", encoding="utf-8") as f:
            f.write("\n".join(lines))
    if check and stale:
        print("The strings an editor shows are out of date for:\n  " + "\n  ".join(stale) +
              "\nRun: python3 py-pkg/gog/tools/docstrings.py")
        return 1
    if not check:
        print(f"wrote {len(stale)} string{'s' if len(stale) != 1 else ''}" if stale else "every string is current")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
