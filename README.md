# Motion Engine

**Motion Engine is an approachable, AI-assisted motion-design studio.** It is designed for people who want to create polished animation and video without first learning a complex professional editor—while still offering deeper controls when they are needed.

It is **not an After Effects clone**. The product goal is to make motion design feel obvious: start from what you want to create, get a strong editable result, and reveal technical complexity only when it becomes useful.

## Product promise

A first-time user should be able to describe or choose a goal, create a polished result, understand how to refine it, and export it without studying a professional editing workflow first.

Experienced creators should still have access to precise timeline, layer, keyframe, effects, compositing, and rendering controls.

Read the full [Product Vision](docs/PRODUCT_VISION.md) and [Roadmap](docs/ROADMAP.md).

## Experience model

- **Create mode (default):** goal-based workflows, templates, plain-language instructions, visual controls, sensible defaults, and contextual help.
- **Studio mode:** detailed timeline, layers, keyframes, effects, masks, compositing, and precise properties.
- Both modes operate on the **same editable project**. Switching modes must never flatten or discard work.
- AI is optional. Manual editing, project saving, and local rendering must remain useful without an AI account or cloud server.
- AI proposes changes; users review, apply, refine, or reject them. Applied changes remain editable and undoable.

The interface follows progressive disclosure: common actions stay visible, while genuinely specialist controls remain easy to discover when needed. Complexity is deferred, not removed.

## Architecture

- **Rust Core** — portable scene data, layers, animation, validation, and command model.
- **Renderer** — CPU-first rendering and FFmpeg-backed media/export pipeline, with room for a future GPU backend.
- **Desktop Studio** — Tauri 2 + React/TypeScript application.
- **AI Provider adapters** — planned provider-independent integrations with explicit permissions, limits, and spending controls.
- **Python MCP Server** — optional integration for Claude and other MCP-compatible agents; not required for normal app use.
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

These are implementation foundations, not a claim of complete professional-editor parity. The renderer is still CPU-first. Persistent video decoder sessions, frame-accurate scrubbing, real-time audio preview, waveform caching, GPU acceleration, advanced typography, 3D, motion blur, particles, and a full production VFX pipeline remain incomplete.

## Desktop Studio status

The Tauri desktop application is in `apps/desktop/`. It currently provides native `.motionproj` open/save dialogs, Rust-side project validation, text/shape/image/video/audio layer workflows, transform and keyframe editing, undo/redo, media import, timeline scrubbing, CPU-rendered preview, and a persistent MP4 render queue.

Important limitations:
- Preview playback is render-bound, not guaranteed real-time playback.
- Audio is mixed into MP4 export but is not played in the preview.
- Video preview/export uses local FFmpeg; some workflows ask the user to select its executable.
- Rendering text requires a font file.
- The AI provider manager and AI edit-plan/apply workflow are not implemented yet.
- The current interface is an early Studio-oriented foundation; the planned Create mode and shared Create/Studio experience still need to be built and usability-tested.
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
apps/desktop/            Tauri + React desktop studio
python/motion_mcp/       Optional MCP integration
packaging/windows/       Windows installer and setup documentation
python/tests/            MCP validation/path-safety tests
docs/                    Product vision, architecture, format, and roadmap
```

## License

The project license is intentionally not selected yet. It will be chosen after reviewing the open-source and commercial distribution strategy.
