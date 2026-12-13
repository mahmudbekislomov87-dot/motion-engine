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
- [ ] Add project file read/write helpers and schema examples

## Milestone 2 — First rendered output
- [x] Add a simple CPU 2D frame renderer
- [x] Render text and rectangle/ellipse layers
- [x] Sample frames at composition FPS
- [x] Export MP4 through local FFmpeg CLI
- [ ] Add render progress and structured error reporting
- [ ] Add a preview image command and more renderer tests

## Milestone 3 — Agent control
- [ ] Connect Python MCP server to the Rust core
- [ ] Add tools to create projects and layers
- [ ] Add tools to set keyframes and evaluate previews
- [ ] Add render tool with safe output-path handling
- [ ] Test end-to-end from Claude

## Milestone 4 — Advanced 2D, compositing, and VFX
- [ ] Bezier motion paths
- [ ] Masks and blend modes
- [ ] Advanced typography controls
- [ ] Render graph and compositing
- [ ] Blur, glow, color adjustments, and particles

## Milestone 5 — 3D and production readiness
- [ ] 3D scene interchange, cameras, lights, and materials
- [ ] Optional Blender integration
- [ ] Python SDK and REST API
- [ ] Plugin interface and performance profiling
- [ ] Security review and package distribution

Cloud rendering and a desktop UI are later products, not prerequisites for the first MVP.
