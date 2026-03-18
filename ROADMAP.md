# Roadmap

## Vision

Rust TUI that simulates a 6-person AI dev team. Each member is a Claude agent with persistent vector-DB memory. The user chats with the team to collaboratively produce PRDs, RFCs, User Stories, and Implementation Plans that feed into [oven-cli](~/dev/oven-cli) for automated code implementation.

## Current Status

**245 tests passing, 0 clippy warnings. Full pipeline wired end-to-end with autonomous heartbeat.**

### Completed

#### Phase 0: Scaffold (commit `a89b824`)
- Cargo workspace with 4 crates: `standup-db`, `standup-api`, `standup-core`, `standup-tui`
- `rustfmt.toml`, `deny.toml`, `justfile`, `CLAUDE.md` mirroring oven-cli conventions
- Workspace lint config: `unsafe_code = "forbid"`, clippy pedantic+nursery

#### Phase 1: Database Layer (commit `74264f8`)
- 3 SQL migrations in `crates/standup-db/migrations/`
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
- `agents/mod.rs`: `AgentRole` enum (Pm, Ux, Architect, SeniorDev, JrDev, Qe) with display names, model tiers, expertise areas, mention names, db keys, serde
- `agents/prompts.rs`: askama-based prompt assembly — 6 agent system prompts + 4 phase context templates. Supports memory and artifact injection.
- `phases/mod.rs`: `Phase` enum (Discovery → RFC → UserStories → ImplPlan) with `const fn next()`, transition validation, required/output artifacts
- `config/mod.rs`: TOML config with `ApiConfig`, `ModelsConfig`, `UiConfig`, `SessionConfig`, `MemoryConfig`, `ExportConfig`. Layered loading (file + env vars), validation
- 6 askama templates in `templates/agents/` — each agent has distinct personality, thinking style, communication patterns, and per-phase responsibilities. Architect & Senior Dev have devil's advocate directives.
- 4 phase context templates in `templates/phases/`
- **32 tests**

#### Phase 4: Memory System (commit `cffdeaa`)
- `memory/types.rs`: `MemoryType` enum (Decision, Preference, Context, Summary, Insight), `ScoredMemory`, `NewMemoryParams`, `MemoryQuery`
- `memory/retrieval.rs`: hybrid scoring (`score = 0.6 * cosine + 0.2 * recency + 0.2 * importance`), `rank_memories` top-k, `recency_score` with exponential decay
- `memory/mod.rs`: `store_memory`, `retrieve_memories_text_only` (text-only path without vector search), `memories_to_prompt` conversion, `parse_days_since`
- Per-agent namespacing + `shared` namespace for cross-agent memories
- **19 tests**

**Note on sqlite-vec**: Vector search is not yet integrated. Migration 002 creates the `memories` text table only. When adding vector search, add `sqlite-vec` crate dep to `standup-db`, register with `sqlite3_auto_extension` (`#[allow(unsafe_code)]`), and add a migration for `memory_vectors USING vec0`.

#### Phase 5: Orchestrator & Phases (commit `62f9d1a`)
- `orchestrator/mod.rs`: `RoutingDecision` struct, `SpeakingOrder` enum (Parallel/Sequential), speaker role parsing
- `orchestrator/routing.rs`: askama routing prompt template, `build_routing_prompt`, `parse_routing_response` (handles JSON in code blocks), `merge_forced_speakers` for @mentions, `extract_json` helper
- `session/mod.rs`: `create_session` (UUID), `advance_phase` (validates required artifact is approved), `complete_session`, `abandon_session`, `current_phase`
- `artifacts/mod.rs`: `create_artifact`, `revise_artifact`, `approve_artifact`, `artifacts_for_prompt` (deduplicates to latest version per type)
- `artifacts/export.rs`: `export_session_artifacts` to markdown files
- Routing prompt template at `templates/orchestrator/routing_prompt.txt`
- **26 tests**

#### Phase 6: TUI Foundation (commit `05d323d`)
- `main.rs`: terminal setup (raw mode, alternate screen), panic hook that restores terminal, event loop with `crossterm::event::poll` + 100ms tick
- `event.rs`: `AppEvent` enum — Key, Resize, AnimationTick, AgentStreamStart/Chunk/End/Error, RoutingDecision, PhaseTransition, ArtifactUpdated
- `app.rs`: `App` struct (full TUI state), `FocusPanel`, `SpriteState` (Idle/Thinking/Speaking), `ChatMessage`, `StreamingMessage`, `ArtifactTab` with cycling. Methods: `push_message`, `start_streaming`, `append_stream_chunk`, `finish_streaming`, `tick_animation`
- `ui/mod.rs`: root layout — vertical: top bar (5 rows) | content (min 8) | input (3 rows) | status (1 row). Content: horizontal 40%/60% split
- `ui/top_bar.rs`: 6 agent boxes with colored borders (idle=gray, thinking=yellow, speaking=green), ASCII sprite chars with bounce animation
- `ui/chat_panel.rs`: scrollable messages with role-colored labels, streaming cursor indicator, auto-scroll
- `ui/artifact_panel.rs`: tabbed viewer (PRD|RFC|Stories|Plan) with highlight, scrollable content
- `ui/input_bar.rs`: text input with visible cursor, @mention autocomplete popup overlay, mention badges
- `ui/status_bar.rs`: phase breadcrumb (Discovery > RFC > Stories > Plan) with current highlighted, cost display
- `handlers/input.rs`: full key handling — typing, backspace, cursor movement, Enter (submit), Tab (panel focus), Ctrl+C (quit), @ (autocomplete trigger), autocomplete navigation (Up/Down/Enter/Esc)
- `handlers/navigation.rs`: j/k scroll, h/l artifact tab switching
- **20 tests**

---

### Remaining Phases

#### Phase 7: TUI Sprites & Animation (commit `3fa4282`)
- `sprites/mod.rs`: `SpriteFrame` (Copy, &'static pixel rows), `SpriteSheet`, `HalfBlockCell` type alias, `render_halfblock()` — encodes 2 pixel rows per terminal row using ▀/▄ with fg/bg colors
- `sprites/data.rs`: 6 distinct 6×6 pixel character designs with per-agent colors (PM=cyan, UX=magenta, Architect=blue, Sr=green, Jr1=yellow, Jr2=red). Each has 2-frame idle bounce animation (shifted down by 1 pixel row). Color aliases: N=None, C/M/B/G/Y/R/W/S for palette
- `ui/top_bar.rs`: upgraded from ASCII chars to real half-block sprite rendering with centering, thinking dots overlay
- **8 new tests** (sprite sheets, half-block rendering, data validation)

#### Phase 8: TUI Streaming & Integration (commit `eb72887`)
- `actions.rs`: `Action` enum (SendMessage, StartSession, NextPhase, Export, Quit, None), `parse_command()` for slash commands (`/next-phase`, `/next`, `/export`, `/quit`, `/q`)
- `main.rs`: updated event loop — slash command parsing before chat dispatch, `handle_action()` dispatcher, status messages with @mention targets
- Streaming text rendering already built into chat_panel (blinking cursor on `StreamingMessage`)
- Autocomplete already built into input_bar (Phase 6)
- **5 new tests**

#### Phase 9: Backend Integration (commit `74930cb`)
- `backend/mod.rs`: `DbConn` type alias (`Arc<Mutex<Connection>>`), `open_db()` for file-based, `open_db_in_memory()` for testing, `export_dir()` helper
- `backend/session_manager.rs`: full async backend layer:
  - `start_session()`: creates DB session, updates app state
  - `advance_phase()`: validates approved prerequisites, transitions phase
  - `export_artifacts()`: writes latest artifact versions to session-specific subdirectory
  - `store_user_message()` / `store_agent_message()`: persists messages with cost tracking and agent state upsert
  - `load_artifact_content()`: loads latest version of an artifact type
  - `session_cost()`: sums total cost from cost_log
- `AgentMessageParams` struct to avoid too-many-arguments
- **8 async integration tests**

---

#### Post-Phase 9: Agent Invocation Pipeline (commits `481babc`, `fd1e1e4`, `ca5920e`, `2eb007a`)
- `orchestrator/stream.rs`: stream-json parser for claude CLI output (text extraction + cost/metadata)
- `orchestrator/invoke.rs`: `CommandRunner` trait + `RealCommandRunner` (spawns `claude -p --output-format stream-json --allowedTools Read,Glob,Grep`)
- `backend/discussion.rs`: full orchestration — user msg → DB → PM routing → agent invocation → mpsc streaming → DB persistence with cost tracking
- `main.rs`: `#[tokio::main]` async event loop with `tokio::select!` on terminal + mpsc + animation
- sqlite-vec integrated: `memory_vectors USING vec0` virtual table, `insert_embedding()`, `search_similar()` KNN
- **20 new tests** across stream parser, command runner, and vector search

---

#### Autonomous Heartbeat & Work Item Tree
- Migration 005: `work_items` table with parent-child tree structure, `artifacts.work_item_id` FK
- `standup-db/work_items.rs`: CRUD for work items (create, get, list, children, status/phase updates, count_by_status)
- `standup-core/orchestrator/actions.rs`: `PmAction` enum (Discuss, DraftArtifact, ReviseArtifact, ApproveAndAdvance, CreateWorkItems, AskUser, SessionComplete) with serde tagged parsing + fallback
- `standup-core/work_items.rs`: business logic (create_work_items, activate_next, complete_work_item, all_complete, summary_for_prompt)
- `standup-core/orchestrator/steering.rs`: steering prompt builder (full session state + available actions)
- `standup-core/orchestrator/drafting.rs`: artifact drafting prompts (PRD, RFC, user stories, impl plan) with parent artifact context
- `standup-tui/backend/heartbeat.rs`: turn-based heartbeat loop — PM evaluates state, decides action, executes, signals next beat
- Autopilot state: auto-enables on session start, `/auto` toggle, `/pause`, user interjection buffering, 200-beat safety limit
- **54 new tests** (245 total)

---

### Remaining Work

#### Future: Enhancements
- Real-time line-by-line streaming (currently waits for full claude response)
- Wire `/next-phase` and `/export` to actual backend calls
- Memory extraction: post-response Haiku call to extract decisions/preferences/insights
- Voyage API integration for embedding generation on memory storage
- Work item phase tracking in TUI (show active work item in status bar)
- Artifact panel auto-refresh when new artifacts are drafted
- Session cycling: after session_complete, prompt for next goal
- `cargo llvm-cov` coverage audit to hit 85%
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
| Config | TOML at ~/.config/standup/config.toml | Matches oven-cli pattern |
| Data storage | ~/.local/share/team/standup.db | XDG convention via `dirs` crate |
| Testing | mockall + proptest + rstest + wiremock | Same stack as oven-cli, 85% coverage target |

## Commit Convention

Atomic conventional commits: `feat(scope):`, `fix(scope):`, `test(scope):`, `chore(scope):`, `refactor(scope):`.
Scopes: `db`, `api`, `core`, `tui`.
Run `cargo +nightly fmt --all` and `cargo clippy --all-targets --all-features -- -D warnings` before every commit.
