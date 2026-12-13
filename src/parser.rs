//! Safe, bounded streaming OPML 2.0 parser preserving standard and vendor attributes.

use crate::{Error, Head, OpmlDocument, Outline, ParseOptions, Result};
use quick_xml::{
    Reader, XmlVersion,
    events::{BytesStart, Event},
};

/// Parse an OPML document from raw UTF-8 bytes with custom [`ParseOptions`].
pub fn parse_bytes(raw: &[u8], options: &ParseOptions) -> Result<OpmlDocument> {
    if raw.len() > options.max_bytes {
        return Err(Error::InputTooLarge {
            limit: options.max_bytes,
        });
    }
    let text = std::str::from_utf8(raw)?;
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    parse_str(text, options)
}

/// Parse an OPML document from a string slice with custom [`ParseOptions`].
pub fn parse_str(input: &str, options: &ParseOptions) -> Result<OpmlDocument> {
    if input.len() > options.max_bytes {
        return Err(Error::InputTooLarge {
            limit: options.max_bytes,
        });
    }
    let input = input.strip_prefix('\u{FEFF}').unwrap_or(input);
    let mut reader = Reader::from_str(input);
    reader.config_mut().trim_text(false);

    let mut doc = OpmlDocument::default();
    let mut saw_opml = false;
    let mut depth: usize = 0;
    let mut in_head = false;
    let mut in_body = false;
    let mut head_field: Option<(String, String)> = None;
    let mut outline_stack: Vec<Outline> = Vec::new();
    let mut outline_count: usize = 0;

    loop {
        match reader.read_event()? {
            Event::Eof => break,
            Event::DocType(dt) => {
                validate_doctype(&dt.decode()?, options)?;
            }
            Event::Start(ref e) => {
                depth = depth
                    .checked_add(1)
                    .filter(|&d| d <= options.max_depth)
                    .ok_or(Error::NestingTooDeep {
                        limit: options.max_depth,
                    })?;

                let local = local_name_string(e, &reader)?;
                if depth == 1 && local.eq_ignore_ascii_case("opml") {
                    saw_opml = true;
                    parse_opml_root(e, &reader, &mut doc)?;
                } else if saw_opml && depth == 2 && local.eq_ignore_ascii_case("head") {
                    in_head = true;
                } else if saw_opml && depth == 2 && local.eq_ignore_ascii_case("body") {
                    in_body = true;
                } else if in_head && depth == 3 {
                    head_field = Some((local, String::new()));
                } else if in_body && local.eq_ignore_ascii_case("outline") {
                    outline_count = outline_count
                        .checked_add(1)
                        .filter(|&c| c <= options.max_outlines)
                        .ok_or(Error::TooManyOutlines {
                            limit: options.max_outlines,
                        })?;
                    let node = parse_outline(e, &reader)?;
                    outline_stack.push(node);
                }
            }
            Event::Empty(ref e) => {
                if depth + 1 > options.max_depth {
                    return Err(Error::NestingTooDeep {
                        limit: options.max_depth,
                    });
                }
                let local = local_name_string(e, &reader)?;
                if depth == 0 && local.eq_ignore_ascii_case("opml") {
                    saw_opml = true;
                    parse_opml_root(e, &reader, &mut doc)?;
                } else if in_body && local.eq_ignore_ascii_case("outline") {
                    outline_count = outline_count
                        .checked_add(1)
                        .filter(|&c| c <= options.max_outlines)
                        .ok_or(Error::TooManyOutlines {
                            limit: options.max_outlines,
                        })?;
                    let node = parse_outline(e, &reader)?;
                    if let Some(parent) = outline_stack.last_mut() {
                        parent.children.push(node);
                    } else {
                        doc.outlines.push(node);
                    }
                }
            }
            Event::End(ref e) => {
                let name_bytes = e.name();
                let local = reader.decoder().decode(name_bytes.as_ref())?;
                if in_head && depth == 3 {
                    if let Some((field, value)) = head_field.take() {
                        apply_head_field(&mut doc.head, &field, value.trim());
                    }
                } else if in_head && depth == 2 && local.eq_ignore_ascii_case("head") {
                    in_head = false;
                } else if in_body && depth == 2 && local.eq_ignore_ascii_case("body") {
                    in_body = false;
                } else if in_body
                    && local.eq_ignore_ascii_case("outline")
                    && let Some(finished) = outline_stack.pop()
                {
                    if let Some(parent) = outline_stack.last_mut() {
                        parent.children.push(finished);
                    } else {
                        doc.outlines.push(finished);
                    }
                }
                depth = depth.saturating_sub(1);
            }
            Event::Text(t) => {
                if let Some((_, buf)) = head_field.as_mut() {
                    buf.push_str(&t.decode()?);
                }
            }
            Event::CData(c) => {
                if let Some((_, buf)) = head_field.as_mut() {
                    buf.push_str(&c.decode()?);
                }
            }
            Event::GeneralRef(r) => {
                if let Some((_, buf)) = head_field.as_mut() {
                    if let Some(ch) = r.resolve_char_ref()? {
                        buf.push(ch);
                    } else {
                        let entity = r.decode()?;
                        if let Some(resolved) = quick_xml::escape::resolve_xml_entity(&entity) {
                            buf.push_str(resolved);
                        } else {
                            buf.push('&');
                            buf.push_str(&entity);
                            buf.push(';');
                        }
                    }
                }
            }
            Event::Decl(_) | Event::Comment(_) | Event::PI(_) => {}
        }
    }

    if !saw_opml {
        return Err(Error::MalformedDocument("missing <opml> root element"));
    }
    if depth != 0 || !outline_stack.is_empty() {
        return Err(Error::MalformedDocument("unclosed XML element before EOF"));
    }

    Ok(doc)
}

fn validate_doctype(raw: &str, options: &ParseOptions) -> Result<()> {
    if !options.allow_harmless_doctype {
        return Err(Error::UnsafeDoctype {
            reason: "DOCTYPE declarations are disabled by ParseOptions",
        });
    }
    let trimmed = raw.trim();
    if trimmed.contains('[') || trimmed.contains(']') {
        return Err(Error::UnsafeDoctype {
            reason: "internal DTD subsets are forbidden",
        });
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("<!entity") || lower.contains("<!element") {
        return Err(Error::UnsafeDoctype {
            reason: "DTD entity/element declarations are forbidden",
        });
    }
    let root_token = lower.split_whitespace().next().unwrap_or("");
    if root_token != "opml" {
        return Err(Error::UnsafeDoctype {
            reason: "DOCTYPE root must be `opml`",
        });
    }
    Ok(())
}

fn local_name_string(e: &BytesStart<'_>, reader: &Reader<&[u8]>) -> Result<String> {
    let raw = e.name();
    Ok(reader.decoder().decode(raw.as_ref())?.into_owned())
}

fn parse_opml_root(
    e: &BytesStart<'_>,
    reader: &Reader<&[u8]>,
    doc: &mut OpmlDocument,
) -> Result<()> {
    for attr in e.attributes() {
        let attr = attr?;
        let key = reader.decoder().decode(attr.key.as_ref())?.into_owned();
        let value = attr
            .decoded_and_normalized_value(XmlVersion::Explicit1_0, reader.decoder())?
            .into_owned();
        if key.eq_ignore_ascii_case("version") {
            if !value.is_empty() {
                doc.version = value;
            }
        } else {
            doc.root_attributes.insert(key, value);
        }
    }
    Ok(())
}

fn parse_outline(e: &BytesStart<'_>, reader: &Reader<&[u8]>) -> Result<Outline> {
    let mut node = Outline::default();
    for attr in e.attributes() {
        let attr = attr?;
        let key = reader.decoder().decode(attr.key.as_ref())?.into_owned();
        let value = attr
            .decoded_and_normalized_value(XmlVersion::Explicit1_0, reader.decoder())?
            .into_owned();
        match key.as_str() {
            k if k.eq_ignore_ascii_case("text") => node.text = value,
            k if k.eq_ignore_ascii_case("type") => node.outline_type = non_empty(value),
            k if k.eq_ignore_ascii_case("title") => node.title = non_empty(value),
            k if k.eq_ignore_ascii_case("xmlUrl") => node.xml_url = non_empty(value),
            k if k.eq_ignore_ascii_case("htmlUrl") => node.html_url = non_empty(value),
            k if k.eq_ignore_ascii_case("url") => node.url = non_empty(value),
            k if k.eq_ignore_ascii_case("description") => node.description = non_empty(value),
            k if k.eq_ignore_ascii_case("language") => node.language = non_empty(value),
            k if k.eq_ignore_ascii_case("category") => node.category = non_empty(value),
            k if k.eq_ignore_ascii_case("version") => node.version = non_empty(value),
            k if k.eq_ignore_ascii_case("created") => node.created = non_empty(value),
            _ => {
                node.extensions.insert(key, value);
            }
        }
    }
    if node.text.is_empty()
        && let Some(title) = &node.title
    {
        node.text = title.clone();
    }
    Ok(node)
}

fn apply_head_field(head: &mut Head, field: &str, value: &str) {
    if value.is_empty() {
        return;
    }
    let owned = value.to_owned();
    match field {
        f if f.eq_ignore_ascii_case("title") => head.title = Some(owned),
        f if f.eq_ignore_ascii_case("dateCreated") => head.date_created = Some(owned),
        f if f.eq_ignore_ascii_case("dateModified") => head.date_modified = Some(owned),
        f if f.eq_ignore_ascii_case("ownerName") => head.owner_name = Some(owned),
        f if f.eq_ignore_ascii_case("ownerEmail") => head.owner_email = Some(owned),
        f if f.eq_ignore_ascii_case("ownerId") => head.owner_id = Some(owned),
        f if f.eq_ignore_ascii_case("docs") => head.docs = Some(owned),
        _ => {
            head.extensions.insert(field.to_owned(), owned);
        }
    }
}

fn non_empty(s: String) -> Option<String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else if trimmed.len() == s.len() {
        Some(s)
    } else {
        Some(trimmed.to_owned())
    }
}
