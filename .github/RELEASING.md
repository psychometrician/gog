# What a push does, and how a release is cut

**Every version number in this repository is a literal string typed into a file.**
Nothing in CI increments one, no bot invents one, and no registry assigns one. The
only thing automated about the numbers is a check that they *agree* — never that
they *move*.

This document says what each push starts, what only a tag can start, and where the
numbers live.

## A push to `main`

Two workflows here, and one service that is not here at all.

| What runs | When | What it publishes |
|---|---|---|
| `tests.yml` | every push to `main`, and every pull request | nothing |
| `book.yml` | a push to `main` touching `book/`, `gog-core/`, `gog-cli/`, `r-pkg/`, `py-pkg/`, or itself | the manual, in English and in Korean, to `psychometrician/gog-book` |
| **r-universe** | not a push to `main`: the `release` branch and a sync request (see *r-universe* below) | the R package, at the version in `DESCRIPTION` |

`tests.yml` has no path filter on purpose: the engine and the four bindings are one
grammar, so there is no change to any of them that cannot break another. Three jobs
— the engine's own tests, the four binding suites in a matrix, and the parity run
that draws every sentence in the manual from Python, JavaScript and Julia and
compares each against R.

`book.yml` does not list `js-pkg/` or `jl-pkg/`, and that is correct rather than an
oversight. The manual executes **R chunks only**; the JavaScript and Julia chapters
show syntax without running it, so a change confined to those bindings cannot alter
a rendered plot. The chapters themselves live under `book/`, so editing their prose
does trigger a rebuild.

The site is a single orphan commit force-pushed over whatever was there, published
cross-repository with a deploy key. The workflow takes a `concurrency` group so that
two pushes in quick succession do not race to be last.

**Every publish carries both editions**, the English book at the site's root and the
Korean one under `ko/`. The site is replaced whole, so a publish of English alone
would take the Korean pages down. `book/i18n/render-editions.R --publish` renders the
two into `book/_publish/`, and both the workflow and `book/publish.sh` run it. It
passes the site's address to the language links, because the book is served from a
folder of its domain: rendered without it, the links read `/ko/…` and find no page.
The job stops when an English page has no Korean page. It needs babelquarto 0.1.0,
which the script checks for. Rendering both took 21 minutes on a laptop, where English
alone takes about half of that.

### CI without publishing: a draft pull request

`tests.yml` runs on every pull request, and nothing publishes from one, so a draft
pull request runs every check, the Linux `installed` job included, and publishes
nothing. `book.yml` runs there only when the files that decide how the site is built
have changed (itself, `render-editions.R` and `_quarto-publish.yml`), and it leaves
out its last step, the publish. So a change to the build is tried once before the
push that publishes it. That matters whenever `main` holds work back. At 0.4.0, `main`
had held 208 commits back for eight days, so Linux CI had seen none of them, and two
R failures written a day or two earlier were found only by the release push. `.github/release --ci` pushes `HEAD` to the
`ci/preview` branch and opens the draft pull request, or reuses the open one. Run it
before a test round, and whenever `main` has held work back for more than a day.
The branch is public, as `main` is, so everything that applies to a commit on
`main` applies to it.

**A test can pass locally only because the browser engine was built there.**
CI's Python and Julia jobs have no `gog.wasm`, so the part of a test that runs
only without the browser engine runs only on CI. At 0.5.0, five tests treated a
`<script>` in a plot's block (the HTML a binding hands to a page) as proof of the
browser engine. Once every block carried the view's script, two of them failed
on CI and three passed for the wrong reason, while every local suite was green.
Decide by calling the binding's finder, never by reading the block:
`find_wasm_assets()` in R and Julia, `_find_wasm_assets()` in Python and
`findWasmAssets()` in JavaScript. After a change to the block, run the Python
and Julia suites once with
`gog-wasm/target/wasm32-unknown-unknown/release/gog_wasm.wasm` renamed, and run
Julia with an empty depot (`JULIA_DEPOT_PATH=$(mktemp -d)`): its finder falls
back to the published browser engine in the depot's artifacts, which CI does not
have.

## A push to `main` cannot publish a package

| Workflow | Trigger |
|---|---|
| `python-release.yml` → PyPI | `push: tags: ["py-v*"]` |
| `js-release.yml` → npm | `push: tags: ["js-v*"]` |
| `python-wheels.yml`, `js-packages.yml` | `workflow_call`, `workflow_dispatch`, and pull requests on their own paths |
| `TagBot.yml` | an `issue_comment` from `JuliaTagBot`, or `workflow_dispatch` |

The two `*-wheels`/`*-packages` files build artifacts and stop. A pull request runs
them so that a broken build is caught where it is cheap; only a tag sends anything
anywhere. They are the same jobs the release workflows call, unchanged, so what a
release uploads is what a pull request already proved buildable.

## The thirteen declarations

One number, written down thirteen times: eight files in four spellings, plus
five platform-package pins inside one of them.

```
r-pkg/gog/DESCRIPTION                    Version: X.Y.Z
py-pkg/gog/pyproject.toml                version = "X.Y.Z"
py-pkg/gog/gog/__init__.py               __version__ = "X.Y.Z"
js-pkg/gog/package.json                  "version": "X.Y.Z"
jl-pkg/GrammarOfGraphics/Project.toml    version = "X.Y.Z"
gog-core/Cargo.toml                      version = "X.Y.Z"
gog-cli/Cargo.toml                       version = "X.Y.Z"
gog-wasm/Cargo.toml                      version = "X.Y.Z"
```

The five pins are `js-pkg/gog/package.json`'s `optionalDependencies` — one per
platform engine package — and they carry the same number, so JavaScript alone
holds six of the thirteen. `.github/release` moves and checks all thirteen.

The R suite compares the eight files on every run and the JavaScript suite the
five pins, so a mismatch is caught by `tests.yml` on the push that introduces
it. Both release workflows repeat the comparison against the tag before
building anything.

**Two of the eight were missed once each, and for opposite reasons.**
`py-pkg/gog/gog/__init__.py` is what `gog.__version__` reports to a user;
`pyproject.toml` is what the wheel's metadata says. Those two disagreed through five
built wheels once, and no manifest check could see it, because every *manifest*
agreed. `gog-wasm/Cargo.toml` is a manifest, but it sits outside the Cargo
workspace, so every list that began by reading `Cargo.toml` walked past it. Nothing
publishes that crate, but `r-pkg/gog/.prepare` copies the whole of `gog-wasm/` into
the R source tarball, so the string travels to a user's disk regardless.

JavaScript checks **thirteen**: the eight above, plus the five platform packages
pinned in `optionalDependencies`. A platform package pinned away from the main
package's version is a dependency npm reports as *nothing* — it silently omits an
optional dependency it cannot resolve — so a user gets an install that succeeds and
a binding that cannot find its engine.

Three more files carry the number and are not checked, because a build rewrites
them: `Cargo.lock`, `gog-wasm/Cargo.lock`, and the parity harness's
`jl-pkg/GrammarOfGraphics/test/book_parity/Manifest.toml`. Nothing here builds with
`--locked`, so a stale entry compiles anyway, but `.prepare` ships two of the three
to R users. Regenerate them in the same commit as the bump; see *Cutting a release*.

Move all eight together or not at all.

## The four registries

### r-universe (R) — fed by the `release` branch, and by a button

**This section said "the only one a plain push reaches" until 2026‑09‑20, and that
had been false since 2026‑08‑28** — the day after this file was last edited. The
registry entry gained `"branch": "release"`, so a push to `main` now reaches
r-universe not at all. Anyone following the old text would push, see nothing move,
and have no reason to suspect the document.

The registry is a separate repository, `psychometrician/psychometrician.r-universe.dev`,
whose `packages.json` names this repository, the subdirectory, and the branch:

```json
[{ "package": "gog", "url": "https://github.com/psychometrician/gog",
   "subdir": "r-pkg/gog", "branch": "release" }]
```

**So a release pushes the branch and then asks for a sync:**

```bash
git push origin main:release
curl -s -X PATCH https://psychometrician.r-universe.dev/api/sync
```

The second line is what the ♻️ in the universe page's sidebar does
(`fetch('/api/sync', {method: "PATCH"})`), it needs no login, and it returns the
`html_url` of the run it starts. **Do not wait for the scheduled cycle.** A
universe's `sync.yml` has no schedule of its own; it is dispatched by a metajob at
`r-universe-org/control-room` that is meant to run hourly and does not. Measured on
2026‑09‑20, with nothing wrong and the job running normally, its four previous runs
were 5h13m, 4h37m, 2h38m and 2h45m apart. An earlier release lost days to this.

If you go looking for that button rather than using the endpoint: it is **not
labeled sync**. Its tooltip reads "Check for package updates", it sits in the
**Owner information** panel of the left sidebar beside the green *Last sync was OK*
check, and it is hidden until the sidebar's status call returns. Searching the page
for the word "sync" finds nothing.

It publishes at **exactly** the version in `DESCRIPTION`, records the commit it
built in `RemoteSha`, and replaces the previous build at the same number. There is
no review, no gate, and no increment.

**The consequence worth knowing before you rely on it:** because the number does not
move, an R user who has already installed `0.0.1` will not get your new commits from
`update.packages()`. R compares version numbers, and `0.0.1` is not newer than
`0.0.1`. They would need to force a reinstall.

The R convention for this is the fourth component — `0.0.1.9000`, `.9001`, and so on
for development builds, with three-component numbers reserved for real releases.
r-universe is built around that convention. Adopting it here means deciding whether
`DESCRIPTION` may drift from the other six (and relaxing the agreement test), or
whether all eight move together and Cargo and npm manifests carry development
numbers nobody is installing. That is a decision, not a default; nothing in the
current setup depends on it either way.

**The binaries are not uniform across platforms, and the gaps are silent.** What
r-universe builds is not what `install.packages()` reaches, and they differ by
platform:

* **macOS and Windows** get real binaries carrying the engine, and a plain
  `install.packages()` uses them. Windows binaries exist only for the R versions
  r-universe currently builds; below that range the same command falls back to a
  **source** install needing Rtools and Rust. Check the package actually appears
  in the index for every R version `DESCRIPTION` claims to support, because
  `Depends:` can promise a version no binary exists for.
* **Linux always installs from source** with the documented one-line command.
  `install.packages()` defaults to `type = "source"` there, and the plain
  repository URL serves only `/src/contrib`. Nothing rescues it: a
  distro-flavored User-Agent returns the same source entry. Linux binaries do
  exist, under `/bin/linux/<distro>-x86_64/<rver>/`, but reaching them takes a
  different `repos` value than the one users are handed.
* **A Linux binary is built against r-universe's own distro**, which can be far
  newer than any long-term-support release. Read the glibc floor of the bundled
  engine before recommending one. A binary needing a newer glibc than the user
  has installs cleanly and then fails at draw time, which reads as a broken
  package rather than a wrong download.

So "r-universe builds binaries for macOS, Windows and Linux, so nothing needs
Rust" is false as written. It was published in three files for weeks, and it was
a user on Ubuntu who found it. Verify a claim about installing by installing, on
the platform the claim names.

#### The failure that kept recurring, and the job that now catches it

**Four releases failed on r-universe after publishing** — 0.0.3 and 0.0.4 on an
unrendered `man/` page, 0.2.0 on a literal em dash in a diagnostic, 0.3.0 on a test
that reached for `target/release/gog-cli`. Every one was found on the build page
with the version already shipped, and every one had the same signature: **`source`
passes and every binary target fails.**

The cause was structural rather than careless. `tests.yml` ran the R suite from the
checkout, where the engine sits in `target/` and `GOG_CLI_PATH` points at it.
r-universe checks an *installed* package, which has neither, because `configure`
bundles the engine into `inst/bin/`. Anything that reaches for a build path, and
every check that reads installed files, was invisible here until too late.

`tests.yml`'s **`installed`** job now reproduces exactly those conditions: stage the
crates with `.prepare`, `R CMD build`, then `R CMD check` from a directory with no
`target/` above it and **`GOG_CLI_PATH` unset**. Unset rather than merely absent,
because a pre-flight script that exported it is what hid the last one — a local
`R CMD check` that sets the variable cannot fail the way r-universe fails, so it
reports clean and means nothing. It asserts on the status line rather than the exit
code, since `R CMD check` exits 0 on a WARNING. All four failures above would have
been caught at push time.

#### 0.4.0: two more causes, caught only because the release waited for CI

Neither reached r-universe, and how they were caught matters more than what they
were. A local `R CMD check`, run on macOS exactly the way the `installed` job runs
it, read **Status: OK** with the second one still in the tree.

- **A package the tests call and `DESCRIPTION` does not declare.** Two tests called
  `magrittr::` behind `requireNamespace()`. `R CMD check` warns under "checking for
  unstated dependencies in 'tests'" on every platform, because it reads the call
  instead of running it, so the skip does not help. The fix was to reach the same
  code without the package (bind `.` and call `data(.)`, which is all the pipe
  does), not to add a dependency.
- **A regular expression macOS compiles and Linux refuses.** A test found a number
  behind a lookbehind of variable length, `(?<=<circle cx="[0-9.]{1,12}" cy=")`. R
  on macOS carries a recent PCRE2 that accepts it. The Ubuntu runner's is older and
  stops with "lookbehind assertion is not fixed length", so the suite passed on the
  laptop and died on Linux, where most of r-universe's targets run. Capture with a
  group instead: `sub('<circle cx="[0-9.]+" cy="([0-9.]+)"', "\\1", hits)`.

**So a check on this machine is not the r-universe check.** It reproduces the
installed-package conditions and nothing about Linux. `main:release` is pushed
only once `tests.yml` is green at that exact commit, the `installed` job included,
and `.github/release --r` refuses until it is.

### Reading a check result

The badge says `7 WARNING` without saying what any of them is. The job list, with
one artifact id per target, is in the API record under `_jobs`:

```bash
curl -s https://<owner>.r-universe.dev/api/packages/<pkg> \
  | python3 -c "import json,sys; [print(j) for j in json.load(sys.stdin)['_jobs']]"
gh api repos/r-universe/<owner>/actions/artifacts/<id>/zip > a.zip
unzip -o a.zip && grep -B2 -A12 WARNING <pkg>.Rcheck/00check.log
```

**Open more than one.** Seven identical-looking warnings can be seven different
causes, and assuming they share one is how six go unfixed. Here they did share a
cause, but that was checked rather than assumed.

**`source` reading OK while every binary target warns is itself the diagnosis.**
The source tarball is checked before installation and the binaries after it, so a
check that reads installed files sees what the source check cannot.

**Non-ASCII in R code warns on every binary target at once.** Comments are
exempt, which is why most files may carry an em dash while only one is ever
named. A diagnostic string is code, so it has to be written as its `\uXXXX`
escape and rendered at run time. Grep cannot tell code from comment; parse and
inspect non-`COMMENT` tokens. The R suite now does this, and the check can break.

### A change to the R install is tested on a small machine

On Linux the R package compiles its engine during the install, so the install
is limited by the machine's memory. A Mac and CI's runners have far more memory
than the build uses, so neither can show this failure. At 0.5.0 a Posit Cloud
project stopped the compiler (`signal: 9, SIGKILL`) with two crates compiling at
once, although 0.4.1 had installed there. Measured on a Mac, the compiler
building `gog-core` peaked at 814 MiB for 0.4.1 and 854 MiB for 0.5.0. Since
0.5.1 `configure` builds one crate at a time, and the compiler building
`gog-core` then peaks at 632 MiB. So before releasing any change to
`configure` or `.prepare`, or one that makes the engine larger, build the source
tarball (`sh .prepare`, then `R CMD build`), upload it to a small Linux machine
such as a Posit Cloud project, and install it there with
`install.packages("gog_<version>.tar.gz", repos = NULL, type = "source")`.
It is the only check that measures the memory a user's machine has.

### PyPI (Python) — tag-gated, and rehearsed first

Tag `py-vX.Y.Z`. Five jobs, each able to fail only forward:

1. **`version`** — the tag matches the eight file declarations, and PyPI does not already
   have this number. Checked *before* anything is built, because discovering a
   mismatch at upload time spends the number on a failed release.
2. **`wheels`** — five platforms, each wheel carrying its own engine, each installed
   into a bare virtual environment and asked to draw before it counts as built.
3. **`collect`** — five wheels and no sdist. The sdist cannot install for anyone (the
   crates live above its root), so it must never reach an index.
4. **`testpypi`** — the same artifacts against a real index, catching metadata
   problems while the number is still spendable.
5. **`pypi`** — gated on a GitHub Environment with a required reviewer, because the
   upload is the one step that cannot be undone.

The upload uses **Trusted Publishing**: the job asks GitHub for a short-lived OIDC
token, PyPI verifies it came from this repository running this workflow file, and
mints an upload token good for a few minutes. No credential is stored anywhere. It
also means the publisher registered on PyPI names *this filename* — renaming the
file breaks releases until the publisher is updated to match.

**The publisher has to exist on PyPI's side first**, and that half is not in this
repository: it is registered in the project's web interface, naming the owner, this
repository, `python-release.yml`, and the environment (`pypi`, and `testpypi` on
test.pypi.org). Until it is, the workflow runs green through four jobs and fails at
the upload. See *Before the first automated release* below.

**When TestPyPI is down, the release waits, and nothing is spent.** At 0.5.2 the
rehearsal failed with `Trusted publishing exchange failure: audience retrieval
failed: repository at test.pypi.org responded with unexpected 503`. TestPyPI was
down for about eight hours. Its front page still loaded, while `/simple/gog/`,
`/pypi/gog/json` and `/_/oidc/audience` answered 503, and pypi.org was well.
status.python.org does not report TestPyPI, so ask those addresses directly.
Since `pypi` needs `testpypi`, the publish was skipped, and the number was not
spent. The outage also came and went: TestPyPI answered once and then failed
again before the rerun reached it. So wait until `/_/oidc/audience` answers 200
several times in a row, then run `gh run rerun <run id> --failed`. The rerun
repeats the rehearsal and then waits for the `pypi` approval as before. A rerun
uses the workflow as it was at the tagged commit, so editing
`python-release.yml` does nothing for a tag already pushed.

### npm (JavaScript) — tag-gated, six packages at once

Tag `js-vX.Y.Z`. Same shape: `version` → `packages` → `collect` → `publish`, with the
publish gated on an Environment and authenticated by Trusted Publishing rather than
a stored token.

Six packages go out together — `grammar-of-graphics` and its five platform packages:

```
grammar-of-graphics-darwin-arm64   grammar-of-graphics-linux-arm64
grammar-of-graphics-darwin-x64     grammar-of-graphics-linux-x64
                                   grammar-of-graphics-win32-x64
```

The `version` job asks the registry whether any of the six already holds that number,
before a single tarball is built.

npm has no counterpart to PyPI's *pending* publisher: a trusted publisher can only be
attached to a package that already exists, so the first release of each name was
published by hand and the workflow owns every release after that.

**All six need it, separately.** A trusted publisher is per-package, so five
configured and one forgotten means the tag publishes five engines and then fails on
the binding — or worse, publishes the binding while a platform package is missing,
which npm reports to the user as nothing at all. See *Before the first automated
release* below.

### Julia General — comment-gated, and not fully ours

Nothing here fires it. You trigger a registration by commenting on a commit:

```
@JuliaRegistrator register subdir=jl-pkg/GrammarOfGraphics
```

The `subdir` is required and is the whole reason it needs care: `GrammarOfGraphics`
is one of four bindings in a monorepo, so its version lives in
`jl-pkg/GrammarOfGraphics/Project.toml` rather than at the root.

Registrator reads the version out of that file — it does not choose one. AutoMerge
then applies the registry's own rules: a new package must be `0.0.1`, `0.1.0` or
`1.0.0`, later versions must be a reasonable bump from the last registered one, and
a new package waits three days before merging. An *existing* package merges without
the hold.

**Never comment on a registration pull request without the literal `[noblock]`.** A
bare comment is read as an objection: it blocks the automatic merge and sends the
registration to manual review, which turns a three-day wait into an indefinite one.

**Every `0.0.x` release is a breaking change, and AutoMerge will refuse it without
release notes.** This is not a formality and not specific to this package: SemVer
provides no compatible range below `0.1.0`, so `0.0.1` and `0.0.2` are mutually
incompatible and `^0.0.2` resolves to exactly `0.0.2`. AutoMerge asks for notes
that mention "breaking" or "changelog", even if only to say there are none.
`.github/release --julia notes.md` posts them with the first comment, and refuses a
breaking bump whose notes do not say what broke. If a registration still goes
without them, re-trigger Registrator with the notes appended; it updates the same
pull request, and the version number does not change:

```
@JuliaRegistrator register subdir=jl-pkg/GrammarOfGraphics

Release notes:

## Breaking changes

- …
```

Nothing is spent by a refusal — a version enters the registry only when the pull
request merges. Julia is the only one of the four registries that asks what
changed, and on 0.0.2 that question was worth answering: `map` had been added to
the exports, `Base` exports it too, and Julia refuses to choose between them. Code
that called a bare `map` before the upgrade stopped working. PyPI and npm accepted
the same release without asking.

Registrator registers a **tree hash**, not a tag, so a merged registration leaves no
mark in this repository. `TagBot.yml` is meant to close that: when the registry pull
request merges, it writes the git tag and the GitHub release to match. Because
`subdir` is set, the tag it writes carries the package name —
`GrammarOfGraphics-vX.Y.Z`, not a bare `vX.Y.Z`.

**That tag shape is deliberate.** It matches neither `py-v*` nor `js-v*`, so a Julia
release cannot set off a Python or npm publish. Keep it that way if the tag patterns
are ever revised.

**Expect the tag push to be rejected, and know why before it happens.**
`GITHUB_TOKEN` acts as a GitHub App, and GitHub refuses any ref push from an App that
would create or update a file under `.github/workflows/`. A registration points at
the commit Registrator was run on, so as soon as a later commit edits any workflow
file, pushing the tag for that older commit reads as a workflow change and is
refused. There is no fix inside `permissions:` — `workflows` is a personal-token
scope, not one of the keys a workflow can request. The three ways out are an SSH
deploy key on TagBot's `ssh:` input, which is not an App and is not subject to the
rule; a personal token with `workflow` scope; or a person pushing the tag:

```bash
git tag -a GrammarOfGraphics-vX.Y.Z <commit> -m 'GrammarOfGraphics-vX.Y.Z'
git push origin GrammarOfGraphics-vX.Y.Z
```

Nothing about installing the package depends on the tag. Pkg resolves a version by
tree hash, so `Pkg.add` works whether or not the tag exists; the tag is provenance
and a release page. The way to avoid the rejection entirely is to register when the
tree is final, with no workflow edit still to come.

## Before the first automated release

Three GitHub Environments already exist here, and their rules are the gate on the
irreversible steps: `pypi` and `npm` require a reviewer, `testpypi` is open.

The other half of the handshake lives on the indexes and has to be set up through
their websites, once per package. It is invisible from this repository, and its
absence looks like a green build that fails on its last step.

| Where | What to register |
|---|---|
| pypi.org → `gog` → Publishing | owner `psychometrician`, repo `gog`, workflow `python-release.yml`, environment `pypi` |
| test.pypi.org → pending publisher | the same, environment `testpypi` |
| npmjs.com → each of the six → Settings → Trusted Publisher | owner `psychometrician`, repo `gog`, workflow `js-release.yml`, environment `npm` |

**Do not rename either release workflow file.** A trusted publisher binds to the
filename, so a rename silently invalidates every publisher registered against it.

## Cutting a release

**Run it from bash.** It resolves its own directory through `BASH_SOURCE`, which
zsh does not set, so invoking or sourcing it from a zsh prompt puts it one level
above the repository, where every file it means to edit is missing. It reports
each miss and changes nothing, so the failure is loud rather than silent, but the
error text names paths rather than the cause.

`.github/release` does every mechanical step below and refuses to do the rest:

```bash
.github/release --check            # verify the tree, change nothing
.github/release --ci               # Linux CI on unpushed commits, publishing nothing
.github/release <version>          # steps 2-6: bump, regenerate, test, dispatch
.github/release --tag py           # → PyPI, then approve the `pypi` environment
.github/release --tag js           # → npm, then approve the `npm` environment
.github/release --engines          # → the engines' release; git pull when it finishes
.github/release --r                # → r-universe, once tests.yml is green and engine-v<version> is published
.github/release --julia notes.md   # → General, after the release copy draws
```

It stops before the tags on purpose, because the packaging runs it dispatches are
worth reading before a number is spent, and it asks you to type the tag back
before pushing one. It cannot register the trusted publishers; nothing can, from
a terminal. The steps below are what it does, and what to do if you would rather
do them by hand.

1. Decide the number. It is never chosen for you.
2. Move all thirteen declarations to it — the eight files, and the five npm pins
   beside JavaScript's. Since 0.5.1 the bump also moves the version that
   `book/index.qmd` states in three sentences; two releases moved those by hand,
   and a third did not move them. It refuses if any other chapter states the old
   version, the Korean edition's chapters included. Those are moved by hand, so
   after moving them, grep `book/` for the old version and expect nothing. Until
   0.6.3 that check matched whole words, and Hangul counts as letters, so the
   Korean preface's "0.6.2이고" (the number followed by a particle) never matched.
   The 0.6.3 book was published with it. The check is now bounded by digits.
   Date the notes by hand in the same commit: the newest heading of
   `CHANGELOG.md` (`## 0.6.4 (unreleased)`) and of `NEWS.md`
   (`# gog 0.6.4 (unreleased)`) takes the day of the bump. Nothing checks this,
   and 0.6.4 shipped with both headings still unreleased.
   Then regenerate the three files that carry the number without being checked,
   in the *same* commit, because the push is what r-universe builds from and there is
   no later chance to correct the tarball it compiles:

   ```bash
   cargo build --release
   cargo build --release --target wasm32-unknown-unknown --manifest-path gog-wasm/Cargo.toml
   julia --project=jl-pkg/GrammarOfGraphics/test/book_parity -e 'using Pkg; Pkg.resolve()'
   ```

3. Run the full local suite (the pull-request checklist in `CONTRIBUTING.md`), which
   includes the agreement check.

   Then read what each registry will show, against this release's `NEWS.md` and
   `CHANGELOG.md`: the root `README.md` (GitHub), `r-pkg/gog/README.md` and
   `DESCRIPTION` (r-universe), `py-pkg/gog/README.md` and `pyproject.toml`'s
   `description` (PyPI), `js-pkg/gog/README.md` and `package.json`'s
   `description` and `keywords` (npm), and `jl-pkg/GrammarOfGraphics/README.md`
   (JuliaHub). The four package pages say the same things in the same order, and
   each writes its examples in its own language. PyPI and npm keep a published
   version's README for good, so a page that is stale at the tag stays stale until
   the next release. Nothing read these from 0.4.1 to 0.6.0, and 0.6.0 shipped
   with `cumulative` missing from the root README's vocabulary and four package
   pages saying the book was written in R alone. The test round's standing plan
   reads them too, in the staged artifacts, and runs every example.

   Each of those READMEs opens with five showcase plots whose pictures live in
   `images/showcase/`. The package pages link them by their address on `main`,
   because PyPI and npm cannot show an image packed inside the package, so a
   new picture appears there only once `main` is pushed. After an engine change,
   a change to a showcase's code, or a change to a book table one of them reads,
   redraw them from the root README's own R blocks with
   `Rscript images/showcase/render.R`, and commit the files that moved. The
   script reads the tables with `gog_table()`, which fetches them from the
   published book, so a changed table reaches the pictures only after the push
   that publishes it: run the script again then, and push what moved. A release
   that changes a default palette or ramp moves every picture that uses it
   (0.6.5's darker fifth green and corrected viridis moved four of the five), so
   match each moved picture to a CHANGELOG line before committing it.

   The cheatsheets in `cheatsheets/` state the version on every page. The root
   README shows the first page of all four, and each package README shows its
   own, from `images/cheatsheets/`; each picture is a link that downloads its
   PDF. `.github/release` does not build the sheets. Before you build them,
   compare this release's `CHANGELOG.md` with `cheatsheets/src/sheet.html`.
   Look for anything a card (one example on the sheet: a plot, its code and a
   note) should now show or no longer show: a new word, a new way to write one,
   a changed default, or a changed refusal that a card's note describes. A card
   whose plot the engine now draws differently needs no edit, since the build
   draws every plot again. Then run the build yourself, after the bump has
   moved the version, so that the sheets state it and the engine being released
   draws their plots:

   ```bash
   Rscript cheatsheets/build.R --verify
   ```

   The build writes the PDFs, the HTML files and the READMEs' pictures
   together, and `--verify` draws every card again in Python, Julia and
   JavaScript and compares it with R's. The package pages link the PDFs and the
   pictures by their address on `main`, as they link the showcase pictures, so a
   rebuilt sheet appears there only once `main` is pushed. For the same reason,
   an older version's page on PyPI or npm shows the newest sheet. The sheets at
   0.6.6 still said gog 0.6.5 at the foot of each page, because no step asked
   for the build. The test round's staging now refuses until every sheet states
   the version being staged and each picture is its sheet's first page.
4. **Install the four packages somewhere real and look at a plot.** Build the
   artifacts, install each into a clean environment, restart the session, and draw one
   flat plot and one interactive one. This is the only step that sees a defect which
   bypasses `gog-cli`, and such defects exist: two bindings once could not draw an
   interactive plot at all while every check in this repository was green, because the
   static picture is the engine's and was perfect the whole time.
5. **Dispatch the two packaging workflows before tagging anything.** Neither
   publishes; both are otherwise reached only by `workflow_call` from a release tag,
   so a break in them would first show itself on a tag, which is the worst place to
   meet one.

   ```bash
   gh workflow run python-wheels.yml --ref main
   gh workflow run js-packages.yml   --ref main
   ```

   **Then read what they did, the same day.** The bump dispatches both, and at
   0.6.3 both went red within seconds of the bump: GitHub had retired the
   `macos-14` runner image on 2026-11-02. A job that names a retired image fails
   before it starts, with *"The configuration 'macos-14-arm64-us-default' is not
   supported"*. Nobody read those runs until `--ci` failed the same way that
   afternoon. A runner image is a dependency that changes with no commit here. When
   one is retired, move every job that names it to the next pinned image, in all
   three workflows that build engines (`python-wheels.yml`, `js-packages.yml`,
   `julia-artifacts.yml`), and run `--ci` once before any tag. The Intel builds
   cross-compile from the Apple Silicon runner with their own deployment target,
   so moving the image does not move any package's minimum macOS.

   **A moved image also moves the caches.** The R library that
   `setup-r-dependencies` caches is keyed by the runner's OS and R's version. The
   parity job had never listed `DBI` and `RSQLite`, which `data.qmd` needs to
   build its database. Until 0.6.3 it had both only from a cached library. When
   `ubuntu-latest` moved to 26.04, the fresh library lacked them, and the job
   stopped at that chapter. A job's package list names everything its own steps
   run; a cache is not a dependency.

6. Commit and push. `tests.yml` and `book.yml` run; nothing is published to an index.
7. Tag what you want to release, and only that.

   `.github/release --tag` reads the typed tag from standard input, so a shell
   with no keyboard reads nothing there and stops with "not confirmed", having
   pushed nothing. A command run from an editor's or an assistant's prompt is
   such a shell. Give the tag on the same line: `echo py-v<version> |
   .github/release --tag py`.

   **A job cancelled with "The job was not acquired by Runner of type hosted even
   after multiple attempts" is GitHub's capacity, not a fault here.** At 0.6.3 the
   Intel macOS wheel waited fifteen minutes and was cancelled this way, while the
   Apple Silicon wheel had built on the same image. Nothing was published, because
   the publishing jobs need every wheel. `gh run rerun <run> --failed` reruns that
   job and the ones that depend on it. The tag stands, and the wheels already built
   are kept.

   - `git tag py-v0.0.2 && git push origin py-v0.0.2` → PyPI. TestPyPI runs first and
     is not gated; then approve the `pypi` environment.
   - `git tag js-v0.0.2 && git push origin js-v0.0.2` → npm. Approve the `npm`
     environment. It publishes the five engines before the binding, because npm omits
     an optional dependency it cannot resolve and reports the gap as nothing.
   - Julia takes **two** steps now, and the order cannot be swapped. First build
     the engines and bind them, because `Artifacts.toml` names URLs that have to
     exist before it is written and must be committed before the package is
     registered:

     ```bash
     gh workflow run julia-artifacts.yml -f version=<version>
     git pull                      # the workflow commits Artifacts.toml to main
     ```

     Then register from that commit, so the registered tree carries its own
     `Artifacts.toml`, with the release notes in a file:

     ```bash
     .github/release --julia notes.md
     ```

     It refuses without the notes, and refuses a breaking bump (below `1.0.0`,
     any change to the first nonzero component) whose notes do not say what broke.
     Then, because a registration is permanent, it installs the package alone,
     from a directory with no checkout above it and no staged `assets/`, and
     draws: the engine and the browser files must both come from the artifact,
     which is all a copy from General has. Only then does it post the comment,
     `@JuliaRegistrator register subdir=jl-pkg/GrammarOfGraphics` with the notes
     below it. The `subdir=` is not optional: the package is not at the repository
     root, and without it the bot looks for a `Project.toml` beside the README
     and fails. Until 0.4.0 the script posted the comment bare, and every breaking
     release was registered by hand.

     **Run every example in the notes in Julia before posting them**, because the
     comment cannot be edited into the registry afterward. Ten names are also
     functions in Base (`count`, `sum`, `min`, `max`, `range`, `size`, `step`,
     `stack`, `map`, `floor`). Notes that use any of them carry the README's whole
     import line for the ten, never a subset: at 0.6.3 a draft imported `size` and
     `stack`, and `sum` failed as ambiguous. `gog_table()` reads the published
     book, so a table new in this release returns 404, and a changed table
     answers with its old columns, until `main` is pushed and the book has
     published. Julia's `gog_table()` reads nothing else, so run the notes after
     `book.yml` finishes on the push to `main`. In the release order the book
     has published by then, so the examples read the tables a Julia user gets. **Read what each example
     prints, not only whether it drew.** At 0.6.5 the globe example drew at the
     default view with every one of its 1,000 rows hidden behind the sphere, and
     said so on stderr; the notes now give the view the book uses.
   - R needs the branch pushed and the sync asked for, which is two commands and
     not nothing: `git push origin main:release`, then
     `curl -s -X PATCH https://psychometrician.r-universe.dev/api/sync`. This line
     read "R needs nothing" for three weeks after that stopped being true.
     **Push the branch only once `tests.yml` is green at the commit**, the
     `installed` job included: it is the r-universe check on Linux, and at 0.4.0 a
     clean local check on macOS missed a failure only Linux shows (see *0.4.0: two
     more causes* above). `.github/release --r` checks this and refuses otherwise.
     **And push it only after `engine-v<version>` is published**, by
     `.github/release --engines` (by hand, the `julia-artifacts.yml` dispatch in the
     Julia bullet below). r-universe runs `.prepare` before it builds, and
     `.prepare` takes the prebuilt browser engine from that release, so the R
     source package carries it. The R install's out-of-memory message also points
     to that release's download. `--r` refuses until the release holds
     `gog-cli-linux-x64.tar.gz`.
     **The engines' release leaves a commit of its own on `main`**, the
     `Artifacts.toml` its bind job writes, and a push made with the workflow's
     own token starts no workflow. At 0.5.1 that commit had no `tests.yml` run,
     so `--r` refused and waited for one that could not come, until another push
     to `main` gave it one. The bind job now asks for that run itself, by
     dispatching `tests.yml`, which is the one event that token may start. So
     after `--engines`, `git pull`, wait for that run to go green, then `--r`.
     The rebuild button on r-universe's site builds the `release` branch as it
     stands, so pressed before `--r` it rebuilds the previous version; `--r`
     asks for the sync itself.
8. **Verify each one by installing it.** A green workflow proves an upload happened,
   not that the result works. The bar is the same one each binding was held to at
   `0.0.1`: install from the registry into a clean environment and draw from a
   directory with no `target/` above it and `GOG_CLI_PATH` unset.

   The bar has a second half, and it fails silently. A package carries two engines:
   the one that draws, and the WebAssembly build that lets a 3-D plot turn on a web
   page. Only the first is required, so a package missing the second installs
   cleanly, draws correctly, and its 3-D plots simply do not turn — nothing about
   that looks like a failure. Assert it by hand as well as in CI: the rendered block
   must contain `<script type="module"`. This applies to R, Python and JavaScript.
   Julia ships neither engine, and its documentation says so.

The four routes are independent — tagging Python does not release JavaScript, and
none of them releases R — but the *numbers* are not. All thirteen declarations
move together, so between bumping them and tagging the last binding, the manifests
describe a release some indexes have not received yet. That window is expected;
what must not happen is the numbers diverging to close it.

## Published is not the same as visible

A green publish does not mean a user can install it yet, and the four registries
disagree about how long the gap is. Check the layer a user's tool actually reads,
not the one with a web page.

| | what lags | what to check instead |
|---|---|---|
| **PyPI** | the JSON API caches for a minute or two | `pypi.org/simple/gog/` with the JSON simple header — that is what pip reads |
| **npm** | the packument, and the tarball itself, can trail the publish by minutes | the publish log's `+ <pkg>@<version>` lines, then each tarball URL until it returns 200 |
| **Julia** | **three layers, in order** | see below |
| **r-universe** | it is a build, not an upload | poll `…/api/packages/gog` for `Version` and `RemoteSha` |

**npm's lag can look like a partial publish.** At 0.4.0 the publish job printed
`+ grammar-of-graphics@0.4.0` for all six packages, and for about five minutes
afterward `npm install` failed with `notarget`, `npm view` found some of the six
and not others, and three tarball URLs returned 404, the binding's among them.
Nothing was missing: npm had said each was "being processed". The log's `+` lines
are the proof that a package went out, so the install check waits until all six
tarballs download, and a 404 in the first minutes is not a reason to publish again.

**An install made in that window succeeds without its engine.** The engine is an
optional dependency, and npm drops one it cannot fetch without failing the
install. At 0.6.5 `npm view` answered the new version at once, while the
platform tarballs for `darwin-arm64`, `linux-arm64` and `win32-x64` still
answered 404 for about six minutes; an install then unpacked the binding alone,
and drawing refused with the name of the missing package. The same URLs with a
query string added (`?t=<now>`) answered 200, so the files existed and a cache
in front of the registry was serving the 404. Wait on the six tarball URLs, not
on `npm view`, before the install check.

Julia is the one that surprises. `Pkg.add` does not read the registry on GitHub. It
reads a periodic snapshot served by `pkg.julialang.org`, and JuliaHub is a third
view downstream of that. So a merged registration is visible in this order:

```
JuliaRegistries/General on GitHub   →   pkg.julialang.org   →   juliahub.com
        (the merge)                      (what Pkg.add reads)    (the web page)
```

**A clean `Pkg.add` returning the previous version is normal for a while after the
merge, and is not a failed registration.** To install the new version before the
snapshot catches up, bypass the server so Pkg clones General directly:

```bash
JULIA_PKG_SERVER="" julia -e 'using Pkg; Pkg.add("GrammarOfGraphics")'
```

That is a testing route, not advice for users. Everyone else should simply wait,
and it is worth knowing so nobody re-triggers a registration that already worked.

**TagBot also runs by itself.** JuliaTagBot's own trigger writes
`GrammarOfGraphics-v<version>` within minutes of the merge. At 0.5.0 the bot's
own run wrote the tag, and a `TagBot.yml` run dispatched by hand seven seconds
later failed with "reference already exists". Look for the tag with
`git ls-remote --tags origin` before dispatching anything.

## Choosing the next number

**One round of work, one release.** Until a version's first tag is pushed, the
version is still open. A fix found while testing it goes into it, and so does
other work that is nearly ready; then the version is tested again and released
once. Do not release versions hours apart: a number published on PyPI, npm or
General can never be used again. 0.5.1 was nearly released hours after 0.5.0,
with 0.5.2 planned for the next day, and nobody was waiting for either. Make a
separate quick release only when someone is waiting for the fix.

**The next number follows the last one, with no gap.** Julia General merges a
new version by itself only when it is the next patch, minor or major version.
A gap, such as 0.5.1 followed by 0.5.5, waits for a registry maintainer to
approve it by hand. A gap also leaves readers of the changelog looking for
releases that never existed. Below 1.0.0, the middle number marks a breaking
change, so a release of fixes takes the next patch number. 0.5.2 was such a
release: it held only fixes and changes to how existing plots draw.

Two decisions are open, and both are about how expensive a small fix is to ship.
Neither has been made; this section exists so they are not re-derived under
pressure during a release.

**Whether to leave `0.0.x`.** While the series stays here, *every* release is a
breaking change, so every Julia registration needs release notes and no user can
express "compatible with the version I have". Moving to `0.1.0` makes a patch a
patch: `0.1.1` is a normal fix, `^0.1.0` picks it up, and release notes are needed
only when something actually breaks. The reason to hold is real — `0.1.0` is a
signal about API stability, and the API can still move — but the cost is that
routine fixes carry a full breaking-change ceremony.

**Whether `DESCRIPTION` may carry a development version.** r-universe rebuilds at
exactly the version in `DESCRIPTION` and replaces the previous build at the same
number, so R users get new code without a bump — and *cannot ask for it*, because
`update.packages()` compares numbers and `0.0.2` is not newer than `0.0.2`. Two
people can both hold "0.0.2" and have different code, with no way to tell. The R
convention that fixes this is the fourth component (`0.0.2.9000`, `.9001`), which
r-universe is built around. Adopting it means deciding whether `DESCRIPTION` may
drift from the other seven declarations, which the agreement test currently
forbids, or whether Cargo and npm manifests should carry development numbers
nobody installs.

**What needs no version at all:** the book. `book.yml` republishes it on every
push, so documentation, prose and example fixes reach readers immediately. That
covers a large share of what would otherwise feel like a patch release — and it
is why the preface tells readers the book can describe something their installed
copy does not have yet.

## What cannot be taken back

**A published version number is permanently spent** on PyPI, npm and Julia General.
Deleting a release does not free the number, and the next attempt must use a new one.
This is why both release workflows query the index in their *first* job, before a
single artifact is built — a failure there costs a re-run, while a failure at upload
costs a version.

npm has one narrow exception, worth knowing but not worth planning around.
`npm unpublish <package>@<version>` is permitted within **72 hours**, provided no
other package depends on that version — which is exactly the situation after a
partial publish, since the binding is what did not go out. A version cannot be
republished for 24 hours afterward, so it trades three spent numbers for a day.
Treat every number as spent; keep this as the door you did not know was there.

r-universe is the exception in both directions: nothing is spent, and nothing is
final. It rebuilds whatever `main` currently says.
