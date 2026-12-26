#!/usr/bin/env bash
# Whether Safari, on a Mac and on an iPhone, brings the cookie of an LTI login
# back with the launch, in a frame of the learning platform and at the top:
# pages of my own on two sites, which differ in the cookie alone.
set -uo pipefail
cd "$(dirname "$0")/../.."
work=$(mktemp -d)
mkdir -p "$KEPT/shots"
say() { echo; echo "=== $(date +%T) $*"; }
say the authority and the names
source places/frames/authority.sh "$work"
sudo security authorizationdb write com.apple.trust-settings.admin allow
sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain "$work/authority.crt" && echo "the system trusts it"
echo '127.0.0.1 moodle.campus.test lti.provatia.test' | sudo tee -a /etc/hosts
node places/frames/server.mjs "$work/chain.pem" "$work/server.key" 8443 > "$KEPT/frames.log" 2>&1 &
server=$!
sleep 1
told=0
since() {
  tail -n "+$((told + 1))" "$KEPT/frames.log" | cut -c1-500
  told=$(wc -l < "$KEPT/frames.log")
}
say Safari on this Mac
sw_vers -productVersion
defaults read /Applications/Safari.app/Contents/Info CFBundleShortVersionString
for place in frame top; do
  for way in partitioned unpartitioned; do
    echo "--- $place, $way"
    open -a Safari "https://moodle.campus.test:8443/$place?way=$way"
    for _ in $(seq 20); do grep -q "^page .*$way" <(tail -n "+$((told + 1))" "$KEPT/frames.log") && break; sleep 0.5; done
    screencapture -x "$KEPT/shots/mac-$place-$way.png"
    since
  done
done
osascript -e 'tell application "Safari" to quit'
say Safari on an iPhone
device=$(xcrun simctl list devices available | grep -E 'iPhone' | tail -1 | sed -E 's/.*\(([0-9A-F-]{36})\).*/\1/')
xcrun simctl list devices available | grep "$device"
xcrun simctl boot "$device"
xcrun simctl bootstatus "$device" -b | tail -1
xcrun simctl keychain "$device" add-root-cert "$work/authority.crt"
for place in frame top; do
  for way in partitioned unpartitioned; do
    echo "--- $place, $way"
    xcrun simctl openurl "$device" "https://moodle.campus.test:8443/$place?way=$way"
    for _ in $(seq 60); do grep -q "^page .*$way" <(tail -n "+$((told + 1))" "$KEPT/frames.log") && break; sleep 0.5; done
    xcrun simctl io "$device" screenshot "$KEPT/shots/iphone-$place-$way.png" 2> /dev/null
    since
  done
done
xcrun simctl shutdown "$device"
kill $server
