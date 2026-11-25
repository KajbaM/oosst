//! The log level of the station (`station.log_level`, apply `live`;
//! FR-SET-010). The level filter is a reload layer: a settings change takes
//! effect at once, without a restart.

use oosst_core::settings::LogLevel;
use std::sync::OnceLock;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::{prelude::*, reload, Registry};

static HANDLE: OnceLock<reload::Handle<LevelFilter, Registry>> = OnceLock::new();

/// The tracing filter of a setting value.
pub fn filter(level: LogLevel) -> LevelFilter {
    match level {
        LogLevel::Error => LevelFilter::ERROR,
        LogLevel::Warn => LevelFilter::WARN,
        LogLevel::Info => LevelFilter::INFO,
        LogLevel::Debug => LevelFilter::DEBUG,
        LogLevel::Trace => LevelFilter::TRACE,
    }
}

/// Installs the subscriber with the info level; `apply` sets the level of
/// the settings when they load.
pub fn init() {
    let (layer, handle) = reload::Layer::new(LevelFilter::INFO);
    let _ = HANDLE.set(handle);
    tracing_subscriber::registry()
        .with(layer)
        .with(tracing_subscriber::fmt::layer())
        .init();
}

/// Sets the level. Without `init` (tests) it does nothing.
pub fn apply(level: LogLevel) {
    if let Some(handle) = HANDLE.get() {
        let wanted = filter(level);
        if handle.clone_current() != Some(wanted) {
            let _ = handle.reload(wanted);
            tracing::info!(level = %wanted, "log level set");
        }
    }
}

/// The current level, for the tests and the diagnostics.
pub fn current() -> Option<LevelFilter> {
    HANDLE.get().and_then(reload::Handle::clone_current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_set_010_log_level_values_map_to_tracing_filters() {
        assert_eq!(filter(LogLevel::Error), LevelFilter::ERROR);
        assert_eq!(filter(LogLevel::Warn), LevelFilter::WARN);
        assert_eq!(filter(LogLevel::Info), LevelFilter::INFO);
        assert_eq!(filter(LogLevel::Debug), LevelFilter::DEBUG);
        assert_eq!(filter(LogLevel::Trace), LevelFilter::TRACE);
        // Without `init`, `apply` changes nothing.
        apply(LogLevel::Trace);
        assert_eq!(current(), None);
    }
}
