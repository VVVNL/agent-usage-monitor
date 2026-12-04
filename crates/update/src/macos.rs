//! Replacing the macOS app in place with a verified disk image.
//!
//! The download and its proof are `install::stage`; this module decides whether this copy of the
//! app can be replaced where it sits, and carries the helper script that does the swap after the
//! app has quit. See docs/research/auto-update.md ("macOS self-update").

use std::io;
use std::path::{Path, PathBuf};

/// The helper script, embedded so the app does not depend on any file outside its own binary.
/// It is run by `/bin/sh` with seven positional arguments (see `SwapJob::args`); the same file is run by
/// the macOS smoke test on a real runner.
pub const SWAP_SCRIPT: &str = include_str!("../macos/swap.sh");

/// Where the script leaves the reason when it could not update (read and removed at next start).
pub const RESULT_FILE: &str = "update-result.txt";

#[cfg(all(test, unix))]
mod script_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::process::{Command, Stdio};

    /// A throwaway world for the script: stand-ins for `hdiutil`, `ditto`, `codesign`, `defaults`
    /// and `open` that log what they were asked to do, plus an "installed" app and a "new" app.
    struct Rig {
        dir: tempfile::TempDir,
    }

    const OLD_VERSION: &str = "0.1.0";
    const NEW_VERSION: &str = "0.2.0";

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn stub(dir: &Path, name: &str, body: &str) {
        let p = dir.join(name);
        write(&p, &format!("#!/bin/sh\n{body}\n"));
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    impl Rig {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let r = Self { dir };
            let stubs = r.p("stubs");
            // attach: "attach ... -mountpoint <mp> <image>": the image "contains" $AUM_STUB_SRC.
            stub(
                &stubs,
                "hdiutil",
                r#"echo "hdiutil $*" >> "$AUM_LOG"
if [ "$1" = attach ]; then
  [ -n "$AUM_STUB_ATTACH_FAIL" ] && exit 1
  while [ $# -gt 0 ]; do [ "$1" = -mountpoint ] && mp="$2"; shift; done
  mkdir -p "$mp/Agent Usage Monitor.app" && cp -R "$AUM_STUB_SRC/." "$mp/Agent Usage Monitor.app/"
fi
exit 0"#,
            );
            stub(
                &stubs,
                "ditto",
                r#"echo "ditto $*" >> "$AUM_LOG"; cp -R "$1/." "$2/" 2>/dev/null || { mkdir -p "$2" && cp -R "$1/." "$2/"; }"#,
            );
            stub(
                &stubs,
                "codesign",
                r#"echo "codesign $*" >> "$AUM_LOG"; [ -n "$AUM_STUB_CODESIGN_FAIL" ] && exit 1; exit 0"#,
            );
            // PlistBuddy -c "Print :<key>" <plist>
            stub(
                &stubs,
                "PlistBuddy",
                r#"key="${2#Print :}"; grep "^$key=" "$3" | cut -d= -f2-"#,
            );
            stub(&stubs, "open", r#"echo "open $*" >> "$AUM_LOG""#);

            r.make_app(
                &r.p("apps/Agent Usage Monitor.app"),
                OLD_VERSION,
                "old",
                "io.example.aum",
            );
            r.make_app(&r.p("src"), NEW_VERSION, "new", "io.example.aum");
            write(&r.p("update/image.dmg"), "pretend disk image");
            r
        }

        fn p(&self, rel: &str) -> PathBuf {
            self.dir.path().join(rel)
        }

        fn make_app(&self, app: &Path, version: &str, marker: &str, id: &str) {
            write(
                &app.join("Contents/Info.plist"),
                &format!("CFBundleShortVersionString={version}\nCFBundleIdentifier={id}\n"),
            );
            write(&app.join("Contents/MacOS/agent-usage-monitor"), marker);
        }

        fn marker(&self) -> String {
            std::fs::read_to_string(
                self.p("apps/Agent Usage Monitor.app/Contents/MacOS/agent-usage-monitor"),
            )
            .unwrap()
        }

        fn log(&self) -> String {
            std::fs::read_to_string(self.p("log")).unwrap_or_default()
        }

        fn result(&self) -> Option<String> {
            std::fs::read_to_string(self.p("result.txt")).ok()
        }

        fn image_sha(&self) -> String {
            crate::verify::sha256_file(&self.p("update/image.dmg"))
                .unwrap()
                .0
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect()
        }

        /// Run the real script with the stand-ins first on `PATH`.
        fn run(&self, sha: &str, version: &str, pid: &str, envs: &[(&str, &str)]) -> bool {
            let script = self.p("swap.sh");
            std::fs::write(&script, SWAP_SCRIPT).unwrap();
            let tools = format!("{}:/usr/bin:/bin", self.p("stubs").display());
            let mut cmd = Command::new("/bin/sh");
            cmd.arg(&script)
                .arg(self.p("apps/Agent Usage Monitor.app"))
                .arg(self.p("update/image.dmg"))
                .arg(sha)
                .arg(version)
                .arg(pid)
                .arg(self.p("update"))
                .arg(self.p("result.txt"))
                .env("AUM_SWAP_TEST", "1")
                .env("AUM_PLISTBUDDY", self.p("stubs/PlistBuddy"))
                .env("AUM_TOOLS_PATH", tools)
                .env("AUM_LOG", self.p("log"))
                .env("AUM_STUB_SRC", self.p("src"))
                .env("AUM_WAIT_TICKS", "3")
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            for (k, v) in envs {
                cmd.env(k, v);
            }
            cmd.status().unwrap().success()
        }

        /// A process id that no longer exists.
        fn dead_pid() -> String {
            let mut c = Command::new("true").spawn().unwrap();
            let pid = c.id();
            c.wait().unwrap();
            pid.to_string()
        }

        fn leftovers(&self) -> Vec<String> {
            std::fs::read_dir(self.p("apps"))
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|n| n != "Agent Usage Monitor.app")
                .collect()
        }
    }

    #[test]
    fn a_verified_image_replaces_the_app_and_starts_it() {
        let r = Rig::new();
        assert!(r.run(&r.image_sha(), NEW_VERSION, &Rig::dead_pid(), &[]));
        assert_eq!(r.marker(), "new");
        assert_eq!(r.result(), None);
        assert!(r.leftovers().is_empty(), "{:?}", r.leftovers());
        let log = r.log();
        assert!(log.contains("hdiutil attach"), "{log}");
        assert!(log.contains("hdiutil detach"), "image is unmounted: {log}");
        assert!(log.contains("codesign --verify"), "{log}");
        assert!(log.contains("open "), "the new app is started: {log}");
        assert!(log.contains("Agent Usage Monitor.app"));
    }

    #[test]
    fn a_changed_image_is_refused_before_it_is_even_mounted() {
        let r = Rig::new();
        assert!(!r.run(&"0".repeat(64), NEW_VERSION, &Rig::dead_pid(), &[]));
        assert_eq!(r.marker(), "old", "the installed app is untouched");
        assert!(r.result().unwrap().contains("checksum"));
        assert!(!r.log().contains("hdiutil attach"));
        assert!(r.log().contains("open "), "the old app is started again");
    }

    #[test]
    fn a_wrong_version_or_another_app_is_refused() {
        let r = Rig::new();
        assert!(!r.run(&r.image_sha(), "9.9.9", &Rig::dead_pid(), &[]));
        assert_eq!(r.marker(), "old");
        assert!(r.result().unwrap().contains("version"));
        assert!(r.leftovers().is_empty(), "{:?}", r.leftovers());
        assert!(
            r.log().contains("hdiutil detach"),
            "unmounted even on failure"
        );

        let r = Rig::new();
        r.make_app(&r.p("src"), NEW_VERSION, "new", "io.example.other");
        assert!(!r.run(&r.image_sha(), NEW_VERSION, &Rig::dead_pid(), &[]));
        assert_eq!(r.marker(), "old");
        assert!(r.result().unwrap().contains("another app"));
    }

    #[test]
    fn a_bad_code_signature_is_refused() {
        let r = Rig::new();
        assert!(!r.run(
            &r.image_sha(),
            NEW_VERSION,
            &Rig::dead_pid(),
            &[("AUM_STUB_CODESIGN_FAIL", "1")]
        ));
        assert_eq!(r.marker(), "old");
        assert!(r.result().unwrap().contains("signature"));
        assert!(r.leftovers().is_empty());
    }

    #[test]
    fn an_image_that_will_not_mount_leaves_the_app_alone() {
        let r = Rig::new();
        assert!(!r.run(
            &r.image_sha(),
            NEW_VERSION,
            &Rig::dead_pid(),
            &[("AUM_STUB_ATTACH_FAIL", "1")]
        ));
        assert_eq!(r.marker(), "old");
        assert!(r.result().unwrap().contains("open the disk image"));
    }

    #[test]
    fn leftovers_of_an_earlier_update_stop_it_instead_of_nesting_the_old_app() {
        let r = Rig::new();
        // A hidden folder an earlier update could not delete. A plain `mv` onto it would move the
        // installed app *into* it and a restore would then put the wrong thing back.
        let stale = r.p("apps/.aum-update-old.app");
        std::fs::create_dir_all(stale.join("keep")).unwrap();
        // With the real `rm` a leftover is simply removed first and the update succeeds.
        assert!(r.run(&r.image_sha(), NEW_VERSION, &Rig::dead_pid(), &[]));
        assert_eq!(r.marker(), "new");
        assert!(!stale.exists());

        // If something leftover is still there at the moment of the swap, refuse.
        let r = Rig::new();
        std::fs::create_dir_all(r.p("apps/.aum-update-old.app")).unwrap();
        stub(&r.p("stubs"), "rm", r#"exit 0"#); // a delete that silently does nothing
        assert!(!r.run(&r.image_sha(), NEW_VERSION, &Rig::dead_pid(), &[]));
        assert_eq!(r.marker(), "old");
        assert!(r.result().unwrap().contains("earlier update"));
        assert!(
            !r.p("apps/.aum-update-old.app/Agent Usage Monitor.app")
                .exists(),
            "the installed app was not moved into the leftover folder"
        );
    }

    #[test]
    fn the_test_hooks_are_ignored_unless_the_test_flag_is_set() {
        let r = Rig::new();
        // Without AUM_SWAP_TEST the script uses the real tool locations and ignores the hooks, so
        // here (no macOS tools) it cannot find `hdiutil` and fails safely.
        let script = r.p("swap.sh");
        std::fs::write(&script, SWAP_SCRIPT).unwrap();
        let status = Command::new("/bin/sh")
            .arg(&script)
            .arg(r.p("apps/Agent Usage Monitor.app"))
            .arg(r.p("update/image.dmg"))
            .arg(r.image_sha())
            .arg(NEW_VERSION)
            .arg(Rig::dead_pid())
            .arg(r.p("update"))
            .arg(r.p("result.txt"))
            .env(
                "AUM_TOOLS_PATH",
                format!("{}:/usr/bin:/bin", r.p("stubs").display()),
            )
            .env("AUM_LOG", r.p("log"))
            .env("AUM_STUB_SRC", r.p("src"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(!status.success());
        assert_eq!(r.marker(), "old");
        assert!(
            !r.log().contains("hdiutil"),
            "the stand-in tool was not used"
        );
    }

    #[test]
    fn it_gives_up_if_the_old_app_does_not_quit() {
        let r = Rig::new();
        let mut child = Command::new("sleep").arg("30").spawn().unwrap();
        let ok = r.run(&r.image_sha(), NEW_VERSION, &child.id().to_string(), &[]);
        let _ = child.kill();
        let _ = child.wait();
        assert!(!ok);
        assert_eq!(r.marker(), "old");
        assert!(r.result().unwrap().contains("did not close"));
        assert!(!r.log().contains("hdiutil attach"));
    }
}

/// The `.app` folder a running executable lives in: `<name>.app/Contents/MacOS/<binary>`.
pub fn bundle_for_exe(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    let named = |p: &Path, n: &str| p.file_name().is_some_and(|f| f == n);
    (named(macos, "MacOS")
        && named(contents, "Contents")
        && app.extension().is_some_and(|e| e == "app"))
    .then(|| app.to_path_buf())
}

/// Is this app somewhere an update can replace it? Not on a mounted disk image (`/Volumes/...`) and
/// not at macOS's temporary "translocated" location, which is where an app opened straight from the
/// Downloads folder runs: replacing it there would update a copy that is thrown away.
pub fn location_allows_update(bundle: &Path) -> bool {
    let translocated = bundle
        .components()
        .any(|c| c.as_os_str() == "AppTranslocation");
    let on_a_volume = bundle.starts_with("/Volumes");
    !translocated && !on_a_volume
}

/// Can files be created next to the app? Replacing it is a rename inside its folder, so this is
/// what decides whether an ordinary user can update it (`/Applications` is writable for admins).
pub fn folder_is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".aum-write-test-{}", std::process::id()));
    let ok = std::fs::File::create(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

/// Can the running app (`exe`) update itself in place?
pub fn can_replace(exe: &Path) -> bool {
    let Some(bundle) = bundle_for_exe(exe) else {
        return false;
    };
    location_allows_update(&bundle) && bundle.parent().is_some_and(folder_is_writable)
}

/// Write the helper script into `dir` (owner-only) and return its path.
pub fn write_swap_script(dir: &Path) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join("swap.sh");
    std::fs::write(&path, SWAP_SCRIPT)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(path)
}

/// Everything the helper script needs to know (its seven positional arguments, after its own path).
pub struct SwapJob<'a> {
    pub script: &'a Path,
    /// The app bundle to replace.
    pub bundle: &'a Path,
    /// The verified disk image.
    pub image: &'a Path,
    /// The image's SHA-256, checked again by the script just before it is used.
    pub sha256: &'a [u8; 32],
    pub version: &'a str,
    /// Process id of the running app; the script waits for it to exit.
    pub pid: u32,
    pub work: &'a Path,
    /// Where the script leaves the reason when it fails.
    pub result: &'a Path,
}

impl SwapJob<'_> {
    /// Arguments for `/bin/sh`: the script, then its seven positional arguments.
    pub fn args(&self) -> Vec<String> {
        let hex: String = self.sha256.iter().map(|b| format!("{b:02x}")).collect();
        let text = |p: &Path| p.to_string_lossy().into_owned();
        vec![
            text(self.script),
            text(self.bundle),
            text(self.image),
            hex,
            self.version.to_owned(),
            self.pid.to_string(),
            text(self.work),
            text(self.result),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundle_is_found_from_the_running_executable() {
        assert_eq!(
            bundle_for_exe(Path::new(
                "/Applications/Agent Usage Monitor.app/Contents/MacOS/agent-usage-monitor"
            )),
            Some(PathBuf::from("/Applications/Agent Usage Monitor.app"))
        );
        // A bare binary (cargo run, the zip's `aum`, a copy somewhere) is not an app bundle.
        for not_an_app in [
            "/usr/local/bin/agent-usage-monitor",
            "/Users/me/target/release/agent-usage-monitor",
            "/Applications/X.app/Contents/Resources/agent-usage-monitor",
            "/Applications/X/Contents/MacOS/agent-usage-monitor",
            "agent-usage-monitor",
        ] {
            assert_eq!(bundle_for_exe(Path::new(not_an_app)), None, "{not_an_app}");
        }
    }

    #[test]
    fn disk_images_and_translocated_apps_are_not_updated_in_place() {
        for ok in [
            "/Applications/Agent Usage Monitor.app",
            "/Users/me/Applications/Agent Usage Monitor.app",
            "/Users/me/Desktop/Agent Usage Monitor.app",
        ] {
            assert!(location_allows_update(Path::new(ok)), "{ok}");
        }
        for bad in [
            "/Volumes/Agent Usage Monitor/Agent Usage Monitor.app",
            "/private/var/folders/ab/xyz/AppTranslocation/1234-ABCD/d/Agent Usage Monitor.app",
        ] {
            assert!(!location_allows_update(Path::new(bad)), "{bad}");
        }
    }

    #[test]
    fn only_a_writable_folder_counts() {
        let dir = tempfile::tempdir().unwrap();
        assert!(folder_is_writable(dir.path()));
        assert!(!folder_is_writable(&dir.path().join("does-not-exist")));
        assert_eq!(
            std::fs::read_dir(dir.path()).unwrap().count(),
            0,
            "the probe file is removed"
        );
    }

    #[test]
    fn the_script_arguments_come_in_the_documented_order() {
        let args = SwapJob {
            script: Path::new("/w/swap.sh"),
            bundle: Path::new("/Applications/A.app"),
            image: Path::new("/w/x.dmg"),
            sha256: &[0xab; 32],
            version: "0.12.0",
            pid: 4242,
            work: Path::new("/w"),
            result: Path::new("/s/update-result.txt"),
        }
        .args();
        assert_eq!(
            args,
            vec![
                "/w/swap.sh",
                "/Applications/A.app",
                "/w/x.dmg",
                &"ab".repeat(32),
                "0.12.0",
                "4242",
                "/w",
                "/s/update-result.txt"
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_written_script_is_owner_only_and_matches_the_embedded_text() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = write_swap_script(&dir.path().join("updates")).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), SWAP_SCRIPT);
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o077,
            0
        );
        assert!(SWAP_SCRIPT.starts_with("#!/bin/sh"));
    }
}
