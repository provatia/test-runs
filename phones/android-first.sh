#!/usr/bin/env bash
# What an Ubuntu machine brings for the Android emulator.
set -uo pipefail
echo "== machine"
nproc; free -g | head -2; df -h / | tail -1; ls -l /dev/kvm; id -nG
echo "== android"
echo "ANDROID_HOME=${ANDROID_HOME:-none}"
ls "$ANDROID_HOME" "$ANDROID_HOME/licenses" "$ANDROID_HOME/emulator" "$ANDROID_HOME/system-images" 2>&1 | head -60
manager=$(ls -d "$ANDROID_HOME"/cmdline-tools/*/bin/sdkmanager | tail -1); echo "$manager"
"$manager" --version
"$manager" --list 2>/dev/null | grep -E 'system-images;android-3[4-9].*x86_64|^ *emulator' | head -80
for tool in java ffmpeg node pnpm docker nginx openssl; do printf '%s: ' "$tool"; command -v "$tool" || echo none; done
ls target/debug/provatia-kernel target/debug/provatia-platform packages/candidate-interface/dist packages/staff-interface/dist 2>&1 | head -30
