//! Turning a `HostConfig` into a live, pinged `Docker` client.

use std::path::Path;

use anyhow::{Context, Result};
use bollard::Docker;

use crate::model::{ConnectionType, HostConfig};

const CONNECT_TIMEOUT_S: u64 = 30;

pub(super) async fn connect(config: &HostConfig) -> Result<Docker> {
    let docker = match &config.connection {
        ConnectionType::Unix { .. } => {
            // socket_path strips any `unix://` prefix; safe to unwrap for Unix.
            let path = config.connection.socket_path().unwrap_or_default();
            Docker::connect_with_unix(
                &path,
                CONNECT_TIMEOUT_S,
                bollard::API_DEFAULT_VERSION,
            )
            .context("constructing unix socket client")?
        }
        ConnectionType::Tcp { host, port, tls, cert_path, ca_cert } => {
            let addr = format!("tcp://{host}:{port}");
            if *tls {
                let cert_dir = cert_path
                    .as_deref()
                    .context("tls = true requires cert_path")?;
                connect_tls(&addr, cert_dir, ca_cert.as_deref())?
            } else {
                Docker::connect_with_http(
                    &addr,
                    CONNECT_TIMEOUT_S,
                    bollard::API_DEFAULT_VERSION,
                )
                .context("constructing http client")?
            }
        }
    };

    // Constructors above don't touch the network; ping forces a round-trip
    // so a misconfigured host fails here, not on the first poll.
    docker.ping().await.context("ping")?;
    Ok(docker)
}

/// `cert_dir` holds `cert.pem`/`key.pem`; CA defaults to `ca.pem` alongside
/// them unless overridden by `ca_cert`.
fn connect_tls(addr: &str, cert_dir: &Path, ca_cert: Option<&Path>) -> Result<Docker> {
    let cert = cert_dir.join("cert.pem");
    let key = cert_dir.join("key.pem");
    let ca = ca_cert
        .map(Path::to_path_buf)
        .unwrap_or_else(|| cert_dir.join("ca.pem"));

    // bollard always verifies the peer cert.
    Docker::connect_with_ssl(
        addr,
        &key,
        &cert,
        &ca,
        CONNECT_TIMEOUT_S,
        bollard::API_DEFAULT_VERSION,
    )
    .context("constructing TLS client")
}