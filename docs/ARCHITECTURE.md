# Motion Engine Architecture

## Product boundary

The first deliverable is an open-source engine and agent interface, not a desktop application. The engine must not depend on Claude, GPT, Gemini, or any single model provider.

## High-level components

1. **Rust Core**
   - Versioned, portable project/scene data
   - Text and geometric 2D layers
   - Transform properties and keyframe tracks
   - Timeline evaluation and validation
   - Later: render graph, compositing, effects, GPU execution

2. **MCP Server (Python)**
   - Exposes carefully scoped tools to MCP-compatible agents
   - Uses structured inputs and outputs
   - Validates requests before changing project files
   - Requires explicit user approval for destructive operations and costly remote rendering

3. **Python SDK**
   - Higher-level project creation and automation
   - Reuses the same project schema and engine operations

4. **REST API**
   - Optional service interface for non-MCP clients
   - Not required for the first local MVP

5. **Media backends**
   - FFmpeg: media probing, codecs, muxing, and audio/video I/O
   - Blender: optional integration for 3D scene authoring/rendering
   - Native render pipeline: long-term control over motion-design-specific rendering

## Current 2D project model

A project contains one composition. A composition has dimensions, frame rate, duration, and an ordered list of layers. Each layer has an active time interval, visual properties, a base transform, and optional transform animation tracks.

Animated channels currently include:
- x and y position
- horizontal and vertical scale
- rotation in degrees
- opacity from 0.0 to 1.0

Keyframes are time-ordered samples. The interpolation mode stored on a keyframe controls the segment from that keyframe to the next. Values before the first and after the last keyframe hold the nearest endpoint. A channel with no keyframes uses its base transform value.

The Rust core validates projects before a renderer should consume them. Rendering remains a separate subsystem.

## Data flow

AI agent -> MCP tool call -> schema validation -> engine operation -> project/scene data -> renderer -> output artifact.

The AI provider is replaceable. The project format and engine API are the stable contract.

## MVP vertical slice

- Create a project with a composition.
- Add text and shape layers.
- Animate transform channels with keyframes.
- Validate and save a portable project file.
- Render a basic preview.
- Expose these operations through MCP and test them from Claude.

## Engineering principles

- Keep core logic independent from UI and AI vendors.
- Prefer deterministic, inspectable project files.
- Separate scene description from rendering implementation.
- Use non-destructive editing where practical.
- Test project validation and timeline behavior.
- Treat third-party tools and codecs as optional integrations with their own licenses.
