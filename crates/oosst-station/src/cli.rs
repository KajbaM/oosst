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
    --simulate <SCENARIO.json>
                     Use the simulated camera and microphone of a scenario
                     file instead of the real devices (docs/19 §4).
    -h, --help       Print this help.
";

#[derive(Debug, PartialEq, Eq)]
pub struct Options {
    /// Requested port. `None` means the default with automatic fallback.
    pub port: Option<u16>,
    pub open_browser: bool,
    /// Scenario file of the simulated devices (FR-CAP-011).
    pub simulate: Option<std::path::PathBuf>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    Run(Options),
    Help,
}

/// Parses the arguments after the program name. `env_port` is the value of
/// `OOSST_PORT`, if set; a CLI `--port` wins over it.
pub fn parse<I>(args: I, env_port: Option<String>, default_open: bool) -> Result<Parsed, String>
where
    I: IntoIterator<Item = OsString>,
{
    let mut port = match env_port {
        Some(value) => Some(parse_port(&value, "OOSST_PORT")?),
        None => None,
    };
    let mut open_browser = default_open;
    let mut simulate = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let arg = arg
            .into_string()
            .map_err(|_| "arguments must be valid UTF-8".to_owned())?;
        match arg.as_str() {
            "-h" | "--help" => return Ok(Parsed::Help),
            "--open" => open_browser = true,
            "--no-open" => open_browser = false,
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
                simulate: None,
            }))
        );
    }

    #[test]
    fn fr_cap_011_simulate_selects_a_scenario_file() {
        let expected = Ok(Parsed::Run(Options {
            port: None,
            open_browser: false,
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
                simulate: None,
            }))
        );
        assert_eq!(
            run(&["--port=9001"], None),
            Ok(Parsed::Run(Options {
                port: Some(9001),
                open_browser: true,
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
