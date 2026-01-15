//! Scribe - A deterministic, Rust-based semantic Markdown engine
//! 
//! This library provides a complete pipeline for parsing Markdown documents
//! into a semantic knowledge graph, enabling analysis, queries, and transformations.

pub mod lexer;
pub mod parser;
pub mod ast;
pub mod semantic;
pub mod graph;
pub mod query;
pub mod transform;
pub mod diagnostics;

pub use lexer::{Lexer, Token, TokenKind, Location};
pub use parser::Parser;
pub use ast::{Document, Node, NodeId};
pub use semantic::{SemanticEngine, SemanticPass};
pub use graph::{KnowledgeGraph, Entity, Relation};
pub use query::{QueryEngine, Query, QueryResult};
pub use transform::{Transformer, HtmlTransformer};
pub use diagnostics::{Diagnostic, Severity, DiagnosticCollector};

/// Main entry point for processing Markdown documents
pub struct Scribe {
    lexer: Lexer<'static>,
    parser: Parser,
    semantic_engine: SemanticEngine,
    query_engine: QueryEngine,
}

impl Scribe {
    /// Create a new Scribe instance
    pub fn new() -> Self {
        Self {
            lexer: Lexer::new(),
            parser: Parser::new(),
            semantic_engine: SemanticEngine::new(),
            query_engine: QueryEngine::new(),
        }
    }

    /// Process a Markdown document from a string
    pub fn process(&mut self, input: &str) -> Result<ProcessedDocument, Box<dyn std::error::Error>> {
        // Phase 1: Lexical analysis - create a new lexer for each processing
        let mut lexer = Lexer::new();
        let tokens = lexer.tokenize(input)?;
        
        // Phase 2: Parsing
        let document = self.parser.parse(tokens)?;
        
        // Phase 3: Semantic analysis
        let graph = self.semantic_engine.analyze(&document)?;
        
        // Phase 4: Query engine setup
        self.query_engine.set_graph(graph.clone());
        
        Ok(ProcessedDocument {
            document,
            graph,
            query_engine: self.query_engine.clone(),
        })
    }
}

/// A processed document containing all semantic information
#[derive(Clone)]
pub struct ProcessedDocument {
    pub document: Document,
    pub graph: KnowledgeGraph,
    pub query_engine: QueryEngine,
}

impl ProcessedDocument {
    /// Execute a query against the document
    pub fn query(&mut self, query: Query) -> QueryResult {
        self.query_engine.execute(query)
    }

    /// Transform the document to HTML
    pub fn to_html(&self) -> String {
        let transformer = HtmlTransformer::new();
        transformer.transform(&self.document, &self.graph)
    }

    /// Get all diagnostics from processing
    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        self.graph.diagnostics().to_vec()
    }
}
