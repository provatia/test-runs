#!/usr/bin/env bash
# An attempt in Safe Exam Browser for macOS whose page is loaded again: which
# keys the browser gives the page by then, and what the platform and the
# kernel make of its first requests. A machine of GitHub's has System
# Integrity Protection off, for which the browser covers the page with a red
# window: page.js acts for the candidate behind it. No Browser Exam Key of
# this browser can be read before it runs, so that the proxy puts the listed
# one in the place of the browser's own; the Config Key stays the browser's.
# First a whole attempt, with a sound and a recording that begin by themselves,
# which the link at its end leaves; last the quit password.
# PROGRAMS=<run> takes the programs that suites.sh compiled.
set -uo pipefail
cd "$(dirname "$0")/../.."
WITHOUT_VOICE_OVER=1
source places/macos/prepare.sh
listed=$(printf 'the browser of this run' | shasum -a 256 | cut -d' ' -f1)
echo '{}' > "$work/told.json"
proxy_environment=("SCRIPT=$root/places/keys/page.js" "TOLD=$work/told.json" "LISTED=$listed")
source places/macos/serve.sh
source places/macos/seb-lib.sh
grant

say the examinations
node places/package.mjs "$work/places.zip" 3600 && staff import "$work/places.zip"
examination() {
  staff draft "$1" places-en 1 '{"safe_exam_browser":true}'
  staff settings "$1" "$work/settings" "$2"
  staff configuration "$1" "$work/$1.seb"
  staff keys "$1" "$listed"
  staff publish "$1"
}
examination walked '{"allowVirtualMachine":true,"hideWiFiControls":true,"allowScreenCapture":true,"allowWindowCapture":true,"lockdownModePolicy":1}'
examination classic '{"allowVirtualMachine":true,"hideWiFiControls":true,"allowScreenCapture":true,"allowWindowCapture":true,"lockdownModePolicy":1}'
examination assessed '{"allowVirtualMachine":true,"hideWiFiControls":true}'

requests=0
since() {
  tail -n "+$((requests + 1))" "$KEPT/logs/requests.log" | grep -v -E '/(candidate|player|staff)/[^ ]*\.(js|css|woff2|svg)|health|/v1/events|places.js' | cut -c1-520
  requests=$(wc -l < "$KEPT/logs/requests.log")
}
standing() {
  local entry
  entry=$(staff get "/v1/examinations/{$1}/entries?limit=1" | sed -E 's/.*"id":"(ent_[^"]+)".*/\1/')
  staff get "/v1/examinations/{$1}/entries/$entry/observation" | head -c 1200
  echo
}
admitted() {
  for _ in $(seq 60); do
    staff admit "$1" | grep -q '"admitted":1' && echo "admitted at $(date +%T)" && break
    sleep 0.3
  done
}
picture() {
  count=$((count + 1))
  screencapture -x "$KEPT/shots/$(printf '%02d-%s' "$count" "$1").png"
}

say 'a whole attempt, and the link at its end'
printf '{"code":"%s","walk":true}' "$(staff code walked 1)" > "$work/told.json"
touch "$work/started"
open -a "$app" "$work/walked.seb"
admitted walked
for second in $(seq 180); do
  tail -n "+$((requests + 1))" "$KEPT/logs/requests.log" | grep -q '"the end, with\|not there' && break
  seb_runs || break
  [ $((second % 20)) != 0 ] || picture walked
  sleep 1
done
echo "the attempt was gone through by $(date +%T)"
for _ in $(seq 20); do seb_runs || break; sleep 1; done
seb_runs && echo "the browser still runs at $(date +%T)" || echo "the browser has ended by $(date +%T)"
picture walked-left
since
standing walked
attempt=$(staff get '/v1/examinations/{walked}/entries?limit=1' | grep -o 'att_[0-9a-z]*' | head -1)
staff get "/v1/attempts/$attempt/result/document" > "$KEPT/walked.xml"
grep -o -E '<itemResult[^>]*identifier="[^"]*"|<value[^>]*>[^<]*|<candidateResponse/>' "$KEPT/walked.xml" | cut -c1-160 | head -70
end_seb walked
grep -h -i -E 'ERROR|SERIOUS|quit|terminat|exiting' "$KEPT/logs/walked"/*.log | cut -c1-300 | tail -30

for name in classic assessed; do
  say "$name"
  printf '{"code":"%s"}' "$(staff code "$name" 1)" > "$work/told.json"
  touch "$work/started"
  since > /dev/null
  open -a "$app" "$work/$name.seb"
  admitted "$name"
  for _ in $(seq 25); do seb_runs || break; sleep 1; done
  seb_runs && echo "it still runs at $(date +%T)" || echo "it has ended by $(date +%T)"
  since
  standing "$name"
  picture "$name"
  look key 12 command
  sleep 2
  picture "$name-asked-to-quit"
  look type wrong
  look key 36
  sleep 2
  picture "$name-wrong-password"
  seb_runs && echo "it still runs after a wrong password" || echo "it has ended after a wrong password"
  look key 12 command
  sleep 2
  look type "$(staff get "/v1/examinations/{$name}/safe-exam-browser-quit-password" | sed -E 's/.*"quit_password": ?"([^"]+)".*/\1/')"
  look key 36
  sleep 4
  picture "$name-quit-password"
  seb_runs && echo "it still runs after the quit password" || echo "it has ended after the quit password"
  # Reading its windows may be what ends it.
  seen "$name"
  seb_runs && echo "it still runs after its windows were read" || echo "it has ended"
  end_seb "$name"
  grep -h -i -E 'ERROR|SERIOUS|terminat|quit' "$KEPT/logs/$name"/*.log | cut -c1-300 | tail -30
done
say why it ended
ls -l "$HOME/Library/Logs/DiagnosticReports" /Library/Logs/DiagnosticReports 2> /dev/null | tail -20
cp "$HOME"/Library/Logs/DiagnosticReports/*Exam* "$KEPT/logs/" 2> /dev/null
log show --last 6m --style compact --predicate 'eventMessage CONTAINS[c] "SafeExamBrowser" OR eventMessage CONTAINS[c] "Safe Exam Browser"' 2> /dev/null | grep -i -E 'exit|kill|terminat|crash|signal|jetsam' | cut -c1-260 | tail -30
end_services
