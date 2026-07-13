// app.rs
// Implments AppState

use tokio::sync::mpsc;

use crate::config::AppConfig;
use crate::model::app::{AppMode, AppState, MessageLevel, PendingAction, StatusMessage};
use crate::model::messages::{HostCommand, HostUpdate};
use crate::model::HostState;


impl AppState {
    pub fn new(config: AppConfig, command_tx: Vec<mpsc::Sender<HostCommand>>) -> Self {
        let hosts = config.hosts
            .iter()
            .map(|host_config| HostState::new(host_config.clone()))
            .collect();
        Self {
            hosts,
            command_tx,
            active_tab: 0,
            mode: AppMode::Normal,
            safe_mode: config.safe_mode,
            log_tail_lines: config.log_tail_lines,
            log_follow: true,
            log_filter: None,
            log_filter_input: false,
            log_timestamps: false,
            show_details: false,
            pending_action: None,
            pending_exec: None,
            command_query: String::new(),
            command_selected: 0,
            status_message: None,
            log_scroll: 0,
        }
    }
    /* Tab navigation */
    // active_host()
    // Returns a shared reference to the currently active `HostState`.
    pub fn active_host(&self) -> &HostState {
        &self.hosts[self.active_tab]
    }
    
    // active_host_mut()
    // Returns a mutable reference to the currently active `HostState`.
    pub fn active_host_mut(&mut self) -> Option<&mut HostState> {
        self.hosts.get_mut(self.active_tab)
    }
    
    // next_tab()
    // Move to next host tab wrapping around
    pub fn next_tab(&mut self) {
        if !self.hosts.is_empty() {
            if self.active_tab == self.hosts.len() - 1 {
                self.active_tab = 0;
            } else {
                self.active_tab += 1;
            }
        }
    }
    // prev_tab()
    // Move to previous host tab wrapping around 
    pub fn prev_tab(&mut self) {
        if !self.hosts.is_empty() {
            if self.active_tab == 0 {
                self.active_tab = self.hosts.len() - 1;
            } else {
                self.active_tab -= 1;
            }
        }
    }
    
    /* Inbound Updates */
    // apply_update()
    // Apply a 'HostUpdate' from a 'HostTask' to the matching host
    pub fn apply_update(&mut self, host_idx: usize, update: HostUpdate) {
        let Some(host) = self.hosts.get_mut(host_idx) else {
        self.set_status(
            format!("Received update for unknown host index {host_idx}"),
            MessageLevel::Warn,
        );
        return;
    };

    match update {
        HostUpdate::ContainerList(containers) => {
            host.apply_container_list(containers);
        }

        HostUpdate::StatsUpdate { id, cpu, mem, net_rx, net_tx } => {
            host.apply_stats_update(&id, cpu, mem, net_rx, net_tx);
        }

        HostUpdate::LogLine { id, line } => {
            host.append_log_line(&id, line);
        }

        HostUpdate::StatusChange(status) => {
            host.status = status;
        }

        HostUpdate::ActionResult { label, ok, detail } => {
            let (text, level) = if ok {
                (format!("{label}: ok"), MessageLevel::Info)
            } else {
                (format!("{label} failed: {detail}"), MessageLevel::Error)
            };
            self.set_status(text, level);
        }
    }
    }
    
    /* Outbound Commands */
    // dispatch_command()
    // dispatch a 'HostCommand' to the given hosts back-channel
    pub fn dispatch_command(&mut self, host_idx: usize, cmd: HostCommand) {
        // Exec needs the terminal handed over; the host task can't do that, so
        // the main loop intercepts it via `pending_exec`.
        if let HostCommand::ExecShell(id) = cmd {
            self.pending_exec = Some((host_idx, id));
            return;
        }
        if self.safe_mode && cmd.is_destructive() {
            // hold it, show confirmation dialog
            self.set_pending_action(PendingAction { 
                    label: cmd.label().to_string(), 
                    command: cmd, 
                    host_index: host_idx 
            });
            return;
        }
        self.send_command(host_idx, cmd); // only reaches here if safe to proceed
    }
    // confirm_pending_action
    pub fn confirm_pending_action(&mut self) {
        if let Some(action) = self.pending_action.take() {
            self.send_command(action.host_index, action.command);
        }
    }
    
    fn send_command(&mut self, host_idx: usize, cmd: HostCommand) {
        if let Some(tx) = self.command_tx.get(host_idx) {
            let _ = tx.try_send(cmd);
        }
    }
    /* Mode Shifts */
    // set_mode
    pub fn set_mode(&mut self, mode: AppMode) {
        if self.mode == AppMode::Command {
            self.command_query.clear();
        }
        self.mode = mode;
    }
    // toggle_safe_mode
    pub fn toggle_safe_mode(&mut self) {
        self.safe_mode = !self.safe_mode;
        let msg = if self.safe_mode {
            "Safe mode ON"
        } else {
            "Safe mode OFF"
        };
        self.set_status(msg.to_string(), MessageLevel::Info);
    }
    // toggle_detail
    pub fn toggle_detail(&mut self) {
        self.show_details = !self.show_details;
    } 
    // set_pending_action
    pub fn set_pending_action(&mut self, action: PendingAction) {
        self.pending_action = Some(action);
    }
    // clear_pending_action
    pub fn clear_pending_action(&mut self) {
        self.pending_action = None;
    }
    // set_status
    pub fn set_status(&mut self, text: String, level: MessageLevel) {
        self.status_message = Some(StatusMessage {
            text,
            level,
            ttl_ticks: 3,
        });
    }
    // tick_status
    pub fn tick_status(&mut self) {
        if let Some(msg) = &mut self.status_message {
            msg.decrement();
            if msg.is_expired() {
                self.status_message = None;
            }
        }
    }

    /* Logs */
    // enter_logs
    // Switch into Logs mode for the selected container and start a tail stream.
    pub fn enter_logs(&mut self) {
        let host_idx = self.active_tab;
        let Some(id) = self.active_host().selected_container().map(|c| c.id) else {
            self.set_status("No container selected".to_string(), MessageLevel::Warn);
            return;
        };
        self.log_scroll = 0;
        self.log_follow = true;
        self.log_filter = None;
        self.log_filter_input = false;
        self.mode = AppMode::Logs;
        self.send_command(host_idx, self.tail_logs_command(id));
    }

    // toggle_log_timestamps
    // Flip the timestamp flag and re-tail so the change takes effect.
    pub fn toggle_log_timestamps(&mut self) {
        self.log_timestamps = !self.log_timestamps;
        let host_idx = self.active_tab;
        if let Some(id) = self.active_host().selected_container().map(|c| c.id) {
            self.send_command(host_idx, self.tail_logs_command(id));
        }
    }

    fn tail_logs_command(&self, id: String) -> HostCommand {
        HostCommand::TailLogs {
            id,
            lines: self.log_tail_lines,
            timestamps: self.log_timestamps,
        }
    }

    /* Command palette */
    // palette_actions
    // Build the container-action list for the active host's selection.
    pub fn palette_actions(&self) -> Vec<crate::model::PaletteAction> {
        use crate::model::PaletteAction;

        let Some(c) = self.active_host().selected_container() else {
            return vec![];
        };
        let id = c.id.clone();
        let running = c.is_running();

        vec![
            PaletteAction { label: "Start".into(),   description: "Start the container".into(),   command: HostCommand::StartContainer(id.clone()),   available: !running },
            PaletteAction { label: "Stop".into(),    description: "Stop the container".into(),    command: HostCommand::StopContainer(id.clone()),    available: running },
            PaletteAction { label: "Restart".into(), description: "Restart the container".into(), command: HostCommand::RestartContainer(id.clone()), available: running },
            PaletteAction { label: "Remove".into(),  description: "Remove the container".into(),  command: HostCommand::RemoveContainer(id.clone()),  available: true },
            PaletteAction { label: "Exec".into(),    description: "Open a shell".into(),          command: HostCommand::ExecShell(id.clone()),        available: running },
            PaletteAction { label: "Pull".into(),    description: "Pull latest image".into(),     command: HostCommand::PullImage(id),                available: true },
        ]
    }

    // palette_filtered
    // Fuzzy-filter the available actions by the current query, best match first.
    pub fn palette_filtered(&self) -> Vec<crate::model::PaletteAction> {
        let query = &self.command_query;
        let mut scored: Vec<(u32, crate::model::PaletteAction)> = self
            .palette_actions()
            .into_iter()
            .filter(|a| a.available)
            .filter_map(|a| {
                let s = palette_score(query, &a.label);
                (query.is_empty() || s > 0).then_some((s, a))
            })
            .collect();

        scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        scored.into_iter().map(|(_, a)| a).collect()
    }

    // palette_move
    // Move the palette selection by `delta`, clamped to the filtered list.
    pub fn palette_move(&mut self, delta: isize) {
        let len = self.palette_filtered().len();
        if len == 0 {
            self.command_selected = 0;
            return;
        }
        let max = len - 1;
        let next = self.command_selected as isize + delta;
        self.command_selected = next.clamp(0, max as isize) as usize;
    }

    // palette_execute
    // Dispatch the currently-selected palette action and return to Normal mode.
    pub fn palette_execute(&mut self) {
        let cmd = self
            .palette_filtered()
            .into_iter()
            .nth(self.command_selected)
            .map(|a| a.command);

        let host_idx = self.active_tab;
        self.set_mode(AppMode::Normal);
        self.command_selected = 0;
        if let Some(cmd) = cmd {
            self.dispatch_command(host_idx, cmd);
        }
    }
}

/// Subsequence scoring: every query char must appear in order; adjacency scores higher.
pub fn palette_score(query: &str, label: &str) -> u32 {
    let label = label.to_lowercase();
    let mut chars = label.chars();
    let mut total = 0u32;
    let mut streak = 0u32;
    for q in query.to_lowercase().chars() {
        match chars.find(|&c| c == q) {
            Some(_) => {
                streak += 1;
                total += streak;
            }
            None => return 0,
        }
    }
    total + 1
}