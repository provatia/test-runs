#!/usr/bin/env bash
# Opens Safe Exam Browser for macOS with the settings that Provatia writes, on
# the page of windows/laboratory.mjs, which tells what it gives a page and
# which keys its requests bring: as they are written, then on this virtual
# machine, in Apple's assessment mode, and in the browser's own kiosk mode,
# which lets pictures be taken.
set -uo pipefail
cd "$(dirname "$0")/../.."
work=$(mktemp -d)
mkdir -p "$KEPT/logs"
say() { echo; echo "=== $(date +%T) $*"; }
told=0
since() {
  tail -n "+$((told + 1))" "$KEPT/logs/laboratory.log" | cut -c1-900
  told=$(wc -l < "$KEPT/logs/laboratory.log")
}

say the machine
sw_vers
sysctl -n hw.model machdep.cpu.brand_string
csrutil status
system_profiler SPAudioDataType | head -20
system_profiler SPDisplaysDataType | head -20

source places/macos/seb-lib.sh

say the laboratory
node places/windows/laboratory.mjs 9000 > "$KEPT/logs/laboratory.log" 2>&1 &
settings() {
  node -e '
    const { createHash } = require("node:crypto");
    process.stdout.write(JSON.stringify({ startURL: "http://127.0.0.1:9000/", quitURL: "http://127.0.0.1:9000/quit", quitURLConfirm: false, allowQuit: true,
      hashedQuitPassword: createHash("sha256").update("k7m2-qxr9-4tnd").digest("hex"), sebConfigPurpose: 0, sendBrowserExamKey: true,
      browserWindowWebView: 3, URLFilterEnable: true,
      URLFilterRules: [{ action: 1, active: true, expression: "^http://127\\.0\\.0\\.1:9000/", regex: true }],
      browserMediaCaptureMicrophone: true, browserMediaCaptureCamera: false, ...JSON.parse(process.argv[1]) }));' "$1" > "$work/$2.json"
  node places/windows/seb-file.mjs "$work/$2.json" "$work/$2.seb"
}
# Opens the configuration $1, and looks after 6 s and after $2 more.
open_seb() {
  touch "$work/started"
  open -a "$app" "$work/$1.seb"
  sleep 6
  seen "$1"
  sleep "$2"
  seen "$1-later"
  since
}

say the settings of Provatia
settings '{}' as-written
open_seb as-written 6
look press '^(Quit|OK)$' 'Safe Exam Browser'
sleep 3
seen as-written-answered
since
end_seb as-written
grep -h -E 'ERROR|SERIOUS|AAC|virtual|Full Disk|Location' "$KEPT"/logs/as-written/*.log | cut -c1-400 | head -30

say on this virtual machine
settings '{"allowVirtualMachine":true}' machine
open_seb machine 8
for _ in 1 2 3 4 5; do
  look press '^(Allow|Allow While Using App|Skip|Continue|OK)$'
  sleep 3
  seen machine-answered
done
since
end_seb machine
grep -h -E 'ERROR|SERIOUS|AAC|ssessment|Full Disk|Location' "$KEPT"/logs/machine/*.log | cut -c1-400 | head -60

say what an administrator grants before the examination
sudo sqlite3 '/Library/Application Support/com.apple.TCC/TCC.db' 'SELECT service, client, auth_value FROM access ORDER BY 1' | head -40
grant

say granted, in the assessment mode of macOS
settings '{"allowVirtualMachine":true,"hideWiFiControls":true}' granted
open_seb granted 10
look press '^(Allow|Skip|Continue|OK)$'
sleep 3
seen granted-answered
since
look key 12 command
sleep 2
seen granted-asked-to-quit
look type 'k7m2-qxr9-4tnd'
look key 36
sleep 5
seen granted-quit
if seb_runs; then echo "it still runs"; else echo "it has ended"; fi
since
end_seb granted
grep -h -E 'ERROR|SERIOUS|AAC|ssessment' "$KEPT"/logs/granted/*.log | cut -c1-400 | head -40

say granted, in the kiosk mode of the browser, which lets pictures be taken
settings '{"allowVirtualMachine":true,"hideWiFiControls":true,"allowScreenCapture":true,"allowWindowCapture":true,"lockdownModePolicy":1}' pictures
open_seb pictures 8
look press 'Choose File'
sleep 3
seen pictures-file-field
look press '^(OK|Cancel)$' 'Safe Exam Browser'
look press 'Ask for the microphone'
sleep 3
seen pictures-microphone
since
look press 'Play a sound'
sleep 1
look press 'New window'
sleep 3
seen pictures-new-window
since
look press '^Quit$'
sleep 5
seen pictures-quit-link
if seb_runs; then echo "it still runs"; else echo "it has ended"; fi
since
end_seb pictures
grep -h -E 'ERROR|SERIOUS' "$KEPT"/logs/pictures/*.log | cut -c1-400 | head -40
