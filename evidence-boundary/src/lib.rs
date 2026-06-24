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
    fn emit(&self, _record: EvidenceRecord) -> Result<(), String> {
        Ok(())
    }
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
