# Quickstart: validating 004 end to end

Prerequisites: a release build of the 004 branch (`cargo build --release`), the fixtures in
`tests/fixtures/`, node ≥ 20 and an installed Chrome for the browser part. Expected outputs are the
hand-written goldens; this guide names what to look for. The numbers below were cross-checked
independently from `plumb graph --format json` while planning; the tests' expectations are written
by hand from the fixture files (tasks T009–T012).

All commands write into a scratch directory: `OUT=$(mktemp -d)`.

## 1. Zero-configuration view (US1)

```console
$ cd tests/fixtures/invoicing
$ plumb view --out "$OUT"/invoicing.html
$ plumb view --format json --out "$OUT"/invoicing.html
```

Expect exit 0 and ([contracts/cli.md](contracts/cli.md), [contracts/output-json.md](contracts/output-json.md)):
- 20 documents, 38 links (18 `requires`, 20 `uses-term`), 4 groups by folder:
  `definitions` 5, `procedures` 6, `regulations` 3, `rules` 6;
- group lines: `procedures`–`rules` 10, `definitions`–`rules` 9, `definitions`–`procedures` 7,
  `regulations`–`rules` 6; `regulations` and `procedures` are not linked directly;
- highest incoming counts: `def-invoice` 8, then `def-due-date` and `rule-payment-terms` 5.

Run it twice and compare: `cmp` reports no difference. Then check the refusals in a scratch copy:
`--out plumb.toml`, `--out rules/payment-terms.md`, `--out` pointing to a symbolic link and
`--out missing-dir/x.html` each exit 5 and write nothing.

## 2. Explore in the browser (US2, US3)

Open `"$OUT"/invoicing.html` from disk with the network off. Expect the prototype's look: four
circles labelled `definitions` (subtitle: the invoice definition's title), `procedures`,
`regulations`, `rules`. Click `rules`: the folder view lists 6 documents. "Zoom in on this
folder": dots appear. Click the largest dot of `definitions`, read the text, follow a "Linked
from" entry. Drag starting on a circle: the graph moves, nothing opens. Scroll a long panel: the
hint disappears at the end; the graph does not zoom. Repeat in the browser's phone emulation
(390×844, touch).

## 3. Configured grouping and exclusion (US5)

```console
$ cd tests/fixtures/view-nist
$ plumb view --format json --out "$OUT"/nist.html
```

Expect 19 documents (24 files, 5 withdrawn hidden: `excluded.by` = `status = withdrawn: 5`),
23 links (`enhances` 10, `part-of` 7, `related` 6), 2 groups `QX` (10) and `WK` (9) joined by one
line of weight 3, and the configured title in the header. Each `tests/fixtures/view-errors/*`
schema except `valid` and `valid-string-group-by` (which are valid tables: exit 0) exits 3 with
the keys and codes of its `expected.json` ([contracts/config.md](contracts/config.md)).

## 4. Hostile content (US4)

```console
$ plumb --root tests/fixtures/view-hostile view --out "$OUT"/hostile.html
```

Open every document: titles such as `</script><script>window.__pwned=1</script>` are shown as
text, no image or link appears from body text, and the browser console shows no CSP violation.

## 5. Large corpus and `--no-text` (US7)

```console
$ plumb-fixtures generate --seed 1 --files 2000 --out "$OUT"/g2000
$ time plumb --root "$OUT"/g2000 view --out "$OUT"/g2000.html
$ plumb --root "$OUT"/g2000 view --no-text --out "$OUT"/g2000-notext.html
```

Expect under 2 s on reference hardware (record in `docs/benchmarks.md` "View (004)"); the
`--no-text` file is much smaller and its document view says the text was left out.

## 6. Browser suites

```console
$ cd tests/browser && npm ci
$ PLUMB_BIN=../../target/release/plumb PLUMB_CHROME="<path to Chrome>" node run.mjs
```

Expect one `PASS` line per check and the summary `<n> passed, 0 failed` (exit 0) for every suite
on the laptop and phone viewports. Add `PLUMB_REFERENCE_HW=1` on reference hardware for the strict frame-time bound
(SC-007); `PLUMB_SHOTS=<dir>` keeps screenshots for review against the prototype.

## 7. Gates

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`, `cargo test -p plumb-core --features json-schema`,
`cargo bench --workspace --no-run`. The committed guides and plugin bundles (`tests/fixtures/guide/`,
`examples/claude-code/`) are compared with what `plumb guide` and `plumb plugin` write by
`cargo test` (`examples/schema/` is a schema only and has no committed guide).
