# HTMX Settings and MCP Integration Implementation Plan

> **For agentic workers:** REQUIRED: Use superpowers:subagent-driven-development (if subagents available) or superpowers:executing-plans to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make HTMX `Settings` and `MCP Setup` genuinely functional against the existing Rust backend, while keeping GitHub visible but clearly non-operational where the Rust server is still stubbed.

**Architecture:** Keep the implementation centered in `packages/server-rs/src/routes/htmx.rs`, using existing `/api/setup/*` and `/api/secrets/*` capabilities as the backend truth. Add only the minimum HTMX-specific wrapper routes needed to turn those JSON capabilities into working server-rendered forms, fragments, and honest status messaging.

**Tech Stack:** Rust, Axum, HTMX, Alpine.js, existing `setup` and `secrets` routes/services, focused route tests via `cargo test`

---

## File Map

- Modify: `packages/server-rs/src/routes/htmx.rs`
  - replace placeholder Settings and MCP page shells with real data-backed sections
  - add HTMX fragment/update routes for settings actions
  - add HTMX-friendly wrapper handlers for default agent updates, provider connect/validate flows, and MCP snippet rendering
  - add tests for settings and MCP rendering/behavior
- Modify: `packages/dashboard/docs/htmx-migration-next-steps.md`
  - update notes to reflect the real HTMX settings/MCP integration
- Add: `docs/superpowers/specs/2026-03-19-htmx-settings-mcp-integration-design.md`
  - already written spec, reference only

## Chunk 1: Settings and MCP Render Contract

### Task 1: Add failing tests for real HTMX Settings and MCP rendering

**Files:**
- Modify: `packages/server-rs/src/routes/htmx.rs`
- Test: `packages/server-rs/src/routes/htmx.rs`

- [ ] **Step 1: Write the failing tests**

Add tests that assert:
- the Settings page renders real sections for:
  - default agent
  - OpenRouter
  - MiniMax
  - GitHub
  - MCP
- the MCP page renders live-config-derived snippet sections instead of a purely hardcoded shell
- the GitHub area is visible but explicitly marked as unavailable/stubbed on the Rust HTMX flow

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path packages/server-rs/Cargo.toml htmx_settings`
Expected: FAIL because current HTMX Settings and MCP pages are mostly static summaries

- [ ] **Step 3: Write minimal implementation**

Implement:
- data-loading helpers in `htmx.rs` for setup settings, detected agents, secret statuses, and MCP config
- server-rendered settings sections with honest status text
- server-rendered MCP page snippets from live config

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test htmx --manifest-path packages/server-rs/Cargo.toml`
Expected: PASS

## Chunk 2: Default Agent Settings Flow

### Task 2: Add failing tests for default agent/model update

**Files:**
- Modify: `packages/server-rs/src/routes/htmx.rs`
- Test: `packages/server-rs/src/routes/htmx.rs`

- [ ] **Step 1: Write the failing tests**

Add tests that assert:
- HTMX Settings renders a real default-agent form
- the form posts to an HTMX route or wrapper
- successful update returns refreshed settings markup

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path packages/server-rs/Cargo.toml default_agent`
Expected: FAIL because current HTMX Settings has no editable form

- [ ] **Step 3: Write minimal implementation**

Implement:
- HTMX form for default agent and model
- wrapper handler that reuses the existing settings-update logic
- refreshed section or page render after save

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test htmx --manifest-path packages/server-rs/Cargo.toml`
Expected: PASS

## Chunk 3: OpenRouter and MiniMax HTMX Flows

### Task 3: Add failing tests for provider connect/validate flows

**Files:**
- Modify: `packages/server-rs/src/routes/htmx.rs`
- Test: `packages/server-rs/src/routes/htmx.rs`

- [ ] **Step 1: Write the failing tests**

Add tests that assert:
- OpenRouter section renders a key input and model handling path
- MiniMax section renders a key input and validation path
- successful HTMX actions return refreshed settings markup or section fragments
- disconnect paths render honest post-action state

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path packages/server-rs/Cargo.toml openrouter_htmx`
Expected: FAIL because current HTMX Settings does not wire these flows

- [ ] **Step 3: Write minimal implementation**

Implement:
- HTMX wrapper handlers that call:
  - `/api/setup/validate-openrouter-key` logic
  - `/api/setup/validate-minimax-key` logic
  - `/api/secrets/ai` save/delete flows where needed
- section rendering that reflects connected/disconnected state honestly
- minimal model selection handling for OpenRouter

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test htmx --manifest-path packages/server-rs/Cargo.toml`
Expected: PASS

## Chunk 4: GitHub Visibility and Honest Disabled State

### Task 4: Add failing tests for visible-but-disabled GitHub

**Files:**
- Modify: `packages/server-rs/src/routes/htmx.rs`
- Test: `packages/server-rs/src/routes/htmx.rs`

- [ ] **Step 1: Write the failing tests**

Add tests that assert:
- GitHub section remains visible
- the Rust HTMX path clearly marks GitHub OAuth as unavailable/stubbed
- no fake success action is exposed

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path packages/server-rs/Cargo.toml github_stub`
Expected: FAIL because current HTMX Settings does not clearly communicate this state

- [ ] **Step 3: Write minimal implementation**

Implement:
- clear GitHub section messaging from live backend status
- disabled action or explicit stub response path
- optional link to existing non-HTMX path only if it does not mislead users

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test htmx --manifest-path packages/server-rs/Cargo.toml`
Expected: PASS

## Chunk 5: MCP Setup Integration

### Task 5: Add failing tests for live MCP config rendering and copy affordances

**Files:**
- Modify: `packages/server-rs/src/routes/htmx.rs`
- Test: `packages/server-rs/src/routes/htmx.rs`

- [ ] **Step 1: Write the failing tests**

Add tests that assert:
- HTMX MCP page renders snippets from live MCP config values
- copy controls exist
- platform tabs still render correctly

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path packages/server-rs/Cargo.toml mcp_htmx`
Expected: FAIL because current HTMX page uses a hardcoded shell

- [ ] **Step 3: Write minimal implementation**

Implement:
- live MCP config loading through existing setup route logic
- dynamic snippet generation per platform
- Alpine copy state handling

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test htmx --manifest-path packages/server-rs/Cargo.toml`
Expected: PASS

## Chunk 6: Documentation and Final Verification

### Task 6: Update docs and verify end-to-end

**Files:**
- Modify: `packages/dashboard/docs/htmx-migration-next-steps.md`

- [ ] **Step 1: Update migration notes**

Document:
- real HTMX Settings integration
- real HTMX MCP snippet integration
- GitHub visible-but-stubbed state
- remaining gaps

- [ ] **Step 2: Run focused verification**

Run:
- `cargo test htmx --manifest-path packages/server-rs/Cargo.toml`
- `cargo build --manifest-path packages/server-rs/Cargo.toml`

Expected:
- both commands pass
- unrelated pre-existing warnings may remain

- [ ] **Step 3: Summarize remaining gaps**

Document any residual work, especially:
- richer settings UX polish
- real GitHub OAuth if/when the Rust backend supports it
- broader parity with React setup flows

Plan complete and saved to `docs/superpowers/plans/2026-03-19-htmx-settings-mcp-integration.md`. Ready to execute?
