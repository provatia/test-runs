#!/usr/bin/env bash
# A whole attempt in Safari as somebody hears it through VoiceOver, in English
# until the time runs out, and in Indonesian until it is ended.
# PROGRAMS=<run> takes the programs that suites.sh compiled.
set -uo pipefail
cd "$(dirname "$0")/../.."
source places/macos/prepare.sh
source places/macos/serve.sh
node places/package.mjs "$work/short.zip" 960 && staff import "$work/short.zip"
staff draft english places-en 2 '{"device_check":"none"}' && staff publish english
node places/package.mjs "$work/long.zip" 3600 && staff import "$work/long.zip"
staff draft indonesian places-id 2 '{"device_check":"sound_and_microphone"}' && staff publish indonesian

say Safari
system_profiler SPAudioDataType | head -30
for domain in com.apple.Safari "$HOME/Library/Containers/com.apple.Safari/Data/Library/Preferences/com.apple.Safari"; do
  defaults write "$domain" AllowJavaScriptFromAppleEvents -bool true
  defaults write "$domain" IncludeDevelopMenu -bool true
  defaults write "$domain" ShowOverlayStatusBar -bool false
done
printf '%%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj 2 0 obj<</Type/Pages/Kids[]/Count 0>>endobj\ntrailer<</Root 1 0 R>>\n%%%%EOF\n' > "$work/river.pdf"
export FILE_TO_UPLOAD=$work/river.pdf
export OFFLINE="sudo pkill -f places/proxy.mjs; echo '  the proxy is gone'"
export ONLINE="cd '$root' && (sudo '$(command -v node)' places/proxy.mjs '$work/chain.pem' '$work/server.key' 443 exams.provatia.test=8082 kernel.provatia.test=8080 >> '$KEPT/logs/requests.log' 2>&1 &) ; echo '  the proxy is back'"
open_page() {
  open -a Safari "$exams/candidate/"
  for _ in $(seq 20); do osascript -e 'tell application "Safari" to get URL of document 1' 2>/dev/null | grep -q exams && break; sleep 1; done
  sleep 3
  osascript -e 'tell application "Safari" to activate' -e 'tell application "Safari" to get name of document 1'
  screencapture -x "$KEPT/shots/safari-$1.png"
}
mkdir -p "$KEPT/shots"
languages=${1:-both}
if [ "$languages" != id ]; then
  say the attempt in English
  open_page en
  WAIT_FOR_END=${WAIT_FOR_END:-600} node places/heard/attempt.mjs voiceover en english 1 "$KEPT/heard-voiceover-en.log" 2>&1 | tee "$KEPT/attempt-voiceover-en.txt"
  osascript -e 'tell application "Safari" to quit'
fi
if [ "$languages" != en ]; then
  say the attempt in Indonesian, on a Mac in Indonesian
  defaults write -g AppleLanguages -array id-ID en-US
  defaults write -g AppleLocale id_ID
  sleep 2
  open_page id
  node places/heard/attempt.mjs voiceover id indonesian 1 "$KEPT/heard-voiceover-id.log" 2>&1 | tee "$KEPT/attempt-voiceover-id.txt"
fi
say the services
grep -v '"level":"info"' "$KEPT/logs/services.log" | tail -20 | cut -c1-400
