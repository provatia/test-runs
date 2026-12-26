#!/usr/bin/env bash
# An author who writes a question and an invigilator who lets candidates in,
# as somebody hears them through VoiceOver in Safari, in English and in
# Indonesian.
# PROGRAMS=<run> takes the programs that an earlier run compiled.
set -uo pipefail
cd "$(dirname "$0")/../.."
source places/macos/prepare.sh
source places/macos/serve.sh
node places/package.mjs "$work/package.zip" 3600 && staff import "$work/package.zip"
staff draft Rain places-en 3 '{"device_check":"none"}' && staff publish Rain
staff draft Hujan places-id 3 '{"device_check":"none"}' && staff publish Hujan
mkdir -p "$KEPT/shots"
at_the_desk() {
  say "Safari, $1"
  open -a Safari "$exams/"
  for _ in $(seq 20); do osascript -e 'tell application "Safari" to get URL of document 1' 2>/dev/null | grep -q exams && break; sleep 1; done
  sleep 3
  osascript -e 'tell application "Safari" to activate' -e 'tell application "Safari" to get name of document 1'
  screencapture -x "$KEPT/shots/staff-safari-$1.png"
  node places/heard/staff.mjs voiceover "$1" "$2" "$KEPT/heard-staff-$1.log" 2>&1 | tee "$KEPT/staff-safari-$1.txt"
  osascript -e 'tell application "Safari" to quit'
  sleep 2
}
at_the_desk en Rain
defaults write -g AppleLanguages -array id-ID en-US
defaults write -g AppleLocale id_ID
# The session of the first would go on.
osascript -e 'tell application "Safari" to quit'
rm -rf "$HOME/Library/Containers/com.apple.Safari/Data/Library/Cookies" "$HOME/Library/Containers/com.apple.Safari/Data/Library/WebKit/WebsiteData" 2> /dev/null
at_the_desk id Hujan
say the services
grep -v '"level":"info"' "$KEPT/logs/services.log" | tail -20 | cut -c1-400
end_services
