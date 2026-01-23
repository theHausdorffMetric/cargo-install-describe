//! # cargo-install-describe
//!
//! A cargo subcommand that lists installed cargo binaries with their descriptions and metadata.
//!
//! ## Overview
//!
//! This crate provides functionality to:
//! - Parse the output of `cargo install --list` to get installed packages
//! - Fetch metadata (description, homepage, repository) for each package via `cargo info`
//! - Format output in multiple formats: interactive (colored), markdown, JSON, or plain text
//!
//! ## Modules
//!
//! - [`cargo`] - Functions to interact with cargo commands and parse their output
//! - [`mod@format`] - Output formatting for different display modes
//! - [`package`] - Package data structure and operations
//!
//! ## Requirements
//!
//! - Cargo 1.68+ (for `cargo info` command support)
//!
//! Packages installed from local paths or without crates.io metadata will have empty
//! description/homepage fields.

pub mod cargo;
pub mod format;
pub mod package;
