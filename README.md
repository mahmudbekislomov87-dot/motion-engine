# Motion Engine

Open-source, AI-assisted professional motion design engine and standalone desktop studio.

Motion Engine combines a provider-independent creative engine with **Motion Engine Studio**, a desktop editor where AI automates complex workflows while users retain direct control over every editable project element. MCP remains an optional integration for external agents.

## Vision

Provide professional motion-design capabilities: scene composition, 2D and 3D graphics, keyframe animation, visual effects, compositing, audio, and rendering.

## Architecture

- **Rust Core** — portable scene data, 2D layers, transform animation, validation.
- **CPU 2D Renderer** — initial PNG frame rendering and FFmpeg-backed MP4 export for text, rectangles, and ellipses.
- **Desktop Studio (in development)** — Tauri 2 + React/TypeScript desktop application, designed around a visual editor and optional multi-provider AI assistant.
- **Python MCP Server** — exposes engine capabilities to Claude and other MCP-compatible agents as an optional integration.
- **Python SDK** — planned developer interface for automation and integrations.
- **REST API** — planned interface for external applications and agents.
- **Media integrations** — FFmpeg for media I/O and Blender for selected 3D workflows, respecting their respective licenses.

The engine is independent of any AI provider. Claude, GPT, Gemini, and other systems can use it through compatible adapters.

## Current implementation

- Versioned project data model (schema 0.2)
- Text, rectangle, and ellipse layers
- Portable still-image layers with project-relative asset paths, transforms, keyframes, and CPU compositing
- Video clip layer model with project-relative sources, optional ffprobe metadata (dimensions and duration), aspect-ratio-preserving auto-fit, source-in offset, playback rate, transform animation, FFmpeg frame decoding, and MP4 compositing
- Audio clip layers with safe project-relative sources, source trims, playback rate, volume, fade-in/fade-out, and FFmpeg multi-track mixing during MP4 export
- FFmpeg-generated audio waveform peak analysis displayed in the desktop timeline
- Persistent multi-job render queue with per-job progress, cancellation, queued-job reordering/removal, and automatic sequential execution
- Four H.264 export quality presets (Draft, Standard, High, Maximum) with explicit CRF/preset mappings
- Persistent queue manifests alongside the project; queued work can be restored after restart, while a job interrupted mid-render is marked and must be manually requeued
- Interrupted-export detection: if the app closes during a job, selecting the same output path offers a restart from frame 1; mid-render resume is not supported
- Sequential frame-by-frame composition preview playback with a shared eight-entry / 128 MiB bounded decoded-media cache for still images and video frames
- 2D transforms: position, scale, rotation, opacity
- Scalar keyframe tracks with Linear, Ease In, Ease Out, and Ease In Out interpolation
- Timed cubic Bezier motion paths for text and shape layers, with continuous multi-segment curves
- Composition layer ordering
- Optional linear gradients for rectangle and ellipse shapes
- Normal, Multiply, Screen, Add, and Overlay compositing modes for text and shape layers
- Local-space rectangle and ellipse alpha masks with inverted modes and adjustable feathered alpha edges
- Per-layer Gaussian blur with premultiplied-alpha filtering and compositing
- Per-layer additive outer glow generated from the layer alpha silhouette
- Per-layer colored drop shadows with independent X/Y offsets and Gaussian blur
- Layer-referenced alpha, inverted alpha, luma, and inverted luma track mattes; matte source layers are hidden from final output
- Project validation and atomic JSON writes in the MCP layer
- MCP tools for project creation, layer editing, transform/keyframe changes, Bezier paths, blend modes, alpha masks, Gaussian blur, glow, drop shadows, track mattes, validation, PNG preview, and MP4 export
- Workspace-restricted file paths and explicit overwrite controls
- Rust and Python CI workflows

The renderer is an early CPU-based 2D prototype with still-image layer decoding (PNG, JPEG, WebP, BMP, GIF and TIFF). It is not yet a full professional editor or an After Effects replacement. Video decoding is currently a CPU/FFmpeg prototype that starts a decoder for each requested composition frame; persistent video decoder sessions, efficient scrubbing, real-time audio playback, audio waveform caching, nested track matte dependencies, motion blur, GPU acceleration, radial gradients, advanced typography, 3D, and a full professional VFX pipeline are not implemented yet. The complete Claude-local-MCP workflow has not yet been manually verified.

## Desktop Studio status

The Tauri 2 + React/TypeScript application is in `apps/desktop/`. It includes native `.motionproj` open/save dialogs, Rust-side project validation, text, rectangle and imported still-image layer creation, editable transform fields (position, scale, rotation, opacity), transform keyframe creation at the current playhead time, visible timeline keyframe markers, per-keyframe easing selection (linear/ease-in/ease-out/ease-in-out), keyframe deletion and playhead navigation, layer text editing/deletion, undo/redo history, timeline scrubbing, editable layer in/out points, duration-aware timeline clips and transport controls, and a CPU-rendered PNG frame displayed in the composition viewer. It also has a persistent local MP4 render queue: multiple jobs (up to 25 queued/running) can be enqueued, reordered while waiting, cancelled, and removed after completion. Jobs run sequentially. The project must be saved before queueing so the queue manifest can be stored beside it. Each export can use Draft, Standard, High or Maximum H.264 encoding quality. Queued jobs are restored after reopening the project. If the application closes during an active render, that job is marked interrupted and can be requeued from frame 1 with one action (mid-render resume is not supported). Queueing requires a saved project and is capped at 25 waiting/active jobs. The viewer asks the user to select a TTF/OTF font for rendering. The layer inspector also exposes shape width/height, text font size, fill color, and per-layer blur/glow radius controls. The media panel imports image, video, audio, and font files in batches, copies them into a sibling `<project-name>.assets/` folder, records a portable relative-path manifest that is reloaded when the project is opened, and supports removing imported assets from the project library. When `ffprobe` is available on PATH during import, video metadata (dimensions and duration) is recorded; video layers then auto-fit without stretching and default to the source duration. Metadata probing is optional, so import still works without ffprobe. The timeline transport supports sequential CPU-rendered preview playback with a bounded decoded-media cache for still images and video frames, plus in-flight request deduplication. It is render-bound rather than guaranteed real-time playback; audio is not played during preview. These are early foundations, not a complete editor: still images and video clips can be placed as visual timeline layers and rendered in previews and MP4 exports (video previews require selecting FFmpeg); audio clips can be placed on the timeline, adjusted in/out points, source offset, speed, volume and fades, analyzed into waveform peaks, and mixed into MP4 exports. Real-time audio playback, waveform caching, audio scrubbing, and visual trim handles are still incomplete, as are the provider manager and AI action workflow. Windows CI checks the frontend build and Tauri crate.

The intended local development entry point is:

```powershell
cd apps/desktop
npm install
npm run tauri dev
```

This requires the Rust toolchain and the Windows desktop build prerequisites for Tauri. No Motion Engine cloud server is required.

## Claude Desktop installation (Windows x64)

A packaged local MCP app is being prepared so end users do not need to clone
the repository or install Python/Rust. The Windows release workflow builds a
self-contained MCP server bundle and includes the native renderer. Once a
GitHub Release contains the package, the one-time installer can download it
and add a `motion-engine` entry to Claude Desktop:

```powershell
irm https://raw.githubusercontent.com/mahmudbekislomov87-dot/motion-engine/main/packaging/windows/install.ps1 | iex
```

Restart Claude Desktop after installation. The installer preserves other MCP
server entries. The engine and renderer run locally; there is no required
Motion Engine cloud server.

**Current packaging status (2026-12-13):** the Windows x64 package was built
successfully in GitHub Actions, and its frozen MCP executable passed the stdio
smoke test (initialization and required-tool discovery). The ZIP is available
as a workflow artifact for this run, but no GitHub Release has been published
yet, so the one-line installer cannot download a release asset yet. A real
Claude Desktop installation and end-to-end visual render on a user's Windows
machine are still unverified. MP4 export currently requires FFmpeg on the
user's PATH, and rendering requires a font file in the Motion Engine workspace.

## Development priorities

1. Unify project validation so Rust remains the authoritative schema implementation.
2. Verify the complete MCP workflow from Claude.
3. Add path tangent controls, path-following orientation, and richer animation controls.
4. Expand compositing with nested track matte graphs, advanced blend modes, color effects, and particles.
5. Expand into 3D, audio, and production rendering.

## Repository layout

```text
crates/motion-core/      Rust scene and animation foundation
crates/motion-renderer/  CPU frame renderer and MP4 export
python/motion_mcp/       MCP integration
packaging/windows/       Windows installer and setup documentation
python/tests/            MCP validation and safety tests
docs/                    Architecture, format, and roadmap
```

## License

The project license is intentionally not selected yet. We will choose it after reviewing the open-source and commercial distribution strategy.
