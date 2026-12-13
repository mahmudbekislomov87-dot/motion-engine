# Roadmap

The roadmap prioritizes the product promise: a beginner can create a polished, editable motion-design result without first learning a professional editor. Advanced capability remains available through the Studio experience.

Status marks describe repository implementation, not a claim that a feature has passed full end-to-end product testing.

## Milestone 0 — Product and repository foundation

- [x] Create repository and initial architecture
- [x] Add Rust workspace and core crate
- [x] Add Python MCP server scaffold
- [x] Establish the product direction: approachable creation first, professional depth on demand
- [ ] Select and document project license after review
- [ ] Define measurable first-time-user usability tests

## Milestone 1 — Core project and rendering foundation

- [x] Define portable, versioned project data structures
- [x] Add text and geometric shape layer types
- [x] Add 2D transform properties and scalar keyframe tracks
- [x] Add Linear, Ease In, Ease Out, and Ease In Out interpolation
- [x] Validate composition, layer timing, colors, transforms, and keyframes
- [x] Evaluate a layer transform at a timeline time
- [x] Add unit tests for interpolation, validation, and JSON round-tripping
- [x] Add project JSON read/write helpers and an example project
- [x] Add CPU 2D frame renderer and PNG preview
- [x] Render text and rectangle/ellipse layers
- [x] Add portable still-image layer model and rendering
- [x] Export MP4 through local FFmpeg CLI
- [x] Add frame-based render progress and structured error reporting
- [ ] Expand renderer tests for edge cases and visual correctness

## Milestone 2 — Desktop Studio and usable editing loop

- [x] Tauri 2 + React/TypeScript desktop editor foundation
- [x] Native project open/save and Rust-side validation
- [x] Timeline layer selection, transform inspector, and keyframe editing
- [x] Undo/redo project history
- [x] Portable project media library with import and removal
- [x] Place still images on the timeline with transform animation and preview/export
- [x] Add initial video clip layer model, source offset, playback rate, transform animation, and FFmpeg frame compositing
- [x] Probe optional video dimensions/duration with ffprobe and auto-fit video layers
- [x] Add audio clip layer model with source trims, speed, volume, and fades
- [x] Mix multiple audio clips into MP4 exports through FFmpeg
- [x] Generate audio waveform peak data and display it in timeline clips
- [x] Add sequential frame-by-frame preview playback and bounded media/frame caches
- [x] Add three-frame batched FFmpeg image2pipe prefetch for sequential video preview
- [x] Add persistent multi-job render queue with progress, cancellation, and reordering
- [x] Restore queued jobs after restart and requeue interrupted jobs from frame 1
- [x] Add Draft, Standard, High and Maximum H.264 encoding quality presets
- [ ] Add frame-accurate scrubbing and visual trim handles
- [ ] Add waveform caching, real-time audio playback, and audio scrubbing
- [ ] Keep FFmpeg decoder processes alive across batches and improve preview responsiveness
- [ ] Remove avoidable technical setup from common preview/export workflows (font and FFmpeg discovery, clear setup guidance)
- [ ] Complete Windows desktop CI and manual end-to-end verification on a real Windows machine

## Milestone 3 — Create mode: make the first result effortless

- [ ] Design Create mode around outcomes, templates, and imported media—not technical panels
- [ ] Add first-run welcome flow with a skip option and a “make your first animation” path
- [ ] Add guided creation recipes: animated title, photo motion, logo reveal, social clip, simple explainer
- [ ] Add task-specific presets with sensible defaults and editable results
- [ ] Add direct-manipulation controls for common motion (move, scale, rotate, fade, timing)
- [ ] Add contextual plain-language help and non-blocking tips
- [ ] Add a visible route from every simplified control to its detailed Studio equivalent
- [ ] Test common tasks with users who have never used a professional editor

## Milestone 4 — AI Director and safe automation

- [ ] Add provider-independent AI interface and multi-provider manager
- [ ] Support user-configured providers/models without requiring any provider
- [ ] Add explicit permissions, per-provider usage limits, and spending caps
- [ ] Never silently fall back to a paid provider or exceed the configured budget
- [ ] Convert natural-language goals into a structured, reviewable edit plan
- [ ] Show affected layers, timing, and effects before applying multi-step changes
- [ ] Apply validated project actions with undo/redo support
- [ ] Allow users to refine, reject, or manually edit AI suggestions
- [ ] Add AI-assisted scene layout, motion presets, captions, and timing suggestions
- [ ] Add mock-provider tests; never require live paid API calls in CI

## Milestone 5 — Professional depth without beginner friction

- [x] Cubic Bezier motion paths with timed, continuous segments
- [x] Local-space rectangle and ellipse alpha masks with inversion and feathering
- [x] Normal, Multiply, Screen, Add, and Overlay layer blend modes
- [x] Linear gradients on rectangle and ellipse shapes
- [x] Per-layer Gaussian blur, additive outer glow, and colored drop shadows
- [x] Layer-referenced alpha, inverted alpha, luma, and inverted luma track mattes
- [ ] Visual Graph Editor with understandable handles and useful defaults
- [ ] Advanced typography controls
- [ ] Nested render/compositing graph and dependency visualization
- [ ] Color adjustments, particles, motion blur, and richer effects
- [ ] Frame-accurate timeline editing and advanced keyframe tools
- [ ] Keyboard shortcuts and customizable workspaces

## Milestone 6 — Performance and production workflow

- [ ] Profile preview, decoding, compositing, and export on low- and mid-range hardware
- [ ] Add proxy media and configurable preview quality
- [ ] Add persistent decoder sessions and smarter frame caching
- [ ] Design a GPU renderer behind a stable renderer interface
- [ ] Add GPU acceleration where it improves real workloads, with CPU fallback
- [ ] Improve render cancellation, recovery, diagnostics, and export presets
- [ ] Add automated visual regression tests for representative projects

## Milestone 7 — 3D, VFX, and extensibility

- [ ] 3D scene model, cameras, lights, and materials
- [ ] Optional Blender integration for selected workflows
- [ ] Particles, tracking, advanced compositing, and production VFX
- [ ] Plugin interface and documented extension SDK
- [ ] Python SDK and REST API
- [ ] Security review and package distribution

## Milestone 8 — Reliability and release

- [ ] Unify project validation so Rust remains the authoritative schema implementation
- [ ] Verify complete MCP workflows with Claude and other compatible agents
- [ ] Full Windows install, update, project migration, and uninstall tests
- [ ] Accessibility and keyboard navigation review
- [ ] Test project portability and recovery after crashes
- [ ] Publish supported-feature matrix and known limitations
- [ ] Choose and publish repository license after legal and distribution review

## Product constraints

- The desktop editor must remain useful without AI or a cloud account.
- MCP is an optional integration, not the primary product interface.
- Create mode and Studio mode must edit the same underlying project format.
- AI actions must produce editable project data and remain reviewable/reversible.
- Local rendering remains supported; cloud rendering is optional.
- Do not mark milestones complete based only on code being committed. Require tests and an end-to-end workflow.

