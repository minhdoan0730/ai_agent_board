# HTMX Task Creation Parity Design

## Summary

The HTMX board currently falls short of the native React board in the task-creation flow. React provides a modal dialog with task description, coding agent selection, model selection, create-vs-create-and-start actions, and drawer follow-through. HTMX currently provides only an inline form with no provider or model control and no Kanban quick-add flow.

This design brings the HTMX board to parity for task creation while preserving the existing Rust backend, HTMX routing, and Alpine.js interaction model.

## Goals

- Replace the inline HTMX board form with a modal task-creation flow.
- Match React task-creation behavior closely enough that users can switch between the React and HTMX board without losing core functionality.
- Allow users to choose from all supported providers, not just installed ones.
- Surface disabled providers with clear reasons and setup paths.
- Add column-level quick-add buttons on the Kanban board.
- Let column quick-add carry workflow intent, not just open the same modal neutrally.
- Preserve backend lifecycle rules instead of forcing invalid task states.

## Non-Goals

- Forcing tasks directly into arbitrary statuses like `review` or `done` at creation time.
- Rebuilding the entire React provider-management UI inside the HTMX modal.
- Introducing a second frontend framework beyond HTMX and Alpine.js.
- Replacing the full diff, drawer, or settings flows in this design. Those remain separate parity tracks.

## Current React Behavior

Native React task creation currently supports:

- modal dialog presentation
- task description input
- agent selection
- model selection
- `Create task`
- `Create and execute`
- remembering the last selected agent/model
- opening the task drawer after create-and-start

Reference:
- `packages/dashboard/src/features/tasks/components/create-task-dialog.tsx`

## Proposed UX

### Board-level create

The board should not use a large dashboard-style create panel. Instead, it should use a slim utility bar above the Kanban board.

Utility bar:

- left side: current repo name only
- right side: elegant smaller `New Task` action

The repo switcher that already exists on the board remains the main cross-repo navigation/filtering control. The utility bar only needs to show the currently active repo for orientation.

Clicking `New Task` opens an Alpine-driven modal instead of expanding an inline panel.

The modal includes:

- task description textarea
- provider/agent selector
- model selector
- contextual helper text
- `Cancel`
- `Create task`
- `Create and start`

The modal should stay visually close to the React dialog:

- centered in the viewport
- fixed max width
- capped max height
- internal scrolling only inside the modal body
- compact spacing so the full action area remains visible on common laptop heights

### Provider selection

The provider selector should show only providers that are actually usable from the Rust-side signals today.

The earlier idea of showing disabled providers with setup hints is intentionally deferred. At the moment, HTMX `Settings` and `MCP` are not integrated deeply enough to justify discoverability UI that implies a working setup flow.

For this slice:

- show usable providers only
- remove the separate `Provider availability` section
- keep setup discoverability in the dedicated HTMX `Settings` and `MCP Setup` routes instead

This keeps the modal focused and avoids fake parity.

### Model selection

When the selected provider has discovered models, the modal shows a model dropdown.

When the provider is enabled but has no discovered models, the modal shows a non-blocking message explaining that the backend default model will be used if supported, or that model discovery is unavailable for this provider.

If no usable providers exist, the modal should render a concise blocking message rather than a broken selector.

### Provider branding

Provider selection should not be plain boring text. Add lightweight branding treatment next to provider names:

- `Claude Code`: small amber/orange mark
- `Codex`: small green mark
- `Gemini`: small blue mark
- `GitHub Copilot`: small neutral/dark mark
- `OpenRouter`: small indigo mark
- `MiniMax`: small rose mark

This should be implemented as lightweight inline badges or icon dots, not heavy image assets, unless suitable assets already exist in-repo.

### Quick add in Kanban columns

Kanban columns gain `Quick add` actions only where they make semantic sense:

- `To Do`
- `In Progress`

No quick-add button is shown for:

- `In Review`
- `Done`
- `Failed`
- `Canceled`

Quick-add opens the same modal, but with column intent attached.

## Intent Mapping

Column quick-add carries workflow intent without violating backend lifecycle rules.

### `To Do`

- default action: `Create task`
- creates draft task

### `In Progress`

- default action: `Create and start`
- creates draft task and immediately triggers the existing start flow

This preserves consistency with the current task lifecycle and avoids invalid state creation.

## Data Sources

The HTMX modal should derive data from the same backend truth the React app uses where possible.

### Repository context

- current selected board repo remains the repository context

### Defaults

- default agent/provider from settings
- default model from settings when applicable

### Remembered last choice

HTMX stores the last selected provider and model in browser local storage, mirroring the practical behavior of the React path.

Priority order:

1. last explicit HTMX selection
2. backend default settings
3. first enabled provider

### Provider availability

The HTMX route should render a provider catalog view model with:

- provider id
- display name
- available/disabled state
- disabled reason
- discovered models
- preferred setup link

This should be assembled server-side from existing Rust setup, settings, secret, and environment signals rather than duplicated in Alpine.

## Server Behavior

## Create endpoints

The HTMX create flow must accept:

- `repository_id`
- `user_input`
- optional `agent_type`
- optional `agent_model`
- optional creation intent

Recommended implementation:

- keep `POST /htmx/tasks` for create-draft behavior
- add a separate HTMX path for create-and-start, or accept an explicit form field that branches server-side

The intent should remain coarse:

- `draft`
- `start`

Column identity may affect default button labeling and copy, but backend behavior should remain mapped to these two safe intents.

### Validation

The server must reject:

- missing repository
- empty task input
- disabled or unsupported provider selections
- inconsistent model selection for a provider

Client-side checks improve UX, but server-side validation remains authoritative.

### Post-submit behavior

#### Create task

- create draft task
- refresh board shell
- close modal

#### Create and start

- create draft task
- trigger the same start path already used by drawer actions
- refresh board shell
- open drawer automatically for the created task

This preserves one execution path for task startup.

## HTMX and Alpine Responsibilities

### Alpine

Alpine should own:

- modal open/close state
- currently selected provider
- currently selected model
- quick-add intent
- local storage persistence for last selection
- open-drawer state after create-and-start

### HTMX

HTMX should own:

- server-rendered modal body and provider catalog markup
- form submission
- board refresh after create
- drawer fragment loading for immediate-start cases
- validation responses

## Route and Template Changes

Likely route additions or changes:

- board page renders modal shell instead of inline form
- new HTMX modal fragment endpoint if the modal body is loaded lazily
- `POST /htmx/tasks` updated to accept provider/model fields
- optional `POST /htmx/tasks/start-immediately` or intent-aware variant

Primary implementation target:

- `packages/server-rs/src/routes/htmx.rs`

Secondary references:

- `packages/dashboard/src/features/tasks/components/create-task-dialog.tsx`
- `packages/dashboard/src/features/setup/components/agent-selector.tsx`
- existing setup/settings Rust services

## Visual and Interaction Requirements

- Modal should visually match the existing HTMX board shell and stay close to React spacing and hierarchy.
- Provider rows should be scannable and explicit about enabled vs disabled state.
- Quick-add buttons should be subtle secondary actions in column headers, not the dominant board CTA.
- The main `New Task` button remains the primary entrypoint.
- Modal must work on desktop and mobile widths.

## Testing

### Route/render tests

- modal markup rendered on board page
- provider catalog includes enabled and disabled options
- model selector reacts to provider data
- quick-add buttons present only on actionable columns

### Behavior tests

- create draft with explicit provider/model
- create-and-start from modal
- quick-add from `In Progress` maps to start intent
- quick-add from `To Do` maps to draft intent
- disabled provider cannot be submitted
- drawer opens after create-and-start

### Regression checks

- board still refreshes correctly after task creation
- existing drawer action flows still work
- selected repo context is preserved

## Risks

### Modal complexity

An oversized modal will feel worse than the current inline form. The implementation must optimize for usable viewport height before adding visual density.

### Intent confusion

If quick-add labels imply literal status creation, users may expect impossible state transitions. Copy should clearly describe action intent, not fake column placement.

## Recommendation

Implement the compact modal and quick-add flow first, and keep backend intent mapping limited to `draft` and `start`. Defer disabled-provider discovery UX until HTMX `Settings` and `MCP` have real integration depth.
