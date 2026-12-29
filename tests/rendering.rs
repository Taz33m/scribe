//! End-to-end checks for structure, safe HTML export and plain-text output.
use scribe::transform::{HtmlOptions, OutlineTransformer, SummaryTransformer};
use scribe::{HtmlTransformer, Scribe, Transformer};

#[test]
fn contents_and_outline_follow_duplicate_unicode_headings() {
    let source = "# Café\n\n#### Résumé\n\n## Résumé\n\n## Résumé-1\n\n## 📌\n\n[Later](#résumé-1)";
    let processed = Scribe::new().process(source).unwrap();
    let html = processed.to_html();
    let (toc, body) = html.split_once("</nav>").unwrap();
    for id in ["café", "résumé", "résumé-1", "résumé-1-1", "section"] {
        assert_eq!(toc.matches(&format!("href=\"#{id}\"")).count(), 1);
        assert_eq!(body.matches(&format!("id=\"{id}\"")).count(), 1);
    }
    assert!(toc.contains(">Café</a><ul"));
    assert_eq!(toc.matches("<ul ").count(), toc.matches("</ul>").count());
    assert!(body.contains("href=\"#résumé-1\""));
    assert_eq!(
        OutlineTransformer.transform(&processed.document, &processed.graph),
        "# Café\n      #### Résumé\n  ## Résumé\n  ## Résumé-1\n  ## 📌\n"
    );
}

#[test]
fn nested_content_and_literal_code_appear_once() {
    let source = r#"# Meeting

**Final *draft*** and `a < b`\
Next line

> First note

3. **First item**
4. [Second](guide.md "More & less")

---

```rust
let escaped = "<b>";
```

!!! constraint
Must run offline.
!!!
"#;
    let processed = Scribe::new().process(source).unwrap();
    let html = HtmlTransformer::new().render_fragment(&processed.document);
    for needle in [
        ">Meeting</h1>",
        "<strong>Final <em>draft</em></strong>",
        "<code class=\"code-inline\">a &lt; b</code><br>",
        "<blockquote>",
        "<ol class=\"list\" start=\"3\">",
        "<strong>First item</strong>",
        "href=\"guide.md\" title=\"More &amp; less\"",
        "<hr>",
        "<pre class=\"code-block language-rust\"><code>let escaped = &quot;&lt;b&gt;&quot;;",
        "class=\"custom-block constraint\"",
        "Must run offline.",
    ] {
        assert_eq!(
            html.matches(needle).count(),
            1,
            "Expected {needle} once in {html}"
        );
    }
    let minimal = HtmlTransformer::with_options(HtmlOptions {
        include_toc: false,
        include_metadata: false,
        syntax_highlighting: false,
        custom_css_classes: false,
    })
    .transform(&processed.document, &processed.graph);
    for needle in [
        "<nav",
        "<aside class=\"metadata\"",
        "language-rust",
        "class=\"custom-block constraint\"",
    ] {
        assert!(!minimal.contains(needle));
    }
}

#[test]
fn markdown_urls_and_raw_html_cannot_insert_active_markup() {
    let source = r#"[kept](javascript&#58;danger) ![description](data:text/html,danger)

<script>raw()</script>

[Details](https://example.org/?a=1&b=2) ![A "quote"](photo.jpg)"#;
    let processed = Scribe::new().process(source).unwrap();
    let html = HtmlTransformer::new().render_fragment(&processed.document);
    assert!(html.contains("kept description"));
    assert!(!html.contains("danger"));
    assert!(!html.contains("<script>"));
    assert!(html.contains("&lt;script&gt;raw()&lt;/script&gt;"));
    assert!(html.contains("href=\"https://example.org/?a=1&amp;b=2\""));
    assert!(html.contains("alt=\"A &quot;quote&quot;\""));
}

#[test]
fn summary_reports_all_semantic_kinds_including_owner_and_deadline() {
    let source = "# Launch\n\nA **short** brief.\n\n!!! assumption\nNetwork available.\n!!!\n\n!!! decision\nUse the cache.\n!!!\n\n!!! constraint\nNo new dependencies.\n!!!\n\n!!! todo\nOwner: @ana\nDeadline: 2027-08-01\nReview draft.\n!!!";
    let result = Scribe::new().process(source).unwrap();
    let summary = SummaryTransformer.transform(&result.document, &result.graph);
    for needle in [
        "Total sections: 1",
        "A short brief.",
        "Decisions: 1",
        "Assumptions: 1",
        "Constraints: 1",
        "TODOs: 1",
        "Owner: @ana Deadline: 2027-08-01 Review draft.",
    ] {
        assert!(summary.contains(needle), "Expected {needle} in {summary}");
    }
}

#[test]
fn quoted_sections_cannot_capture_following_content_in_the_toc() {
    let source = "# One\n\n> ## Inside\n\n#### Outside\n\n!!! toc\nA user-defined block.\n!!!";
    let result = Scribe::new().process(source).unwrap();
    let html = result.to_html();
    assert!(html.contains(">Inside</a></li>\n<li><a href=\"#outside\">Outside</a>"));
    assert!(html.contains("class=\"custom-block kind-toc\""));
}
