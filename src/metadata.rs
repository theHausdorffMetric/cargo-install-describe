//! Find each install's metadata without asking the network: the extracted
//! source in `registry/src`, the cached `.crate` in `registry/cache`, the
//! manifest at a path install, or a git checkout. `cargo info name@version`
//! is the last resort for registry crates whose local copies were cleaned,
//! and every one of those calls is counted and reported.

use crate::installs::{Install, Source};
use crate::manifest::{self, Metadata};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

/// Where the metadata came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    /// `$CARGO_HOME/registry/src/…/name-version/Cargo.toml`
    RegistrySource,
    /// `$CARGO_HOME/registry/cache/…/name-version.crate`
    RegistryCache,
    /// The manifest at the recorded path (path installs).
    PathManifest,
    /// A git checkout under `$CARGO_HOME/git/checkouts`.
    GitCheckout,
    /// `cargo info name@version`.
    CargoInfo,
    /// Nothing found; fields are blank.
    None,
}

/// An install with whatever metadata could be found for it.
#[derive(Debug, Clone)]
pub struct Described {
    pub install: Install,
    pub meta: Metadata,
    pub origin: Origin,
}

/// Local lookup only; never fails — a missing or unreadable source just yields nothing.
pub fn resolve_local(cargo_home: &Path, install: &Install) -> (Metadata, Origin) {
    let name_version = format!("{}-{}", install.name, install.version);
    match &install.source {
        Source::Registry { .. } => {
            for index_dir in subdirs(&cargo_home.join("registry").join("src")) {
                let dir = index_dir.join(&name_version);
                if manifest::has_manifest(&dir)
                    && let Ok(meta) = manifest::from_dir(&dir)
                {
                    return (meta, Origin::RegistrySource);
                }
            }
            for index_dir in subdirs(&cargo_home.join("registry").join("cache")) {
                let file = index_dir.join(format!("{name_version}.crate"));
                if file.is_file()
                    && let Ok(meta) = manifest::from_crate_tarball(&file)
                {
                    return (meta, Origin::RegistryCache);
                }
            }
            (Metadata::default(), Origin::None)
        }
        Source::Path { path } => match manifest::from_dir(path) {
            Ok(meta) => (meta, Origin::PathManifest),
            Err(_) => (Metadata::default(), Origin::None),
        },
        Source::Git { rev, .. } => {
            let short = rev
                .as_deref()
                .map(|r| r.chars().take(7).collect::<String>());
            for repo_dir in subdirs(&cargo_home.join("git").join("checkouts")) {
                for checkout in subdirs(&repo_dir) {
                    let matches_rev = short.as_deref().is_none_or(|s| {
                        checkout
                            .file_name()
                            .is_some_and(|n| n.to_string_lossy().starts_with(s))
                    });
                    if !matches_rev {
                        continue;
                    }
                    if let Some(dir) = find_package_dir(&checkout, &install.name, 3)
                        && let Ok(meta) = manifest::from_dir(&dir)
                    {
                        return (meta, Origin::GitCheckout);
                    }
                }
            }
            (Metadata::default(), Origin::None)
        }
    }
}

/// Immediate subdirectories, or nothing if the directory is absent.
fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// Breadth-limited search for the manifest whose `[package] name` matches
/// (git installs may live in a workspace subdirectory).
fn find_package_dir(root: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    if manifest::has_manifest(root) && manifest_names(root, name) {
        return Some(root.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    subdirs(root)
        .into_iter()
        .filter(|d| d.file_name().is_some_and(|n| n != "target" && n != ".git"))
        .find_map(|d| find_package_dir(&d, name, depth - 1))
}

fn manifest_names(dir: &Path, name: &str) -> bool {
    std::fs::read_to_string(dir.join("Cargo.toml"))
        .ok()
        .and_then(|t| toml::from_str::<toml::Value>(&t).ok())
        .and_then(|v| v.get("package")?.get("name")?.as_str().map(|n| n == name))
        .unwrap_or(false)
}

/// `cargo info name@version`, parsed. The cargo that invoked us (`$CARGO`) is
/// preferred over whatever `cargo` is on `PATH`.
pub fn fetch_cargo_info(name: &str, version: &str) -> Result<Metadata, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args(["info", &format!("{name}@{version}")])
        .output()
        .map_err(|e| format!("cannot run cargo info: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(parse_cargo_info(&String::from_utf8_lossy(&output.stdout)))
}

/// `cargo info` prints the name (with keywords), then the description over
/// one or more lines, then `key: value` lines.
pub fn parse_cargo_info(text: &str) -> Metadata {
    let mut lines = text.lines();
    let _header = lines.next();
    let mut description = Vec::new();
    let mut rest = Vec::new();
    for line in lines {
        if rest.is_empty() && key_value(line).is_none() && !line.trim().is_empty() {
            description.push(line.trim());
        } else {
            rest.push(line);
        }
    }
    let mut meta = Metadata {
        description: (!description.is_empty()).then(|| description.join(" ")),
        ..Metadata::default()
    };
    for line in rest {
        if let Some((key, value)) = key_value(line) {
            let value = Some(value.to_string());
            match key {
                "homepage" => meta.homepage = value,
                "repository" => meta.repository = value,
                "license" => meta.license = value,
                "rust-version" => meta.rust_version = value,
                _ => {}
            }
        }
    }
    meta
}

fn key_value(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once(": ")?;
    let key = key.trim();
    (!key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c == '-' || c == '_'))
    .then(|| (key, value.trim()))
}

/// Run `fetch_cargo_info` for many packages with a bounded number of threads.
/// Returns, per index, the result; the caller decides how to report failures.
pub fn fetch_many(
    items: &[(usize, String, String)],
    workers: usize,
) -> Vec<(usize, Result<Metadata, String>)> {
    let queue = Mutex::new(
        items
            .iter()
            .cloned()
            .collect::<std::collections::VecDeque<_>>(),
    );
    let results = Mutex::new(Vec::with_capacity(items.len()));
    std::thread::scope(|scope| {
        for _ in 0..workers.clamp(1, items.len().max(1)) {
            scope.spawn(|| {
                loop {
                    let next = queue.lock().unwrap().pop_front();
                    let Some((idx, name, version)) = next else {
                        break;
                    };
                    let result = fetch_cargo_info(&name, &version);
                    results.lock().unwrap().push((idx, result));
                }
            });
        }
    });
    let mut out = results.into_inner().unwrap();
    out.sort_by_key(|(i, _)| *i);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::temp_dir;

    const INFO: &str = "ripgrep #regex #grep\nripgrep is a line-oriented search tool that recursively searches the current\ndirectory for a regex pattern while respecting gitignore rules.\nversion: 15.2.0\nlicense: Unlicense OR MIT\nrust-version: 1.85\ndocumentation: https://github.com/BurntSushi/ripgrep\nhomepage: https://github.com/BurntSushi/ripgrep\nrepository: https://github.com/BurntSushi/ripgrep\ncrates.io: https://crates.io/crates/ripgrep/15.2.0\nfeatures:\n  +default = []\n";

    #[test]
    fn cargo_info_multi_line_description() {
        let m = parse_cargo_info(INFO);
        assert_eq!(
            m.description.as_deref(),
            Some(
                "ripgrep is a line-oriented search tool that recursively searches the current directory for a regex pattern while respecting gitignore rules."
            )
        );
        assert_eq!(m.license.as_deref(), Some("Unlicense OR MIT"));
        assert_eq!(m.rust_version.as_deref(), Some("1.85"));
        assert_eq!(
            m.homepage.as_deref(),
            Some("https://github.com/BurntSushi/ripgrep")
        );
    }

    #[test]
    fn cargo_info_without_description() {
        let m = parse_cargo_info("x\nversion: 0.1.0\nlicense: MIT\n");
        assert!(m.description.is_none());
        assert_eq!(m.license.as_deref(), Some("MIT"));
    }

    #[test]
    fn cargo_info_description_containing_a_colon_is_kept() {
        let m = parse_cargo_info(
            "x\nNote: this one has a colon, and Capital: letters\nversion: 0.1.0\n",
        );
        assert_eq!(
            m.description.as_deref(),
            Some("Note: this one has a colon, and Capital: letters")
        );
    }

    fn fake_cargo_home() -> PathBuf {
        let home = temp_dir("home");
        let src = home.join("registry/src/index.crates.io-abc/foo-1.2.3");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("Cargo.toml"),
            "[package]\nname=\"foo\"\nversion=\"1.2.3\"\ndescription=\"from source\"\n",
        )
        .unwrap();
        let pathpkg = home.join("mypkg");
        std::fs::create_dir_all(&pathpkg).unwrap();
        std::fs::write(
            pathpkg.join("Cargo.toml"),
            "[package]\nname=\"mypkg\"\nversion=\"0.1.0\"\ndescription=\"from path\"\n",
        )
        .unwrap();
        let checkout = home.join("git/checkouts/repo-deadbeef/0123456/crates/gitpkg");
        std::fs::create_dir_all(&checkout).unwrap();
        std::fs::write(
            checkout.join("Cargo.toml"),
            "[package]\nname=\"gitpkg\"\nversion=\"0.3.0\"\ndescription=\"from git\"\n",
        )
        .unwrap();
        home
    }

    fn install(name: &str, version: &str, source: Source) -> Install {
        Install {
            name: name.into(),
            version: version.into(),
            source,
            bins: vec![name.into()],
        }
    }

    #[test]
    fn resolves_registry_source_path_and_git() {
        let home = fake_cargo_home();
        let reg = Source::Registry { index: "x".into() };
        let (m, o) = resolve_local(&home, &install("foo", "1.2.3", reg.clone()));
        assert_eq!(
            (m.description.as_deref(), o),
            (Some("from source"), Origin::RegistrySource)
        );
        let (m, o) = resolve_local(&home, &install("foo", "9.9.9", reg));
        assert_eq!((m.description, o), (None, Origin::None));
        let (m, o) = resolve_local(
            &home,
            &install(
                "mypkg",
                "0.1.0",
                Source::Path {
                    path: home.join("mypkg"),
                },
            ),
        );
        assert_eq!(
            (m.description.as_deref(), o),
            (Some("from path"), Origin::PathManifest)
        );
        let (m, o) = resolve_local(
            &home,
            &install(
                "mypkg",
                "0.1.0",
                Source::Path {
                    path: home.join("gone"),
                },
            ),
        );
        assert_eq!((m.description, o), (None, Origin::None));
        let git = Source::Git {
            url: "https://example.org/repo".into(),
            rev: Some("0123456789abcdef".into()),
        };
        let (m, o) = resolve_local(&home, &install("gitpkg", "0.3.0", git));
        assert_eq!(
            (m.description.as_deref(), o),
            (Some("from git"), Origin::GitCheckout)
        );
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn fetch_many_keeps_order_and_reports_failures() {
        // A cargo that cannot exist: every fetch fails, but every index comes back once, in order.
        let items: Vec<(usize, String, String)> = (0..5)
            .map(|i| (i, format!("no-such-crate-{i}"), "0.0.0".into()))
            .collect();
        unsafe { std::env::set_var("CARGO", "/nonexistent/cargo") };
        let out = fetch_many(&items, 3);
        unsafe { std::env::remove_var("CARGO") };
        assert_eq!(
            out.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4]
        );
        assert!(out.iter().all(|(_, r)| r.is_err()));
    }
}
