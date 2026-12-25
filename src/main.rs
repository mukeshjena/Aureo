//! Aureo entry point.

mod agent;
mod config;
mod domain;
mod failover;
mod git;
mod identity;
mod learn;
mod made;
mod markdown;
mod mcp;
mod memory;
mod online;
mod pilot;
mod platform;
mod providers;
mod services;
mod state;
mod storage;
mod terminal;
mod ui;

fn main() {
    #[cfg(not(target_os = "android"))]
    if platform::current()
        .data_dir()
        .is_ok_and(|dir| !platform::single::claim(&dir))
    {
        return;
    }
    dioxus::launch(ui::app);
}
