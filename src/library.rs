//! Conversion between lossless [`OpmlDocument`] trees and typed [`PodcastLibrary`] models.

use crate::{
    EpisodeState, ExportMode, ExportOptions, Feed, Head, OpmlDocument, Outline, PodcastLibrary,
};
use std::collections::{BTreeMap, HashMap};
use url::Url;

/// Convert a parsed [`OpmlDocument`] into a deduplicated, typed [`PodcastLibrary`].
pub fn extract_library(doc: &OpmlDocument, allow_legacy_url_fallback: bool) -> PodcastLibrary {
    let mut library = PodcastLibrary {
        title: doc.head.title.clone(),
        feeds: Vec::new(),
        playlists: Vec::new(),
    };
    let mut feed_index: HashMap<String, usize> = HashMap::new();
    let mut folder_stack: Vec<String> = Vec::new();

    for outline in &doc.outlines {
        walk_outline(
            outline,
            0,
            allow_legacy_url_fallback,
            &mut folder_stack,
            &mut library,
            &mut feed_index,
        );
    }

    library
}

/// Build an [`OpmlDocument`] from a [`PodcastLibrary`] using the requested [`ExportOptions`].
pub fn build_document(library: &PodcastLibrary, options: &ExportOptions) -> OpmlDocument {
    let mut doc = OpmlDocument {
        version: "2.0".to_owned(),
        head: Head {
            title: library.title.clone(),
            ..Head::default()
        },
        outlines: Vec::new(),
        root_attributes: BTreeMap::new(),
    };

    if options.mode == ExportMode::Extended && !library.playlists.is_empty() {
        let mut playlists_root = Outline {
            text: "playlists".to_owned(),
            ..Outline::default()
        };
        playlists_root
            .children
            .extend(library.playlists.iter().cloned());
        doc.outlines.push(playlists_root);
    }

    if options.preserve_folders {
        for feed in &library.feeds {
            let feed_outline = feed_to_outline(feed, options);
            if feed.folders.is_empty() {
                doc.outlines.push(feed_outline);
            } else {
                insert_into_folders(&mut doc.outlines, &feed.folders, feed_outline);
            }
        }
    } else {
        for feed in &library.feeds {
            doc.outlines.push(feed_to_outline(feed, options));
        }
    }

    doc
}

fn walk_outline(
    outline: &Outline,
    depth: usize,
    allow_legacy_url_fallback: bool,
    folders: &mut Vec<String>,
    library: &mut PodcastLibrary,
    feed_index: &mut HashMap<String, usize>,
) {
    if is_playlist_outline(outline) {
        library.playlists.push(outline.clone());
        return;
    }

    if let Some(feed) = outline_to_feed(outline, folders, allow_legacy_url_fallback) {
        let key = feed_dedup_key(&feed);
        if let Some(&existing_idx) = feed_index.get(&key) {
            merge_feed(&mut library.feeds[existing_idx], feed);
        } else {
            let idx = library.feeds.len();
            feed_index.insert(key, idx);
            library.feeds.push(feed);
        }
        return;
    }

    if outline.children.is_empty() {
        return;
    }

    // Overcast and Pocket Casts wrap all subscriptions in a synthetic top-level
    // `<outline text="feeds">` (or `<outline text="playlists">`) container.
    let label = outline.display_name().trim();
    let skip_wrapper = depth == 0
        && outline.outline_type.is_none()
        && (label.eq_ignore_ascii_case("feeds") || label.eq_ignore_ascii_case("playlists"));

    if !skip_wrapper && !label.is_empty() {
        folders.push(label.to_owned());
    }
    for child in &outline.children {
        walk_outline(
            child,
            depth + 1,
            allow_legacy_url_fallback,
            folders,
            library,
            feed_index,
        );
    }
    if !skip_wrapper && !label.is_empty() {
        folders.pop();
    }
}

fn is_playlist_outline(outline: &Outline) -> bool {
    outline.outline_type.as_deref().is_some_and(|t| {
        t.eq_ignore_ascii_case("podcast-playlist") || t.eq_ignore_ascii_case("playlist")
    })
}

fn is_episode_outline(outline: &Outline) -> bool {
    if outline
        .outline_type
        .as_deref()
        .is_some_and(|t| t.eq_ignore_ascii_case("podcast-episode"))
    {
        return true;
    }
    outline.xml_url.is_none()
        && (outline.extension_ci("enclosureUrl").is_some()
            || outline.extension_ci("progress").is_some()
            || outline.extension_ci("played").is_some())
}

fn outline_to_feed(
    outline: &Outline,
    folders: &[String],
    allow_legacy_url_fallback: bool,
) -> Option<Feed> {
    if is_episode_outline(outline) {
        return None;
    }

    let xml_url = outline
        .xml_url
        .as_deref()
        .and_then(valid_http_url)
        .or_else(|| {
            if allow_legacy_url_fallback
                && outline
                    .outline_type
                    .as_deref()
                    .is_some_and(|t| t.eq_ignore_ascii_case("rss"))
            {
                outline.url.as_deref().and_then(valid_http_url)
            } else {
                None
            }
        });

    let html_url = outline.html_url.as_deref().and_then(valid_http_url);

    let is_link_only = xml_url.is_none()
        && outline
            .outline_type
            .as_deref()
            .is_some_and(|t| t.eq_ignore_ascii_case("link"))
        && html_url.is_some()
        && outline.children.is_empty();

    if xml_url.is_none() && !is_link_only {
        return None;
    }

    let mut episodes = Vec::new();
    for child in &outline.children {
        if is_episode_outline(child) {
            episodes.push(outline_to_episode(child));
        }
    }

    Some(Feed {
        title: outline.display_name().to_owned(),
        xml_url: xml_url.unwrap_or_default(),
        html_url,
        description: outline.description.clone(),
        language: outline.language.clone(),
        category: outline.category.clone(),
        folders: folders.to_vec(),
        episodes,
        extensions: outline.extensions.clone(),
    })
}

fn outline_to_episode(outline: &Outline) -> EpisodeState {
    let mut enclosure_url = None;
    let mut pub_date = None;
    let mut played = false;
    let mut progress_secs = None;
    let mut user_updated_date = None;
    let mut user_deleted = false;
    let mut extra = BTreeMap::new();

    for (k, v) in &outline.extensions {
        match k.as_str() {
            key if key.eq_ignore_ascii_case("enclosureUrl") => {
                enclosure_url = valid_http_url(v);
            }
            key if key.eq_ignore_ascii_case("pubDate") => {
                if !v.trim().is_empty() {
                    pub_date = Some(v.trim().to_owned());
                }
            }
            key if key.eq_ignore_ascii_case("played") => {
                played = parse_bool_flag(v);
            }
            key if key.eq_ignore_ascii_case("progress") => {
                progress_secs = parse_progress_secs(v);
            }
            key if key.eq_ignore_ascii_case("userUpdatedDate") => {
                if !v.trim().is_empty() {
                    user_updated_date = Some(v.trim().to_owned());
                }
            }
            key if key.eq_ignore_ascii_case("userDeleted") => {
                user_deleted = parse_bool_flag(v);
            }
            _ => {
                extra.insert(k.clone(), v.clone());
            }
        }
    }

    let url = outline
        .url
        .as_deref()
        .and_then(valid_http_url)
        .or_else(|| outline.html_url.as_deref().and_then(valid_http_url));

    EpisodeState {
        title: outline.display_name().to_owned(),
        enclosure_url,
        url,
        pub_date,
        played,
        progress_secs,
        user_updated_date,
        user_deleted,
        extensions: extra,
    }
}

fn feed_to_outline(feed: &Feed, options: &ExportOptions) -> Outline {
    let is_link_only = feed.xml_url.is_empty() && feed.html_url.is_some();
    let mut outline = Outline {
        text: feed.title.clone(),
        outline_type: Some(if is_link_only { "link" } else { "rss" }.to_owned()),
        title: (!feed.title.is_empty()).then(|| feed.title.clone()),
        xml_url: (!feed.xml_url.is_empty()).then(|| feed.xml_url.clone()),
        html_url: feed.html_url.clone(),
        description: feed.description.clone(),
        language: feed.language.clone(),
        category: feed.category.clone(),
        ..Outline::default()
    };

    if options.include_extensions || options.mode == ExportMode::Extended {
        outline
            .extensions
            .extend(feed.extensions.iter().map(|(k, v)| (k.clone(), v.clone())));
    }

    if options.mode == ExportMode::Extended {
        for ep in &feed.episodes {
            outline.children.push(episode_to_outline(ep, options));
        }
    }

    outline
}

fn episode_to_outline(ep: &EpisodeState, options: &ExportOptions) -> Outline {
    let mut extensions = BTreeMap::new();
    if let Some(enclosure) = &ep.enclosure_url {
        extensions.insert("enclosureUrl".to_owned(), enclosure.clone());
    }
    if let Some(pub_date) = &ep.pub_date {
        extensions.insert("pubDate".to_owned(), pub_date.clone());
    }
    if ep.played {
        extensions.insert("played".to_owned(), "1".to_owned());
    }
    if let Some(progress) = ep.progress_secs {
        extensions.insert("progress".to_owned(), progress.to_string());
    }
    if let Some(updated) = &ep.user_updated_date {
        extensions.insert("userUpdatedDate".to_owned(), updated.clone());
    }
    if ep.user_deleted {
        extensions.insert("userDeleted".to_owned(), "1".to_owned());
    }
    if options.include_extensions {
        for (k, v) in &ep.extensions {
            extensions.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }

    Outline {
        text: ep.title.clone(),
        outline_type: Some("podcast-episode".to_owned()),
        title: (!ep.title.is_empty()).then(|| ep.title.clone()),
        url: ep.url.clone(),
        extensions,
        ..Outline::default()
    }
}

fn insert_into_folders(outlines: &mut Vec<Outline>, path: &[String], item: Outline) {
    let Some((first, rest)) = path.split_first() else {
        outlines.push(item);
        return;
    };
    let pos = outlines
        .iter()
        .position(|o| o.xml_url.is_none() && o.outline_type.is_none() && o.text == *first);
    let idx = match pos {
        Some(i) => i,
        None => {
            outlines.push(Outline {
                text: first.clone(),
                ..Outline::default()
            });
            outlines.len() - 1
        }
    };
    insert_into_folders(&mut outlines[idx].children, rest, item);
}

fn feed_dedup_key(feed: &Feed) -> String {
    if !feed.xml_url.is_empty() {
        normalize_url_key(&feed.xml_url)
    } else if let Some(html) = &feed.html_url {
        format!("link:{}", normalize_url_key(html))
    } else {
        format!("title:{}", feed.title.to_ascii_lowercase())
    }
}

fn normalize_url_key(raw: &str) -> String {
    let Ok(mut parsed) = Url::parse(raw) else {
        return raw.trim().to_ascii_lowercase();
    };
    parsed.set_fragment(None);
    let mut s = parsed.to_string();
    if s.ends_with('/') && parsed.path() == "/" && parsed.query().is_none() {
        s.pop();
    }
    s
}

fn merge_feed(existing: &mut Feed, incoming: Feed) {
    if existing.title.is_empty() && !incoming.title.is_empty() {
        existing.title = incoming.title;
    }
    if existing.html_url.is_none() {
        existing.html_url = incoming.html_url;
    }
    if existing.description.is_none() {
        existing.description = incoming.description;
    }
    if existing.language.is_none() {
        existing.language = incoming.language;
    }
    if existing.category.is_none() {
        existing.category = incoming.category;
    }
    if existing.folders.is_empty() && !incoming.folders.is_empty() {
        existing.folders = incoming.folders;
    }
    for (k, v) in incoming.extensions {
        existing.extensions.entry(k).or_insert(v);
    }
    for ep in incoming.episodes {
        let duplicate = existing.episodes.iter_mut().find(|cur| {
            cur.enclosure_url.is_some() && cur.enclosure_url == ep.enclosure_url
                || (cur.enclosure_url.is_none()
                    && !cur.title.is_empty()
                    && cur.title == ep.title
                    && cur.pub_date == ep.pub_date)
        });
        if let Some(cur) = duplicate {
            cur.played |= ep.played;
            cur.user_deleted |= ep.user_deleted;
            cur.progress_secs = match (cur.progress_secs, ep.progress_secs) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            };
            if cur.user_updated_date.is_none() {
                cur.user_updated_date = ep.user_updated_date;
            }
            for (k, v) in ep.extensions {
                cur.extensions.entry(k).or_insert(v);
            }
        } else {
            existing.episodes.push(ep);
        }
    }
}

fn valid_http_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let parsed = Url::parse(trimmed).ok()?;
    if matches!(parsed.scheme(), "http" | "https") && parsed.has_host() {
        Some(parsed.into())
    } else {
        None
    }
}

fn parse_bool_flag(raw: &str) -> bool {
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes"
    )
}

fn parse_progress_secs(raw: &str) -> Option<u64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(n) = trimmed.parse::<u64>() {
        return Some(n);
    }
    let f = trimmed.parse::<f64>().ok()?;
    if f.is_finite() && f >= 0.0 && f <= (u64::MAX as f64) {
        Some(f.floor() as u64)
    } else {
        None
    }
}
