use std::time::SystemTime;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServiceName(String);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestId(String);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TraceId(String);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReasonCode(String);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TraceContext {
    pub trace_id: TraceId,
    pub request_id: RequestId,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuntimeContext {
    pub service_name: ServiceName,
    pub trace: TraceContext,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Deadline {
    expires_at: Option<SystemTime>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CoreErrorKind {
    InvalidInput,
    Timeout,
    NotReady,
    Draining,
    Conflict,
    UnavailableDependency,
    UnknownOutcome,
    Internal,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoreError {
    kind: CoreErrorKind,
    reason: ReasonCode,
    message: String,
}

pub type CoreResult<T> = Result<T, CoreError>;

impl ServiceName {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl RequestId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TraceId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl ReasonCode {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Deadline {
    pub fn none() -> Self {
        Self { expires_at: None }
    }

    pub fn at(expires_at: SystemTime) -> Self {
        Self {
            expires_at: Some(expires_at),
        }
    }

    pub fn is_expired(&self, now: SystemTime) -> bool {
        self.expires_at.is_some_and(|expires_at| expires_at <= now)
    }
}

impl CoreError {
    pub fn new(kind: CoreErrorKind, reason: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            kind,
            reason: ReasonCode::new(reason),
            message: message.into(),
        }
    }

    pub fn kind(&self) -> &CoreErrorKind {
        &self.kind
    }

    pub fn reason(&self) -> &ReasonCode {
        &self.reason
    }
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CoreError {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn ids_wrap_and_expose_stable_string_values() {
        let service = ServiceName::new("journal-server");
        let request = RequestId::new("req-123");
        let trace = TraceId::new("trace-456");
        let reason = ReasonCode::new("dependency.unavailable");

        assert_eq!(service.as_str(), "journal-server");
        assert_eq!(request.as_str(), "req-123");
        assert_eq!(trace.as_str(), "trace-456");
        assert_eq!(reason.as_str(), "dependency.unavailable");
    }

    #[test]
    fn deadline_supports_absent_and_expired_states() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(100);

        assert!(!Deadline::none().is_expired(now));
        assert!(Deadline::at(now - Duration::from_secs(1)).is_expired(now));
        assert!(!Deadline::at(now + Duration::from_secs(1)).is_expired(now));
    }

    #[test]
    fn error_carries_kind_reason_and_display_text() {
        let error = CoreError::new(
            CoreErrorKind::NotReady,
            "runtime.not_ready",
            "service is not ready",
        );

        assert_eq!(error.kind(), &CoreErrorKind::NotReady);
        assert_eq!(error.reason().as_str(), "runtime.not_ready");
        assert_eq!(error.to_string(), "service is not ready");
    }
}
