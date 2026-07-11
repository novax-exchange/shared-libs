#[derive(Debug, Clone, Default)]
pub struct ControlState {
    pub write_suspended: bool,
    pub epoch: u64,
    pub retention_hold_seq: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GovernanceDecision {
    Allow,
    Reject { reason: String },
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
    fn evaluate(&self, _action: &str, _subject: &str) -> GovernanceDecision {
        GovernanceDecision::Allow
    }

    fn control_state(&self) -> ControlState {
        ControlState {
            write_suspended: false,
            epoch: self.epoch,
            retention_hold_seq: None,
        }
    }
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
        let d = GovernanceDecision::Reject {
            reason: "compliance hold".into(),
        };
        assert!(matches!(d, GovernanceDecision::Reject { .. }));
    }
}
