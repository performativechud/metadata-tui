# Roadmap (v2.0)

## Status

- [x] Phase 1 — shared contract: `model`, `identify`, `extractor` trait +
  registry, generic extractor, analyzer document flow.
- [x] Wave 1 — real extractors: image, audio+video, docs+archives,
  binaries+fonts.
- [x] Wave 2 — advanced analysis (timeline, comparison, duplicates,
  stripping confidence grading), CLI + reporting (CSV/text/JSON), TUI
  expansion (Compare, Timeline, Duplicates, Format Inspector), perf + tests
  + docs + CI.
- [x] Integrate — lead merges agent diffs, fixes, full test run per agent.
- [x] Legacy — `src/metadata/` + `src/formats/` retained deliberately as a
  schema bridge (public `AnalysisResult` fields); justified in
  `ARCHITECTURE.md` and module docs.
- [x] Final validation — `cargo fmt --check`,
  `cargo clippy --all-targets --all-features -- -D warnings`,
  `cargo test --all-features`, `cargo build --release`, CLI+TUI workflow
  checks.

## Next

- [ ] Schema break: drop `src/metadata/` + `src/formats/` and the v1
  `AnalysisResult` fields once consumers read `document`.
- [ ] Extractor coverage pass: image dimensions/chunks, PDF text, OOXML
  properties, deeper archive (per-entry listing).
- [ ] Fuzz coverage for extractors that open `input.path` (write-to-temp
  targets), per `fuzz/README.md`.
- [ ] 12-section engineering report + publish.

## Known loose edges

- Ooxml/Odf match `is_zip` → plain `.zip` fires their stubs.
- Tar has no reliable magic — extension-driven.
- EBML extraction covers header-level elements (Duration, PixelWidth/PixelHeight,
  CodecID); no full tree traversal (SeekHead, Chapters, per-track tags).
