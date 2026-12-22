//! When to download, ask about and install updates by itself. Pure decisions over the settings, what
//! updating remembers and what has been downloaded, for the app shell to act on.

use aum_store::UpdateSettings;
use aum_update::{Action, UpdateState, Version};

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
    StartPlan {
        install: s.auto
            && can_install
            && !unwanted_beta
            && ready.is_some_and(|ready| ready > current && attempted.as_ref() != Some(ready)),
        // A beta no longer wanted would also stop an older stable release being downloaded.
        discard: !s.auto || unwanted_beta || ready.is_some_and(|ready| ready <= current),
        tell_failed: can_install
            && attempted.is_some_and(|tried| {
                tried > *current && parsed(&state.failure_told) != Some(tried)
            }),
    }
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
/// newer than the running version.
pub fn should_download(
    s: &UpdateSettings,
    can_install: bool,
    busy: bool,
    available: Option<&Version>,
    ready: Option<&Version>,
) -> bool {
    s.auto
        && can_install
        && !busy
        && available.is_some_and(|available| ready.is_none_or(|ready| ready < available))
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
        assert!(should_download(&auto(), true, false, new, None));
        assert!(should_download(
            &auto(),
            true,
            false,
            new,
            Some(&v("0.11.5"))
        ));
        assert!(!should_download(
            &auto(),
            true,
            false,
            new,
            Some(&v("0.12.0"))
        ));
        assert!(!should_download(
            &auto(),
            true,
            false,
            new,
            Some(&v("0.13.0"))
        ));
        let off = UpdateSettings::default();
        assert!(!should_download(&off, true, false, new, None));
        assert!(!should_download(&auto(), false, false, new, None));
        assert!(!should_download(&auto(), true, true, new, None));
        assert!(!should_download(&auto(), true, false, None, None));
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
}
