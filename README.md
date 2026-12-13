# Motion Engine

Open-source, AI-controllable professional motion design engine.

Motion Engine is a reusable creative engine that AI agents and applications can control through stable interfaces. It is not initially a desktop editor.

## Vision

Provide professional motion-design capabilities: scene composition, 2D and 3D graphics, keyframe animation, visual effects, compositing, audio, and rendering.

## Architecture

- **Rust Core** — portable scene data, 2D layers, transform animation, validation.
- **CPU 2D Renderer** — initial PNG frame rendering and FFmpeg-backed MP4 export for text, rectangles, and ellipses.
- **Python MCP Server** — exposes engine capabilities to Claude and other MCP-compatible agents.
- **Python SDK** — developer interface for automation and integrations.
- **REST API** — optional interface for external applications and agents.
- **Media integrations** — FFmpeg for media I/O and Blender for selected 3D workflows, respecting their respective licenses.

The engine is independent of any AI provider. Claude, GPT, Gemini, and other systems can use it through compatible adapters. The MCP server exposes local project creation, text/shape editing, transform and keyframe editing, validation, PNG preview, and MP4 rendering tools.

## Current implementation

- Versioned project data model (schema 0.2)
- Text and basic geometric shape layers
- 2D transforms: position, scale, rotation, opacity
- Scalar keyframe tracks with Linear, Ease In, Ease Out, and Ease In Out interpolation
- Timeline validation and transform evaluation
- Rust unit tests for interpolation, validation, and JSON serialization

Basic CPU frame rendering and local FFmpeg MP4 export are implemented. The MCP scene-editing bridge and single-frame preview workflow are now implemented in the prototype; end-to-end builds and CI verification are tracked separately.

## MVP target

1. Finalize the portable scene/project format.
2. Add shape and text rendering for preview.
3. Export a short video through a media backend.
4. Expose validated create/edit/preview/render operations through MCP.
5. Expand into advanced 2D, 3D, VFX, compositing, audio, and professional rendering.

## Repository layout

```text
crates/motion-core/   Rust scene and animation foundation
python/motion_mcp/    MCP integration
docs/                 Architecture, format, and roadmap
```

## License

The project license is intentionally not selected yet. We will choose it after reviewing the open-source and commercial distribution strategy.
