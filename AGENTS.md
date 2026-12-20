# Julka

Desktop app that orchestrates coding agents (Claude Code today, Codex and Gemini later) across several accounts.
Two developers, one on macOS and one on Windows: everything must work on both.

## Product

- Core: a task board (task → worktree → agent → account → progress).
- Accounts: several accounts per provider (Claude Code, then OpenCode, Codex and Gemini), with no manual account switching.
- Progress: a status, plus the agent's checklist.
- Alerts: agent waiting for input, agent turn ended, error, quota almost exhausted.
- UI: graphical, conversation-style, no raw terminal. Agent chatter is filtered out.
- Tasks: created in Julka, or from a GitHub ticket. Redmine is out of scope.
- v1: one task = one agent. Multiple agents later.
- Closing the window keeps Julka in the tray with its agents running. Quitting asks first if an agent is working, then stops every agent. Agents outliving Julka (a daemon) are not planned for v1.

## Commands

- `pnpm install`: JS deps and git hooks (lefthook).
- `pnpm dev`: run the app. `pnpm dev:inspect`: same, with the Tauri MCP bridge on 127.0.0.1 (port 9223 or the next free one) so a coding agent can drive the real app.
- `pnpm lint` / `pnpm format` / `pnpm check` / `pnpm test`: front.
- `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`: Rust.
- `cargo llvm-cov -p julka-core --fail-under-lines 100`: core coverage.
- `JULKA_UPDATE_BINDINGS=1 cargo test -p julka`: regenerate `apps/desktop/src/lib/bindings.ts` after changing a type the UI sees. Never edit that file by hand.

## Conventions

- Each area has its own rules: `crates/core/AGENTS.md`, `apps/desktop/AGENTS.md`.
- English everywhere in the repo: code, commits, PRs.
- No comments. Code explains itself through clear names and small functions.
- TDD: a failing test first, then the minimal code, then refactor. One behaviour at a time.
- SOLID: one responsibility per type; depend on traits, not on concrete processes, files or CLIs.
- Before writing infrastructure code (processes, I/O, networking, parsing, OS specifics), look for a maintained crate. Hand-roll only when none fits, and say why.
- Tests: the core is covered at 100% of its lines (CI). The UI's logic is tested with Vitest; its components are checked in the real app.

## Git

- `main` is protected: everything goes through a PR, merged with rebase (no merge commits, no squash). A PR merges when CI is green and the branch is up to date; no human review is required.
- Conventional Commits (`feat:`, `fix:`, `refactor:`…), checked by the commit-msg hook and in CI. Branches are named the same way (`feat/…`).
- Never force-push to `main` or to the other developer's branch.
- Run `/code-review` before every commit. It is not a git hook.
- lefthook checks format, lint and the commit message on commit, tests and core coverage on push.
- No board or upfront tickets. Issues only for a bug or an idea worth keeping.

## Gotchas

- Launch Claude Code from the repository root so this file loads at start; an area's file loads once a file of that area is read.
- CI builds the app on Linux only. On Windows it checks and tests the core alone.
