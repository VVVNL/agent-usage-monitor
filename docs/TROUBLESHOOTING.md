# Troubleshooting

Open the settings folder from the tray menu (**Open settings folder**) to reach the files below.

| What you see | Why | What to do |
|---|---|---|
| No tray icon | Windows 11 hides new icons | Click the `^` arrow in the notification area and drag the icon out |
| **Not logged in** / sign-in alert | Claude Code is not signed in, or the login expired | Run `claude` in a terminal and sign in again. The app recovers by itself within one refresh |
| **Claude Code CLI not found** | `claude` is not on the PATH this app was started with (see the Codex row below: from 0.11.7 the current registry `PATH` is read too) | Settings > Claude Code > path, e.g. `C:\Users\you\.local\bin\claude.exe` |
| **Not available: …signed in with a claude.ai account** | You use an API key, which has no subscription limits | Sign in with a claude.ai account to see limits |
| **Error: could not parse provider output** or a ⚠ "unrecognised output" row | A Claude Code update, another operating system or a different time-zone or language setting changed the wording of `/usage` | Update Agent Usage Monitor. Until then the values that still parse are shown and nothing is guessed. The error quotes the first line it could not read (only a percentage, a reset time and a time zone), which is what to include in a bug report; or run `claude -p "/usage" --no-session-persistence` yourself and copy the `Current …` lines |
| Numbers marked **Stale** | The last refresh failed (offline, CLI error). Old values are kept on purpose | Check your network, press Refresh. Stale means older than two refresh intervals |
| "reset passed, refreshing" | A limit window rolled over since the last read | Waits for the next refresh; press Refresh to speed it up |
| "not started" at 0% | Nothing has been used in that limit window yet, so Claude Code gives no reset time | Expected: the countdown appears after the first use |
| Percentages differ from the Claude website by a point | Claude Code prints whole numbers; the website may round differently | Expected |
| No toast notifications | Focus Assist / Do Not Disturb, or notifications off for the app | Windows Settings > System > Notifications. Use Settings > Notifications > **Send a test notification**. Check `diagnostics.log` for `toast failed` |
| Toasts say "Windows PowerShell" | Portable mode has no registered app name | Use the installer, or ignore it |
| **Launch at login** does nothing | Disabled in Task Manager > Startup apps, or the exe moved | Re-enable it there; or toggle the setting off and on in Settings |
| Widget is off-screen | A monitor was unplugged | It returns to the main monitor on the next start. Or delete `widget_pos` in `settings.json` |
| Widget ignores the mouse | **Click-through** is on | Tray menu > Widget > uncheck **Click-through** |
| Widget hidden and you want it back | You closed it with × or Esc | Tray menu > **Show widget** |
| Windows says it blocked the app (SmartScreen) | Builds are not code-signed yet | **More info > Run anyway**; compare `SHA256SUMS.txt` |
| The app will not start | A damaged settings file is handled automatically; otherwise see `startup-error.txt` | Delete `settings.json` (it is recreated), then check `startup-error.txt` |

## Session activity

| What you see | Why | What to do |
|---|---|---|
| "Sessions: none running" but Claude is open | The session is in WSL (the desktop app runs them there) and the WSL bridge is off | Settings > Session activity > WSL distributions: enter the distribution (for example `Ubuntu`; `wsl -l -q` lists them) |
| "activity unavailable" | `claude agents --json` failed or its format changed | Update Claude Code and this app; run `claude agents --json` yourself to compare |
| "this Claude Code version has no `claude agents`" | An old Claude Code | Update Claude Code |
| WSL sessions missing though a distribution is named | The distribution is **stopped** (it is never started) or `claude` is somewhere unusual | Start it (open a WSL terminal), or set the path to `claude` inside WSL in Settings |
| "finished" never appears | The turn was shorter than the poll interval (15 s while busy, 60 s when quiet), or the session was already idle when the app started | Expected: finish is inferred between two polls |
| A count that includes old idle sessions | Idle terminals count as live sessions | They are hidden whenever something is working or waiting |
| Needs-input alert never fires | The alert switch is off (default) or the session was already waiting when the app started | Settings > Session activity |

## Codex CLI

| What you see | Why | What to do |
|---|---|---|
| **Codex CLI not found** (often right after an automatic update, gone after a manual restart) | Up to 0.11.13: the installer restarted the app with Windows' RedirectionGuard on, which hides `codex.exe` behind the Codex app's folder links (D-010 in docs/DECISIONS.md). Otherwise: `codex` is not on any `PATH` the app can see. The app reads your current `PATH` from the registry, looks in `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin` (the Codex desktop app) and looks again on every refresh | Update to 0.11.14 or later (the update *to* 0.11.14 may still show it once: restart the app by hand). If `diagnostics.log` says "started with RedirectionGuard enforced", restart the app from the Start menu. The error text says how many places were searched and which path was tried, and from 0.11.13 it is kept in `diagnostics.log`, so please include **Copy diagnostics** in a report. If it persists after a restart, set Settings > Codex CLI > path (`where codex` shows it; npm installs are `%APPDATA%\npm\codex.cmd`) |
| **Not logged in** for Codex | Codex is not signed in | Run `codex` and sign in with ChatGPT |
| **Not available: …ChatGPT account** | Codex uses an API key | Sign in with ChatGPT to get subscription limits |
| **Error: unexpected rate-limit response** | A Codex update changed `app-server` | Update Agent Usage Monitor; Codex's `app-server` is labelled experimental |
| "no rate-limit windows reported" | Codex answered with no limits (it can do that right after starting) | The app already retries once; press Refresh |

## macOS

To see what a failing start says, run the app from Terminal:
`"/Applications/Agent Usage Monitor.app/Contents/MacOS/agent-usage-monitor"`.

| What you see | Why | What to do |
|---|---|---|
| "cannot be opened because the developer cannot be verified" | The app is not notarized | Right-click the app > Open > Open (once). On recent macOS versions that choice may be missing: try to open it once, then System Settings > Privacy & Security > **Open Anyway** |
| It does not start, no window, no icon (**0.11.0**) | Fixed in 0.11.1. The single-instance lock used a relative file name, which resolved to `/` when started from Finder and failed with "file open or create error" | Install 0.11.1 or newer. The reason is also in `~/Library/Application Support/AgentUsageMonitor/startup-error.txt`; newer builds also show it as a notification |
| No menu bar item | Hidden behind the notch or by a menu bar manager | Make room, or use a tool that shows overflow items |
| **CLI not found** though `claude` works in Terminal | Finder-launched apps do not get your shell `PATH` | Set the path in Settings (`which claude` shows it) |
| Keychain prompt on first refresh | Claude Code reads its own login from the Keychain | Choose **Always Allow** for `claude` |
| Notifications say "Script Editor" | Notifications are sent through `osascript` | Expected; allow them in System Settings > Notifications |
| Widget corners are square (**0.11.2 and earlier**) | The rounded-corner call did not exist on macOS yet | Install a newer release |

## Update check

- **"the repository's releases are not publicly visible (HTTP 404)"**: the project's GitHub repository is
  private (or renamed). The check can only read public releases.
- **"GitHub is limiting requests from this network"**: unauthenticated GitHub requests are limited per IP
  address (60 an hour, shared by everyone behind one router). It tries again within a day; wait and retry.
- **"curl is not available"**: the check uses the system's `curl` (Windows 10 version 1803 and later, macOS).
  Without it the check is unavailable; look for new versions on the releases page instead.
- **No question appeared / want it again**: each question is asked once. Use Settings > Updates, or the tray
  menu's "Check for updates…". To be asked again, quit the app and remove `"prompted"` (copies that cannot
  update themselves) or `"auto_prompted"` (copies that can, with `"auto"` not `true`) from the `update` section of
  `settings.json`.
- Every failure is written to `diagnostics.log` ("update check failed: …"); `update.json` holds the last one.

### Installing an update (Windows and macOS)

The entry only says "install…" on a Windows copy installed with the setup program or a macOS app in a writable
folder, in a release that carries a signature. Otherwise it opens the release page. If the install window reports a problem, **nothing was
changed**; install from the release page by hand. What the messages mean:

| Message | Meaning |
|---|---|
| "no update signing key is built into this version" | This build cannot verify updates (it was built without the project key) |
| "the checksum list is not signed by the project's key" | The release's `SHA256SUMS.txt.sig` is missing, wrong or from another key. **Do not install it by hand without checking**; report it |
| "the downloaded installer does not match its published checksum" | The installer differs from the signed list: a damaged download or a replaced file; try again later, report if it persists |
| "download failed: …" | Network problem, `curl` missing, or the release has no such file |
| "redirected away from GitHub" | The download was sent to a host outside GitHub; refused |

Leftovers: downloads live in `updates\` (macOS: `updates/`) in the settings folder. At each start anything that is
not a verified, still wanted download is deleted.

### Automatic updates (Keep up to date automatically)

- **The box is greyed out**: this copy cannot replace itself (portable zip, disk image, Downloads folder, or no
  signing key built in).
- **"The update to X did not finish"**: an install was tried and the old version is still running. It is not tried
  again by itself; choose "Install X" in the tray menu or use the release page. The message can also appear if you
  start the app while the installer is still working.
- **Nothing is running after sign-in (Windows)**: if the installer was cancelled or failed during an install at
  start, the old version is not restarted. Start the app from the Start menu; it will say what happened.
- **A new version never becomes "ready"**: downloads that fail are only logged (`diagnostics.log`) and retried at
  the next daily check. To try at once, choose "Update available: X — install…" in the tray menu, or restart the app.
- **"could not put the download in place"** or **"could not use the download folder"**: another program, often a virus scanner, was holding the new installer. The
  app retries for a few seconds; with automatic updates on it keeps the download and tries again later.
- **A portable copy sharing the same settings folder** removes the installed copy's download when it starts; the
  installed copy downloads it again.

macOS: if the app closes and starts again as the old version, a notification at the next start says why. Typical
reasons: "could not copy the new version" (the app's folder is not writable: move the app to `/Applications` or
`~/Applications`, or update by hand), "the new version's code signature is not valid" or "the downloaded file's
checksum changed" (damaged download; try again). "Install…" does not appear when the app runs from the disk
image or from Downloads: drag it into `/Applications` and start it from there.

## Starting over

Quit from the tray menu, delete `%APPDATA%\AgentUsageMonitor`, start the app again.

## Checking what it does

The app only runs two commands, never through a shell:

```powershell
claude auth status
claude -p "/usage" --no-session-persistence --output-format text
```

Run them yourself to compare. If `claude -p "/usage"` shows no limits, neither will the app.

## Reporting a problem

Open an issue and paste the report from **Settings > Help > Copy diagnostics**: it holds the app, Claude Code
and Codex versions, what each provider says, the limit lines it could not read and the recent log lines,
with your home folder, user names and e-mail addresses removed (see
[docs/PRIVACY.md](PRIVACY.md#copy-diagnostics); read it before pasting). Add what you saw and your operating
system version. Do not paste `auth status` output; it contains your email.
