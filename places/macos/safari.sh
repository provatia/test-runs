#!/usr/bin/env bash
# A whole attempt in Safari as somebody hears it through VoiceOver, in English
# until the time runs out, and in Indonesian until it is ended; or in one of
# them, with `en` or `id`. With `look`, what Safari shows of the page, and how
# somebody who hears the screen comes into it.
# PROGRAMS=<run> takes the programs that suites.sh compiled.
set -uo pipefail
cd "$(dirname "$0")/../.."
source places/macos/prepare.sh
source places/macos/serve.sh
node places/package.mjs "$work/short.zip" 1600 && staff import "$work/short.zip"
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
# What stands in the page that Safari has open, and what of it is shown.
in_page() {
  osascript -e 'on run {code}' -e 'tell application "Safari" to do JavaScript code in document 1' -e 'end run' "$(cat places/macos/in-page.js)" 2>&1 | cut -c1-1500
}
languages=${1:-both}
if [ "$languages" = look ]; then
  say a page of plain text
  printf '<!doctype html><html lang="en"><title>Plain</title><h1>A plain page</h1><p>With words.</p>' > "$work/plain.html"
  open -a Safari "$work/plain.html"
  sleep 6
  screencapture -x "$KEPT/shots/plain.png"
  in_page
  for language in en id; do
    say "the entry page, $language"
    if [ "$language" = id ]; then
      osascript -e 'tell application "Safari" to quit'
      defaults write -g AppleLanguages -array id-ID en-US
      defaults write -g AppleLocale id_ID
      sleep 2
    fi
    open -a Safari "$exams/candidate/"
    for second in 2 3 5 10; do
      sleep "$second"
      echo "  $second s later"
      screencapture -x "$KEPT/shots/entry-$language-$second.png"
      in_page
    done
    osascript -e 'tell application "Safari" to activate'
    ONLY_ENTRY=1 node places/heard/attempt.mjs voiceover "$language" "$([ "$language" = en ] && echo english || echo indonesian)" 1 "$KEPT/heard-look-$language.log" 2>&1 | tee "$KEPT/look-$language.txt"
    in_page
  done
  log show --last 5m --style compact --predicate 'process CONTAINS "WebKit" AND (messageType == error OR messageType == fault)' 2> /dev/null | cut -c1-260 | tail -40
  end_services
  exit
fi
if [ "$languages" != id ]; then
  say the attempt in English
  open_page en
  WAIT_FOR_END=800 node places/heard/attempt.mjs voiceover en english 1 "$KEPT/heard-voiceover-en.log" 2>&1 | tee "$KEPT/attempt-voiceover-en.txt"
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
end_services
