# Motion Engine

**Motion Engine is a professional motion-design studio with deeply integrated AI assistance.**

Our goal is to build a powerful creative application for 2D/3D motion graphics, animation, VFX, compositing, and video production. It is not an After Effects screen-for-screen clone. We want professional creative capability to be substantially easier to use because AI can understand a creator's intent and operate the real tools—while full manual control remains available.

## Product promise

Use the same professional studio in two complementary ways:
- **Direct control:** work with the timeline, layers, keyframes, effects, masks, compositing, cameras, materials, and render settings yourself.
- **AI Director:** describe the result you want in natural language; AI plans and performs validated edits using the same engine and project structure.

Move between AI-assisted and manual work at any time. AI-created elements remain editable in the project; users can inspect, refine, approve, reject, and undo changes.

Read the full [Product Vision](docs/PRODUCT_VISION.md) and [Roadmap](docs/ROADMAP.md).

## Product principles

- Professional depth is a core requirement; this is not a deliberately limited beginner editor.
- AI makes complex workflows easier; it does not remove advanced controls.
- AI and manual operations use the same project model and typed engine commands.
- AI is optional: the professional editor, project files, manual tools, preview, and local rendering remain usable with no provider configured, no API key, no network, or all AI features disabled.
- The editing engine and renderer do not depend on AI services; AI is an optional client of the engine, not the engine itself.
- Provider choice, routing, permissions, usage limits, and spending caps belong to the user.
- No silent switch to a paid provider and no unexpected paid requests.
- AI output must be editable project data, not only flattened video.
- MCP is an optional external-agent integration, not the main end-user application.

## Architecture

- **Rust Core** — portable scene/project data, animation, validation, and typed operations.
- **Renderer** — current CPU-first rendering and FFmpeg-backed media/export pipeline; future GPU backend planned.
- **Desktop Studio** — Tauri 2 + React/TypeScript application.
- **AI provider foundation** — provider-neutral Rust crate with model capability checks, task routing, estimated-cost calculation, budget enforcement, Tauri provider settings, and OS credential-vault integration. Gemini, Anthropic, and OpenAI-compatible request/response adapters use bounded asynchronous HTTP transport with timeouts, redirect protection, and spend reservations. The first AI Director workflow requests structured edit plans, validates them against the project schema, previews the proposed changes, and applies them only after explicit user approval.
- **Python MCP Server** — optional integration for Claude and other MCP-compatible agents.
- **Python SDK / REST API** — planned developer interfaces.
- **Media integrations** — FFmpeg for media I/O and optional Blender workflows, respecting their respective licenses.

No Motion Engine cloud server is required for the current local engine.

## Current implementation

The repository currently contains an early engine and desktop-editor foundation:

- Versioned project data model (schema 0.2)
- Text, rectangle, ellipse, still-image, video, and audio layer models
- 2D transforms, scalar keyframes, easing, and timed cubic Bezier motion paths
- Linear gradients and Normal, Multiply, Screen, Add, and Overlay blend modes
- Rectangle/ellipse alpha masks with inversion and feathered edges
- Gaussian blur, outer glow, colored drop shadows, and layer-referenced alpha/luma track mattes
- FFmpeg-backed video frame decoding and MP4 compositing
- Audio trims, speed, volume, fades, waveform peak analysis, and multi-track MP4 mixdown
- Sequential frame-by-frame CPU preview with bounded media/frame caches and batched video-frame prefetch
- Persistent multi-job render queue with progress, cancellation, reordering, restart recovery, and requeue from frame 1
- Draft, Standard, High, and Maximum H.264 export quality presets
- Rust and Python CI workflows

These are foundations, not complete professional-editor parity. The renderer is CPU-first. Persistent video decoder sessions, frame-accurate scrubbing, real-time audio preview, waveform caching, GPU acceleration, advanced typography, 3D, motion blur, particles, and a full production VFX pipeline remain incomplete.

## Desktop Studio status

The Tauri desktop application is in `apps/desktop/`. It currently provides native `.motionproj` open/save dialogs, Rust-side project validation, text/shape/image/video/audio layer workflows, transform and keyframe editing, undo/redo, media import, timeline scrubbing, CPU-rendered preview, and a persistent MP4 render queue.

Important limitations:
- Preview playback is render-bound, not guaranteed real-time playback.
- Audio is mixed into MP4 export but is not played in the preview.
- Video preview/export uses local FFmpeg; some workflows ask the user to select its executable.
- Rendering text requires a font file.
- The initial provider manager is implemented: provider/model settings, secure credential save/delete commands, capability-based routing, cost estimates, and provider-specific HTTP execution. The AI Director supports a bounded set of editable operations including text/shape creation, text/fill edits, blur/glow, transforms, keyframes, timing, masks, track mattes, and blend modes. Proposed changes are validated and previewed before explicit Apply; applied changes enter Undo history. The AI provider is optional and does not power the core editor. In-flight AI cancellation, mock-server connection tests, a unified command layer shared with manual editing, and broader effects/compositing/timeline operations remain planned.
- 3D, GPU acceleration, advanced tracking, and a full production VFX pipeline remain planned.
- CI and manual Windows end-to-end testing must be checked before calling the desktop app release-ready.

## Local development

```powershell
cd apps/desktop
npm install
npm run tauri dev
```

This requires the Rust toolchain and the Windows desktop build prerequisites for Tauri.

## Optional Claude Desktop MCP integration

The Python MCP integration exposes engine operations to compatible agents. It is an optional developer/agent interface, not the primary end-user experience.

A Windows x64 package has been built in GitHub Actions and passed a stdio smoke test. A GitHub Release and a real end-to-end Claude Desktop installation/render test are still required before the one-line installer can be considered ready.

## Repository layout

```text
crates/motion-core/      Rust scene and animation foundation
crates/motion-renderer/  CPU frame renderer and MP4 export
crates/motion-ai/        Provider configuration, HTTP adapters, routing, and budget policy
apps/desktop/            Tauri + React desktop studio
python/motion_mcp/       Optional MCP integration
packaging/windows/       Windows installer and setup documentation
python/tests/            MCP validation/path-safety tests
docs/                    Product vision, architecture, format, and roadmap
```

## License

The project license is intentionally not selected yet. It will be chosen after reviewing the open-source and commercial distribution strategy.
