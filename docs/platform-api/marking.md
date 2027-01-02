# Marking by a program

How a program of an organisation, such as one that scores spoken answers or essays, marks as a person does, which `specs/platform/marking` requires: with a [platform credential](conventions.md#secrets) of the scope `marks:write` and no other, whether an item declares its outcomes `external-scored` as `human` or as `externalMachine`. It is given the responses of each examination that an administrator chose it for, with `PUT /v1/examinations/{examination}/markers`, and of each for which nobody is chosen; a credential issued in the place of its last is another marker, to be chosen anew. Provatia holds no such program and sends it nothing: the program asks. What it is sent then leaves the installation, and the organisation answers for it ([Data protection](../data-protection.md#a-marking-program)).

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
spoken=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations" --json "{
  \"title\": \"Spoken English\", \"test\": \"$spoken_test\", \"test_version\": 1,
  \"opens_at\": \"$(at 0)\", \"closes_at\": \"$(at 7200)\",
  \"attempt_limit\": 1, \"admitted_by\": \"automatic\"}" | jq --raw-output '.id')
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$spoken/entries/import" \
  --json '{"candidates": [{"reference": "2027-0042", "name": "Budi Santoso"}]}' >/dev/null
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$spoken/publication" >/dev/null
code=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$spoken/access-codes" | jq --raw-output '.data[0].access_code')
entry_token=$(api "$PROVATIA_PLATFORM_URL/v1/entry" --json "{\"access_code\": \"$code\"}" | jq --raw-output '.entry_token')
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
secret=$(staff "$PROVATIA_PLATFORM_URL/v1/platform-credentials" \
  --json '{"name": "Marking program", "scopes": ["marks:write"]}' | jq --raw-output '.secret')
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

One mark holds a value for each outcome. The item's rubric for scorers says what else a mark must keep to, and whether an outcome of 0 leaves the others uncounted, as `CONTENT` does here: the test holds that rule itself, and the mark keeps every value. It counts while the outcomes have the ranges that the response was shown with. Where a rescoring gives one of them another, such as 0 to 10, the event `response.reopened` says that the response awaits a mark again, and its marker, who takes it as any other, is shown the `earlier_mark`:

```sh
program "$PROVATIA_PLATFORM_URL/v1/responses/$response/marks" \
  --json '{"values": {"CONTENT": 4, "PRONUNCIATION": 3, "ORAL_FLUENCY": 5}}' >/dev/null
```

## A response that the program does not mark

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

Until the last response of a result is marked, a release leaves its entry out, and a candidate whose result is released at completion reads that it awaits marking.

This example then deletes its examination, with the two answers and their marks:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$spoken/close" >/dev/null
staff --request DELETE "$PROVATIA_PLATFORM_URL/v1/examinations/$spoken"
```
