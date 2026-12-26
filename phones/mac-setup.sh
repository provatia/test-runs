#!/usr/bin/env bash
# Prepares a machine of macOS for the scenarios: the programs an earlier run
# compiled, the tools, Appium, and an iPhone in the simulator that trusts the
# authority of install.sh, in the language of $PHONES_LOCALE.
#   PHONES_DEVICE   the kind of iPhone, such as iPhone-SE-3rd-generation
#   PHONES_RUNTIME  its system, such as iOS-26-5
#   PHONES_HEARS    1 for a phone that hears a tone, as the machine has no microphone
#   PHONES_KEYBOARD its first keyboard, such as 'ja_JP-Romaji@sw=QWERTY-Japanese;hw=Automatic'
set -uo pipefail
cd "$(dirname "$0")/.."
export PHONES_WORK=${PHONES_WORK:-/tmp/phones}
: "${PHONES_PROGRAMS:=51957479929}"
: "${PHONES_DEVICE:=iPhone-SE-3rd-generation}"
: "${PHONES_RUNTIME:=iOS-26-5}"
: "${PHONES_LOCALE:=id_ID}"
export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_INSTALL_CLEANUP=1 HOMEBREW_NO_ENV_HINTS=1
logs=$PHONES_WORK/logs
mkdir -p "$logs"
timed() { local begun=$SECONDS name=$1; "$@" >"$logs/$name.log" 2>&1; echo "$name ended with $? after $((SECONDS - begun)) s"; }

programs() {
  set -e
  gh run download "$PHONES_PROGRAMS" --repo provatia/test-runs --name kept-1 --dir "$PHONES_WORK/kept"
  mkdir -p target/debug
  cp "$PHONES_WORK"/kept/programs/* target/debug/
  chmod +x target/debug/provatia-*
  tar xzf "$PHONES_WORK/kept/pages.tar.gz"
}
tools() { brew install postgresql@17 nginx ${PHONES_BREW:-}; }
appium() {
  set -e
  mkdir -p /tmp/appium && cd /tmp/appium
  export APPIUM_HOME=/tmp/appium-home
  npm install --prefix /tmp/appium --no-fund --no-audit appium@4
  ./node_modules/.bin/appium driver install xcuitest
  ./node_modules/.bin/appium driver run xcuitest download-wda -- --outdir=/tmp/wda --kind=sim --platform=ios
  find /tmp/wda -maxdepth 2
}
phone() {
  set -e
  # An older system than the machine brings is fetched, in the version named.
  if [ "$(xcrun simctl list runtimes | grep -cE "SimRuntime\.$PHONES_RUNTIME( |$)")" = 0 ]; then
    xcrun simctl list runtimes
    version=${PHONES_RUNTIME#iOS-}
    xcodebuild -downloadPlatform iOS -buildVersion "${version/-/.}"
    xcrun simctl list runtimes
  fi
  udid=$(xcrun simctl create phone "com.apple.CoreSimulator.SimDeviceType.$PHONES_DEVICE" "com.apple.CoreSimulator.SimRuntime.$PHONES_RUNTIME")
  echo "$udid" >"$PHONES_WORK/udid"
  xcrun simctl bootstatus "$udid" -b
  setting() { xcrun simctl spawn "$udid" defaults write "$@"; }
  setting .GlobalPreferences AppleLanguages -array "${PHONES_LOCALE/_/-}" en-US
  setting .GlobalPreferences AppleLocale "$PHONES_LOCALE"
  if [ -n "${PHONES_KEYBOARD:-}" ]; then
    setting .GlobalPreferences AppleKeyboards -array "$PHONES_KEYBOARD" 'en_US@sw=QWERTY;hw=Automatic'
  elif [ "$PHONES_LOCALE" = id_ID ]; then
    setting .GlobalPreferences AppleKeyboards -array 'id_ID@sw=QWERTY;hw=Automatic' 'emoji@sw=Emoji' 'en_US@sw=QWERTY;hw=Automatic'
  else
    setting .GlobalPreferences AppleKeyboards -array 'en_US@sw=QWERTY;hw=Automatic' 'emoji@sw=Emoji'
  fi
  setting com.apple.keyboard.preferences DidShowContinuousPathIntroduction -bool true
  setting com.apple.keyboard.preferences DidShowGestureKeyboardIntroduction -bool true
  xcrun simctl shutdown "$udid"
  xcrun simctl bootstatus "$udid" -b
}
# What the Mac plays is what it hears; the simulator takes the microphone that is there as it starts.
microphone() {
  set -e
  brew install --cask blackhole-2ch
  brew install switchaudio-osx
  sudo killall coreaudiod || true
  sleep 4
  SwitchAudioSource -t output -s "BlackHole 2ch"
  SwitchAudioSource -t input -s "BlackHole 2ch"
  SwitchAudioSource -c -t input
}
begun=$SECONDS
if [ -n "${PHONES_HEARS:-}" ]; then timed microphone; tail -4 "$logs/microphone.log"; fi
timed programs & timed tools & timed appium & timed phone &
wait
udid=$(cat "$PHONES_WORK/udid")
# The keyboard on the glass, and none beside it.
defaults write com.apple.iphonesimulator ConnectHardwareKeyboard -bool false
open -a Simulator --args -CurrentDeviceUDID "$udid"
bash phones/install.sh || { tail -5 "$logs"/*.log; exit 1; }
if [ -n "${PHONES_HEARS:-}" ]; then
  node phones/voice.mjs "$PHONES_WORK/tone.wav" 20
  (nohup sh -c "while afplay '$PHONES_WORK/tone.wav'; do :; done" >"$logs/tone.log" 2>&1 &)
fi
xcrun simctl keychain "$udid" add-root-cert "$PHONES_WORK/tls/ca.pem" || echo "the phone does not trust the authority"
(cd /tmp/appium && APPIUM_HOME=/tmp/appium-home nohup ./node_modules/.bin/appium --port 4723 --log-level info --log-no-colors --log "$logs/appium.log" --relaxed-security >/dev/null 2>&1 &)
until curl --silent --fail --max-time 3 --output /dev/null http://127.0.0.1:4723/status; do sleep 0.5; done
echo "the machine stands after $((SECONDS - begun)) s"
