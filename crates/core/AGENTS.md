# crates/core

Business logic of Julka. Does not depend on Tauri.

## Conventions

- Dependencies point one way: `agent/` (the domain) depends on nothing else in the crate, `acp/` (the protocol) on `agent/` only, `providers/<agent>/` on both. `forges/` (GitHub, GitLab) depends on nothing else in the crate, and its git and API libraries stay behind its own types.
- `acp/` and `agent/` never name a provider. A `_claude/…` key, a Claude marker or a Claude mode id belongs in `providers/claude/`.
- Adding an agent means a profile (`AgentProfile`) and a dialect (`Dialect`) in `providers/<agent>/`. If that forces a change in `acp/` or `agent/`, generalise it there first.
- `AgentEvent`, `SessionChange` and `SessionUpdate` are the contract with the UI. Never add a variant or field nobody produces or reads.
- The core owns running sessions. Every published change is numbered (`seq`) and kept in the session's journal; orders the agent accepted are journaled as `SessionChange::Ordered` without being published. The UI must be able to reload at any time and rebuild every session from `Supervisor::running()`.
- Every spawned process answers "what if Julka quits now": `Supervisor::shutdown` stops it, and it lives in a process tree (group on Unix, job object on Windows).
- Paths stay `PathBuf` inside the core.
- Git reads go through `gix`. Git writes (fetch, adding or removing a worktree, saving its state) go through the `git` CLI: `gix` cannot remove a worktree or stash, and fetching must reuse the user's credentials.
- Tests go through the public API with the fake ACP agent (`acp/fake.rs`). One behaviour per test. No bare sleeps: wait on a condition (`wait_until`). Temporary files through `tempfile`.
- Every quirk of a real agent gets a sanitised capture in `tests/fixtures/` and a test that reads it.
- Errors are typed enums with `Display`, never `String`.

## Gotchas: `claude-agent-acp`

- It sends one `user_message_chunk` per text block of a message. A pasted block (`<pasted_content id="…">…</pasted_content id="…">`) is never split; `[Request interrupted by user]` arrives as its own block.
- When resuming, the history notifications are already queued when `load_session` answers. `SessionActor` replays them before reporting the session as open.
- It advertises `_meta.sessionRead` and `sessionCapabilities.resume`. Julka then reads the history with `_session/read` (no Claude CLI needed, so it shows at once) and resumes with `session/resume`, which replays nothing. Without them, or if the read fails, it falls back to `session/load`.
- Rate limits arrive in `usage_update` under `_meta["_claude/rateLimit"]`.
