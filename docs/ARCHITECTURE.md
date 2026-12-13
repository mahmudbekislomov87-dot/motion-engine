# Motion Engine Architecture

## Product boundary

Motion Engine is a standalone professional creative studio with deeply integrated but optional AI assistance. The desktop app, project model, and local renderer must not depend on Claude, GPT, Gemini, or any single model provider.

## High-level components

1. **Rust Core**
   - Versioned, portable project/scene data
   - Animation, timeline evaluation, and validation
   - Layer/effect/compositing systems
   - Typed project commands shared by manual editing and AI

2. **Motion AI (`crates/motion-ai`)**
   - Provider-neutral provider/model configuration
   - Per-model capability declarations and task-aware routing
   - Integer micro-USD cost estimates and monthly budget checks
   - Paid-request approval and explicit fallback eligibility
   - No API credentials in serialized provider configuration
   - Provider HTTP adapters and AI Director execution are planned next

3. **Desktop Studio (Tauri + React)**
   - Full manual professional editor and integrated AI Director
   - Provider settings and credential-management UI
   - OS credential-vault integration for API keys
   - Project lifecycle, command dispatch, undo/redo, media, and render queue

4. **MCP Server (Python)**
   - Optional tools for MCP-compatible agents
   - Structured inputs/outputs and validation
   - Not the primary end-user interface

5. **Python SDK / REST API**
   - Optional developer interfaces around the same project schema and command layer

6. **Media backends**
   - FFmpeg: media probing, codecs, muxing, and audio/video I/O
   - Blender: optional integration for selected 3D workflows
   - Native render pipeline: long-term control over motion-design-specific rendering

## AI provider data flow

User task -> task capability requirements -> provider/model router -> budget and consent checks -> provider adapter -> validated structured response -> typed project commands -> preview/review/apply -> project history -> renderer.

The provider router does not execute a request itself. The future request executor must re-check credential presence, user permission, model capability, and budget immediately before network transmission. Fallback requests must be explicitly permitted and must not repeat non-idempotent operations.

## Provider security contract

- Provider settings JSON contains endpoint/model metadata only, never API keys.
- API keys are stored using the operating-system credential vault.
- Custom remote endpoints must use HTTPS; HTTP is allowed only for loopback development endpoints.
- Credentials must never be written to project files, source control, ordinary logs, or crash reports.
- Clearly disclose when project/media context leaves the device.
- No paid provider fallback without explicit user permission.
- Provider price metadata is an estimate; actual billing is controlled by the provider.

## Current 2D project model

A project contains one composition. A composition has dimensions, frame rate, duration, and an ordered list of layers. Each layer has an active time interval, visual properties, a base transform, and optional transform animation tracks.

Animated channels currently include x/y position, horizontal/vertical scale, rotation, and opacity. The Rust core validates projects before a renderer should consume them. Rendering remains a separate subsystem.

## Engineering principles

- Keep core logic independent from UI and AI vendors.
- Prefer deterministic, inspectable project files.
- Separate scene description from rendering implementation.
- Use non-destructive editing and undo/recovery.
- Treat model output, imported media, endpoints, and plugin inputs as untrusted.
- Test project validation, routing policy, budget enforcement, and timeline behavior.
- Do not require live paid provider calls in CI.
