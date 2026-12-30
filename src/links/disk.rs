//! Native project discovery and optional HTTP checks. No destination strings
//! enter the file walker. Ignore symbolic links, devices and generated trees.
use super::{excluded, markdown, review_with_history, File, Kind, Project, Report, Status};
use std::{fs, io, path::Path};

pub fn scan(input: &Path, root: Option<&Path>) -> Result<Report, Box<dyn std::error::Error>> {
    scan_with_site(input, root, None)
}

pub fn scan_with_site(
    input: &Path,
    root: Option<&Path>,
    site: Option<(&Path, super::site::Generator)>,
) -> Result<Report, Box<dyn std::error::Error>> {
    scan_review(input, root, site, None)
}

pub enum Baseline<'a> {
    Git(&'a str),
    Folder(&'a Path),
}

pub fn scan_review(
    input: &Path,
    root: Option<&Path>,
    site: Option<(&Path, super::site::Generator)>,
    baseline: Option<Baseline>,
) -> Result<Report, Box<dyn std::error::Error>> {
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
    let site = site
        .map(|(path, gen)| -> io::Result<_> {
            if path.is_symlink() || !path.is_dir() {
                return Err(io::Error::other(
                    "Choose a build directory containing HTML pages",
                ));
            }
            let path = path.canonicalize()?;
            if root.starts_with(&path) {
                return Err(io::Error::other(
                    "The build folder must be separate from the source tree or nested inside it",
                ));
            }
            Ok((path, gen))
        })
        .transpose()?;
    let previous = match baseline {
        None => None,
        Some(Baseline::Git(rev)) => Some(super::git::load(&root, rev)?),
        Some(Baseline::Folder(dir)) => {
            if dir.is_symlink() || !dir.is_dir() {
                return Err("Choose a previous Markdown folder".into());
            }
            let dir = dir.canonicalize()?;
            if root.starts_with(&dir) || dir.starts_with(&root) {
                return Err("The current and previous Markdown trees must be separate".into());
            }
            Some(super::history::Previous {
                revision: dir
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                files: collect(&dir, None, markdown)?,
            })
        }
    };
    let files = collect(&root, site.as_ref().map(|(p, _)| p.as_path()), markdown)?;
    let build = site
        .map(|(path, generator)| -> io::Result<_> {
            Ok(super::site::Build {
                generator,
                files: collect(&path, None, super::site::html)?,
            })
        })
        .transpose()?;
    Ok(review_with_history(
        Project { files },
        source.as_deref(),
        build,
        previous,
    )?)
}

fn collect(root: &Path, skip: Option<&Path>, read: fn(&str) -> bool) -> io::Result<Vec<File>> {
    let mut files = vec![];
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory)
            .map_err(|e| io::Error::other(format!("{}: {e}", directory.display())))?
        {
            let entry = entry?;
            if Some(entry.path().as_path()) == skip
                || excluded(&entry.file_name().to_string_lossy())
            {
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
            let path = relative(root, &entry.path())?;
            let text = if read(&path) {
                Some(
                    fs::read_to_string(entry.path())
                        .map_err(|e| io::Error::other(format!("{path}: {e}")))?,
                )
            } else {
                None
            };
            files.push(File { path, text });
        }
    }
    Ok(files)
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
