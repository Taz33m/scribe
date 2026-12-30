//! Native project discovery and optional HTTP checks. No destination strings
//! enter the file walker. Ignore symbolic links, devices and generated trees.
use super::{excluded, markdown, review, File, Kind, Project, Report, Status};
use std::{fs, io, path::Path};

pub fn scan(input: &Path, root: Option<&Path>) -> Result<Report, Box<dyn std::error::Error>> {
    if input.is_symlink() {
        return Err("Choose a regular Markdown file or directory".into());
    }
    let input = input
        .canonicalize()
        .map_err(|e| format!("{}: {e}", input.display()))?;
    let (root, source) = if input.is_dir() {
        if root.is_some() {
            return Err("Use --root only with a single source file".into());
        }
        (input, None)
    } else {
        let root = root
            .unwrap_or_else(|| input.parent().unwrap())
            .canonicalize()?;
        let source = relative(&root, &input)?;
        if !markdown(&source) {
            return Err("Choose a .md, .markdown or .mdx file".into());
        }
        (root, Some(source))
    };
    let mut files = vec![];
    let mut pending = vec![root.clone()];
    while let Some(directory) = pending.pop() {
        for entry in
            fs::read_dir(&directory).map_err(|e| format!("{}: {e}", directory.display()))?
        {
            let entry = entry?;
            if excluded(&entry.file_name().to_string_lossy()) {
                continue;
            }
            let kind = entry.file_type()?;
            if kind.is_dir() {
                pending.push(entry.path());
                continue;
            }
            if !kind.is_file() {
                continue;
            }
            let path = relative(&root, &entry.path())?;
            let text = if markdown(&path) {
                Some(fs::read_to_string(entry.path()).map_err(|e| format!("{path}: {e}"))?)
            } else {
                None
            };
            files.push(File { path, text });
        }
    }
    Ok(review(Project { files }, source.as_deref())?)
}

fn relative(root: &Path, file: &Path) -> io::Result<String> {
    let relative = file
        .strip_prefix(root)
        .map_err(|_| io::Error::other("Source must be inside --root"))?;
    let path = relative
        .to_str()
        .ok_or_else(|| io::Error::other("Project filenames must be UTF-8"))?;
    Ok(path.replace(std::path::MAIN_SEPARATOR, "/"))
}

impl Report {
    pub fn check_external(&mut self, limit: usize) {
        let urls = self
            .links
            .iter()
            .filter(|l| l.kind == Kind::External)
            .map(|l| l.url.clone())
            .collect::<Vec<_>>();
        let results = crate::external::check(&urls, limit);
        for link in self.links.iter_mut().filter(|l| l.kind == Kind::External) {
            let outcome = &results[&link.url];
            link.status = match outcome.status.as_str() {
                "ok" => Status::Ok,
                "broken" => Status::Broken,
                "skipped" => Status::Skipped,
                _ => Status::Uncertain,
            };
            link.reason.clone_from(&outcome.reason);
            link.http_status = outcome.http_status;
        }
    }
}
