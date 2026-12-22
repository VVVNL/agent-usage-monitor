# Keep Up To Date Automatically: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One opt-in setting that downloads new versions in the background, asks to install them, and installs a
downloaded one at the next start.

**Architecture:** `aum-update` gains a `ready` module that keeps a verified download (file, signed list, signature)
on disk and re-proves it at start. Every decision (download? install at start? ask?) is a pure function in a new
`aum-app` module, `autoupdate`; `shell.rs` only wires them to the existing check, install window and hand-over.

**Tech Stack:** Rust 2024 workspace, Slint 1.18, tokio, `curl`, Ed25519.

**Spec:** `docs/superpowers/specs/2026-12-22-auto-update-design.md` (read it with this plan).

## Global Constraints

- Setting name: **Keep up to date automatically**. Off by default. Older settings and `update.json` files load unchanged.
- Nothing is run that was not verified against the project's signature immediately beforehand.
- Startup never waits on the network. No silent install while the app is running.
- No new dependencies. `unsafe` only in the platform crate. UK English in copy and docs.
- Commits: Conventional Commits on `feat/auto-update`, ending `Co-Authored-By: Claude Sonnet 5.6 <noreply@anthropic.com>`.
  No push, merge or tag without the owner's approval.
- Commands need `export PATH="$HOME/.cargo/bin:$PATH"` and `--offline`. Never `git add -A` (`.claude/` is untracked).

## Review Focus

1. A daily check finishing after an install attempt was recorded must not wipe the record (Task 3).
2. A downloaded pre-release after "include beta" is turned off is not installed (Task 4).
3. Installer removed or changed on disk (antivirus, partial copy): discard, start normally (Task 2).
4. Setting turned off while a download is running: the finished download is thrown away (Task 4).
5. A failed or interrupted download leaves the previous good download usable (Task 2).

---

### Task 1: Settings fields

**Files:** Modify `crates/store/src/lib.rs` (`UpdateSettings` and its doc comment, which says nothing is ever downloaded).

**Produces:** `UpdateSettings { auto: bool, auto_prompted: bool, .. }` (both default `false`);
`UpdateSettings::checks_daily(&self) -> bool` (`check_daily || auto`).

- [ ] Write failing tests: `automatic_updates_are_off_by_default_and_old_files_still_load` (a file with only
  `"update":{"check_daily":true,"prompted":true}` gives `auto == false`, `auto_prompted == false`, `check_daily`
  kept); `automatic_updates_imply_the_daily_check` (`auto: true, check_daily: false` → `checks_daily()` true,
  `check_daily` still false).
- [ ] `cargo test -p aum-store --offline automatic` → FAIL (no field `auto`).
- [ ] Add the fields and method; rerun → PASS.
- [ ] Commit `feat(store): settings for automatic updates`.

### Task 2: A downloaded update that survives a restart

**Files:** Create `crates/update/src/ready.rs`; modify `install.rs` (`stage` keeps the list and signature),
`sums.rs`, `lib.rs`.

**Consumes:** `stage`, `recheck`, `Staged`, `Sums`, `verify_signature`, `Target`.

**Produces:**
- `stage` leaves `dir/<setup_name>`, `dir/SHA256SUMS[-macos].txt` and `.sig` on success (same signature).
- `Sums::names(&self) -> impl Iterator<Item = &str>`
- `pub struct Ready { pub version: Version, pub staged: Staged }`
- `ready::INCOMING = "incoming"`, `ready::READY = "ready"` (folders under `updates/`)
- `ready::promote(updates: &Path) -> std::io::Result<()>` (incoming replaces ready)
- `ready::load(updates: &Path, target: Target, current: &Version, key: Option<[u8; 32]>) -> Result<Option<Ready>, InstallError>`
- `ready::clean(updates: &Path, keep_ready: bool)` (removes everything in `updates` except, optionally, `ready`)

`load`: no `ready` folder or no list → `Ok(None)`. Verify the signature, then find the one listed name for
`target` (`agent-usage-monitor-<v>-setup.exe` or `…-macos-universal.dmg`); the version comes from that name only.
`v <= current` → `Ok(None)`. Otherwise hash the file and compare; missing file or mismatch → `Err`.

- [ ] Write failing tests with `verify::testkeys` and a temp dir, one per case:
  `a_staged_update_loads_again` (version and hash match), `a_changed_installer_is_refused`,
  `a_missing_installer_is_refused`, `a_changed_list_is_refused`, `no_key_is_refused`,
  `an_older_or_equal_version_is_ignored` (`Ok(None)`), `nothing_downloaded_is_none`,
  `clean_keeps_only_the_ready_folder` (loose files and `incoming` go),
  `promote_replaces_the_older_download`, and in `install.rs`
  `stage_keeps_the_signed_list_for_later` and `a_failed_stage_leaves_no_list_or_installer`.
- [ ] `cargo test -p aum-update --offline` → FAIL (module missing).
- [ ] Implement; rerun → PASS.
- [ ] Commit `feat(update): keep a verified download and check it again from disk`.

### Task 3: What is remembered about attempts

**Files:** Modify `crates/update/src/state.rs`.

**Produces:** `UpdateState` fields, all `Option<String>` version text: `attempted`, `failure_told`,
`ready_announced`; `UpdateState::adopt_check(&mut self, checked: UpdateState)` which takes only `last_check`,
`etag`, `releases`, `last_error`.

- [ ] Write failing tests: `adopting_a_check_keeps_what_was_recorded_meanwhile` (`attempted`, `failure_told`,
  `ready_announced`, `announced` survive; the four check fields are replaced);
  `an_old_update_json_still_loads` (new fields `None`).
- [ ] Run → FAIL; implement; run → PASS.
- [ ] Commit `feat(update): remember install attempts`.

### Task 4: Decisions

**Files:** Create `crates/app/src/autoupdate.rs`; modify `crates/app/src/lib.rs`.

**Consumes:** Task 1 settings, Task 3 state, `Version`.

**Produces:**
```rust
pub struct StartPlan { pub install: bool, pub discard: bool, pub tell_failed: bool }
pub fn at_start(s: &UpdateSettings, can_install: bool, ready: Option<&Version>,
                state: &UpdateState, current: &Version) -> StartPlan;
pub fn should_download(s: &UpdateSettings, can_install: bool, busy: bool,
                       available: Option<&Version>, ready: Option<&Version>) -> bool;
pub fn keep_download(s: &UpdateSettings) -> bool;
pub fn should_announce_ready(state: &UpdateState, ready: &Version) -> bool;
pub enum Prompt { Automatic, CheckOnly }
pub enum Answer { Automatic, TellMe, No }
pub fn prompt_needed(s: &UpdateSettings, can_install: bool) -> Option<Prompt>;
pub fn apply_answer(s: &mut UpdateSettings, a: Answer);
```
Rules:
- `install`: `s.auto && can_install && ready > current`, `attempted != ready`, and not (`ready` is a
  pre-release and `!include_beta`).
- `discard`: `!s.auto`, or `ready <= current`.
- `tell_failed`: `attempted` parses to a version `> current` and `failure_told != attempted`.
- `should_download`: enabled, installable, not busy, `available > current` side already guaranteed by
  `UpdateState::available`, and `ready` is `None` or older than `available`.
- `prompt_needed`: installable and `!auto_prompted && !auto` → `Automatic`; not installable and `!prompted` →
  `CheckOnly`; otherwise `None`.
- `apply_answer`: always sets `prompted` and `auto_prompted`; `Automatic` sets `auto`; `TellMe` sets
  `check_daily`; `No` changes nothing else.

- [ ] Write one failing test per rule bullet, including `a_failed_version_is_not_retried_but_a_newer_one_is`,
  `a_beta_is_not_installed_once_betas_are_off`, `a_download_finishing_after_the_setting_is_off_is_dropped`.
- [ ] `cargo test -p aum-app --offline autoupdate` → FAIL; implement; → PASS.
- [ ] Commit `feat(app): decide when to download and install updates`.

### Task 5: Setting and one-time question

**Files:** Modify `crates/app/src/form.rs`, `ui/settings.slint`, `ui/update_prompt.slint`, `shell.rs`
(`to_slint_form`, `from_slint_form`, settings window, `maybe_prompt_for_updates`, `answer_update_prompt`,
`schedule_update_checks` callers and `auto_update_tick` use `checks_daily()`).

**Produces:** `Form.update_auto: bool`; Slint `SettingsForm.update-auto`, `in property <bool> can-self-install`;
`UpdatePromptWindow { in property <bool> offer-automatic; callback answered(int) }` (0 automatic, 1 tell me, 2 no).

- [ ] Write failing tests in `form.rs`: `switching_automatic_updates_answers_both_questions`
  (`prompted` and `auto_prompted` true) and that `check_daily` is untouched when `update_auto` goes off.
- [ ] Run → FAIL; implement field and `apply_to`; → PASS.
- [ ] Checkbox "Keep up to date automatically", disabled when `!can-self-install` with
  "This copy cannot replace itself, so it only tells you about new versions." Replace the help text that says
  nothing is downloaded without a click with: "Downloads new versions from GitHub, checks the project's
  signature, asks before installing, and installs at the next start if you choose Later."
- [ ] Prompt with `offer-automatic`: title "Keep Agent Usage Monitor up to date?", buttons
  "Keep up to date automatically" (primary), "Just tell me", "No"; the text says what is downloaded and that no
  usage data is sent. Without it: today's two buttons (yes → 1, no → 2). Closing the window → `No`.
- [ ] Turning the setting off calls `ready::clean(updates, false)` unless an install is in progress.
- [ ] `cargo test --workspace --offline` and `cargo clippy --workspace --all-targets --offline -- -D warnings` → clean.
- [ ] Commit `feat(app): setting and question for automatic updates`.

### Task 6: Download, ask, install at start

**Files:** Modify `crates/app/src/shell.rs`, `ui/update_install.slint`
(`in property <string> dismiss-text: "Not now"`), `crates/app/examples/widget_snapshot.rs` only if it breaks.

**Consumes:** Tasks 2-5.

Wiring (no new logic in `shell.rs`):
- `App` gains `ready: Option<Ready>`, `downloading: bool`.
- `update_done`: use `adopt_check`; then, if `should_download`, stage into `updates/incoming` on `rt`;
  on return: drop it if `!keep_download`, else `promote`, `ready::load`, `diag` any error (no notification).
- When `should_announce_ready`: open the install window with heading "Version X is ready", buttons
  "Install now" / "Later"; save `ready_announced`.
- Tray and Settings text with a ready update: "Install X".
- Manual "Install now": use `ready` if it matches, else download into `incoming` and promote. Replace the two
  `remove_dir_all(updates)` calls in `begin_install` / cancel with `ready::clean(updates, true)`.
- Every hand-over records `attempted` and saves `update.json` **first**, then `recheck`, then hands over.
- Startup: keep the macOS unmount; replace `remove_dir_all(updates)` with `ready::load` + `at_start` +
  `ready::clean(updates, !discard)` (a load error discards). When `install`: set `installing = true`, show
  the install window "Installing version X…", hand over and quit; do **not** show the widget, schedule checks
  or prompt. If the hand-over fails, carry on with a normal start.
- `tell_failed`: one toast "The update to X did not finish. You can install it from the tray menu.", then save
  `failure_told`.
- Where the app cannot self-install, none of this runs.

- [ ] Write a failing test for the tray text: `update_menu_text` takes `ready: Option<&Version>` and returns
  "Install 0.12.0" when set.
- [ ] Run → FAIL; implement the wiring; `cargo test --workspace --offline` → PASS.
- [ ] Clippy `-D warnings` on the host and `--target x86_64-pc-windows-gnu` → clean.
- [ ] Commit `feat(app): download updates in the background and install them at start`.

### Task 7: Documentation and real verification

**Files:** `docs/PRIVACY.md` (update check and "Installing an update"; `updates/` now persists), `README.md`,
`docs/INSTALL.md`, `docs/ARCHITECTURE.md`, `docs/TROUBLESHOOTING.md`, `docs/DECISIONS.md` (D-013: approach A,
B and silent install rejected, keep the signed list on disk, attempted-version guard), `docs/ROADMAP.md`,
`CHANGELOG.md` (Unreleased), `docs/RELEASE_CHECKLIST.md` (two-release update check).

- [ ] Update each file from the built behaviour, not from this plan.
- [ ] Run the docs-checker and code-reviewer agents on the branch; fix findings.
- [ ] Render or screenshot the settings, prompt and "ready" windows on Windows and check them.
- [ ] Commit `docs: automatic updates`.
- [ ] After the owner approves releases: publish N, then N+1; on a Windows install of N turn the setting on,
  choose Later, restart, and confirm N+1 installs and starts, and that `updates/` is empty afterwards. Record
  the result; macOS stays marked untested.
