//! The commands that start no server: `check-images`, `reset-owner`,
//! `restore-library`, `replay` and `record-raw`.

use crate::{camera, cli, history, recording, sim, AppState};
use std::{path::Path, sync::Arc};

/// What the station does after its start.
pub(super) enum Job {
    /// It serves its clients until the user stops it.
    Serve,
    /// `record-raw` (FR-DATA-009) records a dataset and exits.
    RecordRaw(cli::RecordRaw),
    /// `replay` (FR-DATA-009) plays a dataset and exits.
    Replay(cli::Replay),
}

/// The options and the job of the command line. `None` after a command that
/// starts no station.
pub(super) fn command(open_browser: bool) -> anyhow::Result<Option<(cli::Options, Job)>> {
    let parsed = cli::parse(
        std::env::args_os().skip(1),
        std::env::var("OOSST_PORT").ok(),
        std::env::var("OOSST_NO_TRAY").ok(),
        open_browser,
    );
    match parsed.map_err(anyhow::Error::msg)? {
        cli::Parsed::Run(options) => return Ok(Some((options, Job::Serve))),
        cli::Parsed::RecordRaw(options, record) => {
            return Ok(Some((options, Job::RecordRaw(record))))
        }
        cli::Parsed::Replay(options, replay) => return Ok(Some((options, Job::Replay(replay)))),
        cli::Parsed::Version => println!("{}", cli::version_line()),
        cli::Parsed::Help => print!("{}", cli::HELP),
        // FR-DATA-012.
        cli::Parsed::CheckImages(check) => {
            let report = camera::check_images::run(&check.folder, check.out.as_deref())
                .map_err(anyhow::Error::msg)?;
            print!("{report}");
        }
        cli::Parsed::ResetOwner => reset_owner()?,
        cli::Parsed::RestoreLibrary => restore_library()?,
    }
    Ok(None)
}

/// FR-NET-003, Q-PI-4: the owner of a `--headless` station is lost.
fn reset_owner() -> anyhow::Result<()> {
    let path = history::default_path();
    let deleted = history::HistoryStore::delete_owner_clients(&path).map_err(anyhow::Error::msg)?;
    tracing::info!(deleted, library = %path.display(), "owner clients deleted");
    println!(
        "OOSST reset-owner: {deleted} owner device(s) deleted from {}. \
         The next --headless start opens the owner claim again.",
        path.display()
    );
    Ok(())
}

/// NFR-REL-010: the library does not open.
fn restore_library() -> anyhow::Result<()> {
    let path = history::default_path();
    let restored = history::repair::restore_damaged(&path).map_err(anyhow::Error::msg)?;
    println!(
        "OOSST restore-library: {} has the backup {} from {}. \
         The damaged library is {}.",
        path.display(),
        restored.backup,
        restored.utc,
        restored.kept.display()
    );
    if !restored.paired {
        println!("The damaged library had no readable list of paired devices. Pair them again.");
    }
    Ok(())
}

/// Plays the dataset through the simulated devices.
pub(super) async fn replay(
    state: AppState,
    replay: cli::Replay,
    simulator: Arc<sim::SimDevices>,
) -> anyhow::Result<()> {
    let (expected, counts) = recording::replay(state, simulator, &replay.emit)
        .await
        .map_err(anyhow::Error::msg)?;
    println!(
        "OOSST replay: {} shots, {} sound decisions -> {}",
        expected.shots.len(),
        expected.sound_events.len(),
        replay.emit.display()
    );
    println!("{}", counts.line());
    // A replay that lost data fails (FR-DATA-009, A10).
    counts.check().map_err(anyhow::Error::msg)?;
    Ok(())
}

/// Records the devices into a dataset.
pub(super) async fn record_raw(
    state: AppState,
    record: cli::RecordRaw,
    scenario: Option<&Path>,
) -> anyhow::Result<()> {
    let out = record.out.clone();
    let recorded = recording::record_raw(state, record, scenario)
        .await
        .map_err(anyhow::Error::msg)?;
    println!("{}", recorded.line(&out));
    Ok(())
}
