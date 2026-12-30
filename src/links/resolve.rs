use super::{excluded, Index, Kind, Link, Status};
use percent_encoding::{percent_decode_str, utf8_percent_encode, CONTROLS};
use std::collections::BTreeMap;

impl Link {
    fn result(mut self, status: Status, reason: &str) -> Self {
        self.status = status;
        self.reason = reason.into();
        self
    }
}

/// Normalize once, using URL (not host filesystem) separators. Never join a
/// destination onto a real path. This also makes results platform-independent.
pub(super) fn normalize(source: &str, path: &str) -> Result<String, &'static str> {
    if path.is_empty() {
        return Ok(source.into());
    }
    let mut parts = vec![];
    if !path.starts_with('/') {
        parts.extend(source.split('/'));
        parts.pop();
    }
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop().ok_or("Outside the project root")?;
            }
            _ if excluded(part) => return Err("Excluded path"),
            _ => parts.push(part),
        }
    }
    Ok(parts.join("/"))
}

fn resolve_path(
    files: &Index,
    path: &str,
    directory: bool,
) -> Result<Option<String>, &'static str> {
    if !directory && files.contains_key(path) {
        return Ok(Some(path.into()));
    }
    let prefix = if path.is_empty() {
        String::new()
    } else {
        format!("{path}/")
    };
    let mut candidates = Vec::new();
    if let Some(stem) = path.strip_suffix(".html") {
        candidates.push(format!("{stem}.md"));
    } else {
        for index in ["index.md", "README.md", "index.html"] {
            candidates.push(format!("{prefix}{index}"));
        }
        if !path.is_empty() && !path.rsplit('/').next().unwrap().contains('.') {
            for ext in ["md", "mdx", "markdown"] {
                candidates.push(format!("{path}.{ext}"));
            }
        }
    }
    let mut present = candidates.into_iter().filter(|key| files.contains_key(key));
    match (present.next(), present.next()) {
        (Some(_), Some(_)) => Err("Ambiguous page route"),
        (Some(key), _) => Ok(Some(key)),
        _ if files
            .range(prefix.clone()..)
            .next()
            .is_some_and(|(key, _)| key.starts_with(&prefix)) =>
        {
            Ok(None)
        }
        _ => Err("Missing file"),
    }
}

pub(super) fn moved_path(source: &str, new_path: &str) -> String {
    let mut dirs = source.split('/').collect::<Vec<_>>();
    dirs.pop();
    let target = new_path.split('/').collect::<Vec<_>>();
    let common = dirs.iter().zip(&target).take_while(|(a, b)| a == b).count();
    let path = target[common..].join("/");
    const ESCAPE: &percent_encoding::AsciiSet = &CONTROLS
        .add(b' ')
        .add(b'#')
        .add(b'%')
        .add(b'?')
        .add(b'(')
        .add(b')')
        .add(b'<')
        .add(b'>')
        .add(b':');
    format!(
        "{}{}",
        "../".repeat(dirs.len() - common),
        utf8_percent_encode(&path, ESCAPE)
    )
}

pub(super) fn resolve(
    files: &Index,
    names: &BTreeMap<&str, Option<&str>>,
    source: &str,
    line: usize,
    column: usize,
    url: &str,
) -> Link {
    let mut link = Link {
        source: source.to_owned(),
        line,
        column,
        url: url.into(),
        kind: Kind::Local,
        status: Status::Skipped,
        reason: String::new(),
        target: None,
        target_line: None,
        suggestion: None,
        http_status: None,
        build: None,
        history: None,
    };
    if url.starts_with("//") {
        link.kind = Kind::Other;
        return link.result(Status::Skipped, "Protocol-relative URL");
    }
    if let Some((scheme, _)) = url.split_once(':') {
        if scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        {
            if scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http") {
                link.kind = Kind::External;
                return link.result(Status::Skipped, "External checks disabled");
            }
            link.kind = Kind::Other;
            return link.result(Status::Skipped, "Unsupported scheme");
        }
    }
    let (before, fragment) = url.split_once('#').unwrap_or((url, ""));
    let raw = before.split('?').next().unwrap();
    let Ok(path) = percent_decode_str(raw).decode_utf8() else {
        return link.result(Status::Uncertain, "Invalid UTF-8 path");
    };
    if path.contains(['\\', '\0']) || path.contains("{{") || path.contains("${") {
        return link.result(Status::Uncertain, "Unsupported or dynamic path");
    }
    let resolved = match normalize(source, &path) {
        Ok(path) => path,
        Err(reason) => return link.result(Status::Skipped, reason),
    };
    let key = match resolve_path(files, &resolved, path.ends_with('/')) {
        Ok(Some(key)) => key,
        Ok(None) => {
            link.target = Some(resolved);
            return if fragment.is_empty() {
                link.result(Status::Ok, "Directory found")
            } else {
                link.result(Status::Uncertain, "Directory has no known index")
            };
        }
        Err("Missing file") if path.starts_with('/') => {
            return link.result(Status::Uncertain, "Site route outside known pages")
        }
        Err("Missing file") => {
            let name = resolved.rsplit('/').next().unwrap();
            if let Some(Some(candidate)) = names.get(name) {
                let valid_fragment = fragment.is_empty()
                    || files[*candidate].as_ref().is_some_and(|d| {
                        percent_decode_str(fragment)
                            .decode_utf8()
                            .is_ok_and(|s| d.anchors.contains_key(s.as_ref()))
                    });
                if *candidate != resolved && valid_fragment {
                    link.suggestion = Some(moved_path(source, candidate) + &url[raw.len()..]);
                }
            }
            link.target = Some(resolved);
            return link.result(Status::Broken, "Missing file");
        }
        Err(reason) => return link.result(Status::Uncertain, reason),
    };
    link.target = Some(key.clone());
    if fragment.is_empty() {
        return link.result(
            Status::Ok,
            if resolved == key {
                "File found"
            } else {
                "Source page found"
            },
        );
    }
    let Some(doc) = &files[&key] else {
        return link.result(Status::Uncertain, "Fragment on a non-Markdown file");
    };
    let Ok(fragment) = percent_decode_str(fragment).decode_utf8() else {
        return link.result(Status::Uncertain, "Invalid UTF-8 fragment");
    };
    if let Some(line) = doc.anchors.get(fragment.as_ref()) {
        link.target_line = Some(*line);
        return link.result(Status::Ok, "Heading or anchor found");
    }
    if doc.generated {
        return link.result(Status::Uncertain, "Page includes generated content");
    }
    let lowercase = fragment.to_lowercase();
    if doc.anchors.contains_key(&lowercase) {
        link.suggestion = Some(format!("{before}#{lowercase}"));
        return link.result(Status::Broken, "Heading capitalization differs");
    }
    let prefix = format!("{fragment}-");
    let mut options = doc
        .anchors
        .range(prefix.clone()..)
        .take_while(|(anchor, _)| anchor.starts_with(&prefix));
    if let (Some((anchor, _)), None) = (options.next(), options.next()) {
        link.suggestion = Some(format!("{before}#{anchor}"));
    }
    link.result(Status::Broken, "Missing heading")
}
