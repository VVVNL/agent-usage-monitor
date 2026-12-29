//! View-model for the floating widget. Pure data, no GUI types, fully tested.

use std::time::Duration;

use aum_core::forecast::{Forecast, forecast};
use aum_core::{ConnectionStatus, ProviderState, WindowKind, format_countdown};
use chrono::{DateTime, Utc};

use std::collections::HashMap;

use aum_core::ProviderId;

use crate::activity::{ActivityView, Chip, Level as ActivityLevel};
use crate::icon::Level;
use crate::view::{ago, level_for, status_text};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarRow {
    pub label: String,
    /// `None` when the value must not be shown as current (window rolled over).
    pub percent: Option<u8>,
    pub level: Level,
    /// "resets in 4h 04m", "not started" or "reset passed, refreshing".
    pub detail: String,
    /// The pace estimate ("→ ~84%" or "→ full in ~1h 44m"), shown after the reset time on the same
    /// line; empty when none applies: too early
    /// in the window, the value is stale or in error, the limit is reached, or the window's length is
    /// unknown. See `aum_core::forecast`.
    pub forecast: String,
    /// `detail` in its short wording for narrow widgets ("4h 04m left"); same as `detail` when
    /// there is nothing to shorten.
    pub detail_short: String,
    /// `forecast` in its short wording for narrow widgets ("→ full 1h 44m").
    pub forecast_short: String,
    /// The same estimate in words for screen readers ("Expected about 84% by the reset").
    pub forecast_spoken: String,
    pub forecast_level: Level,
    /// Where the estimate says the bar will end at the reset (0..=100, never below `percent`; 100
    /// when the limit would be reached first). The widget draws a faded extension from the fill to
    /// here, coloured by `forecast_level`. `None` exactly when `forecast` is empty.
    pub projected_percent: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetSection {
    pub title: String,
    /// Connection problem or empty when everything is fine.
    pub problem: String,
    pub bars: Vec<BarRow>,
    /// "Updated 3 min ago" or "Stale: updated 40 min ago".
    pub updated: String,
    pub stale: bool,
    /// "2 free resets · next expires in 2d 3h" (Codex limit-reset credits), or empty when none.
    pub reset_credits: String,
    /// One line for compact mode: "Claude Code  35% · 34%".
    pub compact: String,
    /// Session activity chips ("2 working", "finished 4 min ago"); empty when there is nothing to say.
    pub chips: Vec<Chip>,
    /// Highest activity level, for the compact-mode dot.
    pub activity_level: ActivityLevel,
    /// Sessions working or waiting, for the compact-mode count.
    pub activity_busy: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidgetModel {
    pub sections: Vec<WidgetSection>,
}

pub fn build(states: &[ProviderState], now: DateTime<Utc>, poll_interval: Duration) -> WidgetModel {
    build_with_activity(states, &HashMap::new(), now, poll_interval)
}

/// `activity` has an entry for every provider whose session activity is switched on.
pub fn build_with_activity(
    states: &[ProviderState],
    activity: &HashMap<ProviderId, ActivityView>,
    now: DateTime<Utc>,
    poll_interval: Duration,
) -> WidgetModel {
    WidgetModel {
        sections: states
            .iter()
            .map(|s| {
                let mut sec = section(s, now, poll_interval);
                if let Some(v) = activity.get(&s.provider) {
                    sec.chips = v.chips.clone();
                    sec.activity_level = v.level;
                    sec.activity_busy = v.busy;
                }
                sec
            })
            .collect(),
    }
}

/// The estimate as short words, a colour and the end of the faded bar extension. Red only when the
/// limit would be reached before the reset; amber when the projection ends close to the limit.
struct ForecastView {
    text: String,
    short: String,
    spoken: String,
    level: Level,
    projected: Option<u8>,
}

fn forecast_view(f: Option<Forecast>, used: u8) -> ForecastView {
    match f {
        Some(Forecast::RunsOut { in_ }) => ForecastView {
            text: format!("→ full in ~{}", format_countdown(in_)),
            short: format!("→ full {}", format_countdown(in_)),
            spoken: format!("Runs out in about {}", format_countdown(in_)),
            level: Level::Critical,
            projected: Some(100),
        },
        Some(Forecast::OnTrack { projected_percent }) => {
            let text = format!("→ ~{projected_percent}%");
            ForecastView {
                short: text.clone(),
                text,
                spoken: format!("Expected about {projected_percent}% by the reset"),
                level: if projected_percent >= 85 {
                    Level::Warn
                } else {
                    Level::Ok
                },
                projected: Some(projected_percent.max(used).min(100)),
            }
        }
        Some(Forecast::TooEarly) | None => ForecastView {
            text: String::new(),
            short: String::new(),
            spoken: String::new(),
            level: Level::Unknown,
            projected: None,
        },
    }
}

/// The credits line. A credit whose expiry has passed is not offered any more, so a snapshot that is
/// a little old does not advertise one that is gone.
fn reset_credits_line(c: Option<&aum_core::ResetCredits>, now: DateTime<Utc>) -> Option<String> {
    let c = c?;
    let left = match c.next_expiry {
        Some(t) => Some(t.signed_duration_since(now).to_std().ok()?),
        None => None,
    };
    if c.available == 0 {
        return None;
    }
    let noun = if c.available == 1 { "reset" } else { "resets" };
    Some(match (left, c.available) {
        (Some(d), 1) => format!("1 free {noun} · expires in {}", format_countdown(d)),
        (Some(d), n) => format!("{n} free {noun} · next expires in {}", format_countdown(d)),
        (None, n) => format!("{n} free {noun}"),
    })
}

fn section(st: &ProviderState, now: DateTime<Utc>, interval: Duration) -> WidgetSection {
    let stale = st.is_stale(now, interval);
    // A projection from old numbers would mislead (the percentage no longer matches the clock).
    let can_forecast = !stale && st.status == ConnectionStatus::Connected;
    let mut bars = Vec::new();
    let mut compact_values = Vec::new();
    let reset_credits = st
        .snapshot
        .as_ref()
        .and_then(|s| reset_credits_line(s.reset_credits.as_ref(), now))
        .unwrap_or_default();

    if let Some(snap) = &st.snapshot {
        for w in &snap.windows {
            let expired = w.is_expired(now);
            let percent = (!expired).then_some(w.used_percent);
            let (detail, detail_short) = match w.time_to_reset(now) {
                Some(d) => (
                    format!("resets in {}", format_countdown(d)),
                    format!("{} left", format_countdown(d)),
                ),
                None if w.is_not_started() => ("not started".to_owned(), "not started".to_owned()),
                None => {
                    let passed = "reset passed, refreshing".to_owned();
                    (passed.clone(), passed)
                }
            };
            let fv = if can_forecast {
                forecast_view(forecast(w, now), w.used_percent)
            } else {
                forecast_view(None, 0)
            };
            bars.push(BarRow {
                label: w.kind.label(),
                percent,
                level: percent.map_or(Level::Unknown, level_for),
                detail,
                detail_short,
                forecast: fv.text,
                forecast_short: fv.short,
                forecast_spoken: fv.spoken,
                forecast_level: fv.level,
                projected_percent: fv.projected,
            });
            // Compact mode shows only the two headline limits.
            if matches!(w.kind, WindowKind::Session | WindowKind::Weekly) {
                compact_values.push(percent.map_or("—".to_owned(), |p| format!("{p}%")));
            }
        }
    }

    let problem = match &st.status {
        ConnectionStatus::Connected | ConnectionStatus::Unknown => String::new(),
        other => status_text(other),
    };
    let updated = match &st.snapshot {
        None => "Never updated".to_owned(),
        Some(s) => {
            let age = (now - s.fetched_at).to_std().unwrap_or_default();
            if stale {
                format!("Stale: updated {}", ago(age))
            } else {
                format!("Updated {}", ago(age))
            }
        }
    };
    let name = st.provider.display_name();
    let compact = if compact_values.is_empty() {
        format!("{name}  no data")
    } else {
        format!("{name}  {}", compact_values.join(" · "))
    };

    WidgetSection {
        title: name.to_owned(),
        problem,
        bars,
        updated,
        stale,
        reset_credits,
        compact,
        chips: Vec::new(),
        activity_level: ActivityLevel::None,
        activity_busy: 0,
    }
}

/// Whether a request to close the widget window is the user hiding it (so "Show widget" is saved as
/// off). While an update is being installed the installer closes the app's windows too
/// (`CloseApplications=force`); that is not a choice, so the setting must stay as it was.
pub fn close_request_is_a_user_choice(updating: bool) -> bool {
    !updating
}

#[cfg(test)]
mod tests {
    use super::*;
    use aum_core::{Provenance, ProviderId, ProviderSnapshot, UsageWindow};
    use chrono::{Duration as CD, TimeZone};

    const IV: Duration = Duration::from_secs(300);

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 10, 17, 0, 0).unwrap()
    }

    fn w(kind: WindowKind, pct: u32, mins: i64) -> UsageWindow {
        UsageWindow::new(kind, pct, now() + CD::minutes(mins), Provenance::Official)
    }

    fn state(windows: Vec<UsageWindow>, status: ConnectionStatus, age_min: i64) -> ProviderState {
        ProviderState {
            provider: ProviderId::Claude,
            status,
            snapshot: Some(ProviderSnapshot {
                provider: ProviderId::Claude,
                windows,
                plan: None,
                fetched_at: now() - CD::minutes(age_min),
                unrecognized: vec![],
                reset_credits: None,
            }),
            last_attempt_at: None,
            consecutive_failures: 0,
        }
    }

    #[test]
    fn healthy_section_has_bars_and_compact_line() {
        let st = state(
            vec![
                w(WindowKind::Session, 35, 244),
                w(WindowKind::Weekly, 34, 6000),
                w(WindowKind::WeeklyModel("Fable".into()), 0, 6000),
            ],
            ConnectionStatus::Connected,
            1,
        );
        let m = build(&[st], now(), IV);
        let s = &m.sections[0];
        assert_eq!(s.bars.len(), 3);
        assert_eq!(s.bars[0].percent, Some(35));
        assert_eq!(s.bars[0].detail, "resets in 4h 04m");
        assert_eq!(
            s.compact, "Claude Code  35% · 34%",
            "model-weekly is left out of compact mode"
        );
        assert_eq!(s.problem, "");
        assert!(!s.stale);
        assert_eq!(s.updated, "Updated 1 min ago");
    }

    #[test]
    fn levels_follow_thresholds() {
        let st = state(
            vec![
                w(WindowKind::Session, 50, 60),
                w(WindowKind::Weekly, 80, 60),
                w(WindowKind::WeeklyModel("X".into()), 95, 60),
            ],
            ConnectionStatus::Connected,
            0,
        );
        let l: Vec<_> = build(&[st], now(), IV).sections[0]
            .bars
            .iter()
            .map(|b| b.level)
            .collect();
        assert_eq!(l, vec![Level::Ok, Level::Warn, Level::Critical]);
    }

    #[test]
    fn rolled_over_window_is_not_shown_as_current() {
        let st = state(
            vec![
                w(WindowKind::Session, 98, -3),
                w(WindowKind::Weekly, 40, 100),
            ],
            ConnectionStatus::Connected,
            1,
        );
        let s = &build(&[st], now(), IV).sections[0];
        assert_eq!(s.bars[0].percent, None);
        assert_eq!(s.bars[0].level, Level::Unknown);
        assert_eq!(s.bars[0].detail, "reset passed, refreshing");
        assert_eq!(s.compact, "Claude Code  — · 40%");
    }

    #[test]
    fn problems_and_stale_data_are_visible() {
        let st = state(
            vec![w(WindowKind::Session, 35, 60)],
            ConnectionStatus::Offline,
            30,
        );
        let s = &build(&[st], now(), IV).sections[0];
        assert_eq!(s.problem, "Offline");
        assert!(s.stale);
        assert_eq!(s.updated, "Stale: updated 30 min ago");
        assert_eq!(s.bars[0].percent, Some(35), "last good values stay visible");
    }

    #[test]
    fn auth_problem_text_is_actionable() {
        let mut st = ProviderState::new(ProviderId::Claude);
        st.status = ConnectionStatus::NotLoggedIn;
        let s = &build(&[st], now(), IV).sections[0];
        assert!(s.problem.contains("claude"));
        assert!(s.bars.is_empty());
        assert_eq!(s.compact, "Claude Code  no data");
        assert_eq!(s.updated, "Never updated");
    }

    #[test]
    fn startup_state_is_not_an_error() {
        let s = &build(&[ProviderState::new(ProviderId::Claude)], now(), IV).sections[0];
        assert_eq!(s.problem, "");
    }

    #[test]
    fn no_providers_gives_no_sections() {
        assert!(build(&[], now(), IV).sections.is_empty());
    }

    #[test]
    fn activity_chips_reach_the_widget_section_and_default_to_none() {
        let st = state(
            vec![w(WindowKind::Session, 35, 244)],
            ConnectionStatus::Connected,
            1,
        );
        let plain = build(std::slice::from_ref(&st), now(), IV);
        assert!(plain.sections[0].chips.is_empty());
        assert_eq!(
            (
                plain.sections[0].activity_level,
                plain.sections[0].activity_busy
            ),
            (ActivityLevel::None, 0)
        );

        let view = ActivityView {
            chips: vec![Chip {
                level: ActivityLevel::Working,
                text: "2 working".into(),
            }],
            level: ActivityLevel::Working,
            busy: 2,
            problems: vec![],
        };
        let m = build_with_activity(
            &[st],
            &HashMap::from([(ProviderId::Claude, view)]),
            now(),
            IV,
        );
        let s = &m.sections[0];
        assert_eq!(s.chips[0].text, "2 working");
        assert_eq!(
            (s.activity_level, s.activity_busy),
            (ActivityLevel::Working, 2)
        );
        assert_eq!(
            s.compact, "Claude Code  35%",
            "compact text itself is unchanged; the dot is drawn by the UI"
        );
    }

    // ----- pace forecast line under each bar -----

    #[test]
    fn heavy_early_use_shows_when_the_limit_would_run_out() {
        let st = state(
            vec![w(WindowKind::Session, 35, 244)],
            ConnectionStatus::Connected,
            0,
        );
        let b = &build(&[st], now(), IV).sections[0].bars[0];
        assert_eq!(b.forecast, "→ full in ~1h 44m");
        assert_eq!(b.forecast_spoken, "Runs out in about 1h 44m");
        assert_eq!(b.forecast_level, Level::Critical);
    }

    #[test]
    fn steady_use_shows_the_projected_percent_and_warns_when_it_is_close() {
        // Weekly 34% with 100 h left: 40.5% of the week elapsed, so about 84% by the reset.
        let st = state(
            vec![w(WindowKind::Weekly, 34, 6000)],
            ConnectionStatus::Connected,
            0,
        );
        let b = &build(&[st], now(), IV).sections[0].bars[0];
        assert_eq!(b.forecast, "→ ~84%");
        assert_eq!(b.forecast_spoken, "Expected about 84% by the reset");
        assert_eq!(b.forecast_level, Level::Ok);
        // 40% used, same time left: about 99%, which is close enough to warn.
        let st = state(
            vec![w(WindowKind::Weekly, 40, 6000)],
            ConnectionStatus::Connected,
            0,
        );
        let b = &build(&[st], now(), IV).sections[0].bars[0];
        assert_eq!(b.forecast, "→ ~99%");
        assert_eq!(b.forecast_level, Level::Warn);
    }

    #[test]
    fn no_forecast_line_when_there_is_nothing_sound_to_say() {
        let empty =
            |st: ProviderState| build(&[st], now(), IV).sections[0].bars[0].forecast.clone();
        // Just opened.
        let fresh = state(
            vec![w(WindowKind::Session, 3, 295)],
            ConnectionStatus::Connected,
            0,
        );
        assert_eq!(empty(fresh), "");
        // Window rolled over: the value is not current, so no projection from it.
        let rolled = state(
            vec![w(WindowKind::Session, 98, -3)],
            ConnectionStatus::Connected,
            0,
        );
        assert_eq!(empty(rolled), "");
        // Limit already reached.
        let full = state(
            vec![w(WindowKind::Session, 100, 60)],
            ConnectionStatus::Connected,
            0,
        );
        assert_eq!(empty(full), "");
        // A window with an unknown length.
        let odd = state(
            vec![w(WindowKind::Named("3-day".into()), 40, 600)],
            ConnectionStatus::Connected,
            0,
        );
        assert_eq!(empty(odd), "");
    }

    #[test]
    fn stale_or_failing_data_is_not_extrapolated() {
        // 30 minutes old: the percentage no longer matches the clock, so a projection would mislead.
        let stale = state(
            vec![w(WindowKind::Session, 35, 244)],
            ConnectionStatus::Connected,
            30,
        );
        assert_eq!(build(&[stale], now(), IV).sections[0].bars[0].forecast, "");
        let offline = state(
            vec![w(WindowKind::Session, 35, 244)],
            ConnectionStatus::Offline,
            0,
        );
        assert_eq!(
            build(&[offline], now(), IV).sections[0].bars[0].forecast,
            ""
        );
    }

    #[test]
    fn narrow_wording_drops_resets_in_and_in_tilde() {
        let st = state(
            vec![
                w(WindowKind::Session, 35, 244),
                w(WindowKind::Weekly, 34, 6000),
            ],
            ConnectionStatus::Connected,
            1,
        );
        let s = &build(&[st], now(), IV).sections[0];
        assert_eq!(
            s.bars[0].detail, "resets in 4h 04m",
            "full wording unchanged"
        );
        assert_eq!(s.bars[0].detail_short, "4h 04m left");
        assert_eq!(s.bars[0].forecast, "→ full in ~1h 44m");
        assert_eq!(s.bars[0].forecast_short, "→ full 1h 44m");
    }

    #[test]
    fn narrow_wording_keeps_an_on_track_estimate_and_a_passed_reset() {
        let st = state(
            vec![w(WindowKind::Weekly, 34, 6000)],
            ConnectionStatus::Connected,
            1,
        );
        let b = &build(&[st], now(), IV).sections[0].bars[0];
        assert_eq!(
            b.forecast_short, b.forecast,
            "nothing to shorten in '→ ~84%'"
        );
        let st = state(
            vec![w(WindowKind::Session, 35, 0)],
            ConnectionStatus::Connected,
            1,
        );
        let b = &build(&[st], now(), IV).sections[0].bars[0];
        assert_eq!(b.detail, "reset passed, refreshing");
        assert_eq!(b.detail_short, b.detail);
        assert_eq!(b.forecast_short, "");
    }

    #[test]
    fn the_forecast_does_not_change_the_existing_detail_or_compact_text() {
        let st = state(
            vec![
                w(WindowKind::Session, 35, 244),
                w(WindowKind::Weekly, 34, 6000),
            ],
            ConnectionStatus::Connected,
            1,
        );
        let s = &build(&[st], now(), IV).sections[0];
        assert_eq!(s.bars[0].detail, "resets in 4h 04m");
        assert_eq!(s.compact, "Claude Code  35% · 34%");
    }

    // ----- the estimate drawn on the bar: a faded extension from the fill to the projected end -----

    #[test]
    fn the_bar_extends_to_the_projected_percent_or_to_full_when_it_runs_out() {
        let bar = |windows, age| {
            let st = state(windows, ConnectionStatus::Connected, age);
            build(&[st], now(), IV).sections[0].bars[0].clone()
        };
        // Runs out: the ghost reaches the end of the bar.
        let b = bar(vec![w(WindowKind::Session, 35, 244)], 0);
        assert_eq!((b.percent, b.projected_percent), (Some(35), Some(100)));
        // On track: it ends where the pace says the usage will be at the reset.
        let b = bar(vec![w(WindowKind::Weekly, 34, 6000)], 0);
        assert_eq!((b.percent, b.projected_percent), (Some(34), Some(84)));
        // Near the limit: still drawn to the projected end (the colour is the forecast level).
        let b = bar(vec![w(WindowKind::Weekly, 40, 6000)], 0);
        assert_eq!(b.projected_percent, Some(99));
        assert_eq!(b.forecast_level, Level::Warn);
    }

    #[test]
    fn the_projection_never_ends_before_the_current_fill_and_never_exceeds_the_bar() {
        for used in 0..100u32 {
            for left in [30, 90, 150, 244, 290] {
                let st = state(
                    vec![w(WindowKind::Session, used, left)],
                    ConnectionStatus::Connected,
                    0,
                );
                let b = &build(&[st], now(), IV).sections[0].bars[0];
                if let (Some(p), Some(end)) = (b.percent, b.projected_percent) {
                    assert!(
                        end >= p && end <= 100,
                        "{used}% with {left} min left: {p} -> {end}"
                    );
                }
            }
        }
    }

    #[test]
    fn no_extension_when_there_is_no_sound_estimate() {
        let none =
            |st: ProviderState| build(&[st], now(), IV).sections[0].bars[0].projected_percent;
        assert_eq!(
            none(state(
                vec![w(WindowKind::Session, 3, 295)],
                ConnectionStatus::Connected,
                0
            )),
            None,
            "too early"
        );
        assert_eq!(
            none(state(
                vec![w(WindowKind::Session, 98, -3)],
                ConnectionStatus::Connected,
                0
            )),
            None,
            "rolled over"
        );
        assert_eq!(
            none(state(
                vec![w(WindowKind::Session, 100, 60)],
                ConnectionStatus::Connected,
                0
            )),
            None,
            "full"
        );
        assert_eq!(
            none(state(
                vec![w(WindowKind::Named("3-day".into()), 40, 600)],
                ConnectionStatus::Connected,
                0
            )),
            None,
            "unknown length"
        );
        assert_eq!(
            none(state(
                vec![w(WindowKind::Session, 35, 244)],
                ConnectionStatus::Connected,
                30
            )),
            None,
            "stale"
        );
        assert_eq!(
            none(state(
                vec![w(WindowKind::Session, 35, 244)],
                ConnectionStatus::Offline,
                0
            )),
            None,
            "offline"
        );
    }

    #[test]
    fn a_close_during_an_update_is_not_the_user_hiding_the_widget() {
        assert!(close_request_is_a_user_choice(false));
        assert!(!close_request_is_a_user_choice(true));
    }

    fn with_credits(mut st: ProviderState, available: u32, in_hours: Option<i64>) -> ProviderState {
        st.snapshot.as_mut().unwrap().reset_credits = Some(aum_core::ResetCredits {
            available,
            next_expiry: in_hours.map(|h| now() + CD::hours(h)),
        });
        st
    }

    #[test]
    fn reset_credits_show_a_line_with_the_count_and_the_nearest_expiry() {
        let st = with_credits(state(vec![], ConnectionStatus::Connected, 1), 2, Some(51));
        let s = &build(&[st], now(), Duration::from_secs(300)).sections[0];
        assert_eq!(s.reset_credits, "2 free resets · next expires in 2d 3h");
    }

    #[test]
    fn one_credit_is_singular_and_a_missing_expiry_is_left_out() {
        let one = with_credits(state(vec![], ConnectionStatus::Connected, 1), 1, Some(5));
        assert_eq!(
            build(&[one], now(), Duration::from_secs(300)).sections[0].reset_credits,
            "1 free reset · expires in 5h 00m"
        );
        let none = with_credits(state(vec![], ConnectionStatus::Connected, 1), 3, None);
        assert_eq!(
            build(&[none], now(), Duration::from_secs(300)).sections[0].reset_credits,
            "3 free resets"
        );
    }

    #[test]
    fn no_line_without_credits_or_when_the_only_credit_has_expired() {
        let plain = state(vec![], ConnectionStatus::Connected, 1);
        assert_eq!(
            build(&[plain], now(), Duration::from_secs(300)).sections[0].reset_credits,
            ""
        );
        let expired = with_credits(state(vec![], ConnectionStatus::Connected, 1), 1, Some(-2));
        assert_eq!(
            build(&[expired], now(), Duration::from_secs(300)).sections[0].reset_credits,
            ""
        );
    }

    #[test]
    fn a_session_that_has_not_started_shows_zero_and_no_countdown() {
        let st = state(
            vec![
                UsageWindow::not_started(WindowKind::Session, Provenance::Official),
                w(WindowKind::Weekly, 34, 6000),
            ],
            ConnectionStatus::Connected,
            0,
        );
        let m = build(&[st], now(), IV);
        let b = &m.sections[0].bars[0];
        assert_eq!((b.percent, b.level), (Some(0), Level::Ok));
        assert_eq!(
            (&*b.detail, &*b.detail_short),
            ("not started", "not started")
        );
        assert_eq!((&*b.forecast, b.projected_percent), ("", None));
        assert_eq!(m.sections[0].compact, "Claude Code  0% · 34%");
    }
}
