# Of the access needs of a candidate, those that the browser itself has to
# give, a voice that reads aloud and the checking of spelling: in the player in
# Safe Exam Browser, with the settings that Provatia writes and with spelling
# allowed, and on a page of my own in that browser and in the others of the
# machine. Sourced by provatia-answers.sh, whose services it uses.
# shellcheck shell=bash
say 'the voices that this Windows has'
powershell -NoProfile -Command 'Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).GetInstalledVoices() | ForEach-Object { "SAPI: " + $_.VoiceInfo.Name + ", " + $_.VoiceInfo.Culture }' | tr -d '\r'
powershell -NoProfile -Command 'Get-ChildItem HKLM:\SOFTWARE\Microsoft\Speech_OneCore\Voices\Tokens -ErrorAction SilentlyContinue | ForEach-Object { "OneCore: " + $_.PSChildName }' | tr -d '\r'

read_and_spell() {
  begin "$1"
  drive press '^Read-aloud$'
  sleep 0.8
  seen "$1-offered" 12
  drive press '^Read the question aloud$' Button
  sleep 0.6
  seen "$1-reading" 12
  sleep 5
  seen "$1-read" 12
  drive press '^Spell checking$'
  local number
  for number in $(seq 2 11); do to "$number" '' > /dev/null; done
  drive press 'Explain why Mars looks red' Edit
  drive type 'The rivver carries more watter in Januarry. '
  sleep 2
  shot "$1-spelled"
  leave_seb "$(password "$1")"
  end_seb "$1"
}
offered='{"safe_exam_browser":true,"offered_needs":[{"support":"spoken"},{"support":"spell-checker-on-screen"}]}'
say 'reading aloud and spelling in the player, with the settings of Provatia'
examination needs "{$RUN}" "$offered"
read_and_spell needs
say 'the same, with spelling allowed'
examination spelled "{$RUN,\"allowSpellCheck\":true}" "$offered"
read_and_spell spelled

node "$(cygpath -m "$here/laboratory.mjs")" 9000 > "$KEPT/logs/voices.log" 2>&1 &
voices=$!
told_voices=0
# Speaks on my page in what stands open, and looks at its two fields.
speak() {
  await 20 '^Speak$' Button
  sleep 4.5
  drive press '^Speak$' Button
  for _ in $(seq 60); do tail -n "+$((told_voices + 1))" "$KEPT/logs/voices.log" | grep -q 'spoken, all' && break; sleep 1; done
  drive press 'Checked field' Edit
  drive keys End
  drive type ' '
  sleep 2
  shot "voices-$1"
  tail -n "+$((told_voices + 1))" "$KEPT/logs/voices.log" | grep -v '"head\|content loaded\|GET ' | cut -c1-900
  told_voices=$(wc -l < "$KEPT/logs/voices.log")
}
for browser in chrome msedge firefox; do
  say "my page in $browser"
  profile=$(cygpath -w "$work/voices-$browser")
  mkdir -p "$work/voices-$browser"
  case $browser in
    chrome) program=("/c/Program Files/Google/Chrome/Application/chrome.exe" --no-first-run --no-default-browser-check --start-maximized "--user-data-dir=$profile") ;;
    msedge) program=("/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe" --no-first-run --no-default-browser-check --start-maximized "--user-data-dir=$profile") ;;
    firefox) program=("/c/Program Files/Mozilla Firefox/firefox.exe" -no-remote -profile "$profile") ;;
  esac
  "${program[@]}" http://127.0.0.1:9000/voices > /dev/null 2>&1 &
  speak "$browser"
  taskkill //F //T //IM "$browser.exe" > /dev/null 2>&1
  sleep 1
done
for settings in '{}' '{"allowSpellCheck":true}'; do
  say "my page in Safe Exam Browser, $settings"
  laboratory_settings "$settings" voices /voices
  open_seb "$work/voices.seb" '^Speak$' k7m2-qxr9-4tnd
  speak seb
  end_seb voices
done
kill $voices
