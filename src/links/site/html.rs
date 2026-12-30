//! Read tokens only. Never execute scripts or fetch linked resources.
use html5gum::{DefaultEmitter, StartTag, Token, Tokenizer};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Page {
    pub anchors: BTreeSet<String>,
    spellings: BTreeMap<String, Option<String>>,
    pub destinations: BTreeSet<String>,
    pub references: Vec<(usize, String)>,
    pub redirect: Option<String>,
    pub base: Option<String>,
}

fn spelling(id: &str) -> Option<String> {
    if !id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return None;
    }
    let key = id.replace(['-', '_'], "").to_ascii_lowercase();
    (!key.is_empty()).then_some(key)
}

impl Page {
    pub(super) fn similar_id(&self, id: &str) -> Option<&str> {
        self.spellings.get(&spelling(id)?)?.as_deref()
    }
}

fn attr<'a>(tag: &'a StartTag<usize>, name: &[u8]) -> Option<&'a str> {
    let (_, v) = tag.attributes.iter().find(|(k, _)| k.0 == name)?;
    std::str::from_utf8(&v.value.0).ok()
}

fn refresh(tag: &StartTag<usize>) -> Option<String> {
    if !attr(tag, b"http-equiv")?.eq_ignore_ascii_case("refresh") {
        return None;
    }
    let (delay, rest) = attr(tag, b"content")?.split_once(';')?;
    let (label, dest) = rest.split_once('=')?;
    if delay.trim() != "0" || !label.trim().eq_ignore_ascii_case("url") {
        return None;
    }
    Some(dest.trim().trim_matches(['\'', '"']).into())
}

pub(super) fn parse(html: &str) -> Page {
    let mut page = Page::default();
    let mut emitter = DefaultEmitter::<usize>::new_with_span();
    emitter.naively_switch_states(true);
    let mut pos = 0;
    let mut line = 1;
    let mut depth = 0usize;
    for token in Tokenizer::new_with_emitter(html, emitter).flatten() {
        let tag = match token {
            Token::StartTag(tag) if tag.name.0 == b"template" => {
                depth += 1;
                continue;
            }
            Token::EndTag(tag) if tag.name.0 == b"template" => {
                depth = depth.saturating_sub(1);
                continue;
            }
            Token::StartTag(tag) if depth == 0 => tag,
            _ => continue,
        };
        if let Some(id) = attr(&tag, b"id") {
            page.anchors.insert(id.into());
        }
        if tag.name.0 == b"a" {
            if let Some(id) = attr(&tag, b"name") {
                page.anchors.insert(id.into());
            }
        }
        let value = match tag.name.0.as_slice() {
            b"a" | b"area" => attr(&tag, b"href"),
            b"img" => attr(&tag, b"src"),
            b"base" if page.base.is_none() => {
                page.base = attr(&tag, b"href").map(String::from);
                None
            }
            b"meta" if page.redirect.is_none() => {
                page.redirect = refresh(&tag);
                page.redirect.as_deref()
            }
            _ => None,
        };
        if let Some(raw) = value {
            let start = tag.span.start.clamp(pos, html.len());
            line += html.as_bytes()[pos..start]
                .iter()
                .filter(|&&b| b == b'\n')
                .count();
            pos = start;
            page.destinations.insert(raw.trim().into());
            page.references.push((line, raw.trim().into()));
        }
    }
    // A second id with the same spelling makes the suggestion ambiguous.
    for id in &page.anchors {
        if let Some(key) = spelling(id) {
            page.spellings
                .entry(key)
                .and_modify(|v| *v = None)
                .or_insert_with(|| Some(id.clone()));
        }
    }
    page
}
