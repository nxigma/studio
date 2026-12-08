//! Readiness checks gating dependents.

mod common;

use std::time::Duration;

use common::{free_port, is_failed, orchestrator, wait_for};
use nxigma_studio_core::Studio;
use nxigma_studio_orchestrator::Status;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[tokio::test]
async fn dependent_waits_until_dependency_is_ready() {
    let port = free_port().await;
    let mut b = Studio::builder();
    let db = b.add_executable("db", "sleep", &["30"]).with_port(port).with_tcp_health().id();
    let app = b.add_executable("app", "sleep", &["30"]).with_reference(db).id();
    let o = orchestrator(b);
    o.start_all().await;

    // Port is closed: db stays Starting, app stays Waiting.
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(o.status(db), Status::Starting);
    assert_eq!(o.status(app), Status::Waiting);

    // Open the port: db becomes Running, then app is launched.
    let _listener = TcpListener::bind(("127.0.0.1", port)).await.unwrap();
    wait_for(&o, db, |s| *s == Status::Running).await;
    wait_for(&o, app, |s| *s == Status::Running).await;
    o.shutdown(Duration::from_secs(5)).await;
}

#[tokio::test]
async fn http_health_requires_2xx() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    // Tiny server: 503 for the first request, 200 afterwards.
    tokio::spawn(async move {
        let mut n = 0;
        loop {
            let (mut s, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 256];
            let _ = s.read(&mut buf).await;
            let line = if n == 0 { "HTTP/1.1 503 Service Unavailable" } else { "HTTP/1.1 200 OK" };
            n += 1;
            let _ = s.write_all(format!("{line}\r\ncontent-length: 0\r\n\r\n").as_bytes()).await;
        }
    });
    let mut b = Studio::builder();
    let id = b.add_executable("svc", "sleep", &["30"]).with_port(port).with_http_health("/health").id();
    let o = orchestrator(b);
    o.start_all().await;
    wait_for(&o, id, |s| *s == Status::Running).await; // only after the 200
    o.shutdown(Duration::from_secs(5)).await;
}

#[tokio::test]
async fn not_ready_in_time_fails_and_keeps_the_specific_error() {
    let port = free_port().await;
    let mut b = Studio::builder();
    let id = b
        .add_executable("slow", "sleep", &["30"])
        .with_port(port)
        .with_tcp_health()
        .with_ready_timeout(Duration::from_millis(500))
        .id();
    let o = orchestrator(b);
    o.start_all().await;
    let s = wait_for(&o, id, is_failed).await;
    assert!(matches!(s, Status::Failed { ref error } if error.contains("not ready")));
    // The failure must survive the process being killed (not become "stopped").
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(is_failed(&o.status(id)));
}

#[tokio::test]
async fn stopping_a_waiting_resource_cancels_its_launch() {
    let port = free_port().await;
    let mut b = Studio::builder();
    let db = b.add_executable("db", "sleep", &["30"]).with_port(port).with_tcp_health().id();
    let app = b.add_executable("app", "sleep", &["30"]).with_reference(db).id();
    let o = orchestrator(b);
    o.start_all().await;
    wait_for(&o, app, |s| *s == Status::Waiting).await;
    o.stop(app);
    assert_eq!(o.status(app), Status::Stopped);
    // Even once the dependency becomes ready, the cancelled launch must not spawn.
    let _l = TcpListener::bind(("127.0.0.1", port)).await.unwrap();
    wait_for(&o, db, |s| *s == Status::Running).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(o.status(app), Status::Stopped);
    o.shutdown(Duration::from_secs(5)).await;
}
