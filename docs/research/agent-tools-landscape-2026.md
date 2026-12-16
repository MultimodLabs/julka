# Coding-agent supervision tools: landscape, December 2026

Research date: 2026-12-11. Question: how do current tools show "what the agent is doing" and "how far along it is"? Sources are primary (vendor docs, READMEs, changelogs, GitHub API) unless marked **[secondary]**.

## Summary

1. The market split into two camps: local "agent IDEs" built on git worktrees (Orca, Paseo, Paradev/Superset, Emdash, Conductor, Nimbalyst, Sculptor, Claude Squad), and vendor apps that mix local and cloud sessions (Claude Code desktop/web, ChatGPT app with Codex, Grok Build/Cursor, GitHub Copilot app, Antigravity).
2. The unit of work is almost always a session or workspace (worktree + branch + chat), not a ticket. Only Vibe Kanban, Nimbalyst, Conductor (experimental) and Orca (experimental, retired) put agents on a board.
3. Status is now a near-universal 4–6 state model: working, needs input, idle/ready, done, failed/blocked. Tools derive it from agent hooks or OSC terminal titles, not from screen parsing.
4. The best "what is it doing now" line is Claude Code's agent view: a one-line summary per session, refreshed at most every 15 s from recent output, rewritten by a Haiku-class model at turn end ([agent view](https://code.claude.com/docs/en/agent-view#row-summaries)).
5. Orca lets the agent itself publish a status comment and card status through a CLI ([worktree checkpoints](https://orca.dev/docs/cli/worktree-checkpoints)).
6. Progress is always "n / m" from the agent's own todo list (Sculptor shows "1 / 8" with the current step; Claude Code SDK documents the same pattern). Nobody estimates a percentage without a list.
7. Attention routing is the main UX theme: "Needs you" groups, dock badges, a tray pet, OS notifications, mobile push.
8. Review/PR converged: line comments on the diff sent back to the agent, PR checks inline, auto-fix CI, merge when ready.
9. Churn is high: Crystal → Nimbalyst (Feb 2026), Terragon shut down (Jan 2026), Codex app merged into the ChatGPT app (Jul 2026), Cursor renamed Grok Build (Nov 2026), Conductor nearly shut down then came back (Nov 2026), Jules winds down 2026-12-31.
10. Gap for Julka: no tool shows a simple ticket card with a live one-line summary and a progress figure on a board. The pieces exist in separate tools.

## Comparison table

| Tool | Platforms | License | Unit of work | Status display | Live activity summary | Progress indicator | Review / PR | Parallel | State (Dec 2026) |
|---|---|---|---|---|---|---|---|---|---|
| [Orca](https://github.com/stablyai/orca) | macOS, Windows, Linux, iOS/Android companion | MIT | Worktree (card in sidebar) | Glyphs: spinner working, amber "?" waiting, emerald done, red blocked, gray idle | Agent-written worktree comment via CLI; feed with response previews | No (card status todo/in-progress/in-review/completed set by agent) | Diff annotations batch to agent, PR drafting, checks to agent | Many worktrees, orchestration | Active, v1.4.305 (2026-12-11) |
| [Paseo](https://github.com/getpaseo/paseo) | Desktop (Electron), web, iOS/Android, CLI | Apache-2.0 | Workspace (worktree) with agent sessions | Sidebar per project; SDK exposes agent status | Auto task-shaped workspace title | No | Changes view, PR text generation | Many, cross-provider orchestration | Active, v0.21.1 (2026-12-11) |
| [Conductor](https://www.conductor.build) | macOS only | Proprietary | Workspace (worktree + branch + PR) | Status groups backlog/in progress/in review/done (experimental); GitHub state in sidebar | Chat summaries, hover card | Merge-blocking todos | Diff viewer, PR page, checks tab, failing checks to agent | Many | Active, 0.104.0 (2026-12-04), "joining Meta" then "back" |
| [Nimbalyst](https://github.com/Nimbalyst/nimbalyst) (ex-Crystal) | macOS, Windows, Linux, iOS | MIT | Session (optional worktree) | Kanban phases backlog/planning/implementing/validating/complete | No | Phase only; tracker board | Inline diff approve/reject, AI commit | Many | Active, v0.85.2 (2026-12-07) |
| [Crystal](https://github.com/stravu/crystal) | macOS, Windows, Linux | MIT | Session in worktree | — | — | — | — | — | Deprecated, v0.3.5 (2026-02-26) |
| [Claude Squad](https://github.com/smtg-ai/claude-squad) | Terminal (needs tmux) | AGPL-3.0 | Instance (tmux + worktree) | Running/Loading spinner, Ready ●, Paused ⏸ | No (live terminal preview) | No | Diff tab, commit + push | Many | Slow, v1.0.20 (2026-08-20) |
| [Sculptor](https://github.com/imbue-ai/sculptor) | macOS (Apple Silicon), Linux | MIT | Workspace (worktree) with agent tabs | Tabs; PR button shows open/merged/closed, reviews, CI | No | Yes: "1 / 8" + current step from agent todo list | Changes panel, commit by agent, Create PR, CI Babysitter | Many workspaces, several agents per workspace | Active, v0.50.0 (2026-11-16) |
| [Terragon](https://github.com/terragon-labs/terragon-oss) | Web (cloud) | Apache-2.0 snapshot | Task (sandbox + branch + PR) | Real-time task status | Streamed agent progress | — | Auto commits and PRs | Many | Shut down (snapshot 2026-01-16) |
| [Claude Code desktop + web](https://code.claude.com/docs/en/desktop) | macOS, Windows, Linux beta, web, mobile | Proprietary | Session (local, worktree, cloud, SSH); Project threads | Agent view: Working, Needs input, Idle, Completed, Failed, Stopped; Projects overview groups | Yes: one-line Haiku summary per row, PR #N colored | Context %; task list via TaskCreate/TaskUpdate | Diff with line comments, `/code-review`, PR card with CI, Auto-fix, Merge when ready | Many sessions; Projects coordinate threads | Active |
| [ChatGPT app (Codex)](https://learn.chatgpt.com/docs/app.md) | macOS, Windows, Linux, web, mobile | App proprietary; Codex CLI open source | Chat/thread (Local, Worktree, Cloud) | Activity view: unread, running, waiting; pet: Running, Needs input, Ready, Blocked | No per-thread line found | Goal mode progress row above composer | Inline review, PR activity in app | Many chats, subagents | Active (Codex app merged in Jul 2026) |
| [Grok Build (ex-Cursor)](https://grok.com/product/build/changelog) | Desktop, web, iOS, CLI | Proprietary | Agent thread; Projects with task list | Working dots, "Input Needed" pill, "3 working" | No | Project task list with statuses, open-task count | Diffs view, PR per cloud run, stacked PRs | Many local + cloud | Active, Desktop 3.33 (2026-12-09) |
| [GitHub Copilot app + cloud agent](https://docs.github.com/en/copilot/concepts/copilot-surfaces/github-copilot-app) | macOS, Windows, Linux; github.com | Proprietary | Session (worktree + branch); issue → draft PR | Sessions grouped by repo; agents panel on any GitHub page | Session log; PR body updated with status | No | Full PR lifecycle in app, Agent Merge | Many | Active, tech preview v1.7.0 (2026-12-10) |
| [Google Jules](https://jules.google/docs/changelog) | Web | Proprietary | Task (cloud VM → PR) | Activity feed | Activity steps, critic | Plan steps | Diff, publish branch / PR | Plan-limited | Winding down 2026-12-31 |
| [Google Antigravity](https://antigravity.google/docs/changelog/) | macOS, Windows, Linux | Proprietary | Conversation (Agent Manager) | Sidebar grouped by status (Dec 2026) | Conversation summaries | Task checklist artifact, live status bar | Review row with line counts, artifact comments | Many, subagents, `/swarm` | Active, v2.39.0 (2026-12-08) |
| [Paradev (ex-Superset)](https://github.com/superset-sh/superset) | macOS, Linux (experimental), iOS/Android | MIT | Workspace (worktree) | Activity strip, working indicators, dock badge, "needs attention" | No | No | Diff viewer with line feedback, PR checks, merge | Many | Active, desktop-v2.0.16 (2026-12-08) |
| [Emdash](https://github.com/generalaction/emdash) | macOS, Windows, Linux | Apache-2.0 | Worktree task from issue | Hook-based status + notifications | No | No | Diffs, PRs, CI checks, merge | Many | Active, v1.2.19 (2026-12-10) |
| Vibe Kanban (studied before) | Desktop/web | Apache-2.0 | Workspace; cloud kanban issue | Backlog/To do/In progress/In review/Done, moved by workspace/PR events | No live state on cards | TodoWrite % in chat toolbar only | Diff review, PR | Many | Community maintained, v0.1.48 (2026-12-05) |

## Tools

### Orca

- **What:** Open-source "agent IDE" that runs your own CLI agents (Claude Code, Codex, OpenCode…) side by side, each in a worktree ([README](https://github.com/stablyai/orca/blob/main/README.md)).
- **Platforms / license:** macOS, Windows, Linux desktop; iOS and Android companion. MIT ([GitHub API](https://github.com/stablyai/orca)).
- **Unit of work:** Git worktree, shown as a card in the sidebar with linked PRs, issues and reviews stacked on it ([worktrees](https://orca.dev/docs/model/worktrees)).
- **Status:** Shared glyphs on agent tabs and worktree rows: spinner = working, amber "?" = waiting on you, emerald = done, red = blocked/failed, gray = idle. State comes from "the terminal's OSC title sequence and agent hooks" ([agents & sessions](https://orca.dev/docs/model/agents-sessions)). Sidebar shows "Needs You" counts. An experimental kanban dashboard (Needs You / Working / Done / Idle) is "no longer offered to new users" (same page). Unread worktrees are bold, not badged ([worktrees](https://orca.dev/docs/model/worktrees)).
- **Live summary:** Each worktree has a free-text comment, "a status snapshot of what the worktree is doing right now". Agents write it with `orca worktree set --worktree active --comment "…" --workspace-status in-progress`; card statuses are `todo`, `in-progress`, `in-review`, `completed` ([worktree checkpoints](https://orca.dev/docs/cli/worktree-checkpoints)). The Agents feed shows turn completions, blocking states and response previews, grouped by status ([agents feed](https://orca.dev/docs/activity)).
- **Progress:** No numeric progress found.
- **Review / PR:** Line notes on the diff sent to the agent as one batch, commit and PR drafting, failing checks and review comments sent back to the agent ([README](https://github.com/stablyai/orca/blob/main/README.md), [annotate diff](https://orca.dev/docs/review/annotate-ai-diff)).
- **Parallel:** Many worktrees; a coordinator agent can start workers ([orchestration](https://orca.dev/docs/cli/orchestration)).
- **Borrow:** agent-written status comment; "Needs you" count; usage and rate-limit tracking across agent accounts with account switching ([usage tracking](https://orca.dev/docs/agents/usage-tracking)); mobile push when an agent needs input.
- **Activity:** Very active, v1.4.305 on 2026-12-11 ([releases](https://github.com/stablyai/orca/releases)).

### Paseo

- **What:** Open-source "agentic development environment": a local daemon manages agents; desktop, mobile, web and CLI clients connect to it ([README](https://github.com/getpaseo/paseo/blob/main/README.md)).
- **Platforms / license:** Electron desktop, native iOS/Android, web, CLI. Apache-2.0 for Paseo's own code ([LICENSE](https://github.com/getpaseo/paseo/blob/main/LICENSE)).
- **Unit of work:** Workspace inside a project; each agent session opens as a tab in its workspace ([workspaces](https://paseo.sh/docs/workspaces.md)).
- **Status:** Docs do not name UI states. The SDK exposes `agent.status` and turn events `turn_completed`, `turn_failed`, `turn_canceled`; it warns not to infer completion from a transition to `"idle"` ([SDK events](https://paseo.sh/docs/sdk/events.md)).
- **Live summary:** A cheap model generates "a short, task-shaped label" as workspace title, plus branch names, commit messages and PR text ([metadata generation](https://paseo.sh/docs/metadata-generation.md)). No live activity line found.
- **Progress:** None documented. "Select either workspace in the sidebar to read progress" ([parallel development](https://paseo.sh/docs/parallel-development.md)).
- **Review / PR:** Changes view per workspace; PR via terminal or agent ([parallel development](https://paseo.sh/docs/parallel-development.md)).
- **Borrow:** daemon + thin clients (agents survive UI close: relevant to Julka's open question); auto task titles by a cheap model; plugins that render on every client.
- **Activity:** Very active, v0.21.1 on 2026-12-11 ([releases](https://github.com/getpaseo/paseo/releases)).

### Conductor

- **What:** Mac app for "parallel coding agents on your Mac" (Claude Code, Codex, Cursor) ([home](https://www.conductor.build/)).
- **Platforms / license:** macOS only; closed source ([home](https://www.conductor.build/)).
- **Unit of work:** Workspace = "the unit of delegation"; branch and PR = "the unit of integration" ([workflow](https://www.conductor.build/docs/workflow)).
- **Status:** 0.35.0 added grouping by status: "backlog, in progress, in review, and done", labeled by PR title when available ([0.35.0](https://www.conductor.build/changelog/0.35.0-workspace-status)). The 0.44.0 sidebar shows GitHub state ("merged, failing CI, conflicts, etc.") and "when an agent needs permission"; a hover card shows details and next actions ([0.44.0](https://www.conductor.build/changelog/0.44.0-new-sidebar-rebuilt-composer-codex-checkpoints)). A "workspace status matrix" (running, attention, error, PR-check, merged) is reported under Experimental **[secondary: search summary]**.
- **Live summary:** Chat/conversation summaries and "Insta-Summarize" (changelog titles 0.22.6, 0.34.2, 0.39.0 in the [changelog](https://www.conductor.build/changelog)); body text not available.
- **Progress:** Todos are merge-blocking items; users add them, agents may use them; workspaces stay blocked until they are checked ([todos](https://www.conductor.build/docs/core/todos)).
- **Review / PR:** Diff viewer with inline comments sent back to the agent, agent review, PR with drafted description, checks tab, failing checks forwarded ([workflow](https://www.conductor.build/docs/workflow)).
- **Borrow:** merge-blocking todos; status label = PR title; GitHub state on the list row; "see where your usage goes" (0.98.0).
- **Activity:** 0.93.0 "Conductor is joining Meta" (2026-11-04) planned a wind-down; 0.94.2 "Conductor is back" (2026-11-13) says it "isn't shutting down" ([0.93.0](https://www.conductor.build/changelog/0.93.0-conductor-is-joining-meta), [0.94.2](https://www.conductor.build/changelog/0.94.2-conductor-is-back)). Latest 0.104.0 on 2026-12-04 ([changelog](https://www.conductor.build/changelog)).

### Crystal → Nimbalyst

- **Crystal:** "(Crystal is now Nimbalyst)"; last release v0.3.5 on 2026-02-26 ([repo](https://github.com/stravu/crystal)). Nimbalyst calls itself "the direct successor" ([nimbalyst.com/crystal](https://nimbalyst.com/crystal)).
- **Nimbalyst — what:** Visual workspace for Claude Code, Codex and OpenCode, with markdown, mockup and diagram editing ([repo](https://github.com/Nimbalyst/nimbalyst)).
- **Platforms / license:** macOS, Windows, Linux, iOS/Android companion; MIT; free for individuals ([home](https://nimbalyst.com/), [repo](https://github.com/Nimbalyst/nimbalyst)).
- **Unit of work:** Session ("Each session lives in its own git worktree", [crystal page](https://nimbalyst.com/crystal)); sessions can be grouped into workstreams ([THE_HARNESS.md](https://github.com/Nimbalyst/nimbalyst/blob/main/docs/THE_HARNESS.md)).
- **Status:** Session kanban with phases backlog, planning, implementing, validating, complete; "Drag between phases"; each card shows "the files that session touched" ([kanban page](https://www.nimbalyst.com/kanban-for-claude-code/)). Agents set phases through session metadata, but "only the user promotes a session to `complete`; agents never set this" ([THE_HARNESS.md](https://github.com/Nimbalyst/nimbalyst/blob/main/docs/THE_HARNESS.md)). The board shows "every active, waiting, and completed session" ([home](https://nimbalyst.com/)).
- **Live summary / progress:** None found beyond phase.
- **Review / PR:** Inline AI diffs approve/reject, AI git commit; PRs not mentioned ([home](https://nimbalyst.com/)).
- **Borrow:** agent may move a card forward but never to Done; files-touched list on the card; separate task tracker that agents read and update.
- **Activity:** Active, v0.85.2 on 2026-12-07 ([releases](https://github.com/Nimbalyst/nimbalyst/releases)).

### Claude Squad

- **What:** Terminal app (TUI) that manages Claude Code, Codex, Gemini, Aider… in separate workspaces; needs tmux and gh ([README](https://github.com/smtg-ai/claude-squad/blob/main/README.md)).
- **License:** AGPL-3.0 ([repo](https://github.com/smtg-ai/claude-squad)).
- **Unit of work:** Instance = tmux session + git worktree.
- **Status:** Four states in code: `Running` (spinner), `Loading`, `Ready` ("waiting for user input", ●), `Paused` (worktree removed, branch kept, ⏸) ([session/instance.go](https://github.com/smtg-ai/claude-squad/blob/main/session/instance.go), [ui/list.go](https://github.com/smtg-ai/claude-squad/blob/main/ui/list.go)).
- **Summary / progress:** None; a preview tab shows the live terminal.
- **Review / PR:** Diff tab; `s` commits and pushes; `c` checks out and pauses ([README](https://github.com/smtg-ai/claude-squad/blob/main/README.md)).
- **Borrow:** "Paused" state that frees the worktree but keeps the branch.
- **Activity:** Slowing; last release v1.0.20 on 2026-08-20, last push 2026-11-13 ([releases](https://github.com/smtg-ai/claude-squad/releases)).

### Sculptor (Imbue)

- **What:** Desktop app for parallel coding agents, "experimental research preview" ([README](https://github.com/imbue-ai/sculptor/blob/main/README.md)).
- **Platforms / license:** Mac Apple Silicon, Linux x64/ARM64; MIT ([README](https://github.com/imbue-ai/sculptor/blob/main/README.md), [repo](https://github.com/imbue-ai/sculptor)).
- **Unit of work:** Workspace (worktree by default, clone or in-place as options); several agent tabs per workspace share one working copy ([workspaces](https://github.com/imbue-ai/sculptor/blob/main/docs/help/workspaces.md), [agents](https://github.com/imbue-ai/sculptor/blob/main/docs/help/agents.md)).
- **Progress:** The clearest progress indicator found: the agent's todo list shows in a status indicator above the chat input, "for example, **1 / 8** with the current step"; hover expands steps marked pending / in progress / done ([chat](https://github.com/imbue-ai/sculptor/blob/main/docs/help/chat.md)).
- **Status:** PR button shows open/merged/closed, approvals, unresolved comments and CI, refreshed automatically ([pull requests](https://github.com/imbue-ai/sculptor/blob/main/docs/help/pull_requests.md)).
- **Review / PR:** Changes tab with count, agent writes the commit message, Create PR via `gh` ([changes](https://github.com/imbue-ai/sculptor/blob/main/docs/help/changes.md)). CI Babysitter polls PRs every ~30 s and asks an agent to fix red CI or conflicts, up to a retry cap, and "never merges or closes a PR itself" ([ci_babysitter](https://github.com/imbue-ai/sculptor/blob/main/docs/help/ci_babysitter.md)).
- **Borrow:** "n / m + current step" progress; CI babysitter with retry cap.
- **Activity:** Active, sculptor-v0.50.0 on 2026-11-16 ([releases](https://github.com/imbue-ai/sculptor/releases)).

### Terragon

- **What:** Cloud orchestrator for Claude Code, Codex, Amp, Gemini in sandboxes. "Task status and agent progress stream to your browser in real-time" ([README](https://github.com/terragon-labs/terragon-oss/blob/main/README.md)).
- **Unit of work:** Task with its own branch; auto-checkpointed commits and AI PRs.
- **Activity:** Shut down; the repo is an Apache-2.0 snapshot "at the time of shutdown" (notice 2026-01-16) ([README](https://github.com/terragon-labs/terragon-oss/blob/main/README.md)).

### Claude Code desktop app, claude.ai/code and agent view

- **What:** Anthropic's own surfaces: the Code tab of the Claude desktop app, cloud sessions at claude.ai/code and mobile, and `claude agents` (agent view) in the terminal ([desktop](https://code.claude.com/docs/en/desktop), [cloud](https://code.claude.com/docs/en/claude-code-on-the-web), [agent view](https://code.claude.com/docs/en/agent-view)).
- **Platforms:** macOS, Windows, Linux beta (apt/.deb), web, mobile ([desktop](https://code.claude.com/docs/en/desktop)). Proprietary.
- **Unit of work:** Session (Local, Cloud, SSH, WSL); Worktree toggle "off" by default ([desktop](https://code.claude.com/docs/en/desktop)). Projects (public beta): one coordinator conversation starts parallel "threads", each a cloud session with its own branch and PR ([projects](https://code.claude.com/docs/en/claude-projects)).
- **Status:** Agent view states Working (animated), Needs input (yellow), Idle (dimmed), Completed (green), Failed (red), Stopped (grey); grouped Pinned / Ready for review / Needs input / Working / Completed ([agent view](https://code.claude.com/docs/en/agent-view)). Projects Overview groups threads as Ready for review, Waiting on you, Working, Landing, Idle, Resolved; a dot on the panel button when a thread waits ([projects](https://code.claude.com/docs/en/claude-projects)). The VS Code sessions list filters by Needs input / Working / Completed and an "Active" toggle ([VS Code guide](https://code.claude.com/docs/en/vs-code-guide#filter-the-sessions-list)).
- **Live summary:** Each agent-view row has a one-line summary by a Haiku-class model. "While a session is actively working, the row text updates at most once every 15 seconds from the session's own recent output without sending a model request, and the model writes a fresh summary when each turn ends"; during long turns it is rewritten every few minutes. A blocked row shows the question it asks, e.g. `Needs input · double jump or wall climb?` ([row summaries](https://code.claude.com/docs/en/agent-view#row-summaries)). A `#N` PR label is colored by PR state (yellow waiting, green passing, purple merged, grey draft/closed) ([agent view](https://code.claude.com/docs/en/agent-view)).
- **Progress:** No bar. The agent's task list comes from `TaskCreate` / `TaskUpdate` tool calls with `status` and an `activeForm` label; the Agent SDK docs show a "Progress: n/m completed" tracker built from them ([todo tracking](https://code.claude.com/docs/en/agent-sdk/todo-tracking#display-progress-in-real-time)). Desktop shows context usage as a percentage and a Background tasks pane ([desktop](https://code.claude.com/docs/en/desktop)).
- **Review / PR:** Diff with per-line comments, `/code-review` card, PR in the Changes card with CI status, Auto-fix (CI failures and review comments), "Merge when ready" (GitHub auto-merge), auto-archive when the PR merges ([desktop](https://code.claude.com/docs/en/desktop), [cloud](https://code.claude.com/docs/en/claude-code-on-the-web)). OS notification when a session finishes and you are not viewing it ([desktop](https://code.claude.com/docs/en/desktop)).
- **Borrow:** the whole summary design (cheap local refresh + model summary at turn end); "Ready for review" vs "Waiting on you" vs "Landing" groups; PR number colored by state; auto-archive on merge; "Resolved" after a week of inactivity.
- **Activity:** Active.

### OpenAI Codex (now inside the ChatGPT desktop app) and Codex Cloud

- **What:** The standalone Codex app merged into a unified ChatGPT desktop app on 2026-07-09; Codex is a mode next to Chat and Work **[secondary: [Neowin](https://www.neowin.net/amp/openai-launches-chatgpt-work-and-unveils-unified-desktop-app-with-codex-built-in/)]**. Docs now live at learn.chatgpt.com ([desktop app](https://learn.chatgpt.com/docs/app.md)).
- **Platforms:** macOS, Windows, Linux ([desktop app](https://learn.chatgpt.com/docs/app.md), [Linux](https://learn.chatgpt.com/docs/linux/linux-app.md)), web, mobile.
- **Unit of work:** Chat/thread run Local, in a Worktree, or in Cloud ([worktrees](https://learn.chatgpt.com/docs/environments/git-worktrees.md), [Codex Cloud](https://learn.chatgpt.com/docs/cloud.md)).
- **Status:** Activity view (bell in sidebar) lists chats "unread, running, or waiting for your response" ([notifications](https://learn.chatgpt.com/docs/notifications.md)). A desktop "pet" shows Running / Needs input / Ready / Blocked and prioritizes "needs input, followed by blocked, ready, and running" ([pets](https://learn.chatgpt.com/docs/pets.md)). Subagents show Active / Done lists ([Codex manual](https://learn.chatgpt.com/docs/codex-manual.md)).
- **Progress:** Goal mode (`/goal`) shows a "goal progress row" above the composer with pause, resume, edit, clear; users ask for a "status recap" in a side chat ([long-running work](https://learn.chatgpt.com/docs/long-running-work.md)). No per-thread summary line found.
- **Review / PR:** Inline review modes, PR activity and push choices in the app (April 2026) ([Codex manual](https://learn.chatgpt.com/docs/codex-manual.md)); Cloud tasks: inspect changes, then commit or open a PR ([Codex Cloud](https://learn.chatgpt.com/docs/cloud.md)).
- **Borrow:** a tray/overlay indicator with a fixed priority order (needs input > blocked > ready > running); "status recap" on demand without interrupting the agent.
- **Activity:** Active.

### Cursor → Grok Build (Agents Window, cloud agents)

- **What:** Cursor 3.0 (2026-04-02) added the Agents Window to run agents "across repos and environments" (local, worktree, cloud, SSH) ([3.0 changelog](https://cursor.com/changelog/3-0)). After SpaceX acquired Cursor, it became "Grok Build" on 2026-11-30 **[secondary: [The New Stack](https://thenewstack.io/spacex-cursor-grok-build/), [TestingCatalog](https://testingcatalog.com/cursor-becomes-grok-build-with-a-rewritten-agents-window)]**; cursor.com now shows a "Cursor is now Grok Build" banner ([cursor.com](https://cursor.com/grok-4-5)) and docs redirect to docs.grok.com ([agents window](https://docs.grok.com/build/agents-window/agent/agents-window)).
- **Platforms / license:** Desktop, web, iOS, CLI; proprietary.
- **Unit of work:** Agent thread; Projects with a coordinator. "New Projects always start on a tracked task list" (Desktop 3.31, 2026-11-20) ([changelog](https://grok.com/product/build/changelog)).
- **Status:** iOS "Working" pill with "working dots", "Input Needed" when an agent needs you, Live Activity "3 working", Tasks pill with open-task count (iOS 1.19.0, 2026-11-17) ([changelog](https://grok.com/product/build/changelog)).
- **Progress:** Project task list with statuses; todo cards in chat persist after completion ([3.0 changelog](https://cursor.com/changelog/3-0)).
- **Review / PR:** Diffs view; "Cloud Agents open a pull request for every run"; Pull Requests tab per agent; stacked PRs; agent screen recordings as thumbnails ([changelog](https://grok.com/product/build/changelog)).
- **Borrow:** open-task count as a compact progress badge; demo video/screenshot from the agent attached to the result.
- **Activity:** Active, Desktop 3.33 on 2026-12-09 ([changelog](https://grok.com/product/build/changelog)).

### GitHub Copilot cloud agent and GitHub Copilot app

- **What:** (a) The cloud agent ("coding agent") works from an issue or prompt and opens a PR; (b) the GitHub Copilot app is "a desktop application purpose-built for agent-driven development" ([about](https://docs.github.com/en/copilot/concepts/agents/coding-agent/about-coding-agent), [app](https://docs.github.com/en/copilot/concepts/copilot-surfaces/github-copilot-app)).
- **Platforms / license:** App on macOS, Linux, Windows (+WSL 2); technical preview; no license in the [github/app](https://github.com/github/app) repo.
- **Unit of work:** Issue → draft PR linked to the issue, one branch per task ([work on an issue](https://docs.github.com/en/copilot/using-github-copilot/coding-agent/using-copilot-to-work-on-an-issue)). In the app: session with its own worktree and branch, grouped by repository in the sidebar ([agent sessions](https://docs.github.com/en/copilot/how-tos/github-copilot-app/agent-sessions)).
- **Status:** Agents panel on any GitHub page; sessions in GitHub Mobile, CLI and app sidebar ([track sessions](https://docs.github.com/en/copilot/how-tos/use-copilot-agents/coding-agent/track-copilot-sessions)). An 👀 reaction on the issue acknowledges the task **[secondary: [Microsoft Learn](https://learn.microsoft.com/en-us/training/modules/github-copilot-code-agent/3-assign-track-troubleshoot-copilot-code-agent-tasks)]**.
- **Live summary / progress:** Copilot updates the PR body with regular status updates and pushes commits; session logs show reasoning, tools, tests, token usage, length ([work on an issue](https://docs.github.com/en/copilot/using-github-copilot/coding-agent/using-copilot-to-work-on-an-issue), [track sessions](https://docs.github.com/en/copilot/how-tos/use-copilot-agents/coding-agent/track-copilot-sessions)). No numeric progress.
- **Review / PR:** Review requested from you when done; mention @copilot to iterate; Agent Merge works on selected blockers (failed workflows, conflicts) ([about](https://docs.github.com/en/copilot/concepts/agents/coding-agent/about-coding-agent)). App: create, review, check CI and merge in-app ([app](https://docs.github.com/en/copilot/concepts/copilot-surfaces/github-copilot-app)).
- **Borrow:** the PR description itself as the living status report; commits link back to the session log.
- **Activity:** Active, app v1.7.0 on 2026-12-10 ([releases](https://github.com/github/app/releases)).

### Google Jules

- **What:** Async cloud agent: clones repo to a VM, plans, shows a diff, opens a PR ([jules.google](https://jules.google/)).
- **Status / progress:** Activity feed of "the steps Jules took"; interactive plan; critic agent visible in the UI; Planning Critic for auto-approved plans (2026-01-26) ([changelog](https://jules.google/docs/changelog)).
- **Activity:** "Jules Turndown" (2026-10-29): read-only after 2026-11-11, wind-down on 2026-12-31 ([changelog](https://jules.google/docs/changelog)). Learnings reportedly fold into Antigravity **[secondary: [FourWeekMBA](https://fourweekmba.com/ai-google-shuts-jules-exit-guide-points-users-to-claude-code/)]**.

### Google Antigravity (Agent Manager) — 2026 traction

- **What:** Agent-first IDE with a Manager surface "to spawn, orchestrate, and observe multiple agents working asynchronously"; free preview on macOS, Windows, Linux ([launch post](https://developers.googleblog.com/en/build-with-google-antigravity-our-new-agentic-development-platform/), 2025-11-20).
- **Unit of work:** Conversation in a workspace; worktree forks ([changelog](https://antigravity.google/docs/changelog/)).
- **Status:** Sidebar "status-based conversation grouping by default" (v2.39.0, 2026-12-08); notifications skipped when you already view the conversation ([changelog](https://antigravity.google/docs/changelog/)).
- **Progress:** Artifacts (task lists, implementation plans, walkthroughs, screenshots, recordings) replace raw logs; users comment on them like a doc ([launch post](https://developers.googleblog.com/en/build-with-google-antigravity-our-new-agentic-development-platform/), [artifacts](https://antigravity.google/docs/artifacts)). Task checklist with skipped steps, "live status bar showing agent progress" (v2.36.0) ([changelog](https://antigravity.google/docs/changelog/)).
- **Review:** Review row with total added/deleted lines (v2.29.0) ([changelog](https://antigravity.google/docs/changelog/)).
- **Borrow:** a "walkthrough" artifact at the end of a task: a short human summary of what changed, with screenshots.
- **Activity:** Active, v2.39.0 on 2026-12-08.

### Paradev (formerly Superset) — 2026 traction

- **What:** Workspace for parallel coding agents; "Paradev was previously named Superset" ([README](https://github.com/superset-sh/superset/blob/main/README.md)).
- **Platforms / license:** macOS, Linux (experimental), iOS/Android; Windows "not yet available"; MIT ([README](https://github.com/superset-sh/superset/blob/main/README.md)).
- **Status:** "working indicators, a chime when an agent finishes, and a dock badge when one needs your attention" ([README](https://github.com/superset-sh/superset/blob/main/README.md)). Status comes from lifecycle hooks Paradev installs into each agent's config; an activity strip per workspace; a "Clear Status" escape hatch for stuck states ([agent status](https://docs.paradev.com/agent-status)).
- **Summary / progress:** None documented.
- **Review / PR:** Diff viewer, select lines to send feedback, PR checks, merge in-app ([README](https://github.com/superset-sh/superset/blob/main/README.md)).
- **Borrow:** "Clear Status" for when hook-derived state gets stuck.
- **Activity:** Active, desktop-v2.0.16 on 2026-12-08 ([releases](https://github.com/superset-sh/superset/releases)).

### Emdash — 2026 traction

- **What:** "Emdash Classic", open-source desktop app for agents in worktrees, locally or over SSH; tickets from Linear, GitHub, Jira, GitLab, Asana start tasks ([README](https://github.com/generalaction/emdash/blob/main/README.md)).
- **Platforms / license:** macOS, Windows, Linux; Apache-2.0.
- **Status:** Provider hooks "track status, enable notifications, and support resuming sessions" ([README](https://github.com/generalaction/emdash/blob/main/README.md)).
- **Review / PR:** Diffs, PRs, CI checks, merge.
- **Activity:** Active, v1.2.19 on 2026-12-10 ([releases](https://github.com/generalaction/emdash/releases)).

### Vibe Kanban (reference row only)

Studied earlier in `BloopAI/vibe-kanban at 09576b3`. Board statuses move on workspace creation, PR open and PR merge; cards show no live agent state; progress % exists only from TodoWrite in the chat toolbar. Latest release v0.1.48 on 2026-12-05 ([repo](https://github.com/BloopAI/vibe-kanban)).

## Synthesis

### Recurring patterns

- **Session/workspace, not ticket.** Almost every tool treats "worktree + branch + chat" as the object. Tickets enter as an input (Conductor "create workspace from issue", Emdash ticket sources, Copilot issue assignment) and disappear.
- **A shared state vocabulary.** Working / Needs input / Idle-Ready / Done / Failed-Blocked, plus PR-derived states (In review, Landing, Merged). Orca, Claude Code, ChatGPT pets, Claude Squad and Grok Build all land on 4–6 states.
- **Hooks over parsing.** Orca (OSC titles + hooks), Paradev (installed lifecycle hooks), Emdash (provider hooks) and Claude Code (native) avoid screen-scraping.
- **Attention first.** "Needs you" counts (Orca), "Waiting on you" group (Claude Projects), priority order in the pet (ChatGPT), dock badges (Orca, Paradev), "Input Needed" pill (Grok Build), OS and mobile notifications everywhere.
- **Progress = the agent's own checklist.** Sculptor "1 / 8 + current step", Claude Code TaskCreate/TaskUpdate, Grok Build project task list, Antigravity task checklist, Conductor todos, Vibe Kanban TodoWrite %.
- **Review loop converged.** Line comments on the diff sent to the agent as one batch; PR checks inline; auto-fix CI; merge when ready (Claude Code, Conductor, Orca, Paradev, Sculptor, Copilot).
- **Phase boards are manual or PR-driven.** Vibe Kanban (PR events), Conductor (experimental status groups), Nimbalyst (drag + agent-set phases), Orca's retired dashboard.

### Gaps nobody fills well

- **No board card combines live state, a one-line "doing now" and progress.** Claude Code agent view has the best summary but is a list in a terminal. Boards (Vibe Kanban, Nimbalyst) show phase only. Orca's comment depends on the agent remembering to call a CLI.
- **No progress without a todo list.** When the agent writes no checklist, every tool shows nothing. Nobody falls back to phase-based or heuristic progress.
- **Progress jumps backwards.** When the agent adds steps, "n / m" drops; no tool documents smoothing or a monotonic display.
- **Multi-account quota is weak.** Orca tracks usage and switches accounts; Conductor shows usage; nobody routes a task to another account when one is near its limit.
- **Non-technical framing is rare.** All tools still default to terminals, tool calls and diffs. Antigravity's artifacts and Copilot's PR-body updates are the only "report for humans" designs.
- **Done is ambiguous.** Only Nimbalyst states that the agent never marks work complete; Claude Projects auto-resolves after a week.

### Ideas for Julka

1. **Two-speed live summary** (Claude Code agent view): update the card line from the agent's latest event at most every 15 s without a model call; ask a small model (Haiku) for a fresh one-line summary at each turn end and every few minutes in long turns. When blocked, show the question itself ([row summaries](https://code.claude.com/docs/en/agent-view#row-summaries)).
2. **Progress from the agent's task list** (Sculptor, Claude Code SDK): read `TaskCreate`/`TaskUpdate` events, show "3 / 8" plus the `activeForm` of the in-progress task; derive % from it ([Sculptor chat](https://github.com/imbue-ai/sculptor/blob/main/docs/help/chat.md), [todo tracking](https://code.claude.com/docs/en/agent-sdk/todo-tracking)). Keep the bar monotonic and fall back to a phase-based estimate when there is no list (gap above).
3. **Agent-callable status tool** (Orca checkpoints): expose a Julka MCP tool or CLI `julka status --comment "…" --phase in-review` so the agent can state its phase and a human sentence at milestones ([worktree checkpoints](https://orca.dev/docs/cli/worktree-checkpoints)).
4. **Agents never mark Done** (Nimbalyst): the agent may move a ticket to "validating / in review"; only the user (or the PR merge) moves it to Done ([THE_HARNESS.md](https://github.com/Nimbalyst/nimbalyst/blob/main/docs/THE_HARNESS.md)).
5. **Hook-derived state with a reset** (Orca, Paradev): derive Working / Needs input / Idle / Done / Failed from Claude Code hooks or stream events, never from terminal text; add a "Clear status" action for stuck cards ([Orca](https://orca.dev/docs/model/agents-sessions), [Paradev](https://docs.paradev.com/agent-status)).
6. **Attention-ordered board** (Claude Projects, ChatGPT pets): sort or group cards Waiting on you > Failed > Ready for review > Working > Idle; show a count badge in the tray/dock ([projects](https://code.claude.com/docs/en/claude-projects), [pets](https://learn.chatgpt.com/docs/pets.md)).
7. **PR chip on the card** (Claude Code agent view, Conductor): `#123` colored yellow waiting / green passing / purple merged / grey draft; red when CI fails ([agent view](https://code.claude.com/docs/en/agent-view), [Conductor 0.44.0](https://www.conductor.build/changelog/0.44.0-new-sidebar-rebuilt-composer-codex-checkpoints)).
8. **Per-account usage on the board** (Orca, Conductor): show remaining quota and reset time per account; feed the "quota almost exhausted" alert ([Orca usage](https://orca.dev/docs/agents/usage-tracking)).
9. **End-of-task walkthrough** (Antigravity, Copilot): when a task finishes, write a short human report (what changed, how it was checked) on the ticket, before the technical view ([Antigravity post](https://developers.googleblog.com/en/build-with-google-antigravity-our-new-agentic-development-platform/), [Copilot PR updates](https://docs.github.com/en/copilot/using-github-copilot/coding-agent/using-copilot-to-work-on-an-issue)).
10. **Daemon outlives the window** (Paseo, Grok Build): run agents in a core process separate from the UI so they keep running after the app closes; answers Julka's open question ([Paseo README](https://github.com/getpaseo/paseo/blob/main/README.md), [Grok Build 3.31](https://grok.com/product/build/changelog)).

## Sources

Primary:
- Orca: [README](https://github.com/stablyai/orca/blob/main/README.md), [releases](https://github.com/stablyai/orca/releases), [agents & sessions](https://orca.dev/docs/model/agents-sessions), [worktrees](https://orca.dev/docs/model/worktrees), [worktree checkpoints](https://orca.dev/docs/cli/worktree-checkpoints), [agents feed](https://orca.dev/docs/activity), [CLI](https://orca.dev/docs/cli/overview), [usage tracking](https://orca.dev/docs/agents/usage-tracking), [docs index](https://orca.dev/docs/llms.txt)
- Paseo: [README](https://github.com/getpaseo/paseo/blob/main/README.md), [LICENSE](https://github.com/getpaseo/paseo/blob/main/LICENSE), [releases](https://github.com/getpaseo/paseo/releases), [workspaces](https://paseo.sh/docs/workspaces.md), [SDK events](https://paseo.sh/docs/sdk/events.md), [parallel development](https://paseo.sh/docs/parallel-development.md), [metadata generation](https://paseo.sh/docs/metadata-generation.md)
- Conductor: [home](https://www.conductor.build/), [changelog](https://www.conductor.build/changelog), [0.35.0](https://www.conductor.build/changelog/0.35.0-workspace-status), [0.44.0](https://www.conductor.build/changelog/0.44.0-new-sidebar-rebuilt-composer-codex-checkpoints), [0.93.0](https://www.conductor.build/changelog/0.93.0-conductor-is-joining-meta), [0.94.2](https://www.conductor.build/changelog/0.94.2-conductor-is-back), [todos](https://www.conductor.build/docs/core/todos), [workflow](https://www.conductor.build/docs/workflow)
- Crystal / Nimbalyst: [Crystal repo](https://github.com/stravu/crystal), [nimbalyst.com/crystal](https://nimbalyst.com/crystal), [nimbalyst.com](https://nimbalyst.com/), [kanban page](https://www.nimbalyst.com/kanban-for-claude-code/), [repo](https://github.com/Nimbalyst/nimbalyst), [THE_HARNESS.md](https://github.com/Nimbalyst/nimbalyst/blob/main/docs/THE_HARNESS.md)
- Claude Squad: [README](https://github.com/smtg-ai/claude-squad/blob/main/README.md), [instance.go](https://github.com/smtg-ai/claude-squad/blob/main/session/instance.go), [list.go](https://github.com/smtg-ai/claude-squad/blob/main/ui/list.go), [releases](https://github.com/smtg-ai/claude-squad/releases)
- Sculptor: [README](https://github.com/imbue-ai/sculptor/blob/main/README.md), [workspaces](https://github.com/imbue-ai/sculptor/blob/main/docs/help/workspaces.md), [agents](https://github.com/imbue-ai/sculptor/blob/main/docs/help/agents.md), [chat](https://github.com/imbue-ai/sculptor/blob/main/docs/help/chat.md), [changes](https://github.com/imbue-ai/sculptor/blob/main/docs/help/changes.md), [pull requests](https://github.com/imbue-ai/sculptor/blob/main/docs/help/pull_requests.md), [CI babysitter](https://github.com/imbue-ai/sculptor/blob/main/docs/help/ci_babysitter.md), [releases](https://github.com/imbue-ai/sculptor/releases)
- Terragon: [README](https://github.com/terragon-labs/terragon-oss/blob/main/README.md)
- Claude Code: [desktop](https://code.claude.com/docs/en/desktop), [cloud sessions](https://code.claude.com/docs/en/claude-code-on-the-web), [agent view](https://code.claude.com/docs/en/agent-view), [projects](https://code.claude.com/docs/en/claude-projects), [todo tracking](https://code.claude.com/docs/en/agent-sdk/todo-tracking), [VS Code sessions filter](https://code.claude.com/docs/en/vs-code-guide#filter-the-sessions-list)
- OpenAI: [desktop app](https://learn.chatgpt.com/docs/app.md), [features](https://learn.chatgpt.com/docs/features.md), [notifications](https://learn.chatgpt.com/docs/notifications.md), [pets](https://learn.chatgpt.com/docs/pets.md), [long-running work](https://learn.chatgpt.com/docs/long-running-work.md), [Codex Cloud](https://learn.chatgpt.com/docs/cloud.md), [worktrees](https://learn.chatgpt.com/docs/environments/git-worktrees.md), [Linux app](https://learn.chatgpt.com/docs/linux/linux-app.md), [Codex manual](https://learn.chatgpt.com/docs/codex-manual.md)
- Cursor / Grok Build: [3.0 changelog](https://cursor.com/changelog/3-0), [cursor.com banner](https://cursor.com/grok-4-5), [Grok Build changelog](https://grok.com/product/build/changelog), [agents window](https://docs.grok.com/build/agents-window/agent/agents-window)
- GitHub: [about cloud agent](https://docs.github.com/en/copilot/concepts/agents/coding-agent/about-coding-agent), [work on an issue](https://docs.github.com/en/copilot/using-github-copilot/coding-agent/using-copilot-to-work-on-an-issue), [track sessions](https://docs.github.com/en/copilot/how-tos/use-copilot-agents/coding-agent/track-copilot-sessions), [Copilot app](https://docs.github.com/en/copilot/concepts/copilot-surfaces/github-copilot-app), [app sessions](https://docs.github.com/en/copilot/how-tos/github-copilot-app/agent-sessions), [github/app releases](https://github.com/github/app/releases)
- Google: [Jules](https://jules.google/), [Jules changelog](https://jules.google/docs/changelog), [Antigravity launch post](https://developers.googleblog.com/en/build-with-google-antigravity-our-new-agentic-development-platform/), [Antigravity changelog](https://antigravity.google/docs/changelog/), [Antigravity artifacts](https://antigravity.google/docs/artifacts)
- Paradev: [README](https://github.com/superset-sh/superset/blob/main/README.md), [agent status](https://docs.paradev.com/agent-status), [agent integration](https://docs.paradev.com/agent-integration), [releases](https://github.com/superset-sh/superset/releases)
- Emdash: [README](https://github.com/generalaction/emdash/blob/main/README.md), [releases](https://github.com/generalaction/emdash/releases)
- Vibe Kanban: [repo](https://github.com/BloopAI/vibe-kanban)
- Release dates, licenses and star counts: GitHub REST API (`repos/{owner}/{repo}` and `releases/latest`), queried 2026-12-11.

Secondary (marked in text):
- [Neowin: unified ChatGPT desktop app with Codex](https://www.neowin.net/amp/openai-launches-chatgpt-work-and-unveils-unified-desktop-app-with-codex-built-in/)
- [The New Stack: Cursor → Grok Build](https://thenewstack.io/spacex-cursor-grok-build/), [TestingCatalog](https://testingcatalog.com/cursor-becomes-grok-build-with-a-rewritten-agents-window)
- [Microsoft Learn: Copilot coding agent tasks](https://learn.microsoft.com/en-us/training/modules/github-copilot-code-agent/3-assign-track-troubleshoot-copilot-code-agent-tasks)
- [FourWeekMBA: Jules shutdown](https://fourweekmba.com/ai-google-shuts-jules-exit-guide-points-users-to-claude-code/)
- Conductor "workspace status matrix": search-result summary of conductor.build pages, not confirmed on a fetched page.
