# Roadmap

The roadmap builds a professional motion-design studio whose foundation is an independent professional editing engine. AI is an optional interface to that engine, never its prerequisite. AI and manual editing must operate on the same editable project and the same engine capabilities.

Status marks indicate code currently present in the repository; they do not imply complete end-to-end validation or professional production readiness.

## Milestone 0 — Product and repository foundation

- [x] Create repository and initial architecture
- [x] Add Rust workspace and core crate
- [x] Add Python MCP server scaffold
- [x] Establish product direction: professional creative capability with AI-assisted operation and full manual control
- [ ] Select and document project license after review
- [ ] Define performance and visual-quality benchmarks

## Milestone 1 — Core project, animation, and rendering foundation

- [x] Define portable, versioned project data structures
- [x] Add text and geometric shape layer types
- [x] Add 2D transforms and scalar keyframe tracks
- [x] Add Linear, Ease In, Ease Out, and Ease In Out interpolation
- [x] Validate composition, layer timing, colors, transforms, and keyframes
- [x] Add unit tests for interpolation, validation, and JSON round-tripping
- [x] Add CPU 2D frame renderer and PNG preview
- [x] Render text and rectangle/ellipse layers
- [x] Add portable still-image layer model and rendering
- [x] Export MP4 through local FFmpeg CLI
- [x] Add frame-based render progress and structured error reporting
- [ ] Expand renderer tests for edge cases and visual correctness

## Milestone 2 — Desktop studio and media timeline

- [x] Tauri 2 + React/TypeScript desktop editor foundation
- [x] Native project open/save and Rust-side validation
- [x] Timeline layer selection, transform inspector, and keyframe editing
- [x] Undo/redo project history
- [x] Portable project media library with import and removal
- [x] Still-image timeline layers and preview/export
- [x] Initial video clip layer model, source offset, playback rate, transform animation, and FFmpeg compositing
- [x] Optional ffprobe metadata and aspect-ratio-preserving video auto-fit
- [x] Audio clip model with trims, speed, volume, and fades
- [x] Multi-track audio mixdown during MP4 export
- [x] Audio waveform peak analysis and timeline display
- [x] Sequential frame-by-frame CPU preview with bounded media/frame caches
- [x] Batched FFmpeg video-frame prefetch
- [x] Persistent multi-job render queue with progress, cancellation, and reordering
- [x] Restore queued jobs after restart and requeue interrupted jobs from frame 1
- [x] Draft, Standard, High and Maximum H.264 export quality presets
- [ ] Frame-accurate scrubbing and visual trim handles
- [ ] Waveform caching, real-time audio playback, and audio scrubbing
- [ ] Persistent decoder sessions and responsive preview improvements
- [ ] Automatic media/font/FFmpeg discovery and clear diagnostics
- [ ] Complete Windows desktop CI and manual end-to-end verification

## Milestone 3 — Professional 2D motion-design workflow

- [ ] Professional timeline: track grouping, parenting, precompositions, markers, snapping, trimming, and time remapping
- [ ] Graph editor with Bezier handles, velocity controls, and animation presets
- [ ] Advanced typography, text-on-path, text animators, and variable-font support
- [ ] Shape layers, vector paths, path operators, and reusable shape systems
- [ ] Professional masks, mattes, blend modes, and nested compositing graphs
- [ ] Motion blur, color correction, particles, distortions, and expanded effect stack
- [ ] Expressions/procedural animation with sandboxing and validation
- [ ] Reusable presets, templates, and asset libraries

## Milestone 4 — AI Provider Manager and AI Director

- [x] Provider-independent Rust crate and typed provider/model configuration
- [x] Provider settings UI for Gemini, Anthropic, and OpenAI-compatible endpoint metadata
- [x] Secure local credential storage through the OS credential vault; secrets are not stored in project files or settings JSON
- [x] Model capability registry and task-based route selection
- [x] User-controlled priority, fallback eligibility, per-provider monthly budget, and cost estimation
- [x] Explicit paid-request approval gate; routing blocks unknown model pricing until verified
- [x] Gemini, Anthropic Messages, and OpenAI-compatible request payload builders
- [x] Normalize generated text and provider-reported token usage metadata
- [x] Asynchronous provider HTTP transport with 15-second connect / 60-second request timeouts, redirects disabled, and a 4 MiB response cap
- [x] Reserve estimated spend before request; reconcile provider-reported token usage and release reservations on failure
- [ ] Explicit cancellation controls for in-flight AI requests and mock-server connection tests
- [x] Initial AI Director prompt includes composition settings, layer summaries, and selected-layer context
- [x] Broader project-aware context: timeline ranges, animation tracks, effect stacks, asset metadata, and render-queue state (without local output paths)
- [x] Natural-language brief to versioned structured edit-plan response (bounded first operation set)
- [x] Provider-independent typed project command API for text/shape layer creation, transform, fill, timing, effects, blend modes, keyframes, masks, track mattes, gradients, shadows, and layer deletion; manual inspector edits, text/shape sizing, and transform-keyframe creation use it
- [x] Atomic batch command endpoint and core transaction for multi-property edits with one undoable commit
- [x] Route the complete current AI edit-plan operation set through the same typed command API (creation, transforms, timing, fills, effects, keyframes, masks, mattes, gradients, shadows, and blend modes)
- [ ] Add an AI-disabled integration test proving project open/edit/save/preview/render paths do not initialize or contact providers
- [x] Validate AI edit plans (text/shape creation, timing, fill, blur/glow, transforms, keyframes, geometric alpha masks, track mattes, gradients, drop shadows, and blend modes) against project schema and render a proposed frame before applying
- [x] Review/apply/reject bounded AI edit plans; applied changes enter project undo history
- [ ] Refine an existing plan conversationally and compare successive revisions
- [x] Undoable AI plan application with a human-readable change summary and selection of the last affected layer by stable layer ID
- [ ] Expand AI operation coverage across effects, masks, compositing, media, and timeline systems
- [ ] AI-assisted layout, animation, effects, tracking, compositing, and troubleshooting

## Milestone 5 — 3D scene and motion graphics

- [ ] 3D scene graph, transforms, cameras, lights, and materials
- [ ] Mesh and asset import with a documented interchange strategy
- [ ] Keyframed camera and object animation
- [ ] 3D text and procedural geometry
- [ ] 2D/3D compositing and render passes
- [ ] Optional Blender integration for selected advanced workflows
- [ ] AI-assisted scene blocking, lighting, camera setup, and animation

## Milestone 6 — VFX, tracking, and advanced compositing

- [ ] Planar and point tracking
- [ ] Rotoscoping/masking assistance with editable results
- [ ] Keying and matte refinement
- [ ] Particle and procedural simulation systems
- [ ] Advanced color pipeline and grading tools
- [ ] Depth, optical-flow, and motion-analysis tools where feasible
- [ ] Layered compositing graph with diagnostics and caching

## Milestone 7 — Performance and production rendering

- [ ] Profile preview, decoding, compositing, and export on low/mid/high-end hardware
- [ ] Proxy media, preview quality controls, and background caching
- [ ] Design GPU renderer behind a stable renderer interface
- [ ] GPU acceleration with CPU fallback
- [ ] Render farm/distributed rendering exploration (optional, not required)
- [ ] Color management, image sequences, alpha export, and professional codecs
- [ ] Render diagnostics, crash recovery, and automated visual regression suite

## Milestone 8 — Extensibility, APIs, and release

- [ ] Plugin interface and documented extension SDK
- [ ] Python SDK and REST API
- [ ] Keep MCP as an optional integration for external agents
- [ ] Security review of plugins, expressions, media paths, and AI command execution
- [ ] Full install/update/migration/uninstall tests
- [ ] Accessibility, keyboard navigation, and workspace customization
- [ ] Publish supported-feature matrix and known limitations
- [ ] Choose and publish repository license after review

## Product constraints

- Professional capabilities must remain accessible through direct manual controls.
- The professional editing engine is the primary product; AI is an optional interface. Core editing, project files, preview, and local rendering do not require an AI provider.
- No provider SDK, API key, network connection, or AI account may be required to launch the studio or use manual editing.
- AI and manual workflows operate on the same project model and engine.
- AI creates editable project elements, not only flattened output.
- No silent paid provider fallback or unexpected API spending.
- Local rendering remains supported; cloud services are optional.
- Do not mark a milestone complete based only on code being committed; require tests and end-to-end validation.
