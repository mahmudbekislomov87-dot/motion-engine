# AI Provider Manager — Implementation Contract

## Current phase

The `motion-ai` crate provides provider configuration validation, task capability requirements, cost estimation, and deterministic route selection. It deliberately does not send network requests yet. The desktop application must connect credentials and settings to the operating system's secure credential store before a provider can be used.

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

## Provider protocol layer\n\nThe Rust crate now builds provider-specific request descriptions for Gemini, Anthropic Messages, and OpenAI-compatible chat-completions endpoints. Authentication is represented as request headers, not URL query parameters. Response parsing normalizes generated text and available input/output token counts. These builders do not send network traffic; the asynchronous HTTP transport, timeouts, cancellation, response-size limits, and live connection tests remain to be implemented.\n\nUnknown model pricing blocks routing until the user marks pricing as verified. Paid models also require explicit per-provider approval, and the default monthly budget in the desktop form is zero.\n\n## Next implementation steps

1. Add OS credential storage and provider settings commands to the Tauri application.
2. Build the provider settings UI with masked key entry, model selection, enable/disable, fallback, and spending controls.
3. Add provider-specific HTTP adapters with timeouts, bounded response sizes, cancellation, and safe error handling.
4. Normalize provider usage metadata and update the budget ledger only after successful responses.
5. Implement project-aware AI Director plans and a typed, validated edit-command protocol.
6. Add mock HTTP tests; never require paid API calls in CI.
