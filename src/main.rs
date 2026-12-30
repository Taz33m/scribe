use clap::{Parser, ValueEnum};
use scribe::links::{disk, Report, Status};
use scribe::transform::{OutlineTransformer, SummaryTransformer};
use scribe::{Scribe, Severity, Transformer};
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::ExitCode;

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Html,
    Json,
    Outline,
    Summary,
}

#[derive(Parser)]
#[command(
    version,
    about = "Review Markdown links and decisions, or export a document"
)]
struct Cli {
    /// Markdown path or - for stdin. Use --links for a project directory.
    input: String,

    /// Write the result to this file instead of stdout
    #[arg(short, long)]
    output: Option<String>,

    /// Output format (default HTML, no output with --check alone)
    #[arg(short, long)]
    format: Option<Format>,

    /// Print findings to stderr
    #[arg(short, long)]
    diagnostics: bool,

    /// Print findings and exit 1 on warnings or errors
    #[arg(long)]
    check: bool,

    /// Review Markdown links and images in a directory or file. Exit 1 on broken links
    #[arg(long)]
    links: bool,

    /// Also check public HTTP(S) URLs. Sends network requests. Implies --links
    #[arg(long)]
    external: bool,

    /// Maximum unique web destinations for --external
    #[arg(long, requires = "external")]
    limit: Option<usize>,

    /// Project boundary for reviewing links from one Markdown file
    #[arg(long)]
    root: Option<std::path::PathBuf>,

    /// Compare Markdown destinations with built HTML and check emitted links
    #[arg(long, value_name = "DIR")]
    site: Option<std::path::PathBuf>,

    /// Trace broken links to a local Git revision, e.g. HEAD~1. Implies --links
    #[arg(long, value_name = "REV", conflicts_with = "previous")]
    history: Option<String>,

    /// Compare with an exported earlier Markdown tree. Implies --links
    #[arg(long, value_name = "DIR")]
    previous: Option<std::path::PathBuf>,

    /// Page routing rules for --site (default auto)
    #[arg(long, requires = "site", value_enum)]
    generator: Option<scribe::links::site::Generator>,
}

fn show_links(report: &Report, verbose: bool) {
    let (mut ok, mut broken, mut uncertain, mut skipped) = (0, 0, 0, 0);
    for link in &report.links {
        match link.status {
            Status::Ok => ok += 1,
            Status::Broken => broken += 1,
            Status::Uncertain => uncertain += 1,
            Status::Skipped => skipped += 1,
        }
        let change = link
            .build
            .as_ref()
            .is_some_and(|build| build.source_status != link.status);
        if change || verbose || matches!(link.status, Status::Broken | Status::Uncertain) {
            let code = link
                .http_status
                .map(|s| format!(" (HTTP {s})"))
                .unwrap_or_default();
            eprintln!(
                "{}:{}:{}: {:?}: {}{code} — {:?}",
                link.source.escape_debug(),
                link.line,
                link.column,
                link.status,
                link.reason,
                link.url
            );
            if let Some(build) = &link.build {
                let page = build.page.as_deref().unwrap_or("unmapped");
                let anchor = build
                    .anchor
                    .as_ref()
                    .map(|s| format!("#{s}"))
                    .unwrap_or_default();
                eprintln!(
                    "  Markdown {:?} · HTML {:?}",
                    build.source_status,
                    format!("{page}{anchor}")
                );
            }
            if let Some(h) = &link.history {
                eprintln!(
                    "  {} · {}:{} → {}:{}",
                    h.reason,
                    h.previous_path.escape_debug(),
                    h.previous_line,
                    h.path.escape_debug(),
                    h.line
                );
            }
            if let Some(suggestion) = &link.suggestion {
                eprintln!("  Try {suggestion:?}");
            }
        }
    }
    if let Some(summary) = &report.history {
        eprintln!(
            "Baseline {} · {} documents · {} suggested repairs",
            summary.revision.escape_debug(),
            summary.documents,
            summary.suggested
        );
    }
    if let Some(site) = &report.site {
        for item in &site.findings {
            eprintln!(
                "HTML {}:{}: {:?}: {} — {:?}",
                item.source.escape_debug(),
                item.line,
                item.status,
                item.reason,
                item.url
            );
            if let Some(suggestion) = &item.suggestion {
                eprintln!("  Try {suggestion:?}");
            }
        }
        eprintln!(
            "{} HTML pages · {} verified · {} broken · {} uncertain · {} skipped",
            site.pages,
            site.checked - site.broken,
            site.broken,
            site.uncertain,
            site.skipped
        );
        let omitted = site.broken + site.uncertain - site.findings.len();
        if omitted > 0 {
            eprintln!("{omitted} additional HTML findings omitted");
        }
    }
    let suffix = if report.documents == 1 { "" } else { "s" };
    eprintln!("{} document{suffix} · {ok} verified · {broken} broken · {uncertain} uncertain · {skipped} skipped",report.documents);
}

fn check_links(cli: Cli) -> Result<bool, Box<dyn std::error::Error>> {
    if cli
        .format
        .is_some_and(|format| !matches!(format, Format::Json))
    {
        return Err("--links supports text diagnostics or -f json".into());
    }
    let site = cli
        .site
        .as_deref()
        .map(|path| (path, cli.generator.unwrap_or_default()));
    let baseline = cli
        .history
        .as_deref()
        .map(disk::Baseline::Git)
        .or_else(|| cli.previous.as_deref().map(disk::Baseline::Folder));
    let mut report = disk::scan_review(Path::new(&cli.input), cli.root.as_deref(), site, baseline)?;
    if cli.external {
        report.check_external(cli.limit.unwrap_or(25));
    }
    report.redact_external();
    let failed = report.site.as_ref().is_some_and(|s| s.broken > 0)
        || report.links.iter().any(|l| l.status == Status::Broken);
    if cli.format.is_none() && cli.output.is_none() || cli.diagnostics || cli.check {
        show_links(&report, cli.diagnostics);
    }
    if cli.format.is_some() || cli.output.is_some() {
        let data = serde_json::to_vec_pretty(&report)?;
        if let Some(path) = cli.output {
            fs::File::create_new(&path)
                .map_err(|e| format!("{path}: {e}"))?
                .write_all(&data)?;
        } else if let Err(e) = io::stdout().lock().write_all(&data) {
            if e.kind() != io::ErrorKind::BrokenPipe {
                return Err(e.into());
            }
        }
    }
    Ok(failed)
}

fn run(cli: Cli) -> Result<bool, Box<dyn std::error::Error>> {
    if cli.links
        || cli.external
        || cli.site.is_some()
        || cli.previous.is_some()
        || cli.history.is_some()
    {
        return check_links(cli);
    }
    if cli.root.is_some() {
        return Err("--root requires --links, --site or --external".into());
    }
    let mut input = String::new();
    if cli.input == "-" {
        io::stdin().read_to_string(&mut input)?;
    } else {
        input = fs::read_to_string(&cli.input).map_err(|e| format!("{}: {e}", cli.input))?;
        if let Some(path) = &cli.output {
            if Path::new(path).exists() && same_file::is_same_file(&cli.input, path)? {
                return Err("input and output refer to the same file".into());
            }
        }
    }

    let processed = Scribe::new().process(&input)?;
    let mut failed = false;
    if cli.check || cli.diagnostics {
        for d in processed.graph.diagnostics() {
            failed |= matches!(d.severity, Severity::Warning | Severity::Error);
            let location = d
                .location
                .map(|(l, c)| format!(":{l}:{c}"))
                .unwrap_or_default();
            eprintln!("{}{location}: {}: {}", cli.input, d.severity, d.message);
            if let Some(hint) = &d.suggestion {
                eprintln!("  {hint}");
            }
        }
    }
    if !cli.check || cli.format.is_some() || cli.output.is_some() {
        let output = match cli.format.unwrap_or(Format::Html) {
            Format::Html => processed.to_html(),
            Format::Json => serde_json::to_string_pretty(&processed.graph)?,
            Format::Outline => {
                OutlineTransformer::new().transform(&processed.document, &processed.graph)
            }
            Format::Summary => {
                SummaryTransformer::new().transform(&processed.document, &processed.graph)
            }
        };
        match cli.output {
            Some(path) => fs::write(&path, output).map_err(|e| format!("{path}: {e}"))?,
            None => {
                if let Err(e) = io::stdout().lock().write_all(output.as_bytes()) {
                    if e.kind() != io::ErrorKind::BrokenPipe {
                        return Err(e.into());
                    }
                }
            }
        }
    }
    Ok(cli.check && failed)
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(false) => ExitCode::SUCCESS,
        Ok(true) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("scribe: {e}");
            ExitCode::from(2)
        }
    }
}
