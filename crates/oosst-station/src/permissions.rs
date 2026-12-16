//! Linux device permissions (NFR-INST-005, distribution-packaging decision
//! 4). OOSST installs no udev rule: UVC cameras and ALSA devices belong to
//! the `video` and `audio` groups. On a desktop, logind also gives the user
//! of the seat an ACL entry on these device nodes (`uaccess`). The
//! diagnostic tells the user which group is missing and the exact command
//! to join it, but only when the device nodes give this process no access.
//! Pure parsing with the file reads at the edge.

use serde_json::{json, Value};
use std::path::Path;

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

/// The access of this process to the device nodes of each kind:
/// `Some(true)` when a node gives read and write access, `Some(false)` when
/// nodes exist and none gives access, `None` when there is no node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeAccess {
    pub video: Option<bool>,
    pub audio: Option<bool>,
}

/// The access of one kind from the access of each of its nodes.
pub fn any_access(nodes: impl IntoIterator<Item = bool>) -> Option<bool> {
    nodes
        .into_iter()
        .fold(None, |found, node| Some(found.unwrap_or(false) || node))
}

/// `{video, audio, video_access, audio_access, missing, hint}` from the two
/// texts, the user name and the access to the device nodes. A group is
/// missing only when the process is not a member and the nodes of its kind
/// give no access: group membership alone is not a reason for a hint.
pub fn check(status: &str, groups: &str, user: &str, access: NodeAccess) -> Value {
    let mine = process_groups(status);
    let member = |name: &str| group_id(groups, name).map(|gid| mine.contains(&gid));
    let video = member("video");
    let audio = member("audio");
    let missing: Vec<&str> = [
        ("video", video, access.video),
        ("audio", audio, access.audio),
    ]
    .into_iter()
    .filter(|(_, member, access)| *member == Some(false) && *access == Some(false))
    .map(|(name, _, _)| name)
    .collect();
    let hint = (!missing.is_empty()).then(|| {
        format!(
            "Join the groups with `sudo usermod -aG {} {user}`, then log out and log in again.",
            missing.join(",")
        )
    });
    json!({
        "video": video,
        "audio": audio,
        "video_access": access.video,
        "audio_access": access.audio,
        "missing": missing,
        "hint": hint,
    })
}

/// A V4L2 node name: `video` and a number.
fn is_video_node(name: &str) -> bool {
    name.strip_prefix("video")
        .is_some_and(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
}

/// An ALSA capture node name: `pcmC<card>D<device>c`.
fn is_capture_node(name: &str) -> bool {
    name.strip_prefix("pcmC")
        .and_then(|rest| rest.strip_suffix('c'))
        .and_then(|rest| rest.split_once('D'))
        .is_some_and(|(card, device)| {
            [card, device]
                .iter()
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        })
}

/// True when this process can read and write `path`. The kernel check
/// (access(2)) uses the permission bits, the groups and the ACL entries of
/// the node, and does not open the device.
#[cfg(target_os = "linux")]
fn readable_and_writable(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(name) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `name` is a valid NUL-terminated path; access(2) only reads it.
    unsafe { libc::access(name.as_ptr(), libc::R_OK | libc::W_OK) == 0 }
}

/// Other systems have no device nodes to check.
#[cfg(not(target_os = "linux"))]
fn readable_and_writable(_path: &Path) -> bool {
    false
}

/// The access to the nodes in `folder` whose names pass `kind`.
fn folder_access(folder: &Path, kind: fn(&str) -> bool) -> Option<bool> {
    let entries = std::fs::read_dir(folder).ok()?;
    any_access(
        entries
            .flatten()
            .filter(|entry| entry.file_name().to_str().is_some_and(kind))
            .map(|entry| readable_and_writable(&entry.path())),
    )
}

/// The check of this process on Linux; `null` on other systems.
pub fn linux() -> Value {
    if !cfg!(target_os = "linux") {
        return Value::Null;
    }
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let groups = std::fs::read_to_string("/etc/group").unwrap_or_default();
    let user = std::env::var("USER").unwrap_or_else(|_| "$USER".to_owned());
    let access = NodeAccess {
        video: folder_access(Path::new("/dev"), is_video_node),
        audio: folder_access(Path::new("/dev/snd"), is_capture_node),
    };
    check(&status, &groups, &user, access)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUPS: &str = "root:x:0:\naudio:x:29:pulse\nvideo:x:44:\nana:x:1000:\n";
    /// Device nodes of both kinds, and none of them gives access.
    const NO_ACCESS: NodeAccess = NodeAccess {
        video: Some(false),
        audio: Some(false),
    };
    /// Each kind has a node that gives read and write access.
    const ACCESS: NodeAccess = NodeAccess {
        video: Some(true),
        audio: Some(true),
    };

    /// `ui-settings-consistency` 2.3: logind gives the user of the seat an
    /// ACL entry on the device nodes (`uaccess`), so most desktop users have
    /// access without the groups. Group membership alone is not a reason
    /// for a hint.
    #[test]
    fn nfr_inst_005_device_node_access_without_the_groups_gives_no_hint() {
        let value = check("Groups:\t1000\n", GROUPS, "ana", ACCESS);
        assert_eq!(value["video"], false);
        assert_eq!(value["audio"], false);
        assert_eq!(value["video_access"], true);
        assert_eq!(value["audio_access"], true);
        assert_eq!(value["missing"], json!([]));
        assert_eq!(value["hint"], Value::Null);
        // No device node: nothing to open yet, so no hint.
        let none = NodeAccess {
            video: None,
            audio: None,
        };
        assert_eq!(
            check("Groups:\t1000\n", GROUPS, "ana", none)["hint"],
            Value::Null
        );
        // Only the kind without access is in the hint.
        let audio_only = NodeAccess {
            video: Some(true),
            audio: Some(false),
        };
        let value = check("Groups:\t1000\n", GROUPS, "ana", audio_only);
        assert_eq!(value["missing"], json!(["audio"]));
        assert_eq!(
            value["hint"],
            "Join the groups with `sudo usermod -aG audio ana`, then log out and log in again."
        );
    }

    /// The access of one kind: one node with read and write access is
    /// enough (the station opens the device the user selects).
    #[test]
    fn nfr_inst_005_one_node_with_access_is_enough() {
        assert_eq!(any_access([]), None);
        assert_eq!(any_access([false, false]), Some(false));
        assert_eq!(any_access([false, true]), Some(true));
    }

    /// The real check of a node: a file that gives this user read and write
    /// access passes, and the same file without permission bits fails. The
    /// kernel check also reads the ACL entries of a node (access(2)).
    #[cfg(target_os = "linux")]
    #[test]
    fn nfr_inst_005_access_reads_the_permissions_of_the_node() {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("oosst-node-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let node = folder.join("video0");
        std::fs::write(&node, b"").unwrap();
        std::fs::set_permissions(&node, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(readable_and_writable(&node));
        std::fs::set_permissions(&node, std::fs::Permissions::from_mode(0o000)).unwrap();
        // The superuser has access to each file.
        let root = std::fs::read_to_string("/proc/self/status")
            .unwrap()
            .lines()
            .any(|line| line.starts_with("Uid:") && line.split_whitespace().nth(2) == Some("0"));
        assert_eq!(readable_and_writable(&node), root);
        assert!(!readable_and_writable(&folder.join("no-such-node")));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The nodes of a kind are the entries of the device folder with the
    /// name pattern of the kind.
    #[test]
    fn nfr_inst_005_device_node_names() {
        assert!(is_video_node("video0"));
        assert!(is_video_node("video12"));
        assert!(!is_video_node("video"));
        assert!(!is_video_node("vbi0"));
        assert!(is_capture_node("pcmC0D0c"));
        assert!(is_capture_node("pcmC1D10c"));
        assert!(!is_capture_node("pcmC0D0p"));
        assert!(!is_capture_node("controlC0"));
        assert!(!is_capture_node("timer"));
    }

    #[test]
    fn nfr_inst_005_member_of_both_groups_needs_no_hint() {
        let value = check("Name:\toosst\nGroups:\t29 44 1000\n", GROUPS, "ana", ACCESS);
        assert_eq!(value["video"], true);
        assert_eq!(value["audio"], true);
        assert_eq!(value["hint"], Value::Null);
    }

    #[test]
    fn nfr_inst_005_missing_group_gives_the_command() {
        let value = check("Groups:\t1000\n", GROUPS, "ana", NO_ACCESS);
        assert_eq!(value["missing"], json!(["video", "audio"]));
        assert_eq!(
            value["hint"],
            "Join the groups with `sudo usermod -aG video,audio ana`, then log out and log in again."
        );
        // A system without the group has no verdict for it.
        let value = check("Groups:\t44\n", "video:x:44:\n", "ana", NO_ACCESS);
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
