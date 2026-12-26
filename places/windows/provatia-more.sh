#!/usr/bin/env bash
# What provatia.sh leaves out of an examination in Safe Exam Browser: the quit
# password in the middle of an attempt, a browser whose key is not listed, an
# older version of the browser, and a device check without a microphone.
# BUILD=<run> names the run of places/build.sh whose programs it serves.
set -uo pipefail
source "$(dirname "$0")/lib.sh"
say the machine
build_driver
resize_screen
install_newest_seb
source "$here/serve.sh"
mkdir -p "$KEPT/seen"
TAKEN_IN_SEB='{"safe_exam_browser":true}'
RUN='{"allowVirtualMachine":true,"allowScreenSharing":true,"enableInjected":true}'
told=0
requests() {
  tail -n "+$((told + 1))" "$KEPT/logs/requests.log" | grep -v -E '/(candidate|player|staff)/[^ ]*\.(js|css|woff2|svg)|health' | cut -c1-420 | tail -n "${1:-25}"
  told=$(wc -l < "$KEPT/logs/requests.log")
}
seen() {
  shot "$1"
  drive tree > "$KEPT/seen/$1.txt"
  grep -E '^ *(Text|Button|Edit|RadioButton|CheckBox|Hyperlink|Document|Custom|Group)' "$KEPT/seen/$1.txt" |
    grep -v -E '""( |$)' | sed -E 's/^ +//; s/ [0-9-]+,[0-9-]+ [0-9]+x[0-9]+$//' | awk '!shown[$0]++' | cut -c1-260 | head -n "${2:-45}"
}
examination() {
  local settings=${3:-}
  staff draft "$1" "$2" 3 "${settings:-$TAKEN_IN_SEB}"
  staff settings "$1" "$(cygpath -m "$work/settings")" "$RUN"
  staff configuration "$1" "$(cygpath -m "$work/$1.seb")"
}
password() { staff get "/v1/examinations/{$1}/safe-exam-browser-quit-password" | sed -E 's/.*"quit_password": ?"([^"]+)".*/\1/'; }
begin() {
  drive press 'Code on your slip' Edit
  drive type "$(staff code "$1" "$2")"
  await 15 'You are in'
  staff admit "$1"
  await 15 'You may start'
  drive press '^Start$' Button
  await 20 'Question 1 of'
}

say the examinations
examination quit places-en
staff keys quit "$(key_of "$work/quit.seb" 2> /dev/null)"
staff publish quit
examination unlisted places-en
staff keys unlisted "$(printf 'another computer' | sha256sum | cut -d' ' -f1)"
staff publish unlisted
examination checked places-en '{"safe_exam_browser":true,"device_check":"sound_and_microphone"}'
staff keys checked "$(key_of "$work/checked.seb" 2> /dev/null)"
staff publish checked

say G: the quit password in the middle of an attempt
open_seb "$work/quit.seb" 'Code on your slip' "$(password quit)"
begin quit 1
sleep 1
drive press '^Next$' Button
await 15 'Question 2 of'
requests 5
drive press '^Terminate Session$' Button
sleep 1
seen g-asked 15
drive type 'not the password'
drive keys Enter
sleep 1.5
seen g-refused 15
drive press '^OK$' Button
sleep 1
seen g-goes-on 25
leave_seb "$(password quit)"
shot g-left
keep_seb_logs g-quit
sleep 2
requests 15
echo "--- opened again"
open_seb "$work/quit.seb" 'Code on your slip' "$(password quit)"
drive press 'Code on your slip' Edit
drive type "$(staff code quit 1)"
sleep 4
seen g-opened-again
staff admit-one quit 1
sleep 4
seen g-goes-on-after-admission
requests 25
end_seb g-again

say H: a browser whose key is not listed
open_seb "$work/unlisted.seb" 'Code on your slip' "$(password unlisted)"
drive press 'Code on your slip' Edit
drive type "$(staff code unlisted 1)"
sleep 5
seen h-unlisted
requests 15
drive press 'Open Safe Exam Browser' Hyperlink
sleep 5
seen h-link-pressed-inside
drive windows
requests 15
end_seb h-unlisted

say K: the device check without a microphone
open_seb "$work/checked.seb" 'Code on your slip' "$(password checked)"
drive press 'Code on your slip' Edit
drive type "$(staff code checked 1)"
await 15 'You are in|Play the sound'
sleep 1
seen k-device-check
drive press '^Play the sound$' Button
sleep 3
seen k-played
drive press '^(Yes, I heard it|I heard it)' Button
sleep 1.5
seen k-heard
drive press '^Record$' Button
sleep 3
seen k-recorded
requests 25
end_seb k-checked

say I: an older version
powershell -NoProfile -Command 'Get-ItemProperty HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*,HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\* | Where-Object DisplayName -like "*Safe Exam Browser*" | ForEach-Object { $_.DisplayName + " " + $_.DisplayVersion + " " + $_.PSChildName }' | tr -d '\r'
product=$(powershell -NoProfile -Command '(Get-ItemProperty HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\* | Where-Object { $_.DisplayName -like "*Safe Exam Browser*" -and $_.PSChildName -like "{*" }).PSChildName' | tr -d '\r' | head -1)
[ -z "$product" ] || MSYS_NO_PATHCONV=1 msiexec.exe /x "$product" /qn /norestart
sleep 2
install_seb v3.10.2 SEB_3.10.2.920_x64_Setup.msi fa5a3b95f5f1e5380f71c5e9db7b4fbeb583262eeffefc598ace3665e98d02c3
powershell -NoProfile -Command "(Get-Item 'C:\Program Files\SafeExamBrowser\Application\SafeExamBrowser.exe').VersionInfo.FileVersion" | tr -d '\r'
echo "the key of the older version: $(key_of "$work/quit.seb" 2> /dev/null)"
open_seb "$work/quit.seb" 'Code on your slip' "$(password quit)"
drive press 'Code on your slip' Edit
drive type "$(staff code quit 2)"
sleep 5
seen i-older-version
requests 15
end_seb i-older-version

say the services
grep -v '"level":"info"' "$KEPT/logs/services.log" | tail -30 | cut -c1-500
kill $proxy
wsl.exe --terminate provatia | tr -d '\0\r'
cp "$work"/*.seb "$KEPT/" 2> /dev/null
