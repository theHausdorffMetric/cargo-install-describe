//! What cargo itself recorded about its installs: `$CARGO_HOME/.crates2.json`.
//!
//! Every `cargo install` writes an entry there keyed by the package id
//! (`name version (source)`), with the binaries it produced. That file is
//! the authoritative list; parsing the human-readable `cargo install --list`
//! output is not needed.

use crate::error::Error;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where an installed package came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A registry such as crates.io (`registry+…` or `sparse+…`).
    Registry { index: String },
    /// A local path (`cargo install --path`).
    Path { path: PathBuf },
    /// A git repository (`cargo install --git`), with the checked-out revision.
    Git { url: String, rev: Option<String> },
}

impl Source {
    pub fn kind(&self) -> &'static str {
        match self {
            Source::Registry { .. } => "registry",
            Source::Path { .. } => "path",
            Source::Git { .. } => "git",
        }
    }
}

/// One installed package as cargo recorded it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    pub name: String,
    pub version: String,
    pub source: Source,
    pub bins: Vec<String>,
}

#[derive(Deserialize)]
struct Crates2 {
    installs: BTreeMap<String, InstallRecord>,
}

#[derive(Deserialize)]
struct InstallRecord {
    #[serde(default)]
    bins: Vec<String>,
}

/// `$CARGO_HOME`, or `~/.cargo` — the same rule cargo uses.
pub fn cargo_home(explicit: Option<&Path>) -> Result<PathBuf, Error> {
    if let Some(p) = explicit {
        return Ok(p.to_path_buf());
    }
    if let Some(p) = std::env::var_os("CARGO_HOME") {
        return Ok(PathBuf::from(p));
    }
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".cargo"))
        .ok_or(Error::NoCargoHome)
}

/// Read and parse `$CARGO_HOME/.crates2.json`.
pub fn read_installs(cargo_home: &Path) -> Result<Vec<Install>, Error> {
    let path = cargo_home.join(".crates2.json");
    let text = std::fs::read_to_string(&path).map_err(|source| Error::Io {
        path: path.clone(),
        source,
    })?;
    parse_crates2(&text, &path)
}

fn parse_crates2(text: &str, path: &Path) -> Result<Vec<Install>, Error> {
    let file: Crates2 = serde_json::from_str(text).map_err(|source| Error::Json {
        path: path.to_path_buf(),
        source,
    })?;
    file.installs
        .into_iter()
        .map(|(spec, record)| {
            let (name, version, source) = parse_spec(&spec)?;
            Ok(Install {
                name,
                version,
                source,
                bins: record.bins,
            })
        })
        .collect()
}

/// Parse a package id spec: `name version (kind+url[#rev])`.
pub fn parse_spec(spec: &str) -> Result<(String, String, Source), Error> {
    let bad = || Error::BadSpec(spec.to_string());
    let (name, rest) = spec.split_once(' ').ok_or_else(bad)?;
    let (version, rest) = rest.split_once(' ').ok_or_else(bad)?;
    let inner = rest
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .ok_or_else(bad)?;
    let (kind, url) = inner.split_once('+').ok_or_else(bad)?;
    let source = match kind {
        "registry" | "sparse" => Source::Registry {
            index: url.to_string(),
        },
        "path" => Source::Path {
            path: PathBuf::from(url.strip_prefix("file://").unwrap_or(url)),
        },
        "git" => {
            let (url, rev) = match url.split_once('#') {
                Some((u, r)) => (u, Some(r.to_string())),
                None => (url, None),
            };
            // `?branch=…` / `?tag=…` / `?rev=…` selectors are not part of the repo URL.
            let url = url.split('?').next().unwrap_or(url);
            Source::Git {
                url: url.to_string(),
                rev,
            }
        }
        _ => return Err(bad()),
    };
    if name.is_empty() || version.is_empty() {
        return Err(bad());
    }
    Ok((name.to_string(), version.to_string(), source))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_registry() {
        let (n, v, s) =
            parse_spec("bat 0.26.1 (registry+https://github.com/rust-lang/crates.io-index)")
                .unwrap();
        assert_eq!((n.as_str(), v.as_str()), ("bat", "0.26.1"));
        assert_eq!(
            s,
            Source::Registry {
                index: "https://github.com/rust-lang/crates.io-index".into()
            }
        );
    }

    #[test]
    fn spec_sparse_registry_counts_as_registry() {
        let (_, _, s) = parse_spec("x 1.0.0 (sparse+https://index.crates.io/)").unwrap();
        assert_eq!(s.kind(), "registry");
    }

    #[test]
    fn spec_path() {
        let (n, _, s) =
            parse_spec("aranet-oxide 0.0.1 (path+file:///home/dan/dev/ideas/aranet-oxide)")
                .unwrap();
        assert_eq!(n, "aranet-oxide");
        assert_eq!(
            s,
            Source::Path {
                path: PathBuf::from("/home/dan/dev/ideas/aranet-oxide")
            }
        );
    }

    #[test]
    fn spec_git_with_rev_and_branch_selector() {
        let (_, _, s) = parse_spec(
            "yara-x-cli 1.20.0 (git+https://github.com/VirusTotal/yara-x?branch=main#02a0ddda2f1d)",
        )
        .unwrap();
        assert_eq!(
            s,
            Source::Git {
                url: "https://github.com/VirusTotal/yara-x".into(),
                rev: Some("02a0ddda2f1d".into())
            }
        );
    }

    #[test]
    fn spec_rejects_garbage() {
        for bad in [
            "",
            "bat",
            "bat 0.1.0",
            "bat 0.1.0 registry+x",
            "bat 0.1.0 (ftp+x)",
        ] {
            assert!(matches!(parse_spec(bad), Err(Error::BadSpec(_))), "{bad:?}");
        }
    }

    #[test]
    fn crates2_parses_and_sorts_by_key() {
        let text = r#"{"installs":{
            "eza 0.23.4 (registry+https://github.com/rust-lang/crates.io-index)":{"bins":["eza"],"features":[]},
            "bat 0.26.1 (registry+https://github.com/rust-lang/crates.io-index)":{"bins":["bat"]},
            "tool 0.1.0 (path+file:///tmp/tool)":{"bins":["tool-a","tool-b"]}
        }}"#;
        let installs = parse_crates2(text, Path::new("test")).unwrap();
        let names: Vec<&str> = installs.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["bat", "eza", "tool"]);
        assert_eq!(installs[2].bins, ["tool-a", "tool-b"]);
        assert_eq!(installs[2].source.kind(), "path");
    }

    #[test]
    fn crates2_rejects_malformed_json() {
        assert!(matches!(
            parse_crates2("{", Path::new("t")),
            Err(Error::Json { .. })
        ));
    }
}
