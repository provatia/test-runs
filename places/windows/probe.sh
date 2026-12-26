#!/usr/bin/env bash
# What a Windows machine of GitHub lets a run do, and what Safe Exam Browser
# gives a page under the settings that Provatia writes, tried on a page of
# this directory, without Provatia.
set -uo pipefail
source "$(dirname "$0")/lib.sh"

say the machine
powershell -NoProfile -Command 'Get-CimInstance Win32_ComputerSystem | Format-List Manufacturer,Model,NumberOfLogicalProcessors,TotalPhysicalMemory; Get-CimInstance Win32_VideoController | Format-List Name,CurrentHorizontalResolution,CurrentVerticalResolution; (Get-CimInstance Win32_OperatingSystem).Caption; whoami; query session; Get-Culture | Format-List Name; [Threading.Thread]::CurrentThread.CurrentUICulture.Name'
build_driver && echo "the driver is built"
drive desktop
drive windows
shot desktop

say the size of the screen
powershell -NoProfile -Command 'Set-DisplayResolution -Width 1366 -Height 768 -Force; Get-DisplayResolution' | head -5
shot resized

say PostgreSQL
powershell -NoProfile -Command 'Set-Service postgresql-x64-17 -StartupType Manual; Start-Service postgresql-x64-17; Get-Service postgresql-x64-17 | Format-List Status'
PGPASSWORD=root "/c/Program Files/PostgreSQL/17/bin/psql.exe" --host=127.0.0.1 --username=postgres --command='select version()'

say WSL
wsl.exe --status 2>&1 | tr -d '\0\r' | head
releases=https://dl-cdn.alpinelinux.org/alpine/latest-stable/releases/x86_64
curl -sSf "$releases/latest-releases.yaml" -o "$work/releases.yaml"
name=$(grep -o 'alpine-minirootfs-[0-9.]*-x86_64.tar.gz' "$work/releases.yaml" | head -1)
digest=$(grep -A 12 "file: $name" "$work/releases.yaml" | grep sha256 | awk '{print $2}' | tr -d '"')
curl -sSf "$releases/$name" -o "$work/alpine.tar.gz"
echo "$digest  $work/alpine.tar.gz" | sha256sum --check
wsl.exe --import trial "$(cygpath -w "$work/trial")" "$(cygpath -w "$work/alpine.tar.gz")" --version 1 2>&1 | tr -d '\0\r'
MSYS_NO_PATHCONV=1 wsl.exe -d trial -- /bin/uname -a 2>&1 | tr -d '\0\r'
MSYS_NO_PATHCONV=1 wsl.exe -d trial -- /bin/sh -c 'nc -z -w 3 127.0.0.1 5432 && echo "PostgreSQL is reached from there"' 2>&1 | tr -d '\0\r'

say Safe Exam Browser
powershell -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$here/install-seb.ps1")" -Tag v3.10.3 -Name SEB_3.10.3.960_x64_Setup.msi \
  -Digest e5aaf3de9037d5a361186eb0fc18562f5a83179d4bf53ec3092061e0fece0ccb -Work "$(cygpath -w "$work/seb")" -Log "$(cygpath -w "$KEPT/logs/seb-install.log")"
reg query 'HKCR\sebs\shell\open\command' //ve 2>&1 | head -5

node "$here/laboratory.mjs" 9000 > "$KEPT/logs/laboratory.log" 2>&1 &
laboratory=$!
sleep 1

# The settings that Provatia writes, for the page of this directory, and what
# the arguments add.
settings() {
  node -e '
    const { createHash } = require("node:crypto");
    const settings = { startURL: "http://127.0.0.1:9000/", quitURL: "http://127.0.0.1:9000/quit", quitURLConfirm: false, allowQuit: true,
      hashedQuitPassword: createHash("sha256").update("k7m2-qxr9-4tnd").digest("hex"), sebConfigPurpose: 0, sendBrowserExamKey: true,
      browserWindowWebView: 3, URLFilterEnable: true,
      URLFilterRules: [{ action: 1, active: true, expression: "^http://127\\.0\\.0\\.1:9000/", regex: true }],
      browserMediaCaptureMicrophone: true, browserMediaCaptureCamera: false, ...JSON.parse(process.argv[1]) };
    process.stdout.write(JSON.stringify(settings));' "$1" > "$work/$2.json"
  node "$here/seb-file.mjs" "$(cygpath -w "$work/$2.json")" "$(cygpath -w "$work/$2.seb")"
}
open_seb() {
  "$application" "$(cygpath -w "$work/$1.seb")" > /dev/null 2>&1 &
}

say A: the settings as Provatia writes them
settings '{}' as-written
open_seb as-written
for second in 3 4 6; do sleep "$second"; shot "a-as-written"; done
drive windows
drive text
drive press '^OK$' Button
sleep 3
shot a-after-ok
seb_runs && echo "it still runs"
end_seb a-as-written

say B: a virtual machine allowed, and nothing else
settings '{"allowVirtualMachine":true}' machine-allowed
open_seb machine-allowed
for second in 5 6 8; do sleep "$second"; shot "b-machine-allowed"; done
drive windows
drive text | head -60
drive press 'Light field'
drive type ' typed'
sleep 1
shot b-typed
end_seb b-machine-allowed
cat "$KEPT/logs/laboratory.log" | cut -c1-900
wc -l < "$KEPT/logs/laboratory.log"

say C: pictures and keys of programs allowed too
settings '{"allowVirtualMachine":true,"allowScreenSharing":true,"enableInjected":true}' pictures-allowed
open_seb pictures-allowed
drive wait 40 'Light field'
shot c-open
drive tree | head -150
for field in 'Light field' 'Shadow field'; do
  say "the clipboard in $field"
  drive press "$field" Edit
  drive keys End
  drive type ' four'
  drive keys Ctrl+A Ctrl+X
  sleep 1
  drive tree | grep "Edit"
  drive keys Ctrl+V
  sleep 1
  drive tree | grep "Edit"
  shot c-clipboard
done
for button in 'Play a sound' 'Ask for the microphone' 'Ask for the camera' 'File field' 'Choose by a picker' 'Download' 'New window' 'Elsewhere'; do
  say "$button"
  drive press "$button"
  sleep 3
  shot "c-$(tr ' A-Z' '-a-z' <<<"$button")"
  drive windows
  drive text | grep -v -E 'Laboratory|^(Text|Document|Edit)' | head -30
  drive press '^OK$' Button 2>/dev/null | head -1
  sleep 1
done

say the way out by the taskbar
drive tree | grep -v Document | head -80
shot c-before-quit
drive press '(?i)quit|beenden|terminate' Button
sleep 2
shot c-quit-asked
drive windows
drive text | head -40
drive type 'wrong-word-here'
drive keys Enter
sleep 2
shot c-wrong-password
drive text | head -40
drive press '^OK$' Button
sleep 1
drive press '(?i)quit|beenden|terminate' Button
sleep 2
drive type 'k7m2-qxr9-4tnd'
drive keys Enter
sleep 6
shot c-right-password
seb_runs && echo "it still runs" || echo "it has ended"
end_seb c-pictures-allowed

say D: broken off, and opened again
open_seb pictures-allowed
drive wait 40 'Light field'
taskkill //F //IM SafeExamBrowser.Client.exe
sleep 5
shot d-client-killed
drive windows
drive text | head
end_seb d-client-killed
open_seb pictures-allowed
sleep 15
shot d-opened-again
drive windows
drive text | head -60
drive type 'k7m2-qxr9-4tnd'
drive keys Enter
sleep 3
shot d-unlocked
drive windows
say the quit address
drive press '^Quit$' Hyperlink
sleep 6
shot d-quit-address
seb_runs && echo "it still runs" || echo "it has ended"
end_seb d-opened-again

say the laboratory
cut -c1-1500 "$KEPT/logs/laboratory.log"
kill $laboratory
