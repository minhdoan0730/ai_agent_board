# HTMX Settings and MCP Integration Design

## Summary

The current HTMX `Settings` and `MCP Setup` pages are mostly presentational. They reuse some Rust-side state, but they do not yet provide trustworthy, fully integrated workflows. The next phase is to make the HTMX pages round-trip to the Rust backend for the capabilities that already exist today, while keeping GitHub visible but explicitly non-functional where the Rust backend is still stubbed.

## Goals

- Make HTMX `Settings` genuinely useful against the existing Rust backend.
- Make HTMX `MCP Setup` render from live backend configuration instead of hardcoded shell values.
- Keep GitHub visible in the HTMX `Settings` UI without pretending OAuth works.
- Ensure active UI controls correspond to real Rust endpoints.
- Avoid adding UI that implies unsupported capabilities.

## Non-Goals

- Implementing real GitHub OAuth in the Rust server during this slice.
- Porting every React setup flow one-to-one.
- Adding fake “coming soon” buttons that look operational.

## Current Backend Reality

### Real today

From `packages/server-rs/src/routes/setup.rs`, the Rust server currently supports:

- `GET /api/setup/settings`
- `PATCH /api/setup/settings`
- `POST /api/setup/validate-openrouter-key`
- `POST /api/setup/validate-minimax-key`
- `GET /api/setup/openrouter-models`
- `GET /api/setup/mcp-config`
- `GET /api/setup/agents`

### Not real yet

- GitHub OAuth remains stubbed
- generic AI-key validation is stubbed
- HTMX pages currently do not wire these real endpoints into a complete interactive flow

## Proposed UX

## 1. HTMX Settings

### Structure

The HTMX `Settings` page should be broken into focused sections:

- Default agent
- OpenRouter
- MiniMax
- GitHub
- MCP

### Default agent section

This section becomes interactive.

Behavior:

- load current default agent and model from `GET /api/setup/settings`
- load detected agents from `GET /api/setup/agents`
- allow selecting a supported default agent
- allow selecting a model when the chosen agent exposes models
- persist updates via `PATCH /api/setup/settings`
- return a refreshed HTMX fragment with success or validation state

### OpenRouter section

This section should support a real connection/configuration flow using existing Rust endpoints where possible.

Behavior:

- show current detectable status based on agent detection and settings-derived state
- allow entering an OpenRouter API key
- validate it against `POST /api/setup/validate-openrouter-key`
- allow selecting a default OpenRouter model from the validated model list
- persist default agent/model selection through `PATCH /api/setup/settings`

Important constraint:

- if the Rust backend does not yet expose a direct HTMX-safe secret-save path for OpenRouter credentials, the UI must not claim the key is saved when it is not
- this slice may need either:
  - a small Rust-side credential-save route for HTMX, or
  - a clearly scoped validation-only step with honest messaging

The preferred implementation is adding the minimal server-side save path required to make the OpenRouter HTMX flow real.

### MiniMax section

MiniMax should follow the same pattern where backend support exists.

Behavior:

- input API key
- validate through `POST /api/setup/validate-minimax-key`
- if the Rust backend already has or can support a minimal secret-save path, persist it
- otherwise show validation-only state honestly

### GitHub section

GitHub remains visible, but must be explicitly framed as incomplete on the Rust side.

Behavior:

- show current backend status from `GET /api/setup/status`
- expose the GitHub area visually
- disable or gate the OAuth action with clear text, such as:
  - `GitHub OAuth is not yet active on the Rust HTMX flow`
- if the user triggers the action, route to a clear stub notice rather than a fake success path

This keeps discoverability without lying about capability.

### MCP section

The Settings page should include a concise MCP status card linking to `/htmx/mcp-setup`, but the real MCP configuration workflow lives on the dedicated page.

## 2. HTMX MCP Setup

The HTMX `MCP Setup` page should stop using hardcoded endpoint assumptions and instead fetch/render live server configuration.

Behavior:

- load MCP config from `GET /api/setup/mcp-config`
- render platform-specific config snippets from the returned `url` and `port`
- keep platform tabs
- add working copy buttons
- ensure all snippets are generated from live backend values

### Platform tabs

Tabs can remain:

- Claude Code
- Cursor
- VS Code
- Windsurf
- Codex CLI
- Gemini CLI

But the code snippets must be driven by the actual MCP URL returned by the Rust server, not a duplicated local assumption.

### Copy behavior

Copy buttons should use Alpine and clipboard APIs.

Behavior:

- click copy
- copy current tab’s snippet
- briefly show copied state

## Routing and Server Changes

## HTMX page handlers

Primary implementation target:

- `packages/server-rs/src/routes/htmx.rs`

This file should:

- fetch setup settings and detected agents
- fetch MCP config for rendering
- render real forms and fragments
- submit to real Rust routes or small new HTMX wrapper routes where needed

## Likely new HTMX wrapper routes

Recommended additions:

- HTMX settings fragment routes for partial updates
- HTMX post routes that wrap:
  - default-agent update
  - OpenRouter validate/connect
  - MiniMax validate/connect
- HTMX-friendly stub route or explicit disabled action for GitHub

Where possible, reuse existing `/api/setup/*` logic internally rather than duplicating it.

## Secrets and credential handling

This is the key boundary.

If HTMX `Settings` is to be truly integrated, then credential persistence cannot remain outside the Rust flow. The minimum acceptable path is:

- add a small Rust-side save mechanism for provider keys already supported by backend secrets storage
- reuse existing validation logic before saving
- return honest success/failure state to HTMX

If that save path is not implemented in this phase, then the HTMX page must explicitly say validation is possible but persistence is not yet supported. That is less desirable than implementing the minimal save path.

## Visual Direction

- preserve the HTMX shell visual language already established
- make settings sections smaller and more functional
- reduce placeholder copy
- every actionable card should have a real form or a real disabled state

For MCP:

- keep the existing simple tab layout
- prioritize useful snippet display over decorative framing

## Testing

### Route/render tests

- HTMX settings page renders current backend-backed defaults
- HTMX MCP page renders live config-derived snippets
- GitHub section renders visible-but-disabled/stubbed status

### Behavior tests

- default agent update flow
- OpenRouter validation flow
- MiniMax validation flow
- MCP copy/snippet rendering helpers
- GitHub stub action messaging

### Verification

- `cargo test htmx --manifest-path packages/server-rs/Cargo.toml`
- `cargo build --manifest-path packages/server-rs/Cargo.toml`

## Risks

### Credential persistence gap

If secrets save endpoints are missing for the HTMX flow, the Settings page can still become half-real. That needs to be addressed explicitly, not papered over.

### Drift from React

React setup flows may still be richer. This slice should prioritize correctness and real integration over one-to-one UI mimicry.

### GitHub confusion

Keeping GitHub visible while non-functional is acceptable only if the disabled/stub state is unmistakable.

## Recommendation

Implement HTMX `Settings` and `MCP Setup` only for capabilities the Rust backend truly supports today, and add the smallest necessary Rust-side save path for provider credentials if required. Keep GitHub visible, but clearly disabled or stub-marked until the backend becomes real.
