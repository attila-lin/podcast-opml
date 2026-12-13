#[cfg(feature = "serde")]
use podcast_opml::{EpisodeState, Feed};
use podcast_opml::{Error, ExportMode, ExportOptions, OpmlDocument, ParseOptions, PodcastLibrary};

#[test]
fn parses_and_roundtrips_overcast_extended_opml() {
    let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<opml version="1.0">
  <head>
    <title>Overcast Podcast Subscriptions &amp; History</title>
    <dateCreated>Mon, 01 Dec 2026 12:00:00 +0000</dateCreated>
  </head>
  <body>
    <outline text="playlists">
      <outline type="podcast-playlist" title="Queue" smart="0" sorting="manual" includePodcastIds="123456"/>
    </outline>
    <outline text="feeds">
      <outline type="rss"
               text="Example Classical &amp; Talk"
               title="Example Classical &amp; Talk"
               xmlUrl="https://example.org/feed.rss"
               htmlUrl="https://example.org/show"
               overcastId="123456"
               overcastAddedDate="Mon, 15 Jan 2024 10:00:00 +0000">
        <outline type="podcast-episode"
                 title="Ep. 42: Deep Dive"
                 overcastId="9876543"
                 overcastUrl="https://overcast.fm/+123456/9876543"
                 url="https://example.org/ep42"
                 pubDate="Fri, 27 Nov 2026 08:00:00 +0000"
                 enclosureUrl="https://cdn.example.org/audio/ep42.mp3"
                 played="0"
                 progress="1420"
                 userUpdatedDate="Sun, 29 Nov 2026 21:15:00 +0000"/>
        <outline type="podcast-episode"
                 title="Ep. 41: Completed Episode"
                 enclosureUrl="https://cdn.example.org/audio/ep41.mp3"
                 played="1"
                 progress="3600"
                 userDeleted="1"/>
      </outline>
    </outline>
  </body>
</opml>"#;

    let doc = OpmlDocument::from_str(xml).expect("parse Overcast OPML");
    assert_eq!(doc.version, "1.0");
    assert_eq!(
        doc.head.title.as_deref(),
        Some("Overcast Podcast Subscriptions & History")
    );

    // Lossless DOM round-trip retains playlists, feeds, episodes, and custom attributes.
    let raw_roundtrip = doc.to_xml().expect("write lossless XML");
    let doc2 = OpmlDocument::from_str(&raw_roundtrip).expect("reparse lossless XML");
    assert_eq!(doc, doc2);

    // Typed podcast library strips synthetic `feeds` / `playlists` wrappers cleanly.
    let lib = doc.to_library();
    assert_eq!(lib.playlists.len(), 1);
    assert_eq!(lib.playlists[0].display_name(), "Queue");
    assert_eq!(lib.feeds.len(), 1);

    let feed = &lib.feeds[0];
    assert_eq!(feed.title, "Example Classical & Talk");
    assert_eq!(feed.xml_url, "https://example.org/feed.rss");
    assert_eq!(feed.html_url.as_deref(), Some("https://example.org/show"));
    assert!(feed.folders.is_empty());
    assert_eq!(
        feed.extensions.get("overcastId").map(String::as_str),
        Some("123456")
    );
    assert_eq!(feed.episodes.len(), 2);

    let ep0 = &feed.episodes[0];
    assert_eq!(ep0.title, "Ep. 42: Deep Dive");
    assert_eq!(
        ep0.enclosure_url.as_deref(),
        Some("https://cdn.example.org/audio/ep42.mp3")
    );
    assert!(!ep0.played);
    assert_eq!(ep0.progress_secs, Some(1420));
    assert_eq!(ep0.progress_ms(), Some(1_420_000));
    assert_eq!(
        ep0.extensions.get("overcastId").map(String::as_str),
        Some("9876543")
    );

    let ep1 = &feed.episodes[1];
    assert!(ep1.played);
    assert!(ep1.user_deleted);
    assert_eq!(ep1.progress_secs, Some(3600));

    // Standard export strips episode outlines & vendor attributes for maximum interoperability.
    let standard_xml = lib
        .to_opml(&ExportOptions::standard())
        .expect("export standard OPML");
    assert!(!standard_xml.contains("podcast-episode"));
    assert!(!standard_xml.contains("overcastId"));
    let from_standard = PodcastLibrary::from_opml_bytes(standard_xml.as_bytes()).unwrap();
    assert_eq!(from_standard.feeds.len(), 1);
    assert!(from_standard.feeds[0].episodes.is_empty());

    // Extended export preserves episodes, playlists, progress, played, and vendor attributes.
    let extended_xml = lib
        .to_opml(&ExportOptions::extended())
        .expect("export extended OPML");
    let from_extended = PodcastLibrary::from_opml_bytes(extended_xml.as_bytes()).unwrap();
    assert_eq!(from_extended, lib);
}

#[test]
fn preserves_nested_folders_and_supports_flat_export() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<opml version="2.0">
  <head><title>Folders</title></head>
  <body>
    <outline text="Technology">
      <outline text="Rust &amp; Systems">
        <outline type="rss" text="Low Level" xmlUrl="https://low.example.com/rss.xml"/>
      </outline>
      <outline type="rss" text="General Tech" xmlUrl="https://tech.example.com/rss.xml"/>
    </outline>
    <outline type="rss" text="Uncategorized" xmlUrl="https://misc.example.com/rss.xml"/>
  </body>
</opml>"#;

    let lib = PodcastLibrary::from_opml_bytes(xml.as_bytes()).expect("parse folders");
    assert_eq!(lib.feeds.len(), 3);
    assert_eq!(lib.feeds[0].folders, vec!["Technology", "Rust & Systems"]);
    assert_eq!(lib.feeds[1].folders, vec!["Technology"]);
    assert!(lib.feeds[2].folders.is_empty());

    // Round-trip preserving folders.
    let nested_xml = lib.to_opml(&ExportOptions::standard()).unwrap();
    let reparsed = PodcastLibrary::from_opml_bytes(nested_xml.as_bytes()).unwrap();
    assert_eq!(reparsed.feeds, lib.feeds);

    // Flat export strips folder hierarchy.
    let flat_opts = ExportOptions {
        mode: ExportMode::Standard,
        pretty: false,
        preserve_folders: false,
        include_extensions: false,
    };
    let flat_xml = lib.to_opml(&flat_opts).unwrap();
    let flat_lib = PodcastLibrary::from_opml_bytes(flat_xml.as_bytes()).unwrap();
    assert!(flat_lib.feeds.iter().all(|f| f.folders.is_empty()));
}

#[test]
fn accepts_utf8_bom_harmless_doctype_case_insensitive_attrs_and_legacy_url() {
    let xml = "\u{FEFF}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE opml PUBLIC \"-//UserLand//DTD OPML 2.0//EN\" \"http://opml.org/spec2.opml\">\n\
<OPML VERSION=\"2.0\">\n\
  <HEAD><TITLE>中文订阅 &amp; Notes &#39;26</TITLE></HEAD>\n\
  <BODY>\n\
    <outline type=\"RSS\" title=\"Feed A\" xmlurl=\"https://a.example.com/feed.xml\" customFlag=\"yes\">\n\
      <outline type=\"podcast-episode\" title=\"Ep 1\" ENCLOSUREURL=\"https://a.example.com/1.mp3\" PLAYED=\"true\" progress=\"91.8\"/>\n\
    </outline>\n\
    <outline type=\"rss\" text=\"Legacy Feed\" url=\"https://legacy.example.com/rss\"/>\n\
    <outline type=\"link\" text=\"Catalog Only\" htmlUrl=\"https://podcasts.example.com/show/1\" vendorSource=\"directory\"/>\n\
    <outline type=\"rss\" text=\"Bad Scheme\" xmlUrl=\"javascript:alert(1)\"/>\n\
  </BODY>\n\
</OPML>";

    let lib = PodcastLibrary::from_opml_bytes(xml.as_bytes()).expect("parse messy OPML");
    assert_eq!(lib.title.as_deref(), Some("中文订阅 & Notes '26"));
    assert_eq!(lib.feeds.len(), 3);

    assert_eq!(lib.feeds[0].title, "Feed A");
    assert!(lib.feeds[0].episodes[0].played);
    assert_eq!(lib.feeds[0].episodes[0].progress_secs, Some(91));
    assert_eq!(
        lib.feeds[0]
            .extensions
            .get("customFlag")
            .map(String::as_str),
        Some("yes")
    );

    assert_eq!(lib.feeds[1].xml_url, "https://legacy.example.com/rss");
    assert_eq!(lib.feeds[2].xml_url, "");
    assert_eq!(
        lib.feeds[2].html_url.as_deref(),
        Some("https://podcasts.example.com/show/1")
    );
    assert_eq!(
        lib.feeds[2]
            .extensions
            .get("vendorSource")
            .map(String::as_str),
        Some("directory")
    );

    // Disabling legacy `url` fallback excludes the legacy feed.
    let strict_opts = ParseOptions {
        allow_legacy_url_fallback: false,
        ..ParseOptions::default()
    };
    let strict_lib = PodcastLibrary::from_opml_with_options(xml.as_bytes(), &strict_opts).unwrap();
    assert_eq!(strict_lib.feeds.len(), 2);
}

#[test]
fn deduplicates_feeds_and_merges_episode_progress() {
    let xml = r#"<opml version="2.0"><body>
      <outline type="rss" text="Show One" xmlUrl="https://show.example.com/rss#top" speed="1.2">
        <outline type="podcast-episode" title="Ep 1" enclosureUrl="https://cdn.example.com/1.mp3" progress="120" played="0"/>
      </outline>
      <outline text="Favorites">
        <outline type="rss" text="Show One" xmlUrl="https://show.example.com/rss" htmlUrl="https://show.example.com">
          <outline type="podcast-episode" title="Ep 1" enclosureUrl="https://cdn.example.com/1.mp3" progress="480" played="1"/>
          <outline type="podcast-episode" title="Ep 2" enclosureUrl="https://cdn.example.com/2.mp3" progress="30"/>
        </outline>
      </outline>
    </body></opml>"#;

    let lib = PodcastLibrary::from_opml_bytes(xml.as_bytes()).unwrap();
    assert_eq!(lib.feeds.len(), 1);
    let feed = &lib.feeds[0];
    assert_eq!(feed.folders, vec!["Favorites"]);
    assert_eq!(feed.html_url.as_deref(), Some("https://show.example.com/"));
    assert_eq!(
        feed.extensions.get("speed").map(String::as_str),
        Some("1.2")
    );
    assert_eq!(feed.episodes.len(), 2);
    assert_eq!(feed.episodes[0].progress_secs, Some(480));
    assert!(feed.episodes[0].played);
    assert_eq!(feed.episodes[1].progress_secs, Some(30));
}

#[test]
fn enforces_security_guards_against_xxe_depth_size_and_outline_bombs() {
    // 1. Internal DTD subset / XXE entity declaration is always rejected.
    let xxe = r#"<?xml version="1.0"?>
<!DOCTYPE opml [<!ENTITY xxe SYSTEM "file:///etc/passwd">]>
<opml version="2.0"><body><outline text="&xxe;"/></body></opml>"#;
    assert!(matches!(
        OpmlDocument::from_str(xxe),
        Err(Error::UnsafeDoctype { .. })
    ));

    // 2. Non-OPML DOCTYPE is rejected.
    let html_dt = r#"<!DOCTYPE html><opml version="2.0"><body/></opml>"#;
    assert!(matches!(
        OpmlDocument::from_str(html_dt),
        Err(Error::UnsafeDoctype { .. })
    ));

    // 3. Harmless DOCTYPE rejected when explicitly disabled.
    let harmless_dt = r#"<!DOCTYPE opml><opml version="2.0"><body/></opml>"#;
    let no_dt = ParseOptions {
        allow_harmless_doctype: false,
        ..ParseOptions::default()
    };
    assert!(matches!(
        OpmlDocument::parse_with_options(harmless_dt.as_bytes(), &no_dt),
        Err(Error::UnsafeDoctype { .. })
    ));

    // 4. Size limit enforced.
    let tiny = ParseOptions {
        max_bytes: 16,
        ..ParseOptions::default()
    };
    assert!(matches!(
        OpmlDocument::parse_with_options(b"<opml version=\"2.0\"><body/></opml>", &tiny),
        Err(Error::InputTooLarge { limit: 16 })
    ));

    // 5. Nesting depth limit enforced.
    let mut deep = String::from("<opml version=\"2.0\"><body>");
    for _ in 0..10 {
        deep.push_str("<outline text=\"n\">");
    }
    for _ in 0..10 {
        deep.push_str("</outline>");
    }
    deep.push_str("</body></opml>");
    let shallow = ParseOptions {
        max_depth: 5,
        ..ParseOptions::default()
    };
    assert!(matches!(
        OpmlDocument::parse_with_options(deep.as_bytes(), &shallow),
        Err(Error::NestingTooDeep { limit: 5 })
    ));

    // 6. Outline count limit enforced.
    let few = ParseOptions {
        max_outlines: 1,
        ..ParseOptions::default()
    };
    let two = r#"<opml version="2.0"><body><outline text="1"/><outline text="2"/></body></opml>"#;
    assert!(matches!(
        OpmlDocument::parse_with_options(two.as_bytes(), &few),
        Err(Error::TooManyOutlines { limit: 1 })
    ));

    // 7. Missing `<opml>` root rejected.
    assert!(matches!(
        OpmlDocument::from_str("<rss><channel/></rss>"),
        Err(Error::MalformedDocument(_))
    ));
}

#[cfg(feature = "serde")]
#[test]
fn serde_json_roundtrip_works_for_library_and_document() {
    let mut feed = Feed {
        title: "JSON Test".into(),
        xml_url: "https://json.example.com/feed.xml".into(),
        folders: vec!["Science".into()],
        episodes: vec![EpisodeState {
            title: "Pilot".into(),
            enclosure_url: Some("https://json.example.com/pilot.mp3".into()),
            played: false,
            progress_secs: Some(77),
            ..EpisodeState::default()
        }],
        ..Feed::default()
    };
    feed.extensions.insert("customSpeed".into(), "1.25".into());

    let lib = PodcastLibrary {
        title: Some("Portable".into()),
        feeds: vec![feed],
        playlists: Vec::new(),
    };

    let json = serde_json::to_string_pretty(&lib).expect("serialize library");
    let decoded: PodcastLibrary = serde_json::from_str(&json).expect("deserialize library");
    assert_eq!(decoded, lib);

    let doc = OpmlDocument::from_library(&lib, &ExportOptions::extended());
    let doc_json = serde_json::to_string(&doc).expect("serialize document");
    let doc_decoded: OpmlDocument = serde_json::from_str(&doc_json).expect("deserialize document");
    assert_eq!(doc_decoded, doc);
}
