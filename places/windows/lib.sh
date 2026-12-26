# What the runs on Windows share, by sourcing this file.
# shellcheck shell=bash
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
work=$(mktemp -d)
shots=$KEPT/shots
mkdir -p "$shots" "$KEPT/logs"
application="/c/Program Files/SafeExamBrowser/Application/SafeExamBrowser.exe"
configuration_tool="/c/Program Files/SafeExamBrowser/Configuration/SEBConfigTool.exe"

say() { echo; echo "=== $(date +%T) $*"; }

build_driver() {
  local framework=/c/Windows/Microsoft.NET/Framework64/v4.0.30319
  "$framework/csc.exe" -nologo -optimize -platform:x64 -out:"$(cygpath -w "$work/drive.exe")" -r:System.Drawing.dll \
    -r:"$(cygpath -w "$framework/WPF/UIAutomationClient.dll")" -r:"$(cygpath -w "$framework/WPF/UIAutomationTypes.dll")" \
    -r:"$(cygpath -w "$framework/WPF/WindowsBase.dll")" "$(cygpath -w "$here/drive.cs")"
}
drive() { "$work/drive.exe" "$@"; }

# Waits as `drive wait` does, and follows the screen to another desktop.
await() {
  local until=$((SECONDS + $1)) told
  shift
  until told=$(drive wait 1 "$@"); do
    ((SECONDS < until)) || { echo "$told"; return 1; }
  done
  echo "$told"
}

count=0
# A picture of the screen, named by its place in the run and by what it shows.
shot() {
  count=$((count + 1))
  local name
  name=$(printf '%03d-%s.png' "$count" "$1")
  drive shot "$(cygpath -w "$shots/$name")"
  echo "    picture $name at $(date +%T) on $(drive desktop | tr -d '\r')"
}

seb_runs() { tasklist 2>/dev/null | grep -i '^SafeExamBrowser' | grep -v -i -q '^SafeExamBrowser.Service'; }

# Ends what is left of Safe Exam Browser, and keeps its logs under the name $1.
end_seb() {
  local logs
  logs=$(cygpath "$LOCALAPPDATA")/SafeExamBrowser/Logs
  taskkill //F //T //IM SafeExamBrowser.exe >/dev/null 2>&1
  taskkill //F //IM SafeExamBrowser.Client.exe >/dev/null 2>&1
  sleep 2
  drive back
  keep_seb_logs "$1"
}
keep_seb_logs() {
  local logs
  logs=$(cygpath "$LOCALAPPDATA")/SafeExamBrowser/Logs
  mkdir -p "$KEPT/logs/$1"
  mv "$logs"/* "$KEPT/logs/$1/" 2>/dev/null
  ls "$KEPT/logs/$1"
}

# The window of the machine's own agent, which covers the others, is put away,
# and so is what Windows says of its paging file on some of the machines.
resize_screen() {
  taskkill //F //IM SystemPropertiesPerformance.exe > /dev/null 2>&1
  powershell -NoProfile -Command "Set-DisplayResolution -Width ${1:-1366} -Height ${2:-768} -Force" | tr -d '\0\r' | grep .
  drive minimize 'hosted-compute-agent'
  drive windows
}

install_seb() {
  powershell -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$here/install-seb.ps1")" -Tag "$1" -Name "$2" -Digest "$3" \
    -Work "$(cygpath -w "$work/seb")" -Log "$(cygpath -w "$KEPT/logs/seb-install.log")"
}
install_newest_seb() {
  install_seb v3.10.3 SEB_3.10.3.960_x64_Setup.msi e5aaf3de9037d5a361186eb0fc18562f5a83179d4bf53ec3092061e0fece0ccb
}

# Waits until the browser has the screen, on the desktop of its own that it
# makes, so that nothing of the usual desktop is taken for its page.
own_desktop() {
  for _ in $(seq 40); do
    [ "$(drive desktop | tr -d '\r')" = Default ] || return 0
    sleep 1
  done
  echo "it has no desktop of its own"
  return 1
}

# Opens the configuration at $1, or the link, and waits until its page has the
# element named $2. A session that was broken off is unlocked with $3. With
# usual_desktop set, the configuration asks for no desktop of its own.
open_seb() {
  local what=$1
  [ ! -e "$what" ] || what=$(cygpath -w "$what")
  "$application" "$what" > /dev/null 2>&1 &
  [ -n "${usual_desktop:-}" ] || own_desktop
  await 45 "$2|^Unlock$"
  local button
  for _ in 1 2 3; do
    button=$(drive wait 1 '^Unlock$' Button | tr -d '\r') || break
    echo "it is locked"
    shot locked
    # The field stands before the button, and has no name.
    [[ $button =~ ([0-9]+),([0-9]+)\ [0-9]+x[0-9]+$ ]] && drive at $((BASH_REMATCH[1] - 120)) $((BASH_REMATCH[2] + 14))
    drive type "$3"
    drive keys Enter
    await 8 "$2"
    sleep 1
  done
}

# Leaves by the button of the taskbar and the quit password $1.
leave_seb() {
  drive press '^Terminate Session$' Button
  sleep 1
  drive type "$1"
  drive keys Enter
  for _ in 1 2 3 4 5 6 7 8 9 10; do seb_runs || break; sleep 1; done
  if seb_runs; then echo "it still runs"; else echo "it has ended"; fi
}

# Prints the Browser Exam Key that the configuration tool shows for the
# configuration at $1, and leaves the tool. Its Config Key goes to the log.
key_of() {
  local key
  "$configuration_tool" "$(cygpath -w "$1")" > /dev/null 2>&1 &
  {
    drive wait 40 '^ ?Exam$' TabItem
    shot "tool-$(basename "$1" .seb)"
    drive windows
    drive press '^ ?Exam$' TabItem
    sleep 1
    shot "tool-exam-$(basename "$1" .seb)"
    drive tree 'SEB Configuration|Safe Exam' | grep -i 'key'
    echo "the tool shows the Config Key $(drive value textBoxConfigurationKey)"
  } >&2
  key=$(drive value textBoxBrowserExamKey | tr -d '\r')
  echo "the tool shows the Browser Exam Key $key" >&2
  taskkill //F //IM SEBConfigTool.exe > /dev/null 2>&1
  echo "$key"
}

# Writes the settings that Provatia writes for the page $3 of laboratory.mjs, with
# those of a machine of a run and $1 beside them, as the configuration $2.
laboratory_settings() {
  node -e '
    const { createHash } = require("node:crypto");
    const settings = { startURL: "http://127.0.0.1:9000" + process.argv[2], quitURL: "http://127.0.0.1:9000/quit", quitURLConfirm: false, allowQuit: true,
      hashedQuitPassword: createHash("sha256").update("k7m2-qxr9-4tnd").digest("hex"), sebConfigPurpose: 0, sendBrowserExamKey: true,
      browserWindowWebView: 3, URLFilterEnable: true,
      URLFilterRules: [{ action: 1, active: true, expression: "^http://127\\.0\\.0\\.1:9000/", regex: true }],
      browserMediaCaptureMicrophone: true, browserMediaCaptureCamera: false,
      allowVirtualMachine: true, allowScreenSharing: true, enableInjected: true, ...JSON.parse(process.argv[1]) };
    process.stdout.write(JSON.stringify(settings));' "$1" "${3:-/}" > "$work/$2.json"
  node "$here/seb-file.mjs" "$(cygpath -w "$work/$2.json")" "$(cygpath -w "$work/$2.seb")"
}
