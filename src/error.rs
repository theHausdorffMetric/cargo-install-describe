//! The one error type of the tool.

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot determine the cargo home directory: set $CARGO_HOME or $HOME")]
    NoCargoHome,
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{path}: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("{path}: {source}")]
    Toml {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
    #[error("unrecognised package id in .crates2.json: {0:?}")]
    BadSpec(String),
    #[error("invalid --filter regex: {0}")]
    BadRegex(#[from] regex::Error),
    #[error("cannot serialise JSON output: {0}")]
    JsonOut(#[source] serde_json::Error),
}
