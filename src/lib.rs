//! # `notes`
//!
//! Standalone markdown-notes tool: interactive ratatui TUI (default) plus
//! non-interactive subcommands (`list`/`new`/`read`/`append`/`edit`/
//! `search`/`delete`/`export`/`lock`/`unlock`/`serve`/`sync`). Follows Clean
//! Architecture: `domain` (pure helpers) → `application` (use cases + ports)
//! → `adapters` (fs-backed stores) → `presentation` (TUI, `serve`) /
//! `cli` (binary arg parsing).
//!
//! [`ratatui`]: https://docs.rs/ratatui

pub mod adapters;
pub mod application;
pub mod domain;
pub mod mcp;
pub mod presentation;
pub mod shared;
