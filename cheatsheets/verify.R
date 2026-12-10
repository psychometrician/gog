# cheatsheets/verify.R: the sheet's code, run in all four languages
#
# Sourced by build.R under `--verify`. Two checks, on the code each edition
# shows:
#
#   * Every card is drawn in Python, Julia and JavaScript, and its SVG is
#     compared with R's, byte for byte.
#   * Every other piece of translated code is evaluated in its language, so a
#     spelling a binding does not accept stops here and not in a reader's hands.
#
# It needs what the three parity harnesses need: python3, node, and julia with
# the `test/book_parity` project instantiated.

# Beside R's own temporary folder, not inside it, so the files outlive this
# run when something differs and has to be read.
work <- file.path(dirname(tempdir()), paste0("gog-cheatsheet-verify-", Sys.getpid()))
unlink(work, recursive = TRUE)
dir.create(work)
cli <- file.path(root, "target", "release", "gog-cli")
Sys.setenv(GOG_CLI_PATH = cli)

# The tables the cards draw from, as columns, for the other three to read.
used <- unique(unlist(lapply(examples, function(e)
  regmatches(e$sentence, gregexpr("(?<=data\\()[A-Za-z_0-9]+", e$sentence, perl = TRUE))[[1]])))
for (name in used) {
  frame <- get(name, tables)
  frame[] <- lapply(frame, function(col) if (is.factor(col)) as.character(col) else col)
  writeLines(jsonlite::toJSON(as.list(frame), digits = NA, auto_unbox = FALSE),
             file.path(work, paste0(name, ".json")))
}

# R's own drawings, and R's own fragments.
assign("p", eval(parse(text = "data(gm) + point + x(gdp) + y(life)"), tables), tables)
reference <- vapply(examples, function(e)
  trimws(paste(suppressMessages(suppressWarnings(render_svg(eval(parse(text = e$sentence), tables)))),
               collapse = "\n")), character(1))

# A piece of code that is not a whole sentence is tried inside one: after a
# table in R, Python and Julia, where `+` needs a plot on its left, and as a
# list of arguments in JavaScript, which the runner brackets.
in_a_sentence <- function(piece, lang) {
  if (lang == "javascript" || grepl("^(data\\(|p |\\()", piece)) piece
  else c(piece, paste0("data(gm) + ", piece))
}

# A card at the size the sheet draws it. JavaScript has no parentheses to put
# around a sentence, so there the size is one more argument, the last.
sized <- function(e, lang) {
  if (lang != "javascript") return(spell(e$sentence, lang))
  js <- spell(e$bare, lang)
  paste0(substr(js, 1, nchar(js) - 1), ", theme({ width: ", e$w, ", height: ", e$h, " }))")
}

jobs <- function(lang) {
  cards <- lapply(seq_along(examples), function(k)
    list(id = paste0("card", k), code = sized(examples[[k]], lang), draw = TRUE,
         tries = list(sized(examples[[k]], lang))))
  pieces <- unique(unlist(fragments[[lang]]))
  c(cards, lapply(seq_along(pieces), function(k)
    list(id = paste0("piece", k), code = pieces[k], draw = FALSE,
         tries = as.list(in_a_sentence(pieces[k], lang)))))
}

runners <- list(
  python = function(file) system2("python3", stderr = FALSE, c(shQuote(file.path(here, "verify", "run.py")),
                                               shQuote(root), shQuote(work), shQuote(file))),
  julia = function(file) system2("julia", stderr = FALSE, c(
    paste0("--project=", shQuote(file.path(root, "jl-pkg", "GrammarOfGraphics", "test", "book_parity"))),
    shQuote(file.path(here, "verify", "run.jl")), shQuote(work), shQuote(file))),
  javascript = function(file) system2("node", stderr = FALSE, c(shQuote(file.path(here, "verify", "run.mjs")),
                                                shQuote(root), shQuote(work), shQuote(file))))

cat("\nVerifying the other three languages\n")
problems <- 0
# R's fragments first: each is evaluated as written.
for (piece in unique(unlist(fragments[["r"]]))) {
  said <- NULL
  for (attempt in in_a_sentence(piece, "r")) {
    said <- tryCatch({ eval(parse(text = attempt), tables); NULL },
                     error = function(e) conditionMessage(e))
    if (is.null(said)) break
  }
  if (!is.null(said)) { problems <- problems + 1; cat("  R:", piece, "\n     ", said, "\n") }
}
for (lang in names(runners)) {
  todo <- jobs(lang)
  file <- file.path(work, paste0(lang, ".json"))
  writeLines(jsonlite::toJSON(todo, auto_unbox = TRUE), file)
  # The engine's notes about small pictures were read when R drew them.
  out <- file.path(work, lang); dir.create(out)
  status <- runners[[lang]](file)
  same <- 0; drawn_n <- 0; ran <- 0
  for (job in todo) {
    err <- file.path(out, paste0(job$id, ".err"))
    if (file.exists(err)) {
      problems <- problems + 1
      cat("  ", LANGUAGES[[lang]], ": ", job$code, "\n      ",
          paste(readLines(err, warn = FALSE), collapse = "\n      "), "\n", sep = "")
      next
    }
    if (!job$draw) { if (file.exists(file.path(out, paste0(job$id, ".ok")))) ran <- ran + 1 else {
      problems <- problems + 1; cat("  ", LANGUAGES[[lang]], ": did not run: ", job$code, "\n", sep = "") }
      next }
    svg_file <- file.path(out, paste0(job$id, ".svg"))
    if (!file.exists(svg_file)) {
      problems <- problems + 1
      cat("  ", LANGUAGES[[lang]], ": no drawing for ", job$code, "\n", sep = ""); next
    }
    drawn_n <- drawn_n + 1
    got <- trimws(paste(readLines(svg_file, warn = FALSE), collapse = "\n"))
    k <- as.integer(sub("card", "", job$id))
    if (identical(got, reference[k])) same <- same + 1 else {
      problems <- problems + 1
      cat("  ", LANGUAGES[[lang]], ": drew a different picture for ", job$code, "\n", sep = "")
    }
  }
  cat(sprintf("  %-10s %d of %d cards identical to R's, %d other pieces of code ran\n",
              LANGUAGES[[lang]], same, length(examples), ran))
}
if (problems) {
  cat("  ", problems, " problem(s); the files are in ", work, "\n", sep = "")
  failed <- TRUE
} else unlink(work, recursive = TRUE)
