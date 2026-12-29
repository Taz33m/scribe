use clap::{Parser, ValueEnum};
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
    /// Markdown path, or - to read stdin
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
}

fn run(cli: Cli) -> Result<bool, Box<dyn std::error::Error>> {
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
