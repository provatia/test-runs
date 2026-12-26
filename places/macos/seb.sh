#!/usr/bin/env bash
# Opens Safe Exam Browser for macOS with the settings that Provatia writes, on
# the page of windows/laboratory.mjs, which tells what it gives a page and
# which keys its requests bring: as they are written, then on this virtual
# machine, in Apple's assessment mode, and in the browser's own kiosk mode,
# which lets pictures be taken.
set -uo pipefail
cd "$(dirname "$0")/../.."
work=$(mktemp -d)
mkdir -p "$KEPT/shots" "$KEPT/logs" "$KEPT/windows"
say() { echo; echo "=== $(date +%T) $*"; }
look() { places/macos/look.js "$@"; }
chmod +x places/macos/look.js
app="/Applications/Safe Exam Browser.app"
count=0
seen() {
  count=$((count + 1))
  local name
  name=$(printf '%02d-%s' "$count" "$1")
  screencapture -x "$KEPT/shots/$name.png"
  look windows > "$KEPT/windows/$name.txt" 2>&1
  echo "--- $name at $(date +%T), in front: $(osascript -e 'tell application "System Events" to get name of first process whose frontmost is true' 2>&1)"
  cut -c1-420 "$KEPT/windows/$name.txt" | head -60
}
told=0
since() {
  tail -n "+$((told + 1))" "$KEPT/logs/laboratory.log" | cut -c1-900
  told=$(wc -l < "$KEPT/logs/laboratory.log")
}
seb_runs() { pgrep -f 'Safe Exam Browser.app/Contents/MacOS' > /dev/null; }

say the machine
sw_vers
sysctl -n hw.model machdep.cpu.brand_string
csrutil status
system_profiler SPAudioDataType | head -20
system_profiler SPDisplaysDataType | head -20

say the program
gh release download 3.7.2 --repo SafeExamBrowser/seb-mac --pattern 'SafeExamBrowser-3.7.2.dmg' --dir "$work"
echo "a3e1936174a3e75bbe013f5aaf8a9af9d66c3a6d6ddaced608d0223837f0a8ab  $work/SafeExamBrowser-3.7.2.dmg" | shasum -a 256 -c || exit
hdiutil attach -nobrowse -readonly -mountpoint "$work/mount" "$work/SafeExamBrowser-3.7.2.dmg" | tail -1
ls "$work/mount"
codesign --verify --deep --strict "$work/mount/Safe Exam Browser.app" && codesign --display --verbose=2 "$work/mount/Safe Exam Browser.app" 2>&1 | grep -E 'Identifier|Authority|Timestamp'
spctl --assess --type execute --verbose=2 "$work/mount/Safe Exam Browser.app" || exit
cp -R "$work/mount/Safe Exam Browser.app" /Applications/
hdiutil detach "$work/mount" | tail -1
identifier=$(defaults read "$app/Contents/Info" CFBundleIdentifier)
echo "$identifier $(defaults read "$app/Contents/Info" CFBundleShortVersionString)"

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
keep_logs() {
  mkdir -p "$KEPT/logs/$1"
  find "$HOME/Library/Logs" "$HOME/Library/Containers/$identifier" -path '*Exam*' -name '*.log' -newer "$work/started" -exec cp {} "$KEPT/logs/$1/" \; 2> /dev/null
  ls -l "$KEPT/logs/$1"
}
end_seb() {
  pkill -9 -f 'Safe Exam Browser.app/Contents/MacOS'
  sleep 2
  keep_logs "$1"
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
for service in kTCCServiceSystemPolicyAllFiles kTCCServiceAccessibility kTCCServiceScreenCapture; do
  sudo sqlite3 '/Library/Application Support/com.apple.TCC/TCC.db' \
    "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier, flags) VALUES ('$service', '$identifier', 0, 2, 4, 1, 0, 'UNUSED', 0)"
done
sqlite3 "$HOME/Library/Application Support/com.apple.TCC/TCC.db" \
  "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier, flags) VALUES ('kTCCServiceMicrophone', '$identifier', 0, 2, 4, 1, 0, 'UNUSED', 0)"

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
