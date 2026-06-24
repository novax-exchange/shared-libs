use std::sync::{Arc, Mutex};

pub struct RuntimeShell {
    service_name: String,
    ready:        Arc<Mutex<Option<String>>>, // None = ready, Some(reason) = not ready
}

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

    pub fn record_counter(&self, _name: &str, _value: u64, _labels: &[(&str, &str)]) {
        let _ = &self.service_name;
    }

    pub fn record_gauge(&self, _name: &str, _value: f64, _labels: &[(&str, &str)]) {
        let _ = &self.service_name;
    }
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
