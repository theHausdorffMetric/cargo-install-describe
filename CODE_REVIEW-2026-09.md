# cargo-install-describe — code review, 2026-09-13 (pre-0.1.1)

**Scope:** the whole crate at commit `7b4e582` (crates.io 0.1.0, last touched
2026-01-23): five source files, 560 lines incl. 9 tests, manifest, README.
Method: full read, then a probe run on this workstation (41 installed
packages, cargo 1.98) to verify behaviour, timing and output.

**Gate at review time (rustc 1.98.1):** fmt clean, clippy `-D warnings` clean,
9 tests pass, no `unsafe`, seven dependencies, `cargo audit` clean.

**Verdict:** a clean, small CLI that does what the README says, with two real
output defects (truncated descriptions, colours written into files), one
metadata-correctness problem inherent to its design (it asks the registry
about a *name*, not about the *installed* package), a false MSRV, and a
design alternative that would make it faster, offline and exact: cargo
already keeps everything this tool needs in `~/.cargo/.crates2.json` and the
extracted registry sources. Phase-1 fixes are non-breaking; the redesign is
0.2.0 material.

IDs: **C** correctness, **R** robustness, **D** design, **A** hygiene/packaging,
**T** tests. Severity: ● must fix, ◐ should fix, ○ nice to have.

## 1. Correctness

### C1 ● Metadata is looked up by name in the registry, not for the installed package
`src/cargo.rs:59–66` runs `cargo info <name>`, which answers for the
**latest crates.io version of that name**. Consequences: the description
and links can belong to a newer version than the one installed; and for
path or git installs the answer belongs to whatever crates.io crate happens
to share the name — or nothing. The install-list parser (`:28`) matches the
parenthesised source (`(/home/…)`, `(https://…#rev)`) and throws it away.
*Evidence:* this box has three path installs (`aranet-oxide`, `helix-term`,
`hyperliquid-px`); `cargo info helix-term` describes the crates.io crate.
*Fix:* keep the source; for registry installs query `cargo info name@version`
(supported); for path installs read `<path>/Cargo.toml`; for git installs
report the source. Better still, D1.

### C2 ● Multi-line descriptions are truncated to their first line
`parse_cargo_info` (`:88–93`) takes line 2 only. `cargo info` wraps long
descriptions over several lines before the `version:` line.
*Evidence:* ripgrep → "ripgrep is a line-oriented search tool that recursively
searches the current".
*Fix:* collect from line 2 until the first `key: value` line (or a blank
line), join with single spaces. Test with the ripgrep sample and with a crate
that has no description (line 2 is `version:` — already handled).

### C3 ◐ Colours are emitted regardless of destination
`format_interactive` colours unconditionally; `--output file` and piped
stdout receive ANSI escapes, and the default format is interactive even when
stdout is not a terminal.
*Evidence:* `--format interactive --output x.txt` → escape sequences in the file.
*Fix:* honour `NO_COLOR` and TTY state (`std::io::IsTerminal`; owo-colors'
`supports-colors` feature) and default to `plain` when stdout is not a
terminal.

### C4 ◐ `--sort` is validated after the metadata fetch
`main.rs:71–80` checks the sort field after enrichment; `--format` is checked
first. A typo costs the whole wait.
*Fix:* clap `ValueEnum` for both `--format` and `--sort` — validation, help
text and shell completions for free.

### C5 ○ Markdown cells are not escaped
A `|` in a description breaks the table row. Escape `|` (and, after C2, there
are no newlines left).

## 2. Robustness

### R1 ◐ Every `cargo info` failure is swallowed silently
`enrich_package` (`:50–54`) ignores all errors: a cargo without the `info`
subcommand (< 1.82), no network, a locked package cache — the user waits and
gets "N/A" everywhere with no hint.
*Fix:* one upfront capability check, count failures during enrichment and
report the count once on stderr; keep per-package silence.

### R2 ◐ Uses `cargo` from `PATH`, not the invoking cargo
When run as `cargo install-describe`, cargo exports `$CARGO` pointing at
itself (matters with rustup toolchain overrides). Use it, fall back to
`"cargo"`.

### R3 ○ Unbounded subprocess parallelism
rayon spawns one `cargo info` per core; each may take the package-cache lock
or refresh the index. Five packages took 8.8 s wall / 17 s CPU here; forty
would take a minute. Bound it, or remove the subprocesses altogether (D1).

## 3. Design

### D1 ◐ The subprocess design is avoidable — cargo already keeps the data
`~/.cargo/.crates2.json` records every installed package with its exact
version, source (registry / path / git+rev), binaries, features and profile;
the extracted source of every registry-installed crate sits in
`~/.cargo/registry/src/*/<name>-<version>/Cargo.toml` with description,
homepage, repository, license and rust-version. Reading those is offline,
instantaneous, exact to the installed version, and handles path installs
through the recorded path. `cargo install --list` + `cargo info` become a
fallback for the rare crate whose source was cleaned. It also unlocks
columns the README cannot offer today: binaries, source kind, license,
rust-version. This is the 0.2.0 shape; it retires C1, R1 and R3.

### D2 ○ Library surface: `Result<_, String>` on `pub` modules
`lib.rs` exposes `cargo`, `format`, `package` publicly with `String` errors.
If the library target is meant for reuse, a `thiserror` error enum; if it
exists to make the code testable, `pub(crate)` the modules. Decision.

### D3 ○ Public items are largely undocumented
`Package`, `Format`, the `format_*` functions; no `#![warn(missing_docs)]`.

## 4. Decisions needed from Dan

1. **D1:** rewrite 0.2.0 around `.crates2.json` + registry sources, keeping
   `cargo info` as fallback? (My recommendation: yes.)
2. **D2:** is the library target a public API or an implementation detail?
3. **Toolchain:** edition 2024 + `rust-version = "1.98"` for 0.1.1? The house
   rule says current stable; the crate's own claim of 1.70 is false anyway (A1).
4. **Default format when stdout is not a terminal:** `plain`?

## 5. Hygiene, packaging, tests

- **A1** ● `rust-version = "1.70"` is false: with the committed lockfile clap
  4.5.51 needs 1.74 and rayon 1.11 needs 1.80. The README's "Rust 1.70+" and
  "Cargo 1.68+ for `cargo info`" are both wrong — `cargo info` was stabilised
  in 1.82. Fix: `rust-version = "1.98"`, edition 2024 (`cargo fix --edition`),
  README requirements rewritten.
- **A2** ○ No `include`/`exclude`: everything tracked ships (ten files, all
  fine today). Switch to an `include` allowlist, keep this review out,
  `repository` → `https://github.com/theHausdorffMetric/cargo-install-describe`.
- **A3** ○ Both licence files present; `regex` is only truly needed for
  `--filter` — the install-list line can be split by hand.
- **T1** ◐ Untested: git-source lines, pre-release versions, absent and
  multi-line descriptions (C2), markdown escaping (C5), `Format::from_str`,
  sort validation, source retention (C1), `$CARGO` fallback (R2). No test of
  argument handling for `cargo install-describe` vs direct invocation.

## 6. Fix plan

**Phase 1 — 0.1.1, non-breaking, with the repository move:** C2, C3, C4, C5,
R1, R2, A1, A2, T1 for the touched code. Gate: fmt, clippy `-D warnings`,
tests, `cargo publish --dry-run`.

**Phase 2 — 0.2.0, after the §4 decisions:** D1 (file-based source, `cargo
info` fallback, new columns), which retires C1, R1 and R3; D2; D3.

Nothing is published before Dan has read this document.
