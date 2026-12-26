# Safe Exam Browser for macOS, from its maker, and what drives it. Sourced
# after say, work, and KEPT are there.
# shellcheck shell=bash
mkdir -p "$KEPT/shots" "$KEPT/logs" "$KEPT/windows"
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
seb_runs() { pgrep -f 'Safe Exam Browser.app/Contents/MacOS' > /dev/null; }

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
# Grants the browser what an administrator grants before the examination.
grant() {
  for service in kTCCServiceSystemPolicyAllFiles kTCCServiceAccessibility kTCCServiceScreenCapture; do
    sudo sqlite3 '/Library/Application Support/com.apple.TCC/TCC.db' \
      "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier, flags) VALUES ('$service', '$identifier', 0, 2, 4, 1, 0, 'UNUSED', 0)"
  done
  sqlite3 "$HOME/Library/Application Support/com.apple.TCC/TCC.db" \
    "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, indirect_object_identifier_type, indirect_object_identifier, flags) VALUES ('kTCCServiceMicrophone', '$identifier', 0, 2, 4, 1, 0, 'UNUSED', 0)"
}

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
