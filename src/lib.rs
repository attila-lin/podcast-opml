//! Safe OPML 2.0 and extended podcast migration parser & serializer.
//!
//! `podcast-opml` handles real-world OPML exports from podcast clients such as Overcast,
//! Pocket Casts, AntennaPod, Castro, and Apple Podcasts, while preserving custom vendor
//! attributes and nested episode playback state (`progress`, `played`, `enclosureUrl`,
//! `userUpdatedDate`) losslessly.
//!
//! # Security
//!
//! Parsing enforces configurable ceilings on byte size (default 16 MiB), XML nesting
//! depth (default 64), and total outline count (default 100,000), strips UTF-8 BOMs,
//! tolerates harmless entity-free `<!DOCTYPE opml ...>` headers, and strictly rejects
//! internal DTD subsets and `<!ENTITY` declarations.
//!
//! # Quick Start
//!
//! ```
//! use podcast_opml::{ExportOptions, OpmlDocument};
//!
//! let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
//! <opml version="2.0">
//!   <head><title>My Podcasts</title></head>
//!   <body>
//!     <outline text="Tech">
//!       <outline type="rss" text="Rustacean Station"
//!                xmlUrl="https://rustacean-station.org/podcast.rss"
//!                overcastId="12345">
//!         <outline type="podcast-episode"
//!                  title="Async Rust"
//!                  enclosureUrl="https://rustacean-station.org/ep1.mp3"
//!                  played="0"
//!                  progress="642"/>
//!       </outline>
//!     </outline>
//!   </body>
//! </opml>"#;
//!
//! let doc = OpmlDocument::from_str(xml)?;
//! let library = doc.to_library();
//! assert_eq!(library.feeds.len(), 1);
//! assert_eq!(library.feeds[0].folders, vec!["Tech"]);
//! assert_eq!(library.feeds[0].episodes[0].progress_secs, Some(642));
//!
//! // Export as strict standard OPML 2.0 or extended OPML with episode states:
//! let standard_xml = library.to_opml(&ExportOptions::standard())?;
//! let extended_xml = library.to_opml(&ExportOptions::extended())?;
//! assert!(!standard_xml.contains("podcast-episode"));
//! assert!(extended_xml.contains("progress=\"642\""));
//! # Ok::<(), podcast_opml::Error>(())
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod error;
mod library;
mod model;
mod parser;
mod writer;

pub use error::{Error, Result};
pub use model::{
    DEFAULT_MAX_BYTES, DEFAULT_MAX_DEPTH, DEFAULT_MAX_OUTLINES, EpisodeState, ExportMode,
    ExportOptions, Feed, Head, OpmlDocument, Outline, ParseOptions, PodcastLibrary,
};

impl OpmlDocument {
    /// Parse an OPML document from a UTF-8 string using [`ParseOptions::default`].
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(input: &str) -> Result<Self> {
        parser::parse_str(input, &ParseOptions::default())
    }

    /// Parse an OPML document from raw UTF-8 bytes using [`ParseOptions::default`].
    pub fn from_bytes(raw: &[u8]) -> Result<Self> {
        parser::parse_bytes(raw, &ParseOptions::default())
    }

    /// Parse an OPML document from raw UTF-8 bytes with custom [`ParseOptions`].
    pub fn parse_with_options(raw: &[u8], options: &ParseOptions) -> Result<Self> {
        parser::parse_bytes(raw, options)
    }

    /// Serialize this document back to pretty-printed OPML XML.
    pub fn to_xml(&self) -> Result<String> {
        writer::write_document(self, true)
    }

    /// Serialize this document to OPML XML with configurable indentation.
    pub fn to_xml_with_pretty(&self, pretty: bool) -> Result<String> {
        writer::write_document(self, pretty)
    }

    /// Extract a deduplicated, strongly typed [`PodcastLibrary`] from this OPML tree.
    #[must_use]
    pub fn to_library(&self) -> PodcastLibrary {
        library::extract_library(self, true)
    }

    /// Extract a [`PodcastLibrary`] while controlling whether legacy `url` attributes on
    /// `type="rss"` outlines are accepted as a fallback for `xmlUrl`.
    #[must_use]
    pub fn to_library_with_options(&self, allow_legacy_url_fallback: bool) -> PodcastLibrary {
        library::extract_library(self, allow_legacy_url_fallback)
    }

    /// Construct an [`OpmlDocument`] from a [`PodcastLibrary`].
    #[must_use]
    pub fn from_library(library: &PodcastLibrary, options: &ExportOptions) -> Self {
        library::build_document(library, options)
    }
}

impl std::str::FromStr for OpmlDocument {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        OpmlDocument::from_str(s)
    }
}

impl PodcastLibrary {
    /// Parse OPML bytes directly into a typed [`PodcastLibrary`] using [`ParseOptions::default`].
    pub fn from_opml_bytes(raw: &[u8]) -> Result<Self> {
        let opts = ParseOptions::default();
        let doc = parser::parse_bytes(raw, &opts)?;
        Ok(library::extract_library(
            &doc,
            opts.allow_legacy_url_fallback,
        ))
    }

    /// Parse OPML bytes directly into a typed [`PodcastLibrary`] with custom [`ParseOptions`].
    pub fn from_opml_with_options(raw: &[u8], options: &ParseOptions) -> Result<Self> {
        let doc = parser::parse_bytes(raw, options)?;
        Ok(library::extract_library(
            &doc,
            options.allow_legacy_url_fallback,
        ))
    }

    /// Convert this library into an [`OpmlDocument`] and serialize it to OPML XML.
    pub fn to_opml(&self, options: &ExportOptions) -> Result<String> {
        let doc = library::build_document(self, options);
        writer::write_document(&doc, options.pretty)
    }
}
