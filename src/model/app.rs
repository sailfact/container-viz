use tokio::sync::mpsc;
use super::*;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum AppMode {
    Normal,
    Logs,
    Command,
    HostManager,
    Help,
}

#[derive(Debug, PartialEq, Clone)]
pub enum MessageLevel {
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone)]
pub struct PendingAction {
    pub label:      String,
    pub command:    HostCommand,
    pub host_index: usize,
}
pub struct AppState {
    pub hosts:              Vec<HostState>,
    pub command_tx:         Vec<mpsc::Sender<HostCommand>>,
    pub active_tab:         usize,
    pub mode:               AppMode,
    pub safe_mode:          bool,
    pub log_tail_lines:     u64,
    pub log_follow:         bool,
    pub log_filter:         Option<String>,
    pub log_filter_input:   bool,
    pub log_timestamps:     bool,
    pub show_details:       bool,
    pub pending_action:     Option<PendingAction>,
    /// Set when the user requests an interactive shell; the main loop drains
    /// this, suspends the TUI, and runs `docker exec`. `(host_index, container_id)`.
    pub pending_exec:       Option<(usize, String)>,
    pub command_query:      String,
    pub command_selected:   usize,
    pub status_message:    Option<StatusMessage>,
    pub log_scroll:         u16,
}

#[derive(Debug, Clone)]
pub struct StatusMessage {
    pub text: String,
    pub level: MessageLevel,
    pub ttl_ticks: u8,
}

impl MessageLevel {
    pub fn colour(&self) -> Color {
        match self {
            Self::Info  => Color::Gray,
            Self::Warn  => Color::Yellow,
            Self::Error => Color::Red,
        }  
    }
}

impl StatusMessage {
    pub fn new(text: String, level: MessageLevel) -> Self {
        Self { text, level, ttl_ticks: 3 }  // 3 ticks matches spec's 3s auto-dismiss
    }

    pub fn is_expired(&self) -> bool {
        self.ttl_ticks == 0
    }

    pub fn decrement(&mut self) {
        self.ttl_ticks = self.ttl_ticks.saturating_sub(1);
    }
}