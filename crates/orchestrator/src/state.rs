//! Shared runtime state: per-resource status, log buffer and the event bus.
//! This is the only module that locks and mutates that state.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use nxigma_studio_core::{ResourceId, StudioModel};
use tokio::sync::{Notify, broadcast};

use crate::status::{Event, LogLine, Status};

const MAX_LOG_LINES: usize = 1000;

struct Slot {
    status: Status,
    started_at_unix_ms: Option<u64>,
    logs: VecDeque<LogLine>,
    /// Signalled to ask the running process to stop.
    stop: Arc<Notify>,
}

pub(crate) struct StateStore {
    model: Arc<StudioModel>,
    slots: Mutex<HashMap<ResourceId, Slot>>,
    events: broadcast::Sender<Event>,
    watch_stop: Notify,
}

impl StateStore {
    pub(crate) fn new(model: Arc<StudioModel>) -> Self {
        let slots = model
            .resources()
            .iter()
            .map(|r| {
                (
                    r.id,
                    Slot {
                        status: Status::NotStarted,
                        started_at_unix_ms: None,
                        logs: VecDeque::new(),
                        stop: Arc::new(Notify::new()),
                    },
                )
            })
            .collect();
        Self { model, slots: Mutex::new(slots), events: broadcast::channel(1024).0, watch_stop: Notify::new() }
    }

    pub(crate) fn status(&self, id: ResourceId) -> Status {
        self.slots.lock().unwrap()[&id].status.clone()
    }

    pub(crate) fn started_at(&self, id: ResourceId) -> Option<u64> {
        self.slots.lock().unwrap()[&id].started_at_unix_ms
    }

    pub(crate) fn logs(&self, id: ResourceId) -> Vec<LogLine> {
        self.slots.lock().unwrap()[&id].logs.iter().cloned().collect()
    }

    pub(crate) fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.events.subscribe()
    }

    /// Atomically computes a new status from the current one. `None` keeps it.
    /// Returns whether the status changed (and subscribers were notified).
    pub(crate) fn transition(&self, id: ResourceId, f: impl FnOnce(&Status) -> Option<Status>) -> bool {
        let (new, started_at_unix_ms) = {
            let mut slots = self.slots.lock().unwrap();
            let slot = slots.get_mut(&id).unwrap();
            match f(&slot.status) {
                Some(new) if new != slot.status => {
                    match &new {
                        Status::Starting => slot.started_at_unix_ms = Some(now_unix_ms()),
                        Status::Stopped | Status::Exited { .. } | Status::Failed { .. } => {
                            slot.started_at_unix_ms = None;
                        }
                        _ => {}
                    }
                    slot.status = new.clone();
                    (new, slot.started_at_unix_ms)
                }
                _ => return false,
            }
        };
        let resource = self.model.resources()[id.index()].name.clone();
        let _ = self.events.send(Event::Status { resource, status: new, started_at_unix_ms });
        true
    }

    /// Appends to the bounded log buffer and broadcasts the line.
    pub(crate) fn push_log(&self, id: ResourceId, entry: LogLine) {
        {
            let mut slots = self.slots.lock().unwrap();
            let logs = &mut slots.get_mut(&id).unwrap().logs;
            if logs.len() == MAX_LOG_LINES {
                logs.pop_front();
            }
            logs.push_back(entry.clone());
        }
        let _ = self.events.send(Event::Log(entry));
    }

    /// Registers a fresh stop signal for a newly spawned process.
    pub(crate) fn new_stop_signal(&self, id: ResourceId) -> Arc<Notify> {
        let stop = Arc::new(Notify::new());
        self.slots.lock().unwrap().get_mut(&id).unwrap().stop = stop.clone();
        stop
    }

    pub(crate) fn signal_stop(&self, id: ResourceId) {
        self.slots.lock().unwrap()[&id].stop.notify_one();
    }

    pub(crate) fn stop_watchers(&self) {
        self.watch_stop.notify_waiters();
    }

    pub(crate) async fn watcher_stopped(&self) {
        self.watch_stop.notified().await;
    }
}

fn now_unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}
