# Decisions

Short log of significant decisions with the reason. Newest last. Roadmap: [ROADMAP.md](ROADMAP.md).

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
- **D-005 Re-assert "always on top" on a timer, only when covered (2026-12).** Windows orders topmost windows
  among themselves, so asking once is not enough. Every 1.5 s the app reads the window stack and raises the
  widget (no focus) if a visible, non-cloaked topmost window overlaps it or the flag is lost; the taskbar and
  the app's own windows are never fought. Alternatives: raise on every tick regardless (flickers and fights
  other apps), or a window hook on z-order changes (more unsafe code for the same effect).
- **D-006 The widget is resizable in width only, stored in logical pixels (2026-12, option A).** A grip at the
  bottom-right corner changes the width (160-500 px); the height follows the content, and text does not scale.
  Stored as logical pixels so the widget keeps its apparent size across monitors with different scaling (the
  toolkit converts per monitor); one shared width, not one per display. Compact mode is fixed. Alternatives:
  size presets that scale text (a layout-wide scale factor; add only if people ask for larger text), or both. The 160 px minimum is the narrowest width where the header buttons and the logged-out and error
  text still fit (checked in snapshots); at 140 px the close button is clipped.
