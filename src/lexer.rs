//! Translate CommonMark events and Scribe's line-delimited blocks into tokens.

use pulldown_cmark::{CodeBlockKind, Event, LinkType, Parser as Markdown, Tag, TagEnd};
use std::{borrow::Cow, collections::HashMap, marker::PhantomData};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum LexerError {
    #[error("Unexpected character at line {line}, column {column}: {char}")]
    UnexpectedCharacter {
        line: usize,
        column: usize,
        char: char,
    },

    #[error("Unterminated code block starting at line {line}")]
    UnterminatedCodeBlock { line: usize },

    #[error("Unterminated link starting at line {line}, column {column}")]
    UnterminatedLink { line: usize, column: usize },
}

/// Represents a location in the source text
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Location {
    pub line: usize,
    pub column: usize,
}

impl Location {
    pub fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

/// Token kinds recognized by the lexer
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Structural elements
    Heading {
        level: usize,
    },
    Paragraph,
    QuoteBlock,
    Rule,
    HardBreak,
    /// End of a container such as a list, item, or emphasis span.
    End,
    /// A recoverable error. The message is in token.text.
    SyntaxError,
    CodeBlock {
        language: Option<String>,
    },
    CodeInline,

    // Lists
    UnorderedList,
    OrderedList,
    ListItem,

    // Inline formatting
    Emphasis,
    Strong,
    Strikethrough,

    // Links and references
    Link {
        url: String,
        title: Option<String>,
    },
    Image {
        url: String,
        alt: String,
        title: Option<String>,
    },

    // Custom semantic blocks
    CustomBlock {
        kind: String,
    },

    // Text and whitespace
    Text,
    Whitespace,
    Newline,

    // Special tokens
    EOF,
}

/// A token with its kind, text content, and location
#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub text: String,
    pub location: Location,
}

impl Token {
    pub fn new(kind: TokenKind, text: &str, location: Location) -> Self {
        Self {
            kind,
            text: text.to_string(),
            location,
        }
    }
}

/// The output owns its text, so a lexer can be reused across documents.
#[derive(Default)]
pub struct Lexer<'a>(PhantomData<&'a str>);

impl Lexer<'_> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tokenize(&mut self, input: &str) -> Result<Vec<Token>, LexerError> {
        let input = if input.contains('\r') {
            Cow::Owned(input.replace("\r\n", "\n").replace('\r', "\n"))
        } else {
            Cow::Borrowed(input)
        };
        let (markdown, mut custom) = mask_blocks(&input, false);
        let mut events = Markdown::new(&markdown).into_offset_iter();
        let mut tokens = Vec::new();
        let mut cursor = Cursor::new(&input);
        let mut depth = 0;
        while let Some((event, span)) = events.next() {
            let offset = if matches!(event, Event::End(_)) {
                span.end
            } else {
                span.start
            };
            let location = cursor.at(offset);
            let mut text = String::new();
            let kind = match event {
                Event::Start(Tag::Heading { level, .. }) => {
                    text = label(&mut events);
                    TokenKind::Heading {
                        level: level as usize,
                    }
                }
                Event::Start(Tag::Link {
                    link_type,
                    dest_url,
                    title,
                    ..
                }) => {
                    text = label(&mut events);
                    let url = if link_type == LinkType::Email {
                        format!("mailto:{dest_url}")
                    } else {
                        dest_url.into_string()
                    };
                    TokenKind::Link {
                        url,
                        title: (!title.is_empty()).then(|| title.into_string()),
                    }
                }
                Event::Start(Tag::Image {
                    dest_url, title, ..
                }) => {
                    text = label(&mut events);
                    TokenKind::Image {
                        url: dest_url.into_string(),
                        alt: text.clone(),
                        title: (!title.is_empty()).then(|| title.into_string()),
                    }
                }
                Event::Start(Tag::CodeBlock(block)) => {
                    // Exclude the opening line even if the body is empty.
                    let mut body_end = markdown[span.clone()]
                        .find('\n')
                        .map_or(span.end, |at| span.start + at + 1);
                    for (event, range) in events.by_ref() {
                        match event {
                            Event::Text(part) => {
                                text.push_str(&part);
                                body_end = range.end;
                            }
                            Event::End(TagEnd::CodeBlock) => break,
                            _ => {}
                        }
                    }
                    if text.ends_with('\n') {
                        text.pop();
                    }
                    let language = match block {
                        CodeBlockKind::Indented => None,
                        CodeBlockKind::Fenced(info) => {
                            // CommonMark implicitly closes at EOF. An explicit close
                            // has a fence after the last body token on a separate line.
                            if !markdown[body_end..span.end]
                                .trim_end()
                                .ends_with(['`', '~'])
                            {
                                tokens.push(Token::new(
                                    TokenKind::SyntaxError,
                                    "Unterminated code block",
                                    location,
                                ));
                            }
                            info.split_whitespace().next().map(str::to_owned)
                        }
                    };
                    TokenKind::CodeBlock { language }
                }
                // At document level the first inline token starts the paragraph.
                // Inside a container, explicit paragraph boundaries distinguish
                // loose list items from tight ones.
                Event::Start(Tag::Paragraph) if depth == 0 => continue,
                Event::End(TagEnd::Paragraph) if depth == 0 => TokenKind::Newline,
                Event::Start(tag) => {
                    depth += 1;
                    match tag {
                        Tag::Paragraph | Tag::HtmlBlock => TokenKind::Paragraph,
                        Tag::BlockQuote(_) => TokenKind::QuoteBlock,
                        Tag::List(Some(start)) => {
                            text = start.to_string();
                            TokenKind::OrderedList
                        }
                        Tag::List(None) => TokenKind::UnorderedList,
                        Tag::Item => TokenKind::ListItem,
                        Tag::Emphasis => TokenKind::Emphasis,
                        Tag::Strong => TokenKind::Strong,
                        _ => unreachable!("extension tags are disabled"),
                    }
                }
                Event::End(_) => {
                    depth -= 1;
                    TokenKind::End
                }
                Event::Text(part) | Event::Html(part) | Event::InlineHtml(part) => {
                    text = part.into_string();
                    TokenKind::Text
                }
                Event::Code(code) => {
                    text = code.into_string();
                    TokenKind::CodeInline
                }
                Event::SoftBreak | Event::HardBreak => {
                    text.push('\n');
                    if event == Event::SoftBreak {
                        TokenKind::Text
                    } else {
                        TokenKind::HardBreak
                    }
                }
                Event::Rule => match custom.remove(&span.start) {
                    Some(block) => {
                        if !block.closed {
                            tokens.push(Token::new(
                                TokenKind::SyntaxError,
                                "Unterminated custom block",
                                location,
                            ));
                        }
                        text = block.body.to_owned();
                        TokenKind::CustomBlock {
                            kind: block.kind.to_owned(),
                        }
                    }
                    None => TokenKind::Rule,
                },
                _ => unreachable!("extension events are disabled"),
            };
            tokens.push(Token {
                kind,
                text,
                location,
            });
        }
        tokens.push(Token::new(TokenKind::EOF, "", cursor.at(input.len())));
        Ok(tokens)
    }
}

/// Plain text labels keep heading titles, link labels and alt text independent
/// of Markdown delimiters, including nested emphasis and inline code.
fn label<'a>(events: &mut pulldown_cmark::OffsetIter<'a>) -> String {
    let mut result = String::new();
    let mut depth = 0;
    for (event, _) in events {
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) if depth == 0 => break,
            Event::End(_) => depth -= 1,
            Event::Text(text) | Event::Code(text) | Event::InlineHtml(text) => {
                result.push_str(&text)
            }
            Event::SoftBreak | Event::HardBreak => result.push(' '),
            _ => {}
        }
    }
    result
}

/// Track one-based character columns while consuming byte spans in order.
pub(crate) struct Cursor<'a> {
    input: &'a str,
    offset: usize,
    location: Location,
}

impl<'a> Cursor<'a> {
    pub(crate) fn new(input: &'a str) -> Self {
        Self {
            input,
            offset: 0,
            location: Location::new(1, 1),
        }
    }

    pub(crate) fn at(&mut self, offset: usize) -> Location {
        if offset < self.offset {
            *self = Self::new(self.input);
        }
        for ch in self.input[self.offset..offset].chars() {
            if ch == '\n' {
                self.location.line += 1;
                self.location.column = 1;
            } else {
                self.location.column += 1;
            }
        }
        self.offset = offset;
        self.location
    }
}

struct Block<'a> {
    kind: &'a str,
    body: &'a str,
    closed: bool,
}

pub(crate) fn markdown_body(input: &str) -> Cow<'_, str> {
    mask_blocks(input, true).0
}

/// Substitute a thematic break for each custom block. Keeping every byte
/// offset and line break intact lets CommonMark resolve references across
/// blocks and keeps diagnostics anchored to the original source.
fn mask_blocks(input: &str, links: bool) -> (Cow<'_, str>, HashMap<usize, Block<'_>>) {
    let mut blocks = HashMap::new();
    if !input.contains("!!!") {
        return (Cow::Borrowed(input), blocks);
    }
    let mut literals = Markdown::new(input)
        .into_offset_iter()
        .filter_map(|(event, span)| {
            matches!(
                event,
                Event::Start(Tag::CodeBlock(_) | Tag::HtmlBlock) | Event::Code(_)
            )
            .then_some(span)
        })
        .peekable();
    let mut lines = input.split_inclusive('\n').scan(0, |pos, line| {
        let start = *pos;
        *pos += line.len();
        Some((start, line))
    });
    let mut masked = String::with_capacity(input.len());
    let mut copied = 0;
    let last_close = if links {
        let mut end = input.len();
        input.split_inclusive('\n').rev().find_map(|line| {
            end -= line.len();
            (line.trim() == "!!!").then_some(end)
        })
    } else {
        None
    };
    while let Some((start, line)) = lines.next() {
        let trimmed = line.trim_start_matches(' ');
        let indent = line.len() - trimmed.len();
        let Some(suffix) = trimmed.strip_prefix("!!!") else {
            continue;
        };
        let kind = suffix.trim();
        if indent > 3
            || !suffix.starts_with([' ', '\t'])
            || kind.is_empty()
            || !kind
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
        {
            continue;
        }
        let marker = start + indent;
        while literals.peek().is_some_and(|span| span.end <= marker) {
            literals.next();
        }
        if literals.peek().is_some_and(|span| span.contains(&marker)) {
            continue;
        }
        // An indented MkDocs admonition ends at the next dedent, without
        // Scribe's closing delimiter. It must not hide the rest of the file.
        // Keep explicitly closed custom records and all reserved record kinds.
        if !matches!(kind, "todo" | "decision" | "constraint" | "assumption") {
            // A bare admonition with no closing delimiter is ordinary
            // Markdown in folder reviews, even if the body is misindented.
            if links && last_close.is_none_or(|end| end < marker) {
                continue;
            }
            let rest = &input[start + line.len()..];
            let mut body = rest.lines().filter(|s| !s.trim().is_empty()).peekable();
            let indented = |s: &&str| s.starts_with("    ") || s.starts_with('\t');
            if body.peek().is_some_and(indented)
                && body
                    .find(|s| !indented(s))
                    .is_none_or(|s| s.trim() != "!!!")
            {
                continue;
            }
        }
        let close = lines.find(|(_, line)| line.trim() == "!!!");
        let (body_end, end) = close.map_or((input.len(), input.len()), |(offset, line)| {
            (offset, offset + line.len())
        });
        let body = &input[start + line.len()..body_end];
        blocks.insert(
            marker,
            Block {
                kind,
                body: body.strip_suffix('\n').unwrap_or(body),
                closed: close.is_some(),
            },
        );
        masked.push_str(&input[copied..marker]);
        masked.push_str("***");
        masked.extend(
            input[marker + 3..end]
                .bytes()
                .map(|b| if b == b'\n' { '\n' } else { ' ' }),
        );
        copied = end;
    }
    masked.push_str(&input[copied..]);
    (Cow::Owned(masked), blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_heading_tokenization() {
        let mut lexer = Lexer::new();
        let tokens = lexer.tokenize("# Hello World").unwrap();

        assert_eq!(tokens.len(), 2); // Heading + EOF
        assert_eq!(tokens[0].kind, TokenKind::Heading { level: 1 });
        assert_eq!(tokens[0].text, "Hello World");
        assert_eq!(tokens[0].location.line, 1);
        assert_eq!(tokens[0].location.column, 1);
    }

    #[test]
    fn test_code_block_tokenization() {
        let mut lexer = Lexer::new();
        let tokens = lexer
            .tokenize("```rust\nprintln!(\"Hello\");\n```")
            .unwrap();

        assert_eq!(
            tokens[0].kind,
            TokenKind::CodeBlock {
                language: Some("rust".to_string())
            }
        );
        assert_eq!(tokens[0].text, "println!(\"Hello\");");
    }

    #[test]
    fn test_link_tokenization() {
        let mut lexer = Lexer::new();
        let tokens = lexer.tokenize("[Google](https://google.com)").unwrap();

        assert_eq!(
            tokens[0].kind,
            TokenKind::Link {
                url: "https://google.com".to_string(),
                title: None
            }
        );
        assert_eq!(tokens[0].text, "Google");
    }

    #[test]
    fn test_custom_block_tokenization() {
        let mut lexer = Lexer::new();
        let tokens = lexer
            .tokenize("!!! decision\nThis is a decision.\n!!!")
            .unwrap();

        assert_eq!(
            tokens[0].kind,
            TokenKind::CustomBlock {
                kind: "decision".to_string()
            }
        );
        assert_eq!(tokens[0].text, "This is a decision.");
    }
}
