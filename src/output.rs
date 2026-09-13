//! The four output formats. Colour is a caller decision (terminal, `NO_COLOR`,
//! `--color`), never assumed.

use crate::error::Error;
use crate::installs::Source;
use crate::metadata::{Described, Origin};
use owo_colors::OwoColorize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Interactive,
    Markdown,
    Json,
    Plain,
}

pub fn render(packages: &[Described], format: Format, color: bool) -> Result<String, Error> {
    Ok(match format {
        Format::Interactive => interactive(packages, color),
        Format::Markdown => markdown(packages),
        Format::Json => json(packages)?,
        Format::Plain => plain(packages),
    })
}

/// `source` column text: `registry`, `path:/dir`, `git:url@rev`.
fn source_label(source: &Source) -> String {
    match source {
        Source::Registry { .. } => "registry".to_string(),
        Source::Path { path } => format!("path:{}", path.display()),
        Source::Git { url, rev } => match rev {
            Some(r) => format!("git:{url}@{}", r.chars().take(7).collect::<String>()),
            None => format!("git:{url}"),
        },
    }
}

fn plain(packages: &[Described]) -> String {
    let mut out = String::new();
    for p in packages {
        out.push_str(&p.install.name);
        out.push(' ');
        out.push_str(&p.install.version);
        if !matches!(p.install.source, Source::Registry { .. }) {
            out.push_str(&format!(" [{}]", source_label(&p.install.source)));
        }
        if let Some(d) = &p.meta.description {
            out.push_str(" - ");
            out.push_str(d);
        }
        out.push('\n');
    }
    out
}

fn markdown(packages: &[Described]) -> String {
    let mut out = String::from(
        "| Package | Version | Source | Description | Homepage | License |\n|---|---|---|---|---|---|\n",
    );
    for p in packages {
        let cell = |s: Option<&str>| escape_cell(s.unwrap_or(""));
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} |\n",
            escape_cell(&p.install.name),
            escape_cell(&p.install.version),
            escape_cell(&source_label(&p.install.source)),
            cell(p.meta.description.as_deref()),
            cell(p.meta.homepage.as_deref()),
            cell(p.meta.license.as_deref()),
        ));
    }
    out
}

/// A table cell must not contain `|` or line breaks.
fn escape_cell(s: &str) -> String {
    s.replace('|', "\\|")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn interactive(packages: &[Described], color: bool) -> String {
    let paint = |s: &str, f: &dyn Fn(&str) -> String| if color { f(s) } else { s.to_string() };
    let mut out = String::new();
    for p in packages {
        let name = paint(&p.install.name, &|s| s.cyan().bold().to_string());
        let version = paint(&p.install.version, &|s| s.green().to_string());
        out.push_str(&format!("{name} {version}"));
        if !matches!(p.install.source, Source::Registry { .. }) {
            let src = source_label(&p.install.source);
            out.push_str(&format!("  {}", paint(&src, &|s| s.dimmed().to_string())));
        }
        out.push('\n');
        match &p.meta.description {
            Some(d) => out.push_str(&format!("  {d}\n")),
            None => out.push_str(&format!(
                "  {}\n",
                paint("no description", &|s| s.dimmed().to_string())
            )),
        }
        if let Some(h) = &p.meta.homepage {
            out.push_str(&format!(
                "  {} {}\n",
                paint("→", &|s| s.blue().to_string()),
                paint(h, &|s| s.blue().to_string())
            ));
        }
        let mut extras = Vec::new();
        if let Some(l) = &p.meta.license {
            extras.push(l.clone());
        }
        if p.install.bins != [p.install.name.clone()] && !p.install.bins.is_empty() {
            extras.push(format!("bins: {}", p.install.bins.join(", ")));
        }
        if !extras.is_empty() {
            out.push_str(&format!(
                "  {}\n",
                paint(&extras.join(" · "), &|s| s.dimmed().to_string())
            ));
        }
        out.push('\n');
    }
    out
}

#[derive(serde::Serialize)]
struct JsonPackage<'a> {
    name: &'a str,
    version: &'a str,
    source: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rev: Option<&'a str>,
    bins: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    homepage: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    repository: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    license: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rust_version: Option<&'a str>,
    metadata_from: Origin,
}

fn json(packages: &[Described]) -> Result<String, Error> {
    #[derive(serde::Serialize)]
    struct Doc<'a> {
        packages: Vec<JsonPackage<'a>>,
    }
    let packages = packages
        .iter()
        .map(|p| {
            let (path, url, rev) = match &p.install.source {
                Source::Registry { .. } => (None, None, None),
                Source::Path { path } => (Some(path.display().to_string()), None, None),
                Source::Git { url, rev } => (None, Some(url.as_str()), rev.as_deref()),
            };
            JsonPackage {
                name: &p.install.name,
                version: &p.install.version,
                source: p.install.source.kind(),
                path,
                url,
                rev,
                bins: &p.install.bins,
                description: p.meta.description.as_deref(),
                homepage: p.meta.homepage.as_deref(),
                repository: p.meta.repository.as_deref(),
                license: p.meta.license.as_deref(),
                rust_version: p.meta.rust_version.as_deref(),
                metadata_from: p.origin,
            }
        })
        .collect();
    serde_json::to_string_pretty(&Doc { packages }).map_err(Error::JsonOut)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::installs::Install;
    use crate::manifest::Metadata;

    fn sample() -> Vec<Described> {
        vec![
            Described {
                install: Install {
                    name: "bat".into(),
                    version: "0.26.1".into(),
                    source: Source::Registry { index: "x".into() },
                    bins: vec!["bat".into()],
                },
                meta: Metadata {
                    description: Some("A cat(1) clone | with wings.".into()),
                    homepage: Some("https://github.com/sharkdp/bat".into()),
                    repository: None,
                    license: Some("MIT OR Apache-2.0".into()),
                    rust_version: None,
                },
                origin: Origin::RegistryCache,
            },
            Described {
                install: Install {
                    name: "tool".into(),
                    version: "0.1.0".into(),
                    source: Source::Path {
                        path: "/src/tool".into(),
                    },
                    bins: vec!["tool-a".into(), "tool-b".into()],
                },
                meta: Metadata::default(),
                origin: Origin::None,
            },
        ]
    }

    #[test]
    fn plain_lines() {
        let out = plain(&sample());
        assert_eq!(
            out,
            "bat 0.26.1 - A cat(1) clone | with wings.\ntool 0.1.0 [path:/src/tool]\n"
        );
    }

    #[test]
    fn markdown_escapes_pipes_and_has_header() {
        let out = markdown(&sample());
        assert!(out.starts_with(
            "| Package | Version | Source | Description | Homepage | License |\n|---|"
        ));
        assert!(out.contains("| bat | 0.26.1 | registry | A cat(1) clone \\| with wings. | https://github.com/sharkdp/bat | MIT OR Apache-2.0 |"));
        assert!(out.contains("| tool | 0.1.0 | path:/src/tool |  |  |  |"));
    }

    #[test]
    fn interactive_without_color_has_no_escapes() {
        let out = interactive(&sample(), false);
        assert!(!out.contains('\x1b'));
        assert!(out.contains("bat 0.26.1\n  A cat(1) clone | with wings.\n  → https://github.com/sharkdp/bat\n  MIT OR Apache-2.0\n"));
        assert!(
            out.contains("tool 0.1.0  path:/src/tool\n  no description\n  bins: tool-a, tool-b\n")
        );
    }

    #[test]
    fn interactive_with_color_has_escapes() {
        assert!(interactive(&sample(), true).contains('\x1b'));
    }

    #[test]
    fn json_shape() {
        let out = json(&sample()).unwrap();
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        let p = &v["packages"];
        assert_eq!(p[0]["name"], "bat");
        assert_eq!(p[0]["source"], "registry");
        assert_eq!(p[0]["metadata_from"], "registry-cache");
        assert!(p[0].get("path").is_none());
        assert_eq!(p[1]["path"], "/src/tool");
        assert_eq!(p[1]["bins"], serde_json::json!(["tool-a", "tool-b"]));
        assert!(p[1].get("description").is_none());
        assert_eq!(p[1]["metadata_from"], "none");
    }
}
