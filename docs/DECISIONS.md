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
  bottom-right corner changes the width (160-500 px); the height follows the content, and text does not scale.
  Stored as logical pixels so the widget keeps its apparent size across monitors with different scaling (the
  toolkit converts per monitor); one shared width, not one per display. Compact mode is fixed. Alternatives:
  size presets that scale text (a layout-wide scale factor; add only if people ask for larger text), or both. The 160 px minimum is the narrowest width where the header buttons and the logged-out and error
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
  tried and whether the file exists. Cause still open.
  **Update 2026-12-10:** the error text is now also logged once per new message (`diagnostics.log`), because a
  manual restart clears the error from the app and the cause could not be read afterwards. The 0.11.12 update
  relaunch was seen failing again; the text was not captured.
