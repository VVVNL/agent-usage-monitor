#!/bin/sh
# Replaces the installed app with the one inside a verified disk image.
#
# Started detached by the app, which then quits. Arguments (passed as arguments, never put into
# code):  1 app bundle to replace   2 disk image   3 its expected SHA-256   4 expected version
#         5 process id of the running app   6 private work folder   7 file for a failure reason
#
# On any failure the installed app is left as it was (or put back), started again, and the reason
# is written to the file in argument 7. See docs/research/auto-update.md.
#
# The AUM_* variables are test hooks and are only honoured when AUM_SWAP_TEST=1; otherwise the tools
# are always the system ones, whatever the environment says.
if [ "$AUM_SWAP_TEST" = 1 ]; then
  PATH="${AUM_TOOLS_PATH:-/usr/bin:/bin:/usr/sbin:/sbin}"
  PLISTBUDDY="${AUM_PLISTBUDDY:-/usr/libexec/PlistBuddy}"
  WAIT_TICKS="${AUM_WAIT_TICKS:-100}"
else
  PATH="/usr/bin:/bin:/usr/sbin:/sbin"
  PLISTBUDDY="/usr/libexec/PlistBuddy"
  WAIT_TICKS=100
fi
export PATH

APP="$1"; DMG="$2"; WANT_SHA="$3"; WANT_VER="$4"; PID="$5"; WORK="$6"; RESULT="$7"
PARENT=$(dirname "$APP")
NEW="$PARENT/.aum-update-new.app"
OLD="$PARENT/.aum-update-old.app"
MNT="$WORK/mnt"

unmount() {
  if [ -d "$MNT" ]; then
    hdiutil detach "$MNT" -quiet >/dev/null 2>&1 || hdiutil detach "$MNT" -force -quiet >/dev/null 2>&1
    rmdir "$MNT" 2>/dev/null
  fi
}

fail() {
  printf '%s\n' "$1" > "$RESULT"
  unmount
  rm -rf "$NEW"
  # The old app, if it is still in place, comes back.
  [ -d "$APP" ] && open "$APP"
  exit 1
}

# 1. Wait for the old app to quit (about 0.3 s per tick).
ticks=0
while kill -0 "$PID" 2>/dev/null; do
  ticks=$((ticks + 1))
  [ "$ticks" -gt "$WAIT_TICKS" ] && fail "the old version did not close"
  sleep 0.3
done

# 2. The image must still be exactly what was verified.
GOT=$(shasum -a 256 "$DMG" 2>/dev/null | cut -d' ' -f1)
[ -n "$GOT" ] && [ "$GOT" = "$WANT_SHA" ] || fail "the downloaded file's checksum changed before it was installed"

# 3. Copy the new app next to the old one (same volume, so the swap is a rename).
mkdir -p "$MNT" || fail "could not prepare a work folder"
hdiutil attach -nobrowse -readonly -noautoopen -quiet -mountpoint "$MNT" "$DMG" >/dev/null 2>&1 || fail "could not open the disk image"
SRC="$MNT/Agent Usage Monitor.app"
[ -d "$SRC" ] || fail "the disk image does not contain the app"
rm -rf "$NEW" "$OLD"
# A folder an earlier update could not delete (say, owned by another user) would make the renames
# below move the app *into* it; stop here instead.
[ ! -e "$NEW" ] && [ ! -e "$OLD" ] || fail "an earlier update left files behind next to the app; delete .aum-update-new.app and .aum-update-old.app there"
ditto "$SRC" "$NEW" || fail "could not copy the new version (is the folder writable?)"
unmount

# 4. Is it the app we expect?
codesign --verify --deep --strict "$NEW" >/dev/null 2>&1 || fail "the new version's code signature is not valid"
# PlistBuddy reads the file itself (`defaults` goes through a cache keyed by path, which can return the
# previous update's value).
plist() { "$PLISTBUDDY" -c "Print :$2" "$1/Contents/Info.plist" 2>/dev/null; }
VER=$(plist "$NEW" CFBundleShortVersionString)
[ "$VER" = "$WANT_VER" ] || fail "the new app has the wrong version ($VER, expected $WANT_VER)"
ID_NEW=$(plist "$NEW" CFBundleIdentifier)
ID_OLD=$(plist "$APP" CFBundleIdentifier)
[ -n "$ID_NEW" ] && [ "$ID_NEW" = "$ID_OLD" ] || fail "the disk image holds another app"

# 5. Swap, keeping the old app until the new one is in place.
# If the script is killed between the two renames (logout, shutdown), put the old app back.
trap '[ -d "$APP" ] || mv "$OLD" "$APP"' HUP INT TERM
mv "$APP" "$OLD" || fail "could not move the old version aside"
if ! mv "$NEW" "$APP"; then
  mv "$OLD" "$APP"
  fail "could not put the new version in place"
fi
trap - HUP INT TERM
open "$APP"
rm -rf "$OLD"
exit 0
