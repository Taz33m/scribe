//! Read Markdown events once per source. Keep just paths, anchors and outbound
//! destinations. Relative URLs are resolved later, including forward references.
use crate::lexer::{markdown_body, Cursor};
use crate::semantic::Slugs;
use pulldown_cmark::{Event, LinkType, Options, Parser, Tag, TagEnd};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Document {
    pub generated: bool,
    pub headings: Vec<(usize, String)>,
    pub anchors: BTreeMap<String, usize>,
    pub links: Vec<(usize, usize, String)>,
}

impl Document {
    fn html_ids(&mut self, html: &str, line: usize) {
        for token in html5gum::Tokenizer::new(html).flatten() {
            let html5gum::Token::StartTag(tag) = token else {
                continue;
            };
            for (key, value) in tag.attributes {
                if key.0 == b"id" || (key.0 == b"name" && tag.name.0 == b"a") {
                    if let Ok(id) = String::from_utf8(value.value.0) {
                        self.anchors.entry(id).or_insert(line);
                    }
                }
            }
        }
    }

    pub fn parse(text: &str) -> Self {
        let mut doc = Self::default();
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let markdown = markdown_body(&text);
        let mut cursor = Cursor::new(&text);
        let mut slugs = Slugs::default();
        let mut spaced = Slugs::default();
        let mut heading = None;
        let mut literal = false;
        let options = Options::ENABLE_TABLES
            | Options::ENABLE_HEADING_ATTRIBUTES
            | Options::ENABLE_STRIKETHROUGH
            | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
            | Options::ENABLE_FOOTNOTES
            | Options::ENABLE_TASKLISTS;
        for (event, span) in Parser::new_ext(&markdown, options).into_offset_iter() {
            match event {
                Event::Start(Tag::Heading { id, .. }) => {
                    heading = Some((cursor.at(span.start).line, id, String::new()));
                }
                Event::Start(Tag::CodeBlock(_)) => literal = true,
                Event::End(TagEnd::CodeBlock) => literal = false,
                Event::Text(ref s) | Event::Code(ref s) => {
                    if !literal && matches!(event, Event::Text(_)) {
                        let line = cursor.at(span.start).line;
                        // A '<' in a snippet directive can split the text event.
                        let raw = &markdown[span.start..];
                        if raw.starts_with("--8<-- ") || raw.starts_with("::: ") {
                            doc.generated = true;
                        }
                        // Python-Markdown attr_list, e.g. **locale**{ #lang }.
                        if let Some((_, part)) = s.split_once("{ #") {
                            if let Some((id, _)) = part.split_once(" }") {
                                if !id.is_empty()
                                    && id.chars().all(|c| {
                                        c.is_alphanumeric() || matches!(c, '-' | '_' | ':')
                                    })
                                {
                                    doc.anchors.entry(id.into()).or_insert(line);
                                }
                            }
                        }
                    }
                    if let Some((_, _, title)) = &mut heading {
                        title.push_str(s);
                    }
                }
                Event::SoftBreak | Event::HardBreak => {
                    if let Some((_, _, title)) = &mut heading {
                        title.push(' ');
                    }
                }
                Event::End(TagEnd::Heading(_)) => {
                    if let Some((line, id, title)) = heading.take() {
                        let slug = match id {
                            Some(id) => slugs.reserve(id.into_string()),
                            None => {
                                // mdBook and GitHub can preserve adjacent spaces
                                // when punctuation between them is removed.
                                let variant = title
                                    .to_lowercase()
                                    .chars()
                                    .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
                                    .collect::<String>()
                                    .replace(' ', "-");
                                if !variant.is_empty() {
                                    let alias = spaced.reserve(variant);
                                    doc.anchors.entry(alias).or_insert(line);
                                }
                                slugs.heading(&title)
                            }
                        };
                        doc.headings.push((line, slug.clone()));
                        doc.anchors.entry(slug).or_insert(line);
                    }
                }
                Event::Html(html) | Event::InlineHtml(html) => {
                    doc.html_ids(&html, cursor.at(span.start).line);
                }
                Event::Start(
                    Tag::Link {
                        link_type,
                        dest_url,
                        ..
                    }
                    | Tag::Image {
                        link_type,
                        dest_url,
                        ..
                    },
                ) => {
                    let location = cursor.at(span.start);
                    let url = if link_type == LinkType::Email {
                        format!("mailto:{dest_url}")
                    } else {
                        dest_url.into_string()
                    };
                    doc.links.push((location.line, location.column, url));
                }
                _ => {}
            }
        }
        doc
    }
}
