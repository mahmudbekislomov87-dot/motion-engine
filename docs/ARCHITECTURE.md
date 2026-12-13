# Motion Engine Architecture

## Product boundary

The first deliverable is an open-source engine and agent interface, not a desktop application. The engine must not depend on Claude, GPT, Gemini, or any single model provider.

## High-level components

1. **Rust Core**
   - Portable project/scene data model
   - Layer and composition model
   - Timeline and keyframe evaluation
   - Validation and deterministic operations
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
   - FFmpeg: media probing, codecs, muxing, audio/video I/O
   - Blender: optional integration for 3D scene authoring/rendering
   - Native render pipeline: long-term control over motion-design-specific rendering

## Data flow

AI agent -> MCP tool call -> schema validation -> engine operation -> project/scene data -> renderer -> output artifact.

The AI provider is replaceable. The project format and engine API are the stable contract.

## MVP vertical slice

- Create a project with a composition.
- Add a text layer.
- Define a simple transform animation.
- Validate and save a portable project file.
- Render a basic preview.
- Expose these operations through MCP and test them from Claude.

## Engineering principles

- Keep core logic independent from UI and AI vendors.
- Prefer deterministic, inspectable project files.
- Separate scene description from rendering implementation.
- Use non-destructive editing where practical.
- Add automated tests for project validation and timeline behavior.
- Treat third-party tools and codecs as optional integrations with their own licenses.
