//! Diagnostics and reflection module - Provides critique and analysis of documents
//!
//! This module implements diagnostic collection and reflection passes that
//! analyze document quality, structure, and semantic coherence.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Severity levels for diagnostics
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Severity::Error => write!(f, "error"),
            Severity::Warning => write!(f, "warning"),
            Severity::Info => write!(f, "info"),
        }
    }
}

impl Severity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

/// A diagnostic message with location and optional suggestion
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
    pub location: Option<(usize, usize)>, // (line, column)
    pub suggestion: Option<String>,
    pub code: Option<String>, // Diagnostic code for categorization
    pub tags: Vec<String>,
}

impl Diagnostic {
    pub fn new(
        severity: Severity,
        message: String,
        location: Option<(usize, usize)>,
        suggestion: Option<String>,
    ) -> Self {
        Self {
            severity,
            message,
            location,
            suggestion,
            code: None,
            tags: Vec::new(),
        }
    }

    pub fn with_code(mut self, code: String) -> Self {
        self.code = Some(code);
        self
    }

    pub fn with_tag(mut self, tag: String) -> Self {
        self.tags.push(tag);
        self
    }

    pub fn error(message: String) -> Self {
        Self::new(Severity::Error, message, None, None)
    }

    pub fn warning(message: String) -> Self {
        Self::new(Severity::Warning, message, None, None)
    }

    pub fn info(message: String) -> Self {
        Self::new(Severity::Info, message, None, None)
    }

    pub fn at_location(mut self, line: usize, column: usize) -> Self {
        self.location = Some((line, column));
        self
    }

    pub fn with_suggestion(mut self, suggestion: String) -> Self {
        self.suggestion = Some(suggestion);
        self
    }

    /// Check if this diagnostic has a specific tag
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.contains(&tag.to_string())
    }

    /// Get a formatted string representation
    pub fn format(&self) -> String {
        let mut result = format!("{}: {}", self.severity.as_str(), self.message);

        if let Some((line, column)) = self.location {
            result.push_str(&format!(" (at line {}, column {})", line, column));
        }

        if let Some(suggestion) = &self.suggestion {
            result.push_str(&format!("\n  Suggestion: {}", suggestion));
        }

        result
    }
}

/// Collector for diagnostics during processing
pub struct DiagnosticCollector {
    diagnostics: Vec<Diagnostic>,
    error_count: usize,
    warning_count: usize,
    info_count: usize,
}

impl DiagnosticCollector {
    pub fn new() -> Self {
        Self {
            diagnostics: Vec::new(),
            error_count: 0,
            warning_count: 0,
            info_count: 0,
        }
    }

    pub fn add_diagnostic(&mut self, diagnostic: Diagnostic) {
        match diagnostic.severity {
            Severity::Error => self.error_count += 1,
            Severity::Warning => self.warning_count += 1,
            Severity::Info => self.info_count += 1,
        }

        self.diagnostics.push(diagnostic);
    }

    pub fn add_error(
        &mut self,
        message: String,
        location: Option<(usize, usize)>,
        suggestion: Option<String>,
    ) {
        self.add_diagnostic(Diagnostic::new(
            Severity::Error,
            message,
            location,
            suggestion,
        ));
    }

    pub fn add_warning(
        &mut self,
        message: String,
        location: Option<(usize, usize)>,
        suggestion: Option<String>,
    ) {
        self.add_diagnostic(Diagnostic::new(
            Severity::Warning,
            message,
            location,
            suggestion,
        ));
    }

    pub fn add_info(
        &mut self,
        message: String,
        location: Option<(usize, usize)>,
        suggestion: Option<String>,
    ) {
        self.add_diagnostic(Diagnostic::new(
            Severity::Info,
            message,
            location,
            suggestion,
        ));
    }

    pub fn diagnostics(&self) -> &Vec<Diagnostic> {
        &self.diagnostics
    }

    pub fn into_diagnostics(self) -> Vec<Diagnostic> {
        self.diagnostics
    }

    pub fn error_count(&self) -> usize {
        self.error_count
    }

    pub fn warning_count(&self) -> usize {
        self.warning_count
    }

    pub fn info_count(&self) -> usize {
        self.info_count
    }

    pub fn total_count(&self) -> usize {
        self.diagnostics.len()
    }

    pub fn has_errors(&self) -> bool {
        self.error_count > 0
    }

    pub fn has_warnings(&self) -> bool {
        self.warning_count > 0
    }

    /// Get diagnostics by severity
    pub fn by_severity(&self, severity: Severity) -> Vec<&Diagnostic> {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == severity)
            .collect()
    }

    /// Get diagnostics by tag
    pub fn by_tag(&self, tag: &str) -> Vec<&Diagnostic> {
        self.diagnostics.iter().filter(|d| d.has_tag(tag)).collect()
    }

    /// Clear all diagnostics
    pub fn clear(&mut self) {
        self.diagnostics.clear();
        self.error_count = 0;
        self.warning_count = 0;
        self.info_count = 0;
    }

    /// Merge with another diagnostic collector
    pub fn merge(&mut self, other: DiagnosticCollector) {
        for diagnostic in other.diagnostics {
            self.add_diagnostic(diagnostic);
        }
    }
}

impl Default for DiagnosticCollector {
    fn default() -> Self {
        Self::new()
    }
}

/// Reflection pass that analyzes document quality and structure
pub struct ReflectionPass {
    rules: Vec<Box<dyn ReflectionRule>>,
}

impl ReflectionPass {
    pub fn new() -> Self {
        let rules: Vec<Box<dyn ReflectionRule>> = vec![
            Box::new(SectionStructureRule::new()),
            Box::new(ContentLengthRule::new()),
            Box::new(LinkValidationRule::new()),
            Box::new(TodoCompletenessRule::new()),
            Box::new(DecisionQualityRule::new()),
            Box::new(DocumentCoherenceRule::new()),
        ];

        Self { rules }
    }

    pub fn add_rule(&mut self, rule: Box<dyn ReflectionRule>) {
        self.rules.push(rule);
    }

    pub fn analyze(
        &self,
        ast: &crate::ast::AST,
        graph: &crate::graph::KnowledgeGraph,
    ) -> Vec<Diagnostic> {
        let mut collector = DiagnosticCollector::new();

        for rule in &self.rules {
            rule.check(ast, graph, &mut collector);
        }

        collector.into_diagnostics()
    }
}

impl Default for ReflectionPass {
    fn default() -> Self {
        Self::new()
    }
}

/// Trait for reflection rules
pub trait ReflectionRule {
    fn check(
        &self,
        ast: &crate::ast::AST,
        graph: &crate::graph::KnowledgeGraph,
        diagnostics: &mut DiagnosticCollector,
    );
}

/// Rule that checks section structure
pub struct SectionStructureRule {
    max_section_depth: usize,
    min_content_length: usize,
}

impl Default for SectionStructureRule {
    fn default() -> Self {
        Self::new()
    }
}

impl SectionStructureRule {
    pub fn new() -> Self {
        Self {
            max_section_depth: 6,
            min_content_length: 10,
        }
    }
}

impl ReflectionRule for SectionStructureRule {
    fn check(
        &self,
        ast: &crate::ast::AST,
        _graph: &crate::graph::KnowledgeGraph,
        diagnostics: &mut DiagnosticCollector,
    ) {
        let sections = ast.section_hierarchy();

        // Check for missing heading levels
        let mut last_level = 0;
        for section in &sections {
            if let Some(level) = section.section_level() {
                if level > last_level + 1 {
                    diagnostics.add_warning(
                        format!(
                            "Skipped heading level: jumped from {} to {}",
                            last_level, level
                        ),
                        section.location.map(|loc| (loc.line, loc.column)),
                        Some(
                            "Consider adding intermediate headings for better structure"
                                .to_string(),
                        ),
                    );
                }
                last_level = level;
            }
        }

        // Check section depth
        for section in &sections {
            if let Some(level) = section.section_level() {
                if level > self.max_section_depth {
                    diagnostics.add_warning(
                        format!("Section level {} is very deep", level),
                        section.location.map(|loc| (loc.line, loc.column)),
                        Some("Consider restructuring to reduce nesting depth".to_string()),
                    );
                }
            }
        }

        // Check for empty sections
        for section in &sections {
            if let Some(content) = &section.content {
                if content.trim().len() < self.min_content_length {
                    diagnostics.add_info(
                        "Section title is very short".to_string(),
                        section.location.map(|loc| (loc.line, loc.column)),
                        Some("Consider using a more descriptive title".to_string()),
                    );
                }
            }
        }
    }
}

/// Rule that checks content length and quality
pub struct ContentLengthRule {
    max_paragraph_length: usize,
    min_section_content: usize,
}

impl Default for ContentLengthRule {
    fn default() -> Self {
        Self::new()
    }
}

impl ContentLengthRule {
    pub fn new() -> Self {
        Self {
            max_paragraph_length: 500,
            min_section_content: 50,
        }
    }
}

impl ReflectionRule for ContentLengthRule {
    fn check(
        &self,
        ast: &crate::ast::AST,
        _graph: &crate::graph::KnowledgeGraph,
        diagnostics: &mut DiagnosticCollector,
    ) {
        // Check paragraph lengths
        let paragraphs = ast.find_nodes_by_type(&crate::ast::NodeType::Paragraph);
        for paragraph in paragraphs {
            let text = paragraph.text_content(ast);
            if text.len() > self.max_paragraph_length {
                diagnostics.add_warning(
                    "Paragraph is very long".to_string(),
                    paragraph.location.map(|loc| (loc.line, loc.column)),
                    Some("Consider breaking this into shorter paragraphs".to_string()),
                );
            }
        }

        // Check section content
        let sections = ast.section_hierarchy();
        for section in sections {
            let content = section.text_content(ast);
            if content.len() < self.min_section_content {
                diagnostics.add_info(
                    "Section has very little content".to_string(),
                    section.location.map(|loc| (loc.line, loc.column)),
                    Some(
                        "Consider adding more detail or combining with another section".to_string(),
                    ),
                );
            }
        }
    }
}

/// Rule that validates links and references
pub struct LinkValidationRule;

impl Default for LinkValidationRule {
    fn default() -> Self {
        Self::new()
    }
}

impl LinkValidationRule {
    pub fn new() -> Self {
        Self
    }
}

impl ReflectionRule for LinkValidationRule {
    fn check(
        &self,
        _ast: &crate::ast::AST,
        graph: &crate::graph::KnowledgeGraph,
        diagnostics: &mut DiagnosticCollector,
    ) {
        // Parsed broken links have no target and therefore no graph edge.
        for diagnostic in graph.diagnostics() {
            if diagnostic.code.as_deref() == Some("broken-anchor") {
                diagnostics.add_diagnostic(diagnostic.clone());
            }
        }
        for relation in graph.find_relations_by_type("references") {
            if graph.get_entity(&relation.to).is_none() {
                diagnostics.add_error(
                    "Reference points to non-existent entity".into(),
                    graph
                        .get_entity(&relation.from)
                        .and_then(|source| source.location)
                        .map(|loc| (loc.line, loc.column)),
                    Some("Check that all referenced sections and blocks exist".into()),
                );
            }
        }
    }
}

/// Rule that checks TODO completeness
pub struct TodoCompletenessRule;

impl Default for TodoCompletenessRule {
    fn default() -> Self {
        Self::new()
    }
}

impl TodoCompletenessRule {
    pub fn new() -> Self {
        Self
    }
}

impl ReflectionRule for TodoCompletenessRule {
    fn check(
        &self,
        ast: &crate::ast::AST,
        _graph: &crate::graph::KnowledgeGraph,
        diagnostics: &mut DiagnosticCollector,
    ) {
        let todos = ast.find_custom_blocks("todo");

        for todo in todos {
            if let Some(content) = &todo.content {
                let content_lower = content.to_lowercase();
                let fields = crate::semantic::block_metadata(content);
                // Check for missing ownership
                if !fields.contains_key("owner") {
                    diagnostics.add_warning(
                        "TODO item lacks ownership information".to_string(),
                        todo.location.map(|loc| (loc.line, loc.column)),
                        Some("Consider assigning an owner to this TODO".to_string()),
                    );
                }

                // Check for missing deadline
                if !fields.contains_key("deadline") {
                    diagnostics.add_info(
                        "TODO item lacks deadline".to_string(),
                        todo.location.map(|loc| (loc.line, loc.column)),
                        Some("Consider adding a deadline for better tracking".to_string()),
                    );
                }

                // Check for vague descriptions
                let vague_words = ["fix", "implement", "add", "update", "check"];
                for word in &vague_words {
                    if content_lower.starts_with(word) {
                        diagnostics.add_info(
                            "TODO description could be more specific".to_string(),
                            todo.location.map(|loc| (loc.line, loc.column)),
                            Some(
                                "Consider adding more specific details about what needs to be done"
                                    .to_string(),
                            ),
                        );
                        break;
                    }
                }
            }
        }
    }
}

/// Rule that checks decision quality
pub struct DecisionQualityRule;

impl Default for DecisionQualityRule {
    fn default() -> Self {
        Self::new()
    }
}

impl DecisionQualityRule {
    pub fn new() -> Self {
        Self
    }
}

impl ReflectionRule for DecisionQualityRule {
    fn check(
        &self,
        ast: &crate::ast::AST,
        _graph: &crate::graph::KnowledgeGraph,
        diagnostics: &mut DiagnosticCollector,
    ) {
        let decisions = ast.find_custom_blocks("decision");

        for decision in decisions {
            if let Some(content) = &decision.content {
                let content_lower = content.to_lowercase();

                // Check for rationale
                if !content_lower.contains("because")
                    && !content_lower.contains("reason")
                    && !content_lower.contains("since")
                    && !content_lower.contains("due to")
                {
                    diagnostics.add_info(
                        "Decision lacks clear rationale".to_string(),
                        decision.location.map(|loc| (loc.line, loc.column)),
                        Some("Consider adding the reasoning behind this decision".to_string()),
                    );
                }

                // Check for impact assessment
                if !content_lower.contains("impact")
                    && !content_lower.contains("affect")
                    && !content_lower.contains("result")
                {
                    diagnostics.add_info(
                        "Decision lacks impact assessment".to_string(),
                        decision.location.map(|loc| (loc.line, loc.column)),
                        Some("Consider documenting the impact of this decision".to_string()),
                    );
                }

                // Check for alternatives considered
                if !content_lower.contains("alternative")
                    && !content_lower.contains("option")
                    && !content_lower.contains("instead")
                {
                    diagnostics.add_info(
                        "Decision doesn't mention alternatives".to_string(),
                        decision.location.map(|loc| (loc.line, loc.column)),
                        Some("Consider documenting alternatives that were considered".to_string()),
                    );
                }
            }
        }
    }
}

/// Rule that checks overall document coherence
pub struct DocumentCoherenceRule {
    max_todo_ratio: f64,
    min_decision_ratio: f64,
}

impl Default for DocumentCoherenceRule {
    fn default() -> Self {
        Self::new()
    }
}

impl DocumentCoherenceRule {
    pub fn new() -> Self {
        Self {
            max_todo_ratio: 0.3,      // Max 30% TODOs
            min_decision_ratio: 0.05, // Min 5% decisions
        }
    }
}

impl ReflectionRule for DocumentCoherenceRule {
    fn check(
        &self,
        _ast: &crate::ast::AST,
        graph: &crate::graph::KnowledgeGraph,
        diagnostics: &mut DiagnosticCollector,
    ) {
        let stats = graph.stats();

        if stats.total_entities > 0 {
            let todo_ratio = stats.todos as f64 / stats.total_entities as f64;
            let decision_ratio = stats.decisions as f64 / stats.total_entities as f64;

            if todo_ratio > self.max_todo_ratio {
                diagnostics.add_warning(
                    format!("High ratio of TODO items: {:.1}%", todo_ratio * 100.0),
                    None,
                    Some("Consider addressing some TODOs or moving them to a separate tracking system".to_string()),
                );
            }

            if decision_ratio < self.min_decision_ratio && stats.sections > 5 {
                diagnostics.add_info(
                    "Document has few recorded decisions".to_string(),
                    None,
                    Some("Consider documenting key architectural or design decisions".to_string()),
                );
            }
        }

        // Check for disconnected components
        if stats.connected_components > 1 {
            diagnostics.add_warning(
                format!(
                    "Document has {} disconnected sections",
                    stats.connected_components
                ),
                None,
                Some(
                    "Consider adding cross-references to improve document connectivity".to_string(),
                ),
            );
        }
    }
}

/// Diagnostic summary
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticSummary {
    pub total_diagnostics: usize,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    #[serde(serialize_with = "crate::graph::serialize_sorted")]
    pub categories: HashMap<String, usize>,
    #[serde(serialize_with = "crate::graph::serialize_sorted")]
    pub severity_distribution: HashMap<String, usize>,
}

impl DiagnosticSummary {
    pub fn from_diagnostics(diagnostics: &[Diagnostic]) -> Self {
        let mut summary = Self {
            total_diagnostics: diagnostics.len(),
            error_count: 0,
            warning_count: 0,
            info_count: 0,
            categories: HashMap::new(),
            severity_distribution: HashMap::new(),
        };

        for diagnostic in diagnostics {
            // Count by severity
            match diagnostic.severity {
                Severity::Error => {
                    summary.error_count += 1;
                    *summary
                        .severity_distribution
                        .entry("error".to_string())
                        .or_insert(0) += 1;
                }
                Severity::Warning => {
                    summary.warning_count += 1;
                    *summary
                        .severity_distribution
                        .entry("warning".to_string())
                        .or_insert(0) += 1;
                }
                Severity::Info => {
                    summary.info_count += 1;
                    *summary
                        .severity_distribution
                        .entry("info".to_string())
                        .or_insert(0) += 1;
                }
            }

            // Count by tags (categories)
            for tag in &diagnostic.tags {
                *summary.categories.entry(tag.clone()).or_insert(0) += 1;
            }
        }

        summary
    }

    pub fn has_issues(&self) -> bool {
        self.total_diagnostics > 0
    }

    pub fn has_errors(&self) -> bool {
        self.error_count > 0
    }

    pub fn has_warnings(&self) -> bool {
        self.warning_count > 0
    }

    /// Get overall health score (0-100)
    pub fn health_score(&self) -> f64 {
        if self.total_diagnostics == 0 {
            return 100.0;
        }

        let error_weight = 10.0;
        let warning_weight = 3.0;
        let info_weight = 1.0;

        let weighted_score = self.error_count as f64 * error_weight
            + self.warning_count as f64 * warning_weight
            + self.info_count as f64 * info_weight;

        let max_possible_score = self.total_diagnostics as f64 * error_weight;

        (1.0 - (weighted_score / max_possible_score)) * 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{NodeType, AST};

    #[test]
    fn test_diagnostic_creation() {
        let diagnostic = Diagnostic::error("Test error".to_string())
            .at_location(10, 5)
            .with_suggestion("Fix this".to_string())
            .with_code("E001".to_string());

        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(diagnostic.message, "Test error");
        assert_eq!(diagnostic.location, Some((10, 5)));
        assert_eq!(diagnostic.suggestion, Some("Fix this".to_string()));
        assert_eq!(diagnostic.code, Some("E001".to_string()));
    }

    #[test]
    fn test_diagnostic_collector() {
        let mut collector = DiagnosticCollector::new();

        collector.add_error("Error 1".to_string(), Some((1, 1)), None);
        collector.add_warning("Warning 1".to_string(), Some((2, 1)), None);
        collector.add_info("Info 1".to_string(), Some((3, 1)), None);

        assert_eq!(collector.total_count(), 3);
        assert_eq!(collector.error_count(), 1);
        assert_eq!(collector.warning_count(), 1);
        assert_eq!(collector.info_count(), 1);
        assert!(collector.has_errors());
        assert!(collector.has_warnings());
    }

    #[test]
    fn test_section_structure_rule() {
        let mut ast = AST::new();
        let graph = crate::graph::KnowledgeGraph::new();
        let mut diagnostics = DiagnosticCollector::new();

        // Add sections with skipped level
        ast.add_child_node(
            ast.root_id(),
            NodeType::Section { level: 1 },
            Some("Section 1".to_string()),
        );
        ast.add_child_node(
            ast.root_id(),
            NodeType::Section { level: 3 },
            Some("Section 3".to_string()),
        );

        let rule = SectionStructureRule::new();
        rule.check(&ast, &graph, &mut diagnostics);

        assert!(diagnostics.has_warnings());
    }

    #[test]
    fn test_reflection_pass() {
        let mut ast = AST::new();
        let graph = crate::graph::KnowledgeGraph::new();

        // Add test content
        ast.add_child_node(
            ast.root_id(),
            NodeType::Section { level: 1 },
            Some("Test".to_string()),
        );

        let reflection = ReflectionPass::new();
        let diagnostics = reflection.analyze(&ast, &graph);

        // Should have some diagnostics from the rules
        assert!(!diagnostics.is_empty());
    }

    #[test]
    fn test_diagnostic_summary() {
        let diagnostics = vec![
            Diagnostic::error("Error".to_string()),
            Diagnostic::warning("Warning".to_string()),
            Diagnostic::info("Info".to_string()),
        ];

        let summary = DiagnosticSummary::from_diagnostics(&diagnostics);

        assert_eq!(summary.total_diagnostics, 3);
        assert_eq!(summary.error_count, 1);
        assert_eq!(summary.warning_count, 1);
        assert_eq!(summary.info_count, 1);
        assert!(summary.has_issues());
        assert!(summary.has_errors());

        let score = summary.health_score();
        assert!((0.0..=100.0).contains(&score));
    }
}
