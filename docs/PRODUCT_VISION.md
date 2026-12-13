# Motion Engine — Product Vision

## Product definition

Motion Engine is an approachable, AI-assisted creative studio for motion design, animation, compositing, and video production.

It is **not an After Effects clone**. Its goal is to make high-quality motion design understandable and practical for people who have never studied a professional editor, while preserving enough depth for experienced creators.

The product should make the user's creative intent the starting point—not the software's internal terminology.

## Product promise

A first-time user should be able to describe or choose what they want, get a strong editable result, understand the next useful action, and export without having to learn a complex editing workflow first.

Experienced users must still be able to inspect and control the underlying project in detail.

## Non-negotiable principles

1. **Intent before tools.** Start from outcomes such as “animate this title”, “make this photo move”, or “create a product intro”, not from a wall of technical controls.
2. **Simple by default, deep on demand.** Keep frequent, task-relevant controls visible. Reveal specialist controls in a clear, reversible way. Never remove capability merely to make the interface look simple.
3. **AI is optional, not mandatory.** Every core editing workflow must remain usable manually. No account, cloud service, or AI provider should be required to open, edit, save, or render a project.
4. **AI proposes; the user decides.** AI-generated edits must be previewable, explainable, editable, and reversible. Destructive or costly actions require explicit confirmation.
5. **Editable outcomes.** AI should create ordinary project objects, layers, keyframes, effects, and media references—not flatten every result into an opaque video.
6. **Sensible defaults.** Choose useful starting values and presets so users do not need to understand technical parameters before making progress.
7. **Progressive learning.** Teach controls in context, at the moment they become useful. Avoid forcing users through long tutorials before they can create something.
8. **Honest feedback.** Show what is rendering, what is incomplete, what failed, and what quality or performance trade-offs are active.
9. **Local-first foundation.** Projects and core editing/rendering should work locally. Remote AI and cloud rendering are optional integrations.
10. **Performance for real hardware.** Design previews, caching, proxies, and rendering for ordinary computers as well as powerful workstations.

## Experience model

### Create mode (default)

For first-time and casual users:
- Start with a goal, template, imported media, or a plain-language instruction.
- Offer a small number of clear next steps.
- Use visual controls, direct manipulation, and task-specific presets.
- Explain unfamiliar terms in plain language.
- Keep advanced controls out of the way, but make their location discoverable.
- Show a live or clearly labeled preview of the expected result.

### Studio mode

For users who want direct control:
- Expose the full timeline, layer stack, keyframes, effects, masks, compositing, and detailed properties.
- Preserve deterministic, editable project data.
- Support precise numeric controls, shortcuts, and repeatable workflows.
- Allow users to switch back to Create mode without losing work.

Create mode and Studio mode are two views over the same project and engine—not separate editors or incompatible file formats.

## AI interaction contract

- AI can interpret natural-language goals, suggest a plan, create or modify project elements, and explain its changes.
- Before applying a multi-step change, show a concise plan and the affected elements.
- Provide Apply, edit/refine, and Cancel choices; support undo after application.
- Do not silently switch to a paid provider, exceed a user-defined budget, or make an external request without the required permission.
- Provider credentials must never be committed to the repository or stored in project files.
- Validate every AI-produced action against the same project schema and command rules as manual edits.
- Treat media, prompts, imported project content, and model output as untrusted input.

## UX rules

- One primary action per task view.
- Show essential controls first; put genuinely occasional controls in a clearly named “More settings” or task-specific advanced section.
- Keep disclosure shallow and reversible; do not bury common actions because they are technically complex.
- Prefer direct manipulation and meaningful visual feedback over requiring users to memorize parameter names.
- Use plain-language labels; show technical terminology as supporting detail where useful.
- Make errors actionable: explain what happened, what can be done, and whether user work is safe.
- Do not make the Create mode a crippled demo. Its common workflows must produce real editable projects.

## Quality gates

A feature is not “done” merely because its code exists. It should meet these checks:
- The primary workflow works end to end.
- Inputs are validated and failures are handled.
- Undo/redo or another safe recovery path exists where appropriate.
- The UI communicates progress and state.
- The feature has automated tests where practical and a documented manual test path.
- It works without an AI provider unless the feature is explicitly an AI integration.
- Documentation describes current limitations honestly.

## Success measures

Measure product quality by:
- Time from first launch to first successful exported result.
- Percentage of new users who complete a simple motion-design task without external instruction.
- Number of decisions and unexplained technical terms in common workflows.
- How easily a user can refine an AI result manually.
- Export reliability, preview responsiveness, and project recovery.
- Whether advanced users can reach precise controls without obstructing beginners.

## Scope boundary

The long-term ambition includes advanced 2D/3D motion design, VFX, compositing, audio, and extensibility. Do not chase feature count at the expense of the core promise: **make creation feel obvious, keep the result editable, and reveal complexity only when it is useful.**
