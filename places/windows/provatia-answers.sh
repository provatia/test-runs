#!/usr/bin/env bash
# Every interaction of the test `every` answered in Safe Exam Browser by the
# pointer and the keyboard, on a screen of 1366 x 768, with the clipboard and
# a file tried where a candidate meets them; then the same two with the
# settings that let them, on a second examination.
# Last, an attempt whose page is loaded again and again: when the browser gives
# the page its keys, which the page needs for the kernel, whose host is another
# than its own, and whether every load goes on with the attempt; first on an
# idle machine, then on a busy one. keys/page.js acts for the candidate there.
# With `rest`, the first of these with the formula and the order alone, and what
# needs.sh asks.
# BUILD=<run> names the run of places/build.sh whose programs it serves.
set -uo pipefail
source "$(dirname "$0")/lib.sh"
say the machine
build_driver
resize_screen
install_newest_seb
echo '{}' > "$work/told.json"
SCRIPT=$(cygpath -m "$here/../keys/page.js") TOLD=$(cygpath -m "$work/told.json")
export SCRIPT TOLD
source "$here/serve.sh"
mkdir -p "$KEPT/seen"
RUN='"allowVirtualMachine":true,"allowScreenSharing":true,"enableInjected":true'
IN_THE_BROWSER='{"safe_exam_browser":true}'
# Publishes the examination $1 with the settings $2 for its browser and, where
# given, $3 for itself.
examination() {
  staff draft "$1" every 1 "${3:-$IN_THE_BROWSER}"
  staff settings "$1" "$(cygpath -m "$work/settings")" "$2"
  staff configuration "$1" "$(cygpath -m "$work/$1.seb")"
  staff keys "$1" "$(key_of "$work/$1.seb" 2> /dev/null)"
  staff publish "$1"
}
password() { staff get "/v1/examinations/{$1}/safe-exam-browser-quit-password" | sed -E 's/.*"quit_password": ?"([^"]+)".*/\1/'; }
seen() {
  shot "$1"
  drive tree > "$KEPT/seen/$1.txt"
  grep -E '^ *(Text|Button|Edit|RadioButton|CheckBox|ComboBox|Slider|ListItem)' "$KEPT/seen/$1.txt" |
    grep -v -E '""( |$)|"(Back|Next|Flag|Highlight|Minimize|Maximize|Restore|Close|Terminate Session|Open Webpages|Enter)"|keyboard layout' |
    sed -E 's/^ +//; s/ [0-9-]+,[0-9-]+ [0-9]+x[0-9]+$//' | awk '!shown[$0]++' | cut -c1-220 | head -n "${2:-16}"
}
begin() {
  open_seb "$work/$1.seb" 'Code on your slip' "$(password "$1")"
  drive press 'Code on your slip' Edit
  drive type "$(staff code "$1" 1)"
  await 15 'You are in'
  staff admit "$1"
  await 15 'You may start'
  drive press '^Start$' Button
  await 20 'Question 1 of'
}
# Goes on to question $1 and says so.
to() {
  drive press '^Next$' Button > /dev/null
  await 15 "Question $1 of" > /dev/null
  sleep 0.8
  say "question $1, $2"
}
# What the question looks like once it is answered.
answered() {
  sleep 1.2
  seen "$(printf '%s-%02d' "${part:-answers}" "$1")"
}
essay() {
  drive press 'Explain why Mars looks red' Edit
  drive type 'Its soil holds iron.'
  drive keys Ctrl+A Ctrl+C End
  drive keys Ctrl+V
  sleep 0.6
  echo "copied and pasted: $(drive tree 'Explain why|Provatia|Safe Exam' | grep 'Edit' | head -1)"
  shot "$1-pasted"
  drive keys Ctrl+A Ctrl+X
  sleep 0.6
  echo "cut: $(drive tree 'Explain why|Provatia|Safe Exam' | grep 'Edit' | head -1)"
  shot "$1-cut"
}

say the examinations
examination answers "{$RUN}"
examination mended "{$RUN,\"clipboardPolicy\":0,\"allowUploads\":true}"

say the attempt
begin answers
say question 1
drive press '^Answer' Edit
drive type '3'
answered 1
if [ "${1:-}" = rest ]; then
  for number in 2 3 4; do to "$number" '' > /dev/null; done
  to 5 'an order, dragged by its handle'
  drive drag 388 254 388 440
  answered 5
  say 'words marked, and the page made larger twice'
  drive drag 354 141 655 141
  drive press '^Highlight$' Button
  sleep 0.8
  shot answers-marked
  for _ in 1 2; do drive keys Ctrl+Plus; done
  sleep 0.8
  seen answers-larger 20
  drive keys Ctrl+0
  leave_seb "$(password answers)"
  keep_seb_logs answers
else
to 2 'a sound that starts by itself'
drive press '^One$' RadioButton
answered 2
drive keys F5
sleep 2
drive press '^(Yes|OK)$' Button
await 15 'Question 2 of' > /dev/null
sleep 2
seen answers-02-loaded-again 25
to 3 'a recording, without a microphone'
answered 3
to 4 'several choices'
drive press '^Mars$' CheckBox
drive press '^Venus$' CheckBox
answered 4
to 5 'an order, dragged'
drive drag 388 254 388 440
answered 5
to 6 'pairs'
drive press '^Mars$' Button
drive press '^Phobos$' Button
drive drag 565 207 638 207
answered 6
to 7 'a table of pairs'
drive press '^Mars$' RadioButton
drive press '^The Moon$' Button
answered 7
to 8 'gaps, one dragged and one pressed'
drive drag 411 207 617 267
drive press '^Phobos$' Button
drive press '^Empty gap$' Button
answered 8
to 9 'a list of choices'
drive press '^Answer' ComboBox
sleep 1
shot answers-09-list
drive keys Down Enter
answered 9
to 10 'a field'
drive press '^Answer' Edit
drive type '2'
answered 10
to 11 'an essay, and the clipboard'
essay answers
answered 11
to 12 'a word of a text'
drive press '^Sun$' RadioButton
answered 12
to 13 'a place of a picture'
drive press '^Mars$' RadioButton
answered 13
to 14 'a point of a picture'
drive at 470 300
answered 14
to 15 'places in order'
for place in Mercury Earth Mars; do drive press "^$place\$" Button; done
answered 15
to 16 'places in pairs'
drive press '^Mercury$' Button
drive press '^Earth$' Button
answered 16
to 17 'pictures onto places'
drive drag 380 217 493 365
answered 17
to 18 'an object set down'
drive drag 390 522 553 329
answered 18
to 19 'a slider'
drive at 683 274
drive keys Right
answered 19
to 20 'a drawing'
drive drag 380 215 600 340
answered 20
to 21 'a file'
drive press '^Choose a file$' Button
sleep 2.5
shot answers-21-asked
drive windows
drive text 'Upload|Safe Exam' | head -12
drive press '^OK$' Button
answered 21
to 22 'a sound'
drive press '^Play$' Button
answered 22
to 23 'a hint'
drive press '^Mars$' RadioButton
drive press '^Hint$' Button
answered 23
to 24 'an interaction of its own'
drive press 'Number of moons' Edit
drive type '2'
answered 24

say the end
drive press '^Review$' Button
sleep 2
seen answers-review 45
drive press '^End the (test|examination)$' Button
sleep 1.5
drive press '^End the (test|examination)$' Button
sleep 3
seen answers-ended 20
drive press 'Leave Safe Exam Browser'
for _ in 1 2 3 4 5 6 7 8 9 10; do seb_runs || break; sleep 1; done
if seb_runs; then echo "it still runs"; else echo "it has ended"; fi
keep_seb_logs answers

say what the platform holds
attempt=$(staff get '/v1/examinations/{answers}/entries?limit=10' | grep -o 'att_[0-9a-z]*' | head -1)
staff get "/v1/attempts/$attempt/result/document" > "$KEPT/result.xml"
node -e '
  const text = require("node:fs").readFileSync(process.argv[1], "utf8");
  for (const [, name, inside] of text.matchAll(/<itemResult[^>]*identifier="([^"]+)"[^>]*>([\s\S]*?)<\/itemResult>/g))
    for (const [, variable, given] of inside.matchAll(/<responseVariable[^>]*identifier="([^"]+)"[^>]*>[\s\S]*?<candidateResponse>?([\s\S]*?)(?:<\/candidateResponse>|<\/responseVariable>)/g))
      console.log(name, variable, [...given.matchAll(/<value[^>]*>([\s\S]*?)<\/value>/g)].map(([, value]) => value.slice(0, 60)).join(" ; ") || "(none)");' "$(cygpath -m "$KEPT/result.xml")" | head -80
fi

say with the clipboard and files allowed
part=mended
password=$(password mended)
begin mended
for number in $(seq 2 11); do to "$number" '' > /dev/null; done
say question 11, an essay
essay mended
drive keys Ctrl+V
answered 11
for number in $(seq 12 21); do to "$number" '' > /dev/null; done
say question 21, a file
printf '%%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 72 72]>>endobj\ntrailer<</Root 1 0 R>>\n%%%%EOF\n' > "$(cygpath "$USERPROFILE")/Downloads/report.pdf"
drive press '^Choose a file$' Button
sleep 2
drive press '^Downloads$'
sleep 0.5
drive keys Right
sleep 1
drive press 'report.pdf'
sleep 0.5
shot mended-21-window
drive press '^Select$' Button
answered 21

# An answer that the network did not take is kept on the device: whether it is
# still there once the browser was left by the quit password, and once it was
# broken off.
again() {
  start_proxy
  sleep 2
  open_seb "$work/mended.seb" 'Code on your slip' "$password"
  drive press 'Code on your slip' Edit
  drive type "$(staff code mended 1)"
  await 15 'You are in'
  staff admit-one mended 1 | cut -c1-200
  await 15 "$1"
  sleep 2
  seen "$2" 30
  tail -n 40 "$KEPT/logs/requests.log" | grep -E 'POST kernel|PUT kernel' | cut -c1-140
}
to 22 'a sound' > /dev/null
to 23 'answered without a network, and the browser left by the quit password'
kill $proxy
drive press '^Mars$' RadioButton
await 30 'offline' Text
seen offline-1 30
cache=$(cygpath "$LOCALAPPDATA")/SafeExamBrowser/Cache
du -sh "$cache"
leave_seb "$password"
sleep 1
ls "$cache" 2> /dev/null | head -5 || true
[ -d "$cache" ] && echo "the profile is still there" || echo "the profile is gone"
keep_seb_logs offline-1
again 'Question 23 of' offline-1-again
to 24 'answered without a network, and the browser broken off'
kill $proxy
drive press 'Number of moons' Edit
drive type '2'
await 30 'offline' Text
seen offline-2 30
end_seb offline-2
[ -d "$cache" ] && echo "the profile is still there" || echo "the profile is gone"
again 'Question 24 of' offline-2-again
leave_seb "$password"
end_seb mended

say an attempt loaded again and again
for name in idle busy; do
  staff draft "$name" places-en 1 '{"safe_exam_browser":true}'
  staff settings "$name" "$(cygpath -m "$work/settings")" '{"allowVirtualMachine":true,"allowScreenSharing":true,"enableInjected":true}'
  staff configuration "$name" "$(cygpath -m "$work/$name.seb")"
  staff keys "$name" "$(key_of "$work/$name.seb" 2> /dev/null)"
  staff publish "$name"
done
told=$(wc -l < "$KEPT/logs/requests.log")
for name in idle busy; do
  say "$name"
  printf '{"code":"%s","loads":40,"after":500}' "$(staff code "$name" 1)" > "$work/told.json"
  loads=()
  if [ "$name" = busy ]; then
    for _ in 1 2 3 4 5 6; do
      node -e 'for (;;);' &
      loads+=($!)
    done
  fi
  open_seb "$work/$name.seb" 'Code on your slip|You are in|Question' "$(staff get "/v1/examinations/{$name}/safe-exam-browser-quit-password" | sed -E 's/.*"quit_password": ?"([^"]+)".*/\1/')"
  for _ in $(seq 40); do
    staff admit "$name" | grep -q '"admitted":1' && break
    sleep 0.5
  done
  for _ in $(seq 24); do
    sleep 5
    tail -n "+$((told + 1))" "$KEPT/logs/requests.log" | grep -q 'loaded 40 times again\| 403 \|not there' && break
  done
  sleep 3
  shot "$name"
  [ ${#loads[@]} = 0 ] || kill "${loads[@]}"
  tail -n "+$((told + 1))" "$KEPT/logs/requests.log" > "$work/$name.log"
  told=$(wc -l < "$KEPT/logs/requests.log")
  echo "the page was loaded $(grep -c 'with the script' "$work/$name.log") times; refused: $(grep -c ' 403 ' "$work/$name.log")"
  node -e '
    const text = require("node:fs").readFileSync(process.argv[1], "utf8");
    const pages = [...text.matchAll(/PAGE (\{.*\})/g)].flatMap(([, line]) => { try { return [JSON.parse(line)]; } catch { return []; } });
    const at = (what) => pages.filter((page) => page.what === what).map(({ at }) => at).sort((a, b) => a - b);
    for (const what of ["the script runs", "the interface gives", "the content is loaded", "the page is loaded"]) console.log(what, "after ms:", at(what).join(" "));
    console.log("already there as the script runs:", pages.filter(({ what, value }) => what === "the script runs" && value !== "no interface").length);' "$(cygpath -m "$work/$name.log")"
  grep -E ' 403 |not there' "$work/$name.log" | cut -c1-600 | head
  grep -E ' (GET|POST) kernel' "$work/$name.log" | cut -c1-260 | head -4
  staff get "/v1/examinations/{$name}/entries?limit=5" | cut -c1-700
  leave_seb "$(password "$name")"
  end_seb "$name"
done
echo '{}' > "$work/told.json"

say the device check without a microphone
staff draft checked places-en 1 '{"safe_exam_browser":true,"device_check":"sound_and_microphone"}'
staff settings checked "$(cygpath -m "$work/settings")" "{$RUN}"
staff configuration checked "$(cygpath -m "$work/checked.seb")"
staff keys checked "$(key_of "$work/checked.seb" 2> /dev/null)"
staff publish checked
open_seb "$work/checked.seb" 'Code on your slip' "$(password checked)"
drive press 'Code on your slip' Edit
drive type "$(staff code checked 1)"
await 15 'You are in'
staff admit checked
await 15 '^Play the sound$' Button
seen check-1 30
drive press '^Play the sound$' Button
await 8 'heard it' Button
seen check-2 30
drive press '^Yes, I heard it' Button
await 5 '^Record$' Button
sleep 1
drive press '^Record$' Button
sleep 3
seen check-3 30
leave_seb "$(password checked)"
end_seb checked

# This version takes no key that a program presses, whatever the settings say.
if [ "${1:-}" != rest ]; then
say an older version
product=$(powershell -NoProfile -Command '(Get-ItemProperty HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\* | Where-Object { $_.DisplayName -like "*Safe Exam Browser*" -and $_.PSChildName -like "{*" }).PSChildName' | tr -d '\r' | head -1)
[ -z "$product" ] || MSYS_NO_PATHCONV=1 msiexec.exe /x "$product" /qn /norestart
sleep 2
install_seb v3.10.2 SEB_3.10.2.920_x64_Setup.msi fa5a3b95f5f1e5380f71c5e9db7b4fbeb583262eeffefc598ace3665e98d02c3
echo "the key of the older version: $(key_of "$work/checked.seb" 2> /dev/null)"
open_seb "$work/checked.seb" 'Code on your slip' "$(password checked)"
drive set 'Code on your slip' "$(staff code checked 1)"
sleep 5
seen older-version 30
tail -4 "$KEPT/logs/requests.log" | cut -c1-400
end_seb older-version
fi

[ "${1:-}" != rest ] || source "$here/needs.sh"

say the services
grep -a ' 4[0-9][0-9] ' "$KEPT/logs/requests.log" | cut -c1-240 | head -20
kill $proxy
wsl.exe --terminate provatia | tr -d '\0\r'
