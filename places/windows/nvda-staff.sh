#!/usr/bin/env bash
# An author who writes a question and an invigilator who lets candidates in,
# as somebody hears them through NVDA: in Chrome in English, and in Firefox in
# Indonesian.
# BUILD=<run> names the run of places/build.sh whose programs it serves.
set -uo pipefail
source "$(dirname "$0")/lib.sh"
say the machine
build_driver
resize_screen
source "$here/serve.sh"
node "$(cygpath -m "$places/package.mjs")" "$(cygpath -m "$work/package.zip")" 3600 && staff import "$(cygpath -m "$work/package.zip")"
staff draft Rain places-en 3 '{"device_check":"none"}' && staff publish Rain
staff draft Hujan places-id 3 '{"device_check":"none"}' && staff publish Hujan
source "$here/nvda-lib.sh"

at_the_desk() {
  local browser=$1 language=$2 examination=$3 file
  file=$KEPT/heard-staff-$browser-$language.log
  say "$browser, $language"
  export LABEL=staff-$browser-$language
  nvda "staff-$browser-$language" "$language"
  if [ "$browser" = chrome ]; then
    "/c/Program Files/Google/Chrome/Application/chrome.exe" --no-first-run --no-default-browser-check --start-maximized --lang="$language" \
      --user-data-dir="$(cygpath -w "$work/chrome")" "$exams/" > /dev/null 2>&1 &
  else
    mkdir -p "$work/firefox"
    cat > "$work/firefox/user.js" <<JS
user_pref("intl.accept_languages", "$language, en");
user_pref("security.enterprise_roots.enabled", true);
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("termsofuse.bypassNotification", true);
user_pref("signon.rememberSignons", false);
JS
    "/c/Program Files/Mozilla Firefox/firefox.exe" -no-remote -profile "$(cygpath -w "$work/firefox")" "$exams/" > /dev/null 2>&1 &
  fi
  await 40 "$(if [ "$language" = id ]; then echo 'Alamat email'; else echo 'Email address'; fi)"
  sleep 2
  # As a click on the page, so that the browser is in front.
  drive at 1300 600
  sleep 1
  shot "staff-$browser-$language"
  node "$(cygpath -m "$places/heard/staff.mjs")" nvda "$language" "$examination" "$(cygpath -m "$file")" "$(cygpath -m "$work/drive.exe")" 2>&1 |
    tee "$KEPT/staff-$browser-$language.txt"
  taskkill //F //IM "$browser.exe" > /dev/null 2>&1
  end_nvda
}
at_the_desk chrome en Rain
at_the_desk firefox id Hujan
say the logs
grep -h -A12 'ERROR\|CRITICAL' "$KEPT"/logs/nvda-*.log | head -60
kill $proxy
wsl.exe --terminate provatia | tr -d '\0\r'
