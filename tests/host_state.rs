//! Tests for `HostState` container-list management and navigation.

mod common;

use common::{container, local_host, running};
use container_viz::model::{ContainerState, HostState};

fn host_with(containers: Vec<container_viz::model::ContainerInfo>) -> HostState {
    let mut host = HostState::new(local_host("local"));
    host.apply_container_list(containers);
    host
}

#[test]
fn apply_container_list_resets_selection() {
    let mut host = host_with(vec![running("a", "x"), running("b", "y")]);
    host.selected = 1;
    host.apply_container_list(vec![running("c", "z")]);
    assert_eq!(host.selected, 0, "selection resets to top on a fresh snapshot");
}

#[test]
fn navigation_clamps_at_both_ends() {
    let mut host = host_with(vec![running("a", "x"), running("b", "y"), running("c", "z")]);

    host.prev_container();
    assert_eq!(host.selected, 0, "prev at top is a no-op");

    host.next_container();
    host.next_container();
    host.next_container(); // one past the end
    assert_eq!(host.selected, 2, "next stops at the last row");

    host.jump_top();
    assert_eq!(host.selected, 0);
    host.jump_bottom();
    assert_eq!(host.selected, 2);
}

#[test]
fn navigation_on_empty_list_is_safe() {
    let mut host = host_with(vec![]);
    host.next_container();
    host.prev_container();
    host.jump_bottom();
    assert_eq!(host.selected, 0);
    assert!(host.selected_container().is_none());
}

#[test]
fn selected_container_returns_current_row() {
    let mut host = host_with(vec![running("a", "x"), running("b", "y")]);
    host.next_container();
    assert_eq!(host.selected_container().unwrap().id, "b");
}

#[test]
fn apply_stats_update_targets_matching_container() {
    let mut host = host_with(vec![running("a", "x"), running("b", "y")]);
    host.apply_stats_update("b", 42.0, 1024, 10, 20);

    let b = host.containers.iter().find(|c| c.id == "b").unwrap();
    assert_eq!(b.cpu_percent, 42.0);
    assert_eq!(b.mem_usage, 1024);
    assert_eq!(b.net_rx, 10);
    assert_eq!(b.net_tx, 20);

    let a = host.containers.iter().find(|c| c.id == "a").unwrap();
    assert_eq!(a.cpu_percent, 0.0, "other containers are untouched");
}

#[test]
fn apply_stats_update_for_unknown_id_is_noop() {
    let mut host = host_with(vec![running("a", "x")]);
    host.apply_stats_update("missing", 99.0, 1, 1, 1);
    assert_eq!(host.containers[0].cpu_percent, 0.0);
}

#[test]
fn append_log_line_is_bounded() {
    let mut host = host_with(vec![running("a", "x")]);
    for i in 0..1100 {
        host.append_log_line("a", format!("line {i}"));
    }
    let logs = &host.containers[0].log_lines;
    assert_eq!(logs.len(), 1000, "log ring buffer is capped at capacity");
    assert_eq!(logs.front().unwrap(), "line 100", "oldest lines are dropped");
    assert_eq!(logs.back().unwrap(), "line 1099");
}

#[test]
fn running_and_total_counts() {
    let host = host_with(vec![
        running("a", "x"),
        running("b", "y"),
        container("c", "z", ContainerState::Exited),
    ]);
    assert_eq!(host.running_count(), 2);
    assert_eq!(host.total_count(), 3);
}

#[test]
fn grouped_by_compose_sorts_with_ungrouped_last() {
    let mut zebra = running("a", "zebra");
    zebra.compose_project = Some("zebra".to_string());
    let mut apple = running("b", "apple");
    apple.compose_project = Some("apple".to_string());
    let loner = running("c", "loner"); // no compose project

    let host = host_with(vec![zebra, apple, loner]);
    let groups = host.grouped_by_compose();

    let names: Vec<&str> = groups.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, vec!["apple", "zebra", "ungrouped"]);
}
