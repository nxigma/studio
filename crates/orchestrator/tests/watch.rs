//! Watch & restart behaviour.

mod common;

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::{orchestrator, wait_for};
use nxigma_studio_core::Studio;
use nxigma_studio_orchestrator::Status;

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(dir.join("src")).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn restart_stops_and_starts_resource() {
    let mut b = Studio::builder();
    let id = b.add_executable("echoer", "sh", &["-c", "echo boot; sleep 30"]).id();
    let o = orchestrator(b);
    o.start_all().await;
    wait_for(&o, id, |s| *s == Status::Running).await;
    tokio::time::sleep(Duration::from_millis(200)).await;

    o.restart(id).await;
    wait_for(&o, id, |s| *s == Status::Running).await;
    tokio::time::sleep(Duration::from_millis(200)).await;

    let boots = o.logs(id).iter().filter(|l| l.line == "boot").count();
    assert_eq!(boots, 2);
    o.shutdown(Duration::from_secs(5)).await;
}

#[tokio::test]
async fn watcher_restarts_project_on_source_change_unless_stopped() {
    let tmp = TempDir::new("studio-watch-test");
    fs::write(
        tmp.0.join("Cargo.toml"),
        "[package]\nname = \"tiny-watch-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    let main_rs = tmp.0.join("src/main.rs");
    fs::write(&main_rs, "fn main() { println!(\"v1\"); std::thread::sleep(std::time::Duration::from_secs(30)); }\n")
        .unwrap();

    let mut b = Studio::builder();
    let id = b.add_project("tiny", tmp.0.to_str().unwrap()).with_watch().id();
    let o = orchestrator(b);
    o.start_watching();
    o.start_all().await;

    // Wait for first run to print "v1".
    for _ in 0..200 {
        if o.logs(id).iter().any(|l| l.line == "v1") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(o.logs(id).iter().any(|l| l.line == "v1"));

    // Modify source file -> watcher detects change and restarts.
    tokio::time::sleep(Duration::from_millis(1100)).await;
    fs::write(&main_rs, "fn main() { println!(\"v2\"); std::thread::sleep(std::time::Duration::from_secs(30)); }\n")
        .unwrap();

    for _ in 0..200 {
        if o.logs(id).iter().any(|l| l.line == "v2") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(o.logs(id).iter().any(|l| l.line.contains("change detected, restarting")));
    assert!(o.logs(id).iter().any(|l| l.line == "v2"));

    // If manually stopped, file edits must not auto-start it again.
    o.stop(id);
    wait_for(&o, id, |s| *s == Status::Stopped).await;
    tokio::time::sleep(Duration::from_millis(1100)).await;
    fs::write(&main_rs, "fn main() { println!(\"v3\"); }\n").unwrap();
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert_eq!(o.status(id), Status::Stopped);

    o.shutdown(Duration::from_secs(5)).await;
}
