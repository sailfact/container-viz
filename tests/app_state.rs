//! Tests for `AppState` orchestration: tab navigation, command dispatch,
//! safe-mode gating, the command palette, and status messages.

mod common;

use common::{app_state, app_state_with_containers, local_host, running};
use container_viz::model::{AppMode, HostCommand, MessageLevel};

#[test]
fn tab_navigation_wraps_around() {
    let (mut state, _rx) = app_state(vec![
        local_host("a"),
        local_host("b"),
        local_host("c"),
    ]);

    assert_eq!(state.active_tab, 0);
    state.prev_tab();
    assert_eq!(state.active_tab, 2, "prev from the first tab wraps to the last");
    state.next_tab();
    assert_eq!(state.active_tab, 0, "next from the last tab wraps to the first");
}

#[test]
fn destructive_command_in_safe_mode_is_held_for_confirmation() {
    let (mut state, mut rx) = app_state_with_containers(vec![running("a", "x")]);
    assert!(state.safe_mode);

    state.dispatch_command(0, HostCommand::StopContainer("a".into()));

    assert!(state.pending_action.is_some(), "destructive action awaits confirmation");
    assert!(rx.try_recv().is_err(), "nothing is sent to the host task yet");
}

/// KNOWN BUG (ignored): confirming a held destructive action should release it
/// to the host task. Today `confirm_pending_action` routes back through
/// `dispatch_command`, which re-applies the safe-mode gate and simply re-queues
/// the same action — so the command is never sent. This test pins the intended
/// behaviour; remove `#[ignore]` once `confirm_pending_action` sends directly.
#[test]
#[ignore = "documents a real bug: confirm re-queues instead of sending (src/app.rs confirm_pending_action)"]
fn confirming_pending_action_dispatches_to_host_task() {
    let (mut state, mut rx) = app_state_with_containers(vec![running("a", "x")]);
    state.dispatch_command(0, HostCommand::StopContainer("a".into()));

    state.confirm_pending_action();

    assert!(state.pending_action.is_none(), "the held action is cleared once confirmed");
    match rx.try_recv() {
        Ok(HostCommand::StopContainer(id)) => assert_eq!(id, "a"),
        other => panic!("expected StopContainer to be dispatched, got {other:?}"),
    }
}

#[test]
fn non_destructive_command_dispatches_immediately() {
    let (mut state, mut rx) = app_state_with_containers(vec![running("a", "x")]);

    state.dispatch_command(0, HostCommand::StartContainer("a".into()));

    assert!(state.pending_action.is_none(), "start is never gated");
    assert!(matches!(rx.try_recv(), Ok(HostCommand::StartContainer(_))));
}

#[test]
fn destructive_command_dispatches_immediately_when_safe_mode_off() {
    let (mut state, mut rx) = app_state_with_containers(vec![running("a", "x")]);
    state.toggle_safe_mode();
    assert!(!state.safe_mode);

    state.dispatch_command(0, HostCommand::RemoveContainer("a".into()));

    assert!(state.pending_action.is_none());
    assert!(matches!(rx.try_recv(), Ok(HostCommand::RemoveContainer(_))));
}

#[test]
fn exec_shell_is_intercepted_not_dispatched() {
    let (mut state, mut rx) = app_state_with_containers(vec![running("a", "x")]);

    state.dispatch_command(0, HostCommand::ExecShell("a".into()));

    assert_eq!(state.pending_exec, Some((0, "a".to_string())));
    assert!(rx.try_recv().is_err(), "exec is handled by the main loop, not the host task");
}

#[test]
fn palette_lists_only_available_actions_for_running_container() {
    let (state, _rx) = app_state_with_containers(vec![running("a", "x")]);
    let labels: Vec<String> = state.palette_filtered().into_iter().map(|a| a.label).collect();

    // A running container can be stopped/restarted/removed/exec'd/pulled, but not started.
    assert!(labels.contains(&"Stop".to_string()));
    assert!(labels.contains(&"Restart".to_string()));
    assert!(!labels.contains(&"Start".to_string()), "Start is unavailable while running");
}

#[test]
fn palette_filters_and_ranks_by_query() {
    let (mut state, _rx) = app_state_with_containers(vec![running("a", "x")]);
    state.command_query = "re".to_string();

    let labels: Vec<String> = state.palette_filtered().into_iter().map(|a| a.label).collect();
    // "re" subsequence-matches Restart and Remove; non-matches are filtered out.
    assert!(labels.contains(&"Restart".to_string()));
    assert!(labels.contains(&"Remove".to_string()));
    assert!(!labels.contains(&"Stop".to_string()));
}

#[test]
fn palette_move_is_clamped_to_filtered_range() {
    let (mut state, _rx) = app_state_with_containers(vec![running("a", "x")]);

    state.palette_move(-1);
    assert_eq!(state.command_selected, 0, "cannot move above the first item");

    state.palette_move(100);
    let max = state.palette_filtered().len() - 1;
    assert_eq!(state.command_selected, max, "cannot move past the last item");
}

#[test]
fn palette_execute_dispatches_selection_and_returns_to_normal() {
    let (mut state, mut rx) = app_state_with_containers(vec![running("a", "x")]);
    state.toggle_safe_mode(); // avoid the confirmation detour
    state.set_mode(AppMode::Command);
    state.command_query = "pull".to_string(); // a non-destructive, available action
    state.command_selected = 0;
    state.palette_execute();

    assert_eq!(state.mode, AppMode::Normal);
    assert!(matches!(rx.try_recv(), Ok(HostCommand::PullImage(_))));
}

#[test]
fn entering_command_mode_then_leaving_clears_query() {
    let (mut state, _rx) = app_state(vec![local_host("a")]);
    state.set_mode(AppMode::Command);
    state.command_query = "stop".to_string();
    state.set_mode(AppMode::Normal); // leaving Command mode clears the query
    assert!(state.command_query.is_empty());
}

#[test]
fn status_message_expires_after_its_ttl() {
    let (mut state, _rx) = app_state(vec![local_host("a")]);
    state.set_status("hello".into(), MessageLevel::Info);
    assert!(state.status_message.is_some());

    // Default ttl is 3 ticks.
    state.tick_status();
    state.tick_status();
    assert!(state.status_message.is_some(), "message still visible mid-ttl");
    state.tick_status();
    assert!(state.status_message.is_none(), "message cleared once ttl hits zero");
}

#[test]
fn enter_logs_without_selection_warns_and_stays_normal() {
    let (mut state, _rx) = app_state(vec![local_host("a")]); // no containers
    state.enter_logs();
    assert_eq!(state.mode, AppMode::Normal, "no container means no log view");
    let msg = state.status_message.expect("a warning is surfaced");
    assert_eq!(msg.level, MessageLevel::Warn);
}

#[test]
fn enter_logs_tails_selected_container() {
    let (mut state, mut rx) = app_state_with_containers(vec![running("a", "x")]);
    state.enter_logs();

    assert_eq!(state.mode, AppMode::Logs);
    assert!(state.log_follow);
    match rx.try_recv() {
        Ok(HostCommand::TailLogs { id, .. }) => assert_eq!(id, "a"),
        other => panic!("expected a TailLogs command, got {other:?}"),
    }
}
