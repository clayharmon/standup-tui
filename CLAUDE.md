# Team

A Rust TUI that simulates a 6-person AI dev team. Each team member is a Claude agent with persistent vector-DB memory. The team collaborates to produce PRDs, RFCs, User Stories, and Implementation Plans that feed into [oven-cli](~/dev/oven-cli) for execution.

## Architecture

Cargo workspace with 4 crates:
- `team-db` - SQLite + sqlite-vec database layer
- `team-api` - Claude and Voyage AI HTTP clients
- `team-core` - Domain logic: agents, memory, phases, orchestration, config
- `team-tui` - Ratatui TUI application (binary crate, binary name: `team`)

Dependency graph: `team-tui -> team-core -> {team-db, team-api}`

## Team members

| Role | Model | Lens |
|------|-------|------|
| PM | Sonnet | Customer value, scope, priorities. Orchestrator. |
| UX | Sonnet | User flows, edge cases, accessibility |
| Architect | Sonnet | Tradeoffs, constraints, scalability. Devil's advocate. |
| Senior Dev | Sonnet | Implementation feasibility, patterns. Devil's advocate. |
| Junior Dev 1 | Haiku | Clarifying questions, surfaces assumptions |
| Junior Dev 2 | Haiku | "Wait, what about..." questions |

## Phases

Discovery -> RFC -> User Stories -> Implementation Plan (terminal)

## Tech stack

- Rust (edition 2024), tokio async runtime
- ratatui + crossterm (TUI)
- rusqlite bundled + sqlite-vec (database + vector memory)
- reqwest + reqwest-eventsource (Claude API streaming, Voyage embeddings)
- askama for compile-time agent prompt templates
- anyhow for error handling
- tracing for logging

## Formatting

`rustfmt.toml` at repo root. Run `cargo +nightly fmt` (import grouping requires nightly).

## Linting

Run `cargo clippy --all-targets -- -D warnings`. Configured in workspace `Cargo.toml`:
- `unsafe_code = "forbid"` (exception: single `sqlite3_auto_extension` call in team-db)
- All clippy warnings denied
- Pedantic + nursery warnings enabled

## Code conventions

- Error handling: `anyhow::Result<T>` everywhere. Use `.context("what you were doing")?`.
- No `unwrap()` in non-test code.
- All SQL queries use parameterized statements with `params![]`. Never interpolate.
- One responsibility per file. No utility dumping grounds.
- Three similar lines > premature abstraction.
- No unnecessary abstractions, no over-engineering.

## Database conventions

SQLite with these pragmas on every connection:
```rust
conn.pragma_update(None, "journal_mode", "WAL")?;
conn.pragma_update(None, "synchronous", "NORMAL")?;
conn.pragma_update(None, "busy_timeout", "5000")?;
conn.pragma_update(None, "foreign_keys", "ON")?;
```
Migrations via `rusqlite_migration` (`LazyLock<Migrations>`).

## Testing

- **Unit tests**: `#[cfg(test)] mod tests` inline in every module with logic.
- **Integration tests**: `tests/` directory.
- **Database tests**: `open_in_memory()` with migrations. Real SQLite, no mocks.
- **Async tests**: `#[tokio::test]`.
- **External API mocking**: Traits for Claude/Voyage clients, mock with mockall. Never call real APIs in tests.
- **Property tests**: proptest for serialization roundtrips, state machines.
- **Test runner**: cargo-nextest.
- **Coverage**: cargo-llvm-cov, 85% line coverage minimum.

## CI pipeline

Run locally with `just ci` (or `just check` for quick subset without coverage/deny):
- `fmt` - nightly rustfmt check
- `clippy` - lint with -D warnings
- `test` - cargo-nextest
- `coverage` - cargo-llvm-cov with 85% threshold
- `deny` - cargo-deny for license/advisory/source audits
