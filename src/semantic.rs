//! Semantic analysis module - Multi-pass semantic engine
//!
//! This module implements semantic passes that enrich the syntax AST
//! with meaning, relationships, and structure for knowledge graph construction.

use crate::ast::{Node, NodeId, NodeType, AST};
use crate::diagnostics::{Diagnostic, DiagnosticCollector, Severity};
use crate::graph::{Entity, EntityId, KnowledgeGraph, Relation, RelationId};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Trait for semantic analysis passes
pub trait SemanticPass {
    /// Execute this pass on the given AST and graph
    fn execute(
        &mut self,
        ast: &AST,
        graph: &mut KnowledgeGraph,
        diagnostics: &mut DiagnosticCollector,
    ) -> Result<(), SemanticError>;

    /// Get the name of this pass
    fn name(&self) -> &'static str;
}

#[derive(thiserror::Error, Debug)]
pub enum SemanticError {
    #[error("Invalid section hierarchy at line {line}")]
    InvalidSectionHierarchy { line: usize },

    #[error("Circular reference detected: {path}")]
    CircularReference { path: String },

    #[error("Undefined reference: {reference} at line {line}")]
    UndefinedReference { reference: String, line: usize },

    #[error("Duplicate entity ID: {id}")]
    DuplicateEntityId { id: String },
}

/// Multi-pass semantic analysis engine
pub struct SemanticEngine {
    passes: Vec<Box<dyn SemanticPass>>,
}

impl SemanticEngine {
    /// Create a new semantic engine with default passes
    pub fn new() -> Self {
        let passes: Vec<Box<dyn SemanticPass>> = vec![
            Box::new(SectionHierarchyPass::new()),
            Box::new(CustomBlockPass::new()),
            Box::new(CrossReferencePass::new()),
            Box::new(SymbolTablePass::new()),
        ];

        Self { passes }
    }

    /// Add a custom semantic pass
    pub fn add_pass(&mut self, pass: Box<dyn SemanticPass>) {
        self.passes.push(pass);
    }

    /// Execute all semantic passes
    pub fn analyze(&mut self, ast: &AST) -> Result<KnowledgeGraph, SemanticError> {
        let mut graph = KnowledgeGraph::new();
        let mut diagnostics = DiagnosticCollector::new();

        for pass in &mut self.passes {
            pass.execute(ast, &mut graph, &mut diagnostics)?;
        }

        for (location, message) in ast.syntax_errors() {
            diagnostics.add_diagnostic(
                Diagnostic::error(message.clone())
                    .at_location(location.line, location.column)
                    .with_code("syntax".into()),
            );
        }

        let mut messages = diagnostics.into_diagnostics();
        messages.sort_by_key(|d| d.location);
        for diagnostic in messages {
            graph.add_diagnostic(diagnostic);
        }
        Ok(graph)
    }

    /// Execute a specific pass
    pub fn execute_pass(
        &mut self,
        pass_name: &str,
        ast: &AST,
        graph: &mut KnowledgeGraph,
        diagnostics: &mut DiagnosticCollector,
    ) -> Result<(), SemanticError> {
        for pass in &mut self.passes {
            if pass.name() == pass_name {
                return pass.execute(ast, graph, diagnostics);
            }
        }

        Err(SemanticError::UndefinedReference {
            reference: format!("pass {}", pass_name),
            line: 0,
        })
    }
}

impl Default for SemanticEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// Allocate unique heading IDs in source order, including when a literal
/// "foo-1" follows two "foo" headings.
#[derive(Default)]
pub(crate) struct Slugs {
    used: HashSet<String>,
    next: HashMap<String, usize>,
}

impl Slugs {
    pub(crate) fn reserve(&mut self, base: String) -> String {
        let mut anchor = base.clone();
        let suffix = self.next.entry(base.clone()).or_insert(1);
        while !self.used.insert(anchor.clone()) {
            anchor = format!("{base}-{suffix}");
            *suffix += 1;
        }
        anchor
    }

    pub(crate) fn heading(&mut self, title: &str) -> String {
        let base = title
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace() || matches!(c, '-' | '_'))
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("-");
        self.reserve(if base.is_empty() {
            "section".into()
        } else {
            base
        })
    }
}

pub fn section_anchors(ast: &AST) -> HashMap<NodeId, String> {
    let mut slugs = Slugs::default();
    ast.section_hierarchy()
        .into_iter()
        .map(|section| {
            (
                section.id,
                slugs.heading(section.content.as_deref().unwrap_or_default()),
            )
        })
        .collect()
}

fn node_id(kind: &str, id: NodeId) -> EntityId {
    EntityId(format!("{}_{}", kind, id.0))
}

fn node_entity(kind: &str, node: &Node) -> Entity {
    let mut entity = Entity::new(
        node_id(kind, node.id),
        kind.into(),
        node.content.clone().unwrap_or_default(),
    );
    if let Some(loc) = node.location {
        entity.set_location(loc.line, loc.column);
    }
    entity
}

fn add_child(graph: &mut KnowledgeGraph, parent: EntityId, child: EntityId) {
    graph.add_relation(Relation::new(
        RelationId(format!("contains_{}", child.0)),
        parent,
        child,
        "contains".into(),
    ));
}

#[derive(Default)]
pub struct SectionHierarchyPass;

impl SectionHierarchyPass {
    pub fn new() -> Self {
        Self
    }
}

impl SemanticPass for SectionHierarchyPass {
    fn execute(
        &mut self,
        ast: &AST,
        graph: &mut KnowledgeGraph,
        diagnostics: &mut DiagnosticCollector,
    ) -> Result<(), SemanticError> {
        let mut anchors = section_anchors(ast);
        let mut last_level = 0;
        for section in ast.section_hierarchy() {
            let mut entity = node_entity("section", section);
            let level = section.section_level().unwrap();
            if last_level != 0 && level > last_level + 1 {
                diagnostics.add_warning(
                    format!("Skipped heading level: jumped from {last_level} to {level}"),
                    section.location.map(|loc| (loc.line, loc.column)),
                    Some("Add an intermediate heading or adjust the heading level.".into()),
                );
            }
            last_level = level;
            entity.add_metadata("level".into(), level.to_string());
            entity.add_metadata("anchor".into(), anchors.remove(&section.id).unwrap());
            if let Some(parent) = ast.get_parent_section(section.id) {
                add_child(graph, node_id("section", parent.id), entity.id.clone());
            }
            graph.add_entity(entity);
        }
        Ok(())
    }

    fn name(&self) -> &'static str {
        "SectionHierarchyPass"
    }
}

/// Extract explicit block fields, keeping the original body intact for rendering and search.
pub(crate) fn block_metadata(body: &str) -> HashMap<String, String> {
    let mut metadata = HashMap::new();
    for line in body.lines() {
        let Some((field, value)) = line.split_once(':') else {
            continue;
        };
        let key = match field.trim().to_ascii_lowercase().as_str() {
            "owner" | "assignee" | "assigned to" => "owner",
            "deadline" | "due" | "due date" => "deadline",
            "priority" => "priority",
            "status" => "status",
            _ => continue,
        };
        if !value.trim().is_empty() {
            metadata.insert(key.into(), value.trim().into());
        }
    }
    metadata
}

#[derive(Default)]
pub struct CustomBlockPass;

impl CustomBlockPass {
    pub fn new() -> Self {
        Self
    }
}

impl SemanticPass for CustomBlockPass {
    fn execute(
        &mut self,
        ast: &AST,
        graph: &mut KnowledgeGraph,
        diagnostics: &mut DiagnosticCollector,
    ) -> Result<(), SemanticError> {
        for block in ast.nodes_in_order() {
            let Some(kind) = block.custom_block_kind() else {
                continue;
            };
            // A custom block must never masquerade as a structural node.
            let record_kind = match kind {
                "section" | "reference" | "document" | "symbol" => format!("block:{kind}"),
                _ => kind.to_owned(),
            };
            let mut entity = node_entity(&record_kind, block);
            entity.metadata = block_metadata(&entity.content);
            entity.add_metadata("block_type".into(), kind.into());
            let location = block.location.map(|loc| (loc.line, loc.column));
            match kind {
                "todo" if !entity.has_metadata("owner") => diagnostics.add_diagnostic(
                    Diagnostic::new(
                        Severity::Warning,
                        "TODO has no owner".into(),
                        location,
                        Some("Add an Owner: @name line to the TODO.".into()),
                    )
                    .with_code("missing-owner".into()),
                ),
                "decision" if entity.content.trim().is_empty() => diagnostics.add_warning(
                    "Decision block is empty".into(),
                    location,
                    Some("Describe the choice and its rationale.".into()),
                ),
                "assumption" => {
                    let text = entity.content.to_lowercase();
                    if !["test", "verify", "validate"]
                        .iter()
                        .any(|term| text.contains(term))
                    {
                        diagnostics.add_info(
                            "Assumption has no validation plan".into(),
                            location,
                            Some("Describe how to test or verify this assumption.".into()),
                        );
                    }
                }
                _ => {}
            }
            if let Some(parent) = ast.get_parent_section(block.id) {
                add_child(graph, node_id("section", parent.id), entity.id.clone());
            }
            graph.add_entity(entity);
        }
        Ok(())
    }

    fn name(&self) -> &'static str {
        "CustomBlockPass"
    }
}

/// Only links parsed by the Markdown parser participate in reference resolution.
/// Text in fenced code, inline code, and ordinary square brackets stays literal.
#[derive(Default)]
pub struct CrossReferencePass;

impl CrossReferencePass {
    pub fn new() -> Self {
        Self
    }
}

impl SemanticPass for CrossReferencePass {
    fn execute(
        &mut self,
        ast: &AST,
        graph: &mut KnowledgeGraph,
        diagnostics: &mut DiagnosticCollector,
    ) -> Result<(), SemanticError> {
        let targets: BTreeMap<_, _> = graph
            .find_entities_by_type("section")
            .into_iter()
            .filter_map(|section| {
                Some((section.get_metadata("anchor")?.clone(), section.id.clone()))
            })
            .collect();
        for link in ast.nodes_in_order() {
            let NodeType::Link { url, .. } = &link.node_type else {
                continue;
            };
            let target = if let Some(fragment) = url.strip_prefix('#').filter(|s| !s.is_empty()) {
                let decoded = percent_encoding::percent_decode_str(fragment).decode_utf8();
                let fragment = decoded.as_deref().unwrap_or(fragment);
                let Some(target) = targets.get(fragment) else {
                    // Suggest a completion only if exactly one heading matches
                    // the full prefix. Ordered lookup avoids rescanning every
                    // heading for every broken link.
                    let prefix = format!("{fragment}-");
                    let mut candidates = targets
                        .range(prefix.clone()..)
                        .take_while(|(anchor, _)| anchor.starts_with(&prefix));
                    let hint = match (candidates.next(), candidates.next()) {
                        (Some((anchor, id)), None) => {
                            let heading = &graph.get_entity(id).unwrap().content;
                            format!("Use #{anchor} to link to “{heading}”.")
                        }
                        _ => "Use the fragment ID of an existing heading.".into(),
                    };
                    diagnostics.add_diagnostic(
                        Diagnostic::new(
                            Severity::Warning,
                            format!("Broken local link: {url}"),
                            link.location.map(|loc| (loc.line, loc.column)),
                            Some(hint),
                        )
                        .with_code("broken-anchor".into()),
                    );
                    continue;
                };
                target.clone()
            } else {
                let mut reference = node_entity("reference", link);
                reference.add_metadata("url".into(), url.clone());
                let id = reference.id.clone();
                graph.add_entity(reference);
                id
            };
            let source = match ast.get_parent_section(link.id) {
                Some(section) => node_id("section", section.id),
                None => {
                    let id = node_id("document", ast.root_id());
                    if graph.get_entity(&id).is_none() {
                        graph.add_entity(Entity::new(id.clone(), "document".into(), String::new()));
                    }
                    id
                }
            };
            let mut relation = Relation::new(
                RelationId(format!("ref_{}", link.id.0)),
                source,
                target,
                "references".into(),
            );
            relation.add_metadata("url".into(), url.clone());
            relation.add_metadata("label".into(), link.content.clone().unwrap_or_default());
            if let Some(loc) = link.location {
                relation.add_metadata("line".into(), loc.line.to_string());
                relation.add_metadata("column".into(), loc.column.to_string());
            }
            graph.add_relation(relation);
        }
        Ok(())
    }

    fn name(&self) -> &'static str {
        "CrossReferencePass"
    }
}

/// Index explicit decision and assumption identifiers. Ordinary capitalized
/// words and duplicate copies of section titles do not define symbols.
#[derive(Default)]
pub struct SymbolTablePass;

impl SymbolTablePass {
    pub fn new() -> Self {
        Self
    }
}

impl SemanticPass for SymbolTablePass {
    fn execute(
        &mut self,
        ast: &AST,
        graph: &mut KnowledgeGraph,
        _diagnostics: &mut DiagnosticCollector,
    ) -> Result<(), SemanticError> {
        for block in ast.nodes_in_order() {
            let Some(kind) = block.custom_block_kind() else {
                continue;
            };
            let prefix = match kind {
                "decision" => "DEC-",
                "assumption" => "ASS-",
                _ => continue,
            };
            let body = block.content.as_deref().unwrap_or_default();
            let Some(name) = body
                .split(|c: char| !c.is_alphanumeric() && c != '-')
                .find(|word| {
                    word.len() > prefix.len() && word.to_ascii_uppercase().starts_with(prefix)
                })
            else {
                continue;
            };
            let mut symbol = node_entity("symbol", block);
            symbol.content = name.into();
            symbol.add_metadata("symbol_type".into(), format!("{kind}_id"));
            symbol.add_metadata("node_id".into(), block.id.0.to_string());
            add_child(graph, node_id(kind, block.id), symbol.id.clone());
            graph.add_entity(symbol);
        }
        Ok(())
    }

    fn name(&self) -> &'static str {
        "SymbolTablePass"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{NodeType, AST};

    #[test]
    fn test_section_hierarchy_pass() {
        let mut ast = AST::new();
        let mut graph = KnowledgeGraph::new();
        let mut diagnostics = DiagnosticCollector::new();

        // Add test sections
        let section1 = ast.add_child_node(
            ast.root_id(),
            NodeType::Section { level: 1 },
            Some("Section 1".to_string()),
        );
        let section2 = ast.add_child_node(
            section1,
            NodeType::Section { level: 2 },
            Some("Subsection 1.1".to_string()),
        );

        let mut pass = SectionHierarchyPass::new();
        let result = pass.execute(&ast, &mut graph, &mut diagnostics);

        assert!(result.is_ok());

        let sections = graph.find_entities_by_type("section");
        assert_eq!(sections.len(), 2);
        let contains = graph.find_relations_by_type("contains");
        assert_eq!(contains.len(), 1);
        assert_eq!(contains[0].from, node_id("section", section1));
        assert_eq!(contains[0].to, node_id("section", section2));
    }

    #[test]
    fn test_custom_block_pass() {
        let mut ast = AST::new();
        let mut graph = KnowledgeGraph::new();
        let mut diagnostics = DiagnosticCollector::new();

        // Add test custom block
        ast.add_child_node(
            ast.root_id(),
            NodeType::CustomBlock {
                kind: "decision".to_string(),
            },
            Some("This is a decision".to_string()),
        );

        let mut pass = CustomBlockPass::new();
        let result = pass.execute(&ast, &mut graph, &mut diagnostics);

        assert!(result.is_ok());

        let decisions = graph.find_entities_by_type("decision");
        assert_eq!(decisions.len(), 1);
    }

    #[test]
    fn test_semantic_engine() {
        let mut ast = AST::new();
        let mut engine = SemanticEngine::new();

        // Add test content
        ast.add_child_node(
            ast.root_id(),
            NodeType::Section { level: 1 },
            Some("Test Section".to_string()),
        );

        let result = engine.analyze(&ast);
        assert!(result.is_ok());

        let graph = result.unwrap();
        let sections = graph.find_entities_by_type("section");
        assert_eq!(sections.len(), 1);
    }
}
