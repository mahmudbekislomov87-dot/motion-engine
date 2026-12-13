# AI Provider Manager — Implementation Contract

## Architectural boundary

The professional editing engine is independent of this provider manager. The desktop application must launch and support manual project editing, saving, preview, and local rendering when no provider is configured, when all providers are disabled, or when the network is unavailable. The provider manager is an optional service used only when the user explicitly invokes an AI feature. Provider failures must never block or roll back unrelated manual editing.

AI plans are translated into validated project edits; they do not own the project model or renderer. Manual and AI edits should ultimately use the same typed command layer.

## Current phase

The `motion-ai` crate provides provider configuration validation, task capability requirements, cost estimation, deterministic route selection, and provider-specific request/response adapters. The Tauri desktop app stores API keys in the operating system's credential vault and can send explicitly approved provider requests. The initial AI Director now requests a structured edit plan, validates it against the current project schema, previews its changes, and applies it only after explicit user approval.

## Supported provider families

- Gemini
- Anthropic
- OpenAI-compatible endpoints (including compatible self-hosted/local endpoints)

A provider family is not a promise that every model has the same capabilities. Each configured model declares whether it supports text, vision, structured output, tool use, and long context. Routing checks those capabilities before selecting a model.

## Configuration and security

Provider configuration is versioned and contains only non-secret metadata. API keys must never be placed in project files, source control, logs, crash reports, or ordinary JSON settings. The desktop credential adapter stores them in the operating system credential store and keeps only a boolean credential-presence flag in the provider configuration.

Custom endpoints must use HTTPS, except loopback HTTP endpoints for local development. URLs containing embedded username/password credentials are rejected.

## Routing and spending policy

- Lower priority numbers are preferred.
- The router selects only enabled providers and enabled models.
- Required model capabilities must match the task.
- A provider without a saved credential is not routable.
- Paid requests require explicit user approval for that provider.
- The estimated request cost is computed from configured per-million-token prices using integer micro-USD arithmetic.
- Routing is blocked until the user explicitly verifies pricing for the exact model; unknown pricing is never treated as free.
- The request is blocked if the estimate would exceed the configured monthly budget.
- Fallback candidates are returned only when the provider's fallback switch is enabled.
- The router does not automatically perform fallback requests. The current request executor uses the selected provider only; no silent paid fallback occurs.

Provider prices and reported usage are user-configurable/response-derived data, not live billing guarantees. Actual billing remains controlled by the provider.

## Provider protocol layer

The Rust crate builds and sends provider-specific requests for Gemini, Anthropic Messages, and OpenAI-compatible chat-completions endpoints. Authentication is represented as request headers, not URL query parameters. The asynchronous HTTP client uses a 15-second connection timeout, a 60-second overall timeout, disables redirects, and caps response bodies at 4 MiB before JSON parsing. Response parsing normalizes generated text and available input/output token counts. In-flight cancellation and mock-server connection tests remain outstanding.

Unknown model pricing blocks routing until the user marks pricing as verified. Paid models also require explicit per-provider approval, and the default monthly budget in the desktop form is zero.

## Desktop AI Director (first structured-edit phase)

The desktop AI Director sends a user prompt with composition settings, timeline ranges, transform/keyframe tracks, effect values, media-asset metadata, and render-queue status. Local render output paths are deliberately excluded from the context. It asks the provider for a versioned JSON edit plan. The bounded operation set currently includes text and geometric shape creation, text/fill edits, blur/glow, transforms, keyframes, timing, geometric masks, track mattes, and blend modes. This workflow is optional and must not be required for manual editing or rendering. Operation counts, identifiers, color formats, numeric ranges, layer compatibility, and the final project schema are validated before a preview is returned. A Rust-side preview command parses the plan, rejects unsupported operations, invalid colors, unknown layer IDs, duplicate IDs, invalid timing, non-finite values, and invalid project data, then returns a proposed project snapshot and change summary. The UI presents the summary and proposed changes with explicit Apply and Reject actions. Apply records the entire project change in the existing undo history. The user must press Send to transmit context to the configured provider and separately approve the plan before it modifies the project. Automatic paid fallback is not performed.

Before transmission, the desktop command reserves the estimated cost in the provider's monthly spend ledger. If the request fails, it releases the reservation. On success, it reconciles the reservation with provider-reported token counts when available; missing token counts are estimated from the request. Provider settings writes share the same lock so editing settings cannot overwrite an in-flight reservation.

## Next implementation steps

1. Add explicit cancellation controls for in-flight AI requests and mock HTTP server tests.
2. Improve token estimation and expose a detailed per-provider usage ledger/reset period.
3. Expand project context and structured AI Director plans.
4. Expand the validated edit-command protocol and unify it with the manual editor command layer.
