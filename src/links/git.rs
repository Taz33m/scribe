//! Read committed Markdown blobs without checking out files, running filters,
//! consulting the index or fetching unavailable objects from a remote.
use super::{excluded, history::Previous, markdown, File};
use std::{
    io::{self, Write},
    path::Path,
    process::{Command, Stdio},
};

fn git(root: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.current_dir(root)
        .args(["--no-replace-objects", "--no-optional-locks"])
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null());
    cmd
}

fn run(root: &Path, args: &[&str], error: &str) -> io::Result<Vec<u8>> {
    let result = git(root).args(args).output()?;
    if !result.status.success() {
        return Err(io::Error::other(error.to_owned()));
    }
    Ok(result.stdout)
}

pub(super) fn load(root: &Path, spec: &str) -> Result<Previous, Box<dyn std::error::Error>> {
    if spec.is_empty()
        || spec.starts_with('-')
        || spec.contains(':')
        || spec.chars().any(char::is_control)
    {
        return Err("Choose a Git commit, tag or branch".into());
    }
    let commit = format!("{spec}^{{commit}}");
    let sha = run(
        root,
        &["rev-parse", "--verify", "--end-of-options", &commit],
        "Cannot resolve --history in this Git repository. Check the revision and local clone depth.",
    )?;
    let revision = std::str::from_utf8(&sha)?.trim().to_owned();
    let listing = run(
        root,
        &["ls-tree", "-rlz", &revision, "--", "."],
        "Cannot list the committed source tree",
    )?;
    let mut entries = Vec::new();
    let mut total = 0usize;
    for row in listing.split(|&c| c == 0).filter(|r| !r.is_empty()) {
        let Some(tab) = row.iter().position(|&c| c == b'\t') else {
            return Err("Invalid Git entry".into());
        };
        let info: Vec<_> = std::str::from_utf8(&row[..tab])?
            .split_whitespace()
            .collect();
        let [mode, "blob", oid, bytes] = info.as_slice() else {
            continue;
        };
        if !matches!(*mode, "100644" | "100755") {
            continue;
        }
        let path = std::str::from_utf8(&row[tab + 1..])?;
        if !markdown(path) || path.split('/').any(excluded) {
            continue;
        }
        let bytes: usize = bytes.parse()?;
        total = total
            .checked_add(bytes)
            .ok_or("Historical tree too large")?;
        if total > 64 * 1024 * 1024 || entries.len() >= 20000 {
            return Err("Git baseline exceeds 20,000 documents or 64 MiB. Select a smaller documentation root.".into());
        }
        entries.push((path, *oid, bytes));
    }
    if entries.is_empty() {
        return Err("No Markdown at this path in the selected Git revision".into());
    }
    let mut batch = git(root)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut input = batch.stdin.take().unwrap();
    let mut request = Vec::new();
    for (_, oid, _) in &entries {
        writeln!(request, "{oid}")?;
    }
    // Drain stdout concurrently so neither end can block on a full pipe.
    let writer = std::thread::spawn(move || input.write_all(&request));
    let output = batch.wait_with_output()?;
    writer.join().map_err(|_| "Git batch input failed")??;
    if !output.status.success() {
        return Err("Cannot read committed Markdown blobs locally".into());
    }
    let mut data = output.stdout.as_slice();
    let mut files = Vec::with_capacity(entries.len());
    for (path, oid, size) in entries {
        data = data
            .strip_prefix(format!("{oid} blob {size}\n").as_bytes())
            .ok_or("Missing Git blob. Use a complete clone.")?;
        let (body, rest) = data.split_at_checked(size).ok_or("Truncated Git blob")?;
        data = rest.strip_prefix(b"\n").ok_or("Invalid Git batch output")?;
        let text = std::str::from_utf8(body)
            .map_err(|_| format!("Historical Markdown must be UTF-8: {path:?}"))?;
        files.push(File {
            path: path.into(),
            text: Some(text.into()),
        });
    }
    Ok(Previous { revision, files })
}
