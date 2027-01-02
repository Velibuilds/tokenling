#!/bin/bash
# Double-click to start Tokening on a Mac. The first start gets Electron and the terminal part for calls.
cd "$(dirname "$0")" || exit 1
export PATH="$PATH:$HOME/.local/bin:/opt/homebrew/bin:/usr/local/bin"
# The Rust version, when Rust is installed. Otherwise, or when it can't be built here, the Electron one.
if [ -z "$TOKENLING_ELECTRON" ] && PATH="$PATH:$HOME/.cargo/bin" command -v cargo >/dev/null; then
  TOKENING_FIRST=1 /bin/bash rust/mac.command "$@" && exit 0
  echo; echo "Starting the Electron version instead."
fi
APP="node_modules/electron/dist/Electron.app"
stop() { echo; echo "$1"; echo; read -r -p "Press Return to close."; exit 1; }
if [ ! -d "$APP" ] || [ ! -d "node_modules/node-pty" ] || [ ! -d "node_modules/pg" ]; then
  command -v npm >/dev/null || stop "Tokening needs Node.js 22 or newer. Get it from https://nodejs.org and open this again."
  echo "First start: getting Electron and the terminal part for calls. This takes a minute or two."
  npm install --no-fund --no-audit
  chmod +x node_modules/node-pty/prebuilds/darwin-*/spawn-helper 2>/dev/null
  [ -d "$APP" ] || node node_modules/electron/install.js
  [ -d "$APP" ] || stop "Couldn't get Electron. Check the internet and try again."
fi
xcode-select -p >/dev/null 2>&1 || command -v /opt/homebrew/bin/git >/dev/null || stop "Tokening needs git. Type this in Terminal, then open this again: xcode-select --install"
if [ -n "$EVERYTHING_CLAUDE" ]; then exec open -n "$APP" --env "EVERYTHING_CLAUDE=$EVERYTHING_CLAUDE" --args "$PWD" "$@"; fi
exec open -n "$APP" --args "$PWD" "$@"
