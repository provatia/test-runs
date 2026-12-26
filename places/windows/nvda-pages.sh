#!/usr/bin/env bash
# What NVDA makes of pages that differ in one thing alone: with `languages`,
# in which language it speaks a page whose script names its language, by when
# the script does it; with `arrivals`, which number it says of a question that
# has just taken the focus. Each in Chrome, Firefox, and Edge, or in those that
# BROWSERS names.
set -uo pipefail
source "$(dirname "$0")/lib.sh"
places=$(cd "$here/.." && pwd)
say the machine
build_driver
resize_screen
source "$here/nvda-lib.sh"
for browser in ${BROWSERS:-chrome firefox msedge}; do
  say "$browser"
  nvda "$browser" "$([ "$1" = languages ] && echo id || echo en)"
  profile=$(cygpath -w "$work/$browser")
  mkdir -p "$work/$browser"
  case $browser in
    chrome) program=("C:/Program Files/Google/Chrome/Application/chrome.exe" --no-first-run --no-default-browser-check --start-maximized "--user-data-dir=$profile") ;;
    msedge) program=("C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe" --no-first-run --no-default-browser-check --start-maximized "--user-data-dir=$profile") ;;
    firefox) echo "$firefox_settings" > "$work/$browser/user.js" && program=("C:/Program Files/Mozilla Firefox/firefox.exe" -profile "$profile") ;;
  esac
  node "$(cygpath -m "$places/heard/$1.mjs")" "$(cygpath -m "$KEPT/heard-$browser.log")" "$(cygpath -m "$work/drive.exe")" "${program[@]}" 2>&1 |
    tee "$KEPT/$1-$browser.txt"
  shot "$browser"
  taskkill //F //IM "$browser.exe" > /dev/null 2>&1
  end_nvda
done
