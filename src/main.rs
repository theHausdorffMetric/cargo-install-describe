use cargo_install_describe::{cargo, format};
use clap::Parser;
use regex::Regex;
use std::fs;

/// Cargo subcommand wrapper for proper `cargo install-describe` invocation
#[derive(Parser)]
#[command(name = "cargo")]
#[command(bin_name = "cargo")]
enum Cargo {
    /// List installed cargo binaries with descriptions and metadata
    InstallDescribe(CliArgs),
}

#[derive(clap::Args)]
#[command(
    version,
    about = "List installed cargo binaries with descriptions and metadata"
)]
struct CliArgs {
    /// Output format: markdown, json, plain, interactive
    #[arg(short, long, default_value = "interactive")]
    format: String,

    /// Output file (if not specified, prints to stdout)
    #[arg(short, long)]
    output: Option<String>,

    /// Filter packages by name (regex pattern)
    #[arg(long)]
    filter: Option<String>,

    /// Sort packages by field: name or version
    #[arg(short, long, default_value = "name")]
    sort: String,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let Cargo::InstallDescribe(cli) = Cargo::parse();

    // Parse format
    let format: format::Format = cli.format.parse().map_err(|_| {
        format!(
            "Invalid format '{}'. Valid formats: markdown, json, plain, interactive",
            cli.format
        )
    })?;

    // Get installed packages
    eprintln!("Fetching installed packages...");
    let mut packages = cargo::get_installed_packages()?;

    // Filter packages if pattern is provided
    if let Some(pattern) = &cli.filter {
        let re = Regex::new(pattern).map_err(|e| format!("Invalid regex pattern: {}", e))?;
        packages.retain(|pkg| re.is_match(&pkg.name));
    }

    // Enrich with metadata
    eprintln!("Fetching package metadata (this may take a moment)...");
    packages = cargo::enrich_packages(packages);

    // Sort packages
    match cli.sort.as_str() {
        "name" => packages.sort_by(|a, b| a.cmp_by_name(b)),
        "version" => packages.sort_by(|a, b| a.cmp_by_version(b)),
        other => {
            return Err(format!(
                "Invalid sort field '{}'. Valid fields: name, version",
                other
            ))
        }
    }

    // Format output
    let output = format::format_packages(&packages, format)?;

    // Write output
    if let Some(file_path) = &cli.output {
        fs::write(file_path, output).map_err(|e| format!("Failed to write to file: {}", e))?;
        eprintln!("Output written to {}", file_path);
    } else {
        print!("{}", output);
    }

    eprintln!("\nTotal packages: {}", packages.len());

    Ok(())
}
