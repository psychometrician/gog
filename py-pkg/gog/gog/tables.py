"""The book's example tables, fetched by name.

Not a word of the grammar, and deliberately so. This is the same category as
``render_svg``: something the binding needs and the vocabulary does not.

It exists because every example in the manual begins with a table, and a reader
who wants to run one should not have to write a CSV reader first. The tables are
not shipped with the package; they are fetched from the book's own site, so one
copy serves all four languages and nothing goes stale inside a wheel.

The name carries the package's, and that is the whole of why it is no longer
``book_table()``. This package and ``god`` are built to be loaded together, so
``gog_table()`` and ``god_table()`` are used side by side at a prompt and read as
one idea in two spellings. They still differ by the one letter that separates
the two projects everywhere else, so neither masks the other.

The old name is gone rather than deprecated. An alias would have been the
careful move on a package with a readership, and this one does not have one yet:
the window where a rename costs nobody anything is open now and closes for good.
Two spellings of one function is a debt Law 3 would have carried until someone
finally removed it, so it was not taken on.
"""

import csv
import urllib.error
import urllib.request
from datetime import date, datetime

from .errors import GogError

BOOK_DATA_URL = "https://psychometrician.github.io/gog-book/data/"
BOOK_DATA_CHAPTER = "https://psychometrician.github.io/gog-book/book-data.html"

__all__ = ["gog_table"]


def _table_names():
    """The names of the tables, read from the site rather than carried.

    A list shipped inside the wheel would be fixed at the version it shipped
    with, so the day a table is added an installed copy would deny a table that
    exists. That is the worst kind of refusal: confident and wrong. The site
    publishes the list beside the tables themselves, generated from the
    directory, so the answer is always the one the site can actually serve.

    Read only when a name has already failed, so the cost falls on the error
    path and never on a plot. Returns nothing rather than failing, because a
    diagnostic that can itself fail is not a diagnostic.
    """
    try:
        with urllib.request.urlopen(f"{BOOK_DATA_URL}tables.txt") as response:
            body = response.read().decode("utf-8")
    except Exception:
        return []
    return [line.strip() for line in body.splitlines() if line.strip()]


def _edit_distance(a, b):
    """Levenshtein distance, two-row variant — the engine's, in Python."""
    previous = list(range(len(b) + 1))
    for i, ca in enumerate(a, start=1):
        current = [i]
        for j, cb in enumerate(b, start=1):
            current.append(min(previous[j] + 1, current[j - 1] + 1,
                               previous[j - 1] + (ca != cb)))
        previous = current
    return previous[len(b)]


def _nearest_table(name, known):
    """The closest name, or ``None``.

    The rule is the engine's, which suggests a color the same way: within two
    edits, and fewer edits than the candidate has letters, so a short name
    cannot match everything. Deliberately conservative — a wrong suggestion
    sends the reader to a second wall, which is worse than the chapter.
    """
    lower = name.strip().lower()
    close = [(_edit_distance(lower, k), k) for k in known]
    close = [(d, k) for d, k in close if d <= 2 and d < len(k)]
    return min(close)[1] if close else None


def _unknown_table(name, known):
    """What to say about a name the site does not have.

    A near-miss is named on its own, because it is the whole answer. Without one
    the chapter is the answer, and the full list of names is not printed here:
    the engine declines a color the same way, naming the one candidate or
    pointing at the vocabulary, never reciting it.
    """
    near = _nearest_table(name, known)
    if near is not None:
        return f'gog: there is no table called "{name}". Did you mean "{near}"?'
    return (f'gog: there is no table called "{name}". The table names are '
            f"listed in the book's data chapter: {BOOK_DATA_CHAPTER}")


def _unreachable(name):
    """The site answered nothing at all — a different problem, said differently.

    Kept apart from the unknown-name refusal because the two ask opposite things
    of the reader: one is a name to correct, the other is a connection to check.
    Telling someone their table does not exist when the network is down is the
    confidently-wrong refusal this whole path exists to avoid.
    """
    return (f'gog: could not reach the book\'s data site to read "{name}". '
            f"The tables are fetched from {BOOK_DATA_URL}, so this needs a "
            "network connection.")


def _columns(rows, text=()):
    """Turn a list of CSV row dicts into columns, with the right types.

    A CSV is text, so every value arrives as text. A column becomes numbers when
    every value in it parses as one, ``True`` and ``False`` when every value is
    ``TRUE`` or ``FALSE`` (see ``_logical``), and stays text otherwise. In a column of
    numbers an empty cell or ``NA`` is a missing value, as R's ``read.csv`` reads
    it; either one turned the whole column into text. Naming a column in ``text``
    keeps it text no matter what it looks like.
    """
    table = {}
    for key in rows[0]:
        values = [row[key] for row in rows]
        if key in text:
            table[key] = values
            continue
        try:
            table[key] = [None if _missing(value) else float(value)
                          for value in values]
        except ValueError:
            table[key] = _logical(values)
    return table


# The four spellings R's ``read.csv`` reads as a logical value, matched whole.
_LOGICAL = {"TRUE": True, "FALSE": False, "T": True, "F": False}


def _logical(values):
    """A column of TRUE and FALSE as Python's own ``True`` and ``False``, or the
    column unchanged.

    R's ``read.csv`` makes the same column R's ``TRUE`` and ``FALSE``, so each
    language reads a yes-or-no column as its own true and false (ruled
    2026-12-03). The cells R accepts are ``TRUE``, ``FALSE``, ``T`` and ``F``,
    with a blank cell or ``NA`` missing; ``true`` or ``TRUE `` keeps the column
    text there, and here.
    """
    if all(_missing(value) or value in _LOGICAL for value in values):
        return [None if _missing(value) else _LOGICAL[value] for value in values]
    return values


def _missing(value):
    """What R's ``read.csv`` reads as missing in a column of numbers: a blank
    cell, which a cell of nothing but spaces also is, and ``NA``, which R writes
    for one. ``NA`` is matched whole: R does not trim it, so `` NA `` makes a
    column text there, and it does here."""
    return value == "NA" or value.strip() == ""


def gog_table(name, text=()):
    """Read one of the example tables from gog's online manual.

    Fetches a table published beside gog's manual and returns it ready to
    plot. The tables are not shipped with the package; they are read from the
    manual's site, so this needs a network connection. The full list of names
    is in the manual's chapter on these tables, "The book's data":
    https://psychometrician.github.io/gog-book/book-data.html

    A column whose every value reads as a number comes back as numbers. A
    column whose every value is `TRUE` or `FALSE` comes back as Python's own
    `True` and `False`, as R reads the same file. Any other column comes back
    as text. In a column of numbers or of `True` and `False`, an empty cell or
    `NA` is a missing value, `None`.

    Parameters
    ----------
    name : str
        The table's name without the extension, such as "gapminder_2007".
        A name the site does not have is refused, with the nearest name when
        there is one.
    text : str, or list or tuple of str, optional
        More columns to keep as text. A CSV file stores every value as
        characters and records no type, so a column of 01, 02, 03 would come
        back as the numbers 1, 2, 3. The manual lists, for its own tables, the
        columns that are text, the declared order of each categorical
        column, and the columns of dates, and `gog_table()` applies them
        without this argument, so the name alone reads a table as the manual
        draws it.

    Returns
    -------
    dict
        The table: each column's name, with a list of its values. Pass it to
        `data()`.

    Examples
    --------
    Shown here and not run, because it fetches a table over the network.

    >>> gapminder_2007 = gog_table("gapminder_2007")  # doctest: +SKIP
    >>> p = (data(gapminder_2007) + point  # doctest: +SKIP
    ...      + x(col.gdp, scale="log") + y(col.life))
    """
    if not isinstance(name, str):
        raise GogError(
            "gog: `gog_table()` takes one table name, as in "
            '`gog_table("gapminder_2007")`. The names are listed in the '
            "book's data chapter."
        )
    # One name on its own is a column, not the letters of one: `key in "session"`
    # matched any column whose name is part of that word.
    if isinstance(text, str):
        text = (text,)
    if not isinstance(text, (list, tuple, set, frozenset)) or not all(
        isinstance(column, str) for column in text
    ):
        raise GogError(
            "gog: `gog_table(name, text=)` takes the names of columns to keep as "
            'text, as in `gog_table("sessions", text=("session",))`.'
        )
    # A misspelt name is the commonest mistake this function has, and until the
    # refusal below it was answered by whichever words the host language happened
    # to use for a failed request. Python said `HTTPError`, which names neither
    # the table nor the fix, and which `except GogError` does not catch — so a
    # session that wraps the grammar's refusals missed this one entirely.
    try:
        with urllib.request.urlopen(f"{BOOK_DATA_URL}{name}.csv") as response:
            body = response.read().decode("utf-8")
    except urllib.error.HTTPError as error:
        if error.code == 404:
            raise GogError(_unknown_table(name, _table_names())) from None
        raise GogError(_unreachable(name)) from error
    except urllib.error.URLError as error:
        raise GogError(_unreachable(name)) from error
    reader = csv.DictReader(body.splitlines())
    rows = list(reader)
    _unknown_text(name, text, list(reader.fieldnames or []), "text=")
    # The columns kept as text: any the caller names, and the ones the manual
    # lists for this table. Only the caller's are checked against the table.
    types = _published_types(name)
    keep = list(dict.fromkeys(list(text) + [fields[1] for fields in types]))
    return _apply_column_types(_columns(rows, keep), types)


# The columns of the manual's own tables whose type a CSV cannot record. A CSV
# stores every value as characters and records no type, no category order and no
# date, so a table read from one is not the table the manual drew: `gm_eras`'s
# `era` ("1957", "2007") came back as numbers and a facet on it was refused,
# `nightingale`'s months fell into row order, and dates came back as text. The
# manual publishes beside its tables what it declares about their columns
# (`column-types.txt`, generated from the code it reads its own tables with), and
# `gog_table()` applies it, so the name alone reads a table as the manual draws
# it. One line per column, separated by tabs: the table, the column, the kind,
# and for an `order` its levels. A kind this version does not know is passed over,
# so the list can grow without breaking an installed copy. Read once a session; a
# list that cannot be reached counts as empty, and `text=` still works.
_COLUMN_TYPES = None
_KNOWN_KINDS = ("text", "order", "date", "datetime")


def _published_types(name):
    global _COLUMN_TYPES
    if _COLUMN_TYPES is None:
        try:
            with urllib.request.urlopen(f"{BOOK_DATA_URL}column-types.txt") as response:
                _COLUMN_TYPES = response.read().decode("utf-8").splitlines()
        except Exception:
            return []
    return _types_for(_COLUMN_TYPES, name)


def _types_for(lines, name):
    """The lines listed for one table whose kind this version knows, as fields."""
    found = []
    for line in lines:
        fields = line.rstrip("\r").split("\t")
        if len(fields) >= 3 and fields[0] == name and fields[2] in _KNOWN_KINDS:
            found.append(fields)
    return found


def _text_columns(lines, name):
    """Every column a table's lines name, read as text first: a label written as
    a number has to arrive as written before it can be ordered, and a date is
    parsed from its text."""
    return list(dict.fromkeys(fields[1] for fields in _types_for(lines, name)))


class _Ordered(list):
    """A column with a declared category order, read the way a pandas
    `Categorical` Series is read (its `.cat.categories`), so `gog_table()` can
    return the manual's order without pandas."""

    class _Cat:
        def __init__(self, categories):
            self.categories = categories

    def __init__(self, values, categories):
        super().__init__(values)
        self.cat = _Ordered._Cat(list(categories))


def _apply_column_types(table, types):
    """The declared order, and the dates, applied once the table is read. An
    empty cell is a missing value, as the manual reads it."""
    for fields in types:
        column, kind = fields[1], fields[2]
        if column not in table or kind == "text":
            continue
        values = [None if v in (None, "") else v for v in table[column]]
        if kind == "order":
            table[column] = _Ordered(values, fields[3:])
        elif kind == "date":
            table[column] = [None if v is None else date.fromisoformat(v) for v in values]
        elif kind == "datetime":
            table[column] = [None if v is None else datetime.fromisoformat(v) for v in values]
    return table


def _unknown_text(name, text, columns, spelled):
    """A column named in `text` that the table does not have was a typo with no
    consequence anyone could see: the column it meant came back as numbers, the
    way it would have with no `text` at all. The same sentence in all four
    bindings; only the spelling of the argument inside the backticks differs."""
    missing = list(dict.fromkeys(column for column in text if column not in columns))
    if not missing:
        return

    def quoted(names):
        return ", ".join(f"`{n}`" for n in names)

    which = (", which is not a column of that table. " if len(missing) == 1
             else ", which are not columns of that table. ")
    raise GogError(
        f'gog: `gog_table("{name}", {spelled})` names {quoted(missing)}{which}'
        f"Its columns are {quoted(columns)}."
    )
