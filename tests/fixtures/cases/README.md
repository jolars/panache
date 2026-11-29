# Formatter golden corpus ownership

This corpus is owned by top-level formatter integration tests.

- Primary purpose: formatted output expectations and idempotency.
- Harness: `tests/golden_cases.rs`.
- Scope: formatter behavior and user-visible formatting policy.

This corpus may share case names with parser corpus, but it is managed
independently from `crates/panache-parser/tests/fixtures/cases/`.

Do not assume automatic syncing between the two corpora.

The block planner comparison uses `planner.expected.md` for a fixture with an
intentional formatting difference. The companion `planner.native` and
`planner.expected.native` files pin the syntax of the original and formatted
Markdown. Generate those files with Pandoc 3.12 using `-f markdown -t native`.
