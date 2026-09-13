# cargo-install-describe

List the cargo binaries installed on this machine, each with its description,
homepage, licence and where it came from — offline, in well under a second.

```
$ cargo install-describe
bat 0.26.1
  A cat(1) clone with wings.
  → https://github.com/sharkdp/bat
  MIT OR Apache-2.0

helix-term 25.7.1  path:/home/dan/dev/helix/helix-term
  A post-modern text editor.
  → https://helix-editor.com
  MPL-2.0 · bins: hx
…
41 package(s)
```

## How it works

cargo already records everything this tool needs:

1. `$CARGO_HOME/.crates2.json` lists every installed package with its exact
   version, its source (registry, local path, or git URL and revision) and
   the binaries it produced. That file is the list; nothing is parsed out of
   `cargo install --list`.
2. The metadata for that exact version comes from the manifest cargo kept:
   the extracted source under `registry/src/`, else the cached `.crate` file
   under `registry/cache/`, else — for path installs — the manifest at the
   recorded path, else a git checkout under `git/checkouts/`.
3. Only registry crates whose local copies were cleaned away are looked up
   with `cargo info name@version`, four at a time. Failures are counted and
   reported once; `--offline` skips this step entirely.

So a typical run touches no network, and the description you see belongs to
the version you have installed, not to whatever is newest on crates.io.

## Usage

```bash
cargo install-describe                          # interactive on a terminal, plain when piped
cargo install-describe --format markdown        # md / table
cargo install-describe --format json
cargo install-describe --format plain           # text
cargo install-describe --filter '^(bat|eza|ripgrep)$'
cargo install-describe --sort version
cargo install-describe --format markdown --output installed.md
cargo install-describe --offline                # never run cargo info
cargo install-describe --color never            # also honours NO_COLOR
```

Options: `-f/--format auto|interactive|markdown|json|plain`,
`-o/--output FILE`, `--filter REGEX`, `-s/--sort name|version`,
`--color auto|always|never`, `--offline`, `--cargo-home DIR`.

### JSON

```json
{
  "packages": [
    {
      "name": "bat",
      "version": "0.26.1",
      "source": "registry",
      "bins": ["bat"],
      "description": "A cat(1) clone with wings.",
      "homepage": "https://github.com/sharkdp/bat",
      "repository": "https://github.com/sharkdp/bat",
      "license": "MIT OR Apache-2.0",
      "rust_version": "1.74",
      "metadata_from": "registry-cache"
    },
    {
      "name": "helix-term",
      "version": "25.7.1",
      "source": "path",
      "path": "/home/dan/dev/helix/helix-term",
      "bins": ["hx"],
      "metadata_from": "path-manifest"
    }
  ]
}
```

`source` is `registry`, `path` or `git` (git adds `url` and `rev`);
`metadata_from` says where the fields came from: `registry-source`,
`registry-cache`, `path-manifest`, `git-checkout`, `cargo-info`, or `none`.

### Markdown

```markdown
| Package | Version | Source | Description | Homepage | License |
|---|---|---|---|---|---|
| bat | 0.26.1 | registry | A cat(1) clone with wings. | https://github.com/sharkdp/bat | MIT OR Apache-2.0 |
```

## Requirements

- Rust 1.98 or newer to build.
- Any cargo that writes `.crates2.json` (every release since 1.41). The
  `cargo info` fallback needs cargo 1.82 or newer and network access; without
  either, those packages simply show no description.

## Installation

```bash
cargo install cargo-install-describe
```

## License

MIT OR Apache-2.0
