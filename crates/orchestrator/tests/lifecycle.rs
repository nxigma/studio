//! Starting, stopping, dependencies, log capture and events.

mod common;

use std::time::Duration;

use common::{is_failed, orchestrator, wait_for};
use nxigma_studio_core::Studio;
use nxigma_studio_orchestrator::{Event, Status};

#[tokio::test]
async fn captures_logs_env_and_exit() {
    let mut b = Studio::builder();
    let id = b
        .add_executable("echoer", "sh", &["-c", "echo hi $STUDIO_RESOURCE_NAME $PORT; echo oops >&2; exit 3"])
        .with_port(1234)
        .id();
    let o = orchestrator(b);
    o.start_all().await;
    let s = wait_for(&o, id, |s| matches!(s, Status::Exited { .. })).await;
    assert_eq!(s, Status::Exited { code: Some(3) });
    let logs = o.logs(id);
    assert!(logs.iter().any(|l| l.stream == "stdout" && l.line == "hi echoer 1234"));
    assert!(logs.iter().any(|l| l.stream == "stderr" && l.line == "oops"));
}

#[tokio::test]
async fn injects_service_discovery_url_for_references() {
    let mut b = Studio::builder();
    let api = b.add_executable("api", "sleep", &["30"]).with_port(4321).id();
    let app = b
        .add_executable("app", "sh", &["-c", "echo url=$services__api__url"])
        .with_reference(api)
        .id();
    let o = orchestrator(b);
    o.start_all().await;
    wait_for(&o, app, |s| matches!(s, Status::Exited { .. })).await;
    assert!(o.logs(app).iter().any(|l| l.line == "url=http://localhost:4321"));
    o.shutdown(Duration::from_secs(5)).await;
}

#[tokio::test]
async fn subscribers_receive_status_and_log_events() {
    let mut b = Studio::builder();
    b.add_executable("e", "sh", &["-c", "echo hello"]);
    let o = orchestrator(b);
    let mut rx = o.subscribe();
    o.start_all().await;
    let (mut saw_log, mut saw_exit) = (false, false);
    while !(saw_log && saw_exit) {
        match tokio::time::timeout(Duration::from_secs(5), rx.recv()).await.unwrap().unwrap() {
            Event::Log(l) => saw_log |= l.line == "hello",
            Event::Status { status: Status::Exited { .. }, .. } => saw_exit = true,
            _ => {}
        }
    }
}

#[tokio::test]
async fn stop_kills_process() {
    let mut b = Studio::builder();
    let id = b.add_executable("sleeper", "sleep", &["30"]).id();
    let o = orchestrator(b);
    o.start_all().await;
    wait_for(&o, id, |s| *s == Status::Running).await;
    o.stop(id);
    wait_for(&o, id, |s| *s == Status::Stopped).await;
}

#[tokio::test]
async fn shutdown_waits_for_processes_to_die() {
    let mut b = Studio::builder();
    let id = b.add_executable("s", "sleep", &["30"]).id();
    let o = orchestrator(b);
    o.start_all().await;
    o.shutdown(Duration::from_secs(5)).await;
    assert_eq!(o.status(id), Status::Stopped);
}

#[tokio::test]
async fn failed_dependency_blocks_dependent() {
    let mut b = Studio::builder();
    let bad = b.add_executable("bad", "definitely-not-a-binary", &[]).id();
    let dep = b.add_executable("dep", "sleep", &["30"]).with_reference(bad).id();
    let o = orchestrator(b);
    o.start_all().await;
    wait_for(&o, bad, is_failed).await;
    wait_for(&o, dep, is_failed).await;
}

#[tokio::test]
async fn starting_a_resource_starts_its_dependencies() {
    let mut b = Studio::builder();
    let db = b.add_executable("db", "sleep", &["30"]).id();
    let app = b.add_executable("app", "sleep", &["30"]).with_reference(db).id();
    let o = orchestrator(b);
    o.start(&o.model().resources()[app.index()].clone());
    wait_for(&o, app, |s| *s == Status::Running).await;
    assert_eq!(o.status(db), Status::Running);
    o.shutdown(Duration::from_secs(5)).await;
}

#[tokio::test]
async fn injects_connection_string_and_runs_custom_command() {
    let mut b = Studio::builder();
    let pg = b.add_postgres("pg").id();
    let api = b
        .add_executable("api", "sleep", &["30"])
        .with_reference(pg)
        .with_command("check-env", "sh", &["-c", "echo conn=$ConnectionStrings__pg"])
        .id();
    let o = orchestrator(b);

    o.run_command(api, "check-env").unwrap();
    for _ in 0..50 {
        if o.logs(api).iter().any(|l| l.line == "conn=postgres://postgres:postgres@localhost:5432/pg") {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("expected ConnectionStrings__pg in logs, got: {:?}", o.logs(api));
}

#[tokio::test]
async fn runs_executable_inside_working_dir() {
    let mut b = Studio::builder();
    let id = b
        .add_executable("pwd-check", "sh", &["-c", "pwd"])
        .with_working_dir("tests")
        .id();
    let o = orchestrator(b);
    o.start_all().await;
    wait_for(&o, id, |s| matches!(s, Status::Exited { .. })).await;
    assert!(o.logs(id).iter().any(|l| l.line.ends_with("/tests")));
}
