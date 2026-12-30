use scribe::links::{
    review_project,
    site::{Build, Generator},
    File, Project, Report, Status,
};
use std::{fs, process::Command};

fn files(pairs: &[(&str, &str)]) -> Vec<File> {
    pairs
        .iter()
        .map(|(path, text)| File {
            path: path.to_string(),
            text: Some(text.to_string()),
        })
        .collect()
}

fn inspect(docs: &[(&str, &str)], output: &[(&str, &str)], generator: Generator) -> Report {
    review_project(
        Project { files: files(docs) },
        None,
        Some(Build {
            files: files(output),
            generator,
        }),
    )
    .unwrap()
}

#[test]
fn mkdocs_generated_and_removed_ids_preserve_source_evidence() {
    let docs = [
        ("index.md", "[a](guide.md#included) [b](guide.md#old)"),
        ("guide.md", "# Old\n\n--8<-- \"snippet.md\""),
    ];
    for path in ["guide/index.html", "guide.html"] {
        let report = inspect(
            &docs,
            &[("index.html", ""), (path, "<div ID='included'></div>")],
            Generator::Mkdocs,
        );
        let [a, b] = report.links.as_slice() else {
            panic!()
        };
        assert_eq!(a.status, Status::Ok);
        let ev = a.build.as_ref().unwrap();
        assert_eq!(ev.page.as_deref(), Some(path));
        assert_eq!(ev.source_status, Status::Uncertain);
        assert_eq!(b.status, Status::Broken);
        let ev = b.build.as_ref().unwrap();
        assert_eq!(ev.source_status, Status::Ok);
        assert_eq!(ev.source_target_line, Some(1));
        assert_eq!(b.target_line, None);
    }
}

#[test]
fn admonitions_allow_later_markdown_links_without_unmasking_records_or_code() {
    let text="!!! hint\n    See [first](a.md).\n\n## After\n\n[second](#after)\n\n!!! todo\n    [task](secret)\n!!!\n\n!!! note\n    [record](secret)\n!!!\n\n```\n!!! tip\n    [example](secret)\n```";
    let report = scribe::links::review(
        Project {
            files: files(&[("index.md", text), ("a.md", "")]),
        },
        None,
    )
    .unwrap();
    assert_eq!(report.links.len(), 2);
    assert!(report.links.iter().all(|l| l.status == Status::Ok));
    assert_eq!(report.links[1].line, 6);
}

#[test]
fn mdbook_redirects_named_anchors_and_nested_path_resolution() {
    let report=inspect(&[("SUMMARY.md","[one](part/new.md#caf%C3%A9)"),("part/new.md","# Café")],
        &[("part/new.html","<a name='café'></a>"),
          ("old.html","<meta http-equiv=refresh content='0; URL=part/new.html'>"),
          ("index.html","<a href='old.html#caf%C3%A9'>link</a><a href='part/new.html?test=1#broken'>bad</a>")],
        Generator::Mdbook);
    assert_eq!(report.links[0].status, Status::Ok);
    let site = report.site.unwrap();
    assert_eq!((site.pages, site.checked, site.broken), (3, 3, 1));
    assert_eq!(site.findings[0].target.as_deref(), Some("part/new.html"));
    assert!(!site.findings[0].url.contains("test=1"));
}

#[test]
fn emitted_base_url_changes_fragment_resolution() {
    let report=inspect(&[("index.md","# Home")],&[
        ("index.html","<h1 id='root'>Root</h1>"),
        ("404.html","<base href='/'>\n<h1 id='error'><a href='#error'>Error</a></h1>\n<a href='#root'>Actual root</a>")],Generator::Auto);
    let site = report.site.unwrap();
    assert_eq!(site.broken, 1);
    assert_eq!(site.findings[0].line, 2);
    assert_eq!(site.findings[0].target.as_deref(), Some("index.html"));
}

#[test]
fn inert_markup_is_not_evidence_and_remote_html_links_are_never_requested() {
    let report = inspect(
        &[("README.md", "[x](#fake)")],
        &[(
            "index.html",
            r##"
        <!-- <a id="fake" href="bad.html"></a> -->
        <template><span id="fake"></span><a href="bad"></a></template>
        <script>const html = '<div id="fake"></div><img src="bad">';</script>
        <a href="//example.org">out</a><img src="https://example.org/private">
        <a href="../../outside">escape</a><a href="#fake">bad</a>
        <span id="cats&amp;dogs"></span><a href="#cats%26dogs">good</a>
        "##,
        )],
        Generator::Auto,
    );
    assert_eq!(report.links[0].status, Status::Broken);
    let site = report.site.unwrap();
    assert_eq!((site.skipped, site.checked, site.broken), (3, 2, 1));
}

#[test]
fn ambiguous_routes_and_redirect_loops_are_uncertain() {
    let report = inspect(
        &[
            ("index.md", "[one](guide.md) [two](loop.md)"),
            ("guide.md", ""),
            ("loop.md", ""),
        ],
        &[
            ("index.html", "<a href='loop.html'>loop</a>"),
            ("guide/index.html", ""),
            ("guide.html", ""),
            (
                "loop.html",
                "<meta http-equiv='refresh' content='0;url=loop.html'>",
            ),
        ],
        Generator::Auto,
    );
    assert!(report.links.iter().all(|l| l.status == Status::Uncertain));
    assert_eq!(report.site.unwrap().uncertain, 2);
}

#[test]
fn unmatched_build_is_a_usage_error_and_generated_only_misses_fail_ci() {
    let root = std::env::temp_dir().join(format!("scribe-site-{}", std::process::id()));
    let site = root.join("site");
    fs::create_dir_all(&site).unwrap();
    fs::write(root.join("index.md"), "# Start").unwrap();
    fs::write(site.join("not-mine.html"), "").unwrap();
    fs::write(site.join("ignored.md"), "[bad](missing.md)").unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_scribe"))
            .arg(&root)
            .arg("--site")
            .arg(&site)
            .args(["--generator", "mkdocs", "-f", "json"])
            .output()
            .unwrap()
    };
    assert_eq!(run().status.code(), Some(2));
    fs::write(
        site.join("index.html"),
        "<a href='missing.html'>generated</a>",
    )
    .unwrap();
    let result = run();
    assert_eq!(result.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["documents"], 1);
    assert_eq!(report["site"]["broken"], 1);
    fs::write(site.join("missing.html"), "").unwrap();
    assert!(run().status.success());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn suggests_only_verified_layout_changes_and_preserves_fragments() {
    let report = inspect(
        &[("index.md", "")],
        &[
            (
                "index.html",
                r#"
                <a href="topic/#caf%C3%A9">flat</a>
                <a href="topic#missing">no anchor</a>
                <a href="other.html#part">directory</a>
                <a href="topic/?secret=value">query</a>
                <a href="redirect/">indirect</a>
            "#,
            ),
            ("topic.html", "<h2 id='café'>Coffee</h2>"),
            ("other/index.html", "<div id='part'></div>"),
            (
                "redirect.html",
                "<meta http-equiv='refresh' content='0;url=topic.html'>",
            ),
        ],
        Generator::Mkdocs,
    );
    let site = report.site.unwrap();
    assert_eq!(site.broken, 5);
    let hints: Vec<_> = site
        .findings
        .iter()
        .map(|f| f.suggestion.as_deref())
        .collect();
    assert_eq!(
        hints,
        [
            Some("topic.html#caf%C3%A9"),
            None,
            Some("other/#part"),
            None,
            None
        ]
    );
}

#[test]
fn suggest_unique_rendered_ids_without_marking_the_bad_link_valid() {
    let report = inspect(
        &[
            ("index.md", "[API](api.md#RestAPI) [ambiguous](api.md#ab) [old](api.md#setup) [gone](api.md#news)"),
            ("api.md", "## Setup locally\n## News today"),
        ],
        &[
            ("index.html", "<a href='api.html#rest_api'>API</a><a href='api.html#ab'>?</a>"),
            ("api.html", "<div id='rest-api'></div><a id='a-b'></a><a id='a_b'></a><h2 id='setup-locally'>Setup</h2>"),
        ],
        Generator::Mdbook,
    );
    assert!(report.links.iter().all(|l| l.status == Status::Broken));
    let hints: Vec<_> = report
        .links
        .iter()
        .map(|l| l.suggestion.as_deref())
        .collect();
    assert_eq!(
        hints,
        [
            Some("api.md#rest-api"),
            None,
            Some("api.md#setup-locally"),
            None
        ]
    );
    let site = report.site.unwrap();
    assert_eq!(
        site.findings[0].suggestion.as_deref(),
        Some("api.html#rest-api")
    );
    assert!(site.findings[1].suggestion.is_none());
}

#[test]
fn ambiguous_and_unbuilt_sources_cannot_borrow_another_pages_anchors() {
    let report = inspect(
        &[
            ("index.md", "[home](index.md#start) [readme](README.md#start) [a](x.mdx) [b](x.md) [draft](draft.md)"),
            ("README.md", "# Start"),
            ("x.mdx", ""),
            ("x.md", ""),
            ("draft.md", ""),
        ],
        &[("index.html", "<h1 id='start'>Start</h1>"), ("x.html", "")],
        Generator::Auto,
    );
    assert_eq!(report.links[0].status, Status::Ok);
    assert!(report.links[1..]
        .iter()
        .all(|l| l.status == Status::Uncertain));
}

#[test]
fn redirects_use_the_redirecting_pages_base() {
    let report = inspect(
        &[("index.md", "[old](old.md#intro)"), ("old.md", "")],
        &[
            ("index.html", "<a href='old.html#intro'>Old</a>"),
            (
                "old.html",
                "<base href='part/'><meta http-equiv='refresh' content='0;url=new.html'>",
            ),
            ("part/new.html", "<h2 id='intro'>Intro</h2>"),
        ],
        Generator::Mdbook,
    );
    assert_eq!(report.links[0].status, Status::Ok);
    assert_eq!(report.site.unwrap().broken, 0);
}
