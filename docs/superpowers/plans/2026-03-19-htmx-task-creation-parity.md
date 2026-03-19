# HTMX Task Creation Parity Implementation Plan

> **For agentic workers:** REQUIRED: Use superpowers:subagent-driven-development (if subagents available) or superpowers:executing-plans to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the HTMX board inline create form with a compact React-parity modal and a slim Basecamp-like board utility bar that supports usable provider/model selection, create-vs-create-and-start, branded provider markers, and limited Kanban quick-add on `To Do` and `In Progress`.

**Architecture:** Extend the existing server-rendered HTMX board in `packages/server-rs/src/routes/htmx.rs` rather than introducing a new frontend surface. Keep usable-provider filtering and task creation logic on the Rust side, use Alpine for modal state and local persistence, and use HTMX for form submission, board refresh, and drawer follow-through. Defer disabled-provider discoverability until HTMX Settings and MCP are genuinely integrated.

**Tech Stack:** Rust, Axum, Askama-free string rendering in `htmx.rs`, HTMX, Alpine.js, existing Rust services, focused route tests via `cargo test`

---

## File Map

- Modify: `packages/server-rs/src/routes/htmx.rs`
  - add provider catalog view model helpers
  - replace inline create form with modal shell
  - add quick-add buttons in actionable Kanban columns
  - extend create handlers to accept `agent_type`, `agent_model`, and create intent
  - return board refresh plus drawer fragment when creating-and-starting
  - add tests for modal rendering, quick-add availability, and create intent behavior
- Modify: `packages/dashboard/docs/htmx-migration-next-steps.md`
  - update resume notes after implementation
- Add: `docs/superpowers/specs/2026-03-19-htmx-task-creation-parity-design.md`
  - already written spec, reference only

## Chunk 1: Provider Catalog and Modal Shell

### Task 1: Add failing tests for compact modal-based create UI

**Files:**
- Modify: `packages/server-rs/src/routes/htmx.rs`
- Test: `packages/server-rs/src/routes/htmx.rs`

- [ ] **Step 1: Write the failing tests**

Add tests that assert:
- the board renders a slim utility bar instead of the old large create panel
- the utility bar shows the current repo name
- the board renders a centered modal shell instead of the old inline form
- the modal uses compact sizing constraints
- the create UI contains provider and model controls
- provider branding markers are rendered
- `Create task` and `Create and start` actions are both present

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path packages/server-rs/Cargo.toml render_create_task_modal`
Expected: FAIL because the current HTMX board renders only the inline form

- [ ] **Step 3: Write minimal implementation**

Implement:
- usable-provider helper structs/functions in `htmx.rs`
- compact modal shell markup with Alpine state
- provider/model sections rendered server-side
- branded provider labels
- remove inline form behavior from `render_create_task_form`

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test htmx --manifest-path packages/server-rs/Cargo.toml`
Expected: PASS for new modal tests and existing HTMX tests

## Chunk 2: Quick Add on Kanban Columns

### Task 2: Add failing tests for quick-add availability and intent mapping

**Files:**
- Modify: `packages/server-rs/src/routes/htmx.rs`
- Test: `packages/server-rs/src/routes/htmx.rs`

- [ ] **Step 1: Write the failing tests**

Add tests that assert:
- `To Do` and `In Progress` column headers include `Quick add`
- `In Review`, `Done`, `Failed`, and `Canceled` do not
- quick-add buttons carry the expected intent payload for draft vs start-oriented flows

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path packages/server-rs/Cargo.toml quick_add`
Expected: FAIL because current column headers have no quick-add actions

- [ ] **Step 3: Write minimal implementation**

Implement:
- column metadata helper for quick-add support
- quick-add buttons in `render_board_column`
- Alpine wiring so clicking quick-add opens the shared modal with column intent

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test htmx --manifest-path packages/server-rs/Cargo.toml`
Expected: PASS

## Chunk 3: Create Payload and Immediate Start Flow

### Task 3: Add failing tests for create payload handling

**Files:**
- Modify: `packages/server-rs/src/routes/htmx.rs`
- Test: `packages/server-rs/src/routes/htmx.rs`

- [ ] **Step 1: Write the failing tests**

Add tests that assert:
- create form parsing accepts `agent_type`, `agent_model`, and intent
- create-and-start responses include board refresh plus drawer content
- create-only keeps the task as draft

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path packages/server-rs/Cargo.toml create_and_start`
Expected: FAIL because current handler only supports a single create-draft path

- [ ] **Step 3: Write minimal implementation**

Implement:
- extend HTMX form struct with provider/model/intent fields
- validate disabled provider selection server-side
- on `start` intent, create task then reuse the existing start path behavior
- return board refresh and drawer fragment/open payload for create-and-start

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test htmx --manifest-path packages/server-rs/Cargo.toml`
Expected: PASS

## Chunk 4: Local Selection Persistence and UX Polish

### Task 4: Add failing tests for remembered provider/model selection

**Files:**
- Modify: `packages/server-rs/src/routes/htmx.rs`
- Test: `packages/server-rs/src/routes/htmx.rs`

- [ ] **Step 1: Write the failing tests**

Add tests that assert the modal markup exposes:
- Alpine/localStorage hooks for last provider/model
- sensible fallback defaults from server-rendered provider data

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path packages/server-rs/Cargo.toml remembered_provider`
Expected: FAIL because current HTMX create flow has no persisted selection concept

- [ ] **Step 3: Write minimal implementation**

Implement:
- Alpine helpers in `render_layout` or modal markup for remembering provider/model
- initial selection fallback ordering:
  - last HTMX selection
  - settings default
  - first usable provider
- keep the modal body compact and remove the deferred provider-availability section

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test htmx --manifest-path packages/server-rs/Cargo.toml`
Expected: PASS

## Chunk 5: Documentation and Verification

### Task 5: Update docs and verify end-to-end build state

**Files:**
- Modify: `packages/dashboard/docs/htmx-migration-next-steps.md`

- [ ] **Step 1: Update the HTMX migration notes**

Document:
- compact modal task creation
- provider/model selection
- branded provider markers
- quick-add support
- create-and-start behavior

- [ ] **Step 2: Run focused verification**

Run:
- `cargo test htmx --manifest-path packages/server-rs/Cargo.toml`
- `cargo build --manifest-path packages/server-rs/Cargo.toml`

Expected:
- both commands pass
- unrelated pre-existing warnings may remain

- [ ] **Step 3: Summarize remaining gaps**

Document remaining parity work in the HTMX notes, especially:
- richer provider setup integration
- board drag/drop
- Tailwind asset pipeline

Plan complete and saved to `docs/superpowers/plans/2026-03-19-htmx-task-creation-parity.md`. Ready to execute?
