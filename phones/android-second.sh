#!/usr/bin/env bash
# Starts the installation and a phone of one of three versions of Android, and
# opens the entry page in its Chrome: what works, how old its Chrome is, and
# how its keyboard lies on the glass.
set -uo pipefail
apis=(36 37.0 37.2)
api=${apis[$((SHARD - 1))]}
export PHONES_WORK=/tmp/phones
pictures=tools/phones/test-results
mkdir -p "$pictures" "$PHONES_WORK"
bash phones/install.sh > "$PHONES_WORK/install.txt" 2>&1; echo "install ended with $?"; tail -3 "$PHONES_WORK/install.txt"
bash phones/emulator.sh "$api"; echo "emulator ended with $?"
export PATH=$ANDROID_HOME/platform-tools:$PATH
shot() { adb exec-out screencap -p > "$pictures/$api-$1.png"; }
shot home
adb shell am start -a android.intent.action.VIEW -d https://exams.sekolah.test/plain/fields.html com.android.chrome
sleep 12; shot plain
adb forward tcp:9222 localabstract:chrome_devtools_remote
curl -s http://127.0.0.1:9222/json/version; echo; curl -s http://127.0.0.1:9222/json/list | head -40
adb shell input tap 360 620; sleep 3; shot keyboard
adb shell dumpsys input_method | grep -m6 -iE 'mCurMethodId|mInputShown|mImeWindowVis'
adb shell input tap 60 1500; sleep 1; shot numbers
adb shell input tap 60 1500; sleep 1; shot letters
adb shell cmd package list packages | grep -iE 'inputmethod|chrome|webview|browser|gboard|latin'
adb shell am start -a android.intent.action.VIEW -d https://exams.sekolah.test/candidate/ com.android.chrome
sleep 8; shot entry
adb shell input tap 360 700; sleep 3; shot tapped
tail -5 "$PHONES_WORK/logs/emulator.log"; tail -5 "$PHONES_WORK/logs/requests.log"
adb shell ls -la /data/misc/user/0/cacerts-added/
exit 1
