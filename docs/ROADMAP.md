# Roadmap

## Milestone 0 — Repository foundation
- [x] Create repository and initial architecture
- [x] Add Rust workspace and core crate
- [x] Add Python MCP server scaffold
- [ ] Select and document project license after review

## Milestone 1 — 2D scene and animation foundation
- [x] Define portable project data structures
- [x] Add text and geometric shape layer types
- [x] Add 2D transform properties
- [x] Add scalar keyframe tracks
- [x] Add Linear, Ease In, Ease Out, and Ease In Out interpolation
- [x] Validate composition, layer timing, colors, transforms, and keyframes
- [x] Evaluate a layer transform at a timeline time
- [x] Add unit tests for interpolation, validation, and JSON round-tripping
- [x] Add project JSON read/write helpers and an example project

## Milestone 2 — First rendered output
- [x] Add a simple CPU 2D frame renderer
- [x] Render text and rectangle/ellipse layers
- [x] Add portable still-image layer model and validation
- [x] Render imported still-image layers in PNG preview and MP4 export
- [x] Cache decoded image assets across export frames
- [x] Sample frames at composition FPS
- [x] Export MP4 through local FFmpeg CLI
- [x] Add a single-frame PNG preview command
- [x] Add frame-based render progress and structured error reporting
- [ ] Expand renderer tests for edge cases and visual correctness

## Milestone 3 — Agent control
- [ ] Unify Python project validation with the Rust core (avoid schema drift)
- [x] Add MCP tools to create projects and text/shape layers
- [x] Add MCP tools to set transforms and keyframes
- [x] Add MCP tools to remove and reorder layers
- [x] Add MCP project validation and single-frame preview tools
- [x] Add MP4 render tool with workspace-restricted paths
- [x] Add Python CI and MCP validation/path-safety tests
- [ ] Verify the complete workflow inside Claude using a local MCP connection

## Milestone 4 — Advanced 2D, compositing, and VFX
- [x] Cubic Bezier motion paths with timed, continuous segments
- [x] Local-space rectangle and ellipse alpha masks with inversion
- [x] Feathered mask edges with smooth alpha transitions for text and shape layers
- [x] Normal, Multiply, Screen, Add, and Overlay layer blend modes
- [x] Linear gradients on rectangle and ellipse shape layers
- [ ] Advanced typography controls
- [ ] Render graph and compositing
- [x] Per-layer Gaussian blur with alpha-safe compositing
- [x] Basic per-layer additive outer glow
- [x] Per-layer colored drop shadows with offset and blur controls
- [x] Layer-referenced alpha, inverted alpha, luma, and inverted luma track mattes
- [ ] Color adjustments and particles

## Milestone 5 — 3D and production readiness
- [ ] 3D scene interchange, cameras, lights, and materials
- [ ] Optional Blender integration
- [ ] Python SDK and REST API
- [ ] Plugin interface and performance profiling
- [ ] Security review and package distribution

## Milestone 6 — Desktop Studio and media timeline
- [x] Tauri 2 + React/TypeScript desktop editor foundation
- [x] Native project open/save and Rust-side validation
- [x] Timeline layer selection, transform inspector, and keyframe editing
- [x] Portable project media library with import and removal
- [x] Place still images on the timeline with transform animation and preview/export
- [x] Add initial video clip layer model, source offset, playback rate, transform animation, and FFmpeg frame compositing
- [x] Probe optional video dimensions/duration with ffprobe and auto-fit video layers to composition bounds
- [x] Add audio clip layer model with source trims, speed, volume, fades, and safe asset paths
- [x] Mix multiple audio clips into MP4 exports through FFmpeg
- [x] Generate audio waveform peak data and display it in timeline clips
- [x] Add bounded decoded still-image and video-frame caching across preview requests
- [ ] Add frame-accurate scrubbing and visual trim handles
- [ ] Add waveform caching, real-time audio playback, and audio scrubbing
- [x] Add sequential frame-by-frame preview playback and a bounded in-memory frame cache
- [x] Add three-frame batched FFmpeg image2pipe prefetch for sequential video preview
- [ ] Keep FFmpeg decoder processes alive across batches and add real-time playback/render caching
- [x] Add sequential multi-job render queue with per-job progress and cancellation
- [x] Reorder queued jobs and remove completed/failed/cancelled jobs
- [x] Persist queue requests beside the project and restore waiting jobs after reopening
- [x] Detect active jobs interrupted by app shutdown and provide one-click requeue from frame 1 (mid-render resume is not supported)
- [x] Add Draft, Standard, High and Maximum H.264 encoding quality presets
- [ ] Add multi-provider AI manager with explicit approval and spending limits

Cloud rendering remains optional; the desktop application should remain usable locally without an AI provider.
