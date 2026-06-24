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
