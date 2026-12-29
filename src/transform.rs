//! Deterministic HTML, plain-text outlines and rule-based summaries.

use crate::ast::{Node, NodeId, NodeType, AST};
use crate::diagnostics::DiagnosticSummary;
use crate::graph::KnowledgeGraph;
use crate::semantic::section_anchors;
use std::collections::HashMap;
use std::fmt::Write;

pub trait Transformer {
    fn transform(&self, document: &AST, graph: &KnowledgeGraph) -> String;
}

#[derive(Debug, Clone)]
pub struct HtmlOptions {
    pub include_toc: bool,
    pub include_metadata: bool,
    /// Emit language-* classes for syntax highlighters. No external scripts are loaded.
    pub syntax_highlighting: bool,
    /// Add a kind class to semantic blocks. Extension kinds use a kind- prefix
    /// so they cannot impersonate the page's own layout classes.
    pub custom_css_classes: bool,
}

impl Default for HtmlOptions {
    fn default() -> Self {
        Self {
            include_toc: true,
            include_metadata: true,
            syntax_highlighting: true,
            custom_css_classes: true,
        }
    }
}

#[derive(Default)]
pub struct HtmlTransformer {
    options: HtmlOptions,
}

impl HtmlTransformer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_options(options: HtmlOptions) -> Self {
        Self { options }
    }

    /// Render just the Markdown content for embedding in an existing document.
    pub fn render_fragment(&self, document: &AST) -> String {
        let mut html = String::new();
        Renderer::new(document, &self.options).body(&mut html);
        html
    }
}

impl Transformer for HtmlTransformer {
    fn transform(&self, document: &AST, graph: &KnowledgeGraph) -> String {
        let renderer = Renderer::new(document, &self.options);
        let sections = document.section_hierarchy();
        let title = sections.first().map_or("Untitled Document", |s| heading(s));
        let mut html = format!(
            r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{}</title>
<style>{STYLES}</style>
</head>
<body>
"#,
            escape_html(title)
        );
        if self.options.include_toc && !sections.is_empty() {
            html.push_str("<nav class=\"toc\" aria-label=\"Table of contents\">\n<details open><summary>Table of contents</summary>\n");
            renderer.toc(&mut html, &mut sections.as_slice(), None);
            html.push_str("</details>\n</nav>\n");
        }
        html.push_str("<main class=\"document\">\n");
        renderer.body(&mut html);
        if self.options.include_metadata {
            html.push_str("<aside class=\"metadata\" aria-label=\"Document information\"><dl>\n");
            writeln!(
                html,
                "<div><dt>Sections</dt><dd>{}</dd></div>",
                sections.len()
            )
            .unwrap();
            for (kind, label) in BLOCKS {
                let count = graph.find_entities_by_type(kind).len();
                writeln!(html, "<div><dt>{label}</dt><dd>{count}</dd></div>").unwrap();
            }
            html.push_str("</dl></aside>\n");
        }
        if !graph.diagnostics().is_empty() {
            html.push_str("<aside class=\"diagnostics\"><h2>Diagnostics</h2>\n");
            for d in graph.diagnostics() {
                let severity = d.severity.as_str();
                write!(
                    html,
                    "<div class=\"diagnostic {severity}\"><strong>{severity}"
                )
                .unwrap();
                if let Some((line, column)) = d.location {
                    write!(html, " · {line}:{column}").unwrap();
                }
                write!(html, "</strong> {}", escape_html(&d.message)).unwrap();
                if let Some(suggestion) = &d.suggestion {
                    write!(
                        html,
                        "<p class=\"suggestion\">{}</p>",
                        escape_html(suggestion)
                    )
                    .unwrap();
                }
                html.push_str("</div>\n");
            }
            html.push_str("</aside>\n");
        }
        html.push_str("</main>\n</body>\n</html>\n");
        html
    }
}

const BLOCKS: [(&str, &str); 4] = [
    ("decision", "Decisions"),
    ("assumption", "Assumptions"),
    ("constraint", "Constraints"),
    ("todo", "TODOs"),
];

fn heading(node: &Node) -> &str {
    node.content
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Untitled section")
}

fn escape_html(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#x27;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

// Escaping quotes protects the attribute boundary, but doesn't make a URL safe.
// A colon after a path, query or fragment delimiter isn't a scheme separator.
fn safe_url(url: &str, image: bool) -> Option<&str> {
    let url = url.trim();
    if url.is_empty()
        || url.starts_with("//")
        || url.contains('\\')
        || url.contains(char::is_control)
    {
        return None;
    }
    let prefix = url.split(['/', '?', '#']).next()?;
    if let Some((scheme, _)) = prefix.split_once(':') {
        match scheme.to_ascii_lowercase().as_str() {
            "https" | "http" => {}
            "mailto" | "tel" if !image => {}
            _ => return None,
        }
    }
    Some(url)
}

fn class_token(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_alphanumeric() || "-_+.#".contains(c))
}

fn title_attribute(html: &mut String, title: &Option<String>) {
    if let Some(title) = title {
        write!(html, " title=\"{}\"", escape_html(title)).unwrap();
    }
}

/// Each export owns one anchor map shared by the heading and TOC renderers.
struct Renderer<'a> {
    document: &'a AST,
    options: &'a HtmlOptions,
    anchors: HashMap<NodeId, String>,
}

impl<'a> Renderer<'a> {
    fn new(document: &'a AST, options: &'a HtmlOptions) -> Self {
        Self {
            document,
            options,
            anchors: section_anchors(document),
        }
    }

    // The tree, not just the heading level, determines the parent. A heading
    // in a quote cannot capture a following section outside the quote.
    fn toc(&self, html: &mut String, remaining: &mut &[&Node], parent: Option<NodeId>) {
        let mut opened = false;
        while let Some((section, rest)) = remaining.split_first() {
            if self.document.get_parent_section(section.id).map(|p| p.id) != parent {
                break;
            }
            if !opened {
                html.push_str("<ul class=\"toc-list\">\n");
                opened = true;
            }
            *remaining = rest;
            write!(
                html,
                "<li><a href=\"#{}\">{}</a>",
                self.anchors[&section.id],
                escape_html(heading(section))
            )
            .unwrap();
            self.toc(html, remaining, Some(section.id));
            html.push_str("</li>\n");
        }
        if opened {
            html.push_str("</ul>\n");
        }
    }

    fn body(&self, html: &mut String) {
        if let Some(root) = self.document.get_node(self.document.root_id()) {
            self.node(html, root);
        }
    }

    fn children(&self, html: &mut String, node: &Node) {
        for &id in &node.children {
            if let Some(child) = self.document.get_node(id) {
                self.node(html, child);
            }
        }
    }

    // Several nodes keep plain text for graph indexing as well as structured
    // children. Use the text only when no inline tree was provided.
    fn content(&self, html: &mut String, node: &Node) {
        if node.children.is_empty() {
            html.push_str(&escape_html(node.content.as_deref().unwrap_or_default()));
        } else {
            self.children(html, node);
        }
    }

    fn wrapped(&self, html: &mut String, node: &Node, open: &str, close: &str) {
        html.push_str(open);
        self.content(html, node);
        html.push_str(close);
    }

    fn node(&self, html: &mut String, node: &Node) {
        let text = node.content.as_deref().unwrap_or_default();
        match &node.node_type {
            NodeType::Document => self.children(html, node),
            NodeType::Section { level } => {
                let level = (*level).clamp(1, 6);
                let id = &self.anchors[&node.id];
                writeln!(
                    html,
                    "<h{level} id=\"{id}\" class=\"section level-{level}\">{}</h{level}>",
                    escape_html(heading(node))
                )
                .unwrap();
                self.children(html, node);
            }
            NodeType::Text => html.push_str(&escape_html(text)),
            NodeType::HardBreak => html.push_str("<br>\n"),
            NodeType::Rule => html.push_str("<hr>\n"),
            NodeType::Paragraph => self.wrapped(html, node, "<p class=\"paragraph\">", "</p>\n"),
            NodeType::QuoteBlock => self.wrapped(html, node, "<blockquote>", "</blockquote>\n"),
            NodeType::ListItem => self.wrapped(html, node, "<li class=\"list-item\">", "</li>\n"),
            NodeType::Strong => self.wrapped(html, node, "<strong>", "</strong>"),
            NodeType::Emphasis => self.wrapped(html, node, "<em>", "</em>"),
            NodeType::List { ordered } => {
                let tag = if *ordered { "ol" } else { "ul" };
                write!(html, "<{tag} class=\"list\"").unwrap();
                if *ordered {
                    if let Ok(start) = text.parse::<u64>() {
                        if start != 1 {
                            write!(html, " start=\"{start}\"").unwrap();
                        }
                    }
                }
                html.push_str(">\n");
                self.children(html, node);
                writeln!(html, "</{tag}>").unwrap();
            }
            NodeType::CodeInline => write!(
                html,
                "<code class=\"code-inline\">{}</code>",
                escape_html(text)
            )
            .unwrap(),
            NodeType::CodeBlock { language } => {
                html.push_str("<pre class=\"code-block");
                if self.options.syntax_highlighting {
                    if let Some(lang) = language.as_deref().filter(|s| class_token(s)) {
                        write!(html, " language-{lang}").unwrap();
                    }
                }
                writeln!(html, "\"><code>{}</code></pre>", escape_html(text)).unwrap();
            }
            NodeType::CustomBlock { kind } => {
                html.push_str("<div class=\"custom-block");
                if self.options.custom_css_classes && class_token(kind) {
                    html.push(' ');
                    if !BLOCKS.iter().any(|(known, _)| kind == known) {
                        html.push_str("kind-");
                    }
                    html.push_str(kind);
                }
                write!(
                    html,
                    "\"><div class=\"block-header\">{}</div><div class=\"block-content\">",
                    escape_html(kind)
                )
                .unwrap();
                self.content(html, node);
                html.push_str("</div></div>\n");
            }
            NodeType::Link { url, title } => {
                if let Some(url) = safe_url(url, false) {
                    write!(html, "<a href=\"{}\"", escape_html(url)).unwrap();
                    title_attribute(html, title);
                    html.push_str(" class=\"link\">");
                    self.content(html, node);
                    html.push_str("</a>");
                } else {
                    self.content(html, node);
                }
            }
            NodeType::Image { url, alt, title } => {
                let alt = escape_html(alt);
                if let Some(url) = safe_url(url, true) {
                    write!(html, "<img src=\"{}\" alt=\"{alt}\"", escape_html(url)).unwrap();
                    title_attribute(html, title);
                    html.push_str(" class=\"image\">");
                } else {
                    html.push_str(&alt);
                }
            }
            NodeType::Metadata { .. } => {}
        }
    }
}

#[derive(Default)]
pub struct OutlineTransformer;

impl OutlineTransformer {
    pub fn new() -> Self {
        Self
    }
}

impl Transformer for OutlineTransformer {
    fn transform(&self, document: &AST, _graph: &KnowledgeGraph) -> String {
        let mut outline = String::new();
        for section in document.section_hierarchy() {
            let level = section.section_level().unwrap_or(1).clamp(1, 6);
            writeln!(
                outline,
                "{}{} {}",
                "  ".repeat(level - 1),
                "#".repeat(level),
                heading(section)
            )
            .unwrap();
        }
        outline
    }
}

#[derive(Default)]
pub struct SummaryTransformer;

impl SummaryTransformer {
    pub fn new() -> Self {
        Self
    }
}

// Keep summaries short even for text without spaces or a pasted URL.
fn preview(text: &str) -> String {
    let mut result = String::new();
    let mut budget = 220;
    for word in text.split_whitespace() {
        if !result.is_empty() {
            if budget <= 1 {
                result.push('…');
                break;
            }
            result.push(' ');
            budget -= 1;
        }
        for ch in word.chars() {
            if budget == 0 {
                result.push('…');
                return result;
            }
            result.push(ch);
            budget -= 1;
        }
    }
    result
}

fn highlights<'a>(summary: &mut String, entries: impl ExactSizeIterator<Item = &'a str>) {
    let count = entries.len();
    for entry in entries.take(5) {
        writeln!(summary, "- {}", preview(entry)).unwrap();
    }
    if count > 5 {
        writeln!(summary, "… and {} more", count - 5).unwrap();
    }
}

impl Transformer for SummaryTransformer {
    fn transform(&self, document: &AST, graph: &KnowledgeGraph) -> String {
        let sections = document.section_hierarchy();
        let checks = DiagnosticSummary::from_diagnostics(graph.diagnostics());
        let mut summary = format!(
            "Document Overview\n=================\nTotal sections: {}\nErrors: {} · Warnings: {} · Info: {}\n",
            sections.len(), checks.error_count, checks.warning_count, checks.info_count
        );
        if let Some(p) = document
            .nodes_in_order()
            .into_iter()
            .find(|n| n.node_type == NodeType::Paragraph)
        {
            writeln!(summary, "\n{}", preview(&p.text_content(document))).unwrap();
        }
        if !sections.is_empty() {
            summary.push_str("\nKey Sections\n");
            highlights(&mut summary, sections.into_iter().map(heading));
        }
        for (kind, label) in BLOCKS {
            let entries = graph.find_entities_by_type(kind);
            if entries.is_empty() {
                continue;
            }
            writeln!(summary, "\n{label}: {}", entries.len()).unwrap();
            highlights(
                &mut summary,
                entries.into_iter().map(|entry| entry.content.as_str()),
            );
        }
        summary
    }
}

// The exported document must also work offline, in a narrow preview and on paper.
const STYLES: &str = r#"
* { box-sizing: border-box }
:root { --ink: #1e2b2b; --muted: #566564; --accent: #116156; --line: #dadfd9 }
body {
  margin: auto; max-width: 75rem; padding: clamp(1.25rem, 5vw, 4rem);
  font: 1.0625rem/1.7 system-ui, sans-serif; color: var(--ink); background: #fffefa;
  overflow-wrap: anywhere;
}
.document { max-width: 43rem; min-width: 0; margin: auto }
.document > :first-child { margin-top: 0 }
h1, h2, h3, h4, h5, h6 {
  font-family: Georgia, serif; font-weight: 600; line-height: 1.17; letter-spacing: -.025em;
  margin: 1.65em 0 .55em; scroll-margin-top: 2rem; text-wrap: balance;
}
h1 { font-size: clamp(2.4rem, 5vw, 3.4rem) }
h2 { font-size: 1.95rem }
h3 { font-size: 1.45rem }
h4, h5, h6 { font-size: 1.2rem }
:target { color: var(--accent) }
p { margin: 0 0 1em }
a { color: var(--accent); text-underline-offset: .2em }
a:hover { text-decoration-thickness: .13em }
hr, .metadata, .diagnostics { border: 0; border-top: 1px solid var(--line); margin: 2.5rem 0 0 }
hr { margin-bottom: 2.5rem }
.toc { font-size: .9rem; color: var(--muted); margin-bottom: 2rem }
.toc details { max-height: 33vh; overflow-y: auto; padding-right: 1rem }
.toc summary, .block-header, .diagnostic strong {
  font: 700 .76rem/1.6 system-ui, sans-serif; letter-spacing: .09em; text-transform: uppercase;
}
.toc summary { cursor: pointer; color: var(--ink); position: sticky; top: 0; background: #fffefa }
.toc-list { list-style: none; margin: .6em 0; padding: 0 }
.toc-list .toc-list { margin-left: .25rem; padding-left: 1em; border-left: 1px solid var(--line) }
.toc-list li { margin: .48em 0; line-height: 1.45 }
.toc-list a { color: inherit; text-decoration: none }
.toc-list a:hover { text-decoration: underline; color: var(--accent) }
blockquote { margin: 1.6em 0; padding-left: 1.2em; font: italic 1.2em/1.6 Georgia, serif; border-left: 2px solid var(--accent) }
ul, ol { padding-left: 1.5em }
li + li { margin-top: .35em }
li::marker { color: var(--accent) }
pre { background: #1f3032; color: #f1f5ef; padding: 1.3em; overflow-x: auto; border-radius: .35rem; line-height: 1.45 }
code { font-family: ui-monospace, monospace; font-size: .9em }
.code-inline { background: #eaf0ec; padding: .1em .3em; border-radius: .2em }
img { max-width: 100%; height: auto }
.custom-block, .diagnostic {
  --tone: var(--accent); border-left: 3px solid var(--tone);
  margin: 1.5rem 0; padding: 1rem 1.3rem; background: #edf5ef;
}
.block-header, .diagnostic strong { display: block; margin-bottom: .45rem; color: var(--tone) }
.block-content { white-space: pre-line }
.assumption, .warning { --tone: #81500e; background: #fbf3e1 }
.constraint, .error { --tone: #9d3927; background: #fff0ea }
.todo, .info { --tone: #334f8b; background: #eef2fa }
.metadata dl { display: flex; flex-wrap: wrap; gap: 1.6rem; margin: 1.5rem 0 0 }
.metadata dt { color: var(--muted); font-size: .82rem }
.metadata dd { margin: 0; font: 1.6rem Georgia, serif }
.suggestion { color: var(--muted); font-size: .9em; margin: .3rem 0 0 }
@media screen and (min-width: 56rem) {
  body:has(.toc) { display: grid; grid-template-columns: 15rem minmax(0, 1fr); gap: 5vw }
  .toc { align-self: start; position: sticky; top: 2rem; padding-top: .6rem }
  .toc details { max-height: calc(100vh - 5rem) }
  .document { width: 100%; margin-block: 0 }
}
@media print {
  body { background: white; font-size: 11pt; padding: 0 }
  .toc { display: none }
  pre { white-space: pre-wrap; color: black; background: white }
  .custom-block, .diagnostic, pre { break-inside: avoid }
  .section { break-after: avoid }
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::Diagnostic;

    #[test]
    fn summaries_bound_unicode_previews_and_show_omitted_counts() {
        assert_eq!(preview(&"語".repeat(221)), format!("{}…", "語".repeat(220)));
        let mut summary = String::new();
        highlights(
            &mut summary,
            ["a", "b", "c", "d", "e", "f", "g"].into_iter(),
        );
        assert!(summary.ends_with("- e\n… and 2 more\n"));
    }

    #[test]
    fn empty_document_has_no_empty_navigation_or_outline() {
        let (ast, graph) = (AST::new(), KnowledgeGraph::new());
        let html = HtmlTransformer::new().transform(&ast, &graph);
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(!html.contains("<nav"));
        assert!(html.contains("<title>Untitled Document</title>"));
        assert!(OutlineTransformer.transform(&ast, &graph).is_empty());
        assert!(SummaryTransformer
            .transform(&ast, &graph)
            .contains("Total sections: 0"));
    }

    #[test]
    fn urls_with_unsafe_schemes_or_controls_are_rejected() {
        for url in [
            "javascript:run()",
            " JaVaScRiPt:x",
            "java\nscript:x",
            "data:text/html,test",
            "file:/tmp",
            "//example.test",
            "a\\b",
        ] {
            assert_eq!(safe_url(url, false), None);
        }
        for url in [
            "#intro",
            "/docs",
            "guide.pdf",
            "https://example.test",
            "./art/a:b",
            "?next=a:b",
        ] {
            assert_eq!(safe_url(url, true), Some(url));
        }
        assert_eq!(
            safe_url("mailto:a@test.net", false),
            Some("mailto:a@test.net")
        );
        assert_eq!(safe_url("mailto:a@test.net", true), None);
    }

    #[test]
    fn escaped_text_and_filtered_classes_apply_to_all_export_sections() {
        let mut ast = AST::new();
        let mut graph = KnowledgeGraph::new();
        let hostile = "\"><script>alert('x')</script>&";
        let escaped = "&quot;&gt;&lt;script&gt;alert(&#x27;x&#x27;)&lt;/script&gt;&amp;";
        let id = ast.add_child_node(
            ast.root_id(),
            NodeType::Section { level: 1 },
            Some(hostile.into()),
        );
        ast.add_child_node(
            id,
            NodeType::CodeBlock {
                language: Some(hostile.into()),
            },
            Some(hostile.into()),
        );
        ast.add_child_node(
            id,
            NodeType::CustomBlock {
                kind: hostile.into(),
            },
            Some(hostile.into()),
        );
        ast.add_child_node(
            id,
            NodeType::Image {
                url: "ok.png".into(),
                alt: hostile.into(),
                title: Some(hostile.into()),
            },
            None,
        );
        graph.add_diagnostic(Diagnostic::warning(hostile.into()).with_suggestion(hostile.into()));
        let html = HtmlTransformer::new().transform(&ast, &graph);
        assert!(!html.contains("<script>"));
        assert!(html.contains(&format!("<title>{escaped}</title>")));
        assert!(html.contains(&format!("alt=\"{escaped}\" title=\"{escaped}\"")));
        assert!(html.contains(&format!("<p class=\"suggestion\">{escaped}</p>")));
        assert!(html.contains(&format!("<pre class=\"code-block\"><code>{escaped}</code>")));
        assert!(html.contains(&format!("class=\"block-header\">{escaped}</div>")));
    }
}
