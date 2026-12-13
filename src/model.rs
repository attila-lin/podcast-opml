//! Core data structures for lossless OPML 2.0 trees and typed podcast libraries.

use std::collections::BTreeMap;

/// Default maximum input size accepted by [`ParseOptions`] (16 MiB).
pub const DEFAULT_MAX_BYTES: usize = 16 * 1024 * 1024;
/// Default maximum XML element nesting depth accepted by [`ParseOptions`].
pub const DEFAULT_MAX_DEPTH: usize = 64;
/// Default maximum `<outline>` element count accepted by [`ParseOptions`].
pub const DEFAULT_MAX_OUTLINES: usize = 100_000;

/// Security and compatibility controls for parsing untrusted OPML files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseOptions {
    /// Maximum allowed input size in bytes. Defaults to [`DEFAULT_MAX_BYTES`] (16 MiB).
    pub max_bytes: usize,
    /// Maximum allowed XML element nesting depth. Defaults to [`DEFAULT_MAX_DEPTH`] (64).
    pub max_depth: usize,
    /// Maximum allowed total `<outline>` elements. Defaults to [`DEFAULT_MAX_OUTLINES`] (100,000).
    pub max_outlines: usize,
    /// Allow harmless, entity-free `<!DOCTYPE opml ...>` declarations commonly emitted
    /// by legacy podcast clients. Declarations containing `<!ENTITY` or internal subsets
    /// are always rejected regardless of this flag. Defaults to `true`.
    pub allow_harmless_doctype: bool,
    /// Accept non-standard `url` attributes as a fallback for `xmlUrl` on feed outlines
    /// explicitly marked `type="rss"`. Defaults to `true`.
    pub allow_legacy_url_fallback: bool,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            max_bytes: DEFAULT_MAX_BYTES,
            max_depth: DEFAULT_MAX_DEPTH,
            max_outlines: DEFAULT_MAX_OUTLINES,
            allow_harmless_doctype: true,
            allow_legacy_url_fallback: true,
        }
    }
}

/// Output mode controlling how [`PodcastLibrary`] is serialized to OPML.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ExportMode {
    /// Strict OPML 2.0 containing subscriptions, optional folder hierarchy, and standard
    /// attributes only (maximum compatibility across all podcast apps).
    #[default]
    Standard,
    /// Extended OPML 2.0 preserving Overcast-compatible episode state outlines
    /// (`type="podcast-episode"`, `enclosureUrl`, `progress`, `played`, `userUpdatedDate`)
    /// as well as custom vendor extension attributes.
    Extended,
}

/// Controls for serializing OPML documents and podcast libraries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportOptions {
    /// Standard OPML 2.0 vs. extended OPML with episode states and vendor attributes.
    pub mode: ExportMode,
    /// Pretty-print output with 2-space indentation. Defaults to `true`.
    pub pretty: bool,
    /// Group feeds into nested `<outline text="...">` folder elements when folder
    /// metadata is present. Defaults to `true`.
    pub preserve_folders: bool,
    /// Include custom vendor extension attributes (`Feed::extensions` / `EpisodeState::extensions`)
    /// even when [`ExportMode::Standard`] is selected. Defaults to `false` in `standard()`
    /// and `true` in `extended()`.
    pub include_extensions: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self::standard()
    }
}

impl ExportOptions {
    /// Strict OPML 2.0 preset for maximum compatibility across podcast clients.
    #[must_use]
    pub fn standard() -> Self {
        Self {
            mode: ExportMode::Standard,
            pretty: true,
            preserve_folders: true,
            include_extensions: false,
        }
    }

    /// Extended OPML 2.0 preset preserving episode playback states and custom attributes.
    #[must_use]
    pub fn extended() -> Self {
        Self {
            mode: ExportMode::Extended,
            pretty: true,
            preserve_folders: true,
            include_extensions: true,
        }
    }
}

/// A lossless OPML 2.0 document preserving metadata, outline hierarchy, and custom attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct OpmlDocument {
    /// OPML version attribute (defaults to `"2.0"`).
    pub version: String,
    /// `<head>` metadata section.
    pub head: Head,
    /// Top-level `<outline>` nodes inside `<body>`.
    pub outlines: Vec<Outline>,
    /// Any extra attributes on the root `<opml>` element (e.g. XML namespaces).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub root_attributes: BTreeMap<String, String>,
}

impl Default for OpmlDocument {
    fn default() -> Self {
        Self {
            version: "2.0".to_owned(),
            head: Head::default(),
            outlines: Vec::new(),
            root_attributes: BTreeMap::new(),
        }
    }
}

/// Metadata inside an OPML `<head>` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Head {
    /// Document title (`<title>`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub title: Option<String>,
    /// Creation timestamp string (`<dateCreated>`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub date_created: Option<String>,
    /// Modification timestamp string (`<dateModified>`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub date_modified: Option<String>,
    /// Owner display name (`<ownerName>`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub owner_name: Option<String>,
    /// Owner email address (`<ownerEmail>`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub owner_email: Option<String>,
    /// Owner profile URL (`<ownerId>`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub owner_id: Option<String>,
    /// OPML spec documentation URL (`<docs>`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub docs: Option<String>,
    /// Any additional custom `<head>` elements preserved verbatim as `(tag_name, text)`.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub extensions: BTreeMap<String, String>,
}

/// A single `<outline>` node inside an OPML `<body>`.
///
/// Standard OPML 2.0 attributes are exposed as dedicated fields while every unrecognized
/// or vendor-specific attribute (such as Overcast episode progress fields or custom app
/// tags) is preserved losslessly in [`Outline::extensions`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Outline {
    /// Display text (`text` attribute; falls back to `title` if omitted in malformed input).
    pub text: String,
    /// Optional `type` attribute (e.g. `"rss"`, `"link"`, `"podcast-episode"`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub outline_type: Option<String>,
    /// Optional `title` attribute.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub title: Option<String>,
    /// Feed RSS/Atom URL (`xmlUrl` attribute).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub xml_url: Option<String>,
    /// Website or catalog page URL (`htmlUrl` attribute).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub html_url: Option<String>,
    /// Optional `url` attribute (used by link outlines and Overcast episode outlines).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub url: Option<String>,
    /// Optional `description` attribute.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub description: Option<String>,
    /// Optional `language` attribute.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub language: Option<String>,
    /// Optional `category` attribute.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub category: Option<String>,
    /// Optional `version` attribute (e.g. `"RSS2"`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub version: Option<String>,
    /// Optional `created` attribute.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub created: Option<String>,
    /// All custom / vendor extension attributes preserved verbatim in deterministic key order.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub extensions: BTreeMap<String, String>,
    /// Nested child `<outline>` nodes (folders, feeds inside folders, or episodes inside a feed).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub children: Vec<Outline>,
}

impl Outline {
    /// Look up a custom extension attribute case-insensitively.
    #[must_use]
    pub fn extension_ci(&self, key: &str) -> Option<&str> {
        self.extensions.get(key).map(String::as_str).or_else(|| {
            self.extensions
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v.as_str())
        })
    }

    /// Returns the preferred human-readable label (`text` if non-empty, otherwise `title`).
    #[must_use]
    pub fn display_name(&self) -> &str {
        if !self.text.is_empty() {
            &self.text
        } else {
            self.title.as_deref().unwrap_or("")
        }
    }
}

/// High-level, deduplicated podcast library extracted from or exported to an OPML document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PodcastLibrary {
    /// Optional library/export title (maps to `<head><title>`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub title: Option<String>,
    /// Deduplicated podcast feeds in encounter order.
    pub feeds: Vec<Feed>,
    /// Standalone playlists or non-feed smart folders preserved when present (e.g. Overcast
    /// `type="podcast-playlist"` outlines).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub playlists: Vec<Outline>,
}

/// A subscribed podcast feed with optional folder path, episode states, and vendor attributes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Feed {
    /// Podcast title.
    pub title: String,
    /// Primary RSS/Atom feed URL (`xmlUrl`). May be empty only for link-only catalog entries.
    pub xml_url: String,
    /// Optional website or catalog page URL (`htmlUrl`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub html_url: Option<String>,
    /// Optional feed description.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub description: Option<String>,
    /// Optional language tag.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub language: Option<String>,
    /// Optional category attribute.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub category: Option<String>,
    /// Folder paths containing this feed (e.g. `["Tech", "Rust"]`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub folders: Vec<String>,
    /// Episode playback/completion states attached to this feed (e.g. Overcast extended OPML).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub episodes: Vec<EpisodeState>,
    /// Vendor-specific feed attributes (e.g. `overcastId`, `overcastAddedDate`, custom flags).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub extensions: BTreeMap<String, String>,
}

/// Per-episode listening state carried inside extended podcast OPML exports (such as Overcast).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EpisodeState {
    /// Episode title (`title` or `text`).
    pub title: String,
    /// Direct audio enclosure URL (`enclosureUrl`), primary key for cross-client matching.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub enclosure_url: Option<String>,
    /// Episode webpage or vendor URL (`url` / `overcastUrl`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub url: Option<String>,
    /// Publication date string (`pubDate`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub pub_date: Option<String>,
    /// Whether the episode was marked completed/played (`played="1"` or `"true"`).
    pub played: bool,
    /// Playback position in whole seconds (`progress`), if reported.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub progress_secs: Option<u64>,
    /// Last user state modification timestamp (`userUpdatedDate`), if reported.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub user_updated_date: Option<String>,
    /// Whether the user explicitly deleted/dismissed this episode (`userDeleted="1"`).
    pub user_deleted: bool,
    /// Additional vendor episode attributes (e.g. `overcastId`, `overcastUrl`, `userRecommendedDate`).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    pub extensions: BTreeMap<String, String>,
}

impl EpisodeState {
    /// Returns playback progress converted to milliseconds, saturating on overflow.
    #[must_use]
    pub fn progress_ms(&self) -> Option<u64> {
        self.progress_secs.map(|s| s.saturating_mul(1_000))
    }
}
