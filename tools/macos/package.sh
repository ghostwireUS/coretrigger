#!/bin/sh
# Build the DMG people install from: target/macos/CoreTrigger-<version>-apple-silicon.dmg
#
#   tools/macos/package.sh
#
# Needs an Apple silicon Mac, Xcode's command line tools, Rust and Python 3. Signed ad hoc unless
# bundle.sh finds a signing identity, so macOS asks people to allow it the first time (docs/install.md).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
cd "$root"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
out="$root/target/macos"
mkdir -p "$out"

# Compilers write the paths of sources into the program. Leave this Mac's folders out of it. Rust's own
# are there too where its rust-src component is installed.
sysroot=$(rustc --print sysroot)
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$sysroot=/rust --remap-path-prefix=$root=/coretrigger"
export MACOSX_DEPLOYMENT_TARGET=13.0
cargo build --release --locked --bin coretrigger --target-dir target/dist
bin=target/dist/release/coretrigger

"$here/licenses.py" > "$out/THIRD-PARTY-LICENSES.txt"
CORETRIGGER_LICENSES="$out/THIRD-PARTY-LICENSES.txt" "$here/bundle.sh" "$root/$bin" >/dev/null
app="$out/CoreTrigger.app"
if grep -rqaF "$HOME" "$app"; then
    echo "the app contains the path of your home folder; not packaging it:" >&2
    grep -rlaF "$HOME" "$app" >&2
    grep -rhaoE "$HOME[A-Za-z0-9_./@+-]*" "$app" | sort -u | head -5 >&2
    exit 1
fi
codesign --verify --deep --strict "$app"

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp -R "$app" "$stage/"
ln -s /Applications "$stage/Applications"
cp "$here/READ-ME-FIRST.txt" "$stage/Read me first.txt"
dmg="$out/CoreTrigger-$version-apple-silicon.dmg"
rm -f "$dmg"
hdiutil create -quiet -volname "CoreTrigger" -srcfolder "$stage" -fs HFS+ -format UDZO "$dmg"
hdiutil verify -quiet "$dmg"
(cd "$out" && shasum -a 256 "$(basename "$dmg")" > "$(basename "$dmg").sha256")
echo "$dmg"
