# Taking data out

How everything held of one candidate, or of a whole organisation, is read into files, with the endpoints of the other pages. An administrator does it, whose role has every scope.

| Asked | Give |
|---|---|
| What is held about a person | [`take_candidate`](#one-candidate) |
| Everything, before the [organisation is removed](../operating.md#removing-an-organisation) | [`take_organisation`](#an-organisation) |
| How many responses each marker marked | [The count of marks](#marks-of-each-marker) |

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

## One candidate

`take_candidate` takes the candidate's reference, and a folder to create:

```sh
take_candidate() (
  set -euo pipefail
  reference=$1 folder=$2
  starting="starts_with=$(jq --raw-input --raw-output @uri <<<"$reference")"
  record=$(every /v1/candidate-records "$starting" |
    jq --raw-output --arg reference "$reference" 'select(.reference == $reference) | .id')
  mkdir "$folder"
  staff "$PROVATIA_PLATFORM_URL/v1/candidate-records/$record" > "$folder/candidate-record.json"
  every /v1/audit-records "resource=$record" > "$folder/audit-records.jsonl"
  every "/v1/candidate-records/$record/results" > "$folder/results.jsonl"
  take_attempts "$folder" < "$folder/results.jsonl"
  groups=$(every /v1/groups)
  for group in $(jq --raw-output '.id' <<<"$groups"); do
    member=$(every /v1/candidate-records "group=$group&$starting" | jq --arg record "$record" 'select(.id == $record)')
    test -z "$member" || jq --arg group "$group" 'select(.id == $group)' <<<"$groups" >> "$folder/groups.jsonl"
  done
  examinations=$(every /v1/examinations | jq --raw-output '.id')
  for examination in $examinations; do
    entries=$(every "/v1/examinations/$examination/observation" "$starting" |
      jq --raw-output --arg record "$record" 'select(.candidate_record == $record) | .id')
    for entry in $entries; do
      staff "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/entries/$entry/record" > "$folder/$entry.json"
    done
  done
)
take_candidate 2027-0041 /tmp/provatia-candidate
ls /tmp/provatia-candidate
```

```text
att_01mafvjmw6ewbv80660fayb885.json
att_01mafvjp0qe8dvv5j5mn1cwz3x.json
audit-records.jsonl
candidate-record.json
ent_01mafvjkn8f3fsyq8f1m5c4s7e.json
ent_01mafvjnv7e6ytjmbk0vr2x9da.json
results.jsonl
```

| File | Holds |
|---|---|
| `candidate-record.json` | The name, the reference, and the access needs |
| `groups.jsonl` | The groups they are in; absent without one |
| `results.jsonl` | Each examination in which they made an attempt, with its scores, rank, and score reports |
| `<attempt>.json`, `<attempt>-<file>` | Each answer, comment, score, mark, and correction, each [withdrawal](examinations.md#withdrawal) with its reason, and each file they uploaded |
| `<entry>.json` | [What happened](invigilation.md#record-of-an-entry) in each examination they were entered in: admissions, incidents, interventions, withdrawals with their reasons, and when each answer was saved |
| `audit-records.jsonl` | Who changed their record, and when |

Read the folder before you hand it over: the comments of markers, the incidents, and the reasons were written for staff.

An entry without an attempt stands in no list of the record, so each examination of the organisation is asked for one, and each group for the candidate: one request for each.

| Left out | Instead |
|---|---|
| An attempt still open | Take it once it has ended |
| The [photo](candidates.md#photos), of which `has_photo` says that one is held, for the days of `photo_retention_days` | The organisation gives the file it stored. Provatia's smaller copy of it is read from 24 hours before an examination opens until its close |
| The PDF document of a score report, which the candidate alone downloads | Its values are in `results.jsonl` and `<attempt>.json` |

A learner who came through the [LTI tool](../lti-tool.md) has no candidate record: their attempts are the kernel's, by [candidate](../kernel-api/results.md).

## An organisation

`take_organisation` takes a folder to create. Close the examinations first, since an attempt still open is left out:

```sh
take_organisation() (
  set -euo pipefail
  folder=$1
  mkdir "$folder" "$folder/exports"
  for list in groups staff-members platform-credentials content examinations audit-records; do
    every "/v1/$list" > "$folder/$list.jsonl"
  done
  records=$(every /v1/candidate-records | jq --raw-output '.id')
  for record in $records; do
    staff "$PROVATIA_PLATFORM_URL/v1/candidate-records/$record" | jq --compact-output . >> "$folder/candidate-records.jsonl"
  done
  for group in $(jq --raw-output '.id' "$folder/groups.jsonl"); do
    every /v1/candidate-records "group=$group" > "$folder/$group.jsonl"
  done
  jq --slurp --compact-output '(.[] | select(.kind == "test") | {test: .id, test_version: .version}),
    (map(select(.kind == "item") | {item: .id, version}) | range(0; length; 20) as $first | {items: .[$first:$first + 20]})' \
    "$folder/content.jsonl" > "$folder/exports.jsonl"
  number=0
  while read -r export; do
    number=$((number + 1))
    staff "$PROVATIA_PLATFORM_URL/v1/exports" --json "$export" > "$folder/exports/$number.zip"
  done < "$folder/exports.jsonl"
  for examination in $(jq --raw-output '.id' "$folder/examinations.jsonl"); do
    held=$folder/$examination
    mkdir "$held"
    every "/v1/examinations/$examination/entries" > "$held/entries.jsonl"
    every "/v1/examinations/$examination/incidents" > "$held/incidents.jsonl"
    every "/v1/examinations/$examination/results" > "$held/results.jsonl"
    take_attempts "$held" < "$held/results.jsonl"
    for entry in $(jq --raw-output '.id' "$held/entries.jsonl"); do
      staff "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/entries/$entry/record" > "$held/$entry.json"
    done
  done
)
take_organisation /tmp/provatia-organisation
ls /tmp/provatia-organisation/exports
```

```text
1.zip
2.zip
```

| File | Holds |
|---|---|
| `candidate-records.jsonl`, `groups.jsonl`, `<group>.jsonl` | Each candidate, each group, and the members of each |
| `staff-members.jsonl`, `platform-credentials.jsonl` | Who had access, without a secret |
| `content.jsonl` | The item bank |
| `exports/<number>.zip` | Its tests and items, in their latest versions, as [QTI packages](item-bank.md#exporting-content), which another system imports. The line of that number in `exports.jsonl` says what each holds |
| `examinations.jsonl`, `<examination>/entries.jsonl`, `<examination>/incidents.jsonl` | Each examination, its candidates, and its incidents |
| `<examination>/results.jsonl`, `<attempt>.json`, `<attempt>-<file>`, `<entry>.json` | What the files of [one candidate](#one-candidate) hold, for all of them |
| `audit-records.jsonl` | The audit trail |

- What is left out for [one candidate](#one-candidate) is left out here too.
- A package takes at most 128 MiB: where one is refused, take fewer items than 20 at a time.
- An examination gives its results as a [table](results.md#exporting-the-results) and as [QTI documents](results.md#results-as-qti-documents) too, for a system that reads those.

## Marks of each marker

The marks each marker recorded in the last 30 days, such as for their pay. A former staff member whose name was removed is named by their identifier:

```sh
every /v1/staff-members > /tmp/provatia-staff.jsonl
every /v1/audit-records "action=mark.record&from=$(jq --null-input --raw-output 'now - 2592000 | floor | todate')" |
  jq --slurp --slurpfile staff /tmp/provatia-staff.jsonl '($staff | INDEX(.id)) as $staff
    | group_by(.actor) | map({marker: ($staff[.[0].actor].display_name // .[0].actor), marks: length})'
```

```json
[{ "marker": "Rina Halim", "marks": 1 }]
```
