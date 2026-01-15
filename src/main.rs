use clap::Parser;
use scribe::Scribe;
use std::fs;
use std::io::{self, Write};

#[derive(Parser)]
#[command(name = "scribe")]
#[command(about = "A deterministic, Rust-based semantic Markdown engine")]
struct Cli {
    /// Input markdown file
    input: String,
    
    /// Output file (stdout if not specified)
    #[arg(short, long)]
    output: Option<String>,
    
    /// Output format
    #[arg(short, long, default_value = "html")]
    format: String,
    
    /// Show diagnostics
    #[arg(short, long)]
    diagnostics: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    
    // Read input file
    let input_content = fs::read_to_string(&cli.input)?;
    
    // Process the document
    let mut scribe = Scribe::new();
    let processed = scribe.process(&input_content)?;
    
    // Show diagnostics if requested
    if cli.diagnostics {
        let diagnostics = processed.diagnostics();
        if !diagnostics.is_empty() {
            eprintln!("Diagnostics:");
            for diagnostic in diagnostics {
                eprintln!("  {}: {}", diagnostic.severity, diagnostic.message);
                if let Some(suggestion) = diagnostic.suggestion {
                    eprintln!("    Suggestion: {}", suggestion);
                }
            }
            eprintln!();
        }
    }
    
    // Generate output
    let output = match cli.format.as_str() {
        "html" => processed.to_html(),
        "json" => serde_json::to_string_pretty(&processed.graph)?,
        _ => return Err("Unsupported format".into()),
    };
    
    // Write output
    match cli.output {
        Some(path) => fs::write(path, output)?,
        None => print!("{}", output),
    }
    
    Ok(())
}
