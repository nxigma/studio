//! Helpers shared by the integration tests.
#![allow(dead_code)]

use std::sync::Arc;
use std::time::Duration;

use nxigma_studio_core::{ResourceId, StudioBuilder};
use nxigma_studio_orchestrator::{Orchestrator, Status};
use tokio::net::TcpListener;

pub fn orchestrator(b: StudioBuilder) -> Orchestrator {
    Orchestrator::new(Arc::new(b.build().unwrap()))
}

/// Polls until `pred` holds for the resource's status (10 s max).
pub async fn wait_for(o: &Orchestrator, id: ResourceId, pred: impl Fn(&Status) -> bool) -> Status {
    for _ in 0..200 {
        let s = o.status(id);
        if pred(&s) {
            return s;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("timeout, status = {:?}", o.status(id));
}

pub fn is_failed(s: &Status) -> bool {
    matches!(s, Status::Failed { .. })
}

/// A port that is free right now (closed again before returning).
pub async fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port()
}
