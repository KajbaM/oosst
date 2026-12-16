## MODIFIED Requirements

### Requirement: NFR-INST-005 Linux check of the camera and audio groups
On Linux the station SHALL check if the user is a member of the `video` and `audio` groups and if the device nodes of each kind give the process read and write access, and SHALL show a missing group with the command that adds it only when the process is not a member and no device node of that kind gives access. Group membership alone SHALL NOT give a hint, because logind gives the user of the seat an ACL entry on the device nodes (`uaccess`).

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`; refined 2026-12-16 (`ui-settings-consistency`)

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the station process on Linux is not a member of the `video` and `audio` groups of `/etc/group`, and no `/dev/video*` node and no `/dev/snd/pcmC*D*c` node gives it read and write access (`crates/oosst-station/src/permissions.rs`)
- **THEN** `station.permissions` of `GET /api/v1/diagnostics` has `missing` `["video", "audio"]`, `video_access` and `audio_access` false, and the hint "Join the groups with `sudo usermod -aG video,audio <user>`, then log out and log in again.", the station logs the hint at start, and the Diagnostics view shows it

#### Scenario: No missing group
- **WHEN** the process is a member of both groups, or the system has no group of that name
- **THEN** the check has no hint, and a group that the system does not have has the value `null`

#### Scenario: Access through an ACL entry
- **WHEN** the process is not a member of the `video` and `audio` groups, and a device node of each kind gives it read and write access, for example through the ACL entry `user:<user>:rw-` of logind
- **THEN** `missing` is empty, `video_access` and `audio_access` are true, the check has no hint, and the Diagnostics view shows no permission warning

#### Scenario: No device node
- **WHEN** the system has no device node of a kind, for example before the camera is connected
- **THEN** the access of that kind is `null`, and the check gives no hint for its group; an open error of the device gives its own hint
