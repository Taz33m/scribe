//! Compare Markdown destinations against built pages. Audit emitted navigation
//! separately so generated links never get invented Markdown source positions.
mod html;
use super::{resolve::normalize, File, Index, Kind, Link, Status};
use html::Page;
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Default, Deserialize, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_arch = "wasm32"), derive(clap::ValueEnum))]
#[serde(rename_all = "lowercase")]
pub enum Generator {
    #[default]
    Auto,
    Mkdocs,
    Mdbook,
}

#[derive(Deserialize)]
pub struct Build {
    pub files: Vec<File>,
    #[serde(default)]
    pub generator: Generator,
}

#[derive(Debug, Serialize)]
pub struct Evidence {
    pub source_status: Status,
    pub source_reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_target_line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Finding {
    pub source: String,
    pub line: usize,
    pub url: String,
    pub status: Status,
    pub reason: &'static str,
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
}

#[derive(Debug, Default, Serialize)]
pub struct Summary {
    pub pages: usize,
    pub checked: usize,
    pub broken: usize,
    pub uncertain: usize,
    pub skipped: usize,
    pub findings: Vec<Finding>,
}

pub(super) fn html(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"))
}

type Files = BTreeMap<String, Option<Page>>;
type Routes = BTreeMap<String, Result<String, &'static str>>;

fn route(files: &Files, source: &str, generator: Generator) -> Result<String, &'static str> {
    let (stem, _) = source.rsplit_once('.').ok_or("Source has no extension")?;
    let name = stem.rsplit('/').next().unwrap();
    let dir = &stem[..stem.len() - name.len()];
    let mut paths = Vec::new();
    if name.eq_ignore_ascii_case("README") {
        paths.push(format!("{dir}index.html"));
    }
    if generator != Generator::Mkdocs || !name.eq_ignore_ascii_case("README") {
        paths.push(format!("{stem}.html"));
    }
    if generator != Generator::Mdbook && !name.eq_ignore_ascii_case("README") && name != "index" {
        paths.push(format!("{stem}/index.html"));
    }
    let mut matches = paths
        .into_iter()
        .filter(|p| matches!(files.get(p), Some(Some(_))));
    match (matches.next(), matches.next()) {
        (None, _) => Err("Source page absent from build"),
        (Some(_), Some(_)) => Err("Multiple output pages match this source"),
        (Some(s), None) => Ok(s),
    }
}

struct Verdict {
    status: Status,
    reason: &'static str,
    path: Option<String>,
    anchor: Option<String>,
}

impl Verdict {
    fn new(status: Status, reason: &'static str) -> Self {
        Self {
            status,
            reason,
            path: None,
            anchor: None,
        }
    }
    fn at(mut self, page: String, fragment: String) -> Self {
        self.path = Some(page);
        self.anchor = (!fragment.is_empty()).then_some(fragment);
        self
    }
}

fn absolute(url: &str) -> bool {
    url.starts_with("//")
        || url.split_once(':').is_some_and(|(scheme, _)| {
            scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        })
}

fn decoded(s: &str) -> Result<String, Verdict> {
    percent_decode_str(s)
        .decode_utf8()
        .map(|s| s.into_owned())
        .map_err(|_| Verdict::new(Status::Uncertain, "Invalid UTF-8 in URL"))
}

/// Resolve an emitted URL relative to its HTML page. Browser paths ending in
/// "." or ".." are directories, even without an explicit trailing slash.
fn destination(source: &str, url: &str) -> Result<(String, String), Verdict> {
    if absolute(url) {
        return Err(Verdict::new(Status::Skipped, "Non-local destination"));
    }
    let (raw, frag) = url.split_once('#').unwrap_or((url, ""));
    let path = decoded(raw.split('?').next().unwrap())?;
    if path.contains(['\\', '\0']) {
        return Err(Verdict::new(Status::Uncertain, "Unsupported path"));
    }
    let mut key =
        normalize(source, &path).map_err(|reason| Verdict::new(Status::Skipped, reason))?;
    if !path.is_empty() && matches!(path.rsplit('/').next(), Some("" | "." | "..")) {
        if !key.is_empty() {
            key.push('/')
        }
        key.push_str("index.html");
    }
    Ok((key, decoded(frag)?))
}

fn check(files: &Files, mut path: String, mut fragment: String) -> Verdict {
    for _ in 0..=5 {
        if !files.contains_key(&path) {
            let index = format!("{path}/index.html");
            if files.contains_key(&index) {
                path = index
            } else {
                return Verdict::new(Status::Broken, "Missing output file").at(path, fragment);
            }
        }
        let Some(page) = &files[&path] else {
            return if fragment.is_empty() {
                Verdict::new(Status::Ok, "Built asset found")
            } else {
                Verdict::new(Status::Uncertain, "Fragment on a non-HTML file")
            }
            .at(path, fragment);
        };
        if let Some(url) = &page.redirect {
            let (next, anchor) = match on_page(&path, page, url) {
                Ok(pair) => pair,
                Err(_) => {
                    return Verdict::new(Status::Uncertain, "Redirect leaves the build")
                        .at(path, fragment)
                }
            };
            if url.contains('#') {
                fragment = anchor;
            }
            path = next;
            continue;
        }
        return if fragment.is_empty() {
            Verdict::new(Status::Ok, "Built page found")
        } else if page.anchors.contains(&fragment) || fragment.eq_ignore_ascii_case("top") {
            Verdict::new(Status::Ok, "Anchor found in built HTML")
        } else {
            Verdict::new(Status::Broken, "Missing anchor in built HTML")
        }
        .at(path, fragment);
    }
    Verdict::new(Status::Uncertain, "Redirect loop or too many hops").at(path, fragment)
}

fn on_page(source: &str, page: &Page, url: &str) -> Result<(String, String), Verdict> {
    if absolute(url) {
        return Err(Verdict::new(Status::Skipped, "Non-local destination"));
    }
    let base = match &page.base {
        Some(base) => match destination(source, base) {
            Ok((key, _)) => key,
            Err(_) => {
                return Err(Verdict::new(
                    Status::Uncertain,
                    "Base URL outside the build",
                ))
            }
        },
        None => source.to_string(),
    };
    destination(&base, url)
}

fn emitted(files: &Files, source: &str, page: &Page, url: &str) -> Verdict {
    match on_page(source, page, url) {
        Ok((path, fragment)) => check(files, path, fragment),
        Err(e) => e,
    }
}

fn anchor_hint(files: &Files, url: &str, v: &Verdict) -> Option<String> {
    if v.reason != "Missing anchor in built HTML"
        || url.contains('?')
        || url.chars().any(char::is_control)
    {
        return None;
    }
    let (before, fragment) = url.split_once('#')?;
    let anchor = v.anchor.as_deref()?;
    if decoded(fragment).ok()? != anchor {
        return None;
    }
    let new = files.get(v.path.as_ref()?)?.as_ref()?.similar_id(anchor)?;
    Some(format!("{before}#{new}"))
}

// A literal link can survive a switch between directory and flat output.
// Only suggest the other layout if the direct page and fragment both exist.
fn alternate(files: &Files, source: &str, page: &Page, url: &str, v: &Verdict) -> Option<String> {
    if v.reason != "Missing output file"
        || page.base.is_some()
        || url.contains('?')
        || url.chars().any(char::is_control)
    {
        return None;
    }
    let (raw, suffix) = url.split_at(url.find('#').unwrap_or(url.len()));
    let (path, _) = destination(source, url).ok()?;
    if Some(&path) != v.path.as_ref() || raw.contains('%') {
        return None;
    }
    let stem = raw.strip_suffix('/').unwrap_or(raw);
    let name = stem.rsplit('/').next()?;
    let candidate = if let Some(flat) = raw.strip_suffix(".html") {
        format!("{flat}/{suffix}")
    } else if !name.is_empty() && !name.contains('.') {
        format!("{stem}.html{suffix}")
    } else {
        return None;
    };
    let (dest, fragment) = destination(source, &candidate).ok()?;
    let target = files.get(&dest)?.as_ref()?;
    (target.redirect.is_none() && check(files, dest, fragment).status == Status::Ok)
        .then_some(candidate)
}

fn audit(files: &Files) -> Summary {
    let mut result = Summary::default();
    for (source, page) in files {
        let Some(page) = page else { continue };
        result.pages += 1;
        for (line, url) in &page.references {
            let v = emitted(files, source, page, url);
            match v.status {
                Status::Ok => result.checked += 1,
                Status::Broken => {
                    result.broken += 1;
                    result.checked += 1
                }
                Status::Uncertain => result.uncertain += 1,
                Status::Skipped => result.skipped += 1,
            }
            if matches!(v.status, Status::Broken | Status::Uncertain) && result.findings.len() < 200
            {
                result.findings.push(Finding {
                    source: source.clone(),
                    line: *line,
                    url: url.split('?').next().unwrap().into(),
                    status: v.status,
                    reason: v.reason,
                    suggestion: alternate(files, source, page, url, &v).or_else(|| {
                        anchor_hint(files, url, &v)
                            .filter(|hint| emitted(files, source, page, hint).status == Status::Ok)
                    }),
                    target: v.path,
                });
            }
        }
    }
    result
}

fn compare_link(files: &Files, routes: &Routes, item: &Link) -> Option<Verdict> {
    if item.kind != Kind::Local {
        return None;
    }
    // Site-relative links may escape the source root yet be valid after
    // directory-style rendering. Only use this fallback for a literal href
    // the generator actually emitted on the originating page.
    let literal = item.url.split(['?', '#']).next().unwrap_or_default();
    if !super::markdown(literal) {
        if let Some(Ok(source)) = routes.get(&item.source) {
            if let Some(Some(page)) = files.get(source) {
                if page.destinations.contains(&item.url) {
                    let v = emitted(files, source, page, &item.url);
                    if v.status != Status::Skipped {
                        return Some(v);
                    }
                }
            }
        }
    }
    if item.status == Status::Skipped {
        return None;
    }
    let (raw, frag) = item.url.split_once('#').unwrap_or((&item.url, ""));
    let fragment = match decoded(frag) {
        Ok(f) => f,
        Err(v) => return Some(v),
    };
    let target = item.target.as_ref()?;
    if let Some(route) = routes.get(target) {
        return Some(match route {
            Ok(key) => check(files, key.clone(), fragment),
            Err(reason) => Verdict::new(Status::Uncertain, reason),
        });
    }
    // A missing explicit Markdown path is still a source error. A literal
    // output route or asset can exist only after the build has run.
    if super::markdown(target) || raw.is_empty() {
        return None;
    }
    if files.contains_key(target) || files.contains_key(&format!("{target}/index.html")) {
        return Some(check(files, target.clone(), fragment));
    }
    if item.status == Status::Ok {
        return Some(Verdict::new(
            Status::Uncertain,
            "Source asset absent from build",
        ));
    }
    None
}

pub(super) fn compare(
    sources: &Index,
    links: &mut [Link],
    build: Build,
) -> Result<Summary, String> {
    let mut files = Files::new();
    for file in build.files {
        if file.path.contains(['\\', '\0'])
            || file.path.split('/').any(|s| matches!(s, "" | "." | ".."))
        {
            return Err("Invalid output path".into());
        }
        let page = if html(&file.path) {
            Some(html::parse(&file.text.ok_or("Missing HTML text")?))
        } else {
            None
        };
        if files.insert(file.path, page).is_some() {
            return Err("Duplicate output path".into());
        }
    }
    let mut routes: Routes = sources
        .iter()
        .filter(|(_, d)| d.is_some())
        .map(|(path, _)| (path.clone(), route(&files, path, build.generator)))
        .collect();
    // A flat foo.md and a nested foo/index.md can both claim foo/index.html.
    // An explicit index.md owns that route. Otherwise avoid guessing which
    // of multiple source extensions the generator selected.
    let mut owners = BTreeMap::<String, usize>::new();
    for page in routes.values().flatten() {
        *owners.entry(page.clone()).or_default() += 1;
    }
    for (source, route) in &mut routes {
        if let Ok(page) = route {
            if owners[page] > 1 {
                let index = page
                    .strip_suffix("index.html")
                    .map(|dir| format!("{dir}index.md"));
                if index.as_ref() != Some(source) {
                    *route = Err("Output page shared by multiple sources");
                }
            }
        }
    }
    if !files.values().any(Option::is_some) {
        return Err("Choose a build directory containing HTML pages".into());
    }
    if !routes.values().any(Result::is_ok) {
        return Err("No source pages matched this build. Choose the HTML output root.".into());
    }
    for item in links {
        let verdict = compare_link(&files, &routes, item);
        // A source-level repair must also have a real destination in this
        // build, even when the original path no longer exists in either tree.
        let mut confirmed = None;
        if item.history.is_some() {
            let hint = item.suggestion.take().unwrap();
            let candidate = super::resolve::resolve(
                sources,
                &BTreeMap::new(),
                &item.source,
                item.line,
                item.column,
                &hint,
            );
            let broken = verdict.as_ref().is_none_or(|v| v.status == Status::Broken);
            if broken
                && compare_link(&files, &routes, &candidate).is_some_and(|v| v.status == Status::Ok)
            {
                confirmed = Some(hint);
            } else {
                item.history = None;
            }
        }
        let Some(v) = verdict else {
            if confirmed.is_some() {
                item.suggestion = confirmed;
            }
            continue;
        };
        // Keep an earlier heading hint only if it also resolves in the output.
        item.suggestion = confirmed
            .or_else(|| anchor_hint(&files, &item.url, &v))
            .or_else(|| {
                let hint = item.suggestion.as_ref()?;
                let (before, fragment) = hint.split_once('#')?;
                let target = files.get(v.path.as_ref()?)?.as_ref()?;
                (v.reason == "Missing anchor in built HTML"
                    && !hint.contains('?')
                    && item.url.split_once('#')?.0 == before
                    && target.anchors.contains(&decoded(fragment).ok()?))
                .then(|| hint.clone())
            });
        item.build = Some(Evidence {
            source_status: item.status,
            source_target_line: item.target_line,
            source_reason: std::mem::replace(&mut item.reason, v.reason.into()),
            page: v.path,
            anchor: v.anchor,
        });
        item.status = v.status;
        if item.status != Status::Ok {
            item.target_line = None;
        }
    }
    Ok(audit(&files))
}
