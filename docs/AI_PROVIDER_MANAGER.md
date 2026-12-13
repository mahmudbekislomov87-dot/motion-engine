# AI Provider Manager — Implementation Contract

## Current phase

The `motion-ai` crate provides provider configuration validation, task capability requirements, cost estimation, deterministic route selection, and provider-specific request/response protocol builders. The Tauri desktop app provides provider settings and stores API keys in the operating system's credential vault. No HTTP request is sent yet.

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
- The router does not itself perform fallback requests. The future request executor must re-check permissions and budget immediately before each network request.

Provider prices and reported usage are user-configurable/response-derived data, not live billing guarantees. Actual billing remains controlled by the provider.

## Provider protocol layer

The Rust crate builds and sends provider-specific requests for Gemini, Anthropic Messages, and OpenAI-compatible chat-completions endpoints. Authentication is represented as request headers, not URL query parameters. The asynchronous HTTP client uses a 15-second connection timeout, a 60-second overall timeout, disables redirects, and caps response bodies at 4 MiB before JSON parsing. Response parsing normalizes generated text and available input/output token counts. In-flight cancellation and mock-server connection tests remain outstanding.

Unknown model pricing blocks routing until the user marks pricing as verified. Paid models also require explicit per-provider approval, and the default monthly budget in the desktop form is zero.\n\n## Desktop AI Director (initial advisory phase)

The desktop AI Director sends a user prompt together with composition dimensions, frame rate, duration, layer summaries, and the selected layer's basic properties. It displays the provider's response and reports estimated cost/usage. This first phase is advisory only: it does not modify the project or execute editor commands. The user must press Send to transmit data to the configured provider. Automatic paid fallback is not performed.

Before transmission, the desktop command reserves the estimated cost in the provider's monthly spend ledger. If the request fails, it releases the reservation. On success, it reconciles the reservation with provider-reported token counts when available; missing token counts are estimated from the request. Provider settings writes share the same lock so editing settings cannot overwrite an in-flight reservation.

## Next implementation steps

1. Add explicit cancellation controls for in-flight AI requests and mock HTTP server tests.
2. Improve token estimation and expose a detailed per-provider usage ledger/reset period.
3. Expand project context and structured AI Director plans.
4. Add a typed, validated edit-command protocol with preview/review/apply and undo support.
