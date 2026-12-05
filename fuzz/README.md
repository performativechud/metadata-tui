# Fuzzing

Fuzz targets for hostile input. Requires nightly Rust and `cargo-fuzz`:

```bash
rustup toolchain install nightly
cargo install cargo-fuzz

# List targets
cargo fuzz list --manifest-path fuzz/Cargo.toml

# Identification (magic bytes + extension)
cargo fuzz run --manifest-path fuzz/Cargo.toml identify -- -max_total_time=60

# Extractor header matchers (all registered extractors)
cargo fuzz run --manifest-path fuzz/Cargo.toml extractor_headers -- -max_total_time=60
```

Crashes land in `fuzz/artifacts/<target>/`. Replay one with:

```bash
cargo fuzz run --manifest-path fuzz/Cargo.toml identify fuzz/artifacts/identify/crash-...
```

Targets:

| Target | Covers |
|---|---|
| `identify` | `identify::identify(header, ext)` with and without extension hints |
| `extractor_headers` | `MetadataExtractor::match_header` for every registry entry |

Scope note: extractors that open `input.path` are not fuzzed here. Their parsers
are exercised through unit fixtures in `src/extractor/*.rs`; add a target that
writes `data` to a temp file if you extend coverage.
