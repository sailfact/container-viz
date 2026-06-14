//! Tests for `ContainerInfo` / `ContainerState` pure logic.

mod common;

use std::time::Duration;

use common::{container, running};
use container_viz::model::ContainerState;

#[test]
fn cpu_history_is_capped_at_sparkline_len() {
    let mut c = running("abc", "web");
    // Push well past the 60-sample window.
    for i in 0..100 {
        c.push_cpu_sample(i as f64);
    }
    let spark = c.cpu_sparkline();
    assert_eq!(spark.len(), 60, "history should be capped at the sparkline width");
    assert_eq!(c.cpu_percent, 99.0, "latest sample is retained as current value");
    assert_eq!(*spark.first().unwrap(), 40.0, "oldest samples are dropped first");
    assert_eq!(*spark.last().unwrap(), 99.0);
}

#[test]
fn mem_history_is_capped_and_tracks_latest() {
    let mut c = running("abc", "web");
    for i in 0..70 {
        c.push_mem_sample(i);
    }
    assert_eq!(c.mem_sparkline().len(), 60);
    assert_eq!(c.mem_usage, 69);
}

#[test]
fn mem_percent_handles_zero_limit() {
    let mut c = running("abc", "web");
    c.mem_usage = 500;
    c.mem_limit = 0;
    assert_eq!(c.mem_percent(), 0.0, "no division-by-zero on an unknown limit");

    c.mem_limit = 1000;
    assert_eq!(c.mem_percent(), 50.0);
}

#[test]
fn is_running_reflects_state() {
    assert!(running("a", "x").is_running());
    assert!(!container("a", "x", ContainerState::Exited).is_running());
}

#[test]
fn short_id_truncates_to_twelve_chars() {
    let c = running("0123456789abcdef0123", "web");
    assert_eq!(c.short_id(), "0123456789ab");
}

#[test]
fn short_id_handles_ids_shorter_than_twelve() {
    let c = running("abc", "web");
    assert_eq!(c.short_id(), "abc");
}

#[test]
fn formatted_uptime_chooses_coarsest_unit() {
    let mut c = running("a", "x");

    c.uptime = None;
    assert_eq!(c.formatted_uptime(), "—");

    c.uptime = Some(Duration::from_secs(90)); // 1m30s
    assert_eq!(c.formatted_uptime(), "1m");

    c.uptime = Some(Duration::from_secs(3 * 3600 + 25 * 60)); // 3h25m
    assert_eq!(c.formatted_uptime(), "3h 25m");

    c.uptime = Some(Duration::from_secs(2 * 86400 + 5 * 3600)); // 2d5h
    assert_eq!(c.formatted_uptime(), "2d 5h");
}

#[test]
fn container_state_parses_from_docker_strings() {
    assert_eq!(ContainerState::from("running"), ContainerState::Running);
    assert_eq!(ContainerState::from("paused"), ContainerState::Paused);
    assert_eq!(ContainerState::from("exited"), ContainerState::Exited);
    assert_eq!(ContainerState::from("restarting"), ContainerState::Restarting);
    assert_eq!(ContainerState::from("dead"), ContainerState::Dead);
    assert_eq!(ContainerState::from("nonsense"), ContainerState::Unknown);
}

#[test]
fn container_state_label_round_trips() {
    for state in [
        ContainerState::Running,
        ContainerState::Paused,
        ContainerState::Exited,
        ContainerState::Restarting,
        ContainerState::Dead,
        ContainerState::Unknown,
    ] {
        assert_eq!(ContainerState::from(state.label()), state);
    }
}
