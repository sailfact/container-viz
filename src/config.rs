// config.rs
// Implements AppConfig and HostConfig
// AppConfig is the top-level configuration object, loaded from ~/.config/container-viz/config.toml
use std::path::PathBuf;
use std::fs;
use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::HostConfig;
use crate::model::ConnectionType;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_safe_mode")]
    pub safe_mode: bool,

    #[serde(default = "default_tick_rate", rename = "tick_rate_ms")]
    pub tick_rate: u64,

    #[serde(default = "default_log_tail_lines")]
    pub log_tail_lines: u64,

    #[serde(default)]
    pub hosts: Vec<HostConfig>,
}

impl AppConfig {
    // Reads and parses the TOML config file from disk. A missing file is not an
    // error — it falls back to a single local Unix-socket host so the app runs
    // out of the box. Only a malformed file is fatal.
    pub fn load(&self) -> Result<AppConfig> {
        let path = self.path();
        let contents = match fs::read_to_string(&path) {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(AppConfig::with_default_local_host());
            }
            Err(e) => return Err(e.into()),
        };
        let config: AppConfig = toml::from_str(&contents)?;
        Ok(config)
    }

    // A default config pointing at the local Docker Unix socket — used when no
    // config file exists yet.
    pub fn with_default_local_host() -> Self {
        Self {
            hosts: vec![HostConfig::new("local".to_string(), ConnectionType::default_socket())],
            ..Self::default()
        }
    }
    
    // Writes the current config back to disk, 
    // used after adding/removing hosts
    pub fn save(&self) -> Result<()> {
        let path = self.path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let contents = toml::to_string_pretty(self)?;
        fs::write(path, contents)?;
        Ok(())
    }
    
    // Appends a new HostConfig to the hosts list
    pub fn add_host(&mut self, host: HostConfig) {
        self.hosts.push(host);
    }
    
    // Finds and removes a host by name, 
    // returns bool indicating whether it was found
    pub fn remove_host(&mut self, name: &str) -> bool {
        let before = self.hosts.len();
        self.hosts.retain(|h| h.name != name);
        self.hosts.len() < before
    }
    
    // Returns the resolved filesystem path to the config file
    pub fn path(&self) -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home).join(".config").join("container-viz").join("config.toml")
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            safe_mode: default_safe_mode(),
            tick_rate: default_tick_rate(),
            log_tail_lines: default_log_tail_lines(),
            hosts: Vec::new(),
        }
    }
}

fn default_safe_mode() -> bool {
    true
}
 
fn default_tick_rate() -> u64 {
    1000
}
 
fn default_log_tail_lines() -> u64 {
    100
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ConnectionType;

    // Mirrors the documented format in CLAUDE.md — guards the serde layout.
    const SAMPLE: &str = r#"
safe_mode = true
tick_rate_ms = 1000
log_tail_lines = 100

[[hosts]]
name = "local"
connection = "unix"
socket = "unix:///var/run/docker.sock"

[[hosts]]
name = "remote"
connection = "tcp"
host = "192.168.1.100"
port = 2376
tls = true
cert_path = "~/.docker/certs/remote"
"#;

    #[test]
    fn parses_documented_format() {
        let cfg: AppConfig = toml::from_str(SAMPLE).expect("sample config should parse");

        assert!(cfg.safe_mode);
        assert_eq!(cfg.tick_rate, 1000);
        assert_eq!(cfg.log_tail_lines, 100);
        assert_eq!(cfg.hosts.len(), 2);

        assert_eq!(cfg.hosts[0].name, "local");
        match &cfg.hosts[0].connection {
            ConnectionType::Unix { socket } => {
                assert_eq!(socket.to_string_lossy(), "unix:///var/run/docker.sock");
            }
            other => panic!("expected unix host, got {other:?}"),
        }

        assert_eq!(cfg.hosts[1].name, "remote");
        match &cfg.hosts[1].connection {
            ConnectionType::Tcp { host, port, tls, cert_path, .. } => {
                assert_eq!(host, "192.168.1.100");
                assert_eq!(*port, 2376);
                assert!(*tls);
                assert!(cert_path.is_some());
            }
            other => panic!("expected tcp host, got {other:?}"),
        }
    }

    #[test]
    fn missing_keys_use_defaults() {
        let cfg: AppConfig = toml::from_str("").expect("empty config should parse");
        assert!(cfg.safe_mode);
        assert_eq!(cfg.tick_rate, 1000);
        assert!(cfg.hosts.is_empty());
    }
}