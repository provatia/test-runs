# Candidates

The candidate records of an organisation, which `specs/platform/candidates` requires. A candidate record holds a candidate's name, of 1 to 200 characters, their reference, of 1 to 100, such as a registration number, which no other record of the organisation has, and the candidate identifier under which the kernel keeps their attempts: 128 random bits written as 32 hexadecimal digits, so that the kernel holds no part of the name or the reference. A record may also hold a [PNP document](#the-pnp-document-of-a-candidate-record), which describes a person's needs, and, where the organisation holds them, a [photo](#photos). [Data protection](../data-protection.md#what-is-kept) lists what else is kept of a candidate, and until when.

## Creating a candidate record

`POST /v1/candidate-records`, with `candidates:write`, creates a record and answers with it, with 201:

```sh
citra=$(staff "$PROVATIA_PLATFORM_URL/v1/candidate-records" --json '{"name": "Citra Lestari", "reference": "2027-0043"}')
jq '{id, name, reference, candidate}' <<<"$citra"
```

```json
{
  "id": "cnd_01m9tjt6xbf1pv0e7c4wq3h5ms",
  "name": "Citra Lestari",
  "reference": "2027-0043",
  "candidate": "5f1e8a04b2c94d17a6e3c0b8d9f27e41"
}
```

A name or a reference outside its length is refused with 422, naming the member:

```sh
refused 422 invalid_request "$PROVATIA_PLATFORM_URL/v1/candidate-records" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --json '{"name": "", "reference": "2027-0044"}'
```

So is one that holds a [control character](conventions.md#representation), a tab and a line break included, and one that starts as a spreadsheet program's formula, so that no exported file holds a cell it would run: with `=`, `+`, `-`, or `@`, or their full-width forms. A hyphen or an equals sign further on is kept, as in `2027-0042`:

```sh
refused 422 invalid_request "$PROVATIA_PLATFORM_URL/v1/candidate-records" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --json '{"name": "=HYPERLINK(\"https://elsewhere.example\")", "reference": "2027-0044"}'
```

A reference another candidate record of the organisation has is refused with 409 and `reference_in_use`; another organisation may hold a record of the same reference:

```sh
refused 409 reference_in_use "$PROVATIA_PLATFORM_URL/v1/candidate-records" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --json '{"name": "Citra Lestari", "reference": "2027-0043"}'
```

## The PNP document of a candidate record

A candidate record may hold a PNP document, `pnp_document`, the XML of a candidate's needs and preferences in the QTI 3 profile of AccessForAll PNP 3.0, of at most 65,536 bytes of UTF-8, which every attempt the assessment platform starts for the record starts with ([Accommodations](../kernel-api/accommodations.md)). A creation may give it, and `PATCH /v1/candidate-records/{record}`, with `candidates:write` and a merge patch, sets it, or removes it with `null`; an attempt open meanwhile keeps the document it started with:

```sh
pnp='<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><additional-testing-time><fixed-minutes>15</fixed-minutes></additional-testing-time></access-for-all-pnp>'
change "$PROVATIA_PLATFORM_URL/v1/candidate-records/$(jq --raw-output '.id' <<<"$citra")" \
  --data "$(jq --null-input --arg pnp "$pnp" '{pnp_document: $pnp}')" \
  | jq --exit-status --arg pnp "$pnp" '.pnp_document == $pnp' >/dev/null
```

A document that violates the profile is refused with 422 and `invalid_request`, each violation named in `errors` by `/pnp_document` and its `line` and `column`, as is one whose additional testing time is a multiplier below 1 or a negative number of minutes, and the record keeps its earlier document. A change of either kind is recorded as `candidate.update`, with the event `candidate.changed`; a request that gives the document the record holds, or removes one it lacks, changes and records nothing.

## Access needs

`access_needs` states the needs of the PNP document without its XML, for those a candidate is given in an attempt. A change leaves the needs it omits as they are, and `{"access_needs": {"more_time": null}}` removes the additional testing time. A `more_time` of another `kind` takes the place of the one held. One without a `kind` changes the number of the kind held, so `{"minutes": 30}` is refused for a candidate who has a `multiplier`. It is written into the document, whose other statements stay: `other_needs` names them, in `stated` and `prohibited`, without their values. It is refused beside a `pnp_document`:

```sh
needs='{"more_time": {"kind": "multiplier", "multiplier": 1.5}, "breaks": true, "interface_languages": [], "active": [{"support": "text-appearance", "font_size": 24}], "offered": [{"support": "line-reader"}]}'
change "$PROVATIA_PLATFORM_URL/v1/candidate-records/$(jq --raw-output '.id' <<<"$citra")" \
  --data "$(jq --null-input --argjson needs "$needs" '{access_needs: $needs}')" \
  | jq --exit-status --argjson needs "$needs" '.access_needs == $needs and .other_needs == {stated: [], prohibited: []}' >/dev/null
```

| Member | States |
|---|---|
| `more_time` | `multiplier`, `minutes`, or `unlimited` as its `kind`, for every maximum time of a test; absent for none |
| `breaks` | Whether the candidate may take breaks, for as long as the examination's `break_minutes` allow |
| `interface_languages` | The languages of the interface, of which the player shows the first it has |
| `active`, `offered` | The supports that are on from the start, and those the candidate may turn on, each in one of the two. `text-appearance` takes a `font_size` in points, `magnification` a `zoom`, and `keyword-translation` and `sign-language` a `language` |

`glossary-on-screen`, `keyword-translation`, `captions`, `transcript`, and `sign-language` show only where a question holds content for them.

## Photos

An organisation holds its candidates' photos only once an administrator turns them on (`specs/platform/candidates` "Photos held by choice"). `PATCH /v1/organization`, an administrator's alone, sets `photo_retention_days`, from 1 to 1,095: a photo is erased within an hour once that many days have passed since the later of its storage and the close of the last examination its record has an entry in; a draft, which nothing closes, counts as closed at its `closes_at`. `null` turns photos off and erases every photo at once. `GET /v1/organization` reads the setting, and `GET /v1/me` tells every staff member whether photos are held, as `photos_held`:

```sh
change "$PROVATIA_PLATFORM_URL/v1/organization" --data '{"photo_retention_days": 365}' | jq '{photo_retention_days}'
```

```json
{ "photo_retention_days": 365 }
```

`PUT /v1/candidate-records/{record}/photo`, with `candidates:write`, takes a JPEG or a PNG of at most 10 MiB and 10,000 pixels on a side, as `image/jpeg` or `image/png`, and answers with the record, whose `has_photo` is then true. It stores, in the place of an earlier photo, whoever stored that, a JPEG of at most 400 pixels on its longer side, turned as the file's orientation says, and holding none of the file's metadata, such as where it was taken, sealed under the key of `PROVATIA_PLATFORM_SECRET_KEY`. Another file is refused with 422 and `invalid_request`, naming `photo`, and the record keeps its earlier photo; in an organisation that holds no photos, the request is refused with 409 and `photos_off`:

```sh
citra_id=$(jq --raw-output '.id' <<<"$citra")
staff --request PUT "$PROVATIA_PLATFORM_URL/v1/candidate-records/$citra_id/photo" \
  --header "Content-Type: image/png" --data-binary @content/planets/images/mars.png | jq '{has_photo}'
```

```json
{ "has_photo": true }
```

No list, export of results, event, audit record, or log holds a photo. It is returned in the [copy of what is held about its candidate](data-export.md#one-candidate), and for an entry of its record to those who admit the entry: `GET /v1/examinations/{examination}/entries/{entry}/photo`, with `admission:write`, answers with the JPEG from 24 hours before the examination's `opens_at`, so that slips are printed the day before, until its close, and refuses the request at another time with 409 and `photo_not_shown`. Each photo returned is recorded as `entry.view_photo`, naming the entry:

```sh
photo_check=$(held "Mars, photo check" "$citra_id")
photo_entry=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$photo_check/entries" | jq --raw-output '.data[0].id')
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$photo_check/entries/$photo_entry/photo" \
  --output /dev/null --write-out '%{content_type}\n'
```

```text
image/jpeg
```

To a request with `admission:write`, `has_photo` says whether there is one, so that none is asked for in vain: of an entry that waits, where it is [observed](invigilation.md#observing-an-examination), and beside each [access code](examinations.md#access-codes) disclosed.

`DELETE /v1/candidate-records/{record}/photo`, with `candidates:write`, removes the photo, as at the candidate's request, and leaves the record otherwise as it was. Storing and removing a photo are recorded as `candidate.store_photo` and `candidate.remove_photo`.

## Reading candidate records

`GET /v1/candidate-records/{record}` reads a record, and `GET /v1/candidate-records` lists them a page at a time, oldest first, both with `candidates:read`. A list gives of each its `id`, `name`, `reference`, and whether it holds a PNP document, `has_pnp_document`, and a photo, `has_photo`; reading one gives the rest:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/candidate-records/$(jq --raw-output '.id' <<<"$citra")" | jq '{name, reference}'
staff "$PROVATIA_PLATFORM_URL/v1/candidate-records" | jq '[.data[] | .reference]'
```

```json
{ "name": "Citra Lestari", "reference": "2027-0043" }
["2027-0041", "2027-0042", "2027-0043"]
```

The list is limited to the members of a `group`; to the records whose name or reference starts with `starts_with`, compared without regard to case; to the one whose whole reference is `reference`, compared with its case; and, with `lacks_photo=true`, to those that hold no photo and have an entry, not withdrawn, in an examination that is not closed, as whoever collects the photos of a class asks. A draft past its `closes_at` counts as closed, and `lacks_photo` needs `examinations:read` too:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/candidate-records?starts_with=2027-004" | jq '[.data[] | .reference]'
staff "$PROVATIA_PLATFORM_URL/v1/candidate-records?reference=2027-0043" | jq '[.data[] | .name]'
staff "$PROVATIA_PLATFORM_URL/v1/candidate-records?lacks_photo=true" | jq '[.data[] | .reference]'
```

```json
["2027-0041", "2027-0042", "2027-0043"]
["Citra Lestari"]
["2027-0041", "2027-0042"]
```

## Groups

A group gathers candidate records under a name, such as that of a class, of 1 to 200 characters, unique within the organisation and bound as a candidate's name is, and without a `;`, which stands between two groups in a file; a record belongs to any number of groups. `POST /v1/groups`, with `candidates:write`, creates one, and `POST /v1/groups/{group}/members` makes up to 1,000 records members at a time, answering with those it added; a record that is a member already stays one, so a repeat adds none:

```sh
year=$(staff "$PROVATIA_PLATFORM_URL/v1/groups" --json '{"name": "Year 12"}' | jq --raw-output '.id')
staff "$PROVATIA_PLATFORM_URL/v1/groups/$year/members" \
  --json "{\"candidate_records\": [\"$(jq --raw-output '.id' <<<"$citra")\"]}" | jq '.added | length'
staff "$PROVATIA_PLATFORM_URL/v1/candidate-records?group=$year" | jq '[.data[] | .name]'
```

```json
1
["Citra Lestari"]
```

`DELETE /v1/groups/{group}/members/{record}` removes a member, and `GET /v1/groups` and `GET /v1/groups/{group}`, with `candidates:read`, list and read the groups.

`PATCH /v1/groups/{group}` renames a group, and `DELETE /v1/groups/{group}` deletes it:

```sh
retake=$(staff "$PROVATIA_PLATFORM_URL/v1/groups" --json '{"name": "Retkae"}' | jq --raw-output '.id')
change "$PROVATIA_PLATFORM_URL/v1/groups/$retake" --data '{"name": "Retake"}' | jq '{name}'
staff --request DELETE "$PROVATIA_PLATFORM_URL/v1/groups/$retake"
```

```json
{ "name": "Retake" }
```

| Of the group | Renamed | Deleted |
|---|---|---|
| Its members | Stay its members | Stay as candidate records, and in their other groups |
| The entries an examination was given from it | Stay | Stay: an entry names its candidate record and no group |
| A file to [import](#importing-candidate-records) that names it | Creates a group of the earlier name | Creates the group again |

A name another group of the organisation has is refused with 409 and `group_name_in_use`. Each change is recorded as `group.create`, `group.update`, `group.delete`, `group.add_members`, or `group.remove_members`, which name the group, with no event.

## Importing candidate records

`POST /v1/candidate-records/import`, with `candidates:write`, takes a file of comma-separated values in UTF-8, in the format of [RFC 4180](https://www.rfc-editor.org/rfc/rfc4180), as `text/csv`. Its first line is `reference,name,groups`, and each row after it gives one candidate record, `groups` holding names of groups separated by `;`. A row whose reference no record has creates one; any other gives the record of its reference the row's groups in place of those it belonged to. A group named and not held is created.

A row that names somebody else than the record of its reference is refused in `name`, since an organisation that numbers each year's candidates from 001 would otherwise put this year's names on last year's results. `replace_names=true` gives such a record the name of its row. `renamed` then holds each with the name before, and `score_reports` how many issued [score reports](results.md#score-reports) are withdrawn for it, and issued again:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/candidate-records/import?replace_names=true" --header "Content-Type: text/csv" --data-binary @- <<'CSV' | jq .
reference,name,groups
2027-0043,Citra Dewi Lestari,Year 12;Resit
2027-0060,"Hartono, Dian",Year 12
CSV
```

```json
{
  "created": 1,
  "changed": 1,
  "unchanged": 0,
  "renamed": [{ "reference": "2027-0043", "name": "Citra Lestari" }],
  "score_reports": 0
}
```

`preview=true` answers the same, a refusal included, and changes nothing.

The import takes effect whole or not at all. A file with an invalid row is refused with 422 and `invalid_request`, and `errors` names every fault by the number of its `row`, counted from 1 after the first line, and its `column_name`. A row against the format, such as one with a double quote that nothing closes, is named without a column and is the last, since where the next row starts is unknown; a row of another number of fields than three is named without one too, and the rows after it are read:

```sh
refused=$(curl "${curl_options[@]}" "$PROVATIA_PLATFORM_URL/v1/candidate-records/import" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --header "Content-Type: text/csv" --data-binary $'reference,name,groups\n2027-0061,Eka Putri,\n2027-0062,,Resit\n')
jq '.errors' <<<"$refused"
```

```json
[{ "row": 2, "column_name": "name", "detail": "must have 1 to 200 characters" }]
```

A file of more than 10,000 rows is refused with `too_many_rows`, unless a row against the format precedes the 10,001st, and one longer than 2 MiB with 413 and `body_too_large`. A file names at most 1,000 groups and gives at most 100,000 memberships, each name of a row counted: the row that passes either bound is named in `groups`, and the groups of the rows after it are not read. The audit trail and the event log hold each change as a request for it alone would leave it: `candidate.create` or `candidate.update`, with its event, for each record created or renamed, and `group.create`, `group.add_members`, and `group.remove_members`, with no event, for each group the import created, added members to, or removed members from. A file imported again changes nothing.

## Changing a name or a reference

`PATCH /v1/candidate-records/{record}`, with `candidates:write` and a merge patch, changes `name`, `reference`, or both, as every [change](conventions.md#changes) is made:

```sh
dian=$(staff "$PROVATIA_PLATFORM_URL/v1/candidate-records?starts_with=2027-0060" | jq --raw-output '.data[0].id')
change "$PROVATIA_PLATFORM_URL/v1/candidate-records/$dian" \
  --data '{"name": "Dian Hartono", "reference": "2027-0061"}' | jq '{name, reference}'
```

```json
{ "name": "Dian Hartono", "reference": "2027-0061" }
```

| What holds the earlier name or reference | After the change |
|---|---|
| Lists, slips, the pages of a candidate, and exports, of every examination | Show the new one, from the next request |
| A file exported before | Keeps what it was written with |
| An issued [score report](results.md#score-reports) | Is withdrawn, and issued again under a new number within 60 seconds |
| A file to [import](#importing-candidate-records) with the earlier reference | Creates another candidate record with it, so correct the file as well |
| The candidate identifier in the kernel, the entries, the access codes | Stay as they are |

A reference another candidate record has is refused with 409 and `reference_in_use`, and the name in the same patch is then not changed either.

## Erasing a candidate record

`DELETE /v1/candidate-records/{record}`, with `records:delete`, deletes a candidate record with its name, reference, PNP document, photo, group memberships, entries, access codes, incidents, marks, and score reports, and has the kernel [erase](../kernel-api/attempts.md#erasing-a-candidate) every attempt of its candidate identifier, with its result. The answer is `202 Accepted`, and from then on none of them is retrievable:

```sh
staff --request DELETE "$PROVATIA_PLATFORM_URL/v1/candidate-records/$dian"
refused 404 not_found "$PROVATIA_PLATFORM_URL/v1/candidate-records/$dian" \
  --cookie "__Host-provatia-staff-session=$session"
```

The request is accepted whether or not the kernel answers, and is recorded as `candidate.erase`. The erasure is complete when the kernel has removed the data of the attempts, 2 minutes after the request at the earliest, so that it covers an attempt an admission under way started: the event `candidate.erased` then names the candidate record, and no row holds its candidate identifier.
