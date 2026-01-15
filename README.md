# Scribe

<div align="center">
  <img src="logo.png" alt="Scribe Logo" width="200" height="200">
</div>

A deterministic, Rust-based semantic Markdown engine that parses documents into a queryable, analyzable knowledge graph and emits multiple artifacts (HTML, diagnostics, summaries) without LLMs or external APIs.

## Features

- **Streaming Lexer**: Zero-copy tokenization with source location tracking
- **Recursive Descent Parser**: Builds explicit AST with stable node IDs
- **Multi-pass Semantic Analysis**: Enriches syntax with meaning and relationships
- **Knowledge Graph**: Represents semantic relationships for advanced queries
- **Query Engine**: Visitor-based traversal with predicate matching
- **Multiple Output Formats**: HTML, JSON, outlines, and summaries
- **Diagnostics & Reflection**: Automated document quality analysis
- **Custom Semantic Blocks**: Support for decisions, assumptions, constraints, TODOs

## Architecture

```
Markdown Input
   ↓
Lexer (tokens)
   ↓
Parser (syntax AST)
   ↓
Semantic Passes
   ↓
Knowledge Graph
   ↓
Queries / Transformations
   ↓
Outputs (HTML, diagnostics, summaries)
```

## Installation

This project requires Rust to be installed. Once Rust is available:

```bash
cargo build --release
```

## Usage

### Basic Processing

```bash
# Process a markdown file to HTML
./scribe input.md -o output.html

# Show diagnostics
./scribe input.md --diagnostics

# Export as JSON knowledge graph
./scribe input.md -f json -o graph.json
```

### Custom Semantic Blocks

Scribe supports custom semantic blocks using the `!!!` syntax:

```markdown
!!! decision
We will use Rust for the implementation because of its performance and safety guarantees.
!!!

!!! assumption
The target audience has basic familiarity with Markdown syntax.
!!!

!!! constraint
The solution must run without external dependencies or internet access.
!!!

!!! todo
Owner: @team-arch
Deadline: 2024-02-01
Implement the lexer module with streaming support.
!!!
```

### Query Examples

The knowledge graph enables powerful queries:

```rust
// Find all decisions
let decisions = graph.find_entities_by_type("decision");

// Find entities containing "performance"
let perf_entities = graph.find_entities_by_term("performance");

// Find related entities
let related = graph.find_related_entities(&decision_id);

// Find path between entities
let path = graph.find_path(&from_id, &to_id);
```

## Core Components

### Lexer (`src/lexer.rs`)
- Streaming line-based tokenization
- Zero-copy `&str` slices where possible
- Comprehensive token types (headings, code blocks, links, custom blocks)
- Source location preservation

### Parser (`src/parser.rs`)
- Recursive descent parser
- Explicit node ownership with stable IDs
- Hierarchical section resolution
- Error recovery and reporting

### Semantic Engine (`src/semantic.rs`)
- Multi-pass analysis pipeline
- Section hierarchy resolution
- Custom block processing
- Cross-reference resolution
- Symbol table construction

### Knowledge Graph (`src/graph.rs`)
- Entity-relation model
- Type-based indexing
- Path finding algorithms
- Cycle detection
- DOT export for visualization

### Query Engine (`src/query.rs`)
- Visitor-based traversal
- Predicate matching
- Aggregate operations
- Compound queries (AND/OR/NOT)
- Result caching

### Transformations (`src/transform.rs`)
- HTML output with semantic styling
- Structured outlines
- Rule-based summaries
- Custom transformation framework

### Diagnostics (`src/diagnostics.rs`)
- Multi-level severity (Error/Warning/Info)
- Reflection rules for quality analysis
- Document coherence checking
- Structured diagnostic summaries

## Design Principles

1. **Determinism**: Same input always produces same output
2. **Explicit Ownership**: No borrow checker workarounds
3. **Zero-Copy**: Minimize allocations where possible
4. **Testability**: Every component independently testable
5. **Extensibility**: Plugin-friendly architecture

## Testing

Run the test suite:

```bash
cargo test
```

Run with specific test categories:

```bash
cargo test lexer
cargo test parser
cargo test semantic
cargo test integration
```

## Performance

- Handles multi-MB documents efficiently
- Streaming lexer with O(1) memory per line
- Incremental reprocessing support (planned)
- No unsafe Rust in core logic

## Future Extensions

The core architecture is designed to support future enhancements:

- Vector embeddings (optional)
- LLM integration (optional)
- IDE plugins
- Collaborative editing
- Real-time preview

## Contributing

1. Fork the repository
2. Create a feature branch
3. Add tests for new functionality
4. Ensure all tests pass
5. Submit a pull request

## License

MIT License - see LICENSE file for details.

## Acknowledgments

This project demonstrates how far deterministic systems can go when representations are designed correctly. It serves as both a practical tool and a learning vehicle for advanced Rust concepts.
