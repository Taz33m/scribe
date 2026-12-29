//! Abstract Syntax Tree (AST) module
//!
//! Defines the structure of parsed documents with explicit node ownership
//! and stable node IDs for reference tracking.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Unique identifier for nodes in the AST
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeId(pub usize);

impl NodeId {
    pub fn new(id: usize) -> Self {
        Self(id)
    }
}

/// Types of nodes in the AST
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum NodeType {
    /// Root document node
    Document,

    /// Section/heading with level
    Section {
        level: usize,
    },

    /// Paragraph containing inline elements
    Paragraph,

    /// Block elements
    CodeBlock {
        language: Option<String>,
    },
    QuoteBlock,
    Rule,
    List {
        ordered: bool,
    },
    ListItem,

    /// Custom semantic blocks
    CustomBlock {
        kind: String,
    },

    /// Inline elements
    Text,
    Emphasis,
    Strong,
    CodeInline,
    HardBreak,
    Link {
        url: String,
        title: Option<String>,
    },
    Image {
        url: String,
        alt: String,
        title: Option<String>,
    },

    /// Metadata
    Metadata {
        key: String,
        value: String,
    },
}

/// A node in the AST with explicit ownership
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub node_type: NodeType,
    pub content: Option<String>,
    pub location: Option<Location>,
    pub children: Vec<NodeId>,
    pub parent: Option<NodeId>,
}

impl Node {
    pub fn new(id: NodeId, node_type: NodeType, content: Option<String>) -> Self {
        Self {
            id,
            node_type,
            content,
            location: None,
            children: Vec::new(),
            parent: None,
        }
    }

    pub fn with_location(mut self, location: Location) -> Self {
        self.location = Some(location);
        self
    }

    pub fn add_child(&mut self, child_id: NodeId) {
        self.children.push(child_id);
    }

    pub fn set_parent(&mut self, parent_id: NodeId) {
        self.parent = Some(parent_id);
    }

    /// Get the text content of this node and all its children
    pub fn text_content(&self, ast: &AST) -> String {
        // The content of an ordered list stores its starting number.
        let mut result = if matches!(self.node_type, NodeType::List { .. }) {
            String::new()
        } else {
            self.content.clone().unwrap_or_default()
        };

        for &child_id in &self.children {
            if let Some(child) = ast.get_node(child_id) {
                result.push_str(&child.text_content(ast));
            }
        }

        result
    }

    /// Check if this node is a section/heading
    pub fn is_section(&self) -> bool {
        matches!(self.node_type, NodeType::Section { .. })
    }

    /// Get the section level if this is a section
    pub fn section_level(&self) -> Option<usize> {
        match &self.node_type {
            NodeType::Section { level } => Some(*level),
            _ => None,
        }
    }

    /// Check if this node is a custom block
    pub fn is_custom_block(&self) -> bool {
        matches!(self.node_type, NodeType::CustomBlock { .. })
    }

    /// Get the custom block kind if this is a custom block
    pub fn custom_block_kind(&self) -> Option<&str> {
        match &self.node_type {
            NodeType::CustomBlock { kind } => Some(kind),
            _ => None,
        }
    }
}

/// Source location information
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Location {
    pub line: usize,
    pub column: usize,
}

impl Location {
    pub fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

/// The complete AST for a document
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AST {
    nodes: HashMap<NodeId, Node>,
    root_id: NodeId,
    next_id: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) syntax_errors: Vec<(Location, String)>,
}

impl Default for AST {
    fn default() -> Self {
        Self::new()
    }
}

impl AST {
    /// Recoverable syntax errors, ordered by source location.
    pub fn syntax_errors(&self) -> &[(Location, String)] {
        &self.syntax_errors
    }

    /// Create a new empty AST
    pub fn new() -> Self {
        let mut ast = Self {
            nodes: HashMap::new(),
            root_id: NodeId(0),
            next_id: 1,
            syntax_errors: Vec::new(),
        };

        // Create root document node
        let root = Node::new(ast.root_id, NodeType::Document, None);
        ast.nodes.insert(ast.root_id, root);

        ast
    }

    /// Get the root node ID
    pub fn root_id(&self) -> NodeId {
        self.root_id
    }

    /// Get all nodes (public method for semantic analysis)
    pub fn all_nodes(&self) -> &HashMap<NodeId, Node> {
        &self.nodes
    }

    /// Get a node by ID
    pub fn get_node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(&id)
    }

    /// Get a mutable node by ID
    pub fn get_node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes.get_mut(&id)
    }

    /// Add a new node to the AST
    pub fn add_node(&mut self, node_type: NodeType, content: Option<String>) -> NodeId {
        let id = NodeId(self.next_id);
        self.next_id += 1;

        let node = Node::new(id, node_type, content);
        self.nodes.insert(id, node);

        id
    }

    /// Add a node as a child of another node
    pub fn add_child_node(
        &mut self,
        parent_id: NodeId,
        node_type: NodeType,
        content: Option<String>,
    ) -> NodeId {
        let child_id = self.add_node(node_type, content);

        // Set up parent-child relationship
        if let Some(parent) = self.get_node_mut(parent_id) {
            parent.add_child(child_id);
        }

        if let Some(child) = self.get_node_mut(child_id) {
            child.set_parent(parent_id);
        }

        child_id
    }

    /// Remove a node from the AST
    pub fn remove_node(&mut self, id: NodeId) -> Option<Node> {
        let node = self.nodes.remove(&id)?;

        // Remove from parent's children
        if let Some(parent_id) = node.parent {
            if let Some(parent) = self.get_node_mut(parent_id) {
                parent.children.retain(|&child_id| child_id != id);
            }
        }

        // Remove all descendants
        for &child_id in &node.children {
            self.remove_node(child_id);
        }

        Some(node)
    }

    /// Return matching nodes in document order. An unspecified code language
    /// matches code blocks in any language, including unlabelled blocks.
    pub fn find_nodes_by_type(&self, node_type: &NodeType) -> Vec<&Node> {
        self.nodes_in_order()
            .into_iter()
            .filter(|node| {
                &node.node_type == node_type
                    || matches!(
                        (node_type, &node.node_type),
                        (
                            NodeType::CodeBlock { language: None },
                            NodeType::CodeBlock { .. }
                        )
                    )
            })
            .collect()
    }

    /// Get all custom blocks of a specific kind.
    pub fn find_custom_blocks(&self, kind: &str) -> Vec<&Node> {
        self.nodes_in_order()
            .into_iter()
            .filter(|node| node.custom_block_kind() == Some(kind))
            .collect()
    }

    /// Get all sections at a specific level.
    pub fn find_sections_at_level(&self, level: usize) -> Vec<&Node> {
        self.nodes_in_order()
            .into_iter()
            .filter(|node| node.section_level() == Some(level))
            .collect()
    }

    /// Get the section hierarchy in document order.
    pub fn section_hierarchy(&self) -> Vec<&Node> {
        self.nodes_in_order()
            .into_iter()
            .filter(|node| node.is_section())
            .collect()
    }

    /// Return the nearest ancestor section, excluding the node itself.
    pub fn get_parent_section(&self, node_id: NodeId) -> Option<&Node> {
        self.ancestors(node_id)
            .skip(1)
            .find(|node| node.is_section())
    }

    // Bound the walk even when inspecting an invalid, cyclic AST.
    fn ancestors(&self, id: NodeId) -> impl Iterator<Item = &Node> {
        std::iter::successors(self.get_node(id), |node| self.get_node(node.parent?))
            .take(self.nodes.len())
    }

    /// Get all nodes in document order (pre-order traversal)
    pub fn nodes_in_order(&self) -> Vec<&Node> {
        let mut result = Vec::new();
        self.collect_nodes_in_order(self.root_id, &mut result);
        result
    }

    fn collect_nodes_in_order<'a>(&'a self, node_id: NodeId, result: &mut Vec<&'a Node>) {
        if let Some(node) = self.get_node(node_id) {
            result.push(node);

            for &child_id in &node.children {
                self.collect_nodes_in_order(child_id, result);
            }
        }
    }

    /// Validate the AST structure
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();

        // Check that all parent-child relationships are mutual
        for (&node_id, node) in &self.nodes {
            // Check parent relationship
            if let Some(parent_id) = node.parent {
                if let Some(parent) = self.get_node(parent_id) {
                    if !parent.children.contains(&node_id) {
                        errors.push(format!(
                            "Node {} has parent {} but parent doesn't list it as child",
                            node_id.0, parent_id.0
                        ));
                    }
                } else {
                    errors.push(format!(
                        "Node {} has non-existent parent {}",
                        node_id.0, parent_id.0
                    ));
                }
            }

            // Check child relationships
            for &child_id in &node.children {
                if let Some(child) = self.get_node(child_id) {
                    if child.parent != Some(node_id) {
                        errors.push(format!(
                            "Node {} lists child {} but child doesn't have it as parent",
                            node_id.0, child_id.0
                        ));
                    }
                } else {
                    errors.push(format!(
                        "Node {} has non-existent child {}",
                        node_id.0, child_id.0
                    ));
                }
            }
        }

        // Check for cycles
        let mut visited = std::collections::HashSet::new();
        let mut stack = std::collections::HashSet::new();

        for &node_id in self.nodes.keys() {
            if !visited.contains(&node_id) {
                if let Some(cycle) = self.detect_cycle(node_id, &mut visited, &mut stack) {
                    errors.push(format!("Cycle detected: {}", cycle));
                }
            }
        }

        errors
    }

    fn detect_cycle(
        &self,
        node_id: NodeId,
        visited: &mut std::collections::HashSet<NodeId>,
        stack: &mut std::collections::HashSet<NodeId>,
    ) -> Option<String> {
        if stack.contains(&node_id) {
            return Some(format!("Node {}", node_id.0));
        }

        if visited.contains(&node_id) {
            return None;
        }

        visited.insert(node_id);
        stack.insert(node_id);

        if let Some(node) = self.get_node(node_id) {
            for &child_id in &node.children {
                if let Some(cycle) = self.detect_cycle(child_id, visited, stack) {
                    return Some(format!("{} -> {}", node_id.0, cycle));
                }
            }
        }

        stack.remove(&node_id);
        None
    }

    /// Get statistics about the AST
    pub fn stats(&self) -> ASTStats {
        let mut stats = ASTStats::default();

        for node in self.nodes.values() {
            stats.total_nodes += 1;

            match &node.node_type {
                NodeType::Document => stats.documents += 1,
                NodeType::Section { .. } => stats.sections += 1,
                NodeType::Paragraph => stats.paragraphs += 1,
                NodeType::CodeBlock { .. } => stats.code_blocks += 1,
                NodeType::List { .. } => stats.lists += 1,
                NodeType::ListItem => stats.list_items += 1,
                NodeType::CustomBlock { .. } => stats.custom_blocks += 1,
                NodeType::Text => stats.text_nodes += 1,
                NodeType::Link { .. } => stats.links += 1,
                NodeType::Image { .. } => stats.images += 1,
                _ => {}
            }

            if node.children.is_empty() {
                stats.leaf_nodes += 1;
            }

            stats.max_depth = stats.max_depth.max(self.ancestors(node.id).count());
        }

        stats
    }
}

/// Statistics about the AST
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ASTStats {
    pub total_nodes: usize,
    pub documents: usize,
    pub sections: usize,
    pub paragraphs: usize,
    pub code_blocks: usize,
    pub lists: usize,
    pub list_items: usize,
    pub custom_blocks: usize,
    pub text_nodes: usize,
    pub links: usize,
    pub images: usize,
    pub leaf_nodes: usize,
    pub max_depth: usize,
}

/// A document represents the complete parsed structure
pub type Document = AST;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ast_creation() {
        let ast = AST::new();
        assert_eq!(ast.root_id(), NodeId(0));
        assert_eq!(ast.nodes.len(), 1);
    }

    #[test]
    fn test_add_child_node() {
        let mut ast = AST::new();
        let child_id = ast.add_child_node(ast.root_id(), NodeType::Text, Some("Hello".to_string()));

        let root = ast.get_node(ast.root_id()).unwrap();
        assert_eq!(root.children, vec![child_id]);

        let child = ast.get_node(child_id).unwrap();
        assert_eq!(child.parent, Some(ast.root_id()));
        assert_eq!(child.content, Some("Hello".to_string()));
    }

    #[test]
    fn test_section_hierarchy() {
        let mut ast = AST::new();

        let section1 = ast.add_child_node(
            ast.root_id(),
            NodeType::Section { level: 1 },
            Some("Section 1".to_string()),
        );
        let _section2 = ast.add_child_node(
            ast.root_id(),
            NodeType::Section { level: 1 },
            Some("Section 2".to_string()),
        );
        let _subsection = ast.add_child_node(
            section1,
            NodeType::Section { level: 2 },
            Some("Subsection".to_string()),
        );

        let sections = ast.section_hierarchy();
        assert_eq!(sections.len(), 3);

        let level1_sections = ast.find_sections_at_level(1);
        assert_eq!(level1_sections.len(), 2);

        let level2_sections = ast.find_sections_at_level(2);
        assert_eq!(level2_sections.len(), 1);
    }

    #[test]
    fn test_custom_blocks() {
        let mut ast = AST::new();

        let decision = ast.add_child_node(
            ast.root_id(),
            NodeType::CustomBlock {
                kind: "decision".to_string(),
            },
            Some("Decision content".to_string()),
        );

        let decisions = ast.find_custom_blocks("decision");
        assert_eq!(decisions.len(), 1);
        assert_eq!(decisions[0].id, decision);
    }

    #[test]
    fn test_ast_validation() {
        let mut ast = AST::new();
        let child_id = ast.add_child_node(ast.root_id(), NodeType::Text, Some("Hello".to_string()));

        let errors = ast.validate();
        assert!(errors.is_empty());

        // Break the parent-child relationship to test validation
        if let Some(child) = ast.get_node_mut(child_id) {
            child.parent = Some(NodeId(999));
        }

        let errors = ast.validate();
        assert!(!errors.is_empty());
    }

    #[test]
    fn test_ast_stats() {
        let mut ast = AST::new();

        ast.add_child_node(
            ast.root_id(),
            NodeType::Section { level: 1 },
            Some("Section".to_string()),
        );
        ast.add_child_node(ast.root_id(), NodeType::Paragraph, None);
        ast.add_child_node(ast.root_id(), NodeType::Text, Some("Text".to_string()));

        let stats = ast.stats();
        assert_eq!(stats.total_nodes, 4); // Root + 3 children
        assert_eq!(stats.sections, 1);
        assert_eq!(stats.paragraphs, 1);
        assert_eq!(stats.text_nodes, 1);
    }
}
