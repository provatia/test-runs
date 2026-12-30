# Item bank

An organisation's item bank, which `specs/platform/item-bank` requires: the content of its tenant in the kernel, of which the assessment platform stores none.

## Importing a package

`POST /v1/packages`, with `content:write`, takes a QTI 3 content package as `application/zip`, of at most 128 MiB, the kernel's bound, and imports it into the kernel with the organisation's API credential. A request repeated with its [`Idempotency-Key`](conventions.md#idempotency) imports nothing and is answered with what the first imported; one without a key imports the package again, which adds a version of what changed alone. It answers with 201 and each content object of the package: its identifier, `kind`, QTI identifier, title, and version, and what of that version will not work, as the [kernel](../kernel-api/content.md#documents) states it: `key_fault`, where nobody can score on an item or its key holds an answer that no candidate can give, and `companion_materials`, the kinds of material it declares, which no candidate gets. `unchanged` says that the tenant had it so already, and `restored_version` which earlier version an older package put in the place of a later one, whose change is then undone. The package that the [start page](README.md) imported is held already:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/packages" --header "Content-Type: application/zip" \
  --data-binary @/tmp/provatia-examination.zip | jq '.content[] | select(.kind == "test")'
```

```json
{
  "id": "tst_01m9tjr8x1f6qnc4v2d7h9k3pw",
  "kind": "test",
  "qti_identifier": "examination-mars",
  "title": "Mars examination",
  "version": 1,
  "companion_materials": [],
  "unchanged": true
}
```

A package the kernel refuses imports nothing, and is answered with 422 and `invalid_content`, whose `errors` holds each of the kernel's diagnostics: the `file` of the package, the `line` and `column` where the kernel gives them, and the `detail`. A package whose item binds an interaction to a response it does not declare is refused at the interaction:

```sh
rm -rf /tmp/provatia-undeclared && cp -R content/examination /tmp/provatia-undeclared
sed -i.original 's/<qti-choice-interaction response-identifier="RESPONSE"/<qti-choice-interaction response-identifier="RESPONSE_2"/' \
  /tmp/provatia-undeclared/items/moons.xml && rm /tmp/provatia-undeclared/items/moons.xml.original
(cd /tmp/provatia-undeclared && rm -f /tmp/provatia-undeclared.zip && zip -q -r /tmp/provatia-undeclared.zip .)
refused=$(curl "${curl_options[@]}" "$PROVATIA_PLATFORM_URL/v1/packages" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --header "Content-Type: application/zip" --data-binary @/tmp/provatia-undeclared.zip)
jq --exit-status '.code == "invalid_content" and .errors[0].file == "items/moons.xml" and .errors[0].line == 16' \
  <<<"$refused" >/dev/null
jq '.errors' <<<"$refused"
```

```json
[
  {
    "file": "items/moons.xml",
    "line": 16,
    "column": 5,
    "detail": "qti-choice-interaction is bound to RESPONSE_2, which no qti-response-declaration declares"
  }
]
```

A package longer than 128 MiB is refused with 413 and `body_too_large`, one that is not whole within 10 minutes with 413 and `body_too_slow`, and one for which other imports leave an instance no room with 503 and `temporarily_unavailable`: it may be repeated after the seconds that the header `Retry-After` names.

## Listing content

`GET /v1/content`, with `content:read`, lists the item bank a page at a time, the content created last first. These parameters narrow it, together:

| Parameter | Lists only |
|---|---|
| `ids` | The content objects of up to 100 identifiers, with commas between them; one that the item bank does not have is left out |
| `kind` | Content of one kind: `item`, `test`, `section`, or `stimulus` |
| `title` | Content whose latest version's title contains the text, compared without regard to case |
| `question_kind` | Items that hold a question of one [kind](#kinds-of-question) |
| `topic` | Items of one [topic](#topics), compared without regard to case |

Each is listed as of its latest version, whose number is `version`; its versions are numbered from 1 to it. A question that declares how many points it gives at most has them as `points`:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/content?kind=test&title=mars" | jq '.data[] | {kind, qti_identifier, title, version}'
```

```json
{ "kind": "test", "qti_identifier": "examination-mars", "title": "Mars examination", "version": 1 }
```

`GET /v1/content/{content}`, with `content:read`, returns one content object by its identifier, as the list shows it but without its kinds of question and its points:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/content/$test" | jq '{kind, title, version}'
```

```json
{ "kind": "test", "title": "Mars examination", "version": 1 }
```

The item bank is the content of the organisation's tenant, so it lists content another client of the tenant created through the kernel as well.

### Kinds of question

The list gives each item its `question_kinds`, one for each kind of interaction its latest version holds, in order of first use:

| Kind | Interactions |
|---|---|
| `choice` | Choice |
| `statements` | Match |
| `typed` | Text entry |
| `essay` | Extended text |
| `spoken` | The portable custom interaction that records, `urn:provatia:interaction:recording` |
| `gaps` | Inline choice, gap match |
| `words` | Hot text |
| `picture` | Hot spot, select point, position object, graphic associate, graphic gap match, graphic order |
| `other` | Associate, custom, drawing, end attempt, order, slider, upload, any other portable custom |

A media interaction, which plays a sound or a video, counts as none.

```sh
staff "$PROVATIA_PLATFORM_URL/v1/content?question_kind=essay&title=red%20planet" | jq '.data[] | {title, question_kinds}'
```

```json
{ "title": "Red planet, essay", "question_kinds": ["essay"] }
```

### Topics

An item has at most one topic, of 1 to 100 characters, which belongs to none of its versions. `PATCH /v1/content/{content}`, with `content:write` and the `ETag` of its `GET` as `If-Match`, states or changes it, or removes it with `null`. A topic that another item has in another case is written as it was first. Content of another kind has none, and is refused with 422:

```sh
essay=$(staff "$PROVATIA_PLATFORM_URL/v1/content?kind=item&title=essay" | jq --raw-output '.data[0].id')
change "$PROVATIA_PLATFORM_URL/v1/content/$essay" --data '{"topic": "Planets"}' | jq '{title, version, topic}'
```

```json
{ "title": "Red planet, essay", "version": 1, "topic": "Planets" }
```

`GET /v1/topics`, with `content:read`, lists the topics that items have, a page at a time, in the order in which they were first written:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/topics" | jq --compact-output .data
```

```json
[{ "topic": "Planets" }]
```

### Where content is used

`GET /v1/content/{content}/references`, with `content:read`, lists the content objects whose latest versions hold a version of the content object, a page at a time, oldest first: the tests, the sections kept as documents of their own, and, for a stimulus, the items that present it. Each names as `referenced_versions` the versions it holds, and a test as `examinations` how many examinations offer a version of it, of any state. The test of a [preview](#previewing-content) is not among them:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/content/$essay/references" | jq '.data[0] | {kind, title, version, referenced_versions}'
```

```json
{ "kind": "test", "title": "Mars examination", "version": 1, "referenced_versions": [1] }
```

A test that holds it through a question set names the set in `through`, with the versions that the set's own latest version holds: a later version of a question reaches such a test once the set holds it, and the test is changed after that.

`GET /v1/content/{content}/examinations`, with `content:read`, lists the published and closed examinations whose test holds a question, whatever version of the test each offers, the latest published first. Each has the `versions` of the question that score it, when it opens, how many of its entries have `started`, how many have a `released` result, and whether the question is [`annulled`](results.md#annulling-a-question) there. One with an earlier version takes the latest by a [rescoring](results.md#rescoring-an-examination), which also gives it to whoever starts afterwards:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/content/$essay/examinations" \
  | jq '.data[] | select(.title == "Mars") | {title, state, versions, started, released}'
```

```json
{ "title": "Mars", "state": "closed", "versions": [1], "started": 1, "released": 1 }
```

## Reading a content version

`GET /v1/content/{content}/versions/{version}`, with `content:read`, answers with the version's QTI document, as `application/xml`, byte for byte as it was stored. The audit trail tells [who read](audit.md#reading-the-trail) a version of a question or a passage, here and wherever else the API answers with one:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/content/$essay/versions/1" | cmp - content/examination/items/essay.xml
```

`GET /v1/content/{content}/versions/{version}/description` describes the version without executing it: its `title`; its `outcomes`, in the order declared, each with its `minimum` and `maximum` when declared and, when it is scored externally, who scores it as `external_scored`, `human` or `external_machine`, with the `unreached_entries` of its lookup table, as the [kernel](../kernel-api/content.md#descriptions) names them; its `question_kinds`, those of a test being the [kinds](#kinds-of-question) of its questions; whether it, or a question of a test, `declares_context`, a variable whose value a preview or an examination gives; its `vendor_extensions`, each element of its document whose behaviour a vendor defines, by its name as `kind` with its `line` and `column`: a `qti-custom-interaction`, a `qti-custom-operator`, and a `qti-selection` or `qti-ordering` with an attribute or an element of a vendor's namespace, and then the first of each question and section document of a test, or of a section document, with the `title` of that document; its `key_fault`, its `unmatched_keys`, and its `companion_materials`, as the [kernel's](../kernel-api/content.md#descriptions) gives them; and, for a test, its `structure`: its test parts and their sections, as the [kernel's](../kernel-api/content.md) gives them, with their time limits in seconds, how many `questions` each holds, and as `questions_given` how many of them a candidate is given whom no branch rule or pre-condition leads past one, which is absent where some may be given more than others, so that a test is compared with the format of a testing programme before an examination offers it:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/content/$essay/versions/1/description" | jq '{title, outcomes, question_kinds}'
```

```json
{
  "title": "Red planet, essay",
  "outcomes": [{ "identifier": "SCORE", "minimum": 0.0, "maximum": 5.0, "external_scored": "human" }],
  "question_kinds": ["essay"]
}
```

An identifier whose prefix names no kind of content, `itm_`, `tst_`, `sec_`, or `stm_`, a version that is not a whole number from 1, and a content object or version the tenant does not hold are answered with 404 and `not_found`.

When the kernel does not answer, or answers with a failure of its own, a request of the item bank is answered with 503 and `kernel_unavailable`, and may be repeated.

## Questions

`POST /v1/questions`, with `content:write`, creates a question without a word of QTI, as `specs/platform/questions` requires. Whatever its kind, the request holds:

| Member | Holds |
|---|---|
| `kind` | One of the kinds below |
| `language` | The language of its texts, as a tag such as `en` or `ar`, in whose direction candidates read them |
| `text` | A [text](#texts) of one or more blocks, such as `<p>` |
| `title` | 1 to 200 characters; when omitted, the first words of the text, cut after a word at 100 characters at most, so a text without a word needs one |
| `points` | What the right answer gives, 0 to 1,000 with at most 2 decimals; 1 when omitted |
| `instructions` | A text that candidates read before the question, such as how to work, without a sound |
| `explanation` | A text that candidates read where their review shows it |
| `questions` | How many questions of a paper it stands for, 1 to 999: where each answer is a question of its own, as many as it has right answers, such as 10 for a text whose ten gaps are questions 11 to 20. Candidates and staff read those numbers, and count it as ten; 1 when omitted. The API keeps the number it is given, and the staff interface counts the answers as it saves |
| `look` | How its answers [look](#look) |
| `videos`, `help` | The captions of its [videos](#videos-and-help-with-words), and help with its words |
| `sounds` | What stands for each [sound](#texts) of the text, and how it is played |
| `passage` | The [passage](#passages) it is about |
| `root` | The root that holds its [files](#files), when it is about no passage |

An `id` in a question reaches the browser of the candidate, as do `uses`, `takes`, and the order of a list, so none of them should tell what is right: draw each `id` by chance where the order of writing would, as the staff interface does.

An option, a statement, a column, a choice of a gap, and a word of a bank hold words, a formula, or a picture that its `alt` describes: one that only decorates is refused, since a candidate who listens would not hear what there is to choose. Two of them that read the same are refused, since no candidate can tell which of them counts. A word that belongs in two gaps stands in the `bank` once, and its `uses` says how often it may be used, as the `takes` of a column does.

| `kind` | States beside them |
|---|---|
| `one_answer` | 2 to 20 `options`, each with an `id` that names it in a response and a `text` of one line; `right`, the `id` of the right one; and either `wrong_costs`, what a wrong answer takes away, or `points` in every option, in the place of the question's own |
| `several_answers` | `options` as before; `right`, a list of 1 or more; `points_for`, `all` for the points where every choice is right, the default, `each` for the points of each right choice, of which a wrong one takes one away, or `each_right` for the points of each right choice alone; and `choose` |
| `statements` | 1 to 20 `statements` and 2 to 5 `columns`, all with an `id` of their own and a `text`; `right`, a list of the one right column of each statement; `points_for`; and `choose`. With `as_pairs` as `true` they are shown as pairs to match in the place of a table: then there are up to 20 columns, and a statement may have several right ones. A column states as `takes` how many statements it takes, all of them when omitted |
| `typed` | `answer`, `number` or `text`; 1 to 20 `accepted`, each a string: a number such as `"1384.5"`, which is typed with a point or a comma before its decimals, may be with its thousands parted, as `1.384,5`, and has at most 15 digits where it is whole, or a text of at most 200 characters, in any case, which is kept without the characters that show nothing, with one plain space between its words and none around them, and is accepted with its apostrophes, quotation marks, dashes, and dots as a keyboard types them and as a word processor writes them; each that one before it accepts is left out; and `wrong_costs` |
| `essay` | `least_words` and `greatest_words`, each optional; and `guide`, a text that markers read beside each response and candidates never do |
| `spoken` | `prepare_seconds`, 0 to 600, and `speak_seconds`, 1 to 600; `begin_early`, `true` where a candidate may end the preparation and speak at once; `playback`, `true` where they may end the recording and hear it; and `guide` |
| `gaps` | [Gaps](#places-in-a-text) of its text, and what fills them |
| `words` | Which [words](#places-in-a-text) of its text are right |
| `places`, `labels` | [Places on a picture](#places-on-a-picture), to choose or to put words on |
| `parts` | 2 to 20 [`parts`](#questions-in-parts), each of another kind |

`choose` holds the `least` and the `greatest` number that a candidate chooses, marks, or matches, each optional, the least at most the number of right ones and the greatest at least that, and a `text` of at most 200 characters that they read who choose fewer or more.

`each_right` is of `several_answers`, `words`, and `places` alone. It needs the number of right ones as the `greatest` of `choose`, since a candidate who chose everything would otherwise have every point.

```sh
question=$(staff "$PROVATIA_PLATFORM_URL/v1/questions" --json '{
  "kind": "one_answer",
  "language": "en",
  "text": "<p>Which planet is known as the red planet?</p>",
  "options": [{ "id": "A", "text": "Venus" }, { "id": "B", "text": "Mars" }],
  "right": "B"
}')
jq . <<<"$question"
```

```json
{
  "id": "itm_01mb2v6c4tf5gr9w8q0n3x7k2e",
  "version": 1,
  "root": "rot_01mb2v6c1qe7wbv5n9k3y8d0rh",
  "path": "question-....xml",
  "question": {
    "kind": "one_answer",
    "title": "Which planet is known as the red planet?",
    "language": "en",
    "text": "<p>Which planet is known as the red planet?</p>",
    "points": 1,
    "options": [{ "id": "A", "text": "Venus" }, { "id": "B", "text": "Mars" }],
    "right": "B"
  }
}
```

The question is version 1 of an item, a QTI document that the platform keeps no copy of, at `path` in `root`. A question that lacks something is refused with 422 and `invalid_request`, and `errors` names every member at fault, as `/right`; nothing is stored. A request repeated with its [`Idempotency-Key`](conventions.md#idempotency) stores nothing and is answered with the question the first stored; where the first failed on its way, the repeat finishes it. Each version is recorded as `content.write`, whose resource is written `<item>/versions/<n>`, with the event `content.versioned`.

`GET /v1/questions/{item}`, with `content:read`, reads an item's latest version as a question, or the one that `version` names, whether it was written here or imported. An imported one may lack its `language`, or what stands for a sound or a video, which a change of it has to state:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/questions/$(jq --raw-output .id <<<"$question")?version=1" | jq '.question.right'
```

```json
"B"
```

`POST /v1/questions/{item}/versions`, with `content:write`, changes a question. It takes the question whole, but its `passage` and its `root`, which stay, and `version`, the one that was read and changed. The change is stored after the item's latest version, whichever it changes, so that of two authors at once neither loses their work; a test, an examination, and an attempt keep the version they hold. An option that stays keeps its `id`, by which a [rescoring](results.md#rescoring-an-examination) finds the responses given to an earlier version:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/questions/$(jq --raw-output .id <<<"$question")/versions" \
  --json "$(jq '{version} + .question + {points: 2}' <<<"$question")" | jq '{version, points: .question.points}'
```

```json
{ "version": 2, "points": 2 }
```

An item that holds what a question does not, such as a style sheet or a drawing, or more than one can, such as 21 options, would lose it when it is changed as one, so it is neither read nor changed as one: both are refused with 409 and `question_not_editable`, and `errors` names each thing that stands in the way:

```sh
drawing=$(staff "$PROVATIA_PLATFORM_URL/v1/content?kind=item&title=uploaded" | jq --raw-output '.data[0].id')
refused=$(curl "${curl_options[@]}" "$PROVATIA_PLATFORM_URL/v1/questions/$drawing" \
  --cookie "__Host-provatia-staff-session=$session")
jq --raw-output .code <<<"$refused"
```

```text
question_not_editable
```

### Places in a text

A `span` with an `id` alone marks a place in the `text` of a question, 1 to 50 of them. For `words`, it stands around the words that can be marked, and `right` lists the `id` of each right one, with `points_for` and `choose`. For `gaps`, it is empty, and `gaps` holds an entry for each, by its `id`, as `filled` says:

| `filled` | An entry of `gaps` holds | Beside them |
|---|---|---|
| `from_list` | 2 to 20 `choices`, each as an option, and the `right` one | |
| `from_bank` | `right`, the `id` of the right word | `bank`, 2 to 40 words, each as an option, with `uses`, how often it is used, without a limit when omitted |
| `typed` | `answer` and `accepted`, as of the kind `typed`, and `width` in characters | `dashes`, as `true` to show a dash for each character of the `width`, then required and 20 at most, that is not typed yet |

```sh
staff "$PROVATIA_PLATFORM_URL/v1/questions" --json '{
  "kind": "gaps",
  "language": "en",
  "text": "<p>Venus <span id=\"g1\"/> no moon.</p>",
  "filled": "from_list",
  "gaps": [{
    "id": "g1",
    "choices": [{ "id": "A", "text": "has" }, { "id": "B", "text": "have" }],
    "right": "A"
  }]
}' | jq --compact-output '.question.gaps[0].right'
```

```json
"A"
```

The points are given for all gaps together, or with `points_for` as `each` for each of them.

### Places on a picture

`picture` holds the `file`, the `description` that stands for it, and its `width` and `height` in pixels. Each of 1 to 50 `places` has an `id`, a `name` of at most 200 characters, which is all that a candidate with a screen reader has of it, and a `shape` within the picture, in its pixels from the left and the top:

| `shape` | States |
|---|---|
| `rectangle` | `left`, `top`, `width`, and `height` |
| `circle` | `x` and `y` of its centre, and `radius` |
| `outline` | 3 to 100 `corners`, each as `[x, y]` |

For `places`, `right` lists the `id` of each right place, with `points_for` and `choose`. For `labels`, each place names as `right` the word that belongs on it, of a `bank` as of gaps, whose words may each be a picture.

### Questions in parts

Each part has an `id`, its own `kind`, `text`, `points`, `look`, and answers, and is no `essay`, no `spoken` question, and not in parts itself. The `text` of the question stands before them and may be omitted, with a `title` in its place. The points of the question are the sum of those of its parts. Where the question states `points`, they are given only when every part is right, and no part states points, `wrong_costs`, or a `points_for` other than `all`.

### Look

| Member | States |
|---|---|
| `labels` | What stands before each option: `none`, `numbers`, `small_letters`, or `capital_letters` |
| `columns` | In how many columns the options stand, 1 to 5 |
| `words_side` | On which side of a text or a picture the words of its bank stand: `top`, `bottom`, `left`, or `right` |
| `width` | The width of a typed answer, in characters |
| `lines` | The height of an essay, in lines |
| `kept` | Settings of QTI's shared vocabulary that no other member names, as they were read of an imported item, 20 at most |

Each is the player's own when omitted. A question in parts states the look of each part.

### Texts

A text is markup of the HTML that QTI takes: `<p>`, `<strong>`, `<em>`, `<sup>`, `<sub>`, lists, tables, MathML, `<img>`, and `<audio>`. The text of an option, a statement, or a column is one line, without lists, tables, and sounds. What else QTI takes, such as a `blockquote`, and the classes of its shared vocabulary, such as `qti-bordered`, are kept as sent. Markup that it does not take, such as a `script` or an `onerror`, is refused, naming the text; nothing is taken out unseen.

| In a text | States |
|---|---|
| `<img>` | Its `src`, a [file](#files), and in `alt` what it shows, or `alt=""` where it only decorates; the refusal of one without `alt` gives its number |
| `<audio>` | Its `src`. It stands between the blocks, only in the text of a question or a passage, and one entry of `sounds` names it as `file`. Where words are marked, or gaps are filled from a bank, it stands before the first of them, as a `<video>` does |

The entries of `sounds` stand in any order. Each states a `transcript`, a text for candidates whose access needs ask for it, or `tests_listening` as `true`, where no candidate is shown what is heard: tell whoever assigns access needs. For a question it may state `plays`, how often a candidate plays the sound, 1 to 10 times, `starts_by_itself`, and `repeats_by_itself`.

### Passages

`POST /v1/passages`, with `content:write`, creates a text that several questions are about, from its `title`, its `language`, its `text`, the `sounds` of it, and the `root` of its files. It is stored as a shared stimulus, and `GET /v1/passages/{stimulus}` and `POST /v1/passages/{stimulus}/versions` read and change it by the rules of a question:

```sh
passage=$(staff "$PROVATIA_PLATFORM_URL/v1/passages" --json '{
  "title": "The rivers of Mars",
  "language": "en",
  "text": "<p>Water ran there three billion years ago.</p>"
}' | jq --raw-output .id)
staff "$PROVATIA_PLATFORM_URL/v1/questions" --json "{
  \"passage\": \"$passage\",
  \"kind\": \"typed\",
  \"language\": \"en\",
  \"text\": \"<p>How many billion years ago did water run on Mars?</p>\",
  \"answer\": \"number\",
  \"accepted\": [\"3\"]
}" | jq '.question.accepted'
```

```json
["3"]
```

A question states its passage when it is created, and is stored in the root of the passage. A candidate is shown the passage beside each question about it. A test shows the version that was the passage's latest when the test was assembled, so a correction reaches the tests assembled after it.

### Videos and help with words

A `video` stands in a text as an `audio` does, by itself and with nothing in it. `videos` holds an entry for each, in any order, by its `src` as `file`, with `captions`, the `file` and the `language` of a WebVTT file of the same root, or with `says_nothing` as `true`. A video with neither is refused.

`help` holds what stands for words of any text of the question or the passage, in 50 entries at most. A `span` around the words names it in `data-catalog-idref`. An entry has the `id` that the span names, and one or more of these:

| Member | Holds | Candidates read it where their access needs or the [examination](examinations.md) state |
|---|---|---|
| `explanation` | A text | `glossary-on-screen` |
| `translations` | 1 to 20 texts, each with its `language` | `keyword-translation` |
| `signed` | The `file` of a video of the same root and the `language` of its signs | `sign-language` |

### Files

`POST /v1/question-files`, with `content:write`, stores a file that questions show or play, sent as it is. What it is, the platform reads from its bytes:

| File | Format | At most |
|---|---|---|
| Picture | JPEG or PNG | 10 MiB, 10,000 pixels on a side |
| Sound | MP3, M4A, or WAV | 50 MiB |
| Video | MP4 | 95 MiB |
| Captions | WebVTT | 1 MiB |

```sh
file=$(staff "$PROVATIA_PLATFORM_URL/v1/question-files" --data-binary @content/planets/images/mars.png)
jq . <<<"$file"
```

```json
{ "root": "rot_01mb2w1s7mf9hsc3gw4y0q5e8k", "path": "file-....png" }
```

A further file of the same question goes to the same place, named as `?root=<root>`, and the question names the `root`, with each `path` as a `src` of its text. Of a picture a copy is stored, of 2,000 pixels at most on its longer side, turned upright, and without the file's metadata, such as where a photograph was taken; the metadata of a sound stays. Any other file is refused with 422 and `invalid_request`, naming `/file`, and leaves nothing.

A JPEG as cameras write it is reduced while it is read, and taken up to the bounds above. A PNG or a progressive JPEG is held whole, in 96 MiB at most: that is, of a PNG of 8 bits a sample, 33 million pixels, or 25 million with transparency, and 16 to 33 million of a progressive JPEG. The refusal of a larger one states its size and how many are taken.

A repeat with its [`Idempotency-Key`](conventions.md#idempotency) is answered with the place of the first.

`GET /v1/question-files/{root}/{path}`, with `content:read`, reads a file in its media type, and answers 404 for the path of a document, such as that of a question:

```sh
staff --output /dev/null --write-out '%{content_type}\n' \
  "$PROVATIA_PLATFORM_URL/v1/question-files/$(jq --raw-output '"\(.root)/\(.path)"' <<<"$file")"
```

```text
image/png
```

## Question sets

A question set is items that several tests hold together and that are corrected once. `POST /v1/question-sets`, with `content:write`, creates one, stored in the kernel as a section, a QTI 3.0.1 document of its own:

| Member | Holds |
|---|---|
| `title` | 1 to 200 characters |
| `items` | 1 to 200 items in order, each an `item` and a `version`; without one, the latest at that moment |
| `select` | How many of them, chosen at random for each attempt, are presented; all when omitted |
| `shuffle` | Whether they are shuffled for each attempt; not when omitted |
| `instructions` | A [text](#texts) without files that candidates read with each item, in the direction of its first letter |

```sh
planets=$(staff "$PROVATIA_PLATFORM_URL/v1/content?kind=item&limit=2" | jq '{title: "Planets", select: 1, items: [.data[] | {item: .id}]}')
planets=$(staff "$PROVATIA_PLATFORM_URL/v1/question-sets" --json "$planets")
planets_id=$(jq --raw-output '.id' <<<"$planets")
jq '{version, title: .question_set.title, items: (.question_set.items | length)}' <<<"$planets"
```

```json
{ "version": 1, "title": "Planets", "items": 2 }
```

A set is answered and listed with `points`, the most to reach in it, where each of its items declares its maximum and the most is the same for every candidate.

`GET /v1/question-sets/{section}`, with `content:read`, reads its latest version, or the one that `version` names, and `POST /v1/question-sets/{section}/versions` stores the whole of a changed one as the next version. A test holds the version it held. Each version is recorded as `content.write`, with the event `content.versioned`:

```sh
changed=$(staff "$PROVATIA_PLATFORM_URL/v1/question-sets/$planets_id" | jq '.question_set | .shuffle = true')
staff "$PROVATIA_PLATFORM_URL/v1/question-sets/$planets_id/versions" --json "$changed" | jq --exit-status '.version == 2' >/dev/null
```

A section that was imported is no question set, and refused with 409 and `not_a_question_set`. An item or a version the item bank lacks is refused with 422, named by its place, as `/items/1`.

## Assembling a test

`POST /v1/tests`, with `content:write`, creates a test from items of the item bank, whichever packages they were imported in, as `specs/platform/test-assembly` requires. The request holds:

| Member | Holds |
|---|---|
| `title` | 1 to 200 characters |
| `qti_identifier` | The test's, when stated; the platform generates one otherwise |
| `navigation_mode` | How a candidate moves through the items of each test part: `linear` or `nonlinear`. From one test part to the next they go forward alone |
| `explanations_shown` | When a candidate reads the [explanation](#explanations-and-solutions) of each item: `after_test`, also when omitted, or `after_each_item` |
| `time_limit_seconds`, `least_time_seconds` | 1 to 86,400; no limit of its own when omitted. No candidate ends the test before the least time, which is at most its limit |
| `instructions` | As those of a [question set](#question-sets) |
| `parts` | Its test parts, 1 or more in order, with at most 100 sections and 1,000 items in all |
| A test part's `title`, `sections` | Its sections, 1 or more in order |
| A test part's or a section's `rules` | What a candidate [may do](#rules-for-answering) at its items |
| A test part's or a section's `qti_identifier` | Its own, which names the outcome of its score: never `SCORE`, `PASS`, nor that of another test part or section. The platform generates one unique within the test and its earlier versions otherwise, `P1` or `S1` and onwards |
| A section's `time_limit_seconds`, `instructions` | As those of the test. The next test part opens when the time of a section alone in its own ends |
| `scores_shown` | The scores that candidates [read](results.md#outcomes-candidates-read), an object: `total_label`, 1 to 100 characters, the label of the test's; and, by choice, `each`, `section` for that of each section by its title, or `topic` for that of each [topic](#topics), with a `without_topic_label`, 1 to 100 characters, for the items without one, required where the test holds one. When omitted, candidates read the test's score alone, or, with a pass mark, whether they passed alone |
| `score_scale` | What the test's score is: `points`, also when omitted, or [`out_of_100`](#a-score-out-of-100) |
| The test's or a section's `pass_score` | The least score with which a candidate passes, of at most 2 decimals and at most the score's maximum, where it has one |
| The test's `pass_label` | The label, 1 to 100 characters, by which candidates read whether they passed, only with a `pass_score`; when omitted, "Passed" in the language of their pages |
| A section's `title`, `items` | Its items in order, each an `item` and a `version`; without one, the latest at that moment, which the test keeps presenting |
| A section's `shuffle`, `select` | Whether its items are shuffled, and how many of them, chosen at random for each attempt, are presented |
| `question_set`, with `version`, `qti_identifier`, `pass_score` | In the place of a section, a [question set](#question-sets), once in a test, in the version named or its latest at that moment; the rest of a section is its own |

```sh
moons=$(staff "$PROVATIA_PLATFORM_URL/v1/content?kind=item&title=moons" | jq --raw-output '.data[0].id')
assembled=$(staff "$PROVATIA_PLATFORM_URL/v1/tests" --json "$(jq --null-input --arg moons "$moons" --arg essay "$essay" '{
  title: "Planets, assembled",
  navigation_mode: "nonlinear",
  time_limit_seconds: 5400,
  scores_shown: { total_label: "Total", each: "section" },
  parts: [{
    title: "Planets",
    sections: [
    { title: "Moons", qti_identifier: "MOONS", items: [{ item: $moons }] },
    { title: "Essay", time_limit_seconds: 2550, items: [{ item: $essay, version: 1 }] }
    ]
  }]
}')")
jq '{id, title, version}' <<<"$assembled"
```

```json
{ "id": "tst_01m9wp3d2hf8tr6k4v7e0q5n9b", "title": "Planets, assembled", "version": 1 }
```

The answer is the [test](#the-tests) at `Location`, `/v1/tests/{test}`, and what it was assembled from is [its assembly](#revising-an-assembled-test).

The test's outcome `SCORE` is the sum of the `SCORE`s of the items presented, unless it is [out of 100](#a-score-out-of-100), and the outcome named by the QTI identifier of each test part and section, the sum of those of the items presented in it, as `P1`, `MOONS`, and `S1` above. The maximum of each, which the test's [description](#reading-a-content-version) gives, is the most points to reach in it, by the maxima its items declare. It has none where an item declares none, and where a section presents some of its items that are worth different points, so that one candidate can reach more than another. The scores of `scores_shown` are declared for the view `candidate`, `SCORE` with its `total_label` as its `interpretation` and that of a section with its title, as `MOONS` above, and every other for no view. With a `pass_score`, the test declares the boolean outcome `PASS` directly after `SCORE`, for the view `candidate`, with the `pass_label`, if any, as its `interpretation`: true where every score with a `pass_score` reaches it. With `each` as `topic`, it declares after all others an outcome of each topic, `T1`, `T2`, and so on in the order in which its topics first occur, for the view `candidate` with the topic as its `interpretation`, and one of the items without a topic; they stay points where the test's score is converted. They are the topics that the items have at that moment: a later change of one reaches the next version of the test. Candidates read 20 outcomes of a test at most, so an assembly that would give them more is refused with 422, naming `/scores_shown`.

A `qti_identifier` that another test of the item bank has is refused with 409 and `qti_identifier_in_use`. An item or a version the item bank lacks is refused with 422 and `invalid_request`, named by its place, as `/parts/0/sections/1/items/0`. A request repeated with its `Idempotency-Key` assembles nothing and is answered with the test the first assembled. The test is stored in a root of its own that holds its items ([Items of other roots](../kernel-api/content.md#items-and-sections-of-other-roots)), and recorded as `content.assemble`, whose resource is written `<content>/versions/<n>`, with the event `content.versioned`.

What an assembly cannot say comes from a [template](#test-templates) or an imported package: a table that turns points into another score; the time of one question; the least time of a test part or a section; a test part that candidates move through, or read the explanations of, otherwise than the others; a level as a text, such as `A2.1`; an item counted twice, unless its own points say so; and test parts that the candidate chooses.

### A score out of 100

With the `score_scale` `out_of_100`, the test's `SCORE` is the candidate's points times 100, divided by the maximum of all the items they were given, seen or not, rounded to 2 decimals, a half upwards, and no less than 0: 26 of 35 points give 74.29. Where a section selects among its items, the maximum is of those selected for the candidate. The test declares the maximum 100, and its `pass_score` is one of that score; the scores of test parts, sections, and topics stay points.

```sh
staff "$PROVATIA_PLATFORM_URL/v1/tests" --json "$(jq --null-input --arg essay "$essay" '{
  title: "Essay, out of 100",
  navigation_mode: "nonlinear",
  score_scale: "out_of_100",
  scores_shown: { total_label: "Total" },
  pass_score: 75,
  pass_label: "Passed",
  parts: [{
    title: "Essay",
    sections: [{ title: "Essay", items: [{ item: $essay }] }]
  }]
}')" | jq '{title, version}'
```

```json
{ "title": "Essay, out of 100", "version": 1 }
```

Every item then declares the maximum of its score, as those written in the platform do. One that declares none is refused with 422, named by its place, as `/parts/0/sections/0/items/2`, or by that of the question set that holds it, as `/parts/0/sections/1/question_set`. The scale itself is refused, as `/score_scale`, where a candidate could be given items that hold no point together.

### Rules for answering

`rules` of a test part and of a section hold any of these members. A section has the rule of its test part where it states none:

| Rule | States | When neither states it |
|---|---|---|
| `tries` | How often an item may be submitted, 1 to 100, or 0 for no limit | Once |
| `may_skip` | Whether an item may be left unanswered | It may |
| `may_be_incomplete` | Whether an answer is accepted that breaks what the item asks, such as how many to choose | It is |
| `may_comment` | Whether a comment may be written | It may not |
| `may_read_again` | Whether an item can be read again once it is submitted | It can |
| `may_read_explanations`, `may_read_solutions` | Whether [explanations and solutions](#explanations-and-solutions) may be shown | They may |

`tries` other than 1, and `may_skip` and `may_be_incomplete` as `false`, need the test's `explanations_shown` as `after_each_item`: the answers of a test part of another are submitted together, where QTI holds no candidate to them.

### Explanations and solutions

An item's explanation is its feedback, and its solution the correct responses it declares. The [examination](examinations.md) states whether and when its candidates read either in the review, and an assembled test lets it, unless a [rule](#rules-for-answering) states otherwise. The test states whether its explanations are seen before that:

| `explanations_shown` | The candidate reads an item's explanation | Its QTI |
|---|---|---|
| `after_test` | In the review alone. The responses are scored when the test part ends | `submission-mode="simultaneous"` |
| `after_each_item` | As they submit the item, during the test, whatever the examination states, and in the review | `submission-mode="individual"` |

An adaptive item, which answers a response with its next step, takes one response alone in a part with `after_test`, and needs `after_each_item`.

### Revising an assembled test

`GET /v1/tests/{test}/assembly`, with `content:read`, returns the test's QTI identifier and its latest version assembled, with its `assembly`, in which each test part and section has its QTI identifier, generated or not:

```sh
assembled_id=$(jq --raw-output '.id' <<<"$assembled")
staff "$PROVATIA_PLATFORM_URL/v1/tests/$assembled_id/assembly" \
  | jq '{qti_identifier, version, sections: [.assembly.parts[].sections[] | {title, qti_identifier}]}'
```

```json
{
  "qti_identifier": "assembled-rot_01m9wp3czxf2vs8m6j4t1b7c0d",
  "version": 1,
  "sections": [
    { "title": "Moons", "qti_identifier": "MOONS" },
    { "title": "Essay", "qti_identifier": "S1" }
  ]
}
```

`POST /v1/tests/{test}/versions`, with `content:write`, takes a revised assembly, whole, and creates the test's next version, which keeps the QTI identifier; the earlier versions stay as they were, and an item named without a version is taken in its latest again. It answers with the test as of that version, also when a colleague has created a later one since, and names it in `Location`, `/v1/content/{test}/versions/{version}`. A test that was imported or made from a [template](#test-templates) has no assembly, and both requests are refused with 409 and `test_not_assembled`:

```sh
revision=$(staff "$PROVATIA_PLATFORM_URL/v1/tests/$assembled_id/assembly" | jq '.assembly | .parts[0].sections[0].shuffle = true')
staff "$PROVATIA_PLATFORM_URL/v1/tests/$assembled_id/versions" --json "$revision" | jq --exit-status '.version == 2' >/dev/null
```

### Exchanging questions

A test that was imported or made from a [template](#test-templates) has no assembly, and gains another question by an exchange, which leaves its parts, times, and scoring as they are. `GET /v1/tests/{test}/questions`, with `content:read`, says what stands where in its latest version: its test parts, their sections, and for each question the `place`, the identifier of its item reference, the `item` and `version` it holds, its `title`, its `question_kinds`, the `points` it gives, where its `SCORE` declares a maximum, and the [`answer_points`](#what-an-answer-gives) of its answers. A page of instructions is no question, and is left out. A question that is not `exchangeable` belongs to a [question set](#question-sets), which stands whole in its version:

```sh
mars=$(staff "$PROVATIA_PLATFORM_URL/v1/content?kind=test&title=mars" | jq --raw-output '.data[0].id')
placed=$(staff "$PROVATIA_PLATFORM_URL/v1/tests/$mars/questions")
jq '.parts[0].sections[0]' <<<"$placed"
```

```json
{
  "identifier": "S1",
  "title": "Moons",
  "questions": [
    {
      "place": "MOONS",
      "item": "itm_01m9tjr8vb3kq0s5ghm1x4z7dn",
      "version": 1,
      "title": "Moons of Mars",
      "question_kinds": ["choice"],
      "answer_points": [{ "least": 0.0, "most": 1.0 }],
      "exchangeable": true
    },
    {
      "place": "LARGER",
      "item": "itm_01m9tjr8vj6t2wd9rcf5y0e8ka",
      "version": 1,
      "title": "Larger moon",
      "question_kinds": ["choice"],
      "answer_points": [{ "least": 0.0, "most": 1.0 }],
      "exchangeable": true
    }
  ]
}
```

`POST /v1/tests/{test}/question-exchanges`, with `content:write`, creates the next version of the test. It takes the `version` that was read and 1 to 1,000 `questions`, each a `place`, the `item` that takes it, and optionally a `version` of the item, its latest otherwise. It answers as a revision does. Examinations keep the version they were published with:

```sh
exchange=$(jq --argjson question "$question" \
  '{version, questions: [{place: "MOONS", item: $question.id, version: 1}]}' <<<"$placed")
staff "$PROVATIA_PLATFORM_URL/v1/tests/$mars/question-exchanges" --json "$exchange" | jq '{version, unchecked_places}'
```

```json
{ "version": 2, "unchecked_places": ["MOONS"] }
```

- A question gives the points of the one before it, for the whole and for [one answer](#what-an-answer-gives): another is refused with 422, and `errors` names its `item`. Where the question before declares no maximum, or one of the two has no `answer_points`, the place is exchanged without that comparison, and `unchecked_places` names it.
- When the test has a later version than the one named, as when a colleague exchanged a question meanwhile, the request is refused with 409 and `test_changed`: read the questions again.
- A test that uses a file of its package, such as a picture in its instructions, the settings of a CAT engine, or a section document, is refused with 409 and `questions_not_exchangeable`, since its next version would lack the file. So is one that names more than 1,000 questions itself, or whose document is longer than 2 MiB.
- An assembled test is [revised](#revising-an-assembled-test) instead: both requests are refused with 409 and `test_assembled`.

### The tests

`GET /v1/tests`, with `examinations:write` or `content:read`, lists the tests by identifier, and the title and the number of their latest version, the one created last first, a page at a time and limited to a `title` as `GET /v1/content` is, so that who creates an examination chooses a test without reading content, as "Tests named without their content" in `specs/platform/access` requires, and `GET /v1/tests/{test}` reads one of them alike. A test is a content object too, which `GET /v1/content/{content}` reads as it reads an item. Each holds too the outline of that version, from which its outcomes are chosen: as `outcomes`, the outcome variables it declares at test level, each with its `identifier`, its `label`, the `interpretation` the test gives it, `cardinality`, `base_type`, and declared `maximum`; as `parts`, its test parts in order, each with its `identifier`, `title`, and `sections`, those held by another included, each with its `identifier` and `title`; as `timed_units`, the test, its parts, and its sections that have a time limit, each with its `identifier`, `title`, and `maximum_seconds`, to which an [entry](examinations.md#context-of-the-attempts) can add time; as `maximum_seconds`, the longest an attempt at it runs without such time, that of a candidate who takes every part where they choose among them, absent where nothing limits it; as `device_check`, the [device check](examinations.md#creating-an-examination) that fits it, `sound_and_microphone` where a question of it records a spoken answer, `sound` where it plays a sound and records none, and `none` otherwise; as `shows_solutions`, whether it lets a review show the solution of any of its questions, without which [candidates read none](results.md#reviewing-an-attempt); and as `candidate_needs`, what it needs of each candidate beside their answers, as an [examination](examinations.md#context-of-the-attempts) says it. The [context variables](examinations.md#context-of-the-attempts) that it or an item of it declares are read in the version's [description](#reading-a-content-version). A test made from a [template](#test-templates) names it in `template`. No item and no document is given. The platform takes a version's outline from the kernel the first time a list shows it, and keeps it, since a version never changes, so that a list asks the kernel for its page of tests alone:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/tests?title=assembled" | jq '.data | map({id, title, version})'
staff "$PROVATIA_PLATFORM_URL/v1/tests?title=assembled" \
  | jq --exit-status '.data[0].outcomes | any(.identifier == "SCORE")' >/dev/null
```

```json
[{ "id": "tst_01m9wp3d2hf8tr6k4v7e0q5n9b", "title": "Planets, assembled", "version": 2 }]
```

```sh
staff "$PROVATIA_PLATFORM_URL/v1/tests/$assembled_id" | jq --exit-status '.version == 2' >/dev/null
staff "$PROVATIA_PLATFORM_URL/v1/tests/$assembled_id?version=1" \
  | jq --exit-status '.version == 2 and .candidate_needs == {parts: [], scores: []}' >/dev/null
```

## Test templates

A template is the test of a testing programme without its questions: its test parts, times, rules, and scores, which an author fills with questions of their own (`specs/platform/test-templates`). The templates come with the release, the same for every organisation, and are written from the [format sheets](../../programmes/README.md#test-templates) of the testing programmes. A test made from one is a document of its own, which a later release that changes the template does not change; a new examination of it takes its cohort scores as the release that runs states them. `GET /v1/test-templates`, with `content:read`, lists them all at once, each with its `id`, its `group`, such as `civil_service` or `english`, its `name` and `description` in English and in Indonesian, and `search_words` by which it is found besides:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/test-templates" | jq '.templates[0] | {id, group, name}'
```

```json
{
  "id": "civil-service-basic-competence",
  "group": "civil_service",
  "name": { "en": "Civil servants: basic competence", "id": "Kompetensi dasar CPNS" }
}
```

`GET /v1/test-templates/{template}` reads one, with these members besides:

| Member | Holds |
|---|---|
| `time_limit_seconds` | The time of the whole test, where its test parts share one |
| `parts` | Its test parts in order, each with its `title`, its `time_limit_seconds`, where it has one, and its `sections` |
| A section's `qti_identifier`, `title`, `time_limit_seconds` | The identifier by which the section is named, unique within the test; its title; and its time, where it has its own |
| A section's `question_count`, `question_kinds` | How many questions the testing programme has in it, and of which [kinds](#kinds-of-question) |
| A section's `answer_points` | What [one answer](#what-an-answer-gives) to its questions gives: the `least`, less than 0 where a wrong answer takes points away and more than 0 where every option gives some, and the `most` |
| A section of 0 questions | A page of instructions, which candidates read before the test part that follows. It comes with the template, and nobody fills it |
| A section's `points` | The points that its questions must give together, in whatever number |
| A section's `places` | Only where each question has a weight or a time of its own: its places in order, each filled by one question, with the `points` that the question must give, the `weight` they are multiplied by, and its `time_limit_seconds` |
| `estimated_scores` | The scores, by the label candidates read, that only estimate the testing programme's, whose owner does not publish how it computes them |
| `cohort_scores` | The [cohort scores](results.md#cohort-scores) that an examination of its test states |

```sh
staff "$PROVATIA_PLATFORM_URL/v1/test-templates/civil-service-basic-competence" \
  | jq '.parts[0] | {time_limit_seconds, sections: [.sections[] | {qti_identifier, question_count, points, answer_points}]}'
```

```json
{
  "time_limit_seconds": 6000,
  "sections": [
    { "qti_identifier": "TWK", "question_count": 30, "points": 150, "answer_points": { "least": 0, "most": 5 } },
    { "qti_identifier": "TIU", "question_count": 35, "points": 175, "answer_points": { "least": 0, "most": 5 } },
    { "qti_identifier": "TKP", "question_count": 45, "points": 225, "answer_points": { "least": 1, "most": 5 } }
  ]
}
```

A template that the release does not have is answered with 404 and `not_found`.

### Making a test from a template

`POST /v1/test-templates/{template}/tests`, with `content:write`, creates a test that has the template's test parts, times, rules, and scoring. It takes a `title` and `sections`, each section of the template that asks for questions by its `qti_identifier`, with its `questions` in order. Each of them is an `item` or a `question_set`, in the `version` given or its latest at that moment, which the test keeps presenting:

```sh
stated=$(jq '{ title: "Anthropology, tryout 1", sections: [{ qti_identifier: "ANT", questions: [range(25) as $_ | { item: .id, version: 1 }] }] }' \
  <<<"$question")
staff "$PROVATIA_PLATFORM_URL/v1/test-templates/upper-secondary-anthropology/tests" --json "$stated" \
  | jq '{title, version, template}'
```

```json
{ "title": "Anthropology, tryout 1", "version": 1, "template": "upper-secondary-anthropology" }
```

| A section | Is filled by |
|---|---|
| Without `places` | Questions in any number that give its `points` together, by the maximum each declares for its `SCORE`; a question set stands in it whole, with its order and its instructions |
| With `places` | One question for each place, which gives the points of that place; the items of a question set take the places one by one, without its instructions |

What does not fill a template so is refused with 422 and `invalid_request`, which names the section and both numbers, as the 150 points that TWK asks for and the 145 it is given, and no test is created. So are a question whose [answers](#what-an-answer-gives) give other than its section asks for, such as one of a single right option in TKP, a section left empty, a question that declares no maximum, and a question set that presents only some of its items, whose points differ from one candidate to another. A test holds a question set once, and at most 1,000 items.

The first test that has a page of instructions stores it in the item bank as an item, "Petunjuk", which every later one presents too.

### What an answer gives

One answer is an option chosen or a gap filled, or a whole response where nothing less gives anything. `answer_points` says what it gives, the `least` for the worst one and the `most` for the best: `{ "least": 0, "most": 5 }` for one right option of 5 points, `{ "least": -1, "most": 4 }` where a wrong one takes a point away, and `{ "least": 1, "most": 5 }` where five options give 1 to 5. A listed question or question set, and a question in its place in a test, have a list of them, each once where parts or items score otherwise. A question whose rules score in a way that its document does not show so has none.

A question scores as a section of a template, or as the question whose place it takes, when both have the same `least` and, unless that is 0, the same `most`. One without `answer_points` is taken: try it in a [preview](#previewing-content) first.

## Previewing content

`POST /v1/previews`, with `content:read`, takes a test version, named as `{ "test": ..., "test_version": ... }`, or an item version presented in a test of that one item, named as `{ "item": ..., "version": ... }`, or in such a test a question that is not saved, given as `{ "question": ... }` with what `POST /v1/questions` takes, or a change of one, given as `{ "item": ..., "change": ... }` with what `POST /v1/questions/{item}/versions` takes, for both of which the request needs `content:write` too, as a candidate would, in a preview attempt of the kernel that belongs to no examination. The request may give the attempt's context as the kernel takes it, `environment_identifier` and `context_values`, and for a test with adaptive sections the `cat_engine_credentials` of its engines, as a [delivery](../kernel-api/adaptive-tests.md) takes them, which are passed to the kernel and kept nowhere else. It answers with 201, the preview's `id`, and what the player takes the attempt with: the `kernel_url`, the `attempt`, and its `candidate_session_token`, with `expires_at`, the time the preview is removed unless ended before:

```sh
test=$(staff "$PROVATIA_PLATFORM_URL/v1/content?kind=test&title=mars" | jq --raw-output '.data[0].id')
preview=$(staff "$PROVATIA_PLATFORM_URL/v1/previews" --json "{\"test\": \"$test\", \"test_version\": 1}")
jq '{attempt, expires_at}' <<<"$preview"
```

```json
{ "attempt": "att_01mabnstp5e0hspf0v52h57rpt", "expires_at": "2026-12-22T05:49:38.73055Z" }
```

Any version of an item is previewed, in a test of its own that refers to that version as an [assembled test](#assembling-a-test) does, and a version the item bank lacks is refused with 422 and `invalid_request`, naming `/version`. A refusal of the kernel for the delivery or the attempt is answered with its code: `invalid_request` naming the member, as for a context value no variable declares or a CAT engine without credentials, `nothing_presented`, as for a test whose every part is one that a candidate chooses, without a value that names one, `content_not_deliverable`, `cat_engine_refused`, `item_pool_mismatch`, or `cat_engine_failed`.

`POST /v1/previews/{preview}/end` ends a preview and answers with 204. Its attempt is terminated if open and its delivery deleted at once, and the test of one item, with the item of a question that is not saved, once the kernel has removed the delivery's data; until then no list holds either. A preview left open is removed 23 hours after it began, within the 24 hours `specs/platform/item-bank` "Previews are removed" allows:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/previews/$(jq --raw-output '.id' <<<"$preview")/end"
```

## Exporting content

`POST /v1/exports`, with `content:read`, answers with the QTI content package the kernel exports, as `application/zip`, of a test version, with the sections, items, and stimuli it pins, named as `{ "test": ..., "test_version": ... }`, or of a set of up to 1,000 item versions, with the stimuli they refer to, named as `{ "items": [{ "item": ..., "version": ... }] }`. Imported into the item bank of another organisation, the package creates the content it holds. A package holds at most 128 MiB, which two of the longest videos, or three of the longest sounds, already exceed: a request for more is refused with 422 and `invalid_request`. Its manifest states for each item what other programs search by: its interactions, who scores it, its topic, and [the rest that its document says](../kernel-api/content.md#exports). Each version the request names is recorded in the audit trail as `content.export`, whose resource is written `<content>/versions/<n>`:

```sh
test=$(staff "$PROVATIA_PLATFORM_URL/v1/content?kind=test&title=mars" | jq --raw-output '.data[0].id')
staff "$PROVATIA_PLATFORM_URL/v1/exports" --json "{\"test\": \"$test\", \"test_version\": 1}" \
  --output /tmp/provatia-mars-export.zip
unzip -Z1 /tmp/provatia-mars-export.zip | sort
```

```text
imsmanifest.xml
items/drawing.xml
items/essay.xml
items/larger.xml
items/moons.xml
test.xml
```

A version the item bank lacks is refused with 422 and `invalid_request`, naming the member that names it.

## Deleting content

`DELETE /v1/content/{content}`, with `content:write`, deletes a content object and every version of it, permanently, and answers with 204. Content in use stays, and its deletion is refused with 409 and `content_in_use`. `referenced_by` states what uses it: of a test, how many `examinations` offer it, in any state, or else the `deliveries` that another client of the tenant created of it; of other content, the `test_versions` that pin it, each with the title of its test. The examinations of a test are listed by `GET /v1/examinations?test=`. A preview keeps nothing: a deletion that only previews hold up ends them and is refused with nothing under `referenced_by`, and the same request succeeds a few seconds later, once the kernel has removed what they held:

```sh
item=$(staff "$PROVATIA_PLATFORM_URL/v1/content?kind=item&title=moons" | jq --raw-output '.data[0].id')
refused=$(curl "${curl_options[@]}" --request DELETE "$PROVATIA_PLATFORM_URL/v1/content/$item" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL")
jq --exit-status '.code == "content_in_use" and (.referenced_by.test_versions | length) > 0' <<<"$refused" >/dev/null
jq '.referenced_by' <<<"$refused"
```

```json
{
  "examinations": 0,
  "test_versions": [
    { "test": "tst_01mabnsjd4e6sbdg07vs31w2ss", "title": "Mars examination", "version": 1 },
    { "test": "tst_01mabnst39ebpv2pf9k5k0s5mv", "title": "Planets, assembled", "version": 1 },
    { "test": "tst_01mabnst39ebpv2pf9k5k0s5mv", "title": "Planets, assembled", "version": 2 }
  ],
  "deliveries": []
}
```

The Mars test pins the item, so the item stays while the test does. A deletion takes the object it names and nothing else: the questions of a deleted test stay in the item bank, and can then be deleted themselves ([Deletion](../kernel-api/content.md#deletion)). A deletion is recorded as `content.delete`, with the event `content.deleted`; one the kernel does not answer is answered with 503 and `kernel_unavailable`, which leaves the content unless the kernel deleted it without the answer reaching the assessment platform; the queue then records the deletion within about 3 minutes. While a test's deletion is under way, an examination is neither created with the test nor given it, and the request is refused with 422 and `invalid_request`, naming `/test`.

