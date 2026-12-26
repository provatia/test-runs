# NVDA with a synthesizer that writes down what is heard, by sourcing this
# file after serve.sh: `nvda <name> <language>` starts it, and writes what it
# says to $KEPT/heard-<name>.log; `end_nvda` ends it. Firefox asks nobody to
# pin it, and $firefox_settings is the user.js of a profile, but for the
# languages.
# shellcheck shell=bash
say NVDA
mkdir -p "$work/nvda"
curl --silent --show-error --fail --location --output "$work/nvda/nvda.exe" https://github.com/nvaccess/nvda/releases/download/release-2026.3.3/nvda_2026.3.3.exe
(cd "$work/nvda" && echo '30825468ff67afa161c7be0ba28560faa5a93a16a99f7e374a0f966612aeeb8e *nvda.exe' | sha256sum --check) || exit
powershell -NoProfile -Command "Get-AuthenticodeSignature '$(cygpath -w "$work/nvda/nvda.exe")' | Format-List Status, @{n='Signer';e={\$_.SignerCertificate.Subject}}" | tr -d '\r' | grep .
"$work/nvda/nvda.exe" --create-portable-silent --portable-path="$(cygpath -w "$work/nvda/copy")"
for _ in $(seq 60); do [ -e "$work/nvda/copy/nvda.exe" ] && [ -e "$work/nvda/copy/nvda.ini" -o -d "$work/nvda/copy/userConfig" ] && break; sleep 1; done
sleep 3
ls "$work/nvda/copy" | head -20
mkdir -p "$work/nvda/settings/scratchpad/synthDrivers"
cp "$places/heard/nvda/nvda.ini" "$work/nvda/settings/"
cp "$places/heard/nvda/heard.py" "$work/nvda/settings/scratchpad/synthDrivers/"
nvda() {
  HEARD=$(cygpath -w "$KEPT/heard-$1.log") "$work/nvda/copy/nvda.exe" --config-path="$(cygpath -w "$work/nvda/settings")" \
    --log-file="$(cygpath -w "$KEPT/logs/nvda-$1.log")" --log-level=12 --lang="$2" > /dev/null 2>&1 &
  for _ in $(seq 40); do [ -s "$KEPT/heard-$1.log" ] && break; sleep 0.5; done
  sleep 2
  cat "$KEPT/heard-$1.log"
}
end_nvda() {
  "$work/nvda/copy/nvda.exe" --quit
  sleep 3
  taskkill //F //IM nvda.exe > /dev/null 2>&1
  return 0
}

mkdir -p "/c/Program Files/Mozilla Firefox/distribution"
cat > "/c/Program Files/Mozilla Firefox/distribution/policies.json" <<'JSON'
{ "policies": {
  "Certificates": { "ImportEnterpriseRoots": true },
  "DontCheckDefaultBrowser": true,
  "OfferToSaveLogins": false,
  "OverrideFirstRunPage": "",
  "UserMessaging": { "ExtensionRecommendations": false, "FeatureRecommendations": false, "MoreFromMozilla": false, "SkipOnboarding": true, "UrlbarInterventions": false, "WhatsNew": false }
} }
JSON
# shellcheck disable=SC2034 # the scripts that source this file read it
firefox_settings='user_pref("security.enterprise_roots.enabled", true);
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("termsofuse.bypassNotification", true);
user_pref("signon.rememberSignons", false);
user_pref("media.navigator.streams.fake", true);
user_pref("media.navigator.permission.disabled", true);'
