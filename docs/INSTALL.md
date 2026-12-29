# Installing Agent Usage Monitor

Windows 11 (64-bit) is the tested platform (Windows 10 should work but has not been tried). A macOS build (beta, seen running on a real Mac) and a
Linux command-line tool are also published; see their sections below. No developer tools needed.

## Before you start

Agent Usage Monitor reads your limits from **Claude Code itself**, so you need:

1. **Claude Code** installed, and
2. signed in with a **claude.ai account** (Pro, Max or Team). Run `claude` once in a terminal and
   follow the sign-in prompt if you have not already. API-key logins have no subscription limits.

## Option A: installer (recommended)

1. Download `agent-usage-monitor-<version>-setup.exe` from the
   [Releases](https://github.com/VVVNL/agent-usage-monitor/releases) page.
2. Run it. It installs for your user only (no administrator prompt) into
   `%LOCALAPPDATA%\Programs\AgentUsageMonitor`.
3. Optional: tick **Start when I sign in to Windows**.
4. Finish, and the app starts.

**"Windows protected your PC" (SmartScreen).** Releases are not code-signed yet, so Windows warns on
first run. Click **More info**, then **Run anyway**. You can compare the file with `SHA256SUMS.txt`
from the release page:

```powershell
Get-FileHash .\agent-usage-monitor-<version>-setup.exe -Algorithm SHA256
```

## Updating

Turn on **Settings > Updates > Check for new versions once a day** (or click **Check now**). A copy installed
with the setup program offers "Update available: X — install…"; confirm and it downloads, verifies and installs
the new version by itself. On macOS the same entry appears when the app is in a writable folder such as
`/Applications` (it replaces the app and starts it again; macOS may ask you to confirm it, as the app is not
notarized). The portable zip, an app running from the disk image or from Downloads, and any other copy open the
release page instead. See [PRIVACY.md](PRIVACY.md#installing-an-update-setup-installed-windows-copies-and-macos-apps)
for exactly what happens.

Or turn on **Settings > Updates > Keep up to date automatically** (off by default): new versions download by
themselves, you are asked to install, and a download you have not installed yet is installed the next time the app
starts. Not available for the portable zip and other copies that cannot replace themselves.

By hand: run the new installer over the old one (your settings are kept). Portable: replace the `.exe`.

## Option B: portable

Download `agent-usage-monitor-<version>-windows-x64-portable.zip`, unzip anywhere, and run
`agent-usage-monitor.exe`. Nothing is installed. (Toast notifications are attributed to
"Windows PowerShell" in portable mode; the installer registers the app's own name.)

## First run

- A gauge icon appears in the notification area (a tall bar for the session limit with a thin weekly strip under it; two side-by-side gauges once Codex is switched on: Claude Code on the left, Codex on the right). **Windows 11 hides new icons** under the `^`
  arrow: open it and drag the icon onto the taskbar to keep it visible.
- A small widget appears at the top-right of your main monitor. Drag it anywhere.
- Within about 30 seconds the tooltip and widget show your session and weekly limits.
- Right-click the tray icon for **Settings…**, refresh, widget options, and **Quit**.

## macOS (beta)

1. Download `agent-usage-monitor-<version>-macos-universal.dmg` from the Releases page, open it and
   drag **Agent Usage Monitor** to Applications.
2. The first launch is blocked as an unidentified developer (the app is not notarized yet): open
   **Applications**, **right-click the app > Open > Open**.
3. A gauge with the session percentage appears in the menu bar, with a thin strip under it for the weekly limit
   and text such as `4|100%` (session|weekly) beside it (no Dock icon). Click it for the menu.
4. Requirements: Claude Code (and/or Codex CLI) installed and signed in, macOS 11 or later.
   If the app says the CLI was not found, set its path in **Settings…**.
5. Notifications appear as coming from **Script Editor**; allow them when macOS asks.
6. Later versions can be installed from inside the app when it sits in `/Applications` (the prompt in step 2
   is only for the first install): see [Updating](#updating).

Settings live in `~/Library/Application Support/AgentUsageMonitor`. Uninstall: turn off
*Launch at login*, quit, delete the app and that folder.

## Linux (command-line tool only)

There is no Linux tray app yet. The `aum` tool prints the same limits in a terminal:

```bash
tar -xzf aum-<version>-linux-x64.tar.gz
./aum-<version>-linux-x64/aum            # Claude Code
./aum-<version>-linux-x64/aum --json     # machine-readable; "resets_at": null = not started
./aum-<version>-linux-x64/aum --codex    # Codex CLI (experimental)
./aum-<version>-linux-x64/aum --claude --codex   # both
```

`--claude-path <path>` and `--codex-path <path>` point it at a CLI that is not on your `PATH`; `aum --help`
lists the options. The Linux tool does not update itself: it never checks for new versions.

Compare the archive with `SHA256SUMS-linux.txt` (`sha256sum -c SHA256SUMS-linux.txt`). Tested with Claude
Code in WSL Ubuntu. The same tool is included as `aum.exe` in the Windows downloads.

## Codex CLI

Codex is off by default. Install Codex and sign in with your ChatGPT account (`codex`), then switch
on **Monitor Codex CLI** in Settings. API-key logins have no subscription limits and are reported as
not available.

## Uninstalling

- Installer: Windows **Settings > Apps > Installed apps > Agent Usage Monitor > Uninstall**.
  This also removes the sign-in startup entry.
- Portable: turn off **Launch at login** in Settings first, then delete the folder.
- Your settings and cached values are kept in `%APPDATA%\AgentUsageMonitor`. They contain no
  credentials. Delete that folder to remove them completely.

## Where things are stored

| File in `%APPDATA%\AgentUsageMonitor\config` | Contents |
|---|---|
| `settings.json` | your preferences and the widget position |
| `cache.json` | last known limits, shown (marked stale) right after a restart |
| `notified.json` | alerts already shown, so a restart never repeats them |
| `diagnostics.log` | our own status lines (started afresh once it passes 64 KB) (alert titles, failures, and each new provider error message such as "Codex CLI not found (… tried <path>)"); never credentials or conversation text |
| `update.json` | the update check's last result (after the first check, daily or by hand) |
| `startup-error.txt` | why the app could not start, if that ever happens |
| `diagnostics-report.txt` | the Copy diagnostics report, only when there was no clipboard |
| `updates\` | a downloaded update, with its signed checksum list, until it is installed |

On macOS the same files are in `~/Library/Application Support/AgentUsageMonitor`.
