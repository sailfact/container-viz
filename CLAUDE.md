# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

```bash
cargo build              # Debug build
cargo build --release    # Optimized build
cargo run                # Run the TUI app
cargo test               # Run all tests
cargo clippy             # Lint
```

## Architecture

**container-viz** is a terminal-based Docker container visualizer (TUI) built with Ratatui + Crossterm. It connects to multiple Docker hosts simultaneously and shows live stats, logs, and supports container management actions.

### Core data flow

```
Config → HostTask (async, one per host) → AppState (main loop) → TUI render
User input → main.rs event loop → AppState → HostCommand → HostTask
```

The main loop in [src/main.rs](src/main.rs) polls a tick timer and keyboard events, drains `HostUpdate` messages from all host tasks into `AppState`, then re-renders. All Docker I/O is offloaded to per-host async tasks — the render path never blocks.

### Key modules

- **[src/model/](src/model/)** — Pure data types: `AppState`, `HostState`, `ContainerInfo`, and the `HostUpdate`/`HostCommand` message enums that connect the main loop to host tasks.
- **[src/host_task/](src/host_task/)** — One `HostTask` per Docker host. Polls containers every 2s, spawns per-container stats and log tasks, handles commands from the main loop, retries on disconnect with 10s backoff.
- **[src/app.rs](src/app.rs)** — `AppState` mutation logic: tab navigation, applying `HostUpdate`s, dispatching commands.
- **[src/ui/](src/ui/)** — Ratatui render functions. `ui/mod.rs` is the top-level dispatcher; overlays (confirm dialog, command palette, help, host manager) live in `ui/overlays/`.
- **[src/config.rs](src/config.rs)** — Parses `~/.config/container-viz/config.toml` at startup.
- **[src/event.rs](src/event.rs)** — `EventHandler` wraps the tick timer and crossterm keyboard stream.

### Inter-task communication

- `mpsc::Sender<HostUpdate>` — host tasks send updates to main loop
- `mpsc::Sender<HostCommand>` — main loop sends commands to host tasks
- No shared mutable state between tasks; all coordination is via message passing

### App modes

`AppMode` in [src/model/app.rs](src/model/app.rs) drives which key bindings are active and which overlay is shown: `Normal`, `Logs`, `Command` (`:` palette), `HostManager` (`H`), `Help` (`?`). Safe mode gates destructive actions behind a confirmation overlay.

### Config file format

```toml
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
```
