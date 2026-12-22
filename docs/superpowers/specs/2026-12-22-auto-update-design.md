# Keep up to date automatically: design

Status: **approved** (2026-12-22).

## Intent
The owner wants the app to stay up to date with as little effort as possible.

## Goals
- One setting, **Keep up to date automatically**: check daily, download a new version in the background, ask to
  install it, and install it at the next start if it has not been installed yet.

## Non-goals
- Installing while the app is running without being asked.
- Updating portable Windows copies, macOS apps in folders the user cannot write to, or the Linux `aum` tool.
  These keep today's notification.
- Delta downloads, rollback beyond what the installer and swap script already do.

## Anti-goals
- Anything run that has not been verified against the project's signature immediately beforehand.
- An update that leaves the app restarting over and over.
- Startup waiting on the network.

## Approaches
- **A. One switch (chosen).** Simple; download and install at start cannot be chosen separately.
- **B. Separate switches** for check, download and install at start. More control, three settings, easy to
  half-enable and fall behind.
- Rejected: silent install while running (the widget would vanish and restart unannounced).

## Behaviour
**Setting.** Settings > Updates, off by default. Turning it on implies the daily check. Turning it off deletes
any downloaded update and leaves the daily-check setting as it was. It is shown disabled, with the reason,
where the app cannot replace itself. Beta releases follow the existing include-beta setting.

**Asking.** New and existing users are asked once: "Keep up to date automatically", "Just tell me" or "No".
Closing the window counts as "No" and changes nothing.

**Download.** After a check (daily or manual) finds a newer version, download and verify it in the background,
one at a time. A failure is logged to `diagnostics.log`, is not announced, and is retried at the next daily
check. A newer release replaces an older downloaded one.

**Ready.** Once per version, show "Version X is ready" with **Install now** and **Later**. The tray menu and
Settings keep offering "Install X" afterwards. Install now uses today's hand-over and restart.

**At start.** If a downloaded update is newer than the running version and the setting is on, verify it again
and install it before the widget appears. Show a short "Installing version X…" notice. No network is used.
If verification fails, delete the files and start normally.

**No loops.** Record the version before handing over. If the app later starts and is still older than that
version, do not install it automatically again (from the same or a later download of that version); tell the
user once and offer it by hand. A newer release starts afresh.

## Technical constraints and changes
- Today the app deletes `updates/` at every start, and `stage` removes the checksum list and signature after
  use. A downloaded update must instead keep the installer (or `.dmg`), `SHA256SUMS*.txt` and its `.sig`, so
  that start-up can check the **signature** again, not only a remembered hash. Anything else in `updates/`
  (and the macOS mount) is still cleared.
- The version to install is taken from the signed list's file name, not from `update.json`.
- The install-at-start step runs after the single-instance check, so a second launch cannot install.
- New settings and state fields are optional with safe defaults; older settings files load unchanged.
- `docs/PRIVACY.md` must stop saying that a check never downloads; README, INSTALL, ARCHITECTURE,
  TROUBLESHOOTING, CHANGELOG, DECISIONS (new entry) and ROADMAP need updating.

## Testing
Test first: choosing what to download; re-verification from disk (tampered installer, list or signature;
older or equal version); the loop guard; settings defaults and the one-time question; cleanup that keeps only
a valid download. A real update across two releases on Windows is the only proof of install-at-start; the
macOS path is untested on real hardware until someone tries it.

## Left to the builder
Wording and layout of the prompt and notice, module layout, and how the downloaded state is stored.
