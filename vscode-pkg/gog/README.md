# gog for VS Code and Positron

This extension colors [gog](https://psychometrician.github.io/gog-book/) plot code
in your editor the same way the gog book colors it, and suggests the columns
of the table a plot names as you type. Each kind of word gets one ink, and
it's the same ink in all four languages:

![A gog sentence in R, Python, Julia and JavaScript, colored by kind](images/four-languages.png)

| Ink | Kind | Words |
|---|---|---|
| green | sources | `data` `query` |
| orange | marks | `point` `line` `bar` `area` … |
| blue | channels | `x` `y` `color` `size` … |
| purple | transforms | `bin` `smooth` `count` `stack` … |
| gray | scales, spaces, settings, labels, facets, selections, cards | `log` `polar` `style` `title` `facet` `brush` `card` … |
| bold | JavaScript's operator words | `plot` `layer` `across` `down` `beside` `below` |

The colors are added on top of your editor's normal highlighting, so R,
Python, Julia and JavaScript still show their usual colors, error underlines
and hover help.

To learn gog, read the [gog book](https://psychometrician.github.io/gog-book/).
If you prefer to learn by watching, [gog on YouTube](https://www.youtube.com/@gogmanager)
has video lectures and short videos with tips.

## Where it colors

- `.R`, `.py`, `.jl`, `.js` and `.ts` files
- code chunks in Quarto (`.qmd`), R Markdown (`.Rmd`) and Markdown files
- Jupyter notebook cells

What you type in Positron's Console pane is not colored, and neither is a
terminal.

Only gog code is colored. gog's words are ordinary English words (`title`,
`count`, `text`, `group`), so the extension colors a statement only when it
names a table with `data(` or `query(`, or when it combines a plot you
assigned earlier using `+`, `*`, `|` or `/`:

```r
p <- data(gm) + point + x(gdp) + y(life)   # colored
p + title("Health and wealth")             # colored: joins the plot p
labs(title = "count")                      # plain: not gog
total <- sum(count)                        # plain: not gog
data(iris)                                 # plain: base R loading a dataset
```

In a JavaScript or TypeScript file, a word is gog's only when the file imports
it from `grammar-of-graphics`, so a file that does not import gog stays plain.
In a notebook, an import in one cell counts for all of them.

Strings and comments are never colored. Neither are column names written
with `col.` (Python and JavaScript) or `:` (Julia), or argument names like
`color` in `style(color = "red")`. A variable that happens to share a gog
word, such as `x <- data(df) + point`, is also left plain. Prefixes like
`gog::point`, `gog.point`, `GrammarOfGraphics.point`, or an alias from
`import gog as g`, are colored like the bare word.

## A link to the book

When the pointer rests on a colored word, the help your language already
shows gains one line with a link to the place in the
[gog book](https://psychometrician.github.io/gog-book/) that teaches the word:

> gog mark · [read about `point` in the gog book](https://psychometrician.github.io/gog-book/marks/point.html)

A mark links to its chapter, and most other words link to their section, such
as `bin` to its section in Transforms. A word that is not colored, such as the
`sum` in `total <- sum(count)`, gets no link.

## Completing a sentence

Your language's own tools already complete gog's words, such as `point` and
`color`, and show their help. The extension adds what those tools cannot
know: the names of the table a plot uses.

**Columns.** Where a column goes, the list offers the columns of the table
named by the nearest `data()` before the cursor:

```r
gm <- gog_table("gapminder_2007")
p <- data(gm) + point + x(          # offers country, continent, year, life, …
p + color(                          # the same columns: p's table
```

In R a column goes inside a channel, such as `x(` or `facet(`. In Python and
JavaScript it goes after `col.`, and in Julia after `:`. A name that is not
an ordinary name in your language is written for you the way your language
needs it: `` `life exp` `` in R, `col["life exp"]` in Python and JavaScript,
and `Symbol("life exp")` in Julia.

The columns come from one of three places, tried in this order:

1. **The running session, in Positron.** If a table with that name exists
   in your R or Python session, its columns are shown with their types, as
   in Positron's Variables pane. The extension only reads what that pane
   shows. It never runs code and never starts a session. A notebook reads
   its own session. While the session is busy, the list shows the columns
   from the last time the table was read.
2. **The book's tables.** For a table read with `gog_table("…")`, its columns
   come with the extension.
3. **A file your code reads.** For a table read from a file named in the
   code, such as `read.csv("data/cars.csv")`, `pd.read_csv(…)` or
   `CSV.read(…)`, the columns are read from the file's first line. The file
   is looked for beside the document and in the workspace folders.

In VS Code, which has no session to read, the second and third places are
used.

**`style()` settings.** In Python and Julia, typing inside `style(` lists only
the settings that the mark before it takes. For example, `caps` is not
offered after `point`, because gog refuses it on a point. In R and
JavaScript, your language's tools already list the settings.

**Setting values.** Inside the quotes of a setting with a fixed set of
values, such as `pattern = "`, the list offers the values that this mark
takes. After `bar` that is the fill textures, and after `line` the dashes.
This works in R, Python and Julia. In JavaScript, your language's tools
already list them.

**The book's tables.** Inside `gog_table("`, the list offers the names of the
book's tables, each shown with its columns.

## Settings

| Setting | Default | |
|---|---|---|
| `gog.highlight.enabled` | `true` | Turn the coloring on or off. The command **gog: Toggle gog highlighting** does the same. |
| `gog.highlight.bold` | `true` | Draw gog's words slightly heavier, as the book does. |
| `gog.highlight.maxFileSize` | `1000000` | Skip files longer than this many characters. |
| `gog.hover.enabled` | `true` | Add the link to the book when the pointer rests on a gog word. |
| `gog.completion.enabled` | `true` | Suggest columns, `style()` settings and values, and the book's tables. |

The inks are theme colors with light and dark defaults taken from the book.
You can change any of them in your settings:

```json
"workbench.colorCustomizations": {
  "gog.mark": "#d9480f",
  "[Default Dark Modern]": { "gog.channel": "#74c0fc" }
}
```

The color ids are `gog.table`, `gog.mark`, `gog.channel`, `gog.transform`,
`gog.refine` and `gog.operator`.

## Where the words come from

The vocabulary is read from the kernel table in the book
(`book/grammar.qmd`), the same table the book's HTML and PDF highlighters
read. The book's tables and their columns are read from `book/data`. The
settings `style()` takes on each mark, and their values, are read from gog's
engine (`gog-cli --rules`). This is the same table the engine uses to refuse
a setting, so the list never offers one that gog would refuse. The links come from the book too: `scripts/vocabulary.mjs` names the
chapter or section for each word, and finds each section in the book's
chapters. `npm run vocabulary` regenerates `src/vocabulary.json` after the
table or one of those sections changes, and `npm test` fails if the two
differ. The test suite also checks the extension against every code chunk in
the book, and requires it to color each one exactly as the book does, apart
from the listed exceptions.

## Building

```sh
npm test              # unit tests, plus the book checks when run inside the repository
npm run package       # writes gog-<version>.vsix
```

To install a `.vsix`, run **Extensions: Install from VSIX…** from the
Command Palette in VS Code or Positron. Positron installs extensions from
[Open VSX](https://open-vsx.org), so a release goes to both the VS Code
Marketplace (`npx @vscode/vsce publish`) and Open VSX (`npx ovsx publish`).
