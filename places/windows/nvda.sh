#!/usr/bin/env bash
# A whole attempt as somebody hears it through NVDA, in Chrome in English and
# in Firefox in Indonesian. With `swapped` the other way round, and before it
# every interaction in Chrome.
# BUILD=<run> names the run of places/build.sh whose programs it serves.
set -uo pipefail
source "$(dirname "$0")/lib.sh"
say the machine
build_driver
resize_screen
source "$here/serve.sh"
node "$(cygpath -m "$places/package.mjs")" "$(cygpath -m "$work/short.zip")" 1600 && staff import "$(cygpath -m "$work/short.zip")"
staff draft english places-en 2 '{"device_check":"none"}' && staff publish english
node "$(cygpath -m "$places/package.mjs")" "$(cygpath -m "$work/long.zip")" 3600 && staff import "$(cygpath -m "$work/long.zip")"
staff draft indonesian places-id 2 '{"device_check":"sound_and_microphone"}' && staff publish indonesian

if [ "${1:-}" = swapped ]; then
  staff draft every every 1 '{"device_check":"none"}' && staff publish every
fi

source "$here/nvda-lib.sh"

printf '%%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj 2 0 obj<</Type/Pages/Kids[]/Count 0>>endobj\ntrailer<</Root 1 0 R>>\n%%%%EOF\n' > /c/river.pdf
export FILE_TO_UPLOAD='C:\river.pdf'
proxy_command="node '$(cygpath -m "$places/proxy.mjs")' '$(cygpath -m "$work/fullchain.pem")' '$(cygpath -m "$work/privkey.pem")' 443 'exams.$domain=8082' 'kernel.$domain=8080'"
export OFFLINE="kill \$(cat '$work/proxy.pid'); echo '  the proxy is gone'"
export ONLINE="$proxy_command >> '$KEPT/logs/requests.log' 2>&1 & echo \$! > '$work/proxy.pid'; echo '  the proxy is back'"
echo "$proxy" > "$work/proxy.pid"

chrome() {
  "/c/Program Files/Google/Chrome/Application/chrome.exe" --no-first-run --no-default-browser-check --start-maximized --lang="$1" \
    --use-fake-ui-for-media-stream --use-fake-device-for-media-stream --user-data-dir="$(cygpath -w "$work/chrome-$1")" "$exams/candidate/" > /dev/null 2>&1 &
}
firefox() {
  mkdir -p "$work/firefox-$1"
  printf 'user_pref("intl.accept_languages", "%s, en");\n%s\n' "$1" "$firefox_settings" > "$work/firefox-$1/user.js"
  "/c/Program Files/Mozilla Firefox/firefox.exe" -no-remote -profile "$(cygpath -w "$work/firefox-$1")" "$exams/candidate/" > /dev/null 2>&1 &
}
attempt() {
  local browser=$1 language=$2 examination=$3
  say "$browser, $language"
  export LABEL=nvda-$browser-$language
  nvda "$browser-$language" "$language"
  $browser "$language"
  await 40 "$(if [ "$language" = id ]; then echo 'Kode di slip|Kode'; else echo 'Code on your slip'; fi)"
  sleep 2
  drive at 1300 600
  sleep 1
  shot "$browser-$language"
  drive windows
  node "$(cygpath -m "$places/heard/attempt.mjs")" nvda "$language" "$examination" 1 "$(cygpath -m "$KEPT/heard-$browser-$language.log")" \
    "$(cygpath -m "$work/drive.exe")" 2>&1 | tee "$KEPT/attempt-$browser-$language.txt"
  taskkill //F //IM "$browser.exe" > /dev/null 2>&1
  end_nvda
}
interactions() {
  say "every interaction in chrome"
  nvda every en
  chrome en
  await 40 'Code on your slip'
  sleep 2
  drive at 1300 600
  sleep 1
  node "$(cygpath -m "$places/heard/every.mjs")" every 1 "$(cygpath -m "$KEPT/heard-every.log")" "$(cygpath -m "$work/drive.exe")" 2>&1 | tee "$KEPT/every.txt"
  attempt=$(staff get '/v1/examinations/{every}/entries' | grep -o 'att_[0-9a-z]*' | head -1)
  echo "the attempt is $attempt"
  staff get "/v1/attempts/$attempt/result/document" > "$KEPT/every-result.xml"
  taskkill //F //IM chrome.exe > /dev/null 2>&1
  end_nvda
}
if [ "${1:-}" = swapped ]; then
  interactions
  WAIT_FOR_END=800 attempt firefox en english
  attempt chrome id indonesian
else
  WAIT_FOR_END=800 attempt chrome en english
  attempt firefox id indonesian
fi
say the logs
grep -h -A12 'ERROR\|CRITICAL' "$KEPT"/logs/nvda-*.log | head -60
kill "$(cat "$work/proxy.pid")"
wsl.exe --terminate provatia | tr -d '\0\r'
