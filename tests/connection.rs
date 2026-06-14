//! Tests for `ConnectionType`, `HostConfig`, `HostStatus`, and `HostCommand`.

mod common;

use std::path::PathBuf;

use container_viz::model::{ConnectionType, HostCommand, HostConfig, HostStatus};

#[test]
fn default_socket_is_local_unix() {
    let conn = ConnectionType::default_socket();
    assert!(conn.is_local());
    assert_eq!(conn.bollard_addr(), "unix:///var/run/docker.sock");
}

#[test]
fn tcp_connection_is_not_local() {
    let conn = ConnectionType::Tcp {
        host: "192.168.1.100".into(),
        port: 2376,
        tls: true,
        cert_path: None,
        ca_cert: None,
    };
    assert!(!conn.is_local());
    assert_eq!(conn.bollard_addr(), "tcp://192.168.1.100:2376");
    assert!(conn.socket_path().is_none(), "tcp hosts have no socket path");
}

#[test]
fn socket_path_strips_url_prefix() {
    let conn = ConnectionType::Unix {
        socket: PathBuf::from("unix:///var/run/docker.sock"),
    };
    assert_eq!(conn.socket_path().as_deref(), Some("/var/run/docker.sock"));
}

#[test]
fn socket_path_passes_through_bare_path() {
    let conn = ConnectionType::Unix {
        socket: PathBuf::from("/var/run/docker.sock"),
    };
    assert_eq!(conn.socket_path().as_deref(), Some("/var/run/docker.sock"));
}

#[test]
fn host_config_display_name_includes_address() {
    let host = HostConfig::new("local".into(), ConnectionType::default_socket());
    assert_eq!(host.display_name(), "local (unix:///var/run/docker.sock)");
    assert!(host.is_local());
}

#[test]
fn host_status_labels() {
    assert_eq!(HostStatus::Connecting.label(), "Connecting");
    assert_eq!(HostStatus::Connected.label(), "Connected");
    assert_eq!(HostStatus::Unreachable("boom".into()).label(), "Unreachable");
}

#[test]
fn only_lifecycle_mutations_are_destructive() {
    assert!(HostCommand::StopContainer("a".into()).is_destructive());
    assert!(HostCommand::RestartContainer("a".into()).is_destructive());
    assert!(HostCommand::RemoveContainer("a".into()).is_destructive());

    assert!(!HostCommand::StartContainer("a".into()).is_destructive());
    assert!(!HostCommand::PullImage("a".into()).is_destructive());
    assert!(!HostCommand::ExecShell("a".into()).is_destructive());
    assert!(
        !HostCommand::TailLogs { id: "a".into(), lines: 100, timestamps: false }.is_destructive()
    );
}

#[test]
fn host_command_labels_are_human_readable() {
    assert_eq!(HostCommand::StartContainer("a".into()).label(), "Start container");
    assert_eq!(HostCommand::RemoveContainer("a".into()).label(), "Remove container");
    assert_eq!(HostCommand::Shutdown.label(), "Shutdown");
}
