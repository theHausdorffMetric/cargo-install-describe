//! `cargo install-describe` — list installed cargo binaries with descriptions and metadata.

mod error;
mod installs;
mod manifest;
mod metadata;
mod output;

use clap::{Parser, ValueEnum};
use error::Error;
use metadata::{Described, Origin};
use std::io::{IsTerminal, Write};
use std::path::PathBuf;

/// Wrapper so that `cargo install-describe` and `cargo-install-describe install-describe` both parse.
#[derive(Parser)]
#[command(name = "cargo", bin_name = "cargo")]
enum Cargo {
    /// List installed cargo binaries with descriptions and metadata
    #[command(name = "install-describe", version)]
    InstallDescribe(Cli),
}

#[derive(clap::Args)]
struct Cli {
    /// Output format (auto: interactive on a terminal, plain otherwise)
    #[arg(short, long, value_enum, default_value_t = FormatArg::Auto)]
    format: FormatArg,

    /// Write to this file instead of stdout
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Keep only packages whose name matches this regular expression
    #[arg(long, value_name = "REGEX")]
    filter: Option<String>,

    /// Sort order
    #[arg(short, long, value_enum, default_value_t = SortArg::Name)]
    sort: SortArg,

    /// Colour: auto (terminal and no NO_COLOR), always, never
    #[arg(long, value_enum, default_value_t = ColorArg::Auto)]
    color: ColorArg,

    /// Never run `cargo info`; packages without local metadata stay blank
    #[arg(long)]
    offline: bool,

    /// Cargo home directory (default: $CARGO_HOME, else ~/.cargo)
    #[arg(long, value_name = "DIR")]
    cargo_home: Option<PathBuf>,
}

#[derive(Clone, Copy, ValueEnum, PartialEq, Eq)]
enum FormatArg {
    Auto,
    #[value(alias = "colored")]
    Interactive,
    #[value(alias = "md", alias = "table")]
    Markdown,
    Json,
    #[value(alias = "text")]
    Plain,
}

#[derive(Clone, Copy, ValueEnum)]
enum SortArg {
    Name,
    Version,
}

#[derive(Clone, Copy, ValueEnum)]
enum ColorArg {
    Auto,
    Always,
    Never,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Error> {
    let Cargo::InstallDescribe(cli) = Cargo::parse();
    let stdout_is_terminal = std::io::stdout().is_terminal();
    let to_stdout = cli.output.is_none();

    let format = match cli.format {
        FormatArg::Auto if to_stdout && stdout_is_terminal => output::Format::Interactive,
        FormatArg::Auto | FormatArg::Plain => output::Format::Plain,
        FormatArg::Interactive => output::Format::Interactive,
        FormatArg::Markdown => output::Format::Markdown,
        FormatArg::Json => output::Format::Json,
    };
    let color = match cli.color {
        ColorArg::Always => true,
        ColorArg::Never => false,
        ColorArg::Auto => to_stdout && stdout_is_terminal && std::env::var_os("NO_COLOR").is_none(),
    };
    let filter = cli.filter.as_deref().map(regex::Regex::new).transpose()?;

    let cargo_home = installs::cargo_home(cli.cargo_home.as_deref())?;
    let mut installs = installs::read_installs(&cargo_home)?;
    if let Some(re) = &filter {
        installs.retain(|i| re.is_match(&i.name));
    }

    // Local metadata first; remember who needs the network.
    let mut packages: Vec<Described> = installs
        .into_iter()
        .map(|install| {
            let (meta, origin) = metadata::resolve_local(&cargo_home, &install);
            Described {
                install,
                meta,
                origin,
            }
        })
        .collect();
    let pending: Vec<(usize, String, String)> = packages
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            p.origin == Origin::None
                && matches!(p.install.source, installs::Source::Registry { .. })
        })
        .map(|(i, p)| (i, p.install.name.clone(), p.install.version.clone()))
        .collect();

    let mut failures = 0usize;
    if !pending.is_empty() && !cli.offline {
        eprintln!(
            "{} package(s) without local metadata — asking `cargo info` …",
            pending.len()
        );
        for (idx, result) in metadata::fetch_many(&pending, 4) {
            match result {
                Ok(meta) => {
                    packages[idx].meta = meta;
                    packages[idx].origin = Origin::CargoInfo;
                }
                Err(_) => failures += 1,
            }
        }
    }

    match cli.sort {
        SortArg::Name => packages.sort_by_key(|p| p.install.name.to_lowercase()),
        SortArg::Version => {
            packages.sort_by(|a, b| cmp_version(&a.install.version, &b.install.version))
        }
    }

    let text = output::render(&packages, format, color)?;
    match &cli.output {
        Some(path) => {
            std::fs::write(path, text).map_err(|source| Error::Io {
                path: path.clone(),
                source,
            })?;
            eprintln!("written to {}", path.display());
        }
        None => {
            let mut out = std::io::stdout().lock();
            out.write_all(text.as_bytes())
                .and_then(|()| out.flush())
                .map_err(|source| Error::Io {
                    path: PathBuf::from("<stdout>"),
                    source,
                })?;
        }
    }

    let blank = packages.iter().filter(|p| p.origin == Origin::None).count();
    let mut summary = format!("{} package(s)", packages.len());
    if blank > 0 {
        summary.push_str(&format!(", {blank} without metadata"));
    }
    if failures > 0 {
        summary.push_str(&format!(" ({failures} `cargo info` lookup(s) failed)"));
    } else if !pending.is_empty() && cli.offline {
        summary.push_str(" (--offline: no `cargo info` lookups)");
    }
    eprintln!("{summary}");
    Ok(())
}

/// Semantic version order, falling back to string order for unparsable versions.
fn cmp_version(a: &str, b: &str) -> std::cmp::Ordering {
    match (semver::Version::parse(a), semver::Version::parse(b)) {
        (Ok(a), Ok(b)) => a.cmp(&b),
        _ => a.cmp(b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_order_is_semantic() {
        assert_eq!(cmp_version("1.9.0", "1.10.0"), std::cmp::Ordering::Less);
        assert_eq!(
            cmp_version("1.0.0-beta.1", "1.0.0"),
            std::cmp::Ordering::Less
        );
        assert_eq!(cmp_version("weird", "1.0.0"), "weird".cmp("1.0.0"));
    }

    #[test]
    fn cli_parses_as_cargo_subcommand() {
        let Cargo::InstallDescribe(cli) = Cargo::try_parse_from([
            "cargo",
            "install-describe",
            "--format",
            "md",
            "--sort",
            "version",
            "--offline",
        ])
        .unwrap();
        assert!(matches!(cli.format, FormatArg::Markdown));
        assert!(matches!(cli.sort, SortArg::Version));
        assert!(cli.offline);
        assert!(Cargo::try_parse_from(["cargo", "install-describe", "--sort", "bogus"]).is_err());
        assert!(Cargo::try_parse_from(["cargo", "install-describe", "--format", "yaml"]).is_err());
    }
}
