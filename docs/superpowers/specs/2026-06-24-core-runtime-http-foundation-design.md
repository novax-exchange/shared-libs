# Core Runtime HTTP Foundation Design

## Purpose

This design defines the first production-foundation slice for `cex-shared`.
The goal is to establish a shared core vocabulary and a real runtime health
adapter before expanding into gRPC, messaging, governance, evidence, or service
integration work.

This slice intentionally stays narrow:

- create a framework-neutral `cex-shared-core` crate for shared primitive types,
  context objects, and typed errors;
- extend `service-runtime-shell` from a readiness stub into a Tokio-friendly
  runtime state model;
- expose operational runtime state through an Axum HTTP health adapter;
- align `service-interface-boundary` with the shared core vocabulary without
  adding real HTTP or gRPC middleware yet.

## Scope

### In Scope

- Add a new workspace member named `cex-shared-core`.
- Define shared IDs and context types:
  - `ServiceName`
  - `RequestId`
  - `TraceId`
  - `ReasonCode`
  - `TraceContext`
  - `RuntimeContext`
  - `Deadline`
- Define a shared typed error model:
  - `CexError`
  - `CexErrorKind`
  - `CexResult<T>`
- Extend `service-runtime-shell` with:
  - lifecycle state;
  - liveness state;
  - readiness state and not-ready reason;
  - drain state and drain reason;
  - health snapshot;
  - basic state transitions for ready, not ready, draining, and stopped.
- Add an Axum-based HTTP health adapter in `service-runtime-shell`:
  - `GET /live`
  - `GET /ready`
  - `GET /health`
- Update `service-interface-boundary` to use core shared types for request and
  admission vocabulary.

### Out of Scope

- gRPC adapters.
- Business command or query handlers.
- Matching service integration.
- Redpanda, Kafka, PostgreSQL, Prometheus, or OpenTelemetry adapters.
- Real messaging, governance, or evidence infrastructure adapters.
- Persistent inbox, outbox, evidence store, or control-view store.

## Architecture

`cex-shared-core` is the bottom layer. It must not depend on Tokio, Axum, Tonic,
OpenTelemetry, or other runtime frameworks.

```text
service-runtime-shell
service-interface-boundary
messaging-reliability-boundary  -> cex-shared-core
governance-control-boundary
evidence-boundary
```

For this slice, only `service-runtime-shell` and `service-interface-boundary`
need meaningful changes beyond the new core crate. The other boundary crates may
remain as stubs unless small dependency alignment is needed.

## Component Design

### cex-shared-core

`cex-shared-core` provides shared application vocabulary. It is not a sixth
application component. It exists to prevent the five boundary crates from
duplicating foundational concepts or depending on each other in cycles.

The core crate should start with small, explicit newtypes rather than raw
strings everywhere. These types make APIs clearer and help keep future boundary
contracts consistent.

`Deadline` represents an optional absolute deadline for request or operation
handling. It should support "no deadline" and expired checks without assuming a
specific transport protocol.

`CexError` and `CexErrorKind` provide a shared error vocabulary. The first set of
kinds should cover common boundary failures such as invalid input, timeout,
not-ready, draining, conflict, unavailable dependency, unknown outcome, and
internal error.

### service-runtime-shell

`service-runtime-shell` owns process-level operating state:

- lifecycle state;
- liveness;
- readiness;
- drain;
- runtime health snapshot;
- runtime context exposed to other boundaries.

The runtime shell may be Tokio-friendly, but it should not require business code
to run inside hidden runtime hooks. State mutation should be explicit and
testable. Blocking or CPU-heavy work must not be hidden inside Tokio worker
tasks.

Health output is operational observability. It is not evidence and does not make
governance or admission decisions by itself.

### service-runtime-shell HTTP adapter

The HTTP adapter is a real adapter for operational endpoints only:

| Route | Responsibility |
| --- | --- |
| `GET /live` | Reports whether the process is live. |
| `GET /ready` | Reports whether the service is ready to receive its allowed traffic class. |
| `GET /health` | Returns the full operational health snapshot. |

The adapter should return JSON response bodies using `serde`. It should use
status codes that are operationally useful:

- live and ready responses return success status when the state is healthy;
- not-ready or draining readiness returns a non-success readiness status with a
  structured reason;
- full health returns a snapshot that can be consumed by diagnostics and
  platform tooling.

### service-interface-boundary

`service-interface-boundary` should align its request and admission types with
`cex-shared-core`, but real HTTP and gRPC middleware remain out of scope for this
slice.

The request envelope should use shared IDs, trace context, deadline, and reason
vocabulary. Admission vocabulary should remain explicit: accept, reject,
throttle, shed, duplicate, timeout, and unknown.

The interface boundary must not mutate authoritative business state, make final
governance decisions, or treat runtime signals as decisions. It consumes runtime
context and governance outcomes when making synchronous-edge decisions.

## Data Flow

Runtime health flow:

```text
RuntimeShell state
  -> HealthSnapshot
  -> Axum HTTP adapter
  -> /live, /ready, /health JSON responses
```

Future interface flow:

```text
HTTP or gRPC request
  -> RequestEnvelope
  -> runtime guard
  -> admission decision
  -> governance handoff when needed
  -> owning service component
  -> response mapper
```

This first slice implements the runtime health flow and prepares the shared
request vocabulary for the future interface flow.

## Error Handling

Public APIs should prefer `CexResult<T>` over `Result<T, String>`.

Errors should carry:

- a stable error kind;
- a reason code;
- a human-readable message;
- optional request or trace context when available.

HTTP health routes should avoid leaking internal implementation details. They
should expose structured operational reasons, not stack traces.

## Testing

Use test-driven development for this slice.

Required tests:

- `cex-shared-core`:
  - IDs wrap and expose stable string values;
  - `Deadline` supports absent and expired states;
  - `CexError` carries kind, reason code, and display text.
- `service-runtime-shell`:
  - starts live but not ready;
  - can mark ready and not ready with a reason;
  - can enter drain state with a reason;
  - produces a health snapshot with service name, lifecycle, readiness, drain,
    and runtime context.
- HTTP adapter:
  - `/live` returns live JSON;
  - `/ready` returns not-ready JSON before readiness is marked;
  - `/ready` returns ready JSON after readiness is marked;
  - `/health` returns a full snapshot.
- Workspace:
  - `cargo test --workspace`;
  - `cargo clippy --workspace`.

## Acceptance Criteria

- The workspace includes `cex-shared-core`.
- `service-runtime-shell` exposes a real Axum health router.
- `service-interface-boundary` uses shared core types for request and admission
  vocabulary.
- `cargo test --workspace` passes.
- `cargo clippy --workspace` passes.
- No gRPC, messaging, governance, evidence, or matching-service integration is
  introduced in this slice.
