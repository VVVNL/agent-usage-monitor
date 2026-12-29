# Decisions

Short log of significant decisions with the reason. Newest last. Roadmap: [ROADMAP.md](ROADMAP.md).
D-005 (keep the widget on top) is recorded on the shelved branch `shelved/keep-widget-on-top`, not here.

- **D-001 Updates without an update server (2026-11).** GitHub Releases is the static host; CI signs
  `SHA256SUMS.txt` (Ed25519, secret `UPDATE_SIGNING_KEY`), the public key is compiled in; the app verifies
  the signature, then the installer's hash, before running it. Fails closed with no key. Alternatives: a
  hosted update server (cost, a new thing to secure), Authenticode only (no cert yet). Details:
  docs/research/auto-update.md, docs/RELEASE_CHECKLIST.md.
- **D-002 The pace estimate is stateless (2026-11).** It uses one reading plus the window's known length
  (session 5 h, weekly 7 d), no stored history. Reason: the owner uses several computers, so a per-machine
  history would be gappy and differ between them. Trade-off: an average-pace estimate, labelled as an
  estimate, hidden early in a window and for stale data.
- **D-003 The estimate is drawn on the bar as a faded extension, with short text (2026-11, option A).**
  Alternatives: a pace tick (shows time elapsed, not the end point), or both (busy on a 6 px bar). The text
  stays because small bars are hard to read on some screens.
- **D-004 Find CLIs through the live registry `PATH` on Windows (2026-12).** A process only has the `PATH` it
  inherited, which goes stale (login launch, installer relaunch). Reading the registry gives what a new
  program would get; a settings path still wins. Alternative: asking users to set a path (poor experience).
- **D-006 The widget is resizable in width only, stored in logical pixels (2026-12, option A).** A grip at the
  bottom-right corner changes the width (180-500 px; the minimum was 160 px until D-012); the height follows the content, and text does not scale.
  Stored as logical pixels so the widget keeps its apparent size across monitors with different scaling (the
  toolkit converts per monitor); one shared width, not one per display. Compact mode is fixed. Alternatives:
  size presets that scale text (a layout-wide scale factor; add only if people ask for larger text), or both. The original 160 px minimum was the narrowest width where the header buttons and the logged-out and error
  text still fit (checked in snapshots); at 140 px the close button is clipped.
- **D-007 macOS updates itself with a helper script and a separately signed checksum list (2026-12).** Same
  trust as Windows (Ed25519 over the release's checksum list, then the file's SHA-256), but the macOS list is a
  separate file with its own `.sig`, so Windows clients and releases are unchanged. The swap runs in a short
  `/bin/sh` script after the app quits (the running app cannot replace itself); it re-hashes the image, copies the
  new app next to the old one, verifies code signature, version and bundle id, and swaps by rename, restoring
  the old app on any failure. Only for apps in a writable folder, not on a disk image or translocated. No
  Developer ID or notarization yet (none of the `MACOS_*` signing secrets is set; the owner accepts the "unidentified developer" prompt for the pre-release
  stage). Alternatives: Sparkle (a second packaging and appcast system, needs hosting), a combined signed list
  (would change what Windows clients read), a `.app.zip` asset instead of the DMG (an extra release file).
- **D-008 The tray icon draws the weekly limit as a strip under the session bar (2026-12, option 8 of a mock-up).**
  The icon followed only the session limit, so a used-up weekly limit (blocking all use) looked green. Chosen: keep
  the session bar and add a thin horizontal strip per provider for the highest non-session limit, so both limits
  are always visible. Alternatives: show the worst limit once it is 90%+ (clearest alert, hides the session
  value), always the worst limit (loses the session signal), two vertical bars per provider (bars only 2 px wide
  at 16 px). A provider with no session window (or no weekly value) gets no strip and its bar uses the full height, so one
  limit is never drawn twice and there is no empty strip. All
  coordinates are even so the 16 px downscale stays crisp.
- **D-009 The CLI path is looked up on every poll, not once at start (2026-12).** After a self-update the relaunched
  app sometimes showed "Codex CLI not found" until restarted by hand (seen after the 2026-12-01 and 2026-12-07
  updates). The path was resolved once at start and a miss was kept (the bare name) for the life of the process.
  Chosen: `CliLocator` keeps the last hit while the file exists and searches again otherwise, so a miss costs one
  failed poll, not a restart. `%LOCALAPPDATA%` falls back to `<profile>\AppData\Local` when the variable is
  missing, and the "not found" error now lists what was searched (counts only, never the whole `PATH`). The exact
  reason the relaunched process missed the CLI is **not proven** (it was not reproduced); the retry removes the
  symptom whatever the reason, and the note will show it if it recurs. A user-set path is never searched.
  **Update 2026-12-07:** 0.11.10 still showed the error after an update with `PATH entries: 29, registry PATH
  entries: 28, LOCALAPPDATA` correct, so the lookup inputs were fine and the retry did not help in that process:
  either the lookup returned no file or the file was found but could not be started. The message now names the path
  tried and whether the file exists. Cause then still open (found later: D-010).
  **Update 2026-12-10:** the error text is now also logged once per new message (`diagnostics.log`), because a
  manual restart clears the error from the app and the cause could not be read afterwards. The 0.11.12 update
  relaunch was seen failing again; the text was not captured.
- **D-010 The installer does not pass Windows' RedirectionGuard to the app it relaunches (2026-12-10).** Root cause
  of D-009. Inno Setup 6 enables RedirectionGuard on its own process by default and, against its documentation,
  child processes inherit it ([fixed in Inno Setup 7](https://jrsoftware.org/files/is7-whatsnew.htm)). The app
  relaunched after a self-update therefore could not follow junctions made by a normal user. The Codex desktop app
  installs `codex.exe` behind two of them (`%LOCALAPPDATA%\Programs\OpenAI\Codex\bin` ->
  `~\.codex\packages\standalone\current` -> `releases\<version>`), so the file looked absent ("tried codex
  (file exists: no)" in `diagnostics.log`) until the app was started from Explorer. Verified on the owner's
  machine: the relaunched process had `EnforceRedirectionTrust` set, Explorer and a manual start did not; a
  process that turns the guard on cannot see `codex.exe`, and its child inherits the guard. Chosen:
  `RedirectionGuard=no` in the installer. It never runs elevated (`PrivilegesRequired=lowest`), so the guard
  protects no privilege boundary here. The app also logs at start when it runs under the guard. Alternatives:
  move to Inno Setup 7 (a major version change to the release build for one fix), relaunch through Explorer
  (an extra hop and a different parent on every update), or read the junction targets in the app (would not
  help `codex` itself, which inherits the guard and uses its own junctions). Takes effect from the first update
  *to* the release that carries it, because the new version's installer does the relaunch. D-009's per-poll
  lookup stays: it is cheap and covers a CLI installed while the app runs. **Confirmed 2026-12-15:** the owner
  updated 0.11.14 -> 0.11.15 on Windows and Codex loaded straight after the automatic restart, with no manual restart.
- **D-011 The pace estimate shares the reset-time line, worded with an arrow (2026-12-15).** Owner asked to merge
  the "~% by reset" line into "resets in …" and to replace the words with a symbol; mock-ups of four wordings
  (arrow, approx sign, trend arrow, short word) were shown and the arrow was chosen: `→ ~84%`, `→ full in ~1h 44m`.
  It is one character in Windows' and macOS's default fonts and the red colour already carries "bad". The merge
  needs about 195 px for the longest text. At first the estimate dropped to its own line below a bar width of
  200 px (widget about 224 px); D-012 removed that. Two texts in one row, because Slint text cannot change colour mid-string.
- **D-012 Reset time and estimate always share one line; narrow wording; two columns from 448 px (2026-12-16).**
  Owner wanted the estimate always on the reset-time line (0.11.17 raised the minimum width to 224 px to make
  room), then asked for a 180 px minimum with the estimate still on that line, and for Claude Code and Codex CLI
  to sit side by side on a wide widget. Chosen: (1) minimum width 180 px (`WIDGET_MIN_WIDTH`; saved widths are
  clamped, no migration); (2) under a widget width of 224 px (bar under 200 px) the line uses short wording:
  `4h 04m left · → full 1h 44m` instead of `resets in 4h 04m · → full in ~1h 44m` (`→ ~84%` and "reset passed,
  refreshing" are unchanged); mock-up options were an icon (`↻ 4h 04m`), "left", and "resets 4h 04m": "left"
  chosen because it needs no new glyph; (3) from 448 px (`WIDGET_TWO_COLUMN_MIN_WIDTH`) the providers are shown
  in one row: 12 + 200 + 17 (8 + 1 px divider + 8) + 200 + 12 = 441 px for two bars wide enough for the full
  wording, rounded up. Below 448 px they stack. Compact mode is always stacked. The header buttons move to the
  last (right-hand) column so they stay in the top-right corner. The widget picks the wording from its own width,
  not from the bar's: a bar reading its own width loops, because its text decides how wide it wants to be (the
  Slint compiler rejects it). Alternatives for the 180 px line: clip the text (hides the estimate), wrap (breaks
  "one line"), or keep 224 px (64 px wider than before, rejected by the owner). The 195 px for the longest full
  line is from the Windows renders in D-011; the short wording and the width rules are covered by unit tests, and
  renders of the Windows build at 180, 250, 447, 448 and 500 px were checked (2026-12-16); not yet seen live.
- **D-013 Optional "Keep up to date automatically" (2026-12-22).** Owner wants the app to stay current with little
  effort. Chosen: one opt-in switch that checks daily, downloads in the background, asks, and installs a waiting
  download at the next start; rejected: three separate switches (easy to half-enable) and silent install while
  running (the widget would vanish unannounced). The verified download keeps its signed checksum list and
  signature so the **signature**, not a remembered hash, is checked again before anything runs. The version comes
  from the signed file name only. An automatic install is recorded before it starts and not repeated, and does not
  start if the record cannot be written, so a bad release cannot loop. A release is a beta if GitHub flags it or
  its name does. A failed download waits for the next daily check. With the setting on, automatic checks no longer
  show the "available" notification: the "ready" window is the announcement, so a download that keeps failing
  shows only in the tray menu and Settings. A downloaded version that a later successful check no longer offers
  is deleted, so withdrawing a bad release stops it (limitation: with betas off, five newer betas would push the
  stable release off the list the app keeps, with the same effect). Folder renames are retried, because a virus
  scanner can hold a new installer briefly. Design: docs/superpowers/specs/2026-12-22-auto-update-design.md.
- **D-014 A window without a reset time is "not started", only at exactly 0% (2026-12-29).** Before the first use
  Claude Code prints `Current session: 0% used` and no reset time. `UsageWindow.resets_at` is therefore optional, and
  empty means "not started": a current 0%, no countdown, no pace estimate. Any other percentage without a reset time
  stays unrecognised, because there the time is missing rather than absent. Alternatives: invent a reset time five
  hours ahead (a made-up value), or leave the line out (the session disappears, and with it the icon's value). Codex
  is unchanged: a window without a reset time is still skipped and reported, as no such case has been seen there. A
  version before 0.11.20 cannot read a cache holding such a window; it sets the file aside and reads the limits again.
