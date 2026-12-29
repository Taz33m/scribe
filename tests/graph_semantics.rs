//! Verify the graph as consumed by the Rust API, JSON export, and HTML renderer.
use scribe::graph::{EntityId, RelationId};
use scribe::query::{AggregateValue, QueryType};
use scribe::{Entity, KnowledgeGraph, Query, QueryResult, Relation, Scribe, Severity};

#[test]
fn entities_keep_source_order_and_parentage_across_documents() {
    let input = "# Notes\n\nA paragraph.\n\n## Plan\n\n!!! todo\nOwner: @design\nDeadline: 2027-05-10\nPublish docs\n!!!\n\n!!! decision\nUse Rust.\n!!!\n";
    let mut scribe = Scribe::new();
    let doc = scribe.process(input).unwrap();
    assert!(doc.diagnostics().is_empty());
    let graph = &doc.graph;
    assert!(graph.validate().is_empty());
    let sections = graph.find_entities_by_type("section");
    let todo = graph.find_entities_by_type("todo")[0];
    assert_eq!(todo.metadata["owner"], "@design");
    assert_eq!(todo.metadata["deadline"], "2027-05-10");
    assert_eq!(todo.location.unwrap().line, 7);
    assert_eq!(sections[1].content, "Plan");
    assert_eq!(
        graph.find_path(&sections[0].id, &todo.id).unwrap(),
        vec![
            sections[0].id.clone(),
            sections[1].id.clone(),
            todo.id.clone()
        ]
    );
    assert_eq!(graph.stats().connected_components, 1);
    assert_eq!(graph.stats().total_entities, 4);

    let original = serde_json::to_vec(graph).unwrap();
    let other = scribe.process("# Other\n\n[missing](#plan)").unwrap();
    assert_eq!(
        other.diagnostics()[0].code.as_deref(),
        Some("broken-anchor")
    );
    for _ in 0..3 {
        let repeated = scribe.process(input).unwrap();
        assert_eq!(original, serde_json::to_vec(&repeated.graph).unwrap());
    }
    let restored: KnowledgeGraph = serde_json::from_slice(&original).unwrap();
    assert_eq!(original, serde_json::to_vec(&restored).unwrap());
}

#[test]
fn link_targets_are_resolved_from_destinations_including_forward_links() {
    let input = "# Notes\n\n[second](#café-1) [external](https://example.com) `[literal](#ignored)` [plain]\n\n## Café\n\n[back](#notes)\n\n## Café\n\n## Café-1\n\n## Café\n";
    let doc = Scribe::new().process(input).unwrap();
    assert!(doc.diagnostics().is_empty());
    let sections = doc.graph.find_entities_by_type("section");
    let anchors: Vec<_> = sections
        .iter()
        .map(|s| s.metadata["anchor"].as_str())
        .collect();
    assert_eq!(anchors, ["notes", "café", "café-1", "café-1-1", "café-2"]);
    let html = doc.to_html();
    for anchor in anchors {
        assert!(html.contains(&format!("id=\"{anchor}\"")));
    }
    let references = doc.graph.find_relations_by_type("references");
    assert_eq!(references.len(), 3);
    assert_eq!(references[0].from, sections[0].id);
    assert_eq!(references[0].to, sections[2].id);
    assert_eq!(references[1].metadata["url"], "https://example.com");
    assert_eq!(references[2].to, sections[0].id);
    assert!(doc.graph.validate().is_empty());
    assert!(!doc.graph.detect_cycles().is_empty());
}

#[test]
fn diagnostics_point_to_each_broken_link_and_missing_owner_once() {
    let input = "# Notes\n\nSee [rollout](#rollout).\n\n## Rollout plan\n\n!!! todo\nOwner:   \nConfirm ownership\n!!!\n";
    let doc = Scribe::new().process(input).unwrap();
    let issues = doc.diagnostics();
    assert_eq!(issues.len(), 2);
    assert!(issues.iter().all(|d| d.severity == Severity::Warning));
    assert_eq!(issues[0].code.as_deref(), Some("broken-anchor"));
    assert_eq!(issues[0].location, Some((3, 5)));
    assert_eq!(
        issues[0].suggestion.as_deref(),
        Some("Use #rollout-plan to link to “Rollout plan”.")
    );
    assert_eq!(issues[1].code.as_deref(), Some("missing-owner"));
    assert_eq!(issues[1].location, Some((7, 1)));
    assert!(doc.graph.validate().is_empty());
}

#[test]
fn nested_queries_filter_metadata_and_do_not_reuse_unrelated_cache_entries() {
    let mut doc = Scribe::new()
        .process("# Plan\n\n!!! todo\nOwner: @team\nWrite docs\n!!!\n\n!!! todo\nCheck docs\n!!!\n")
        .unwrap();
    let predicate = |value: &str| {
        Query::new(
            "filter".into(),
            QueryType::Predicate {
                predicate: value.into(),
            },
        )
    };
    let QueryResult::EntityResults(initial) = doc.query(predicate("owner=@bogus")) else {
        panic!()
    };
    assert!(initial.is_empty());
    let query = Query::count(Query::and(vec![
        Query::or(vec![
            Query::find_entities_by_type("todo".into()),
            Query::find_entities_by_type("decision".into()),
        ]),
        predicate("owner=@team"),
        Query::not(Query::find_entities_by_term("check".into())),
    ]));
    let QueryResult::AggregateResult(result) = doc.query(query.clone()) else {
        panic!()
    };
    assert!(matches!(result.value, AggregateValue::Integer(1)));
    doc.query(query);
    assert_eq!(doc.query_engine.cache_stats().hit_count, 1);
}

#[test]
fn replacing_ids_does_not_duplicate_indexes_or_break_unicode_previews() {
    let mut graph = KnowledgeGraph::new();
    let id = EntityId("test".into());
    for kind in ["todo", "decision", "decision"] {
        graph.add_entity(Entity::new(id.clone(), kind.into(), "🌱 Grow".into()));
    }
    assert_eq!(graph.find_entities_by_type("decision").len(), 1);
    assert!(graph.find_entities_by_type("todo").is_empty());
    assert_eq!(graph.get_entity(&id).unwrap().content_preview(1), "🌱...");
    for kind in ["references", "contains", "contains"] {
        graph.add_relation(Relation::new(
            RelationId("loop".into()),
            id.clone(),
            id.clone(),
            kind.into(),
        ));
    }
    assert_eq!(graph.find_relations_by_type("contains").len(), 1);
    assert!(graph.find_relations_by_type("references").is_empty());
    assert!(!graph.validate().is_empty());
}

#[test]
fn ambiguous_or_partial_words_do_not_suggest_a_specific_heading() {
    let doc = Scribe::new()
        .process("# Notes\n\n[one](#rollout) [two](#roll)\n\n## Rollout plan\n\n## Rollout dates\n")
        .unwrap();
    let issues = doc.diagnostics();
    assert_eq!(issues.len(), 2);
    for issue in issues {
        assert_eq!(issue.code.as_deref(), Some("broken-anchor"));
        assert_eq!(
            issue.suggestion.as_deref(),
            Some("Use the fragment ID of an existing heading.")
        );
    }
}

#[test]
fn first_heading_establishes_a_baseline_for_fragments() {
    let result = scribe::Scribe::new()
        .process("<h1>Project</h1>\n\n## Usage\n\n#### Details\n")
        .unwrap();
    let diagnostics = result.diagnostics();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].location, Some((5, 1)));
    assert!(diagnostics[0].message.contains("from 2 to 4"));
}

#[test]
fn encoded_fragments_resolve_and_custom_types_cannot_create_headings() {
    let result = scribe::Scribe::new()
        .process("# Café\n\n[Go](#caf%C3%A9)\n\n!!! section\nOther\n!!!")
        .unwrap();
    assert!(result.diagnostics().is_empty());
    let graph = &result.graph;
    assert_eq!(graph.find_entities_by_type("section").len(), 1);
    assert_eq!(graph.find_entities_by_type("block:section").len(), 1);
    assert_eq!(graph.find_relations_by_type("references").len(), 1);
}
