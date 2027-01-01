//! The log of the station: the standard output (`log_output.rs`) and the log
//! files (`log_file.rs`, FR-DATA-010), and the log level (`station.log_level`,
//! apply `live`; FR-SET-010). The level filter is a reload layer: a settings
//! change takes effect at once, without a restart.

use crate::{log_file, log_output};
use oosst_core::settings::LogLevel;
use std::{sync::OnceLock, time::Duration};
use tracing::{level_filters::LevelFilter, Level, Metadata};
use tracing_subscriber::{filter::filter_fn, prelude::*, reload, Registry};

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

/// The longest wait for the log files, and for the standard output, at the
/// end of the program.
const END: Duration = Duration::from_secs(2);

/// Writes the last lines to the log files and to the standard output at the
/// end of `main`, also after a panic of the main thread.
pub struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {
        log_file::flush(END);
        log_output::flush(END);
    }
}

/// True for a line that the log files can have. The network libraries can log
/// the content of a message at the levels debug and trace. A message can have
/// the token of a client, and the user can send the files to another person.
/// So the files have these two levels of the OOSST code only.
fn in_files(metadata: &Metadata<'_>) -> bool {
    *metadata.level() <= Level::INFO || metadata.target().starts_with("oosst")
}

/// Installs the subscriber with the info level; `apply` sets the level of
/// the settings when they load. The log files start with
/// [`log_file::open`].
pub fn init() -> Guard {
    let (layer, handle) = reload::Layer::new(LevelFilter::INFO);
    let _ = HANDLE.set(handle);
    let files = tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_writer(log_file::init())
        .with_filter(filter_fn(in_files));
    tracing_subscriber::registry()
        .with(layer)
        .with(tracing_subscriber::fmt::layer().with_writer(log_output::init()))
        .with(files)
        .init();
    log_panics();
    Guard
}

/// A panic goes to the log too. The default message goes to the standard
/// error output, and a station without a terminal loses it.
fn log_panics() {
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        let payload = panic.payload();
        let message = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("no message");
        let location = panic.location().map(ToString::to_string);
        let thread = std::thread::current();
        tracing::error!(
            thread = thread.name().unwrap_or("unnamed"),
            location = location.as_deref().unwrap_or("unknown"),
            "panic: {message}"
        );
        print(panic);
    }));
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

    /// The child process of the test below. It needs its own process,
    /// because the subscriber and the panic hook are global.
    #[test]
    #[ignore = "started by fr_data_010_a_panic_is_in_the_log_file"]
    fn fr_data_010_child_with_a_panic() {
        let Some(folder) = std::env::var_os("OOSST_TEST_LOG_FOLDER") else {
            return;
        };
        let guard = init();
        tracing::info!("before the folder is known");
        log_file::open(folder.into());
        apply(LogLevel::Debug);
        tracing::debug!("own debug line");
        tracing::debug!(target: "tungstenite", "message with a token");
        tracing::warn!(target: "tungstenite", "warning of a library");
        let _ = std::thread::Builder::new()
            .name("test-thread".to_owned())
            .spawn(|| panic!("the reason"))
            .expect("thread")
            .join();
        drop(guard);
    }

    /// The child process of the test below.
    #[test]
    #[ignore = "started by fr_data_010_an_output_that_nobody_reads_does_not_stop_the_station"]
    fn fr_data_010_child_with_many_lines() {
        let Some(folder) = std::env::var_os("OOSST_TEST_LOG_FOLDER") else {
            return;
        };
        let guard = init();
        for number in 0..8000 {
            tracing::info!(number, "a line for an output that nobody reads");
        }
        std::fs::write(std::path::Path::new(&folder).join("done"), "").expect("file");
        drop(guard);
    }

    #[test]
    fn fr_data_010_an_output_that_nobody_reads_does_not_stop_the_station() {
        let folder = std::env::temp_dir().join(format!("oosst-output-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&folder).expect("folder");
        let mut child = std::process::Command::new(std::env::current_exe().expect("test program"))
            .args(["--exact", "--ignored", "--nocapture"])
            .arg("logging::tests::fr_data_010_child_with_many_lines")
            .env("OOSST_TEST_LOG_FOLDER", &folder)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("child");
        // The pipe is full after some hundred lines.
        let limit = std::time::Instant::now() + Duration::from_secs(60);
        let done = folder.join("done");
        while !done.exists() && std::time::Instant::now() < limit {
            std::thread::sleep(Duration::from_millis(20));
        }
        let logged = done.exists();
        if !logged {
            child.kill().expect("kill");
        }
        let output = child.wait_with_output().expect("output");
        assert!(logged, "a thread that logs waits for the standard output");
        assert!(output.status.success());
        let text = String::from_utf8_lossy(&output.stdout);
        assert!(text.contains("log lines were lost"), "{}", text.len());
        std::fs::remove_dir_all(&folder).expect("delete");
    }

    #[test]
    fn fr_data_010_a_panic_is_in_the_log_file() {
        let folder = std::env::temp_dir().join(format!("oosst-panic-{}", uuid::Uuid::now_v7()));
        let output = std::process::Command::new(std::env::current_exe().expect("test program"))
            .args(["--exact", "--ignored"])
            .arg("logging::tests::fr_data_010_child_with_a_panic")
            .env("OOSST_TEST_LOG_FOLDER", &folder)
            .output()
            .expect("child");
        assert!(output.status.success(), "{output:?}");
        let text = std::fs::read_to_string(folder.join("oosst.log")).expect("log file");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 5, "{text}");
        assert!(lines[0].ends_with("before the folder is known"), "{text}");
        assert!(lines[1].contains("log level set"), "{text}");
        assert!(lines[2].ends_with("own debug line"), "{text}");
        assert!(lines[3].ends_with("warning of a library"), "{text}");
        assert!(
            lines[4].contains("ERROR") && lines[4].contains("panic: the reason"),
            "{text}"
        );
        assert!(lines[4].contains("test-thread") && lines[4].contains("logging.rs"));
        assert!(!text.contains('\u{1b}'), "terminal colours: {text}");
        std::fs::remove_dir_all(&folder).expect("delete");
    }
}
