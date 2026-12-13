# Changelog

All notable changes to this project will be documented in this file.

## [0.1.0] - 2026-12-13

### Added
- Lossless OPML 2.0 parser and deterministic XML writer (`OpmlDocument`, `Head`, `Outline`) preserving all arbitrary/vendor extension attributes.
- Typed `PodcastLibrary`, `Feed`, and `EpisodeState` conversion supporting nested folder paths, deduplication, link-only outlines, Overcast extended episode playback states (`type="podcast-episode"`, `enclosureUrl`, `progress`, `played`, `pubDate`, `userUpdatedDate`, `userDeleted`), and standalone playlist outlines.
- `ExportOptions::standard()` and `ExportOptions::extended()` presets for interoperable standard OPML 2.0 and full-state extended exports.
- Configurable security ceilings (`ParseOptions`: max bytes, max depth, max outlines), UTF-8 BOM handling, harmless entity-free `<!DOCTYPE opml>` tolerance, and strict rejection of internal DTD subsets / entity declarations.
- Optional `serde` feature for JSON/TOML/YAML serialization of all public data models.
