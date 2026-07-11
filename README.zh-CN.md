# shared-libs

[English](README.md) | [简体中文](README.zh-CN.md)

面向应用服务的 Rust 共享库。该工作区提供类型化的基础词汇，以及可复用的请求入口、消息可靠性、治理控制和证据边界。

## 当前状态

`service-interface-boundary` 是目前最完整的 crate：它承载业务提供的 Axum Router，提供健康检查，根据就绪状态控制业务流量，并协调托管式启动和关闭。其余边界 crate 目前提供初始契约和 no-op adapter。

## 工作区 Crate

| Crate | 职责 | 状态 |
| --- | --- | --- |
| `shared-libs-core` | 类型化 ID、trace context、deadline 和错误。 | 可用基础能力 |
| `service-interface-boundary` | HTTP 请求入口、健康检查、就绪、drain 和生命周期保护。 | 可用基础能力 |
| `messaging-reliability-boundary` | 消息 envelope 与发布者 / 消费者契约。 | 初始契约 |
| `governance-control-boundary` | 受治理控制的词汇与契约。 | 初始契约 |
| `evidence-boundary` | 证据发布词汇与契约。 | 初始契约 |

## Service Interface Boundary

`service-interface-boundary` 是应用进程的入口。业务服务负责构造领域状态和 Axum `Router`；该边界负责承载 Router 并提供运行时保护。

一个 HTTP listener 同时服务业务路由和平台端点：

| 路径 | 用途 |
| --- | --- |
| `/ops/live` | 报告进程是否存活。 |
| `/ops/ready` | 报告服务是否可以接收新的业务流量。 |
| `/ops/health` | 返回生命周期、就绪和 drain 状态。 |
| 其他路径 | 仅在服务 ready 时进入业务服务提供的 Router。 |

默认监听地址为 `0.0.0.0:8080`。`/ops` 前缀由该边界保留，不应定义业务路由。

### 快速开始

在业务服务中添加工作区依赖：

```toml
[dependencies]
async-trait = "0.1"
axum = "0.8"
service-interface-boundary = { path = "../shared-libs/crates/service-interface-boundary" }
shared-libs-core = { path = "../shared-libs/crates/shared-libs-core" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

构造业务 Router 后启动接口边界：

```rust
use axum::{Router, routing::get};
use service_interface_boundary::ServiceInterfaceBoundary;

async fn ping() -> &'static str {
    "pong"
}

let app = Router::new().route("/ping", get(ping));
let started = ServiceInterfaceBoundary::start("order-service", app).await?;

// 先初始化依赖、恢复状态、启动业务循环。
started.mark_ready();
```

本地测试或特殊部署需要覆盖监听地址时，使用：

```rust
ServiceInterfaceBoundary::start_on(service_name, app, addr)
```

### 托管业务运行时

常驻服务推荐使用 `ServiceInterfaceBoundary::serve(...)`。业务服务实现 `ServiceRuntime`：

```rust
use async_trait::async_trait;
use service_interface_boundary::{ServiceLifecycle, ServiceRuntime};
use shared_libs_core::CoreResult;

struct MatchingRuntime;

#[async_trait]
impl ServiceRuntime for MatchingRuntime {
    async fn start(&mut self, lifecycle: ServiceLifecycle) -> CoreResult<()> {
        // 恢复状态并启动业务循环。
        let _ = lifecycle;
        Ok(())
    }

    async fn begin_drain(&mut self) -> CoreResult<()> {
        // 停止接收新的业务工作，并到达领域安全点。
        Ok(())
    }

    async fn stop(&mut self) -> CoreResult<()> {
        // drain 完成后释放业务资源。
        Ok(())
    }
}
```

在可执行程序中组装 Router 和 runtime：

```rust
ServiceInterfaceBoundary::serve("matching-service", app, runtime).await?;
```

### 生命周期

服务初始处于 `Starting`：进程存活但尚未 ready。`serve(...)` 会在 `ServiceRuntime::start(...)` 成功后自动标记 ready。手动启动时可通过 `StartedServiceInterface` 控制状态：

```rust
started.mark_ready();
started.mark_not_ready("database.unavailable");
started.begin_draining("shutdown.requested");
started.mark_stopped();
```

在 Starting、NotReady、Draining 或 Stopped 状态下，业务请求会得到 `503 Service Unavailable`。在 HTTP server 最终关闭前，`/ops/*` 仍可访问。

使用 `serve(...)` 时，Ctrl-C 或 Unix `SIGTERM` 会触发：

```text
begin_draining
-> ServiceRuntime::begin_drain
-> 最多等待 30 秒，让业务 drain 和已准入的 HTTP handler 完成
-> 优雅关闭 HTTP server
-> ServiceRuntime::stop
-> mark_stopped
```

`ServiceRuntime::begin_drain` 负责等待超过 HTTP 请求生命周期的业务工作，例如撮合循环、排队命令、数据库事务和消息消费。

## 当前限制

- `AdmissionPolicy` 目前只是契约；自动构造 RequestEnvelope 和策略 middleware 尚未实现。
- 认证、授权、幂等强制、deadline 和统一错误响应尚未实现。
- metrics、logs、traces 和 dependency health 方法目前是扩展点，不是具体 adapter。
- WebSocket、流式响应和 detached task 需要服务自行定义 drain 策略。
- `start(...)` 与 `start_on(...)` 是手动 API。不使用 `serve(...)` 时，需要自行调用 `wait_for_in_flight_requests()` 与 `shutdown_http()`。

## 开发

```bash
cargo fmt --all --check
cargo test --workspace
cargo clippy --workspace -- -D warnings
```

业务状态、治理决策和消息 offset 所有权必须保留在 Service Interface Boundary 之外。每个新增的生命周期、路由或请求准入行为都应有聚焦的测试。

## 许可证

仓库当前尚未声明许可证。作为开源包对外发布前，应添加 OSI 认可的许可证。
