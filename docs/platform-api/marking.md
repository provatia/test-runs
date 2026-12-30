# Marking

How a marker, a staff member or a platform credential with `marks:write`, finds what there is to mark, takes a response, and records a mark, which `specs/platform/marking` requires. An item whose outcomes await a score in the kernel's result becomes a response to mark once the platform [learns](../platform.md#following-the-kernel) that the attempt is completed; its identifier, `rsp_…`, names nothing of the candidate, the entry, the attempt, or the result.

```mermaid
stateDiagram-v2
  state "awaiting first mark" as first
  state "awaiting second mark" as second
  state "awaiting adjudication" as adjudication
  [*] --> first: the kernel completes the attempt, an outcome awaiting a score
  first --> settling: marked, with one marker
  first --> second: marked, with two
  second --> settling: marked, and the two resolved
  second --> adjudication: marked, and the two too far apart
  adjudication --> settling: marked by a third, or one of the two marks changed, and they are resolved
  settling --> settled: the kernel holds the scores
  settling --> first: the kernel refuses the scores
  settled --> settling: a mark changed, or a score corrected, or let go by a rescoring
  settled --> adjudication: one of two marks changed, and they are too far apart
  first --> settling: a rescoring allows again what was refused
```

The examination of this page admits automatically. Ani Wulandari has taken it, with an essay that awaits a mark, and Budi Santoso's attempt is in progress:

```sh
sitting=$(admitted_by=automatic held "Mars, second sitting" "$record" "$budi")
sit "$(enter "$sitting" 2027-0041)"
entry_token=$(enter "$sitting" 2027-0042)
api --request POST "$PROVATIA_PLATFORM_URL/v1/entry/attempts" --header "Authorization: Bearer $entry_token" >/dev/null
```

## The marking settings

An examination states `marking`, how each response of it is marked, when it is [created](examinations.md#creating-an-examination) and, while it is a draft, in a change:

| Member | Value |
|---|---|
| `markers` | 1, as when the request omits `marking`, or 2 |
| `tolerance` | With 2 markers alone, a number of 0 or more: the greatest difference of two marks that `resolution` resolves, compared to 8 decimals |
| `resolution` | With 2 markers alone, the score two marks no further apart than the tolerance give: `higher` or `mean` |

Two markers without a tolerance or a resolution, and one marker with either, are refused with 422, naming the member:

```sh
refused=$(curl "${curl_options[@]}" "$PROVATIA_PLATFORM_URL/v1/examinations" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --json "{\"title\": \"Mars, two markers\", \"test\": \"$test\", \"test_version\": $test_version,
    \"opens_at\": \"2027-01-11T08:00:00Z\", \"closes_at\": \"2027-01-11T10:00:00Z\", \"attempt_limit\": 1,
    \"marking\": {\"markers\": 2, \"tolerance\": 1}}")
jq '.errors' <<<"$refused"
```

```json
[{ "field": "/marking/resolution", "detail": "is required with 2 markers" }]
```

## Who marks an examination

Every marker marks every examination, until an administrator chooses who marks one, such as the teachers of its subject or a [program](#marking-by-a-program). `PUT /v1/examinations/{examination}/markers`, with an administrator's staff session alone and in any state of the examination, puts the staff members with the marker role and the platform credentials with `marks:write` that `markers` names, up to 1,000, in the place of those chosen before, made on that choice as `GET /v1/examinations/{examination}/markers` gave it ([Changes](conventions.md#changes)):

```sh
choose() {
  local choice="$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/markers"
  staff --request PUT "$choice" --header "If-Match: $(tag_of "$choice")" --json "$1"
}
scorer=$(staff "$PROVATIA_PLATFORM_URL/v1/platform-credentials" \
  --json '{"name": "Essay scorer", "scopes": ["marks:write"]}' | jq --raw-output '.platform_credential.id')
choose "{\"markers\": [\"$scorer\"]}"
```

```json
{ "markers": ["pcr_01m9tn4cr6w2hk8zv5d0x3qjfa"] }
```

From then on the responses of the examination are given to those chosen and to administrators alone. No list names it to another marker, whom its progress, its responses, and a mark or a change of one are refused with 403 and `not_assigned`. That holds of one whom a choice leaves out too: the response [reserved](#taking-a-response) to them is free for others, and the marks they gave count.

A staff member who is deactivated or loses the role, and a credential that is revoked or expires, stay chosen, so that the examination does not go to every marker unseen: where nobody else is chosen, its responses wait for an administrator. A choice may name them again beside others. The credential that a program is given in the place of its last is another marker, to be chosen anew. Any other who cannot mark is refused with 422, naming `/markers/0` for the first of the list. An empty list has every marker mark the examination again:

```sh
choose '{"markers": []}'
```

```json
{ "markers": [] }
```

## The examinations to mark

`GET /v1/examinations-to-mark`, with `marks:write`, lists each examination that has a response the marker who asks can mark or adjudicate, oldest first and a page at a time, with its title and every response of it counted by where it stands for them, and nothing of its entries or its window. `awaiting_others` counts those they have marked that still await a second mark, and `marked` those that no one is to mark any more. A marker is not told that a colleague's mark differs from theirs: a response of the two that awaits an adjudicator is counted to both as `marked`. Nobody is given a response, or counted one as to mark, whose candidate [cancelled](results.md#cancelling-a-result) the result, or whose entry is [withdrawn](examinations.md#withdrawal), as by a move, until it is reinstated:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations-to-mark" | jq '.data[] | {title, responses}'
```

```json
{
  "title": "Mars, second sitting",
  "responses": { "awaiting_first_mark": 1, "awaiting_second_mark": 0, "awaiting_adjudication": 0, "awaiting_others": 0, "marked": 0 }
}
```

`GET /v1/examinations/{examination}/marking-progress` gives the examination's `title`, and those counts for each item of it that has responses to mark, by the item's key in the test, with which a marker takes its next response. `title` is the item's, and `number` that of its first question in the test, counted from 1 as its candidates read it, an item that [stands for several questions](item-bank.md#questions) counting as many; a test that selects or shuffles its items, leaves them to a CAT engine, may pass over one by a pre-condition or a branch rule, or includes sections from documents of their own gives its items no number:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/marking-progress" | jq '.items[] | {item, number, title, responses}'
```

```json
{
  "item": "ESSAY",
  "number": 3,
  "title": "Red planet, essay",
  "responses": { "awaiting_first_mark": 1, "awaiting_second_mark": 0, "awaiting_adjudication": 0, "awaiting_others": 0, "marked": 0 }
}
```

## Taking a response

`POST /v1/examinations/{examination}/items/{item_key}/next-response`, with `marks:write`, takes the next response of an item, chosen at random among those that await a mark, are reserved to no one or were taken more than 30 minutes before, and that the marker has not marked, one that the marker has returned only when there is no other, and reserves it to the marker for 30 minutes. A response reserved to the marker already is given again first, so that a marker whose take failed after the reservation receives it, and is reserved for 30 minutes more once the earlier 30 are over; two markers taking at once receive two responses. The answer, with 201, holds the title of the examination, the `number` and the `title` of the item, the kernel's base URL, against which the item's asset URLs resolve, the item as the kernel's `scorer` view gives it, with its scoring rubric, the stimuli it presents, the candidate's responses, [who reads the comment](#who-reads-a-comment) of its mark, as `stands_at_once` whether the mark [can be changed](#changing-a-mark) once it is recorded, and each outcome to mark with its type and its [range](#recording-a-mark); where the marker's own mark of the response [counts no more](#reading-the-marks-of-a-response), `refused_mark` holds its `values` and its `comment`, and not which score was refused, since that may be another marker's:

```sh
taken=$(staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/items/ESSAY/next-response")
jq '{responses, outcomes, comment_shown, stands_at_once}' <<<"$taken"
```

```json
{
  "responses": { "RESPONSE": { "base": { "string": "Iron oxide in its dust" } } },
  "outcomes": [{ "identifier": "SCORE", "base_type": "float", "minimum": 0.0, "maximum": 5.0 }],
  "comment_shown": false,
  "stands_at_once": false
}
```

An outcome a marker records is a single `float` or `integer`. Where the item says by an `interpretation` what one means, as one of several criteria, `label` holds it. An examination whose test holds an item with another externally scored outcome is refused [publication](examinations.md#publication).

A file the candidate uploaded is named in their response by its `id` and its media type, `mime`, without the name the candidate gave it, which may be their own. Of that name `extension` holds the extension, such as `docx`, by which the marker's device finds the program that opens the file; it is absent when the name has none of at most 10 ASCII letters and digits. `GET /v1/responses/{response}/files/{file}` downloads it for the marker the response is reserved to; a file of another response is answered as not found. A recorded spoken answer is such a file, of a media type under `audio/`, which the marking screen plays beside the outcomes to mark, with its length as the marker's browser reads it.

`GET /v1/responses/{response}` gives the marker the same response again, as after a page is reloaded, and leaves `reservation_ends_at` as it is; a response reserved to another marker, or to none, is answered as not found, but for one whose mark they [may still change](#changing-a-mark). After the 30 minutes the response is the marker's until another takes it. `DELETE /v1/responses/{response}/reservation` returns it without a mark, recorded as `response.return`, so that another marker can take it at once, as when the marker knows the candidate's handwriting:

```sh
response=$(jq --raw-output '.id' <<<"$taken")
staff "$PROVATIA_PLATFORM_URL/v1/responses/$response" | jq --exit-status --argjson taken "$taken" \
  '.reservation_ends_at == $taken.reservation_ends_at' >/dev/null
staff --request DELETE "$PROVATIA_PLATFORM_URL/v1/responses/$response/reservation"
refused 404 not_found "$PROVATIA_PLATFORM_URL/v1/responses/$response" --cookie "__Host-provatia-staff-session=$session"
taken=$(staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/items/ESSAY/next-response")
```

## Recording a mark

`POST /v1/responses/{response}/marks` records a mark: `values`, a number for each outcome to mark, and an optional `comment` of 1 to 2,000 characters. A value that is missing, not of its outcome's type, outside its range, or of no outcome to mark is refused with 422, naming `/values/<outcome>`, and the response stays reserved. The range is that of the version which scores the item, from 0 where it declares a maximum alone: a [rescoring](results.md#rescoring-an-examination) puts another in place, but for a response that it [left as it was](results.md#a-score-a-rescoring-left):

```sh
refused 422 invalid_request "$PROVATIA_PLATFORM_URL/v1/responses/$response/marks" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --json '{"values": {"SCORE": 6}}'
```

What the mark does to its response depends on the [marking settings](#the-marking-settings):

| Markers | Mark | The response |
|---|---|---|
| 1 | The only one | Settled with the mark's values |
| 2 | The first | Awaits a second mark, of another marker |
| 2 | The second, when for each outcome the two values differ by no more than the tolerance, and the resolution gives a score | Settled with those scores: the common value, the higher, or the mean |
| 2 | The second, when two values differ by more, or when their mean is not a whole number and the outcome's type is `integer` | Awaits adjudication |

The kernel receives nothing until the marks give each outcome a score, and then those scores. The answer names the mark and its response, and not which of these came of it, by which the second of two markers would learn how the first marked:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/responses/$response/marks" \
  --json '{"values": {"SCORE": 4}, "comment": "Names the oxide, not how it formed."}' \
  | jq --exit-status --arg response "$response" '.response == $response' >/dev/null
```

The mark is kept from then on, whether or not the kernel answers: where it does not, the platform sends it the scores until it does, and the response is `settling` meanwhile, with a result that is [not final](results.md#release). A response not reserved to the marker is refused with 409 and `response_not_reserved`, and so is a mark sent again without the [`Idempotency-Key`](conventions.md#idempotency) of the first; when no response of the item awaits the marker, taking one is answered with 409 and `no_response_to_mark`:

```sh
refused 409 response_not_reserved "$PROVATIA_PLATFORM_URL/v1/responses/$response/marks" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --json '{"values": {"SCORE": 3}}'
refused 409 no_response_to_mark "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/items/ESSAY/next-response" \
  --request POST --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL"
```

## Changing a mark

A marker who pressed the wrong key, or who sees after later answers that they were too strict with an earlier one, puts another mark in the place of theirs. The progress of the marking names as `last_mark` the last mark that they gave in the examination and may still change, with the response it marks:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/marking-progress" | jq '.last_mark'
```

```json
{
  "response": "rsp_01m9tn4cr6w2hk8zv5d0x3qjfa",
  "item": "ESSAY",
  "number": 3,
  "title": "Red planet, essay",
  "values": { "SCORE": 4.0 }
}
```

A response that they take names it too. `GET /v1/responses/{response}` gives them such a response as they took it, its files and `own_mark`, their mark, included, and names as `last_mark` the one they gave before that. `PUT /v1/responses/{response}/own-mark` takes a mark as [recording one](#recording-a-mark) does, made on the one they read, by the `ETag` of the response ([Changes](conventions.md#changes)):

```sh
read=$(tag_of "$PROVATIA_PLATFORM_URL/v1/responses/$response")
staff --request PUT "$PROVATIA_PLATFORM_URL/v1/responses/$response/own-mark" --header "If-Match: $read" \
  --json '{"values": {"SCORE": 3}, "comment": "Names the oxide, not how it formed."}' | jq '{values, comment}'
```

```json
{ "values": { "SCORE": 3.0 }, "comment": "Names the oxide, not how it formed." }
```

The mark it replaces counts no more and stays [on record](#reading-the-marks-of-a-response). The scores that the marks then give reach the kernel as those of a new mark do, whose result gains a revision. Where a changed mark is too far from the other of two, the response awaits adjudication, and its result is `awaiting_marking` and without a score to everyone who reads it, also when it was final before. The answer to the change says neither.

Once something was decided on a mark, only an administrator's [correction](#correcting-a-score), with a reason, replaces its score. A change is refused with 409:

| `code` | When |
|---|---|
| `mark_stands` | The result is released, or, in an examination with [cohort scores](results.md#cohort-scores), to which every mark adds, the first of its results; a score of the response was corrected; or a third marker, who may still change their own mark, has taken it for [adjudication](#adjudication). The marker is not told which |
| `response_not_settled` | The kernel does not hold the scores of the marks yet; the request may be repeated |

In an examination that releases its results [at completion](results.md#release-at-completion), or whose candidates [may cancel](results.md#cancelling-a-result) theirs, a mark stands as it is recorded, which `stands_at_once` of the response tells its marker before. A mark that another marker gave, or that [counts no more](#reading-the-marks-of-a-response) since a rescoring, is answered as not found.

## Adjudication

Where two marks of a response give no score, a third marker decides. `POST /v1/examinations/{examination}/items/{item_key}/next-adjudication`, with `marks:write`, takes the next response of an item that awaits adjudication, as [taking a response](#taking-a-response) does one to mark, among those the marker gave neither mark of. It holds both marks besides, `marks`, each with its values and comment and without its marker, and the mark the marker then records settles the response with its own values.

In an examination with 2 markers and a tolerance of 1, three clients with a [platform credential](conventions.md#secrets) each, which a marker is as well as a staff member, mark Budi Santoso's essay. The first two give 2 and 5:

```sh
double=$(marking='{"markers": 2, "tolerance": 1, "resolution": "higher"}' held "Mars, two markers" "$budi")
entry_token=$(enter "$double" 2027-0042)
entry=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$double/entries" | jq --raw-output '.data[0].id')
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$double/entries/$entry/admission" >/dev/null
sit "$entry_token"
marker() {
  staff "$PROVATIA_PLATFORM_URL/v1/platform-credentials" \
    --json "{\"name\": \"$1\", \"scopes\": [\"marks:write\"]}" | jq --raw-output '.secret'
}
first=$(marker "First marker")
second=$(marker "Second marker")
third=$(marker "Third marker")
items="$PROVATIA_PLATFORM_URL/v1/examinations/$double/items"
double_marked=$(api --request POST "$items/ESSAY/next-response" --header "Authorization: Bearer $first" | jq --raw-output '.id')
api "$PROVATIA_PLATFORM_URL/v1/responses/$double_marked/marks" --header "Authorization: Bearer $first" \
  --json '{"values": {"SCORE": 2}, "comment": "Names rust alone."}' >/dev/null
api --request POST "$items/ESSAY/next-response" --header "Authorization: Bearer $second" >/dev/null
api "$PROVATIA_PLATFORM_URL/v1/responses/$double_marked/marks" --header "Authorization: Bearer $second" \
  --json '{"values": {"SCORE": 5}}' >/dev/null
staff "$PROVATIA_PLATFORM_URL/v1/responses/$double_marked/marks" | jq '{state}'
```

```json
{ "state": "awaiting_adjudication" }
```

The third is shown both and settles the response with 4, while neither of the first two is given it:

```sh
refused 409 no_response_to_mark "$items/ESSAY/next-adjudication" --request POST --header "Authorization: Bearer $first"
api --request POST "$items/ESSAY/next-adjudication" --header "Authorization: Bearer $third" | jq '.marks'
api "$PROVATIA_PLATFORM_URL/v1/responses/$double_marked/marks" --header "Authorization: Bearer $third" \
  --json '{"values": {"SCORE": 4}}' >/dev/null
```

```json
[{ "values": { "SCORE": 2.0 }, "comment": "Names rust alone." }, { "values": { "SCORE": 5.0 } }]
```

## Who reads a comment

Staff with `marks:read` read every comment. With their [released result](results.md#what-a-candidate-reads), a candidate reads one where the examination states [`marker_comments_shown`](examinations.md#creating-an-examination):

| Response settled by | The candidate reads |
|---|---|
| One marker | Their comment |
| Two markers | That of the one who gave, or [changed](#changing-a-mark), theirs last, or the other's where that one wrote none |
| An adjudication | That of the adjudicator |
| Any of them, and a score [corrected](#correcting-a-score) since | The same comment, and that the score was corrected after it |

`comment_shown` of a taken response tells the marker before they write, and is the same for every mark of it, so that it does not say whether another marker came before. It holds what the examination stated when the marker took the response, and the mark keeps it: a comment written while it was `false` never comes with a result, and `marker_comments_shown`, which changes in any state, hides the others again when it is set to `false`.

The candidate reads any other comment, and the reason of a [correction](#correcting-a-score), only if they ask for [what is held of them](data-export.md#one-candidate).

## Reading the marks of a response

`GET /v1/responses/{response}/marks`, with `marks:read`, returns a response's marks in the order they were given, an adjudication last, each with its `marked_by`, the identifier of a staff member or of a platform credential, its time, its values, and its comment, and `replaced_at` where its marker [changed it](#changing-a-mark) since, and the corrections of its scores. The [result of an attempt](results.md#the-result-of-an-attempt) names the response of each item markers score, and the kernel holds its identifier as the scorer identifier of each of its scores:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/responses/$double_marked/marks" | jq '{state, marks: [.marks[] | {values, comment}], corrections}'
```

```json
{
  "state": "settled",
  "marks": [
    { "values": { "SCORE": 2.0 }, "comment": "Names rust alone." },
    { "values": { "SCORE": 5.0 }, "comment": null },
    { "values": { "SCORE": 4.0 }, "comment": null }
  ],
  "corrections": []
}
```

A mark or a correction with `refused` counts as none: a [rescoring](results.md#rescoring-an-examination) gave the outcome a range that does not hold the score, which may come of this mark, of another, or of a correction, and `refused` says which. The response awaits a first mark again, which any marker may give, and until it is settled its result is not final. Once a further rescoring gives the outcome a range that holds the score, what was refused last counts again, unless the response was given a mark since. A correction that the kernel refuses while it holds the score to replace counts as none for good, and that score stays:

```json
{ "values": { "SCORE": 5.0 }, "refused": "5 exceeds the declared maximum 4" }
```

## Correcting a score

`POST /v1/responses/{response}/corrections`, with `results:write`, replaces the score of one `outcome` of a settled response with a `value`, of the outcome's type and within its range, and a `reason` of 1 to 2,000 characters, as when an appeal is upheld. The kernel's result gains a revision with the score, which a candidate whose results are released reads from then on, and the marks stay as they were recorded. It is made on the marks and the corrections as they were read, by their `ETag` ([Changes](conventions.md#changes)), and its `Location` names them:

```sh
read=$(tag_of "$PROVATIA_PLATFORM_URL/v1/responses/$double_marked/marks")
staff "$PROVATIA_PLATFORM_URL/v1/responses/$double_marked/corrections" --header "If-Match: $read" \
  --json '{"outcome": "SCORE", "value": 5, "reason": "Appeal 2027-014 upheld"}' | jq '{outcome, value, reason}'
staff "$PROVATIA_PLATFORM_URL/v1/responses/$double_marked/marks" \
  | jq --exit-status '(.marks | length) == 3 and .corrections[0].value == 5' >/dev/null
```

```json
{ "outcome": "SCORE", "value": 5.0, "reason": "Appeal 2027-014 upheld" }
```

The platform sends the kernel a correction as it does the scores of a mark. Until the kernel holds it, a release leaves the entry out, and a rank and an export hold the score it replaces. A value the outcome has already is refused with 422, naming `/value`, a response that awaits a mark, or whose scores the kernel does not hold yet, with 409 and `response_not_settled`, and a correction made on what a colleague has corrected, or a marker has changed, since with 412 and `precondition_failed`:

```sh
refused 412 precondition_failed "$PROVATIA_PLATFORM_URL/v1/responses/$double_marked/corrections" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --header "If-Match: $read" --json '{"outcome": "SCORE", "value": 4, "reason": "Added up again"}'
```

## Marking by a program

A program of the organisation marks as a person does, with a [platform credential](conventions.md#secrets) of the scope `marks:write` and no other, whether an item declares its outcomes `external-scored` as `human` or as `externalMachine`. It is given the responses of each examination that it is [chosen](#who-marks-an-examination) for, and of each for which nobody is. Provatia holds no such program and sends it nothing: the program asks. What it is sent then leaves the installation, and the organisation answers for it ([Data protection](../data-protection.md#a-marking-program)).

```mermaid
sequenceDiagram
  participant program as Program, with marks:write
  participant platform as Assessment platform
  program->>platform: GET /v1/examinations-to-mark
  program->>platform: GET /v1/examinations/{examination}/marking-progress
  loop of each item, until no response is given, or one that the program has returned before
    program->>platform: POST /v1/examinations/{examination}/items/{item_key}/next-response
    platform-->>program: the response, reserved for 30 minutes
    program->>platform: GET /v1/responses/{response}/files/{file}
    Note over program: scores the recording
    alt it has a mark
      program->>platform: POST /v1/responses/{response}/marks
    else it cannot tell
      program->>platform: DELETE /v1/responses/{response}/reservation
    end
  end
```

Budi Santoso reads two texts aloud in the [reference simulation](../../programmes/README.md#taking-a-reference-simulation) of PTE Academic, whose spoken answers await a score for each of their traits:

```sh
target/debug/provatia-programmes write-simulations /tmp/provatia-simulations pte-academic >/dev/null
spoken_package=/tmp/provatia-simulations/pte-academic/package
(cd $spoken_package && rm -f /tmp/provatia-spoken.zip && zip -q -r /tmp/provatia-spoken.zip .)
spoken_test=$(staff "$PROVATIA_PLATFORM_URL/v1/packages" --header "Content-Type: application/zip" \
  --data-binary @/tmp/provatia-spoken.zip | jq --raw-output '.content[] | select(.kind == "test") | .id')
spoken=$(test=$spoken_test test_version=1 admitted_by=automatic held "Spoken English" "$budi")
entry_token=$(enter "$spoken" 2027-0042)
access=$(api --request POST "$PROVATIA_PLATFORM_URL/v1/entry/attempts" --header "Authorization: Bearer $entry_token")
attempt=$(jq --raw-output '(.kernel_url | rtrimstr("/")) + "/v1/attempts/" + .attempt' <<<"$access")
candidate() {
  api "$@" --header "Authorization: Bearer $(jq --raw-output '.candidate_session_token' <<<"$access")"
}
read_aloud() {
  local revision
  revision=$(candidate "$attempt/moves" --json "{\"save\": \"to-$3\", \"from\": \"$1\", \"move\": \"$2\"}" | jq '.revision')
  candidate "$attempt/items/$3/files?response=RESPONSE&save=recording-$3&revision=$revision&name=answer.wav" \
    --header "Content-Type: audio/wav" --data-binary @$spoken_package/media/recording-14.wav >/dev/null
}
read_aloud INTRODUCTION-01 end_test_part READ_ALOUD-01
read_aloud READ_ALOUD-01 next READ_ALOUD-02
candidate --request POST "$attempt/end" >/dev/null
api "$PROVATIA_PLATFORM_URL/v1/entry?seen=admitted&wait=55" --header "Authorization: Bearer $entry_token" \
  | jq --exit-status '.state == "completed"' >/dev/null
```

The program finds the examination, and the items of it that have a response to mark:

```sh
secret=$(marker "Marking program")
program() { api "$@" --header "Authorization: Bearer $secret"; }
to_mark=$(program "$PROVATIA_PLATFORM_URL/v1/examinations-to-mark" \
  | jq --raw-output '.data[] | select(.title == "Spoken English") | .id')
program "$PROVATIA_PLATFORM_URL/v1/examinations/$to_mark/marking-progress" \
  | jq --compact-output '[.items[] | select(.responses.awaiting_first_mark > 0) | .item]'
```

```json
["READ_ALOUD-01", "READ_ALOUD-02"]
```

It takes a response of the first, and downloads the recording that the response names:

```sh
items="$PROVATIA_PLATFORM_URL/v1/examinations/$to_mark/items"
taken=$(program --request POST "$items/READ_ALOUD-01/next-response")
jq --compact-output '(.responses.RESPONSE.base.file | {mime}), (.outcomes[] | {identifier, minimum, maximum})' <<<"$taken"
response=$(jq --raw-output '.id' <<<"$taken")
file=$(jq --raw-output '.responses.RESPONSE.base.file.id' <<<"$taken")
program "$PROVATIA_PLATFORM_URL/v1/responses/$response/files/$file" > /tmp/provatia-spoken.wav
cmp /tmp/provatia-spoken.wav $spoken_package/media/recording-14.wav
```

```json
{ "mime": "audio/wav" }
{ "identifier": "CONTENT", "minimum": 0.0, "maximum": 5.0 }
{ "identifier": "PRONUNCIATION", "minimum": 0.0, "maximum": 5.0 }
{ "identifier": "ORAL_FLUENCY", "minimum": 0.0, "maximum": 5.0 }
```

One mark holds a value for each outcome. The item's rubric for scorers says what else a mark must keep to, and whether an outcome of 0 leaves the others uncounted, as `CONTENT` does here: the test holds that rule itself, and the mark keeps every value:

```sh
program "$PROVATIA_PLATFORM_URL/v1/responses/$response/marks" \
  --json '{"values": {"CONTENT": 4, "PRONUNCIATION": 3, "ORAL_FLUENCY": 5}}' >/dev/null
```

### A response that the program does not mark

| The program | The response |
|---|---|
| Returns it, as one it cannot score | Goes to the next marker at once, and to the program again once no other of the item awaits it, by which the program knows that it is done: it returns that one too |
| Stops answering | Goes to the next marker once the 30 minutes of its reservation are over |
| Comes back after another marker took it | Its mark is refused with 409 and `response_not_reserved` |

The next marker is whoever asks first, another program or a person on the marking screen. The program returns the second response, and a staff member marks it:

```sh
response=$(program --request POST "$items/READ_ALOUD-02/next-response" | jq --raw-output '.id')
program --request DELETE "$PROVATIA_PLATFORM_URL/v1/responses/$response/reservation"
staff --request POST "$items/READ_ALOUD-02/next-response" | jq --exit-status --arg response "$response" '.id == $response' >/dev/null
refused 409 response_not_reserved "$PROVATIA_PLATFORM_URL/v1/responses/$response/marks" \
  --header "Authorization: Bearer $secret" --json '{"values": {"CONTENT": 4, "PRONUNCIATION": 3, "ORAL_FLUENCY": 5}}'
staff "$PROVATIA_PLATFORM_URL/v1/responses/$response/marks" \
  --json '{"values": {"CONTENT": 3, "PRONUNCIATION": 3, "ORAL_FLUENCY": 2}}' >/dev/null
```

A result with a response that nobody has marked is not final:

| `results_released` | Until the last mark |
|---|---|
| `by_staff` | [A release](results.md#release) leaves the entry out, with `result_not_final` |
| `at_completion` | The candidate reads the result as `awaiting_marking` ([Release at completion](results.md#release-at-completion)) |

This example then deletes its examination, with the two answers and their marks ([Deleting an examination](examinations.md#deleting-an-examination)):

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$spoken/close" >/dev/null
staff --request DELETE "$PROVATIA_PLATFORM_URL/v1/examinations/$spoken"
```
