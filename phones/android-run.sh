#!/usr/bin/env bash
# Runs scenarios on Android phones, one machine for each argument, which names
# the settings, the version of Android, and the scenarios, such as
#   android-run.sh "36 look entry" "PHONES_LOCALE=en-US 36 entry"
# It ends with 1, since the machine keeps the pictures of a failed run alone.
set -uo pipefail
all=("$@")
words=()
for word in ${all[$((SHARD - 1))]}; do
  case $word in *=*) export "${word?}" ;; *) words+=("$word") ;; esac
done
api=${words[0]}
export PHONES_WORK=/tmp/phones PHONES_PICTURES=$PWD/tools/phones/test-results
mkdir -p "$PHONES_PICTURES" "$PHONES_WORK/logs"
echo "== $api: ${words[*]:1}"
bash phones/install.sh >"$PHONES_WORK/install.txt" 2>&1 || { cat "$PHONES_WORK/install.txt"; exit 1; }
tail -1 "$PHONES_WORK/install.txt"
target/debug/provatia-programmes write-simulations "$PHONES_WORK/kept/simulations" >"$PHONES_WORK/logs/simulations.log" 2>&1 || tail -3 "$PHONES_WORK/logs/simulations.log"
bash phones/emulator.sh "$api" || exit 1
export PATH=$ANDROID_HOME/platform-tools:$PATH
node phones/run.mjs android "${words[@]:1}" 2>&1
echo "the scenarios ended with $?"
tail -c 200000 "$PHONES_WORK/logs/requests.log" >"$PHONES_PICTURES/requests.log"
adb logcat -d -s chromium:V cr_*:W ActivityManager:I 2>/dev/null | tail -400 >"$PHONES_PICTURES/logcat.txt"
exit 1
