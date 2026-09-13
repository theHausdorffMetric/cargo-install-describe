//! Metadata out of a `Cargo.toml` — from a directory (resolving workspace
//! inheritance) or straight out of a `.crate` tarball in cargo's cache.

use crate::error::Error;
use std::io::Read;
use std::path::Path;
use toml::Value;

/// The `[package]` fields this tool shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata {
    pub description: Option<String>,
    pub homepage: Option<String>,
    pub repository: Option<String>,
    pub license: Option<String>,
    pub rust_version: Option<String>,
}

/// Parse manifest text. `workspace` is the root manifest to resolve
/// `field.workspace = true` against, when the caller found one.
pub fn from_toml_str(
    text: &str,
    path: &Path,
    workspace: Option<&Value>,
) -> Result<Metadata, Error> {
    let doc: Value = toml::from_str(text).map_err(|source| Error::Toml {
        path: path.to_path_buf(),
        source,
    })?;
    let package = doc.get("package");
    let ws_package = workspace
        .and_then(|w| w.get("workspace"))
        .and_then(|w| w.get("package"));
    let field = |key: &str| -> Option<String> {
        let value = package?.get(key)?;
        match value {
            Value::String(s) => Some(s.clone()),
            Value::Table(t) if t.get("workspace").and_then(Value::as_bool) == Some(true) => {
                ws_package?.get(key)?.as_str().map(str::to_string)
            }
            _ => None,
        }
    };
    Ok(Metadata {
        description: field("description").map(|d| normalise_description(&d)),
        homepage: field("homepage"),
        repository: field("repository"),
        license: field("license"),
        rust_version: field("rust-version"),
    })
}

/// Collapse a multi-line TOML description into one line.
pub fn normalise_description(raw: &str) -> String {
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Read `dir/Cargo.toml`; if it inherits fields from a workspace, find the
/// workspace root by walking up.
pub fn from_dir(dir: &Path) -> Result<Metadata, Error> {
    let path = dir.join("Cargo.toml");
    let text = read(&path)?;
    let workspace = if text.contains("workspace = true") {
        find_workspace_root(dir)?
    } else {
        None
    };
    from_toml_str(&text, &path, workspace.as_ref())
}

fn find_workspace_root(start: &Path) -> Result<Option<Value>, Error> {
    for dir in start.ancestors() {
        let candidate = dir.join("Cargo.toml");
        if !candidate.is_file() {
            continue;
        }
        let text = read(&candidate)?;
        let doc: Value = toml::from_str(&text).map_err(|source| Error::Toml {
            path: candidate.clone(),
            source,
        })?;
        if doc.get("workspace").is_some() {
            return Ok(Some(doc));
        }
    }
    Ok(None)
}

/// Read the manifest out of a `.crate` file (a gzipped tarball whose single
/// top-level directory is `name-version/`). Published manifests are
/// normalised by cargo, so no workspace resolution is needed.
pub fn from_crate_tarball(path: &Path) -> Result<Metadata, Error> {
    let file = std::fs::File::open(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(file));
    let io = |source| Error::Io {
        path: path.to_path_buf(),
        source,
    };
    for entry in archive.entries().map_err(io)? {
        let mut entry = entry.map_err(io)?;
        let entry_path = entry.path().map_err(io)?.into_owned();
        let is_manifest = entry_path.file_name().is_some_and(|n| n == "Cargo.toml")
            && entry_path.components().count() == 2;
        if is_manifest {
            let mut text = String::new();
            entry.read_to_string(&mut text).map_err(io)?;
            return from_toml_str(&text, path, None);
        }
    }
    Err(Error::Io {
        path: path.to_path_buf(),
        source: std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "no Cargo.toml in the crate archive",
        ),
    })
}

fn read(path: &Path) -> Result<String, Error> {
    std::fs::read_to_string(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// Directory of an extracted registry source or a path install, if it has a manifest.
pub fn has_manifest(dir: &Path) -> bool {
    dir.join("Cargo.toml").is_file()
}

/// A scratch directory helper for tests.
#[cfg(test)]
pub(crate) fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cargo-install-describe-test-{}-{}",
        tag,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: &str = r#"
[package]
name = "bat"
version = "0.26.1"
description = "A cat(1) clone with wings."
homepage = "https://github.com/sharkdp/bat"
repository = "https://github.com/sharkdp/bat"
license = "MIT OR Apache-2.0"
rust-version = "1.74"
"#;

    #[test]
    fn plain_manifest() {
        let m = from_toml_str(PLAIN, Path::new("t"), None).unwrap();
        assert_eq!(m.description.as_deref(), Some("A cat(1) clone with wings."));
        assert_eq!(m.license.as_deref(), Some("MIT OR Apache-2.0"));
        assert_eq!(m.rust_version.as_deref(), Some("1.74"));
    }

    #[test]
    fn multi_line_description_is_one_line() {
        let text = "[package]\nname = \"rg\"\nversion = \"1.0.0\"\ndescription = \"\"\"\nripgrep is a line-oriented search tool that recursively searches the current\ndirectory for a regex pattern.\n\"\"\"\n";
        let m = from_toml_str(text, Path::new("t"), None).unwrap();
        assert_eq!(
            m.description.as_deref(),
            Some(
                "ripgrep is a line-oriented search tool that recursively searches the current directory for a regex pattern."
            )
        );
    }

    #[test]
    fn missing_fields_are_none_not_errors() {
        let m = from_toml_str(
            "[package]\nname = \"x\"\nversion = \"0.1.0\"\n",
            Path::new("t"),
            None,
        )
        .unwrap();
        assert_eq!(m, Metadata::default());
    }

    #[test]
    fn workspace_inheritance_resolves_against_root() {
        let ws: Value = toml::from_str(
            "[workspace]\nmembers = [\"a\"]\n[workspace.package]\nlicense = \"MIT\"\nrepository = \"https://example.org/ws\"\n",
        )
        .unwrap();
        let member = "[package]\nname = \"a\"\nversion = \"0.1.0\"\nlicense.workspace = true\nrepository = { workspace = true }\ndescription = \"own\"\n";
        let m = from_toml_str(member, Path::new("t"), Some(&ws)).unwrap();
        assert_eq!(m.license.as_deref(), Some("MIT"));
        assert_eq!(m.repository.as_deref(), Some("https://example.org/ws"));
        assert_eq!(m.description.as_deref(), Some("own"));
        // without a root, inherited fields are simply absent
        let m = from_toml_str(member, Path::new("t"), None).unwrap();
        assert!(m.license.is_none());
    }

    #[test]
    fn from_dir_walks_up_to_the_workspace_root() {
        let root = temp_dir("ws");
        std::fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"tool\"]\n[workspace.package]\nlicense = \"Apache-2.0\"\n",
        )
        .unwrap();
        let member = root.join("tool");
        std::fs::create_dir_all(&member).unwrap();
        std::fs::write(
            member.join("Cargo.toml"),
            "[package]\nname = \"tool\"\nversion = \"0.1.0\"\nlicense.workspace = true\ndescription = \"a tool\"\n",
        )
        .unwrap();
        let m = from_dir(&member).unwrap();
        assert_eq!(m.license.as_deref(), Some("Apache-2.0"));
        assert_eq!(m.description.as_deref(), Some("a tool"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn from_dir_reports_a_missing_manifest() {
        let dir = temp_dir("nomanifest");
        assert!(matches!(from_dir(&dir), Err(Error::Io { .. })));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn crate_tarball_manifest() {
        let dir = temp_dir("tarball");
        let crate_path = dir.join("bat-0.26.1.crate");
        {
            let file = std::fs::File::create(&crate_path).unwrap();
            let gz = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
            let mut builder = tar::Builder::new(gz);
            let mut header = tar::Header::new_gnu();
            header.set_size(PLAIN.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append_data(&mut header, "bat-0.26.1/Cargo.toml", PLAIN.as_bytes())
                .unwrap();
            builder.into_inner().unwrap().finish().unwrap();
        }
        let m = from_crate_tarball(&crate_path).unwrap();
        assert_eq!(
            m.homepage.as_deref(),
            Some("https://github.com/sharkdp/bat")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
