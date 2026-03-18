# 💻 Standup

A Rust TUI that simulates a 6-person AI dev team. Each team member is a Claude agent with persistent vector-DB memory. The team collaborates through four phases to produce PRDs, RFCs, User Stories, and Implementation Plans.

![screenshot](assets/screenshot.png)

## How it works

You describe a project goal. The PM agent takes over, routing discussion to the right team members, drafting artifacts, and advancing through phases automatically. You can interject at any time.

```mermaid
graph LR
  A[You type a goal] --> B[PM routes discussion]
  B --> C[Team discusses]
  C --> D[Artifact drafted]
  D --> E{Approved?}
  E -->|yes| F[Next phase]
  E -->|no| C
  F --> B
```

### The team

| Role | Mention | What they do |
|------|---------|--------------|
| PM | `@pm` | Orchestrates discussion, decides who speaks |
| UX | `@ux` | User flows, edge cases, experience |
| Architect | `@arch` | System design, devil's advocate |
| Sr. Dev | `@senior` | Implementation, devil's advocate |
| Jr. Dev | `@jr` | Asks clarifying questions |
| QE | `@qe` | Quality, testing, edge cases |

### Phases

```mermaid
graph LR
  Discovery["Discovery<br>(PRD)"] --> RFC["RFC<br>(RFC)"]
  RFC --> Stories["User Stories<br>(Stories)"]
  Stories --> Plan["Impl Plan<br>(Plan)"]
```

Each phase produces an artifact. The team discusses, drafts, and iterates until the artifact is approved, then moves on.

## Install

Requires Rust 1.85+ and the `claude` CLI (Anthropic).

```sh
git clone https://github.com/clayharmon/standup.git
cd standup
cargo install --path crates/standup-tui
```

Pre-download the embedding model (optional, it downloads on first run otherwise):

```sh
standup --prefetch
```

## Setup

Set your API key:

```sh
export ANTHROPIC_API_KEY="sk-..."
```

Or add it to `~/.config/standup/config.toml`:

```toml
[api]
claude_api_key = "sk-..."
```

## Usage

Run from any project directory:

```sh
standup
```

Type your project goal and press Enter. Autopilot kicks in -- the PM drives the team through all four phases. You get a PRD, RFC, User Stories, and Implementation Plan.

### Commands

| Command | What it does |
|---------|--------------|
| `/auto` | Toggle autopilot on/off |
| `/pause` | Pause autopilot |
| `/next` | Advance to next phase manually |
| `/export` | Export artifacts to `.standup/exports/` |
| `/resume` | Resume a previous session |
| `/quit` | Exit |

### Keybindings

| Key | What it does |
|-----|--------------|
| `Enter` | Send message |
| `@` | Open mention autocomplete |
| `Tab` | Switch focus between chat and artifacts |
| `Esc` | Exit input mode |
| `j/k` | Scroll up/down |
| `h/l` | Switch artifact tabs |
| `i` | Re-enter input mode |
| `Ctrl+C` | Quit |

### Mentions

Type `@` in your message to mention specific team members. The PM will route your message to them. You can mention multiple people: `@arch @senior what about caching?`

### Interjections

If autopilot is running and you want to steer the conversation, just type a message. It gets queued and delivered on the next heartbeat.

## CEO mode

A separate meta-agent that generates strategic product ideas for your codebase.

```sh
standup ceo
```

It reads your project, thinks about what to build, and writes numbered idea files to `.standup/ideas/`.

## Data

All data is stored per-project in `.standup/` (auto-added to `.gitignore`):

| Path | What |
|------|------|
| `.standup/standup.db` | SQLite database (sessions, messages, memories, costs) |
| `.standup/standup.log` | Debug log (tail -f to watch) |
| `.standup/exports/` | Exported artifacts |
| `.standup/ideas/` | CEO-generated ideas |

Config lives at `~/.config/standup/config.toml`. Embedding model cached at `~/.local/share/standup/models/`.

## Config

All fields are optional. Defaults work out of the box.

```toml
[session]
max_cost_per_session = 5.0    # USD spending cap
max_tokens_per_response = 4096

[ui]
animation_enabled = true
animation_fps = 10
panel_split = 40              # chat/artifact split percentage

[models]
# Override the model for any agent
# pm = "claude-opus-4-20250514"
```

## Sprite themes

The team's pixel art sprites rotate daily. Want a new look?

```sh
standup --reroll
```

## License

MIT
