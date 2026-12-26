#!/usr/bin/env bash
# Starts a small, cheap Android phone in the emulator of an Ubuntu machine:
# 720 x 1600 pixels at 320 dpi, 2 GB of memory, in Indonesian, with the
# keyboard on its screen, the authority of install.sh among those the phone's
# owner added, and Chrome past its first run.
#   emulator.sh <api, such as 36>
set -euo pipefail
api=$1
: "${PHONES_WORK:=/tmp/phones}"
: "${PHONES_LOCALE:=id-ID}"
: "${PHONES_SIZE:=720x1600}"
: "${PHONES_DENSITY:=320}"
: "${PHONES_MEMORY:=2048}"
logs=$PHONES_WORK/logs
mkdir -p "$logs"
sdk=$ANDROID_HOME
export PATH=$sdk/platform-tools:$sdk/emulator:$sdk/cmdline-tools/latest/bin:$PATH
image="system-images;android-$api;google_apis;x86_64"
begun=$SECONDS
# Both are under the licence that the machine's image has accepted.
sdkmanager --install emulator "$image" >"$logs/sdk.log" 2>&1 </dev/null || { tail -5 "$logs/sdk.log"; exit 1; }
echo "the image of $api came after $((SECONDS - begun)) s"
sudo chmod 666 /dev/kvm
export ANDROID_AVD_HOME=$HOME/avds
mkdir -p "$ANDROID_AVD_HOME"
echo no | avdmanager create avd --force --name phone --package "$image" --device pixel_2 >"$logs/avd.log" 2>&1 || { tail -5 "$logs/avd.log"; exit 1; }
config=$ANDROID_AVD_HOME/phone.avd/config.ini
[ -f "$config" ] || { echo "no phone: $(tail -3 "$logs/avd.log")"; exit 1; }
set_config() { sed -i "/^$1 *=/d" "$config"; echo "$1=$2" >> "$config"; }
set_config hw.lcd.width "${PHONES_SIZE%x*}"
set_config hw.lcd.height "${PHONES_SIZE#*x}"
set_config hw.lcd.density "$PHONES_DENSITY"
set_config hw.ramSize "$PHONES_MEMORY"
set_config hw.keyboard no
set_config hw.mainKeys no
set_config hw.audioInput yes
set_config hw.audioOutput yes
set_config disk.dataPartition.size 4G
set_config skin.name "$PHONES_SIZE"
set_config skin.path "$PHONES_SIZE"
# A sound card that plays into nothing, and a microphone that hears a tone.
if ! command -v pactl >/dev/null; then
  sudo apt-get install --yes --no-install-recommends pulseaudio pulseaudio-utils >"$logs/apt.log" 2>&1 || true
fi
pulseaudio --start --exit-idle-time=-1 2>/dev/null || true
for name in speaker voice; do pactl load-module module-null-sink sink_name=$name >/dev/null || true; done
pactl set-default-sink speaker || true
pactl set-default-source voice.monitor || true
node phones/voice.mjs "$PHONES_WORK/voice.wav" 20 || true
nohup sh -c "while paplay --device=voice '$PHONES_WORK/voice.wav'; do :; done" >"$logs/voice.log" 2>&1 &
echo "the sources of sound: $(pactl list short sources 2>&1 | cut -f2 | tr '\n' ' ') the default is $(pactl get-default-source 2>&1)"
QEMU_AUDIO_DRV=pa nohup "$sdk/emulator/emulator" -avd phone -no-window -no-boot-anim -no-snapshot -gpu swiftshader_indirect \
  -memory "$PHONES_MEMORY" -cores "${PHONES_CORES:-4}" -accel on -timezone Asia/Jakarta -change-locale "$PHONES_LOCALE" \
  -allow-host-audio ${PHONES_EMULATOR_OPTIONS:-} >"$logs/emulator.log" 2>&1 &
disown
until [ "$(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do
  ((SECONDS - begun < 600)) || { tail -20 "$logs/emulator.log"; exit 1; }
  sleep 1
done
echo "the phone started after $((SECONDS - begun)) s"
adb root >/dev/null; sleep 2; adb wait-for-device
# A new language starts the system anew, and a phone at its first start goes
# on for a while: it stands once its home screen has been in front for 8 s.
language() { adb shell getprop persist.sys.locale 2>/dev/null | tr -d '\r'; }
in_front() { adb shell dumpsys activity activities 2>/dev/null | grep -q 'ResumedActivity.*[Ll]auncher'; }
for ((turn = 0; turn < 90; turn += 1)); do
  grep -q "Restarting framework" "$logs/emulator.log" && { echo "the system started anew in $PHONES_LOCALE after $((SECONDS - begun)) s"; sleep 6; break; }
  sleep 1
done
still=0
while ((still < 8)); do
  ((SECONDS - begun < 600)) || { echo "the home screen never stood: $(language)"; adb shell dumpsys activity activities | grep -i resumed; break; }
  if [ "$(language)" = "$PHONES_LOCALE" ] && in_front; then ((still += 1)); else still=0; fi
  sleep 1
done
adb root >/dev/null; sleep 1; adb wait-for-device
adb shell pm grant com.android.chrome android.permission.POST_NOTIFICATIONS
# The option alone leaves the phone deaf on these machines.
adb emu avd hostmicon 2>&1 | tail -1 || true
sleep 1
echo "who listens to the sound of the machine: $(pactl list short source-outputs 2>&1 | tr '\n' ';'); the tone: $(pactl list short sink-inputs 2>&1 | tr '\n' ';') $(tail -1 "$logs/voice.log" 2>/dev/null)"
echo "its home screen stands after $((SECONDS - begun)) s"
adb shell 'settings put global window_animation_scale 0; settings put global transition_animation_scale 0; settings put global animator_duration_scale 1'
adb shell 'settings put secure show_ime_with_hard_keyboard 1; settings put system screen_off_timeout 1800000; svc power stayon false'
adb shell "cmd alarm set-timezone Asia/Jakarta" 2>/dev/null || true
# The authority, as one the owner of the phone added, which Chrome trusts.
if [ -s "$PHONES_WORK/tls/ca.pem" ]; then
  hash=$(openssl x509 -subject_hash_old -noout -in "$PHONES_WORK/tls/ca.pem")
  adb push "$PHONES_WORK/tls/ca.pem" "/data/local/tmp/$hash.0" >/dev/null
  adb shell "mkdir -p /data/misc/user/0/cacerts-added && cp /data/local/tmp/$hash.0 /data/misc/user/0/cacerts-added/ &&
    chown -R system:system /data/misc/user/0/cacerts-added && chmod 755 /data/misc/user/0/cacerts-added &&
    chmod 644 /data/misc/user/0/cacerts-added/* && restorecon -R /data/misc/user/0/cacerts-added"
fi
adb shell "echo 'chrome --disable-fre --no-default-browser-check --no-first-run ${PHONES_CHROME_FLAGS:-}' > /data/local/tmp/chrome-command-line; chmod 644 /data/local/tmp/chrome-command-line"
adb shell am set-debug-app --persistent com.android.chrome
adb shell am force-stop com.android.chrome
adb shell dumpsys package com.android.chrome | grep -m2 versionName || echo "no Chrome"
adb shell 'getprop persist.sys.locale; getprop ro.product.locale; getprop ro.build.version.release; wm size; wm density; settings get secure default_input_method'
adb shell cat /proc/meminfo | head -2
