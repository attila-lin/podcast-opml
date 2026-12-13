# podcast-opml

Safe, lightweight OPML 2.0 and extended podcast migration parser & serializer in Rust.

`podcast-opml` handles real-world OPML exports from popular podcast clients (Overcast, Pocket Casts, AntennaPod, Castro, Apple Podcasts, and custom apps) while **losslessly preserving** folder hierarchies, Overcast-style episode playback states (`progress`, `played`, `enclosureUrl`, `userUpdatedDate`, `userDeleted`), and arbitrary custom/vendor XML attributes.

## Features

- **Lossless OPML 2.0 DOM (`OpmlDocument`)**: preserves `<head>` metadata, nested `<outline>` folder trees, and every custom/vendor attribute in deterministic `BTreeMap` order.
- **Typed podcast migration model (`PodcastLibrary`)**:
  - Deduplicates feeds by normalized HTTP/HTTPS URL and merges duplicate entries cleanly.
  - Preserves nested folder paths (`Feed::folders`) while stripping synthetic top-level `feeds` / `playlists` wrapper nodes used by Overcast and Pocket Casts.
  - Parses and writes Overcast-compatible nested episode outlines (`type="podcast-episode"`, `enclosureUrl`, `progress`, `played`, `pubDate`, `userUpdatedDate`, `userDeleted`) and standalone `podcast-playlist` outlines.
  - Exports either **strict OPML 2.0** (`ExportOptions::standard()`) for universal compatibility or **extended OPML 2.0** (`ExportOptions::extended()`) retaining episode state and vendor extensions.
- **Real-world tolerance & security**:
  - Strips UTF-8 BOMs and accepts harmless, entity-free `<!DOCTYPE opml ...>` headers.
  - Strictly rejects internal DTD subsets (`[...]`) and `<!ENTITY` / `<!ELEMENT` declarations.
  - Enforces configurable bounds on input size (16 MiB), nesting depth (64), and outline count (100,000).
  - `#![forbid(unsafe_code)]` with minimal dependencies (`quick-xml`, `thiserror`, `url`, optional `serde`).

## Installation

```toml
[dependencies]
podcast-opml = "0.1"
# Optional serde support:
# podcast-opml = { version = "0.1", features = ["serde"] }
```

## Quick Start

```rust
use podcast_opml::{ExportOptions, OpmlDocument};

let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<opml version="2.0">
  <head><title>Podcast Subscriptions</title></head>
  <body>
    <outline text="feeds">
      <outline type="rss"
               text="Example Show"
               title="Example Show"
               xmlUrl="https://example.com/feed.xml"
               htmlUrl="https://example.com"
               overcastId="42">
        <outline type="podcast-episode"
                 title="Episode 1"
                 enclosureUrl="https://example.com/ep1.mp3"
                 played="0"
                 progress="1420"
                 userUpdatedDate="2026-11-29T21:15:00Z"/>
      </outline>
    </outline>
  </body>
</opml>"#;

let doc = OpmlDocument::from_str(xml)?;
let library = doc.to_library();

assert_eq!(library.feeds.len(), 1);
let feed = &library.feeds[0];
assert_eq!(feed.xml_url, "https://example.com/feed.xml");
assert_eq!(feed.extensions.get("overcastId").map(String::as_str), Some("42"));
assert_eq!(feed.episodes[0].progress_secs, Some(1420));
assert_eq!(feed.episodes[0].progress_ms(), Some(1_420_000));

// Strict OPML 2.0 for universal import into any podcast app:
let standard_xml = library.to_opml(&ExportOptions::standard())?;
assert!(!standard_xml.contains("podcast-episode"));

// Extended OPML preserving episode progress, played flags, and vendor attributes:
let extended_xml = library.to_opml(&ExportOptions::extended())?;
assert!(extended_xml.contains("progress=\"1420\""));
# Ok::<(), podcast_opml::Error>(())
```

## Custom Extension Attributes

Any non-standard attribute on `<outline>` elements (feed, folder, or episode) is stored in `extensions: BTreeMap<String, String>` and round-tripped verbatim:

```rust
use podcast_opml::{ExportOptions, Feed, PodcastLibrary};

let mut feed = Feed {
    title: "My Show".into(),
    xml_url: "https://example.com/rss.xml".into(),
    ..Feed::default()
};
feed.extensions.insert("playbackSpeed".into(), "1.5".into());
feed.extensions.insert("skipSilence".into(), "true".into());

let lib = PodcastLibrary {
    title: Some("Backup".into()),
    feeds: vec![feed],
    ..PodcastLibrary::default()
};

let xml = lib.to_opml(&ExportOptions::extended())?;
let reparsed = PodcastLibrary::from_opml_bytes(xml.as_bytes())?;
assert_eq!(
    reparsed.feeds[0].extensions.get("playbackSpeed").map(String::as_str),
    Some("1.5")
);
# Ok::<(), podcast_opml::Error>(())
```

## License

Dual-licensed under either of:

- MIT License ([LICENSE-MIT](LICENSE-MIT))
- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))

at your option.
