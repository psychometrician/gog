# translate.py — one gog sentence, from R spelling to Python spelling
#
# The claim this file exists to make checkable: an R user moving to Python is
# not learning a second library, they are applying a handful of *mechanical*
# rewrites. So the rewrites are written out, one function each, and the harness
# reports which ones fired across the manual's 481 sentences. A rule set that
# stays this short over real code is the evidence for "the transition is
# seamless"; a sixth rule appearing would be the evidence against.
#
# The rules, in the order they apply:
#
#   1. a column becomes `col.name`        x(gdp)          → x(col.gdp)
#   2. R's literals become Python's       desc = TRUE     → desc=True
#                                         limits = c(0, NA) → [0, None]
#   3. a vector becomes a list            c("a", "b")     → ["a", "b"]
#   4. e is spelled from the library      exp(1)          → math.e
#   5. a multi-line sentence takes parens `a +\n b`       → `(a +\n b)`
#
# Plus two shapes that are R code around a sentence rather than the sentence:
# an assignment prefix (`p <- …`) is dropped, and an inline `data.frame(…)`
# becomes a dict. What is deliberately NOT translated is the R pipe: `df |>
# data()` is a host-language idiom the R chapter exists to document, and Python
# has no pipe to answer it with, so those sentences are reported as
# language-specific rather than silently mangled.

import ast
import json
import re
from typing import List, Optional, Tuple

# Every atom whose first argument is a column. `bounds` and `partition` are the
# exceptions that take columns in *every* argument, which is why they are listed
# apart. **A missing name here fails silently**: the translator does not decline,
# it just leaves the bare names alone, and the tab system reports nothing because
# translation "succeeded". `partition` was added 2026-07-27 after exactly that —
# five sentences whose Python tab named undefined variables and whose parity run
# counted them as a missing table.
COLUMN_ATOMS = {
    "x", "y", "z", "color", "size", "shape", "opacity", "label", "pattern",
    "group", "facet", "order", "play",
    "brush",
    # `colour` is exported only to be refused, but it takes its argument the
    # way `color` does, so the accessor must still be added or the sentence
    # fails on the *column* name and never reaches the refusal being compared.
    "colour",
}
ALL_COLUMN_ARGS = {"bounds", "partition", "flow", "layout", "cluster", "card"}
# Atoms whose every *positional* argument is a column, while their keywords are
# settings. `brush` takes `at` by name only (2026-12-11), so a second positional
# name is a second column, and the book shows that sentence refused: translated
# as a bare `life`, its tab would fail on an undefined variable instead. A channel
# is the same since 2026-12-17: `group(cause, period)` is refused as a second
# column in every binding, and a scale written second is a string, never a name.
POSITIONAL_COLUMN_ATOMS = {
    "brush",
    "x", "y", "z", "color", "colour", "size", "shape", "opacity", "label",
    "pattern", "group", "play",
}

# The exception to the exception: a *knob* on an atom whose other arguments are
# all columns. `partition(city, mode, cross = TRUE)` names two columns and sets
# one flag, and without this the flag is rewritten to `col.TRUE` — `TRUE` being a
# perfectly good Python identifier, so nothing complains until the sentence is
# executed. Keyed by atom, because `cross` would be a column name anywhere else.
# `flow(exporter, importer, same_places = TRUE)` is the second, the same shape.
KNOBS = {"partition": {"cross"}, "flow": {"same_places", "layered"}}

# The other way round: a *column* named by keyword on an atom whose keywords are
# otherwise settings. `facet(country, within = continent)` names the column the
# facet's column is nested in, beside `wrap`, which is a count.
COLUMN_KEYWORDS = {"facet": {"within"}}


def _is_bare_name(text: str) -> bool:
    """Is this argument a bare column name rather than a value?

    `str.isidentifier()` rather than an ASCII pattern, because both languages
    take Unicode column names and the book has a Korean example — `x(지역)`
    becomes `col.지역`, which is a legal Python attribute. An ASCII rule quietly
    left that sentence untranslated, which is the kind of gap a harness is
    supposed to find rather than create.
    """
    return text.isidentifier() or (
        # R allows a dot in a name where Python does not; `col["a.b"]` is the
        # accessor's escape hatch for exactly that.
        bool(re.match(r"^[A-Za-z.][\w.]*$", text)) and "." in text
    )


def _accessor(name: str) -> str:
    """`col.gdp`, or `col["a.b"]` when Python cannot spell the name as an attribute.

    A keyword is an identifier by `str.isidentifier()`'s measure and still not an
    attribute — `col.class` is a syntax error — so the keyword check rides
    beside it. Found by the flow chapter, whose Titanic table has a `class`
    column, which is the escape hatch's whole reason to exist.
    """
    import keyword
    ok = name.isidentifier() and not keyword.iskeyword(name)
    return f"col.{name}" if ok else f'col["{name}"]'


def _spans(text: str):
    """Walk the text, yielding (index, char, in_string) so rewrites skip strings.

    A title is data — `title("point * jitter(0.5)")` contains what looks like a
    call and is a sentence about one. Every rewrite below consults this.
    """
    quote = None
    for index, char in enumerate(text):
        if quote:
            yield index, char, True
            if char == quote and text[index - 1] != "\\":
                quote = None
        else:
            if char in "\"'":
                quote = char
                yield index, char, True
            else:
                yield index, char, False


def _match_paren(text: str, open_index: int) -> int:
    """Index of the `)` closing the `(` at open_index."""
    depth = 0
    for index, char, in_string in _spans(text):
        if index < open_index or in_string:
            continue
        if char == "(":
            depth += 1
        elif char == ")":
            depth -= 1
            if depth == 0:
                return index
    raise ValueError("unbalanced parentheses")


def _split_args(text: str) -> List[str]:
    """Split an argument list on top-level commas."""
    args, depth, start = [], 0, 0
    for index, char, in_string in _spans(text):
        if in_string:
            continue
        if char in "([{":
            depth += 1
        elif char in ")]}":
            depth -= 1
        elif char == "," and depth == 0:
            args.append(text[start:index])
            start = index + 1
    args.append(text[start:])
    return args


def _calls(text: str, names):
    """Every call to one of `names`, innermost last, as (start, open, close)."""
    found = []
    for match in re.finditer(r"\b([A-Za-z_][A-Za-z0-9_.]*)\s*\(", text):
        if match.group(1) not in names:
            continue
        open_index = match.end() - 1
        if any(i == open_index and s for i, _, s in _spans(text)):
            continue  # inside a string
        found.append((match.start(), open_index, _match_paren(text, open_index)))
    return found


def _columns(text: str, fired: List[str]) -> str:
    """Rule 1 — the argument that names a column gets the accessor."""
    for start, open_index, close in reversed(_calls(text, COLUMN_ATOMS | ALL_COLUMN_ARGS)):
        name = text[start:open_index].strip()
        args = _split_args(text[open_index + 1:close])
        every = name in ALL_COLUMN_ARGS
        rewritten, positional = [], 0
        for arg in args:
            body = arg.strip()
            keyword = re.match(r"^([A-Za-z_][A-Za-z0-9_.]*)\s*=\s*(.*)$", body, re.S)
            if keyword and keyword.group(1) in KNOBS.get(name, ()):
                rewritten.append(body)
                continue
            if keyword and (every or keyword.group(1) in ("lower", "upper", "start", "end")
                            or keyword.group(1) in COLUMN_KEYWORDS.get(name, ())):
                if _is_bare_name(keyword.group(2).strip()):
                    rewritten.append(f"{keyword.group(1)}={_accessor(keyword.group(2).strip())}")
                    fired.append("column accessor")
                    continue
            if not keyword:
                positional += 1
                first = positional == 1 or name in POSITIONAL_COLUMN_ATOMS
                if (every or first) and _is_bare_name(body):
                    rewritten.append(_accessor(body))
                    fired.append("column accessor")
                    continue
            rewritten.append(body)
        text = text[:open_index + 1] + ", ".join(rewritten) + text[close:]
    return text


def _literals(text: str, fired: List[str]) -> str:
    """Rule 2 — TRUE/FALSE/NULL/NA are True/False/None/None.

    `NA` joined the list when scale limits shipped: `limits = c(0, NA)` leaves
    an end to the data, and Python's word for that absent end is the same `None`
    it uses for `NULL`. One more entry in this tuple rather than a sixth rule —
    the two R words differ in what they mean *to R*, and both cross the wire as
    JSON `null`, which is the only thing the engine sees.
    """
    out, changed = [], False
    for index, char, in_string in _spans(text):
        out.append(char)
        del index, char, in_string
    body = "".join(out)
    for r_word, py_word in (("TRUE", "True"), ("FALSE", "False"),
                            ("NULL", "None"), ("NA", "None")):
        pattern = re.compile(rf"\b{r_word}\b")
        pieces, last = [], 0
        for match in pattern.finditer(body):
            if any(i == match.start() and s for i, _, s in _spans(body)):
                continue
            pieces.append(body[last:match.start()] + py_word)
            last = match.end()
            changed = True
        pieces.append(body[last:])
        body = "".join(pieces)
    if changed:
        fired.append("R literal")
    return body


# One element of a named vector: `Asia = "tomato"`, with the name bare, quoted or
# backticked, the three ways R lets a name be written. `=` but never `==`.
_NAMED_ELEMENT = re.compile(
    r'^\s*(?:((?:[^\W\d]|\.)[\w.]*)|"([^"]*)"|`([^`]*)`)\s*=(?!=)\s*(.*?)\s*$', re.S)


def _key(name: str, fired: List[str]) -> str:
    """One name of a named vector, as a Python dict key.

    R can write a logical column's two values as names only in quotes,
    `c("FALSE" = "gray", "TRUE" = "darkorange")`, and Python reads the same
    column as its own `False` and `True` (ruled 2026-12-03), so those two names
    are Python's values, not text. Every other name is text.
    """
    if name in ("TRUE", "FALSE"):
        fired.append("logical name to bool")
        return name.title()
    return json.dumps(name, ensure_ascii=False)


def _vectors(text: str, fired: List[str]) -> str:
    """Rule 3 — `c(a, b)` is a list, and `c(a = x, b = y)` is a dict.

    A **named** vector is a lookup rather than a sequence: `palette(c(Asia =
    "tomato"))` binds each color to its level, and Python spells that as a dict,
    which is what the binding reads. Bracketing it as a list kept `Asia =` inside
    the brackets, which is not Python. A vector naming only some elements stays
    a list and so fails to compile, and its tab is dropped: the R binding refuses
    that vector, so no chunk says it as a sentence.
    """
    for start, open_index, close in reversed(_calls(text, {"c"})):
        inner = text[open_index + 1:close]
        elements = [_NAMED_ELEMENT.match(arg) for arg in _split_args(inner)]
        if inner.strip() and all(elements):
            pairs = ", ".join(
                _key(m.group(1) or m.group(2) or m.group(3), fired) + ": " + m.group(4)
                for m in elements)
            text = text[:start] + "{" + pairs + "}" + text[close + 1:]
            fired.append("named vector to dict")
        else:
            text = text[:start] + "[" + inner + "]" + text[close + 1:]
            fired.append("vector to list")
    return text


def _factors(text: str, fired: List[str]) -> Optional[str]:
    """Rule 5 — `factor(values, levels = l)` is `pd.Categorical(values, categories=l)`.

    A factor with its levels written out is a declared category order, and
    Python declares one with its own type, a pandas `Categorical`, which gog
    reads; gog has no `ordered()` in Python (spec §9, 2026-10-20). So the tab is
    one a reader can run, and the plot it draws is R's. `ordered = TRUE` is
    dropped rather than refused: gog follows the declared order in both of R's
    factor kinds. A factor *without* `levels =` would have to compute its order
    (R sorts the distinct values), which is the kind of guess a tab must not
    make, so that form returns None and the table is declined whole.
    """
    for start, open_index, close in reversed(_calls(text, {"factor"})):
        values, levels = None, None
        for arg in _split_args(text[open_index + 1:close]):
            body = arg.strip()
            keyword = re.match(r"^([A-Za-z_.][A-Za-z0-9._]*)\s*=\s*(.*)$", body, re.S)
            if keyword and keyword.group(1) == "levels":
                levels = keyword.group(2).strip()
            elif keyword and keyword.group(1) == "ordered":
                continue
            elif keyword or values is not None:
                return None
            else:
                values = body
        if values is None or levels is None:
            return None
        text = text[:start] + f"pd.Categorical({values}, categories={levels})" + text[close + 1:]
        fired.append("declared order")
    return text


def _literal_table(text: str) -> bool:
    """Is this a Python literal, allowing `pd.Categorical(list, categories=list)`?

    `ast.literal_eval` was the proof that a translated table is something a
    reader can paste and run, and a declared order fails it only because
    `pd.Categorical()` is a call. This walk accepts what the literal evaluator
    accepts, plus that one call over two literal lists, and nothing else.
    """
    try:
        tree = ast.parse(text, mode="eval")
    except SyntaxError:
        return False

    def literal(node) -> bool:
        if isinstance(node, ast.Constant):
            return True
        if isinstance(node, (ast.List, ast.Tuple)):
            return all(literal(item) for item in node.elts)
        if isinstance(node, ast.Dict):
            return (all(key is not None and literal(key) for key in node.keys)
                    and all(literal(value) for value in node.values))
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, (ast.UAdd, ast.USub)):
            return literal(node.operand)
        if isinstance(node, ast.Call):
            return (isinstance(node.func, ast.Attribute) and node.func.attr == "Categorical"
                    and isinstance(node.func.value, ast.Name) and node.func.value.id == "pd"
                    and len(node.args) == 1 and len(node.keywords) == 1
                    and node.keywords[0].arg == "categories"
                    and all(isinstance(arg, ast.List) and literal(arg)
                            for arg in [node.args[0], node.keywords[0].value]))
        return False

    return literal(tree.body)


_AS_DATE_ONE = re.compile(r'as\.Date\(\s*"(\d{4})-(\d{2})-(\d{2})"\s*\)')
_AS_DATE_MANY = re.compile(r'as\.Date\(\s*c\(((?:\s*"\d{4}-\d{2}-\d{2}"\s*,?)+)\)\s*\)')


def _dates(text: str, fired: List[str]) -> str:
    """A date written in R, `as.Date("2024-03-01")`, is Python's `date(2024, 3, 1)`,
    and `as.Date(c(...))` a list of them: the way a date axis takes `limits` and
    `ticks` (ruled 2026-12-03). `date` comes from Python's `datetime` module."""
    def one(y: str, m: str, d: str) -> str:
        return f"date({int(y)}, {int(m)}, {int(d)})"
    def many(match) -> str:
        days = re.findall(r'"(\d{4})-(\d{2})-(\d{2})"', match.group(1))
        return "[" + ", ".join(one(*d) for d in days) + "]"
    out = _AS_DATE_MANY.sub(many, text)
    out = _AS_DATE_ONE.sub(lambda m: one(*m.groups()), out)
    if out != text:
        fired.append("R date to date()")
    return out


def _constants(text: str, fired: List[str]) -> str:
    """Rule 4 — R has no `e`, Python keeps it in `math`."""
    if "exp(1)" in text:
        fired.append("math.e")
        return text.replace("exp(1)", "math.e")
    return text


def _inline_frames(text: str, fired: List[str]) -> str:
    """A table written into the sentence becomes a dict, keeping R's name for it.

    `data(data.frame(life = 50))` names the table by its own source text, which
    is what lets the book stack four anonymous tables in one plot (spec §8). The
    Python table has no such name to take, so the R spelling is passed through
    as `name=` — otherwise the two bindings would build the same plot over
    differently-named tables.
    """
    for start, open_index, close in reversed(_calls(text, {"data.frame"})):
        body = _frame_columns(text[open_index + 1:close])
        if body is None:
            return text  # not a literal frame; leave it to fail loudly
        original = text[start:close + 1]
        # A table the R code names itself, `data(data.frame(...), name = "x")`,
        # keeps that name; adding R's source text as well would pass `name`
        # twice, which Python refuses.
        named = re.match(r"\s*,\s*name\s*=", text[close + 1:]) is not None
        text = (text[:start] + body +
                ("" if named else ", name=" + repr(original)) +
                text[close + 1:])
        fired.append("inline table")
    return text


def _frame_columns(args: str, fired: Optional[List[str]] = None,
                   multiline: bool = False) -> Optional[str]:
    """The `{...}` body of a `data.frame(...)` argument list, or None.

    `multiline` keeps the author's layout: a table R wrote over several lines,
    one column to a line, comes out the same way, so the Python tab reads like
    the R beside it instead of as one 160-character dict. Inline frames inside
    `data(...)` never ask for it; a one-column table has nothing to lay out.

    A column is a vector at every length, so each value is bracketed — except
    when it is already a `c(...)`, which `_vectors` brackets later. Wrapping
    both produced `{"freq": [[55.0, 110.0]]}`, a column holding one list
    instead of two numbers. It stayed hidden because every inline frame in the
    book had scalar columns (`data.frame(life = 50)`), where the single wrap is
    right; it surfaced the moment a *named* table with `c()` columns was
    translated. The two R-side emitters already test `startsWith(inner, "[")`
    for the same reason.
    """
    args = _factors(args, fired if fired is not None else [])
    if args is None:
        return None
    columns = []
    for arg in _split_args(args):
        keyword = re.match(r"^\s*((?:[^\W\d]|\.)[\w.]*)\s*=\s*(.*)$", arg, re.S)
        if not keyword:
            return None
        value = keyword.group(2).strip()
        cell = value if re.match(r"^(c|pd\.Categorical)\s*\(", value) else f"[{value}]"
        columns.append(f'"{keyword.group(1)}": {cell}')
    if multiline and len(columns) > 1:
        return "{\n  " + ",\n  ".join(columns) + ",\n}"
    return "{" + ", ".join(columns) + "}"


def translate(source: str) -> Tuple[Optional[str], List[str], Optional[str]]:
    """The sentence in Python, the rules that fired, or why it does not carry over."""
    fired: List[str] = []

    # R comments are not part of the sentence.
    body = "\n".join(
        line.split("#")[0].rstrip() if "#" in line and '"' not in line.split("#")[0] else line
        for line in source.splitlines()
    ).strip()

    if "|>" in body or "%>%" in body:
        return None, fired, "R pipe — a host-language idiom with no Python spelling"

    # `save_gif()` names a file, and naming a file is host bookkeeping rather
    # than grammar: R writes `file.path(tempdir(), …)` and Python spells the same
    # thing its own way. The two the book documents also bind their plot on the
    # line above, so what the extractor records is one line short of standing on
    # its own. Declining costs no coverage — a parity run compares the picture a
    # sentence draws, and this call writes a file instead of returning one.
    # `save_svg()` and `save_png()` are the same case: each writes the drawing to
    # a file.
    saved = re.search(r"\b(save_gif|save_png|save_svg)\s*\(", body)
    if saved:
        return None, fired, f"{saved.group(1)} names a file — host bookkeeping, not a sentence"

    # R's own extractor on a table, as in `df[order(df$pop), ]`. The R chapter's
    # masked-names section says what happens when `order` is gog's rather than
    # base R's, which is host arithmetic and not a sentence: there is nothing
    # here for another language to spell. Matched as *syntax* (a name followed by
    # `[`) rather than by the characters, because `$` also appears inside a
    # legitimate title string ("Under $30,000") that must keep translating.
    if re.search(r"[A-Za-z0-9._)\"]\s*\[", body):
        return None, fired, "R subsetting — a host-language idiom with no Python spelling"

    # An R **formula**, as in `aggregate(life ~ continent, df, mean)`. `~` is R
    # syntax with no counterpart in the other three languages: it captures an
    # unevaluated expression, which is the same host-language category as the
    # pipe and the extractor above. The R chapter uses one to show `mean`
    # reaching base R rather than gog. The comments are already off `body`, and
    # nothing in the grammar writes a `~`.
    if "~" in body:
        return None, fired, "R formula — a host-language idiom with no Python spelling"

    # R's dataset loader, `utils::data()`, which gog's `data()` masks. The R
    # chapter shows gog refusing the loader's `package =` argument; Python loads
    # data its own way, so there is no sentence here to spell.
    if re.search(r"\bdata\s*\((?:[^()]|\([^()]*\))*\bpackage\s*=", body):
        return None, fired, "R's dataset loader — a host-language idiom with no Python spelling"

    # A chunk that sets its own small table up before saying its sentence keeps
    # the table's *name*, because the sentence below is about to use it. Only
    # the spec assignment (`p <- data(…) + …`) is droppable: there the name is
    # R's bookkeeping and the sentence is the whole content.
    # The name is matched with Unicode classes, not `[A-Za-z]`. An R identifier
    # is locale-aware, and the Data chapter's `지역별 <- data.frame(지역 = ...)` is a
    # legal name the ASCII spelling refused. It fell through to the rewrites
    # below, which bracketed the columns and left `지역별 <- data.frame(` in place:
    # not Python, so `compile()` rejected it and the tab vanished while
    # JavaScript and Julia rendered fine. `(?:[^\W\d]|\.)` is a letter or a dot
    # and never a digit, which is R's own rule for a first character.
    table_def = re.match(
        r"^\s*((?:[^\W\d]|\.)[\w.]*)\s*<-\s*data\.frame\s*\((.*)\)\s*$",
        body, re.S)
    if table_def:
        columns = _frame_columns(table_def.group(2), fired,
                                 multiline="\n" in table_def.group(2))
        if columns is None:
            return None, fired, "table built by something other than column literals"
        columns = _literals(_vectors(columns, fired), fired)
        # The output must be a Python *literal*, and this proves it rather than
        # trusting the rewrites. `decay <- data.frame(hours = 0:5 + 0.0)` passes
        # every regex above and yields `{"hours": [0:5 + 0.0]}`, which is not
        # Python at all — a tab that lies is worse than a chunk with no tab, so
        # a table built by R computation is blocked and counted as a gap.
        if not _literal_table(columns):
            return None, fired, "table computed in R, not written out as literal columns"
        fired.append("named table")
        # A declared order needs pandas, so the tab imports it and runs as written.
        imports = "import pandas as pd\n\n" if "pd.Categorical(" in columns else ""
        return f"{imports}{table_def.group(1)} = {columns}", fired, None

    assignment = re.match(r"^\s*((?:[^\W\d]|\.)[\w.]*)\s*<-\s*(.*)$", body, re.S)
    kept = None
    if assignment:
        body = assignment.group(2)
        # A block, atoms joined with `+` and no table (ruled 2026-12-21), keeps
        # its name, as a table does: the sentence below uses it. It names no
        # table and arranges no plots, so it holds neither `data(`, `query(`
        # nor a `|` or `/`.
        if not re.search(r"\b(?:data|query)\s*\(|[|/]", body):
            kept = assignment.group(1)
            fired.append("block named")
        else:
            fired.append("assignment dropped")

    body = _inline_frames(body, fired)
    body = _columns(body, fired)
    body = _dates(body, fired)
    body = _vectors(body, fired)
    body = _literals(body, fired)
    body = _constants(body, fired)

    if "\n" in body:
        body = "(" + body + ")"
        fired.append("parentheses for continuation")

    if kept is not None:
        body = f"{kept} = {body}"
    return body, fired, None
