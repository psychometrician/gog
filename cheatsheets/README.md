# gog cheatsheets

One sheet, two pages, in four editions: the day-to-day grammar of gog in R,
Python, Julia and JavaScript.

| | PDF, to print | HTML, to read |
|---|---|---|
| R | [gog-cheatsheet-r.pdf](gog-cheatsheet-r.pdf) | [gog-cheatsheet-r.html](gog-cheatsheet-r.html) |
| Python | [gog-cheatsheet-python.pdf](gog-cheatsheet-python.pdf) | [gog-cheatsheet-python.html](gog-cheatsheet-python.html) |
| Julia | [gog-cheatsheet-julia.pdf](gog-cheatsheet-julia.pdf) | [gog-cheatsheet-julia.html](gog-cheatsheet-julia.html) |
| JavaScript | [gog-cheatsheet-javascript.pdf](gog-cheatsheet-javascript.pdf) | [gog-cheatsheet-javascript.html](gog-cheatsheet-javascript.html) |

The paper is US Letter, landscape.

## How the sheets are made

The sheet is written once, in [`src/sheet.html`](src/sheet.html), with every
example as an R sentence. [`build.R`](build.R) makes the four editions from it:

- **Every picture is drawn by the engine** from the code beside it. An example
  the engine refuses stops the build, so the sheet cannot show a sentence gog
  does not draw.
- **Every piece of code is spelled in each language** by the translators behind
  the book's language tabs, the ones the parity harnesses check for every
  sentence in the book.
- **Every word of the kernel is painted in the book's inks**, read from the
  kernel table in `book/grammar.qmd`.

The files:

| File | What it is |
|---|---|
| `src/sheet.html` | the one source: the sheet's text, and every example as an R sentence |
| `src/sheet.css` | the layout: US Letter landscape, four columns a page, the book's inks |
| `src/hex.png` | a small copy of the book's hex, for the header |
| `build.R` | draws, translates, paints, prints and measures the four editions |
| `verify.R`, `verify/run.py`, `verify/run.jl`, `verify/run.mjs` | run each edition's code in its own language |

A few lines are not translated but written by hand for each language, inside
`<only l="...">` blocks in the template: installing and loading, saving a plot,
JavaScript's facet rows, and the marginal plot. `--verify` does not run these,
so run them yourself after changing one.

```bash
cargo build --release -p gog-cli
Rscript cheatsheets/build.R            # HTML and PDF, all four
Rscript cheatsheets/build.R --html     # HTML only
Rscript cheatsheets/build.R --verify   # and run the code in the other three
```

The PDF is printed by headless Chrome; set `CHROME` to its path if the build
does not find it. The build also saves the first page of each PDF as a PNG in
`images/cheatsheets/`. The root README and the four package READMEs show these
pictures, each as a link to its PDF. This step needs `pdftoppm`, from poppler.
If `pngquant` is installed, it makes each picture about a third of its size. The build measures each page and fails if one holds more than
its four columns, so an edit that does not fit is reported, not cut off.

`--verify` runs what each edition shows in its own language. Every card is drawn
in Python, Julia and JavaScript and compared with R's drawing, byte for byte,
and every other piece of translated code is evaluated. It needs `python3`,
`node`, and `julia` with the `jl-pkg/GrammarOfGraphics/test/book_parity` project
instantiated.

## Editing the sheet

The template is HTML with a few tags of its own, described at the top of
`build.R`. A card is one line:

```html
<gog-ex t="mpg">bar * count + x(class) :: Rows in each category.</gog-ex>
```

The sentence is written without its table, `t` names the table, and the text
after `::` is the note. Tables are the book's, by the names `book/R/data.R`
gives them; `gm` and `years` are short names for `gapminder_2007` and `gm_all`.

Run the build after a new word reaches the kernel, and after any change to how
a plot is drawn: the pictures are drawings, not files.
