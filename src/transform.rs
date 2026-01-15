//! Transformation module - Converts semantic graphs into various output formats
//! 
//! This module provides deterministic transformations that operate on the
//! semantic graph to generate HTML, outlines, summaries, and other artifacts.

use crate::ast::{AST, Node, NodeId, NodeType};
use crate::graph::KnowledgeGraph;

/// Trait for document transformers
pub trait Transformer {
    /// Transform a document into the target format
    fn transform(&self, document: &AST, graph: &KnowledgeGraph) -> String;
}

/// HTML transformer that generates semantic HTML
pub struct HtmlTransformer {
    options: HtmlOptions,
}

#[derive(Debug, Clone)]
pub struct HtmlOptions {
    pub include_toc: bool,
    pub include_metadata: bool,
    pub syntax_highlighting: bool,
    pub custom_css_classes: bool,
}

impl Default for HtmlOptions {
    fn default() -> Self {
        Self {
            include_toc: true,
            include_metadata: true,
            syntax_highlighting: true,
            custom_css_classes: true,
        }
    }
}

impl HtmlTransformer {
    /// Create a new HTML transformer with default options
    pub fn new() -> Self {
        Self {
            options: HtmlOptions::default(),
        }
    }

    /// Create a new HTML transformer with custom options
    pub fn with_options(options: HtmlOptions) -> Self {
        Self { options }
    }

    /// Generate the complete HTML document
    fn generate_html(&self, document: &AST, graph: &KnowledgeGraph) -> String {
        let mut html = String::new();
        
        // HTML header
        html.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n");
        html.push_str("    <meta charset=\"UTF-8\">\n");
        html.push_str("    <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n");
        
        // Extract title from first heading or use default
        let title = self.extract_title(document);
        html.push_str(&format!("    <title>{}</title>\n", title));
        
        // CSS styles
        html.push_str("    <style>\n");
        html.push_str(self.get_css_styles());
        html.push_str("    </style>\n");
        
        html.push_str("</head>\n<body>\n");
        
        // Table of contents
        if self.options.include_toc {
            html.push_str(&self.generate_toc(document));
        }
        
        // Document metadata
        if self.options.include_metadata {
            html.push_str(&self.generate_metadata(graph));
        }
        
        // Main content
        html.push_str("<main class=\"document\">\n");
        html.push_str(&self.generate_content(document, graph));
        html.push_str("</main>\n");
        
        // Footer with diagnostics if any
        let diagnostics = graph.diagnostics();
        if !diagnostics.is_empty() {
            html.push_str(&self.generate_diagnostics(&diagnostics));
        }
        
        html.push_str("</body>\n</html>");
        
        html
    }

    /// Extract document title from the first heading
    fn extract_title(&self, document: &AST) -> String {
        let sections = document.section_hierarchy();
        if let Some(first_section) = sections.first() {
            first_section.content.clone().unwrap_or_else(|| "Untitled Document".to_string())
        } else {
            "Untitled Document".to_string()
        }
    }

    /// Generate table of contents
    fn generate_toc(&self, document: &AST) -> String {
        let mut toc = String::new();
        toc.push_str("<nav class=\"toc\">\n");
        toc.push_str("    <h2>Table of Contents</h2>\n");
        toc.push_str("    <ul class=\"toc-list\">\n");
        
        let sections = document.section_hierarchy();
        let mut last_level = 0;
        
        for section in sections {
            if let Some(level) = section.section_level() {
                // Adjust nesting level
                if level > last_level {
                    for _ in last_level..level {
                        toc.push_str("        <ul class=\"toc-list\">\n");
                    }
                } else if level < last_level {
                    for _ in level..last_level {
                        toc.push_str("        </ul>\n");
                    }
                }
                
                let title = section.content.clone().unwrap_or_default();
                let anchor = self.generate_anchor(&title);
                toc.push_str(&format!(
                    "            <li><a href=\"#{}\">{}</a></li>\n",
                    anchor, title
                ));
                
                last_level = level;
            }
        }
        
        // Close remaining lists
        for _ in 0..last_level {
            toc.push_str("        </ul>\n");
        }
        
        toc.push_str("    </ul>\n");
        toc.push_str("</nav>\n");
        
        toc
    }

    /// Generate document metadata
    fn generate_metadata(&self, graph: &KnowledgeGraph) -> String {
        let mut metadata = String::new();
        metadata.push_str("<aside class=\"metadata\">\n");
        metadata.push_str("    <h2>Document Information</h2>\n");
        
        // Statistics
        let stats = graph.stats();
        metadata.push_str("    <div class=\"stats\">\n");
        metadata.push_str(&format!("        <p>Sections: {}</p>\n", stats.sections));
        metadata.push_str(&format!("        <p>Decisions: {}</p>\n", stats.decisions));
        metadata.push_str(&format!("        <p>Assumptions: {}</p>\n", stats.assumptions));
        metadata.push_str(&format!("        <p>TODOs: {}</p>\n", stats.todos));
        metadata.push_str("    </div>\n");
        
        metadata.push_str("</aside>\n");
        
        metadata
    }

    /// Generate the main content
    fn generate_content(&self, document: &AST, graph: &KnowledgeGraph) -> String {
        let mut content = String::new();
        
        // Generate content for root's children in order
        let root = document.get_node(document.root_id()).unwrap();
        for &child_id in &root.children {
            content.push_str(&self.generate_node(document, graph, child_id));
        }
        
        content
    }

    /// Generate HTML for a specific node and its children
    fn generate_node(&self, document: &AST, graph: &KnowledgeGraph, node_id: NodeId) -> String {
        let node = document.get_node(node_id).unwrap();
        let mut html = String::new();
        
        match &node.node_type {
            NodeType::Document => {
                for &child_id in &node.children {
                    html.push_str(&self.generate_node(document, graph, child_id));
                }
            },
            
            NodeType::Section { level } => {
                let title = node.content.clone().unwrap_or_default();
                let anchor = self.generate_anchor(&title);
                html.push_str(&format!(
                    "<h{} id=\"{}\" class=\"section level-{}\">{}</h{}>\n",
                    level, anchor, level, title, level
                ));
                
                // Generate children
                for &child_id in &node.children {
                    html.push_str(&self.generate_node(document, graph, child_id));
                }
            },
            
            NodeType::Paragraph => {
                html.push_str("<p class=\"paragraph\">\n");
                for &child_id in &node.children {
                    html.push_str(&self.generate_node(document, graph, child_id));
                }
                html.push_str("</p>\n");
            },
            
            NodeType::CodeBlock { language } => {
                let code = node.content.clone().unwrap_or_default();
                let lang_class = language.as_ref()
                    .map(|l| format!(" language-{}", l))
                    .unwrap_or_default();
                
                html.push_str(&format!(
                    "<pre class=\"code-block{}\"><code>",
                    lang_class
                ));
                html.push_str(&self.escape_html(&code));
                html.push_str("</code></pre>\n");
            },
            
            NodeType::CustomBlock { kind } => {
                let content = node.content.clone().unwrap_or_default();
                html.push_str(&format!(
                    "<div class=\"custom-block {}\">\n",
                    kind
                ));
                html.push_str(&format!("    <div class=\"block-header\">{}</div>\n", kind));
                html.push_str("    <div class=\"block-content\">\n");
                html.push_str(&self.format_block_content(&content));
                html.push_str("    </div>\n");
                html.push_str("</div>\n");
            },
            
            NodeType::List { ordered } => {
                let tag = if *ordered { "ol" } else { "ul" };
                html.push_str(&format!("<{} class=\"list\">\n", tag));
                
                for &child_id in &node.children {
                    html.push_str(&self.generate_node(document, graph, child_id));
                }
                
                html.push_str(&format!("</{}>\n", tag));
            },
            
            NodeType::ListItem => {
                let content = node.content.clone().unwrap_or_default();
                html.push_str(&format!("<li class=\"list-item\">{}</li>\n", content));
            },
            
            NodeType::Text => {
                let text = node.content.clone().unwrap_or_default();
                html.push_str(&self.escape_html(&text));
            },
            
            NodeType::Emphasis => {
                html.push_str("<em>");
                for &child_id in &node.children {
                    html.push_str(&self.generate_node(document, graph, child_id));
                }
                html.push_str("</em>");
            },
            
            NodeType::Strong => {
                html.push_str("<strong>");
                for &child_id in &node.children {
                    html.push_str(&self.generate_node(document, graph, child_id));
                }
                html.push_str("</strong>");
            },
            
            NodeType::CodeInline => {
                let code = node.content.clone().unwrap_or_default();
                html.push_str(&format!("<code class=\"code-inline\">{}</code>", self.escape_html(&code)));
            },
            
            NodeType::Link { url, title: _ } => {
                let text = node.content.clone().unwrap_or_default();
                html.push_str(&format!(
                    "<a href=\"{}\" class=\"link\">{}</a>",
                    self.escape_html(url),
                    self.escape_html(&text)
                ));
            },
            
            NodeType::Image { url, alt, title: _ } => {
                html.push_str(&format!(
                    "<img src=\"{}\" alt=\"{}\" class=\"image\" />",
                    self.escape_html(url),
                    self.escape_html(alt)
                ));
            },
            
            _ => {
                // Default: render children
                for &child_id in &node.children {
                    html.push_str(&self.generate_node(document, graph, child_id));
                }
            }
        }
        
        html
    }

    /// Format block content (handles paragraphs within blocks)
    fn format_block_content(&self, content: &str) -> String {
        // Simple implementation: split by double newlines and create paragraphs
        let paragraphs: Vec<&str> = content.split("\n\n").collect();
        let mut html = String::new();
        
        for (i, paragraph) in paragraphs.iter().enumerate() {
            if i > 0 {
                html.push_str("\n        ");
            }
            html.push_str(&format!("        <p>{}</p>\n", self.escape_html(paragraph.trim())));
        }
        
        html
    }

    /// Generate diagnostics section
    fn generate_diagnostics(&self, diagnostics: &[crate::diagnostics::Diagnostic]) -> String {
        let mut html = String::new();
        html.push_str("<aside class=\"diagnostics\">\n");
        html.push_str("    <h2>Diagnostics</h2>\n");
        
        for diagnostic in diagnostics {
            let severity_class = match diagnostic.severity {
                crate::diagnostics::Severity::Error => "error",
                crate::diagnostics::Severity::Warning => "warning",
                crate::diagnostics::Severity::Info => "info",
            };
            
            html.push_str(&format!(
                "    <div class=\"diagnostic {}\">\n",
                severity_class
            ));
            html.push_str(&format!("        <p>{}</p>\n", diagnostic.message));
            
            if let Some(suggestion) = &diagnostic.suggestion {
                html.push_str(&format!("        <p class=\"suggestion\">{}</p>\n", suggestion));
            }
            
            html.push_str("    </div>\n");
        }
        
        html.push_str("</aside>\n");
        
        html
    }

    /// Generate anchor for headings
    fn generate_anchor(&self, title: &str) -> String {
        title
            .to_lowercase()
            .chars()
            .map(|c| match c {
                'a'..='z' | '0'..='9' => c,
                ' ' => '-',
                _ => '-',
            })
            .collect::<String>()
            .trim_matches('-')
            .to_string()
    }

    /// Escape HTML special characters
    fn escape_html(&self, text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&#x27;")
    }

    /// Get CSS styles for the HTML output
    fn get_css_styles(&self) -> &'static str {
        r#"
        body {
            font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
            line-height: 1.6;
            max-width: 800px;
            margin: 0 auto;
            padding: 20px;
            color: #333;
        }

        .document {
            margin-top: 2em;
        }

        .toc {
            background: #f8f9fa;
            border: 1px solid #e9ecef;
            border-radius: 8px;
            padding: 1.5em;
            margin-bottom: 2em;
        }

        .toc h2 {
            margin-top: 0;
            margin-bottom: 1em;
            font-size: 1.2em;
            color: #495057;
        }

        .toc-list {
            list-style: none;
            padding-left: 0;
            margin: 0;
        }

        .toc-list li {
            margin: 0.5em 0;
        }

        .toc-list a {
            color: #007bff;
            text-decoration: none;
        }

        .toc-list a:hover {
            text-decoration: underline;
        }

        .metadata {
            background: #e3f2fd;
            border-left: 4px solid #2196f3;
            padding: 1em;
            margin-bottom: 2em;
            border-radius: 4px;
        }

        .metadata h2 {
            margin-top: 0;
            margin-bottom: 1em;
            font-size: 1.1em;
            color: #1976d2;
        }

        .stats p {
            margin: 0.5em 0;
            font-size: 0.9em;
        }

        h1, h2, h3, h4, h5, h6 {
            color: #212529;
            margin-top: 2em;
            margin-bottom: 1em;
        }

        h1 { font-size: 2em; border-bottom: 2px solid #dee2e6; padding-bottom: 0.5em; }
        h2 { font-size: 1.5em; border-bottom: 1px solid #dee2e6; padding-bottom: 0.3em; }
        h3 { font-size: 1.25em; }
        h4 { font-size: 1.1em; }
        h5 { font-size: 1em; }
        h6 { font-size: 0.9em; }

        .paragraph {
            margin: 1em 0;
            text-align: justify;
        }

        .code-block {
            background: #f8f9fa;
            border: 1px solid #e9ecef;
            border-radius: 4px;
            padding: 1em;
            margin: 1em 0;
            overflow-x: auto;
            font-family: 'Monaco', 'Menlo', 'Ubuntu Mono', monospace;
            font-size: 0.9em;
        }

        .code-inline {
            background: #f8f9fa;
            border: 1px solid #e9ecef;
            border-radius: 3px;
            padding: 0.2em 0.4em;
            font-family: 'Monaco', 'Menlo', 'Ubuntu Mono', monospace;
            font-size: 0.9em;
        }

        .custom-block {
            margin: 1.5em 0;
            border-radius: 8px;
            overflow: hidden;
        }

        .custom-block.decision {
            border: 1px solid #28a745;
            background: #d4edda;
        }

        .custom-block.assumption {
            border: 1px solid #ffc107;
            background: #fff3cd;
        }

        .custom-block.constraint {
            border: 1px solid #dc3545;
            background: #f8d7da;
        }

        .custom-block.todo {
            border: 1px solid #6c757d;
            background: #f8f9fa;
        }

        .block-header {
            font-weight: bold;
            padding: 0.5em 1em;
            background: rgba(0, 0, 0, 0.1);
            text-transform: uppercase;
            font-size: 0.9em;
        }

        .block-content {
            padding: 1em;
        }

        .list {
            margin: 1em 0;
            padding-left: 2em;
        }

        .list-item {
            margin: 0.5em 0;
        }

        .link {
            color: #007bff;
            text-decoration: none;
        }

        .link:hover {
            text-decoration: underline;
        }

        .image {
            max-width: 100%;
            height: auto;
            border-radius: 4px;
            margin: 1em 0;
        }

        .diagnostics {
            background: #fff3cd;
            border: 1px solid #ffeaa7;
            border-radius: 8px;
            padding: 1.5em;
            margin-top: 2em;
        }

        .diagnostics h2 {
            margin-top: 0;
            color: #856404;
        }

        .diagnostic {
            margin: 1em 0;
            padding: 0.5em;
            border-radius: 4px;
        }

        .diagnostic.error {
            background: #f8d7da;
            border-left: 4px solid #dc3545;
        }

        .diagnostic.warning {
            background: #fff3cd;
            border-left: 4px solid #ffc107;
        }

        .diagnostic.info {
            background: #d1ecf1;
            border-left: 4px solid #17a2b8;
        }

        .suggestion {
            font-style: italic;
            font-size: 0.9em;
            margin-top: 0.5em;
        }
        "#
    }
}

impl Transformer for HtmlTransformer {
    fn transform(&self, document: &AST, graph: &KnowledgeGraph) -> String {
        self.generate_html(document, graph)
    }
}

/// Outline transformer that generates a structured outline
pub struct OutlineTransformer;

impl OutlineTransformer {
    pub fn new() -> Self {
        Self
    }

    fn generate_outline(&self, document: &AST) -> String {
        let mut outline = String::new();
        
        let sections = document.section_hierarchy();
        let mut last_level = 0;
        
        for section in sections {
            if let Some(level) = section.section_level() {
                // Adjust indentation
                if level > last_level {
                    for _ in last_level..level {
                        outline.push('\n');
                    }
                }
                
                let title = section.content.clone().unwrap_or_default();
                let indent = "  ".repeat(level - 1);
                outline.push_str(&format!("{}{} {}\n", indent, "#".repeat(level), title));
                
                last_level = level;
            }
        }
        
        outline
    }
}

impl Transformer for OutlineTransformer {
    fn transform(&self, document: &AST, _graph: &KnowledgeGraph) -> String {
        self.generate_outline(document)
    }
}

/// Summary transformer that generates rule-based summaries
pub struct SummaryTransformer;

impl SummaryTransformer {
    pub fn new() -> Self {
        Self
    }

    fn generate_summary(&self, document: &AST, graph: &KnowledgeGraph) -> String {
        let mut summary = String::new();
        
        // Document overview
        let sections = document.section_hierarchy();
        summary.push_str(&format!("Document Overview\n================\n\n"));
        summary.push_str(&format!("Total sections: {}\n\n", sections.len()));
        
        // Key sections
        if !sections.is_empty() {
            summary.push_str("Key Sections:\n");
            for (i, section) in sections.iter().take(5).enumerate() {
                let title = section.content.clone().unwrap_or_default();
                summary.push_str(&format!("{}. {}\n", i + 1, title));
            }
            summary.push('\n');
        }
        
        // Semantic blocks summary
        let decisions = graph.find_entities_by_type("decision");
        let assumptions = graph.find_entities_by_type("assumption");
        let todos = graph.find_entities_by_type("todo");
        
        if !decisions.is_empty() || !assumptions.is_empty() || !todos.is_empty() {
            summary.push_str("Semantic Elements:\n");
            summary.push_str(&format!("- Decisions: {}\n", decisions.len()));
            summary.push_str(&format!("- Assumptions: {}\n", assumptions.len()));
            summary.push_str(&format!("- TODOs: {}\n", todos.len()));
            summary.push('\n');
        }
        
        // Top-level outline
        summary.push_str("Structure:\n");
        for section in sections.iter().take(3) {
            if let Some(level) = section.section_level() {
                if level <= 2 {
                    let title = section.content.clone().unwrap_or_default();
                    summary.push_str(&format!("{} {}\n", "#".repeat(level), title));
                }
            }
        }
        
        summary
    }
}

impl Transformer for SummaryTransformer {
    fn transform(&self, document: &AST, graph: &KnowledgeGraph) -> String {
        self.generate_summary(document, graph)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{AST, NodeType};

    #[test]
    fn test_html_transformer_basic() {
        let mut ast = AST::new();
        let transformer = HtmlTransformer::new();
        let graph = KnowledgeGraph::new();
        
        let html = transformer.transform(&ast, &graph);
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("<html"));
        assert!(html.contains("</html>"));
    }

    #[test]
    fn test_html_escape() {
        let transformer = HtmlTransformer::new();
        let escaped = transformer.escape_html("<script>alert('xss')</script>");
        assert_eq!(escaped, "&lt;script&gt;alert(&#x27;xss&#x27;)&lt;/script&gt;");
    }

    #[test]
    fn test_anchor_generation() {
        let transformer = HtmlTransformer::new();
        let anchor = transformer.generate_anchor("Hello World & Test");
        assert_eq!(anchor, "hello-world---test");
    }

    #[test]
    fn test_outline_transformer() {
        let mut ast = AST::new();
        let transformer = OutlineTransformer::new();
        let graph = KnowledgeGraph::new();
        
        let outline = transformer.transform(&ast, &graph);
        assert!(outline.contains("Document Overview") || outline.is_empty());
    }

    #[test]
    fn test_summary_transformer() {
        let mut ast = AST::new();
        let transformer = SummaryTransformer::new();
        let graph = KnowledgeGraph::new();
        
        let summary = transformer.transform(&ast, &graph);
        assert!(summary.contains("Document Overview"));
    }
}
