//! Lexer module - Converts raw text into tokens with streaming support
//! 
//! This module provides zero-copy tokenization where possible, preserving
//! source locations for accurate error reporting and diagnostics.

use std::str::Chars;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum LexerError {
    #[error("Unexpected character at line {line}, column {column}: {char}")]
    UnexpectedCharacter { line: usize, column: usize, char: char },
    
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
    Heading { level: usize },
    Paragraph,
    CodeBlock { language: Option<String> },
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
    Link { url: String, title: Option<String> },
    Image { url: String, alt: String, title: Option<String> },
    
    // Custom semantic blocks
    CustomBlock { kind: String },
    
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

/// Streaming lexer that processes text line by line
pub struct Lexer<'a> {
    input: &'a str,
    chars: Chars<'a>,
    current_line: usize,
    current_column: usize,
    peek_char: Option<char>,
}

impl<'a> Lexer<'a> {
    /// Create a new lexer for the given input
    pub fn new() -> Self {
        Self {
            input: "",
            chars: "".chars(),
            current_line: 1,
            current_column: 1,
            peek_char: None,
        }
    }

    /// Tokenize the entire input
    pub fn tokenize(&mut self, input: &'a str) -> Result<Vec<Token>, LexerError> {
        self.input = input;
        self.chars = input.chars();
        self.current_line = 1;
        self.current_column = 1;
        self.peek_char = None;

        let mut tokens = Vec::new();
        
        while !self.is_at_end() {
            // Skip whitespace between tokens
            if let Some(' ') | Some('\t') = self.peek_char {
                self.consume_whitespace();
                continue;
            }
            
            let token = self.next_token()?;
            if token.kind != TokenKind::Whitespace {
                tokens.push(token);
            }
        }
        
        // Add EOF token
        tokens.push(Token::new(
            TokenKind::EOF,
            "",
            Location::new(self.current_line, self.current_column),
        ));
        
        Ok(tokens)
    }

    /// Get the next token from the input
    fn next_token(&mut self) -> Result<Token, LexerError> {
        let start_location = Location::new(self.current_line, self.current_column);
        
        match self.peek_char {
            Some('#') => self.tokenize_heading(start_location),
            Some('\n') => self.tokenize_newline(start_location),
            Some('`') => self.tokenize_code(start_location),
            Some('[') => self.tokenize_link(start_location),
            Some('!') if self.peek_next() == Some('[') => self.tokenize_image(start_location),
            Some('*') | Some('_') => self.tokenize_emphasis(start_location),
            Some('-') | Some('+') | Some('*') => self.tokenize_list(start_location),
            Some('0'..='9') => self.tokenize_ordered_list(start_location),
            Some('<') if self.input[start_location.column - 1..].starts_with("!!!") => {
                self.tokenize_custom_block(start_location)
            },
            _ => self.tokenize_text(start_location),
        }
    }

    fn tokenize_heading(&mut self, start_location: Location) -> Result<Token, LexerError> {
        let mut level = 0;
        
        while self.peek_char == Some('#') && level < 6 {
            self.advance();
            level += 1;
        }
        
        // Require at least one space after the # characters
        if self.peek_char != Some(' ') {
            return Err(LexerError::UnexpectedCharacter {
                line: start_location.line,
                column: start_location.column,
                char: self.peek_char.unwrap_or(' '),
            });
        }
        
        self.advance(); // Consume the space
        
        // Read the heading text until newline
        let start = self.current_position();
        while self.peek_char != Some('\n') && !self.is_at_end() {
            self.advance();
        }
        let text = &self.input[start..self.current_position()];
        
        Ok(Token::new(
            TokenKind::Heading { level },
            text,
            start_location,
        ))
    }

    fn tokenize_newline(&mut self, start_location: Location) -> Result<Token, LexerError> {
        self.advance(); // Consume the newline
        self.current_line += 1;
        self.current_column = 1;
        
        Ok(Token::new(TokenKind::Newline, "\n", start_location))
    }

    fn tokenize_code(&mut self, start_location: Location) -> Result<Token, LexerError> {
        self.advance(); // Consume first backtick
        
        // Check for code block (3+ backticks)
        let mut backtick_count = 1;
        while self.peek_char == Some('`') && backtick_count < 3 {
            self.advance();
            backtick_count += 1;
        }
        
        if backtick_count >= 3 {
            self.tokenize_code_block(start_location)
        } else {
            self.tokenize_code_inline(start_location)
        }
    }

    fn tokenize_code_block(&mut self, start_location: Location) -> Result<Token, LexerError> {
        // Read language if present
        let start = self.current_position();
        while self.peek_char != Some('\n') && !self.is_at_end() {
            self.advance();
        }
        let language_str = &self.input[start..self.current_position()];
        let language = if language_str.is_empty() {
            None
        } else {
            Some(language_str.trim().to_string())
        };
        
        if self.peek_char == Some('\n') {
            self.advance(); // Consume newline
        }
        
        // Read code block content until closing backticks
        let content_start = self.current_position();
        let block_start_line = self.current_line;
        
        while !self.is_at_end() {
            if self.peek_char == Some('`') {
                // Check for closing backticks
                let mut closing_backticks = 0;
                let temp_pos = self.current_position();
                
                while self.peek_char == Some('`') && closing_backticks < 3 {
                    self.advance();
                    closing_backticks += 1;
                }
                
                if closing_backticks >= 3 {
                    let content = &self.input[content_start..temp_pos];
                    return Ok(Token::new(
                        TokenKind::CodeBlock { language },
                        content,
                        start_location,
                    ));
                } else {
                    // False alarm, continue reading
                    continue;
                }
            }
            
            if self.peek_char == Some('\n') {
                self.advance();
                self.current_line += 1;
                self.current_column = 1;
            } else {
                self.advance();
            }
        }
        
        Err(LexerError::UnterminatedCodeBlock { line: block_start_line })
    }

    fn tokenize_code_inline(&mut self, start_location: Location) -> Result<Token, LexerError> {
        let start = self.current_position();
        
        while self.peek_char != Some('`') && !self.is_at_end() {
            self.advance();
        }
        
        if self.is_at_end() {
            return Err(LexerError::UnterminatedCodeBlock { line: start_location.line });
        }
        
        let text = &self.input[start..self.current_position()];
        self.advance(); // Consume closing backtick
        
        Ok(Token::new(TokenKind::CodeInline, text, start_location))
    }

    fn tokenize_link(&mut self, start_location: Location) -> Result<Token, LexerError> {
        self.advance(); // Consume '['
        
        // Read link text
        let text_start = self.current_position();
        while self.peek_char != Some(']') && !self.is_at_end() {
            self.advance();
        }
        
        if self.is_at_end() {
            return Err(LexerError::UnterminatedLink {
                line: start_location.line,
                column: start_location.column,
            });
        }
        
        let text = &self.input[text_start..self.current_position()];
        self.advance(); // Consume ']'
        
        // Expect '(' for URL
        if self.peek_char != Some('(') {
            return Err(LexerError::UnexpectedCharacter {
                line: self.current_line,
                column: self.current_column,
                char: self.peek_char.unwrap_or(' '),
            });
        }
        
        self.advance(); // Consume '('
        
        // Read URL
        let url_start = self.current_position();
        while self.peek_char != Some(')') && !self.is_at_end() {
            self.advance();
        }
        
        if self.is_at_end() {
            return Err(LexerError::UnterminatedLink {
                line: start_location.line,
                column: start_location.column,
            });
        }
        
        let url = &self.input[url_start..self.current_position()];
        self.advance(); // Consume ')'
        
        Ok(Token::new(
            TokenKind::Link {
                url: url.to_string(),
                title: None, // TODO: Parse title
            },
            text,
            start_location,
        ))
    }

    fn tokenize_image(&mut self, start_location: Location) -> Result<Token, LexerError> {
        self.advance(); // Consume '!'
        self.advance(); // Consume '['
        
        // Read alt text
        let alt_start = self.current_position();
        while self.peek_char != Some(']') && !self.is_at_end() {
            self.advance();
        }
        
        if self.is_at_end() {
            return Err(LexerError::UnterminatedLink {
                line: start_location.line,
                column: start_location.column,
            });
        }
        
        let alt = &self.input[alt_start..self.current_position()];
        self.advance(); // Consume ']'
        
        // Expect '(' for URL
        if self.peek_char != Some('(') {
            return Err(LexerError::UnexpectedCharacter {
                line: self.current_line,
                column: self.current_column,
                char: self.peek_char.unwrap_or(' '),
            });
        }
        
        self.advance(); // Consume '('
        
        // Read URL
        let url_start = self.current_position();
        while self.peek_char != Some(')') && !self.is_at_end() {
            self.advance();
        }
        
        if self.is_at_end() {
            return Err(LexerError::UnterminatedLink {
                line: start_location.line,
                column: start_location.column,
            });
        }
        
        let url = &self.input[url_start..self.current_position()];
        self.advance(); // Consume ')'
        
        Ok(Token::new(
            TokenKind::Image {
                url: url.to_string(),
                alt: alt.to_string(),
                title: None, // TODO: Parse title
            },
            alt,
            start_location,
        ))
    }

    fn tokenize_emphasis(&mut self, start_location: Location) -> Result<Token, LexerError> {
        let char = self.peek_char.unwrap();
        self.advance();
        
        // Check for strong emphasis (double character)
        if self.peek_char == Some(char) {
            self.advance();
            let start = self.current_position();
            
            // Read emphasized text until closing double character
            while !self.is_at_end() {
                if self.peek_char == Some(char) {
                    let temp_pos = self.current_position();
                    self.advance();
                    if self.peek_char == Some(char) {
                        let text = &self.input[start..temp_pos];
                        self.advance(); // Consume second character
                        return Ok(Token::new(TokenKind::Strong, text, start_location));
                    }
                }
                self.advance();
            }
        } else {
            // Single character emphasis
            let start = self.current_position();
            
            while !self.is_at_end() && self.peek_char != Some(char) {
                self.advance();
            }
            
            if !self.is_at_end() {
                let text = &self.input[start..self.current_position()];
                self.advance(); // Consume closing character
                return Ok(Token::new(TokenKind::Emphasis, text, start_location));
            }
        }
        
        // If we get here, treat it as regular text
        self.tokenize_text(start_location)
    }

    fn tokenize_list(&mut self, start_location: Location) -> Result<Token, LexerError> {
        self.advance(); // Consume list marker
        
        // Require space after list marker
        if self.peek_char != Some(' ') {
            return self.tokenize_text(start_location);
        }
        
        self.advance(); // Consume space
        
        // Read list item content
        let start = self.current_position();
        while self.peek_char != Some('\n') && !self.is_at_end() {
            self.advance();
        }
        let text = &self.input[start..self.current_position()];
        
        Ok(Token::new(TokenKind::ListItem, text, start_location))
    }

    fn tokenize_ordered_list(&mut self, start_location: Location) -> Result<Token, LexerError> {
        // Read number
        while let Some('0'..='9') = self.peek_char {
            self.advance();
        }
        
        // Expect '.' followed by space
        if self.peek_char != Some('.') {
            return self.tokenize_text(start_location);
        }
        
        self.advance(); // Consume '.'
        
        if self.peek_char != Some(' ') {
            return self.tokenize_text(start_location);
        }
        
        self.advance(); // Consume space
        
        // Read list item content
        let start = self.current_position();
        while self.peek_char != Some('\n') && !self.is_at_end() {
            self.advance();
        }
        let text = &self.input[start..self.current_position()];
        
        Ok(Token::new(TokenKind::ListItem, text, start_location))
    }

    fn tokenize_custom_block(&mut self, start_location: Location) -> Result<Token, LexerError> {
        // Consume "!!!"
        self.advance();
        self.advance();
        self.advance();
        
        // Read block kind
        let start = self.current_position();
        while self.peek_char != Some('\n') && !self.is_at_end() {
            self.advance();
        }
        let kind = &self.input[start..self.current_position()].trim();
        
        if self.peek_char == Some('\n') {
            self.advance();
        }
        
        // Read block content until closing "!!!"
        let content_start = self.current_position();
        
        while !self.is_at_end() {
            if self.input[self.current_position()..].starts_with("!!!") {
                let content = &self.input[content_start..self.current_position()];
                return Ok(Token::new(
                    TokenKind::CustomBlock {
                        kind: kind.to_string(),
                    },
                    content,
                    start_location,
                ));
            }
            
            if self.peek_char == Some('\n') {
                self.advance();
                self.current_line += 1;
                self.current_column = 1;
            } else {
                self.advance();
            }
        }
        
        // If no closing "!!!", treat as regular text
        self.tokenize_text(start_location)
    }

    fn tokenize_text(&mut self, start_location: Location) -> Result<Token, LexerError> {
        let start = self.current_position();
        
        while !self.is_at_end() && !self.is_token_boundary() {
            self.advance();
        }
        
        let text = &self.input[start..self.current_position()];
        
        Ok(Token::new(TokenKind::Text, text, start_location))
    }

    fn consume_whitespace(&mut self) {
        while let Some(' ') | Some('\t') = self.peek_char {
            self.advance();
        }
    }

    fn is_token_boundary(&self) -> bool {
        match self.peek_char {
            Some('#') | Some('\n') | Some('`') | Some('[') | Some('!') 
            | Some('*') | Some('_') | Some('-') | Some('+') | Some('0'..='9')
            | Some('<') => true,
            _ => false,
        }
    }

    // Helper methods for character navigation
    fn advance(&mut self) {
        if let Some(ch) = self.chars.next() {
            self.current_column += 1;
            self.peek_char = self.chars.clone().next();
        } else {
            self.peek_char = None;
        }
    }

    fn peek_next(&self) -> Option<char> {
        self.chars.clone().nth(1)
    }

    fn current_position(&self) -> usize {
        self.input.len() - self.chars.as_str().len()
    }

    fn is_at_end(&self) -> bool {
        self.peek_char.is_none()
    }
}

impl Default for Lexer<'_> {
    fn default() -> Self {
        Self::new()
    }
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
        let tokens = lexer.tokenize("```rust\nprintln!(\"Hello\");\n```").unwrap();
        
        assert_eq!(tokens[0].kind, TokenKind::CodeBlock { language: Some("rust".to_string()) });
        assert_eq!(tokens[0].text, "println!(\"Hello\");");
    }

    #[test]
    fn test_link_tokenization() {
        let mut lexer = Lexer::new();
        let tokens = lexer.tokenize("[Google](https://google.com)").unwrap();
        
        assert_eq!(tokens[0].kind, TokenKind::Link { url: "https://google.com".to_string(), title: None });
        assert_eq!(tokens[0].text, "Google");
    }

    #[test]
    fn test_custom_block_tokenization() {
        let mut lexer = Lexer::new();
        let tokens = lexer.tokenize("!!! decision\nThis is a decision.\n!!!").unwrap();
        
        assert_eq!(tokens[0].kind, TokenKind::CustomBlock { kind: "decision".to_string() });
        assert_eq!(tokens[0].text, "This is a decision.");
    }
}
