#[derive(Debug, Clone)]
pub struct MessageEnvelope {
    pub topic: String,
    pub partition: i32,
    pub offset: i64,
    pub key: Vec<u8>,
    pub payload: Vec<u8>,
    pub trace_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PublishResult {
    Published { partition: i32, offset: i64 },
    Failed { reason: String },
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
    fn poll(&self, _timeout_ms: u64) -> ConsumeResult {
        ConsumeResult::Timeout
    }

    fn commit_offset(&self, _topic: &str, _partition: i32, _offset: i64) -> Result<(), String> {
        Ok(())
    }
}

impl MessagePublisher for NoopPublisher {
    fn publish(&self, _topic: &str, _key: &[u8], _payload: &[u8]) -> PublishResult {
        PublishResult::Published {
            partition: 0,
            offset: 0,
        }
    }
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
            topic: "test".into(),
            partition: 0,
            offset: 42,
            key: b"k".to_vec(),
            payload: b"v".to_vec(),
            trace_id: "t".into(),
        };
        assert_eq!(e.offset, 42);
        assert_eq!(e.payload, b"v");
    }
}
