# Panache performance measurements

For parser work, use the `panache-parser` crate's `profile_parse` example
with `benches/documents/pandoc_manual.md` or a file that reproduces the reported behavior.
For formatter internals, select the input with `PANACHE_BENCH_DOC` and the
repeat count with `PANACHE_BENCH_ITERATIONS`. Use
`benches/documents/download.sh` if you need the pinned corpus.

```sh
CARGO_PROFILE_RELEASE_DEBUG=true cargo build --release \
  --example profile_parse -p panache-parser
./target/release/examples/profile_parse benches/documents/pandoc_manual.md 200
PANACHE_BENCH_DOC=pandoc_manual.md PANACHE_BENCH_ITERATIONS=3 \
  cargo bench --bench formatting
```

For end-to-end formatting, build the release CLI and run it with the relevant
file and configuration. The devenv shell provides Hyperfine. Supply a shell
when timing a command with redirection, for example:

```sh
hyperfine --shell=default --warmup 3 \
  './target/release/panache format < benches/documents/pandoc_manual.md > /dev/null'
```

## Editor latency

Run the release incremental and write-phase gates on the pinned corpus.

```sh
PANACHE_LSP_BENCH_ASSERT=1 cargo bench --bench lsp_incremental
PANACHE_LSP_WRITE_BENCH_ASSERT=1 cargo bench --bench lsp_write_phase
```

Use the default iteration counts for gate runs. The incremental harness reports
latency, fallback rates, and splice sizes. Use the write-phase harness to include
the cost of applying edits and retrieving the updated tree.
