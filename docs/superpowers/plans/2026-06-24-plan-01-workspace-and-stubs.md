# Plan 01: cex-shared Workspace + Boundary Component Stubs

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Create the `cex-shared` Cargo workspace with five boundary component crates that every CEX service depends on. This plan delivers minimum stub implementations sufficient for `journal-server` to compile and link against them.

**Architecture:** Five independent library crates, each mapping 1:1 to a `_Shared/Component/` architecture document. Each crate defines its public types and traits but contains no runtime logic yet — full implementations come in later dedicated plans. Crate names use kebab-case matching the architecture document names exactly.

**Tech Stack:** Rust edition 2024, no external dependencies beyond std for now.

## Global Constraints

- Rust edition 2024, workspace resolver = "2".
- Crate names must match architecture document names exactly (kebab-case):
  `service-runtime-shell`, `service-interface-boundary`,
  `messaging-reliability-boundary`, `governance-control-boundary`, `evidence-boundary`.
- All crates are `lib` crates (no binaries).
- No external dependencies in `[dependencies]` for this plan — stubs use only `std`.
- All code and commit messages in English.
- `cargo build --workspace` and `cargo test --workspace` must pass after each task.
- TDD: write failing tests before implementation.

---

## File Structure

```
cex-shared/
├── Cargo.toml                                CREATE  workspace root
├── service-runtime-shell/
│   ├── Cargo.toml                            CREATE
│   └── src/lib.rs                            CREATE
├── service-interface-boundary/
│   ├── Cargo.toml                            CREATE
│   └── src/lib.rs                            CREATE
├── messaging-reliability-boundary/
│   ├── Cargo.toml                            CREATE
│   └── src/lib.rs                            CREATE
├── governance-control-boundary/
│   ├── Cargo.toml                            CREATE
│   └── src/lib.rs                            CREATE
└── evidence-boundary/
    ├── Cargo.toml                            CREATE
    └── src/lib.rs                            CREATE
```

---

## Task 1: Cargo Workspace Root

**Files:**
- Create: `Cargo.toml`

**Interfaces:**
- Produces: a workspace that declares all five member crates.

- [ ] **Step 1: Create workspace `Cargo.toml`**

```toml
[workspace]
members = [
    "service-runtime-shell",
    "service-interface-boundary",
    "messaging-reliability-boundary",
    "governance-control-boundary",
    "evidence-boundary",
]
resolver = "2"

[workspace.package]
version = "0.1.0"
edition = "2024"
authors = ["goqihoo@gmail.com"]
```

- [ ] **Step 2: Create stub `Cargo.toml` for all five crates**

`service-runtime-shell/Cargo.toml`:
```toml
[package]
name    = "service-runtime-shell"
version.workspace = true
edition.workspace = true
```

`service-interface-boundary/Cargo.toml`:
```toml
[package]
name    = "service-interface-boundary"
version.workspace = true
edition.workspace = true
```

`messaging-reliability-boundary/Cargo.toml`:
```toml
[package]
name    = "messaging-reliability-boundary"
version.workspace = true
edition.workspace = true
```

`governance-control-boundary/Cargo.toml`:
```toml
[package]
name    = "governance-control-boundary"
version.workspace = true
edition.workspace = true
```

`evidence-boundary/Cargo.toml`:
```toml
[package]
name    = "evidence-boundary"
version.workspace = true
edition.workspace = true
```

- [ ] **Step 3: Create empty `src/lib.rs` for all five crates**

Each file contains only a comment:

`service-runtime-shell/src/lib.rs`:
```rust
// Service Runtime Shell: process lifecycle, health, readiness, metrics/logs/traces.
```

`service-interface-boundary/src/lib.rs`:
```rust
// Service Interface Boundary: gRPC endpoint hosting, request envelope, admission gate.
```

`messaging-reliability-boundary/src/lib.rs`:
```rust
// Messaging Reliability Boundary: Redpanda consume/publish, offset tracking, dedup.
```

`governance-control-boundary/src/lib.rs`:
```rust
// Governance Control Boundary: local control view, governed command validation.
```

`evidence-boundary/src/lib.rs`:
```rust
// Evidence Boundary: structured audit evidence envelope and publication.
```

- [ ] **Step 4: Verify workspace compiles**

```bash
cargo build --workspace
```

Expected: all five crates compile.

- [ ] **Step 5: Commit**

```bash
git add .
git commit -m "feat: create cex-shared Cargo workspace with five boundary crate stubs"
```

---

## Task 2: service-runtime-shell + service-interface-boundary

**Files:**
- Modify: `service-runtime-shell/src/lib.rs`
- Modify: `service-interface-boundary/src/lib.rs`

**Interfaces:**
- Produces from `service-runtime-shell`:
  - `RuntimeShell::new(service_name: impl Into<String>) -> Self`
  - `RuntimeShell::mark_ready(&self)`
  - `RuntimeShell::mark_not_ready(&self, reason: impl Into<String>)`
  - `RuntimeShell::is_ready(&self) -> bool`
  - `RuntimeShell::not_ready_reason(&self) -> Option<String>`
  - `RuntimeShell::record_counter(&self, name: &str, value: u64, labels: &[(&str, &str)])`
  - `RuntimeShell::record_gauge(&self, name: &str, value: f64, labels: &[(&str, &str)])`
- Produces from `service-interface-boundary`:
  - `RequestEnvelope` struct (trace_id, request_id, caller, idempotency_key, epoch)
  - `AdmissionDecision` enum (Accept, Reject, Throttle, Unknown)
  - `ServiceBoundary` trait with `check_admission`

- [ ] **Step 1: Write failing tests for `service-runtime-shell`**

Replace `service-runtime-shell/src/lib.rs`:

```rust
use std::sync::{Arc, Mutex};

pub struct RuntimeShell {
    service_name: String,
    ready:        Arc<Mutex<Option<String>>>, // None = ready, Some(reason) = not ready
}

impl RuntimeShell {
    pub fn new(_service_name: impl Into<String>) -> Self { todo!() }
    pub fn mark_ready(&self) { todo!() }
    pub fn mark_not_ready(&self, _reason: impl Into<String>) { todo!() }
    pub fn is_ready(&self) -> bool { todo!() }
    pub fn not_ready_reason(&self) -> Option<String> { todo!() }
    pub fn record_counter(&self, _name: &str, _value: u64, _labels: &[(&str, &str)]) {}
    pub fn record_gauge(&self, _name: &str, _value: f64, _labels: &[(&str, &str)]) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_not_ready() {
        let shell = RuntimeShell::new("journal-server");
        assert!(!shell.is_ready());
    }

    #[test]
    fn mark_ready_makes_it_ready() {
        let shell = RuntimeShell::new("journal-server");
        shell.mark_ready();
        assert!(shell.is_ready());
        assert!(shell.not_ready_reason().is_none());
    }

    #[test]
    fn mark_not_ready_stores_reason() {
        let shell = RuntimeShell::new("journal-server");
        shell.mark_ready();
        shell.mark_not_ready("etcd unavailable");
        assert!(!shell.is_ready());
        assert_eq!(shell.not_ready_reason().unwrap(), "etcd unavailable");
    }

    #[test]
    fn record_counter_and_gauge_do_not_panic() {
        let shell = RuntimeShell::new("svc");
        shell.record_counter("appends_total", 1, &[("stream", "input")]);
        shell.record_gauge("replication_lag", 3.0, &[]);
    }
}
```

- [ ] **Step 2: Run — expect `todo!()` panics**

```bash
cargo test -p service-runtime-shell 2>&1 | head -10
```

- [ ] **Step 3: Implement `RuntimeShell`**

```rust
impl RuntimeShell {
    pub fn new(service_name: impl Into<String>) -> Self {
        Self {
            service_name: service_name.into(),
            ready: Arc::new(Mutex::new(Some("not yet started".into()))),
        }
    }

    pub fn mark_ready(&self) {
        *self.ready.lock().unwrap() = None;
    }

    pub fn mark_not_ready(&self, reason: impl Into<String>) {
        *self.ready.lock().unwrap() = Some(reason.into());
    }

    pub fn is_ready(&self) -> bool {
        self.ready.lock().unwrap().is_none()
    }

    pub fn not_ready_reason(&self) -> Option<String> {
        self.ready.lock().unwrap().clone()
    }
}
```

- [ ] **Step 4: Write failing tests for `service-interface-boundary`**

Replace `service-interface-boundary/src/lib.rs`:

```rust
#[derive(Debug, Clone)]
pub struct RequestEnvelope {
    pub trace_id:        String,
    pub request_id:      String,
    pub caller:          String,
    pub idempotency_key: Option<String>,
    pub epoch:           u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmissionDecision {
    Accept,
    Reject    { reason: String },
    Throttle  { retry_after_ms: u64 },
    Unknown   { request_id: String },
}

pub trait ServiceBoundary: Send + Sync {
    fn check_admission(&self, envelope: &RequestEnvelope) -> AdmissionDecision;
}

pub struct AlwaysAccept;

impl ServiceBoundary for AlwaysAccept {
    fn check_admission(&self, _envelope: &RequestEnvelope) -> AdmissionDecision {
        AdmissionDecision::Accept
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn envelope() -> RequestEnvelope {
        RequestEnvelope {
            trace_id:        "t-001".into(),
            request_id:      "r-001".into(),
            caller:          "order-service".into(),
            idempotency_key: Some("idem-abc".into()),
            epoch:           3,
        }
    }

    #[test]
    fn always_accept_returns_accept() {
        let boundary = AlwaysAccept;
        assert_eq!(boundary.check_admission(&envelope()), AdmissionDecision::Accept);
    }

    #[test]
    fn reject_carries_reason() {
        let d = AdmissionDecision::Reject { reason: "write suspended".into() };
        match d {
            AdmissionDecision::Reject { reason } => assert_eq!(reason, "write suspended"),
            _ => panic!("expected Reject"),
        }
    }

    #[test]
    fn envelope_fields_accessible() {
        let e = envelope();
        assert_eq!(e.caller, "order-service");
        assert_eq!(e.epoch, 3);
        assert_eq!(e.idempotency_key.unwrap(), "idem-abc");
    }
}
```

- [ ] **Step 5: Run — all 7 tests pass (4 runtime-shell + 3 interface-boundary)**

```bash
cargo test -p service-runtime-shell -p service-interface-boundary
```

Expected:
```
test result: ok. 4 passed   (service-runtime-shell)
test result: ok. 3 passed   (service-interface-boundary)
```

- [ ] **Step 6: Commit**

```bash
git add service-runtime-shell/ service-interface-boundary/
git commit -m "feat: implement service-runtime-shell and service-interface-boundary stubs"
```

---

## Task 3: messaging-reliability-boundary

**Files:**
- Modify: `messaging-reliability-boundary/src/lib.rs`

**Interfaces:**
- Produces:
  - `MessageEnvelope` struct (topic, partition, offset, key, payload, trace_id)
  - `PublishResult` enum (Published, Failed)
  - `ConsumeResult` enum (Message, EndOfPartition, Timeout)
  - `MessageConsumer` trait with `poll` and `commit_offset`
  - `MessagePublisher` trait with `publish`
  - `NoopConsumer` and `NoopPublisher` stub implementations

- [ ] **Step 1: Write failing tests**

Replace `messaging-reliability-boundary/src/lib.rs`:

```rust
#[derive(Debug, Clone)]
pub struct MessageEnvelope {
    pub topic:     String,
    pub partition: i32,
    pub offset:    i64,
    pub key:       Vec<u8>,
    pub payload:   Vec<u8>,
    pub trace_id:  String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PublishResult {
    Published { partition: i32, offset: i64 },
    Failed    { reason: String },
}

#[derive(Debug)]
pub enum ConsumeResult {
    Message(MessageEnvelope),
    EndOfPartition,
    Timeout,
}

pub trait MessageConsumer: Send + Sync {
    fn poll(&self, timeout_ms: u64) -> ConsumeResult;
    fn commit_offset(&self, topic: &str, partition: i32, offset: i64) -> Result<(), String>;
}

pub trait MessagePublisher: Send + Sync {
    fn publish(&self, topic: &str, key: &[u8], payload: &[u8]) -> PublishResult;
}

pub struct NoopConsumer;
pub struct NoopPublisher;

impl MessageConsumer for NoopConsumer {
    fn poll(&self, _timeout_ms: u64) -> ConsumeResult { todo!() }
    fn commit_offset(&self, _topic: &str, _partition: i32, _offset: i64) -> Result<(), String> { todo!() }
}

impl MessagePublisher for NoopPublisher {
    fn publish(&self, _topic: &str, _key: &[u8], _payload: &[u8]) -> PublishResult { todo!() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noop_consumer_poll_returns_timeout() {
        let c = NoopConsumer;
        assert!(matches!(c.poll(0), ConsumeResult::Timeout));
    }

    #[test]
    fn noop_consumer_commit_offset_succeeds() {
        let c = NoopConsumer;
        assert!(c.commit_offset("topic", 0, 10).is_ok());
    }

    #[test]
    fn noop_publisher_returns_published() {
        let p = NoopPublisher;
        let result = p.publish("journal-output.trade-event", b"key", b"payload");
        assert!(matches!(result, PublishResult::Published { .. }));
    }

    #[test]
    fn message_envelope_fields_accessible() {
        let e = MessageEnvelope {
            topic: "test".into(), partition: 0, offset: 42,
            key: b"k".to_vec(), payload: b"v".to_vec(), trace_id: "t".into(),
        };
        assert_eq!(e.offset, 42);
        assert_eq!(e.payload, b"v");
    }
}
```

- [ ] **Step 2: Run — expect `todo!()` panics**

```bash
cargo test -p messaging-reliability-boundary 2>&1 | head -10
```

- [ ] **Step 3: Implement `NoopConsumer` and `NoopPublisher`**

```rust
impl MessageConsumer for NoopConsumer {
    fn poll(&self, _timeout_ms: u64) -> ConsumeResult {
        ConsumeResult::Timeout
    }
    fn commit_offset(&self, _topic: &str, _partition: i32, _offset: i64) -> Result<(), String> {
        Ok(())
    }
}

impl MessagePublisher for NoopPublisher {
    fn publish(&self, _topic: &str, _key: &[u8], _payload: &[u8]) -> PublishResult {
        PublishResult::Published { partition: 0, offset: 0 }
    }
}
```

- [ ] **Step 4: Run — all 4 tests pass**

```bash
cargo test -p messaging-reliability-boundary
```

Expected: `test result: ok. 4 passed`

- [ ] **Step 5: Commit**

```bash
git add messaging-reliability-boundary/
git commit -m "feat: implement messaging-reliability-boundary stub"
```

---

## Task 4: governance-control-boundary + evidence-boundary

**Files:**
- Modify: `governance-control-boundary/src/lib.rs`
- Modify: `evidence-boundary/src/lib.rs`

**Interfaces:**
- Produces from `governance-control-boundary`:
  - `ControlState` struct (write_suspended, epoch, retention_hold_seq)
  - `GovernanceDecision` enum (Allow, Reject, Hold, FailClosed)
  - `GovernanceBoundary` trait with `evaluate`
  - `AlwaysAllow` stub implementation
- Produces from `evidence-boundary`:
  - `EvidenceType` enum (AppendDecision, GovernanceAction, OffsetRepair, RetentionHold, Failover, ReplayAccess)
  - `EvidenceRecord` struct
  - `EvidenceBoundary` trait with `emit`
  - `NoopEvidence` stub implementation

- [ ] **Step 1: Write failing tests for both crates**

Replace `governance-control-boundary/src/lib.rs`:

```rust
#[derive(Debug, Clone)]
pub struct ControlState {
    pub write_suspended:    bool,
    pub epoch:              u64,
    pub retention_hold_seq: Option<u64>,
}

impl Default for ControlState {
    fn default() -> Self {
        Self { write_suspended: false, epoch: 0, retention_hold_seq: None }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GovernanceDecision {
    Allow,
    Reject    { reason: String },
    Hold,
    FailClosed { reason: String },
}

pub trait GovernanceBoundary: Send + Sync {
    fn evaluate(&self, action: &str, subject: &str) -> GovernanceDecision;
    fn control_state(&self) -> ControlState;
}

pub struct AlwaysAllow {
    pub epoch: u64,
}

impl GovernanceBoundary for AlwaysAllow {
    fn evaluate(&self, _action: &str, _subject: &str) -> GovernanceDecision { todo!() }
    fn control_state(&self) -> ControlState { todo!() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn always_allow_returns_allow() {
        let g = AlwaysAllow { epoch: 1 };
        assert_eq!(g.evaluate("append", "input"), GovernanceDecision::Allow);
    }

    #[test]
    fn control_state_default_is_not_suspended() {
        let g = AlwaysAllow { epoch: 5 };
        let s = g.control_state();
        assert!(!s.write_suspended);
        assert_eq!(s.epoch, 5);
        assert!(s.retention_hold_seq.is_none());
    }

    #[test]
    fn reject_carries_reason() {
        let d = GovernanceDecision::Reject { reason: "compliance hold".into() };
        assert!(matches!(d, GovernanceDecision::Reject { .. }));
    }
}
```

Replace `evidence-boundary/src/lib.rs`:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvidenceType {
    AppendDecision,
    GovernanceAction,
    OffsetRepair,
    RetentionHold,
    Failover,
    ReplayAccess,
}

#[derive(Debug, Clone)]
pub struct EvidenceRecord {
    pub evidence_id:   String,
    pub subsystem:     String,
    pub evidence_type: EvidenceType,
    pub actor:         String,
    pub subject:       String,
    pub command_id:    String,
    pub reason:        String,
    pub trace_id:      String,
    pub result:        String,
}

pub trait EvidenceBoundary: Send + Sync {
    fn emit(&self, record: EvidenceRecord) -> Result<(), String>;
}

pub struct NoopEvidence;

impl EvidenceBoundary for NoopEvidence {
    fn emit(&self, _record: EvidenceRecord) -> Result<(), String> { todo!() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noop_evidence_emit_succeeds() {
        let e = NoopEvidence;
        let record = EvidenceRecord {
            evidence_id:   "ev-001".into(),
            subsystem:     "trading-event-journal".into(),
            evidence_type: EvidenceType::AppendDecision,
            actor:         "order-service".into(),
            subject:       "input-log".into(),
            command_id:    "cmd-123".into(),
            reason:        "accepted".into(),
            trace_id:      "t-001".into(),
            result:        "Accepted(seq=42)".into(),
        };
        assert!(e.emit(record).is_ok());
    }

    #[test]
    fn evidence_type_variants_exist() {
        let _ = EvidenceType::AppendDecision;
        let _ = EvidenceType::GovernanceAction;
        let _ = EvidenceType::OffsetRepair;
        let _ = EvidenceType::RetentionHold;
        let _ = EvidenceType::Failover;
        let _ = EvidenceType::ReplayAccess;
    }
}
```

- [ ] **Step 2: Run — expect `todo!()` panics**

```bash
cargo test -p governance-control-boundary -p evidence-boundary 2>&1 | head -10
```

- [ ] **Step 3: Implement `AlwaysAllow` and `NoopEvidence`**

In `governance-control-boundary/src/lib.rs`:

```rust
impl GovernanceBoundary for AlwaysAllow {
    fn evaluate(&self, _action: &str, _subject: &str) -> GovernanceDecision {
        GovernanceDecision::Allow
    }
    fn control_state(&self) -> ControlState {
        ControlState { write_suspended: false, epoch: self.epoch, retention_hold_seq: None }
    }
}
```

In `evidence-boundary/src/lib.rs`:

```rust
impl EvidenceBoundary for NoopEvidence {
    fn emit(&self, _record: EvidenceRecord) -> Result<(), String> {
        Ok(())
    }
}
```

- [ ] **Step 4: Run full workspace — all tests pass**

```bash
cargo test --workspace
```

Expected:
```
service-runtime-shell:          4 passed
service-interface-boundary:     3 passed
messaging-reliability-boundary: 4 passed
governance-control-boundary:    3 passed
evidence-boundary:              2 passed

test result: ok. 16 passed; 0 failed
```

- [ ] **Step 5: Verify clippy**

```bash
cargo clippy --workspace
```

Expected: zero errors.

- [ ] **Step 6: Commit**

```bash
git add governance-control-boundary/ evidence-boundary/
git commit -m "feat: implement governance-control-boundary and evidence-boundary stubs"
```

---

## Completion Criteria

- `cargo build --workspace` succeeds with zero errors.
- `cargo test --workspace` passes all 16 tests.
- `cargo clippy --workspace` produces zero errors.
- All five crates are importable: `use service_runtime_shell::RuntimeShell`, `use service_interface_boundary::AdmissionDecision`, etc.
- `trading-event-journal/journal-server` can add these as path dependencies without compile errors.
