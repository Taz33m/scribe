//! Integration Tests

use scribe::query::AggregateValue;
use scribe::*;

#[test]
fn test_end_to_end_processing() {
    let input = r#"
# Project Overview

This document describes our approach to building a semantic Markdown engine.

## Architecture

!!! decision
We will use Rust for the implementation because of its performance and safety guarantees.
!!!

!!! assumption
The target audience has basic familiarity with Markdown syntax.
!!!

## Implementation Plan

!!! todo
Owner: @team-arch
Deadline: 2024-02-01
Implement the lexer module with streaming support.
!!!

!!! todo
Owner: @team-parser
Deadline: 2024-02-15
Build the recursive descent parser.
!!!

## Technical Constraints

!!! constraint
The solution must run without external dependencies or internet access.
!!!

## References

See [Architecture](#architecture) and [notes](#missing-notes).
"#;

    let mut scribe = Scribe::new();
    let mut result = scribe.process(input).unwrap();

    // Test document structure
    let sections = result.document.section_hierarchy();
    assert_eq!(sections.len(), 5); // Includes References

    // Test semantic entities
    let decisions = result.graph.find_entities_by_type("decision");
    assert_eq!(decisions.len(), 1);

    let assumptions = result.graph.find_entities_by_type("assumption");
    assert_eq!(assumptions.len(), 1);

    let todos = result.graph.find_entities_by_type("todo");
    assert_eq!(todos.len(), 2);

    let constraints = result.graph.find_entities_by_type("constraint");
    assert_eq!(constraints.len(), 1);

    // Test queries
    let rust_query = Query::find_entities_by_term("Rust".to_string());
    let rust_results = result.query(rust_query);

    let QueryResult::EntityResults(results) = rust_results else {
        panic!("Expected entity matches")
    };
    {
        assert!(!results.is_empty());
        assert!(results[0].entity.content.contains("Rust"));
    }

    // Test HTML output
    let html = result.to_html();
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("Project Overview"));
    assert!(html.contains("decision"));
    assert!(html.contains("todo"));

    // Test diagnostics
    let diagnostics = result.diagnostics();
    assert!(diagnostics
        .iter()
        .any(|d| d.message.contains("missing-notes")));
}

#[test]
fn test_custom_block_processing() {
    let input = r#"
# Test Document

!!! decision
We will implement this feature using a modular approach.
!!!

!!! assumption
Users have a modern web browser that supports ES6.
!!!

!!! constraint
The implementation must be compatible with existing API.
!!!

!!! todo
Owner: @dev-team
Priority: High
Refactor the authentication module.
!!!
"#;

    let mut scribe = Scribe::new();
    let result = scribe.process(input).unwrap();

    // Verify all custom blocks are processed
    let decisions = result.graph.find_entities_by_type("decision");
    assert_eq!(decisions.len(), 1);
    assert!(decisions[0].content.contains("modular approach"));

    let assumptions = result.graph.find_entities_by_type("assumption");
    assert_eq!(assumptions.len(), 1);
    assert!(assumptions[0].content.contains("modern web browser"));

    let constraints = result.graph.find_entities_by_type("constraint");
    assert_eq!(constraints.len(), 1);
    assert!(constraints[0].content.contains("compatible"));

    let todos = result.graph.find_entities_by_type("todo");
    assert_eq!(todos.len(), 1);
    assert!(todos[0].content.contains("authentication"));
}

#[test]
fn test_section_hierarchy() {
    let input = r#"
# Main Section

Content here.

## Subsection 1

More content.

### Sub-subsection

Deep content.

## Subsection 2

Other content.
"#;

    let mut scribe = Scribe::new();
    let result = scribe.process(input).unwrap();

    let sections = result.document.section_hierarchy();
    assert_eq!(sections.len(), 4);

    // Test hierarchy levels
    let level1_sections = result.document.find_sections_at_level(1);
    let level2_sections = result.document.find_sections_at_level(2);
    let level3_sections = result.document.find_sections_at_level(3);

    assert_eq!(level1_sections.len(), 1);
    assert_eq!(level2_sections.len(), 2);
    assert_eq!(level3_sections.len(), 1);

    // Test parent-child relationships
    let main_section = level1_sections[0];
    let subsections: Vec<_> = level2_sections
        .iter()
        .filter(|s| result.document.get_parent_section(s.id).map(|p| p.id) == Some(main_section.id))
        .collect();
    assert_eq!(subsections.len(), 2);
}

#[test]
fn test_query_engine() {
    let input = r#"
# Performance Analysis

This document analyzes system performance metrics.

## Database Performance

!!! decision
We will use PostgreSQL for the primary database due to its ACID compliance.
!!!

## Caching Strategy

!!! assumption
Cache hit rates will remain above 80% under normal load.
!!!

!!! todo
Owner: @backend-team
Implement Redis caching layer.
!!!
"#;

    let mut scribe = Scribe::new();
    let mut result = scribe.process(input).unwrap();

    // Test type-based queries
    let sections_query = Query::find_entities_by_type("section".to_string());
    let sections_result = result.query(sections_query);

    let QueryResult::EntityResults(results) = sections_result else {
        panic!("Expected entity matches")
    };
    {
        assert_eq!(results.len(), 3); // 3 sections total
    }

    // Test term search
    let performance_query = Query::find_entities_by_term("performance".to_string());
    let performance_result = result.query(performance_query);

    let QueryResult::EntityResults(results) = performance_result else {
        panic!("Expected entity matches")
    };
    {
        assert!(!results.is_empty());
        // Should find sections and content mentioning "performance"
    }

    // Test aggregate queries
    let count_sections = Query::count(Query::find_entities_by_type("section".to_string()));
    let count_result = result.query(count_sections);

    let QueryResult::AggregateResult(aggregate) = count_result else {
        panic!("Expected count")
    };
    assert!(matches!(aggregate.value, AggregateValue::Integer(3)));

    // Test compound queries
    let decision_query = Query::find_entities_by_type("decision".to_string());
    let assumption_query = Query::find_entities_by_type("assumption".to_string());
    let combined_query = Query::or(vec![decision_query, assumption_query]);
    let combined_result = result.query(combined_query);

    let QueryResult::CompoundResults(parts) = combined_result else {
        panic!("Expected compound matches")
    };
    let [QueryResult::EntityResults(results)] = parts.as_slice() else {
        panic!("Expected a union")
    };
    {
        assert_eq!(results.len(), 2); // 1 decision + 1 assumption
    }
}

#[test]
fn test_diagnostics_and_reflection() {
    let input = r#"
# Very Short

!!! decision
Make a choice.
!!!

!!! todo
Fix something.
!!!

## Skipped Level

### This skips level 2

Content here.
"#;

    let mut scribe = Scribe::new();
    let result = scribe.process(input).unwrap();

    let diagnostics = result.diagnostics();
    assert!(!diagnostics.is_empty());

    // Should have warnings about:
    // - Short section title
    // - Vague decision
    // - Incomplete TODO
    // - Skipped heading level

    let warnings: Vec<_> = diagnostics
        .iter()
        .filter(|d| d.severity == scribe::diagnostics::Severity::Warning)
        .collect();

    assert!(!warnings.is_empty());

    // Test diagnostic summary
    let summary = scribe::diagnostics::DiagnosticSummary::from_diagnostics(&diagnostics);
    assert!(summary.has_issues());
    assert!(summary.has_warnings());

    let health_score = summary.health_score();
    assert!(health_score < 100.0); // Should have some issues
    assert!(health_score >= 0.0);
}

#[test]
fn test_transformation_outputs() {
    let input = r#"
# Document Title

This is a paragraph with **bold**, *italic* text and `inline` code.

## Code Example

```rust
fn main() {
    println!("Hello, world!");
}
```

## Links

[Google](https://google.com) is a search engine.
"#;

    let mut scribe = Scribe::new();
    let result = scribe.process(input).unwrap();

    // Test HTML transformation
    let html = result.to_html();
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("<strong>bold</strong>"));
    assert!(html.contains("<em>italic</em>"));
    assert!(html.contains("<code class=\"code-inline\">"));
    assert!(html.contains("<pre class=\"code-block language-rust\">"));
    assert!(html.contains("<a href=\"https://google.com\""));

    // Test outline transformation
    let outline_transformer = scribe::transform::OutlineTransformer::new();
    let outline = outline_transformer.transform(&result.document, &result.graph);
    assert!(outline.contains("# Document Title"));
    assert!(outline.contains("## Code Example"));
    assert!(outline.contains("## Links"));

    // Test summary transformation
    let summary_transformer = scribe::transform::SummaryTransformer::new();
    let summary = summary_transformer.transform(&result.document, &result.graph);
    assert!(summary.contains("Document Overview"));
    assert!(summary.contains("Total sections"));
}

#[test]
fn test_error_handling() {
    // Test malformed markdown
    let malformed_input = r#"
# Test

```rust
Unterminated code block
"#;

    let mut scribe = Scribe::new();
    let result = scribe.process(malformed_input);

    // Should handle gracefully with diagnostics
    assert!(result.is_ok());

    if let Ok(processed) = result {
        let diagnostics = processed.diagnostics();
        // Should have errors about unterminated code block
        let errors: Vec<_> = diagnostics
            .iter()
            .filter(|d| d.severity == scribe::diagnostics::Severity::Error)
            .collect();
        assert!(!errors.is_empty());
    }
}

#[test]
fn test_large_document_performance() {
    // Generate a reasonably large document
    let mut input = String::from("# Large Document\n\n");

    for i in 1..=100 {
        input.push_str(&format!(
            "## Section {}\n\nThis is section {} with some content. ",
            i, i
        ));

        if i % 10 == 0 {
            input.push_str(&format!(
                "\n!!! decision\nDecision for section {}\n!!!\n\n",
                i
            ));
        }

        if i % 15 == 0 {
            input.push_str(&format!("\n!!! todo\nTODO item for section {}\n!!!\n\n", i));
        }

        input.push('\n');
    }

    let mut scribe = Scribe::new();
    let start = std::time::Instant::now();
    let result = scribe.process(&input).unwrap();
    let duration = start.elapsed();

    // Should complete in reasonable time (adjust threshold as needed)
    assert!(duration.as_millis() < 5000); // 5 seconds max

    // Verify structure
    let sections = result.document.section_hierarchy();
    assert_eq!(sections.len(), 101);

    let decisions = result.graph.find_entities_by_type("decision");
    assert_eq!(decisions.len(), 10);

    let todos = result.graph.find_entities_by_type("todo");
    assert_eq!(todos.len(), 6);
}
