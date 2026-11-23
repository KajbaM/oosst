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
    --tray           Show the status tray icon on a Linux desktop (default).
    --no-tray        Do not show the status tray icon. Also set by
                     OOSST_NO_TRAY=1.
    --simulate <SCENARIO.json>
                     Use the simulated camera and microphone of a scenario
                     file instead of the real devices (docs/19 §4).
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
}

#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    Run(Options),
    Help,
    /// `--version` (NFR-INST-006).
    Version,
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
    let mut port = match env_port {
        Some(value) => Some(parse_port(&value, "OOSST_PORT")?),
        None => None,
    };
    let mut open_browser = default_open;
    // Any value other than empty or `0` disables the tray.
    let mut tray = env_no_tray.is_none_or(|value| matches!(value.trim(), "" | "0"));
    let mut simulate = None;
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
            "--simulate" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--simulate needs a scenario file".to_owned())?;
                simulate = Some(std::path::PathBuf::from(value));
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
                } else {
                    return Err(format!("unknown argument `{other}`; see --help"));
                }
            }
        }
    }
    Ok(Parsed::Run(Options {
        port,
        open_browser,
        tray,
        simulate,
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
    fn m0_defaults_open_browser_on_default_port() {
        assert_eq!(
            run(&[], None),
            Ok(Parsed::Run(Options {
                port: None,
                open_browser: true,
                tray: true,
                simulate: None,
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
    fn m0_cli_port_overrides_environment() {
        assert_eq!(
            run(&["--no-open", "--port", "9000"], Some("18080")),
            Ok(Parsed::Run(Options {
                port: Some(9000),
                open_browser: false,
                tray: true,
                simulate: None,
            }))
        );
        assert_eq!(
            run(&["--port=9001"], None),
            Ok(Parsed::Run(Options {
                port: Some(9001),
                open_browser: true,
                tray: true,
                simulate: None,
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
    fn m0_default_port_falls_back_but_explicit_port_does_not() {
        assert_eq!(
            candidate_ports(None, 8080),
            vec![8080, 8081, 8082, 8083, 8084, 8085, 8086, 8087, 8088, 8089]
        );
        assert_eq!(candidate_ports(Some(18080), 8080), vec![18080]);
    }
}
