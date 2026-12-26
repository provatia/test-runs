#!/usr/bin/env bash
# Runs scenarios on iPhones in the simulator, one machine for each argument,
# which names the settings, the kind of iPhone, and the scenarios, such as
#   mac-run.sh "iPhone-SE-3rd-generation look entry" "PHONES_LOCALE=en_US iPhone-17e entry"
# A system that the machine lacks, such as iOS 16.4, is fetched; there the pages
# are opened by simctl alone first, should Appium not drive a system that old.
set -uo pipefail
all=("$@")
words=()
for word in ${all[$((SHARD - 1))]}; do
  case $word in *=*) export "${word?}" ;; *) words+=("$word") ;; esac
done
# A machine of macOS is ended after 120 minutes, and then keeps nothing.
export PHONES_ALL=${PHONES_ALL:-92}
export PHONES_DEVICE=${words[0]} PHONES_RUNTIME=${PHONES_RUNTIME:-iOS-26-5} PHONES_WORK=/tmp/phones
echo "== $PHONES_DEVICE of $PHONES_RUNTIME: ${words[*]:1}"
bash phones/mac-setup.sh || { tail -20 /tmp/phones/logs/*.log; exit 1; }
if [ "${PHONES_RUNTIME#iOS-26}" = "$PHONES_RUNTIME" ]; then
  tail -30 /tmp/phones/logs/phone.log
  node phones/old.mjs 2>&1
fi
node phones/run.mjs iphone "${words[@]:1}" 2>&1
status=$?
cp -R /tmp/phones/pictures "$KEPT/" 2>/dev/null
cp /tmp/phones/logs/appium.log /tmp/phones/logs/requests.log "$KEPT/" 2>/dev/null
exit $status
