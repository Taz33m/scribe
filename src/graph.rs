//! Knowledge graph module - Represents semantic relationships across the document
//!
//! This module provides a graph-based representation of document semantics,
//! enabling queries, analysis, and transformations based on meaning rather than syntax.

use crate::diagnostics::Diagnostic;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

/// Preserve public HashMap fields while emitting a reproducible key order.
pub(crate) fn serialize_sorted<S: serde::Serializer, T: Serialize>(
    values: &HashMap<String, T>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    values
        .iter()
        .collect::<BTreeMap<_, _>>()
        .serialize(serializer)
}

/// Unique identifier for entities in the knowledge graph
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EntityId(pub String);

impl EntityId {
    pub fn new(id: String) -> Self {
        Self(id)
    }
}

/// Unique identifier for relations in the knowledge graph
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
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
    #[serde(serialize_with = "serialize_sorted")]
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
        let mut keys: Vec<_> = self.metadata.keys().collect();
        keys.sort();
        keys
    }

    /// Get content preview (first N characters)
    pub fn content_preview(&self, max_length: usize) -> String {
        match self.content.char_indices().nth(max_length) {
            None => self.content.clone(),
            Some((offset, _)) => format!("{}...", &self.content[..offset]),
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
    #[serde(serialize_with = "serialize_sorted")]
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
    entities: BTreeMap<EntityId, Entity>,
    relations: BTreeMap<RelationId, Relation>,
    diagnostics: Vec<Diagnostic>,
    entity_index: BTreeMap<String, Vec<EntityId>>, // Type-based index
    relation_index: BTreeMap<String, Vec<RelationId>>, // Type-based index
}

impl KnowledgeGraph {
    /// Create a new empty knowledge graph
    pub fn new() -> Self {
        Self {
            entities: BTreeMap::new(),
            relations: BTreeMap::new(),
            diagnostics: Vec::new(),
            entity_index: BTreeMap::new(),
            relation_index: BTreeMap::new(),
        }
    }

    /// Add an entity to the graph
    pub fn add_entity(&mut self, entity: Entity) {
        let entity_type = entity.type_string().to_string();

        let key = entity.id.clone();
        if let Some(old) = self.entities.insert(key.clone(), entity) {
            if old.type_string() == entity_type {
                return;
            }
            if let Some(ids) = self.entity_index.get_mut(old.type_string()) {
                ids.retain(|id| *id != key);
            }
        }
        self.entity_index.entry(entity_type).or_default().push(key);
    }

    /// Add a relation to the graph
    pub fn add_relation(&mut self, relation: Relation) {
        let relation_type = relation.type_string().to_string();
        let key = relation.id.clone();
        if let Some(old) = self.relations.insert(key.clone(), relation) {
            if old.type_string() == relation_type {
                return;
            }
            if let Some(ids) = self.relation_index.get_mut(old.type_string()) {
                ids.retain(|id| *id != key);
            }
        }
        self.relation_index
            .entry(relation_type)
            .or_default()
            .push(key);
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
        let mut related_ids = BTreeSet::new();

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

    /// Find a shortest directed path without recursing through arbitrary link chains.
    pub fn find_path(&self, from: &EntityId, to: &EntityId) -> Option<Vec<EntityId>> {
        let start = &self.get_entity(from)?.id;
        self.get_entity(to)?;
        let edges = self.adjacency(false, false);
        let mut previous = HashMap::from([(start, start)]);
        let mut queue = VecDeque::from([start]);
        while let Some(mut node) = queue.pop_front() {
            if node == to {
                let mut path = vec![node.clone()];
                while node != start {
                    node = previous[node];
                    path.push(node.clone());
                }
                path.reverse();
                return Some(path);
            }
            for &next in edges.get(node).into_iter().flatten() {
                if !previous.contains_key(next) {
                    previous.insert(next, node);
                    queue.push_back(next);
                }
            }
        }
        None
    }

    fn adjacency(
        &self,
        undirected: bool,
        containment_only: bool,
    ) -> HashMap<&EntityId, Vec<&EntityId>> {
        let mut edges: HashMap<_, Vec<_>> = HashMap::new();
        for relation in self.relations() {
            if containment_only && !relation.is_type("contains") {
                continue;
            }
            if self.entities.contains_key(&relation.from)
                && self.entities.contains_key(&relation.to)
            {
                edges.entry(&relation.from).or_default().push(&relation.to);
                if undirected {
                    edges.entry(&relation.to).or_default().push(&relation.from);
                }
            }
        }
        edges
    }

    /// Check for cycles across all edge types, including legitimate cross-links.
    pub fn detect_cycles(&self) -> Vec<Vec<EntityId>> {
        self.cycles(false)
    }

    fn cycles(&self, containment_only: bool) -> Vec<Vec<EntityId>> {
        let edges = self.adjacency(false, containment_only);
        let mut cycles = Vec::new();
        let mut visited = HashSet::new();
        let mut active = HashMap::new();
        let mut path: Vec<EntityId> = Vec::new();
        for root in self.entities.keys() {
            let mut stack = vec![(root, false)];
            while let Some((node, exiting)) = stack.pop() {
                if exiting {
                    active.remove(node);
                    path.pop();
                } else if let Some(&idx) = active.get(node) {
                    cycles.push(path[idx..].to_vec());
                } else if visited.insert(node) {
                    active.insert(node, path.len());
                    path.push(node.clone());
                    stack.push((node, true));
                    if let Some(next) = edges.get(node) {
                        stack.extend(next.iter().rev().map(|&child| (child, false)));
                    }
                }
            }
        }
        cycles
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
        let mut stats = GraphStats {
            total_entities: self.entities.len(),
            total_relations: self.relations.len(),
            total_diagnostics: self.diagnostics.len(),
            ..GraphStats::default()
        };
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

        let edges = self.adjacency(true, false);
        let mut visited = HashSet::new();
        for root in self.entities.keys() {
            if visited.insert(root) {
                stats.connected_components += 1;
                let mut stack = vec![root];
                while let Some(node) = stack.pop() {
                    for &other in edges.get(node).into_iter().flatten() {
                        if visited.insert(other) {
                            stack.push(other);
                        }
                    }
                }
            }
        }
        stats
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

        // Reciprocal hyperlinks are valid. Only containment must be acyclic.
        let cycles = self.cycles(true);
        if !cycles.is_empty() {
            errors.push(format!("Found {} cycles in the graph", cycles.len()));
        }

        errors
    }

    /// Export graph to DOT format for visualization
    pub fn to_dot(&self) -> String {
        fn quote(value: &str) -> String {
            value
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
                .replace('\r', "\\r")
        }
        let mut dot = String::new();
        dot.push_str("digraph knowledge_graph {\n");
        dot.push_str("    rankdir=TB;\n");
        dot.push_str("    node [shape=box, style=filled];\n\n");

        // Add entities
        for entity in self.entities.values() {
            let label = format!(
                "{}\\n{}",
                quote(entity.type_string()),
                quote(&entity.content_preview(30))
            );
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
                quote(&entity.id.0),
                label,
                color
            ));
        }

        dot.push('\n');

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
                quote(&relation.from.0),
                quote(&relation.to.0),
                quote(relation.type_string()),
                color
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
