#!/usr/bin/env bash
# What a macOS machine brings, and the programs compiled for the later runs.
set -uo pipefail
echo "== machine"
sw_vers; sysctl -n hw.memsize hw.ncpu machdep.cpu.brand_string; df -h / | tail -1
echo "== xcode"
xcode-select -p; xcodebuild -version; ls -d /Applications/Xcode*
echo "== tools"
for tool in node pnpm npm cargo rustup psql postgres initdb ffmpeg appium java adb nginx caddy mkcert openssl jq idb python3; do
  printf '%s: ' "$tool"; command -v "$tool" || echo none
done
safaridriver --version
brew list --versions | tr '\n' ' ' | cut -c1-3000; echo

compile() {
  local begun=$SECONDS
  cargo build --locked --package provatia-kernel --package provatia-platform --package provatia-programmes 2>&1 | tail -5
  echo "compiled in $((SECONDS - begun)) s"
  strip -x target/debug/provatia-kernel target/debug/provatia-platform target/debug/provatia-programmes
  target/debug/provatia-programmes write-simulations "$KEPT/simulations" 2>&1 | tail -3
}
pages() {
  local begun=$SECONDS
  crates/provatia-platform/fonts/fetch-fonts.sh 2>&1 | tail -2
  pnpm install --frozen-lockfile 2>&1 | tail -2
  pnpm --filter "@provatia/staff-interface..." --filter "@provatia/candidate-interface..." build 2>&1 | tail -3
  echo "the pages took $((SECONDS - begun)) s"
}
compile > /tmp/compile.log 2>&1 &
pages > /tmp/pages.log 2>&1 &

echo "== simulators"
xcrun simctl list runtimes
xcrun simctl list devicetypes | grep -i iphone
xcrun simctl list devices available
echo "== PostgreSQL"
begun=$SECONDS
HOMEBREW_NO_AUTO_UPDATE=1 brew install postgresql@17 2>&1 | tail -3
echo "PostgreSQL took $((SECONDS - begun)) s"
ls "$(brew --prefix postgresql@17)/bin" | tr '\n' ' '
echo "== appium"
begun=$SECONDS
mkdir -p /tmp/appium && npm install --prefix /tmp/appium --no-fund --no-audit appium@latest 2>&1 | tail -3
export APPIUM_HOME=/tmp/appium-home
/tmp/appium/node_modules/.bin/appium --version
/tmp/appium/node_modules/.bin/appium driver install xcuitest 2>&1 | tail -3
echo "appium took $((SECONDS - begun)) s"
wait
echo "== compile"; cat /tmp/compile.log
echo "== pages"; cat /tmp/pages.log
mkdir -p "$KEPT/programs"
cp target/debug/provatia-kernel target/debug/provatia-platform target/debug/provatia-programmes "$KEPT/programs/" 2>&1
tar czf "$KEPT/pages.tar.gz" packages/*/dist crates/provatia-platform/fonts/fetched 2>&1 | tail -2
du -sh "$KEPT"/*
