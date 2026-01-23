use crate::package::Package;
use rayon::prelude::*;
use regex::Regex;
use std::process::Command;

/// Get list of installed packages from `cargo install --list`
pub fn get_installed_packages() -> Result<Vec<Package>, String> {
    let output = Command::new("cargo")
        .args(["install", "--list"])
        .output()
        .map_err(|e| format!("Failed to run cargo install --list: {}", e))?;

    if !output.status.success() {
        return Err(format!(
            "cargo install --list failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_install_list(&stdout)
}

/// Parse the output of `cargo install --list`
fn parse_install_list(output: &str) -> Result<Vec<Package>, String> {
    let mut packages = Vec::new();
    // Regex to match lines like: "bat v0.26.0:" or "bitbw v0.1.0 (/path/to/local):"
    let re = Regex::new(r"^(\S+)\s+v?([0-9]+\.[0-9]+\.[0-9]+[^\s:]*)(?:\s+\([^)]+\))?:$")
        .map_err(|e| format!("Regex error: {}", e))?;

    for line in output.lines() {
        if let Some(caps) = re.captures(line) {
            let name = caps.get(1).unwrap().as_str().to_string();
            let version = caps.get(2).unwrap().as_str().to_string();
            packages.push(Package::new(name, version));
        }
    }

    Ok(packages)
}

/// Enrich a single package with metadata from `cargo info`
fn enrich_package(mut package: Package) -> Package {
    match get_package_info(&package.name) {
        Ok(info) => {
            package.description = info.description;
            package.homepage = info.homepage;
            package.repository = info.repository;
        }
        Err(_) => {
            // Silently skip packages that don't have metadata (e.g., local packages)
            // Description will remain None
        }
    }
    package
}

/// Get package information from `cargo info <package>`
fn get_package_info(package_name: &str) -> Result<PackageInfo, String> {
    let output = Command::new("cargo")
        .args(["info", package_name])
        .output()
        .map_err(|e| format!("Failed to run cargo info: {}", e))?;

    if !output.status.success() {
        return Err(format!(
            "cargo info {} failed",
            package_name
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_cargo_info(&stdout)
}

struct PackageInfo {
    description: Option<String>,
    homepage: Option<String>,
    repository: Option<String>,
}

/// Parse the output of `cargo info <package>`
fn parse_cargo_info(output: &str) -> Result<PackageInfo, String> {
    let mut description = None;
    let mut homepage = None;
    let mut repository = None;

    let lines: Vec<&str> = output.lines().collect();

    // Description is typically on the second line after the package name
    if lines.len() > 1 {
        let desc_line = lines[1].trim();
        if !desc_line.is_empty() && !desc_line.starts_with("version:") {
            description = Some(desc_line.to_string());
        }
    }

    // Parse other fields
    for line in lines {
        let line = line.trim();
        if let Some(stripped) = line.strip_prefix("homepage:") {
            homepage = Some(stripped.trim().to_string());
        } else if let Some(stripped) = line.strip_prefix("repository:") {
            repository = Some(stripped.trim().to_string());
        }
    }

    Ok(PackageInfo {
        description,
        homepage,
        repository,
    })
}

/// Enrich all packages with metadata in parallel
pub fn enrich_packages(packages: Vec<Package>) -> Vec<Package> {
    packages
        .into_par_iter()
        .map(enrich_package)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_install_list() {
        let output = r#"
bat v0.26.0:
    bat
eza v0.23.4:
    eza
bitbw v0.1.0 (/home/user/dev/bitbw):
    bitbw-sens
"#;
        let packages = parse_install_list(output).unwrap();
        assert_eq!(packages.len(), 3);
        assert_eq!(packages[0].name, "bat");
        assert_eq!(packages[0].version, "0.26.0");
        assert_eq!(packages[1].name, "eza");
        assert_eq!(packages[2].name, "bitbw");
    }

    #[test]
    fn test_parse_cargo_info() {
        let output = r#"bat
A cat(1) clone with wings.
version: 0.26.0
license: MIT OR Apache-2.0
documentation: https://docs.rs/bat/0.26.0
homepage: https://github.com/sharkdp/bat
repository: https://github.com/sharkdp/bat
"#;
        let info = parse_cargo_info(output).unwrap();
        assert_eq!(
            info.description,
            Some("A cat(1) clone with wings.".to_string())
        );
        assert_eq!(
            info.homepage,
            Some("https://github.com/sharkdp/bat".to_string())
        );
        assert_eq!(
            info.repository,
            Some("https://github.com/sharkdp/bat".to_string())
        );
    }
}
