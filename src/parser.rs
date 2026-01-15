//! Parser module - Converts tokens into a syntax AST
//! 
//! This module implements a recursive descent parser that builds the
//! abstract syntax tree from the token stream produced by the lexer.

use crate::ast::{AST, NodeId, NodeType, Location as AstLocation};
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
    
    #[error("Malformed link at line {line}, column {column}")]
    MalformedLink { line: usize, column: usize },
}

/// Parser that converts tokens into an AST
pub struct Parser {
    tokens: Vec<Token>,
    position: usize,
    ast: AST,
}

impl Parser {
    /// Create a new parser
    pub fn new() -> Self {
        Self {
            tokens: Vec::new(),
            position: 0,
            ast: AST::new(),
        }
    }

    /// Parse a token stream into an AST
    pub fn parse(&mut self, tokens: Vec<Token>) -> Result<AST, ParserError> {
        self.tokens = tokens;
        self.position = 0;
        self.ast = AST::new();
        
        self.parse_document()?;
        
        // Validate the AST
        let validation_errors = self.ast.validate();
        if !validation_errors.is_empty() {
            return Err(ParserError::UnclosedBlock { line: 0, column: 0 });
        }
        
        Ok(self.ast.clone())
    }

    /// Parse the entire document
    fn parse_document(&mut self) -> Result<(), ParserError> {
        let root_id = self.ast.root_id();
        
        while !self.is_at_end() && !self.peek_token_kind(TokenKind::EOF) {
            match self.peek().kind {
                TokenKind::Heading { .. } => {
                    let section_id = self.parse_section()?;
                    self.ast.get_node_mut(root_id).unwrap().add_child(section_id);
                },
                TokenKind::Paragraph => {
                    let paragraph_id = self.parse_paragraph()?;
                    self.ast.get_node_mut(root_id).unwrap().add_child(paragraph_id);
                },
                TokenKind::CodeBlock { .. } => {
                    let codeblock_id = self.parse_code_block()?;
                    self.ast.get_node_mut(root_id).unwrap().add_child(codeblock_id);
                },
                TokenKind::CustomBlock { .. } => {
                    let custom_id = self.parse_custom_block()?;
                    self.ast.get_node_mut(root_id).unwrap().add_child(custom_id);
                },
                TokenKind::ListItem => {
                    let list_id = self.parse_list()?;
                    self.ast.get_node_mut(root_id).unwrap().add_child(list_id);
                },
                TokenKind::Newline => {
                    self.advance(); // Skip newlines at document level
                },
                TokenKind::Text => {
                    // Text at document level becomes a paragraph
                    let paragraph_id = self.parse_paragraph()?;
                    self.ast.get_node_mut(root_id).unwrap().add_child(paragraph_id);
                },
                _ => {
                    return Err(self.unexpected_token_error(&[
                        TokenKind::Heading { level: 1 },
                        TokenKind::Paragraph,
                        TokenKind::CodeBlock { language: None },
                        TokenKind::Newline,
                    ]));
                }
            }
        }
        
        Ok(())
    }

    /// Parse a section (heading)
    fn parse_section(&mut self) -> Result<NodeId, ParserError> {
        let token = self.consume_token_kind(TokenKind::Heading { level: 1 })?;
        let level = match token.kind {
            TokenKind::Heading { level } => level,
            _ => unreachable!(),
        };
        
        if level < 1 || level > 6 {
            return Err(ParserError::InvalidHeadingLevel {
                level,
                line: token.location.line,
            });
        }
        
        let section_id = self.ast.add_child_node(
            self.ast.root_id(),
            NodeType::Section { level },
            Some(token.text.to_string()),
        );
        
        // Set location
        if let Some(node) = self.ast.get_node_mut(section_id) {
            node.location = Some(AstLocation::new(token.location.line, token.location.column));
        }
        
        // Parse content under this section until we hit a same-level or higher heading
        while !self.is_at_end() && !self.peek_token_kind(TokenKind::EOF) {
            match self.peek().kind {
                TokenKind::Heading { level: next_level } => {
                    if next_level <= level {
                        break; // End of this section
                    }
                    let subsection_id = self.parse_section()?;
                    self.ast.get_node_mut(section_id).unwrap().add_child(subsection_id);
                },
                TokenKind::Paragraph => {
                    let paragraph_id = self.parse_paragraph()?;
                    self.ast.get_node_mut(section_id).unwrap().add_child(paragraph_id);
                },
                TokenKind::CodeBlock { .. } => {
                    let codeblock_id = self.parse_code_block()?;
                    self.ast.get_node_mut(section_id).unwrap().add_child(codeblock_id);
                },
                TokenKind::CustomBlock { .. } => {
                    let custom_id = self.parse_custom_block()?;
                    self.ast.get_node_mut(section_id).unwrap().add_child(custom_id);
                },
                TokenKind::ListItem => {
                    let list_id = self.parse_list()?;
                    self.ast.get_node_mut(section_id).unwrap().add_child(list_id);
                },
                TokenKind::Newline => {
                    self.advance(); // Skip newlines
                },
                TokenKind::Text => {
                    // Text becomes a paragraph
                    let paragraph_id = self.parse_paragraph()?;
                    self.ast.get_node_mut(section_id).unwrap().add_child(paragraph_id);
                },
                _ => {
                    // Other tokens become text content
                    let text_id = self.parse_inline_text()?;
                    self.ast.get_node_mut(section_id).unwrap().add_child(text_id);
                }
            }
        }
        
        Ok(section_id)
    }

    /// Parse a paragraph
    fn parse_paragraph(&mut self) -> Result<NodeId, ParserError> {
        let paragraph_id = self.ast.add_node(NodeType::Paragraph, None);
        
        // Collect all inline content until we hit a block-level token or newline
        while !self.is_at_end() && !self.peek_token_kind(TokenKind::EOF) {
            match self.peek().kind {
                TokenKind::Heading { .. } | TokenKind::CodeBlock { .. } | TokenKind::CustomBlock { .. } => {
                    break;
                },
                TokenKind::Newline => {
                    self.advance();
                    // Check if next token starts a new block
                    if self.peek_token_kind(TokenKind::Newline) || 
                       self.peek_token_kind(TokenKind::Heading { level: 1 }) ||
                       self.peek_token_kind(TokenKind::CodeBlock { language: None }) ||
                       self.peek_token_kind(TokenKind::CustomBlock { kind: String::new() }) {
                        break;
                    }
                },
                TokenKind::ListItem => {
                    break; // List items start new blocks
                },
                _ => {
                    let inline_id = self.parse_inline_content()?;
                    self.ast.get_node_mut(paragraph_id).unwrap().add_child(inline_id);
                }
            }
        }
        
        Ok(paragraph_id)
    }

    /// Parse inline content
    fn parse_inline_content(&mut self) -> Result<NodeId, ParserError> {
        let token = self.advance();
        
        match token.kind {
            TokenKind::Text => {
                Ok(self.ast.add_node(NodeType::Text, Some(token.text.to_string())))
            },
            TokenKind::Emphasis => {
                let emphasis_id = self.ast.add_node(NodeType::Emphasis, None);
                // Parse emphasized content (simplified - should handle nested)
                let text_id = self.ast.add_node(NodeType::Text, Some(token.text.to_string()));
                self.ast.get_node_mut(emphasis_id).unwrap().add_child(text_id);
                Ok(emphasis_id)
            },
            TokenKind::Strong => {
                let strong_id = self.ast.add_node(NodeType::Strong, None);
                let text_id = self.ast.add_node(NodeType::Text, Some(token.text.to_string()));
                self.ast.get_node_mut(strong_id).unwrap().add_child(text_id);
                Ok(strong_id)
            },
            TokenKind::CodeInline => {
                Ok(self.ast.add_node(NodeType::CodeInline, Some(token.text.to_string())))
            },
            TokenKind::Link { url, title } => {
                let link_id = self.ast.add_node(
                    NodeType::Link { url, title },
                    Some(token.text.to_string()),
                );
                Ok(link_id)
            },
            TokenKind::Image { url, alt, title } => {
                let image_id = self.ast.add_node(
                    NodeType::Image { url, alt, title },
                    Some(token.text.to_string()),
                );
                Ok(image_id)
            },
            _ => {
                // Default to text for unknown inline tokens
                Ok(self.ast.add_node(NodeType::Text, Some(token.text.to_string())))
            }
        }
    }

    /// Parse inline text (fallback)
    fn parse_inline_text(&mut self) -> Result<NodeId, ParserError> {
        let token = self.advance();
        Ok(self.ast.add_node(NodeType::Text, Some(token.text.to_string())))
    }

    /// Parse a code block
    fn parse_code_block(&mut self) -> Result<NodeId, ParserError> {
        let token = self.consume_token_kind(TokenKind::CodeBlock { language: None })?;
        let (language, content) = match token.kind {
            TokenKind::CodeBlock { language } => (language, token.text),
            _ => unreachable!(),
        };
        
        let codeblock_id = self.ast.add_node(
            NodeType::CodeBlock { language },
            Some(content.to_string()),
        );
        
        // Set location
        if let Some(node) = self.ast.get_node_mut(codeblock_id) {
            node.location = Some(AstLocation::new(token.location.line, token.location.column));
        }
        
        Ok(codeblock_id)
    }

    /// Parse a custom block
    fn parse_custom_block(&mut self) -> Result<NodeId, ParserError> {
        let token = self.consume_token_kind(TokenKind::CustomBlock { kind: String::new() })?;
        let (kind, content) = match token.kind {
            TokenKind::CustomBlock { kind } => (kind, token.text),
            _ => unreachable!(),
        };
        
        let custom_id = self.ast.add_node(
            NodeType::CustomBlock { kind },
            Some(content.to_string()),
        );
        
        // Set location
        if let Some(node) = self.ast.get_node_mut(custom_id) {
            node.location = Some(AstLocation::new(token.location.line, token.location.column));
        }
        
        Ok(custom_id)
    }

    /// Parse a list (could be ordered or unordered)
    fn parse_list(&mut self) -> Result<NodeId, ParserError> {
        let list_id = self.ast.add_node(NodeType::List { ordered: false }, None);
        
        // Parse list items
        while !self.is_at_end() && self.peek_token_kind(TokenKind::ListItem) {
            let item_id = self.parse_list_item()?;
            self.ast.get_node_mut(list_id).unwrap().add_child(item_id);
            
            // Check for next item or end of list
            if !self.peek_token_kind(TokenKind::ListItem) {
                break;
            }
        }
        
        Ok(list_id)
    }

    /// Parse a list item
    fn parse_list_item(&mut self) -> Result<NodeId, ParserError> {
        let token = self.consume_token_kind(TokenKind::ListItem)?;
        
        let item_id = self.ast.add_node(NodeType::ListItem, Some(token.text.to_string()));
        
        // Set location
        if let Some(node) = self.ast.get_node_mut(item_id) {
            node.location = Some(AstLocation::new(token.location.line, token.location.column));
        }
        
        Ok(item_id)
    }

    // Helper methods for token navigation
    fn advance(&mut self) -> Token {
        if self.position < self.tokens.len() {
            let token = self.tokens[self.position].clone();
            self.position += 1;
            token
        } else {
            // Return a dummy EOF token
            Token {
                kind: TokenKind::EOF,
                text: "".to_string(),
                location: crate::lexer::Location::new(0, 0),
            }
        }
    }

    fn peek(&self) -> Token {
        if self.position < self.tokens.len() {
            self.tokens[self.position].clone()
        } else {
            // Return a dummy EOF token
            Token {
                kind: TokenKind::EOF,
                text: "".to_string(),
                location: crate::lexer::Location::new(0, 0),
            }
        }
    }

    fn peek_token_kind(&self, kind: TokenKind) -> bool {
        std::mem::discriminant(&self.peek().kind) == std::mem::discriminant(&kind)
    }

    fn consume_token_kind(&mut self, expected: TokenKind) -> Result<Token, ParserError> {
        if std::mem::discriminant(&self.peek().kind) == std::mem::discriminant(&expected) {
            Ok(self.advance())
        } else {
            Err(self.unexpected_token_error(&[expected]))
        }
    }

    fn is_at_end(&self) -> bool {
        self.position >= self.tokens.len() || 
        self.peek().kind == TokenKind::EOF
    }

    fn unexpected_token_error(&self, expected: &[TokenKind]) -> ParserError {
        let found = self.peek().kind.clone();
        let location = self.peek().location;
        
        ParserError::UnexpectedToken {
            expected: expected.to_vec(),
            found,
            line: location.line,
            column: location.column,
        }
    }
}

impl Default for Parser {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::{Lexer, TokenKind};

    #[test]
    fn test_parse_simple_document() {
        let mut lexer = Lexer::new();
        let tokens = lexer.tokenize("# Hello World\n\nThis is a paragraph.").unwrap();
        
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
        let tokens = lexer.tokenize("# Section 1\n\n## Subsection 1.1\n\nContent here").unwrap();
        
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
        let tokens = lexer.tokenize("```rust\nprintln!(\"Hello\");\n```").unwrap();
        
        let mut parser = Parser::new();
        let ast = parser.parse(tokens).unwrap();
        
        let code_blocks = ast.find_nodes_by_type(&NodeType::CodeBlock { language: None });
        assert_eq!(code_blocks.len(), 1);
        assert_eq!(code_blocks[0].content, Some("println!(\"Hello\");".to_string()));
    }

    #[test]
    fn test_parse_custom_block() {
        let mut lexer = Lexer::new();
        let tokens = lexer.tokenize("!!! decision\nThis is a decision.\n!!!").unwrap();
        
        let mut parser = Parser::new();
        let ast = parser.parse(tokens).unwrap();
        
        let decisions = ast.find_custom_blocks("decision");
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].content, Some("This is a decision.".to_string()));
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
