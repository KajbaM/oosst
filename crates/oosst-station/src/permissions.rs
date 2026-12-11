//! Linux device permissions (NFR-INST-005, distribution-packaging decision
//! 4). OOSST installs no udev rule: UVC cameras and ALSA devices belong to
//! the `video` and `audio` groups. The diagnostic tells the user which
//! group is missing and the exact command to join it. Pure parsing with
//! the file reads at the edge.

use serde_json::{json, Value};

/// The supplementary group ids of `Groups:` in `/proc/self/status`.
pub fn process_groups(status: &str) -> Vec<u32> {
    status
        .lines()
        .find_map(|line| line.strip_prefix("Groups:"))
        .map(|rest| {
            rest.split_whitespace()
                .filter_map(|gid| gid.parse().ok())
                .collect()
        })
        .unwrap_or_default()
}

/// The gid of the group `name` in an `/etc/group` text.
pub fn group_id(groups: &str, name: &str) -> Option<u32> {
    groups.lines().find_map(|line| {
        let mut fields = line.split(':');
        (fields.next()? == name).then_some(())?;
        fields.nth(1)?.parse().ok()
    })
}

/// `{video, audio, missing, hint}` from the two texts and the user name.
pub fn check(status: &str, groups: &str, user: &str) -> Value {
    let mine = process_groups(status);
    let member = |name: &str| group_id(groups, name).map(|gid| mine.contains(&gid));
    let video = member("video");
    let audio = member("audio");
    let missing: Vec<&str> = [("video", video), ("audio", audio)]
        .into_iter()
        .filter(|(_, member)| *member == Some(false))
        .map(|(name, _)| name)
        .collect();
    let hint = (!missing.is_empty()).then(|| {
        format!(
            "Join the groups with `sudo usermod -aG {} {user}`, then log out and log in again.",
            missing.join(",")
        )
    });
    json!({"video": video, "audio": audio, "missing": missing, "hint": hint})
}

/// The check of this process on Linux; `null` on other systems.
pub fn linux() -> Value {
    if !cfg!(target_os = "linux") {
        return Value::Null;
    }
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let groups = std::fs::read_to_string("/etc/group").unwrap_or_default();
    let user = std::env::var("USER").unwrap_or_else(|_| "$USER".to_owned());
    check(&status, &groups, &user)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUPS: &str = "root:x:0:\naudio:x:29:pulse\nvideo:x:44:\nana:x:1000:\n";

    #[test]
    fn nfr_inst_005_member_of_both_groups_needs_no_hint() {
        let value = check("Name:\toosst\nGroups:\t29 44 1000\n", GROUPS, "ana");
        assert_eq!(value["video"], true);
        assert_eq!(value["audio"], true);
        assert_eq!(value["hint"], Value::Null);
    }

    #[test]
    fn nfr_inst_005_missing_group_gives_the_command() {
        let value = check("Groups:\t1000\n", GROUPS, "ana");
        assert_eq!(value["missing"], json!(["video", "audio"]));
        assert_eq!(
            value["hint"],
            "Join the groups with `sudo usermod -aG video,audio ana`, then log out and log in again."
        );
        // A system without the group has no verdict for it.
        let value = check("Groups:\t44\n", "video:x:44:\n", "ana");
        assert_eq!(value["video"], true);
        assert_eq!(value["audio"], Value::Null);
        assert_eq!(value["hint"], Value::Null);
    }

    /// NFR-INST-005, `windows-native-texts`: the group check is for Linux
    /// only, so Windows shows no group warning.
    #[cfg(not(target_os = "linux"))]
    #[test]
    fn nfr_inst_005_no_group_check_outside_linux() {
        assert_eq!(linux(), Value::Null);
    }
}
