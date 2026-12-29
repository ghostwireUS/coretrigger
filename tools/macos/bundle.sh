#!/bin/sh
# Package a coretrigger binary as target/macos/CoreTrigger.app and sign it.
#
#   tools/macos/bundle.sh [path/to/coretrigger]     (default: target/release/coretrigger)
#
# macOS grants the camera per app and remembers the grant by the app's code signature. An
# ad-hoc signature changes with every build, so macOS may ask again after each rebuild; a
# fixed signing identity keeps the grant. The identity is $CORETRIGGER_SIGN_IDENTITY, default
# "coretrigger_macos_dev" (a self-signed Code Signing certificate made in Keychain Access); without it
# the app is signed ad hoc, with a warning. Prints the app's path.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
bin=${1:-"$root/target/release/coretrigger"}
identity=${CORETRIGGER_SIGN_IDENTITY:-coretrigger_macos_dev}
[ -x "$bin" ] || { echo "no binary at $bin; build it first (cargo build --release)" >&2; exit 1; }

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
# macOS wants plain numbers here: 0.2.0, not 0.2.0-beta.1.
version=${version%%-*}
app="$root/target/macos/CoreTrigger.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
sed "s/@VERSION@/$version/g" "$here/CoreTrigger-Info.plist" > "$app/Contents/Info.plist"
# The icon is drawn by make-icon.swift; rerun that to change it.
cp "$here/AppIcon.icns" "$app/Contents/Resources/AppIcon.icns"
# Replace the binary rather than overwrite it: a copy over the file a running CoreTrigger.app was
# started from rewrites its pages under it, and macOS kills it for an invalid code signature.
# A new file leaves the running one its own.
rm -f "$app/Contents/MacOS/coretrigger"
cp "$bin" "$app/Contents/MacOS/coretrigger"

# The settings window: an app of its own, which the driver opens (src/ui.rs).
settings="$app/Contents/Helpers/CoreTrigger Settings.app"
mkdir -p "$settings/Contents/MacOS" "$settings/Contents/Resources"
sed "s/@VERSION@/$version/g" "$here/settings/Info.plist" > "$settings/Contents/Info.plist"
cp "$here/AppIcon.icns" "$settings/Contents/Resources/AppIcon.icns"
rm -f "$settings/Contents/MacOS/settings"
xcrun swiftc -O -swift-version 5 -file-prefix-map "$root=/coretrigger" -parse-as-library -target "$(uname -m)-apple-macos13.0" \
    -o "$settings/Contents/MacOS/settings" "$here"/settings/*.swift

# What is inside comes with its licences.
cp "$root/LICENSE" "$app/Contents/Resources/LICENSE.txt"
rm -f "$app/Contents/Resources/THIRD-PARTY-LICENSES.txt"
[ -z "${CORETRIGGER_LICENSES:-}" ] || cp "$CORETRIGGER_LICENSES" "$app/Contents/Resources/THIRD-PARTY-LICENSES.txt"

# Self-signed certificates are not "valid" (untrusted) but sign fine, so look them up in the
# full list rather than with -v.
if security find-identity -p codesigning | grep -q "\"$identity\""; then
    codesign --force --sign "$identity" "$settings" 2>/dev/null
    codesign --force --sign "$identity" "$app" 2>/dev/null
else
    echo "warning: no code-signing identity \"$identity\"; signing ad hoc (the camera grant may not survive rebuilds)" >&2
    codesign --force --sign - "$settings" 2>/dev/null
    codesign --force --sign - "$app" 2>/dev/null
fi
echo "$app"
