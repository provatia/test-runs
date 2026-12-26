# Taking data out

How everything held of one candidate, or of a whole organisation, is taken out. An administrator does it, whose role has every scope.

| Asked | Give |
|---|---|
| What is held about a person | [Their archive](#one-candidate) |
| Everything, before the [organisation is removed](../operating.md#removing-an-organisation) | [`take_organisation`](#an-organisation) |
| How many responses each marker marked | [The count of marks](#marks-of-each-marker) |

## One candidate

`GET /v1/candidate-records/{record}/export` returns a ZIP archive of what is held about a candidate, for the person who asks for a copy. In Indonesia an organisation owes it within 3 × 24 hours of the request, with the trail of what was done to their data ([Law 27 of 2022](https://jdih.komdigi.go.id/produk_hukum/view/id/832/t/undang-undang-nomor-27-tahun-2022), articles 7 and 32). It needs the scope of each part: `candidates:read`, `audit:read`, `examinations:read`, `invigilation:read`, `results:read`, `content:read`, and `marks:read`. The audit trail holds each such export as `candidate.export`:

```sh
ani=$(staff "$PROVATIA_PLATFORM_URL/v1/candidate-records?starts_with=2027-0041" | jq --raw-output '.data[0].id')
staff "$PROVATIA_PLATFORM_URL/v1/candidate-records/$ani/export" > /tmp/provatia-candidate.zip
unzip -p /tmp/provatia-candidate.zip candidate.json \
  | jq '[.examinations[] | {title, awaiting_release, attempts: (.attempts | length)}]'
```

```json
[
  { "title": "Mars", "awaiting_release": false, "attempts": 1 },
  { "title": "Mars, second sitting", "awaiting_release": false, "attempts": 1 },
  { "title": "Mars, resit", "awaiting_release": false, "attempts": 0 },
  { "title": "Mars, examination hall", "awaiting_release": true, "attempts": 0 }
]
```

| In `candidate.json` | Holds |
|---|---|
| `candidate_record`, `groups` | The name, the reference, the access needs, and the groups they are in |
| `audit_records` | Who changed their record, and when |
| `examinations` | Each examination they were entered in: |
| `entry` | their room, their time, the parts they chose, and their scores from elsewhere |
| `record` | [what happened](invigilation.md#record-of-an-entry): admissions, incidents, interventions, withdrawals with their reasons, and when each answer was saved |
| `rank`, `rank_before_rescoring`, `score_reports`, `attempts` | the rank, the one before the last [rescoring](results.md#rescoring-an-examination) where that changed it, the reports, and [the result](results.md#the-result-of-an-attempt) of each completed attempt, with each answer, comment, score, mark, and correction, and without the right answers |

Beside it stands each file they uploaded, as `<attempt>-<file>` with the extension of the name they gave it, such as `.docx`. Read the archive before you hand it over: the comments of markers, the incidents, and the reasons were written for staff.

| Left out | Instead |
|---|---|
| The rank, the reports, and the attempts where `awaiting_release` is `true`, since the results are not [released](results.md#release) | Export it again after the release. Where none follows, since the entry is withdrawn, its candidate made no attempt or cancelled the result of each, or the examination lets its candidates read nothing, they are in it from the close on |
| An attempt still open | Export it again once it has ended |
| The [photo](candidates.md#photos), of which `has_photo` says that one is held, for the days of `photo_retention_days` | The organisation gives the file it stored. Provatia's smaller copy of it is read from 24 hours before an examination opens until its close |
| The PDF document of a score report | [Download it](results.md#score-reports) by its number |

A learner who came through the [LTI tool](../lti-tool.md) has no candidate record: the tool's operator [takes out](../lti-tool.md#taking-data-out) which attempts are theirs.

## An organisation

Beside the helpers of the [start page](README.md#an-examination-from-import-to-result), the commands need two more. `every` prints each resource of a list on a line, page after page, and `take_attempts` writes to a folder each completed attempt of the results on its standard input, and the files its candidate uploaded:

```sh
every() {
  local page cursor=
  while
    page=$(staff "$PROVATIA_PLATFORM_URL$1?${2:-}$cursor") || return
    jq --compact-output '.data[]' <<<"$page"
    jq --exit-status '.next_cursor' <<<"$page" >/dev/null
  do
    cursor="&cursor=$(jq --raw-output '.next_cursor' <<<"$page")"
  done
}
take_attempts() {
  local attempt attempts file files
  attempts=$(jq --raw-output '.attempts[] | select(.status != "in_progress") | .attempt') || return
  for attempt in $attempts; do
    staff "$PROVATIA_PLATFORM_URL/v1/attempts/$attempt/result" > "$1/$attempt.json" || return
    files=$(jq --raw-output '.items[].responses | .. | .file? // empty | .id' "$1/$attempt.json")
    for file in $files; do
      staff "$PROVATIA_PLATFORM_URL/v1/attempts/$attempt/files/$file" > "$1/$attempt-$file" || return
    done
  done
}
```

`take_organisation` takes a folder to create. Close the examinations first, since an attempt still open is left out:

```sh
take_organisation() (
  set -euo pipefail
  folder=$1
  mkdir "$folder" "$folder/content"
  staff "$PROVATIA_PLATFORM_URL/v1/organization" > "$folder/organization.json"
  for list in groups staff-members platform-credentials content audit-records; do
    every "/v1/$list" > "$folder/$list.jsonl"
  done
  for list in candidate-records examinations; do
    identifiers=$(every "/v1/$list" | jq --raw-output '.id')
    for identifier in $identifiers; do
      staff "$PROVATIA_PLATFORM_URL/v1/$list/$identifier" | jq --compact-output . >> "$folder/$list.jsonl"
    done
  done
  for group in $(jq --raw-output '.id' "$folder/groups.jsonl"); do
    every /v1/candidate-records "group=$group" > "$folder/$group.jsonl"
  done
  jq --raw-output '"\(.id) \(.state)"' "$folder/examinations.jsonl" | while read -r examination state; do
    held=$folder/$examination
    mkdir "$held"
    staff "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/markers" > "$held/markers.json"
    every "/v1/examinations/$examination/entries" > "$held/entries.jsonl"
    every "/v1/examinations/$examination/incidents" > "$held/incidents.jsonl"
    for entry in $(jq --raw-output '.id' "$held/entries.jsonl"); do
      staff "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/entries/$entry/record" > "$held/$entry.json"
    done
    test "$state" != draft || continue
    every "/v1/examinations/$examination/results" > "$held/results.jsonl"
    take_attempts "$held" < "$held/results.jsonl"
    test "$state" = closed || continue
    staff "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/report" > "$held/report.json"
  done
  {
    jq --raw-output '"\(.id) \(.version)"' "$folder/content.jsonl"
    jq --raw-output '"\(.test) \(.test_version)"' "$folder/examinations.jsonl"
    find "$folder" -name 'att_*.json' -exec jq --raw-output '.items[] | "\(.item) \(.version)"' {} +
  } | sort -u | while read -r content version; do
    case $content in
      tst_*) export="{\"test\": \"$content\", \"test_version\": $version}" ;;
      itm_*) export="{\"items\": [{\"item\": \"$content\", \"version\": $version}]}" ;;
      *)
        staff "$PROVATIA_PLATFORM_URL/v1/content/$content/versions/$version" > "$folder/content/$content-$version.xml"
        continue
        ;;
    esac
    staff "$PROVATIA_PLATFORM_URL/v1/exports" --json "$export" > "$folder/content/$content-$version.zip"
  done
)
take_organisation /tmp/provatia-organisation
jq --raw-output 'select(.state == "draft") | .title' /tmp/provatia-organisation/examinations.jsonl
```

```text
Mars, draft
```

| File | Holds |
|---|---|
| `organization.json` | How long the organisation keeps closed examinations and photos |
| `candidate-records.jsonl`, `groups.jsonl`, `<group>.jsonl` | Each candidate, each group, and the members of each |
| `staff-members.jsonl`, `platform-credentials.jsonl` | Who had access, without a secret |
| `content.jsonl` | The item bank |
| `content/<test>-<version>.zip`, `content/<item>-<version>.zip` | Each test and item as a [QTI package](item-bank.md#exporting-content), which another system imports: its latest version, each that an examination offers, and each that scored an answer |
| `content/<section>-<version>.xml`, `content/<stimulus>-<version>.xml` | The QTI document of each question set and passage |
| `examinations.jsonl`, `<examination>/markers.json`, `<examination>/entries.jsonl`, `<examination>/incidents.jsonl` | Each examination with its settings, the [markers chosen](marking.md#who-marks-an-examination) for it, its candidates, and its incidents |
| `<examination>/results.jsonl`, `<attempt>.json`, `<attempt>-<file>`, `<entry>.json` | Each entry's scores, rank, and score reports; [the result](results.md#the-result-of-an-attempt) of each completed attempt, and the files uploaded in it; and [what happened](invigilation.md#record-of-an-entry) to each entry. A draft has no results |
| `<examination>/report.json` | The [report](invigilation.md#report-of-an-examination) of each closed examination: who was there, what happened, and the signatures of its staff, those under the reports of its rooms included |
| `audit-records.jsonl` | The audit trail |

Every version of an item that scored an answer is there:

```sh
find /tmp/provatia-organisation -name 'att_*.json' -exec jq --raw-output '.items[] | "\(.item)-\(.version).zip"' {} + |
  sort -u | (cd /tmp/provatia-organisation/content && xargs ls) >/dev/null
```

- An attempt still open, the photos, and the PDF documents of score reports are left out, as for [one candidate](#one-candidate), and the [event log](events.md), which is kept for 90 days.
- The [keys](results.md#score-reports) that verify the organisation's score reports are deleted with it. Keep what the address of the keys, which each printed score report names, answers before that, so that a report can be verified later.
- An examination gives its results as a [table](results.md#exporting-the-results) and as [QTI documents](results.md#results-as-qti-documents) too, for a system that reads those.

## Marks of each marker

The marks each staff member recorded in the last 30 days, such as for their pay. A former staff member whose name was removed is named by their identifier:

```sh
every /v1/staff-members > /tmp/provatia-staff.jsonl
every /v1/audit-records "action=mark.record&from=$(at -2592000)" |
  jq --slurp --slurpfile staff /tmp/provatia-staff.jsonl '($staff | INDEX(.id)) as $staff
    | map(select(.actor | startswith("stf_"))) | group_by(.actor) | map({marker: ($staff[.[0].actor].display_name // .[0].actor), marks: length})'
```

```json
[{ "marker": "Rina Halim", "marks": 3 }]
```
