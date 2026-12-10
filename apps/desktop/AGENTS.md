# apps/desktop

## Conventions

- `src/lib/backend/` is the only code that talks to Tauri (`bindings.ts`, `@tauri-apps/*`). Its fakes behave like the real thing: naming, failures, ordering.
- Logic lives in `src/lib/` with Vitest tests next to it (`FakeBackend`, an injected id generator). Make sure each new test fails without the change.
- Components only display: props in, callbacks out. No `try/catch`, no `await` chains, no logic beyond formatting. Past about six props, or as soon as there is a rule worth a test, build a model in `src/lib/`.
- A Tauri command calls the core and maps its error. No orchestration in `src-tauri/`.
- No custom CSS: shadcn-svelte and AI Elements components (Svelte registry `svelte-ai-elements.vercel.app`) with theme tokens. No `<style>`, no `style=`, no hard-coded colours.
- `src/lib/components/ui/` comes from the shadcn CLI. Never edit it by hand, except to remove comments.
- Check a change in the real app before calling it done: `pnpm dev:inspect`, then the Tauri MCP tools (`driver_session`, `webview_*`, `ipc_*`). Use Playwright with mocked IPC only for what the real app cannot trigger.

## Gotchas

- `tauri dev` rebuilds on every Rust save and closes the app when the build fails. Make Rust changes in a separate git worktree (with `CARGO_TARGET_DIR` pointing at the main `target/`), and bring only compiling commits back.
- When the app window is hidden behind others, WebKit freezes animations and MCP screenshots are stale. Read the DOM (`textContent`) instead.
- Closing the window, Cmd+Q and the tray menu cannot be triggered through the MCP bridge: check them by hand.
