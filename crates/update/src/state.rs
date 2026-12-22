//! What updating remembers between runs (`update.json`): when the check last asked, the ETag that
//! lets the next question be answered with "unchanged", the releases seen, the version last tried
//! for install, and what the user has already been told. Keeping the list means "an update is
//! available" survives a restart without any network use.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use aum_store::{LoadOutcome, Paths};

use crate::release::{Release, SeenRelease, newest};
use crate::version::Version;

/// The automatic check is due this often.
pub const CHECK_INTERVAL: Duration = Duration::hours(24);
/// A manual "Check now" is answered from memory if the last real request was this recent.
pub const MANUAL_MIN_GAP: Duration = Duration::seconds(60);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateState {
    pub last_check: Option<DateTime<Utc>>,
    pub etag: Option<String>,
    pub releases: Vec<SeenRelease>,
    /// Why the last request failed, if it did (plain text for the menu and the log).
    pub last_error: Option<String>,
    /// The tag we already told the user about, so an automatic check announces a version only once.
    pub announced: Option<String>,
    /// The version we last tried to install, so one that failed is not retried by itself.
    pub attempted: Option<String>,
    /// The attempted version whose failure the user has already been told about.
    pub failure_told: Option<String>,
    /// The downloaded version we already asked about installing.
    pub ready_announced: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Available {
    pub tag: String,
    pub version: Version,
    pub prerelease: bool,
}

impl UpdateState {
    pub fn load(paths: &Paths) -> Self {
        let (state, _outcome): (Self, LoadOutcome) =
            aum_store::read_json_or_default(&paths.dir.join("update.json"));
        state
    }

    /// Returns whether the state reached the disk. A lost write can cost more than a repeated
    /// request: without `attempted` on disk, nothing stops a failing install being retried at every
    /// start. An automatic install must therefore not go ahead when this returns `false`.
    pub fn save(&self, paths: &Paths) -> bool {
        aum_store::write_json_atomic(&paths.dir.join("update.json"), self).is_ok()
    }

    /// Remember, on disk, that `version` is about to be installed. To be called before anything is
    /// started. When this returns `false` the next start would not know about the attempt, so an
    /// automatic install must not go ahead; `self` is then as it was.
    pub fn record_attempt(&mut self, version: &Version, paths: &Paths) -> bool {
        let before = self.attempted.replace(version.to_string());
        // Read it back: a file that can be written but not read would not stop a loop either.
        let recorded = self.save(paths) && Self::load(paths).attempted == self.attempted;
        if !recorded {
            self.attempted = before;
        }
        recorded
    }

    /// Take what a check found from `checked`, a copy made before the check ran. Only the check's
    /// own fields move across, so anything recorded here in the meantime is kept.
    pub fn adopt_check(&mut self, checked: UpdateState) {
        self.last_check = checked.last_check;
        self.etag = checked.etag;
        self.releases = checked.releases;
        self.last_error = checked.last_error;
    }

    /// The newest version above `current`, from what was seen.
    pub fn available(&self, current: &Version, include_beta: bool) -> Option<Available> {
        newest(&self.releases, current, include_beta).map(|r: Release| Available {
            tag: r.tag,
            prerelease: r.prerelease || r.version.is_prerelease(),
            version: r.version,
        })
    }

    /// Is the automatic once-a-day check due? A last-check time in the future (the clock was moved
    /// back) counts as due, so a wrong clock cannot silence the check forever.
    pub fn is_due(&self, now: DateTime<Utc>) -> bool {
        match self.last_check {
            None => true,
            Some(last) => last > now || now - last >= CHECK_INTERVAL,
        }
    }

    /// May a manual check send a request, or should it be answered from memory?
    pub fn manual_check_allowed(&self, now: DateTime<Utc>) -> bool {
        match self.last_check {
            None => true,
            Some(last) => last > now || now - last >= MANUAL_MIN_GAP,
        }
    }
}

/// The release page for a tag, built from the repository constant and a tag that already passed
/// `Version::parse`, never taken from the server's `html_url`.
pub fn release_page(tag: &str) -> Option<String> {
    Version::parse(tag).ok()?;
    Some(format!(
        "https://github.com/{}/releases/tag/{tag}",
        crate::fetch::REPO
    ))
}

/// The page that lists every release.
pub fn releases_page() -> String {
    format!("https://github.com/{}/releases", crate::fetch::REPO)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn t(h: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 25, h, 0, 0).unwrap()
    }

    #[test]
    fn due_when_never_checked_or_a_day_has_passed() {
        let mut s = UpdateState::default();
        assert!(s.is_due(t(10)));
        s.last_check = Some(t(10));
        assert!(!s.is_due(t(11)));
        assert!(s.is_due(t(10) + CHECK_INTERVAL));
    }

    #[test]
    fn a_clock_set_back_does_not_silence_the_check() {
        let s = UpdateState {
            last_check: Some(t(23)),
            ..Default::default()
        };
        assert!(s.is_due(t(1)));
    }

    #[test]
    fn manual_checks_are_rate_limited_to_one_a_minute() {
        let s = UpdateState {
            last_check: Some(t(10)),
            ..Default::default()
        };
        assert!(!s.manual_check_allowed(t(10) + Duration::seconds(30)));
        assert!(s.manual_check_allowed(t(10) + Duration::seconds(61)));
    }

    #[test]
    fn available_comes_from_remembered_releases() {
        let s = UpdateState {
            releases: vec![SeenRelease {
                tag: "v0.12.0".into(),
                prerelease: true,
            }],
            ..Default::default()
        };
        let cur = Version::parse("0.11.0").unwrap();
        let a = s.available(&cur, true).unwrap();
        assert_eq!((a.tag.as_str(), a.prerelease), ("v0.12.0", true));
        assert!(s.available(&cur, false).is_none());
        assert!(
            s.available(&Version::parse("0.12.0").unwrap(), true)
                .is_none()
        );
    }

    #[test]
    fn state_round_trips_and_survives_a_corrupt_file() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::in_dir(dir.path());
        assert_eq!(UpdateState::load(&paths), UpdateState::default());
        let s = UpdateState {
            last_check: Some(t(9)),
            etag: Some("\"abc\"".into()),
            releases: vec![SeenRelease {
                tag: "v0.12.0".into(),
                prerelease: true,
            }],
            last_error: None,
            announced: Some("v0.12.0".into()),
            attempted: Some("0.12.0".into()),
            failure_told: Some("0.12.0".into()),
            ready_announced: Some("0.12.0".into()),
        };
        s.save(&paths);
        assert_eq!(UpdateState::load(&paths), s);
        std::fs::write(dir.path().join("update.json"), "{nope").unwrap();
        assert_eq!(UpdateState::load(&paths), UpdateState::default());
    }

    #[test]
    fn adopting_a_check_keeps_what_was_recorded_meanwhile() {
        // The check works on a copy taken before these were recorded.
        let mut current = UpdateState {
            last_check: Some(t(9)),
            etag: Some("\"old\"".into()),
            releases: Vec::new(),
            last_error: Some("old failure".into()),
            announced: Some("v0.12.0".into()),
            attempted: Some("0.12.0".into()),
            failure_told: Some("0.11.5".into()),
            ready_announced: Some("0.12.0".into()),
        };
        let checked = UpdateState {
            last_check: Some(t(10)),
            etag: Some("\"new\"".into()),
            releases: vec![SeenRelease {
                tag: "v0.13.0".into(),
                prerelease: true,
            }],
            last_error: Some("new failure".into()),
            ..Default::default()
        };
        current.adopt_check(checked.clone());
        assert_eq!(
            current,
            UpdateState {
                last_check: checked.last_check,
                etag: checked.etag,
                releases: checked.releases,
                last_error: checked.last_error,
                announced: Some("v0.12.0".into()),
                attempted: Some("0.12.0".into()),
                failure_told: Some("0.11.5".into()),
                ready_announced: Some("0.12.0".into()),
            }
        );
    }

    #[test]
    fn an_old_update_json_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::in_dir(dir.path());
        std::fs::write(
            dir.path().join("update.json"),
            r#"{"last_check":"2026-11-25T09:00:00Z","etag":null,"releases":[],"last_error":null,"announced":"v0.12.0"}"#,
        )
        .unwrap();
        let s = UpdateState::load(&paths);
        assert_eq!(s.last_check, Some(t(9)));
        assert_eq!(s.announced.as_deref(), Some("v0.12.0"));
        assert_eq!(
            (s.attempted, s.failure_told, s.ready_announced),
            (None, None, None)
        );
    }

    #[test]
    fn save_says_whether_the_state_reached_the_disk() {
        let dir = tempfile::tempdir().unwrap();
        assert!(UpdateState::default().save(&Paths::in_dir(dir.path())));
        // A file where the settings folder should be: nothing can be written inside it.
        let file = dir.path().join("not-a-folder");
        std::fs::write(&file, "").unwrap();
        assert!(!UpdateState::default().save(&Paths::in_dir(&file)));
    }

    #[test]
    fn an_attempt_counts_as_recorded_only_if_the_next_start_will_see_it() {
        let new = Version::parse("0.12.0").unwrap();
        let earlier = UpdateState {
            attempted: Some("0.11.5".into()),
            ready_announced: Some("0.12.0".into()),
            ..Default::default()
        };

        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::in_dir(dir.path());
        let mut s = earlier.clone();
        assert!(s.record_attempt(&new, &paths));
        assert_eq!(s.attempted.as_deref(), Some("0.12.0"));
        assert_eq!(UpdateState::load(&paths), s);

        // Nothing can be written inside a file: the attempt did not happen as far as anyone knows.
        let file = dir.path().join("not-a-folder");
        std::fs::write(&file, "").unwrap();
        let mut s = earlier.clone();
        assert!(!s.record_attempt(&new, &Paths::in_dir(&file)));
        assert_eq!(s, earlier);
    }

    #[test]
    fn release_page_is_built_from_the_tag_only() {
        assert_eq!(
            release_page("v0.12.0").unwrap(),
            "https://github.com/VVVNL/agent-usage-monitor/releases/tag/v0.12.0"
        );
        assert_eq!(release_page("v1.0.0/../../evil"), None);
        assert_eq!(release_page("https://evil.example/x"), None);
    }
}
