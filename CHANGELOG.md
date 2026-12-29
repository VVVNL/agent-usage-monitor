# Changelog

All notable changes. Versions before 1.0 are betas.

## Unreleased

## 0.11.20

- **Fixed: no Claude limits with Claude Code's new `/usage` wording.** It now adds how far through the window you are
  (`25% used · 1h 14m of 5h · resets …`), which the app rejected as "could not parse provider output". Both wordings
  are read.
- **Fixed: a limit that resets in the new year was not read.** Claude Code then prints the year as well
  (`resets Jan 3, 2027, 6am`).
- **Fixed: a session that has not started was not read.** Claude Code then prints only `0% used`, with no reset time.
  It is shown as `0%`, "not started", and the "limit reset" alert still comes when a busy session ends this way.
  In `aum --json`, `resets_at` is then `null`.

## 0.11.19

- **Fixed: the update question and update windows could cut off their buttons.** They were sized as if their text
  never wrapped. Checked in renders of the Windows build; not yet seen live.

- **Keep up to date automatically (optional, off by default).** A new version is downloaded and verified in the
  background, then the app asks to install it; if you choose Later it is installed the next time the app starts.
  Existing users are asked once. Only for copies that can replace themselves (installed Windows, macOS app in a
  writable folder). Not yet proven by a real update between two releases, and untested on a Mac (D-013).

## 0.11.18

- **Two columns on a wide widget.** From 448 px wide, Claude Code and Codex CLI sit side by side in one row;
  narrower, they stack as before. The header buttons move to the right-hand column. Compact mode is unchanged.
- **The narrowest widget is 180 px again (was 224 px in 0.11.17), and the reset time and pace estimate still share
  one line.** Under 224 px wide the line is shortened to `4h 04m left · → full 1h 44m` (D-012). Checked in
  renders of the Windows build at 180, 250, 447, 448 and 500 px (dark and light); not yet seen live.

## 0.11.17

- **The pace estimate is always on the reset-time line.** It no longer drops to its own line on a narrow widget.
  To make room, the narrowest the widget can be is now 224 px (was 160 px); a saved narrower width is raised
  to 224 px (D-012).

## 0.11.16

- **Docs only.** Records that the Windows installer fix from 0.11.14 (D-010) was confirmed on a real update: Codex
  loaded straight after the automatic restart from 0.11.14 to 0.11.15. No change to the app.

## 0.11.15

- **The pace estimate is on the same line as the reset time.** `resets in 4h 04m · → ~84%` or
  `resets in 4h 04m · → full in ~1h 44m` (red), instead of a second line saying "by reset". Saves a row per bar
  at the default width. On a narrow widget (under about 224 px) the estimate keeps its own line below. Screen
  readers get the words ("Expected about 84% by the reset", "Runs out in about 1h 44m"). Checked on real renders
  of the Windows build in the dark and light themes at 250 px; not yet seen live.

## 0.11.14

- **Fixed (Windows): "Codex CLI not found" after an automatic update (root cause).** The installer (Inno Setup 6)
  passed Windows' RedirectionGuard on to the app it restarted, and that blocks the folder links the Codex app
  installs `codex.exe` behind, so the app could not see it until restarted by hand. The installer no longer
  does that (it never runs as administrator, so nothing is lost), and the app notes in `diagnostics.log` if it is
  ever started that way again. Fixed from the update *to* this version onwards (D-010).
- **Docs and website brought up to date with 0.11.13.** The website's widget picture now shows the pace estimate
  on the bars and Codex's free resets, mentions the resizable widget, the tray icon's weekly strip and installing
  updates from the app, and no longer says Codex is untried on Windows. README, roadmap and install, privacy,
  troubleshooting, architecture and release docs: released items marked as such, verification status updated
  (Windows self-update has run for real), stored files listed in full, duplicate "Updating" section removed,
  and the Linux `aum` tool correctly described as having no update check.

## 0.11.13

- **Provider errors are written to `diagnostics.log`.** Each new error message (for example the Codex "not found"
  text with the path it tried) is logged once, so it is still there after the app is restarted by hand. Needed
  to find why Codex is sometimes not found right after an automatic update (D-009).

## 0.11.12

- **The widget shows Codex's free limit resets.** When the account holds "rate limit reset" credits, a green line
  under the Codex section says how many and when the nearest one expires (`2 free resets · next expires in 2d 3h`).
  It is read from the answer Codex already gives for the limits (no extra request) and hidden when there are none
  or the only one has expired. Used credits are not counted. Menu, tooltip and compact mode are unchanged, and
  there is no alert before a credit expires yet.

## 0.11.11

- **Fixed (Windows): "Show widget" was switched off by an update.** The installer closes the app's windows while it
  replaces the program, and the app took that for you hiding the widget and saved it. A close during an update is
  now ignored for that setting.
- **Codex "not found" after an update: more detail.** The message now also names the exact path that was tried and
  whether a file exists there, to tell a failed lookup from a program that is found but cannot be started. The cause
  is still not found (see D-009).

## 0.11.10

- **Fixed (Windows): "Codex CLI not found" after an automatic update, until the app was restarted by hand.** The
  Codex and Claude Code programs were looked up once when the app started, and a miss was remembered. They are now
  looked up again on every refresh, so the error clears by itself. `%LOCALAPPDATA%` is derived from your profile
  folder when the relaunched process does not have it, and the "not found" message now says how many places were
  searched (to find the cause if it comes back). A path set in Settings is unchanged.

## 0.11.9

- **macOS self-update.** A macOS app in a writable folder (normally `/Applications`) now offers
  "Update available: X — install…" like the Windows installer copies. After you confirm, the app downloads the
  disk image, verifies the project's signature on the release's macOS checksum list and the image's SHA-256,
  quits, and a helper replaces the app, checks its code signature, version and bundle identifier, and starts the
  new version; if anything fails the old app stays and a notification at the next start says why. The release
  workflow now also signs `SHA256SUMS-macos.txt` (`SHA256SUMS-macos.txt.sig`, same key). Not offered when the app
  runs from the disk image or from Downloads. The app is still not notarized (no Apple signing secrets are set), so macOS may show its usual
  "unidentified developer" prompt. The swap is tested with stand-in tools; the real macOS tools
  (hdiutil, ditto, codesign) were exercised on a macOS CI runner (wrong checksum refused, good image swapped in,
  signature valid); not yet tried on a real Mac across two releases.
- **The tray icon shows the weekly limit too.** The tall bar is still the session limit; a thin strip under it,
  filling left to right, is the highest weekly limit. Before, a used-up weekly limit (100%) was invisible in the
  icon while the session was at 4% and still green. With Claude Code and Codex both on, each provider's bar has
  its own strip. A provider with no session limit (for example Codex with only a weekly limit) has no strip: it is just a
  tall bar, full height. The macOS menu bar text is now
  `session|weekly%` (for example `4|100%`, or `82|40% · 7%`). Tooltip, menu and widget are unchanged.

## 0.11.8

- **The widget can be resized.** Drag the grip in its bottom-right corner to change the width (160 to 500 px,
  default 250); the height still follows the content. The width is saved in logical pixels, so the widget keeps
  its apparent size when it moves to a monitor with different scaling. Compact mode stays fixed at 240 px and
  hides the grip. "Reset size" in the tray menu (Widget) restores 250 px. Text size does not change. Windows and macOS share the same code; the macOS build is compiled and lint-checked (both Apple targets) and re-applies its rounded corners and window shadow after a resize, but the drag has not been tried on a real Mac.

## 0.11.7

- **Fixed (Windows): "Codex CLI not found" after an update, although `codex` works in a terminal.** The app
  searched only the `PATH` it inherited when it started, which is stale when it was launched at login or
  relaunched by the installer (a self-update) before the CLI was installed. It now also reads the current
  user and machine `PATH` from the registry (variables expanded, searched after the process `PATH`) and
  looks in `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin`, where the Codex desktop app puts `codex.exe`. Applies to
  `claude` too. Seen on a real Windows machine: `codex.exe` was only on the user `PATH` in the registry.
  Not yet confirmed: that a stale inherited `PATH` after the 0.11.6 update was the cause on that machine
  (the fix works with a stale `PATH`, verified natively on Windows).

## 0.11.6

- **The pace estimate is drawn on the bar.** A faded extension runs from the fill to the expected end at the
  reset (to the end of the bar when the limit would be reached first), coloured by the estimate (green, amber
  from 85%, red). The text under the bar is shorter: `~84% by reset` / `Runs out in ~1h 44m` (it was
  `Pace estimate: ...`). Same hiding rules as before; compact mode unchanged; the bar's accessible
  description carries the text.

## 0.11.5

- **Pace estimate under each bar of the widget.** From a single reading (percentage and reset time) and the
  window's known length (session 5 h, weekly 7 d) the widget shows `Pace estimate: ~84% by reset` or, in red,
  `Pace estimate: runs out in ~1h 44m`. Stateless, so it reads the same on every computer for the same account;
  an estimate, labelled as one, and hidden early in a window, for stale or failing data, at 100%, or for windows
  of unknown length. New `aum_core::forecast` with tests.
- **Copy diagnostics** (Settings > Help): a redacted report (versions, provider status, unreadable limit lines,
  settings summary, recent log) copied to the clipboard on click, or saved as `diagnostics-report.txt` when
  there is no clipboard. No usage numbers, conversations, accounts or paths; see docs/PRIVACY.md. New
  `aum_app::diagnostics` and `aum_platform::copy_to_clipboard` (`clip.exe` as UTF-16 on Windows, `pbcopy` on macOS).

## 0.11.4

- **Tray icon and macOS menu bar show Claude Code and Codex separately.** With both providers enabled the
  icon holds two gauges side by side (Claude Code left, Codex right), each with its own fill, colour and
  stale dimming; one provider still gets the single wide gauge. A provider's gauge uses its session limit, or
  its highest current limit when it has no session window (Codex often reports only a weekly one). The macOS
  menu bar text separates the values too: `82% · 7%` (a dash where a provider has no current value).
  New pure code and tests in `icon.rs` (`render_gauges`) and `view.rs` (`TrayModel.gauges`).

## 0.11.3

- Rounded corners and an application icon on macOS; Windows installer and shortcuts use the new icon.
- Public update-signing key is now built in, so releases signed by CI can be installed from the app (Windows installer copies only). 0.11.3 is the first release carrying `SHA256SUMS.txt.sig`; it can only be updated *from*, so the first real in-app update is 0.11.3 to the next release.

- **Windows self-update (stage 2 of docs/research/auto-update.md).** A copy installed with the setup program
  offers "Update available: X — install…" in the tray menu and a button in Settings > Updates. After you
  confirm, the app downloads the signed checksum list, verifies its Ed25519 signature with the public key built
  into the program, downloads the installer, checks its SHA-256 against the signed list, hashes it again just
  before running it, runs it silently (no administrator rights, no reboot) and restarts. Nothing runs without
  your click and a failed check changes nothing. The portable zip and macOS still open the release page.
  **Fails closed:** with no key compiled in (`PUBLIC_KEY_B64` empty) or a release without
  `SHA256SUMS.txt.sig`, updates are announced, never installed. The release workflow signs the checksum list
  with the `UPDATE_SIGNING_KEY` secret; setup steps, trade-offs and rotation are in docs/RELEASE_CHECKLIST.md.
  The installer script gained a `/aumupdate=1` switch (start the new version afterwards).
- Fixed: `aum-platform` did not compile on its own for macOS (it relied on another crate enabling the Core
  Animation feature); it now declares it.
- Settings > Updates shows the update status and a Check now / Install / Open release page button.

- **macOS: rounded widget corners.** The widget's content layer is clipped to a rounded rectangle and the window
  background is made clear, so the corners match the Windows look (they were square). Needs a Mac to see.
- **Application icon** (macOS `AppIcon.icns`, Windows `app.ico` for the installer and shortcuts, `site/icon.png`):
  three gauge bars in the widget's colours on a dark rounded square. Generated by
  `packaging/icon/make_icons.py` (no third-party packages); the outputs are committed. The Windows program
  file itself still has no embedded icon.
- **Website:** the headline names both Claude Code and Codex; the Download button and the three steps follow
  the visitor's system (Windows, macOS, Linux, with tabs to switch and `?os=mac` to force one); the widget
  picture shows a Codex section like the real app. Status wording updated: a user saw the widget working on a
  real Mac, with Codex.

## 0.11.2 (beta)

- **Fixed: "limit lines in an unrecognised format" on a Mac.** Newer Claude Code prints reset times as
  `resets Nov 26 at 12:19am (Europe/London)` (with "at", no comma); the parser only knew the comma form.
  Both are read now, with the real Mac output added as a fixture (`text_mac_at_format.txt`). This is likely
  to affect any platform running a newer Claude Code, not only macOS.
- The "limit line(s) in an unrecognised format" error now quotes the first line it could not read (a limit
  line holds only a percentage, a reset time and a time zone), so a format difference on another OS or
  locale can be diagnosed from the error alone.

## 0.11.1 (beta)

- **Fixed: the macOS app did not start at all.** `single-instance` treats its name as a *file path* on macOS;
  our bare name resolved against `/` (the working directory of an app opened from Finder), which is not
  writable, so startup failed with "file open or create error". The lock is now an absolute path in the
  temporary folder, a lock that cannot be created no longer stops the app, and a startup failure on macOS
  now shows a notification as well as writing `startup-error.txt`. Found with the new
  `.github/workflows/macos-smoke.yml`, which installs a DMG on a real macOS runner and tries to start it.
- Docs: README and website now state exactly what runs where (Windows tested, macOS beta never run on a
  Mac, Linux `aum` only) and per provider (Claude Code supported; Codex CLI experimental, off by default,
  limits only). Install guide gains a Linux section; `OWNER` placeholders replaced with the real repository.
- **Project website** in `site/`: one short page for users (what the widget shows, explained on an annotated
  picture; three steps to get started; one paragraph on privacy), published to GitHub Pages by
  `.github/workflows/pages.yml`. Needs Pages set to "GitHub Actions".
- **Update notifications (stage 1 of docs/research/auto-update.md).** New `aum-update` crate and
  Settings > Updates. Off until you say yes: the app asks once, a few seconds after the first start
  (closing the window counts as no). Once a day, or on tray menu "Check for updates…", it lists the
  project's GitHub releases through the system `curl` (https only, ETag, no credentials, generic
  user agent), remembers the result in `update.json`, and shows "Update available: X" in the tray menu plus
  one notification. Choosing it opens the release page. Nothing is downloaded or installed. Beta
  (pre-release) versions are included by default until 1.0. Needs a public repository.
- Release workflow now builds every supported platform in parallel and publishes one release: Windows
  (installer, portable zip now also containing `aum.exe`), macOS (universal DMG)
  and a Linux x64 `aum` command-line archive. Can be run by hand as a dry run that publishes nothing.
- CI: every job has a timeout and a newer push cancels the older CI run. The macOS jobs run by default;
  set the repository variable `SKIP_MACOS=true` to skip them if macOS runners are unavailable.
- CI: GitHub Actions bumped to Node 24 releases (checkout v6, upload-artifact v6, download-artifact v7,
  action-gh-release v3) to clear the Node 20 deprecation warnings.
- **Compact toggle on the widget**: a chevron button next to Refresh switches between the full and
  compact widget (same setting as Widget → Compact mode in the tray menu, so the two stay in sync).
- **Fixed: widget position after plugging in or removing a display.** Windows moves the widget by
  itself when the monitor layout changes, and the app saved those forced moves over the position you
  had chosen, so it never went back to its spot when the display returned. The app now notices layout
  changes (resolution, scaling, monitors added or removed; checked every 2 s while the widget is
  visible), ignores the system's moves, puts the widget at your saved spot if it is reachable (the
  default corner if not, without forgetting the saved spot), and re-applies opacity and rounded
  corners. Not yet verified on a real second monitor, and macOS cannot list monitors in this code
  path, so it is unchanged there.

## 0.11.0 (beta)

- **Session activity** for Claude Code: the widget, tray menu and tray icon show sessions that are
  working, waiting for you (with the reason) and recently finished, from `claude agents --json`.
  Counts only; project folders and titles are never read into the program. Unknown statuses are never
  shown as idle, and a failed read drops the numbers instead of leaving them stale.
- **WSL bridge** (Windows): optionally also read the sessions running inside named WSL distributions,
  only those already running, never starting one.
- Alerts for "needs your input" and "finished" (off by default; several at once are one alert).
- Adaptive polling: 15 s while a session is busy, 60 s when quiet, with error backoff.
- Verified on a real machine: the native Windows `claude.exe` path with default settings.
- Compact widget is a little wider to fit the activity dot; wrapped hint texts in Settings no longer
  overlap the next section.
- **Refresh interval**: besides the 1/5/15/30 minute dropdown, Settings has a box to enter any whole
  number of minutes from 1 to 1440. The dropdown switches to "Custom" for other values, and the tray
  menu's interval submenu gets a "Custom: N min…" entry that opens Settings. A hand-edited value in
  `settings.json` (for example 90 seconds) is kept exactly unless you change the interval.
- Internal: the command runner keeps raw output bytes (for UTF-16 `wsl.exe` output).

## 0.10.0 (beta)

- **Codex CLI provider** (off by default): limits read from `codex app-server` (JSON-RPC), windows
  recognised by length, extra metered buckets labelled, signed-out and API-key accounts reported
  clearly, one retry when the first answer is empty. Built against Codex's published schema; **not yet
  run against a real Codex**.
- **macOS support** (menu bar item with the session percentage, widget, settings, notifications
  through `osascript`, launch at login through a LaunchAgent, universal app bundle and DMG script,
  CI jobs). Type-checked and unit-tested for the parts that run anywhere; **not yet run on a Mac**.
- CLI lookup now also searches the usual install locations, because apps started from Finder or at
  login do not inherit the terminal `PATH`.
- Settings window: Codex section, per-provider alert switch.
- The tray icon and menu bar text follow the busiest provider.
- `aum --codex` queries Codex from the command line.
- Internal: the Windows shim became the cross-platform `platform` crate; `tray_app.rs` became `shell.rs`.

## 0.9.0 (beta)

- **Settings window** (tray menu > Settings…): provider on/off, CLI path, refresh interval, launch at
  login, widget options, alert levels and switches, test notification.
- **Notifications**: alerts at 75% and 90% (adjustable), when a limit is reached, when it resets, and
  for sign-in or read errors. One alert per limit window per level, no repeats on every poll, no repeats
  after a restart, one-minute reset-time jitter ignored, error cooldown of six hours.
- **Launch at login** through the per-user Run key.
- **Installer** (per-user, no administrator rights) and portable zip, with SHA-256 checksums.
- Timeouts now kill the whole process tree of a hung CLI (a stray child process was left behind).
- Release binary reduced from 25 MB to 13 MB.
- Documentation: install guide, troubleshooting, privacy and security, architecture, release checklist.

## 0.2.0

- **Floating widget**: progress bars coloured by level, reset countdowns, compact mode, dark and
  light themes, adjustable opacity, always-on-top, click-through, drag to move, remembered position
  with multi-monitor fallback, keyboard shortcuts (Esc hides, R or F5 refreshes).
- Rendering switched to Slint's software renderer: about 23 MB working set when idle.

## 0.1.0

- Windows tray app for Claude Code limits: session, weekly and model-specific weekly windows with reset
  countdowns, stale and error states, cached values across restarts, manual refresh, refresh interval,
  single instance, clean quit.
- Provider-capability model with explicit provenance; strict `/usage` parser that fails closed.
