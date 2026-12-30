use scribe::links::{
    history::Previous,
    review_with_history,
    site::{Build, Generator},
    File, Project, Report, Status,
};
use std::{fs, path::Path, process::Command};

const BODY:&str="Reserve the seats by the window for groups travelling together on the early morning departure.";
const OTHER: &str =
    "Hand the receipt to the conductor after boarding and store your luggage on the upper rack.";

fn files(pairs: &[(&str, &str)]) -> Vec<File> {
    pairs
        .iter()
        .map(|(p, t)| File {
            path: p.to_string(),
            text: Some(t.to_string()),
        })
        .collect()
}

fn compare(old: &[(&str, &str)], now: &[(&str, &str)], html: Option<&[(&str, &str)]>) -> Report {
    review_with_history(
        Project { files: files(now) },
        None,
        html.map(|out| Build {
            files: files(out),
            generator: Generator::Auto,
        }),
        Some(Previous {
            revision: "last".into(),
            files: files(old),
        }),
    )
    .unwrap()
}

#[test]
fn follows_section_across_files_and_ignores_reused_heading() {
    let prior = format!("# Departures\n{BODY}");
    let current = format!("Intro\n\n## Seats\n{BODY}");
    let other = format!("# Departures\n{OTHER}");
    let result = compare(
        &[("old.md", &prior)],
        &[
            ("index.md", "[link](old.md#departures)"),
            ("false.md", &other),
            ("new folder/book now.md", &current),
        ],
        None,
    );
    let l = &result.links[0];
    assert_eq!(l.status, Status::Broken);
    assert_eq!(
        l.suggestion.as_deref(),
        Some("new%20folder/book%20now.md#seats")
    );
    let evidence = l.history.as_ref().unwrap();
    assert_eq!((evidence.previous_line, evidence.line), (1, 3));
    assert_eq!(result.history.unwrap().suggested, 1);
}

#[test]
fn reject_duplicate_passages_in_either_revision_and_weak_text() {
    let original = format!("# Trains\n{BODY}");
    let moved = format!("# Departures\n{BODY}");
    let old = [("rail.md", original.as_str())];
    let now = [("a.md", "[link](rail.md#trains)"), ("b.md", &moved)];
    let twice = [old[0], ("other.md", &original)];
    let copies = [now[0], now[1], ("c.md", &moved)];
    for report in [
        compare(&old, &copies, None),
        compare(&twice, &now, None),
        compare(
            &[("rail.md", "# Trains\nLearn more.")],
            &[now[0], ("new/rail.md", "# Trains\nLearn more.")],
            None,
        ),
    ] {
        assert_eq!(report.history.unwrap().suggested, 0);
        assert_eq!(report.links[0].suggestion, None);
    }
}

#[test]
fn check_history_repairs_against_current_html() {
    let original = format!("# Board\n{BODY}");
    let moved = format!("# Tickets\n{BODY}");
    let now = [
        ("index.md", "[broken](old.md#board)"),
        ("buy.md", moved.as_str()),
    ];
    for (html, count) in [
        ("<h1 id='tickets'>Tickets</h1>", 1),
        ("<h1 id='other'>Tickets</h1>", 0),
    ] {
        let report = compare(
            &[("old.md", &original)],
            &now,
            Some(&[("index.html", ""), ("buy/index.html", html)]),
        );
        assert_eq!(report.history.unwrap().suggested, count);
        assert_eq!(report.links[0].suggestion.is_some(), count == 1);
        assert_eq!(report.links[0].status, Status::Broken);
    }
}

#[test]
fn split_page_requires_overview_but_sections_still_resolve() {
    let first =
        format!("## Seating\n{BODY} Use the empty seats in the back if the first row is full.");
    let second = format!("## Baggage\n{OTHER} Never leave your baggage unattended at the station.");
    let prior = format!("# Rules\n{first}\n{second}");
    let old = [("rules.md", prior.as_str())];
    let now = [
        ("guide.md", "[all](rules.md) [seats](rules.md#seating)"),
        ("rules/seat.md", &first),
        ("rules/bags.md", &second),
    ];
    let report = compare(&old, &now, None);
    assert_eq!(report.links[0].suggestion, None);
    assert_eq!(
        report.links[1].suggestion.as_deref(),
        Some("rules/seat.md#seating")
    );
    let report = compare(
        &old,
        &[
            now[0],
            now[1],
            now[2],
            (
                "rules/index.md",
                "# Rules\n[Seating](seat.md) [Baggage](bags.md)",
            ),
        ],
        None,
    );
    assert_eq!(
        report.links[0].suggestion.as_deref(),
        Some("rules/index.md")
    );
}

#[test]
fn a_moved_citation_can_disambiguate_an_old_fragment() {
    let quote =
        "Passengers on the night train should follow [this policy](#rules) before boarding.";
    let prior = format!("# Rules\n{BODY}\n\n## Night\n{quote}");
    let unrelated = format!("# Rules\n{OTHER}");
    let result = compare(
        &[("old.md", &prior), ("other.md", &unrelated)],
        &[
            ("train.md", quote),
            ("seats.md", BODY),
            ("other.md", &unrelated),
        ],
        None,
    );
    assert_eq!(result.links[0].suggestion.as_deref(), Some("seats.md"));
    assert_eq!(
        result.links[0].history.as_ref().unwrap().previous_path,
        "old.md"
    );
}

#[test]
fn an_independent_edit_can_identify_rewritten_content_but_conflicts_cannot() {
    let old = [
        (
            "a.md",
            "The rail crew follows the [departure protocol](old.md#night) every morning.",
        ),
        (
            "b.md",
            "Please take a look at [train routes](old.md#night) before booking.",
        ),
        ("old.md", "# Night\nOld rules."),
    ];
    let now = [
        ("source.md", "[check](old.md#night)"),
        (
            "a.md",
            "The rail crew follows the [new protocol](new.md#night) every morning.",
        ),
        ("new.md", "# Night\nShort new text."),
        ("other.md", "# Night\nOther details."),
    ];
    assert_eq!(
        compare(&old, &now, None)
            .links
            .iter()
            .find(|l| l.source == "source.md")
            .unwrap()
            .suggestion
            .as_deref(),
        Some("new.md#night")
    );
    let conflict = [
        now[0],
        now[1],
        now[2],
        now[3],
        (
            "b.md",
            "Please take a look at [routes](other.md#night) before booking.",
        ),
    ];
    assert_eq!(compare(&old, &conflict, None).history.unwrap().suggested, 0);
}

#[test]
fn bare_admonition_does_not_mask_history_and_unsafe_targets_are_untouched() {
    let source="!!! warning\nTravel carefully.\n\n[local](old.md#start) [query](old.md?private=1#start) [web](https://example.org/old.md#start) [outside](../old.md#start)";
    let result = compare(
        &[("old.md", &format!("# Start\n{BODY}"))],
        &[("new.md", &format!("# End\n{BODY}")), ("x.md", source)],
        None,
    );
    assert_eq!(result.links.len(), 4);
    assert_eq!(result.links[0].suggestion.as_deref(), Some("new.md#end"));
    assert!(result.links[1..].iter().all(|l| l.history.is_none()));
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args([
            "-c",
            "user.name=Scribe",
            "-c",
            "user.email=test@example.org",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

#[test]
fn native_git_reads_nested_root_without_altering_worktree_or_index() {
    let dir = std::env::temp_dir().join(format!("scribe-history-{}", std::process::id()));
    let root = dir.join("release docs");
    fs::create_dir_all(&root).unwrap();
    git(&dir, &["init", "-q"]);
    fs::write(dir.join("outside.md"), "outside").unwrap();
    fs::write(root.join("old notes.md"), format!("# Platform\n{BODY}")).unwrap();
    fs::write(root.join("index.md"), "[Start](old%20notes.md#platform)").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("../outside.md", root.join("alias.md")).unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-qm", "baseline"]);
    let sha = git(&dir, &["rev-parse", "HEAD"]);
    fs::remove_file(root.join("old notes.md")).unwrap();
    git(&dir, &["add", "-u"]);
    fs::write(root.join("new notes.md"), format!("# Seating\n{BODY}")).unwrap();
    let status = git(&dir, &["status", "--porcelain"]);
    let run = |rev: &str| {
        Command::new(env!("CARGO_BIN_EXE_scribe"))
            .current_dir(&dir)
            .args([
                "release docs/index.md",
                "--root",
                "release docs",
                "--history",
                rev,
                "-f",
                "json",
            ])
            .output()
            .unwrap()
    };
    let output = run("HEAD");
    assert_eq!(output.status.code(), Some(1));
    let data: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(data["history"]["revision"], sha);
    assert_eq!(data["history"]["documents"], 2);
    assert_eq!(data["links"][0]["suggestion"], "new%20notes.md#seating");
    for rev in ["not-a-ref", "--help", "HEAD:outside.md"] {
        assert_eq!(run(rev).status.code(), Some(2));
    }
    assert_eq!(git(&dir, &["status", "--porcelain"]), status);
    assert_eq!(git(&dir, &["rev-parse", "HEAD"]), sha);
    fs::remove_dir_all(dir).unwrap();
}
