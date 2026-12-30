//! Follow content across two snapshots. Do not use destination spelling or
//! Git's file-level rename score as evidence that a section survived.
use super::{index, resolve, File, Index, Kind, Link, Status};
use percent_encoding::{utf8_percent_encode, CONTROLS};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Deserialize)]
pub struct Previous {
    pub files: Vec<File>,
    pub revision: String,
}

#[derive(Serialize, Debug)]
pub struct Evidence {
    pub previous_path: String,
    pub previous_line: usize,
    pub path: String,
    pub line: usize,
    pub reason: &'static str,
}

#[derive(Serialize, Debug)]
pub struct Summary {
    pub revision: String,
    pub documents: usize,
    pub suggested: usize,
}

#[derive(Default)]
struct Signature {
    opening: Option<u64>,
    lead: Vec<u64>,
    runs: Vec<u64>,
}

fn digest(words: &[u64]) -> u64 {
    let mut hasher = DefaultHasher::new();
    words.hash(&mut hasher);
    hasher.finish()
}

impl Signature {
    fn of(text: &str) -> Self {
        let words: Vec<u64> = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(|word| {
                let mut hasher = DefaultHasher::new();
                word.to_lowercase().hash(&mut hasher);
                hasher.finish()
            })
            .collect();
        let mut runs: Vec<_> = words.windows(5).map(digest).collect();
        runs.sort_unstable();
        runs.dedup();
        Self {
            opening: words.get(..16).map(digest),
            lead: words.windows(16).take(48).map(digest).collect(),
            runs,
        }
    }

    fn matches(&self, other: &Self) -> bool {
        let (short, long) = if self.runs.len() <= other.runs.len() {
            (self, other)
        } else {
            (other, self)
        };
        let n = short.runs.len();
        if n < 5 {
            return false;
        }
        // Normal edits must retain most of BOTH passages. Also allow an
        // introduction to survive a split when the shorter text is largely
        // intact and shares its opening with the start of the longer one.
        self.shared(other, (long.runs.len() * 3).div_ceil(5))
            || (short.opening.is_some_and(|lead| long.lead.contains(&lead))
                && self.shared(other, (n * 4).div_ceil(5)))
    }

    fn shared(&self, other: &Self, needed: usize) -> bool {
        let (a, b) = (&self.runs, &other.runs);
        if a.len().min(b.len()) < needed {
            return false;
        }
        let (mut i, mut j, mut hits) = (0, 0, 0);
        while i < a.len() && j < b.len() {
            match a[i].cmp(&b[j]) {
                std::cmp::Ordering::Less => i += 1,
                std::cmp::Ordering::Greater => j += 1,
                std::cmp::Ordering::Equal => {
                    i += 1;
                    j += 1;
                    hits += 1;
                }
            }
            if hits >= needed {
                return true;
            }
        }
        false
    }
}

struct Passage<'a> {
    path: &'a str,
    line: usize,
    anchor: Option<&'a str>,
    signature: Signature,
}

type Location = (String, usize);
struct Snapshot<'a> {
    pages: Vec<Passage<'a>>,
    sections: Vec<Passage<'a>>,
    // Surrounding sentence and anchor, with the changed URL path removed.
    citations: BTreeMap<String, BTreeSet<Location>>,
    sentences: BTreeMap<(&'a str, String), Option<Location>>,
}

fn citation(text: &str, url: &str) -> Option<String> {
    if text.len() > 4096 {
        return None;
    }
    let (path, anchor) = url.split_once('#')?;
    let (left, right) = text.split_once(url)?;
    if left.len() + right.len() < 12 || anchor.is_empty() || path.contains('?') {
        return None;
    }
    Some(format!(
        "{}#{}{}",
        left.trim_start(),
        anchor,
        right.trim_end()
    ))
}

fn prior_target(old: &Index, source: &str, url: &str) -> Option<Location> {
    let prior = resolve::resolve(old, &BTreeMap::new(), source, 1, 1, url);
    if prior.status != Status::Ok || prior.kind != Kind::Local {
        return None;
    }
    let path = prior.target?;
    let doc = old.get(&path)?.as_ref()?;
    let line = prior.target_line.unwrap_or(1);
    if prior.target_line.is_some() && !doc.headings.iter().any(|h| h.0 == line) {
        return None;
    }
    Some((path, line))
}

impl<'a> Snapshot<'a> {
    fn new(index: &'a Index, files: &'a [File], old: bool) -> Self {
        let mut snapshot = Snapshot {
            pages: vec![],
            sections: vec![],
            citations: BTreeMap::new(),
            sentences: BTreeMap::new(),
        };
        for file in files {
            let (Some(text), Some(doc)) = (&file.text, &index[&file.path]) else {
                continue;
            };
            let text = text.replace("\r\n", "\n").replace('\r', "\n");
            let lines: Vec<_> = text.lines().collect();
            let path = file.path.as_str();
            snapshot.pages.push(Passage {
                path,
                line: 1,
                anchor: None,
                signature: Signature::of(&text),
            });
            let mut start = 0;
            let mut anchor = None;
            // Keep page introductions separate. In a split guide, a former
            // section can become the opening paragraph with no heading at all.
            for (end, next) in doc
                .headings
                .iter()
                .map(|(line, id)| (line - 1, Some(id.as_str())))
                .chain(std::iter::once((lines.len(), None)))
            {
                if start < end {
                    snapshot.sections.push(Passage {
                        path,
                        anchor,
                        line: start.max(1),
                        signature: Signature::of(&lines[start..end].join(" ")),
                    });
                }
                start = end + 1;
                anchor = next;
            }
            for (line, _, url) in &doc.links {
                if !url.contains('#') || url.contains('?') {
                    continue;
                }
                let Some(raw) = lines.get(line - 1) else {
                    continue;
                };
                if raw.len() > 4096 {
                    // Avoid duplicating long generated lines for every link.
                    continue;
                }
                let Some(target) = prior_target(index, path, url) else {
                    continue;
                };
                if old {
                    if let Some(key) = citation(raw, url) {
                        snapshot
                            .citations
                            .entry(key)
                            .or_default()
                            .insert(target.clone());
                    }
                }
                // A separate citation edited by the author can corroborate
                // a move. Require a stable sentence outside the entire link.
                let Some((left, right)) = raw.split_once(url) else {
                    continue;
                };
                let Some((prefix, _)) = left.rsplit_once('[') else {
                    continue;
                };
                if !left.ends_with("](") || !right.starts_with(')') {
                    continue;
                }
                let context = format!("{}[]{}", prefix.trim_start(), right.trim_end());
                if context.split_whitespace().count() < 5 {
                    continue;
                }
                snapshot
                    .sentences
                    .entry((path, context))
                    .and_modify(|v| *v = None)
                    .or_insert(Some(target));
            }
        }
        snapshot
    }
}

fn unique<T>(mut hits: impl Iterator<Item = T>) -> Option<T> {
    let first = hits.next()?;
    hits.next().is_none().then_some(first)
}

// A page split can leave the largest child with most of the original
// content. Prefer its new index when it retains the original title and
// links to multiple chapters carrying distinct parts of the old page.
fn split_index<'a>(
    old: &Index,
    current: &Index,
    origin: &Passage,
    after: &'a Snapshot,
) -> Option<&'a Passage<'a>> {
    let (line, title) = old[origin.path].as_ref()?.headings.first()?;
    if *line != 1 {
        return None;
    }
    unique(after.pages.iter().filter(|p| {
        if !matches!(p.path.rsplit('/').next(), Some("README.md" | "index.md"))
            || old.contains_key(p.path)
        {
            return false;
        }
        let doc = current[p.path].as_ref().unwrap();
        if !doc
            .headings
            .first()
            .is_some_and(|(l, t)| l == line && t == title)
        {
            return false;
        }
        let mut children = BTreeSet::new();
        for (line, col, url) in &doc.links {
            let link = resolve::resolve(current, &BTreeMap::new(), p.path, *line, *col, url);
            if link.status != Status::Ok {
                continue;
            }
            let Some(path) = link.target else { continue };
            if old.contains_key(&path) || path == p.path {
                continue;
            }
            if let Some(child) = after.pages.iter().find(|x| x.path == path) {
                let n = child.signature.runs.len();
                if n >= 12
                    && origin
                        .signature
                        .shared(&child.signature, (n * 3).div_ceil(5))
                {
                    children.insert(path);
                }
            }
        }
        children.len() >= 2
    }))
}

// Another source must have changed its destination in the same sentence.
// Ignore conflicting edits and require either the same ID or matching text.
fn corroborated<'a>(
    before: &Snapshot,
    after: &'a Snapshot,
    origin: &Passage,
    source: &str,
) -> Option<&'a Passage<'a>> {
    let mut targets = BTreeSet::new();
    for (key, loc) in &before.sentences {
        if key.0 == source
            || !loc
                .as_ref()
                .is_some_and(|(path, line)| path == origin.path && *line == origin.line)
        {
            continue;
        }
        if let Some(Some(new)) = after.sentences.get(key) {
            targets.insert(new);
        }
    }
    let (path, line) = unique(targets.into_iter())?;
    let dest = after
        .sections
        .iter()
        .find(|p| p.path == path && p.line == *line && p.anchor.is_some())?;
    (dest.anchor == origin.anchor || origin.signature.shared(&dest.signature, 16)).then_some(dest)
}

fn neighbors<'a>(index: &'a Index, p: &Passage) -> Option<(&'a str, &'a str)> {
    let headings = &index[p.path].as_ref()?.headings;
    let middle = headings.binary_search_by_key(&p.line, |h| h.0).ok()?;
    Some((
        &headings.get(middle.checked_sub(1)?)?.1,
        &headings.get(middle + 1)?.1,
    ))
}

fn suggest(item: &Link, dest: &Passage) -> String {
    let mut path = if dest.path == item.source && dest.anchor.is_some() {
        String::new()
    } else {
        resolve::moved_path(&item.source, dest.path)
    };
    if item.url.split('#').next().unwrap().ends_with(".html") && path.ends_with(".md") {
        path.truncate(path.len() - 3);
        path.push_str(".html");
    }
    match dest.anchor {
        Some(anchor) => {
            const ESCAPE: &percent_encoding::AsciiSet = &CONTROLS
                .add(b' ')
                .add(b'%')
                .add(b'#')
                .add(b'(')
                .add(b')')
                .add(b'<')
                .add(b'>')
                .add(b'?');
            format!("{path}#{}", utf8_percent_encode(anchor, ESCAPE))
        }
        None => path,
    }
}

pub(super) fn repair(
    files: &Index,
    current: &[File],
    links: &mut [Link],
    previous: Previous,
) -> Result<Summary, String> {
    let old = index(&previous.files)?;
    let documents = old.values().flatten().count();
    if documents == 0 {
        return Err("Choose a previous folder with Markdown documents".into());
    }
    let summary = Summary {
        revision: previous.revision,
        documents,
        suggested: 0,
    };
    let mut broken = links
        .iter_mut()
        .filter(|l| {
            l.kind == Kind::Local
                && l.status == Status::Broken
                && !l.url.contains('?')
                && !l.url.chars().any(char::is_control)
        })
        .peekable();
    if broken.peek().is_none() {
        return Ok(summary);
    }
    let before = Snapshot::new(&old, &previous.files, true);
    let after = Snapshot::new(files, current, false);
    let sources: BTreeMap<_, _> = current
        .iter()
        .filter_map(|f| Some((&f.path, f.text.as_ref()?)))
        .collect();
    for item in broken {
        let section = item
            .url
            .split_once('#')
            .is_some_and(|(_, frag)| !frag.is_empty());
        let prior = prior_target(&old, &item.source, &item.url).or_else(|| {
            let line = sources[&item.source].lines().nth(item.line - 1)?;
            let key = citation(line, &item.url)?;
            unique(before.citations.get(&key)?.iter().cloned())
        });
        let Some((path, line)) = prior else { continue };
        // A previous valid target supersedes a filename-only or prefix guess.
        item.suggestion = None;
        let (from, to) = if section {
            (&before.sections, &after.sections)
        } else {
            (&before.pages, &after.pages)
        };
        let Some(origin) = from
            .iter()
            .find(|p| p.path == path && p.line == line && (!section || p.anchor.is_some()))
        else {
            continue;
        };
        let overview = if section {
            None
        } else {
            split_index(&old, files, origin, &after)
        };
        // If several new pages each carry substantial chunks of the old
        // document, its opening alone is not evidence for a page redirect.
        if !section
            && overview.is_none()
            && to
                .iter()
                .filter(|p| {
                    let n = p.signature.runs.len();
                    n >= 16
                        && !old.contains_key(p.path)
                        && origin.signature.shared(&p.signature, (n * 4).div_ceil(5))
                })
                .take(2)
                .count()
                > 1
        {
            continue;
        }
        let mut matches = to.iter().filter(|p| origin.signature.matches(&p.signature));
        let direct = matches.next();
        if overview.is_none() && matches.next().is_some() {
            continue;
        }
        let witness = section
            .then(|| corroborated(&before, &after, origin, &item.source))
            .flatten();
        if let (Some(direct), Some(other)) = (direct, witness) {
            if !std::ptr::eq(direct, other) {
                continue;
            }
        }
        let nearby = || {
            if !section {
                return None;
            }
            let bounds = neighbors(&old, origin)?;
            let n = origin.signature.runs.len();
            unique(to.iter().filter(|p| {
                p.path == origin.path
                    && p.anchor.is_some()
                    && neighbors(files, p) == Some(bounds)
                    && origin.signature.shared(
                        &p.signature,
                        16.max((n.min(p.signature.runs.len()) * 4).div_ceil(5)),
                    )
            }))
        };
        let Some(mut dest) = overview.or(direct).or(witness).or_else(nearby) else {
            continue;
        };
        if overview.is_none()
            && from.iter().any(|other| {
                !std::ptr::eq(other, origin) && other.signature.matches(&dest.signature)
            })
        {
            continue;
        }
        let mut reason = if overview.is_some() {
            "Original title and links to split chapters"
        } else if direct.is_none() && witness.is_some() {
            "Another document updated the same reference"
        } else if direct.is_none() {
            "Matching section text between unchanged headings"
        } else if !section {
            "Unique matching document text"
        } else if dest.anchor.is_some() {
            "Unique matching section text"
        } else {
            "Section text moved to the page introduction"
        };
        // When a section becomes the introduction but an inner section
        // keeps its ID, preserve that deep link only with body evidence.
        if section && dest.anchor.is_none() {
            if let Some(deep) = to
                .iter()
                .find(|p| p.path == dest.path && p.anchor == origin.anchor)
            {
                if !from
                    .iter()
                    .any(|p| p.path == path && p.signature.matches(&deep.signature))
                {
                    continue;
                }
                dest = deep;
                reason = "Matching introduction and retained section ID";
            }
        }
        let url = suggest(item, dest);
        let checked = resolve::resolve(
            files,
            &BTreeMap::new(),
            &item.source,
            item.line,
            item.column,
            &url,
        );
        if checked.status != Status::Ok
            || checked.target.as_deref() != Some(dest.path)
            || (dest.anchor.is_some() && checked.target_line != Some(dest.line))
        {
            continue;
        }
        item.history = Some(Evidence {
            previous_path: path,
            previous_line: line,
            path: dest.path.into(),
            line: dest.line,
            reason,
        });
        item.suggestion = Some(url);
    }
    Ok(summary)
}
