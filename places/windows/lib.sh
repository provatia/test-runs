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

resize_screen() {
  powershell -NoProfile -Command "Set-DisplayResolution -Width ${1:-1366} -Height ${2:-768} -Force" | tr -d '\0\r' | grep .
}

install_seb() {
  powershell -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$here/install-seb.ps1")" -Tag "$1" -Name "$2" -Digest "$3" \
    -Work "$(cygpath -w "$work/seb")" -Log "$(cygpath -w "$KEPT/logs/seb-install.log")"
}
install_newest_seb() {
  install_seb v3.10.3 SEB_3.10.3.960_x64_Setup.msi e5aaf3de9037d5a361186eb0fc18562f5a83179d4bf53ec3092061e0fece0ccb
}

# Opens the configuration at $1, or the link, and waits until its page has the
# element named $2. A session that was broken off is unlocked with $3.
open_seb() {
  local what=$1
  [ ! -e "$what" ] || what=$(cygpath -w "$what")
  "$application" "$what" > /dev/null 2>&1 &
  await 45 "$2|^Unlock$"
  if drive wait 1 '^Unlock$' Button > /dev/null; then
    echo "it is locked"
    shot locked
    drive type "$3"
    drive keys Enter
    await 20 "$2"
  fi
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
# configuration at $1, and leaves the tool. What else it showed, its Config
# Key among it, goes to the log.
key_of() {
  local keys
  "$configuration_tool" "$(cygpath -w "$1")" > /dev/null 2>&1 &
  {
    drive wait 40 '^ ?Exam$' TabItem
    shot "tool-$(basename "$1" .seb)"
    drive windows
    drive press '^ ?Exam$' TabItem
    sleep 1
    shot "tool-exam-$(basename "$1" .seb)"
    drive tree 'SEB Configuration|Safe Exam' | grep -i -E 'key|= [0-9a-f]{64}|"[0-9a-f]{64}"'
  } >&2
  keys=$(drive tree 'SEB Configuration|Safe Exam' | grep -o -E '[0-9a-f]{64}')
  echo "the tool shows: $keys" >&2
  taskkill //F //IM SEBConfigTool.exe > /dev/null 2>&1
  head -1 <<<"$keys"
}
