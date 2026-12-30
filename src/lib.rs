//! Scribe - A deterministic, Rust-based semantic Markdown engine
//!
//! This library provides a complete pipeline for parsing Markdown documents
//! into a semantic knowledge graph, enabling analysis, queries, and transformations.

pub mod ast;
pub mod diagnostics;
pub mod graph;
pub mod lexer;
pub mod parser;
pub mod query;
pub mod semantic;
pub mod transform;

pub use ast::{Document, Node, NodeId};
pub use diagnostics::{Diagnostic, DiagnosticCollector, Severity};
pub use graph::{Entity, KnowledgeGraph, Relation};
pub use lexer::{Lexer, Location, Token, TokenKind};
pub use parser::Parser;
pub use query::{Query, QueryEngine, QueryResult};
pub use semantic::{SemanticEngine, SemanticPass};
pub use transform::{HtmlTransformer, Transformer};

/// Main entry point for processing Markdown documents
pub struct Scribe {
    parser: Parser,
    semantic_engine: SemanticEngine,
}

impl Scribe {
    /// Create a new Scribe instance
    pub fn new() -> Self {
        Self {
            parser: Parser::new(),
            semantic_engine: SemanticEngine::new(),
        }
    }

    /// Process a Markdown document from a string
    pub fn process(
        &mut self,
        input: &str,
    ) -> Result<ProcessedDocument, Box<dyn std::error::Error>> {
        // Phase 1: Lexical analysis - create a new lexer for each processing
        let mut lexer = Lexer::new();
        let tokens = lexer.tokenize(input)?;

        // Phase 2: Parsing
        let document = self.parser.parse(tokens)?;

        // Phase 3: Semantic analysis
        let graph = self.semantic_engine.analyze(&document)?;

        // Phase 4: Query engine setup
        let mut query_engine = QueryEngine::new();
        query_engine.set_graph(graph.clone());

        Ok(ProcessedDocument {
            document,
            graph,
            query_engine,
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

impl Default for Scribe {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn analyze(input: &str) -> Result<String, String> {
    let result = Scribe::new().process(input).map_err(|e| e.to_string())?;
    serde_json::to_string_pretty(&result.graph).map_err(|e| e.to_string())
}

/// Return only the document body. The editor's reading view keeps all
/// destinations inert and substitutes alt text for image resources.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn preview(input: &str) -> Result<String, String> {
    let result = Scribe::new().process(input).map_err(|e| e.to_string())?;
    Ok(HtmlTransformer::new().render_fragment(&result.document))
}

#[cfg(not(target_arch = "wasm32"))]
pub mod external;

pub mod links;

/// Folder review uses the same in-memory index as the CLI and has no network access.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn review_links(input: &str) -> Result<String, String> {
    #[derive(serde::Deserialize)]
    struct Review {
        files: Vec<links::File>,
        site: Option<links::site::Build>,
        previous: Option<links::history::Previous>,
    }
    let Review {
        files,
        site,
        previous,
    } = serde_json::from_str(input).map_err(|e| e.to_string())?;
    let mut report = links::review_with_history(links::Project { files }, None, site, previous)?;
    report.redact_external();
    serde_json::to_string(&report).map_err(|e| e.to_string())
}
