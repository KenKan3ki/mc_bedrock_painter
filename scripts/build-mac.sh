#!/bin/bash
# Builds Bedrock Painter on your own Mac and puts it in your Applications folder.
#
# Paste this one line into Terminal (Applications > Utilities > Terminal):
#
#   curl -fsSL https://raw.githubusercontent.com/KenKan3ki/mc_bedrock_painter/main/scripts/build-mac.sh | bash
#
# The first time it sets up what building needs (Apple's command line tools, Rust and
# Node), which takes a while; after that, running the same line again downloads the newest
# code and rebuilds in a few minutes. Everything it adds lives in your own user folder:
# Rust in ~/.cargo and ~/.rustup, Node and the code in ~/.bedrock-painter-build.
set -euo pipefail

REPO="https://github.com/KenKan3ki/mc_bedrock_painter.git"
HOME_DIR="$HOME/.bedrock-painter-build"
SRC="$HOME_DIR/source"
APPS="$HOME/Applications"
NODE_MAJOR=22

say() { printf '\n\033[1;32m==> %s\033[0m\n' "$*"; }
fail() { printf '\n\033[1;31mStopped: %s\033[0m\n' "$*" >&2; exit 1; }

[ "$(uname -s)" = "Darwin" ] || fail "this builds the Mac app, so run it on a Mac."
[ "$(uname -m)" = "arm64" ] || fail "this Mac has an Intel chip; the app is built for Apple Silicon (M1 and newer)."
mkdir -p "$HOME_DIR" "$APPS"

# 1. Apple's command line tools (the compiler and git).
if ! xcode-select -p >/dev/null 2>&1; then
  say "Installing Apple's command line tools"
  xcode-select --install || true
  fail "a window opened to install Apple's command line tools. Click Install, wait until it's done, then paste the same line into Terminal again."
fi

# 2. Rust, in your user folder.
if [ -f "$HOME/.cargo/env" ]; then . "$HOME/.cargo/env"; fi
if ! command -v cargo >/dev/null 2>&1; then
  say "Installing Rust (about a minute)"
  curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
  . "$HOME/.cargo/env"
else
  say "Updating Rust"
  rustup update stable >/dev/null 2>&1 || true
fi

# 3. Node, in ~/.bedrock-painter-build/node unless a new enough one is already there.
node_ok() { command -v node >/dev/null 2>&1 && [ "$(node -p 'process.versions.node.split(".")[0]')" -ge 20 ]; }
export PATH="$HOME_DIR/node/bin:$PATH"
if ! node_ok; then
  say "Installing Node $NODE_MAJOR (about a minute)"
  base="https://nodejs.org/dist/latest-v$NODE_MAJOR.x"
  file=$(curl -fsSL "$base/SHASUMS256.txt" | awk '/darwin-arm64\.tar\.gz$/ {print $2}')
  sum=$(curl -fsSL "$base/SHASUMS256.txt" | awk '/darwin-arm64\.tar\.gz$/ {print $1}')
  [ -n "$file" ] || fail "couldn't find Node on nodejs.org."
  curl -fsSL "$base/$file" -o "$HOME_DIR/node.tar.gz"
  echo "$sum  $HOME_DIR/node.tar.gz" | shasum -a 256 -c - >/dev/null || fail "the Node download didn't check out; try again."
  rm -rf "$HOME_DIR/node" && mkdir -p "$HOME_DIR/node"
  tar -xzf "$HOME_DIR/node.tar.gz" -C "$HOME_DIR/node" --strip-components 1
  rm "$HOME_DIR/node.tar.gz"
  node_ok || fail "Node didn't install."
fi

# 4. The newest code.
if [ -d "$SRC/.git" ]; then
  say "Downloading the newest code"
  git -C "$SRC" fetch --quiet origin main
  git -C "$SRC" reset --quiet --hard origin/main
else
  say "Downloading the code"
  rm -rf "$SRC"
  git clone --quiet --depth 1 "$REPO" "$SRC"
fi
echo "Version: $(git -C "$SRC" log -1 --format='%h %s')"

# 5. Build.
say "Building the app (10 to 15 minutes the first time, a few minutes after)"
cd "$SRC/app"
npm ci --no-audit --no-fund --loglevel=error
npx tauri build --bundles app

# 6. Put it in Applications.
built="$SRC/target/release/bundle/macos/Bedrock Painter.app"
[ -d "$built" ] || fail "the build finished but the app wasn't where it should be."
pkill -x "bedrock-painter" 2>/dev/null || true
rm -rf "$APPS/Bedrock Painter.app"
cp -R "$built" "$APPS/"
say "Done: Bedrock Painter is in $APPS"
open -R "$APPS/Bedrock Painter.app"
