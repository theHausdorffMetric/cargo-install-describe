# Changelog

All notable changes to this project are documented here. The format is based
on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions
follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0] - 2026-09-13

A rewrite around the records cargo already keeps, after the 2026-09 code
review (`CODE_REVIEW-2026-09.md` in the repository). Tool only: the crate no
longer builds a library target.

### Changed
- **Installed packages come from `$CARGO_HOME/.crates2.json`**, with exact
  version, source (registry, path, git + revision) and binaries — instead of
  parsing `cargo install --list`.
- **Metadata belongs to the installed version and is read offline**: the
  extracted registry source, else the cached `.crate` archive, else the path
  install's own manifest (workspace inheritance resolved), else a git
  checkout. `cargo info name@version` is only the fallback for registry
  crates whose local copies were cleaned, four lookups at a time, and its
  failures are counted and reported once instead of being swallowed. 0.1.0
  asked `cargo info <name>` for every package, which described the newest
  registry version — and, for path installs, an unrelated crate of the same
  name.
- **Multi-line descriptions are kept whole** instead of truncated to their
  first line.
- **Colours only reach a terminal**: `--format auto` (the default) is
  interactive on a terminal and plain when piped or written to a file;
  `--color auto|always|never` and `NO_COLOR` are honoured.
- `--format` and `--sort` are validated by clap before any work happens
  (`--format md|table|text|colored` aliases kept).
- Markdown cells escape `|`; the table gains Source and License columns.
- JSON gains `source`, `path`/`url`/`rev`, `bins`, `license`,
  `rust_version` and `metadata_from`; existing fields are unchanged.
- The invoking cargo (`$CARGO`) is used for the fallback, not whatever
  `cargo` is first on `PATH`.
- Repository moved to <https://github.com/theHausdorffMetric/cargo-install-describe>;
  edition 2024; `rust-version = "1.98"` (0.1.0 declared 1.70 but its
  dependencies already required 1.80); `include` allowlist for the package.

### Added
- `--offline`, `--color`, `--cargo-home`.

### Removed
- The library target and the `rayon` dependency.

## [0.1.0] - 2026-01-23

First release: `cargo install --list` + `cargo info` per package, four
output formats, regex filter, name/version sort.

[Unreleased]: https://github.com/theHausdorffMetric/cargo-install-describe/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/theHausdorffMetric/cargo-install-describe/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/theHausdorffMetric/cargo-install-describe/releases/tag/v0.1.0
