//! Tests of `tools/ci/install-browsers.sh`, which installs the Playwright
//! browsers in the CI job `e2e` (NFR-MAIN-012). The tests replace each
//! command that changes the system with a stub that writes to a log.

#![cfg(all(test, target_os = "linux"))]

use std::path::{Path, PathBuf};
use std::process::Command;

/// The folder of one run of the script, with the stubs.
struct Run {
    root: PathBuf,
}

/// The stubs. `npx` fails as many times as the file `fail` has lines, and
/// `apt-get` fails when the file `no-apt` exists.
const STUBS: [(&str, &str); 8] = [
    ("sudo", r#"exec "$@""#),
    (
        "npx",
        r#"echo "npx $*" >> "$ROOT/log"
[ -s "$ROOT/fail" ] || exit 0
sed -i 1d "$ROOT/fail"
exit 1"#,
    ),
    (
        "apt-get",
        r#"echo "apt-get $*" >> "$ROOT/log"; [ ! -e "$ROOT/no-apt" ]"#,
    ),
    ("dpkg", "exit 0"),
    ("dpkg-query", "echo 'libwoff1 2.0'"),
    // The packages of the tests have the name `<package>_<version>.deb`.
    ("dpkg-deb", r#"basename "${@: -1}" .deb | tr _ ' '"#),
    ("pkill", "exit 1"),
    ("pgrep", "exit 1"),
];

impl Run {
    fn new(name: &str) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let root =
            std::env::temp_dir().join(format!("oosst-browsers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for folder in ["bin", "cache", "archives"] {
            std::fs::create_dir_all(root.join(folder)).expect("folder");
        }
        for (command, body) in STUBS {
            let file = root.join("bin").join(command);
            std::fs::write(&file, format!("#!/bin/bash\n{body}\n")).expect("stub");
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).expect("mode");
        }
        std::fs::write(root.join("mirrors"), "first\nsecond\nthird\n").expect("mirrors");
        Self { root }
    }

    fn file(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }

    /// Runs the script. Gives the result and the commands.
    fn install(&self, browsers: &[&str], cache_hit: &str) -> (bool, Vec<String>) {
        let script = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../tools/ci/install-browsers.sh"
        );
        let path = std::env::var("PATH").expect("PATH");
        let output = Command::new("bash")
            .arg(script)
            .args(browsers)
            .env("PATH", format!("{}:{path}", self.file("bin").display()))
            .env("ROOT", &self.root)
            .env("OOSST_APT_ARCHIVES", self.file("archives"))
            .env("OOSST_APT_MIRRORS", self.file("mirrors"))
            .env("OOSST_APT_CACHE", self.file("cache"))
            .env("OOSST_APT_CACHE_HIT", cache_hit)
            .output()
            .expect("bash runs");
        let log = std::fs::read_to_string(self.file("log")).unwrap_or_default();
        (
            output.status.success(),
            log.lines().map(str::to_owned).collect(),
        )
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn packages(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .expect("folder")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .into_string()
                .expect("name")
        })
        .collect();
    names.sort();
    names
}

#[test]
fn nfr_main_012_chromium_and_firefox_need_no_package() {
    let run = Run::new("chromium");
    let (ok, commands) = run.install(&["chromium", "firefox"], "");
    assert!(ok);
    assert_eq!(commands, ["npx playwright install chromium firefox"]);
}

#[test]
fn nfr_main_012_an_equal_runner_image_downloads_no_package() {
    let run = Run::new("hit");
    let package = run.file("cache/libwoff1_2.0.deb");
    std::fs::write(&package, "").expect("package");
    let (ok, commands) = run.install(&["firefox", "webkit"], "true");
    assert!(ok);
    assert_eq!(
        commands,
        [
            format!(
                "apt-get install -y --no-install-recommends {}",
                package.display()
            ),
            "npx playwright install firefox webkit".to_owned(),
        ]
    );
    assert_eq!(
        packages(&run.file("archives")),
        ["libwoff1_2.0.deb"],
        "apt downloads the package again"
    );

    // The packages do not agree with the image: Playwright installs them.
    std::fs::write(run.file("no-apt"), "").expect("file");
    let (ok, commands) = run.install(&["webkit"], "true");
    assert!(ok);
    assert_eq!(
        commands[3..],
        [
            "npx playwright install-deps webkit",
            "npx playwright install webkit"
        ]
    );
}

#[test]
fn nfr_main_012_a_new_runner_image_uses_the_packages_of_the_older_one() {
    let run = Run::new("older");
    for package in ["libwoff1_2.0.deb", "libhyphen0_1.0.deb"] {
        std::fs::write(run.file("cache").join(package), "").expect("package");
    }
    let (ok, commands) = run.install(&["webkit"], "false");
    assert!(ok);
    assert_eq!(
        commands,
        [
            "npx playwright install-deps webkit",
            "npx playwright install webkit"
        ]
    );
    assert_eq!(
        packages(&run.file("archives")),
        ["libhyphen0_1.0.deb", "libwoff1_2.0.deb"],
        "apt does not find the packages"
    );
    assert_eq!(
        packages(&run.file("cache")),
        ["libwoff1_2.0.deb"],
        "the cache keeps a package that is not installed"
    );
}

#[test]
fn nfr_main_012_a_failed_try_uses_the_next_mirror() {
    let run = Run::new("mirror");
    std::fs::write(run.file("fail"), "1\n").expect("file");
    let (ok, commands) = run.install(&["webkit"], "");
    assert!(ok);
    assert_eq!(commands.len(), 3, "{commands:?}");
    let mirrors = || std::fs::read_to_string(run.file("mirrors")).expect("mirrors");
    assert_eq!(mirrors(), "second\nthird\n");

    // The last mirror stays, and the third failed try stops the job.
    std::fs::write(run.file("fail"), "1\n2\n3\n").expect("file");
    let (ok, commands) = run.install(&["webkit"], "");
    assert!(!ok);
    assert_eq!(commands.len(), 6, "{commands:?}");
    assert_eq!(mirrors(), "third\n");
}

#[test]
fn nfr_main_012_only_main_saves_the_packages() {
    let ci = std::fs::read_to_string(crate::workspace_root().join(".github/workflows/ci.yml"))
        .expect("ci.yml");
    assert!(!ci.contains("--with-deps"));
    assert!(
        !ci.contains("uses: actions/cache@"),
        "each run saves a cache"
    );
    let (before, _) = ci
        .split_once("        uses: actions/cache/save@")
        .expect("a step saves the packages");
    let condition = before.lines().last().expect("condition");
    assert!(
        condition.contains("if: ") && condition.contains("github.ref == 'refs/heads/main'"),
        "{condition}"
    );
    assert_eq!(ci.matches("actions/cache/save@").count(), 1);
}
