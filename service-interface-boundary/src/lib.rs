use async_trait::async_trait;
use axum::{
    Json, Router,
    extract::{Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::Serialize;
use shared_libs_core::{
    CoreError, CoreErrorKind, CoreResult, Deadline, ReasonCode, RequestId, RuntimeContext,
    ServiceName, TraceContext,
};
use std::{
    future::Future,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    net::TcpListener,
    sync::{Mutex as AsyncMutex, Notify, watch},
    task::JoinHandle,
};

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RequestEnvelope {
    pub trace: TraceContext,
    pub caller: String,
    pub idempotency_key: Option<String>,
    pub deadline: Deadline,
    pub reason: Option<ReasonCode>,
}

impl RequestEnvelope {
    pub fn new(
        trace: TraceContext,
        caller: impl Into<String>,
        idempotency_key: Option<String>,
        deadline: Deadline,
        reason: Option<ReasonCode>,
    ) -> Self {
        Self {
            trace,
            caller: caller.into(),
            idempotency_key,
            deadline,
            reason,
        }
    }

    pub fn request_id(&self) -> &RequestId {
        &self.trace.request_id
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmissionDecision {
    Accept,
    Reject {
        reason: ReasonCode,
    },
    Throttle {
        reason: ReasonCode,
        retry_after_ms: u64,
    },
    Shed {
        reason: ReasonCode,
    },
    Duplicate {
        request_id: RequestId,
    },
    Timeout {
        reason: ReasonCode,
    },
    Unknown {
        request_id: RequestId,
    },
}

pub trait AdmissionPolicy: Send + Sync {
    fn check_admission(&self, envelope: &RequestEnvelope) -> AdmissionDecision;
}

pub struct AlwaysAccept;

impl AdmissionPolicy for AlwaysAccept {
    fn check_admission(&self, _envelope: &RequestEnvelope) -> AdmissionDecision {
        AdmissionDecision::Accept
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LifecycleState {
    Starting,
    Running,
    Draining,
    Stopped,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReadinessState {
    Ready,
    NotReady { reason: ReasonCode },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DrainState {
    NotDraining,
    Draining { reason: ReasonCode },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HealthSnapshot {
    pub service_name: ServiceName,
    pub lifecycle: LifecycleState,
    pub readiness: ReadinessState,
    pub drain: DrainState,
}

#[derive(Clone, Debug)]
struct RuntimeState {
    lifecycle: LifecycleState,
    readiness: ReadinessState,
    drain: DrainState,
    in_flight_requests: usize,
}

#[derive(Clone)]
pub struct ServiceInterfaceBoundary {
    service_name: ServiceName,
    state: Arc<Mutex<RuntimeState>>,
    idle: Arc<Notify>,
}

pub struct StartedServiceInterface {
    lifecycle: ServiceLifecycle,
    pub interface_local_addr: SocketAddr,
    shutdown_sender: watch::Sender<()>,
    server_task: AsyncMutex<Option<JoinHandle<()>>>,
}

pub const DEFAULT_DRAIN_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone)]
pub struct ServiceLifecycle {
    interface: ServiceInterfaceBoundary,
}

struct InFlightRequest {
    interface: ServiceInterfaceBoundary,
}

#[async_trait]
pub trait ServiceRuntime: Send {
    async fn start(&mut self, lifecycle: ServiceLifecycle) -> CoreResult<()>;
    async fn begin_drain(&mut self) -> CoreResult<()>;
    async fn stop(&mut self) -> CoreResult<()>;
}

#[derive(Serialize)]
pub struct LiveResponse {
    status: &'static str,
}

#[derive(Serialize)]
struct ReadyResponse {
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

#[derive(Serialize)]
struct HealthResponse {
    service_name: String,
    lifecycle: &'static str,
    live: bool,
    readiness: ReadyResponse,
    drain: DrainResponse,
}

#[derive(Serialize)]
struct DrainResponse {
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

impl ServiceInterfaceBoundary {
    pub fn new(service_name: impl Into<String>) -> Self {
        Self {
            service_name: ServiceName::new(service_name),
            state: Arc::new(Mutex::new(RuntimeState {
                lifecycle: LifecycleState::Starting,
                readiness: ReadinessState::NotReady {
                    reason: ReasonCode::new("runtime.starting"),
                },
                drain: DrainState::NotDraining,
                in_flight_requests: 0,
            })),
            idle: Arc::new(Notify::new()),
        }
    }

    pub fn mark_ready(&self) {
        let mut state = self.state.lock().unwrap();
        state.lifecycle = LifecycleState::Running;
        state.readiness = ReadinessState::Ready;
    }

    pub fn mark_not_ready(&self, reason: impl Into<String>) {
        self.state.lock().unwrap().readiness = ReadinessState::NotReady {
            reason: ReasonCode::new(reason),
        };
    }

    pub fn begin_draining(&self, reason: impl Into<String>) {
        let reason = ReasonCode::new(reason);
        let mut state = self.state.lock().unwrap();
        state.lifecycle = LifecycleState::Draining;
        state.readiness = ReadinessState::NotReady {
            reason: reason.clone(),
        };
        state.drain = DrainState::Draining { reason };
    }

    pub fn mark_stopped(&self) {
        let mut state = self.state.lock().unwrap();
        state.lifecycle = LifecycleState::Stopped;
        state.readiness = ReadinessState::NotReady {
            reason: ReasonCode::new("runtime.stopped"),
        };
    }

    pub fn is_live(&self) -> bool {
        self.state.lock().unwrap().lifecycle != LifecycleState::Stopped
    }

    pub fn is_ready(&self) -> bool {
        self.state.lock().unwrap().readiness == ReadinessState::Ready
    }

    pub fn in_flight_requests(&self) -> usize {
        self.state.lock().unwrap().in_flight_requests
    }

    pub async fn wait_for_in_flight_requests(&self) {
        loop {
            let notified = self.idle.notified();
            if self.in_flight_requests() == 0 {
                return;
            }
            notified.await;
        }
    }

    pub fn not_ready_reason(&self) -> Option<String> {
        match &self.state.lock().unwrap().readiness {
            ReadinessState::Ready => None,
            ReadinessState::NotReady { reason } => Some(reason.as_str().to_owned()),
        }
    }

    pub fn snapshot(&self) -> HealthSnapshot {
        let state = self.state.lock().unwrap();
        HealthSnapshot {
            service_name: self.service_name.clone(),
            lifecycle: state.lifecycle.clone(),
            readiness: state.readiness.clone(),
            drain: state.drain.clone(),
        }
    }

    pub fn runtime_context(&self, trace: TraceContext) -> RuntimeContext {
        RuntimeContext {
            service_name: self.service_name.clone(),
            trace,
        }
    }

    pub fn record_counter(&self, _name: &str, _value: u64, _labels: &[(&str, &str)]) {}

    pub fn record_gauge(&self, _name: &str, _value: f64, _labels: &[(&str, &str)]) {}

    fn try_admit(&self) -> Option<InFlightRequest> {
        let mut state = self.state.lock().unwrap();
        if state.readiness != ReadinessState::Ready {
            return None;
        }

        state.in_flight_requests += 1;
        Some(InFlightRequest {
            interface: self.clone(),
        })
    }

    pub async fn start(
        service_name: impl Into<String>,
        app: Router,
    ) -> CoreResult<StartedServiceInterface> {
        Self::start_on(service_name, app, default_interface_addr()).await
    }

    pub async fn start_on(
        service_name: impl Into<String>,
        app: Router,
        interface_addr: SocketAddr,
    ) -> CoreResult<StartedServiceInterface> {
        let interface = Self::new(service_name);
        let listener = bind_listener(interface_addr, "interface").await?;
        let interface_local_addr = local_addr(&listener, "interface")?;

        let guarded_app = app.layer(middleware::from_fn_with_state(
            interface.clone(),
            require_ready,
        ));
        let app = Router::new()
            .nest("/ops", health_router(interface.clone()))
            .fallback_service(guarded_app);

        let (shutdown_sender, mut shutdown_receiver) = watch::channel(());
        let server_task = tokio::spawn(async move {
            let shutdown = async move {
                let _ = shutdown_receiver.changed().await;
            };

            if let Err(error) = axum::serve(listener, app)
                .with_graceful_shutdown(shutdown)
                .await
            {
                eprintln!("interface HTTP server stopped with error: {error}");
            }
        });

        Ok(StartedServiceInterface {
            lifecycle: ServiceLifecycle { interface },
            interface_local_addr,
            shutdown_sender,
            server_task: AsyncMutex::new(Some(server_task)),
        })
    }

    pub async fn serve<R>(
        service_name: impl Into<String>,
        app: Router,
        runtime: R,
    ) -> CoreResult<()>
    where
        R: ServiceRuntime,
    {
        Self::serve_on(service_name, app, default_interface_addr(), runtime).await
    }

    pub async fn serve_on<R>(
        service_name: impl Into<String>,
        app: Router,
        interface_addr: SocketAddr,
        runtime: R,
    ) -> CoreResult<()>
    where
        R: ServiceRuntime,
    {
        Self::serve_until(
            service_name,
            app,
            interface_addr,
            runtime,
            wait_for_shutdown_signal(),
        )
        .await
    }

    async fn serve_until<R, S>(
        service_name: impl Into<String>,
        app: Router,
        interface_addr: SocketAddr,
        mut runtime: R,
        shutdown: S,
    ) -> CoreResult<()>
    where
        R: ServiceRuntime,
        S: Future<Output = CoreResult<()>> + Send,
    {
        let started = Self::start_on(service_name, app, interface_addr).await?;

        if let Err(error) = runtime.start(started.lifecycle()).await {
            started.begin_draining("runtime.start_failed");
            let _ = runtime.stop().await;
            let _ = started.shutdown_http().await;
            started.mark_stopped();
            return Err(error);
        }

        started.mark_ready();
        let signal_result = shutdown.await;
        let reason = if signal_result.is_ok() {
            "shutdown.requested"
        } else {
            "shutdown.signal_failed"
        };

        started.begin_draining(reason);
        let drain_result = tokio::time::timeout(DEFAULT_DRAIN_TIMEOUT, async {
            runtime.begin_drain().await?;
            started.wait_for_in_flight_requests().await;
            Ok::<(), CoreError>(())
        })
        .await
        .map_err(|_| {
            CoreError::new(
                CoreErrorKind::Timeout,
                "interface.drain_timeout",
                format!(
                    "service drain did not complete within {} seconds",
                    DEFAULT_DRAIN_TIMEOUT.as_secs()
                ),
            )
        })
        .and_then(|result| result);
        let http_result = started.shutdown_http().await;
        let stop_result = runtime.stop().await;
        started.mark_stopped();

        signal_result?;
        drain_result?;
        http_result?;
        stop_result
    }
}

impl StartedServiceInterface {
    pub fn mark_ready(&self) {
        self.lifecycle.mark_ready();
    }

    pub fn mark_not_ready(&self, reason: impl Into<String>) {
        self.lifecycle.mark_not_ready(reason);
    }

    pub fn begin_draining(&self, reason: impl Into<String>) {
        self.lifecycle.begin_draining(reason);
    }

    pub fn mark_stopped(&self) {
        self.lifecycle.mark_stopped();
    }

    pub fn lifecycle(&self) -> ServiceLifecycle {
        self.lifecycle.clone()
    }

    pub async fn wait_for_in_flight_requests(&self) {
        self.lifecycle.wait_for_in_flight_requests().await;
    }

    pub async fn shutdown_http(&self) -> CoreResult<()> {
        let _ = self.shutdown_sender.send(());
        if let Some(server_task) = self.server_task.lock().await.take() {
            server_task.await.map_err(|error| {
                CoreError::new(
                    CoreErrorKind::Internal,
                    "interface.server_task.failed",
                    format!("interface HTTP server task failed: {error}"),
                )
            })?;
        }
        Ok(())
    }
}

impl ServiceLifecycle {
    pub fn mark_ready(&self) {
        self.interface.mark_ready();
    }

    pub fn mark_not_ready(&self, reason: impl Into<String>) {
        self.interface.mark_not_ready(reason);
    }

    pub fn begin_draining(&self, reason: impl Into<String>) {
        self.interface.begin_draining(reason);
    }

    pub fn mark_stopped(&self) {
        self.interface.mark_stopped();
    }

    pub fn snapshot(&self) -> HealthSnapshot {
        self.interface.snapshot()
    }

    pub async fn wait_for_in_flight_requests(&self) {
        self.interface.wait_for_in_flight_requests().await;
    }
}

impl Drop for InFlightRequest {
    fn drop(&mut self) {
        let became_idle = {
            let mut state = self.interface.state.lock().unwrap();
            state.in_flight_requests -= 1;
            state.in_flight_requests == 0
        };

        if became_idle {
            self.interface.idle.notify_waiters();
        }
    }
}

pub fn default_interface_addr() -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 8080)
}

pub fn health_router(interface: ServiceInterfaceBoundary) -> Router {
    Router::new()
        .route("/live", get(live_handler))
        .route("/ready", get(ready_handler))
        .route("/health", get(health_handler))
        .with_state(interface)
}

async fn bind_listener(addr: SocketAddr, kind: &str) -> CoreResult<TcpListener> {
    TcpListener::bind(addr).await.map_err(|error| {
        CoreError::new(
            CoreErrorKind::UnavailableDependency,
            format!("interface.{kind}_bind_failed"),
            format!("failed to bind {kind} HTTP listener: {error}"),
        )
    })
}

fn local_addr(listener: &TcpListener, kind: &str) -> CoreResult<SocketAddr> {
    listener.local_addr().map_err(|error| {
        CoreError::new(
            CoreErrorKind::Internal,
            format!("interface.{kind}_local_addr.unavailable"),
            format!("failed to read {kind} HTTP listener address: {error}"),
        )
    })
}

async fn wait_for_shutdown_signal() -> CoreResult<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};

        let mut terminate = signal(SignalKind::terminate()).map_err(|error| {
            CoreError::new(
                CoreErrorKind::Internal,
                "interface.shutdown_signal.unavailable",
                format!("failed to listen for SIGTERM: {error}"),
            )
        })?;

        tokio::select! {
            result = tokio::signal::ctrl_c() => result.map_err(|error| {
                CoreError::new(
                    CoreErrorKind::Internal,
                    "interface.shutdown_signal.unavailable",
                    format!("failed to listen for Ctrl-C: {error}"),
                )
            })?,
            _ = terminate.recv() => {},
        }
    }

    #[cfg(not(unix))]
    {
        tokio::signal::ctrl_c().await.map_err(|error| {
            CoreError::new(
                CoreErrorKind::Internal,
                "interface.shutdown_signal.unavailable",
                format!("failed to listen for Ctrl-C: {error}"),
            )
        })?;
    }

    Ok(())
}

async fn require_ready(
    State(interface): State<ServiceInterfaceBoundary>,
    request: Request,
    next: Next,
) -> Response {
    let Some(_request) = interface.try_admit() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };

    next.run(request).await
}

async fn live_handler(State(interface): State<ServiceInterfaceBoundary>) -> impl IntoResponse {
    let status = if interface.is_live() {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    let body = LiveResponse {
        status: if interface.is_live() { "live" } else { "dead" },
    };
    (status, Json(body))
}

async fn ready_handler(State(interface): State<ServiceInterfaceBoundary>) -> impl IntoResponse {
    if interface.is_ready() {
        (
            StatusCode::OK,
            Json(ReadyResponse {
                status: "ready",
                reason: None,
            }),
        )
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ReadyResponse {
                status: "not_ready",
                reason: interface.not_ready_reason(),
            }),
        )
    }
}

async fn health_handler(State(interface): State<ServiceInterfaceBoundary>) -> impl IntoResponse {
    let snapshot = interface.snapshot();
    Json(HealthResponse {
        service_name: snapshot.service_name.as_str().to_owned(),
        lifecycle: lifecycle_status(&snapshot.lifecycle),
        live: interface.is_live(),
        readiness: readiness_response(&snapshot.readiness),
        drain: drain_response(&snapshot.drain),
    })
}

fn lifecycle_status(lifecycle: &LifecycleState) -> &'static str {
    match lifecycle {
        LifecycleState::Starting => "starting",
        LifecycleState::Running => "running",
        LifecycleState::Draining => "draining",
        LifecycleState::Stopped => "stopped",
    }
}

fn readiness_response(readiness: &ReadinessState) -> ReadyResponse {
    match readiness {
        ReadinessState::Ready => ReadyResponse {
            status: "ready",
            reason: None,
        },
        ReadinessState::NotReady { reason } => ReadyResponse {
            status: "not_ready",
            reason: Some(reason.as_str().to_owned()),
        },
    }
}

fn drain_response(drain: &DrainState) -> DrainResponse {
    match drain {
        DrainState::NotDraining => DrainResponse {
            status: "not_draining",
            reason: None,
        },
        DrainState::Draining { reason } => DrainResponse {
            status: "draining",
            reason: Some(reason.as_str().to_owned()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use axum::{
        body::{Body, to_bytes},
        http::Request,
    };
    use serde_json::Value;
    use shared_libs_core::TraceId;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
        sync::Notify,
        time::{Duration, timeout},
    };
    use tower::ServiceExt;

    fn envelope() -> RequestEnvelope {
        RequestEnvelope::new(
            TraceContext {
                trace_id: TraceId::new("t-001"),
                request_id: RequestId::new("r-001"),
            },
            "order-service",
            Some("idem-abc".into()),
            Deadline::none(),
            Some(ReasonCode::new("order.append")),
        )
    }

    async fn get_json(app: Router, path: &str) -> (StatusCode, Value) {
        let response = app
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap())
    }

    async fn get_response(addr: SocketAddr, path: &str) -> String {
        let mut stream = TcpStream::connect(addr).await.unwrap();
        let request =
            format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        response
    }

    #[test]
    fn always_accept_returns_accept() {
        assert_eq!(
            AlwaysAccept.check_admission(&envelope()),
            AdmissionDecision::Accept
        );
    }

    #[test]
    fn request_and_admission_vocabulary_use_core_types() {
        let envelope = envelope();
        assert_eq!(envelope.request_id().as_str(), "r-001");
        assert_eq!(envelope.trace.trace_id.as_str(), "t-001");
        assert_eq!(
            AdmissionDecision::Shed {
                reason: ReasonCode::new("runtime.draining")
            },
            AdmissionDecision::Shed {
                reason: ReasonCode::new("runtime.draining")
            }
        );
    }

    #[test]
    fn starts_live_but_not_ready() {
        let interface = ServiceInterfaceBoundary::new("journal-server");
        assert!(interface.is_live());
        assert!(!interface.is_ready());
        assert_eq!(
            interface.not_ready_reason().as_deref(),
            Some("runtime.starting")
        );
        assert_eq!(interface.snapshot().lifecycle, LifecycleState::Starting);
    }

    #[test]
    fn lifecycle_transitions_preserve_operational_state() {
        let interface = ServiceInterfaceBoundary::new("journal-server");
        interface.mark_ready();
        assert!(interface.is_ready());
        interface.mark_not_ready("dependency.unavailable");
        assert!(interface.is_live());
        assert_eq!(
            interface.not_ready_reason().as_deref(),
            Some("dependency.unavailable")
        );
        interface.begin_draining("deploy.rolling_restart");
        let snapshot = interface.snapshot();
        assert_eq!(snapshot.lifecycle, LifecycleState::Draining);
        assert_eq!(
            snapshot.drain,
            DrainState::Draining {
                reason: ReasonCode::new("deploy.rolling_restart")
            }
        );
        interface.mark_stopped();
        assert!(!interface.is_live());
        assert!(!interface.is_ready());
    }

    #[test]
    fn exposes_runtime_context_and_accepts_observability_calls() {
        let interface = ServiceInterfaceBoundary::new("journal-server");
        let trace = TraceContext {
            trace_id: TraceId::new("trace-1"),
            request_id: RequestId::new("request-1"),
        };
        assert_eq!(interface.runtime_context(trace.clone()).trace, trace);
        interface.record_counter("appends_total", 1, &[("stream", "input")]);
        interface.record_gauge("replication_lag", 3.0, &[]);
    }

    #[tokio::test]
    async fn health_routes_expose_liveness_readiness_and_snapshot() {
        let interface = ServiceInterfaceBoundary::new("journal-server");
        let (live_status, live) = get_json(health_router(interface.clone()), "/live").await;
        assert_eq!(live_status, StatusCode::OK);
        assert_eq!(live["status"], "live");

        let (not_ready_status, not_ready) =
            get_json(health_router(interface.clone()), "/ready").await;
        assert_eq!(not_ready_status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(not_ready["reason"], "runtime.starting");

        interface.mark_ready();
        let (health_status, health) = get_json(health_router(interface), "/health").await;
        assert_eq!(health_status, StatusCode::OK);
        assert_eq!(health["service_name"], "journal-server");
        assert_eq!(health["lifecycle"], "running");
        assert_eq!(health["readiness"]["status"], "ready");
    }

    #[tokio::test]
    async fn start_on_gates_business_requests_by_interface_state() {
        async fn ping() -> &'static str {
            "pong"
        }

        let app = Router::new().route("/ping", get(ping));
        let started = ServiceInterfaceBoundary::start_on(
            "matching-service",
            app,
            "127.0.0.1:0".parse().unwrap(),
        )
        .await
        .unwrap();

        let not_ready = get_response(started.interface_local_addr, "/ping").await;
        assert!(
            not_ready.starts_with("HTTP/1.1 503 Service Unavailable"),
            "{not_ready}"
        );

        let live = get_response(started.interface_local_addr, "/ops/live").await;
        assert!(live.starts_with("HTTP/1.1 200 OK"), "{live}");

        let not_ready_health = get_response(started.interface_local_addr, "/ops/ready").await;
        assert!(
            not_ready_health.starts_with("HTTP/1.1 503 Service Unavailable"),
            "{not_ready_health}"
        );

        started.mark_ready();
        let ready = get_response(started.interface_local_addr, "/ping").await;
        assert!(ready.starts_with("HTTP/1.1 200 OK"), "{ready}");
        assert!(ready.ends_with("\r\n\r\npong"), "{ready}");

        let ready_health = get_response(started.interface_local_addr, "/ops/ready").await;
        assert!(
            ready_health.starts_with("HTTP/1.1 200 OK"),
            "{ready_health}"
        );

        started.begin_draining("shutdown.requested");
        let draining = get_response(started.interface_local_addr, "/ping").await;
        assert!(
            draining.starts_with("HTTP/1.1 503 Service Unavailable"),
            "{draining}"
        );
    }

    #[tokio::test]
    async fn drain_waits_for_an_in_flight_business_request() {
        async fn slow(
            State((entered, release)): State<(Arc<Notify>, Arc<Notify>)>,
        ) -> &'static str {
            entered.notify_one();
            release.notified().await;
            "done"
        }

        let entered = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        let app = Router::new()
            .route("/slow", get(slow))
            .with_state((entered.clone(), release.clone()));
        let started = ServiceInterfaceBoundary::start_on(
            "matching-service",
            app,
            "127.0.0.1:0".parse().unwrap(),
        )
        .await
        .unwrap();

        started.mark_ready();
        let request = tokio::spawn(get_response(started.interface_local_addr, "/slow"));
        entered.notified().await;

        started.begin_draining("shutdown.requested");
        let wait = started.wait_for_in_flight_requests();
        tokio::pin!(wait);
        assert!(timeout(Duration::from_millis(20), &mut wait).await.is_err());

        release.notify_one();
        wait.await;

        let response = request.await.unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
        started.shutdown_http().await.unwrap();
    }

    #[tokio::test]
    async fn serve_until_runs_the_business_runtime_lifecycle_in_order() {
        struct RecordingRuntime {
            events: Arc<Mutex<Vec<&'static str>>>,
        }

        #[async_trait]
        impl ServiceRuntime for RecordingRuntime {
            async fn start(&mut self, _lifecycle: ServiceLifecycle) -> CoreResult<()> {
                self.events.lock().unwrap().push("start");
                Ok(())
            }

            async fn begin_drain(&mut self) -> CoreResult<()> {
                self.events.lock().unwrap().push("begin_drain");
                Ok(())
            }

            async fn stop(&mut self) -> CoreResult<()> {
                self.events.lock().unwrap().push("stop");
                Ok(())
            }
        }

        let events = Arc::new(Mutex::new(Vec::new()));
        let runtime = RecordingRuntime {
            events: events.clone(),
        };

        ServiceInterfaceBoundary::serve_until(
            "matching-service",
            Router::new(),
            "127.0.0.1:0".parse().unwrap(),
            runtime,
            async { Ok(()) },
        )
        .await
        .unwrap();

        assert_eq!(*events.lock().unwrap(), ["start", "begin_drain", "stop"]);
    }

    #[tokio::test]
    async fn serve_until_stops_a_partially_started_runtime_after_start_failure() {
        struct FailingRuntime {
            events: Arc<Mutex<Vec<&'static str>>>,
        }

        #[async_trait]
        impl ServiceRuntime for FailingRuntime {
            async fn start(&mut self, _lifecycle: ServiceLifecycle) -> CoreResult<()> {
                self.events.lock().unwrap().push("start");
                Err(CoreError::new(
                    CoreErrorKind::UnavailableDependency,
                    "runtime.dependency_unavailable",
                    "dependency unavailable",
                ))
            }

            async fn begin_drain(&mut self) -> CoreResult<()> {
                panic!("begin_drain must not run after start failure");
            }

            async fn stop(&mut self) -> CoreResult<()> {
                self.events.lock().unwrap().push("stop");
                Ok(())
            }
        }

        let events = Arc::new(Mutex::new(Vec::new()));
        let result = ServiceInterfaceBoundary::serve_until(
            "matching-service",
            Router::new(),
            "127.0.0.1:0".parse().unwrap(),
            FailingRuntime {
                events: events.clone(),
            },
            async { Ok(()) },
        )
        .await;

        assert_eq!(
            result.unwrap_err().reason().as_str(),
            "runtime.dependency_unavailable"
        );
        assert_eq!(*events.lock().unwrap(), ["start", "stop"]);
    }

    #[test]
    fn default_addresses_use_standard_ports() {
        assert_eq!(default_interface_addr().to_string(), "0.0.0.0:8080");
    }
}
