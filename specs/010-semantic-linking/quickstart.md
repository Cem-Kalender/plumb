# Quickstart: validate semantic linking

Prerequisites: a build of the branch (`cargo build`), a copy of a fixture (never edit fixtures in
place).

```sh
cp -r tests/fixtures/semantic-related /tmp/sr && cd /tmp/sr
plumb related proc-archive                  # US3: reading list with reasons
plumb related proc-archive --format json    # contracts/json.md "related"
plumb related --all --limit 10              # US3: strongest unlinked pairs in the corpus
plumb sections policy-retention --format json  # US4: segments with prose and signals
plumb anchor policy-retention "Offsite copies" # US1: prints the new address
plumb validate                              # no new finding
plumb link proc-archive see-also policy-retention#offsite-copies
plumb related proc-archive                  # the linked section is now excluded
plumb notlink proc-archive policy-hr --related --reason "same words, unrelated"
plumb related proc-archive                  # policy-hr excluded
plumb skill discover                        # US2: the loop
echo '{"tool_input":{"file_path":"policies/backup.md"}}' | plumb hook claude post-edit
                                            # ends with: Semantic candidates: `plumb related policy-backup` (skill `discover`).
```

Expected: each step as the comment says; `plumb validate`, `plumb graph` output before the `link`
step equals the fixture's committed goldens (related/sections change nothing).

Evaluation (US5):

```sh
cargo test -p plumb --test semantic_eval -- --nocapture   # per-layer table; asserts SC-005 recall, MRR and decoy order
PLUMB_EVAL_EMBEDDINGS=hits.json cargo test -p plumb --test semantic_eval -- --nocapture  # adds L2
```

Full gate: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`, `cargo bench --workspace --no-run`.
