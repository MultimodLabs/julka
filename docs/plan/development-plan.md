# Julka development plan: from session viewer to task cockpit

- Written: 2026-12-16. Revised the same day after both developers reviewed it (discussion on pull request #11). Base: `main` at `6f36b72`.
- Audience: a coding agent that implements one work item per pull request, and the two developers who review.
- Background reading: `docs/research/julka-poc-gap-analysis.md` (code inventory and gaps), `docs/research/agent-progress-and-activity.md` (progress and activity line), `docs/research/ai-dev-workflows-2026.md` (workflow), `docs/research/agent-tools-landscape-2026.md` (other tools). The research notes say "ticket"; this plan says "task" (see section 3).

## 1. Goal

Two developers take a need all the way to a merged pull request inside Julka, without opening a terminal.

The board reads like an aircraft cockpit for a product owner. For every task in flight it answers "where is it?" in product words: "Shows the product page", "Moves the menu". It never says which class or file the agent edits. The technical view exists, one click away, inside the task.

The plan is done when this walk-through works on Windows and macOS:

1. Type a need, or pick a GitHub issue. A task appears in `To do`.
2. Press Start. Julka creates a worktree and a branch, picks an account, and starts an agent.
3. The card shows the agent, the account, a product-language activity line, "step 3 of 7" with a bar, and a badge when it is the developer's turn.
4. The developer and the agent go back and forth as long as needed. The task stays `In progress`.
5. The developer judges the task finished and sends it to review. Julka runs the project's checks and shows the diff. The developer optionally asks for an AI review, then accepts or asks for changes.
6. Accept pushes the branch and opens the pull request. When the forge reports the merge, the card moves to `Done`.

## 2. Decisions already taken

Do not reopen these in a work item. If a work item shows that one is wrong, stop and tell the developer.

| # | Decision |
|---|---|
| D1 | The task is the unit of work. Every agent run belongs to a task. There is no free-standing session in the UI. A question to an agent is a task too: it is answered, then done. |
| D2 | Two lanes. Fast lane (default): need → task → agent. Full lane (one click): need → spec written with the agent → split into sub-tasks → agents. |
| D3 | A quick prompt creates a task. The prompt becomes its title and objective. |
| D4 | Columns: `To do`, `In progress`, `In review`, `Done`, plus a hidden archive. The agent's live state is a badge on the card, not a column. |
| D5 | Julka moves a card by itself in two cases only: agent started → `In progress`; pull request merged → `Done`. The end of an agent's turn moves nothing: the task stays `In progress` and the card says it is the developer's turn. The developer sends a task to review. |
| D6 | An agent never marks a task `Done` or `In review`. The developer does, or the merge does. |
| D7 | The card shows: title, agent and account, one activity line in product language, "step k of n" with a bar that never goes back, and a state badge. The board sorts tasks that wait for the developer first. |
| D8 | The card never shows tool names, file paths or code identifiers. Those live in the task's technical view. |
| D9 | Progress comes from the agent's own plan (ACP `plan` updates). No plan means no percentage: show an indeterminate bar and elapsed time. |
| D10 | No LLM summariser paid for by Julka. Accounts are subscriptions and a summary would burn quota. Product wording comes from instructing the agent to keep its plan in product language. If an agent already produces a summary or title for free, use it (checked in T0.2). |
| D11 | No automatic start. One click starts one task. At most 3 running agents per machine by default (configurable). |
| D12 | Tasks and specs live in Julka's local SQLite file. No sync between the two developers. A task can be created from a GitHub issue, on demand: title, objective, number and link are copied once, with no sync afterwards. Redmine is out of scope. |
| D13 | One project is one git repository. A task belongs to one project. |
| D14 | Julka does the fixed git steps: create the worktree and branch at start; on accept, push with git and open the pull request through the forge's API. The forge sits behind a trait: GitHub first (a maintained crate, `octocrab`), GitLab later. `gh` and `glab` only supply the token. The agent codes and commits. Julka never merges; it detects the merge. |
| D15 | Review happens in Julka and starts when the developer says so. Entering review runs the project's review checks (commands such as lint and tests) and shows the diff. AI review is an optional button, never automatic. The developer can accept directly and is the final judge. |
| D16 | Reopening: a message on an `In review` or `Done` task resumes the same conversation in the same worktree and moves the task to `In progress`. A missing worktree is recreated from the branch. |
| D17 | Plan gate: a per-task option starts the agent in plan mode; the developer approves before code is written. Off in the fast lane, on in the full lane. |
| D18 | Settings resolve on three levels: global → project → task. The most specific wins. Settings: provider, account, model, permission mode, worktree fate, review checks. Built-in defaults: worktree kept; permission mode **open** (see section 7), so keep today's behaviour, ask before acting, until the developers settle it. |
| D19 | Accounts are highly configurable. Several accounts per provider. Providers: Claude Code (exists), then OpenCode (which also reaches DeepSeek and other models), then Codex and Gemini. Default account: the one with the most quota left. A task may move to another account of the same provider when quota runs out, if T6.7 proves a conversation resumes there. A task never changes provider mid-conversation. |
| D20 | System notifications in four cases: the agent asks something, the agent ended its turn, an error, quota almost exhausted. The tray icon shows a counter. |
| D21 | Agents stop when Julka quits (already built). No daemon in the first version. |
| D22 | CI runs the core's tests on Windows as well as Linux. The UI and the Windows-only UI paths are still checked by hand on Windows. |
| D23 | An agent's live state is never stored. It is derived from the agents that actually run. Only what stays true after a restart is stored: the last known progress. |

Out of scope for this plan: several agents working on one task at the same time, sync between machines, Redmine import, GitLab (the trait leaves room), a merge button, a summariser paid for by Julka.

### What changed after review

1. "Ticket" became "task" (D1, section 3).
2. The end of a turn no longer sends a task to review; the developer does (D5, D6, T2.4).
3. Review runs project checks first (D15, T5.1).
4. A task can come from a GitHub issue (D12, T1.6).
5. Phase 4 starts from the GitHub work already under way (issue → branch → worktree).
6. Pull requests go through the forge's API, not the `gh` command (D14, T4.6, T4.7).
7. Live agent state is derived, not stored (D23, T3.2, section 5).
8. A task may change account within one provider, after a spike (D19, T6.7).
9. CI gets a Windows job for the core (D22, T0.4).

## 3. Working terms

A separate session owns the project glossary. Until it lands, use these words in code and UI, and rename later if the glossary says otherwise.

- **Task**: one unit of work with a title, an objective and a stage. `AGENTS.md` already uses this word. A task may have sub-tasks.
- **Stage**: where the task stands in the workflow (`todo`, `in_progress`, `in_review`, `done`). Archiving hides a task and keeps its stage, so unarchiving puts it back in its column.
- **Conversation**: one durable agent conversation, identified by the agent's own id (the ACP session id). A task has several over time: build, review, spec.
- **Run**: one live agent process (today's `SessionId(u32)`). It dies with the process. Never store it.
- **Account**: one login of one provider, isolated in its own config folder.
- **Provider**: one kind of coding agent (Claude Code, OpenCode, Codex, Gemini).
- **Forge**: where the repository is hosted and pull requests live (GitHub, later GitLab).
- **Work item**: one entry of this plan (T0.1, T1.2…). Not a domain word. A "step" is always a step of an agent's plan, as shown on the card.

"Session" already means three things in the code (gap analysis, F1). Do not add a fourth. Do not do a mass rename as part of this plan.

## 4. How to work through this plan

For the coding agent:

1. Take the first unchecked work item whose dependencies are all checked. One work item is one branch and one pull request, named after its title (`feat/…`, `refactor/…`).
2. Read `AGENTS.md`, then the area file of every area the work item touches (`crates/core/AGENTS.md`, `apps/desktop/AGENTS.md`). Those rules win over this plan.
3. Work test-first, one behaviour at a time. Core lines stay covered at 100%.
4. A new `AgentEvent` variant or field ships in the same pull request as the code that reads it.
5. Every quirk of a real agent gets a sanitised capture in `crates/core/tests/fixtures/` and a test that reads it. Work items marked **Spike** produce that capture before any design.
6. After changing a type the UI sees, regenerate bindings with `JULKA_UPDATE_BINDINGS=1 cargo test -p julka`. Never edit `bindings.ts` by hand.
7. Components only display. Rules go in a model under `apps/desktop/src/lib/` with Vitest tests. No custom CSS.
8. Check UI work in the real app with `pnpm dev:inspect` before calling it done.
9. Before writing infrastructure code, look for a maintained crate. If none fits, say why in the pull request.
10. Run `/code-review` before each commit. Tick the work item's box in this file in the same pull request.
11. If a work item turns out larger than one reviewable pull request, split it and add the parts here.

Phases 0 to 3 are strictly ordered. After phase 3, phases 4, 6 and 7 are independent of each other and two developers can take them in parallel. Phase 5 needs phase 4 and T6.1.

## 5. Target data model

One SQLite file (`julka.db`), one migration list. Columns arrive with the work item that needs them, not before.

```
projects(id, path)                                            -- exists

tasks(id, project_id, title, objective, stage, position,
      issue_number, issue_url,                                -- T1.6
      parent_id, lane, spec,                                  -- phase 7
      worktree_path, branch, base_branch,                     -- phase 4
      pr_number, pr_url, pr_state,                            -- phase 4
      steps_done, steps_total, last_step,                     -- phase 3: last known progress only
      created_at, updated_at, archived_at)

conversations(id, task_id, kind, agent_conversation_id,       -- phase 2
              provider, account_id, model, created_at)        -- kind: build | review | spec

task_blockers(task_id, blocked_by_task_id)                    -- phase 7

accounts(id, provider, name, config_dir, created_at)          -- phase 6
account_quota(account_id, window, status, resets_at, seen_at) -- phase 6

settings(scope, scope_id, key, value)                         -- phase 6; scope: global | project | task
```

Two rules follow from D23:

- No column says whether an agent works, waits or is idle. That comes from `Supervisor::running()` and the session stream. After a restart no agent runs, and the card says so.
- A card for a task with no running agent renders from `tasks` alone, with no agent process and no call to the agent's session listing (gap analysis F5, F7): its stage, and "stopped at: <last_step>, k of n".

The GitHub work under way keeps an issue ↔ branch link in the database. T4.1 folds that link into `tasks`.

## 6. Work items

Each work item lists what to build, how to know it is done, and the tests that must exist. Paths are starting points taken from the gap analysis; check them against the code before relying on them.

### Phase 0: foundations

- [ ] **T0.1 `docs: record the task model and the agent lifetime`**
  - Both developers agreed to D1 on pull request #11, so nothing blocks this.
  - Write `docs/adr/0001-agents-stop-with-the-app.md` (D21) and `docs/adr/0002-the-task-is-the-unit-of-work.md` (D1, with the rejected alternative: sessions with an optional task link, as in Vibe Kanban). One short paragraph each: context, decision, why.
  - Update the Product section of `AGENTS.md` to describe the task flow in D1 to D6. Keep it short.
  - Done when: both ADRs exist and `AGENTS.md` no longer describes a session-centric product.

- [ ] **T0.2 Spike: `test(core): capture the agent's plan updates`**
  - Question: does the pinned Claude adapter send ACP `plan` updates, and with which wording and timing? No fixture contains one today.
  - Run a real turn on a multi-step task with `CLAUDE_CODE_ENABLE_TODO_TOOLS=1` in the agent's environment, once with a current large model and once with the small one. Capture the raw updates.
  - Also try a prompt preamble that asks for plan steps in product language (see T3.4) and capture the result.
  - Also look for anything the agent already gives for free that reads like a summary: a session title update, a turn summary, any provider extension (D10).
  - Deliver: sanitised fixtures in `crates/core/tests/fixtures/`, a line per finding in the fixtures `README.md`, and a short "Findings" note appended to this work item (entries' fields, whether the full list is resent each time, whether the env var is needed, how product-like the wording gets, what free summaries exist).
  - Done when: the note says go or no-go for D9. On no-go, stop and tell the developer; the fallback to discuss is an agent-callable status tool (see T3.8).

- [x] **T0.3 `refactor(core): share one database and one migration list`**
  - Today `SqliteProjects` owns its connection and a private migration list; a second repository would fight over `PRAGMA user_version` (gap analysis F4).
  - Coordinate first: the GitHub work under way adds a table of its own. Agree which lands first; the other rebases onto the shared migration list.
  - Add a `storage` module that opens `julka.db` and owns the single migration list. `SqliteProjects` borrows it. Make `StorageError` wording independent of projects.
  - Done when: behaviour is unchanged, an existing database with the old `user_version` still opens, and a second repository can add a migration without touching `projects/`.
  - Tests: opening a database created by the previous version; migrations apply once and in order.

- [x] **T0.4 `ci: run the core's tests on Windows`**
  - Add a Windows job to `.github/workflows/ci.yml` that runs the tests of `julka-core` only. The repository is public, so the runner is free. This job would have caught the path and file-lock bugs fixed in pull request #12.
  - Keep the coverage gate on Linux. Do not build the desktop app on Windows in CI.
  - Then drop the "CI runs on Linux only" gotcha from `AGENTS.md`, or reword it to what is still true (the UI is not built on Windows).
  - Done when: the job is green on `main` and fails if a `cfg(windows)` path of the core breaks.

### Phase 1: a manual board

- [x] **T1.1 `feat(core): model tasks and their stages`** (needs T0.3)
  - New `crates/core/src/tasks/`: `Task`, `TaskId`, `Stage`, and stage transitions as pure functions. A developer may move a task between any two stages. `archived` is reachable from any stage and reversible. Which moves an agent's activity may cause is T2.4's concern.
  - Position inside a column is an ordered value that survives inserting between two cards.
  - Tests: every transition rule; ordering after insert, move and archive.

- [x] **T1.2 `feat(core): store tasks in SQLite`** (needs T1.1)
  - `TaskRepository` trait plus SQLite implementation, same pattern as `ProjectRepository`. Operations: create, list by project (archived excluded unless asked), update title and objective, move (stage and position), archive, unarchive.
  - Deleting a project deletes its tasks in the same transaction.
  - Tests: through the trait, on a temporary file.

- [ ] **T1.3 `feat(desktop): expose tasks to the UI`** (needs T1.2)
  - Tauri commands that call the core and map errors, nothing else. `TaskStore` interface in `lib/backend/`, Tauri implementation, and a fake that behaves like the real one (naming, failures, ordering). Regenerate bindings.
  - Tests: the bindings test passes; the fake has its own tests for ordering and failures.

- [ ] **T1.4 `feat(desktop): add the board model`** (needs T1.3)
  - `lib/board/`: a `Board` model for the current project: columns, create, edit, move, archive, and the sort rule placeholder (creation order for now). No component logic.
  - Tests: Vitest with the fake store, including a failed write that leaves the board unchanged and reports the error.

- [ ] **T1.5 `feat(desktop): show the board`** (needs T1.4)
  - Selecting a project shows its board: four columns of shadcn cards, a "new task" input that takes one line (title) and an optional objective, a card menu to move and archive, an archive view.
  - Keep the existing session list reachable for now; it is retired in T2.5.
  - Done when: checked in the real app, a task survives a restart, and an empty project shows an empty state that invites the first task.

- [ ] **T1.6 `feat: create a task from a GitHub issue`** (needs T1.3 and the GitHub issue listing on `main`)
  - From the project's issue list, "Make a task" copies the issue's title, body (as objective), number and link into a new `To do` task (D12). Copy once: no sync, no write back to the issue.
  - Importing an issue that already has a task opens that task instead of creating a second one.
  - The card shows the issue number as a chip that opens the issue.
  - Tests: import, second import of the same issue, an issue with an empty body.

### Phase 2: run a task

- [ ] **T2.1 `feat(core): tie a run to its task`** (needs T1.2)
  - Add the task to `Place` and `RunningSession` so the UI can rebuild cards from `Supervisor::running()` after a reload (gap analysis F3).
  - Add the `conversations` table and repository. The core, not the UI, records the agent's conversation id when the session starts, so a reload between event and write loses nothing.
  - Tests: with the fake ACP agent: starting for a task records one `build` conversation; a reload sees the task on the running session.

- [ ] **T2.2 `feat(core): start a task`** (needs T2.1)
  - One use case, callable from a thin command: check the concurrency limit (D11), compose the first prompt from the task's title and objective, start the agent in the project folder, move the task to `In progress` (D5).
  - Prompt composition lives in a small `prompts` module with one template per conversation kind, so T3.4, T5.4 and T7.2 only add templates.
  - Starting a task that already has a `build` conversation resumes it instead.
  - Tests: limit reached returns a typed error and changes nothing; the prompt contains title and objective; resume path.

- [ ] **T2.3 `feat(desktop): start and open a task from the board`** (needs T2.2, T1.5)
  - Start button on a `To do` card. Clicking any card opens the task: a header (title, objective, stage), the list of its conversations, its branch and worktree once they exist (phase 4), and the existing `SessionView` as its technical view.
  - Opening a task whose agent is not running shows its history without starting a process when the adapter allows it (the core already reads history with `_session/read`); the composer resumes on first message.
  - The "new task" input gets a second action, "Create and start" (D3).
  - Done when: checked in the real app, including a window reload while an agent works.

- [ ] **T2.4 `feat: keep a task in progress across turns`** (needs T2.2)
  - The end of a turn, normal or not, moves nothing (D5). Nothing an agent does can produce `In review` or `Done` (D6): enforce it where stage moves are decided, not in components.
  - "Send to review" is a developer action on an `In progress` task. It is refused while the task's agent is working.
  - Reopen rule (D16): a prompt sent on an `In review` or `Done` task moves it to `In progress` before the agent starts.
  - Tests: turn completed, crashed and cancelled each leave the stage alone; send to review while working is refused; reopen from both stages.

- [ ] **T2.5 `refactor(desktop): retire the session-centric sidebar`** (needs T2.3)
  - The sidebar lists projects only. The board is the main view.
  - Conversations that exist in the agent's store but belong to no task appear in an "Unassigned conversations" list per project, loaded on demand, with one action: "Make a task", which creates an `In progress` task linked to that conversation.
  - Remove the code that only served the old sidebar (`sidebar.ts`, parts of `Workspace`), keeping what the task view reuses.
  - Done when: no UI path starts an agent without a task.

### Phase 3: the cockpit card

- [ ] **T3.1 `feat(core): read the agent's plan`** (needs T0.2 with a go)
  - Add the plan to the UI contract (`AgentEvent`) and translate it in `acp/updates.rs`, driven by the T0.2 fixtures. Set the environment variable from T0.2 in the Claude profile if the spike showed it is needed.
  - Ships together with T3.2, which reads it (contract rule).
  - Tests: fixture-driven translation; unknown entry statuses do not break the turn.

- [ ] **T3.2 `feat: derive each task's activity and keep its last progress`** (same pull request as T3.1, or stacked)
  - Live state is derived, never stored (D23). A pure function turns a running session's journal into the card's live view: state, activity line, steps done and total. Put it beside the existing status derivation (`lib/sessions/status.ts`) unless a core consumer needs it too.
  - Activity line, first match wins (D7, D8):
    1. the agent asks something → a fixed phrase per cause (question, permission);
    2. a plan step is in progress → that step's text;
    3. the agent works with no plan yet → a fixed "getting started" phrase;
    4. the turn ended → a fixed "your turn" phrase, or the error's short form.
  - Never derive the line from tool names, paths or commands.
  - Progress (D9): steps done of steps total from the plan. The displayed ratio never decreases while the agent works, and stays below 95% until the developer sends the task to review. If the plan grows, the "k of n" text updates and the bar holds. No plan → no numbers.
  - Stored, by the core, on plan change only and throttled: `steps_done`, `steps_total`, `last_step`. Nothing else.
  - A task with no running agent shows its stage and "stopped at: <last_step>, k of n".
  - Tests: each priority rule; the bar never goes back when the plan grows; throttle; after a restart with no agent, the card shows the last progress and no live state.

- [ ] **T3.3 `feat(desktop): show the cockpit card`** (needs T3.2)
  - Card: title, "agent · account" (account arrives in phase 6; show the provider until then), activity line, "step k of n" and bar (or indeterminate bar and elapsed time), badge: working, your turn, error. No running agent: no badge.
  - Board sort (D7): your turn, then error, then working, then the rest; stable inside each group.
  - Tests: sort rule and badge rule in the `Board` model. Check in the real app with two agents running, and after a restart.

- [ ] **T3.4 `feat(core): ask agents for a plan in product words`** (needs T2.2, T0.2)
  - Add to the build template a short instruction: keep a step list, word each step as an outcome a product owner understands, in the developer's language, without file or class names; update it as work advances.
  - The wording language is one global setting. Do not detect the language of the task.
  - Use the wording that T0.2 found to work. If the adapter accepts an appended system prompt, prefer that over the first prompt and say so in the pull request.
  - Tests: the template contains the instruction and the configured language.

- [ ] **T3.5 `feat(desktop): show the step list in the task`** (needs T3.1)
  - In the task view, a checklist of the plan's steps with their state, above the conversation. This is the bridge between the card and the technical view.

- [ ] **T3.6 `feat(desktop): add the cockpit view`** (needs T3.3)
  - A view across all projects showing every task that is `In progress` or `In review`, as one list grouped by project and sorted by D7, with the count of running agents against the limit (D11). It is the home screen. A cross-project kanban can come later.
  - Tests: grouping and sorting in a model.

- [ ] **T3.7 `feat(desktop): notify the developer`** (needs T3.2)
  - Look for the maintained Tauri notification plugin first. Fire a system notification in the four cases of D20 (the quota case arrives with T6.5), only when the window is not focused, and at most once per cause per task until the developer opens it.
  - Tray icon shows the number of tasks that wait for the developer. Clicking a notification opens the task.
  - The decision "should this notify" is a pure function with tests. Check the notifications by hand on Windows and macOS.

- [ ] **T3.8 (only if T0.2 says no-go, or wording stays technical) Spike: `feat(core): let the agent report its status`**
  - Offer the agent a small tool, through MCP, to report "what I am doing" and "step k of n" in product words. Discuss with the developer before building; this replaces the plan as the source for T3.2.

### Phase 4: worktree and git

Starting point: the GitHub work under way, once on `main`. It detects that a project is on GitHub, lists its issues and pull requests, and from an issue creates a branch (`fix/#<number>-<title>`) and its worktree from the up-to-date base, or picks them up if they exist. It keeps the issue ↔ branch link in the database and can remove a worktree (git refuses when it has uncommitted changes). Read that code first; the work items below build on it and must not duplicate it.

- [ ] **T4.1 `refactor(core): attach branches and worktrees to tasks`** (needs T1.6)
  - The task owns `branch`, `worktree_path`, `base_branch`. Fold the existing issue ↔ branch link into the task: a task made from an issue reuses that issue's branch and worktree.
  - A task with no issue gets a branch from a conventional type and a slug of its title (`feat/move-the-menu`), unique within the repository. A task from an issue keeps the existing naming, with a type that is not always `fix`.
  - Tests: on a temporary repository: task with issue, task without, name collision, existing branch picked up.

- [ ] **T4.2 `feat(core): run tasks in their worktree`** (needs T4.1, T2.2)
  - Starting a task creates its worktree first (existing code) and launches the agent there. Resuming a task whose worktree is gone recreates it from the branch (D16).
  - Tests: start, resume with a missing worktree, resume with a missing branch returns a typed error.

- [ ] **T4.3 `feat: decide a worktree's fate from the task`** (needs T4.1)
  - Default: keep (D18). A task-level action removes the worktree after confirmation and keeps the branch, reusing the existing removal (git refuses a dirty worktree; show that refusal clearly).
  - Tests: remove clean, refusal on dirty is reported, branch survives.

- [ ] **T4.4 `feat(core): compute a task's diff`** (needs T4.1)
  - Changed files and patches between the task's branch (including uncommitted work in its worktree) and its base branch. Look for a crate or use `gix`/`git` output; do not write a diff algorithm.
  - Tests: added, modified, deleted, renamed and binary files on a temporary repository.

- [ ] **T4.5 `feat(desktop): show the diff in the task`** (needs T4.4)
  - A Review tab in the task: file list with change counts, a unified diff per file, large and binary files folded. Look for an existing Svelte or shadcn-compatible diff component before building one.
  - Done when: checked in the real app on a task with a few dozen changed files.

- [ ] **T4.6 `feat(core): open the pull request through the forge`** (needs T4.1)
  - A `Forge` trait in the core with one implementation, GitHub, on the crate the issue listing already uses (`octocrab`). The token comes from `gh auth token`; nothing else goes through `gh`. Leave room for GitLab (`glab` for the token) without building it.
  - Push the task's branch with git, then create the pull request through the forge (title from the task, body from the objective, a closing reference to the issue when the task has one). Store `pr_number`, `pr_url`.
  - Typed errors for: no token, not a known forge, no remote, push rejected, API refusal.
  - Never force-push. Never target a branch other than the task's base.
  - Tests: through the trait with a fake forge; error mapping; request construction.

- [ ] **T4.7 `feat: follow the pull request`** (needs T4.6)
  - A chip on the card links to the pull request and shows open, merged or closed, read through the `Forge` trait. While a task is `In review` with an open pull request, poll its state at a slow interval and on window focus. Merged → `Done` (D5).
  - Tests: the polling decision and the stage move are pure and tested; no timer in components.

### Phase 5: review

- [ ] **T5.1 `feat: run a project's review checks`** (needs T2.4, T4.1, T6.1)
  - A project setting holds an ordered list of check commands (for this repository: lint, tests). When a task enters review, and again on demand, Julka runs them in the task's worktree through the process runner and shows each result in the Review tab: passed or failed, with the end of its output.
  - Results are not stored in the first version; they are recomputed on demand.
  - A project with no check configured skips this silently.
  - Tests: order, a failing command does not stop the following ones, a missing command is a failure with a clear message, cancel when the task leaves review.

- [ ] **T5.2 `feat: accept a task or ask for changes`** (needs T4.5, T4.6, T5.1)
  - Two actions on an `In review` task (D15). Accept: push and open the pull request; in a repository without a remote, move to `Done` directly. Ask for changes: a message box that sends the text to the build conversation, which reopens the task (D16).
  - Accept is disabled while a check fails, with an explicit override. Accept never needs an AI review.

- [ ] **T5.3 `feat(core): keep several conversations per task`** (needs T2.1)
  - A task's view lists its conversations by kind. Only one conversation of a task runs at a time (out of scope: several at once).
  - Tests: starting a second conversation while one runs returns a typed error.

- [ ] **T5.4 `feat: review a task with an agent, on request`** (needs T5.3, T4.4)
  - A "Review with AI" button on an `In review` task starts a `review` conversation in the same worktree with a fresh context and a review template (diff against base, the task's objective, report findings, change nothing). Provider, account and model come from settings and may differ from the build agent.
  - The findings show in the Review tab. One action sends selected findings to the build conversation as a change request.
  - The task stays `In review` while the reviewer runs.
  - Tests: template content; the stage does not move when a review turn ends.

### Phase 6: settings, accounts and providers

- [ ] **T6.1 `feat(core): resolve settings on three levels`** (needs T0.3)
  - `settings` table and a pure resolver: task overrides project overrides global overrides built-in default (D18). Keys: provider, account, model, permission mode, worktree fate, review checks (project only), concurrency limit (global only), plan gate, wording language (global only).
  - Tests: every precedence case; unknown keys are ignored, not fatal.

- [ ] **T6.2 `feat(desktop): edit settings`** (needs T6.1)
  - A settings screen (global), a project settings panel, and per-task overrides in the task view. Each field shows where its value comes from.

- [ ] **T6.3 `feat(core): launch with the resolved permission mode and model`** (needs T6.1, T2.2)
  - Map Julka's permission modes (ask every time, accept edits, plan only) to each provider's own mode ids inside `providers/<agent>/`.
  - Built-in default: ask every time, which is today's behaviour. The developers have not settled D18's default; do not change it here.
  - Tests: per provider, each mode maps to the expected setup.

- [ ] **T6.4 `feat(core): name the provider at launch`** (needs T2.2)
  - Replace the hard-coded Claude profile at the command boundary with a provider id resolved to an `AgentProfile` and `Dialect` from a registry. Record the provider on each conversation. No behaviour change with one provider.
  - Tests: unknown provider returns a typed error.

- [ ] **T6.5 `feat: manage accounts`** (needs T6.4, T6.1)
  - `accounts` table and repository. An account is a provider, a name and an isolated config folder that Julka creates. Julka stores no secret: login happens in the provider's own flow inside that folder. The account screen explains, per provider, how to log in, and shows whether the account works (a cheap check such as starting and closing a session).
  - Launch passes the account's folder to the provider (for Claude: the existing `account_home`, which nothing fills today).
  - Store quota windows per account from the quota events the UI discards today; show them in an account bar and as a hint on the card; fire the fourth notification of D20 at the near-limit status.
  - Tests: launch environment per account; quota stored and reloaded; near-limit triggers once.

- [ ] **T6.6 `feat(core): choose an account for a task`** (needs T6.5)
  - At first start, resolve the account from settings; with no explicit choice, take the account of the resolved provider with the most quota left, and skip exhausted ones. Record it on the conversation.
  - Tests: choice with unknown quota, with one exhausted account, with all exhausted (typed error).

- [ ] **T6.7 Spike then `feat: continue a task under another account`** (needs T6.6)
  - Question (D19): can a conversation started under one Claude account resume under another? Each account has its own config folder, and the agent keeps its conversations there. Find out, on a real run, what it takes (for example making the conversation visible to the second account) and whether the agent accepts it. Capture what the agent does.
  - On success: when the task's account is exhausted, offer the switch to the account of the same provider with the most quota left, and record the new account on the conversation. Automatic switching is a setting, off by default.
  - On failure: keep one account per conversation, and offer to start a new conversation of the same task under another account with a short hand-over of the objective and the last progress.
  - Never switch provider inside a conversation.
  - Tests: the decision to offer a switch is pure and tested.

- [ ] **T6.8 Spike then `feat(core): add the OpenCode provider`** (needs T6.4)
  - OpenCode is the second provider because it gives access to DeepSeek and other models through one agent (D19).
  - ACP is a standard and `acp/` is already provider-neutral, so the spike is small: how to launch it in ACP mode, how to isolate an account, how it lists models, and what it does outside the standard (plans, usage, permissions). Capture fixtures for those differences only.
  - Then add `providers/opencode/` (profile and dialect) holding only what differs. If this forces a change in `acp/` or `agent/`, generalise there first, without naming the provider.
  - Done when: a task runs end to end on OpenCode with a non-Claude model, and the card shows activity and progress or the documented fallback.

- [ ] **T6.9 Spike then `feat(core): add the Codex provider`** (needs T6.4) Same recipe as T6.8.

- [ ] **T6.10 Spike then `feat(core): add the Gemini provider`** (needs T6.4) Same recipe as T6.8.

### Phase 7: the full lane

- [ ] **T7.1 `feat: write a task's spec`** (needs T1.2)
  - A `spec` Markdown field on the task, with an editor and a preview in the task view. A task with a spec shows a marker on its card.

- [ ] **T7.2 `feat: write the spec with an agent`** (needs T7.1, T5.3)
  - "Write a spec" on a `To do` task starts a `spec` conversation with an interview template: the agent questions the developer about the need, then proposes the spec. The developer saves the proposal into the task's spec with one action and can edit it.
  - Decide in the work item, with a small spike, how the proposal travels from the agent to Julka (a file in a folder Julka names, or a marked block in the last message). Prefer the one that needs no parsing of free text.
  - The build template includes the spec when the task has one.

- [ ] **T7.3 `feat: split a spec into sub-tasks`** (needs T7.2)
  - "Split" asks the spec conversation for a list of sub-tasks (title, objective, which ones block which). Julka shows the proposed list; the developer edits, removes and confirms; Julka creates the sub-tasks in `To do` with `parent_id` and blockers.
  - The parent's card shows "n of m sub-tasks done".
  - Tests: creation is one transaction; a cycle in blockers is rejected.

- [ ] **T7.4 `feat: respect blockers`** (needs T7.3)
  - A blocked card shows what blocks it. Start is disabled until every blocker is `Done`, with an explicit override.

- [ ] **T7.5 `feat: gate a task on its plan`** (needs T6.3)
  - With the plan-gate option on (D17), the build conversation starts in plan-only mode. The task view shows the plan with Approve and Ask-for-changes. Approve switches the mode and lets the agent code. The card badge says "your turn" while the plan waits.
  - Default from settings: off; sub-tasks created by Split default to on.

### Phase 8: comfort (optional, any order)

- [ ] **T8.1** Drag and drop between and inside columns.
- [ ] **T8.2** Keyboard: new task, start, open, next task that waits for you.
- [ ] **T8.3** Search and filter tasks across projects.
- [ ] **T8.4** Cost and duration per task, from the turn outcomes the core already reports.
- [ ] **T8.5** A cross-project kanban for the cockpit.

## 7. Risks and open points

| Risk or open point | Where it bites | What to do |
|---|---|---|
| **Open:** the default permission mode (D18). One developer wants edits accepted without asking; the other is not convinced. | T6.3 | Keep ask-before-acting as the built-in default until both agree. It is a setting on three levels either way. |
| The adapter may not send usable `plan` updates | D9, phase 3 | T0.2 answers first. Fallback: T3.8. |
| Plan steps may stay technical despite the instruction | D8, D10 | T0.2 and T3.4 measure it. Fallback: T3.8, or a free summary if T0.2 finds one. Do not add a paid summariser without asking. |
| A conversation may not resume under another account | D19, T6.7 | The spike decides. The fallback is a new conversation with a hand-over. |
| Two people change storage at once | T0.3, the GitHub work under way | Agree on the order before starting T0.3. |
| Phase 4 duplicates work already done | T4.1 to T4.3 | Read the GitHub work first; those items only attach it to tasks. |
| How each provider isolates an account differs | T6.5, T6.8 to T6.10 | Keep "how to isolate" inside each provider's profile. |
| No forge token | T4.6 | Typed errors and a clear message; the rest of Julka works without a forge. |
| The UI is not built on Windows in CI | desktop work | Check each UI item by hand on Windows (D22). |
| Glossary names may change | section 3 | Rename when the glossary lands; no mass rename before. |
