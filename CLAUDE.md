# Standup

A Rust TUI that simulates a 6-person AI dev team. Each team member is a Claude agent with persistent vector-DB memory. The team collaborates to produce PRDs, RFCs, User Stories, and Implementation Plans that feed into [oven-cli](~/dev/oven-cli) for execution.

**Read `ROADMAP.md` first** — it has the full implementation plan, what's done, what's next, and all design decisions. This file covers conventions only.

## Architecture

Cargo workspace with 4 crates:
- `standup-db` - SQLite + sqlite-vec database layer
- `standup-api` - Claude and Voyage AI HTTP clients (streaming SSE, embeddings, rate limiting)
- `standup-core` - Domain logic: agents, memory, phases, orchestration, config, askama templates
- `standup-tui` - Ratatui TUI application (binary crate, binary name: `standup`)

Dependency graph: `standup-tui -> standup-core -> {standup-db, standup-api}`

## Project structure
```
crates/
  standup-db/
    src/lib.rs                  open(), configure(), MIGRATIONS (LazyLock)
    src/sessions.rs             Session CRUD
    src/messages.rs             Message insert/query (by session, recent, count)
    src/artifacts.rs            Artifact CRUD with versioning (parent_id chain)
    src/memories.rs             Memory CRUD, per-agent namespace, cross-agent query
    src/agent_state.rs          Agent session upsert (ON CONFLICT DO UPDATE)
    src/cost_log.rs             Cost tracking insert, sum by session/agent
    migrations/                 001_core.sql, 002_memory_vectors.sql, 003_cost_tracking.sql
  standup-api/
    src/client.rs               ClaudeClient trait + RealClaudeClient (reqwest + async-stream SSE)
    src/streaming.rs            SSE event parser (message_start, content_block_delta, etc.)
    src/embeddings.rs           VoyageClient trait + RealVoyageClient
    src/rate_limit.rs           with_retry() exponential backoff, estimate_tokens()
    src/types.rs                ApiMessage, CostInfo, MessagesRequest, EmbeddingRequest/Response
  standup-core/
    src/agents/mod.rs           AgentRole enum (6 members), expertise, model tiers, mention names
    src/agents/prompts.rs       build_system_prompt() via askama, phase_context()
    src/ceo/mod.rs              CEO meta-agent module
    src/ceo/ideas.rs            Idea file types, frontmatter parsing, sequential numbering
    src/ceo/prompts.rs          CEO prompt builder, artifact summary loader
    src/config/mod.rs           Config (TOML), load(), validate(), effective_model()
    src/phases/mod.rs           Phase enum, state machine (next, can_transition_to)
    templates/agents/           6 system prompt templates (pm, ux, architect, senior_dev, jr1, jr2)
    templates/ceo/              CEO system prompt template
    templates/phases/           4 phase context templates (discovery, rfc, user_stories, impl_plan)
  standup-tui/
    src/main.rs                 Entry point, terminal setup, event loop, panic hook
    src/app.rs                  App state, FocusPanel, SpriteState, ChatMessage, ArtifactTab
    src/event.rs                AppEvent enum (key, agent stream, phase, artifact events)
    src/actions.rs              Action enum, parse_command() for slash commands
    src/handlers/input.rs       Key handling: typing, backspace, enter, @autocomplete, Ctrl+C
    src/handlers/navigation.rs  j/k scroll, h/l artifact tab switching
    src/ui/mod.rs               Root layout (top bar | content | input | status)
    src/ui/top_bar.rs           6 agent boxes with half-block sprite rendering
    src/ui/chat_panel.rs        Scrollable messages with streaming cursor
    src/ui/artifact_panel.rs    Tabbed PRD/RFC/Stories/Plan viewer
    src/ui/input_bar.rs         Text input with cursor, @mention autocomplete popup
    src/ui/status_bar.rs        Phase breadcrumb + cost display
    src/sprites/mod.rs          SpriteFrame, SpriteSheet, render_halfblock()
    src/sprites/data.rs         6x6 pixel art for all 6 agents (2-frame bounce)
    src/backend/mod.rs          DbConn type, open_db/open_db_in_memory, export_dir
    src/backend/ceo.rs          CEO CLI runner: streaming display, memory extraction
    src/backend/session_manager.rs  Async session lifecycle, message persistence, export
tests/
  common/mod.rs                 Shared test helpers (stub)
```

## Team members

| Role | Model | DB Key | Mention | Special |
|------|-------|--------|---------|---------|
| PM | Sonnet | `pm` | `@pm` | Orchestrator — decides who speaks |
| UX | Sonnet | `ux` | `@ux` | User flows, edge cases |
| Architect | Sonnet | `architect` | `@arch` | Devil's advocate, system design |
| Senior Dev | Sonnet | `senior_dev` | `@senior` | Devil's advocate, implementation |
| Jr. Dev | Sonnet | `jr_dev` | `@jr` | Clarifying questions |
| QE | Sonnet | `qe` | `@qe` | Quality, testing, edge cases |

## CEO Agent

Meta-agent that generates strategic product ideas. Not part of the 6-person team — runs separately via `standup ceo` CLI subcommand.

- **Model**: Sonnet
- **DB memory key**: `"ceo"` (plain string, not an `AgentRole` variant)
- **Tools**: Read, Glob, Grep, WebSearch, WebFetch, Write, Bash
- **Output**: Numbered idea files in `.standup/ideas/NNN-slug.md` with `+++` TOML frontmatter
- **Streaming**: Parses `stream-json` line by line, prints text and tool indicators to stdout

## Phases

`Discovery -> RFC -> UserStories -> ImplPlan` (terminal)

Each phase produces an artifact: PRD, RFC, User Stories, Implementation Plan.
Phase transitions require previous artifact to be "approved". `Phase::next()` is `const fn`.

## Formatting

`rustfmt.toml` at repo root. Run `cargo +nightly fmt` (import grouping requires nightly).
```toml
edition = "2024"
max_width = 100
tab_spaces = 4
use_small_heuristics = "Max"
imports_granularity = "Crate"
group_imports = "StdExternalCrate"
```

## Linting

Run `cargo clippy --all-targets --all-features -- -D warnings`. Configured in workspace `Cargo.toml`:
- `unsafe_code = "forbid"` (one exception: `sqlite3_auto_extension` call in standup-db for sqlite-vec)
- All clippy warnings denied
- Pedantic + nursery warnings enabled
- Allowed: `module_name_repetitions`, `must_use_candidate`, `missing_errors_doc`, `missing_panics_doc`

## Code conventions

- Error handling: `anyhow::Result<T>` everywhere. Use `.context("what you were doing")?`.
- No `unwrap()` in non-test code.
- All SQL queries use parameterized statements with `params![]`. Never interpolate.
- One responsibility per file. No utility dumping grounds.
- Three similar lines > premature abstraction.
- No unnecessary abstractions, no over-engineering.
- Traits for all external dependencies (`ClaudeClient`, `VoyageClient`) to enable mocking.
- `const fn` wherever clippy suggests it.
- Agent prompt templates use askama (compile-time). Templates live in `crates/standup-core/templates/`.

## Database conventions

SQLite at `~/.local/share/standup/standup.db`. Pragmas on every connection:
```rust
conn.pragma_update(None, "journal_mode", "WAL")?;
conn.pragma_update(None, "synchronous", "NORMAL")?;
conn.pragma_update(None, "busy_timeout", "5000")?;
conn.pragma_update(None, "foreign_keys", "ON")?;
```
Migrations via `rusqlite_migration` (`LazyLock<Migrations>` in `standup-db/src/lib.rs`).
Async sharing via `Arc<tokio::sync::Mutex<Connection>>`.
In-memory DB for tests: `standup_db::open_in_memory()`.

## Testing

- **Unit tests**: `#[cfg(test)] mod tests` inline in every module with logic.
- **Integration tests**: `tests/` directory.
- **Database tests**: `open_in_memory()` with migrations. Real SQLite, no mocks.
- **Async tests**: `#[tokio::test]`.
- **External API mocking**: Traits for Claude/Voyage clients. Use `wiremock` for HTTP mocking, `mockall` for trait mocking. Never call real APIs in tests.
- **Property tests**: proptest for serialization roundtrips, state machines, SSE parser robustness.
- **TUI tests**: `ratatui::backend::TestBackend` for widget rendering assertions.
- **Test runner**: cargo-nextest.
- **Coverage**: cargo-llvm-cov, 82% line coverage minimum.
- **Current count**: 492 tests.

## CI pipeline

Run locally with `just ci` (or `just check` for quick subset without coverage/deny):
- `fmt` - nightly rustfmt check
- `clippy` - lint with -D warnings
- `test` - cargo-nextest
- `coverage` - cargo-llvm-cov with 82% threshold
- `deny` - cargo-deny for license/advisory/source audits

## Commit convention

Atomic conventional commits. Run `cargo +nightly fmt --all` and `cargo clippy --all-targets --all-features -- -D warnings` before every commit.

Format: `type(scope): description`
- Types: `feat`, `fix`, `test`, `chore`, `refactor`
- Scopes: `db`, `api`, `core`, `tui`

## Key dependencies

| Purpose | Crate | Version |
|---------|-------|---------|
| Async | tokio (full) | 1 |
| Errors | anyhow | 1 |
| DB | rusqlite (bundled) + rusqlite_migration | 0.32 / 1 |
| HTTP | reqwest (json, stream) + reqwest-eventsource | 0.12 / 0.6 |
| TUI | ratatui + crossterm | 0.29 / 0.28 |
| Templates | askama | 0.14 |
| Config | toml + dirs | 0.8 / 6 |
| SSE streaming | async-stream | 0.3 |
| Serialization | serde + serde_json | 1 |
| Testing | mockall, proptest, rstest, wiremock, tempfile | latest |

## Config

Location: `~/.config/standup/config.toml`. Env var overrides: `ANTHROPIC_API_KEY`, `VOYAGE_API_KEY`.
See `crates/standup-core/src/config/mod.rs` for the full `Config` struct with defaults and validation.

## Sibling project: oven-cli

Located at `~/dev/oven-cli`. This project's output (implementation plans) feeds into oven-cli's local issue system (`.oven/issues/NNN-title.md`). Oven-cli then orchestrates Claude Code agents to implement the plans. The two projects share Rust conventions (same rustfmt, clippy, testing patterns). Reference oven-cli's `CLAUDE.md` and codebase for pattern examples.
