# DR-002 Separate friendly Rust errors from diagnostic reports

- Status: Accepted
- Date: 2026-12-11

## What is the decision?

Use one generic, string-oriented error report in the Rust service. A report
carries an internal message, a chain of operation context, the original source
error when one exists, and a backtrace for failures that need investigation.
A parser can originate a report with a short message and a source location.
An I/O error keeps its original error object and gains context such as
“read the Drawing overview.” Preserve the report as it travels through
`Result` and `?`. Capture the backtrace once, where the failure first becomes
a diagnostic report, and retain it across async and blocking task boundaries.

Provide a lazy `Result::with_context(|| ...)` extension that takes a closure
returning a value convertible to `String`. The closure
runs only on failure. If the error is already a report, add context to that
report and preserve its backtrace. Otherwise wrap the original source and
capture a backtrace at the point where context is added.

```rust
let markdown = fs::read_to_string(&path)
    .with_context(|| format!("read the overview for tree {tree_id}"))?;
```

At the HTTP boundary, choose a status and an explicitly authored public
message. A shared response adapter emits JSON with an `error` string and a
`requestId`. The client can continue displaying `error` as text. Use HTTP
status codes for client branching. Add a stable error code only when a caller
needs to distinguish recovery paths that share a status. Make classification
decisions using information available at the boundary or the failure site,
such as an I/O error kind or an explicit response constructor. Message wording
can then change independently of control flow.

| Situation | User-facing response | Server diagnostics |
| --- | --- | --- |
| Invalid request or missing resource | An actionable message and the appropriate 4xx status. An unknown tree can say “This skill tree doesn’t exist.” | Request metadata at an appropriate log level. Routine 4xx responses need no backtrace. |
| Invalid Markdown definition | HTTP 500 and a message that the skill tree definition is invalid. An explicitly safe authoring diagnostic may include a repository-relative filename and line number. | The validation reason, full diagnostic context, and a backtrace. |
| Unexpected I/O, task, or storage failure | HTTP 500 and a message such as “We couldn’t load this skill tree. Try again or share the reference ID.” | Request ID, operation context, source chain, and backtrace. |

Write one diagnostic log entry at the request boundary with the request ID,
HTTP method, route template, and status. Reuse that ID in the response.
Mark server failures as `ERROR` and routine 4xx responses as `WARN`. Start
each report with `Error:` and indent each successive cause beneath it.
Internal paths, raw inputs, credentials, and stack frames stay out of public
responses. Keep credentials and sensitive user content out of logs as well.
Include a sanitized file reference only where it helps the reader correct
authored content. For failures before the HTTP server starts, print a short
terminal error and write the diagnostic report to the server's diagnostic
output.

## Why was this chosen?

Short, operation-specific messages are useful to users and operators. The
source chain explains what failed across layers, while a captured backtrace
helps locate failures that surface far from their origin. A single reusable
report keeps the Rust code simple as filesystem reads, event writes, and
SQLite queries introduce different underlying failures.

## What is the context?

The original Rust API returned an HTTP status and JSON containing an `error`
string. Its Markdown loader flattened errors into strings, and some server
responses included filesystem paths or dependency error text. The
[tree API spec](../specs/markdown-skill-tree.md) already calls for actionable
filename and line diagnostics for malformed definitions. Preserve that
capability with safe authoring messages as the error boundary is introduced.
The [backend architecture](<DR-001 Serve skill trees from Rust and project user events into SQLite.md>)
adds future operations that can share the same reporting path.

## What are the consequences?

- Decide which public message and status to use at the point where recovery
  information is available. Internal context can be richer and change freely.
- Capture backtraces for diagnostic reports and log once per failure. This adds
  cost to those error paths. Function names and line numbers depend on the
  symbols available in the deployed build.
- Verify that a missing tree, malformed definition, and unexpected I/O failure
  each produce the intended response. Check that the request ID matches the
  diagnostic log and that public responses omit internal paths and stack
  frames. Confirm that propagated failures retain their source chain.
- Use a small report type built on Rust's standard error and backtrace types.
  The service writes diagnostic entries to stderr.

## What alternatives were considered?

- **Enumerate every service failure.** Exhaustive matching helps when callers
  need distinct recovery behavior. Most failures here only need broad HTTP
  classification and contextual text, so a variant per failure adds upkeep.
- **Propagate only strings.** Strings are simple to construct, but flattening
  failures loses typed I/O information, source chains, and backtraces.
- **Return the diagnostic report to the client.** This makes local debugging
  easy, but exposes server internals and produces output users cannot readily act on.
