//! Knowledge graph module - Represents semantic relationships across the document
//! 
//! This module provides a graph-based representation of document semantics,
//! enabling queries, analysis, and transformations based on meaning rather than syntax.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use crate::diagnostics::Diagnostic;

/// Unique identifier for entities in the knowledge graph
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EntityId(pub String);

impl EntityId {
    pub fn new(id: String) -> Self {
        Self(id)
    }
}

/// Unique identifier for relations in the knowledge graph
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RelationId(pub String);

impl RelationId {
    pub fn new(id: String) -> Self {
        Self(id)
    }
}

/// Types of entities in the knowledge graph
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EntityType {
    Section,
    Decision,
    Assumption,
    Constraint,
    Todo,
    Symbol,
    Reference,
    Custom(String),
}

impl EntityType {
    pub fn as_str(&self) -> &str {
        match self {
            EntityType::Section => "section",
            EntityType::Decision => "decision",
            EntityType::Assumption => "assumption",
            EntityType::Constraint => "constraint",
            EntityType::Todo => "todo",
            EntityType::Symbol => "symbol",
            EntityType::Reference => "reference",
            EntityType::Custom(name) => name,
        }
    }
}

/// An entity in the knowledge graph
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entity {
    pub id: EntityId,
    pub entity_type: EntityType,
    pub content: String,
    pub metadata: HashMap<String, String>,
    pub location: Option<Location>,
}

impl Entity {
    pub fn new(id: EntityId, entity_type: String, content: String) -> Self {
        let entity_type = match entity_type.as_str() {
            "section" => EntityType::Section,
            "decision" => EntityType::Decision,
            "assumption" => EntityType::Assumption,
            "constraint" => EntityType::Constraint,
            "todo" => EntityType::Todo,
            "symbol" => EntityType::Symbol,
            "reference" => EntityType::Reference,
            _ => EntityType::Custom(entity_type),
        };
        
        Self {
            id,
            entity_type,
            content,
            metadata: HashMap::new(),
            location: None,
        }
    }

    pub fn set_location(&mut self, line: usize, column: usize) {
        self.location = Some(Location { line, column });
    }

    pub fn add_metadata(&mut self, key: String, value: String) {
        self.metadata.insert(key, value);
    }

    pub fn get_metadata(&self, key: &str) -> Option<&String> {
        self.metadata.get(key)
    }

    pub fn has_metadata(&self, key: &str) -> bool {
        self.metadata.contains_key(key)
    }

    /// Get the entity type as a string
    pub fn type_string(&self) -> &str {
        self.entity_type.as_str()
    }

    /// Check if this entity is of a specific type
    pub fn is_type(&self, entity_type: &str) -> bool {
        self.type_string() == entity_type
    }

    /// Get all metadata keys
    pub fn metadata_keys(&self) -> Vec<&String> {
        self.metadata.keys().collect()
    }

    /// Get content preview (first N characters)
    pub fn content_preview(&self, max_length: usize) -> String {
        if self.content.len() <= max_length {
            self.content.clone()
        } else {
            format!("{}...", &self.content[..max_length])
        }
    }

    /// Count words in content
    pub fn word_count(&self) -> usize {
        self.content.split_whitespace().count()
    }

    /// Check if content contains a specific term
    pub fn contains_term(&self, term: &str) -> bool {
        self.content.to_lowercase().contains(&term.to_lowercase())
    }
}

/// Types of relations between entities
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RelationType {
    Contains,
    References,
    DependsOn,
    Affects,
    Precedes,
    Follows,
    Custom(String),
}

impl RelationType {
    pub fn as_str(&self) -> &str {
        match self {
            RelationType::Contains => "contains",
            RelationType::References => "references",
            RelationType::DependsOn => "depends_on",
            RelationType::Affects => "affects",
            RelationType::Precedes => "precedes",
            RelationType::Follows => "follows",
            RelationType::Custom(name) => name,
        }
    }
}

/// A relation between two entities
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Relation {
    pub id: RelationId,
    pub from: EntityId,
    pub to: EntityId,
    pub relation_type: RelationType,
    pub metadata: HashMap<String, String>,
}

impl Relation {
    pub fn new(id: RelationId, from: EntityId, to: EntityId, relation_type: String) -> Self {
        let relation_type = match relation_type.as_str() {
            "contains" => RelationType::Contains,
            "references" => RelationType::References,
            "depends_on" => RelationType::DependsOn,
            "affects" => RelationType::Affects,
            "precedes" => RelationType::Precedes,
            "follows" => RelationType::Follows,
            _ => RelationType::Custom(relation_type),
        };
        
        Self {
            id,
            from,
            to,
            relation_type,
            metadata: HashMap::new(),
        }
    }

    pub fn add_metadata(&mut self, key: String, value: String) {
        self.metadata.insert(key, value);
    }

    pub fn get_metadata(&self, key: &str) -> Option<&String> {
        self.metadata.get(key)
    }

    pub fn type_string(&self) -> &str {
        self.relation_type.as_str()
    }

    /// Check if this relation is of a specific type
    pub fn is_type(&self, relation_type: &str) -> bool {
        self.type_string() == relation_type
    }
}

/// Location information for entities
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

/// Knowledge graph representing semantic relationships
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeGraph {
    entities: HashMap<EntityId, Entity>,
    relations: HashMap<RelationId, Relation>,
    diagnostics: Vec<Diagnostic>,
    entity_index: HashMap<String, Vec<EntityId>>, // Type-based index
    relation_index: HashMap<String, Vec<RelationId>>, // Type-based index
}

impl KnowledgeGraph {
    /// Create a new empty knowledge graph
    pub fn new() -> Self {
        Self {
            entities: HashMap::new(),
            relations: HashMap::new(),
            diagnostics: Vec::new(),
            entity_index: HashMap::new(),
            relation_index: HashMap::new(),
        }
    }

    /// Add an entity to the graph
    pub fn add_entity(&mut self, entity: Entity) {
        let entity_type = entity.type_string().to_string();
        
        // Add to type index
        self.entity_index.entry(entity_type.clone()).or_insert_with(Vec::new).push(entity.id.clone());
        
        // Add entity
        self.entities.insert(entity.id.clone(), entity);
    }

    /// Add a relation to the graph
    pub fn add_relation(&mut self, relation: Relation) {
        let relation_type = relation.type_string().to_string();
        
        // Add to type index
        self.relation_index.entry(relation_type.clone()).or_insert_with(Vec::new).push(relation.id.clone());
        
        // Add relation
        self.relations.insert(relation.id.clone(), relation);
    }

    /// Get an entity by ID
    pub fn get_entity(&self, id: &EntityId) -> Option<&Entity> {
        self.entities.get(id)
    }

    /// Get a mutable entity by ID
    pub fn get_entity_mut(&mut self, id: &EntityId) -> Option<&mut Entity> {
        self.entities.get_mut(id)
    }

    /// Get a relation by ID
    pub fn get_relation(&self, id: &RelationId) -> Option<&Relation> {
        self.relations.get(id)
    }

    /// Get all entities
    pub fn entities(&self) -> impl Iterator<Item = &Entity> {
        self.entities.values()
    }

    /// Get all relations
    pub fn relations(&self) -> impl Iterator<Item = &Relation> {
        self.relations.values()
    }

    /// Find entities by type
    pub fn find_entities_by_type(&self, entity_type: &str) -> Vec<&Entity> {
        self.entity_index
            .get(entity_type)
            .map(|ids| ids.iter().filter_map(|id| self.entities.get(id)).collect())
            .unwrap_or_default()
    }

    /// Find relations by type
    pub fn find_relations_by_type(&self, relation_type: &str) -> Vec<&Relation> {
        self.relation_index
            .get(relation_type)
            .map(|ids| ids.iter().filter_map(|id| self.relations.get(id)).collect())
            .unwrap_or_default()
    }

    /// Find relations where an entity is the source
    pub fn find_outgoing_relations(&self, entity_id: &EntityId) -> Vec<&Relation> {
        self.relations
            .values()
            .filter(|rel| &rel.from == entity_id)
            .collect()
    }

    /// Find relations where an entity is the target
    pub fn find_incoming_relations(&self, entity_id: &EntityId) -> Vec<&Relation> {
        self.relations
            .values()
            .filter(|rel| &rel.to == entity_id)
            .collect()
    }

    /// Find related entities (both incoming and outgoing)
    pub fn find_related_entities(&self, entity_id: &EntityId) -> Vec<&Entity> {
        let mut related_ids = HashSet::new();
        
        // Outgoing relations
        for relation in self.find_outgoing_relations(entity_id) {
            related_ids.insert(&relation.to);
        }
        
        // Incoming relations
        for relation in self.find_incoming_relations(entity_id) {
            related_ids.insert(&relation.from);
        }
        
        related_ids
            .iter()
            .filter_map(|id| self.entities.get(id))
            .collect()
    }

    /// Find entities that contain a specific term
    pub fn find_entities_by_term(&self, term: &str) -> Vec<&Entity> {
        self.entities
            .values()
            .filter(|entity| entity.contains_term(term))
            .collect()
    }

    /// Find entities in a specific location range
    pub fn find_entities_by_location(&self, start_line: usize, end_line: usize) -> Vec<&Entity> {
        self.entities
            .values()
            .filter(|entity| {
                if let Some(location) = entity.location {
                    location.line >= start_line && location.line <= end_line
                } else {
                    false
                }
            })
            .collect()
    }

    /// Get the path between two entities (if one exists)
    pub fn find_path(&self, from: &EntityId, to: &EntityId) -> Option<Vec<EntityId>> {
        let mut visited = HashSet::new();
        let mut path = Vec::new();
        
        if self.dfs_path(from, to, &mut visited, &mut path) {
            Some(path)
        } else {
            None
        }
    }

    fn dfs_path(
        &self,
        current: &EntityId,
        target: &EntityId,
        visited: &mut HashSet<EntityId>,
        path: &mut Vec<EntityId>,
    ) -> bool {
        if visited.contains(current) {
            return false;
        }
        
        visited.insert(current.clone());
        path.push(current.clone());
        
        if current == target {
            return true;
        }
        
        // Check outgoing relations
        for relation in self.find_outgoing_relations(current) {
            if self.dfs_path(&relation.to, target, visited, path) {
                return true;
            }
        }
        
        path.pop();
        false
    }

    /// Check for cycles in the graph
    pub fn detect_cycles(&self) -> Vec<Vec<EntityId>> {
        let mut cycles = Vec::new();
        let mut visited = HashSet::new();
        let mut recursion_stack = HashSet::new();
        let mut path = Vec::new();
        
        for entity_id in self.entities.keys() {
            if !visited.contains(entity_id) {
                if let Some(cycle) = self.detect_cycle_dfs(
                    entity_id,
                    &mut visited,
                    &mut recursion_stack,
                    &mut path,
                ) {
                    cycles.push(cycle);
                }
            }
        }
        
        cycles
    }

    fn detect_cycle_dfs(
        &self,
        entity_id: &EntityId,
        visited: &mut HashSet<EntityId>,
        recursion_stack: &mut HashSet<EntityId>,
        path: &mut Vec<EntityId>,
    ) -> Option<Vec<EntityId>> {
        visited.insert(entity_id.clone());
        recursion_stack.insert(entity_id.clone());
        path.push(entity_id.clone());
        
        for relation in self.find_outgoing_relations(entity_id) {
            if !visited.contains(&relation.to) {
                if let Some(cycle) = self.detect_cycle_dfs(
                    &relation.to,
                    visited,
                    recursion_stack,
                    path,
                ) {
                    return Some(cycle);
                }
            } else if recursion_stack.contains(&relation.to) {
                // Found a cycle
                let cycle_start = path.iter().position(|id| id == &relation.to).unwrap();
                return Some(path[cycle_start..].to_vec());
            }
        }
        
        recursion_stack.remove(entity_id);
        path.pop();
        None
    }

    /// Add a diagnostic to the graph
    pub fn add_diagnostic(&mut self, diagnostic: Diagnostic) {
        self.diagnostics.push(diagnostic);
    }

    /// Get all diagnostics
    pub fn diagnostics(&self) -> &Vec<Diagnostic> {
        &self.diagnostics
    }

    /// Get statistics about the graph
    pub fn stats(&self) -> GraphStats {
        let mut stats = GraphStats::default();
        
        stats.total_entities = self.entities.len();
        stats.total_relations = self.relations.len();
        stats.total_diagnostics = self.diagnostics.len();
        
        // Count by type
        for (entity_type, ids) in &self.entity_index {
            match entity_type.as_str() {
                "section" => stats.sections = ids.len(),
                "decision" => stats.decisions = ids.len(),
                "assumption" => stats.assumptions = ids.len(),
                "constraint" => stats.constraints = ids.len(),
                "todo" => stats.todos = ids.len(),
                _ => {}
            }
        }
        
        // Calculate connectivity
        let mut connected_components = 0;
        let mut visited = HashSet::new();
        
        for entity_id in self.entities.keys() {
            if !visited.contains(entity_id) {
                connected_components += 1;
                self.mark_connected_component(entity_id, &mut visited);
            }
        }
        
        stats.connected_components = connected_components;
        
        stats
    }

    fn mark_connected_component(&self, entity_id: &EntityId, visited: &mut HashSet<EntityId>) {
        if visited.contains(entity_id) {
            return;
        }
        
        visited.insert(entity_id.clone());
        
        // Visit all related entities
        for related_id in self.find_related_entities(entity_id).iter().map(|e| &e.id) {
            self.mark_connected_component(related_id, visited);
        }
    }

    /// Validate the graph structure
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        
        // Check for dangling relations
        for relation in self.relations.values() {
            if !self.entities.contains_key(&relation.from) {
                errors.push(format!(
                    "Relation {} references non-existent source entity {}",
                    relation.id.0, relation.from.0
                ));
            }
            
            if !self.entities.contains_key(&relation.to) {
                errors.push(format!(
                    "Relation {} references non-existent target entity {}",
                    relation.id.0, relation.to.0
                ));
            }
        }
        
        // Check for cycles
        let cycles = self.detect_cycles();
        if !cycles.is_empty() {
            errors.push(format!("Found {} cycles in the graph", cycles.len()));
        }
        
        errors
    }

    /// Export graph to DOT format for visualization
    pub fn to_dot(&self) -> String {
        let mut dot = String::new();
        dot.push_str("digraph knowledge_graph {\n");
        dot.push_str("    rankdir=TB;\n");
        dot.push_str("    node [shape=box, style=filled];\n\n");
        
        // Add entities
        for entity in self.entities.values() {
            let label = format!("{}\\n{}", entity.type_string(), entity.content_preview(30));
            let color = match entity.entity_type {
                EntityType::Section => "lightblue",
                EntityType::Decision => "lightgreen",
                EntityType::Assumption => "lightyellow",
                EntityType::Constraint => "lightcoral",
                EntityType::Todo => "lightgray",
                _ => "white",
            };
            
            dot.push_str(&format!(
                "    \"{}\" [label=\"{}\", fillcolor={}];\n",
                entity.id.0, label, color
            ));
        }
        
        dot.push_str("\n");
        
        // Add relations
        for relation in self.relations.values() {
            let color = match relation.relation_type {
                RelationType::Contains => "blue",
                RelationType::References => "green",
                RelationType::DependsOn => "red",
                RelationType::Affects => "orange",
                _ => "black",
            };
            
            dot.push_str(&format!(
                "    \"{}\" -> \"{}\" [label=\"{}\", color={}];\n",
                relation.from.0, relation.to.0, relation.type_string(), color
            ));
        }
        
        dot.push_str("}\n");
        dot
    }
}

impl Default for KnowledgeGraph {
    fn default() -> Self {
        Self::new()
    }
}

/// Statistics about the knowledge graph
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct GraphStats {
    pub total_entities: usize,
    pub total_relations: usize,
    pub total_diagnostics: usize,
    pub sections: usize,
    pub decisions: usize,
    pub assumptions: usize,
    pub constraints: usize,
    pub todos: usize,
    pub connected_components: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entity_creation() {
        let entity = Entity::new(
            EntityId("test".to_string()),
            "section".to_string(),
            "Test Section".to_string(),
        );
        
        assert_eq!(entity.id.0, "test");
        assert_eq!(entity.type_string(), "section");
        assert_eq!(entity.content, "Test Section");
    }

    #[test]
    fn test_knowledge_graph_basic_operations() {
        let mut graph = KnowledgeGraph::new();
        
        let entity = Entity::new(
            EntityId("section1".to_string()),
            "section".to_string(),
            "Section 1".to_string(),
        );
        
        graph.add_entity(entity);
        
        assert_eq!(graph.entities().count(), 1);
        
        let sections = graph.find_entities_by_type("section");
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].content, "Section 1");
    }

    #[test]
    fn test_relations() {
        let mut graph = KnowledgeGraph::new();
        
        let entity1 = Entity::new(
            EntityId("section1".to_string()),
            "section".to_string(),
            "Section 1".to_string(),
        );
        
        let entity2 = Entity::new(
            EntityId("section2".to_string()),
            "section".to_string(),
            "Section 2".to_string(),
        );
        
        graph.add_entity(entity1);
        graph.add_entity(entity2);
        
        let relation = Relation::new(
            RelationId("rel1".to_string()),
            EntityId("section1".to_string()),
            EntityId("section2".to_string()),
            "contains".to_string(),
        );
        
        graph.add_relation(relation);
        
        assert_eq!(graph.relations().count(), 1);
        
        let contains_relations = graph.find_relations_by_type("contains");
        assert_eq!(contains_relations.len(), 1);
    }

    #[test]
    fn test_related_entities() {
        let mut graph = KnowledgeGraph::new();
        
        let entity1 = Entity::new(
            EntityId("section1".to_string()),
            "section".to_string(),
            "Section 1".to_string(),
        );
        
        let entity2 = Entity::new(
            EntityId("section2".to_string()),
            "section".to_string(),
            "Section 2".to_string(),
        );
        
        graph.add_entity(entity1);
        graph.add_entity(entity2);
        
        let relation = Relation::new(
            RelationId("rel1".to_string()),
            EntityId("section1".to_string()),
            EntityId("section2".to_string()),
            "contains".to_string(),
        );
        
        graph.add_relation(relation);
        
        let related = graph.find_related_entities(&EntityId("section1".to_string()));
        assert_eq!(related.len(), 1);
        assert_eq!(related[0].id.0, "section2");
    }

    #[test]
    fn test_graph_stats() {
        let mut graph = KnowledgeGraph::new();
        
        let section = Entity::new(
            EntityId("section1".to_string()),
            "section".to_string(),
            "Section 1".to_string(),
        );
        
        let decision = Entity::new(
            EntityId("decision1".to_string()),
            "decision".to_string(),
            "Decision 1".to_string(),
        );
        
        graph.add_entity(section);
        graph.add_entity(decision);
        
        let stats = graph.stats();
        assert_eq!(stats.total_entities, 2);
        assert_eq!(stats.sections, 1);
        assert_eq!(stats.decisions, 1);
    }

    #[test]
    fn test_dot_export() {
        let mut graph = KnowledgeGraph::new();
        
        let entity = Entity::new(
            EntityId("section1".to_string()),
            "section".to_string(),
            "Section 1".to_string(),
        );
        
        graph.add_entity(entity);
        
        let dot = graph.to_dot();
        assert!(dot.contains("digraph knowledge_graph"));
        assert!(dot.contains("section1"));
    }
}
