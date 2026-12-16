//! Shared by the recorder and the window: storage, privacy filters, the rules
//! for when time counts, and the link between the two programs.

pub mod autostart;
pub mod control;
pub mod day;
pub mod filter;
pub mod settings;
pub mod store;

/// Milliseconds since 1970 in UTC. Every stored time uses this.
pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
