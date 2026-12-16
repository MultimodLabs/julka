# Agent progress and live activity on a ticket card

Research for the card that shows (a) one plain-language line about what the agent is doing now and (b) a rough, honest, non-jumping progress estimate. Researched 2026-12-11.

## Summary

1. Julka talks to Claude through ACP (`claude-agent-acp`), so the usable signals are ACP `session/update` notifications, not raw stream-json. Today Julka drops `plan` and `session_info_update` (`crates/core/src/acp/updates.rs:52-67`).
2. The adapter turns Claude's `TodoWrite` and `TaskCreate`/`TaskUpdate` into ACP `plan` updates (full list, statuses `pending`/`in_progress`/`completed`). Codex and Gemini also emit checklists, so the plan is the one provider-independent progress signal.
3. Catch: Claude Code gives the todo/task tools by default only to Opus 4.7, Sonnet 4.6, Haiku 4.5 and earlier. Current models (Julka's fixture runs `claude-haiku-5-5`) get none unless `CLAUDE_CODE_ENABLE_TODO_TOOLS=1` is set. Without it there is no plan at all.
4. Every ACP tool call carries a human `title` and a `kind` (`read`, `edit`, `execute`, `search`, `think`, `fetch`, `switch_mode`, …). That is enough for a deterministic activity line ("Editing auth.rs", "Running cargo test") with zero cost and zero latency.
5. Vibe Kanban does exactly this: progress = completed/total todos, live line = the `in_progress` todo, end summary = last assistant message. It uses no LLM for live status.
6. An LLM summarizer (Claude Haiku 5.5, $0.10/$0.50 per MTok) costs roughly $0.03-0.05 per agent-hour. But Julka's accounts are subscription logins, not API keys, so it needs a separate key or burns subscription quota. Keep it out of v1.
7. Asking the agent to report progress (MCP tool, system prompt) is provider-independent but depends on model compliance and adds tokens. Turning on the native todo tools gives the same thing with no new tool.
8. Phase inference (explore → edit → test) is cheap and useful as a label, but phases loop, so it must never drive a percentage.
9. Recommendation v1: percentage = plan ratio shown as "step 3 of 7" plus a bar that never goes back; summary = deterministic priority chain (waiting for you > running tool title > in-progress step > last assistant sentence).
10. No plan → no percentage: show an indeterminate bar, a phase chip and elapsed time. Never invent a number.

## 1. Signals that exist

### 1.1 What Julka actually receives (ACP through `claude-agent-acp`)

Julka spawns `npx @agentclientprotocol/claude-agent-acp@0.116.0` (`crates/core/src/providers/claude/acp.rs:12-28`). Everything below is an ACP `session/update`. The adapter source quoted here is the copy in the local npx cache, version 0.54.1 (`%LOCALAPPDATA%/npm-cache/_npx/54791604d6f9e31a/node_modules/@agentclientprotocol/claude-agent-acp/dist/`, written `<adapter>/` below). Julka pins a newer version, so re-check line-level details against 0.116.0.

| ACP update | Source in Claude | Use for the card | Julka today |
|---|---|---|---|
| `tool_call` / `tool_call_update` with `title`, `kind`, `status`, `rawInput`, `locations` | every tool_use / tool_result | activity line, phase | translated to `ToolCall`/`ToolResult`, but `kind` and `title` are not kept on the event (`crates/core/src/agent/event.rs:30-51`) |
| `plan` (`entries[]`: `content`, `priority`, `status`) | `TodoWrite` input, or accumulated `TaskCreate`/`TaskUpdate` state | percentage, current step | dropped (`updates.rs:65`) |
| `session_info_update` (`title`) | SDK auto-generated session title, pulled at turn end | card subtitle | dropped; captured in fixture line 1 (`crates/core/tests/fixtures/acp_claude_write_turn.jsonl:1`) |
| `current_mode_update` | entering/leaving plan mode | "Planning" phase | dropped |
| `agent_message_chunk` | assistant text | fallback summary | `AssistantText` |
| `usage_update` (`used`, `size`, `cost`, `_meta._claude/rateLimit`) | usage + rate limits | quota alert | `Quota` (`providers/claude/dialect.rs:18-20`) |
| `session/request_permission` | permission prompt | "Waiting for you" | `PermissionRequested` |
| prompt response `stopReason` | end of turn | done / failed | `PromptCompleted` |

Adapter details that matter:

- `TodoWrite` never appears as a tool call. Its input becomes a `plan` update (`<adapter>/acp-agent.js:3641-3648`, `<adapter>/tools.js:553-559`). Task tools are suppressed and the plan snapshot is sent at tool_result time (`<adapter>/acp-agent.js:3524-3536`, `3739-3760`). Task state also updates from the `TaskCreated`/`TaskCompleted` hooks (`<adapter>/acp-agent.js:2617-2650`).
- Plan entries carry only the imperative `content`. The present-continuous `activeForm` ("Running tests") is dropped (`<adapter>/tools.js:553-559`, `629-635`). Priority is always `"medium"`.
- A `TaskUpdate` with `status: "deleted"` removes the entry (`<adapter>/tools.js:609-628`), so the total can shrink as well as grow.
- Tool titles: Bash → the command, Read → `Read <path>`, Edit/Write → `Edit <path>`, Agent/Task → the subagent `description`, `ExitPlanMode` → "Ready to code?" with the plan text as content, kind `switch_mode` (`<adapter>/tools.js:16-300`). Claude's Bash input also has an optional model-written `description` ([TS SDK reference, `BashInput`](https://code.claude.com/docs/en/agent-sdk/typescript)); it reaches Julka in `rawInput`.
- Long tool calls: the SDK's 30-second `tool_progress` heartbeat becomes a `tool_call_update` with `_meta.claudeCode.toolResponse.elapsedTimeSeconds` (`<adapter>/acp-agent.js:1585-1598`).
- Session title: the adapter reads the SDK's auto-generated title at turn end and sends `session_info_update` only when it changed (`<adapter>/acp-agent.js:503-535`, called at `962`).
- Subagents: their text is dropped; only their tool calls arrive, tagged with `_meta.claudeCode.parentToolUseId` (`<adapter>/acp-agent.js:1564-1567`, `3585-3592`).
- Dropped SDK messages: `task_started`, `task_progress`, `task_notification`, `task_updated` (`<adapter>/acp-agent.js:1084-1088`) and `tool_use_summary`, `prompt_suggestion` (`<adapter>/acp-agent.js:1618-1621`).
- Plan mode: entering plan mode sends `current_mode_update` with `plan` (`<adapter>/acp-agent.js:2599-2611`).

Newer protocol: ACP now has `plan_update` / `plan_removed` with a `planId` and `items` or `markdown` plans, sent only when the client advertises the `plan` capability ([ACP agent plan](https://agentclientprotocol.com/protocol/agent-plan), [ACP schema](https://agentclientprotocol.com/protocol/schema)). The plan-operations RFD says the Claude adapter sends TodoWrite/Task checklists as `items` plans and approved plan-mode plans as `markdown`, and falls back to legacy `plan` for v1 clients ([RFD: plan operations](https://agentclientprotocol.com/rfds/plan-operations)). Julka initializes with `ProtocolVersion::V1` and no client capabilities (`crates/core/src/acp/handshake.rs:68-70`), so it gets only legacy `plan`.

ACP rules useful for the UI: each `plan` update is the full list and "The Client MUST replace the current checklist completely"; the agent "MAY add, remove, or modify plan entries" ([ACP agent plan](https://agentclientprotocol.com/protocol/agent-plan)). Tool `title` is "human-readable"; `kind` values are `read`, `edit`, `delete`, `move`, `search`, `execute`, `think`, `fetch`, `switch_mode`, `other` ([ACP tool calls](https://agentclientprotocol.com/protocol/tool-calls)).

### 1.2 Todo/task tools availability (the main catch)

- `TodoWrite`, `TaskCreate`, `TaskGet`, `TaskUpdate`, `TaskList` are on by default only on Claude Opus 4.7, Sonnet 4.6, Haiku 4.5 and earlier; "Newer models track multi-step work without a written todo list" ([Track todos](https://code.claude.com/docs/en/agent-sdk/todo-tracking)).
- Opt in with `CLAUDE_CODE_ENABLE_TODO_TOOLS=1`, by naming a tool in `allowedTools`, or with the `tools` option (same page). Julka already sets per-account env in `ClaudeAcp::command` (`providers/claude/acp.rs:22-26`), so this is a one-line change.
- Lifecycle: `pending` → `in_progress` → `completed`, or removed with `status: "deleted"`. Claude creates todos for tasks with "three or more distinct actions" and "may skip todos for very short or single-step requests" (same page).
- Schemas: `TodoWrite` items have `content`, `status`, `activeForm`; `TaskCreate` has `subject`, `description`, `activeForm?`; `TaskUpdate` patches by `taskId` ([TS SDK reference](https://code.claude.com/docs/en/agent-sdk/typescript)). Streamed inputs can carry wrong key names (`id`, `task_id`, `active_form`), so read them defensively ([Track todos](https://code.claude.com/docs/en/agent-sdk/todo-tracking)).

### 1.3 Claude Code signals Julka does not see through ACP

From the Agent SDK / `claude -p --output-format stream-json` ([headless](https://code.claude.com/docs/en/headless), [agent loop](https://code.claude.com/docs/en/agent-sdk/agent-loop), [TS SDK reference](https://code.claude.com/docs/en/agent-sdk/typescript)):

- `system/init`, `assistant` (one block per message), `user` (tool results, with `tool_use_result`), `stream_event` (with `--include-partial-messages`), `result` (`subtype`, `total_cost_usd`, `num_turns`).
- `system/api_retry`, `rate_limit_event`, `system/status` (`compacting`).
- `system/session_state_changed` (`running`, `idle`, `requires_action`) with `CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS=1`.
- `system/task_progress` with `usage`, `last_tool_name` and, when `agentProgressSummaries: true`, a "model-generated progress summary" per subagent. Claude Code itself already generates one-line LLM summaries for subagents.
- `tool_use_summary` (`summary`, `preceding_tool_use_ids`).
- `tool_progress` heartbeat every 30 s with `elapsed_time_seconds`.
- Subagent messages carry `parent_tool_use_id`.

All of these except the heartbeat are dropped by the adapter (1.1). To get `task_progress.summary` or `tool_use_summary`, Julka would have to drive the SDK directly or patch the adapter.

### 1.4 Hooks

Events include `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `Notification` (types `permission_prompt`, `idle_prompt`, `agent_needs_input`, `agent_completed`, …), `SubagentStart`/`SubagentStop`, `TaskCreated`/`TaskCompleted`, `Stop`, `PreCompact` ([hooks](https://code.claude.com/docs/en/hooks)). A hook can inject text into the model's context with `hookSpecificOutput.additionalContext`; `systemMessage` is user-facing only (same page). Hooks duplicate what ACP already gives Julka; their only extra value is injecting reminders ("update your task list"). They are Claude-only.

### 1.5 Codex (app-server JSON-RPC)

([Codex app-server](https://learn.chatgpt.com/docs/app-server))

- `turn/plan/updated` `{ turnId, explanation?, plan }`, each entry `{ step, status }`, status `pending`/`inProgress`/`completed`.
- Items: `agentMessage`, `plan` (plan-mode text, final `item/completed` is authoritative), `reasoning` (`summary` streamed by `item/reasoning/summaryTextDelta`), `commandExecution` (`command`, `status`, `exitCode`, `durationMs`), `fileChange`, `mcpToolCall`, `webSearch`.
- `turn/diff/updated` (aggregated diff), `thread/name/updated`, `thread/status/changed`.
- `thread/goal/*` (`objective`, `status`, `tokenBudget`, `tokensUsed`, `timeUsedSeconds`): a native "ticket objective".

Through ACP, the Codex adapter sends checklists as `items` plans and plan-mode plans as `markdown`, and "does not remove a plan on completion" ([RFD: plan operations](https://agentclientprotocol.com/rfds/plan-operations)).

### 1.6 Gemini

Gemini CLI has `write_todos` for subtask lists and newer `tracker_*` tools ([Gemini todos](https://geminicli.com/docs/tools/todos/), [tracker](https://geminicli.com/docs/tools/tracker)). I did not confirm from source how Gemini's ACP mode maps these to `plan`. One Gemini page says Gemini CLI was replaced by Antigravity CLI on 2026-06-18; this is unverified. Check it before building a Gemini profile.

## 2. How existing tools do it

### Vibe Kanban (`BloopAI/vibe-kanban at 09576b3`)

- Normalized model: `ActionType` has `TodoManagement { todos, operation }`, `PlanPresentation { plan }`, `TaskCreate`, `FileRead`, `FileEdit`, `CommandRun { category }`, `Search`, `WebFetch` (`crates/executors/src/logs/mod.rs:163-223`).
- Sources: Claude `TodoWrite` → `TodoManagement`, `ExitPlanMode` → `PlanPresentation` (`crates/executors/src/executors/claude.rs:1147-1165`). ACP `Plan` → `TodoManagement` with "Plan updated" (`crates/executors/src/executors/acp/normalize_logs.rs:168-200`). Codex `PlanUpdate` → `TodoManagement` with "Plan updated (N steps)" (`crates/executors/src/executors/codex/normalize_logs.rs:2203-2240`).
- Progress: `completed / total`, rounded, 0 when empty (`packages/ui/src/components/TodoProgressPopup.tsx:38-45`). The newest non-empty list wins (`packages/web-core/src/features/workspace-chat/model/hooks/useTodos.ts:34-60`). No smoothing, no handling of a growing list.
- Live line: while running, a spinner plus the `in_progress` todo's `content` (`packages/ui/src/components/SessionChatBox.tsx:706-709`).
- Turn summary: the last assistant message, saved once at turn end (`crates/local-deployment/src/container.rs:926-944`), reused as commit message (`container.rs:343-356`).
- Command classification: Read / Search / Edit / Fetch / Other from the shell string (`crates/executors/src/logs/utils/shell_command_parsing.rs:7-19`).
- No LLM summarizer for live status.

### Others (docs only)

- Claude Code: `activeForm` is the present-continuous label shown while a todo is in progress ([TS SDK reference](https://code.claude.com/docs/en/agent-sdk/typescript)). The SDK example renders `completed/total` and the `activeForm` of active items ([Track todos](https://code.claude.com/docs/en/agent-sdk/todo-tracking)).
- Claude Code subagents: optional model-generated one-line `task_progress.summary` ([TS SDK reference](https://code.claude.com/docs/en/agent-sdk/typescript)).
- Codex: plan checklist via `turn/plan/updated` ([Codex app-server](https://learn.chatgpt.com/docs/app-server)).
- GitHub Copilot coding agent: works in the background and refreshes the PR title and body to give "an at-a-glance view of what has changed" ([GitHub changelog 2025-07-30](https://blog.github.com/changelog/2025-07-30-copilot-coding-agent-keeps-pull-request-titles-and-bodies-up-to-date/)). I found no official doc for a progress-checklist tool.
- Cursor: its docs URL redirected to another vendor's site; not verified.

## 3. Candidate methods

| Method | Accuracy | Cost | Latency | Provider-independent | Main failure modes |
|---|---|---|---|---|---|
| A. Plan/todo ratio | Good when a list exists; it is the agent's own view | 0 | immediate | Yes (ACP `plan`, Codex plan, Gemini todos) | absent on short tasks and on new Claude models without opt-in; list grows or shrinks; agent forgets to tick items; all done ≠ ticket done |
| B. Approved plan-mode plan matched to progress | Medium; free-text steps need fuzzy or LLM matching | 0 to LLM | immediate | Partly (Claude and Codex send `markdown` plans on v2) | only exists in plan mode; agent rarely references step numbers; usually converted to todos anyway |
| C. Phase from tool kinds | Good for "what kind of work" | 0 | immediate | Yes (ACP `kind`) | phases loop (edit ↔ test); "test" needs command parsing; not a percentage |
| D. LLM summarizer (Haiku) | Best prose; can merge context | ~$0.03-0.05 per agent-hour (Haiku 5.5) | 1 call per window, plus model latency | Yes | needs an API key; flicker; hallucinated progress; extra failure path |
| E. Agent reports progress (MCP tool / prompt / hook) | As good as the model's compliance | agent tokens per call | immediate | MCP: yes; hooks: Claude only | model forgets or over-reports; extra permission prompt; duplicates native todo tools |
| F. Deterministic line from last tool call | Exact about the present, no "why" | 0 | immediate | Yes | noisy (many reads); raw commands are not plain language |

### A. Plan/todo ratio

- Ratio `completed / total` from the latest full `plan` snapshot (ACP replaces the whole list).
- Growing list: Claude adds entries when it discovers work. The raw ratio then drops (3/5 = 60% → 3/8 = 38%). Options:
  - Show the counts ("step 4 of 8"). The change is explainable, so it is honest.
  - Bar = `max(previous bar, ratio)` while the turn runs: the bar holds still until completions catch up. Text keeps the true counts, so the bar is never more misleading than the text.
  - Count `in_progress` as half a step: `(completed + 0.5 × in_progress) / total`. This gives movement inside a long step.
  - Reserve the end: cap at 90-95% until the turn ends with `end_turn` and no pending permission.
- Shrinking list (`deleted` / removed entries): the ratio jumps up. Accept it; it is a true change.
- Absent list: show no percentage (section 4).
- Fix absence at the source: set `CLAUDE_CODE_ENABLE_TODO_TOOLS=1` (1.2), and add a short system-prompt append such as "for multi-step tickets, keep a task list and update it". The adapter accepts `_meta.systemPrompt` with preset options such as `append` (`<adapter>/acp-agent.js:2502-2515`).

### B. Plan-mode plan

- Claude: `ExitPlanMode` arrives as a `switch_mode` tool call with the plan markdown (`<adapter>/tools.js:284-292`); on ACP v2 clients, as a `markdown` plan ([RFD: plan operations](https://agentclientprotocol.com/rfds/plan-operations)).
- Matching markdown steps to later work needs an LLM or brittle text matching. After approval Claude normally writes todos, which method A already covers.
- Julka runs sessions in `default` mode (`providers/claude/acp.rs:13`, `36`), so plan mode is opt-in per ticket. Use the plan text only as the expanded view, not for the number.

### C. Phase-based stages

- Map ACP `kind`: `read`/`search` → Exploring; `think` (todo/task, subagent) → Planning; `edit`/`delete`/`move` → Editing; `execute` → Running (Testing if the command matches a test runner, as in Vibe Kanban's `CommandCategory`); `fetch` → Looking things up; `current_mode_update: plan` → Planning; permission request → Waiting for you.
- Use the dominant kind over the last N tool calls, not the last call, to avoid flicker.
- Phases repeat (edit → test → fix → test). A stage-based percentage would go backwards or lie. Use phases as a chip only.

### D. LLM summarizer

- Model: Claude Haiku 5.5, `claude-haiku-5-5`, "Fastest" latency, $0.10 input / $0.50 output per MTok for prompts up to 100k tokens, cache hits $0.01 per MTok, Batch 50% off ([models overview](https://platform.claude.com/docs/en/about-claude/models/overview), [pricing](https://platform.claude.com/docs/en/about-claude/pricing)). Haiku 4.5 costs 10× more ($1 / $5).
- Cost estimate: one call per 30 s while working, about 2,000 input tokens (ticket objective, plan, last ~20 tool titles, previous summary) and 40 output tokens:
  - 2,000 × $0.10/M = $0.0002, plus 40 × $0.50/M = $0.00002, so about $0.00022 per call.
  - 120 calls per hour gives about $0.026 per agent-hour; at one call per 15 s, about $0.05.
  - Haiku 4.5: about $0.26-0.53 per agent-hour.
  - My estimate from list prices, not measured.
- Latency: not published as a number; measure it. The summary is always one window late.
- Blocker: Julka's accounts are Claude subscription logins selected with `CLAUDE_CONFIG_DIR` (`providers/claude/acp.rs:22-26`), not API keys. An API call needs a separate key. Calling `claude -p --model haiku` on the account instead costs a process start per call and uses the user's quota, which Julka also tracks and alerts on.
- Stability rules if added later:
  - Call only when new events arrived, debounced.
  - Pass the previous summary and tell the model to keep it unless the activity changed.
  - Keep each summary on screen for at least ~10 s.
  - Never let the LLM set the percentage; at most let it pick the current plan step.

### E. Agent reports progress itself

- MCP tool such as `report_progress(summary, percent?)`: ACP `session/new` accepts `mcpServers` and the adapter forwards them (`<adapter>/acp-agent.js:2476-2500`). Julka sends none today (`handshake.rs:133`). It works for every MCP-capable agent.
- Costs: tool definition tokens and a call per report; a permission prompt unless pre-allowed; compliance varies by model; agents over-report ("90% done") or forget.
- Hook nagging (`PostToolUse` + `additionalContext`, [hooks](https://code.claude.com/docs/en/hooks)) is Claude-only.
- For Claude, the native todo tools are the same contract without a new tool. Prefer turning them on.

### F. Deterministic heuristics from the last tool call

- ACP `title` is already human-readable: "Read src/auth.rs", "Write /repo/proof.txt" (fixture lines 3-4).
- Improve it cheaply:
  - Strip the worktree prefix from paths.
  - Use Bash `rawInput.description` before the raw command.
  - Collapse runs of reads/searches into "Exploring the code (12 files)".
  - Append elapsed time from the heartbeat ("Running cargo test · 2 min").
  - Label subagent calls (with `parentToolUseId`) under their Agent title.
- Exact and free, but it says what, not why. Combine it with the current plan step.

## 4. Recommendation for Julka v1

### Activity line (deterministic, priority order)

1. Permission or question pending → "Waiting for you: \<tool title\>".
2. Turn ended → "Done" / "Stopped" / "Failed: \<reason\>" (from `PromptCompleted`).
3. A tool call `in_progress` or `pending` for more than ~1 s → its cleaned title (method F). Collapse repeated reads.
4. Else, the plan entry with status `in_progress` → its `content`.
5. Else, the first sentence of the latest assistant text, truncated.
6. Else, "Working…".

- Hold each line for at least ~2 s, or change only when the phase changes, to stop flicker.
- Show the adapter's `session_info_update` title as the card subtitle.

### Percentage

1. Plan exists → show "step k of n" (k = completed + 1 if one is in progress) and a bar.
   - Bar = `max(previous, (completed + 0.5 × in_progress) / total)`, capped at 95% while running.
   - Set it to 100% only when the turn ends with `end_turn` and all entries are completed.
2. Reset the high-water mark only when a new user prompt starts a new turn on the ticket.
3. No plan → no number. Show an indeterminate bar, the phase chip (method C), elapsed time and files touched (from `edit` locations).

Prefer "step 3 of 7" over a bare %: it is honest when the list grows and it needs no smoothing.

### Changes this implies (none made)

- Translate ACP `plan` and `session_info_update` into `AgentEvent`s (`updates.rs:65`), with a fixture capture per the crate rules (`crates/core/AGENTS.md`).
- Keep `kind`, `title` and `status` on `ToolCall` events.
- Set `CLAUDE_CODE_ENABLE_TODO_TOOLS=1` in the Claude profile env.
- Optional: append a system-prompt line asking for a task list on multi-step tickets.
- Later: advertise the ACP `plan` client capability to get `plan_update` with ids and markdown plan-mode plans.

### Skipped for v1

- LLM summarizer: add it only if users find the deterministic line too technical and an API key is available.
- MCP `report_progress`: add it only if a provider without native checklists needs it.

## Sources

Local files:

- `crates/core/src/acp/updates.rs` (52-67, 117-160)
- `crates/core/src/acp/handshake.rs` (64-75, 133)
- `crates/core/src/agent/event.rs` (13-62, 148-152)
- `crates/core/src/providers/claude/acp.rs` (12-48)
- `crates/core/src/providers/claude/dialect.rs` (8-20)
- `crates/core/tests/fixtures/acp_claude_write_turn.jsonl` (1-21)
- `crates/core/AGENTS.md`
- `%LOCALAPPDATA%\npm-cache\_npx\54791604d6f9e31a\node_modules\@agentclientprotocol\claude-agent-acp\dist\acp-agent.js` (v0.54.1; 503-535, 962, 1084-1088, 1564-1567, 1585-1598, 1618-1621, 2476-2515, 2599-2650, 3524-3536, 3585-3592, 3641-3648, 3739-3760)
- `%LOCALAPPDATA%\npm-cache\_npx\54791604d6f9e31a\node_modules\@agentclientprotocol\claude-agent-acp\dist\tools.js` (16-300, 553-559, 609-635)
- `vibe-kanban/crates/executors/src/logs/mod.rs` (163-223)
- `vibe-kanban/crates/executors/src/logs/utils/shell_command_parsing.rs` (7-19)
- `vibe-kanban/crates/executors/src/executors/claude.rs` (1147-1165)
- `vibe-kanban/crates/executors/src/executors/acp/normalize_logs.rs` (168-200)
- `vibe-kanban/crates/executors/src/executors/codex/normalize_logs.rs` (2203-2240)
- `vibe-kanban/crates/local-deployment/src/container.rs` (343-356, 926-944)
- `vibe-kanban/packages/ui/src/components/TodoProgressPopup.tsx` (38-45)
- `vibe-kanban/packages/ui/src/components/SessionChatBox.tsx` (706-709)
- `vibe-kanban/packages/web-core/src/features/workspace-chat/model/hooks/useTodos.ts` (34-60)

Web:

- ACP agent plan: https://agentclientprotocol.com/protocol/agent-plan
- ACP tool calls: https://agentclientprotocol.com/protocol/tool-calls
- ACP schema: https://agentclientprotocol.com/protocol/schema
- ACP RFD plan operations: https://agentclientprotocol.com/rfds/plan-operations
- Claude Code, Track todos: https://code.claude.com/docs/en/agent-sdk/todo-tracking
- Claude Code, Agent SDK TypeScript reference: https://code.claude.com/docs/en/agent-sdk/typescript
- Claude Code, agent loop: https://code.claude.com/docs/en/agent-sdk/agent-loop
- Claude Code, headless / stream-json: https://code.claude.com/docs/en/headless
- Claude Code, hooks: https://code.claude.com/docs/en/hooks
- Claude models overview: https://platform.claude.com/docs/en/about-claude/models/overview
- Claude pricing: https://platform.claude.com/docs/en/about-claude/pricing
- Codex app-server: https://learn.chatgpt.com/docs/app-server
- Gemini CLI todos: https://geminicli.com/docs/tools/todos/
- Gemini CLI tracker: https://geminicli.com/docs/tools/tracker
- GitHub changelog, Copilot coding agent PR updates: https://blog.github.com/changelog/2025-07-30-copilot-coding-agent-keeps-pull-request-titles-and-bodies-up-to-date/
