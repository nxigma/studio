//! File watcher for `watch`-enabled projects (polling snapshot, matching `rustnx watch`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use nxigma_studio_core::{Resource, ResourceKind};

use crate::orchestrator::Orchestrator;
use crate::state::StateStore;
use crate::status::{LogLine, Status};

const WATCH_INTERVAL: Duration = Duration::from_millis(500);
const DEBOUNCE: Duration = Duration::from_millis(150);

/// Spawns one watcher loop per `Project` resource with `watch: true`.
pub(crate) fn spawn_all(orchestrator: &Orchestrator, state: &Arc<StateStore>) {
    for r in orchestrator.model().resources() {
        if !r.watch {
            continue;
        }
        if let ResourceKind::Project { path } = &r.kind {
            tokio::spawn(watch_project(
                orchestrator.clone(),
                state.clone(),
                r.clone(),
                PathBuf::from(path),
            ));
        }
    }
}

async fn watch_project(o: Orchestrator, state: Arc<StateStore>, r: Resource, root: PathBuf) {
    let mut last = snapshot(&root);
    loop {
        tokio::select! {
            _ = state.watcher_stopped() => return,
            _ = tokio::time::sleep(WATCH_INTERVAL) => {}
        }

        let next = snapshot(&root);
        if next == last {
            continue;
        }

        // Brief debounce so multi-file saves settle into one restart.
        tokio::time::sleep(DEBOUNCE).await;
        last = snapshot(&root);

        // Don't wake up resources that are not started or were stopped manually.
        if matches!(o.status(r.id), Status::NotStarted | Status::Stopped) {
            continue;
        }

        state.push_log(
            r.id,
            LogLine {
                resource: r.name.clone(),
                stream: "stdout",
                line: "[studio] change detected, restarting...".into(),
            },
        );
        o.restart(r.id).await;
    }
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, SystemTime> {
    let mut files = BTreeMap::new();
    collect(root, &mut files);
    files
}

fn collect(dir: &Path, out: &mut BTreeMap<PathBuf, SystemTime>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        if name == "target" || name == ".git" {
            continue;
        }
        if path.is_dir() {
            collect(&path, out);
            continue;
        }
        let watched = name.ends_with(".rs")
            || name == "Cargo.toml"
            || name == "Cargo.lock"
            || (name.starts_with("appsettings") && name.ends_with(".json"));
        if watched && let Ok(meta) = entry.metadata() && let Ok(mtime) = meta.modified() {
            out.insert(path, mtime);
        }
    }
}
