# Changelog

## 0.0.4

- **Blocks.** A statement that assigns a block, gog's words joined with `+` or
  `*` and no table (`house <- theme("bw") + palette("okabe")`), or in
  JavaScript an array of them, is painted as a sentence is.

Its words, the settings each mark takes and the book's tables are those of
gog 0.6.8, which adds the word `standard_error`, the setting `background` on
`text`, and ten tables.

## 0.0.3

Completion: as you write a plot, the editor suggests what only gog can know.

- **Columns.** The list offers the columns of the table named by the nearest
  `data()` before the cursor. In R a column goes inside a channel (`x(`,
  `facet(`, …), in Python and JavaScript after `col.`, and in Julia after
  `:`. A plot joined later (`p + color(`) uses the table of the statement that
  made it. In Positron, the columns and their types come from the running R or
  Python session; the extension only reads what the Variables pane shows. They
  also come from `gog_table("…")` for the book's tables, and from the first
  line of a file read with a path written in the code, such as
  `read.csv("data/cars.csv")`. A name that is not an ordinary name in the
  language is written as the language needs it (`` `life exp` ``,
  `col["life exp"]`, `Symbol("life exp")`).
- **`style()` settings,** in Python and Julia: only the settings the mark
  before `style(` takes, with their values listed.
- **Setting values,** in R, Python and Julia: inside the quotes, the values the
  mark takes, so `pattern = "` offers the fill textures after `bar` and the
  dashes after `line`.
- **The book's tables,** inside `gog_table("`, each with its columns.
- A new setting, `gog.completion.enabled`, turns all of this off.

Its words, the settings each mark takes and the book's tables are those of
gog 0.6.6, which adds the words `contour` and `floor`, the `edge` setting
`two_way`, and five tables.

## 0.0.2

The same extension as 0.0.1, with the same words (those of gog 0.6.5). It is
the first version on Open VSX, the registry Positron installs from, where the
number 0.0.1 can no longer be used.

## 0.0.1

First release. Colors gog sentences in R, Python, Julia and JavaScript files,
in Quarto, R Markdown and Markdown code chunks, and in notebook cells, with the
book's inks and the vocabulary of the kernel table in gog's book. Its words
are those of gog 0.6.5. When the pointer rests on a colored word, the hover
adds a link to the place in gog's book that teaches it.
