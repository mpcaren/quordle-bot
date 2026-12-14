#!/bin/bash
# From the source tree, run "bash macos/build.command" on macOS.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "$(uname -s)" != Darwin ]]; then
    echo "Run this build on macOS with Apple command line tools and Rust installed." >&2
    exit 1
fi

if [[ -f "$HOME/.cargo/env" ]]; then
    source "$HOME/.cargo/env"
fi
command -v rustup >/dev/null || { echo "Install Rust via rustup first." >&2; exit 1; }
export SDKROOT="$(xcrun --sdk macosx --show-sdk-path)"
export MACOSX_DEPLOYMENT_TARGET=12.0
export CARGO_TARGET_DIR="$PWD/target"
# Keep dependencies quick to compile on a laptop. The solver stays at level 3.
export CARGO_PROFILE_RELEASE_OPT_LEVEL=1
arm=aarch64-apple-darwin
intel=x86_64-apple-darwin
host="$(rustc -vV | awk '/^host:/ {print $2}')"
case "${1:-universal}" in
    universal) targets=("$arm" "$intel") ;;
    native) targets=("$host") ;;
    *) echo "Expected native or universal" >&2; exit 1 ;;
esac
rustup target add "${targets[@]}"
cargo test --locked --release --target "$host"
binaries=()
for target in "${targets[@]}"; do
    cargo build --locked --release --target "$target"
    binaries+=("$CARGO_TARGET_DIR/$target/release/quordle-bot")
done

out="$CARGO_TARGET_DIR/macos"
app="$out/QuordleBot.app"
exe="$app/Contents/MacOS/QuordleBot"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp macos/Info.plist "$app/Contents/Info.plist"
cp assets/QuordleBot.icns "$app/Contents/Resources/"
plutil -lint "$app/Contents/Info.plist"
if [[ ${#binaries[@]} -eq 2 ]]; then
    xcrun lipo -create "${binaries[@]}" -output "$exe"
    # -verify_arch consumes the rest of the command line as architecture names.
    xcrun lipo "$exe" -verify_arch arm64 x86_64
else
    cp "${binaries[0]}" "$exe"
fi
chmod 755 "$exe"
xcrun lipo "$exe" -info
codesign --force --sign - --timestamp=none "$app"
codesign --verify --deep --strict --verbose=2 "$app"
archive="$out/QuordleBot-macOS-${1:-universal}.zip"
ditto -c -k --sequesterRsrc --keepParent "$app" "$archive"
/usr/bin/zip -q "$archive" README.md assets/robot.svg extension/{manifest.json,icon.png,extract.js,popup.html,popup.js}
echo "App built at $app"
echo "Archive saved at $archive"
