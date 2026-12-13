# Motion Engine — Product Vision

## Product definition

Motion Engine is a **professional motion-design, animation, VFX, compositing, and video-production studio with deeply integrated AI assistance**.

The ambition is not to reproduce After Effects screen-for-screen. It is to build a powerful creative system that can compete in professional capability while being substantially easier to operate because users can delegate complex workflows to AI.

The product must not be simplified into a limited beginner editor. Professional depth is a core requirement. AI makes that depth more accessible; it does not replace or remove it.

## Product promise

A creator can work in either of two ways at any time:
- **Direct control:** use the full professional toolset, timeline, layers, parameters, effects, compositing, cameras, and render controls.
- **AI-directed creation:** describe an intended result in natural language and let an AI assistant construct or modify the project using the same underlying professional tools.

The user can move freely between these approaches inside one application and one editable project.

## Core principles

1. **Professional capability first.** Build a serious creative engine for 2D/3D motion graphics, animation, VFX, compositing, audio, and production rendering.
2. **AI is deeply integrated.** AI should understand project structure and operate real engine capabilities—not merely give tutorials or generate flattened video files.
3. **Direct control always remains.** Every important AI-created element must be inspectable and editable manually. All professional tools remain available without AI. The editor, project format, renderer, timeline, effects, compositing, media pipeline, and export must not depend on an AI provider being configured or reachable.
4. **One project, two ways to work.** AI-directed and manual workflows operate on the same scene graph, timeline, assets, effects, and project format.
5. **AI proposes and executes with permission.** Users can inspect plans and changes, approve them, refine them, or undo them. High-impact, destructive, external, or paid actions require appropriate confirmation.
6. **Provider independence.** Support multiple AI providers and models through adapters. Users choose providers, models, routing rules, and limits. No silent paid fallback.
7. **No mandatory cloud dependency.** Project editing and local rendering should work without a Motion Engine account, cloud server, or AI subscription. Remote AI is an optional capability. The core application must remain fully useful when every AI integration is disabled, offline, rate-limited, or unavailable.
8. **Professional output, not opaque output.** AI should create editable scenes, objects, keyframes, materials, effects, masks, and compositions—not only a final flattened render.
9. **Usability through intelligence.** The application becomes easier to use because AI can interpret intent, configure complex tools, diagnose problems, and automate repetitive work—not because professional controls are removed.
10. **Reliable and transparent operation.** Show progress, resource use, render state, provider usage, errors, and quality trade-offs clearly.

## Interaction model

### Unified professional workspace

The main application is a complete professional studio:
- Composition and scene viewer
- Timeline, layers, tracks, keyframes, and graph editing
- Object, transform, camera, lighting, and material controls
- Effects, masks, compositing, and render graph
- Media and asset management
- Audio and video workflows
- Render queue, export profiles, and diagnostics
- AI Director integrated into the workspace

The AI assistant is not a separate simplified editor. It works on the active project and can reference selected layers, timeline ranges, assets, effects, and scene context.

### AI Director

Users can request outcomes in natural language, for example:
- “Create a polished 3D product reveal with a slow camera orbit and soft studio lighting.”
- “Make this title enter with a spring motion, then settle precisely on the beat.”
- “Track this subject and add a subtle glow that follows it.”
- “Optimize this composition for a vertical social video without cropping the logo.”

The AI should:
1. Understand the project and the user's goal.
2. Identify required assets, tools, and operations.
3. Produce a structured plan with relevant settings and expected changes.
4. Ask for clarification or permission when necessary.
5. Execute validated engine commands.
6. Show the result and explain important changes.
7. Keep every generated element editable and undoable.

For safe, explicitly authorized low-risk workflows, users may enable faster execution. The application must still respect configured permissions, budgets, and undo/recovery safeguards.

### Manual professional workflow

Every AI-operated capability should have a corresponding direct-control path where practical. Users must be able to create, inspect, adjust, and render projects without an AI provider. Advanced controls are not hidden behind an AI-only interface.

## AI provider and spending contract

- Provider adapters should support multiple services and compatible endpoints.
- API keys must be stored securely on the user's device and must never be committed to source control, logs, or project files.
- Users choose which providers/models are enabled and what tasks each may handle.
- Routing and fallback rules must be visible and user-configurable.
- Never silently switch to a paid provider, make a paid request, or exceed a configured limit.
- Show estimated or known usage/cost where provider data makes that possible; distinguish estimates from actual charges.
- AI-generated commands and imported content are untrusted. Validate every action against engine schemas, permissions, and path-safety rules.

## Architecture implications

- The project model must represent professional editable content and remain deterministic and versioned.
- The editing engine, project model, renderer, media handling, and export pipeline must have no runtime dependency on AI crates, provider credentials, or remote services. AI integrations sit above the engine and call its public typed operations.
- Manual UI actions and AI-generated edits should converge on the same validated command layer. The command layer must be usable without initializing an AI provider.
- Provider adapters are optional plugins/integrations. Removing or breaking one provider must not affect opening, editing, saving, previewing, or rendering a project.
- AI should operate through a typed, validated command/API layer shared with manual UI operations.
- Renderer architecture should allow CPU fallback and future GPU acceleration.
- 2D, 3D, compositing, media, and audio systems should be modular and testable.
- MCP, SDKs, and APIs are integrations around the product—not substitutes for the native desktop studio.
- No single AI provider should be a hard dependency of the engine.

## Quality gates

A feature is not complete merely because code exists. It should have:
- A working end-to-end workflow.
- Validation and safe error handling.
- Undo/recovery for meaningful project changes.
- Clear progress and state reporting.
- Automated tests where practical and documented manual test steps.
- A usable manual path when it is a core creative capability.
- Honest documentation of current limitations and hardware requirements.

## Success measures

- Professional quality and range of editable results.
- Time and number of steps needed to achieve a complex creative goal.
- How reliably AI can operate the real project without corrupting it.
- How easily users can refine AI-created work manually.
- Preview responsiveness, render reliability, and project recovery.
- Provider choice, transparent spending, and absence of unexpected paid usage.

## Scope boundary

The long-term scope includes advanced 2D and 3D motion graphics, VFX, tracking, compositing, audio, production rendering, and extensibility. Do not trade away professional depth for a superficially simple interface. **The differentiator is professional power made easier to use through AI, with full manual control always available.**
