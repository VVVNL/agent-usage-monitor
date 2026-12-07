//! Tray icon pixels, drawn in code so the icon can reflect usage live.
//! A vertical gauge for the session limit: the fill height is the usage, the colour is the level.
//! Under it a thin horizontal strip shows the weekly (longer) limit the same way, filling left to
//! right, so a used-up weekly limit is visible even while the session is nearly empty. With two
//! providers (Claude Code and Codex) the icon holds two narrower gauges side by side, the first
//! provider on the left, each with its own fill, colour, strip and staleness.
//! No text is rendered (illegible at 16-32 px); numbers live in the tooltip.

pub const SIZE: u32 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Ok,
    Warn,
    Critical,
    Unknown,
}

type Rgba = [u8; 4];

const FRAME: Rgba = [34, 34, 38, 255];
const EMPTY: Rgba = [78, 78, 86, 255];
const CLEAR: Rgba = [0, 0, 0, 0];

fn color(level: Level, stale: bool) -> Rgba {
    let c = match level {
        Level::Ok => [52, 199, 89, 255],
        Level::Warn => [255, 179, 0, 255],
        Level::Critical => [235, 64, 52, 255],
        Level::Unknown => EMPTY,
    };
    if stale && level != Level::Unknown {
        // Desaturate stale data toward grey so it never looks live.
        let g = ((c[0] as u16 + c[1] as u16 + c[2] as u16) / 3) as u8;
        return [
            (c[0] / 2) + g / 2,
            (c[1] / 2) + g / 2,
            (c[2] / 2) + g / 2,
            255,
        ];
    }
    c
}

/// A small dot in the top-right corner for session activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Badge {
    #[default]
    None,
    /// At least one session is working.
    Working,
    /// At least one session is waiting for the user.
    NeedsInput,
}

const BADGE_WORKING: Rgba = [10, 132, 255, 255];
const BADGE_ATTENTION: Rgba = [255, 159, 10, 255];

/// A limit shown in the weekly strip. A gauge without one has no strip at all and its bar uses the
/// strip's space too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limit {
    pub percent: u8,
    pub level: Level,
}

/// One provider's gauge: its usage, level and whether its data is stale or in error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gauge {
    /// `None` when there is no current value: the bar is drawn empty, never as 0% green.
    pub percent: Option<u8>,
    pub level: Level,
    pub stale: bool,
    /// The weekly (longer-term) limit for the strip under the bar; `None` leaves the strip empty.
    pub weekly: Option<Limit>,
}

/// Where one gauge is drawn: the session bar (x, then y range) and the weekly strip below it.
/// Every coordinate is even so a 2x downscale to 16 px stays crisp.
#[derive(Clone, Copy)]
struct Slot {
    x0: i32,
    x1: i32,
    bar_y0: i32,
    bar_y1: i32,
    strip_y0: i32,
    strip_y1: i32,
}

/// One gauge, centred.
const SINGLE: [Slot; 1] = [Slot {
    x0: 8,
    x1: 24,
    bar_y0: 4,
    bar_y1: 22,
    strip_y0: 24,
    strip_y1: 28,
}];

/// Two gauges side by side. The bars start at y = 8 (not 4) so the activity badge in the top-right
/// corner never covers one.
const SPLIT: [Slot; 2] = [
    Slot {
        x0: 6,
        x1: 14,
        bar_y0: 8,
        bar_y1: 22,
        strip_y0: 24,
        strip_y1: 28,
    },
    Slot {
        x0: 18,
        x1: 26,
        bar_y0: 8,
        bar_y1: 22,
        strip_y0: 24,
        strip_y1: 28,
    },
];

/// The icon for one gauge per provider (one gauge: the classic icon; two or more: the first two side by
/// side, left to right). Returns RGBA8 pixels, `SIZE` x `SIZE`.
pub fn render_gauges(gauges: &[Gauge], badge: Badge) -> Vec<u8> {
    let mut px = match gauges {
        [] => render_slots(&[Gauge::none()], &SINGLE),
        [g] => render_slots(&[*g], &SINGLE),
        [left, right, ..] => render_slots(&[*left, *right], &SPLIT),
    };
    draw_badge(&mut px, badge);
    px
}

impl Gauge {
    fn none() -> Self {
        Self {
            percent: None,
            level: Level::Unknown,
            stale: false,
            weekly: None,
        }
    }
}

/// Returns RGBA8 pixels, `SIZE` x `SIZE`.
pub fn render(percent: Option<u8>, level: Level, stale: bool) -> Vec<u8> {
    render_badged(percent, level, stale, Badge::None)
}

/// Like [`render`], with an activity badge. The dot sits in the free margin right of the gauge, and
/// its coordinates are even so the 16 px downscale stays crisp.
pub fn render_badged(percent: Option<u8>, level: Level, stale: bool, badge: Badge) -> Vec<u8> {
    render_gauges(
        &[Gauge {
            percent,
            level,
            stale,
            weekly: None,
        }],
        badge,
    )
}

fn draw_badge(px: &mut [u8], badge: Badge) {
    let color = match badge {
        Badge::None => return,
        Badge::Working => BADGE_WORKING,
        Badge::NeedsInput => BADGE_ATTENTION,
    };
    for y in 2..8i32 {
        for x in 24..30i32 {
            let (dx, dy) = (x as f32 + 0.5 - 27.0, y as f32 + 0.5 - 5.0);
            if dx * dx + dy * dy <= 9.5 {
                let i = ((y * SIZE as i32 + x) * 4) as usize;
                px[i..i + 4].copy_from_slice(&color);
            }
        }
    }
}

/// Is (x, y) inside the rounded frame (corner radius 6)?
fn in_frame(x: i32, y: i32) -> bool {
    let s = SIZE as i32;
    let (cx, cy) = (x.min(s - 1 - x), y.min(s - 1 - y));
    if cx < 6 && cy < 6 {
        let (dx, dy) = (6 - cx, 6 - cy);
        dx * dx + dy * dy <= 36
    } else {
        true
    }
}

/// Filled length in pixels for `percent` of a bar `len` long: rounded up so 1% is visible, then to an
/// even length so the 16 px downscale has no half-pixel row or column.
fn filled_len(percent: Option<u8>, len: i32) -> i32 {
    let filled = percent.map_or(0, |p| ((i32::from(p.min(100))) * len + 99) / 100);
    (((filled + 1) / 2) * 2).min(len)
}

fn render_slots(gauges: &[Gauge], slots: &[Slot]) -> Vec<u8> {
    let s = SIZE as i32;
    let mut px = vec![0u8; (SIZE * SIZE * 4) as usize];
    for y in 0..s {
        for x in 0..s {
            let mut c = if in_frame(x, y) { FRAME } else { CLEAR };
            if c != CLEAR {
                for (g, slot) in gauges.iter().zip(slots) {
                    if (slot.x0..slot.x1).contains(&x) {
                        // Only a limit with a weekly value gets a strip; otherwise the bar alone
                        // runs down to where the strip would end.
                        let bar_y1 = if g.weekly.is_some() {
                            slot.bar_y1
                        } else {
                            slot.strip_y1
                        };
                        if (slot.bar_y0..bar_y1).contains(&y) {
                            let filled = filled_len(g.percent, bar_y1 - slot.bar_y0);
                            c = if bar_y1 - y <= filled {
                                color(g.level, g.stale)
                            } else {
                                EMPTY
                            };
                        } else if g.weekly.is_some() && (slot.strip_y0..slot.strip_y1).contains(&y)
                        {
                            let filled = filled_len(g.weekly.map(|w| w.percent), slot.x1 - slot.x0);
                            c = match g.weekly {
                                Some(w) if x - slot.x0 < filled => color(w.level, g.stale),
                                _ => EMPTY,
                            };
                        }
                    }
                }
            }
            let i = ((y * s + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&c);
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(px: &[u8], x: u32, y: u32) -> Rgba {
        let i = ((y * SIZE + x) * 4) as usize;
        [px[i], px[i + 1], px[i + 2], px[i + 3]]
    }

    // Layout of one provider's slot (single icon): bar x 8..24, y 4..22 with a weekly strip x 8..24,
    // y 24..28 under it; without weekly data the bar alone uses the full height, y 4..28. Two
    // providers: bars x 6..14 and 18..26, y 8..22 (with strips y 24..28), or y 8..28 (bar only).

    #[test]
    fn buffer_size_is_correct() {
        assert_eq!(
            render(Some(50), Level::Ok, false).len(),
            (SIZE * SIZE * 4) as usize
        );
    }

    #[test]
    fn corners_are_transparent_and_frame_is_opaque() {
        let px = render(Some(50), Level::Ok, false);
        assert_eq!(at(&px, 0, 0)[3], 0);
        assert_eq!(at(&px, 16, 1), FRAME);
    }

    #[test]
    fn fill_height_tracks_percent() {
        let px = render(Some(50), Level::Ok, false);
        assert_eq!(at(&px, 16, 27), color(Level::Ok, false), "bottom is filled");
        assert_eq!(at(&px, 16, 5), EMPTY, "top is empty at 50%");
        let full = render(Some(100), Level::Critical, false);
        assert_eq!(at(&full, 16, 4), color(Level::Critical, false));
        let none = render(Some(0), Level::Ok, false);
        assert_eq!(at(&none, 16, 27), EMPTY);
    }

    #[test]
    fn one_percent_is_still_visible() {
        let px = render(Some(1), Level::Ok, false);
        assert_eq!(at(&px, 16, 27), color(Level::Ok, false));
    }

    #[test]
    fn unknown_and_stale_look_different_from_live() {
        let live = render(Some(80), Level::Warn, false);
        let stale = render(Some(80), Level::Warn, true);
        assert_ne!(live, stale);
        let unknown = render(None, Level::Unknown, false);
        assert_eq!(at(&unknown, 16, 27), EMPTY);
    }

    #[test]
    fn out_of_range_percent_does_not_panic() {
        let _ = render(Some(255), Level::Critical, false);
        let _ = render_gauges(
            &[Gauge {
                weekly: Some(Limit {
                    percent: 255,
                    level: Level::Critical,
                }),
                ..g(255, Level::Critical, false)
            }],
            Badge::None,
        );
    }

    #[test]
    fn badge_is_drawn_only_when_asked_and_does_not_touch_the_gauge() {
        let plain = render(Some(60), Level::Ok, false);
        assert_eq!(
            plain,
            render_badged(Some(60), Level::Ok, false, Badge::None)
        );
        let working = render_badged(Some(60), Level::Ok, false, Badge::Working);
        let attention = render_badged(Some(60), Level::Ok, false, Badge::NeedsInput);
        assert_eq!(at(&working, 27, 5), BADGE_WORKING);
        assert_eq!(at(&attention, 27, 5), BADGE_ATTENTION);
        assert_ne!(working, attention);
        // The gauge bar (x 8..24) is untouched by the badge (x 24..30).
        for y in 0..SIZE {
            for x in 0..24 {
                assert_eq!(at(&plain, x, y), at(&working, x, y), "({x},{y})");
            }
        }
        // And the dot is not a full square: its corner pixel is still frame colour.
        assert_eq!(at(&working, 24, 2), at(&plain, 24, 2));
    }

    // ----- one gauge per provider (left = first provider), each with a weekly strip below -----

    fn g(percent: u8, level: Level, stale: bool) -> Gauge {
        Gauge {
            percent: Some(percent),
            level,
            stale,
            weekly: None,
        }
    }

    fn with_weekly(mut gauge: Gauge, percent: u8, level: Level) -> Gauge {
        gauge.weekly = Some(Limit { percent, level });
        gauge
    }

    #[test]
    fn without_weekly_data_the_bar_alone_uses_the_full_height() {
        for badge in [Badge::None, Badge::Working, Badge::NeedsInput] {
            assert_eq!(
                render_gauges(&[g(60, Level::Warn, false)], badge),
                render_badged(Some(60), Level::Warn, false, badge)
            );
        }
        assert_eq!(
            render_gauges(&[], Badge::None),
            render_badged(None, Level::Unknown, false, Badge::None),
            "no gauges looks like no data"
        );
        // No strip and no gap: the bar runs from y 4 to y 28 and is filled from the bottom
        // (60% of 24 px is 14.4, rounded up to an even 16 px: y 12..28).
        let px = render(Some(60), Level::Warn, false);
        for y in 12..28 {
            assert_eq!(at(&px, 16, y), color(Level::Warn, false), "y={y}");
        }
        assert_eq!(at(&px, 16, 11), EMPTY);
        assert_eq!(at(&px, 16, 4), EMPTY);
        assert_eq!(at(&px, 7, 26), FRAME, "nothing is drawn beside the bar");
    }

    #[test]
    fn the_weekly_strip_fills_left_to_right_in_its_own_colour() {
        // The case this exists for: session 4% (green) while the weekly limit is used up (red).
        let blocked = with_weekly(g(4, Level::Ok, false), 100, Level::Critical);
        let px = render_gauges(&[blocked], Badge::None);
        assert_eq!(at(&px, 16, 21), color(Level::Ok, false), "session bar: 4%");
        assert_eq!(at(&px, 16, 18), EMPTY);
        for x in 8..24 {
            for y in 24..28 {
                assert_eq!(at(&px, x, y), color(Level::Critical, false), "({x},{y})");
            }
        }
        // Half full: the left half coloured, the right half empty.
        let half = with_weekly(g(4, Level::Ok, false), 50, Level::Ok);
        let px = render_gauges(&[half], Badge::None);
        assert_eq!(at(&px, 8, 26), color(Level::Ok, false));
        assert_eq!(at(&px, 15, 26), color(Level::Ok, false));
        assert_eq!(at(&px, 16, 26), EMPTY);
        assert_eq!(at(&px, 23, 26), EMPTY);
        // Between the bar and the strip is frame colour.
        assert_eq!(at(&px, 16, 23), FRAME);
    }

    #[test]
    fn one_percent_of_the_weekly_limit_is_still_visible() {
        let px = render_gauges(
            &[with_weekly(g(10, Level::Ok, false), 1, Level::Ok)],
            Badge::None,
        );
        assert_eq!(at(&px, 8, 26), color(Level::Ok, false));
        assert_eq!(at(&px, 9, 26), color(Level::Ok, false));
        assert_eq!(at(&px, 10, 26), EMPTY);
    }

    #[test]
    fn two_gauges_are_two_separate_bars_with_their_own_fill_and_colour() {
        let px = render_gauges(
            &[g(80, Level::Warn, false), g(20, Level::Ok, false)],
            Badge::None,
        );
        assert_eq!(px.len(), (SIZE * SIZE * 4) as usize);
        // Bottom row of each session bar: left is amber (80%), right is green (20%).
        assert_eq!(at(&px, 9, 27), color(Level::Warn, false));
        assert_eq!(at(&px, 22, 27), color(Level::Ok, false));
        // Higher up (about 50% of the bar): the 80% bar is still filled, the 20% bar is empty.
        assert_eq!(at(&px, 9, 18), color(Level::Warn, false));
        assert_eq!(at(&px, 22, 18), EMPTY);
        // The two bars are separated by frame colour, and the outer frame is intact.
        assert_eq!(at(&px, 16, 18), FRAME);
        assert_eq!(at(&px, 16, 1), FRAME);
        assert_eq!(at(&px, 0, 0)[3], 0, "corners stay transparent");
    }

    #[test]
    fn each_provider_has_its_own_weekly_strip() {
        let claude = with_weekly(g(4, Level::Ok, false), 100, Level::Critical);
        let codex = with_weekly(g(7, Level::Ok, false), 20, Level::Ok);
        let px = render_gauges(&[claude, codex], Badge::None);
        // Left strip (x 6..14) is full red; right strip (x 18..26) is a quarter green.
        for x in 6..14 {
            assert_eq!(at(&px, x, 26), color(Level::Critical, false), "left x={x}");
        }
        assert_eq!(at(&px, 18, 26), color(Level::Ok, false));
        assert_eq!(at(&px, 19, 26), color(Level::Ok, false));
        assert_eq!(at(&px, 20, 26), EMPTY);
        assert_eq!(at(&px, 25, 26), EMPTY);
        // The session bars are unaffected by the weekly values.
        assert_eq!(at(&px, 9, 21), color(Level::Ok, false));
        assert_eq!(at(&px, 9, 14), EMPTY);
    }

    #[test]
    fn a_provider_with_only_a_weekly_limit_gets_a_tall_bar_next_to_a_provider_with_a_strip() {
        // Claude: session bar + strip. Codex: only a weekly limit, so just a bar, full height.
        let claude = with_weekly(g(4, Level::Ok, false), 100, Level::Critical);
        let codex = g(7, Level::Ok, false);
        let px = render_gauges(&[claude, codex], Badge::None);
        // Left: bar ends at y 22, strip at y 24..28.
        assert_eq!(at(&px, 9, 21), color(Level::Ok, false));
        assert_eq!(at(&px, 9, 23), FRAME);
        assert_eq!(at(&px, 9, 26), color(Level::Critical, false));
        // Right: one continuous bar down to y 28, no strip, no gap.
        assert_eq!(at(&px, 22, 27), color(Level::Ok, false));
        assert_eq!(
            at(&px, 22, 23),
            EMPTY,
            "7% of 20 px is 2 px: the rest is empty"
        );
        assert_eq!(at(&px, 22, 8), EMPTY);
    }

    #[test]
    fn each_gauge_is_dimmed_only_for_its_own_staleness() {
        let live = with_weekly(g(50, Level::Ok, false), 50, Level::Ok);
        let stale = with_weekly(g(50, Level::Ok, true), 50, Level::Ok);
        let both_live = render_gauges(&[live, live], Badge::None);
        let right_stale = render_gauges(&[live, stale], Badge::None);
        assert_eq!(
            at(&both_live, 9, 21),
            at(&right_stale, 9, 21),
            "left unchanged"
        );
        assert_ne!(
            at(&both_live, 22, 21),
            at(&right_stale, 22, 21),
            "right dimmed"
        );
        assert_eq!(at(&right_stale, 22, 21), color(Level::Ok, true));
        // The strip is dimmed with its gauge.
        assert_eq!(at(&right_stale, 18, 26), color(Level::Ok, true));
        assert_eq!(at(&both_live, 18, 26), color(Level::Ok, false));
    }

    #[test]
    fn a_gauge_without_a_value_is_empty_not_zero_percent_green() {
        let none = Gauge {
            percent: None,
            level: Level::Unknown,
            stale: false,
            weekly: None,
        };
        let px = render_gauges(&[g(70, Level::Ok, false), none], Badge::None);
        assert_eq!(at(&px, 22, 27), EMPTY);
        assert_eq!(at(&px, 22, 22), EMPTY);
        assert_eq!(at(&px, 9, 27), color(Level::Ok, false));
    }

    #[test]
    fn one_percent_and_full_are_visible_in_each_gauge() {
        let px = render_gauges(
            &[g(1, Level::Ok, false), g(100, Level::Critical, false)],
            Badge::None,
        );
        assert_eq!(at(&px, 9, 27), color(Level::Ok, false), "1% still shows");
        assert_eq!(
            at(&px, 22, 8),
            color(Level::Critical, false),
            "100% reaches the top"
        );
    }

    #[test]
    fn the_badge_never_covers_a_gauge_in_split_mode() {
        let full = with_weekly(g(100, Level::Critical, false), 100, Level::Critical);
        let plain = render_gauges(&[full, full], Badge::None);
        let badged = render_gauges(&[full, full], Badge::NeedsInput);
        assert_eq!(at(&badged, 27, 5), BADGE_ATTENTION);
        // Every pixel the badge changed is outside both bars and both strips.
        for y in 0..SIZE {
            for x in 0..SIZE {
                if at(&plain, x, y) != at(&badged, x, y) {
                    let in_bar = (6..14).contains(&x) || (18..26).contains(&x);
                    assert!(
                        !(in_bar && (8..28).contains(&y)),
                        "badge touched a gauge at ({x},{y})"
                    );
                }
            }
        }
    }

    #[test]
    fn split_icon_stays_crisp_at_16_px() {
        // The tray often shows the 32 px image at 16 px (a 2x box filter). Every 2x2 block inside the
        // frame must therefore be one colour, or the bars and strips blur.
        let a = with_weekly(g(37, Level::Warn, false), 63, Level::Ok);
        let b = with_weekly(g(63, Level::Ok, true), 5, Level::Critical);
        for gauges in [vec![a, b], vec![a], vec![g(37, Level::Warn, false), a]] {
            let px = render_gauges(&gauges, Badge::Working);
            for by in 3..14 {
                for bx in 3..13 {
                    let (x, y) = (bx * 2, by * 2);
                    if x >= 24 && y < 8 {
                        continue; // the badge's round edge is deliberately not block-aligned
                    }
                    let c = at(&px, x, y);
                    for (dx, dy) in [(1, 0), (0, 1), (1, 1)] {
                        assert_eq!(at(&px, x + dx, y + dy), c, "block ({x},{y})");
                    }
                }
            }
        }
    }
}
