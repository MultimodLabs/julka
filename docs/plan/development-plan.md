# Julka development plan: from session viewer to ticket cockpit

- Written: 2026-12-16, on `main` at `19b1821`.
- Audience: a coding agent that implements one task per pull request, and the two developers who review.
- Background reading: `docs/research/julka-poc-gap-analysis.md` (code inventory and gaps), `docs/research/agent-progress-and-activity.md` (progress and activity line), `docs/research/ai-dev-workflows-2026.md` (workflow), `docs/research/agent-tools-landscape-2026.md` (other tools).

## 1. Goal

Two developers take a need all the way to a merged pull request inside Julka, without opening a terminal.

The board reads like an aircraft cockpit for a product owner. For every ticket in flight it answers "where is it?" in product words: "Shows the product page", "Moves the menu". It never says which class or file the agent edits. The technical view exists, one click away, inside the ticket.

The plan is done when this walk-through works on Windows and macOS:

1. Type a need. A ticket appears in `To do`.
2. Press Start. Julka creates a worktree and a branch, picks an account, and starts an agent.
3. The card shows the agent, the account, a product-language activity line, "step 3 of 7" with a bar, and a badge when the agent needs the developer.
4. The agent ends its turn. The card moves to `In review` and a system notification fires.
5. The developer reads the diff in the ticket, optionally asks for an AI review, then accepts or asks for changes.
6. Accept pushes the branch and opens the pull request. When GitHub reports the merge, the card moves to `Done`.

## 2. Decisions already taken

Do not reopen these in a task. If a task shows that one is wrong, stop and tell the developer.

| # | Decision |
|---|---|
| D1 | The ticket is the unit of work. Every agent run belongs to a ticket. There is no free-standing session in the UI. |
| D2 | Two lanes. Fast lane (default): need → ticket → agent. Full lane (one click): need → spec written with the agent → split into tickets → agents. |
| D3 | A quick prompt creates a ticket. The prompt becomes its title and objective. |
| D4 | Columns: `To do`, `In progress`, `In review`, `Done`, plus a hidden archive. The agent's live state is a badge on the card, not a column. |
| D5 | Julka moves a card by itself in three cases only: agent started → `In progress`; agent ended its turn → `In review`; pull request merged → `Done`. |
| D6 | An agent never marks a ticket `Done`. The developer does, or the merge does. |
| D7 | The card shows: title, agent and account, one activity line in product language, "step k of n" with a bar that never goes back, and a state badge. The board sorts tickets that need the developer first. |
| D8 | The card never shows tool names, file paths or code identifiers. Those live in the ticket's technical view. |
| D9 | Progress comes from the agent's own plan (ACP `plan` updates). No plan means no percentage: show an indeterminate bar and elapsed time. |
| D10 | No LLM summariser. Accounts are subscriptions and a summary would burn quota. Product wording comes from instructing the agent to keep its plan in product language. |
| D11 | No automatic start. One click starts one ticket. At most 3 running agents per machine by default (configurable). |
| D12 | Tickets and specs live in Julka's local SQLite file. No sync between the two developers. GitHub and Redmine import are out of scope. |
| D13 | One project is one git repository. A ticket belongs to one project. |
| D14 | Julka does the fixed git steps: create the worktree and branch at start, push and open the pull request (through `gh`) on accept. The agent codes and commits. Julka never merges; it detects the merge. |
| D15 | Review happens in Julka: a diff view in the ticket. AI review is an optional button, never automatic. The developer can accept directly. The developer is the final judge. |
| D16 | Reopening: a message on an `In review` or `Done` ticket resumes the same conversation in the same worktree and moves the ticket to `In progress`. A missing worktree is recreated from the branch. |
| D17 | Plan gate: a per-ticket option starts the agent in plan mode; the developer approves before code is written. Off in the fast lane, on in the full lane. |
| D18 | Settings resolve on three levels: global → project → ticket. The most specific wins. Settings: provider, account, model, permission mode, worktree fate. Defaults: edits accepted without asking, worktree kept. |
| D19 | Accounts are highly configurable. Several accounts per provider. Providers: Claude Code (exists), then OpenCode (which also reaches DeepSeek and other models), then Codex and Gemini. A ticket keeps its account for its whole life. Default account: the one with the most quota left. |
| D20 | System notifications in four cases: the agent needs the developer, a ticket enters review, an error, quota almost exhausted. The tray icon shows a counter. |
| D21 | Agents stop when Julka quits (already built). No daemon. |
| D22 | No Windows CI. Windows-only code paths must be checked by hand on Windows. |

Out of scope for this plan: several agents working on one ticket at the same time, sync between machines, GitHub Issues or Redmine import, a merge button, an LLM summariser.

## 3. Working terms

A separate session owns the project glossary. Until it lands, use these words in code and UI, and rename later if the glossary says otherwise.

- **Ticket**: one unit of work with a title, an objective and a stage.
- **Stage**: where the ticket stands in the workflow (`todo`, `in_progress`, `in_review`, `done`, `archived`).
- **Conversation**: one durable agent conversation, identified by the agent's own id (the ACP session id). A ticket has several over time: build, review, spec.
- **Run**: one live agent process (today's `SessionId(u32)`). It dies with the process. Never store it.
- **Account**: one login of one provider, isolated in its own config folder.
- **Provider**: one kind of coding agent (Claude Code, OpenCode, Codex, Gemini).

"Session" already means three things in the code (gap analysis, F1). Do not add a fourth. Do not do a mass rename as part of this plan.

## 4. How to work through this plan

For the coding agent:

1. Take the first unchecked task whose dependencies are all checked. One task is one branch and one pull request, named after the task's title (`feat/…`, `refactor/…`).
2. Read `AGENTS.md`, then the area file of every area the task touches (`crates/core/AGENTS.md`, `apps/desktop/AGENTS.md`). Those rules win over this plan.
3. Work test-first, one behaviour at a time. Core lines stay covered at 100%.
4. A new `AgentEvent` variant or field ships in the same pull request as the code that reads it.
5. Every quirk of a real agent gets a sanitised capture in `crates/core/tests/fixtures/` and a test that reads it. Tasks marked **Spike** produce that capture before any design.
6. After changing a type the UI sees, regenerate bindings with `JULKA_UPDATE_BINDINGS=1 cargo test -p julka`. Never edit `bindings.ts` by hand.
7. Components only display. Rules go in a model under `apps/desktop/src/lib/` with Vitest tests. No custom CSS.
8. Check UI work in the real app with `pnpm dev:inspect` before calling it done.
9. Before writing infrastructure code, look for a maintained crate. If none fits, say why in the pull request.
10. Run `/code-review` before each commit. Tick the task's box in this file in the same pull request.
11. If a task turns out larger than one reviewable pull request, split it and add the sub-tasks here.

Phases 0 to 3 are strictly ordered. After phase 3, phases 4, 6 and 7 are independent of each other and two developers can take them in parallel. Phase 5 needs phase 4.

## 5. Target data model

One SQLite file (`julka.db`), one migration list. Columns arrive with the task that needs them, not before.

```
projects(id, path)                                            -- exists

tickets(id, project_id, title, objective, stage, position,
        parent_id, lane,                                      -- phase 7
        spec,                                                 -- phase 7
        worktree_path, branch, base_branch,                   -- phase 4
        pr_number, pr_url, pr_state,                          -- phase 4
        activity, steps_done, steps_total, agent_state,       -- phase 3
        created_at, updated_at, archived_at)

conversations(id, ticket_id, kind, agent_conversation_id,     -- phase 2
              provider, account_id, model, created_at)        -- kind: build | review | spec

ticket_blockers(ticket_id, blocked_by_ticket_id)              -- phase 7

accounts(id, provider, name, config_dir, created_at)          -- phase 6
account_quota(account_id, window, status, resets_at, seen_at) -- phase 6

settings(scope, scope_id, key, value)                         -- phase 6; scope: global | project | ticket
```

The card must render from `tickets` alone, with no agent process and no call to the agent's session listing (gap analysis F5, F7).

## 6. Tasks

Each task lists what to build, how to know it is done, and the tests that must exist. Paths are starting points taken from the gap analysis; check them against the code before relying on them.

### Phase 0: foundations

- [ ] **T0.1 `docs: record the ticket model and the agent lifetime`**
  - Prerequisite: both developers agree to D1, because phase 2 replaces the session-centric sidebar.
  - Write `docs/adr/0001-agents-stop-with-the-app.md` (D21) and `docs/adr/0002-the-ticket-is-the-unit-of-work.md` (D1, with the rejected alternative: sessions with an optional ticket link, as in Vibe Kanban). One short paragraph each: context, decision, why.
  - Update the Product section of `AGENTS.md` to describe the ticket flow in D1 to D6. Keep it short.
  - Done when: both ADRs exist and `AGENTS.md` no longer describes a session-centric product.

- [ ] **T0.2 Spike: `test(core): capture the agent's plan updates`**
  - Question: does the pinned Claude adapter send ACP `plan` updates, and with which wording and timing? No fixture contains one today.
  - Run a real turn on a multi-step task with `CLAUDE_CODE_ENABLE_TODO_TOOLS=1` in the agent's environment, once with a current large model and once with the small one. Capture the raw updates.
  - Also try a prompt preamble that asks for plan steps in product language (see T3.4) and capture the result.
  - Deliver: sanitised fixtures in `crates/core/tests/fixtures/`, a line per finding in the fixtures `README.md`, and a short "Findings" note appended to this task (entries' fields, whether the full list is resent each time, whether the env var is needed, how product-like the wording gets).
  - Done when: the note says go or no-go for D9. On no-go, stop and tell the developer; the fallback to discuss is an agent-callable status tool (see T3.8).

- [ ] **T0.3 `refactor(core): share one database and one migration list`**
  - Today `SqliteProjects` owns its connection and a private migration list; a second repository would fight over `PRAGMA user_version` (gap analysis F4).
  - Add a `storage` module that opens `julka.db` and owns the single migration list. `SqliteProjects` borrows it. Make `StorageError` wording independent of projects.
  - Done when: behaviour is unchanged, an existing database with the old `user_version` still opens, and a second repository can add a migration without touching `projects/`.
  - Tests: opening a database created by the previous version; migrations apply once and in order.

### Phase 1: a manual board

- [ ] **T1.1 `feat(core): model tickets and their stages`** (needs T0.3)
  - New `crates/core/src/tickets/`: `Ticket`, `TicketId`, `Stage`, and stage transitions as pure functions. Allowed manual moves: any stage to any stage except into `Done` by an agent (D6 is enforced by who calls, see T2.4). `archived` is reachable from any stage and reversible.
  - Position inside a column is an ordered value that survives inserting between two cards.
  - Tests: every transition rule; ordering after insert, move and archive.

- [ ] **T1.2 `feat(core): store tickets in SQLite`** (needs T1.1)
  - `TicketRepository` trait plus SQLite implementation, same pattern as `ProjectRepository`. Operations: create, list by project (archived excluded unless asked), update title and objective, move (stage and position), archive, unarchive.
  - Deleting a project deletes its tickets in the same transaction.
  - Tests: through the trait, on a temporary file.

- [ ] **T1.3 `feat(desktop): expose tickets to the UI`** (needs T1.2)
  - Tauri commands that call the core and map errors, nothing else. `TicketStore` interface in `lib/backend/`, Tauri implementation, and a fake that behaves like the real one (naming, failures, ordering). Regenerate bindings.
  - Tests: the bindings test passes; the fake has its own tests for ordering and failures.

- [ ] **T1.4 `feat(desktop): add the board model`** (needs T1.3)
  - `lib/board/`: a `Board` model for the current project: columns, create, edit, move, archive, and the sort rule placeholder (creation order for now). No component logic.
  - Tests: Vitest with the fake store, including a failed write that leaves the board unchanged and reports the error.

- [ ] **T1.5 `feat(desktop): show the board`** (needs T1.4)
  - Selecting a project shows its board: four columns of shadcn cards, a "new ticket" input that takes one line (title) and an optional objective, a card menu to move and archive, an archive view.
  - Keep the existing session list reachable for now; it is retired in T2.5.
  - Done when: checked in the real app, a ticket survives a restart, and an empty project shows an empty state that invites the first ticket.

### Phase 2: run a ticket

- [ ] **T2.1 `feat(core): tie a run to its ticket`** (needs T1.2)
  - Add the ticket to `Place` and `RunningSession` so the UI can rebuild cards from `Supervisor::running()` after a reload (gap analysis F3).
  - Add the `conversations` table and repository. The core, not the UI, records the agent's conversation id when the session starts, so a reload between event and write loses nothing.
  - Tests: with the fake ACP agent: starting for a ticket records one `build` conversation; a reload sees the ticket on the running session.

- [ ] **T2.2 `feat(core): start a ticket`** (needs T2.1)
  - One use case, callable from a thin command: check the concurrency limit (D11), compose the first prompt from the ticket's title and objective, start the agent in the project folder, move the ticket to `In progress` (D5).
  - Prompt composition lives in a small `prompts` module with one template per conversation kind, so T3.4, T5.3 and T7.2 only add templates.
  - Starting a ticket that already has a `build` conversation resumes it instead.
  - Tests: limit reached returns a typed error and changes nothing; the prompt contains title and objective; resume path.

- [ ] **T2.3 `feat(desktop): start and open a ticket from the board`** (needs T2.2, T1.5)
  - Start button on a `To do` card. Clicking any card opens the ticket: header (title, objective, stage) and the existing `SessionView` as its technical view.
  - Opening a ticket whose agent is not running shows its history without starting a process when the adapter allows it (the core already reads history with `_session/read`); the composer resumes on first message.
  - The "new ticket" input gets a second action, "Create and start" (D3).
  - Done when: checked in the real app, including a window reload while an agent works.

- [ ] **T2.4 `feat: move tickets with the agent's turns`** (needs T2.2)
  - Core rule: when a build turn completes normally, the ticket moves to `In review` (D5). A crash or a cancelled turn does not move it. Nothing an agent does can produce `Done` (D6).
  - Reopen rule (D16): a prompt sent on an `In review` or `Done` ticket moves it to `In progress` before the agent starts.
  - Tests: each rule with the fake agent, including crash and cancel.

- [ ] **T2.5 `refactor(desktop): retire the session-centric sidebar`** (needs T2.3)
  - The sidebar lists projects only. The board is the main view.
  - Conversations that exist in the agent's store but belong to no ticket appear in an "Unassigned conversations" list per project, loaded on demand, with one action: "Make a ticket", which creates a ticket in `In review` linked to that conversation.
  - Remove the code that only served the old sidebar (`sidebar.ts`, parts of `Workspace`), keeping what the ticket view reuses.
  - Done when: no UI path starts an agent without a ticket.

### Phase 3: the cockpit card

- [ ] **T3.1 `feat(core): read the agent's plan`** (needs T0.2 with a go)
  - Add the plan to the UI contract (`AgentEvent`) and translate it in `acp/updates.rs`, driven by the T0.2 fixtures. Set the environment variable from T0.2 in the Claude profile if the spike showed it is needed.
  - Ships together with T3.2, which reads it (contract rule).
  - Tests: fixture-driven translation; unknown entry statuses do not break the turn.

- [ ] **T3.2 `feat(core): keep each ticket's activity and progress`** (same pull request as T3.1, or stacked)
  - A core consumer of session updates maintains four persisted fields on the ticket: `agent_state`, `activity`, `steps_done`, `steps_total`.
  - Activity line, first match wins (D7, D8):
    1. the agent waits for the developer → a fixed phrase per cause (question, permission);
    2. a plan step is in progress → that step's text;
    3. no plan yet → a fixed "getting started" phrase;
    4. the turn ended → a fixed "ready for review" phrase, or the error's short form.
  - Never derive the line from tool names, paths or commands.
  - Progress (D9): `steps_done` of `steps_total` from the plan. The displayed ratio never decreases while the ticket is in progress, and stays below 95% until the turn completes. If the plan grows, the "k of n" text updates and the bar holds. No plan → both null.
  - Write to SQLite on change, throttled so a chatty agent does not write on every chunk.
  - Tests: each priority rule; the bar never goes back when the plan grows; throttle; values survive a restart.

- [ ] **T3.3 `feat(desktop): show the cockpit card`** (needs T3.2)
  - Card: title, "agent · account" (account arrives in phase 6; show the provider until then), activity line, "step k of n" and bar (or indeterminate bar and elapsed time), badge: working, needs you, error, ready for review.
  - Board sort (D7): needs you, then error, then working, then the rest; stable inside each group.
  - Live updates come from the session stream for running tickets and from the stored fields otherwise; the two never disagree after a reload.
  - Tests: sort rule and badge rule in the `Board` model. Check in the real app with two agents running.

- [ ] **T3.4 `feat(core): ask agents for a plan in product words`** (needs T2.2, T0.2)
  - Add to the build template a short instruction: keep a step list, word each step as an outcome a product owner understands, in the developer's language, without file or class names; update it as work advances.
  - The wording language is one global setting. Do not detect the language of the ticket.
  - Use the wording that T0.2 found to work. If the adapter accepts an appended system prompt, prefer that over the first prompt and say so in the pull request.
  - Tests: the template contains the instruction and the configured language.

- [ ] **T3.5 `feat(desktop): show the step list in the ticket`** (needs T3.1)
  - In the ticket view, a checklist of the plan's steps with their state, above the conversation. This is the bridge between the card and the technical view.

- [ ] **T3.6 `feat(desktop): add the cockpit view`** (needs T3.3)
  - A view across all projects showing every ticket that is `In progress` or `In review`, grouped by project, sorted by D7, with the count of running agents against the limit (D11). It is the home screen.
  - Tests: grouping and sorting in a model.

- [ ] **T3.7 `feat(desktop): notify the developer`** (needs T3.2)
  - Look for the maintained Tauri notification plugin first. Fire a system notification in the four cases of D20 (the quota case arrives with T6.5), only when the window is not focused, and at most once per cause per ticket until the developer opens it.
  - Tray icon shows the number of tickets that need the developer. Clicking a notification opens the ticket.
  - The decision "should this notify" is a pure function with tests. Check the notifications by hand on Windows and macOS.

- [ ] **T3.8 (only if T0.2 says no-go, or wording stays technical) Spike: `feat(core): let the agent report its status`**
  - Offer the agent a small tool, through MCP, to report "what I am doing" and "step k of n" in product words. Discuss with the developer before building; this replaces the plan as the source for T3.2.

### Phase 4: worktree and git

- [ ] **T4.1 `feat(core): create a worktree and a branch for a ticket`**
  - Extend the worktree source with creation. Check whether `gix` can add a worktree; if not, run `git worktree add` through `process.rs` and say why in the pull request.
  - Branch name: conventional type plus a slug of the title (`feat/move-the-menu`), unique within the repository. Worktrees live in a Julka-owned folder beside the repository or in the app data folder; pick one, justify it, make it a global setting.
  - Record `worktree_path`, `branch`, `base_branch` on the ticket.
  - Tests: on a temporary repository: create, name collision, dirty main worktree does not block creation.

- [ ] **T4.2 `feat(core): run tickets in their worktree`** (needs T4.1, T2.2)
  - Starting a ticket creates its worktree first and launches the agent there. Resuming a ticket whose worktree is gone recreates it from the branch (D16).
  - Tests: start, resume with a missing worktree, resume with a missing branch returns a typed error.

- [ ] **T4.3 `feat(core): decide a worktree's fate`** (needs T4.1)
  - Default: keep (D18). A ticket-level action removes the worktree after confirmation and keeps the branch. Refuse to remove a worktree with uncommitted changes unless the developer confirms a second time.
  - Tests: remove clean, refuse dirty, branch survives.

- [ ] **T4.4 `feat(core): compute a ticket's diff`** (needs T4.1)
  - Changed files and patches between the ticket's branch (including uncommitted work in its worktree) and its base branch. Look for a crate or use `gix`/`git` output; do not write a diff algorithm.
  - Tests: added, modified, deleted, renamed and binary files on a temporary repository.

- [ ] **T4.5 `feat(desktop): show the diff in the ticket`** (needs T4.4)
  - A Review tab in the ticket: file list with change counts, a unified diff per file, large and binary files folded. Look for an existing Svelte or shadcn-compatible diff component before building one.
  - Done when: checked in the real app on a ticket with a few dozen changed files.

- [ ] **T4.6 `feat(core): push the branch and open the pull request`** (needs T4.1)
  - Push the ticket's branch and create the pull request with `gh` (title from the ticket, body from the objective). Store `pr_number`, `pr_url`. Typed errors for: `gh` missing, not logged in, no remote, push rejected.
  - Never force-push. Never target a branch other than the ticket's base.
  - Tests: command construction and error mapping with a fake process runner.

- [ ] **T4.7 `feat: follow the pull request`** (needs T4.6)
  - A chip on the card links to the pull request and shows open, merged or closed. While a ticket is `In review` with an open pull request, poll its state at a slow interval and on window focus. Merged → `Done` (D5).
  - Tests: the polling decision and the stage move are pure and tested; no timer in components.

### Phase 5: review

- [ ] **T5.1 `feat: accept a ticket or ask for changes`** (needs T4.5, T4.6)
  - Two actions on an `In review` ticket (D15). Accept: push and open the pull request; in a repository without a remote, move to `Done` directly. Ask for changes: a message box that sends the text to the build conversation, which reopens the ticket (D16).
  - Accept is available without any AI review.

- [ ] **T5.2 `feat(core): keep several conversations per ticket`** (needs T2.1)
  - A ticket's view lists its conversations by kind. Only one conversation of a ticket runs at a time (out of scope: several at once).
  - Tests: starting a second conversation while one runs returns a typed error.

- [ ] **T5.3 `feat: review a ticket with an agent, on request`** (needs T5.2, T4.4)
  - A "Review with AI" button on an `In review` ticket starts a `review` conversation in the same worktree with a fresh context and a review template (diff against base, the ticket's objective, report findings, change nothing). Provider, account and model come from settings and may differ from the build agent.
  - The findings show in the Review tab. One action sends selected findings to the build conversation as a change request.
  - The ticket stays `In review` while the reviewer runs.
  - Tests: template content; the stage does not move when a review turn ends.

### Phase 6: settings, accounts and providers

- [ ] **T6.1 `feat(core): resolve settings on three levels`** (needs T0.3)
  - `settings` table and a pure resolver: ticket overrides project overrides global overrides built-in default (D18). Keys: provider, account, model, permission mode, worktree fate, concurrency limit (global only), plan gate, wording language (global only).
  - Tests: every precedence case; unknown keys are ignored, not fatal.

- [ ] **T6.2 `feat(desktop): edit settings`** (needs T6.1)
  - A settings screen (global), a project settings panel, and per-ticket overrides in the ticket view. Each field shows where its value comes from.

- [ ] **T6.3 `feat(core): launch with the resolved permission mode and model`** (needs T6.1, T2.2)
  - Today the Claude profile always asks before acting. Map Julka's permission modes (ask every time, accept edits, plan only) to each provider's own mode ids inside `providers/<agent>/`. Default: accept edits (D18).
  - Tests: per provider, each mode maps to the expected setup.

- [ ] **T6.4 `feat(core): name the provider at launch`** (needs T2.2)
  - Replace the hard-coded Claude profile at the command boundary with a provider id resolved to an `AgentProfile` and `Dialect` from a registry. Record the provider on each conversation. No behaviour change with one provider.
  - Tests: unknown provider returns a typed error.

- [ ] **T6.5 `feat: manage accounts`** (needs T6.4, T6.1)
  - `accounts` table and repository. An account is a provider, a name and an isolated config folder that Julka creates. Julka stores no secret: login happens in the provider's own flow inside that folder. The account screen explains, per provider, how to log in, and shows whether the account works (a cheap check such as starting and closing a session).
  - Launch passes the account's folder to the provider (for Claude: the existing `account_home`, which nothing fills today).
  - Store quota windows per account from the quota events the UI discards today; show them in an account bar and as a hint on the card; fire the fourth notification of D20 at the near-limit status.
  - Tests: launch environment per account; quota stored and reloaded; near-limit triggers once.

- [ ] **T6.6 `feat(core): choose an account for a ticket`** (needs T6.5)
  - At first start, resolve the account from settings; with no explicit choice, take the account of the resolved provider with the most quota left, and skip exhausted ones. Record it on the conversation. Later conversations of the same kind reuse it (D19: no switch mid-ticket).
  - Tests: choice with unknown quota, with one exhausted account, with all exhausted (typed error).

- [ ] **T6.7 Spike then `feat(core): add the OpenCode provider`** (needs T6.4)
  - OpenCode is the second provider because it gives access to DeepSeek and other models through one agent (D19).
  - Spike first, from OpenCode's own documentation and a real run: how it speaks ACP, how it lists and selects models, how an isolated config or account is selected, what it sends for plans, usage and permissions. Capture fixtures.
  - Then add `providers/opencode/` (profile and dialect). If this forces a change in `acp/` or `agent/`, generalise there first, without naming the provider.
  - Done when: a ticket runs end to end on OpenCode with a non-Claude model, and the card shows activity and progress or the documented fallback.

- [ ] **T6.8 Spike then `feat(core): add the Codex provider`** (needs T6.4) Same recipe as T6.7.

- [ ] **T6.9 Spike then `feat(core): add the Gemini provider`** (needs T6.4) Same recipe as T6.7.

### Phase 7: the full lane

- [ ] **T7.1 `feat: write a ticket's spec`** (needs T1.2)
  - A `spec` Markdown field on the ticket, with an editor and a preview in the ticket view. A ticket with a spec shows a marker on its card.

- [ ] **T7.2 `feat: write the spec with an agent`** (needs T7.1, T5.2)
  - "Write a spec" on a `To do` ticket starts a `spec` conversation with an interview template: the agent questions the developer about the need, then proposes the spec. The developer saves the proposal into the ticket's spec with one action and can edit it.
  - Decide in the task, with a small spike, how the proposal travels from the agent to Julka (a file in a folder Julka names, or a marked block in the last message). Prefer the one that needs no parsing of free text.
  - The build template includes the spec when the ticket has one.

- [ ] **T7.3 `feat: split a spec into tickets`** (needs T7.2)
  - "Split" asks the spec conversation for a list of tickets (title, objective, which ones block which). Julka shows the proposed list; the developer edits, removes and confirms; Julka creates child tickets in `To do` with `parent_id` and blockers.
  - The parent's card shows "n of m children done".
  - Tests: creation is one transaction; a cycle in blockers is rejected.

- [ ] **T7.4 `feat: respect blockers`** (needs T7.3)
  - A blocked card shows what blocks it. Start is disabled until every blocker is `Done`, with an explicit override.

- [ ] **T7.5 `feat: gate a ticket on its plan`** (needs T6.3)
  - With the plan-gate option on (D17), the build conversation starts in plan-only mode. The ticket view shows the plan with Approve and Ask-for-changes. Approve switches the mode and lets the agent code. The card badge says "needs you" while the plan waits.
  - Default from settings: off; tickets created by Split default to on.

### Phase 8: comfort (optional, any order)

- [ ] **T8.1** Drag and drop between and inside columns.
- [ ] **T8.2** Keyboard: new ticket, start, open, next ticket that needs you.
- [ ] **T8.3** Search and filter tickets across projects.
- [ ] **T8.4** Cost and duration per ticket, from the turn outcomes the core already reports.

## 7. Risks and open points

| Risk | Where it bites | What to do |
|---|---|---|
| The adapter may not send usable `plan` updates | D9, phase 3 | T0.2 answers first. Fallback: T3.8. |
| Plan steps may stay technical despite the instruction | D8, D10 | T0.2 and T3.4 measure it. Fallback: T3.8. Do not add a summariser without asking. |
| OpenCode, Codex and Gemini details are not verified | T6.7 to T6.9 | Each starts with a spike against first-party documentation and a real capture. |
| Account isolation differs per provider | T6.5 | Keep "how to isolate" inside each provider's profile. |
| `gh` missing or logged out | T4.6 | Typed errors and a clear message; the rest of Julka works without it. |
| Windows paths are not compiled in CI | everywhere | Check each process, path and worktree task by hand on Windows (D22). |
| The second developer's UI is replaced | T2.5 | T0.1 requires their agreement first. |
| Glossary names may change | section 3 | Rename when the glossary lands; no mass rename before. |
