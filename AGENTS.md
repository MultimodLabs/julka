# Julka

Desktop app that orchestrates coding agents (Claude Code, Codex, Gemini) across multiple accounts.
Used by two developers, each on their own projects.

## Product

- Core: a task dashboard (ticket → worktree → agent → account → progress).
- Accounts: multiple Claude accounts, plus GPT and Gemini, with no manual account switching.
- Progress: a status, plus the agent's checklist.
- Alerts: agent waiting for input, task done, error, quota almost exhausted.
- UI: graphical, conversation-style, no raw terminal. Agent chatter is filtered out.
- Tasks: created in Julka. Redmine and GitHub later.
- v1: one task = one agent. Multiple agents later.
- Open question: do agents keep running after the app is closed?

## Tech

- Stack: Tauri 2, Rust (core), Svelte + TypeScript (UI).
- Platforms: macOS and Windows. Everything must work on both.
- Public repo, lightweight CI on Linux.

## Architecture

Monorepo (Cargo workspace + pnpm workspace):

- `crates/core`: Rust, business logic (tasks, accounts, agents, worktrees). Does not depend on Tauri.
- `apps/desktop/src-tauri`: thin Tauri layer connecting the UI to the core.
- `apps/desktop/src`: Svelte UI.
- TypeScript types are generated from Rust with `tauri-specta` into `apps/desktop/src/lib/bindings.ts`. Never write them by hand.
- UI: `lib/backend` is the only code that talks to Tauri; `lib/sessions` holds the tested logic; `lib/components` only displays.
- Providers (Claude, Codex, Gemini): modules inside `core` for now.

## Commands

- `pnpm install`: install JS deps and git hooks (lefthook).
- `pnpm dev`: run the app.
- `pnpm dev:inspect`: run the app with the Tauri MCP bridge (`tauri-plugin-mcp-bridge`, on 127.0.0.1, port 9223 or the next free one) so a coding agent can drive the real app. Release builds refuse this feature.
- `pnpm lint` / `pnpm format` / `pnpm check` / `pnpm test`: front.
- `JULKA_UPDATE_BINDINGS=1 cargo test -p julka`: regenerate `apps/desktop/src/lib/bindings.ts` after changing a type the UI sees.
- `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`: Rust.
- `cargo llvm-cov -p julka-core --fail-under-lines 100`: core coverage.

## Rules

### Communication

- Short answers. No chatter.
- Everything in English: code, commits, PRs.

### Git

- `main` is protected: everything goes through a PR to `main`, merged with rebase (no merge commits, no squash).
- Commits follow Conventional Commits (`feat:`, `fix:`, `refactor:`…), checked by the commit-msg hook and in CI.
- Branches are named like commits: `feat/…`, `fix/…`.
- Releases: not set up yet. release-please (with a GitHub App token) will be added for the first real release.
- No mandatory human review. A PR can only be merged if CI is green and the branch is up to date with `main`.
- Never force-push to `main` or to the other developer's branch.
- Run a Claude code review (`/code-review`) before every commit. Each developer runs it themselves; it is not a git hook.
- Git hooks with lefthook: format check, lint, and commitlint on the message; tests and the core coverage gate before every push. Run `pnpm format` / `cargo fmt --all` to fix formatting.

### Code quality

- No comments. Code must explain itself through clear names and small functions.
- TDD: write a failing test first, then the minimal code to pass it, then refactor. One behaviour at a time.
- SOLID: one responsibility per type, depend on traits (not concrete processes, files or CLIs) so each part can be tested and swapped.
- Before writing infrastructure code (processes, I/O, networking, parsing, OS specifics), look for a maintained crate that already does it. Only hand-roll it when no crate fits, and say why.
- Rust: `cargo fmt` + `cargo clippy -D warnings`. Rust version pinned in `rust-toolchain.toml`.
- UI: ESLint + Prettier (official Svelte plugins).
- JS packages: pnpm.
- Shared editor settings in `.editorconfig`. LF line endings everywhere (`.gitattributes`).

### Tests

- `crates/core`: 100% coverage, enforced in CI (`cargo llvm-cov --fail-under-lines 100`). Rust unit tests only, no cucumber.
- Tauri layer: few tests.
- UI: logic tests only, with Vitest (`*.test.ts` next to the code). Components and the Tauri adapter are not unit-tested. Playwright (browser, core mocked via Tauri's `mockIPC`) will come later.

### Organization

- No board or upfront tickets. Issues only for a bug or an idea worth keeping.
- No assigned areas: anyone works anywhere in the codebase.
