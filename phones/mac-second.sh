#!/usr/bin/env bash
# The first look at Safari in the simulators: a small iPhone, and one with a
# notch and a bar at its foot.
set -uo pipefail
devices=(iPhone-SE-3rd-generation iPhone-17e)
export PHONES_DEVICE=${devices[$((SHARD - 1))]} PHONES_RUNTIME=iOS-26-5 PHONES_WORK=/tmp/phones
bash phones/mac-setup.sh || { tail -20 /tmp/phones/logs/*.log; exit 1; }
node phones/run.mjs iphone look
status=$?
cp -R /tmp/phones/pictures "$KEPT/" 2>/dev/null
cp /tmp/phones/logs/appium.log "$KEPT/" 2>/dev/null
tail -30 /tmp/phones/logs/requests.log
exit $status
