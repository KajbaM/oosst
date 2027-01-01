//! Device identity from Linux sysfs (FR-CAP-001, FR-CAP-009, docs/14 §8.1).
//!
//! A V4L2 node `/sys/class/video4linux/videoN` and a sound card
//! `/sys/class/sound/cardN` point (`device`) to a USB interface. The parent
//! USB device has `idVendor`, `idProduct`, `serial`, `product` and `speed`.
//! Every function takes the sysfs root, so tests use a fake tree.

use oosst_core::devices::identity::{AudioInputInfo, DeviceIdentity};
use std::path::{Path, PathBuf};

/// The real sysfs root.
pub const SYS_ROOT: &str = "/sys";

fn read_trimmed(path: &Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

/// The USB device directory above a sysfs `device` link: the first
/// ancestor that has an `idVendor` file (at most 4 levels up).
fn usb_device_dir(device_link: &Path) -> Option<PathBuf> {
    let mut dir = std::fs::canonicalize(device_link).ok()?;
    for _ in 0..4 {
        if dir.join("idVendor").is_file() {
            return Some(dir);
        }
        dir = dir.parent()?.to_path_buf();
    }
    None
}

/// The USB part of an identity and the link speed, Mbit/s.
fn usb_identity(device_link: &Path, identity: &mut DeviceIdentity) -> Option<u32> {
    let dir = usb_device_dir(device_link)?;
    identity.vendor_id = read_trimmed(&dir.join("idVendor")).map(|id| id.to_lowercase());
    identity.product_id = read_trimmed(&dir.join("idProduct")).map(|id| id.to_lowercase());
    identity.serial = read_trimmed(&dir.join("serial"));
    identity.product = read_trimmed(&dir.join("product"));
    identity.usb_port = dir
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned);
    // `speed` is in Mbit/s; USB 1.0 low speed is `1.5`.
    read_trimmed(&dir.join("speed")).and_then(|speed| {
        speed
            .split('.')
            .next()
            .and_then(|whole| whole.parse::<u32>().ok())
            .map(|whole| whole.max(1))
    })
}

/// The identity of a V4L2 node and its USB link speed, Mbit/s.
pub fn video_identity(sys_root: &Path, node: &str) -> (DeviceIdentity, Option<u32>) {
    let dir = sys_root.join("class/video4linux").join(node);
    let mut identity = DeviceIdentity {
        name: read_trimmed(&dir.join("name")).unwrap_or_default(),
        interface: read_trimmed(&dir.join("index")).and_then(|index| index.parse().ok()),
        ..DeviceIdentity::default()
    };
    let speed = usb_identity(&dir.join("device"), &mut identity);
    (identity, speed)
}

/// The drivers of the image and video processors of a board. Their V4L2
/// nodes look like cameras, because they give frames, but they have no
/// sensor: they convert the frames that a program gives them.
/// - Raspberry Pi 4: `bcm2835-isp` and `bcm2835-codec`.
/// - Raspberry Pi 5: `pispbe`.
/// - Both: `rpi-hevc-dec`.
const PROCESSOR_DRIVERS: [&str; 4] = ["bcm2835-isp", "bcm2835-codec", "pispbe", "rpi-hevc-dec"];

/// True when the V4L2 node belongs to an image or video processor and not
/// to a camera (FR-CAP-001).
pub fn is_processor(sys_root: &Path, node: &str) -> bool {
    let driver = sys_root
        .join("class/video4linux")
        .join(node)
        .join("device/driver");
    std::fs::canonicalize(driver).is_ok_and(|driver| {
        driver
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| PROCESSOR_DRIVERS.contains(&name))
    })
}

/// The USB identities of the sound cards.
pub fn sound_cards(sys_root: &Path) -> Vec<DeviceIdentity> {
    let Ok(entries) = std::fs::read_dir(sys_root.join("class/sound")) else {
        return Vec::new();
    };
    let mut cards: Vec<(String, DeviceIdentity)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_owned();
            if !name.starts_with("card") {
                return None;
            }
            let mut identity = DeviceIdentity {
                name: read_trimmed(&entry.path().join("id")).unwrap_or_default(),
                ..DeviceIdentity::default()
            };
            usb_identity(&entry.path().join("device"), &mut identity)?;
            Some((name, identity))
        })
        .collect();
    cards.sort_by(|left, right| left.0.cmp(&right.0));
    cards.into_iter().map(|(_, identity)| identity).collect()
}

/// Adds the USB identity of its sound card to each input whose name
/// contains the card's USB product string (at least 4 characters). The
/// longest product string wins: the input "WN Camera VGA Mono" is of the
/// card "WN Camera VGA" and not of the card "WN Camera". Of equal strings
/// the first card wins.
pub fn audio_inputs(names: &[&str], cards: &[DeviceIdentity]) -> Vec<AudioInputInfo> {
    names
        .iter()
        .map(|name| {
            let lower = name.to_lowercase();
            let usb = cards
                .iter()
                .rev()
                .filter_map(|card| {
                    let product = card.product.as_deref()?.trim().to_lowercase();
                    (product.len() >= 4 && lower.contains(&product))
                        .then_some((product.len(), card))
                })
                .max_by_key(|(length, _)| *length)
                .map(|(_, card)| card.clone());
            AudioInputInfo {
                name: (*name).to_owned(),
                usb,
            }
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A fake sysfs tree with one USB camera (`video0` capture and
    /// `video1` metadata) and its sound card `card1`.
    pub(crate) fn fake_sysfs(serial: Option<&str>) -> PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("oosst-sysfs-{}-{unique}", std::process::id()));
        let usb = root.join("devices/pci0000:00/usb3/3-2");
        for interface in ["3-2:1.0", "3-2:1.3"] {
            std::fs::create_dir_all(usb.join(interface)).expect("usb dir");
        }
        std::fs::write(usb.join("idVendor"), "1BCF\n").expect("vendor");
        std::fs::write(usb.join("idProduct"), "2c99\n").expect("product id");
        std::fs::write(usb.join("product"), "WN Camera\n").expect("product");
        std::fs::write(usb.join("speed"), "480\n").expect("speed");
        if let Some(serial) = serial {
            std::fs::write(usb.join("serial"), format!("{serial}\n")).expect("serial");
        }
        for (node, index) in [("video0", "0"), ("video1", "1")] {
            let dir = root.join("class/video4linux").join(node);
            std::fs::create_dir_all(&dir).expect("node dir");
            std::fs::write(dir.join("name"), "WN Camera: WN Camera\n").expect("name");
            std::fs::write(dir.join("index"), format!("{index}\n")).expect("index");
            std::os::unix::fs::symlink(usb.join("3-2:1.0"), dir.join("device")).expect("link");
        }
        let card = root.join("class/sound/card1");
        std::fs::create_dir_all(&card).expect("card dir");
        std::fs::write(card.join("id"), "Camera\n").expect("card id");
        std::os::unix::fs::symlink(usb.join("3-2:1.3"), card.join("device")).expect("link");
        let onboard = root.join("class/sound/card0");
        std::fs::create_dir_all(&onboard).expect("card dir");
        std::fs::write(onboard.join("id"), "PCH\n").expect("card id");
        root
    }

    #[test]
    fn fr_cap_001_reads_vendor_product_serial_port_and_speed() {
        let root = fake_sysfs(Some("SN0001"));
        let (identity, speed) = video_identity(&root, "video0");
        assert_eq!(identity.name, "WN Camera: WN Camera");
        assert_eq!(identity.usb_id().as_deref(), Some("1bcf:2c99"));
        assert_eq!(identity.serial.as_deref(), Some("SN0001"));
        assert_eq!(identity.product.as_deref(), Some("WN Camera"));
        assert_eq!(identity.usb_port.as_deref(), Some("3-2"));
        assert_eq!(identity.interface, Some(0));
        assert_eq!(speed, Some(480));
        assert_eq!(video_identity(&root, "video1").0.interface, Some(1));
        let (missing, speed) = video_identity(&root, "video9");
        assert_eq!(missing, DeviceIdentity::default());
        assert_eq!(speed, None);
        let _ = std::fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn fr_cap_001_the_image_processor_of_a_board_is_not_a_camera() {
        let root = fake_sysfs(None);
        for (node, driver) in [
            ("video0", "uvcvideo"),
            ("video10", "bcm2835-codec"),
            ("video14", "bcm2835-isp"),
            ("video19", "rpi-hevc-dec"),
            ("video20", "pispbe"),
        ] {
            let device = root.join("class/video4linux").join(node).join("device");
            std::fs::create_dir_all(&device).expect("device");
            let folder = root.join("bus/drivers").join(driver);
            std::fs::create_dir_all(&folder).expect("driver");
            std::os::unix::fs::symlink(&folder, device.join("driver")).expect("link");
        }
        assert!(!is_processor(&root, "video0"), "a USB camera");
        for node in ["video10", "video14", "video19", "video20"] {
            assert!(is_processor(&root, node), "{node}");
        }
        // A node without a driver link, for example a virtual camera.
        assert!(!is_processor(&root, "video1"));
        assert!(!is_processor(&root, "video99"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn fr_cap_009_inputs_get_the_usb_identity_of_their_sound_card() {
        let root = fake_sysfs(None);
        let cards = sound_cards(&root);
        assert_eq!(cards.len(), 1, "the onboard card is not on USB");
        assert_eq!(cards[0].usb_id().as_deref(), Some("1bcf:2c99"));
        let inputs = audio_inputs(&["Built-in Audio Analog Stereo", "WN Camera Mono"], &cards);
        assert_eq!(inputs[0].usb, None);
        assert_eq!(
            inputs[1]
                .usb
                .as_ref()
                .and_then(DeviceIdentity::usb_id)
                .as_deref(),
            Some("1bcf:2c99")
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn fr_cap_009_the_longest_product_name_gives_the_sound_card() {
        let card = |product: &str, port: &str| DeviceIdentity {
            product: Some(product.to_owned()),
            usb_port: Some(port.to_owned()),
            ..DeviceIdentity::default()
        };
        let port = |cards: &[DeviceIdentity], name: &str| {
            audio_inputs(&[name], cards)
                .remove(0)
                .usb
                .and_then(|usb| usb.usb_port)
        };
        let short = card("WN Camera", "1-1");
        let long = card("WN Camera VGA", "1-2");
        for cards in [[short.clone(), long.clone()], [long, short.clone()]] {
            assert_eq!(port(&cards, "WN Camera VGA Mono").as_deref(), Some("1-2"));
            assert_eq!(port(&cards, "WN Camera Mono").as_deref(), Some("1-1"));
        }
        let equal = [short, card("WN Camera", "1-3")];
        assert_eq!(port(&equal, "WN Camera Mono").as_deref(), Some("1-1"));
    }
}
