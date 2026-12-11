//! The platform facts that the UI shows (NFR-PORT-001, FR-NET-001,
//! `windows-native-texts`): the operating system, the camera back end and
//! the firewall hint of LAN access.
//!
//! The UI names the real back end (V4L2 on Linux, Media Foundation on
//! Windows), so no Linux-only text shows on Windows. The functions are
//! pure: the caller gives the operating system name
//! (`std::env::consts::OS`) and the path of the executable, so the tests
//! cover each platform on each host.

use serde_json::{json, Value};

/// The name of the Windows firewall rule of the documented commands.
pub const FIREWALL_RULE: &str = "OOSST station";

/// The native camera back end of the operating system `os`: `v4l2` on
/// Linux, `media_foundation` on Windows (ADR-019), else `none`
/// (NFR-PORT-004: no native camera adapter).
pub fn camera_backend(os: &str) -> &'static str {
    match os {
        "linux" => "v4l2",
        "windows" => "media_foundation",
        _ => "none",
    }
}

/// The `platform` object of `GET /api/v1/info` (docs/17 §4.1):
/// `{os, camera_backend}`. `camera_backend` is `simulator` when
/// `--simulate` replaced the real devices (FR-CAP-011).
pub fn info(os: &str, simulated: bool) -> Value {
    json!({
        "os": os,
        "camera_backend": if simulated { "simulator" } else { camera_backend(os) },
    })
}

/// The `firewall` object of `GET /api/v1/network` (FR-NET-001, A10).
///
/// On Windows, Windows Defender Firewall must allow the station program on
/// private networks, else LAN clients cannot connect and mDNS queries do
/// not arrive. A per-user install has no administrator rights, so the
/// station does not change a firewall rule itself. It gives the program
/// path and the two commands that an administrator can run:
///
/// 1. Delete each rule of the program. A "Cancel" in the Windows prompt
///    makes block rules, and a block rule wins over an allow rule.
/// 2. Add one inbound allow rule for the program on private networks, for
///    all protocols (TCP for HTTP, UDP 5353 for mDNS).
///
/// `null` on other systems.
pub fn firewall(os: &str, program: &str) -> Value {
    if os != "windows" {
        return Value::Null;
    }
    json!({
        "system": "windows",
        "program": program,
        "profile": "private",
        "commands": [
            format!("netsh advfirewall firewall delete rule name=all program=\"{program}\""),
            format!(
                "netsh advfirewall firewall add rule name=\"{FIREWALL_RULE}\" dir=in action=allow \
                 program=\"{program}\" profile=private enable=yes"
            ),
        ],
    })
}

/// The path of the running executable for [`firewall`], else the file
/// name of the program.
pub fn program_path() -> String {
    std::env::current_exe().map_or_else(
        |_| "oosst-station.exe".to_owned(),
        |path| path.display().to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// NFR-PORT-001: the UI names the real camera back end of each system.
    #[test]
    fn nfr_port_001_camera_backend_names_the_platform_adapter() {
        assert_eq!(camera_backend("linux"), "v4l2");
        assert_eq!(camera_backend("windows"), "media_foundation");
        assert_eq!(camera_backend("macos"), "none");
        assert_eq!(
            info("windows", false),
            json!({"os": "windows", "camera_backend": "media_foundation"})
        );
        assert_eq!(
            info("linux", false),
            json!({"os": "linux", "camera_backend": "v4l2"})
        );
        // The simulator replaces the native adapter on each system.
        assert_eq!(info("windows", true)["camera_backend"], "simulator");
        assert_eq!(info("linux", true)["camera_backend"], "simulator");
    }

    /// FR-NET-001, A10: on Windows the Network page gets the program path
    /// and the commands that allow it on private networks.
    #[test]
    fn fr_net_001_windows_firewall_hint_names_the_program() {
        let program = r"C:\Users\Ana Novak\AppData\Local\Programs\OOSST\oosst-station.exe";
        let hint = firewall("windows", program);
        assert_eq!(hint["system"], "windows");
        assert_eq!(hint["program"], program);
        assert_eq!(hint["profile"], "private");
        assert_eq!(
            hint["commands"],
            json!([
                "netsh advfirewall firewall delete rule name=all program=\"C:\\Users\\Ana Novak\\AppData\\Local\\Programs\\OOSST\\oosst-station.exe\"",
                "netsh advfirewall firewall add rule name=\"OOSST station\" dir=in action=allow program=\"C:\\Users\\Ana Novak\\AppData\\Local\\Programs\\OOSST\\oosst-station.exe\" profile=private enable=yes",
            ])
        );
    }

    /// FR-NET-001: other systems get no firewall hint.
    #[test]
    fn fr_net_001_no_firewall_hint_outside_windows() {
        assert_eq!(firewall("linux", "/usr/bin/oosst-station"), Value::Null);
        assert_eq!(
            firewall("macos", "/Applications/oosst-station"),
            Value::Null
        );
    }
}
