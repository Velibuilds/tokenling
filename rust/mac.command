#!/bin/bash
# Double-click to build and start the Rust version on a Mac. Quit the other one first.
cd "$(dirname "$0")/app" || exit 1
export PATH="$PATH:$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin"
stop() { echo; echo "$1"; echo; read -r -p "Press Return to close."; exit 1; }
command -v cargo >/dev/null || stop "This needs Rust. Get it from https://rustup.rs and open this again."
xcode-select -p >/dev/null 2>&1 || stop "This needs Apple's command line tools. Type this in Terminal, then open this again: xcode-select --install"
APP="target/Tokenling.app"
[ -d "$APP" ] || echo "First start: building Tokenling. This takes a few minutes, and only happens once."
cargo build --release || stop "It could not be built. The lines above say why."
# A real app, so macOS can ask you once for the microphone and your music.
if ! cmp -s target/release/tokenling target/built 2>/dev/null; then
  mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
  cp target/release/tokenling "$APP/Contents/MacOS/tokenling" && cp Info.plist "$APP/Contents/Info.plist"
  sips -s format icns icons/icon.png --out "$APP/Contents/Resources/icon.icns" >/dev/null 2>&1
  codesign --force --sign - "$APP" 2>/dev/null
  cp target/release/tokenling target/built
fi
if [ -n "$EVERYTHING_CLAUDE" ]; then exec open "$APP" --env "EVERYTHING_CLAUDE=$EVERYTHING_CLAUDE" --args "$@"; fi
exec open "$APP" --args "$@"
