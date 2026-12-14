---
name: notes-cli
description: Wrikka notes — standalone markdown notes CLI + TUI (ratatui, clean architecture, git-synced, optional encryption and HTML serving)
related:
  - follow-agents-md
  - follow-monorepo
---

# AGENTS.md — apps/notes

## Goal

Standalone markdown notes CLI + TUI — ratatui interface, clean
architecture, git-synced, optional encryption (`CLI-NOTES-LOCKED:v1`
marker in `domain/`) and HTML serving. See `README.md` for the full
surface.

## Scope

- Standalone crate: own `Cargo.toml` + `Cargo.lock` — NOT a bun/moon
  workspace and NOT part of the root cargo workspace.
- Entry points: `src/lib.rs` + `src/main.rs`.

## Rules

- Keep the clean-architecture layering; `domain/` stays pure; locked
  content detection lives in `domain` (`LOCK_MARKER`).
- Path deps resolve to `../../packages/rs-lib-*` inside the platform
  checkout — a standalone clone cannot build. `src/mcp/` is the MCP
  stdio server (`notes mcp`, JSON-RPC 2.0 over stdio).

## Expected Outcome

- `cargo test` green inside the platform checkout.
