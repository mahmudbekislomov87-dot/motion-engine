# Motion Engine Studio — Product and Desktop Architecture

Status: proposed product architecture, 2026-12-13.

## Product principle

Motion Engine Studio is a standalone desktop motion-design application. AI is an optional production assistant inside the editor, not the application itself and not a replacement for the editor. A user can create, inspect, edit, save, preview, and render projects without connecting any AI provider.

The target user should not need to master a complex editing workflow before producing useful work. AI should automate the difficult first draft and repetitive operations; the user must retain direct, visual control over every editable result.

## User experience

1. Create a project or import media.
2. Describe the desired result in natural language, or choose a guided workflow.
3. The AI analyzes available media and proposes an editable project: sequence, cuts, layers, timing, titles, transitions, motion, effects, and audio placement where supported.
4. Show a preview and a human-readable change summary before applying substantial edits.
5. The user can accept, reject, undo, or refine any change. Every generated element remains editable in the timeline and inspector.
6. Export locally through the rendering engine.

The editor must never make an AI-generated result a flattened, uneditable final composition by default.

## Application architecture

- **Desktop shell:** Tauri 2, with a TypeScript/React UI. Keep the UI responsive and the installed application lightweight.
- **Editor UI:** media bin, composition viewer, timeline, layer list, property inspector, effects controls, render queue, and optional AI assistant panel.
- **Rust application services:** project lifecycle, command dispatch, undo/redo history, media indexing, render-job management, and provider-independent AI orchestration.
- **Motion Core:** existing Rust scene/project model. It remains the authoritative project schema and validation layer.
- **Renderer:** existing Rust CPU renderer as the first backend. Define a renderer interface so future GPU and specialized render backends can be added without rewriting the editor.
- **AI provider adapters:** separate adapters for each supported provider. They return structured proposals/commands, not arbitrary executable code.
- **MCP integration:** optional adapter for external assistants such as Claude Desktop. MCP is not the core application and is not required for normal use.

## Multi-provider AI system

### Provider manager

Users may add multiple provider connections and multiple model endpoints. Each connection stores:
- provider and endpoint identity;
- model identifier;
- API credential reference;
- supported capabilities (text, vision, long-context, structured output, etc.);
- user-defined priority;
- optional per-provider spending/usage ceiling;
- enabled/disabled state.

Do not assume every model supports image/video input, tool calling, structured output, or the same context size. Capabilities must be discovered/configured per model and checked before routing a task.

### Task-aware router

The router selects a model based on:
1. task requirements and model capabilities;
2. user's explicit priority;
3. configured budget and usage limits;
4. provider availability and recent errors;
5. estimated latency and cost where available.

If a provider returns a rate-limit/quota error, the router may try the next compatible provider automatically, subject to the user's fallback policy. If the next provider would incur a charge and the user has not enabled paid fallback, ask before sending the request. Never silently switch to a paid provider.

A fallback must preserve the task context and project state. It must not blindly repeat non-idempotent operations. AI output is validated against the project schema and a safe command allowlist before any project mutation.

### Credential and privacy rules

- API keys belong to the user and are sent only to the selected provider.
- Store secrets using the operating system credential store where possible; never commit keys to project files, logs, crash reports, or source control.
- Do not require a Motion Engine cloud account or server for local editing and rendering.
- Clearly disclose when media or prompts will leave the device for a provider request.
- Offer a local-only mode that disables remote AI calls.
- Do not claim that user-supplied API keys provide free inference; each provider's quotas and billing are independent.

## Editing model and safety

- All edits are represented as typed, validated project commands.
- Commands support preview/dry-run where practical.
- Undo/redo is mandatory for both manual and AI-originated edits.
- Large AI changes are presented as a proposal with a change summary before commit.
- Preserve original imported media; edits are non-destructive.
- Autosave and crash recovery protect project state.
- Version the project schema and provide migrations.

## First desktop milestone

Build a minimal, real desktop shell before attempting a large feature set:
1. Tauri desktop window and application navigation.
2. Open/create/save a Motion Engine project.
3. Composition viewer connected to the existing preview renderer.
4. Layer list and basic property inspector.
5. Timeline with time ruler, playhead, and existing keyframe tracks.
6. Render/export action with progress and clear errors.
7. Provider settings screen and a provider-neutral adapter interface (initially one provider adapter, then add others).
8. AI proposal workflow: prompt -> structured proposal -> validation -> preview/approval -> editable project commands -> undo.

The first milestone is a functional editor foundation, not a claim of After Effects parity.

## Delivery roadmap

- **Stage A — Desktop foundation:** Tauri shell, project open/save, viewer, layer list, inspector, timeline.
- **Stage B — Manual editing:** robust selection, transforms, keyframes, effects controls, undo/redo, autosave.
- **Stage C — AI editing assistant:** task planning, structured project proposals, safe command application, media-aware workflows.
- **Stage D — Provider ecosystem:** multiple API providers, task-aware routing, quotas, user-defined priorities, explicit paid-fallback controls.
- **Stage E — Professional media workflow:** audio, video tracks, transitions, typography, color, proxies, render queue, GPU backend.
- **Stage F — Advanced graphics:** deeper compositing, particles, 3D integration, VFX, plugin SDK.

## Constraints and non-goals for the first release

- No mandatory cloud backend.
- No single-provider lock-in.
- No arbitrary code execution from model responses.
- No silent paid API fallback.
- No promise of full professional-editor parity in the first milestone.
- Existing CPU renderer is a starting backend, not the final performance solution.
- Heavy 3D and advanced VFX are later stages; prioritize a stable 2D/video editing foundation first.

## Current repository baseline

The repository already contains a Rust motion-core crate, a CPU renderer crate, and a Python MCP server. Existing project/layer/keyframe/effect functionality should be reused and exposed through stable application commands. Keep the MCP server working as an optional integration while the standalone desktop application becomes the primary product.
