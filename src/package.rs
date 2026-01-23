use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Package {
    pub name: String,
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
}

impl Package {
    pub fn new(name: String, version: String) -> Self {
        Self {
            name,
            version,
            description: None,
            homepage: None,
            repository: None,
        }
    }

    pub fn with_metadata(
        name: String,
        version: String,
        description: Option<String>,
        homepage: Option<String>,
        repository: Option<String>,
    ) -> Self {
        Self {
            name,
            version,
            description,
            homepage,
            repository,
        }
    }

    /// Sort by name (case-insensitive)
    pub fn cmp_by_name(&self, other: &Self) -> Ordering {
        self.name.to_lowercase().cmp(&other.name.to_lowercase())
    }

    /// Sort by version (as strings for simplicity)
    pub fn cmp_by_version(&self, other: &Self) -> Ordering {
        self.version.cmp(&other.version)
    }

    /// Get a one-line summary for plain text output
    pub fn summary(&self) -> String {
        let desc = self
            .description
            .as_ref()
            .map(|d| format!(" - {}", d))
            .unwrap_or_default();
        format!("{} {}{}", self.name, self.version, desc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_package_creation() {
        let pkg = Package::new("bat".to_string(), "0.26.0".to_string());
        assert_eq!(pkg.name, "bat");
        assert_eq!(pkg.version, "0.26.0");
        assert!(pkg.description.is_none());
    }

    #[test]
    fn test_package_with_metadata() {
        let pkg = Package::with_metadata(
            "bat".to_string(),
            "0.26.0".to_string(),
            Some("A cat(1) clone with wings.".to_string()),
            Some("https://github.com/sharkdp/bat".to_string()),
            Some("https://github.com/sharkdp/bat".to_string()),
        );
        assert_eq!(pkg.name, "bat");
        assert!(pkg.description.is_some());
    }

    #[test]
    fn test_summary() {
        let pkg = Package::with_metadata(
            "bat".to_string(),
            "0.26.0".to_string(),
            Some("A cat(1) clone".to_string()),
            None,
            None,
        );
        assert_eq!(pkg.summary(), "bat 0.26.0 - A cat(1) clone");
    }
}
