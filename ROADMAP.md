# Roadmap

## Vision

Rust TUI that simulates a 6-person AI dev team. Each member is a Claude agent with persistent vector-DB memory. The user chats with the team to collaboratively produce PRDs, RFCs, User Stories, and Implementation Plans that feed into [oven-cli](~/dev/oven-cli) for automated code implementation.

## Current Status

**87 tests passing, 0 clippy warnings, 4 commits on main.**

### Completed

#### Phase 0: Scaffold (commit `a89b824`)
- Cargo workspace with 4 crates: `team-db`, `team-api`, `team-core`, `team-tui`
- `rustfmt.toml`, `deny.toml`, `justfile`, `CLAUDE.md` mirroring oven-cli conventions
- Workspace lint config: `unsafe_code = "forbid"`, clippy pedantic+nursery

#### Phase 1: Database Layer (commit `74264f8`)
- 3 SQL migrations in `crates/team-db/migrations/`
  - `001_core.sql`: sessions, messages, artifacts, agent_sessions
  - `002_memory_vectors.sql`: memories table (vector table deferred until sqlite-vec integration)
  - `003_cost_tracking.sql`: cost_log
- Full CRUD modules: `sessions.rs`, `messages.rs`, `artifacts.rs`, `memories.rs`, `agent_state.rs`, `cost_log.rs`
- Artifact versioning via `parent_id` FK chain
- **37 tests**

#### Phase 2: API Client (commit `f7de0c9`)
- `client.rs`: `ClaudeClient` trait + `RealClaudeClient` with SSE streaming via reqwest
- `streaming.rs`: SSE event parser for Claude Messages API (message_start, content_block_delta, message_delta, message_stop, ping, error)
- `embeddings.rs`: `VoyageClient` trait + `RealVoyageClient` for Voyage AI embeddings
- `rate_limit.rs`: exponential backoff retry (1s/2s/4s/8s), retryable error detection, token estimation
- `types.rs`: `ApiMessage`, `CostInfo` (with Sonnet/Haiku pricing), `MessagesRequest`, `EmbeddingRequest`/`Response`
- **18 tests**

#### Phase 3: Core Agents & Config (commit `bc5b7be`)
- `agents/mod.rs`: `AgentRole` enum (Pm, Ux, Architect, SeniorDev, JuniorDev1, JuniorDev2) with display names, model tiers, expertise areas, mention names, db keys, serde
- `agents/prompts.rs`: askama-based prompt assembly — 6 agent system prompts + 4 phase context templates. Supports memory and artifact injection.
- `phases/mod.rs`: `Phase` enum (Discovery → RFC → UserStories → ImplPlan) with `const fn next()`, transition validation, required/output artifacts
- `config/mod.rs`: TOML config with `ApiConfig`, `ModelsConfig`, `UiConfig`, `SessionConfig`, `MemoryConfig`, `ExportConfig`. Layered loading (file + env vars), validation
- 6 askama templates in `templates/agents/` — each agent has distinct personality, thinking style, communication patterns, and per-phase responsibilities. Architect & Senior Dev have devil's advocate directives.
- 4 phase context templates in `templates/phases/`
- **32 tests**

---

### Remaining Phases

#### Phase 4: Core Memory System
Location: `crates/team-core/src/memory/`

Build the memory creation, embedding, storage, and retrieval pipeline.

- `memory/types.rs`: `MemoryEntry`, `MemoryQuery`, `MemoryResult` structs
- `memory/embeddings.rs`: text → embedding via `VoyageClient` trait
- `memory/retrieval.rs`: hybrid scoring (0.6 cosine similarity + 0.2 recency + 0.2 importance), top-k retrieval from sqlite-vec KNN → join with metadata → score → return top-8
- `memory/mod.rs`: `MemoryManager` orchestrating the pipeline
- Memory extraction: after each agent response, background Haiku call extracts decisions/preferences/insights → embed → store
- Memory types: `decision`, `preference`, `context`, `summary`, `insight`
- Per-agent namespacing via `agent_role` field + special `shared` namespace

**Note on sqlite-vec**: Migration 002 currently creates the `memories` text table only. The `memory_vectors USING vec0` virtual table requires the sqlite-vec extension. When implementing this phase, add the `sqlite-vec` crate dependency to `team-db`, register the extension with `sqlite3_auto_extension` (the one allowed `#[allow(unsafe_code)]`), and add a migration for the virtual table.

#### Phase 5: Orchestrator & Phases
Location: `crates/team-core/src/orchestrator/`, `crates/team-core/src/artifacts/`, `crates/team-core/src/session/`

- `orchestrator/mod.rs`: PM routing engine — receives user message, calls PM via Haiku for routing decision
- `orchestrator/routing.rs`: topic analysis, agent relevance scoring. Routing prompt template at `templates/orchestrator/routing_prompt.txt`
- PM returns structured JSON: `{ speakers: ["architect", "ux"], order: "parallel"|"sequential", pm_commentary: "..." }`
- `@mention` forces agent inclusion in routing
- `artifacts/mod.rs`: `ArtifactStore` — create, revise, approve, export
- `artifacts/export.rs`: markdown export for oven-cli consumption (`.oven/issues/NNN-title.md` with YAML frontmatter)
- `session/mod.rs`: session lifecycle (create → active → completed/abandoned)
- `session/state.rs`: session state machine, phase transition logic with prerequisite artifact checks
- Conversation summary template at `templates/orchestrator/summary_prompt.txt`

#### Phase 6: TUI Foundation
Location: `crates/team-tui/src/`

- `main.rs`: terminal setup (`crossterm::terminal::enable_raw_mode`, alternate screen), tokio runtime, panic handler that restores terminal
- `event.rs`: `EventLoop` with `AppEvent` enum — Key, Resize, Mouse, AnimationTick, AgentStreamStart/Chunk/End/Error, RoutingDecision, PhaseTransition, ArtifactUpdated, MemoryStored. Multi-producer single-consumer via `tokio::sync::mpsc`
- `app.rs`: `App` struct holding all TUI state
- `ui/mod.rs`: root layout — vertical split: top bar (7 rows) / main content (min 10) / input bar (3 rows). Main content: horizontal split artifacts (40%) / chat (60%)
- `ui/top_bar.rs`: 6 agent name boxes (placeholder, sprites come in Phase 7)
- `ui/chat_panel.rs`: scrollable message list with role-colored labels
- `ui/artifact_panel.rs`: tabbed viewer (PRD|RFC|Stories|Plan), scrollable content
- `ui/input_bar.rs`: text input with cursor
- `ui/status_bar.rs`: phase breadcrumb + cost display
- `handlers/input.rs`: key handling (type, backspace, enter, quit, tab for panel focus)
- `handlers/navigation.rs`: j/k scroll, tab panel switching
- Main loop: `terminal.draw()` → `tokio::select!` on event_rx vs 100ms animation timeout → handle event → check quit

#### Phase 7: TUI Sprites & Animation
Location: `crates/team-tui/src/sprites/`, `crates/team-tui/src/widgets/`

- 6 character sprite designs: 8×10 pixel art, rendered via Unicode half-block characters (`▀▄`)
  - PM: clipboard, UX: pencil/tablet, Architect: blueprint, Sr Dev: laptop, Jr1: coffee, Jr2: notebook
- `sprites/data.rs`: hard-coded sprite frame data as const color arrays
- `sprites/mod.rs`: `SpriteSheet`, `AgentSprite` with `AnimationState` (Idle/Thinking/Speaking)
- `sprites/animation.rs`: frame selection, state transitions, 10 FPS tick
- `widgets/agent_avatar.rs`: `StatefulWidget` rendering half-block pixel art

#### Phase 8: TUI Streaming & Integration
Connect TUI to core logic.

- `widgets/streaming_text.rs`: partial text rendering with blinking cursor
- Wire agent responses through `mpsc` channels to TUI event loop
- `widgets/autocomplete.rs`: `@mention` dropdown widget
- Input: `@` triggers autocomplete → Tab/Enter selects → mention stored in message
- `widgets/phase_indicator.rs`: phase progress breadcrumb
- Wire artifact panel to real artifact data from DB
- Session startup flow: goal prompt → discovery phase → first PM routing
- Commands: `/next-phase`, `/export`

#### Phase 9: Polish & Export
- Artifact export: markdown files + oven-cli `.oven/issues/` format
- Session resume: list past sessions, continue where left off
- Cost tracking display in status bar
- Graceful error handling for API failures (show in chat, don't crash)
- Ctrl+C shutdown with `CancellationToken`
- Session auto-save

#### Phase 10: Testing & Coverage
- Audit test coverage across all 4 crates
- Add missing unit tests, especially for TUI widgets (`TestBackend`)
- Add integration tests in `tests/integration/`
- Add proptest cases for all serialization boundaries
- Hit 85% line coverage with `cargo llvm-cov`
- `just ci` passes clean

---

## Key Design Decisions

| Decision | Choice | Rationale |
|----------|--------|-----------|
| Workspace structure | 4 crates | Clean separation: db, api, core logic, tui binary |
| Error handling | `anyhow::Result<T>` everywhere | Matches oven-cli pattern, `.context()` for rich errors |
| Database | rusqlite bundled + sqlite-vec | Single file, no external deps, vector search built-in |
| Vector embeddings | Voyage AI (voyage-3, 1024 dims) | Anthropic doesn't have embeddings; Voyage is fast and cheap |
| TUI framework | ratatui + crossterm | Standard Rust TUI stack |
| Sprite rendering | Unicode half-block chars (▀▄) | 2x vertical resolution per cell, no external assets needed |
| Agent orchestration | PM routes via Haiku | Cheap routing decision, not all 6 respond every time |
| Cost tiers | Sonnet for PM/UX/Architect/Sr, Haiku for Juniors | Juniors ask questions (simple), seniors reason deeply |
| Prompt templates | askama (compile-time) | Type-safe, catches template errors at compile time |
| Config | TOML at ~/.config/team/config.toml | Matches oven-cli pattern |
| Data storage | ~/.local/share/team/team.db | XDG convention via `dirs` crate |
| Testing | mockall + proptest + rstest + wiremock | Same stack as oven-cli, 85% coverage target |

## Commit Convention

Atomic conventional commits: `feat(scope):`, `fix(scope):`, `test(scope):`, `chore(scope):`, `refactor(scope):`.
Scopes: `db`, `api`, `core`, `tui`.
Run `cargo +nightly fmt --all` and `cargo clippy --all-targets --all-features -- -D warnings` before every commit.
