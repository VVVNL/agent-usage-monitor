# Roadmap

Every feature or function discussed, built or not. Unbuilt items stay here as notes; an item is marked
**Dropped** (never deleted) only when the owner says so. Decisions are in [DECISIONS.md](DECISIONS.md).
Last updated 2026-12-29. **Shelved** = parked on the owner's request, kept for later; **Dropped** = decided against.

| Item | Status | Notes |
|---|---|---|
| Claude Code and Codex usage in tray, menu bar and floating widget | Built | See README |
| Session activity ("working / needs input") with WSL bridge | Built | Claude Code only |
| Update notifications; Windows self-update (signed, installer copies only); macOS self-update (see below) | Built (0.11.3 Windows, 0.11.9 macOS) | docs/research/auto-update.md. Windows self-update has run for real across several releases |
| Two-gauge tray icon / macOS menu bar text, one per provider | Built (0.11.4) | |
| Pace estimate: text, then a faded extension on the bar | Built (0.11.5, 0.11.6) | Stateless; D-002 |
| Copy diagnostics (redacted report) | Built (0.11.5) | docs/PRIVACY.md |
| Fix: CLI not found after an update (stale `PATH`) | Built (0.11.7) | Registry `PATH` + Codex folder |
| Fix: "Show widget" switched off by an automatic update (installer closes the window, app saved it as hidden) | Built (2026-12-07, released in 0.11.11) | Close requests during an update no longer change the setting. Not yet seen across a real update |
| Show the Codex "rate limit reset" credits (count, nearest expiry) in the widget | Built (2026-12-10, released in 0.11.12) | A green line under the Codex section: `2 free resets · next expires in 2d 3h`; hidden when none or when the only one has expired. Read from `rateLimitResetCredits` in the existing `account/rateLimits/read` answer (no new request). Not in the menu, tooltip or compact mode; no alert before a credit expires (see the idea below). Nothing equivalent seen for Claude Code. Not yet seen in the live widget |
| Alert before a Codex reset credit expires | Idea, needs owner decision | Raised with the reset-credit line (0.11.12); not built |
| Log each new provider error message once to `diagnostics.log` (D-009) | Built (2026-12-10, released in 0.11.13) | So the "not found after an update" text survives a manual restart; logged again when the message changes or after the provider recovers |
| Fix: "Codex CLI not found" still shown after an automatic update until a manual restart (D-009, root cause D-010) | Built (2026-12-10, released in 0.11.14) | Cause found with the logged error: the installer passed RedirectionGuard to the relaunched app, which then could not follow the junctions in front of `codex.exe`. Installer now sets `RedirectionGuard=no`; reproduced and checked on Windows with a guarded parent process. Confirmed 2026-12-15 across a real update (0.11.14 -> 0.11.15): Codex loaded after the automatic restart |
| Widget resizable by the user: corner grip changes the width (180-500 px), saved in logical pixels so it follows the user across monitors; compact mode fixed; "Reset size" menu item | Built (released in 0.11.8) | D-006. Code and tests done; rendered at 160, 200, 250, 500 px and compact on Windows (snapshots); the drag itself and a DPI or monitor change are not yet tried on a live window. On macOS the same code runs (checked: compiles, lints, release smoke test) but the drag, shadow and rounded corners after a resize are unverified on a real Mac. Scalable text (size presets) is a separate idea, only if asked |
| Widget layout by width: 180 px minimum; short wording (`4h 04m left · → full 1h 44m`) under 224 px so the estimate always shares the reset-time line; Claude Code and Codex CLI side by side from 448 px (D-012) | Built, not yet released (2026-12-16) | Unit-tested; rendered and checked at 180-500 px on Windows; not yet seen live |
| Fix: other windows covering the always-on-top widget (Windows): re-raise every 1.5 s only when a topmost window covers it | Shelved (2026-12-04) | Owner shelved it because the bug has not shown up again. Finished and tested on branch `shelved/keep-widget-on-top` (D-005 there); not released. Revive by merging that branch (docs conflict only in CHANGELOG/DECISIONS) |
| macOS self-update: ask, then replace the app in place after checking the project's signature on the macOS checksum list and the image's SHA-256 | Built (released in 0.11.9; D-007) | Built: signed `SHA256SUMS-macos.txt.sig`, helper script that swaps the bundle by rename and restores the old app on failure; only for apps in a writable folder, not on a disk image or translocated. Unit tested with stand-in tools; the real-tool test (macOS smoke step 4b) passed on a macOS runner (on a test folder, not `/Applications`); not yet tried on a real Mac across two releases |
| Tray icon shows the weekly limit too: a strip under the session bar, per provider (a weekly-only provider is a plain full-height bar); macOS text `session|weekly%` | Built (2026-12-07; D-008, released in 0.11.9) | Owner chose option 8 of a mock-up. Seen on a real machine: weekly 100%, session 4%, icon green at 4%. Rendered with the real drawing code and unit tested; not yet seen on a live tray or menu bar. A "limit reached" alert at 100% is still unchecked |
| macOS "desktop mode": widget on the desktop layer behind windows, on every space (like the Weather widget) | Shelved (2026-12-01) | Owner asked to shelve it, not drop it. Notes if revived: small change in `aum-platform` (desktop window level, all spaces); behaviour unverified, needs a try on a real Mac. The WidgetKit row below is the heavier alternative |
| Native macOS WidgetKit widget | Idea | Swift extension, needs Apple team signing and an App Group; not live; large |
| Fix: read the new `/usage` wording (`25% used · 1h 14m of 5h · resets …`, `60% used · day 5 of 7 · resets …`) | Built (2026-12-24, released in 0.11.20) | Releases up to 0.11.19 reject it and show no Claude limits. Seen on Linux (WSL) with Claude Code 2.1.336, 2.1.353 and 2.1.355, so it does not follow the version there; the installed Windows app still read its limits the same day, and why is not known. Not yet seen in this wording: a model's weekly line |
| Fix: read a reset date with a year (`resets Jan 3, 2027, 6am`), printed when the reset is in the next year | Built (2026-12-29, released in 0.11.20) | Found by the release checklist's fixture comparison. Without it the weekly limit is missing in the last days of December |
| Fix: read a session that has not started (`Current session: 0% used`, no reset time) | Built (2026-12-29, for 0.11.20) | Shown as 0%, "not started", with no countdown (D-014). Seen in the Windows app's log on 2026-12-29 before the first use of the day. Without it the session is missing, and if no other line is readable there are no Claude limits at all |
| `status.json` and `aum status` for prompts, status bars, command palette | Idea, recommended next | Foundation for the PowerToys Command Palette extension (docs/research) |
| Smarter alerts: run-out-before-reset, per-provider thresholds, quiet hours, snooze | Idea | Builds on the stateless estimate |
| Settings export / import (shared settings only, not machine-specific ones) | Idea | For people using several computers |
| Shared-folder mode (opt-in; a folder the user already syncs): cross-computer history and activity | Idea, needs owner decision | Wanted only if cross-machine activity matters |
| Usage history / trend chart | Idea, lower value | Local-only history is weak for multi-computer use (see D-002) |
| Codex session activity via hooks | Idea | docs/research/session-activity.md |
| Per-source session labels (desktop / terminal / IDE) | Idea | Needs unsupported session files |
| Linux tray app | Idea | |
| More providers (e.g. Gemini CLI); several Claude profiles | Idea | Only with an official local way to read limits |
| Updates: optional automatic download of a new version, ask to install once downloaded, option to install a downloaded update at launch | Built (released in 0.11.19); not yet proven by a real two-release update | Builds on the existing daily check and self-update (D-001, D-007). Would change the promise that nothing is downloaded before the user confirms (docs/PRIVACY.md). Design: docs/superpowers/specs/2026-12-22-auto-update-design.md |
| Updates: delta downloads, rollback beyond "the old app stays if anything fails", Linux CLI update | Idea | Not planned; the Linux CLI (`aum`) has no update check at all |
| Code signing and notarization (Windows Authenticode; macOS Developer ID and notarization, which `scripts/macos-bundle.sh` already supports when the `MACOS_*` secrets are set) | Idea | docs/research/code-signing.md |
| Windows exe icon embedded in the program | Idea | Installer and shortcuts already use the icon |
| Widget: hide when idle, global hotkey, clock vs relative reset times | Idea | |
| Quieter polling (pause when locked or asleep) | Idea | |
| Weekly summary notification | Idea | |
| Telemetry, accounts, cloud sync, per-project cost from transcripts | Not planned | Against the local-first promise; not marked Dropped (no explicit owner decision) |
