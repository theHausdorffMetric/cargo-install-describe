use crate::package::Package;
use owo_colors::OwoColorize;
use serde::Serialize;

#[derive(Debug, Clone, Copy)]
pub enum Format {
    Markdown,
    Json,
    Plain,
    Interactive,
}

impl std::str::FromStr for Format {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "markdown" | "md" | "table" => Ok(Format::Markdown),
            "json" => Ok(Format::Json),
            "plain" | "text" => Ok(Format::Plain),
            "interactive" | "colored" => Ok(Format::Interactive),
            _ => Err(format!("Unknown format: {}", s)),
        }
    }
}

/// Format packages as markdown table
pub fn format_markdown(packages: &[Package]) -> String {
    let mut output = String::new();

    // Header
    output.push_str("| Package | Version | Description | Homepage |\n");
    output.push_str("|---------|---------|-------------|----------|\n");

    // Rows
    for pkg in packages {
        let desc = pkg.description.as_deref().unwrap_or("N/A");
        let homepage = pkg.homepage.as_deref().unwrap_or("N/A");
        output.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            pkg.name, pkg.version, desc, homepage
        ));
    }

    output
}

/// Format packages as JSON
pub fn format_json(packages: &[Package]) -> Result<String, String> {
    #[derive(Serialize)]
    struct Output {
        packages: Vec<Package>,
    }

    let output = Output {
        packages: packages.to_vec(),
    };

    serde_json::to_string_pretty(&output).map_err(|e| format!("JSON serialization error: {}", e))
}

/// Format packages as plain text (one line per package)
pub fn format_plain(packages: &[Package]) -> String {
    packages
        .iter()
        .map(|pkg| pkg.summary())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Format packages with colors for interactive terminal display
pub fn format_interactive(packages: &[Package]) -> String {
    let mut output = String::new();

    for pkg in packages {
        // Package name in cyan, version in green
        output.push_str(&format!(
            "{} {}\n",
            pkg.name.cyan().bold(),
            pkg.version.green()
        ));

        // Description in normal color, indented
        if let Some(desc) = &pkg.description {
            output.push_str(&format!("  {}\n", desc));
        } else {
            output.push_str(&format!("  {}\n", "No description available".dimmed()));
        }

        // Homepage in blue, if available
        if let Some(homepage) = &pkg.homepage {
            output.push_str(&format!("  {} {}\n", "→".blue(), homepage.blue()));
        }

        // Add blank line between packages
        output.push('\n');
    }

    output
}

pub fn format_packages(packages: &[Package], format: Format) -> Result<String, String> {
    match format {
        Format::Markdown => Ok(format_markdown(packages)),
        Format::Json => format_json(packages),
        Format::Plain => Ok(format_plain(packages)),
        Format::Interactive => Ok(format_interactive(packages)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_packages() -> Vec<Package> {
        vec![
            Package::with_metadata(
                "bat".to_string(),
                "0.26.0".to_string(),
                Some("A cat(1) clone with wings.".to_string()),
                Some("https://github.com/sharkdp/bat".to_string()),
                None,
            ),
            Package::with_metadata(
                "eza".to_string(),
                "0.23.4".to_string(),
                Some("A modern replacement for ls".to_string()),
                None,
                None,
            ),
        ]
    }

    #[test]
    fn test_format_markdown() {
        let packages = create_test_packages();
        let output = format_markdown(&packages);
        assert!(output.contains("| Package | Version | Description | Homepage |"));
        assert!(output.contains("| bat | 0.26.0 |"));
    }

    #[test]
    fn test_format_json() {
        let packages = create_test_packages();
        let output = format_json(&packages).unwrap();
        assert!(output.contains("\"packages\""));
        assert!(output.contains("\"bat\""));
    }

    #[test]
    fn test_format_plain() {
        let packages = create_test_packages();
        let output = format_plain(&packages);
        assert!(output.contains("bat 0.26.0 - A cat(1) clone with wings."));
    }
}
