//! Storage locations (docs/16 §2, NFR-INST-007; `station.portable`,
//! `station.data_dir`; assumption A-PORT-1 of docs/21).
//!
//! - Full portable mode: `--portable`, or a file named `portable` beside the
//!   executable. The settings files and the library go to `data/` beside
//!   the executable.
//! - `station.portable` in the stored app settings: the library goes to
//!   `data/` beside the executable; the settings stay in the OS folder, so
//!   the user can turn the setting off again.
//! - `station.data_dir`: the library goes to this folder. It wins over the
//!   portable library folder.
//!
//! - Hub mode (`--hub`, FR-HUB-001): the settings folder and the OS or
//!   portable library folder get the subfolder [`HUB_FOLDER`], so a station
//!   and a hub on one computer do not share a library. A `station.data_dir`
//!   in the settings of the hub is used as it is.
//!
//! - Dataset runs (`replay`, `check-images`, `record-raw --simulate`; FR-DATA-009): the
//!   settings and the library go to a temporary folder. Such a run needs no
//!   data of the user, and it must not change the library of the user.
//!
//! The `OOSST_HISTORY_PATH`, `OOSST_SETTINGS_PATH` and
//! `OOSST_APP_SETTINGS_PATH` overrides win over all of these (tests).
//! The station resolves the locations once at start (apply `restart`).

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The file that the user starts. An AppImage runs from a read-only mount:
/// `APPIMAGE` is then the path of the AppImage file. When another AppImage
/// started OOSST, the program is not in its mount `APPDIR`, and the variable
/// does not count.
pub fn program_file() -> std::io::Result<PathBuf> {
    let program = std::env::current_exe()?;
    let image = std::env::var_os("APPIMAGE").map(PathBuf::from);
    let mount = std::env::var_os("APPDIR").map(PathBuf::from);
    Ok(started_file(program, image, mount))
}

fn started_file(program: PathBuf, image: Option<PathBuf>, mount: Option<PathBuf>) -> PathBuf {
    let inside = mount.is_none_or(|mount| {
        program.starts_with(&mount)
            || mount
                .canonicalize()
                .is_ok_and(|mount| program.starts_with(mount))
    });
    image.filter(|_| inside).unwrap_or(program)
}

/// Why the library is where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LibrarySource {
    /// The OS data folder.
    Os,
    /// `data/` beside the executable (portable mode or `station.portable`).
    Portable,
    /// `station.data_dir`.
    DataDir,
    /// The temporary folder of a dataset run (FR-DATA-009).
    Temporary,
}

/// The resolved folders of one station run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Locations {
    /// Folder of `settings.v2.json` (and of a `settings.v1.json` that the
    /// station reads when no v2 file exists) and `station-settings.v1.json`.
    pub config_dir: PathBuf,
    /// Folder of `oosst.db` (and `backups/` next to it).
    pub data_dir: PathBuf,
    /// True in the full portable mode (flag or marker file).
    pub portable: bool,
    pub library_source: LibrarySource,
}

/// The OS folders (docs/16 §2): on Windows `%APPDATA%\OOSST` for the
/// settings and `%LOCALAPPDATA%\OOSST` for the library; else
/// `$XDG_CONFIG_HOME/oosst` and `$XDG_DATA_HOME/oosst`.
pub fn os_folders() -> (PathBuf, PathBuf) {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    os_folders_from(
        &|name| std::env::var_os(name),
        cfg!(windows),
        exe_dir.as_deref(),
    )
}

/// [`os_folders`] for the environment `var`. On Windows a missing variable
/// gives `data/` beside the executable (`exe_dir`), never the temp folder
/// (`windows-support` design decision 7).
pub fn os_folders_from(
    var: &dyn Fn(&str) -> Option<std::ffi::OsString>,
    windows: bool,
    exe_dir: Option<&Path>,
) -> (PathBuf, PathBuf) {
    let folder = |name: &str| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    if windows {
        let fallback = || {
            exe_dir
                .map(|dir| dir.join("data"))
                .unwrap_or_else(std::env::temp_dir)
        };
        let config = folder("APPDATA").map_or_else(fallback, |dir| dir.join("OOSST"));
        let data = folder("LOCALAPPDATA").map_or_else(fallback, |dir| dir.join("OOSST"));
        return (config, data);
    }
    let home = folder("HOME");
    let config = folder("XDG_CONFIG_HOME")
        .or_else(|| home.as_ref().map(|home| home.join(".config")))
        .unwrap_or_else(std::env::temp_dir);
    let data = folder("XDG_DATA_HOME")
        .or_else(|| home.as_ref().map(|home| home.join(".local/share")))
        .unwrap_or_else(std::env::temp_dir);
    (config.join("oosst"), data.join("oosst"))
}

/// The subfolder of the settings and the library of a hub (FR-HUB-001,
/// docs/design/14 §7).
pub const HUB_FOLDER: &str = "hub";

/// The inputs of [`resolve`].
pub struct Inputs<'a> {
    /// `--portable` is on the command line.
    pub flag: bool,
    /// `--hub` is on the command line (FR-HUB-001).
    pub hub: bool,
    /// The folder of the executable, if known.
    pub exe_dir: Option<&'a Path>,
    pub os_config: &'a Path,
    pub os_data: &'a Path,
}

/// True when the command line has `--portable`.
pub fn has_flag(args: impl IntoIterator<Item = std::ffi::OsString>) -> bool {
    args.into_iter().any(|arg| arg == "--portable")
}

/// True when the command line has `--hub` (FR-HUB-001).
pub fn has_hub_flag(args: impl IntoIterator<Item = std::ffi::OsString>) -> bool {
    args.into_iter().any(|arg| arg == "--hub")
}

/// True for a command that needs no data of the user: `replay`, and
/// `record-raw` with `--simulate` (FR-DATA-009). `record-raw` with a real
/// camera uses the camera settings and the calibration of the user.
pub fn is_dataset_run(args: &[std::ffi::OsString]) -> bool {
    match args.first().and_then(|first| first.to_str()) {
        Some("replay" | "check-images") => true,
        Some("record-raw") => args.iter().any(|arg| {
            arg.to_str()
                .is_some_and(|arg| arg == "--simulate" || arg.starts_with("--simulate="))
        }),
        _ => false,
    }
}

/// The temporary folder of a dataset run (FR-DATA-009). The drop deletes
/// the folder.
pub struct Scratch(PathBuf);

impl Scratch {
    /// Makes a new folder in the temporary folder of the OS.
    pub fn new() -> std::io::Result<Self> {
        let folder = std::env::temp_dir().join(format!("oosst-dataset-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&folder)?;
        Ok(Self(folder))
    }

    /// The locations of the run: the settings and the library in the folder.
    pub fn locations(&self) -> Locations {
        Locations {
            config_dir: self.0.clone(),
            data_dir: self.0.clone(),
            portable: false,
            library_source: LibrarySource::Temporary,
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // On Windows the delete fails while the writer thread closes the
        // library; a short wait is enough.
        for _ in 0..20 {
            match std::fs::remove_dir_all(&self.0) {
                Ok(()) => return,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        tracing::warn!(folder = %self.0.display(), "temporary folder not deleted");
    }
}

/// `folder`, or its [`HUB_FOLDER`] subfolder in hub mode.
fn mode_folder(inputs: &Inputs<'_>, folder: PathBuf) -> PathBuf {
    if inputs.hub {
        folder.join(HUB_FOLDER)
    } else {
        folder
    }
}

/// The settings folder: `data/` beside the executable in the full portable
/// mode, else the OS folder. In hub mode, its `hub` subfolder.
pub fn config_dir(inputs: &Inputs<'_>) -> (PathBuf, bool) {
    let portable_dir = inputs.exe_dir.map(|dir| dir.join("data"));
    let marker = inputs
        .exe_dir
        .is_some_and(|dir| dir.join("portable").is_file());
    let (dir, portable) = match portable_dir {
        Some(dir) if inputs.flag || marker => (dir, true),
        _ => (inputs.os_config.to_path_buf(), false),
    };
    (mode_folder(inputs, dir), portable)
}

/// The locations for the inputs and the stored `station` settings.
pub fn resolve(inputs: &Inputs<'_>, station: &oosst_core::settings::StationSettings) -> Locations {
    let (config_dir, portable) = config_dir(inputs);
    let portable_dir = inputs.exe_dir.map(|dir| dir.join("data"));
    let chosen = station
        .data_dir
        .as_deref()
        .map(str::trim)
        .filter(|dir| !dir.is_empty());
    let (data_dir, library_source) = match (chosen, &portable_dir) {
        (Some(dir), _) => (PathBuf::from(dir), LibrarySource::DataDir),
        (None, Some(dir)) if portable || station.portable => {
            (mode_folder(inputs, dir.clone()), LibrarySource::Portable)
        }
        _ => (
            mode_folder(inputs, inputs.os_data.to_path_buf()),
            LibrarySource::Os,
        ),
    };
    Locations {
        config_dir,
        data_dir,
        portable,
        library_source,
    }
}

static LOCATIONS: OnceLock<Locations> = OnceLock::new();

/// Sets the locations of this run. Only the first call has an effect.
pub fn init(locations: Locations) {
    let _ = LOCATIONS.set(locations);
}

/// The locations of this run; the OS folders before [`init`].
pub fn current() -> Locations {
    LOCATIONS.get().cloned().unwrap_or_else(|| {
        let (config_dir, data_dir) = os_folders();
        Locations {
            config_dir,
            data_dir,
            portable: false,
            library_source: LibrarySource::Os,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use oosst_core::settings::StationSettings;

    /// NFR-INST-011: another AppImage, for example a file manager, can start
    /// OOSST and gives it its own variables.
    #[test]
    fn nfr_inst_011_the_appimage_of_another_program_does_not_count() {
        let path = |text: &str| Some(PathBuf::from(text));
        let own = PathBuf::from("/tmp/.mount_a/usr/bin/oosst-station");
        let image = path("/home/a/oosst.AppImage");
        for (program, image, mount, expected) in [
            (
                &own,
                image.clone(),
                path("/tmp/.mount_a"),
                "/home/a/oosst.AppImage",
            ),
            (&own, image.clone(), None, "/home/a/oosst.AppImage"),
            (
                &own,
                image,
                path("/tmp/.mount_b"),
                "/tmp/.mount_a/usr/bin/oosst-station",
            ),
            (&own, None, None, "/tmp/.mount_a/usr/bin/oosst-station"),
        ] {
            let file = started_file(program.clone(), image, mount);
            assert_eq!(file, PathBuf::from(expected));
        }
    }

    fn folder(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("oosst-locations-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("folder");
        path
    }

    #[test]
    fn nfr_port_001_windows_folders_are_appdata_and_localappdata() {
        let env = |name: &str| match name {
            "APPDATA" => Some(r"C:\Users\a\AppData\Roaming".into()),
            "LOCALAPPDATA" => Some(r"C:\Users\a\AppData\Local".into()),
            // HOME and XDG are not used on Windows.
            "HOME" | "XDG_DATA_HOME" => Some("/home/a".into()),
            _ => None,
        };
        let (config, data) = os_folders_from(&env, true, Some(Path::new("C:/OOSST")));
        assert_eq!(
            config,
            PathBuf::from(r"C:\Users\a\AppData\Roaming").join("OOSST")
        );
        assert_eq!(
            data,
            PathBuf::from(r"C:\Users\a\AppData\Local").join("OOSST")
        );
        let (config, data) = os_folders_from(&|_| None, true, Some(Path::new("C:/OOSST")));
        assert_eq!(config, Path::new("C:/OOSST").join("data"));
        assert_eq!(data, Path::new("C:/OOSST").join("data"));
        let empty = |name: &str| (name == "LOCALAPPDATA").then(|| "".into());
        let (_, data) = os_folders_from(&empty, true, Some(Path::new("C:/OOSST")));
        assert_eq!(data, Path::new("C:/OOSST").join("data"));
    }

    #[test]
    fn nfr_inst_007_linux_folders_follow_xdg_and_home() {
        let env = |name: &str| match name {
            "HOME" => Some("/home/a".into()),
            "XDG_CONFIG_HOME" => Some("/cfg".into()),
            _ => None,
        };
        let (config, data) = os_folders_from(&env, false, None);
        assert_eq!(config, PathBuf::from("/cfg/oosst"));
        assert_eq!(data, PathBuf::from("/home/a/.local/share/oosst"));
    }

    #[test]
    fn nfr_inst_007_os_folders_by_default() {
        let exe = folder("default");
        let inputs = Inputs {
            flag: false,
            hub: false,
            exe_dir: Some(&exe),
            os_config: Path::new("/os/config"),
            os_data: Path::new("/os/data"),
        };
        let found = resolve(&inputs, &StationSettings::default());
        assert_eq!(found.config_dir, PathBuf::from("/os/config"));
        assert_eq!(found.data_dir, PathBuf::from("/os/data"));
        assert!(!found.portable);
        assert_eq!(found.library_source, LibrarySource::Os);
    }

    #[test]
    fn nfr_inst_007_flag_or_marker_file_is_the_full_portable_mode() {
        let exe = folder("marker");
        let inputs = |flag| Inputs {
            flag,
            hub: false,
            exe_dir: Some(&exe),
            os_config: Path::new("/os/config"),
            os_data: Path::new("/os/data"),
        };
        let found = resolve(&inputs(true), &StationSettings::default());
        assert_eq!(found.config_dir, exe.join("data"));
        assert_eq!(found.data_dir, exe.join("data"));
        assert!(found.portable);
        assert!(!resolve(&inputs(false), &StationSettings::default()).portable);
        std::fs::write(exe.join("portable"), "").expect("marker");
        let found = resolve(&inputs(false), &StationSettings::default());
        assert!(found.portable);
        assert_eq!(found.library_source, LibrarySource::Portable);
        assert!(has_flag(["--simulate".into(), "--portable".into()]));
        assert!(!has_flag(["--port".into(), "8080".into()]));
    }

    #[test]
    fn fr_data_009_dataset_runs_use_a_temporary_folder() {
        let run = |args: &[&str]| {
            is_dataset_run(
                &args
                    .iter()
                    .map(std::ffi::OsString::from)
                    .collect::<Vec<_>>(),
            )
        };
        assert!(run(&["replay", "dir", "--emit", "e.json"]));
        assert!(run(&["check-images", "dir"]));
        assert!(run(&["record-raw", "--out", "d", "--simulate", "s.json"]));
        assert!(run(&["record-raw", "--simulate=s.json", "--out", "d"]));
        assert!(!run(&["record-raw", "--out", "d", "--duration", "5"]));
        assert!(!run(&["--simulate", "s.json"]));
        assert!(!run(&[]));

        let scratch = Scratch::new().expect("folder");
        let found = scratch.locations();
        assert!(found.config_dir.is_dir());
        assert_eq!(found.config_dir, found.data_dir);
        assert_eq!(found.library_source, LibrarySource::Temporary);
        std::fs::write(found.data_dir.join("oosst.db"), "x").expect("library");
        drop(scratch);
        assert!(!found.data_dir.exists());
    }

    #[test]
    fn fr_set_001_station_portable_moves_only_the_library() {
        let exe = folder("setting");
        let inputs = Inputs {
            flag: false,
            hub: false,
            exe_dir: Some(&exe),
            os_config: Path::new("/os/config"),
            os_data: Path::new("/os/data"),
        };
        let station = StationSettings {
            portable: true,
            ..StationSettings::default()
        };
        let found = resolve(&inputs, &station);
        assert_eq!(found.config_dir, PathBuf::from("/os/config"));
        assert_eq!(found.data_dir, exe.join("data"));
        assert!(!found.portable);
        assert_eq!(found.library_source, LibrarySource::Portable);
    }

    #[test]
    fn fr_set_001_station_data_dir_wins_over_the_portable_library() {
        let exe = folder("data-dir");
        let inputs = Inputs {
            flag: true,
            hub: false,
            exe_dir: Some(&exe),
            os_config: Path::new("/os/config"),
            os_data: Path::new("/os/data"),
        };
        let station = StationSettings {
            data_dir: Some("/srv/oosst".to_owned()),
            ..StationSettings::default()
        };
        let found = resolve(&inputs, &station);
        assert_eq!(found.data_dir, PathBuf::from("/srv/oosst"));
        assert_eq!(found.config_dir, exe.join("data"));
        assert_eq!(found.library_source, LibrarySource::DataDir);
        // An empty text is the OS default.
        let blank = StationSettings {
            data_dir: Some("  ".to_owned()),
            ..StationSettings::default()
        };
        let inputs = Inputs {
            flag: false,
            ..inputs
        };
        assert_eq!(resolve(&inputs, &blank).library_source, LibrarySource::Os);
    }

    #[test]
    fn fr_hub_001_hub_keeps_its_settings_and_library_in_a_subfolder() {
        let exe = folder("hub");
        let inputs = |flag| Inputs {
            flag,
            hub: true,
            exe_dir: Some(&exe),
            os_config: Path::new("/os/config"),
            os_data: Path::new("/os/data"),
        };
        let found = resolve(&inputs(false), &StationSettings::default());
        assert_eq!(found.config_dir, Path::new("/os/config").join(HUB_FOLDER));
        assert_eq!(found.data_dir, Path::new("/os/data").join(HUB_FOLDER));
        assert_eq!(found.library_source, LibrarySource::Os);
        // The portable hub is beside the portable station, not in it.
        let found = resolve(&inputs(true), &StationSettings::default());
        assert_eq!(found.config_dir, exe.join("data").join(HUB_FOLDER));
        assert_eq!(found.data_dir, exe.join("data").join(HUB_FOLDER));
        // `station.data_dir` of the hub settings wins as it is.
        let station = StationSettings {
            data_dir: Some("/srv/hub".to_owned()),
            ..StationSettings::default()
        };
        let found = resolve(&inputs(false), &station);
        assert_eq!(found.data_dir, PathBuf::from("/srv/hub"));
        assert_eq!(found.library_source, LibrarySource::DataDir);
        assert!(has_hub_flag(["--no-open".into(), "--hub".into()]));
        assert!(!has_hub_flag(["--portable".into()]));
    }
}
