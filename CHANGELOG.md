# Changelog

All notable changes to this project.

## v2.0.0

### Added
- Unified metadata model (`model`): typed fields with
  category/source/confidence, 4-level extraction honesty
  (Supported/Recognized/Unsupported/Corrupt), 256 KiB bounded `FileInput`.
- Extensible extractor architecture: `MetadataExtractor` trait, static registry
  (40 extractors), header/extension matching, document merge + status
  aggregation.
- Format identification: magic-byte signatures, contextual RIFF/FORM/BMFF/PE/
  Mach-O checks, extension mismatch detection.
- Advanced analysis contracts: `Timeline`, `Comparison`, `DuplicateReport`,
  `History`, `StrippingFinding`.
- Pinned dependencies: `lofty` (audio/video tags), `object` (ELF/PE/Mach-O,
  read-only), `zip`/`quick-xml` (docs/archives), `criterion`, `proptest`.
- Real extractors (Wave 1+2): audio (lofty 0.22: MP3/FLAC/OGG/WAV/AIFF/M4A),
  video (MP4/MOV, MKV/WebM via EBML, AVI, FLV), document (PDF, OOXML, ODF,
  RTF), archive (ZIP, TAR, GZIP, BZ2, XZ, 7z, RAR — headers only),
  executable (ELF/PE/Mach-O read-only via `object`), font (TTF/OTF/WOFF).
- CLI: `compare`, `duplicates`, `timeline`, `identify`, `formats`, `scan`
  commands; `--format text|json|csv` output selection; CSV report writers.
- TUI: Compare, Timeline, Duplicates, and Format Inspector screens.
- Resource protections: archive entry caps (500 ZIP / 200 TAR), 2 GiB
  uncompressed-bomb cap, 256 KiB header read, 1 MiB video read cap,
  streaming SHA-256.
- Fuzz targets (`fuzz/`): magic-byte identification and all extractor header
  matchers; see `fuzz/README.md`.
- CI: GitHub Actions workflow (fmt, clippy `-D warnings`, tests, release
  build).

### Changed
- EBML (Matroska/WebM) parser replaced with a bounded element scan: validates
  size VINTs, sanity-checks durations (float64 ms), pixel dims (uint range), and
  codec strings; container-only files now report `Recognized` instead of
  over-claiming `Supported`.
- ISO-BMFF and EBML extractors disambiguated by major brand / DocType, so mp4,
  mov, m4a, heic, avif, mkv, webm files no longer double-fire across extractors
  (the duplicate-duration/width/height output is gone).
- `formats` command lists the live extractor registry (40 extractors, 7
  families) instead of a hardcoded image list.
- Directory scans match against the extractor registry, not a 7-extension
  allowlist; explicit paths are always analyzed.
- Text output now shows the unified `document` fields and diagnostics.
- Registry diagnostic emitted when no format-specific extractor matched.

### Fixed
- `analyze`/`scan` exit non-zero when a path does not exist.
- `compare`/`duplicates`/`timeline`/`identify` honor `--format json`.
- Legacy `metadata`/`gps` extraction failures no longer abort the unified
  pipeline; they degrade to a `Warning` diagnostic.
- ZIP mtime now always parsed (was wrongly gated on the FNAME flag bit);
  RTF `\creationtime` now uses its trailing digits.
- Rewrote broken extractor tests to temp-file fixtures and `.display()`
  assertions.
