#!/usr/bin/env bash
#
# Publish the rendered book to https://psychometrician.github.io/gog-book/,
# the English book at the root and the Korean edition under `ko/`.
#
# The site repository holds *only* the rendered HTML. The book's sources live in
# the main repository beside the engine, and stay there: every plot is drawn by
# `gog-cli` at render time, so one engine change invalidates every page at once.
# Splitting them would turn that into a version-matching problem.
#
# Two things this script exists to get right, both of which have bitten before:
#
#   * `cargo test` passing does not mean `target/release/gog-cli` was rebuilt.
#     Every plot in the book is drawn by that binary, so the build is explicit.
#   * `quarto render` exits 0 with broken links, and warns with `WARN:` rather
#     than `warning:`. The exit code proves nothing, so the log is graded.
#
# Usage:  book/publish.sh                 render, verify, publish
#         book/publish.sh --dry           render and verify, but do not push
#         book/publish.sh --publish-only  verify an existing render and publish it
#
# `--publish-only` skips the build and the render. Every check below still runs,
# so it cannot publish an unverified tree; it exists for the case where a render
# has just been graded by hand and repeating it would cost twenty minutes.

set -euo pipefail

# rustup and quarto only edit an interactive shell's profile.
export PATH="$HOME/.cargo/bin:$PATH"

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BOOK="$REPO_ROOT/book"
STAGE="$(dirname "$REPO_ROOT")/gog-book-site"
REMOTE="https://github.com/psychometrician/gog-book.git"
LOG="$BOOK/.publish-render.log"

DRY_RUN=0
SKIP_RENDER=0
case "${1:-}" in
  --dry)          DRY_RUN=1 ;;
  --publish-only) SKIP_RENDER=1 ;;
  "")             ;;
  *)              echo "publish: unknown option $1" >&2; exit 1 ;;
esac

say() { printf '\n\033[1m==> %s\033[0m\n' "$1"; }
die() { printf '\n\033[31mpublish: %s\033[0m\n' "$1" >&2; exit 1; }

# --------------------------------------------------------------------------
# A running `quarto preview` does not matter here. The render works on a copy of
# `book/` in a temporary folder and writes into `_publish/`, which a preview
# never touches. It used to write into `_book/`, where a preview moved files out
# from under it.

if [[ $SKIP_RENDER -eq 1 ]]; then
  say "Skipping the build and render (--publish-only)"
else

# --------------------------------------------------------------------------
say "Building the engine"
# The book shells out to this binary once per plot, roughly 700 times.
cargo build --release -p gog-cli --manifest-path "$REPO_ROOT/Cargo.toml"
[[ -x "$REPO_ROOT/target/release/gog-cli" ]] || die "gog-cli did not build"

# --------------------------------------------------------------------------
say "Rendering the English book and the Korean edition to HTML"
# The *whole* book, never a subset: one engine change invalidates every plot at
# once, but Quarto tracks .qmd dependencies rather than the binary. Both
# editions, always: the site is replaced whole, so an English-only publish would
# take the Korean pages down.
#
# The script keeps the HTML format only, which is also what keeps the PDF off
# the public site. Quarto links a download only for a format it finds rendered,
# and the free edition is HTML while print is the publisher's.
#
# `--publish` merges `_quarto-publish.yml` over the config, which is where the
# footer's reader count lives. Every route that builds the real site passes it,
# this one and the workflow both, or a laptop publish quietly ships a book with
# no counter on it.
cd "$REPO_ROOT"
set +e
Rscript book/i18n/render-editions.R --publish 2>&1 | tee "$LOG"
RENDER_STATUS=${PIPESTATUS[0]}
set -e
[[ $RENDER_STATUS -eq 0 ]] || die "render-editions.R exited $RENDER_STATUS"

# --------------------------------------------------------------------------
say "Grading the render log"
# The usual advice for reading a render by eye is the broad grep
# `-inE "warn|error|unable|cannot|fail|not found"`. That is right for a human and
# wrong for an automatic gate *on this book*, which is largely about refusals: it
# has 138 `error: true` chunks, so the words appear in ordinary healthy output.
#
# Quarto's own markers are what a gate can trust. It writes `ERROR:` and `WARN:`
# at the start of a line — note `WARN:`, not `warning:` — and a stack trace when
# it dies. That is what caught the `rename` race on the first run of this script.
if grep -nE "(^|\[[0-9;]*m)(ERROR|WARN):|^Stack trace:" "$LOG"; then
  die "the render log has complaints (above) — read them before publishing"
fi
echo "log is clean"

fi  # end of the build-and-render block

# --------------------------------------------------------------------------
# From here down, every mode runs the same checks. `--publish-only` skips the
# work above, never this.
say "Checking the rendered output"
[[ -f "$BOOK/_publish/index.html" ]] || die "_publish/index.html is missing"

# The placeholder repo-url shipped "Edit this page" buttons pointing at a repo
# that never existed. Never again, and this is the check that says so.
if grep -rq "your-org" "$BOOK/_publish/"; then
  die "the placeholder repo-url 'your-org' is still in the rendered output"
fi

# A PDF in _publish/ means Quarto will offer the whole book as a download.
if find "$BOOK/_publish" -name '*.pdf' -print -quit | grep -q .; then
  die "a PDF is in _publish/ — it would appear as a download link on the free site"
fi

grep -q "site_libs" "$BOOK/_publish/index.html" \
  || die "index.html does not reference site_libs — the render looks wrong"

# The turnable cube, checked the same three ways `book.yml` checks it, because a
# book published from a laptop and a book published by CI should have to clear
# the same bar. Every one of these fails quietly: the reader loses the
# interactivity and the page still looks finished.
[[ -f "$BOOK/_publish/gog.wasm" ]] \
  || die "_publish/gog.wasm is missing — 3-D plots would not turn.
  Build it:  cargo build --release --target wasm32-unknown-unknown --manifest-path gog-wasm/Cargo.toml"
[[ -f "$BOOK/_publish/interactive.js" ]] \
  || die "_publish/interactive.js is missing — 3-D plots would not turn"

# The chapters have to have *asked* for it. If the engine was absent when the
# render ran, `R/copy-assets.R` says so and the book renders static — correct for
# a checkout, wrong for a publish.
grep -q 'mount("gog-' "$BOOK/_publish/space.html" \
  || die "space.html has no interactive plots — the engine was missing at render time"

# And asked by URL. Unset, the bindings carry the engine inside every plot as
# base64: right for a notebook, and about 1.1 MB per page here.
if grep -q "data:application/wasm" "$BOOK/_publish/space.html"; then
  die "the engine is inlined per plot — R/setup.R should point at the shared copy"
fi

# The Korean edition, checked as `book.yml` checks it. Each of these leaves the
# English site looking finished, so nothing above would notice one.
while IFS= read -r page; do
  ko="$BOOK/_publish/ko/${page%.html}.ko.html"
  [[ -f "$ko" ]] || die "$ko is missing — the page has no Korean edition"
done < <(cd "$BOOK/_publish" && find . -name '*.html' -not -path './ko/*' -not -path './site_libs/*')
[[ -f "$BOOK/_publish/ko/index.html" ]] \
  || die "_publish/ko/index.html is missing — the edition's own address would be a 404"
for asset in gog.wasm interactive.js view.js; do
  [[ -f "$BOOK/_publish/ko/$asset" ]] || die "_publish/ko/$asset is missing"
done
grep -q 'mount("gog-' "$BOOK/_publish/ko/space.ko.html" \
  || die "ko/space.ko.html has no interactive plots"
# The links between the two carry the site's address. One that starts at the
# domain's root finds no page, since the book is in a folder.
grep -q 'href="https://psychometrician.github.io/gog-book/ko/map.ko.html"' "$BOOK/_publish/map.html" \
  || die "map.html does not link to its Korean page"
grep -q 'href="https://psychometrician.github.io/gog-book/map.html"' "$BOOK/_publish/ko/map.ko.html" \
  || die "ko/map.ko.html does not link to its English page"

echo "output looks right ($(du -sh "$BOOK/_publish" | cut -f1))"

if [[ $DRY_RUN -eq 1 ]]; then
  say "Dry run — stopping before publish"
  exit 0
fi

# --------------------------------------------------------------------------
say "Staging the site"
# The staging tree is rebuilt from nothing each time and pushed as **one commit
# with no parent**, replacing whatever was there. The public repository is a
# freshly generated site and nothing else: no development history, no record of
# what changed between publishes, one commit on one branch forever.
#
# Three reasons, and any one of them would be enough. The author asked for it.
# History of generated output answers no question a reader has. And a fresh
# history is what pins the repository at ~25 MB — every engine change rewrites
# every inlined SVG, so an accumulating history would add a near-complete copy
# of the whole site per publish.
[[ "$(basename "$STAGE")" == "gog-book-site" ]] || die "refusing to remove $STAGE"
rm -rf "$STAGE"
mkdir -p "$STAGE"

rsync -a --exclude '.git' "$BOOK/_publish/" "$STAGE/"

# Required. The output contains `site_libs/`, and GitHub Pages runs Jekyll by
# default, which strips underscore-prefixed paths. Without this file every
# stylesheet and script 404s and the site serves unstyled.
touch "$STAGE/.nojekyll"

cp "$BOOK/LICENSE.md" "$STAGE/LICENSE.md"

# --------------------------------------------------------------------------
say "Publishing"
SOURCE_REV="$(git -C "$REPO_ROOT" rev-parse --short HEAD)"
if ! git -C "$REPO_ROOT" diff --quiet -- book/; then
  SOURCE_REV="$SOURCE_REV+dirty"
fi

cd "$STAGE"
git init -q -b main
git add -A

# The message carries a date and nothing else. It used to name the monorepo
# revision the render came from, which was the one thing in the public repository
# pointing back at the private one — a commit that does not exist in any repo a
# reader can see. The provenance is still useful to the author, so it is printed
# to the terminal below instead of published.
git -c user.name="$(git -C "$REPO_ROOT" config user.name)" \
    -c user.email="$(git -C "$REPO_ROOT" config user.email)" \
    commit -q -m "gog: A Grammar of Graphics — $(date -u '+%Y-%m-%d')"
git remote add origin "$REMOTE"
git push -q --force origin main

# One commit, no parent, one branch — checked rather than assumed, because the
# whole point is that this cannot drift.
COMMITS="$(git rev-list --count HEAD)"
[[ "$COMMITS" == "1" ]] || die "the site commit has $COMMITS ancestors, expected 1"

say "Published"
echo "  source    $SOURCE_REV"
echo "  site      https://psychometrician.github.io/gog-book/"
echo "  repo      https://github.com/psychometrician/gog-book"
