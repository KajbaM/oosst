//! Release artifacts (distribution-packaging, NFR-INST-007).
//!
//! `cargo xtask package linux` builds the release binary for the
//! architecture of the host and makes in `dist/`:
//! - `oosst-<version>-linux-<x86_64|aarch64>.tar.gz` (binary, licence,
//!   docs, desktop file, icon),
//! - `oosst_<version>_<amd64|arm64>.deb` (with `dpkg-deb`),
//! - on x86-64 only: `oosst-<version>-x86_64.AppImage` (with
//!   `appimagetool`, when it is on the `PATH`; otherwise the step is
//!   skipped with a message),
//! - `SHA256SUMS`.
//!
//! The arm64 packages are for the Raspberry Pi station (NFR-INST-009,
//! change `raspberry-pi-station`). The `.deb` also has the systemd unit
//! `oosst.service` (`--headless`) and the maintainer scripts that make its
//! user `oosst`. The package never enables the unit (NFR-INST-010).
//!
//! `cargo xtask package windows` (on Windows) builds the release binary and
//! makes in `dist/`:
//! - `oosst-<version>-windows-x86_64.zip` (binary, simulator start file and
//!   scenario, licence, docs), the portable package,
//! - `oosst-<version>-windows-x86_64.msi` (with WiX 5, `wix` on the `PATH`;
//!   ADR-022), the per-user installer with the same files,
//! - `SHA256SUMS`.
//!
//! The web UI must be built first (`npm --prefix web run build`); the
//! station embeds it.

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(command: &mut Command) -> Result<(), String> {
    let shown = format!("{command:?}");
    let status = command.status().map_err(|e| format!("{shown}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{shown} exited with {status}"))
    }
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::copy(from, to)
        .map(|_| ())
        .map_err(|e| format!("copy {} to {}: {e}", from.display(), to.display()))
}

/// A Linux architecture of the release packages (NFR-INST-007,
/// NFR-INST-009).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinuxArch {
    X86_64,
    Aarch64,
}

impl LinuxArch {
    /// The architecture with the name of `std::env::consts::ARCH`.
    pub fn of(arch: &str) -> Option<Self> {
        match arch {
            "x86_64" => Some(Self::X86_64),
            "aarch64" => Some(Self::Aarch64),
            _ => None,
        }
    }

    /// The name in the archive name: `x86_64` or `aarch64`.
    pub fn archive(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Aarch64 => "aarch64",
        }
    }

    /// The Debian architecture: `amd64` or `arm64`.
    pub fn debian(self) -> &'static str {
        match self {
            Self::X86_64 => "amd64",
            Self::Aarch64 => "arm64",
        }
    }
}

/// The name of the Linux archive, without `.tar.gz`.
pub fn linux_name(version: &str, arch: LinuxArch) -> String {
    format!("oosst-{version}-linux-{}", arch.archive())
}

/// The Debian `control` file.
pub fn deb_control(version: &str, arch: LinuxArch, installed_kib: u64) -> String {
    format!(
        "Package: oosst\n\
         Version: {version}\n\
         Section: misc\n\
         Priority: optional\n\
         Architecture: {}\n\
         Maintainer: OOSST contributors\n\
         Installed-Size: {installed_kib}\n\
         Depends: libc6 (>= 2.35)\n\
         Recommends: libasound2 | libasound2t64\n\
         Description: optical sport-shooting trainer\n \
         OOSST draws the aiming trace of a camera on the gun, detects the shot\n \
         from its sound, scores it and analyses every shot. It works without\n \
         internet; the user interface opens in the browser.\n",
        arch.debian()
    )
}

/// The Debian version of a release version: `1.0.0-rc.1` → `1.0.0~rc.1`, so
/// a release candidate sorts before the release.
pub fn deb_version(version: &str) -> String {
    version.replacen('-', "~", 1)
}

/// The file name of the `.deb`. It has the release version, not the Debian
/// version, because GitHub changes `~` in a release asset name to `.`, and
/// `SHA256SUMS` must name the file that the release has (NFR-MAIN-008).
pub fn deb_file_name(version: &str, arch: LinuxArch) -> String {
    format!("oosst_{version}_{}.deb", arch.debian())
}

/// The files of `packaging/linux` in the archive.
pub const ARCHIVE_FILES: &[&str] = &["oosst.desktop", "oosst-hub.desktop", "oosst.svg"];

/// The files of `packaging/linux` in the `.deb`, with their path in the
/// package. Only the `.deb` has the systemd unit (NFR-INST-010).
pub const DEB_FILES: &[(&str, &str)] = &[
    ("oosst.desktop", "usr/share/applications/oosst.desktop"),
    (
        "oosst-hub.desktop",
        "usr/share/applications/oosst-hub.desktop",
    ),
    (
        "oosst.svg",
        "usr/share/icons/hicolor/scalable/apps/oosst.svg",
    ),
    ("copyright", "usr/share/doc/oosst/copyright"),
    ("oosst.service", "usr/lib/systemd/system/oosst.service"),
];

/// The maintainer scripts of the `.deb` in `packaging/linux`: `postinst`
/// makes the system user `oosst`, `prerm` stops and disables the unit
/// before a removal.
pub const DEB_SCRIPTS: &[&str] = &["postinst", "prerm"];

fn which(tool: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {tool}")])
        .output()
        .is_ok_and(|out| out.status.success())
}

pub fn linux(root: &Path) -> Result<(), String> {
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).map_err(|e| e.to_string())?;
    let version = crate::release::workspace_version(&manifest).ok_or("no workspace version")?;
    let arch = LinuxArch::of(std::env::consts::ARCH).ok_or_else(|| {
        format!(
            "no Linux package for the architecture {}",
            std::env::consts::ARCH
        )
    })?;
    if !root.join("web/dist/index.html").is_file() {
        return Err("web/dist is missing; run `npm --prefix web run build` first".to_owned());
    }
    run(Command::new("cargo").current_dir(root).args([
        "build",
        "--release",
        "-p",
        "oosst-station",
    ]))?;
    let binary = root.join("target/release/oosst-station");
    let files = root.join("packaging/linux");
    let dist = root.join("dist");
    let _ = std::fs::remove_dir_all(&dist);
    std::fs::create_dir_all(&dist).map_err(|e| e.to_string())?;
    let docs: Vec<PathBuf> = [
        "LICENSE",
        "README.md",
        "CHANGELOG.md",
        "THIRD_PARTY_LICENSES.txt",
    ]
    .iter()
    .map(|name| root.join(name))
    .filter(|path| path.is_file())
    .collect();

    // Archive.
    let name = linux_name(&version, arch);
    let folder = dist.join(&name);
    copy(&binary, &folder.join("oosst-station"))?;
    for file in ARCHIVE_FILES {
        copy(&files.join(file), &folder.join(file))?;
    }
    for doc in &docs {
        copy(doc, &folder.join(doc.file_name().unwrap_or_default()))?;
    }
    run(Command::new("tar")
        .current_dir(&dist)
        .args(["-czf", &format!("{name}.tar.gz"), &name]))?;

    // Debian package.
    let deb_root = dist.join("deb").join("oosst");
    copy(&binary, &deb_root.join("usr/bin/oosst-station"))?;
    for (file, target) in DEB_FILES {
        copy(&files.join(file), &deb_root.join(target))?;
    }
    for doc in &docs {
        copy(
            doc,
            &deb_root
                .join("usr/share/doc/oosst")
                .join(doc.file_name().unwrap_or_default()),
        )?;
    }
    let size_kib = std::fs::metadata(&binary)
        .map(|meta| meta.len() / 1024 + 64)
        .unwrap_or(0);
    let debian = deb_root.join("DEBIAN");
    std::fs::create_dir_all(&debian).map_err(|e| e.to_string())?;
    std::fs::write(
        debian.join("control"),
        deb_control(&deb_version(&version), arch, size_kib),
    )
    .map_err(|e| e.to_string())?;
    for script in DEB_SCRIPTS {
        let target = debian.join(script);
        copy(&files.join(script), &target)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755))
                .map_err(|e| e.to_string())?;
        }
    }
    let deb = dist.join(deb_file_name(&version, arch));
    run(Command::new("dpkg-deb")
        .args(["--root-owner-group", "--build"])
        .arg(&deb_root)
        .arg(&deb))?;

    // AppImage, on x86-64 only. The Raspberry Pi station uses the `.deb`
    // or the image (NFR-INST-009).
    if arch == LinuxArch::X86_64 {
        appimage(&dist, &files, &binary, &version)?;
    }

    // Checksums of the artifacts.
    let artifacts: Vec<String> = std::fs::read_dir(&dist)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    let output = Command::new("sha256sum")
        .current_dir(&dist)
        .args(&artifacts)
        .output()
        .map_err(|e| e.to_string())?;
    std::fs::write(dist.join("SHA256SUMS"), output.stdout).map_err(|e| e.to_string())?;
    for artifact in artifacts {
        eprintln!("xtask package: dist/{artifact}");
    }
    Ok(())
}

/// The AppImage of the x86-64 build (NFR-INST-007), when `appimagetool`
/// is on the `PATH`.
fn appimage(dist: &Path, files: &Path, binary: &Path, version: &str) -> Result<(), String> {
    let app_dir = dist.join("AppDir");
    copy(binary, &app_dir.join("usr/bin/oosst-station"))?;
    copy(&files.join("AppRun"), &app_dir.join("AppRun"))?;
    copy(&files.join("oosst.desktop"), &app_dir.join("oosst.desktop"))?;
    copy(&files.join("oosst.svg"), &app_dir.join("oosst.svg"))?;
    // appimagetool makes `.DirIcon` from a PNG with the name of `Icon=` in
    // the desktop file. Without it, `.DirIcon` is not valid, and a future
    // appimagetool refuses to build the AppImage (v0.8.5 release log).
    copy(&files.join("oosst.png"), &app_dir.join("oosst.png"))?;
    if which("appimagetool") {
        run(Command::new("appimagetool")
            .env("ARCH", "x86_64")
            .arg(&app_dir)
            .arg(dist.join(format!("oosst-{version}-x86_64.AppImage"))))?;
    } else {
        eprintln!("xtask package: appimagetool is not on the PATH; the AppImage is skipped");
    }
    Ok(())
}

/// The name of the Windows zip and of the folder in it.
pub fn windows_name(version: &str) -> String {
    format!("oosst-{version}-windows-x86_64")
}

/// The WiX version that builds the msi (ADR-022). WiX 6 and later come
/// with the Open Source Maintenance Fee agreement, which the project owner
/// has not reviewed, so the release workflow installs this version.
pub const WIX_VERSION: &str = "5.0.2";

/// The msi product version of a release version: `major.minor.patch`
/// without the pre-release part, because Windows Installer compares only
/// numbers. `None`: the version has no three numbers, or a number is out of
/// the msi range (255.255.65535).
pub fn msi_version(version: &str) -> Option<String> {
    let core = version.split(['-', '+']).next()?;
    let parts: Vec<u32> = core
        .split('.')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    match parts.as_slice() {
        [major, minor, patch] if *major <= 255 && *minor <= 255 && *patch <= 65_535 => {
            Some(format!("{major}.{minor}.{patch}"))
        }
        _ => None,
    }
}

/// The start files of the simulator and of the range hub (FR-HUB-010).
pub const WINDOWS_START_FILES: &[&str] = &["oosst-simulator.cmd", "oosst-hub.cmd"];

/// The scenarios of the simulator that the Windows zip carries.
pub const WINDOWS_SCENARIOS: [&str; 1] = ["basic_ap10.json"];

/// One line of `SHA256SUMS` in the format of `sha256sum` (text mode).
pub fn sha256sum_line(bytes: &[u8], name: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{hex}  {name}\n")
}

/// Builds the Windows zip and msi (NFR-INST-001, distribution-packaging
/// task 3.1). It runs on Windows: the zip comes from the `tar.exe` of
/// Windows (bsdtar), which selects the zip format by the file name.
pub fn windows(root: &Path) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("`cargo xtask package windows` runs on Windows only".to_owned());
    }
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).map_err(|e| e.to_string())?;
    let version = crate::release::workspace_version(&manifest).ok_or("no workspace version")?;
    if !root.join("web/dist/index.html").is_file() {
        return Err("web/dist is missing; run `npm --prefix web run build` first".to_owned());
    }
    run(Command::new("cargo").current_dir(root).args([
        "build",
        "--release",
        "-p",
        "oosst-station",
    ]))?;
    let dist = root.join("dist");
    let _ = std::fs::remove_dir_all(&dist);
    std::fs::create_dir_all(&dist).map_err(|e| e.to_string())?;
    let name = windows_name(&version);
    let folder = dist.join(&name);
    let files = root.join("packaging/windows");
    copy(
        &root.join("target/release/oosst-station.exe"),
        &folder.join("oosst-station.exe"),
    )?;
    copy(&files.join("README.txt"), &folder.join("README.txt"))?;
    for start in WINDOWS_START_FILES {
        copy(&files.join(start), &folder.join(start))?;
    }
    for scenario in WINDOWS_SCENARIOS {
        copy(
            &root.join("testdata/scenarios").join(scenario),
            &folder.join("scenarios").join(scenario),
        )?;
    }
    for doc in [
        "LICENSE",
        "README.md",
        "CHANGELOG.md",
        "THIRD_PARTY_LICENSES.txt",
    ] {
        let path = root.join(doc);
        if path.is_file() {
            copy(&path, &folder.join(doc))?;
        }
    }
    let zip = format!("{name}.zip");
    let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned());
    run(
        Command::new(Path::new(&system_root).join(r"System32\tar.exe"))
            .current_dir(&dist)
            .args(["-a", "-c", "-f", &zip, &name]),
    )?;
    let msi = format!("{name}.msi");
    build_msi(root, &folder, &version, &dist.join(&msi))?;
    let mut sums = String::new();
    for artifact in [&zip, &msi] {
        let bytes = std::fs::read(dist.join(artifact)).map_err(|e| e.to_string())?;
        sums.push_str(&sha256sum_line(&bytes, artifact));
        eprintln!("xtask package: dist/{artifact}");
    }
    std::fs::write(dist.join("SHA256SUMS"), sums).map_err(|e| e.to_string())?;
    Ok(())
}

/// Builds the msi from the folder of the zip contents with WiX
/// (`packaging/windows/oosst.wxs`, ADR-022).
fn build_msi(root: &Path, folder: &Path, version: &str, msi: &Path) -> Result<(), String> {
    let product = msi_version(version)
        .ok_or_else(|| format!("{version} has no msi form (major.minor.patch)"))?;
    let found = Command::new("wix").arg("--version").output().map_err(|_| {
        format!(
            "WiX is missing. Install it: dotnet tool install --global wix --version {WIX_VERSION}"
        )
    })?;
    let installed = String::from_utf8_lossy(&found.stdout);
    if !installed.trim().starts_with("5.") {
        return Err(format!(
            "WiX {} is installed; the msi needs WiX {WIX_VERSION} (ADR-022)",
            installed.trim()
        ));
    }
    let mut command = Command::new("wix");
    command.current_dir(root).args([
        "build",
        "packaging/windows/oosst.wxs",
        "-arch",
        "x64",
        // No debug file beside the msi in `dist/`.
        "-pdbtype",
        "none",
        "-d",
        &format!("Version={product}"),
        "-d",
        &format!("SourceDir={}", folder.display()),
        "-d",
        &format!(
            "IconFile={}",
            root.join("packaging/windows/oosst.ico").display()
        ),
        "-o",
        &msi.display().to_string(),
    ]);
    let notices = folder.join("THIRD_PARTY_LICENSES.txt");
    if notices.is_file() {
        command.args(["-d", &format!("ThirdPartyFile={}", notices.display())]);
    } else {
        eprintln!("xtask package: THIRD_PARTY_LICENSES.txt is missing; run `cargo xtask licenses` for a release");
    }
    run(&mut command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfr_inst_001_windows_zip_name_and_files() {
        assert_eq!(windows_name("0.8.0"), "oosst-0.8.0-windows-x86_64");
        assert_eq!(
            windows_name("1.0.0-rc.1"),
            "oosst-1.0.0-rc.1-windows-x86_64"
        );
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        assert!(root.join("packaging/windows/README.txt").is_file());
        for file in WINDOWS_START_FILES {
            let start =
                std::fs::read_to_string(root.join("packaging/windows").join(file)).expect("file");
            assert!(
                start.contains("\r\n"),
                "{file}: a cmd file has CRLF line ends"
            );
        }
        for scenario in WINDOWS_SCENARIOS {
            assert!(root.join("testdata/scenarios").join(scenario).is_file());
        }
        // The start file names the scenario that the zip carries.
        let start = std::fs::read_to_string(root.join("packaging/windows/oosst-simulator.cmd"))
            .expect("start file");
        assert!(start.contains(r"scenarios\basic_ap10.json"));
    }

    /// FR-HUB-010: the packages have an entry that starts the hub.
    #[test]
    fn fr_hub_010_the_packages_start_the_hub_without_a_terminal() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../packaging");
        let read = |file: &str| std::fs::read_to_string(root.join(file)).expect("file");
        assert!(read("linux/oosst-hub.desktop").contains("\nExec=oosst-station --hub\n"));
        assert!(DEB_FILES
            .iter()
            .any(|(file, _)| *file == "oosst-hub.desktop"));
        assert!(ARCHIVE_FILES.contains(&"oosst-hub.desktop"));
        assert!(read("windows/oosst-hub.cmd").contains(r#""%~dp0oosst-station.exe" --hub %*"#));
        let msi = read("windows/oosst.wxs");
        assert!(msi.contains(r#"Name="OOSST range hub""#));
        assert!(msi.contains(r#"Arguments="--hub""#));
    }

    #[test]
    fn nfr_inst_001_msi_version_drops_the_pre_release() {
        assert_eq!(msi_version("0.8.0").as_deref(), Some("0.8.0"));
        assert_eq!(msi_version("1.0.0-rc.1").as_deref(), Some("1.0.0"));
        assert_eq!(msi_version("1.2.3+build.5").as_deref(), Some("1.2.3"));
        assert_eq!(msi_version("1.2"), None);
        assert_eq!(msi_version("256.0.0"), None);
        assert_eq!(msi_version("1.0.x"), None);
    }

    /// The msi source names each file of the zip, installs for the user
    /// only, and keeps its upgrade code (ADR-022).
    #[test]
    fn nfr_inst_001_msi_source() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let source =
            std::fs::read_to_string(root.join("packaging/windows/oosst.wxs")).expect("oosst.wxs");
        // A new upgrade code makes a second product: the old version then
        // stays installed beside the new one.
        assert!(source.contains(r#"UpgradeCode="1211503C-74C4-47BB-A75D-512982B25F0C""#));
        assert!(source.contains(r#"Scope="perUser""#));
        for file in [
            "oosst-station.exe",
            "README.txt",
            "oosst-simulator.cmd",
            "oosst-hub.cmd",
            "LICENSE",
            "README.md",
            "CHANGELOG.md",
        ] {
            assert!(
                source.contains(&format!(r"$(var.SourceDir)\{file}")),
                "{file}"
            );
        }
        for scenario in WINDOWS_SCENARIOS {
            assert!(
                source.contains(&format!(r"scenarios\{scenario}")),
                "{scenario}"
            );
        }
        assert!(root.join("packaging/windows/oosst.ico").is_file());
        // The release workflow installs the WiX version of xtask.
        let release = std::fs::read_to_string(root.join(".github/workflows/release.yml"))
            .expect("release.yml");
        assert!(release.contains(&format!("wix --version {WIX_VERSION}")));
    }

    #[test]
    fn nfr_main_008_sha256sums_line_matches_sha256sum() {
        // `printf abc | sha256sum`.
        assert_eq!(
            sha256sum_line(b"abc", "a.zip"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  a.zip\n"
        );
    }

    /// The application icon of the packages and the browser icon of the
    /// station UI are one mark: the files must not differ.
    #[test]
    fn nfr_inst_007_package_icon_is_the_ui_favicon() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let read = |path: &str| std::fs::read(root.join(path)).expect(path);
        assert_eq!(
            read("packaging/linux/oosst.svg"),
            read("web/public/favicon.svg"),
            "copy packaging/linux/oosst.svg to web/public/favicon.svg"
        );
    }

    /// The PNG icon of the AppImage is the 256 × 256 PNG image of the
    /// Windows icon, so the two packages show the same mark.
    #[test]
    fn nfr_inst_007_appimage_png_icon_is_the_windows_icon_image() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let png = std::fs::read(root.join("packaging/linux/oosst.png")).expect("oosst.png");
        let ico = std::fs::read(root.join("packaging/windows/oosst.ico")).expect("oosst.ico");
        let u32_at =
            |at: usize| u32::from_le_bytes([ico[at], ico[at + 1], ico[at + 2], ico[at + 3]]);
        let count = usize::from(u16::from_le_bytes([ico[4], ico[5]]));
        // An icon directory entry is 16 bytes; width 0 means 256 pixels.
        let image = (0..count)
            .map(|i| 6 + 16 * i)
            .find(|&entry| ico[entry] == 0 && ico[entry + 1] == 0)
            .map(|entry| {
                let size = u32_at(entry + 8) as usize;
                let offset = u32_at(entry + 12) as usize;
                &ico[offset..offset + size]
            })
            .expect("a 256 x 256 image in oosst.ico");
        assert_eq!(
            png.as_slice(),
            image,
            "extract the 256 x 256 PNG of packaging/windows/oosst.ico to packaging/linux/oosst.png"
        );
        // PNG signature, then the IHDR width and height.
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[16..24], &[0, 0, 1, 0, 0, 0, 1, 0]);
    }

    #[test]
    fn nfr_main_008_release_asset_names_have_no_tilde() {
        // GitHub changes `~` in an asset name to `.`, and SHA256SUMS then
        // names a file that the release does not have (2026-12-03,
        // v0.9.0-rc.1). The control file keeps the Debian version.
        let x86 = LinuxArch::X86_64;
        assert_eq!(deb_file_name("1.0.0", x86), "oosst_1.0.0_amd64.deb");
        assert_eq!(
            deb_file_name("1.0.0-rc.2", x86),
            "oosst_1.0.0-rc.2_amd64.deb"
        );
        assert!(!deb_file_name("1.0.0-rc.2", x86).contains('~'));
        assert!(!deb_file_name("1.0.0-rc.2", LinuxArch::Aarch64).contains('~'));
    }

    #[test]
    fn nfr_inst_007_debian_metadata() {
        assert_eq!(deb_version("1.0.0"), "1.0.0");
        assert_eq!(deb_version("1.0.0-rc.2"), "1.0.0~rc.2");
        let control = deb_control("1.0.0", LinuxArch::X86_64, 9000);
        assert!(control.starts_with("Package: oosst\nVersion: 1.0.0\n"));
        assert!(control.contains("Architecture: amd64\n"));
        assert!(control.contains("Installed-Size: 9000\n"));
        assert!(control.ends_with('\n'));
    }

    #[test]
    fn nfr_port_001_deb_needs_glibc_2_35_only() {
        for arch in [LinuxArch::X86_64, LinuxArch::Aarch64] {
            let control = deb_control("1.0.0", arch, 9000);
            let depends: Vec<&str> = control
                .lines()
                .filter(|line| line.starts_with("Depends:"))
                .collect();
            assert_eq!(depends, ["Depends: libc6 (>= 2.35)"], "{arch:?}");
        }
    }

    #[test]
    fn nfr_inst_009_arm64_package_names() {
        let arm = LinuxArch::Aarch64;
        assert_eq!(LinuxArch::of("aarch64"), Some(arm));
        assert_eq!(LinuxArch::of("x86_64"), Some(LinuxArch::X86_64));
        assert_eq!(LinuxArch::of("arm"), None);
        assert_eq!(deb_file_name("1.0.0", arm), "oosst_1.0.0_arm64.deb");
        assert_eq!(
            format!("{}.tar.gz", linux_name("1.0.0", arm)),
            "oosst-1.0.0-linux-aarch64.tar.gz"
        );
        assert_eq!(
            linux_name("1.0.0", LinuxArch::X86_64),
            "oosst-1.0.0-linux-x86_64"
        );
        let control = deb_control("1.0.0", arm, 9000);
        assert!(control.contains("Architecture: arm64\n"));
    }

    /// NFR-INST-010: the `.deb` has the systemd unit of a headless station
    /// and the scripts that make its user. The unit runs `--headless` as
    /// the user `oosst`, and no script enables or starts it, so a desktop
    /// install never starts a second station. The archive has no unit.
    #[test]
    fn nfr_inst_010_deb_has_the_service_unit_but_does_not_enable_it() {
        let files = Path::new(env!("CARGO_MANIFEST_DIR")).join("../packaging/linux");
        for (file, _) in DEB_FILES {
            assert!(files.join(file).is_file(), "{file}");
        }
        assert!(DEB_FILES.contains(&("oosst.service", "usr/lib/systemd/system/oosst.service")));
        assert!(!ARCHIVE_FILES.contains(&"oosst.service"));
        let unit = std::fs::read_to_string(files.join("oosst.service")).expect("unit");
        for line in [
            "ExecStart=/usr/bin/oosst-station --headless --firstboot /boot/firmware/oosst-firstboot.toml",
            "User=oosst",
            // systemd makes the data folder when it is missing.
            "StateDirectory=oosst",
            "StateDirectoryMode=0750",
            "WantedBy=multi-user.target",
        ] {
            assert!(unit.lines().any(|l| l == line), "{line}");
        }
        for script in DEB_SCRIPTS {
            let text = std::fs::read_to_string(files.join(script)).expect("script");
            assert!(text.starts_with("#!/bin/sh\n"), "{script}");
            assert!(!text.contains("systemctl enable"), "{script}");
            assert!(!text.contains("systemctl start"), "{script}");
        }
        let postinst = std::fs::read_to_string(files.join("postinst")).expect("postinst");
        assert!(postinst.contains("useradd --system"));
        assert!(postinst.contains("--home-dir /var/lib/oosst"));
    }

    /// NFR-INST-010: the release and Nightly build the Raspberry Pi image
    /// from the arm64 `.deb` with one script. The script pins the tool to a
    /// commit and checks each image before it packs it.
    #[test]
    fn nfr_inst_010_release_and_nightly_build_the_rpi_image() {
        let root = crate::workspace_root();
        let read = |path: &str| {
            std::fs::read_to_string(root.join(path))
                .unwrap_or_else(|error| panic!("{path}: {error}"))
                .replace("\r\n", "\n")
        };
        let release = read(".github/workflows/release.yml");
        assert!(release.contains("  build-rpi-image:\n    needs: build-linux-arm64\n"));
        assert!(release.contains("./packaging/rpi-image/build.sh dist-arm64/*.deb dist"));
        assert!(release
            .contains("needs: [build-linux, build-linux-arm64, build-rpi-image, build-windows]"));
        assert!(read(".github/workflows/nightly.yml").contains("./packaging/rpi-image/build.sh"));
        let build = read("packaging/rpi-image/build.sh");
        let commit = build
            .lines()
            .find_map(|line| line.strip_prefix("TOOL_COMMIT="))
            .expect("TOOL_COMMIT");
        assert!(commit.len() == 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit()));
        let at = |text: &str| build.find(text).unwrap_or_else(|| panic!("no {text}"));
        assert!(at("check.sh\" \"$image\"") < at("xz -T0"));
        assert!(build.contains("init_format: \"rpi-preseed\""));
        // The lane file of the image has only comments: the defaults apply.
        let lane = read("packaging/rpi-image/files/oosst-firstboot.toml");
        assert!(lane
            .lines()
            .all(|line| line.is_empty() || line.starts_with('#')));
        assert!(lane.contains("# lane_number = 1\n") && lane.contains("# lane_name = "));
    }
}
