#!/usr/bin/env bash
# What a page can do in Safe Exam Browser under the settings that Provatia
# writes, with those beside them that a machine of a run needs, and whether
# the settings that Provatia might write too change it. LAB names the
# settings: `as-written`, or one of those below.
set -uo pipefail
source "$(dirname "$0")/lib.sh"
say the machine
build_driver
resize_screen
install_newest_seb
node "$(cygpath -m "$here/laboratory.mjs")" 9000 > "$KEPT/logs/laboratory.log" 2>&1 &
laboratory=$!
password=k7m2-qxr9-4tnd

settings() {
  node -e '
    const { createHash } = require("node:crypto");
    const settings = { startURL: "http://127.0.0.1:9000/", quitURL: "http://127.0.0.1:9000/quit", quitURLConfirm: false, allowQuit: true,
      hashedQuitPassword: createHash("sha256").update("k7m2-qxr9-4tnd").digest("hex"), sebConfigPurpose: 0, sendBrowserExamKey: true,
      browserWindowWebView: 3, URLFilterEnable: true,
      URLFilterRules: [{ action: 1, active: true, expression: "^http://127\\.0\\.0\\.1:9000/", regex: true }],
      browserMediaCaptureMicrophone: true, browserMediaCaptureCamera: false,
      allowVirtualMachine: true, allowScreenSharing: true, enableInjected: true, ...JSON.parse(process.argv[1]) };
    process.stdout.write(JSON.stringify(settings));' "$1" > "$work/$2.json"
  node "$here/seb-file.mjs" "$(cygpath -w "$work/$2.json")" "$(cygpath -w "$work/$2.seb")"
}
since() { tail -n "+$((told + 1))" "$KEPT/logs/laboratory.log" | cut -c1-500; told=$(wc -l < "$KEPT/logs/laboratory.log"); }
told=0

clipboard() {
  for field in 'Light field' 'Shadow field'; do
    say "the clipboard in $field, by the keys"
    drive press "$field" Edit
    drive keys End
    drive type ' four'
    drive keys Ctrl+A Ctrl+C
    sleep 0.5
    drive keys End Ctrl+V
    sleep 0.5
    drive tree | grep Edit
    echo "cut and pasted"
    drive keys Ctrl+A Ctrl+X
    sleep 0.5
    drive tree | grep Edit
    drive keys Ctrl+V
    sleep 0.5
    drive tree | grep Edit
    since
  done
  say "the menu of a field"
  drive at 230 180 right
  sleep 1
  shot "$1-menu"
  drive tree | grep -i -E 'menu|copy|paste|cut' | head -20
  drive keys Escape
}

say the settings of Provatia
settings '{}' as-written
open_seb "$work/as-written.seb" 'Light field' $password
since
shot as-written
[ "${1:-}" != all ] || clipboard as-written
[ "${1:-}" != all ] || for button in 'Play a sound' 'Ask for the microphone' 'Ask for the camera' 'Choose by a picker' 'Download' 'New window' 'Elsewhere'; do
  say "$button"
  drive press "^$button"
  sleep 3
  shot "$(tr ' A-Z' '-a-z' <<<"$button")"
  drive windows
  drive text | grep -v -E '^(Text|Document|Edit|Button|Hyperlink): (Laboratory|Light|Shadow|File|Ask|Choose|Play|Quit|Elsewhere|Download|New)' | head -30
  drive press '^(OK|Close|Cancel)$' Button | head -1
  since
  sleep 1
done
say the keys of a browser
drive press 'Light field' Edit
for keys in F5 Ctrl+R Ctrl+P Ctrl+F F11 F12 Alt+Left Ctrl+Plus Ctrl+0 Ctrl+T Ctrl+N Ctrl+W Alt+Tab Alt+F4 Win Ctrl+Escape Escape; do
  drive keys "$keys"
  sleep 1.5
  echo "-- $keys: $(drive windows | tr '\r\n' '  ' | sed -E 's/SafeExamBrowser.Client \[HwndWrapper[^]]*\]\]?//g' | cut -c1-400)"
  shot "key-$keys"
  if drive wait 0 '^No$' Button > /dev/null; then
    drive text 'Reload|Safe Exam' | head -8
    drive press '^No$' Button
  fi
  since
done
say loaded again
drive keys F5
drive wait 5 '^Yes$' Button
drive press '^Yes$' Button
sleep 3
shot loaded-again
since
say the way out
drive press '^Terminate Session$' Button
sleep 1
shot asked-for-the-password
drive windows
drive text | head -12
drive type 'wrong-word-here'
drive keys Enter
sleep 2
shot wrong-password
drive text | head -12
drive press '^OK$' Button
sleep 1
leave_seb $password
shot left
keep_seb_logs as-written

say the clipboard allowed
settings '{"clipboardPolicy":0,"allowUploads":true}' clipboard-allowed
open_seb "$work/clipboard-allowed.seb" 'Light field' $password
since
clipboard allowed
say a file chosen
drive press '^File field' Button
sleep 3
shot file-chosen
drive windows
drive text | head -60
drive keys Escape
since
leave_seb $password
keep_seb_logs clipboard-allowed

say the clipboard blocked
settings '{"clipboardPolicy":1}' clipboard-blocked
open_seb "$work/clipboard-blocked.seb" 'Light field' $password
clipboard blocked
leave_seb $password
keep_seb_logs clipboard-blocked
kill $laboratory
