# Nightly parser and formatter audit

The [nightly workflow](../workflows/nightly-audit.yml) runs at 03:25 UTC and can
also run on demand. It checks generated inputs across all 11 Markdown flavors
and 38 formatting configurations. Every pair runs the parser byte round-trip
check and the formatter two-pass check.

The fixed corpus recreates the original audit using seed `2530707`. It combines
blocks at syntax boundaries, varies indentation and blank lines, and exercises
wrapping, math, YAML, and code chunk options. A second seed adds block
combinations and small mutations. The default rotating seed is the UTC date as
`YYYYMMDD`.

The [idempotency baseline](idempotency-baseline.jsonl) records the exact input
and configurations of the 1,325 known failing pairs at `e9f0a6d2`. Those inputs
are replayed even if the generator changes. A new failure on the fixed corpus
fails the job. The summary records resolved baseline pairs and failures found
with the rotating seed. Remove a baseline entry when its fix lands so a
recurrence fails the job.

A failed audit opens one GitHub issue with links to the run and its results when
available. Later failures update the same issue and reopen it if closed.

Semantic comparisons sample each seed and replay the [reduced
cases](semantic-cases.jsonl) from the
[TODO](../../TODO.md#semantic-preservation-audit). They compare cmark XML and
Pandoc JSON before and after the first formatting pass. The comparison
normalizes soft wrapping in prose and keeps literal content and structural
nodes. Review these differences in the artifact. Formatting can change widths or
whitespace in ways that the reference parser records. Inputs that the reference
parsers reject are reported separately. Neither semantic difference counts nor
reference parser errors affect job status.

## Reproduce a run

From the repository root with Python 3.11 or newer, run the scanner with a new
results directory. The rotating seed appears in the job summary. The optional
`--semantics` flag uses `cmark` and `pandoc` from `PATH`.

```sh
cargo build --release
python3 -B .github/nightly-audit/scan.py \
    --panache-bin target/release/panache \
    --results-dir /tmp/panache-nightly-20261204 \
    --rotating-seed 20261204 \
    --semantics
```

The job uploads `failures.jsonl`, the exact TOML presets, and the original input
and parser or formatter pass dumps for each failure. Each active failure record
has a profile such as `pandoc-reflow` and an artifact path pattern. Reproduce
that input by passing the matching preset and flavor to Panache. For example,
from the extracted artifact directory:

```sh
panache --no-cache --config configs/reflow.toml --flavor pandoc \
    debug format --checks all - <passes/pandoc-reflow/corpus_CASE_ID.md.idempotency.input.txt
```

`semantic-findings.jsonl` includes the input, formatted text, and reference
parse trees for each difference. `semantic-versions.json` records the cmark and
Pandoc versions used by the run.
