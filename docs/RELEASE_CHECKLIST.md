# Release checklist

Use for every release. Tick each box in the release PR.

## Before tagging

- [ ] All items under **Pending verification** in the README are done or consciously waived.
- [ ] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and
      `cargo test --workspace` pass locally and in CI (Linux, Windows and macOS).
- [ ] Version bumped in the root `Cargo.toml` (`[workspace.package]`) and `Cargo.lock` updated.
- [ ] `CHANGELOG.md` updated; breaking or visible changes called out.
- [ ] `python3 scripts/third_party.py` re-run; any new licence reviewed. Slint attribution still shown
      in Settings.
- [ ] Fixtures still match current Claude Code output: run `claude -p "/usage"` and compare with
      `tests/fixtures/claude/usage`. Check `claude --version` against the last tested version.

## Build and test the artifacts

- [ ] Optional dry run: Actions > Release > Run workflow. It builds everything and keeps the files as
      workflow artifacts without creating a release.
- [ ] Push the tag `vX.Y.Z` (the release workflow refuses a tag that differs from `Cargo.toml`).
      One workflow builds all platforms in parallel; a single `publish` job creates the release once
      every build succeeded (and creates nothing if any build failed).
- [ ] The workflow produced: setup `.exe`, portable `.zip` (app and `aum.exe`), `SHA256SUMS.txt`;
      `aum-<version>-linux-x64.tar.gz` (command-line tool only, no Linux tray app yet) and
      `SHA256SUMS-linux.txt`; and the macOS files listed below (unless `SKIP_MACOS=true`).
- [ ] On a **clean Windows 10 and Windows 11** machine or VM, with Claude Code installed and signed in:
  - [ ] Installer runs without administrator rights; SmartScreen path matches INSTALL.md.
  - [ ] Tray icon, widget and tooltip show real limits within 30 seconds.
  - [ ] Second launch does not create a second icon.
  - [ ] Settings window opens; Launch at login toggles the registry value and survives a reboot.
  - [ ] Send a test notification shows a toast named *Agent Usage Monitor*.
  - [ ] Drag the widget, restart, position restored; unplug/replace a monitor, widget returns on screen.
  - [ ] 150% and 200% display scaling: icon and widget crisp, nothing clipped.
  - [ ] Sign out of Claude (`claude /logout`): sign-in alert once; sign in: recovers.
  - [ ] Offline: values marked stale, no crash.
  - [ ] Idle for 30 minutes: CPU near 0 and memory stable in Task Manager.
  - [ ] Quit leaves no process and no ghost tray icon.
  - [ ] Uninstall removes the program and the startup entry.
- [ ] Portable zip runs from a path with spaces.
- [ ] `SHA256SUMS.txt` matches the downloaded files.

## macOS (beta: confirm on a real Mac)

- [ ] `SKIP_MACOS` is not set (see CI notes below), and the
      release workflow produced `agent-usage-monitor-<version>-macos-universal.dmg` and
      `SHA256SUMS-macos.txt` and `SHA256SUMS-macos.txt.sig` (unless the update signing secret is missing);
      `shasum -a 256 -c SHA256SUMS-macos.txt` passes next to the downloaded DMG.
- [ ] On Apple Silicon **and** an Intel Mac (or Rosetta): right-click > Open works; menu bar item shows
      real limits within 30 seconds; no Dock icon; widget placed top-right below the menu bar;
      Esc/R; opacity; always-on-top; test notification; launch at login survives a reboot; Quit leaves
      no process.
- [ ] Started from Finder (not Terminal), the app still finds `claude` (and `codex`).
- [ ] If notarization credentials are configured: `spctl -a -vv` accepts the app and the DMG.

## Codex

- [ ] With a real Codex CLI signed in with ChatGPT: `aum --codex` matches `/status` in Codex, the
      fixtures in `tests/fixtures/codex` are replaced with real redacted captures, and the tests pass.

## Publish

- [ ] Edit the GitHub release notes; mark pre-release for 0.x.
- [ ] Known limitations in the README are still accurate.
- [ ] Announce where users will look; link INSTALL.md and TROUBLESHOOTING.md.

## After release

- [ ] Watch for reports of a Claude Code update changing `/usage` wording; the parser is the most
      likely thing to break.
- [ ] Open the next milestone.

## CI notes

- The macOS CI and release jobs run by default. If macOS runners are unavailable on your plan, a macOS
  job that never gets a runner leaves the whole run queued and hard to cancel (force-cancel it from the
  run's menu or the API, `POST /repos/{owner}/{repo}/actions/runs/{id}/force-cancel`). Set the
  repository variable `SKIP_MACOS=true` (Settings > Secrets and variables > Actions > Variables) to
  skip them; releases then have no DMG.
- A release is only published by pushing a tag `vX.Y.Z`. Pushing commits to `main` runs CI only.
- Every job has a `timeout-minutes`, and `ci.yml` cancels an older run when a newer push arrives on the
  same branch. Neither helps a job still *waiting for a runner*, which only times out after 24 hours.

## Update signing key

Installed Windows copies and macOS apps update themselves only from a release whose checksum list is signed with
the project's Ed25519 key (`SHA256SUMS.txt.sig` for Windows and `SHA256SUMS-macos.txt.sig` for macOS, made by the
publish job of `release.yml` with the same key). The private key is the
GitHub secret `UPDATE_SIGNING_KEY`; the public key is compiled into the app (`PUBLIC_KEY_B64` in
`crates/update/src/lib.rs`). Without either, releases still publish, installed copies only announce them.

One-time setup, done for 0.11.3 (public key is in `PUBLIC_KEY_B64`; keep this section for rotation; the private key never goes into the repository or into a chat):

```bash
openssl genpkey -algorithm ed25519 -out update-signing.pem
openssl pkey -in update-signing.pem -pubout -outform DER | tail -c 32 | base64 -w0   # the public key
```

1. Repository Settings > Secrets and variables > Actions > New repository secret: name
   `UPDATE_SIGNING_KEY`, value the whole contents of `update-signing.pem` (including the BEGIN/END lines).
2. Put the printed base64 string in `PUBLIC_KEY_B64`, commit, release. Keep `update-signing.pem` in a password
   manager or offline; delete the local copy once stored.
3. After each release: the Releases page lists `SHA256SUMS.txt.sig` next to `SHA256SUMS.txt` and
   `SHA256SUMS-macos.txt.sig` next to `SHA256SUMS-macos.txt` (the publish job warns "Updates not signed" if the
   secret is missing; the macOS pair is absent when macOS was skipped).

Trade-off, stated plainly: the key lives in CI, so someone who controls the repository or its workflows can
sign a malicious installer. It protects against a tampered or swapped release file, not against a compromised
GitHub account. Moving signing to an offline key later only changes the release step, not the app.

**Rotating or losing the key.** Installed copies trust only the compiled-in public key. To rotate: ship a
release signed with the *old* key that contains the *new* public key, then switch the secret. If the key is
lost or leaked, installed copies cannot be updated automatically to a new key: publish a release and ask
users to install it by hand once (the app still announces it).

**Testing an update end to end** needs two real releases (the running one and a newer one), for example 0.11.3
installed and 0.11.4 published: run the setup of the older one, turn on Settings > Updates, click Check now,
Install, and confirm the new version is running (`Settings` shows it) and `updates\` is gone.
**Automatic updates** need the same two releases, with the older one containing the feature: install it, switch on
"Keep up to date automatically", wait for "Version X is ready", choose Later, quit and start the app again, and
confirm the new version is running, `updates\` holds nothing (it may only empty at the following start) and `diagnostics.log` shows no refusal. Also cancel
the installer window once and confirm the next start reports it and does not retry. Run the manual test too
(setting off): every copy's install path changed with this feature.
On macOS: put the older app in `/Applications`, turn on Settings > Updates, choose "Check for updates…" >
"install…", and confirm the new version starts, the menu bar item returns and `updates/` in the settings
folder is gone (see the README pending item for what else to look at).

## Website

The project page is the static site in `site/` (`index.html`, `404.html`; plain HTML and CSS, no build step,
no external requests, so it follows the same privacy promise as the app). `.github/workflows/pages.yml`
publishes it to GitHub Pages whenever `site/**` changes on `main`.

- **One-time setup:** repository Settings > Pages > Build and deployment > Source: **GitHub Actions**. The
  site appears at `https://<owner>.github.io/<repo>/` (for this project
  `https://vvvnl.github.io/agent-usage-monitor/`). GitHub Pages on a **private** repository needs a paid
  plan; on the free plan the repository must be **public**.
- **Per release:** check the claims on the page still match the README's verification status (macOS and
  Codex are described as beta; drop that only when the README's pending items for them are done), that new
  user-visible features are mentioned if they change what a user sees, the download
  notes (SmartScreen warning disappears once builds are signed), and the widget illustration still looks like
  the real widget.
- **Preview locally:** open `site/index.html` in a browser; nothing else is needed.
- The page is written for users, not as a copy of the README: what the widget shows (annotated picture),
  how to start, and one paragraph on privacy. Keep technical detail in the README and `docs/`.
- The widget on the page is an HTML/CSS illustration with example numbers, not a screenshot. Replace it with
  real screenshots only if they contain no personal data.
