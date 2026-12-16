# Julka POC: gap analysis toward a ticket board

Base: `main` at `cf79699` (2026-12-11). Read-only audit; nothing was built or run.

## Summary

1. The core already does the hard part: it runs Claude Code through ACP, journals every change, answers permissions, switches models, and stops every process on quit (`crates/core/src/acp/`).
2. Julka already has its own SQLite file (`julka.db`), but it holds one table: `projects` (`crates/core/src/projects/sqlite.rs:9-11`). Everything else is read from Claude's own session store through ACP `session/list`.
3. There is no ticket, workflow status, spec, account, notification or git-write code anywhere.
4. The UI is organised as project → worktree folder → session rows (`apps/desktop/src/lib/workspace/sidebar.ts:19-59`); the `Workspace` class (397 lines) is session-centric.
5. "Session" means three things: a Julka process slot (`SessionId(u32)`, random, ephemeral), an ACP conversation id (string, durable), and a listed past conversation (`PastSession`). A ticket must point at the durable one.
6. Useful raw material is produced but dropped: ACP `plan` and `session_info_update` (title) are ignored in `UpdateTranslator::translate` (`crates/core/src/acp/updates.rs:65`); `Quota` events reach the UI and are discarded (`conversation.ts:172-173`); `needingAttention` is computed but never shown (`registry.svelte.ts:22-24`).
7. Hooks for accounts exist but are unused: `AgentLaunch.account_home` sets `CLAUDE_CONFIG_DIR` (`providers/claude/acp.rs:22-26`) but `start_session` never fills it (`src-tauri/src/commands.rs:36-40`).
8. Worktrees are listed read-only with `gix` (`projects/worktrees.rs:21-34`); Julka cannot create one.
9. Biggest frictions: one private migration list per repository struct, viewing an old conversation means resuming a process, and no core-side place to record "this ticket ran this conversation".
10. Smallest path: (1) tickets table + manual board, (2) start/resume an agent from a ticket and store the conversation id, (3) live card line + alerts, (4) plan-based progress, (5) worktree per ticket, (6) accounts. Each step ships alone.

---

## 1. Inventory

### 1.1 Core (`crates/core`, no Tauri dependency)

Layering rule (`crates/core/AGENTS.md`): `agent/` (domain) ← `acp/` (protocol) ← `providers/<agent>/`. `projects/` and `process.rs` sit beside them.

**Domain (`crates/core/src/agent/`)**

| Item | Where | What it is |
|---|---|---|
| `AgentEvent` | `agent/event.rs:13-62` | UI contract: `SessionStarted{session_id, model, models}`, `StateChanged`, `AssistantText`, `UserText{interrupted, pastes}`, `ToolCall`, `PermissionRequested`, `RequestCancelled`, `ToolResult`, `Quota{windows}`, `ModelChanged`, `PromptCompleted{outcome, cost_usd}` |
| `AgentState` | `agent/event.rs:148-152` | `Working`, `WaitingForUser`, `Idle` (live agent state only; no workflow meaning) |
| `QuotaWindow` / `QuotaStatus` | `agent/event.rs:109-140` | five-hour / seven-day windows, `NearLimit`, `Exhausted` |
| `SessionId(u32)` | `agent/session.rs:13` | Julka-side handle of a running process; chosen by the UI |
| `SessionOrder` | `agent/session.rs:25-31` | `SendPrompt`, `Allow`, `Deny`, `ChooseModel`, `Stop` |
| `SessionChange` / `SessionUpdate` | `agent/session.rs:39-91` | numbered (`seq`) journal entries: `Agent`, `Unreadable`, `OrderFailed`, `Ordered`, `Crashed`, `Ended` |
| `RunningSession` | `agent/session.rs:51-58` | `id`, `project`, `working_dir`, `resumed`, full `changes`, `seq` (used to rebuild the UI after reload) |
| `PastSession` | `agent/session.rs:99-104` | `id` (ACP id), `cwd`, `title`, `updated_at` |
| `AgentLaunch` | `agent/launch.rs:4-10` | `project`, `working_dir`, `account_home`, `model`, `resume_session` |
| `SessionRegistry` | `agent/registry.rs:14-184` | in-memory slots keyed by `SessionId`; `Place{project, working_dir, resumed}` (`:15-19`); journal + `seq` (`:28-44`); `close`/`until_empty` for shutdown |

**Protocol (`crates/core/src/acp/`)**

- `Supervisor<L: AgentLauncher>` (`acp/supervisor.rs:18-101`): `start(id, command, setup)`, `list_sessions(command, folders)`, `order`, `running`, `shutdown(grace)`. Emits `SessionUpdate` on one unbounded channel (`:26-35`).
- `SessionActor` / `Conversation` (`acp/session.rs:35-489`): one task per agent; opens or resumes (`:74-104`), replays resumed history (`:271-275`), handles permissions (`:318-336`, `:441-457`), model change (`:358-419`), stop/cancel (`:468-478`), crash vs end (`:114-147`).
- `open` handshake (`acp/handshake.rs:64-94`): `initialize`, `session/new` or `session/load`, set mode, set model, read model list.
- `UpdateTranslator` (`acp/updates.rs:41-182`): ACP `SessionUpdate` → `AgentEvent`. Handles message chunks, tool calls, usage/cost. **Ignores every other variant** (`:65`), including `Plan`, `PlanUpdate`, `SessionInfoUpdate`, `AgentThoughtChunk`, `CurrentModeUpdate` (all present in `agent-client-protocol-schema` 1.23.1, `src/v1/client.rs:103-137`).
- `list_sessions` (`acp/listing.rs:43-134`): spawns a fresh adapter process, calls ACP `session/list` per folder, de-duplicates, sorts by `updated_at`.
- `Dialect` trait (`acp/dialect.rs:7-15`): provider-specific prompt markers and usage metadata.
- `permissions.rs`: maps Allow/Deny to the agent's options.

**Providers (`crates/core/src/providers/`)**

- `AgentProfile` trait (`providers/profile.rs:5-8`): `command(&AgentLaunch)`, `session_setup(&AgentLaunch)`.
- `ClaudeAcp` (`providers/claude/acp.rs:15-42`): runs `npx --yes @agentclientprotocol/claude-agent-acp@0.116.0`; sets `CLAUDE_CONFIG_DIR` from `account_home` (`:22-26`); mode `default` (ask before acting).
- `ClaudeDialect` (`providers/claude/dialect.rs`), `quota.rs` (rate-limit windows from `_meta["_claude/rateLimit"]`), `transcript.rs` (interrupt markers, folded pastes).

**Process (`crates/core/src/process.rs`)**: `CommandSpec`, `SystemProcessRunner`, `ProcessTree` (job object on Windows, process group on Unix, `:85-93`, `:149-215`), stderr tail kept for errors (`:27`).

**Projects and worktrees (`crates/core/src/projects/`)**

- `Project{path, name}` (`project.rs:9-25`).
- `ProjectRepository` trait (`repository.rs:5-9`) + `StorageError` (`:11-47`).
- `SqliteProjects` (`sqlite.rs:14-67`): `rusqlite` + `rusqlite_migration`; one migration (`:9-12`).
- `WorktreeSource` / `GitWorktrees` (`worktrees.rs:15-63`): lists main + linked worktrees and their branch with `gix`. Read-only.

### 1.2 Tauri layer (`apps/desktop/src-tauri/src/`)

| Item | Where |
|---|---|
| Commands: `start_session(session, project, working_dir, resume)` | `commands.rs:27-49` (always `ClaudeAcp`, no model, no account) |
| `running_sessions` | `commands.rs:51-55` |
| `list_sessions(working_dir)` → `ProjectHistory{worktrees, sessions}` | `commands.rs:57-87` |
| `order_session(session, order)` | `commands.rs:89-99` |
| `list_projects` / `add_project` / `remove_project` | `commands.rs:101-126` |
| `quit` | `lifecycle.rs:82-88` |
| Event `SessionUpdated(SessionUpdate)` | `events.rs:7-16` |
| Event `QuitRequested` | `lifecycle.rs:19-20` |
| DB file `julka.db` in `app_data_dir` | `lib.rs:15`, `lib.rs:50-54` |
| Tray, hide-on-close, stop agents on exit (10 s grace) | `lifecycle.rs:17`, `:22-33`, `:64-99` |
| `tauri-specta` bindings, checked by a test | `bindings.rs:10-51` |

Plugins: `tauri-plugin-dialog` only (`src-tauri/Cargo.toml`). No notification plugin.

### 1.3 UI (`apps/desktop/src/`)

**Backend boundary** (`lib/backend/`): `Backend`, `Folders`, `ProjectStore`, `AppLifecycle` interfaces (`backend.ts:10-37`), Tauri implementations (`tauri-backend.ts`), fakes for tests (`fake-backend.ts`, `fake-project-store.ts`).

**Session models** (`lib/sessions/`)

- `SessionRegistry` (`registry.svelte.ts:17-113`): map `SessionId → Session`; random u32 ids (`:13-15`); routes `SessionUpdated` by `seq` (`:98-112`); adopts running sessions after reload (`:39-65`); `needingAttention` (`:22-24`, unused by components).
- `Session` (`session.svelte.ts:16-122`): conversation, draft, `send`, `allow`, `deny`, `chooseModel`, `stop`; `title` = resumed title or first prompt (`:33-35`); `agentSessionId` (`:41-43`); `runs(agentSessionId)` (`:49-53`).
- `conversation.ts`: pure reducer `applyChange` (`:93-112`, `:127-175`); `Quota` ignored (`:172-173`); turn outcome notice with cost (`:183-190`).
- `status.ts`: `SessionStatus` = `starting | working | waiting | idle | ended | failed` (`:3`, `:7-21`); `needsAttention` (`:38-41`).
- `feed.ts`: folds each turn's tool calls (`:15-71`); `workSummary` (`:73-81`).
- `tools.ts`: `toolSummary(input)` picks `command`/`file_path`/`pattern`… for a one-line label (`:1-10`).
- `quitting.svelte.ts`: quit dialog flow.

**Workspace models** (`lib/workspace/`)

- `Workspace` (`workspace.svelte.ts:29-390`): projects, selection, start/resume/restart/close, "only looked at" auto-close (`:181-196`, `:367-377`), removal of a project stops its sessions (`:111-137`).
- `PastSessions` (`past-sessions.svelte.ts`): per-project cache of `list_sessions` results and worktrees.
- `OpenSessions` (`open-sessions.svelte.ts`): project path → open `SessionId`s.
- `View` (`view.svelte.ts:3-55`): `(project, session, past)` triple.
- `sidebar.ts`: rows (`starting | open | past`) grouped by worktree folder (`:19-59`).

**Components**: `routes/+page.svelte` (sidebar `ProjectList` + `ProjectSessions`, main `ProjectView` / `ResumingView`), `routes/+layout.svelte` (wires registry, workspace, quit), `components/session/*` (`SessionView`, `ConversationFeed`, `WorkGroup`, `ToolCall`, `PermissionCard`, `Composer`, `ModelChooser`, `SessionControls`), `StatusBadge`, `SessionIcon`, `MainHeader`.

### 1.4 Persistence

| Data | Stored by | Where |
|---|---|---|
| Project list | Julka, SQLite | `julka.db`, table `projects(id, path)` (`sqlite.rs:9-11`) |
| Running session journal | Julka, memory only | `SessionRegistry` slots (`agent/registry.rs:21-26`); gone on quit |
| Past conversations, titles, transcript | Claude Code (via the ACP adapter) | read through `session/list` and `session/load`; Julka keeps nothing |
| Worktrees | git | read through `gix` on each `list_sessions` |
| Sidebar width | browser storage | `autoSaveId="julka-sidebar"` (`+page.svelte:97`) |

---

## 2. Gaps against the target

| # | Gap | Today | Size | Where it plugs in |
|---|---|---|---|---|
| G1 | **Ticket entity + storage** | none | M | New `crates/core/src/tickets/` mirroring `projects/` (type, `TicketRepository` trait, SQLite impl). Needs a shared DB/migration module first (see F4). Tauri commands beside `commands.rs:101-126`; `TicketStore` interface in `lib/backend/backend.ts`. |
| G2 | **Workflow statuses + transitions** | only live `AgentState` / UI `SessionStatus` | S | Enum on the ticket (`todo`, `in_progress`, `in_review`, `done`, maybe `cancelled` as in Vibe Kanban `crates/db/src/models/task.rs:14-21`). Transition rules as pure functions in core (testable at 100 %). Automatic moves (start → In progress; turn completed → In review) in core or a UI model, not in components. |
| G3 | **Ticket ↔ worktree ↔ conversation link** | `RunningSession` knows `project`, `working_dir`, `resumed` only (`agent/session.rs:51-58`) | M | Columns on the ticket: `worktree_path`, `branch`, `agent_session_id` (ACP id). The ACP id is only known when `SessionStarted` is published (`acp/session.rs:87-91`); record it there (core) rather than from the UI. Add `ticket` to `Place`/`RunningSession` so a reload can re-map running processes to cards. |
| G4 | **Live one-line activity** | tool line exists per call (`tools.ts:3-10`), title only from resume or first prompt (`session.svelte.ts:33-35`) | S | UI model: last running tool (`name` + `toolSummary`) or first line of the last assistant text, else status. Optionally translate `SessionInfoUpdate` (title, present in `tests/fixtures/acp_claude_write_turn.jsonl`) into a new `AgentEvent`. |
| G5 | **Progress percentage** | ACP `Plan` dropped (`updates.rs:65`) | S–M | New `AgentEvent::Plan{entries}` (content + status) in `agent/event.rs`, translated in `updates.rs`; capture a real fixture first (core rule). UI: checklist + `completed / total`. Fallback when the agent writes no plan: none (show status only). |
| G6 | **Notifications / alerts** | `needingAttention` unused (`registry.svelte.ts:22-24`); quota dropped (`conversation.ts:172-173`) | S–M | Card badge from `needsAttention`; OS notifications via `tauri-plugin-notification` (new plugin, capability entry) on waiting / failed / turn done / `QuotaStatus::NearLimit`. Quota state per account. |
| G7 | **Accounts** | `account_home` plumbed to `CLAUDE_CONFIG_DIR` but never set (`commands.rs:36-40`) | M | `accounts` table (name, provider, config dir); `start_session` takes an account; quota stored per account from `Quota` events; later automatic choice by quota. Login itself stays in the Claude CLI. |
| G8 | **Other providers (Codex, Gemini)** | `ClaudeAcp` hard-coded in `commands.rs:44-45`, `:80` | M each | New `providers/<agent>/` with `AgentProfile` + `Dialect` (already designed for it). Command must take a provider id. |
| G9 | **Worktree creation per ticket** | listing only (`worktrees.rs:21-34`) | M | `WorktreeSource` gains `create(project, branch, path)`. Check whether `gix` supports `worktree add`; if not, run `git worktree add` through `process.rs` and say why. Cleanup on Done. |
| G10 | **Spec stage (need → spec → tickets)** | none | L | Later. A "spec" ticket type whose agent writes a spec file and proposes child tickets; parent/child link on tickets (Vibe Kanban: `parent_workspace_id`). Not needed for the first board. |
| G11 | **Git / PR actions** | none | M–L | Diff summary, commit, push, `gh pr create`, PR status → In review/Done. Vibe Kanban keeps `pull_requests` rows. Later. |
| G12 | **Viewing a ticket's history without running an agent** | viewing a past conversation resumes a process (`workspace.svelte.ts:181-196`) | M | Either accept resume-on-open, or read the transcript read-only (Claude JSONL in `~/.claude/projects`, provider-specific) or keep Julka's own journal on disk. |
| G13 | **Initial prompt from the ticket** | `start_session` starts empty | S | Reuse `SessionOrder::SendPrompt` right after start, with title + description. No core change needed. |
| G14 | **Redmine / GitHub import** | none | L | Later; `source` + `external_id` columns reserved on the ticket. |

---

## 3. Design friction

**F1. "Session" names three different things.**
- `SessionId(pub u32)` (`agent/session.rs:13`) is a process slot. The UI picks it at random (`registry.svelte.ts:13-15`); it dies with the process.
- The ACP id (`AgentEvent::SessionStarted.session_id`, `event.rs:14-18`; `Session.agentSessionId`, `session.svelte.ts:41-43`; `RunningSession.resumed`) is the durable conversation.
- `PastSession.id` is the same ACP id, read from Claude's store.
- `Session.runs()` (`session.svelte.ts:49-53`) and `restart` (`workspace.svelte.ts:272-289`: close, then resume by ACP id) show the code already juggling both. A ticket must store the ACP id only. Renaming before tickets land would help: e.g. `RunId`/`AgentRun` for the process, `Conversation` (or keep `session`) for the ACP id.

**F2. The UI is organised around sessions, not work items.**
- `Workspace` (397 lines) owns selection, launching, resuming, closing and project removal for sessions (`workspace.svelte.ts:29-390`). `View` is a `(project, session, past)` triple (`view.svelte.ts:3-55`). Sidebar rows are `starting | open | past` grouped by worktree folder (`sidebar.ts:5-59`).
- Adding tickets inside `Workspace` would grow it further. A separate `Board` model (tickets of the current project + live state looked up in `SessionRegistry`) can reuse `SessionRegistry`, `Session`, `statusOf`, `toolSummary`, and open the existing `SessionView` on click.

**F3. The link "ticket → running agent" has nowhere to live in the core.**
- `Place` (`agent/registry.rs:15-19`) and `RunningSession` carry no owner id. After a window reload the UI rebuilds from `Supervisor::running()` (core rule), so a ticket id must be in `Place`/`RunningSession`, or derivable from the stored ACP id.
- The ACP id appears only inside the event stream (`acp/session.rs:87-91`). If the UI writes it to the ticket, a reload or crash between event and write loses the link. Persisting it from the core (a callback or a second consumer of `SessionUpdate` in core) is safer and matches "no orchestration in `src-tauri/`".

**F4. Storage is per repository, with private migrations.**
- `SqliteProjects` owns its `Connection` and a private migration list (`sqlite.rs:9-37`). A second `SqliteTickets` opening the same `julka.db` with its own list would fight over `PRAGMA user_version`.
- `StorageError` messages say "the project list…" (`repository.rs:20-22`).
- Fix before tickets: one `storage` module that owns the connection and the single migration list; `SqliteProjects` and `SqliteTickets` borrow it. Small change, keeps the trait pattern.

**F5. Past-session listing is slow and provider-owned.**
- Each `list_sessions` spawns a new `npx` adapter and calls `session/list` per worktree (`acp/listing.rs:49-58`, `commands.rs:64-87`). A board should not depend on it to render cards; ticket rows in `julka.db` must carry what the card needs (title, status, ACP id, worktree, last summary).

**F6. Viewing means running.** Opening a past conversation resumes an agent process (`workspace.svelte.ts:181-196`, `:316-329`), then closes it if untouched (`:374-377`). For a board where most cards are idle or done, clicking a card would spawn `npx` + Claude each time. Decide early: accept it, or store a read-only journal.

**F7. Live state is derived only in the UI, from the full conversation.**
- `statusOf` (`status.ts:7-21`) needs the whole `Conversation`. That works for running sessions (all are in `SessionRegistry`), but a finished ticket has no conversation in memory. The card needs persisted fields (last status, last summary, progress) written when a turn ends.

**F8. Contract rule vs. new events.** `crates/core/AGENTS.md`: never add an `AgentEvent` variant nobody reads. `Plan` and `SessionInfoUpdate` must ship together with their UI consumer (fine, but it rules out "translate everything first").

**F9. One provider, fixed options at the command boundary.** `start_session` hard-codes `ClaudeAcp` and ignores `model` and `account_home` (`commands.rs:36-45`). Ticket start needs provider, account, model and initial prompt; the command signature will change.

**Helps (keep):**
- `AgentProfile` + `Dialect` split: adding Codex/Gemini is designed in.
- Numbered journal + `running()` rebuild: a board can reload safely.
- `ProjectRepository` trait + SQLite + migrations: copy the pattern for tickets.
- `SessionOrder::SendPrompt`: first prompt from the ticket costs nothing.
- `ProcessTree` + `Supervisor::shutdown`: "agents stop when the app quits" is done.
- `toolSummary`, `workSummary`, `statusOf`, `needsAttention`: most of the card's live line already exists.
- UI test discipline (fake backend, logic outside components) makes a `Board` model easy to test.

---

## 4. Smallest path to a first ticket board

Each step is one or a few PRs, usable on its own.

1. **Manual board (no agent).**
   - Core: `storage` module owning `julka.db` + one migration list (F4); `tickets/` with `Ticket{id, project, title, description, status, position, created_at, updated_at}`, `TicketStatus{Todo, InProgress, InReview, Done}`, `TicketRepository` + SQLite impl.
   - Tauri: `list_tickets(project)`, `create_ticket`, `update_ticket`, `move_ticket`.
   - UI: `Board` model in `lib/board/`, `TicketStore` in `lib/backend/`; per-project board view with four columns (shadcn cards), create dialog, move by menu (drag later). Sidebar keeps projects; sessions list stays as is.
   - Result: a usable to-do board.

2. **Run a ticket.**
   - "Start" on a card: `registry.create` + `registry.begin` in the project folder (reuse `Workspace.launch` logic), then `SendPrompt` with title + description (G13).
   - Core records the ACP id on the ticket when `SessionStarted` arrives; `Place`/`RunningSession` get `ticket: Option<TicketId>` (F3).
   - Status moves to In progress on start.
   - Click card → existing `SessionView`; if the agent is not running, resume by stored ACP id (reuse `openPast`).

3. **Live card + alerts.**
   - Card shows agent name, `SessionStatus` badge, one-line activity (last tool `name · toolSummary`, else first line of last assistant text) (G4).
   - Persist `last_summary` and `last_status` on turn end, so idle cards still show something (F7).
   - `needsAttention` badge on cards; `tauri-plugin-notification` for waiting / failed / turn done (G6).
   - Optional: move to In review when a turn completes; user moves to Done.

4. **Progress from the agent's plan.**
   - Capture a real `plan` update from `claude-agent-acp` into `tests/fixtures/`; add `AgentEvent::Plan{entries}`; translate in `updates.rs`.
   - UI: checklist in the agent view, `completed / total` bar on the card; persist the last percentage.

5. **Worktree per ticket.**
   - On start, create a worktree + branch named after the ticket (`feat/<slug>`), store `worktree_path` and `branch` on the ticket; launch the agent there. Remove on Done (with confirmation).

6. **Accounts.**
   - `accounts` table (name, provider, config dir); pass `account_home` through `start_session`; pick an account per ticket; show quota from existing `Quota` events per account; alert on `NearLimit`.

After these: Codex/Gemini providers, spec stage and parent tickets, PR actions, Redmine/GitHub import.

Vibe Kanban comparison (`vibe-kanban/crates/db/src/models/`): `Task{project_id, title, description, status, parent_workspace_id}` (`task.rs:23-33`), `Workspace{task_id, branch, container_ref, worktree_deleted}` (`workspace.rs:42-54`), `Session{workspace_id, executor, agent_working_dir}`, `CodingAgentTurn{agent_session_id, prompt, summary, seen}` (`coding_agent_turn.rs:8-18`). Steps 1–3 above cover the same ground with three tables (tickets, plus ACP id and summary columns on the ticket) instead of five; split out workspaces/turns only when one ticket needs several agents.
