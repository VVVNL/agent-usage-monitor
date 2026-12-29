# Architecture

```
crates/
  core        domain models, provenance, the Provider trait, the stateless pace forecast (`forecast`)   (no I/O)
  providers   Claude adapter (runs the CLI, parses /usage; `claude/activity.rs` parses `claude agents --json`
              and holds the WSL bridge) and Codex adapter (JSON-RPC over `codex app-server`: limits and
              reset credits); `runner.rs` finds the CLIs (process and Windows registry `PATH`, known
              folders, looked up again on every poll: D-004, D-009) and runs them with a timeout
                                                                 (spawns processes)
  collector   per-provider polling tasks, backoff, cache; a separate session-activity poller
              (`activity.rs`: fast while busy, slow when quiet)  (tokio)
  store       settings / cache / notified files, monitor placement (JSON, atomic writes)
  app         tray / menu bar + widget + settings UI             (Windows + macOS shell, tested logic; `diagnostics` builds the redacted bug-report text)
  platform    the only unsafe code, one module per OS: opacity, rounded corners, monitors,
              launch at login, notifications (Windows: Win32/registry/WinRT; macOS: AppKit/LaunchAgent/osascript)
  update      optional "is there a newer release?" check: GitHub release list via the system `curl`,
              version rules, throttling, remembered result; and the verified download of the installer
              (setup-installed Windows copies) or disk image (macOS apps in a writable folder): signed
              checksum list + SHA-256, Ed25519; `ready.rs` keeps a verified download on disk and proves it again before use (the
              app's `autoupdate.rs` decides when to download, ask and install); on macOS
              also `macos.rs` and `macos/swap.sh`, the helper that replaces the app bundle after the app quits. The pure
              logic is tested with a scripted `curl`, the helper with stand-in tools; the shell runs either only after
              the user confirms, or at start when automatic updates are on
  cli         `aum`, a headless runner
```

## Data flow

```
claude CLI --(providers::claude)--> ProviderSnapshot --(collector)--> watch channel --> UI thread
                                                                              |-> tray (view.rs)
                                                                              |-> widget (widget.rs)
                                                                              |-> alerts (notify.rs) -> toast
                                                                              |-> diagnostics.log (each new error once)
claude agents --json --(collector::activity)--> activity counts --> tray dot, widget chips, session alerts
```

- **One task per provider.** A provider that is slow, failing or panicking cannot affect another; each
  fetch has a hard timeout, and on timeout the CLI's whole process tree is killed.
- **Metrics carry provenance** (`Official`, `Measured`, `Estimated`). Only `Official` is produced today.
  Missing data stays missing: the UI shows "no data" or a dash, never a made-up value.
- **Stale handling.** The last good snapshot is kept through failures and flagged stale after two
  refresh intervals. A window whose reset time has passed is shown as "reset passed", not as current.
  A window with no reset time has not started: a current 0%, shown as "not started" (D-014).
- **No continuous repaint.** The UI updates on collector events plus one 60-second tick for countdowns;
  unchanged widget data does not repaint.

## Pure vs platform code

Everything that decides *what* to show or *when* to alert (`view`, `widget`, `notify`, `form`,
`store::place_widget`) is plain Rust with unit tests that run on any OS. `shell.rs` is the thin
Windows/macOS shell around it. OS differences live in `crates/platform` (behind identical function
signatures) and in a few `cfg` blocks in `shell.rs` (native window handle, menu bar title, activation
policy, folder opener).

## Adding a provider (for example Codex CLI)

1. Implement `aum_core::Provider` in a new module under `crates/providers`, with a parser that fails
   closed (unknown output becomes an error, never a guess) and fixtures under `tests/fixtures`.
2. Add a `ProviderId` variant and its settings/notification config.
3. Register it in `Backend::start` in `shell.rs`. The tray, widget and alerts iterate over
   providers already.

## Testing

`cargo test --workspace` runs on Linux, Windows and macOS (CI runs all three; the macOS job can be skipped
with `SKIP_MACOS`). GUI behaviour needs a real Windows session or Mac; the README lists what has been
verified and how.
