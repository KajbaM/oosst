//! `cargo xtask clean-temp`: deletes the folders and files that old test
//! runs left in the temporary directory (docs/19 §1).
//!
//! The Rust and browser tests of the station write to
//! `<temp>/oosst-<test>-<id>`. A test does not delete its folder, so that
//! the data of a failed test stays. Without this task they stay for ever:
//! 29 000 entries and 7 GB after three days.

use std::path::Path;
use std::time::{Duration, SystemTime};

/// Younger entries can belong to a running test or to a soak.
const MIN_AGE: Duration = Duration::from_secs(24 * 3600);

pub fn run() -> Result<(), String> {
    let folder = std::env::temp_dir();
    let (deleted, failed) = clean(&folder, SystemTime::now())
        .map_err(|error| format!("{}: {error}", folder.display()))?;
    println!(
        "clean-temp: {deleted} old test entries deleted from {}, {failed} not deleted",
        folder.display()
    );
    Ok(())
}

/// Deletes the test entries of `folder` that did not change for
/// [`MIN_AGE`]. Gives the number of deleted entries and of failures. An
/// entry of another user is a failure, and the other entries still go.
fn clean(folder: &Path, now: SystemTime) -> std::io::Result<(usize, usize)> {
    let (mut deleted, mut failed) = (0, 0);
    for entry in std::fs::read_dir(folder)? {
        let Ok(entry) = entry else { continue };
        if !entry.file_name().to_str().is_some_and(is_test_name) {
            continue;
        }
        // The metadata of the entry itself: a link is never followed.
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let old = metadata
            .modified()
            .ok()
            .and_then(|time| now.duration_since(time).ok())
            .is_some_and(|age| age >= MIN_AGE);
        if !old {
            continue;
        }
        let result = if metadata.is_dir() {
            std::fs::remove_dir_all(entry.path())
        } else {
            std::fs::remove_file(entry.path())
        };
        match result {
            Ok(()) => deleted += 1,
            Err(_) => failed += 1,
        }
    }
    Ok((deleted, failed))
}

/// True for `oosst-<test>-<id>…`. The id is a UUID or a process id. A name
/// without an id can be a folder of the user, so it stays.
fn is_test_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("oosst-") else {
        return false;
    };
    let uuid = rest.as_bytes().windows(36).any(|text| {
        text.iter().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => *byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
    });
    let stem = rest.split('.').next().unwrap_or(rest);
    let process = stem.rsplit_once('-').is_some_and(|(test, id)| {
        !test.is_empty() && id.len() >= 4 && id.bytes().all(|byte| byte.is_ascii_digit())
    });
    uuid || process
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "01a2ac08-b795-71cb-981f-c0db9ecfc032";

    #[test]
    fn only_a_name_with_a_test_id_is_a_test_entry() {
        for name in [
            format!("oosst-app-settings-{ID}"),
            format!("oosst-decider-{ID}.json"),
            format!("oosst-e2e-{ID}-app.json"),
            format!("oosst-slow-nfr_rel_008_a_test-{ID}"),
            "oosst-replay-3999835".to_owned(),
            "oosst-restore-41234.db-wal".to_owned(),
        ] {
            assert!(is_test_name(&name), "{name}");
        }
        for name in [
            "oosst".to_owned(),
            "oosst-station".to_owned(),
            "oosst-0.9.0".to_owned(),
            "oosst-lane-12".to_owned(),
            "oosst-3999835".to_owned(),
            "my-oosst-replay-3999835".to_owned(),
            format!("other-{ID}"),
        ] {
            assert!(!is_test_name(&name), "{name}");
        }
    }

    #[test]
    fn only_old_test_entries_are_deleted() {
        let folder = std::env::temp_dir().join(format!("oosst-clean-temp-{}", std::process::id()));
        std::fs::create_dir_all(folder.join(format!("oosst-a-{ID}/sub"))).expect("folder");
        std::fs::create_dir_all(folder.join("oosst-station")).expect("folder");
        std::fs::write(folder.join(format!("oosst-b-{ID}.json")), "{}").expect("file");
        let now = SystemTime::now();
        assert_eq!(clean(&folder, now).expect("young"), (0, 0));
        assert_eq!(clean(&folder, now + 2 * MIN_AGE).expect("old"), (2, 0));
        assert!(folder.join("oosst-station").exists());
        std::fs::remove_dir_all(&folder).expect("remove");
    }
}
