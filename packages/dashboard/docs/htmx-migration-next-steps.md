# HTMX Migration Next Steps

## Current state

The HTMX side is mounted from the Rust server under `/htmx/*`.

Implemented so far:
- `/htmx/repos`
- `/htmx/settings`
- `/htmx/mcp-setup`
- `/htmx/board`
- `/htmx/tasks/:id`
- `/htmx/diff/:taskId`
- modal board create-task flow via `POST /htmx/tasks`
- provider/model selection in the HTMX modal
- compact centered create modal with internal scrolling
- branded provider dropdown inside the HTMX modal
- usable providers only for now
- create-vs-create-and-start intent in the HTMX modal
- `+` quick-add buttons on `To Do` and `In Progress`
- board card -> task drawer fragment via `GET /htmx/fragments/tasks/:id`
- inline HTMX task actions for:
  - `draft` / `failed` -> start
  - `planning` / `refining` / `coding` / `in_progress` -> cancel
- Alpine-based task drawer stream using the existing `/api/tasks/:id/logs` SSE endpoint
- real HTMX Settings flows:
  - default agent save
  - OpenRouter key save/disconnect
  - MiniMax key save/disconnect
  - honest GitHub stub messaging
- real HTMX MCP page rendering from live Rust server config
- Alpine copy interaction on MCP snippets
- board layout parity improvements:
  - full-width Kanban
  - overlay drawer
  - contained horizontal scrolling
  - native-like column colors

Primary implementation files:
- `packages/server-rs/src/lib.rs`
- `packages/server-rs/src/routes/mod.rs`
- `packages/server-rs/src/routes/htmx.rs`

## How to run

Start the Rust server:

```bash
npm run dev:server
```

Then open:

```text
http://localhost:8080/htmx/repos
http://localhost:8080/htmx/settings
http://localhost:8080/htmx/mcp-setup
http://localhost:8080/htmx/board
```

Optional: run the existing React app in parallel for comparison:

```bash
npm run dev:dashboard
```

React stays on `http://localhost:3003`, HTMX stays on `http://localhost:8080`.

## Verified commands

These passed during the latest HTMX work:

```bash
cargo test htmx --manifest-path packages/server-rs/Cargo.toml
cargo build --manifest-path packages/server-rs/Cargo.toml
```

Known baseline issue:
- full `cargo test --manifest-path packages/server-rs/Cargo.toml` still has unrelated pre-existing `task_service` failures around `base_commit`

## Next implementation order

### 1. Task drawer parity
- Add richer drawer header parity:
  - repo link
  - agent badge
  - error banner
  - better status badge treatment
- Replace placeholder inline action message for non-implemented statuses
- Add review-state actions:
  - approve/create PR
  - request changes
  - mark merged
  - mark closed

### 2. Realtime SSE parity
- Add reconnect/error handling in `taskStream()`
- Add timeout warning handling
- Add terminal-event handling:
  - complete
  - error
- Add tool activity badges from SSE
- Trigger targeted board/drawer refreshes on status transitions instead of only local text updates

### 3. Diff viewer parity
- Render persisted `changes_data`
- Add file list sidebar
- Add selected-file state
- Add split/unified toggle parity
- Add empty and deleted-file states matching React more closely

### 4. Board interaction parity
- Add Alpine drag-and-drop for draft -> in-progress start behavior
- Add better active/working card indicators
- Add unread comments and richer task-card metadata parity where practical
- Consider richer inline quick-add presets or per-column modal copy polish if needed

### 5. Settings and setup parity polish
- Add provider-specific validation before saving keys
- Improve Settings UX parity with the React setup screens
- Implement real GitHub OAuth on Rust before enabling HTMX GitHub auth actions
- Recreate MCP tabs/snippet visuals more faithfully

### 6. Tailwind asset pipeline
- Stop relying on runtime Tailwind CDN
- Reuse shared dashboard tokens/styles from `packages/dashboard/src/app/globals.css`
- Serve repo-owned compiled CSS from the Rust server for HTMX pages

## Important constraints

- Keep the React routes unchanged
- Keep the HTMX app under `/htmx/*`
- Use Alpine.js for local interaction state
- Use HTMX for fragment updates and form submissions
- Reuse existing Rust services and `/api/*` contracts instead of duplicating domain logic

## Resume point

If resuming later, start with:
1. `packages/server-rs/src/routes/htmx.rs`
2. open `/htmx/settings`, `/htmx/mcp-setup`, and `/htmx/board`
3. compare Settings/MCP + drawer/diff behavior against the React flow
