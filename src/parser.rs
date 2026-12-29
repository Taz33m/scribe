//! Construct a document tree from the lexer’s balanced Markdown tokens.

use crate::ast::{Location as AstLocation, NodeId, NodeType, AST};
use crate::lexer::{Token, TokenKind};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ParserError {
    #[error("Unexpected token: {expected:?}, found: {found:?} at line {line}, column {column}")]
    UnexpectedToken {
        expected: Vec<TokenKind>,
        found: TokenKind,
        line: usize,
        column: usize,
    },

    #[error("Unclosed block starting at line {line}, column {column}")]
    UnclosedBlock { line: usize, column: usize },

    #[error("Invalid heading level: {level} at line {line}")]
    InvalidHeadingLevel { level: usize, line: usize },

    #[error("Markdown nesting exceeds {limit} levels at line {line}")]
    NestingLimit { limit: usize, line: usize },

    #[error("Malformed link at line {line}, column {column}")]
    MalformedLink { line: usize, column: usize },
}

/// Builds a tree in source order, attaching each node exactly once.
#[derive(Default)]
pub struct Parser;

impl Parser {
    pub fn new() -> Self {
        Self
    }

    pub fn parse(&mut self, tokens: Vec<Token>) -> Result<AST, ParserError> {
        let mut ast = AST::new();
        // Section scopes end at a same-level/higher heading or at the
        // enclosing CommonMark container's end, whichever comes first.
        let mut parents = vec![ast.root_id()];
        for Token {
            kind,
            text,
            location,
        } in tokens
        {
            let line = location.line;
            let column = location.column;
            let location = AstLocation::new(line, column);
            let current = *parents.last().unwrap();

            let (node_type, content, open) = match kind {
                TokenKind::EOF => break,
                TokenKind::SyntaxError => {
                    ast.syntax_errors.push((location, text));
                    continue;
                }
                TokenKind::Newline => {
                    if matches!(
                        ast.get_node(current).unwrap().node_type,
                        NodeType::Paragraph
                    ) {
                        parents.pop();
                    }
                    continue;
                }
                TokenKind::End => {
                    close_sections(&ast, &mut parents, 1);
                    if parents.len() == 1 {
                        return Err(ParserError::UnclosedBlock { line, column });
                    }
                    parents.pop();
                    continue;
                }
                TokenKind::Heading { level } => {
                    if !(1..=6).contains(&level) {
                        return Err(ParserError::InvalidHeadingLevel { level, line });
                    }
                    close_sections(&ast, &mut parents, level);
                    (NodeType::Section { level }, Some(text), true)
                }
                TokenKind::Paragraph => (NodeType::Paragraph, None, true),
                TokenKind::CodeBlock { language } => {
                    (NodeType::CodeBlock { language }, Some(text), false)
                }
                TokenKind::CustomBlock { kind } => {
                    (NodeType::CustomBlock { kind }, Some(text), false)
                }
                TokenKind::QuoteBlock => (NodeType::QuoteBlock, None, true),
                TokenKind::Rule => (NodeType::Rule, None, false),
                TokenKind::OrderedList => (NodeType::List { ordered: true }, Some(text), true),
                TokenKind::UnorderedList => (NodeType::List { ordered: false }, None, true),
                TokenKind::ListItem => (NodeType::ListItem, None, true),
                inline => {
                    if matches!(
                        ast.get_node(current).unwrap().node_type,
                        NodeType::Document | NodeType::Section { .. }
                    ) {
                        parents.push(append(
                            &mut ast,
                            current,
                            NodeType::Paragraph,
                            None,
                            location,
                        ));
                    }
                    match inline {
                        TokenKind::Emphasis => (NodeType::Emphasis, None, true),
                        TokenKind::Strong => (NodeType::Strong, None, true),
                        TokenKind::Link { url, title } => {
                            (NodeType::Link { url, title }, Some(text), false)
                        }
                        TokenKind::Image { url, alt, title } => {
                            (NodeType::Image { url, alt, title }, Some(text), false)
                        }
                        TokenKind::CodeInline => (NodeType::CodeInline, Some(text), false),
                        TokenKind::HardBreak => (NodeType::HardBreak, Some(text), false),
                        _ => (NodeType::Text, Some(text), false),
                    }
                }
            };
            // Downstream renderers walk the tree recursively, including on WASM.
            const MAX_DEPTH: usize = 128;
            if parents.len() > MAX_DEPTH {
                return Err(ParserError::NestingLimit {
                    limit: MAX_DEPTH,
                    line,
                });
            }
            let node = append(
                &mut ast,
                *parents.last().unwrap(),
                node_type,
                content,
                location,
            );
            if open {
                parents.push(node);
            }
        }
        Ok(ast)
    }
}

/// Stop at a lower heading or a non-section container, including the root.
fn close_sections(ast: &AST, parents: &mut Vec<NodeId>, level: usize) {
    while parents
        .last()
        .and_then(|&id| ast.get_node(id))
        .and_then(|node| node.section_level())
        .is_some_and(|open| open >= level)
    {
        parents.pop();
    }
}

fn append(
    ast: &mut AST,
    parent: NodeId,
    kind: NodeType,
    text: Option<String>,
    location: AstLocation,
) -> NodeId {
    let id = ast.add_child_node(parent, kind, text);
    ast.get_node_mut(id).unwrap().location = Some(location);
    id
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;

    #[test]
    fn test_parse_simple_document() {
        let mut lexer = Lexer::new();
        let tokens = lexer
            .tokenize("# Hello World\n\nThis is a paragraph.")
            .unwrap();

        let mut parser = Parser::new();
        let ast = parser.parse(tokens).unwrap();

        // Should have root + heading + paragraph
        assert_eq!(ast.all_nodes().len(), 4); // Root, section, paragraph, text

        let sections = ast.find_sections_at_level(1);
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].content, Some("Hello World".to_string()));
    }

    #[test]
    fn test_parse_nested_sections() {
        let mut lexer = Lexer::new();
        let tokens = lexer
            .tokenize("# Section 1\n\n## Subsection 1.1\n\nContent here")
            .unwrap();

        let mut parser = Parser::new();
        let ast = parser.parse(tokens).unwrap();

        let level1_sections = ast.find_sections_at_level(1);
        let level2_sections = ast.find_sections_at_level(2);

        assert_eq!(level1_sections.len(), 1);
        assert_eq!(level2_sections.len(), 1);

        // Check hierarchy
        let subsection = level2_sections[0];
        let parent_section = ast.get_node(subsection.parent.unwrap()).unwrap();
        assert_eq!(parent_section.id, level1_sections[0].id);
    }

    #[test]
    fn test_parse_code_block() {
        let mut lexer = Lexer::new();
        let tokens = lexer
            .tokenize("```rust\nprintln!(\"Hello\");\n```")
            .unwrap();

        let mut parser = Parser::new();
        let ast = parser.parse(tokens).unwrap();

        let code_blocks = ast.find_nodes_by_type(&NodeType::CodeBlock { language: None });
        assert_eq!(code_blocks.len(), 1);
        assert_eq!(
            code_blocks[0].content,
            Some("println!(\"Hello\");".to_string())
        );
    }

    #[test]
    fn test_parse_custom_block() {
        let mut lexer = Lexer::new();
        let tokens = lexer
            .tokenize("!!! decision\nThis is a decision.\n!!!")
            .unwrap();

        let mut parser = Parser::new();
        let ast = parser.parse(tokens).unwrap();

        let decisions = ast.find_custom_blocks("decision");
        assert_eq!(decisions.len(), 1);
        assert_eq!(
            decisions[0].content,
            Some("This is a decision.".to_string())
        );
    }

    #[test]
    fn test_parse_list() {
        let mut lexer = Lexer::new();
        let tokens = lexer.tokenize("- Item 1\n- Item 2\n- Item 3").unwrap();

        let mut parser = Parser::new();
        let ast = parser.parse(tokens).unwrap();

        let lists = ast.find_nodes_by_type(&NodeType::List { ordered: false });
        assert_eq!(lists.len(), 1);

        let list_items = ast.find_nodes_by_type(&NodeType::ListItem);
        assert_eq!(list_items.len(), 3);
    }
}
