#!/usr/bin/env bash
# What NVDA says on arrival at each question of the player, in Chrome and in
# Firefox: as the player is, and with the mend that mended.js tries on it.
# BUILD=<run> names the run of places/build.sh whose programs it serves.
set -uo pipefail
source "$(dirname "$0")/lib.sh"
say the machine
build_driver
resize_screen
export TOLD=$(cygpath -m "$work/told.json")
SCRIPT=$(cygpath -m "$(cd "$here/.." && pwd)/heard/mended.js")
export SCRIPT
echo '{}' > "$work/told.json"
source "$here/serve.sh"
staff draft walked places-en 4 '{"device_check":"none"}' && staff publish walked
source "$here/nvda-lib.sh"

walk() {
  local browser=$1 candidate=$2 name=$1-$3
  say "$name"
  # The proxy adds the script to the page while the file holds a code.
  [ "$3" = mended ] && echo '{"code":"mended"}' > "$work/told.json" || echo '{}' > "$work/told.json"
  nvda "$name" en
  if [ "$browser" = chrome ]; then
    "/c/Program Files/Google/Chrome/Application/chrome.exe" --no-first-run --no-default-browser-check --start-maximized --lang=en \
      --use-fake-ui-for-media-stream --use-fake-device-for-media-stream --user-data-dir="$(cygpath -w "$work/$name")" "$exams/candidate/" > /dev/null 2>&1 &
  else
    mkdir -p "$work/$name"
    printf 'user_pref("intl.accept_languages", "en");\n%s\n' "$firefox_settings" > "$work/$name/user.js"
    "/c/Program Files/Mozilla Firefox/firefox.exe" -no-remote -profile "$(cygpath -w "$work/$name")" "$exams/candidate/" > /dev/null 2>&1 &
  fi
  await 40 'Code on your slip'
  sleep 5
  node "$(cygpath -m "$places/heard/in-player.mjs")" walked "$candidate" 11 "$(cygpath -m "$KEPT/heard-$name.log")" \
    "$(cygpath -m "$work/drive.exe")" 2>&1 | tee "$KEPT/$name.txt"
  shot "$name"
  taskkill //F //IM "$browser.exe" > /dev/null 2>&1
  end_nvda
}
walk chrome 1 as-it-is
walk firefox 2 as-it-is
walk chrome 3 mended
walk firefox 4 mended
kill "$proxy"
wsl.exe --terminate provatia | tr -d '\0\r'
