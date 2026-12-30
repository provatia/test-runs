# Content

Storing and reading content: roots, documents and their versions, parts, the modules of portable custom interactions, assets, packages, exports, descriptions, and deletion, which `specs/kernel/content-repository` requires. The shell blocks continue the walk-through of the [start page](README.md#an-attempt-from-import-to-result), whose tenant holds the planets package.

## Roots and paths

Every document and asset has a path within a root, and a reference from one document to another or to an asset resolves by relative path within that root, to the latest version stored at that path. A root is created empty, or [holding items and sections of other roots](#items-and-sections-of-other-roots), and filled by creating documents and assets in it. Creating a root, a document, or an asset accepts an [idempotency key](conventions.md#idempotency):

```sh
created=$(api --request POST "$PROVATIA_URL/v1/roots" --header "Authorization: Bearer $PROVATIA_CREDENTIAL")
root=$(jq --raw-output '.id' <<<"$created")
echo "$created"
```

```json
{ "id": "rot_01m92q11dze3f9qng39zqa6e48", "created_at": "2026-12-05T09:02:11.903554Z", "items": [], "sections": [] }
```

A path is relative, uses `/` between segments, holds at most 1,024 bytes, and is canonical: no empty, `.`, or `..` segments, no `\`, `:`, ASCII control character, U+FFFE, or U+FFFF, and no leading `/`; and it is not `imsmanifest.xml`, where a package holds its manifest. It is kept in Unicode Normalization Form C, whatever form it is sent in. The rule is that of a path in a content package, so a package's documents keep their paths when it is imported. A path holds the versions of one content object, one item version of another root, one [part](#parts), or one asset, so a reference resolves to one thing; a document or an asset created at a path that holds another is refused with `path_in_use`, and one created without a root or a path is refused with `invalid_request`, naming each.

## Assets

An asset is created from its bytes at a root and path, and served in the media type its extension gives, such as `image/png` for `.png`, as if a package had brought it. For another extension it is the type that the request declares, which the kernel records with its type and subtype in lower case, as RFC 9110 compares them without regard to case, and its parameters as written. The answer is `201 Created`, with the asset:

```sh
api "$PROVATIA_URL/v1/assets?root=$root&path=images/practice.png" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "Content-Type: image/png" \
  --data-binary @content/planets/images/mars.png
```

```json
{ "id": "ast_64q9ckbfmnhp6a5nar3sj1zqq1", "root": "rot_01m92q11dze3f9qng39zqa6e48", "path": "images/practice.png", "media_type": "image/png", "size": 6900, "created_at": "2026-12-05T09:02:52.104377Z" }
```

An upload is refused when no content package may hold the file, as "Assets" in `specs/kernel/content-repository` requires, so that an [export](#exports) can, and one that the kernel could not serve:

| Asset | Refused with |
|---|---|
| Longer than 100 MB, or than 2 MiB when it is a stylesheet | `body_too_large` |
| A stylesheet that names a file at another host, opens a part of an image, as `filter: url(halo.svg#soft)` does, or states an encoding other than UTF-8 | `invalid_content`, each URL in `errors` |
| A stylesheet that names more than 1,000 files, which [load where it is applied](assets.md#asset-urls) | `invalid_content` |
| A playlist of a recording, such as `film.m3u8`, whose parts another host may hold: upload the recording itself | `invalid_content` |
| One declared as `text/css` whose name does not end in `.css` | `invalid_request` |

An asset that is not whole within 10 minutes is refused with `body_too_slow`, and a body without a media type with `unsupported_media_type`.

## Documents

A test, a section document, an item, or a stimulus is created from its QTI document at a root and path, and becomes the first version of a new content object, of the kind that the root element of the document says:

| `kind` | Identifier prefix | Root element |
|---|---|---|
| `test` | `tst` | `qti-assessment-test` |
| `section` | `sec` | `qti-assessment-section`, the document a test's `qti-assessment-section-ref` names |
| `item` | `itm` | `qti-assessment-item` |
| `stimulus` | `stm` | `qti-assessment-stimulus` |

An item that presents a shared stimulus refers to it by its path:

```sh
cat >/tmp/provatia-passage.xml <<'EOF'
<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="practice-passage" title="The red planet">
  <qti-stimulus-body><p>Mars has two moons, Phobos and Deimos.</p></qti-stimulus-body>
</qti-assessment-stimulus>
EOF
cat >/tmp/provatia-practice.xml <<'EOF'
<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="practice-red-planet" title="Red planet, practice" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>ChoiceB</qti-value></qti-correct-response>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-assessment-stimulus-ref identifier="passage" href="../stimuli/passage.xml"/>
  <qti-item-body>
    <p><img src="../images/practice.png" alt="A rust-coloured planet"/></p>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-prompt>How many moons does Mars have?</qti-prompt>
      <qti-simple-choice identifier="ChoiceA">One</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Two</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>
EOF
api "$PROVATIA_URL/v1/content?root=$root&path=stimuli/passage.xml" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "Content-Type: application/xml" \
  --data-binary @/tmp/provatia-passage.xml >/dev/null
practice=$(api "$PROVATIA_URL/v1/content?root=$root&path=items/practice.xml" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "Content-Type: application/xml" \
  --data-binary @/tmp/provatia-practice.xml)
practice_id=$(jq --raw-output '.id' <<<"$practice")
```

The answer is `201 Created`, with `Location: /v1/content/<item>` and the item as of its latest version:

```json
{ "id": "itm_01m92q1x32e5arepndyjrxcwge", "qti_identifier": "practice-red-planet", "title": "Red planet, practice", "version": 1, "root": "rot_01m92q11dze3f9qng39zqa6e48", "path": "items/practice.xml", "created_at": "2026-12-05T09:02:40.226871Z", "kind": "item", "companion_materials": [] }
```

An item as of a version, here, read again, or in the answer of an import, says what its author, or the page that shows it to candidates, has to see to, though it is stored:

| Member | Given for |
|---|---|
| `key_fault` | A key on which no response scores, as `scores_nobody`, or one of whose values no candidate can give, as `unmatched_key`; absent for any other. The [description](#descriptions) says what is wrong |
| `companion_materials` | Each kind of material that its `qti-companion-materials-info` declares, which the [player](../player.md) leaves to the page that hosts it: `calculator`, `rule`, `protractor`, `digital_material`, and `physical_material` |

A refusal names what is at fault:

| Document | Refused with |
|---|---|
| One that does not validate | `invalid_content`, its violations in `errors` |
| One that names a file that is no [asset](#assets) of its root, or names it by an absolute URL: upload the file first, and name it by its path from the document | `invalid_content`, each reference in `errors` as it is written, with its line and column |
| One that keeps as written a style that loads from another host, as a formula may | `invalid_content`, each URL in `errors` |
| One whose QTI identifier content of its kind has | `qti_identifier_in_use` |
| One whose parts hold more than 16 MiB | `invalid_content` |
| A test that takes more than 128 MiB of memory, read with the section documents, items, and stimuli it pins, or a section document with those its references lead to | `invalid_content`, naming the test or the section document, and what it takes: divide it ([Limits](../kernel.md#limits)) |
| An item whose area in percentages lies on an image without a width and height, neither declared nor given by its file (interpretation INT-091) | `invalid_content` |
| An item whose drawing interaction has no canvas a browser shows, of a stated format or a file of the root (INT-035) | `invalid_content` |
| An item, a section document, or a test that refers to content its root does not hold: create the stimulus, the item, or the section document first | `invalid_content`, each reference in `errors` |
| A test that leads to more than 100,000 items, section documents, and stimuli, each counted for every reference and path that leads to it | `invalid_content`: divide the test |
| An item that holds more than 8 MiB of text with that of its stimuli, each counted at every reference to it, or a test that would pin one | `invalid_content`, naming the item: shorten them, or refer to them fewer times |
| A test that is invalid with the documents it refers to | `invalid_content` ([Tests](#tests)) |
| A test whose adaptive section names a file that is no asset of its root, or is larger than 16 MiB | `invalid_content` ([Tests](#tests)) |

A delivery would not run the last four, so that creating one refuses only what `POST /v1/deliveries` lists for `content_not_deliverable`.

## Versions

Every change is a new version, which leaves the earlier ones as they were. A document posted to an object's `versions` becomes its next version, at the path it is posted with, the object's own or one that holds nothing. It is of the object's kind and declares its QTI identifier; the answer is `201 Created`, with the object as of its latest version. A version may name with `follows=<n>` the one its document was written from, and is refused with `stale_version` once the object has a later one:

```sh
sed 's/title="Red planet, practice"/title="Red planet, revised"/' /tmp/provatia-practice.xml >/tmp/provatia-practice-2.xml
api "$PROVATIA_URL/v1/content/$practice_id/versions?root=$root&path=items/practice.xml&follows=1" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "Content-Type: application/xml" \
  --data-binary @/tmp/provatia-practice-2.xml | jq '{id, version, title}'
api "$PROVATIA_URL/v1/content/$practice_id/versions/1" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | grep --quiet 'title="Red planet, practice"'
```

```json
{ "id": "itm_01m92q1x32e5arepndyjrxcwge", "version": 2, "title": "Red planet, revised" }
```

`GET /v1/content/<id>` returns the object in the same representation, or with `?version=<n>` as of an earlier version, and `GET /v1/content/<id>/versions/<n>` returns version `n` as `application/xml`, byte for byte as it was submitted, through the API or in a package, its inclusions and template location as written.

## Parts

A root that an import created also holds the package's response processing templates, fragments, and outcome declarations, as parts: files that never change and are no content objects. A document's `xi:include`s, and the `template-location` of an item that holds no rules of its own and whose `template` names no standard template, resolve to the parts of its root by relative path, whether the document came in the package or through the API: an item at `api/moons.xml` whose body holds `<xi:include href="../fragments/moons.xml"/>` is shown with the fragment's content.

A document with an inclusion that resolves to nothing and has no `xi:fallback`, an item whose template is not standard and whose `template-location` names no part, or a document invalid once resolved, is refused with `invalid_content`, and `errors` names the file at fault:

```json
{ "type": "about:blank", "title": "Unprocessable Entity", "status": 422, "code": "invalid_content", "detail": "the document's inclusions do not resolve within its root; errors lists each", "errors": [ { "file": "items/q1.xml", "line": 6, "column": 5, "detail": "xi:include names ../fragments/absent.xml, which no fragment resource or the including resource declares, and holds no xi:fallback" } ] }
```

## Portable custom interaction modules

The modules of an item's portable custom interactions are assets of its root. When an item version is stored, the kernel finds the file each module is loaded from first, and the one it is loaded from when that fails:

| Step | Rule |
|---|---|
| Who names the location | The interaction's `qti-interaction-module`, or else the module resolution files, `modules/module_resolution.js` and `modules/fallback_module_resolution.js` unless `qti-interaction-modules` names others |
| What a location is | A path from the top of the root (interpretation INT-026), to which `.js` is appended unless it ends in it; every other reference of an item is relative to the item |
| What counts as absent | An absolute URL, and a path that names no asset of the root |
| How long a player waits | The `waitSeconds` of the resolution file, or 7 seconds (INT-073) |

Upload an item's resolution files and modules before the item. The [item view](candidate.md#portable-custom-interactions) carries the asset URL of each file.

An item naming a module with no location among the assets of its root, or whose resolution file is no JSON object of `paths` with a `waitSeconds` of a whole number from 0 where it has one, is refused with `invalid_content`, and `errors` names the file at fault. So is an item created through the API that names resolution files of more than 1 MiB together:

```json
{ "type": "about:blank", "title": "Unprocessable Entity", "status": 422, "code": "invalid_content", "detail": "the item's portable custom interactions name modules that do not resolve within its root; errors lists each problem by file", "errors": [ { "file": "items/graph.xml", "detail": "module graph has no location that is a file of the package: not https://cdn.example/graph.js" } ] }
```

## Listing content

`GET /v1/content` lists the tenant's content objects of every kind, a page at a time, as of their latest versions, each with the number of that version as `version`, limited to those the filters given match:

| Parameter | Matches |
|---|---|
| `ids` | The content objects of up to 100 identifiers, with commas between them; one that the tenant does not have is left out |
| `kind` | Content of the kind: `item`, `test`, `section`, or `stimulus` |
| `qti_identifier` | The content object with the QTI identifier, of each kind |
| `title` | Content whose title contains the text, compared without regard to case or to how an accent is encoded, so that a picker finds `Red planet` by `red` |
| `interactions` | Items that hold an interaction of one of up to 30 kinds, with commas between them: `qti-choice-interaction`, or, for a portable custom interaction, its element and its type, `qti-portable-custom-interaction:urn:example:graph` |
| `interactions_except` | Items that hold an interaction of any other kind than those given, which finds what a client that knows some kinds cannot show |
| `topic` | Items of the [topic](#topics), compared without regard to case |

`order=newest_first` has the object created last lead, in the place of the first. The items of one package come in the order of their paths. An item whose latest version declares a maximum for its outcome variable `SCORE` has it as `maximum_score`. Its `answer_scores` say what one answer gives that `SCORE`, such as an option chosen or a gap filled: the `minimum` for the worst one, less than 0 where it takes something away, and the `maximum` for the best, each range once where parts of the item score otherwise. They are empty where the item scores in a way that its document does not show so. A test names in `external_scored` who, other than processing, scores an outcome of its latest version or of an item it pins: `human`, `externalMachine`, both, or nobody.

```sh
api "$PROVATIA_URL/v1/content?kind=item&title=red%20planet&interactions=qti-choice-interaction&order=newest_first" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL"
```

```json
{ "data": [ { "id": "itm_01m92q1x32e5arepndyjrxcwge", "kind": "item", "qti_identifier": "practice-red-planet", "title": "Red planet, revised", "version": 2, "interactions": [ "qti-choice-interaction" ], "answer_scores": [ { "minimum": 0.0, "maximum": 1.0 } ], "created_at": "2026-12-05T09:02:40.220518Z" }, { "id": "itm_01m92px12tetsrnqd61a3davm3", "kind": "item", "qti_identifier": "red-planet", "title": "Red planet", "version": 1, "interactions": [ "qti-choice-interaction" ], "answer_scores": [ { "minimum": 0.0, "maximum": 1.0 } ], "created_at": "2026-12-05T09:00:00.481207Z" } ] }
```

## Topics

An item may have a topic, which says where a tenant files it. It belongs to the item and to none of its versions, so that giving it one stores no version. It is a [change](conventions.md#changes) of the item as it was read:

```sh
change "$PROVATIA_URL/v1/content/$practice_id" --data '{ "topic": "Planets" }' | jq '{version, topic}'
api "$PROVATIA_URL/v1/topics" --header "Authorization: Bearer $PROVATIA_CREDENTIAL"
```

```json
{ "version": 2, "topic": "Planets" }
{ "data": [ { "topic": "Planets" } ] }
```

| Topic | What happens |
|---|---|
| Text of 1 to 100 characters, without the white space around it, each one that XML 1.0 can hold | The item has it |
| That of another item but for its case, or with an accent as a character of its own | The item has it as it was first written |
| `null` | The item has none |

`GET /v1/topics` lists each topic that an item has, a page at a time, in the order in which they were first written. A package carries them: an [export](#exports) states the topic of an item, and an import gives an item without one the first entry of the first classification of the purpose `discipline` of its resource, when that is a topic, and changes no topic an item has.

## Tests

A test version pins, when it is created, the latest version stored at the path each of its references names within its root, or the version of an [item or a section of another root](#items-and-sections-of-other-roots) placed there: the section documents of its section references, at any depth, the items of its item references and of those of its section documents, and the stimuli those items present. A later version at one of those paths leaves the test version as it was:

```sh
cat >/tmp/provatia-practice-test.xml <<'EOF'
<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="practice-planets" title="Planets, practice">
  <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/practice.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
EOF
practice_test=$(api "$PROVATIA_URL/v1/content?root=$root&path=test.xml" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "Content-Type: application/xml" \
  --data-binary @/tmp/provatia-practice-test.xml)
practice_test_id=$(jq --raw-output '.id' <<<"$practice_test")
jq --exit-status '.items[0].version == 2 and (.stimuli | length) == 1' <<<"$practice_test" >/dev/null
```

A test is represented with what its version pins: the item version of each item reference, the section versions, each with the `path` at which the root of the test holds it, and the stimulus versions.

```json
{ "id": "tst_01m92px12yf8qvgv88322cfnjs", "qti_identifier": "planets", "title": "Planets", "version": 1, "root": "rot_01m92px12qfcma3avvey6jgs5a", "path": "test.xml", "created_at": "2026-12-05T09:00:00.481207Z", "kind": "test", "items": [ { "reference": "I1", "item": "itm_01m92px12tetsrnqd61a3davm3", "version": 1 }, { "reference": "I2", "item": "itm_01m92px12vfn7bbw0f26cw8ms9", "version": 1 }, { "reference": "I3", "item": "itm_01m92px12wew8b2brayzn6by49", "version": 1 } ], "sections": [], "stimuli": [] }
```

A test with a reference that names no path within the root, or a path that holds no document of the kind it names, is refused with `invalid_content`, and `errors` names each such reference by the path of the document that holds it:

```json
{ "type": "about:blank", "title": "Unprocessable Entity", "status": 422, "code": "invalid_content", "detail": "the document has references that resolve to nothing in its root; errors lists each", "errors": [ { "file": "test.xml", "detail": "item reference I2 names items/absent.xml, which is not an item of the root" } ] }
```

The test is then read with the section documents and the items its references resolve to, and refused with `invalid_content`, each violation at its line and column in `errors`, where it reads a variable its item does not declare as the expression needs, maps a response that declares no mapping, reads the `duration` of an item that is not time-dependent, or names in a template default no template variable of its item:

```json
{ "type": "about:blank", "title": "Unprocessable Entity", "status": 422, "code": "invalid_content", "detail": "the document is not valid QTI 3.0.1; errors lists each violation", "errors": [ { "line": 4, "column": 100, "detail": "qti-variable names I1.NOPE, which item I1 does not declare" } ] }
```

A test whose adaptive section names in its `qti-adaptive-selection` a file that is not an asset of the root, or an asset larger than 16 MiB, is refused with `invalid_content`, as "Adaptive section files are stored" in `specs/kernel/content-repository` requires, since a delivery would send the file to the section's CAT engine; `errors` names each such file by the `href` that names it and the path of the document that holds the section:

```json
{ "type": "about:blank", "title": "Unprocessable Entity", "status": 422, "code": "invalid_content", "detail": "files the adaptive sections of the test name cannot be sent to their CAT engines; errors lists each", "errors": [ { "file": "test.xml", "detail": "cat/S1.json is not an asset of the root" } ] }
```

### What refers to content

`GET /v1/content/{content}/references` lists the content objects whose latest versions refer to a version of one, a page at a time, each with the versions it refers to:

| Of | The list holds |
|---|---|
| An item, a section | The tests that pin it, also through a section document, and the sections that hold a reference to it |
| A stimulus | The tests that pin it, and the items that present it |
| A test | Nothing |

A test keeps the version it pinned; an item and a section refer to the version that the path they name holds now. A test names in `through` each section document it pins whose latest version refers to the object, with the `referenced_versions` of that one: a later version of an item reaches the test through a later version of the section.

```sh
api "$PROVATIA_URL/v1/content/$practice_id/references" --header "Authorization: Bearer $PROVATIA_CREDENTIAL"
```

```json
{ "data": [ { "id": "tst_01m92q2x7gf6pvd3m1c0rhz8sa", "kind": "test", "qti_identifier": "practice-planets", "title": "Planets, practice", "version": 1, "referenced_versions": [ 2 ] } ] }
```

`GET /v1/content/{item}/deliveries`, with `deliveries:read`, lists the deliveries whose test version pins a version of an item, the latest first, each with the `versions` of the item that score its attempts: the one its last rescoring with the item put in place, or else those the test version pins, and whether the item is `annulled` there.

### Items and sections of other roots

A test refers to items of several roots, such as those of several imports, through a root created holding them. The request names up to 1,000 `items`, and as many `sections`, each in the `version` given or, without one, in its latest version at that moment, as "Items placed in a root" and "Sections placed in a root" in `specs/kernel/content-repository` require, and the answer gives the version and the path of each, in the order of the request:

```sh
combined=$(api "$PROVATIA_URL/v1/roots" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json "$(jq --arg practice "$practice_id" \
    '{items: [{item: $practice, version: 1}, {item: .items[0].id}]}' <<<"$import")")
references=$(jq --raw-output '.items | to_entries[]
  | "<qti-assessment-item-ref identifier=\"I\(.key + 1)\" href=\"\(.value.path)\"/>"' <<<"$combined")
combined_test=$(api "$PROVATIA_URL/v1/content?root=$(jq --raw-output '.id' <<<"$combined")&path=test.xml" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "Content-Type: application/xml" \
  --data-binary "<qti-assessment-test xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"combined-planets\" title=\"Planets, combined\">
  <qti-test-part identifier=\"P1\" navigation-mode=\"nonlinear\" submission-mode=\"individual\">
    <qti-assessment-section identifier=\"S1\" title=\"Planets\" visible=\"true\">$references</qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>")
combined_test_id=$(jq --raw-output '.id' <<<"$combined_test")
jq --exit-status '[.items[].version] == [1, 1]' <<<"$combined_test" >/dev/null
echo "$combined"
```

```json
{ "id": "rot_01m92q3v5hf1hr8g4m9x0n6c2t", "created_at": "2026-12-05T09:03:20.117402Z", "items": [ { "item": "itm_01m92q1x32e5arepndyjrxcwge", "version": 1, "path": "rot_01m92q11dze3f9qng39zqa6e48/items/practice.xml" }, { "item": "itm_01m92px12tetsrnqd61a3davm3", "version": 1, "path": "rot_01m92px12qfcma3avvey6jgs5a/items/item-1.xml" } ], "sections": [] }
```

The path of an item is a directory named for the root that stored the version, followed by the version's path there. That of a section is a directory named for the section and the number of its version, as in `sec_01m92q4c1gfgw8c3t5b7e9k2md-1/sets/planets.xml`, followed likewise:

- Of several versions of items stored at one path, the second is placed in that directory with `-2` after its name, the third with `-3`, and so on.
- A reference to the path, percent-encoded where it holds a `%`, a space, a `#`, or a `?`, resolves to the version placed there, whatever versions the item or the section gains.
- Its own references, to its images, parts, modules, stimuli, items, and sections, resolve in the root that stored it. A test that refers to a section pins the version of each item the section refers to when the test version is created.
- A request that names a version the tenant lacks, or one whose path there would be longer than the 1,024 bytes of a path, is refused with `invalid_request`, naming its entry, and creates nothing.
- Once a placed item or section is deleted, its path holds nothing, and the request repeated with its idempotency key is answered without it.

## Packages

A content package is imported whole: the kernel creates a root and places the package's tests, sections, items, stimuli, and assets in it at their paths in the package, so a reference such as `../images/mars.png` in `items/item-1.xml` resolves to `images/mars.png` of the same package. A document whose kind and QTI identifier the tenant holds becomes that object's next version, and any other a new object; one that is as the latest version is, with the files and the documents it refers to, becomes no version, as "Unchanged documents of a package" in `specs/kernel/content-repository` requires. Everything is stored in one transaction, or nothing is. The [start page](README.md#import-a-content-package) imports the planets package; the answer is `201 Created` with the root and what it holds, each list ordered by path:

```json
{ "root": "rot_01m92px12qfcma3avvey6jgs5a", "tests": [ { "id": "tst_01m92px12yf8qvgv88322cfnjs", "qti_identifier": "planets", "title": "Planets", "version": 1, "root": "rot_01m92px12qfcma3avvey6jgs5a", "path": "test.xml", "created_at": "2026-12-05T09:00:00.481207Z", "kind": "test", "items": [ ... ], "sections": [], "stimuli": [] } ], "sections": [], "items": [ ... ], "stimuli": [], "assets": [ { "id": "ast_1ay8gdyb1shndv9h5te424hwpd", "root": "rot_01m92px12qfcma3avvey6jgs5a", "path": "images/mars.png", "media_type": "image/png", "size": 6900, "created_at": "2026-12-05T09:00:00.481207Z" }, ... ], "unchanged": [], "restored": [] }
```

`unchanged` lists the identifiers of the content objects of which the import stored no version; the lists before it hold them as of the version the tenant had. `restored` names each object that the package gave the document of an earlier version, which a later one had replaced, as `{ "content": "itm_01m92q1x32e5arepndyjrxcwge", "version": 1 }`: an old package has then undone a later change, and the version it replaced is the one before the version listed.

A test pins what [Tests](#tests) states. Each file the manifest declares is stored at its path in the root, as the package holds it:

| File | Stored as |
|---|---|
| The document of a resource of type `imsqti_test_xmlv3p0`, `imsqti_section_xmlv3p0`, `imsqti_item_xmlv3p0`, or `imsqti_stimulus_xmlv3p0`: the file its `href` names, or its one file | A version of a content object |
| A file of a resource of type `imsqti_fragment_xmlv3p0`, `imsqti_rptemplate_xmlv3p0`, `imsqti_resprocessing_xmlv3p0`, or `imsqti_outcomes_xmlv3p0`, or another file a document includes | A [part](#parts) |
| Any other file | An asset, whose media type follows its extension |

The manifest is kept as the package holds it, so that an [export](#exports) declares each file with the resource it was imported with.

`errors` names each file at fault in a package that is refused:

| Package | Refused with |
|---|---|
| Longer than 128 MiB | `body_too_large` |
| Not whole within 10 minutes | `body_too_slow` |
| Expanding past 500 MB, or holding a file past 100 MB or a stylesheet past 2 MiB | `invalid_content` |
| Whose tests lead to more than 100,000 items, section documents, and stimuli together, each counted for every test, reference, and path that leads to it | `invalid_content`: send fewer tests at once |
| Whose documents, read, take more than 256 MiB of memory less the package's length | `invalid_content`, naming the document that passed the limit: split the package. It takes [5,000 items and more](../kernel.md#limits) |
| Unreadable, or holding an LTI resource link, a question that another tool shows | `invalid_content` |
| Of QTI 1 or 2 | `invalid_content`, naming the version: convert the package to QTI 3 |
| Holding two documents of one kind with one QTI identifier | `invalid_content` |
| Holding a document [Documents](#documents) refuses | `invalid_content` |

## Exports

A test version, with the sections, items, and stimuli it pins, or a set of up to 1,000 item versions, with the stimuli they refer to, is exported as a content package, as "Package export" in `specs/kernel/content-repository` requires. Exporting the planets test and importing the export again stores no version, since the tenant has each of its documents:

```sh
api "$PROVATIA_URL/v1/exports" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json "{\"test\": \"$test_id\", \"test_version\": 1}" --output /tmp/provatia-export.zip
api "$PROVATIA_URL/v1/packages" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --header "Content-Type: application/zip" \
  --data-binary @/tmp/provatia-export.zip | jq --exit-status '.tests[0].version == 1 and (.unchanged | length) > 0' >/dev/null
```

A set of item versions is exported as `{ "items": [ { "item": "itm_01m92q1x32e5arepndyjrxcwge", "version": 2 } ] }`. The answer is the package, as `application/zip`, which yields the same content imported into an empty tenant:

| In the package | Where, and how |
|---|---|
| A document | At its path, once, byte for byte as stored, but for a reference to what the test's root has in several directories, which names the shortest, and the first of those as short |
| The parts and assets of its root | At their paths. Where two paths differ in case alone, unpack the archive on a file system that tells them apart, which those of Windows and macOS do not by default |
| An [item or a section of another root](#items-and-sections-of-other-roots), with the files of that root | Under the directory the test's root has it in, with what the section refers to; its modules and resolution files also at their paths in that root, since a module location starts at the top of a package |
| The declaration of a file of an imported root | As the imported package declared it, with its type, metadata, dependencies, and variants; a version of a document stored later has a declaration of its own |
| What an item's document states of it: its interactions, whether it holds several, its feedback, whether it has a solution, how it is scored, whether it is a template or depends on time, and the tool that wrote it | In the QTI metadata of its resource, each element that the package it was imported with did not state |
| An item's [topic](#topics) | In the LOM metadata of its resource, as a classification of the purpose `discipline`, in place of the first of that purpose the package was imported with |
| The package's identifier and metadata | Those of the import that stored every version exported, if one did |

An item version pins no stimulus, so each is exported in the version that a test created now would pin. An export is refused with `invalid_request`, naming `/items` or `/test_version`, when no import would take it: the root of an item lacks a stimulus the item refers to, two roots hold different bytes at one path, a file of the root of a placed item has a path of more than 1,024 bytes with its directory, two versions of one item, section, or stimulus are among the documents, the files or the package are longer than 128 MiB, or the documents, with their metadata, take more memory than an import may: export fewer versions at once. It is refused with `invalid_content`, and each file at fault in `errors`, when the root of one holds a file that no package may hold. The refusal of two versions names both, and where the test has each: refer to one of them, since an import knows content by its QTI identifier. The refusal of two files at one path names the path and a document of each root:

| Exported | Its files are at one path when | Do |
|---|---|---|
| Item versions | Two roots hold different files at any path, as two imports that each have an `images/1.png` | Export the items of each root in a package of their own |
| A test version with items of other roots | Two of these have portable custom interactions whose module or resolution files differ, as two packages that each have a `modules/module_resolution.js` | Import the two again in one package, whose files serve both, and refer to the versions that import stores; the test is delivered as it is meanwhile, each item with its own modules |

## Files of a root

`GET /v1/roots/<root>/file?path=<path>` returns what a path of a root holds: a document's latest version in that root, or the version placed there, as `application/xml`, a part's bytes in the media type its extension gives, or an asset's bytes in its media type:

```sh
api "$PROVATIA_URL/v1/roots/$root/file?path=images/practice.png" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" --output /dev/null --write-out '%{content_type}\n'
```

```text
image/png
```

## Descriptions

`GET /v1/content/<id>/versions/<n>/description` describes a version of any kind without executing it, as "Content description" in `specs/kernel/content-repository` requires. A client reads a test's score range here instead of parsing QTI:

```sh
api "$PROVATIA_URL/v1/content/$test_id/versions/1/description" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL"
```

```json
{ "kind": "test", "qti_identifier": "planets", "title": "Planets", "root": "rot_01m92px12qfcma3avvey6jgs5a", "path": "test.xml", "answer_scores": [], "unmatched_keys": [], "companion_materials": [], "outcomes": [ { "identifier": "SCORE", "cardinality": "single", "base_type": "float", "maximum": 3.0 } ], "interactions": ["qti-choice-interaction"], "context_variables": [], "plays_sound": false, "adaptive_sections": [], "vendor_extensions": [], "structure": { "time_limits": {}, "shows_solutions": false, "parts": [ { "identifier": "P1", "navigation_mode": "nonlinear", "submission_mode": "individual", "time_limits": {}, "sections": [ { "depth": 0, "identifier": "S1", "title": "Planets", "time_limits": {}, "item_references": ["I1", "I2", "I3"] } ] } ] }, "items": [ { "qti_identifier": "largest-planet", "title": "Largest planet" }, { "qti_identifier": "morning-star", "title": "Morning star" }, { "qti_identifier": "red-planet", "title": "Red planet" } ] }
```

| Member | Holds |
|---|---|
| `kind`, `qti_identifier`, `title` | What the version is, and the QTI identifier and title it declares |
| `root`, `path` | The root that holds the version, and its path within the root, where a test created in that root refers to it while no later version is stored at that path |
| `outcomes` | Its outcome variables, in the order declared, each with its cardinality, its base type unless it is a record, its `normal-minimum` and `normal-maximum` as `minimum` and `maximum` when declared, and, when declared, its `external-scored`, `human` or `externalMachine`, as `external_scored`, its `view`, and its `interpretation`; as `unreached_entries`, the `source-value` of each entry of its lookup table that no number reaches, since an entry before it matches every number that it matches, as the first of a table of lower bounds does that begins with the lowest; absent where there is none |
| `interactions` | Each kind of interaction used, named as in [the list](#listing-content), in order of first use: an item's own, a test's those of the items its version pins, and a section document's those of the items its references name now |
| `context_variables` | Its context variables, in order of first declaration, each by `identifier` with its cardinality and its base type unless it is a record: an item's own, a test's own and then those of the items its version pins, and a section document's those of the items its references name now. A variable declared with another cardinality or base type elsewhere is listed with each |
| `plays_sound` | Whether its content plays a sound: an `audio`, a `video`, or an `object` whose media type is of either. A test's counts the items, the section documents, and the shared stimuli its version pins, and a section document's the items and section documents its references name now; an item's leaves its shared stimuli to theirs. What a portable custom interaction plays does not count, since its document does not say |
| `adaptive_sections` | Each section whose items a CAT engine chooses, by `identifier`, with the `engine` its `qti-adaptive-engine-ref` names, those of the section documents a test version pins, or a section document's references name, included |
| `vendor_extensions` | Each element of the version's own document whose behaviour a vendor defines, and then the first of each item and section document that a test version pins, or that a section document's references name now, in the order of their paths: by `kind`, at its `line` and `column` in the document whose `path` within the root and whose `title` it gives. Such an element is a `qti-custom-interaction`, a `qti-custom-operator`, or a `qti-selection` or `qti-ordering` with an attribute or an element of a vendor's namespace, and no test that leads to one is delivered |
| `key_fault` | As [above](#documents), of an item |
| `answer_scores` | What one answer to an item gives, as in [the list](#listing-content); empty for content of another kind |
| `unmatched_keys` | Each response variable of an item, as `variable`, whose correct response, or whose mapping where it gives points, no candidate can give: the `values` that are none of its `options`, such as `C`, or a pair that its interaction does not make, such as `T1 G3` without a gap `G3`, or `G1 T1` for `T1 G1`; `most`, how many values of the correct response a candidate can give, where it holds more; the `options`; and the `line` and `column` of its declaration |
| `companion_materials` | Each companion material an item declares, by its `kind`, with the label of a file, or the description of any other, as `title` |
| `structure` | A test's alone: its own `time_limits`; as `shows_solutions`, whether a [review](candidate.md#reviewing-the-completed-attempt) under `responses_and_solutions` can show the solution of any of its questions; and its `parts` in order, each with its `identifier`, its `title` when it has one, its `navigation_mode`, `submission_mode`, and `time_limits`, the context variable that chooses it for a candidate as `chosen_by`, where its only `qti-pre-condition` asks whether that holds its identifier, then with `presented_unchosen`, whether an attempt that is given no value of the variable is presented it, and its `sections` in document order, those of the section documents its version pins included. A section has its `depth`, 0 for one the test part holds and one more for each section around it, which stands before it; its `identifier`, `title`, and `time_limits`; the `identifier` of each item reference it holds itself, in document order, as `item_references`; and, when it selects, how many members it `presented`. Each `time_limits` gives `minimum_seconds` and `maximum_seconds` where its `qti-time-limits` declares them |
| `items` | A test's: each item its version pins, by its `qti_identifier` and its `title`, those of the section documents it pins included, in the order of the identifiers, each once, by which a client finds the tests that can present an item, whatever their test; and, as `externally_scored`, those of the item's `outcomes` that are scored externally, if any; empty for another kind |
| `questions` | Where an item reference of a test, or of a section document, names an item that stands for several questions or for none, how many its `data-questions` states, by the identifier of the reference, such as `{ "I2": 10 }` |

## Deletion

`DELETE /v1/content/<id>` deletes a content object and every version of it, permanently, and answers `204 No Content`. Content that a delivery or a test version references, or to which the latest version of other content refers, as an item does to the stimulus it presents, is refused with `content_in_use`, whose `referenced_by` lists up to 100 deliveries, 100 test versions, and 100 other contents, each with the number of its latest version, `detail` counting the rest. A deleted delivery references the content until `delivery.removed` is recorded. It is not listed: when only such deliveries are left, `referenced_by` is empty and `detail` says that their removal is in progress:

```json
{ "type": "about:blank", "title": "Conflict", "status": 409, "code": "content_in_use", "detail": "the item itm_01m92px12tetsrnqd61a3davm3 is referenced by the deliveries, test versions, and content referenced_by lists, so it stays", "referenced_by": { "deliveries": ["dlv_01m92q79rwft48nwwxbdjt2j29"], "test_versions": [ { "test": "tst_01m92px12yf8qvgv88322cfnjs", "version": 1 } ], "content": [] } }
```

A deletion and a request that adds a version of the object, or a version or a delivery that references one, are made one after the other, so the deletion either sees the reference and is refused or removes the object before the other request finds it. A test is deleted with what its versions pin, and an item it pinned can then be deleted; a stimulus can once each item that presents it is deleted or has a later version that does not. The paths that held the object, and its QTI identifier, are free again; the parts and assets of its roots stay, since other documents may use them. A root that holds no version of any content object is deleted with its parts and assets once 30 days have passed since it and its last asset were created:

```sh
for content in "$practice_test_id" "$combined_test_id" "$practice_id"; do
  api --request DELETE "$PROVATIA_URL/v1/content/$content" \
    --header "Authorization: Bearer $PROVATIA_CREDENTIAL"
done
```
