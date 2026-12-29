use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(source: &str, args: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_scribe"))
        .arg("-")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn review_and_repair() {
    let note = include_str!("../example.md");
    let review = run(note, &["--check"]);
    assert_eq!(review.status.code(), Some(1));
    assert!(review.stdout.is_empty());
    let issues = String::from_utf8(review.stderr).unwrap();
    assert!(issues.contains("-:3:9: warning:") && issues.contains("#rollout"));
    assert!(issues.contains("-:15:1: warning:") && issues.contains("owner"));
    let fixed = note
        .replace("(#rollout)", "(#rollout-plan)")
        .replace("!!! todo", "!!! todo\nOwner: @ops");
    let check = run(&fixed, &["--check", "-f", "json"]);
    assert!(check.status.success() && check.stderr.is_empty());
    let graph: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();
    assert!(graph["relations"]
        .as_object()
        .unwrap()
        .values()
        .any(|r| r["relation_type"] == "References"
            && graph["entities"][r["to"].as_str().unwrap()]["content"] == "Rollout plan"));
}

#[test]
fn diagnostics_do_not_corrupt_exports() {
    for (format, expected) in [
        ("json", "broken-anchor"),
        ("html", "<!DOCTYPE html>"),
        ("summary", "Document Overview"),
        ("outline", "## Ticketing"),
    ] {
        let result = run(include_str!("../example.md"), &["-f", format, "-d"]);
        assert!(result.status.success() && !result.stderr.is_empty());
        assert!(String::from_utf8(result.stdout).unwrap().contains(expected));
    }
}

#[test]
fn refuses_to_clobber_source_or_its_hard_link() {
    let path = std::env::temp_dir().join(format!("scribe-test-{}.md", std::process::id()));
    let alias = path.with_extension("alias");
    std::fs::write(&path, "# Notes").unwrap();
    std::fs::hard_link(&path, &alias).unwrap();
    for name in [&alias, &path] {
        let result = Command::new(env!("CARGO_BIN_EXE_scribe"))
            .arg(&path)
            .arg("-o")
            .arg(name)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# Notes");
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_file(alias).unwrap();
}
