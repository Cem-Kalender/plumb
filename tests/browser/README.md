# Browser tests of `plumb view`

Interaction tests of the page that `plumb view` writes, in a real headless Chrome (004 research
R11). They are not part of `cargo test`; CI runs them as a separate job.

## Running locally

```sh
cargo build --release -p plumb -p plumb-fixtures
cd tests/browser
npm ci
PLUMB_BIN=../../target/release/plumb \
PLUMB_CHROME="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
node run.mjs            # every suite; or name suites: node run.mjs load ui
```

| Variable | Required | Meaning |
|----------|----------|---------|
| `PLUMB_BIN` | yes | The `plumb` binary under test. |
| `PLUMB_CHROME` | yes | An installed Chrome or Chromium binary (puppeteer-core downloads none). |
| `PLUMB_FIXTURES_BIN` | no | The `plumb-fixtures` binary for the generated 2,000-file corpus; default: next to `PLUMB_BIN`. |
| `PLUMB_SHOTS` | no | A directory; suites save screenshots there. |
| `PLUMB_REFERENCE_HW` | no | `1` on reference hardware: strict frame-time bounds in `perf.mjs` (no redraw over 50 ms, median under 16 ms, SC-007); without it `perf.mjs` prints the numbers and fails only when a redraw takes over 100 ms. |
| `PLUMB_LARGE` | no | `0`: `ui.mjs` leaves out the generated 2,000-file view (CI pull requests; the nightly run and local runs keep it). |

`run.mjs` exits 2 when a required variable is missing, 1 when any check fails, 0 otherwise. It
prints one `PASS`/`FAIL` line per check.

On pull requests that change the view, its tests or the workflow (`.github/workflows/ci.yml`,
job `browser`, after the `smoke` job that passes a release build of `plumb` and `plumb-fixtures`
on as an artifact) the suites run in three shards with `PLUMB_LARGE=0` and without `perf`; every
suite runs nightly (`.github/workflows/nightly.yml`). Both use Ubuntu with the runner's installed
Google Chrome as `PLUMB_CHROME`, after `npm ci`; screenshots of a failing run are uploaded as an
artifact ([docs/ci.md](../../docs/ci.md)).

## What `run.mjs` does

1. Builds view files on demand into a temporary directory with
   `plumb --cwd <corpus> --format json view --out <file>`: `tests/fixtures/invoicing`,
   `view-nist`, `view-hostile`, `view-edge`, a temporary copy of `validate-broken` (incomplete
   view, exit 1 expected), the `all-excluded` variant of `view-edge` (a temporary copy with
   `variants/all-excluded.toml` as its `plumb.toml`; an empty view once `exclude` is applied,
   US5), `view-edge-top-level` (a copy of `view-edge` with a real folder named `(top level)`,
   for the group identity checks of `explore.mjs`), `invoicing-search` (a copy of invoicing
   with three documents that put a result in each match class of the query `rule-payment`, for
   `search.mjs`), `view-hostile-names` (not on Windows: a copy of `view-hostile` with a folder
   and a file named with `<`, `>` and `"`, for `hostile.mjs`), `empty` (`view-edge`'s schema and no
   document) and the generated corpus
   `plumb-fixtures generate --seed 1 --files 2000` (`gen-2000`). `view-edge` and its variant
   exit 1: the untyped document's `type.missing` is a finding that hides nothing (the view is
   complete, as `plumb graph` exits 1 on any finding).
2. Launches headless Chrome with `ignoreDefaultArgs: ['--hide-scrollbars']`, so scrollbars are
   drawn as on a desktop, and checks that itself (a styled scroll box has a scrollbar at least
   8 px wide in both viewports; with Chrome's default flags it has none).
3. Runs every suite module (`*.mjs` in this directory except `run.mjs` and files starting with
   `_`), in name order.

## Writing a suite

A suite's default export is `async (ctx) => {}` with:

- `ctx.viewports`: laptop (1280×700, DPR 1, mouse) and phone (390×844, DPR 2, `isMobile`,
  `hasTouch`), each `{ name, touch, vp }`;
- `ctx.view(corpus, extraArgs?)`: builds (once) and returns `{ file, url, exit, report }`;
  corpora are listed in `ctx.corpora`;
- `ctx.newPage(viewport)`, `ctx.check(label, ok, info)`, `ctx.shot(page, name)`,
  `ctx.sleep(ms)`, `ctx.referenceHw`.

Pages expose the read-only test hook `window.__plumbView` (research R12).

## Dependency

`puppeteer-core` only, pinned to one exact version with the lock file committed; it drives an
installed Chrome and is never part of the `plumb` binary.
