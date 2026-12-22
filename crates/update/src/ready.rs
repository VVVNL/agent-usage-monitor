//! A verified download kept on disk until it is installed, possibly after a restart.
//!
//! Under the app's `updates/` folder, `incoming` is where a download is being made and `ready` holds
//! one that passed every check: the installer (or disk image), the signed checksum list and its
//! signature. Nothing remembered in memory or in a state file is trusted later: `load` proves the
//! files again from the signature up, and takes the version from the signed list.

use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

use crate::install::{InstallError, MAX_SETUP_BYTES, Staged, Target, signed_list};
use crate::sums::Sums;
use crate::verify::{self, VerifyError};
use crate::version::Version;

/// The waits between tries to rename a file or folder that something else holds: five seconds in all.
const RETRY_DELAYS: [Duration; 5] = [
    Duration::from_millis(250),
    Duration::from_millis(500),
    Duration::from_millis(750),
    Duration::from_millis(1500),
    Duration::from_millis(2000),
];

/// Folder under `updates/` that a download is made in.
pub const INCOMING: &str = "incoming";
/// Folder under `updates/` that holds a complete, verified download.
pub const READY: &str = "ready";

/// Where `promote` sets the older download aside until the new one is in place.
const OLD: &str = "old";

/// A download that was proven again from disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ready {
    /// From the file name in the signed list, never from a state file.
    pub version: Version,
    pub staged: Staged,
}

/// Make the finished download in `incoming` the ready one, replacing an older one.
///
/// The older one is set aside first and put back if the new one cannot be moved into place (on
/// Windows a virus scanner may hold a file in it; see `retry_after`). If the program is stopped
/// between the two moves, `recover` finishes the job at the next start.
pub fn promote(updates: &Path) -> std::io::Result<()> {
    promote_with(updates, |from, to| std::fs::rename(from, to))
}

fn promote_with(
    updates: &Path,
    rename: impl Fn(&Path, &Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let (incoming, ready) = (updates.join(INCOMING), updates.join(READY));
    // Before touching the older download, make sure there is something to replace it with.
    if !std::fs::symlink_metadata(&incoming)?.is_dir() {
        return Err(ErrorKind::NotADirectory.into());
    }
    let old = updates.join(OLD);
    if exists(&ready)? {
        if exists(&old)? {
            remove(&old)?;
        }
        rename(&ready, &old)?;
    }
    if let Err(e) = rename(&incoming, &ready) {
        let _ = rename(&old, &ready); // the first error is the one worth reporting
        return Err(e);
    }
    let _ = remove(&old); // `clean` removes it if this fails
    Ok(())
}

/// How long to wait before trying again to move a finished download, after `failures` tries that
/// failed, the last one with `error`. `None` means give up.
///
/// On Windows nothing in a folder can be held open while it is renamed, and a virus scanner opens an
/// installer the moment it has been written.
pub fn retry_after(failures: usize, error: &std::io::Error) -> Option<Duration> {
    may_pass(error)
        .then(|| RETRY_DELAYS.get(failures).copied())
        .flatten()
}

/// Whether a failed move may still succeed later, so the download is worth keeping. Not if there is
/// nothing to move.
pub fn may_pass(error: &std::io::Error) -> bool {
    !matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

/// Put a verified download that could not be moved into place before the app closed in place now,
/// if it is newer than the ready one. Returns whether it did. To be called at start, before `load`
/// and `clean`. An unfinished or changed download is left for `clean` to remove.
pub fn recover(
    updates: &Path,
    target: Target,
    current: &Version,
    key: Option<[u8; 32]>,
) -> std::io::Result<bool> {
    let load = |folder| {
        load_from(&updates.join(folder), target, current, key)
            .ok()
            .flatten()
            .map(|found| found.version)
    };
    let Some(kept) = load(INCOMING) else {
        return Ok(false);
    };
    if load(READY).is_some_and(|ready| ready >= kept) {
        return Ok(false);
    }
    promote(updates).map(|()| true)
}

/// Is there anything at `path`, including a link that leads nowhere?
fn exists(path: &Path) -> std::io::Result<bool> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Remove a file, a folder with its contents, or a link (never what the link points to).
fn remove(path: &Path) -> std::io::Result<()> {
    if std::fs::symlink_metadata(path)?.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        // On Windows a link to a folder is removed as a folder.
        std::fs::remove_file(path).or_else(|_| std::fs::remove_dir(path))
    }
}

/// The downloaded update, if there is one newer than `current`, proven again from disk: the list's
/// signature first, then the installer's SHA-256 against that list.
///
/// `Ok(None)` means there is nothing to install. An error means the files must not be used and
/// should be deleted.
pub fn load(
    updates: &Path,
    target: Target,
    current: &Version,
    key: Option<[u8; 32]>,
) -> Result<Option<Ready>, InstallError> {
    load_from(&updates.join(READY), target, current, key)
}

fn load_from(
    dir: &Path,
    target: Target,
    current: &Version,
    key: Option<[u8; 32]>,
) -> Result<Option<Ready>, InstallError> {
    let io = |e: std::io::Error| InstallError::Io(e.to_string());
    let sums_path = dir.join(target.sums_name());
    match std::fs::symlink_metadata(&sums_path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        other => other.map_err(io)?,
    };
    let sig_path = dir.join(format!("{}.sig", target.sums_name()));
    let sums = signed_list(&sums_path, &sig_path, key)?;

    let (name, version) = listed_installer(&sums, target)?;
    if version <= *current {
        return Ok(None);
    }
    let expected = sums
        .hash_for(&name)
        .ok_or_else(|| InstallError::NoEntry(name.clone()))?;

    let setup_path = dir.join(name);
    // The limit `stage` applies, so an absurdly large file cannot hold up the start.
    if std::fs::metadata(&setup_path).map_err(io)?.len() > MAX_SETUP_BYTES {
        return Err(InstallError::TooLarge);
    }
    let (sha256, size) = verify::sha256_file(&setup_path).map_err(io)?;
    if sha256 != expected {
        return Err(VerifyError::HashMismatch.into());
    }
    Ok(Some(Ready {
        version,
        staged: Staged {
            setup_path,
            sha256,
            size,
        },
    }))
}

/// The one file in the list that `target` installs, and the version its name carries.
fn listed_installer(sums: &Sums, target: Target) -> Result<(String, Version), InstallError> {
    let mut found = sums.names().filter_map(|name| {
        let version = name
            .strip_prefix(Target::SETUP_PREFIX)?
            .strip_suffix(target.setup_suffix())?;
        let version = Version::parse(version).ok()?;
        // Only the exact name a release uses, not another spelling such as `v1.2.3`.
        (target.setup_name(&version) == name).then(|| (name.to_owned(), version))
    });
    let pattern = || format!("{}*{}", Target::SETUP_PREFIX, target.setup_suffix());
    let first = found
        .next()
        .ok_or_else(|| InstallError::NoEntry(pattern()))?;
    if found.next().is_some() {
        return Err(InstallError::Ambiguous(pattern()));
    }
    Ok(first)
}

/// Remove everything in `updates` except, if `keep_ready`, the ready download. Best effort: what
/// cannot be removed now is tried again next time. Links are removed, never followed; if `updates`
/// itself is a link, nothing is touched.
pub fn clean(updates: &Path, keep_ready: bool) {
    // `read_dir` would follow a link and everything in the folder it leads to would be deleted.
    if !std::fs::symlink_metadata(updates).is_ok_and(|m| m.is_dir()) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(updates) else {
        return;
    };
    for entry in entries.flatten() {
        if keep_ready && entry.file_name() == READY {
            continue;
        }
        let _ = remove(&entry.path());
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::verify::testkeys::{public, sign_b64};

    const WIN: Target = Target::WindowsSetup;
    const BODY: &[u8] = b"MZ pretend installer bytes";

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    fn line(name: &str, body: &[u8]) -> String {
        let hash: String = verify::sha256_bytes(body)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        format!("{hash}  {name}\r\n")
    }

    /// A folder as `stage` leaves it, with a list signed by test key 1.
    fn put_list(dir: &Path, list_name: &str, list: &str) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(list_name), list).unwrap();
        std::fs::write(
            dir.join(format!("{list_name}.sig")),
            sign_b64(1, list.as_bytes()),
        )
        .unwrap();
    }

    /// A Windows download of `version` in `updates/<folder>`; returns the installer's path.
    fn put(updates: &Path, folder: &str, version: &str) -> PathBuf {
        let dir = updates.join(folder);
        let name = format!("agent-usage-monitor-{version}-setup.exe");
        let list = line(&name, BODY)
            + &line(
                &format!("agent-usage-monitor-{version}-windows-x64-portable.zip"),
                b"zip",
            );
        put_list(&dir, "SHA256SUMS.txt", &list);
        std::fs::write(dir.join(&name), BODY).unwrap();
        dir.join(name)
    }

    fn load_win(updates: &Path) -> Result<Option<Ready>, InstallError> {
        load(updates, WIN, &v("0.11.18"), Some(public(1)))
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_staged_update_loads_again() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = put(tmp.path(), READY, "0.12.0");
        let ready = load_win(tmp.path()).unwrap().expect("a ready update");
        assert_eq!(ready.version, v("0.12.0"));
        assert_eq!(
            ready.staged,
            Staged {
                setup_path: setup,
                sha256: verify::sha256_bytes(BODY),
                size: BODY.len() as u64,
            }
        );
        assert_eq!(crate::install::recheck(&ready.staged), Ok(()));
    }

    #[test]
    fn the_macos_disk_image_loads_from_its_own_list() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join(READY);
        let name = "agent-usage-monitor-0.12.0-beta.2-macos-universal.dmg";
        put_list(&dir, "SHA256SUMS-macos.txt", &line(name, b"image"));
        std::fs::write(dir.join(name), b"image").unwrap();
        let key = Some(public(1));
        let ready = load(tmp.path(), Target::MacDmg, &v("0.11.18"), key)
            .unwrap()
            .expect("a ready update");
        assert_eq!(ready.version, v("0.12.0-beta.2"));
        assert_eq!(ready.staged.setup_path, dir.join(name));
    }

    #[test]
    fn a_changed_installer_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = put(tmp.path(), READY, "0.12.0");
        std::fs::write(setup, b"MZ something else entirely").unwrap();
        assert_eq!(
            load_win(tmp.path()),
            Err(InstallError::Verify(VerifyError::HashMismatch))
        );
    }

    #[test]
    fn a_missing_installer_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::remove_file(put(tmp.path(), READY, "0.12.0")).unwrap();
        assert!(matches!(load_win(tmp.path()), Err(InstallError::Io(_))));
    }

    #[test]
    fn an_oversized_installer_is_refused_without_reading_it() {
        let tmp = tempfile::tempdir().unwrap();
        let setup = put(tmp.path(), READY, "0.12.0");
        let file = std::fs::File::create(setup).unwrap();
        file.set_len(MAX_SETUP_BYTES + 1).unwrap();
        assert_eq!(load_win(tmp.path()), Err(InstallError::TooLarge));
    }

    #[test]
    fn a_changed_list_is_refused() {
        // The installer and the list are swapped together, so only the signature gives it away.
        let tmp = tempfile::tempdir().unwrap();
        let setup = put(tmp.path(), READY, "0.12.0");
        let evil = b"MZ evil";
        std::fs::write(&setup, evil).unwrap();
        let list = line("agent-usage-monitor-0.12.0-setup.exe", evil);
        let list_path = tmp.path().join(READY).join("SHA256SUMS.txt");
        std::fs::write(&list_path, &list).unwrap();
        assert_eq!(
            load_win(tmp.path()),
            Err(InstallError::Verify(VerifyError::BadSignature))
        );
        // Signed, but by somebody else's key.
        let sig_path = tmp.path().join(READY).join("SHA256SUMS.txt.sig");
        std::fs::write(&sig_path, sign_b64(2, list.as_bytes())).unwrap();
        assert_eq!(
            load_win(tmp.path()),
            Err(InstallError::Verify(VerifyError::BadSignature))
        );
        // No signature at all.
        std::fs::remove_file(sig_path).unwrap();
        assert!(matches!(load_win(tmp.path()), Err(InstallError::Io(_))));
    }

    #[test]
    fn no_key_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        put(tmp.path(), READY, "0.12.0");
        assert_eq!(
            load(tmp.path(), WIN, &v("0.11.18"), None),
            Err(InstallError::Verify(VerifyError::NoKey))
        );
    }

    #[test]
    fn an_older_or_equal_version_is_ignored() {
        for version in ["0.11.17", "0.11.18", "0.11.18-beta.1"] {
            let tmp = tempfile::tempdir().unwrap();
            put(tmp.path(), READY, version);
            assert_eq!(load_win(tmp.path()), Ok(None), "{version}");
        }
    }

    #[test]
    fn a_signed_list_must_name_exactly_one_installer_for_this_system() {
        let one = line("agent-usage-monitor-0.12.0-setup.exe", BODY);
        let two = line("agent-usage-monitor-0.13.0-setup.exe", BODY);
        let none = line("agent-usage-monitor-0.12.0-macos-universal.dmg", BODY)
            + &line("agent-usage-monitor-latest-setup.exe", BODY)
            + &line("agent-usage-monitor-v0.12.0-setup.exe", BODY)
            + &line("other-0.12.0-setup.exe", BODY);
        let load_list = |list: &str| {
            let tmp = tempfile::tempdir().unwrap();
            put(tmp.path(), READY, "0.12.0");
            put_list(&tmp.path().join(READY), "SHA256SUMS.txt", list);
            load_win(tmp.path())
        };
        assert!(matches!(
            load_list(&(one + &two)),
            Err(InstallError::Ambiguous(_))
        ));
        assert!(matches!(load_list(&none), Err(InstallError::NoEntry(_))));
        assert!(matches!(load_list(""), Err(InstallError::NoEntry(_))));
    }

    #[test]
    fn nothing_downloaded_is_none() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(load_win(&tmp.path().join("updates")), Ok(None));
        assert_eq!(load_win(tmp.path()), Ok(None), "no ready folder");
        std::fs::create_dir(tmp.path().join(READY)).unwrap();
        assert_eq!(load_win(tmp.path()), Ok(None), "no list");
        // A download that was never promoted does not count.
        put(tmp.path(), INCOMING, "0.12.0");
        assert_eq!(load_win(tmp.path()), Ok(None), "only incoming");
    }

    #[test]
    fn clean_keeps_only_the_ready_folder() {
        let tmp = tempfile::tempdir().unwrap();
        put(tmp.path(), READY, "0.12.0");
        put(tmp.path(), INCOMING, "0.13.0");
        std::fs::write(tmp.path().join("swap.sh"), b"x").unwrap();
        clean(tmp.path(), true);
        assert_eq!(names(tmp.path()), [READY]);
        assert!(load_win(tmp.path()).unwrap().is_some(), "still usable");

        std::fs::write(tmp.path().join("swap.sh"), b"x").unwrap();
        clean(tmp.path(), false);
        assert!(names(tmp.path()).is_empty());
        clean(&tmp.path().join("missing"), false); // nothing to do, no panic
    }

    #[cfg(unix)]
    #[test]
    fn clean_removes_a_link_but_not_what_it_points_to() {
        let tmp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("precious"), b"x").unwrap();
        std::os::unix::fs::symlink(outside.path(), tmp.path().join("link")).unwrap();
        clean(tmp.path(), true);
        assert!(names(tmp.path()).is_empty());
        assert!(outside.path().join("precious").exists());
    }

    #[test]
    fn promote_replaces_the_older_download() {
        let tmp = tempfile::tempdir().unwrap();
        put(tmp.path(), INCOMING, "0.12.0");
        promote(tmp.path()).unwrap();
        assert_eq!(names(tmp.path()), [READY], "works without an older one");

        put(tmp.path(), INCOMING, "0.13.0");
        promote(tmp.path()).unwrap();
        assert_eq!(names(tmp.path()), [READY]);
        assert_eq!(
            names(&tmp.path().join(READY)),
            [
                "SHA256SUMS.txt",
                "SHA256SUMS.txt.sig",
                "agent-usage-monitor-0.13.0-setup.exe"
            ],
            "nothing of the older download is mixed in"
        );
        assert_eq!(load_win(tmp.path()).unwrap().unwrap().version, v("0.13.0"));
    }

    #[cfg(unix)]
    #[test]
    fn clean_does_not_delete_through_a_linked_updates_folder() {
        for keep_ready in [true, false] {
            let tmp = tempfile::tempdir().unwrap();
            let outside = tempfile::tempdir().unwrap();
            std::fs::write(outside.path().join("precious"), b"x").unwrap();
            let updates = tmp.path().join("updates");
            std::os::unix::fs::symlink(outside.path(), &updates).unwrap();
            clean(&updates, keep_ready);
            assert!(outside.path().join("precious").exists());
        }
    }

    #[test]
    fn a_failed_promote_puts_the_older_download_back() {
        let tmp = tempfile::tempdir().unwrap();
        put(tmp.path(), READY, "0.12.0");
        put(tmp.path(), INCOMING, "0.13.0");
        // As when a virus scanner holds the new installer open on Windows.
        let err = promote_with(tmp.path(), |from, to| {
            if from.ends_with(INCOMING) {
                return Err(ErrorKind::PermissionDenied.into());
            }
            std::fs::rename(from, to)
        })
        .unwrap_err();
        assert_eq!(err.kind(), ErrorKind::PermissionDenied);
        let kept = load_win(tmp.path()).unwrap().expect("the older download");
        assert_eq!(kept.version, v("0.12.0"));

        // And the next attempt goes through.
        promote(tmp.path()).unwrap();
        assert_eq!(names(tmp.path()), [READY]);
        assert_eq!(load_win(tmp.path()).unwrap().unwrap().version, v("0.13.0"));
    }

    #[test]
    fn promote_clears_what_an_interrupted_one_left() {
        let tmp = tempfile::tempdir().unwrap();
        put(tmp.path(), OLD, "0.11.19");
        put(tmp.path(), READY, "0.12.0");
        put(tmp.path(), INCOMING, "0.13.0");
        promote(tmp.path()).unwrap();
        assert_eq!(names(tmp.path()), [READY]);
        assert_eq!(load_win(tmp.path()).unwrap().unwrap().version, v("0.13.0"));
    }

    #[test]
    fn promote_without_a_new_download_keeps_the_old_one() {
        let tmp = tempfile::tempdir().unwrap();
        put(tmp.path(), READY, "0.12.0");
        assert!(promote(tmp.path()).is_err());
        assert!(load_win(tmp.path()).unwrap().is_some());
    }

    /// Move the download into place as the app does, waiting (here only counting) between the tries.
    fn promote_patiently(
        updates: &Path,
        rename: impl Fn(&Path, &Path) -> std::io::Result<()>,
    ) -> (std::io::Result<()>, Duration) {
        let (mut failures, mut waited) = (0, Duration::ZERO);
        loop {
            let result = promote_with(updates, &rename);
            let Some(delay) = result.as_ref().err().and_then(|e| retry_after(failures, e)) else {
                return (result, waited);
            };
            failures += 1;
            waited += delay;
        }
    }

    #[test]
    fn a_download_locked_for_a_moment_is_moved_after_all() {
        let tmp = tempfile::tempdir().unwrap();
        put(tmp.path(), READY, "0.12.0");
        put(tmp.path(), INCOMING, "0.13.0");
        let locked = std::cell::Cell::new(4);
        let (result, _) = promote_patiently(tmp.path(), |from, to| {
            if from.ends_with(INCOMING) && locked.get() > 0 {
                locked.set(locked.get() - 1);
                // The older download must be back in place between the tries.
                assert!(tmp.path().join(OLD).exists());
                return Err(ErrorKind::PermissionDenied.into());
            }
            std::fs::rename(from, to)
        });
        result.unwrap();
        assert_eq!(locked.get(), 0);
        assert_eq!(names(tmp.path()), [READY]);
        assert_eq!(load_win(tmp.path()).unwrap().unwrap().version, v("0.13.0"));
    }

    #[test]
    fn a_download_that_stays_locked_is_given_up_after_a_few_seconds_but_not_lost() {
        let tmp = tempfile::tempdir().unwrap();
        put(tmp.path(), READY, "0.12.0");
        put(tmp.path(), INCOMING, "0.13.0");
        let (result, waited) = promote_patiently(tmp.path(), |from, to| {
            if from.ends_with(INCOMING) {
                return Err(ErrorKind::PermissionDenied.into());
            }
            std::fs::rename(from, to)
        });
        assert!(result.is_err());
        assert_eq!(waited, Duration::from_secs(5));
        assert_eq!(names(tmp.path()), [INCOMING, READY]);
        assert_eq!(load_win(tmp.path()).unwrap().unwrap().version, v("0.12.0"));
        // The next start puts it in place.
        assert!(recover(tmp.path(), WIN, &v("0.11.18"), Some(public(1))).unwrap());
        assert_eq!(names(tmp.path()), [READY]);
        assert_eq!(load_win(tmp.path()).unwrap().unwrap().version, v("0.13.0"));
    }

    #[test]
    fn an_older_download_that_could_not_be_put_back_survives_the_next_try() {
        let tmp = tempfile::tempdir().unwrap();
        put(tmp.path(), READY, "0.12.0");
        put(tmp.path(), INCOMING, "0.13.0");
        let tries = std::cell::Cell::new(0);
        let (result, _) = promote_patiently(tmp.path(), |from, to| {
            if from.ends_with(INCOMING) {
                tries.set(tries.get() + 1);
                return Err(ErrorKind::PermissionDenied.into());
            }
            if from.ends_with(OLD) && tries.get() == 1 {
                return Err(ErrorKind::PermissionDenied.into());
            }
            std::fs::rename(from, to)
        });
        assert!(result.is_err());
        assert_eq!(load_win(tmp.path()).unwrap().unwrap().version, v("0.12.0"));
    }

    #[test]
    fn a_download_that_is_gone_is_not_waited_for() {
        let tmp = tempfile::tempdir().unwrap();
        let (result, waited) = promote_patiently(tmp.path(), |from, to| std::fs::rename(from, to));
        assert_eq!(result.unwrap_err().kind(), ErrorKind::NotFound);
        assert_eq!(waited, Duration::ZERO);
    }

    #[test]
    fn only_a_complete_proven_and_newer_download_is_recovered() {
        let recover_win =
            |updates: &Path| recover(updates, WIN, &v("0.11.18"), Some(public(1))).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        assert!(!recover_win(tmp.path()), "nothing there");

        std::fs::remove_file(put(tmp.path(), INCOMING, "0.12.0")).unwrap();
        assert!(!recover_win(tmp.path()), "unfinished");
        std::fs::write(put(tmp.path(), INCOMING, "0.12.0"), b"MZ evil").unwrap();
        assert!(!recover_win(tmp.path()), "changed");
        put(tmp.path(), INCOMING, "0.11.18");
        clean(tmp.path(), false);
        put(tmp.path(), INCOMING, "0.11.18");
        assert!(!recover_win(tmp.path()), "not newer than the app");

        clean(tmp.path(), false);
        put(tmp.path(), READY, "0.13.0");
        put(tmp.path(), INCOMING, "0.12.0");
        assert!(!recover_win(tmp.path()), "older than the ready one");
        assert_eq!(load_win(tmp.path()).unwrap().unwrap().version, v("0.13.0"));

        // A ready one that is refused does not stand in the way.
        std::fs::write(put(tmp.path(), READY, "0.13.0"), b"MZ evil").unwrap();
        assert!(recover_win(tmp.path()));
        assert_eq!(load_win(tmp.path()).unwrap().unwrap().version, v("0.12.0"));
    }
}
