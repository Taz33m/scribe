use scribe::{
    ast::{Location, NodeType, AST},
    Lexer, Parser,
};

fn parse(input: &str) -> AST {
    let tokens = Lexer::new().tokenize(input).unwrap();
    let ast = Parser::new().parse(tokens).unwrap();
    assert_eq!(ast.validate(), Vec::<String>::new());
    assert_eq!(ast.nodes_in_order().len(), ast.all_nodes().len());
    ast
}

#[test]
fn positions_count_unicode_characters_and_crlf_lines() {
    let ast = parse("東京 **計画**\r\n===\r\n\r\n😀 à [*voir*][id]\r\n  !!! todo\r\nÉcrire\r\n!!!\r\n\r\n[id]: #東京 \"Détails\"");
    let section = ast.section_hierarchy()[0];
    assert_eq!(section.content.as_deref(), Some("東京 計画"));
    assert_eq!(ast.get_parent_section(section.id).map(|n| n.id), None);
    let link = ast.find_nodes_by_type(&NodeType::Link {
        url: "#東京".into(),
        title: Some("Détails".into()),
    })[0];
    assert_eq!(link.content.as_deref(), Some("voir"));
    assert_eq!(link.location, Some(Location::new(4, 5)));
    assert_eq!(ast.get_parent_section(link.id).unwrap().id, section.id);
    let block = ast.find_custom_blocks("todo")[0];
    assert_eq!(block.location, Some(Location::new(5, 3)));
    assert_eq!(block.content.as_deref(), Some("Écrire"));
    assert_eq!(block.parent, Some(section.id));
}

#[test]
fn nested_containers_close_without_stealing_sibling_sections() {
    let ast = parse("# One\n> ## Inside\n> 3. **bold *emphasis***\n>    - `nested`\n\n#### Outside\n\n## Peer\n# Two");
    let sections = ast.section_hierarchy();
    assert_eq!(sections.len(), 5);
    assert_eq!(
        sections[1].parent,
        Some(ast.find_nodes_by_type(&NodeType::QuoteBlock)[0].id)
    );
    assert_eq!(sections[2].parent, Some(sections[0].id));
    assert_eq!(sections[3].parent, Some(sections[0].id));
    assert_eq!(sections[4].parent, Some(ast.root_id()));
    assert_eq!(
        ast.find_nodes_by_type(&NodeType::List { ordered: true })[0]
            .content
            .as_deref(),
        Some("3")
    );
    assert_eq!(
        ast.find_nodes_by_type(&NodeType::Strong)[0].text_content(&ast),
        "bold emphasis"
    );
    let code = ast.find_nodes_by_type(&NodeType::CodeInline)[0];
    assert_eq!(ast.get_parent_section(code.id).unwrap().id, sections[1].id);
    assert_eq!(ast.stats().max_depth, 9);
}

#[test]
fn marker_lines_inside_code_are_literal() {
    let ast = parse(
        "~~~~rust example\n!!! todo\n日本\n!!!\n~~~\n~~~~\n\n!!! decision\nKeep !!! literal\n!!!",
    );
    assert!(ast.syntax_errors().is_empty());
    assert_eq!(ast.stats().custom_blocks, 1);
    let code = ast.find_nodes_by_type(&NodeType::CodeBlock {
        language: Some("rust".into()),
    })[0];
    assert_eq!(code.content.as_deref(), Some("!!! todo\n日本\n!!!\n~~~"));
    let block = ast.find_custom_blocks("decision")[0];
    assert_eq!(block.location, Some(Location::new(8, 1)));
    assert_eq!(block.content.as_deref(), Some("Keep !!! literal"));
}

#[test]
fn interrupted_fences_recover_with_a_source_location() {
    for fence in ["```\n", "```rust\npartial\n", "~~~\n```", "!!! todo\nWrite"] {
        let ast = parse(&format!("## Work\n\n{fence}"));
        assert_eq!(ast.syntax_errors().len(), 1, "{fence:?}");
        assert_eq!(ast.syntax_errors()[0].0, Location::new(3, 1));
    }
    for fence in ["```\n```", "~~~\n\n~~~~", "> ```\n> ```", "!!! todo\n!!!"] {
        assert!(parse(fence).syntax_errors().is_empty(), "{fence:?}");
    }
}

#[test]
fn every_unicode_prefix_is_parseable_and_reusable() {
    let input =
        "# Heading\n\n2026! - 🔎 [text](url) ![a](b) < 4 *ok*\n\n!!! todo\n例\n!!!\n\n```rs\n\n```";
    let mut lexer = Lexer::new();
    let mut parser = Parser::new();
    for (i, _) in input.char_indices() {
        let tokens = lexer.tokenize(&input[..i]).unwrap();
        let ast = parser.parse(tokens).unwrap();
        assert!(ast.validate().is_empty());
    }
    assert_eq!(
        parser
            .parse(lexer.tokenize("").unwrap())
            .unwrap()
            .stats()
            .total_nodes,
        1
    );
}

#[test]
fn extremely_nested_input_returns_an_error_before_recursive_rendering() {
    let source = format!("{}deep", "> ".repeat(300));
    let tokens = Lexer::new().tokenize(&source).unwrap();
    assert!(matches!(
        Parser::new().parse(tokens),
        Err(scribe::parser::ParserError::NestingLimit { line: 1, .. })
    ));
}
