//! Semantic analysis module - Multi-pass semantic engine
//! 
//! This module implements semantic passes that enrich the syntax AST
//! with meaning, relationships, and structure for knowledge graph construction.

use crate::ast::{AST, NodeId};
use crate::graph::{KnowledgeGraph, Entity, Relation, EntityId, RelationId};
use crate::diagnostics::{Diagnostic, Severity, DiagnosticCollector};
use std::collections::{HashMap, HashSet};

/// Trait for semantic analysis passes
pub trait SemanticPass {
    /// Execute this pass on the given AST and graph
    fn execute(&mut self, ast: &AST, graph: &mut KnowledgeGraph, diagnostics: &mut DiagnosticCollector) -> Result<(), SemanticError>;
    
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
        
        // Add diagnostics to the graph
        for diagnostic in diagnostics.diagnostics() {
            graph.add_diagnostic(diagnostic.clone());
        }
        
        Ok(graph)
    }

    /// Execute a specific pass
    pub fn execute_pass(
        &mut self, 
        pass_name: &str, 
        ast: &AST, 
        graph: &mut KnowledgeGraph, 
        diagnostics: &mut DiagnosticCollector
    ) -> Result<(), SemanticError> {
        for pass in &mut self.passes {
            if pass.name() == pass_name {
                return pass.execute(ast, graph, diagnostics);
            }
        }
        
        Err(SemanticError::UndefinedReference { 
            reference: format!("pass {}", pass_name), 
            line: 0 
        })
    }
}

impl Default for SemanticEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// Pass that resolves section hierarchy
pub struct SectionHierarchyPass {
    section_stack: Vec<NodeId>,
    next_section_id: usize,
}

impl SectionHierarchyPass {
    pub fn new() -> Self {
        Self {
            section_stack: Vec::new(),
            next_section_id: 1,
        }
    }

    fn resolve_section_hierarchy(&mut self, ast: &AST, graph: &mut KnowledgeGraph) -> Result<(), SemanticError> {
        // Process sections in document order
        let sections = ast.section_hierarchy();
        
        for section in sections {
            if let Some(level) = section.section_level() {
                // Find appropriate parent section
                while let Some(&last_section_id) = self.section_stack.last() {
                    if let Some(last_section) = ast.get_node(last_section_id) {
                        if let Some(last_level) = last_section.section_level() {
                            if last_level < level {
                                break; // Found parent
                            }
                        }
                    }
                    self.section_stack.pop();
                }
                
                // Create section entity
                let section_id = EntityId(format!("section_{}", self.next_section_id));
                self.next_section_id += 1;
                
                let mut entity = Entity::new(
                    section_id.clone(),
                    "section".to_string(),
                    section.content.clone().unwrap_or_default(),
                );
                
                if let Some(location) = section.location {
                    entity.set_location(location.line, location.column);
                }
                
                // Add hierarchy metadata
                entity.add_metadata("level".to_string(), level.to_string());
                
                // Add parent relationship
                if let Some(&parent_section_id) = self.section_stack.last() {
                    let parent_entity_id = EntityId(format!("section_{}", parent_section_id.0));
                    graph.add_relation(Relation::new(
                        RelationId(format!("contains_{}", section_id.0)),
                        parent_entity_id,
                        section_id.clone(),
                        "contains".to_string(),
                    ));
                }
                
                graph.add_entity(entity);
                self.section_stack.push(section.id);
            }
        }
        
        Ok(())
    }
}

impl SemanticPass for SectionHierarchyPass {
    fn execute(&mut self, ast: &AST, graph: &mut KnowledgeGraph, diagnostics: &mut DiagnosticCollector) -> Result<(), SemanticError> {
        self.resolve_section_hierarchy(ast, graph)
    }

    fn name(&self) -> &'static str {
        "SectionHierarchyPass"
    }
}

/// Pass that processes custom semantic blocks
pub struct CustomBlockPass {
    next_entity_id: usize,
}

impl CustomBlockPass {
    pub fn new() -> Self {
        Self {
            next_entity_id: 1,
        }
    }

    fn process_custom_blocks(&mut self, ast: &AST, graph: &mut KnowledgeGraph, diagnostics: &mut DiagnosticCollector) -> Result<(), SemanticError> {
        let custom_blocks: Vec<_> = ast.all_nodes()
            .values()
            .filter(|node| node.is_custom_block())
            .collect();
        
        for block in custom_blocks {
            if let Some(kind) = block.custom_block_kind() {
                let entity_id = EntityId(format!("{}_{}", kind, self.next_entity_id));
                self.next_entity_id += 1;
                
                let mut entity = Entity::new(
                    entity_id.clone(),
                    kind.to_string(),
                    block.content.clone().unwrap_or_default(),
                );
                
                if let Some(location) = block.location {
                    entity.set_location(location.line, location.column);
                }
                
                // Add block-specific metadata
                entity.add_metadata("block_type".to_string(), kind.to_string());
                
                // Validate block content based on type
                self.validate_block_content(kind, &entity, diagnostics);
                
                graph.add_entity(entity);
                
                // Link to containing section
                if let Some(parent_section_id) = ast.get_parent_section(block.id) {
                    let section_entity_id = EntityId(format!("section_{}", parent_section_id.id.0));
                    graph.add_relation(Relation::new(
                        RelationId(format!("contains_{}", entity_id.0)),
                        section_entity_id,
                        entity_id,
                        "contains".to_string(),
                    ));
                }
            }
        }
        
        Ok(())
    }

    fn validate_block_content(&self, kind: &str, entity: &Entity, diagnostics: &mut DiagnosticCollector) {
        match kind {
            "decision" => {
                if entity.content.trim().is_empty() {
                    diagnostics.add_diagnostic(Diagnostic::new(
                        Severity::Warning,
                        "Decision block appears to be empty".to_string(),
                        entity.location.map(|loc| (loc.line, loc.column)),
                        Some("Consider adding context, rationale, and impact for this decision".to_string()),
                    ));
                }
            },
            "assumption" => {
                // Check for testability indicators
                let content_lower = entity.content.to_lowercase();
                if !content_lower.contains("test") && !content_lower.contains("verify") && !content_lower.contains("validate") {
                    diagnostics.add_diagnostic(Diagnostic::new(
                        Severity::Info,
                        "Assumption may need validation strategy".to_string(),
                        entity.location.map(|loc| (loc.line, loc.column)),
                        Some("Consider how this assumption will be tested or validated".to_string()),
                    ));
                }
            },
            "constraint" => {
                // Check for measurability
                let content_lower = entity.content.to_lowercase();
                if !content_lower.contains("must") && !content_lower.contains("shall") && !content_lower.contains("required") {
                    diagnostics.add_diagnostic(Diagnostic::new(
                        Severity::Info,
                        "Constraint might be better expressed as a requirement".to_string(),
                        entity.location.map(|loc| (loc.line, loc.column)),
                        Some("Consider using stronger language like 'must' or 'shall'".to_string()),
                    ));
                }
            },
            "todo" => {
                // Check for assignability
                let content_lower = entity.content.to_lowercase();
                if !content_lower.contains("owner") && !content_lower.contains("assign") && !content_lower.contains("responsible") {
                    diagnostics.add_diagnostic(Diagnostic::new(
                        Severity::Warning,
                        "TODO item lacks ownership".to_string(),
                        entity.location.map(|loc| (loc.line, loc.column)),
                        Some("Consider assigning an owner or deadline to this TODO".to_string()),
                    ));
                }
            },
            _ => {
                // Unknown block type
                diagnostics.add_diagnostic(Diagnostic::new(
                    Severity::Info,
                    format!("Unknown custom block type: {}", kind),
                    entity.location.map(|loc| (loc.line, loc.column)),
                    Some("Consider defining this block type in documentation".to_string()),
                ));
            }
        }
    }
}

impl SemanticPass for CustomBlockPass {
    fn execute(&mut self, ast: &AST, graph: &mut KnowledgeGraph, diagnostics: &mut DiagnosticCollector) -> Result<(), SemanticError> {
        self.process_custom_blocks(ast, graph, diagnostics)
    }

    fn name(&self) -> &'static str {
        "CustomBlockPass"
    }
}

/// Pass that resolves cross-references
pub struct CrossReferencePass {
    reference_map: HashMap<String, EntityId>,
    processed_references: HashSet<String>,
}

impl CrossReferencePass {
    pub fn new() -> Self {
        Self {
            reference_map: HashMap::new(),
            processed_references: HashSet::new(),
        }
    }

    fn resolve_cross_references(&mut self, ast: &AST, graph: &mut KnowledgeGraph, diagnostics: &mut DiagnosticCollector) -> Result<(), SemanticError> {
        // First pass: collect all referenceable entities
        self.collect_references(ast, graph)?;
        
        // Second pass: resolve and link references
        self.resolve_references(ast, graph, diagnostics)?;
        
        Ok(())
    }

    fn collect_references(&mut self, ast: &AST, graph: &KnowledgeGraph) -> Result<(), SemanticError> {
        // Collect sections as reference targets
        for section in ast.section_hierarchy() {
            if let Some(title) = &section.content {
                let reference_key = self.generate_reference_key(title);
                let entity_id = EntityId(format!("section_{}", section.id.0));
                self.reference_map.insert(reference_key, entity_id);
            }
        }
        
        // Collect custom blocks as reference targets
        let custom_blocks: Vec<_> = ast.all_nodes()
            .values()
            .filter(|node| node.is_custom_block())
            .collect();
        
        for block in custom_blocks {
            if let Some(kind) = block.custom_block_kind() {
                if let Some(content) = &block.content {
                    // Use first line as reference if available
                    let first_line = content.lines().next().unwrap_or("");
                    let reference_key = self.generate_reference_key(first_line);
                    let entity_id = EntityId(format!("{}_{}", kind, block.id.0));
                    self.reference_map.insert(reference_key, entity_id);
                }
            }
        }
        
        Ok(())
    }

    fn resolve_references(&mut self, ast: &AST, graph: &mut KnowledgeGraph, diagnostics: &mut DiagnosticCollector) -> Result<(), SemanticError> {
        // Look for reference patterns in text content
        for node in ast.all_nodes().values() {
            if let Some(content) = &node.content {
                self.find_and_link_references(content, node.id, graph, diagnostics)?;
            }
        }
        
        Ok(())
    }

    fn find_and_link_references(&mut self, content: &str, source_node_id: NodeId, graph: &mut KnowledgeGraph, diagnostics: &mut DiagnosticCollector) -> Result<(), SemanticError> {
        // Simple reference pattern: [text] or @reference
        let reference_patterns = [
            (r"\[([^\]]+)\]", "bracket"),  // [Reference Text]
            (r"@(\w+)", "at"),             // @reference
            (r"#(\w+)", "hash"),           // #reference
        ];
        
        for (_pattern, _pattern_type) in &reference_patterns {
            // This is a simplified implementation
            // In a real implementation, you'd use regex for proper matching
            if content.contains('[') && content.contains(']') {
                // Extract bracket references
                let start = content.find('[').unwrap_or(0);
                let end = content.find(']').unwrap_or(content.len());
                
                if start < end {
                    let reference_text = &content[start + 1..end];
                    let reference_key = self.generate_reference_key(reference_text);
                    
                    if let Some(target_entity_id) = self.reference_map.get(&reference_key) {
                        let source_entity_id = EntityId(format!("node_{}", source_node_id.0));
                        
                        graph.add_relation(Relation::new(
                            RelationId(format!("ref_{}_{}", source_entity_id.0, target_entity_id.0)),
                            source_entity_id,
                            target_entity_id.clone(),
                            "references".to_string(),
                        ));
                        
                        self.processed_references.insert(reference_key);
                    } else {
                        // Unresolved reference
                        diagnostics.add_diagnostic(Diagnostic::new(
                            Severity::Warning,
                            format!("Unresolved reference: {}", reference_text),
                            None, // Would need location info from node
                            Some("Check if the referenced section or block exists".to_string()),
                        ));
                    }
                }
            }
        }
        
        Ok(())
    }

    fn generate_reference_key(&self, text: &str) -> String {
        text.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace())
            .collect::<String>()
            .trim()
            .replace(' ', "_")
    }
}

impl SemanticPass for CrossReferencePass {
    fn execute(&mut self, ast: &AST, graph: &mut KnowledgeGraph, diagnostics: &mut DiagnosticCollector) -> Result<(), SemanticError> {
        self.resolve_cross_references(ast, graph, diagnostics)
    }

    fn name(&self) -> &'static str {
        "CrossReferencePass"
    }
}

/// Pass that constructs symbol table
pub struct SymbolTablePass {
    symbol_table: HashMap<String, SymbolInfo>,
}

impl SymbolTablePass {
    pub fn new() -> Self {
        Self {
            symbol_table: HashMap::new(),
        }
    }

    fn construct_symbol_table(&mut self, ast: &AST, graph: &mut KnowledgeGraph) -> Result<(), SemanticError> {
        // Collect symbols from various sources
        
        // Section titles
        for section in ast.section_hierarchy() {
            if let Some(title) = &section.content {
                self.add_symbol(title, "section", section.id, graph);
            }
        }
        
        // Custom block identifiers
        for block in ast.find_custom_blocks("") {
            if let Some(kind) = block.custom_block_kind() {
                if let Some(content) = &block.content {
                    // Extract potential symbols from content
                    self.extract_symbols_from_content(content, kind, block.id, graph);
                }
            }
        }
        
        // Links and references
        for node in ast.nodes_in_order() {
            if let Some(content) = &node.content {
                self.extract_symbols_from_text(content, node.id, graph);
            }
        }
        
        Ok(())
    }

    fn add_symbol(&mut self, name: &str, symbol_type: &str, node_id: NodeId, graph: &mut KnowledgeGraph) {
        let symbol_info = SymbolInfo {
            name: name.to_string(),
            symbol_type: symbol_type.to_string(),
            node_id,
            definition_count: 1,
            reference_count: 0,
        };
        
        self.symbol_table.insert(name.to_string(), symbol_info);
        
        // Add symbol entity to graph
        let entity_id = EntityId(format!("symbol_{}", name.to_lowercase().replace(' ', "_")));
        let mut entity = Entity::new(
            entity_id,
            "symbol".to_string(),
            name.to_string(),
        );
        
        entity.add_metadata("symbol_type".to_string(), symbol_type.to_string());
        entity.add_metadata("node_id".to_string(), node_id.0.to_string());
        
        graph.add_entity(entity);
    }

    fn extract_symbols_from_content(&mut self, content: &str, block_type: &str, node_id: NodeId, graph: &mut KnowledgeGraph) {
        // Extract potential symbols based on block type
        match block_type {
            "decision" => {
                // Look for decision identifiers like "DEC-001"
                if let Some(decision_id) = self.extract_decision_id(content) {
                    self.add_symbol(&decision_id, "decision_id", node_id, graph);
                }
            },
            "assumption" => {
                // Look for assumption identifiers
                if let Some(assumption_id) = self.extract_assumption_id(content) {
                    self.add_symbol(&assumption_id, "assumption_id", node_id, graph);
                }
            },
            _ => {}
        }
    }

    fn extract_symbols_from_text(&mut self, content: &str, node_id: NodeId, graph: &mut KnowledgeGraph) {
        // Look for code identifiers, function names, etc.
        // This is a simplified implementation
        let words: Vec<&str> = content.split_whitespace().collect();
        
        for word in words {
            if word.len() > 3 && word.chars().all(|c| c.is_alphanumeric() || c == '_') {
                // Potential identifier
                if word.chars().next().unwrap().is_ascii_uppercase() || word.contains('_') {
                    self.add_symbol(word, "identifier", node_id, graph);
                }
            }
        }
    }

    fn extract_decision_id(&self, content: &str) -> Option<String> {
        // Look for patterns like "DEC-001", "Decision-001", etc.
        let words: Vec<&str> = content.split_whitespace().collect();
        
        for word in words {
            if word.to_uppercase().starts_with("DEC-") && word.len() > 4 {
                return Some(word.to_string());
            }
        }
        
        None
    }

    fn extract_assumption_id(&self, content: &str) -> Option<String> {
        // Look for patterns like "ASS-001", "Assumption-001", etc.
        let words: Vec<&str> = content.split_whitespace().collect();
        
        for word in words {
            if word.to_uppercase().starts_with("ASS-") && word.len() > 4 {
                return Some(word.to_string());
            }
        }
        
        None
    }
}

impl SemanticPass for SymbolTablePass {
    fn execute(&mut self, ast: &AST, graph: &mut KnowledgeGraph, _diagnostics: &mut DiagnosticCollector) -> Result<(), SemanticError> {
        self.construct_symbol_table(ast, graph)
    }

    fn name(&self) -> &'static str {
        "SymbolTablePass"
    }
}

/// Information about a symbol
#[derive(Debug, Clone)]
struct SymbolInfo {
    name: String,
    symbol_type: String,
    node_id: NodeId,
    definition_count: usize,
    reference_count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{AST, NodeType};

    #[test]
    fn test_section_hierarchy_pass() {
        let mut ast = AST::new();
        let mut graph = KnowledgeGraph::new();
        let mut diagnostics = DiagnosticCollector::new();
        
        // Add test sections
        let section1 = ast.add_child_node(ast.root_id(), NodeType::Section { level: 1 }, Some("Section 1".to_string()));
        let section2 = ast.add_child_node(section1, NodeType::Section { level: 2 }, Some("Subsection 1.1".to_string()));
        
        let mut pass = SectionHierarchyPass::new();
        let result = pass.execute(&ast, &mut graph, &mut diagnostics);
        
        assert!(result.is_ok());
        
        let sections = graph.find_entities_by_type("section");
        assert_eq!(sections.len(), 2);
    }

    #[test]
    fn test_custom_block_pass() {
        let mut ast = AST::new();
        let mut graph = KnowledgeGraph::new();
        let mut diagnostics = DiagnosticCollector::new();
        
        // Add test custom block
        ast.add_child_node(
            ast.root_id(),
            NodeType::CustomBlock { kind: "decision".to_string() },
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
        ast.add_child_node(ast.root_id(), NodeType::Section { level: 1 }, Some("Test Section".to_string()));
        
        let result = engine.analyze(&ast);
        assert!(result.is_ok());
        
        let graph = result.unwrap();
        let sections = graph.find_entities_by_type("section");
        assert_eq!(sections.len(), 1);
    }
}
