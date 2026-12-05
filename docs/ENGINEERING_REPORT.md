# Engineering Report — metadata-tui v2.0.0

Date: 2026-12-05. All checks run on this machine, no git (working tree only).

## 1. Validation gates

| Gate | Command | Result |
|---|---|---|
| Format | `cargo fmt --check` | clean |
| Lint | `cargo clippy --all-targets --all-features -- -D warnings` | 0 warnings |
| Tests | `cargo test --all-features` | 48 lib + 10 + 18 + 17 integration/doc, 0 failed |
| Release | `cargo build --release --all-features` | success |
| Fuzz crate | `cargo check` in `fuzz/` | compiles (running needs nightly + `cargo-fuzz`) |

## 2. CLI verification (release binary, real fixtures)

All 11 commands exercised: `analyze`, `scan`, `gps`, `info`, `hash`,
`batch`, `compare`, `duplicates`, `timeline`, `identify`, `formats`, `tui`.

- Text/JSON/CSV output verified for every reporter
  (`analyze`, `scan`, `batch` CSV via `BatchReport::generate_csv`;
  `compare`/`duplicates`/`timeline`/`identify` honor `--format json`).
- `formats` prints the live registry: 40 extractors, 7 families.
- Missing path → `Error: path does not exist: …`, exit 1.
- Unreadable file → `Permission denied`, exit 1.
- Exit 0 on success for all verified commands.

## 3. TUI verification

- `tests/tui_state.rs`: 18 tests, including
  `every_screen_renders_without_panic` — all 11 screens drawn through
  ratatui `TestBackend` without panic.
- Interactive terminal run not exercised in CI environments; state
  transitions are covered by the key-handling tests.

## 4. Resource protections

| Limit | Value | Enforced at |
|---|---|---|
| Header read | 256 KiB | `model::open_file_input` |
| Video range read | 1 MiB | `extractor::video::read_file_range` |
| ZIP entries | 500 + 2 GiB uncompressed cap | `extractor::archive` |
| TAR entries | 200 | `extractor::archive` |
| SHA-256 | streaming 8 KiB buffer | `hashing` |

ZIP entry-cap truncation verified by test `zip_entry_cap_truncates_and_warns`.
EBML is now a bounded element scan validated by `ebml_scanner_extracts_header_elements`
(synthetic Matroska verified: Duration 1.0, 32×32, codec `AVC1`) and `ebml_junk_does_not_panic`.

## 5. Fuzzing

Two targets in `fuzz/`: `identify` (magic bytes + extension) and
`extractor_headers` (all 40 matchers). Not run here (no nightly); commands in
`fuzz/README.md`.

## 6. Legacy modules

`src/metadata/` and `src/formats/` retained deliberately: they fill public
schema fields (`AnalysisResult.metadata`, `FileInfo.dimensions`/`format`).
Justified in module docs and `ARCHITECTURE.md` §4. Analyzer degrades legacy
failures to `Warning` diagnostics instead of aborting.

## 7. Docs + CI

`README.md` (formats table, all CLI commands, CSV option), `ARCHITECTURE.md`
(40 extractors, legacy justification, resource table), `CHANGELOG.md`,
`ROADMAP.md`, and `.github/workflows/ci.yml` (fmt, clippy `-D warnings`,
tests, release build) all match the current code.

## 8. Known gaps

- Fuzz targets not executed (needs nightly toolchain).
- TUI interactive flow untested end-to-end (terminal-only).
- Extractors that open `input.path` are not fuzz-covered (documented).
- Loose edges: OOXML/ODF fire on plain `.zip`; TAR is extension-driven; EBML
  extraction is header-only (no SeekHead/Chapters/per-track tags traversal).
  Tracked in `ROADMAP.md`.
