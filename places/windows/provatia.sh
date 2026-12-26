#!/usr/bin/env bash
# An examination of Provatia taken in Safe Exam Browser: its configuration as
# the platform writes it, then with what a machine of a run needs beside it.
# BUILD=<run> names the run of places/build.sh whose programs it serves.
set -uo pipefail
source "$(dirname "$0")/lib.sh"
say the machine
build_driver
resize_screen
install_newest_seb
source "$here/serve.sh"
mkdir -p "$KEPT/seen"

requests_told=0
requests() {
  tail -n "+$((requests_told + 1))" "$KEPT/logs/requests.log" | grep -v -E '/(candidate|player|staff)/[^ ]*\.(js|css|woff2|svg)|health' | cut -c1-520 | tail -n "${1:-25}"
  requests_told=$(wc -l < "$KEPT/logs/requests.log")
}
seen() {
  shot "$1"
  drive tree > "$KEPT/seen/$1.txt"
  grep -E '^ *(Text|Button|Edit|RadioButton|CheckBox|Hyperlink|ComboBox|Slider|Document|Custom|Image|Group|List)' "$KEPT/seen/$1.txt" |
    grep -v -E '""( |$)' | sed -E 's/^ +//; s/ [0-9-]+,[0-9-]+ [0-9]+x[0-9]+$//' | awk '!told[$0]++' | cut -c1-260 | head -n "${2:-60}"
}

RUN='{"allowVirtualMachine":true,"allowScreenSharing":true,"enableInjected":true}'
say the examinations
examination() {
  staff draft "$1" "$2" "$3" '{"safe_exam_browser":true}'
  [ -z "$4" ] || staff settings "$1" "$(cygpath -m "$work/settings")" "$4"
  staff configuration "$1" "$(cygpath -m "$work/$1.seb")"
  staff keys "$1" "$(key_of "$work/$1.seb")"
  staff publish "$1"
}
examination as-written every 2 ''
examination taken every 3 "$RUN"
examination other every 1 "$RUN"
staff get '/v1/examinations/{taken}/safe-exam-browser-quit-password'
password=$(staff get '/v1/examinations/{taken}/safe-exam-browser-quit-password' | sed -E 's/.*"quit_password": ?"([^"]+)".*/\1/')
echo "the quit password is $password"
node -e '
  const { gunzipSync } = require("node:zlib"), { readFileSync } = require("node:fs");
  console.log(gunzipSync(gunzipSync(readFileSync(process.argv[1])).subarray(4)).toString());' "$(cygpath -m "$work/as-written.seb")"
requests 5

say A: the code typed in another browser
chrome="/c/Program Files/Google/Chrome/Application/chrome.exe"
"$chrome" --no-first-run --no-default-browser-check --force-renderer-accessibility --start-maximized \
  --user-data-dir="$(cygpath -w "$work/chrome")" "$exams/candidate/" > /dev/null 2>&1 &
await 30 'Code on your slip'
seen a-chrome-entry 40
drive press 'Code on your slip' Edit
drive type "$(staff code as-written 1)"
await 15 'Open Safe Exam Browser'
seen a-chrome-refused 40
requests
drive press 'Open Safe Exam Browser' Hyperlink
sleep 3
seen a-chrome-asks 80
drive press '^Open ' Button
sleep 8
shot a-seb-as-written
drive windows
drive text 'Virtual|Safe Exam Browser' | head -20
drive press '^OK$' Button
sleep 2
requests
end_seb a-as-written

say B: the link again, of the configuration that allows this machine
drive press 'Code on your slip' Edit
drive keys Ctrl+A
drive type "$(staff code taken 1)"
sleep 3
seen b-chrome-refused 40
drive press 'Open Safe Exam Browser' Hyperlink
sleep 2
drive press '^Open ' Button
own_desktop
await 40 'Code on your slip'
sleep 1
seen b-seb-entry
requests
drive press 'Code on your slip' Edit
drive type "$(staff code taken 1)"
await 15 'You are in'
seen b-waiting
requests
staff admit taken
await 15 'You may start'
seen b-start
drive press '^Start$' Button
questions=24
await 20 'Question 1 of' || questions=1
sleep 1
seen b-question-01
requests 40

for number in $(seq 2 "$questions"); do
  drive press '^Next$' Button
  await 15 "Question $number of" | cut -c1-120
  sleep 0.7
  say "question $number"
  seen "$(printf 'b-question-%02d' "$number")" 45
done
requests 60

say C: loaded again in the middle
drive keys F5
sleep 3
seen c-after-reload
drive press '^(Yes|OK)$' Button
sleep 5
seen c-loaded-again
requests 40

say D: the end
drive press '^Review$' Button
sleep 2
seen d-review
drive press '^End the (test|examination)$' Button
sleep 2
seen d-end-asked
drive press '^End the (test|examination)$' Button
sleep 3
seen d-ended
requests 40
drive press 'Leave Safe Exam Browser'
for _ in 1 2 3 4 5 6 7 8 9 10; do seb_runs || break; sleep 1; done
if seb_runs; then echo "it still runs"; else echo "it has ended"; fi
shot d-left
drive windows
keep_seb_logs b-taken

say E: the configuration of another examination
open_seb "$work/other.seb" 'Code on your slip' "$password"
drive press 'Code on your slip' Edit
drive type "$(staff code taken 2)"
sleep 4
seen e-other-configuration
requests
drive press 'Open Safe Exam Browser' Hyperlink
sleep 6
seen e-link-pressed-inside
drive windows
requests
end_seb e-other-configuration

say F: broken off, and opened again
open_seb "$work/taken.seb" 'Code on your slip' "$password"
drive press 'Code on your slip' Edit
drive type "$(staff code taken 2)"
await 15 'You are in'
staff admit taken
await 15 'You may start'
drive press '^Start$' Button
await 20 'Question 1 of'
drive press '^One$' RadioButton
sleep 2
drive press '^Next$' Button
sleep 1
drive press '^Next$' Button
await 15 'Question 3 of'
drive press '^Answer' Edit
drive type '3'
taskkill //F //IM SafeExamBrowser.Client.exe
sleep 4
shot f-broken-off
drive text | head -12
end_seb f-broken-off
open_seb "$work/taken.seb" 'Code on your slip' "$password"
seen f-opened-again
drive press 'Code on your slip' Edit
drive type "$(staff code taken 2)"
sleep 3
seen f-code-again
staff admit-one taken 2
sleep 4
seen f-goes-on
requests 40
end_seb f-opened-again

say the services
grep -v '"level":"info"' "$KEPT/logs/services.log" | tail -30 | cut -c1-500
kill $proxy
wsl.exe --terminate provatia | tr -d '\0\r'
cp "$work"/*.seb "$KEPT/" 2>/dev/null
