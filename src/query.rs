//! Query engine module - Enables deterministic queries over the document
//! 
//! This module provides a visitor-based query system for analyzing and
//! extracting information from the knowledge graph.

use crate::graph::{KnowledgeGraph, Entity, Relation, EntityId};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Types of queries that can be executed
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum QueryType {
    /// Find all entities of a specific type
    FindEntitiesByType { entity_type: String },
    
    /// Find entities containing a specific term
    FindEntitiesByTerm { term: String },
    
    /// Find entities in a location range
    FindEntitiesByLocation { start_line: usize, end_line: usize },
    
    /// Find relations of a specific type
    FindRelationsByType { relation_type: String },
    
    /// Find entities related to a specific entity
    FindRelatedEntities { entity_id: String },
    
    /// Find path between two entities
    FindPath { from: String, to: String },
    
    /// Custom predicate query
    Predicate { predicate: String },
    
    /// Aggregate query (count, sum, etc.)
    Aggregate { aggregate_type: AggregateType, query: Box<Query> },
    
    /// Compound query (AND, OR, NOT)
    Compound { operator: LogicalOperator, queries: Vec<Query> },
}

/// Aggregate operations
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AggregateType {
    Count,
    Sum,
    Average,
    Min,
    Max,
}

/// Logical operators for compound queries
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LogicalOperator {
    And,
    Or,
    Not,
}

/// A query that can be executed against the knowledge graph
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Query {
    pub id: String,
    pub query_type: QueryType,
    pub parameters: HashMap<String, String>,
}

impl PartialEq for Query {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Query {
    pub fn new(id: String, query_type: QueryType) -> Self {
        Self {
            id,
            query_type,
            parameters: HashMap::new(),
        }
    }

    pub fn with_parameter(mut self, key: String, value: String) -> Self {
        self.parameters.insert(key, value);
        self
    }

    /// Create a simple entity type query
    pub fn find_entities_by_type(entity_type: String) -> Self {
        Self::new(
            format!("find_entities_{}", entity_type),
            QueryType::FindEntitiesByType { entity_type },
        )
    }

    /// Create a term search query
    pub fn find_entities_by_term(term: String) -> Self {
        Self::new(
            format!("find_term_{}", term),
            QueryType::FindEntitiesByTerm { term },
        )
    }

    /// Create a location range query
    pub fn find_entities_by_location(start_line: usize, end_line: usize) -> Self {
        Self::new(
            format!("find_location_{}_{}", start_line, end_line),
            QueryType::FindEntitiesByLocation { start_line, end_line },
        )
    }

    /// Create a relation type query
    pub fn find_relations_by_type(relation_type: String) -> Self {
        Self::new(
            format!("find_relations_{}", relation_type),
            QueryType::FindRelationsByType { relation_type },
        )
    }

    /// Create a related entities query
    pub fn find_related_entities(entity_id: String) -> Self {
        Self::new(
            format!("find_related_{}", entity_id),
            QueryType::FindRelatedEntities { entity_id },
        )
    }

    /// Create a path finding query
    pub fn find_path(from: String, to: String) -> Self {
        Self::new(
            format!("find_path_{}_{}", from, to),
            QueryType::FindPath { from, to },
        )
    }

    /// Create a count aggregate query
    pub fn count(query: Query) -> Self {
        Self::new(
            format!("count_{}", query.id),
            QueryType::Aggregate {
                aggregate_type: AggregateType::Count,
                query: Box::new(query),
            },
        )
    }

    /// Create an AND compound query
    pub fn and(queries: Vec<Query>) -> Self {
        let id = format!("and_{}", queries.iter().map(|q| q.id.as_str()).collect::<Vec<_>>().join("_"));
        Self::new(id, QueryType::Compound { operator: LogicalOperator::And, queries })
    }

    /// Create an OR compound query
    pub fn or(queries: Vec<Query>) -> Self {
        let id = format!("or_{}", queries.iter().map(|q| q.id.as_str()).collect::<Vec<_>>().join("_"));
        Self::new(id, QueryType::Compound { operator: LogicalOperator::Or, queries })
    }

    /// Create a NOT compound query
    pub fn not(query: Query) -> Self {
        Self::new(
            format!("not_{}", query.id),
            QueryType::Compound { operator: LogicalOperator::Not, queries: vec![query] },
        )
    }
}

/// Result of executing a query
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum QueryResult {
    EntityResults(Vec<EntityResult>),
    RelationResults(Vec<RelationResult>),
    PathResults(Vec<PathResult>),
    AggregateResult(AggregateResult),
    CompoundResults(Vec<QueryResult>),
    Empty,
}

/// Result for entity queries
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityResult {
    pub entity: Entity,
    pub relevance_score: f64,
    pub metadata: HashMap<String, String>,
}

/// Result for relation queries
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationResult {
    pub relation: Relation,
    pub from_entity: Entity,
    pub to_entity: Entity,
    pub metadata: HashMap<String, String>,
}

/// Result for path queries
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathResult {
    pub path: Vec<Entity>,
    pub length: usize,
    pub metadata: HashMap<String, String>,
}

/// Result for aggregate queries
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AggregateResult {
    pub aggregate_type: AggregateType,
    pub value: AggregateValue,
    pub query_id: String,
}

/// Values that can be returned by aggregate queries
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AggregateValue {
    Integer(usize),
    Float(f64),
    String(String),
    Boolean(bool),
}

/// Query engine that executes queries against the knowledge graph
pub struct QueryEngine {
    graph: KnowledgeGraph,
    query_cache: HashMap<String, QueryResult>,
}

impl QueryEngine {
    /// Create a new query engine
    pub fn new() -> Self {
        Self {
            graph: KnowledgeGraph::new(),
            query_cache: HashMap::new(),
        }
    }

    /// Set the knowledge graph to query against
    pub fn set_graph(&mut self, graph: KnowledgeGraph) {
        self.graph = graph;
        self.query_cache.clear(); // Clear cache when graph changes
    }

    /// Execute a query against the current graph
    pub fn execute(&mut self, query: Query) -> QueryResult {
        // Check cache first
        if let Some(cached_result) = self.query_cache.get(&query.id) {
            return cached_result.clone();
        }

        let result = match query.query_type {
            QueryType::FindEntitiesByType { entity_type } => {
                self.execute_find_entities_by_type(&entity_type)
            },
            QueryType::FindEntitiesByTerm { term } => {
                self.execute_find_entities_by_term(&term)
            },
            QueryType::FindEntitiesByLocation { start_line, end_line } => {
                self.execute_find_entities_by_location(start_line, end_line)
            },
            QueryType::FindRelationsByType { relation_type } => {
                self.execute_find_relations_by_type(&relation_type)
            },
            QueryType::FindRelatedEntities { entity_id } => {
                self.execute_find_related_entities(&entity_id)
            },
            QueryType::FindPath { from, to } => {
                self.execute_find_path(&from, &to)
            },
            QueryType::Predicate { predicate } => {
                self.execute_predicate(&predicate)
            },
            QueryType::Aggregate { aggregate_type, query } => {
                self.execute_aggregate(aggregate_type, *query)
            },
            QueryType::Compound { operator, queries } => {
                self.execute_compound(operator, queries)
            },
        };

        // Cache the result
        self.query_cache.insert(query.id.clone(), result.clone());
        result
    }

    /// Execute multiple queries in parallel
    pub fn execute_batch(&mut self, queries: Vec<Query>) -> Vec<QueryResult> {
        queries.into_iter().map(|query| self.execute(query)).collect()
    }

    /// Execute a find entities by type query
    fn execute_find_entities_by_type(&self, entity_type: &str) -> QueryResult {
        let entities = self.graph.find_entities_by_type(entity_type);
        let results = entities
            .into_iter()
            .map(|entity| EntityResult {
                entity: entity.clone(),
                relevance_score: 1.0,
                metadata: HashMap::new(),
            })
            .collect();

        QueryResult::EntityResults(results)
    }

    /// Execute a find entities by term query
    fn execute_find_entities_by_term(&self, term: &str) -> QueryResult {
        let entities = self.graph.find_entities_by_term(term);
        let results = entities
            .into_iter()
            .map(|entity| {
                let relevance_score = self.calculate_relevance_score(&entity, term);
                EntityResult {
                    entity: entity.clone(),
                    relevance_score,
                    metadata: HashMap::new(),
                }
            })
            .collect();

        QueryResult::EntityResults(results)
    }

    /// Execute a find entities by location query
    fn execute_find_entities_by_location(&self, start_line: usize, end_line: usize) -> QueryResult {
        let entities = self.graph.find_entities_by_location(start_line, end_line);
        let results = entities
            .into_iter()
            .map(|entity| EntityResult {
                entity: entity.clone(),
                relevance_score: 1.0,
                metadata: HashMap::new(),
            })
            .collect();

        QueryResult::EntityResults(results)
    }

    /// Execute a find relations by type query
    fn execute_find_relations_by_type(&self, relation_type: &str) -> QueryResult {
        let relations = self.graph.find_relations_by_type(relation_type);
        let results = relations
            .into_iter()
            .filter_map(|relation| {
                let from_entity = self.graph.get_entity(&relation.from)?;
                let to_entity = self.graph.get_entity(&relation.to)?;
                
                Some(RelationResult {
                    relation: relation.clone(),
                    from_entity: from_entity.clone(),
                    to_entity: to_entity.clone(),
                    metadata: HashMap::new(),
                })
            })
            .collect();

        QueryResult::RelationResults(results)
    }

    /// Execute a find related entities query
    fn execute_find_related_entities(&self, entity_id: &str) -> QueryResult {
        let entity_id = EntityId(entity_id.to_string());
        let entities = self.graph.find_related_entities(&entity_id);
        let results = entities
            .into_iter()
            .map(|entity| EntityResult {
                entity: entity.clone(),
                relevance_score: 1.0,
                metadata: HashMap::new(),
            })
            .collect();

        QueryResult::EntityResults(results)
    }

    /// Execute a find path query
    fn execute_find_path(&self, from: &str, to: &str) -> QueryResult {
        let from_id = EntityId(from.to_string());
        let to_id = EntityId(to.to_string());
        
        if let Some(path_ids) = self.graph.find_path(&from_id, &to_id) {
            let path_entities: Vec<Entity> = path_ids
                .iter()
                .filter_map(|id| self.graph.get_entity(id).cloned())
                .collect();
            
            let result = PathResult {
                path: path_entities,
                length: path_ids.len(),
                metadata: HashMap::new(),
            };
            
            QueryResult::PathResults(vec![result])
        } else {
            QueryResult::PathResults(vec![])
        }
    }

    /// Execute a predicate query
    fn execute_predicate(&self, predicate: &str) -> QueryResult {
        // This is a simplified implementation
        // In a real implementation, you'd parse and evaluate the predicate
        let results = self.graph
            .entities()
            .filter(|entity| self.evaluate_predicate(entity, predicate))
            .map(|entity| EntityResult {
                entity: entity.clone(),
                relevance_score: 1.0,
                metadata: HashMap::new(),
            })
            .collect();

        QueryResult::EntityResults(results)
    }

    /// Execute an aggregate query
    fn execute_aggregate(&mut self, aggregate_type: AggregateType, query: Query) -> QueryResult {
        let inner_result = self.execute(query);
        
        let value = match aggregate_type {
            AggregateType::Count => {
                let count = match &inner_result {
                    QueryResult::EntityResults(results) => results.len(),
                    QueryResult::RelationResults(results) => results.len(),
                    QueryResult::PathResults(results) => results.len(),
                    _ => 0,
                };
                AggregateValue::Integer(count)
            },
            AggregateType::Sum => {
                // Simplified - sum of relevance scores
                let sum = match &inner_result {
                    QueryResult::EntityResults(results) => {
                        results.iter().map(|r| r.relevance_score).sum()
                    },
                    _ => 0.0,
                };
                AggregateValue::Float(sum)
            },
            AggregateType::Average => {
                let avg = match &inner_result {
                    QueryResult::EntityResults(results) => {
                        if results.is_empty() {
                            0.0
                        } else {
                            results.iter().map(|r| r.relevance_score).sum::<f64>() / results.len() as f64
                        }
                    },
                    _ => 0.0,
                };
                AggregateValue::Float(avg)
            },
            AggregateType::Min => {
                let min = match &inner_result {
                    QueryResult::EntityResults(results) => {
                        results.iter().map(|r| r.relevance_score).fold(f64::INFINITY, f64::min)
                    },
                    _ => 0.0,
                };
                AggregateValue::Float(min)
            },
            AggregateType::Max => {
                let max = match &inner_result {
                    QueryResult::EntityResults(results) => {
                        results.iter().map(|r| r.relevance_score).fold(0.0, f64::max)
                    },
                    _ => 0.0,
                };
                AggregateValue::Float(max)
            },
        };

        QueryResult::AggregateResult(AggregateResult {
            aggregate_type,
            value,
            query_id: "aggregate".to_string(),
        })
    }

    /// Execute a compound query
    fn execute_compound(&mut self, operator: LogicalOperator, queries: Vec<Query>) -> QueryResult {
        let results: Vec<QueryResult> = queries
            .into_iter()
            .map(|query| self.execute(query))
            .collect();

        match operator {
            LogicalOperator::And => {
                // Intersection of all results
                if let Some(first_result) = results.first() {
                    let combined = self.intersect_results(&results);
                    QueryResult::CompoundResults(vec![combined])
                } else {
                    QueryResult::Empty
                }
            },
            LogicalOperator::Or => {
                // Union of all results
                let combined = self.union_results(&results);
                QueryResult::CompoundResults(vec![combined])
            },
            LogicalOperator::Not => {
                // Complement of the first result
                if let Some(first_result) = results.first() {
                    let complement = self.complement_result(first_result);
                    QueryResult::CompoundResults(vec![complement])
                } else {
                    QueryResult::Empty
                }
            },
        }
    }

    /// Calculate relevance score for an entity and term
    fn calculate_relevance_score(&self, entity: &Entity, term: &str) -> f64 {
        let term_lower = term.to_lowercase();
        let content_lower = entity.content.to_lowercase();
        
        let mut score = 0.0;
        
        // Exact match in content
        if content_lower.contains(&term_lower) {
            score += 1.0;
        }
        
        // Term appears in entity type
        if entity.type_string().to_lowercase().contains(&term_lower) {
            score += 0.5;
        }
        
        // Term appears in metadata
        for (key, value) in &entity.metadata {
            if key.to_lowercase().contains(&term_lower) || value.to_lowercase().contains(&term_lower) {
                score += 0.3;
            }
        }
        
        score
    }

    /// Evaluate a simple predicate against an entity
    fn evaluate_predicate(&self, entity: &Entity, predicate: &str) -> bool {
        // Simplified predicate evaluation
        // In a real implementation, you'd parse the predicate string
        let predicate_lower = predicate.to_lowercase();
        
        if predicate_lower.contains("section") {
            entity.is_type("section")
        } else if predicate_lower.contains("decision") {
            entity.is_type("decision")
        } else if predicate_lower.contains("empty") {
            entity.content.trim().is_empty()
        } else if predicate_lower.contains("long") {
            entity.content.len() > 100
        } else {
            // Default: check if predicate appears in content
            entity.contains_term(predicate)
        }
    }

    /// Intersect multiple query results
    fn intersect_results(&self, results: &[QueryResult]) -> QueryResult {
        if let Some(QueryResult::EntityResults(first_results)) = results.first() {
            let mut entity_ids: HashSet<EntityId> = first_results
                .iter()
                .map(|r| r.entity.id.clone())
                .collect();
            
            for result in results.iter().skip(1) {
                if let QueryResult::EntityResults(entity_results) = result {
                    let current_ids: HashSet<EntityId> = entity_results
                        .iter()
                        .map(|r| r.entity.id.clone())
                        .collect();
                    entity_ids = entity_ids.intersection(&current_ids).cloned().collect();
                }
            }
            
            let intersected_entities: Vec<EntityResult> = entity_ids
                .iter()
                .filter_map(|id| self.graph.get_entity(id))
                .map(|entity| EntityResult {
                    entity: entity.clone(),
                    relevance_score: 1.0,
                    metadata: HashMap::new(),
                })
                .collect();
            
            QueryResult::EntityResults(intersected_entities)
        } else {
            QueryResult::Empty
        }
    }

    /// Union multiple query results
    fn union_results(&self, results: &[QueryResult]) -> QueryResult {
        let mut all_entity_ids: HashSet<EntityId> = HashSet::new();
        
        for result in results {
            if let QueryResult::EntityResults(entity_results) = result {
                for entity_result in entity_results {
                    all_entity_ids.insert(entity_result.entity.id.clone());
                }
            }
        }
        
        let unioned_entities: Vec<EntityResult> = all_entity_ids
            .iter()
            .filter_map(|id| self.graph.get_entity(id))
            .map(|entity| EntityResult {
                entity: entity.clone(),
                relevance_score: 1.0,
                metadata: HashMap::new(),
            })
            .collect();
        
        QueryResult::EntityResults(unioned_entities)
    }

    /// Complement a query result (all entities not in the result)
    fn complement_result(&self, result: &QueryResult) -> QueryResult {
        if let QueryResult::EntityResults(entity_results) = result {
            let result_ids: HashSet<EntityId> = entity_results
                .iter()
                .map(|r| r.entity.id.clone())
                .collect();
            
            let complement_entities: Vec<EntityResult> = self.graph
                .entities()
                .filter(|entity| !result_ids.contains(&entity.id))
                .map(|entity| EntityResult {
                    entity: entity.clone(),
                    relevance_score: 1.0,
                    metadata: HashMap::new(),
                })
                .collect();
            
            QueryResult::EntityResults(complement_entities)
        } else {
            QueryResult::Empty
        }
    }

    /// Clear the query cache
    pub fn clear_cache(&mut self) {
        self.query_cache.clear();
    }

    /// Get cache statistics
    pub fn cache_stats(&self) -> CacheStats {
        CacheStats {
            size: self.query_cache.len(),
            hit_count: 0, // Would need to track hits separately
        }
    }
}

impl Default for QueryEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for QueryEngine {
    fn clone(&self) -> Self {
        Self {
            graph: self.graph.clone(),
            query_cache: HashMap::new(), // Don't clone cache
        }
    }
}

/// Cache statistics
#[derive(Debug, Clone)]
pub struct CacheStats {
    pub size: usize,
    pub hit_count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{Entity, EntityType};

    #[test]
    fn test_query_creation() {
        let query = Query::find_entities_by_type("section".to_string());
        assert_eq!(query.id, "find_entities_section");
        
        if let QueryType::FindEntitiesByType { entity_type } = query.query_type {
            assert_eq!(entity_type, "section");
        } else {
            panic!("Expected FindEntitiesByType query");
        }
    }

    #[test]
    fn test_query_engine_basic() {
        let mut engine = QueryEngine::new();
        let mut graph = KnowledgeGraph::new();
        
        let entity = Entity::new(
            EntityId("test".to_string()),
            "section".to_string(),
            "Test Section".to_string(),
        );
        
        graph.add_entity(entity);
        engine.set_graph(graph);
        
        let query = Query::find_entities_by_type("section".to_string());
        let result = engine.execute(query);
        
        if let QueryResult::EntityResults(results) = result {
            assert_eq!(results.len(), 1);
            assert_eq!(results[0].entity.content, "Test Section");
        } else {
            panic!("Expected EntityResults");
        }
    }

    #[test]
    fn test_term_search_query() {
        let mut engine = QueryEngine::new();
        let mut graph = KnowledgeGraph::new();
        
        let entity = Entity::new(
            EntityId("test".to_string()),
            "section".to_string(),
            "Important Decision".to_string(),
        );
        
        graph.add_entity(entity);
        engine.set_graph(graph);
        
        let query = Query::find_entities_by_term("important".to_string());
        let result = engine.execute(query);
        
        if let QueryResult::EntityResults(results) = result {
            assert_eq!(results.len(), 1);
            assert!(results[0].relevance_score > 0.0);
        } else {
            panic!("Expected EntityResults");
        }
    }

    #[test]
    fn test_aggregate_query() {
        let mut engine = QueryEngine::new();
        let mut graph = KnowledgeGraph::new();
        
        let entity1 = Entity::new(
            EntityId("test1".to_string()),
            "section".to_string(),
            "Section 1".to_string(),
        );
        
        let entity2 = Entity::new(
            EntityId("test2".to_string()),
            "section".to_string(),
            "Section 2".to_string(),
        );
        
        graph.add_entity(entity1);
        graph.add_entity(entity2);
        engine.set_graph(graph);
        
        let base_query = Query::find_entities_by_type("section".to_string());
        let count_query = Query::count(base_query);
        let result = engine.execute(count_query);
        
        if let QueryResult::AggregateResult(aggregate) = result {
            if let AggregateValue::Integer(count) = aggregate.value {
                assert_eq!(count, 2);
            } else {
                panic!("Expected Integer aggregate value");
            }
        } else {
            panic!("Expected AggregateResult");
        }
    }

    #[test]
    fn test_compound_query() {
        let mut engine = QueryEngine::new();
        let mut graph = KnowledgeGraph::new();
        
        let entity = Entity::new(
            EntityId("test".to_string()),
            "section".to_string(),
            "Test Section".to_string(),
        );
        
        graph.add_entity(entity);
        engine.set_graph(graph);
        
        let query1 = Query::find_entities_by_type("section".to_string());
        let query2 = Query::find_entities_by_term("test".to_string());
        let and_query = Query::and(vec![query1, query2]);
        let result = engine.execute(and_query);
        
        if let QueryResult::CompoundResults(results) = result {
            assert!(!results.is_empty());
        } else {
            panic!("Expected CompoundResults");
        }
    }
}
