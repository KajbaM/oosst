//! Command-line interface of the station binary (docs/20 M0, AGENTS.md §7).
//!
//! Implements `station.port` and `station.open_browser` (appendix A). CLI
//! flags override the environment, which overrides the schema defaults.

use std::ffi::OsString;

pub const HELP: &str = "\
oosst-station — OOSST training station

USAGE:
    oosst-station [OPTIONS]

OPTIONS:
    --port <PORT>    Listen port (default 8080; falls back to 8081-8089 when busy).
                     Also read from OOSST_PORT.
    --open           Open the default browser once the station is ready (default).
    --no-open        Do not open a browser.
    --tray           Show the status tray icon on the desktop (default).
    --no-tray        Do not show the status tray icon. Also set by
                     OOSST_NO_TRAY=1.
    --headless       Run without a screen, for example on a Raspberry Pi as a
                     service: no browser and no tray icon. The first start
                     turns LAN access and mDNS on. While no owner device
                     exists, the first LAN device that selects \"Set up this
                     station\" within network.owner_claim_minutes (default
                     30) becomes the owner.
    --firstboot <FILE.toml>
                     Only with --headless: the first start reads the lane
                     number (lane_number) and the lane name (lane_name) from
                     this file. A later start ignores the file.
    --portable       Keep the settings and the library in data/ beside the
                     executable (docs/16 §2). A file named \"portable\" beside
                     the executable does the same.
    --simulate <SCENARIO.json>
                     Use the simulated camera and microphone of a scenario
                     file instead of the real devices (docs/19 §4).
    --hub            Run as a range hub: no camera, no microphone and no
                     shooting session. The hub keeps its settings and its
                     library in the subfolder hub/ of the data folders
                     (docs/14 §7). Not with --simulate.

COMMANDS:
    record-raw --out <DIR> --duration <SECONDS> [--target <ID>] [OPTIONS]
                     Record the raw camera frames and the microphone into a
                     golden dataset folder (docs/19 §3), then exit.
    replay <DIR> --emit <FILE> [OPTIONS]
                     Play a dataset folder through the station pipeline and
                     write its shots and sound decisions (docs/19 §3.2).
    check-images <DIR> [--out <DIR>]
                     Run the detection on the camera images of a dataset
                     folder and tell when it does not find the target and
                     why (docs/19 §3.2). --out also writes a table of the
                     frames and an image for each time without a target.
    reset-owner [--hub]
                     Delete each owner device of a --headless station from
                     the library, then exit. Stop the station first. The
                     next --headless start lets a device claim the owner
                     role again.
    restore-library [--hub]
                     Replace a damaged library with its newest good backup,
                     then exit. Stop the station first. The damaged library
                     stays beside the new one.
    -V, --version    Print the version and exit.
    -h, --help       Print this help.
";

#[derive(Debug, PartialEq, Eq)]
pub struct Options {
    /// Requested port. `None` means the default with automatic fallback.
    pub port: Option<u16>,
    pub open_browser: bool,
    /// Show the status tray icon (NFR-INST-002).
    pub tray: bool,
    /// Scenario file of the simulated devices (FR-CAP-011).
    pub simulate: Option<std::path::PathBuf>,
    /// `--headless`: no browser, no tray, the first-start provisioning
    /// and the owner claim (FR-NET-003, NFR-INST-010).
    pub headless: bool,
    /// The first-start file of a `--headless` station (NFR-INST-010).
    pub first_boot: Option<std::path::PathBuf>,
    /// Hub mode: no capture devices and no session (FR-HUB-001).
    pub hub: bool,
}

/// The error of `--hub` with a command or a flag that needs the capture
/// devices (FR-HUB-001).
fn hub_refused(what: &str) -> String {
    format!("--hub cannot be used with {what}: the hub opens no camera and no microphone")
}

/// `record-raw` (FR-DATA-009, docs/19 §3.2).
#[derive(Debug, PartialEq)]
pub struct RecordRaw {
    pub out: std::path::PathBuf,
    pub duration_s: f64,
    pub target_id: String,
}

/// `replay` (FR-DATA-009, docs/19 §3.2).
#[derive(Debug, PartialEq)]
pub struct Replay {
    pub folder: std::path::PathBuf,
    pub emit: std::path::PathBuf,
}

/// `check-images` (FR-DATA-012, docs/19 §3.2).
#[derive(Debug, PartialEq)]
pub struct CheckImages {
    pub folder: std::path::PathBuf,
    pub out: Option<std::path::PathBuf>,
}

#[derive(Debug, PartialEq)]
pub enum Parsed {
    /// Check the camera images of a dataset, then exit.
    CheckImages(CheckImages),
    /// Play a dataset with the station options, then exit.
    Replay(Options, Replay),
    Run(Options),
    /// Record a dataset with the station options, then exit.
    RecordRaw(Options, RecordRaw),
    Help,
    /// `--version` (NFR-INST-006).
    Version,
    /// `reset-owner`: delete the owner clients of the library, then exit
    /// (FR-NET-003, Q-PI-4).
    ResetOwner,
    /// `restore-library`: replace a damaged library with the newest good
    /// backup, then exit (NFR-REL-010).
    RestoreLibrary,
}

/// Parses the arguments after the program name. `env_port` is the value of
/// `OOSST_PORT`, if set; a CLI `--port` wins over it. `env_no_tray` is the
/// value of `OOSST_NO_TRAY`, if set; a CLI `--tray` wins over it.
pub fn parse<I>(
    args: I,
    env_port: Option<String>,
    env_no_tray: Option<String>,
    default_open: bool,
) -> Result<Parsed, String>
where
    I: IntoIterator<Item = OsString>,
{
    let mut args: Vec<OsString> = args.into_iter().collect();
    if args.first().is_some_and(|first| first == "record-raw") {
        args.remove(0);
        let mut take = |flag: &str| -> Result<Option<String>, String> {
            let Some(at) = args.iter().position(|arg| arg == flag) else {
                return Ok(None);
            };
            args.remove(at);
            if at >= args.len() {
                return Err(format!("{flag} needs a value"));
            }
            args.remove(at)
                .into_string()
                .map(Some)
                .map_err(|_| "arguments must be valid UTF-8".to_owned())
        };
        let out = take("--out")?.ok_or("record-raw needs --out <DIR>")?;
        let duration = take("--duration")?.ok_or("record-raw needs --duration <SECONDS>")?;
        let duration_s = duration
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite() && *value > 0.0 && *value <= 3600.0)
            .ok_or_else(|| format!("--duration must be 0 to 3600 seconds, got `{duration}`"))?;
        let target_id = take("--target")?.unwrap_or_else(|| "issf_10m_air_pistol".to_owned());
        let record = RecordRaw {
            out: std::path::PathBuf::from(out),
            duration_s,
            target_id,
        };
        return match parse_station(args, env_port, env_no_tray, false)? {
            Parsed::Run(options) if options.hub => Err(hub_refused("record-raw")),
            Parsed::Run(options) => Ok(Parsed::RecordRaw(
                Options {
                    open_browser: false,
                    tray: false,
                    ..options
                },
                record,
            )),
            other => Ok(other),
        };
    }
    for (command, parsed) in [
        ("reset-owner", Parsed::ResetOwner),
        ("restore-library", Parsed::RestoreLibrary),
    ] {
        if args.first().is_some_and(|first| first == command) {
            args.remove(0);
            return parse_library_command(args, command, parsed);
        }
    }
    if args.first().is_some_and(|first| first == "check-images") {
        args.remove(0);
        return parse_check_images(args);
    }
    if args.first().is_some_and(|first| first == "replay") {
        args.remove(0);
        if args.is_empty() || args[0].to_string_lossy().starts_with("--") {
            return Err("replay needs a dataset folder".to_owned());
        }
        let folder = std::path::PathBuf::from(args.remove(0));
        let at = args
            .iter()
            .position(|arg| arg == "--emit")
            .ok_or("replay needs --emit <FILE>")?;
        args.remove(at);
        if at >= args.len() {
            return Err("--emit needs a value".to_owned());
        }
        let emit = std::path::PathBuf::from(args.remove(at));
        return match parse_station(args, env_port, env_no_tray, false)? {
            Parsed::Run(options) if options.hub => Err(hub_refused("replay")),
            Parsed::Run(options) => Ok(Parsed::Replay(
                Options {
                    open_browser: false,
                    tray: false,
                    ..options
                },
                Replay { folder, emit },
            )),
            other => Ok(other),
        };
    }
    parse_station(args, env_port, env_no_tray, default_open)
}

/// Parses the arguments of `check-images`. It starts no station, so it
/// has no station options.
fn parse_check_images(args: Vec<OsString>) -> Result<Parsed, String> {
    const USAGE: &str = "check-images needs <DIR> [--out <DIR>]";
    let parts: Vec<_> = args.iter().map(|arg| arg.to_string_lossy()).collect();
    let parts: Vec<&str> = parts.iter().map(AsRef::as_ref).collect();
    let out = match parts.as_slice() {
        ["--help" | "-h", ..] => return Ok(Parsed::Help),
        [folder] if !folder.starts_with("--") => None,
        [folder, "--out", _] if !folder.starts_with("--") => Some(args[2].clone().into()),
        _ => return Err(USAGE.to_owned()),
    };
    Ok(Parsed::CheckImages(CheckImages {
        folder: args[0].clone().into(),
        out,
    }))
}

/// Parses the options of a command that only changes the library. Only
/// `--portable` and `--hub` (both resolved before, they select the library)
/// and `--help` apply.
fn parse_library_command(
    args: Vec<OsString>,
    command: &str,
    parsed: Parsed,
) -> Result<Parsed, String> {
    let plain = Options {
        port: None,
        open_browser: false,
        tray: true,
        simulate: None,
        headless: false,
        first_boot: None,
        hub: false,
    };
    match parse_station(args, None, None, false)? {
        Parsed::Run(options)
            if options
                == (Options {
                    hub: options.hub,
                    ..plain
                }) =>
        {
            Ok(parsed)
        }
        Parsed::Run(_) => Err(format!(
            "{command} takes no options except --portable and --hub"
        )),
        other => Ok(other),
    }
}

fn parse_station(
    args: Vec<OsString>,
    env_port: Option<String>,
    env_no_tray: Option<String>,
    default_open: bool,
) -> Result<Parsed, String> {
    let mut port = match env_port {
        Some(value) => Some(parse_port(&value, "OOSST_PORT")?),
        None => None,
    };
    let mut open_browser = default_open;
    // Any value other than empty or `0` disables the tray.
    let mut tray = env_no_tray.is_none_or(|value| matches!(value.trim(), "" | "0"));
    let mut simulate = None;
    let mut hub = false;
    let mut headless = false;
    let mut first_boot = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let arg = arg
            .into_string()
            .map_err(|_| "arguments must be valid UTF-8".to_owned())?;
        match arg.as_str() {
            "-h" | "--help" => return Ok(Parsed::Help),
            "-V" | "--version" => return Ok(Parsed::Version),
            "--open" => open_browser = true,
            "--no-open" => open_browser = false,
            "--tray" => tray = true,
            "--no-tray" => tray = false,
            "--headless" => headless = true,
            // Resolved before the settings load (`locations.rs`).
            "--portable" => {}
            // Also resolved before the settings load (`locations.rs`).
            "--hub" => hub = true,
            "--simulate" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--simulate needs a scenario file".to_owned())?;
                simulate = Some(std::path::PathBuf::from(value));
            }
            "--firstboot" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--firstboot needs a file".to_owned())?;
                first_boot = Some(std::path::PathBuf::from(value));
            }
            "--port" => {
                let value = args
                    .next()
                    .and_then(|v| v.into_string().ok())
                    .ok_or_else(|| "--port needs a value".to_owned())?;
                port = Some(parse_port(&value, "--port")?);
            }
            other => {
                if let Some(value) = other.strip_prefix("--port=") {
                    port = Some(parse_port(value, "--port")?);
                } else if let Some(value) = other.strip_prefix("--simulate=") {
                    simulate = Some(std::path::PathBuf::from(value));
                } else if let Some(value) = other.strip_prefix("--firstboot=") {
                    first_boot = Some(std::path::PathBuf::from(value));
                } else {
                    return Err(format!("unknown argument `{other}`; see --help"));
                }
            }
        }
    }
    if hub && simulate.is_some() {
        return Err(hub_refused("--simulate"));
    }
    if first_boot.is_some() && !headless {
        return Err("--firstboot needs --headless".to_owned());
    }
    if headless {
        // A station without a screen opens no browser and no tray icon.
        open_browser = false;
        tray = false;
    }
    Ok(Parsed::Run(Options {
        port,
        open_browser,
        tray,
        simulate,
        hub,
        headless,
        first_boot,
    }))
}

fn parse_port(value: &str, source: &str) -> Result<u16, String> {
    match value.trim().parse::<u16>() {
        Ok(port) if port >= 1024 => Ok(port),
        _ => Err(format!(
            "{source} must be a port in 1024-65535, got `{value}`"
        )),
    }
}

/// Ports to try, in order: an explicit port only, or the default with its
/// fallback range (appendix A `station.port`).
pub fn candidate_ports(requested: Option<u16>, default: u16) -> Vec<u16> {
    match requested {
        Some(port) => vec![port],
        None => std::iter::once(default).chain(8081..=8089).collect(),
    }
}

/// Opens `url` in the system browser without waiting (ADR-007).
pub fn open_browser(url: &str) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", "", url]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut c = std::process::Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut command = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
}

/// The `--version` line: the release, the core and the library schema
/// version (NFR-INST-006).
pub fn version_line() -> String {
    format!(
        "oosst-station {} (core {}, library schema {})",
        env!("CARGO_PKG_VERSION"),
        oosst_core::VERSION,
        crate::history::LATEST_VERSION
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str], env: Option<&str>) -> Result<Parsed, String> {
        parse(
            args.iter().map(OsString::from),
            env.map(str::to_owned),
            None,
            true,
        )
    }

    #[test]
    fn fr_data_009_record_raw_parses_its_flags_and_the_station_options() {
        let parsed = run(
            &[
                "record-raw",
                "--simulate",
                "s.json",
                "--out",
                "dir",
                "--duration",
                "2.5",
            ],
            None,
        );
        let Ok(Parsed::RecordRaw(options, record)) = parsed else {
            panic!("{parsed:?}");
        };
        assert_eq!(record.out, std::path::PathBuf::from("dir"));
        assert_eq!(record.duration_s, 2.5);
        assert_eq!(record.target_id, "issf_10m_air_pistol");
        assert_eq!(options.simulate, Some(std::path::PathBuf::from("s.json")));
        assert!(!options.open_browser && !options.tray);
        assert!(run(&["record-raw", "--duration", "2"], None).is_err());
        assert!(run(&["record-raw", "--out", "d", "--duration", "0"], None).is_err());
        assert!(run(&["record-raw", "--out", "d"], None).is_err());
        assert!(run(
            &["record-raw", "--out", "d", "--duration", "1", "--bad"],
            None
        )
        .is_err());
    }

    #[test]
    fn fr_data_012_check_images_parses_its_folders() {
        let check = |out: Option<&str>| {
            Ok(Parsed::CheckImages(CheckImages {
                folder: "dir".into(),
                out: out.map(Into::into),
            }))
        };
        assert_eq!(run(&["check-images", "dir"], None), check(None));
        let with_out = ["check-images", "dir", "--out", "report"];
        assert_eq!(run(&with_out, None), check(Some("report")));
        assert_eq!(run(&["check-images", "--help"], None), Ok(Parsed::Help));
        for wrong in [
            &["check-images"][..],
            &["check-images", "--out", "report"],
            &["check-images", "dir", "--out"],
            &["check-images", "dir", "--port", "1"],
        ] {
            assert!(run(wrong, None).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn m0_defaults_open_browser_on_default_port() {
        assert_eq!(
            run(&[], None),
            Ok(Parsed::Run(Options {
                port: None,
                open_browser: true,
                tray: true,
                simulate: None,
                hub: false,
                headless: false,
                first_boot: None,
            }))
        );
    }

    #[test]
    fn fr_cap_011_simulate_selects_a_scenario_file() {
        let expected = Ok(Parsed::Run(Options {
            port: None,
            open_browser: false,
            tray: true,
            simulate: Some("testdata/scenarios/basic_ap10.json".into()),
            hub: false,
            headless: false,
            first_boot: None,
        }));
        assert_eq!(
            run(
                &[
                    "--no-open",
                    "--simulate",
                    "testdata/scenarios/basic_ap10.json"
                ],
                None
            ),
            expected
        );
        assert_eq!(
            run(
                &["--no-open", "--simulate=testdata/scenarios/basic_ap10.json"],
                None
            ),
            expected
        );
        assert!(run(&["--simulate"], None).is_err());
    }

    #[test]
    fn fr_hub_001_hub_flag_selects_the_hub_mode() {
        assert_eq!(
            run(&["--hub", "--no-open"], None),
            Ok(Parsed::Run(Options {
                port: None,
                open_browser: false,
                tray: true,
                simulate: None,
                headless: false,
                first_boot: None,
                hub: true,
            }))
        );
        assert!(HELP.contains("--hub"));
    }

    #[test]
    fn fr_hub_001_hub_refuses_the_simulator_and_the_dataset_commands() {
        let refused = |args: &[&str], what: &str| {
            assert_eq!(run(args, None), Err(hub_refused(what)), "{args:?}");
        };
        refused(&["--hub", "--simulate", "s.json"], "--simulate");
        refused(&["--simulate=s.json", "--hub"], "--simulate");
        refused(
            &["record-raw", "--hub", "--out", "d", "--duration", "1"],
            "record-raw",
        );
        refused(&["replay", "dir", "--emit", "e.json", "--hub"], "replay");
    }

    #[test]
    fn m0_cli_port_overrides_environment() {
        assert_eq!(
            run(&["--no-open", "--port", "9000"], Some("18080")),
            Ok(Parsed::Run(Options {
                port: Some(9000),
                open_browser: false,
                tray: true,
                simulate: None,
                hub: false,
                headless: false,
                first_boot: None,
            }))
        );
        assert_eq!(
            run(&["--port=9001"], None),
            Ok(Parsed::Run(Options {
                port: Some(9001),
                open_browser: true,
                tray: true,
                simulate: None,
                hub: false,
                headless: false,
                first_boot: None,
            }))
        );
    }

    #[test]
    fn m0_rejects_invalid_ports_and_unknown_flags() {
        assert!(run(&["--port", "80"], None).is_err());
        assert!(run(&["--port"], None).is_err());
        assert!(run(&[], Some("nope")).is_err());
        assert!(run(&["--frobnicate"], None).is_err());
        assert_eq!(run(&["--help"], None), Ok(Parsed::Help));
        assert_eq!(run(&["--version"], None), Ok(Parsed::Version));
        assert_eq!(run(&["-V"], None), Ok(Parsed::Version));
    }

    /// NFR-INST-006: `--version` names the release, the core and the
    /// library schema version.
    #[test]
    fn nfr_inst_006_version_names_the_release_core_and_schema() {
        // For example "oosst-station 1.0.0 (core 1.0.0, library schema 10)".
        let line = version_line();
        let rest = line
            .strip_prefix(&format!(
                "oosst-station {} (core ",
                env!("CARGO_PKG_VERSION")
            ))
            .expect("release version first");
        let (core, schema) = rest
            .strip_suffix(')')
            .and_then(|rest| rest.split_once(", library schema "))
            .expect("core and schema version");
        assert_eq!(core, oosst_core::VERSION);
        assert_eq!(schema.parse::<u32>(), Ok(crate::history::LATEST_VERSION));
    }

    #[test]
    fn nfr_inst_002_no_tray_flag_and_environment() {
        let tray = |args: &[&str], env: Option<&str>| match parse(
            args.iter().map(OsString::from),
            None,
            env.map(str::to_owned),
            true,
        ) {
            Ok(Parsed::Run(options)) => options.tray,
            other => panic!("unexpected parse result {other:?}"),
        };
        assert!(tray(&[], None));
        assert!(!tray(&["--no-tray"], None));
        assert!(!tray(&[], Some("1")));
        assert!(tray(&[], Some("0")));
        assert!(tray(&[], Some("")));
        // The CLI wins over the environment.
        assert!(tray(&["--tray"], Some("1")));
        assert!(!tray(&["--tray", "--no-tray"], None));
    }

    #[test]
    fn nfr_inst_010_headless_flag_means_no_open_and_no_tray() {
        let expected = Ok(Parsed::Run(Options {
            port: None,
            open_browser: false,
            tray: false,
            simulate: None,
            headless: true,
            first_boot: None,
            hub: false,
        }));
        assert_eq!(run(&["--headless"], None), expected);
        // `--headless` wins over `--open` and `--tray` in any order.
        assert_eq!(run(&["--open", "--tray", "--headless"], None), expected);
        assert_eq!(run(&["--headless", "--open", "--tray"], None), expected);
        let Ok(Parsed::Run(options)) = run(&["--headless", "--port", "9000"], None) else {
            panic!("headless with a port");
        };
        assert_eq!((options.port, options.headless), (Some(9000), true));
        // Without the flag the station is not headless.
        let Ok(Parsed::Run(options)) = run(&[], None) else {
            panic!("defaults");
        };
        assert!(!options.headless);
    }

    #[test]
    fn nfr_inst_010_firstboot_needs_headless() {
        for args in [
            &["--headless", "--firstboot", "/boot/firmware/first.toml"][..],
            &["--firstboot=/boot/firmware/first.toml", "--headless"],
        ] {
            let Ok(Parsed::Run(options)) = run(args, None) else {
                panic!("{args:?}");
            };
            assert_eq!(
                options.first_boot.as_deref(),
                Some(std::path::Path::new("/boot/firmware/first.toml"))
            );
        }
        assert!(run(&["--firstboot", "first.toml"], None).is_err());
        assert!(run(&["--headless", "--firstboot"], None).is_err());
    }

    #[test]
    fn nfr_rel_010_restore_library_command_parses() {
        assert_eq!(run(&["restore-library"], None), Ok(Parsed::RestoreLibrary));
        assert_eq!(
            run(&["restore-library", "--hub"], None),
            Ok(Parsed::RestoreLibrary)
        );
        assert!(run(&["restore-library", "--port", "9000"], None).is_err());
    }

    #[test]
    fn fr_net_003_reset_owner_command_parses() {
        assert_eq!(run(&["reset-owner"], None), Ok(Parsed::ResetOwner));
        assert_eq!(
            run(&["reset-owner", "--portable"], None),
            Ok(Parsed::ResetOwner)
        );
        // A hub keeps its library in `hub/`, so `--hub` selects it.
        assert_eq!(run(&["reset-owner", "--hub"], None), Ok(Parsed::ResetOwner));
        // OOSST_PORT does not apply to the command.
        assert_eq!(run(&["reset-owner"], Some("9000")), Ok(Parsed::ResetOwner));
        assert_eq!(run(&["reset-owner", "--help"], None), Ok(Parsed::Help));
        assert!(run(&["reset-owner", "--port", "9000"], None).is_err());
        assert!(run(&["reset-owner", "--headless"], None).is_err());
        assert!(run(&["reset-owner", "--bad"], None).is_err());
    }

    #[test]
    fn m0_default_port_falls_back_but_explicit_port_does_not() {
        assert_eq!(
            candidate_ports(None, 8080),
            vec![8080, 8081, 8082, 8083, 8084, 8085, 8086, 8087, 8088, 8089]
        );
        assert_eq!(candidate_ports(Some(18080), 8080), vec![18080]);
    }
}
