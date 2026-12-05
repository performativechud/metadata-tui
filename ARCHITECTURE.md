# Architecture (v2)

Layered pipeline:

```
FileInput ──> extractor::extract_all ──> identify ──> analyzer ──> AnalysisResult ──> TUI / CLI
   ^                (registry, 40 extractors)  (overwrites    (legacy bridge +        (document field)
   |                merge + status agg)    document.format)  notes)
open_file_input
(256 KiB header, fs times, mime, sha256 pass-through)
```

Keep this diagram in sync when extractors are added: `metadata-tui formats`
prints the live registry grouped by family.

## 1. Unified model (`src/model/mod.rs`)

- `MetadataDocument` — single source of truth for extracted data:
  - `fields: Vec<MetadataField>` — `MetadataValue` (String/Number/Bool/Datetime/Binary),
    `Category` (File/Content/Media/Document/Executable/Archive/Gps/...), `Source`
    (Format/Exif/Xmp/Iptc/Tags/Container/Fs/Hash/Inference), `Confidence`
    (constants `CONF_HIGH` 0.90 / `CONF_MED` 0.50 / `CONF_LOW` 0.20).
  - `format: Option<FormatInfo>` — name, family, confidence, signature_match, extension_mismatch.
  - `diagnostics: Vec<Diagnostic>` — `DiagnosticLevel` (Info/Warning/Error) + source + message.
  - `merge()` — union of fields/diagnostics; keeps highest-confidence format.
- `FileInput` — path, name, ext, mime, size, `header: Vec<u8>` (first `HEADER_BYTES` = 256 KiB),
  fs created/modified/accessed, optional pre-computed `sha256`. Built by `open_file_input`
  (async) or `file_input_from_parts` (sync, for tests).
- `ExtractionOutcome { status, document }` — `ExtractionStatus`:
  - `Supported` — format fully supported, metadata extracted
  - `Recognized` — format recognized, limited/no extraction yet
  - `Unsupported` — format known, no extractor
  - `Corrupt` — format detected, parse failed (diagnostics carry the reason)
- Advanced-analysis types: `Timeline`, `Comparison`, `DuplicateReport`, `History`,
  `HistoryEntry`, `StrippingFinding`.

## 2. Extractor contract (`src/extractor/mod.rs`)

```rust
trait MetadataExtractor: Send + Sync {
    fn id(&self) -> &str;                              // "image:jpeg"
    fn families(&self) -> &'static [FormatFamily];
    fn match_header(&self, header: &[u8]) -> bool;      // cheap signature check
    fn match_extension(&self, ext: &str) -> bool { false }
    fn extract(&self, input: &FileInput) -> ExtractionOutcome;  // never Err
}
```

- `registry()` — static list (currently 40 structs across
  `generic`, `image`, `audio`, `video`, `document`, `archive`, `binary`, `font`).
- `extract_all(input)` — runs GenericExtractor, then every extractor whose
  `match_header` or `match_extension` fires; merges documents; aggregates status
  (Corrupt wins over everything else, then Unsupported, then Recognized, then
  Supported).
- **Stub pattern**: `pending(id)` helper returns `Recognized` + Info diagnostic
  `"stub: implementation pending"`. Real implementations replace `extract` only.
- **Rules for extractors**:
  - `extract` is synchronous; keep I/O bounded (header already in hand; open the
    file only for capped reads — e.g. `read(0..cap)` with explicit byte caps).
  - Never execute parsed content. Never write files. No network.
  - Malformed data → `Corrupt` + diagnostic, no panic, no unwrap on input bytes.
  - Parse failures mid-stream are data, not errors: report what was read.
  - Keep struct names, `id()`, `families()`, matchers as declared in the registry;
    new extractors get reported to the lead for registry wiring.

## 3. Identification (`src/identify/mod.rs`)

- Signature table (magic bytes + confidence) with contextual checks:
  RIFF subtype, FORM subtype, ISO-BMFF major_brand, PE @ 0x3C, Mach-O fat.
- Extension hints for text-like formats; text sniffing fallback.
- `check_mismatch` — family-level mismatch always; name-level within family via
  canonical keys (`canon_detected` / `ext_canon_name`).
- `identify(header, ext)` overwrites `document.format` in the analyzer flow.

## 4. Analyzer (`src/analyzer/mod.rs`)

Order per file:
1. `get_file_info` (size, mtime, mime)
2. hashes (when `include_hashes`)
3. `open_file_input` (sha passed through; 256 KiB header read)
4. `extractor::extract_all` → document
5. `identify` overwrites `document.format`
6. legacy `metadata::extract_metadata` + `gps::extract_gps` (bridge)
7. notes

Legacy `src/metadata/` + `src/formats/` are **retained deliberately** as a
bridge: they fill public schema fields (`AnalysisResult.metadata`,
`FileInfo.dimensions`/`format`) that existing consumers read. A schema break
removes them. The analyzer degrades to a diagnostic (not an error) when the
legacy path fails.

## 5. Resource limits

| Resource | Limit | Where |
|---|---|---|
| Header read | 256 KiB | `model::open_file_input` |
| Archive entry list | cap on entries + uncompressed total | `extractor::archive` |
| Executables | read-only via `object` | `extractor::binary` |
| Network | off unless `reverse-geocoding` feature | `gps` |
| Hashing | streaming, bounded buffers | perf pass |

## 6. File ownership (no git — agents work in place)

| Owner | Files |
|---|---|
| lead | `model/mod.rs`, `identify/mod.rs`, `extractor/mod.rs`, `extractor/generic.rs`, `analyzer/mod.rs`, `lib.rs`, `Cargo.toml` |
| A1 image | `extractor/image.rs` |
| A2 audio+video | `extractor/audio.rs`, `extractor/video.rs` |
| A3 docs+archives | `extractor/document.rs`, `extractor/archive.rs` |
| A4 binaries+fonts | `extractor/binary.rs`, `extractor/font.rs` |
| A5 advanced | new `analysis/` modules (lead wires into `lib.rs`) |
| A6 CLI+reports | `main.rs`, `output/`, new report modules |
| A7 TUI | `tui/` |
| A8 perf+tests+docs | `benches/`, `fuzz/`, `tests/`, docs, CI |

Shared-file edits by non-lead agents are forbidden; changes are reported and
the lead applies them.
