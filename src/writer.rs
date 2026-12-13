//! Deterministic OPML 2.0 XML writer preserving standard and custom extension attributes.

use crate::{Head, OpmlDocument, Outline, Result};
use quick_xml::{
    Writer,
    events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event},
};
use std::io::Cursor;

/// Serialize an [`OpmlDocument`] to a UTF-8 XML string.
pub fn write_document(doc: &OpmlDocument, pretty: bool) -> Result<String> {
    let mut buf = Cursor::new(Vec::with_capacity(4096));
    let mut writer = if pretty {
        Writer::new_with_indent(&mut buf, b' ', 2)
    } else {
        Writer::new(&mut buf)
    };

    writer.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))?;
    if pretty {
        // Put `<opml>` on its own line after the XML declaration.
        writer.get_mut().get_mut().push(b'\n');
    }

    let mut root = BytesStart::new("opml");
    let version = if doc.version.is_empty() {
        "2.0"
    } else {
        doc.version.as_str()
    };
    root.push_attribute(("version", version));
    for (k, v) in &doc.root_attributes {
        root.push_attribute((k.as_str(), v.as_str()));
    }
    writer.write_event(Event::Start(root))?;

    write_head(&mut writer, &doc.head)?;

    writer.write_event(Event::Start(BytesStart::new("body")))?;
    for outline in &doc.outlines {
        write_outline(&mut writer, outline)?;
    }
    writer.write_event(Event::End(BytesEnd::new("body")))?;

    writer.write_event(Event::End(BytesEnd::new("opml")))?;
    if pretty {
        writer.get_mut().get_mut().push(b'\n');
    }

    let bytes = buf.into_inner();
    Ok(String::from_utf8(bytes).map_err(|e| e.utf8_error())?)
}

fn write_head(writer: &mut Writer<&mut Cursor<Vec<u8>>>, head: &Head) -> Result<()> {
    let has_content = head.title.is_some()
        || head.date_created.is_some()
        || head.date_modified.is_some()
        || head.owner_name.is_some()
        || head.owner_email.is_some()
        || head.owner_id.is_some()
        || head.docs.is_some()
        || !head.extensions.is_empty();

    if !has_content {
        writer.write_event(Event::Empty(BytesStart::new("head")))?;
        return Ok(());
    }

    writer.write_event(Event::Start(BytesStart::new("head")))?;
    for (tag, val) in [
        ("title", head.title.as_deref()),
        ("dateCreated", head.date_created.as_deref()),
        ("dateModified", head.date_modified.as_deref()),
        ("ownerName", head.owner_name.as_deref()),
        ("ownerEmail", head.owner_email.as_deref()),
        ("ownerId", head.owner_id.as_deref()),
        ("docs", head.docs.as_deref()),
    ] {
        if let Some(text) = val {
            write_text_element(writer, tag, text)?;
        }
    }
    for (tag, text) in &head.extensions {
        if is_valid_xml_name(tag) {
            write_text_element(writer, tag, text)?;
        }
    }
    writer.write_event(Event::End(BytesEnd::new("head")))?;
    Ok(())
}

fn write_text_element(
    writer: &mut Writer<&mut Cursor<Vec<u8>>>,
    tag: &str,
    text: &str,
) -> Result<()> {
    writer.write_event(Event::Start(BytesStart::new(tag)))?;
    writer.write_event(Event::Text(BytesText::new(text)))?;
    writer.write_event(Event::End(BytesEnd::new(tag)))?;
    Ok(())
}

fn write_outline(writer: &mut Writer<&mut Cursor<Vec<u8>>>, outline: &Outline) -> Result<()> {
    let mut elem = BytesStart::new("outline");
    if let Some(t) = &outline.outline_type {
        elem.push_attribute(("type", t.as_str()));
    }
    elem.push_attribute(("text", outline.text.as_str()));
    if let Some(v) = &outline.title {
        elem.push_attribute(("title", v.as_str()));
    }
    if let Some(v) = &outline.xml_url {
        elem.push_attribute(("xmlUrl", v.as_str()));
    }
    if let Some(v) = &outline.html_url {
        elem.push_attribute(("htmlUrl", v.as_str()));
    }
    if let Some(v) = &outline.url {
        elem.push_attribute(("url", v.as_str()));
    }
    if let Some(v) = &outline.description {
        elem.push_attribute(("description", v.as_str()));
    }
    if let Some(v) = &outline.language {
        elem.push_attribute(("language", v.as_str()));
    }
    if let Some(v) = &outline.category {
        elem.push_attribute(("category", v.as_str()));
    }
    if let Some(v) = &outline.version {
        elem.push_attribute(("version", v.as_str()));
    }
    if let Some(v) = &outline.created {
        elem.push_attribute(("created", v.as_str()));
    }
    for (k, v) in &outline.extensions {
        if is_valid_xml_name(k) {
            elem.push_attribute((k.as_str(), v.as_str()));
        }
    }

    if outline.children.is_empty() {
        writer.write_event(Event::Empty(elem))?;
    } else {
        writer.write_event(Event::Start(elem))?;
        for child in &outline.children {
            write_outline(writer, child)?;
        }
        writer.write_event(Event::End(BytesEnd::new("outline")))?;
    }
    Ok(())
}

fn is_valid_xml_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let first_ok = first.is_ascii_alphabetic() || first == '_' || first == ':';
    first_ok && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
}
