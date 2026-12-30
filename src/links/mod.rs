//! Offline Markdown project review. URLs are resolved against an in-memory
//! manifest. A link can never cause a filesystem read or a network request.
#[cfg(not(target_arch = "wasm32"))]
pub mod disk;
#[cfg(not(target_arch = "wasm32"))]
mod git;
pub mod history;
mod index;
mod resolve;
pub mod site;

use index::Document;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct Project {
    pub files: Vec<File>,
}

#[derive(Deserialize)]
pub struct File {
    pub path: String,
    /// None records an asset without loading its bytes.
    pub text: Option<String>,
}

#[derive(Serialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Local,
    External,
    Other,
}

#[derive(Clone, Copy, Serialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Ok,
    Broken,
    Uncertain,
    Skipped,
}

#[derive(Serialize, Debug)]
pub struct Link {
    pub source: String,
    pub line: usize,
    pub column: usize,
    pub url: String,
    pub kind: Kind,
    pub status: Status,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub build: Option<site::Evidence>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub history: Option<history::Evidence>,
}

#[derive(Serialize, Debug)]
pub struct Report {
    pub documents: usize,
    pub links: Vec<Link>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site: Option<site::Summary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub history: Option<history::Summary>,
}

impl Report {
    /// Remove credentials and query strings before displaying external URLs.
    /// Call after HTTP checks, which use the original strings to enforce policy.
    pub fn redact_external(&mut self) {
        for item in self.links.iter_mut().filter(|l| l.kind != Kind::Local) {
            let address = item.url.split(['?', '#']).next().unwrap();
            let authority = address
                .split_once("//")
                .map(|(_, s)| s.split('/').next().unwrap());
            if authority.unwrap_or(address).contains('@') {
                item.url = "[redacted]".into();
            } else if let Some(pos) = item.url.find('?') {
                item.url.truncate(pos);
                item.url.push_str("?[redacted]");
            }
        }
    }
}

type Index = BTreeMap<String, Option<Document>>;

pub fn markdown(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, ext)| {
        matches!(ext.to_ascii_lowercase().as_str(), "md" | "markdown" | "mdx")
    })
}

pub fn excluded(name: &str) -> bool {
    name.starts_with('.') || matches!(name, "node_modules" | "target" | "vendor")
}

pub fn review(project: Project, source: Option<&str>) -> Result<Report, String> {
    review_project(project, source, None)
}

pub fn review_project(
    project: Project,
    source: Option<&str>,
    site: Option<site::Build>,
) -> Result<Report, String> {
    review_with_history(project, source, site, None)
}

fn index(project: &[File]) -> Result<Index, String> {
    let mut files = Index::new();
    for file in project {
        if file.path.contains(['\\', '\0'])
            || file.path.split('/').any(|s| matches!(s, "" | "." | ".."))
        {
            return Err(format!("Invalid project path: {:?}", file.path));
        }
        let doc = file.text.as_deref().map(Document::parse);
        if files.insert(file.path.clone(), doc).is_some() {
            return Err(format!("Duplicate project path: {:?}", file.path));
        }
    }
    Ok(files)
}

pub fn review_with_history(
    project: Project,
    source: Option<&str>,
    site: Option<site::Build>,
    previous: Option<history::Previous>,
) -> Result<Report, String> {
    let files = index(&project.files)?;
    // A moved source can be suggested only when the filename uniquely identifies
    // a document. Never silently treat an inferred replacement as a valid target.
    let mut names = BTreeMap::new();
    for (path, doc) in &files {
        if doc.is_some() {
            let name = path.rsplit('/').next().unwrap();
            names
                .entry(name)
                .and_modify(|v| *v = None)
                .or_insert(Some(path.as_str()));
        }
    }
    let mut report = Report {
        documents: 0,
        links: vec![],
        site: None,
        history: None,
    };
    for (path, doc) in &files {
        let Some(doc) = doc else { continue };
        if source.is_some_and(|s| s != path) {
            continue;
        }
        report.documents += 1;
        for (line, column, url) in &doc.links {
            report
                .links
                .push(resolve::resolve(&files, &names, path, *line, *column, url));
        }
    }
    if report.documents == 0 {
        return Err("No Markdown documents found".into());
    }
    if let Some(old) = previous {
        report.history = Some(history::repair(
            &files,
            &project.files,
            &mut report.links,
            old,
        )?);
    }
    if let Some(build) = site {
        report.site = Some(site::compare(&files, &mut report.links, build)?);
    }
    if let Some(summary) = &mut report.history {
        summary.suggested = report.links.iter().filter(|l| l.history.is_some()).count();
    }
    Ok(report)
}
