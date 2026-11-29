# Parser golden corpus ownership

This corpus is owned by `panache-parser` integration tests.

- Primary purpose: parser invariants (losslessness, CST regression shape, parse behavior contracts).
- Harness: `crates/panache-parser/tests/golden_parser_cases.rs`.
- Scope: parser-only behavior, not formatter policy.
- Snapshot format: `insta` snapshots in `crates/panache-parser/tests/snapshots/`.
- Optional case config file: `parser-options.toml` (`flavor`, `pandoc-compat`, and `[extensions]`).

This directory started as a one-time copy from the top-level formatter corpus.

From now on, this corpus is intentionally allowed to diverge from `tests/cases/`.
When adding or changing parser-specific coverage, update this corpus directly.

Parser corpus does not keep formatter `expected.*` files, `cst.txt`, or app-level `panache.toml` files.

During the block planner comparison, a fixture with an intentional CST
difference has a separate `planner_cst_*` snapshot. Its `planner.native` file
comes from Pandoc 3.12 with `pandoc -f markdown -t native input.md`. The
comparison still checks byte-for-byte source preservation and diagnostic parity.
