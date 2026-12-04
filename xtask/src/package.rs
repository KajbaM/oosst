//! Release artifacts (distribution-packaging, NFR-INST-007).
//!
//! `cargo xtask package linux` builds the release binary and makes in
//! `dist/`:
//! - `oosst-<version>-linux-x86_64.tar.gz` (binary, licence, docs, desktop
//!   file, icon),
//! - `oosst_<version>_amd64.deb` (with `dpkg-deb`),
//! - `oosst-<version>-x86_64.AppImage` (with `appimagetool`, when it is on
//!   the `PATH`; otherwise the step is skipped with a message),
//! - `SHA256SUMS`.
//!
//! `cargo xtask package windows` (on Windows) builds the release binary and
//! makes in `dist/` the experimental `oosst-<version>-windows-x86_64.zip`
//! (binary, simulator start file and scenario, licence, docs) and
//! `SHA256SUMS`. The Windows camera adapter is not done yet (ADR-019), so
//! the zip is for the simulator.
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

/// The Debian `control` file.
pub fn deb_control(version: &str, installed_kib: u64) -> String {
    format!(
        "Package: oosst\n\
         Version: {version}\n\
         Section: misc\n\
         Priority: optional\n\
         Architecture: amd64\n\
         Maintainer: OOSST contributors\n\
         Installed-Size: {installed_kib}\n\
         Depends: libc6 (>= 2.35)\n\
         Recommends: libasound2 | libasound2t64\n\
         Description: optical sport-shooting trainer\n \
         OOSST draws the aiming trace of a camera on the gun, detects the shot\n \
         from its sound, scores it and analyses every shot. It works without\n \
         internet; the user interface opens in the browser.\n"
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
pub fn deb_file_name(version: &str) -> String {
    format!("oosst_{version}_amd64.deb")
}

fn which(tool: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {tool}")])
        .output()
        .is_ok_and(|out| out.status.success())
}

pub fn linux(root: &Path) -> Result<(), String> {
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
    let name = format!("oosst-{version}-linux-x86_64");
    let folder = dist.join(&name);
    copy(&binary, &folder.join("oosst-station"))?;
    copy(&files.join("oosst.desktop"), &folder.join("oosst.desktop"))?;
    copy(&files.join("oosst.svg"), &folder.join("oosst.svg"))?;
    for doc in &docs {
        copy(doc, &folder.join(doc.file_name().unwrap_or_default()))?;
    }
    run(Command::new("tar")
        .current_dir(&dist)
        .args(["-czf", &format!("{name}.tar.gz"), &name]))?;

    // Debian package.
    let deb_root = dist.join("deb").join("oosst");
    copy(&binary, &deb_root.join("usr/bin/oosst-station"))?;
    copy(
        &files.join("oosst.desktop"),
        &deb_root.join("usr/share/applications/oosst.desktop"),
    )?;
    copy(
        &files.join("oosst.svg"),
        &deb_root.join("usr/share/icons/hicolor/scalable/apps/oosst.svg"),
    )?;
    copy(
        &files.join("copyright"),
        &deb_root.join("usr/share/doc/oosst/copyright"),
    )?;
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
        deb_control(&deb_version(&version), size_kib),
    )
    .map_err(|e| e.to_string())?;
    let deb = dist.join(deb_file_name(&version));
    run(Command::new("dpkg-deb")
        .args(["--root-owner-group", "--build"])
        .arg(&deb_root)
        .arg(&deb))?;

    // AppImage.
    let app_dir = dist.join("AppDir");
    copy(&binary, &app_dir.join("usr/bin/oosst-station"))?;
    copy(&files.join("AppRun"), &app_dir.join("AppRun"))?;
    copy(&files.join("oosst.desktop"), &app_dir.join("oosst.desktop"))?;
    copy(&files.join("oosst.svg"), &app_dir.join("oosst.svg"))?;
    if which("appimagetool") {
        run(Command::new("appimagetool")
            .env("ARCH", "x86_64")
            .arg(&app_dir)
            .arg(dist.join(format!("oosst-{version}-x86_64.AppImage"))))?;
    } else {
        eprintln!("xtask package: appimagetool is not on the PATH; the AppImage is skipped");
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

/// The name of the Windows zip and of the folder in it.
pub fn windows_name(version: &str) -> String {
    format!("oosst-{version}-windows-x86_64")
}

/// The scenarios of the simulator that the Windows zip carries.
pub const WINDOWS_SCENARIOS: [&str; 1] = ["basic_ap10.json"];

/// One line of `SHA256SUMS` in the format of `sha256sum` (text mode).
pub fn sha256sum_line(bytes: &[u8], name: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{hex}  {name}\n")
}

/// Builds the experimental Windows zip (NFR-INST-001, distribution-packaging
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
    copy(
        &files.join("oosst-simulator.cmd"),
        &folder.join("oosst-simulator.cmd"),
    )?;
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
    let bytes = std::fs::read(dist.join(&zip)).map_err(|e| e.to_string())?;
    std::fs::write(dist.join("SHA256SUMS"), sha256sum_line(&bytes, &zip))
        .map_err(|e| e.to_string())?;
    eprintln!("xtask package: dist/{zip}");
    Ok(())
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
        for file in ["README.txt", "oosst-simulator.cmd"] {
            assert!(
                root.join("packaging/windows").join(file).is_file(),
                "{file}"
            );
        }
        for scenario in WINDOWS_SCENARIOS {
            assert!(root.join("testdata/scenarios").join(scenario).is_file());
        }
        // The start file names the scenario that the zip carries.
        let start = std::fs::read_to_string(root.join("packaging/windows/oosst-simulator.cmd"))
            .expect("start file");
        assert!(start.contains(r"scenarios\basic_ap10.json"));
        assert!(start.contains("\r\n"), "a cmd file has CRLF line ends");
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

    #[test]
    fn nfr_main_008_release_asset_names_have_no_tilde() {
        // GitHub changes `~` in an asset name to `.`, and SHA256SUMS then
        // names a file that the release does not have (2026-12-03,
        // v0.9.0-rc.1). The control file keeps the Debian version.
        assert_eq!(deb_file_name("1.0.0"), "oosst_1.0.0_amd64.deb");
        assert_eq!(deb_file_name("1.0.0-rc.2"), "oosst_1.0.0-rc.2_amd64.deb");
        assert!(!deb_file_name("1.0.0-rc.2").contains('~'));
    }

    #[test]
    fn nfr_inst_007_debian_metadata() {
        assert_eq!(deb_version("1.0.0"), "1.0.0");
        assert_eq!(deb_version("1.0.0-rc.2"), "1.0.0~rc.2");
        let control = deb_control("1.0.0", 9000);
        assert!(control.starts_with("Package: oosst\nVersion: 1.0.0\n"));
        assert!(control.contains("Architecture: amd64\n"));
        assert!(control.contains("Installed-Size: 9000\n"));
        assert!(control.ends_with('\n'));
    }

    #[test]
    fn nfr_port_001_deb_needs_glibc_2_35_only() {
        let control = deb_control("1.0.0", 9000);
        let depends: Vec<&str> = control
            .lines()
            .filter(|line| line.starts_with("Depends:"))
            .collect();
        assert_eq!(depends, ["Depends: libc6 (>= 2.35)"]);
    }
}
