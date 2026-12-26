#!/usr/bin/env bash
# What NVDA, running as somebody blind signs in with it, says once Safe Exam
# Browser has opened an examination of Provatia: with the desktop of its own
# that the browser makes when the configuration says nothing of it, and with
# the usual desktop, whose shell it ends.
# BUILD=<run> names the run of places/build.sh whose programs it serves.
set -uo pipefail
source "$(dirname "$0")/lib.sh"
say the machine
build_driver
resize_screen
install_newest_seb
source "$here/serve.sh"
source "$here/nvda-lib.sh"
RUN='"allowVirtualMachine":true,"allowScreenSharing":true,"enableInjected":true'
examination() {
  staff draft "$1" places-en 1 '{"safe_exam_browser":true}'
  staff settings "$1" "$(cygpath -m "$work/settings")" "$2"
  staff configuration "$1" "$(cygpath -m "$work/$1.seb")"
  staff keys "$1" "$(key_of "$work/$1.seb" 2> /dev/null)"
  staff publish "$1"
}
say the examinations
examination own-desktop "{$RUN}"
examination usual-desktop "{$RUN,\"createNewDesktop\":false,\"killExplorerShell\":true}"
password() { staff get "/v1/examinations/{$1}/safe-exam-browser-quit-password" | sed -E 's/.*"quit_password": ?"([^"]+)".*/\1/'; }

heard=0
# What was heard since the last time.
tell() {
  sleep "${2:-2}"
  echo "  $1"
  tail -n "+$((heard + 1))" "$log" | sed 's/^/    /'
  heard=$(wc -l < "$log")
}
listen_in() {
  local name=$1
  say "$name"
  log=$KEPT/heard-seb-$name.log
  heard=0
  nvda "seb-$name" en > /dev/null
  tell "NVDA has started"
  open_seb "$work/$name.seb" 'Code on your slip' "$(password "$name")"
  shot "$name-entry"
  tell "the browser is open" 4
  tasklist | grep -i 'nvda' || echo "    NVDA does not run any more"
  drive keys Tab
  tell "Tab"
  drive keys Tab
  tell "Tab"
  drive press 'Code on your slip' Edit
  tell "the field is pressed"
  drive type "$(staff code "$name" 1)"
  await 15 'You are in'
  tell "the code is typed" 4
  staff admit "$name"
  await 15 'You may start'
  tell "admitted" 3
  drive press '^Start$' Button
  await 20 'Question 1 of'
  shot "$name-question"
  tell "started" 5
  drive keys Down
  tell "Down"
  drive keys Down
  tell "Down"
  drive keys Insert+T
  tell "the title asked for"
  leave_seb "$(password "$name")"
  tell "the browser is left" 3
  end_seb "$name"
  end_nvda
}
listen_in own-desktop
listen_in usual-desktop
say the log of NVDA
grep -h -A8 'ERROR\|CRITICAL' "$KEPT"/logs/nvda-seb-*.log | head -40
kill $proxy
wsl.exe --terminate provatia | tr -d '\0\r'
