use scribe::links::{review, File, Project, Report, Status};
use std::{fs, process::Command};

fn inspect(files: &[(&str, &str)]) -> Report {
    let files = files
        .iter()
        .map(|(path, body)| File {
            path: path.to_string(),
            text: scribe::links::markdown(path).then(|| body.to_string()),
        })
        .collect();
    review(Project { files }, Some("guide/start.md")).unwrap()
}

#[test]
fn resolves_relative_paths_and_preserves_unicode_locations() {
    let report=inspect(&[
        ("guide/start.md","🦀 [one][ref]\r\n\r\n[ref]: ../My%20File.md?mode=full#caf%C3%A9-1\r\n\r\n![photo](/img/pic.png)\r\n\r\n[details](./nested/#details)\n"),
        ("My File.md","# Café\n\n# Café"),
        ("guide/nested/README.md","## Details"),
        ("img/pic.png",""),
    ]);
    let [one, photo, details] = report.links.as_slice() else {
        panic!()
    };
    assert_eq!((one.line, one.column), (1, 3));
    assert_eq!(one.target.as_deref(), Some("My File.md"));
    assert_eq!(one.target_line, Some(3));
    assert_eq!(photo.status, Status::Ok);
    assert_eq!(details.target.as_deref(), Some("guide/nested/README.md"));
    assert_eq!(details.target_line, Some(1));
}

#[test]
fn follows_source_routes_explicit_ids_and_includes_without_executing_them() {
    let report=inspect(&[
        ("guide/start.md","[1](book.html#with--and) [2](book.md#legacy) [3](book.md#custom) [4](book.md#item) [5](generated.md#unknown) [6](cli.md#commands) [7](book.md#fake)"),
        ("guide/book.md","# With `+` and\n\n<a name=\"legacy\"></a>\n\n## Next {#custom}\n\n**label**{ #item }\n\n```\n<a id=\"fake\"></a>\n--8<-- sample.txt\n```"),
        ("guide/generated.md","--8<-- \"outside.md\""),
        ("guide/cli.md","::: command"),
    ]);
    let targets: Vec<_> = report.links.iter().map(|l| l.target_line).collect();
    assert_eq!(
        targets,
        vec![Some(1), Some(3), Some(5), Some(7), None, None, None]
    );
    assert_eq!(report.links[4].status, Status::Uncertain);
    assert_eq!(report.links[5].status, Status::Uncertain);
    assert_eq!(report.links[6].status, Status::Broken);
}

#[test]
fn suggests_only_unique_destinations_and_keeps_findings_open() {
    let report=inspect(&[
        ("guide/start.md","[old](plan.md#rollout) [moved](intro.md#title) [ambiguous](other.md) [case](plan.md#Launch) [bad](intro.md#bogus)"),
        ("guide/plan.md","# Launch\n\n## Rollout plan"),
        ("New docs/intro.md","# Title"),
        ("a/other.md",""),("b/other.md",""),
    ]);
    assert!(report.links.iter().all(|l| l.status == Status::Broken));
    assert_eq!(
        report
            .links
            .iter()
            .map(|l| l.suggestion.as_deref())
            .collect::<Vec<_>>(),
        vec![
            Some("plan.md#rollout-plan"),
            Some("../New%20docs/intro.md#title"),
            None,
            Some("plan.md#launch"),
            None
        ]
    );
}

#[test]
fn ignores_code_and_record_bodies_but_includes_footnotes_and_headings() {
    let report = inspect(&[(
        "guide/start.md",
        r#"# [Intro](home.md)

`[literal](bad.md)`

!!! todo
[record](bad.md)
!!!

~~~text
[example](bad.md)
~~~

See [^note].

[^note]: [source](https://example.org)
"#,
    )]);
    assert_eq!(report.links.len(), 2);
    assert_eq!(report.links[0].url, "home.md");
    assert_eq!(report.links[1].url, "https://example.org");
    assert_eq!(report.links[1].status, Status::Skipped);
}

#[test]
fn out_of_scope_or_ambiguous_links_cannot_pass_as_verified() {
    let report=inspect(&[
        ("guide/start.md","[up](../../other.md) [encoded](%2e%2e/%2e%2e/private) [site](/site/) [page](docs) [git](../.git/config) [asset](image.svg#vector)"),
        ("guide/docs.md",""),("guide/docs/index.md",""),("guide/image.svg",""),
    ]);
    assert_eq!(report.links.len(), 6);
    assert!(report
        .links
        .iter()
        .all(|x| matches!(x.status, Status::Skipped | Status::Uncertain)));
}

#[test]
fn cli_reports_source_scope_status_and_redaction() {
    let root = std::env::temp_dir().join(format!("scribe-tree-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    fs::create_dir(root.join("guide")).unwrap();
    let start = root.join("guide/start.md");
    fs::write(&start,"[top](../README.md#test) [bad](missing.md) [q](https://example.org/?key=hidden) [user](https://u:secret@example.org/) [local](http://127.0.0.1/)").unwrap();
    fs::write(root.join("README.md"), "# Test\n\n[unused](missing.md)").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&root, root.join("loop")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_scribe"))
        .arg(&start)
        .arg("--root")
        .arg(&root)
        .args(["--external", "-f", "json"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(!text.contains("hidden") && !text.contains("secret"));
    let report: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(report["documents"], 1);
    let links = report["links"].as_array().unwrap();
    assert_eq!(links.len(), 5);
    assert_eq!(links[0]["status"], "ok");
    assert_eq!(links[1]["status"], "broken");
    assert!(links[2..].iter().all(|l| l["status"] == "skipped"));
    let result = Command::new(env!("CARGO_BIN_EXE_scribe"))
        .arg(&root)
        .args(["--links", "-o"])
        .arg(&start)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(fs::read_to_string(&start).unwrap().starts_with("[top]"));
    fs::remove_dir_all(root).unwrap();
}
