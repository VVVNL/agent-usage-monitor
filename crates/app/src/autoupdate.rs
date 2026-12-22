//! When to download, ask about and install updates by itself. Pure decisions over the settings, what
//! updating remembers and what has been downloaded, for the app shell to act on.

use aum_store::UpdateSettings;
use aum_update::{Action, UpdateState, Version, release_page, releases_page};

/// What to do about updates as the app starts, before the widget appears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartPlan {
    /// Install the downloaded update now.
    pub install: bool,
    /// Delete the downloaded update.
    pub discard: bool,
    /// Tell the user, once, that the last install did not take effect.
    pub tell_failed: bool,
}

/// Plan the start of the version `current`, where `ready` is the downloaded and verified version.
///
/// A version already tried is not installed by itself again, so an install that does not take effect
/// cannot leave the app restarting over and over.
pub fn at_start(
    s: &UpdateSettings,
    can_install: bool,
    ready: Option<&Version>,
    state: &UpdateState,
    current: &Version,
) -> StartPlan {
    let attempted = parsed(&state.attempted);
    let unwanted_beta = !s.include_beta && ready.is_some_and(|ready| is_beta(ready, state));
    let withdrawn = ready.is_some_and(|ready| withdrawn(ready, state, current, s.include_beta));
    StartPlan {
        install: s.auto
            && can_install
            && !unwanted_beta
            && !withdrawn
            && ready.is_some_and(|ready| ready > current && attempted.as_ref() != Some(ready)),
        // A beta no longer wanted would also stop an older stable release being downloaded.
        discard: !s.auto
            || unwanted_beta
            || withdrawn
            || ready.is_some_and(|ready| ready <= current),
        tell_failed: can_install
            && attempted.is_some_and(|tried| {
                tried > *current && parsed(&state.failure_told) != Some(tried)
            }),
    }
}

/// Whether `version`, downloaded earlier, was withdrawn: the last check succeeded and nothing on
/// offer is as new. A check that failed says nothing about it.
///
/// It is not enough that a tag is missing from the list: the list is short, so an older release drops
/// off it without being withdrawn.
pub fn withdrawn(
    version: &Version,
    state: &UpdateState,
    current: &Version,
    include_beta: bool,
) -> bool {
    state.last_check.is_some()
        && state.last_error.is_none()
        && state
            .available(current, include_beta)
            .is_none_or(|offered| offered.version < *version)
}

/// Note at start that the last attempt succeeded, if it did: once the attempted version (or a later
/// one) has run, going back to an older one on purpose is not a failed update. `attempted` stays, so
/// that version is not installed by itself again. Returns whether `state` changed and must be saved.
pub fn settle_attempt(state: &mut UpdateState, current: &Version) -> bool {
    let Some(tried) = parsed(&state.attempted) else {
        return false;
    };
    if tried > *current || parsed(&state.failure_told) == Some(tried) {
        return false;
    }
    state.failure_told.clone_from(&state.attempted);
    true
}

/// A remembered version; text that is not one counts as none.
fn parsed(text: &Option<String>) -> Option<Version> {
    Version::parse(text.as_deref()?).ok()
}

/// A beta by the same test as [`UpdateState::available`]: flagged as a pre-release on GitHub, or
/// named as one. A release no longer remembered can only be judged by its name.
fn is_beta(version: &Version, state: &UpdateState) -> bool {
    version.is_prerelease()
        || state
            .releases
            .iter()
            .any(|r| r.prerelease && Version::parse(&r.tag).is_ok_and(|v| v == *version))
}

/// Whether to download `available`, which must come from [`UpdateState::available`] and so is already
/// newer than the running version. `failed` is the version [`DownloadTries`] holds back.
pub fn should_download(
    s: &UpdateSettings,
    can_install: bool,
    busy: bool,
    available: Option<&Version>,
    ready: Option<&Version>,
    failed: Option<&Version>,
) -> bool {
    s.auto
        && available != failed
        && can_install
        && !busy
        && available.is_some_and(|available| ready.is_none_or(|ready| ready < available))
}

/// Remembers, for this run, a download that failed, so it is not tried again until the next check.
#[derive(Debug, Default)]
pub struct DownloadTries {
    failed: Option<Version>,
    discarded: bool,
}

impl DownloadTries {
    /// The app deleted the files of the download in progress; that it now fails says nothing.
    pub fn discarded(&mut self) {
        self.discarded = true;
    }

    /// The download of `version` ended. Returns whether it stopped only because the app discarded
    /// it, so that it may be started again if it is wanted after all.
    pub fn finished(&mut self, version: &Version, ok: bool) -> bool {
        let discarded = std::mem::take(&mut self.discarded);
        self.failed = (!ok && !discarded).then(|| version.clone());
        !ok && discarded
    }

    /// A check for updates finished: what failed before may be tried again.
    pub fn checked(&mut self) {
        self.failed = None;
    }

    pub fn failed(&self) -> Option<&Version> {
        self.failed.as_ref()
    }
}

/// Whether a download that has just finished is still wanted: the setting may have been switched off
/// while it ran.
pub fn keep_download(s: &UpdateSettings) -> bool {
    s.auto
}

/// Whether to say that `ready` can be installed; each version is announced once.
pub fn should_announce_ready(state: &UpdateState, ready: &Version) -> bool {
    parsed(&state.ready_announced).as_ref() != Some(ready)
}

/// The version to offer: the newer of what a check found and what is already downloaded.
pub fn offered<'a>(
    available: Option<&'a Version>,
    ready: Option<&'a Version>,
) -> Option<&'a Version> {
    available.max(ready)
}

/// How to install the version the user chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallStep {
    /// It is downloaded.
    Install,
    /// It has to be downloaded first.
    Download,
    /// It is neither downloaded nor on offer any more.
    Gone,
}

/// The next step to install exactly `wanted`, never another version in its place.
pub fn install_step(
    wanted: &Version,
    available: Option<&Version>,
    ready: Option<&Version>,
) -> InstallStep {
    if ready == Some(wanted) {
        InstallStep::Install
    } else if available == Some(wanted) {
        InstallStep::Download
    } else {
        InstallStep::Gone
    }
}

/// The version an open window that offers `shown` should offer now: the same one while it can be
/// installed, otherwise the current offer. `None` means the window should close.
pub fn window_version<'a>(
    shown: &'a Version,
    available: Option<&'a Version>,
    ready: Option<&'a Version>,
) -> Option<&'a Version> {
    match install_step(shown, available, ready) {
        InstallStep::Gone => offered(available, ready),
        _ => Some(shown),
    }
}

/// Whether to install `version` although the attempt could not be recorded on disk. Only when the
/// user asked: an `automatic` install could repeat itself at every start. The attempt is then kept
/// in `state`, for a later save to write.
pub fn go_ahead_unrecorded(state: &mut UpdateState, version: &Version, automatic: bool) -> bool {
    if !automatic {
        state.attempted = Some(version.to_string());
    }
    !automatic
}

/// Whether to show a notification that a check found the release `tag`: always when the user asked,
/// otherwise once, and not at all where it is downloaded and then offered as ready.
pub fn should_tell_found(
    s: &UpdateSettings,
    can_install: bool,
    state: &UpdateState,
    tag: &str,
    manual: bool,
) -> bool {
    manual || (!(s.auto && can_install) && state.announced.as_deref() != Some(tag))
}

/// The notification that answers a check for updates.
pub fn check_answer(
    available: Option<&Version>,
    error: Option<&str>,
    action: Action,
    current: &Version,
) -> String {
    match (available, error, action) {
        // The entry's text changes once the update is downloaded, so do not quote it.
        (Some(v), _, Action::Install) => {
            format!("Version {v} is available. You can install it from the tray menu.")
        }
        (Some(v), _, Action::OpenPage) => {
            format!("Version {v} is available. Choose \"Update available\" in the tray menu.")
        }
        (None, Some(e), _) => format!("Couldn't check for updates: {e}."),
        (None, None, _) => format!("You're up to date (version {current})."),
    }
}

/// The page "Open release page" opens: that of the version on offer (`tag`), otherwise the list of all
/// releases, so the button always leads somewhere.
pub fn page_to_open(tag: Option<&str>) -> String {
    tag.and_then(release_page).unwrap_or_else(releases_page)
}

/// What the install window says when an update could not be installed. `offered`: a version is on
/// offer, whose page the button opens.
pub fn failure_text(why: &str, offered: bool) -> String {
    let mut why = why.to_owned();
    if let Some(first) = why.get(..1) {
        why.replace_range(..1, &first.to_uppercase()); // "the checksum…" to "The checksum…"
    }
    let by_hand = if offered {
        "You can install the new version by hand from the release page."
    } else {
        "The release page lists the versions you can install by hand."
    };
    format!("{why}.\n\nNothing was changed. {by_hand}")
}

/// Text and enabled state of the tray's update entry.
pub fn update_menu_text(
    available: Option<&Version>,
    ready: Option<&Version>,
    action: Action,
    checking: bool,
) -> (String, bool) {
    if checking {
        return ("Checking for updates…".to_owned(), false);
    }
    let text = match offered(available, ready) {
        None => "Check for updates…".to_owned(),
        Some(version) if ready == Some(version) => format!("Install {version}"),
        Some(version) => {
            let how = match action {
                Action::Install => "install…",
                Action::OpenPage => "open release page",
            };
            format!("Update available: {version} — {how}")
        }
    };
    (text, true)
}

/// Which one-time question to ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prompt {
    /// "Keep up to date automatically", "Just tell me" or "No".
    Automatic,
    /// This copy cannot replace itself, so only the daily check can be offered.
    CheckOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Automatic,
    TellMe,
    No,
}

/// The one-time question still to be asked, if any. Someone who answered the older daily-check
/// question is still asked about automatic updates, where this copy can do them.
pub fn prompt_needed(s: &UpdateSettings, can_install: bool) -> Option<Prompt> {
    if can_install {
        (!s.auto_prompted && !s.auto).then_some(Prompt::Automatic)
    } else {
        (!s.prompted).then_some(Prompt::CheckOnly)
    }
}

/// Record the answer. Either question counts as both asked, and "No" switches nothing off.
pub fn apply_answer(s: &mut UpdateSettings, a: Answer) {
    s.prompted = true;
    s.auto_prompted = true;
    match a {
        Answer::Automatic => s.auto = true,
        Answer::TellMe => s.check_daily = true,
        Answer::No => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    fn auto() -> UpdateSettings {
        UpdateSettings {
            auto: true,
            ..Default::default()
        }
    }

    fn attempted(version: &str) -> UpdateState {
        UpdateState {
            attempted: Some(version.into()),
            ..Default::default()
        }
    }

    /// `at_start` for an installable copy running 0.11.0.
    fn start(s: &UpdateSettings, ready: &str, state: &UpdateState) -> StartPlan {
        at_start(s, true, Some(&v(ready)), state, &v("0.11.0"))
    }

    #[test]
    fn a_newer_download_is_installed_at_start_only_when_automatic_and_installable() {
        let state = UpdateState::default();
        assert!(start(&auto(), "0.12.0", &state).install);
        assert!(!start(&UpdateSettings::default(), "0.12.0", &state).install);
        assert!(!start(&auto(), "0.11.0", &state).install, "same version");
        assert!(!start(&auto(), "0.10.0", &state).install, "older version");
        let ready = v("0.12.0");
        assert!(!at_start(&auto(), false, Some(&ready), &state, &v("0.11.0")).install);
        assert!(!at_start(&auto(), true, None, &state, &v("0.11.0")).install);
    }

    #[test]
    fn a_failed_version_is_not_retried_but_a_newer_one_is() {
        let state = attempted("0.12.0");
        assert!(!start(&auto(), "0.12.0", &state).install);
        assert!(start(&auto(), "0.12.1", &state).install);
    }

    #[test]
    fn a_beta_is_not_installed_once_betas_are_off() {
        let state = UpdateState::default();
        let mut s = auto();
        assert!(start(&s, "0.12.0-beta.1", &state).install);
        s.include_beta = false;
        assert!(!start(&s, "0.12.0-beta.1", &state).install);
        assert!(start(&s, "0.12.0", &state).install);
    }

    /// What a check remembers for a release, as `Version::parse` reads `tag`.
    fn seen(tag: &str, prerelease: bool) -> UpdateState {
        UpdateState {
            releases: vec![aum_update::SeenRelease {
                tag: tag.into(),
                prerelease,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_release_flagged_as_a_pre_release_is_a_beta_without_a_suffix() {
        let flagged = seen("v0.12.0", true);
        let mut s = auto();
        assert!(start(&s, "0.12.0", &flagged).install);
        s.include_beta = false;
        assert!(!start(&s, "0.12.0", &flagged).install);
        assert!(start(&s, "0.12.0", &seen("v0.12.0", false)).install);
        assert!(
            start(&s, "0.12.0", &seen("v0.13.0", true)).install,
            "another release"
        );
        assert!(
            !start(&s, "0.12.0-beta.1", &seen("v0.12.0-beta.1", false)).install,
            "the suffix alone is enough"
        );
    }

    #[test]
    fn a_downloaded_beta_is_discarded_once_betas_are_off_so_it_blocks_nothing() {
        let mut s = auto();
        let none = UpdateState::default();
        let flagged = seen("v0.13.0", true);
        assert!(!start(&s, "0.13.0-beta.1", &none).discard);
        assert!(!start(&s, "0.13.0", &flagged).discard);
        s.include_beta = false;
        assert!(start(&s, "0.13.0-beta.1", &none).discard);
        assert!(start(&s, "0.13.0", &flagged).discard);
        assert!(!start(&s, "0.13.0", &none).discard);
    }

    #[test]
    fn a_download_is_discarded_when_off_or_no_longer_newer() {
        let state = UpdateState::default();
        assert!(start(&UpdateSettings::default(), "0.12.0", &state).discard);
        assert!(start(&auto(), "0.11.0", &state).discard);
        assert!(start(&auto(), "0.10.0", &state).discard);
        assert!(!start(&auto(), "0.12.0", &state).discard);
        assert!(!at_start(&auto(), true, None, &state, &v("0.11.0")).discard);
    }

    #[test]
    fn an_install_that_did_not_take_effect_is_told_once() {
        let mut state = attempted("0.12.0");
        assert!(start(&auto(), "0.12.0", &state).tell_failed);
        assert!(
            at_start(&auto(), true, None, &state, &v("0.11.0")).tell_failed,
            "told even if the download is gone"
        );
        assert!(
            !at_start(&auto(), true, None, &state, &v("0.12.0")).tell_failed,
            "it worked"
        );
        state.failure_told = Some("0.12.0".into());
        assert!(!start(&auto(), "0.12.0", &state).tell_failed);
        state.failure_told = Some("v0.12.0".into());
        assert!(
            !start(&auto(), "0.12.0", &state).tell_failed,
            "the same version written differently"
        );
        state.attempted = Some("0.13.0".into());
        assert!(
            start(&auto(), "0.13.0", &state).tell_failed,
            "a newer failure"
        );
        assert!(!start(&auto(), "0.12.0", &attempted("nonsense")).tell_failed);
    }

    #[test]
    fn a_copy_that_cannot_install_says_nothing_about_a_failed_install() {
        // An older portable copy shares its settings folder with an installed one that updated fine.
        let state = attempted("0.12.0");
        assert!(!at_start(&auto(), false, None, &state, &v("0.11.0")).tell_failed);
    }

    #[test]
    fn a_failed_attempt_to_hand_over_is_told_and_not_repeated() {
        // The plan is made again after recording the attempt, in the same run and at the next start.
        let mut state = UpdateState::default();
        assert!(start(&auto(), "0.12.0", &state).install);
        state.attempted = Some("0.12.0".into());
        let plan = start(&auto(), "0.12.0", &state);
        assert_eq!(
            (plan.install, plan.discard, plan.tell_failed),
            (false, false, true)
        );
        state.failure_told = state.attempted.clone();
        let plan = start(&auto(), "0.12.0", &state);
        assert_eq!(
            (plan.install, plan.discard, plan.tell_failed),
            (false, false, false)
        );
    }

    #[test]
    fn the_newest_of_what_is_known_and_what_is_downloaded_is_offered() {
        let (old, new) = (v("0.12.0"), v("0.13.0"));
        assert_eq!(offered(None, None), None);
        assert_eq!(offered(Some(&new), None), Some(&new));
        assert_eq!(offered(None, Some(&old)), Some(&old), "nothing remembered");
        assert_eq!(offered(Some(&new), Some(&old)), Some(&new));
        assert_eq!(offered(Some(&old), Some(&new)), Some(&new));
    }

    #[test]
    fn the_tray_offers_a_downloaded_update_by_name() {
        let (old, new) = (v("0.12.0"), v("0.13.0"));
        let text = |available, ready, action| update_menu_text(available, ready, action, false).0;
        assert_eq!(
            text(Some(&old), Some(&old), Action::Install),
            "Install 0.12.0"
        );
        assert_eq!(text(None, Some(&old), Action::Install), "Install 0.12.0");
        assert_eq!(
            text(Some(&new), Some(&old), Action::Install),
            "Update available: 0.13.0 — install…",
            "a newer one is not downloaded yet"
        );
        assert_eq!(
            text(Some(&new), None, Action::OpenPage),
            "Update available: 0.13.0 — open release page"
        );
        assert_eq!(text(None, None, Action::Install), "Check for updates…");
        assert_eq!(
            update_menu_text(None, Some(&old), Action::Install, true),
            ("Checking for updates…".to_owned(), false)
        );
        assert!(update_menu_text(None, Some(&old), Action::Install, false).1);
    }

    #[test]
    fn a_newer_version_is_downloaded_unless_off_uninstallable_busy_or_already_here() {
        let new = v("0.12.0");
        let new = Some(&new);
        assert!(should_download(&auto(), true, false, new, None, None));
        assert!(should_download(
            &auto(),
            true,
            false,
            new,
            Some(&v("0.11.5")),
            None
        ));
        assert!(!should_download(
            &auto(),
            true,
            false,
            new,
            Some(&v("0.12.0")),
            None
        ));
        assert!(!should_download(
            &auto(),
            true,
            false,
            new,
            Some(&v("0.13.0")),
            None
        ));
        let off = UpdateSettings::default();
        assert!(!should_download(&off, true, false, new, None, None));
        assert!(!should_download(&auto(), false, false, new, None, None));
        assert!(!should_download(&auto(), true, true, new, None, None));
        assert!(!should_download(&auto(), true, false, None, None, None));
    }

    #[test]
    fn a_failed_download_waits_for_the_next_check() {
        let (old, new) = (v("0.12.0"), v("0.13.0"));
        let wanted = |tries: &DownloadTries, version| {
            should_download(&auto(), true, false, Some(version), None, tries.failed())
        };
        let mut tries = DownloadTries::default();
        assert!(wanted(&tries, &old), "not tried in this run");
        assert!(!tries.finished(&old, false));
        assert!(!wanted(&tries, &old));
        assert!(wanted(&tries, &new), "another version");
        tries.checked();
        assert!(wanted(&tries, &old));
    }

    #[test]
    fn a_download_the_app_discarded_is_not_a_failed_try() {
        let version = v("0.12.0");
        let mut tries = DownloadTries::default();
        tries.discarded();
        assert!(tries.finished(&version, false), "may be started again");
        assert_eq!(tries.failed(), None);
        assert!(
            !tries.finished(&version, false),
            "the next failure is a real one"
        );
        assert_eq!(tries.failed(), Some(&version));
        // One that got through anyway needs no second download.
        tries.discarded();
        assert!(!tries.finished(&version, true));
        assert_eq!(tries.failed(), None);
    }

    #[test]
    fn install_now_installs_the_version_named_or_says_it_is_gone() {
        let (old, new) = (v("0.12.0"), v("0.13.0"));
        assert_eq!(
            install_step(&old, Some(&new), Some(&old)),
            InstallStep::Install
        );
        assert_eq!(install_step(&old, None, Some(&old)), InstallStep::Install);
        assert_eq!(
            install_step(&new, Some(&new), Some(&old)),
            InstallStep::Download
        );
        assert_eq!(install_step(&old, Some(&new), None), InstallStep::Gone);
        assert_eq!(install_step(&old, None, Some(&new)), InstallStep::Gone);
        assert_eq!(install_step(&old, None, None), InstallStep::Gone);
    }

    #[test]
    fn an_idle_window_names_only_a_version_that_can_be_installed() {
        let (old, new) = (v("0.12.0"), v("0.13.0"));
        // The verified download stays on offer although a newer version is known.
        assert_eq!(window_version(&old, Some(&new), Some(&old)), Some(&old));
        assert_eq!(
            window_version(&old, Some(&old), None),
            Some(&old),
            "to download"
        );
        assert_eq!(
            window_version(&old, Some(&new), Some(&new)),
            Some(&new),
            "replaced"
        );
        assert_eq!(
            window_version(&new, Some(&old), None),
            Some(&old),
            "betas off"
        );
        assert_eq!(
            window_version(&old, None, None),
            None,
            "nothing left: close it"
        );
    }

    #[test]
    fn a_manual_install_goes_ahead_unrecorded_but_remembers_the_attempt() {
        let version = v("0.12.0");
        let mut state = attempted("0.11.5");
        assert!(!go_ahead_unrecorded(&mut state, &version, true));
        assert_eq!(state, attempted("0.11.5"));
        assert!(go_ahead_unrecorded(&mut state, &version, false));
        assert_eq!(state, attempted("0.12.0"));
    }

    #[test]
    fn automatic_updates_find_new_versions_quietly() {
        let mut state = UpdateState::default();
        let off = UpdateSettings::default();
        let tell = |s: &UpdateSettings, can_install, state: &UpdateState, manual| {
            should_tell_found(s, can_install, state, "v0.12.0", manual)
        };
        assert!(!tell(&auto(), true, &state, false));
        assert!(tell(&auto(), true, &state, true), "asked for");
        assert!(
            tell(&auto(), false, &state, false),
            "cannot install it itself"
        );
        assert!(tell(&off, true, &state, false));
        state.announced = Some("v0.12.0".into());
        assert!(!tell(&off, true, &state, false), "told once");
        assert!(tell(&off, true, &state, true));
    }

    #[test]
    fn the_answer_to_a_check_does_not_name_a_menu_entry_that_changes() {
        let (new, current) = (v("0.12.0"), v("0.11.0"));
        assert_eq!(
            check_answer(Some(&new), None, Action::Install, &current),
            "Version 0.12.0 is available. You can install it from the tray menu."
        );
        assert_eq!(
            check_answer(Some(&new), Some("offline"), Action::OpenPage, &current),
            "Version 0.12.0 is available. Choose \"Update available\" in the tray menu."
        );
        assert_eq!(
            check_answer(None, Some("offline"), Action::Install, &current),
            "Couldn't check for updates: offline."
        );
        assert_eq!(
            check_answer(None, None, Action::Install, &current),
            "You're up to date (version 0.11.0)."
        );
    }

    #[test]
    fn a_download_finishing_after_the_setting_is_off_is_dropped() {
        assert!(keep_download(&auto()));
        assert!(!keep_download(&UpdateSettings::default()));
    }

    #[test]
    fn a_ready_version_is_announced_once() {
        let mut state = UpdateState::default();
        assert!(should_announce_ready(&state, &v("0.12.0")));
        state.ready_announced = Some("0.12.0".into());
        assert!(!should_announce_ready(&state, &v("0.12.0")));
        assert!(should_announce_ready(&state, &v("0.12.1")));
        state.ready_announced = Some("nonsense".into());
        assert!(should_announce_ready(&state, &v("0.12.0")));
    }

    #[test]
    fn the_one_time_question_depends_on_whether_the_copy_can_update_itself() {
        let mut s = UpdateSettings::default();
        assert_eq!(prompt_needed(&s, true), Some(Prompt::Automatic));
        assert_eq!(prompt_needed(&s, false), Some(Prompt::CheckOnly));
        // Answered the old question only: ask about automatic updates, but not the old one again.
        s.prompted = true;
        assert_eq!(prompt_needed(&s, true), Some(Prompt::Automatic));
        assert_eq!(prompt_needed(&s, false), None);
        s.auto_prompted = true;
        assert_eq!(prompt_needed(&s, true), None);
        assert_eq!(prompt_needed(&auto(), true), None, "already switched on");
    }

    #[test]
    fn every_answer_is_remembered_and_changes_only_what_was_chosen() {
        let answered = UpdateSettings {
            prompted: true,
            auto_prompted: true,
            ..Default::default()
        };
        for (answer, expected) in [
            (
                Answer::Automatic,
                UpdateSettings {
                    auto: true,
                    ..answered.clone()
                },
            ),
            (
                Answer::TellMe,
                UpdateSettings {
                    check_daily: true,
                    ..answered.clone()
                },
            ),
            (Answer::No, answered.clone()),
        ] {
            let mut s = UpdateSettings::default();
            apply_answer(&mut s, answer);
            assert_eq!(s, expected, "{answer:?}");
        }
        let mut s = UpdateSettings {
            check_daily: true,
            ..Default::default()
        };
        apply_answer(&mut s, Answer::No);
        assert!(s.check_daily, "No switches nothing off");
    }

    /// What a successful check that listed `tags` leaves behind.
    fn listed(tags: &[&str]) -> UpdateState {
        UpdateState {
            last_check: Some(chrono::DateTime::UNIX_EPOCH),
            releases: tags
                .iter()
                .map(|tag| aum_update::SeenRelease {
                    tag: (*tag).into(),
                    prerelease: false,
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn a_withdrawn_release_is_discarded_and_not_installed() {
        for tags in [&[][..], &["v0.11.0"], &["v0.12.0", "v0.11.0"]] {
            let plan = start(&auto(), "0.13.0", &listed(tags));
            assert_eq!((plan.install, plan.discard), (false, true), "{tags:?}");
        }
    }

    #[test]
    fn a_release_still_offered_or_overtaken_is_not_withdrawn() {
        let state = listed(&["v0.13.0", "v0.12.0"]);
        let plan = start(&auto(), "0.13.0", &state);
        assert_eq!((plan.install, plan.discard), (true, false));
        // Off the short list because of newer ones.
        let plan = start(&auto(), "0.11.5", &state);
        assert_eq!((plan.install, plan.discard), (true, false));
    }

    #[test]
    fn a_failed_check_withdraws_nothing() {
        let state = UpdateState {
            last_error: Some("offline".into()),
            ..listed(&[])
        };
        assert!(!withdrawn(&v("0.13.0"), &state, &v("0.11.0"), true));
        assert!(!start(&auto(), "0.13.0", &state).discard);
        // Nor does never having checked, as when `update.json` was lost.
        assert!(!start(&auto(), "0.13.0", &UpdateState::default()).discard);
    }

    #[test]
    fn going_back_after_a_successful_update_is_not_a_failure() {
        for ran in ["0.12.0", "0.12.1"] {
            let mut state = attempted("0.12.0");
            assert!(settle_attempt(&mut state, &v(ran)));
            assert!(!settle_attempt(&mut state, &v(ran)), "saved once");
            let plan = start(&auto(), "0.12.0", &state);
            assert!(!plan.tell_failed);
            assert!(!plan.install, "still not installed by itself again");
        }
    }

    #[test]
    fn an_attempt_that_did_not_take_effect_is_not_settled() {
        let mut state = attempted("0.12.0");
        assert!(!settle_attempt(&mut state, &v("0.11.0")));
        assert_eq!(state, attempted("0.12.0"));
        assert!(!settle_attempt(&mut UpdateState::default(), &v("0.11.0")));
        assert!(!settle_attempt(&mut attempted("nonsense"), &v("0.11.0")));
    }

    #[test]
    fn the_release_page_button_always_has_a_page_to_open() {
        let all = "https://github.com/VVVNL/agent-usage-monitor/releases";
        assert_eq!(page_to_open(Some("v0.12.0")), format!("{all}/tag/v0.12.0"));
        assert_eq!(page_to_open(None), all);
        assert_eq!(page_to_open(Some("../evil")), all);
    }

    #[test]
    fn a_failure_points_to_the_new_version_only_if_there_is_one() {
        assert_eq!(
            failure_text("the checksum is wrong", true),
            "The checksum is wrong.\n\nNothing was changed. You can install the new version by hand \
             from the release page."
        );
        assert_eq!(
            failure_text("version 0.12.0 is no longer offered", false),
            "Version 0.12.0 is no longer offered.\n\nNothing was changed. The release page lists the \
             versions you can install by hand."
        );
    }
}
