#!/bin/sh
# Build CoreTrigger.app (release, signed; see bundle.sh) and copy it to /Applications, or to the
# folder given. Opening the app starts `coretrigger run`; quit it from its menu bar item, with
# ⌃⌥⌘Q, or with tools/macos/stop.sh. Its log is ~/Library/Logs/CoreTrigger.log.
#
#   tools/macos/install.sh [destination folder]      (default: /Applications)
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
dest=${1:-/Applications}
(cd "$root" && cargo build --release)
app=$("$here/bundle.sh" "$root/target/release/coretrigger")
if pgrep -x coretrigger >/dev/null; then
    echo "coretrigger is running; quit it first (⌃⌥⌘Q)" >&2
    exit 1
fi
rm -rf "$dest/CoreTrigger.app"
cp -R "$app" "$dest/CoreTrigger.app"
echo "installed $dest/CoreTrigger.app"
