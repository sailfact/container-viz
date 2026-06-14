//! Shared test fixtures and builders.
//!
//! `ContainerInfo`, `HostState`, and `AppState` carry a lot of fields and have
//! no terse constructors, so the integration tests lean on these helpers to
//! build instances without boilerplate. Living under `tests/common/` keeps it
//! out of the auto-discovered test-target list.
//!
//! Each integration-test binary links `common` separately and uses only a
//! subset of the helpers, so unused-function warnings here are expected noise.
#![allow(dead_code)]

use std::collections::VecDeque;
use std::time::Duration;

use tokio::sync::mpsc;

use container_viz::config::AppConfig;
use container_viz::model::{
    AppState, ConnectionType, ContainerInfo, ContainerState, HostCommand, HostConfig,
};

/// Build a `ContainerInfo` with sensible defaults; tweak the returned value in
/// the test for the fields under test.
pub fn container(id: &str, name: &str, state: ContainerState) -> ContainerInfo {
    ContainerInfo {
        id: id.to_string(),
        name: name.to_string(),
        image: "alpine:latest".to_string(),
        state,
        status: state.label().to_string(),
        uptime: Some(Duration::from_secs(3600)),
        compose_project: None,
        ports: Vec::new(),
        cpu_percent: 0.0,
        mem_usage: 0,
        mem_limit: 0,
        cpu_history: VecDeque::new(),
        mem_history: VecDeque::new(),
        net_rx: 0,
        net_tx: 0,
        log_lines: VecDeque::new(),
    }
}

/// A running container shortcut.
pub fn running(id: &str, name: &str) -> ContainerInfo {
    container(id, name, ContainerState::Running)
}

/// A local Unix-socket host config.
pub fn local_host(name: &str) -> HostConfig {
    HostConfig::new(name.to_string(), ConnectionType::default_socket())
}

/// Build an `AppState` over the given host configs, returning the state plus the
/// receiver ends so a test can assert on dispatched commands.
pub fn app_state(hosts: Vec<HostConfig>) -> (AppState, Vec<mpsc::Receiver<HostCommand>>) {
    let mut txs = Vec::new();
    let mut rxs = Vec::new();
    for _ in &hosts {
        let (tx, rx) = mpsc::channel(16);
        txs.push(tx);
        rxs.push(rx);
    }
    let config = AppConfig {
        hosts,
        ..AppConfig::default()
    };
    (AppState::new(config, txs), rxs)
}

/// Convenience: a single-host `AppState` whose one host already holds `containers`.
pub fn app_state_with_containers(
    containers: Vec<ContainerInfo>,
) -> (AppState, mpsc::Receiver<HostCommand>) {
    let (mut state, mut rxs) = app_state(vec![local_host("local")]);
    state.hosts[0].apply_container_list(containers);
    (state, rxs.pop().unwrap())
}
