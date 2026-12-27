# metadata-tui

A comprehensive metadata analysis tool for images and documents, featuring both a premium Terminal User Interface (TUI) and a full-featured CLI. Built for digital forensics, photography workflows, and privacy auditing.

## Features

### Core Analysis
- **Multi-format support**: 40 extractors across images, audio, video,
  documents, archives, executables, and fonts — see `metadata-tui formats`
- **EXIF metadata extraction**: Camera settings, timestamps, lens info, software
- **GPS coordinate extraction**: DMS and decimal formats, altitude, speed, track
- **SHA-256 hashing**: Streaming computation, collision resistance notes
- **Filesystem vs embedded timestamps**: Distinguishes creation/modification/access times
- **Read-only binary inspection**: ELF/PE/Mach-O headers, sections, symbols —
  never executes or modifies the file

### GPS Intelligence
- **Coordinate conversion**: DMS ↔ decimal degrees
- **Validation**: Bounds checking, malformed data handling
- **Reverse geocoding** (opt-in): Nominatim, coordinates only (never files), 30-day in-memory cache
- **Map integration**: Open in OpenStreetMap or Google Maps

### Terminal Interface
- **Dashboard**: Recent files, quick overview, metadata + GPS panels
- **File Explorer**: Directory navigation, multi-select, filtering
- **File Analysis** (tabbed): Overview, EXIF, GPS, Hash, Notes
- **GPS Detail**: Full coordinate display, altitude, movement data, address
- **Batch Processing**: Background workers, progress gauge, per-file error isolation
- **Compare**: Field-level diff of two files (changed/only-in-A/only-in-B)
- **Timeline**: Chronological events per file (filesystem, EXIF, GPS)
- **Duplicates**: SHA-256 duplicate groups from a batch scan
- **Format Inspector**: Format identification + extractor status per file
- **Settings**: Theme, geocoding, caching, output options (editable, saved to config)
- **Help**: Contextual keyboard shortcuts

### CLI Commands
```
metadata-tui                    # Launch TUI (interactive)
metadata-tui a <paths>          # Analyze (alias: analyze) — metadata, GPS, hashes
metadata-tui s <paths>          # Scan directory (alias: scan)
metadata-tui g <paths>          # Extract GPS data (alias: gps)
metadata-tui i <paths>          # File info only (alias: info)
metadata-tui h <paths>          # SHA-256 hashes (alias: hash)
metadata-tui b <paths>          # Batch process directory (alias: batch)
metadata-tui cmp <a> <b>        # Compare two files (aliases: diff, compare)
metadata-tui dup <paths>        # Find duplicate groups (aliases: d, duplicates)
metadata-tui t <paths>          # Chronological timeline (alias: timeline)
metadata-tui id <paths>         # Format identification (alias: identify)
metadata-tui fmt                # List supported formats (alias: formats)
metadata-tui ui                 # Explicit TUI command (alias: tui)
```

Options: `-r/--recursive`, `-f/--format text|json|csv`, `-o/--output <file>`,
`-c/--config <file>`, `--geocode`

### Performance
- Fast startup (<50ms)
- No per-frame allocations in TUI
- Background worker threads for analysis
- Minimal redraws via dirty tracking
- Streaming SHA-256 (no full-file memory)

## Installation

```bash
# From source
cargo install --git https://github.com/yourusername/metadata-tui

# Or build locally
git clone https://github.com/yourusername/metadata-tui
cd metadata-tui
cargo build --release
./target/release/metadata-tui
```

## Usage

### TUI Mode
```bash
metadata-tui              # Launch interactive TUI
metadata-tui tui          # Explicit TUI command
```

Keyboard shortcuts (contextual, shown at bottom):
- `↑↓` Navigate, `←→` Change tab/directory
- `Enter` Select/Open/Analyze; toggle a setting (Settings)
- `Space` Multi-select (Explorer)
- `Tab`/`Shift+Tab` Switch panel focus
- `/` Search/Filter
- `?` Help, `q` Quit, `Esc` Back
- `e` Explorer, `b` Batch, `s` Settings (Dashboard)
- `c` Compare, `t` Timeline, `u` Duplicates, `f` Format inspector (Dashboard)
- `1-5` Switch analysis tabs
- `g` GPS detail, `h` Hash detail, `c` Copy coordinates/hash
- `o` Open file/map, `d` Toggle DMS/Decimal

Settings changes are written to `metadata-tui.toml` in your platform config
directory (`~/.config/metadata-tui.toml` on Linux).

### CLI Mode
```bash
# Single file analysis
metadata-tui analyze photo.jpg

# Multiple files with recursive directory scan
metadata-tui analyze ./photos --recursive

# JSON output for scripting
metadata-tui analyze photo.jpg --format json

# GPS extraction with reverse geocoding
metadata-tui gps photo.jpg --geocode

# Batch process with CSV export
metadata-tui batch ./photos --recursive --format csv --output report.csv

# Hash only
metadata-tui h photo.jpg
```

## Configuration

Config file at `~/.config/metadata-tui.toml` (created when you change a setting; override with `--config <path>`):
```toml
[theme]
name = "default"       # "default" | "high_contrast"
dark_mode = true

[geocoding]
enabled = false        # Opt-in reverse geocoding
provider = "nominatim"
cache_results = true

[output]
json_pretty = true
include_hashes = true
include_gps = true

[scanning]
recursive = false
follow_symlinks = false
max_depth = null
excluded_patterns = []
```

## Privacy & Security

- **No network by default**: Reverse geocoding is opt-in (`--geocode` flag or config)
- **Coordinates only**: When geocoding, only lat/lon sent to Nominatim — never files or metadata
- **Local processing**: All analysis runs locally
- **No telemetry**: No usage data collected
- **Hash ≠ authenticity**: SHA-256 verifies integrity against a known value, not proof of origin

## Supported Formats

40 extractors across 7 families. `metadata-tui formats` prints the live
registry. Highlights:

| Family | Extractors |
|---|---|
| Image | JPEG, TIFF, BigTIFF, PNG, WebP, GIF, BMP, SVG, HEIC, AVIF, ICO |
| Audio | MP3/ID3, FLAC, OGG, WAV/RIFF, AIFF, M4A (lofty) |
| Video | MP4/MOV, MKV/WebM, AVI, FLV (lofty + EBML) |
| Document | PDF, OOXML (docx/xlsx), ODF, RTF |
| Archive | ZIP, TAR, GZIP, BZ2, XZ, 7z, RAR (headers only, resource-capped) |
| Executable | ELF, PE, Mach-O (read-only via `object`) |
| Font | TTF, OTF, WOFF |

GPS: EXIF GPSInfo (DMS and decimal) from JPEG/TIFF. Reverse geocoding is
opt-in.

## Building

```bash
# Debug build
cargo build

# Release build
cargo build --release

# With reverse geocoding feature
cargo build --release --features reverse-geocoding

# Check formatting
cargo fmt --check

# Lint
cargo clippy

# Test
cargo test
```

## License

MIT License — see [LICENSE](LICENSE)

## Contributing

PRs welcome. Please:
- Run `cargo fmt` and `cargo clippy` before submitting
- Add tests for new features
- Keep changes minimal and focused

## Acknowledgments

- [`exif`](https://crates.io/crates/exif) — EXIF parsing
- [`image`](https://crates.io/crates/image) — Image format support
- [`pdf-extract`](https://crates.io/crates/pdf-extract) — PDF text extraction
- [`ratatui`](https://crates.io/crates/ratatui) — TUI framework
- [`crossterm`](https://crates.io/crates/crossterm) — Terminal manipulation
- [`tokio`](https://crates.io/crates/tokio) — Async runtime