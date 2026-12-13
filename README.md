# cli-notes

Standalone markdown notes CLI + TUI — ratatui interface, clean architecture, git-synced, optional encryption and HTML serving.

[API References](#api-references) · [Development](#development) · [License](#license)

## Introduction

Plain-markdown notes with tags, templates, encryption, and sync — from shell or TUI.

`cli-notes` stores notes as `*.md` files with frontmatter tags in a data dir, offering one-shot CLI commands (`--json` output), an interactive ratatui TUI, passphrase encryption via age, git sync, and a minimal HTTP server that renders notes as HTML.

## Features

The capability set of the crate.

| Feature | Description | Concept | Principle |
|---|---|---|---|
| Markdown Notes | `notes/*.md` with frontmatter `tags:` | `domain::frontmatter` | Plain files, no database |
| Dual Mode | Bare `cli-notes`/`tui` → ratatui TUI; subcommands → text/`--json` | `cli` dispatch | Same core, two surfaces |
| Search | Ranked search across name/tag/heading/body | `application::notes` | Find without an index |
| Templates | `--tpl <name>` from `<data>/templates/<name>.md` | `application::templates` | Reusable note shapes |
| Encryption | `lock`/`unlock` via age (scrypt + XChaCha20-Poly1305) | `application::crypto` | Passphrase-protected notes |
| Sync & Serve | `sync` git add+commit+push; `serve` renders HTML via tiny_http + pulldown-cmark | `application::sync`, `presentation::serve` | Notes travel with git |

## How it Works

`cli` parses argv into commands; `application` use cases (notes, crypto, sync, templates) operate on the data dir through `adapters`; `domain` holds frontmatter parsing; `presentation` owns the TUI and HTTP server.

```text
argv ──► cli ──► application (notes · crypto · sync · templates · settings)
              │        │ ports
              ▼        ▼
        domain     adapters (notes store · settings · paths)
data dir: notes/*.md · templates/ · settings.json   (CLI_NOTES_HOME, default ~/cli-notes)
```

## Get Started

Prerequisites — Rust 1.70+ (`rustup`); git for `sync`; verify with `cargo --version`.

```bash
git clone https://github.com/wrikka/cli-notes && cd cli-notes
cargo build --release
./target/release/cli-notes new hello --tag ideas
./target/release/cli-notes read hello
```

Expected: a `hello.md` note created under `~/cli-notes/notes/` and printed back.

## Usage

Subcommands for scripting; bare invocation for the TUI.

### TUI

```bash
cli-notes          # interactive notes browser/editor
cli-notes tui      # explicit
```

### CLI

```bash
cli-notes list [--tag t] [--json]
cli-notes new <name> [--tag t]... [--tpl t]
cli-notes read <name>
cli-notes append <name> <text>
cli-notes edit <name>                 # opens $EDITOR
cli-notes search <query>
cli-notes delete <name>
cli-notes export <name> [--out f]
cli-notes lock <name>                 # encrypt with a passphrase
cli-notes unlock <name>               # decrypt
cli-notes serve [--port N]            # HTML render, default :8080
cli-notes sync [--auto]               # git add+commit+push the notes dir
```

## Configuration

Data-dir layout and global flags.

| Variable / file | Required | Purpose |
|---|---|---|
| `--data-dir <dir>` / `CLI_NOTES_HOME` | no | Data directory (default `~/cli-notes`) |
| `<data>/notes/*.md` | — | Notes with frontmatter `tags:` |
| `<data>/templates/<name>.md` | no | Templates for `new --tpl` |
| `<data>/settings.json` | no | Key→value settings |
| `--json` | no | Machine-readable output (global) |
| `--tag` | no | Frontmatter tag filter (repeatable) |
| `--out` / `--port` / `--auto` | no | Export destination / serve port / sync flag |

## For Agents

Agent-facing contract for contributors.

- `src/application/ports.rs` — port traits adapters implement
- `src/cli.rs` `print_usage` — canonical command surface
- `<data>/notes/*.md` — plain-markdown note format agents can read/write directly
- `<data>/templates/` — drop-in note templates

## API References

Subcommands and flags.

### `cli-notes <command>`

| API | Option | Description |
|---|---|---|
| `cli-notes <command>` | `--` | `tui`, `list`, `new`, `read`, `append`, `edit`, `search`, `delete`, `export`, `lock`, `unlock`, `serve`, `sync`, `help` |
| | `--data-dir <dir>` | Data dir (env `CLI_NOTES_HOME`, default `~/cli-notes`) |
| | `--json` | Machine-readable output (global) |
| | `list --tag <t>` | List notes, optionally filtered by tag |
| | `new <name>` | Create a note; `--tag` repeatable, `--tpl <name>` picks a template |
| | `read` / `append` / `edit` / `delete` | Read, append text, open in `$EDITOR`, delete |
| | `search <query>` | Ranked search (name/tag/heading/body) |
| | `export <name> [--out f]` | Write note to `<dir>/exports/` or `--out` |
| | `lock` / `unlock <name>` | Passphrase encrypt/decrypt via age |
| | `serve --port <n>` | Render notes as HTML (default `:8080`) |
| | `sync --auto` | Git add+commit+push the notes dir |

## Resources

Documentation and project files.

- `Cargo.toml` — crate metadata and dependencies
- `src/cli.rs` — dispatch and canonical usage text
- `src/application/paths.rs` — data-dir resolution (`--data-dir` > `CLI_NOTES_HOME` > `~/cli-notes`)

## Development

```bash
git clone https://github.com/wrikka/cli-notes && cd cli-notes
cargo check
cargo test
cargo clippy --all-targets
cargo run            # TUI
cargo run -- help    # CLI help
```

| Task | Command |
|---|---|
| Check | `cargo check` |
| Tests | `cargo test` |
| Lint | `cargo clippy --all-targets` |
| Run TUI | `cargo run` |
| Run CLI | `cargo run -- <cmd>` |

## License

MIT — declared in `Cargo.toml` (`license = "MIT"`).
