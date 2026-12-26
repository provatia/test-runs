# Results

The results of an examination and of a candidate record, their release, and what a candidate reads, which `specs/platform/results`, `results-release`, `rescoring`, and `ranks` require. The examination of [Admission](admission.md), whose essay [Marking](marking.md) marked, is still published, and Budi Santoso's attempt in progress; the resit of [Examinations](examinations.md) is closed, its results never released.

## Results of an examination

`GET /v1/examinations/{examination}/results`, with `results:read`, lists a page of the entries that have made an attempt, each with the candidate's name and reference, when its results were released, whether it is [`withdrawn`](examinations.md#withdrawal), and each attempt it was admitted to: its identifier, its number in the order the candidate started them, when it started and completed (at the end of its time or of the examination where that ended it, however late the kernel came to it), its status, `in_progress`, `awaiting_marking`, where it was final too once a [changed mark](marking.md#changing-a-mark) differs from another, `awaiting_cohort_scores` while it awaits its examination's [cohort scores](#cohort-scores) alone, `awaiting_outcome` while a score [from elsewhere](#scores-from-elsewhere) or one [a CAT engine left out](#an-outcome-a-cat-engine-left-out) is, `final`, or `cancelled` by its [candidate](#cancelling-a-result), the test's outcomes with the maxima the test version declares, as the kernel holds them at the request, one that rests on a score still awaited without a `value`, as `sections_cut_short`, the QTI identifiers of the sections [a CAT engine's failure cut short](#a-section-a-cat-engines-failure-cut-short), whether a request [`terminated`](invigilation.md#terminating-an-attempt) it, and, as `not_rescored`, whether a rescoring [left a score](#a-score-a-rescoring-left) in its result; in an examination that [ranks](#rank), each ranked entry has its `rank`: its `rank`, the number `ranked`, and the `attempt` it is ranked by. An attempt is `in_progress` until the assessment platform has followed the kernel's event of its completion:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/results" \
  | jq '[.data[] | {reference, released_at, attempts: [.attempts[] | {number, status}]}]'
```

```json
[
  { "reference": "2027-0041", "released_at": null, "attempts": [{ "number": 1, "status": "final" }] },
  { "reference": "2027-0042", "released_at": null, "attempts": [{ "number": 1, "status": "in_progress" }] }
]
```

`starts_with` limits the list to the entries whose candidate's name or reference starts with the text, compared without regard to case:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/results?starts_with=2027-0042" | jq '[.data[] | .reference]'
```

```json
["2027-0042"]
```

## Results of a candidate record

`GET /v1/candidate-records/{record}/results`, with `results:read`, lists a page of the candidate record's entries in the examinations in which it made an attempt, each as above with the examination's identifier and title:

```sh
ani=$(staff "$PROVATIA_PLATFORM_URL/v1/candidate-records?starts_with=2027-0041" | jq --raw-output '.data[0].id')
staff "$PROVATIA_PLATFORM_URL/v1/candidate-records/$ani/results" \
  | jq '[.data[] | {examination_title, attempts: [.attempts[] | {number, status, outcomes}]}]'
```

```json
[
  {
    "examination_title": "Mars",
    "attempts": [
      {
        "number": 1,
        "status": "final",
        "outcomes": [{ "identifier": "SCORE", "value": { "base": { "float": 4.0 } }, "maximum": 12.0 }]
      }
    ]
  },
  {
    "examination_title": "Mars, second sitting",
    "attempts": [
      {
        "number": 1,
        "status": "final",
        "outcomes": [{ "identifier": "SCORE", "value": { "base": { "float": 3.0 } }, "maximum": 12.0 }]
      }
    ]
  },
  {
    "examination_title": "Mars, examination hall",
    "attempts": [
      {
        "number": 1,
        "status": "final",
        "outcomes": [{ "identifier": "SCORE", "value": { "base": { "float": 0.0 } }, "maximum": 12.0 }]
      }
    ]
  }
]
```

## The result of an attempt

`GET /v1/attempts/{attempt}/result`, with `results:read`, returns the result of a completed attempt as the kernel holds it at the request; an attempt in progress has none, and is answered as not found:

```sh
attempt=$(staff "$PROVATIA_PLATFORM_URL/v1/candidate-records/$ani/results" | jq --raw-output '.data[0].attempts[0].attempt')
result=$(staff "$PROVATIA_PLATFORM_URL/v1/attempts/$attempt/result")
jq '{reference, status, revisions, essay: (.items[] | select(.key == "ESSAY") | del(.marks))}' <<<"$result"
```

```json
{
  "reference": "2027-0041",
  "status": "final",
  "revisions": [
    { "number": 1, "kind": "completion", "revised_at": "2027-01-11T09:41:07.551902Z", "given": [], "changed": [], "annulled": [] },
    {
      "number": 2,
      "kind": "mark",
      "revised_at": "2027-01-11T11:02:33.180446Z",
      "given": [],
      "changed": [{ "identifier": "SCORE", "after": { "base": { "float": 4.0 } } }],
      "annulled": []
    }
  ],
  "essay": {
    "key": "ESSAY",
    "number": 3,
    "item": "itm_01m9tk00c2fsx8h3w7r5k1d9qe",
    "version": 1,
    "opened": true,
    "maximum": 5.0,
    "annulled": false,
    "outcomes": { "SCORE": { "base": { "float": 4.0 } } },
    "response": "rsp_01m9tn4cr6w2hk8zv5d0x3qjfa",
    "duration": 412.8,
    "title": "Red planet, essay",
    "correct_responses": { "RESPONSE": { "base": null } },
    "responses": { "RESPONSE": { "base": { "string": "Iron oxide in its dust" } } }
  }
}
```

| Member | Holds |
|---|---|
| `released_at`, `released_by` | Once the entry's results are [released](#release), when they were and by whom: the identifier of a staff member or of a platform credential |
| `withdrawn`, `withdrawals` | Whether the entry is [withdrawn](examinations.md#withdrawal), and each withdrawal and reinstatement of it, in the order of time: its `type`, `entry.withdrawn` or `entry.reinstated`, its `actor`, `occurred_at`, and the `reason`, where one was given |
| `engine_outcomes` | Each outcome of the test that its CAT engine sets and [staff may give](#an-outcome-a-cat-engine-left-out), with its `label`, the `number_type` it takes, `float` or `integer`, its `minimum` and `maximum`, where the test declares them, and `awaited`, whether the result still awaits it |
| `sections_cut_short` | The QTI identifiers of the sections [a CAT engine's failure cut short](#a-section-a-cat-engines-failure-cut-short), empty when none was |
| `revisions` | Each revision of the result, with its number and when it was made, and its [`kind` and what it changed](#what-a-revision-changed) |
| `test_title`, `test_version` | The title of the test and the number of its version |
| `outcomes` | Every outcome of the test, one that rests on a score still awaited, which the kernel counts as 0, without a `value` |
| `candidate_outcomes` | What the candidate reads once the results are released, as `GET /v1/entry/results` [gives it](#what-a-candidate-reads): without a `value` while one rests on a score still awaited |
| `rank` | The [rank](#rank) of the entry, where this attempt decides it |
| `report_number` | The number of its issued [score report](#score-reports), by which staff download it and anyone looks it up, in an examination that issues them |
| `items` | Each item the attempt was given, in the order of the numbers the candidate saw, with its `number`, and `last_number` where it holds several questions, whether the candidate `opened` it, the version that scored it or would have, the `maximum` that version declares for `SCORE`, whether the answer is `correct`, whether it is [`annulled`](#annulling-a-question), its outcomes, and the seconds the candidate spent on it. One never opened holds no outcome, one opened none that awaits its score or adds up one that does, and one annulled, without a correct response, or whose `SCORE` is awaited no `correct`. One annulled gave the candidate its `maximum`, opened or not |
| `response` | Of an item markers score, the [response to mark](marking.md#reading-the-marks-of-a-response) it is, by which its marks are read and its score [corrected](marking.md#correcting-a-score) |
| `marks` | Of such an item, for a request that also has `marks:read`, its marks and the corrections of its scores, in the form `GET /v1/responses/{response}/marks` [answers with](marking.md#reading-the-marks-of-a-response) |
| `not_rescored` | Of an item whose score its last [rescoring left as it was](#a-score-a-rescoring-left), the `version` it was not scored with and the `reason` |
| `title`, `chosen_labels`, `correct_labels`, `correct_responses`, `responses`, `comment` | For a request that reads the answers, the item's title, the labels of the choices chosen and of the right ones, as the candidate saw them, where its only interaction is a choice with labels, the correct responses, the candidate's responses, and the comment they saved, if any |

A request reads the answers with `content:read` or, once the examination is closed, with `results:release`, so that who releases results answers a candidate without reading the item bank; the audit trail then [names the version of the test](audit.md#reading-the-trail) they read the answers of. Any other request reads every other member, and one without `marks:read` no `marks`. A response that is a file holds its name, its media type, and its `id`, with which `GET /v1/attempts/{attempt}/files/{file}` downloads it for a request that reads the answers.

`GET /v1/attempts/{attempt}/result/items/{item_key}` gives such a request one item of the result as the candidate saw it, its choices in their order, or, where a person scores it, as the kernel's `scorer` view gives it, with its scoring rubric. Before the close it answers one that has `results:release` alone with 409 and `examination_not_closed`. It gives the item, its stimuli, its `title`, the kernel's base URL, against which its asset URLs resolve, the responses, and each outcome with the greatest value the version that scored it declares:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/attempts/$attempt/result/items/ESSAY" | jq '{title, outcomes}'
```

```json
{
  "title": "Red planet, essay",
  "outcomes": [
    { "identifier": "SCORE", "value": { "base": { "float": 4.0 } }, "maximum": 5.0 }
  ]
}
```

### What a revision changed

Each revision has a `kind`:

| `kind` | Made by |
|---|---|
| `completion` | The end of the attempt |
| `mark` | The marks of a response, or a [change](marking.md#changing-a-mark) of one |
| `correction` | [Corrected scores](marking.md#correcting-a-score) of a response |
| `outcome_given` | [A score from elsewhere](#scores-from-elsewhere), or [one a CAT engine left out](#an-outcome-a-cat-engine-left-out), that staff gave, with `given_by`, the staff member or the platform credential, and their `reason`, where they stated one |
| `cohort_scores` | A computation of the [cohort scores](#cohort-scores) |
| `rescored` | A [rescoring](#rescoring-an-examination) |

`annulled` lists each question [annulled](#annulling-a-question) whose points the candidate has since that revision: the `item`, `annulled_by`, the staff member or the platform credential, `annulled_at`, and the `reason`. It stays in that revision once the question is corrected.

`given` lists the test outcomes that came from outside the test with it, and `changed` each other outcome [candidates read](#outcomes-candidates-read) whose value it moved, each with its `identifier`, its `label`, and its value `before` and `after`. A value is left out where the outcome had none, or rested on a score still awaited:

```json
{
  "number": 3,
  "kind": "outcome_given",
  "revised_at": "2027-01-18T06:20:11.402113Z",
  "given_by": "stf_01m9tk00c2fsx8h3w7r5k1d9qe",
  "reason": "Typed wrong: the announcement says 450",
  "given": [{ "identifier": "SKD", "label": "SKD score", "before": { "base": { "float": 350.0 } }, "after": { "base": { "float": 450.0 } } }],
  "changed": [{ "identifier": "FINAL", "label": "Final score", "before": { "base": { "float": 28.4545 } }, "after": { "base": { "float": 35.7273 } } }],
  "annulled": []
}
```

## Scores from elsewhere

A test may weigh a score that it does not measure, such as that of an earlier stage: it declares a test outcome `external-scored="externalMachine"`, a single number, with its `interpretation` as the label and `normal-minimum` and `normal-maximum` as the range, which begins at 0 where it declares the maximum alone, and `candidate_needs` of the [examination](examinations.md#context-of-the-attempts) names it under `scores`. An outcome that a [cohort score](#cohort-scores) targets is not among them, nor is one of a test with an adaptive section, whose [CAT engine](#an-outcome-a-cat-engine-left-out) sets it.

The score belongs to the person in the examination, so the entry holds it, before the attempt, during it, and after it. `PUT /v1/examinations/{examination}/entries/{entry}/outcomes/{outcome}`, with `results:write`, gives it a `value`, a number within the range, or `null` for a candidate who has no such score, whose result goes without it. The entry lists it as `outcomes`, such as `{ "SKD": 350.0 }`. It is given on the entry as it was read, by its `ETag` ([Changes](conventions.md#changes)); a program whose register is right whatever the entry holds sends `If-Match: *`, and reads no entry first. The Mars test needs none:

```sh
refused 404 not_found "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/entries/$ani_entry/outcomes/SKD" \
  --request PUT --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --header "If-Match: *" --json '{"value": 350}'
```

The kernel is given each score as the attempt is completed, before the result is final. A result without one awaits it, has the status `awaiting_outcome`, and is left out of [a release](#release) with `result_not_final`. A score given or changed after the attempt computes the entry's results again at once, with their rank and [score report](#score-reports), or, while the kernel does not answer, within 5 minutes of its answering again. Once the entry's results are released, a change of a score it holds states its `reason`, in 1 to 2,000 characters. The same value again changes nothing. Each change is a [revision of the result](#what-a-revision-changed), and is recorded as `outcome.supply`.

## An outcome a CAT engine left out

A test with an adaptive section may declare a test outcome `external-scored="externalMachine"` for its CAT engine to set, such as the ability `THETA`. A result whose engine did not, as when it failed for [10 minutes](../kernel-api/deliveries.md), has the status `awaiting_outcome`, and [a release](#release) leaves its entry out with `result_not_final`, until `PUT /v1/attempts/{attempt}/result/outcomes/{outcome}`, with `results:write`, gives the outcome:

| Member | Holds |
|---|---|
| `value` | A number of the outcome's type within its declared range; or `null`, by which the candidate has no such score and the result goes without it |
| `reason` | Why, of at most 2,000 characters; required for a change once the entry's results are released |

The outcome is given on the result as it was read, by its `ETag` ([Changes](conventions.md#changes)), which changes with these outcomes and with no mark. The kernel processes the test's outcomes again, and the answer is the outcome as a result lists it. A value given again replaces the earlier one, or the engine's, and the same value again changes nothing. Each change is a [revision of the result](#what-a-revision-changed), and is recorded as `outcome.supply`, whose `resource` is the attempt and the outcome, such as `att_01m9tk00c2fsx8h3w7r5k1d9qe/outcomes/THETA`, without a value or a reason. An outcome that the test does not declare so, that a [cohort score](#cohort-scores) targets, or that [the entry holds](#scores-from-elsewhere), is refused with 404 and `not_found`.

## A section a CAT engine's failure cut short

When a CAT engine fails for [10 minutes](../kernel-api/deliveries.md), the adaptive section it drives ends with the items the candidate has been given, and the attempt goes on. Its result may be final and look like any other, with fewer items behind its score, so the results of an examination, those of a candidate record, and the result of the attempt name each such section in `sections_cut_short`. Staff then decide what the candidate is owed, such as [another attempt](admission.md#readmission-and-further-attempts).

## Exporting the results

`GET /v1/examinations/{examination}/results/export`, with `results:read`, returns the results of the whole examination as comma-separated values (RFC 4180), in UTF-8: a first line that names the columns, `room` where the candidate sits, `groups` the names of the [groups](candidates.md#groups) they are in now with `;` between two, `attempt` the number of the entry's attempt and `attempt_id` its identifier, `withdrawn`, `true` or `false`, whether the entry is [withdrawn](examinations.md#withdrawal), `sections_cut_short` before the rank and the outcomes in an examination whose test has an adaptive section, which holds the identifiers of the sections [a CAT engine's failure cut short](#a-section-a-cat-engines-failure-cut-short) with a space between two, `terminated`, `true` or `false`, and `rank` before the outcomes in an examination that [ranks](#rank), and `within_cut` after it where the rank states a [cut](#cut-by-rank), `true` or `false` in the row of the attempt an entry is ranked by, both empty where its result has changed since the ranks were computed, the last ones for the outcomes the test declares, and a row for each attempt, in order of reference. It is sent as it is written, the rows of 100 entries at a time, so a failure of the kernel after the first of them ends the answer before its last chunk, which a client such as `curl` reports as a transfer that is not complete. It is recorded in the audit trail as `examination.export_results`:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/results/export"
```

```text
reference,name,room,groups,attempt,attempt_id,status,started_at,completed_at,released_at,withdrawn,SCORE
2027-0041,Ani Wulandari,,,1,att_01kepk4j4rfp0vh5wm3d2x8n6c,final,2027-01-11T08:03:52.104418Z,2027-01-11T09:41:07.551902Z,,false,3.0
2027-0042,Budi Santoso,,,1,att_01kepk6t9qe4za71jv5s0rgb2y,in_progress,2027-01-11T08:05:10.660274Z,,,false,
```

A single number, truth value, identifier, or string is written as it is. An outcome without a value leaves its cell empty, and so does one that rests on a score still awaited, which the kernel [counts as 0](../kernel-api/results.md) until it is given. Any other value is written in the JSON binding of QTI values, as is a string that starts as a spreadsheet program's formula, which an outcome taken from a candidate's response may.

`labels=true` names the column of an outcome by its `interpretation`, what the test says it means, such as "Final score", with the identifier after it in parentheses where two have the same. An outcome without one keeps its identifier. A label, here and in every answer that gives one, has at most 200 characters: a longer `interpretation` is cut there and ends in `…`, and is whole in the [QTI documents](#results-as-qti-documents) alone.

## Readings at once

An instance answers at most two readings of one organisation's results at once, and 4 of all organisations': the two lists above, both exports, and the document of an examination's [score reports](#score-reports), each to its last byte. Another waits for its turn, and is refused after 10 seconds with 503 and `temporarily_unavailable`; it may be repeated after the seconds that the header `Retry-After` names. More at once are answered no faster, so a client reads the results of many examinations one after another. No other request waits for these turns.

## Results as QTI documents

A system that does not know Provatia, such as a gradebook or a store of learners' records, reads a result as an `assessmentResult` of [QTI Results Reporting 3.0](https://www.imsglobal.org/spec/qti/v3p0/rr). `GET /v1/attempts/{attempt}/result/document`, with `results:read`, returns that of a completed attempt as `application/xml`:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/attempts/$attempt/result/document"
```

```xml
<?xml version="1.0" encoding="UTF-8"?>
<assessmentResult xmlns="http://www.imsglobal.org/xsd/imsqti_result_v3p0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://www.imsglobal.org/xsd/imsqti_result_v3p0 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_resultv3p0_v1p0.xsd">
  <context sourcedId="cnd_01mafvjjnee2gr3e1m3r90s0fx">
    <sessionIdentifier sourceID="..." identifier="att_01mafvjjxne4ntp319d5mz74s0"/>
  </context>
  <testResult identifier="examination-mars" datestamp="2026-12-22T21:47:31.073012Z">
    <outcomeVariable identifier="SCORE" cardinality="single" baseType="float" normalMaximum="12">
      <value>4</value>
    </outcomeVariable>
  </testResult>
  <itemResult identifier="MOONS" sequenceIndex="1" datestamp="2026-12-22T21:47:31.073012Z" sessionStatus="final">
    <responseVariable identifier="numAttempts" cardinality="single" baseType="integer">
      <candidateResponse>
        <value>1</value>
      </candidateResponse>
    </responseVariable>
    <responseVariable identifier="duration" cardinality="single" baseType="duration">
      <candidateResponse>
        <value>...</value>
      </candidateResponse>
    </responseVariable>
    <responseVariable identifier="RESPONSE" cardinality="single">
      <candidateResponse/>
    </responseVariable>
    <outcomeVariable identifier="SCORE" cardinality="single" baseType="float">
      <value>0</value>
    </outcomeVariable>
  </itemResult>
  <itemResult identifier="ESSAY" sequenceIndex="2" datestamp="2026-12-22T21:47:31.073012Z" sessionStatus="final">
    <responseVariable identifier="numAttempts" cardinality="single" baseType="integer">
      <candidateResponse>
        <value>1</value>
      </candidateResponse>
    </responseVariable>
    <responseVariable identifier="duration" cardinality="single" baseType="duration">
      <candidateResponse>
        <value>...</value>
      </candidateResponse>
    </responseVariable>
    <responseVariable identifier="RESPONSE" cardinality="single" baseType="string">
      <candidateResponse>
        <value>Iron oxide in its dust</value>
      </candidateResponse>
    </responseVariable>
    <outcomeVariable identifier="SCORE" cardinality="single" baseType="float" normalMaximum="5">
      <value>4</value>
    </outcomeVariable>
  </itemResult>
</assessmentResult>
```

| Element | Holds |
|---|---|
| `context` | The identifier of the candidate record as `sourcedId`, and that of the attempt as `sessionIdentifier`, whose `sourceID` is the platform's public URL |
| `testResult` | The outcomes of the test, each with the maximum, the views, and the interpretation the test declares |
| `itemResult`, one for each item presented, for a request that also has `content:read` | The responses, the outcomes, the values of template variables, `numAttempts`, and `duration` in seconds. It is named by the item's reference in the test, and `sequenceIndex` tells apart the results of one that is presented more than once |

- Its `datestamp` is the time of the revision it holds, so the later of two documents of an attempt has the later one.
- An item that waits for a score has the `sessionStatus` `pendingExternalScoring`, and every other `final`. An outcome of an item or of the test that rests on such a score holds no `value`.
- A system that validates the document may read the line breaks of an answer as spaces, by the type the schema gives a value. Where paragraphs matter, read the answer from the [result](#the-result-of-an-attempt).
- A file a candidate uploaded or recorded is named by its path in this API, `/v1/attempts/{attempt}/files/{file}`, and is not in the document.
- It holds no name, reference, access need, comment, or right answer. The receiver learns who a candidate is from the `attempt_id` of the [table](#exporting-the-results), when it is given both.
- A [cancelled](#cancelling-a-result) result is refused with 409 and `result_cancelled`, since the format has no word for one.

`GET /v1/examinations/{examination}/results/documents` returns a ZIP archive of the document of each completed attempt of an examination, named `<attempt>.xml`, without those of cancelled results and of [withdrawn](examinations.md#withdrawal) entries. It is sent an attempt at a time and recorded in the audit trail as the table is; when the kernel fails on the way, it ends without the archive's directory, and `unzip` reports it as damaged:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/results/documents" --output /tmp/provatia-results.zip
unzip -Z1 /tmp/provatia-results.zip
```

```text
att_01mafvjmw6ewbv80660fayb885.xml
```

## Outcomes candidates read

A candidate [reads](#what-a-candidate-reads) the test outcomes of single cardinality whose `view` names `candidate`, in the order of their declaration, each labelled by its `interpretation`, or by its identifier where it declares none; of a test that declares none for candidates, they read `SCORE` alone, as [interpretation INT-102](../../conformance/interpretations.md#int-102-the-outcomes-a-candidate-reads-of-a-tests-result) reads QTI. That `SCORE`, and a boolean `PASS` without an `interpretation`, are labelled by the page that shows them, in its language. A result gives those that hold a value, 20 at most, so that a candidate who chose 5 of a test's 23 subjects reads 5 scores, and among them, without a `value`, those that rest on a score still awaited, which the kernel counts as 0 until it is given. The package states them, so every examination of a test version shows the same; an [assembled test](item-bank.md#assembling-a-test) declares so those of its `scores_shown`, and the test of SKD CPNS declares its first section:

```xml
<qti-outcome-declaration identifier="TWK" cardinality="single" base-type="float" normal-maximum="150"
  view="candidate" interpretation="Tes Wawasan Kebangsaan"/>
```

## Rank

An examination states as `rank` the `outcomes` it ranks its entries by, 1 to 5 test outcomes of single cardinality and base type `integer` or `float` its test version declares, in order, and as `shown_to_candidates` whether its candidates read their rank, which is false where they read `nothing`; `null` in a change removes it, and it changes until the first release. An entry that is not withdrawn is ranked by the result of its last completed attempt that is not [cancelled](#cancelling-a-result), or by its first where its candidate reads the [solutions at completion](#solutions-at-completion), once that result is `final` and no choice to cancel it is open: by the first outcome, highest first, then by each next one in turn, an outcome without a value below every other. Values are compared to 8 decimals. Entries equal in every outcome share a rank, and the next has the rank that counts them all, as 1, 2, 2, 4; a withdrawal or a reinstatement ranks them again. An entry whose attempt to rank by was [terminated](invigilation.md#terminating-an-attempt), which is the measure for misconduct, has no rank and is not counted: no other attempt ranks in its place, a cancel of the terminated attempt's result changes nothing, and the results give the attempt `terminated` true. An attempt that a close or a [move](examinations.md#moving-an-entry) completed is not terminated. An outcome the test does not declare so is refused with 422 and `invalid_request`, naming it as `/rank/outcomes/0`.

### Cut by rank

A rank may state a `cut`, as the programmes that pass a multiple of their places to the next stage do: `places`, 1 to 1,000,000; `multiple`, 1 to 100 with at most 2 decimals; `label`, 1 to 200 characters, none a control character, that name the programme's rule; and `eligible`, a test outcome of single cardinality and base type `boolean` that a result holds true to be within the cut, where the programme sets a threshold. A ranked entry is within the cut when it is eligible and fewer eligible entries rank above it than the places times the multiple, rounded down, so every entry tied at the cut is within it; an entry without a rank is neither within it nor outside it. A multiple of more decimals is refused with 422 and `invalid_request` naming `/rank/cut/multiple`, and an `eligible` the test does not declare so as `/rank/cut/eligible`:

```json
{ "rank": { "outcomes": ["SCORE", "TKP", "TIU", "TWK"], "shown_to_candidates": true, "cut": { "places": 120, "multiple": 3, "label": "3 × kebutuhan, Peraturan Menteri PANRB Nomor 13 Tahun 2026, Pasal 13", "eligible": "LULUS_PG" } } }
```

The results give each ranked entry's `rank` its `cut`, whether it is `within` and how many are, `entries_within`; a candidate who reads their rank reads it too once the examination is closed, with the cut's label as `cut_label`, and the candidate pages say that the cut applies the programme's rule and is no decision of its owner, since a simulation passes nobody to a stage.

The assessment platform keeps each entry's rank, so a reading of a rank asks the kernel for no other entry's result ([Growth](../platform.md#growth)), and computes the ranks of an examination again as what they depend on changes:

| When | The ranks hold it |
|---|---|
| A result changes, once its event is [followed](../platform.md#following-the-kernel); a candidate keeps or cancels a result; an entry is withdrawn, reinstated, or moved; a candidate is erased; the kernel refuses a termination | Within 30 seconds. An entry that has no rank any more is returned without one at once, as is one whose result has changed since its rank and its place as to the cut were computed |
| The examination closes, or its `rank` or `candidates_may_cancel` changes | At once |
| The results are [released](#release) by a request or by the close, or [exported](#exporting-the-results), or a [rescoring](#rescoring-an-examination) has ended | At once, with every change before it |

From the request for a rescoring until its end, no entry is returned with a rank, since some scores are those of the corrected version and others are not.

## Release

`POST /v1/examinations/{examination}/release`, with `results:release`, releases the results of every entry of a closed examination whose attempts are all completed with a final result, and names each other entry that has made an attempt, with `result_not_final`; an entry that made none, or whose every completed attempt has its result [cancelled](#cancelling-a-result), is not named, and a cancelled result counts as final. A body with `entries`, 1 to 1,000 of them, releases those alone, such as every entry but one whose examination is under investigation: when one has no final result, or none that is not cancelled, each such entry is named in the `errors` of a refusal with 409 and `result_not_final`, and none is released. A release is never withdrawn. An entry's results are final once the platform has learnt that each of its attempts is completed and every response to mark of them is settled, and, in an examination that states cohort scores, once a computation has written them. A release that finds no result to release, or only those released before, changes nothing and has no audit record.

`GET /v1/examinations/{examination}/release`, with `results:read`, counts what a release of every entry would do, so that it can be confirmed before: the entries whose results it would release, named in `releasable_entries` so that a release of those named takes none that became final since, those it would leave out since a result of theirs is not final, and those released already. `results` counts the documents that the [archive](#results-as-qti-documents) of the examination holds, and `not_rescored` those of these results that a [rescoring left a score in](#a-score-a-rescoring-left):

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/release"
```

```json
{
  "releasable": 1,
  "releasable_entries": ["ent_01m9x6ggw8ery8v38can10tgrf"],
  "not_final": 1,
  "released": 0,
  "results": 1,
  "not_rescored": 0,
  "least_right": []
}
```

Once the examination is closed, and until its last result is released, `least_right` states up to three of its questions, those answered right least often first, so that a key that names the wrong option is found before candidates read a score by it:

| Member | Holds |
|---|---|
| `number` | The question's number in the test; absent where candidates may have seen it under another |
| `opened`, `right` | How many candidates opened it, at least 30, and how many of them have the greatest score that the version which scored it declares |
| `question` | With `content:read` as well, its `item`, its `title`, and, where it has one right option, the `key` and the wrong option chosen most, `most_chosen_wrong`: each with how many have `chosen` it, and with its `label`, such as `B`, or its `text` where the options had no labels or were shuffled |

Each candidate counts once, by their last completed attempt. A question worth 0 points, of which a person gives the score or a part of it, whose options each have points of their own, or whose item stands for several questions is left out; without `content:read`, so is one without a number. The questions are counted within a minute of the close of an examination of 1,000 candidates, and again after each [rescoring](#rescoring-an-examination); until then the list is empty, and the examination holds `"counting_right_answers": true`.

The first release of an examination revokes every candidate session token of its attempts in the kernel, and gives its delivery the review policy that `candidates_read` names: `responses` for `score_and_responses`, `responses_and_solutions` for `score_responses_and_solutions`, and `none` otherwise. What candidates read does not change afterwards.

An examination that is not closed is refused with 409 and `examination_not_closed`:

```sh
refused 409 examination_not_closed "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/release" \
  --request POST --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL"
```

The close terminates Budi Santoso's attempt, which presented no essay, so its result is final; once the platform learns of the termination from the kernel's event log, his entry is `completed`, and the release releases both entries:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/close" >/dev/null
completed() {
  staff "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/entries" \
    | jq --exit-status 'all(.data[]; .state == "completed")' >/dev/null
}
for _ in $(seq 30); do completed && break; sleep 1; done
completed
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/release"
```

```json
{ "released": ["ent_01m9tk00jtesttdy0884jb59f7", "ent_01m9tk0119ev1vgg4haj0tqpwn"], "not_released": [] }
```

## Release at completion

An examination created with `results_released` `at_completion`, in place of `by_staff`, has its results released by the assessment platform as each attempt is completed, within 10 seconds of the kernel's completion, whatever the status of the result: one that awaits a mark is read as `awaiting_marking` until it is marked, and one that awaits [a score from elsewhere](#scores-from-elsewhere) as `awaiting_outcome` until it is given. Setting it needs `results:release` besides `examinations:write`, as a release does, except in a [practice examination](#practice-examinations), and is refused with 422 and `invalid_request`, naming `/results_released`, in an examination that states a `standardised` [cohort score](#cohort-scores), which is computed over the cohort after the close; it changes only in a draft. An `irt_2pl` score needs no other attempt, so the assessment platform computes it for each attempt before its entry is released, or, where the result awaits a mark, within 10 seconds of the last mark, and the candidate never reads the result without it. The audit trail holds no record, and the event `results.released` names the assessment platform as its actor and the entry.

The first such release gives the delivery the review policy `responses` where candidates read their responses, and solutions only from the close, so that no candidate still answering learns them from one who has finished. A candidate whose last attempt was released reads the result with the access code before the close too, as [Admission](admission.md#entry-by-access-code) says. Where its candidates may [cancel](#cancelling-a-result) a result, an entry is released when its candidate keeps the result, or, without a choice, at the close.

### Practice examinations

An examination that [admits automatically](admission.md#automatic-admission) is one to practise with, and is given `results_released` `at_completion` without `results:release`. Where its candidates read the solutions, that takes `content:read`, so that nobody reads by an examination the answers of a test they may not open:

| `admitted_by` | `candidates_read` | `results_released` `at_completion` needs |
|---|---|---|
| `automatic` | `nothing`, `score`, or `score_and_responses` | `examinations:write` |
| `automatic` | `score_responses_and_solutions`, at either `solutions_shown` | `content:read` or `results:release` besides |
| `invigilator` | Any | `results:release` besides |

While results are released `at_completion`, a change that takes an examination to a lower row needs what that row says, and so does another test or version where candidates read the solutions. A refusal names `results:release`. `candidates_may_cancel`, `score_board`, and `score_reports` need `results:release` in every examination.

## Cancelling a result

An examination created with `candidates_may_cancel` true lets the candidate of each completed attempt keep or cancel its result once they have read it, as TOEFL iBT does at the end of the test. Setting it needs `results:release` besides `examinations:write`, since it shows outcomes before any release, and is refused with 422 and `invalid_request`, naming `/candidates_may_cancel`, where candidates read `nothing`; it changes only in a draft.

From the assessment platform's following of the completion until the candidate chooses or the examination closes, the entry reads with `result_choice` `open`, and `GET /v1/entry/choice` gives the result of its last completed attempt as [What a candidate reads](#what-a-candidate-reads) gives one, before any release. `POST /v1/entry/attempts/{attempt}/choice` with `{"choice": "kept"}` or `{"choice": "cancelled"}` makes the choice, which does not change: the same choice repeated has the effect of one, the other is refused with 409 and `result_chosen`, and a first choice after the close with 409 and `choice_closed`. The close keeps every result not chosen. An access code entered while the choice is open is accepted, leaves the entry as it is, and returns an entry token that makes it.

| A result | Released | Ranked | In cohort scores | The candidate reads |
|---|---|---|---|---|
| Kept, or not chosen by the close | As any other | Once the choice is made, or the examination closed | Yes | The result, once released |
| Cancelled | Never | No | No | `result_choice` `cancelled`, and no outcome |

A cancelled result keeps its outcomes for staff with the status `cancelled`, and its cancel records the event `result.cancelled`, whose actor is the candidate and which names the entry and the attempt, and no outcome.

### Solutions at completion

An examination whose `solutions_shown` is `at_completion` shows each candidate the solutions and the explanation of each question as their result is released: the assessment platform gives the attempt the review policy `responses_and_solutions` of its own in the kernel ([Attempts](../kernel-api/attempts.md#the-review-policy-of-one-attempt)) before it records the release, while its delivery keeps `responses` until the close. A candidate who finishes on the first day of a window open for a month reads them that day, and one still answering reads none. It needs results released `at_completion`: a request that breaks this is refused with 422 and `invalid_request`, naming the member it sets, `solutions_shown` at creation. Where candidates may make several attempts, the first decides their [rank](#rank) and their row of the [score board](#score-board), since who has read the solutions may answer the same questions right. Nothing keeps a candidate from telling another what they read, so it is for practice, and not for an examination that counts. Setting it needs what the release at completion needs ([Practice examinations](#practice-examinations)).

## Rescoring an examination

What was wrong is corrected by a new version, and `POST /v1/examinations/{examination}/rescoring`, with `results:write`, has the kernel score every completed attempt again:

| Wrong | A new version of | The request |
|---|---|---|
| An answer key, or how a question gives its points | The item, [changed as a question](item-bank.md#questions) or imported with its package | `{ "item": "<item>", "version": 2 }`, which puts that version in the place of the one the test presents |
| A conversion table, a pass mark, a weight, the label of a score, or how many points a question is worth | The test, changed as an [assembly](item-bank.md#revising-an-assembled-test) or imported with its package, once the question is | `{ "test_version": 2 }`, which takes the scoring of that version, and the later versions of its items that it holds |

A question without a right answer needs no version: it is [annulled](#annulling-a-question). Of the items of a package imported again, the version an import answers with is the one to name:

```sh
rm -rf /tmp/provatia-corrected && cp -R content/examination /tmp/provatia-corrected
sed -i.original 's|<qti-value>ChoiceB</qti-value>|<qti-value>ChoiceC</qti-value>|' \
  /tmp/provatia-corrected/items/moons.xml && rm /tmp/provatia-corrected/items/moons.xml.original
(cd /tmp/provatia-corrected && rm -f /tmp/provatia-corrected.zip && zip -q -r /tmp/provatia-corrected.zip .)
moons=$(staff "$PROVATIA_PLATFORM_URL/v1/packages" --header "Content-Type: application/zip" \
  --data-binary @/tmp/provatia-corrected.zip \
  | jq '.content[] | select(.qti_identifier == "examination-moons") | {item: .id, version}')
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/rescoring" --json "$moons" \
  | jq '{replacements, rescoring}'
```

```json
{
  "replacements": [{ "item": "itm_01m9tjr8x0e2m7c5v3b9k4q6tz", "title": "Moons of Mars", "qti_identifier": "examination-moons", "version": 3 }],
  "rescoring": { "attempts_rescored": 0, "attempts_skipped": 0, "attempts_remaining": 2 }
}
```

The answer, with 202, is the examination as `GET /v1/examinations/{examination}` returns it: with the item versions its rescorings put in the place of its test's, `replacements`, and with its progress in completed attempts as `rescoring`, until every reading gives what it changed: once the last attempt is evaluated, each count is 0 while the ranks are computed. The event `examination.rescored` says when it has ended, and the examination then names as `scored_test_version` the version of its test whose scoring one put in place. Meanwhile, and for an attempt that it skipped, each result stands with the labels and the maxima of the version that gave its scores. Each result that another version then scores gains a revision with the reason `rescored`, and a released one is read as changed. Marks stand, but for those that lie outside the range of the version, such as 5 where it allows 4: their responses [await a mark again](marking.md#reading-the-marks-of-a-response), and until then the result is `awaiting_marking`, with no rank, no report, and each total that counts them without a value, for staff and for a candidate who read it before. A version that declares another response, or another outcome scored externally, than the one it replaces is refused with 422 and `invalid_request`, naming `/version`, and an item the test does not present naming `/item`. A version of an item that gives other points at most is refused so too where the test declares a highest score, as every test assembled here does. A version of the test that changes more than its scoring is refused so, naming `/test_version` once for each thing it changes.

For a request with `results:read`, the examination then names the rescoring as `last_rescoring`, with how many scores and ranks it changed, and `GET /v1/examinations/{examination}/rescoring/changes` lists each result whose score, or by which the rank of its entry, is another than when the rescoring was asked for, but for those cancelled meanwhile, from the rank that rose most to the one that fell most:

```json
{
  "entry": "ent_01m9tjs4b8f0v2n6d1x7k3q9wy",
  "name": "Fitri Handayani",
  "reference": "P008",
  "attempt": "att_01m9tjv2c5h8r1t4w7z0b3e6gk",
  "scores": [
    { "identifier": "SCORE", "before": { "base": { "float": 310.0 } }, "after": { "base": { "float": 315.0 } } }
  ],
  "rank": { "before": 41, "after": 22 }
}
```

A score or a rank that a result had only before, or has only since, stands alone, and such rows come first. `scores` holds `SCORE` and each outcome candidates read, whether it changed or not; `rank` is absent where it stayed. The list stands until another rescoring has ended. Where the examination has [cohort scores](#cohort-scores), `last_rescoring` and the list follow once a computation has written these again; until then each result awaits them. Rescorings of which one was asked for before another had ended, or before the cohort scores were computed after it, are compared as one, and `rescored_with` of `last_rescoring` names each: a version of a question or of the test, or, without a `version`, a [question annulled](#annulling-a-question) with the `reason`. A score that a person corrected while they ran is among the changes. Nothing is listed of a rescoring that another client of the kernel asked for.

`GET /v1/examinations/{examination}/corrected-content`, with `results:write`, lists what was corrected since a published or closed examination, the latest first, as the kernel [lists it for its delivery](../kernel-api/deliveries.md#what-was-corrected-since-a-delivery), with the staff member who stored it as `corrected_by`, absent where a credential or the operator did, or the staff member is removed. `marks_out_of_range` counts the responses whose score, by their marks or a correction, lies outside the range that the version gives it, which shows a maximum mistyped before a rescoring has them marked again. What the rescoring above took is no longer among it.

### Annulling a question

A question without a right answer is annulled: everyone who was given it has the points it gives at most, whatever they answered, and also who never opened it, but not who was led past it. Who still writes has them once their attempt is completed. The question itself stays as it is, and a later rescoring with it takes the place of the annulment.

`GET /v1/examinations/{examination}/annulments/{item}`, with `results:write`, says before how many candidates were given the question by now, how many of them still write, and the points each gets, or why it cannot be annulled:

| `refusal` | The question | In its place |
|---|---|---|
| `annulled` | Is annulled already | |
| `marked` | Is scored by a person | A [correction](marking.md#correcting-a-score) of each score |
| `no_highest_score` | Does not say how many points it gives at most, as an imported one may | A rescoring with a version whose `SCORE` declares a `normal-maximum`, before it is annulled |

The questions of this package do not say it, so a version of the test with one that does comes first. `rescored` waits for the end of a rescoring:

```sh
rm -rf /tmp/provatia-corrected && cp -R content/examination /tmp/provatia-corrected
sed -i.original 's|identifier="SCORE"|& normal-maximum="1"|' \
  /tmp/provatia-corrected/items/larger.xml && rm /tmp/provatia-corrected/items/larger.xml.original
(cd /tmp/provatia-corrected && rm -f /tmp/provatia-corrected.zip && zip -q -r /tmp/provatia-corrected.zip .)
version=$(staff "$PROVATIA_PLATFORM_URL/v1/packages" --header "Content-Type: application/zip" \
  --data-binary @/tmp/provatia-corrected.zip | jq '.content[] | select(.kind == "test") | {test_version: .version}')
rescored() {
  for _ in $(seq 30); do
    staff "$PROVATIA_PLATFORM_URL/v1/examinations/$examination" | jq --exit-status '.rescoring == null' >/dev/null && return
    sleep 1
  done
  return 1
}
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/rescoring" --json "$version" >/dev/null && rescored
larger=$(staff "$PROVATIA_PLATFORM_URL/v1/content?kind=item&title=larger" | jq --raw-output '.data[0].id')
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/annulments/$larger"
```

```json
{ "candidates": 1, "still_writing": 0, "maximum": 1.0 }
```

The rescoring then names the question and why it is annulled, in 1 to 500 characters. The candidate had 4 points, and never reached this question:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/rescoring" \
  --json "{\"item\": \"$larger\", \"annulled\": true, \"reason\": \"Both moons are called larger\"}" >/dev/null && rescored
staff "$PROVATIA_PLATFORM_URL/v1/examinations/$examination/results" \
  | jq '.data[0].attempts[0].outcomes[0] | {value}'
```

```json
{ "value": { "base": { "float": 5.0 } } }
```

Each result says who annulled the question, when, and why, in the [revision](#what-a-revision-changed) that gave its points. To take the points of a question from everyone, rescore with a version whose response processing sets 0 for any answer.

### A score a rescoring left

An item keeps its score where the version cannot score what its candidate did ([Kernel](../kernel-api/deliveries.md#rescoring-a-delivery)). The item of the attempt's result says so until a later rescoring scores it:

```json
{ "key": "I1", "version": 1, "not_rescored": { "version": 2, "reason": "tried_more_than_once" } }
```

| `reason` | Why | What scores every candidate |
|---|---|---|
| `tried_more_than_once` | The item is adaptive, and the candidate tried it more than once: the score builds on every try, and the kernel keeps the responses of the last alone | A version of the item that is not adaptive, by their last response |
| `shown_otherwise` | Template processing gives the item its numbers or text, and the version would have shown the candidate others | A version that shows what the item showed, and corrects how it is scored |

An attempt whose stored state the kernel cannot use keeps its result whole. A [metric](../operating.md#what-to-watch) tells the operator, and a further rescoring scores it once that is mended.

| To learn | Ask for |
|---|---|
| How many results hold such a score, or were kept whole | `not_rescored` of `GET /v1/examinations/{examination}/release` |
| Which entries have them | `GET /v1/examinations/{examination}/results?not_rescored=true` |

## Cohort scores

An examination may state as `cohort_scores` scores computed over its completed attempts once it is closed, or, for an ability where results are [released at completion](#release-at-completion), for each attempt as it is completed and again when its scores change, each written to a test outcome of its own that its test declares `external-scored="externalMachine"`, of single cardinality and base type `float`, as the kernel takes [external scores of test outcomes](../kernel-api/results.md#external-scores), so that the test's outcome processing reads them and a result, its release, and its export treat them as any outcome:

| Member | Holds |
|---|---|
| `method` | `standardised`: the `source`, a test outcome, over the cohort, on the scale of `mean` and `standard_deviation`, each of at most 2 decimals; or `irt_2pl`: the ability a two-parameter logistic model estimates, on that scale, from the attempt's own answers and the items' parameters, the default values of the item outcomes `discrimination` and `difficulty` in the item versions the test version pins, which the publication fixes. A question that the attempt was given and that has no answer counts as not correct, whether or not its candidate opened it; one that a rule of the test passed over counts for nothing |
| `target` | The test outcome it is written to |
| `items_of` | A test part or section: only the attempts that were given a question of it are covered, opened or not, and each other is written NULL, every one where none was; an ability uses its items alone |

```json
{ "cohort_scores": [ { "method": "standardised", "source": "PU_RAW", "mean": 500.0, "standard_deviation": 100.0, "target": "PU_STD" } ] }
```

The staff interface shows them, and takes a file that holds the list alone, from its `[` to its `]`.

An examination of a [test made from a template](item-bank.md#making-a-test-from-a-template) that is created without `cohort_scores` has those of the template, for which it needs no other scope; `[]` states none. A change to another `test` that states no cohort scores gives it those of that test's template, or none, in the place of all it has, those that staff stated too.

Stating cohort scores needs `content:read` besides `examinations:write`, since they name what the test holds; they may change until the first release. A test outcome declared `human` or `externalMachine` that no score targets is refused at the publication, and by a change of `cohort_scores`, with `invalid_request` naming it, since nothing else would score it, but for one declared `externalMachine` by a test with an adaptive section, whose CAT engine can set it.

Results await their cohort scores, with the status `awaiting_cohort_scores`, and are not released, until a computation writes them. One is due when the examination closes, and again when the platform learns of the end of an attempt that the close ended, when a response to mark settles or awaits a mark again, when the kernel ends a rescoring of it, when a score is corrected, when one [from elsewhere](#scores-from-elsewhere) or [left out by a CAT engine](#an-outcome-a-cat-engine-left-out) is given, and when its cohort scores change after the close; the [queue](../platform.md#queued-work) makes it once the end of every attempt is known and none that the scores cover awaits a mark.

A cohort score compares with those of the same computation alone. So from the moment one is due, those written before count no more, though the kernel holds them: until it has written every score, each completed result is `awaiting_cohort_scores` again, gives a value of the outcomes that the scores are computed from alone, has no rank, and is not released. A candidate who read a released one before reads that it is awaited, and its [report](#score-reports) is withdrawn unless the computation ends within the minute, and ends with the same values.

It writes nothing when it is refused, and the results await their scores until another writes them: once a score that a source rests on is given, once the [cohort scores are changed](examinations.md), or, after the first release, once the examination is [rescored](#rescoring-an-examination) with content that mends what the refusal names. `GET /v1/examinations/{examination}` gives the refusal to a request with `results:read` as `cohort_scoring`, and a list as `cohort_scores_refused`:

```json
{ "cohort_scoring": { "computing": false, "last_computation": { "ended_at": "2027-01-11T12:00:40Z", "refusal": { "code": "score_out_of_range", "attempt": "att_01m9tjvq4ve7dsx0y9n2kprm3a" } } } }
```

| Refusal | When | Names |
|---|---|---|
| `no_completed_attempts` | A score of the whole test covers no completed attempt | |
| `item_parameters_missing` | An item of an ability declares a parameter with no value | `item` |
| `source_missing` | The source of a standardised score is NULL, or rests on a score still awaited, such as one [from elsewhere](#scores-from-elsewhere) | `attempt` |
| `score_out_of_range` | A value lies outside the bounds its target declares | `attempt` |

`POST /v1/examinations/{examination}/cohort-scoring`, with `results:write`, makes a computation of a closed examination due again, as after a correction of its settings or the [withdrawal](examinations.md#after-the-close) of an entry, which its scores cover no more, and answers 202 with `cohort_scoring`. It is refused with 409 and `result_not_final`, naming the `attempts` that await a mark, with `cohort_scoring_in_progress` while a computation of the examination is at work, and with `no_cohort_scores` when the examination states none.

## Score board

An examination whose results are released at completion, and whose candidates read anything but `nothing`, may state `score_board` `true`, which, as turning it off does, needs `results:release` besides `examinations:write`, and is refused with 422 and `invalid_request`, naming `/score_board`, in any other examination. It is turned on in a draft alone, so that the start page tells every candidate of it before Start, and refused with 409 and `examination_published` after the publication; it is turned off in any state.

While it is on, `GET /v1/score-boards/{examination}`, which takes no token and no sign-in, gives the examination's `title`, whether it is `closed`, the `outcomes` its candidates read with their `label` and `maximum`, which is absent while a [rescoring](#rescoring-an-examination) has given some results of the page another and some not, and, for each released entry that is not withdrawn, its `number` and the `values` of its last completed attempt whose result is neither cancelled nor still open to its candidate's [choice](#cancelling-a-result), unless that attempt was [terminated](invigilation.md#terminating-an-attempt), which leaves the entry out, in the order of `outcomes`: 100 rows a `page`, from 1, in the order of the numbers, of `pages`. The entries whose result awaits a score come after every other, and `awaiting_score` counts them over every page. It names no candidate, attempt, or time, and shows no value of an attempt in progress. An instance reads it at most once every 5 seconds, whoever asks and for whichever page, so that a board turned off is gone 5 seconds later at most. The board of an examination whose board is off, which was deleted, or which does not exist, is answered alike with 404 and `not_found`:

```sh
refused 404 not_found "$PROVATIA_PLATFORM_URL/v1/score-boards/$sitting"
```

The candidate interface shows the board at `/candidate/board.html#` and the examination's identifier, refreshed every 10 seconds while it is shown, and the entry token reads the entry's `number` and, while the board is on, `score_board`, the examination's identifier.

## Score reports

An examination whose candidates read anything but `nothing` may state `score_reports` `true`, in any state, which needs `results:release` besides `examinations:write` and is refused with 422 and `invalid_request`, naming `/score_reports`, where they read `nothing`; a change of `candidates_read` to `nothing` while it holds is refused naming `/candidates_read`. Within 60 seconds of the release of an entry that is not withdrawn, of a result becoming final, of the end of that choice, or of a change of a value a report shows, the [queue](../platform.md#queued-work) issues one report for each completed attempt whose result is final and neither cancelled nor still open to its candidate's [choice](#cancelling-a-result), unless an invigilator [terminated](invigilation.md) the attempt. A report holds a number of 16 symbols of the alphabet of access codes, drawn at random, the organisation's name, the examination's title, the candidate's name and reference, the entry number, when the attempt completed, the outcomes candidates read with their labels, values, and maxima, and when it was issued.

Each report carries a JSON Web Signature in its compact serialisation ([RFC 7515](https://www.rfc-editor.org/rfc/rfc7515), section 7.1), with `alg` `Ed25519` ([RFC 9864](https://www.rfc-editor.org/rfc/rfc9864), section 2.2), the name that replaced `EdDSA` in October 2025, and the `kid` of the organisation's report key, whose payload holds the `number`, the `examination` and its `examination_title`, the `name`, the `entry_number`, `completed_at`, `issued_at`, and the `outcomes`. When a value it shows changes, by a mark, a correction, a rescoring, a corrected name or reference, or a change of the title, the report is withdrawn, keeping its number and its times alone, and another is issued under a new number; one whose entry is withdrawn, or whose result is cancelled or `final` no more, is withdrawn too, though none while [cohort scores](#cohort-scores) are being computed. An organisation that is [renamed](../operating.md#commands) withdraws none: a report names it as it was when the report was issued. Where `score_reports` is set to `false` again, those issued stay until such a change withdraws them, and none is issued any more. An erasure of the candidate record, or the deletion of the examination, erases its reports.

The results of an examination, and of a candidate record, give each entry's `reports`, each with its `number`, its `state`, `issued` or `withdrawn`, `issued_at`, and `withdrawn_at`. `GET /v1/reports/{report_number}`, which takes no token and no sign-in, reads the number without regard to case, spaces, or hyphens, and gives an issued report's values but the reference, with `signed_again_at` once a revocation had it signed again, or a withdrawn report's `withdrawn_at` and nothing else; a number of no report, or of one erased, is answered with 404 and `not_found`:

```sh
refused 404 not_found "$PROVATIA_PLATFORM_URL/v1/reports/0000-0000-0000-0000"
```

`GET /v1/report-keys/{organization}`, which takes no token, gives the organisation's keys as a JSON Web Key Set ([RFC 7517](https://www.rfc-editor.org/rfc/rfc7517), section 5) of `OKP` keys: the current one, one a rotation stored that signs a minute later, and each earlier one, not revoked, that signed a report still issued. An operator rotates and revokes them with the [commands](../operating.md#commands) of `provatia-platform organization`.

The entry token reads, with each result of `GET /v1/entry/results` in such an examination, the `report_number` of its issued report, or `report_absence`: `pending` until the result is final and its report issued, or `terminated`.

`POST /v1/entry/reports/{report_number}/document` answers with the report's PDF document, `application/pdf`, as an attachment named by its number: one A4 page, tagged, that prints the report's values, the reference among them, its number, its QR code, how it is verified, and the addresses of the page that looks it up, at `/reports/` and the number, and of the organisation's keys. The QR code holds the address of that page with the signature after its `#`, or the address alone where the two are longer than the 2,331 bytes a QR code holds at the error correction level M, as the document then says. Every word of it is the assessment platform's: its strings, in the glossary's words, and how it writes numbers and dates, in English, `en`, or Indonesian, `id`, as the candidate pages write them. The body names only the `language` and the reader's `time_zone` as the browser gives it, a name of the IANA time zone database, such as `Asia/Jakarta`, or an offset, such as `+07:00`, in which the completion date and the time of issue are printed with the zone named; any other member, language, or zone is answered with 422. Its text is drawn in [Noto Sans](https://github.com/notofonts/notofonts.github.io), Noto Sans JP, Noto Sans KR, and Noto Sans Arabic, each run in the font of its script, of which the document embeds the glyphs it uses. A report of another entry, or one withdrawn, is answered with 404 and `not_found`, and a body of more than 16 KiB is answered with 413 and `body_too_large`.

The document of a report with letters that none of these fonts has, such as those of Thai or of Devanagari, is refused with 409 and `report_not_printable`, and the problem names the letters. The page that verifies the report shows them. Once the candidate's name, or the title, is written in Latin letters, a report under another number takes its place.

A request with `results:read` downloads the same document of each issued report of the organisation with `POST /v1/reports/{report_number}/document`, of the same body.

`POST /v1/examinations/{examination}/results/reports`, with `results:read` and the same body, which may name a `room`, answers with one document of all of a published or closed examination's issued reports, or of that room's, to print: a page for each, in the order of the entry numbers. Before them stand pages that list each entry without one by its number and its candidate's name and reference, with the reason: withdrawn, no attempt, still writing, ended for misconduct, cancelled by the candidate, not final yet, not released, not issued yet, which it is within seconds, or with letters that cannot be printed. An entry without an attempt in a room that no assignment of the reader covers is left out. It is sent a page at a time, and recorded in the audit trail as `examination.export_results`. One document holds at most 10,000 reports, some 300 to 800 MB: an examination, or a room, that has more is refused with 422 and `too_many_reports` before anything is sent, and an examination is then downloaded a room at a time. One that issues no reports is refused with 409 and `reports_off`, and a room without an entry with 404.

```sh
refused 409 reports_off "$PROVATIA_PLATFORM_URL/v1/examinations/$sitting/results/reports" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --json '{"language": "id", "time_zone": "Asia/Jakarta"}'
```

## What a candidate reads

After the close, an access code is accepted without changing its entry, and its entry token reads the entry with `examination_state` and `results_readable`, which holds once the entry is released in an examination whose candidates read anything but `nothing`. `GET /v1/entry/results` then gives, for each completed attempt whose result is not cancelled, its identifier, the examination's title, the time it completed, its `status`, and its `outcomes`: those its candidates [read](#outcomes-candidates-read), each with its `label`, which a `PASS` may lack, or the test's `SCORE`, without a label, where the test names none for candidates; each with its `value`, which one that rests on a score still awaited lacks, and the `maximum` the test version declares, as the kernel's result holds them at the request. Where the examination's candidates read their [rank](#rank), it gives the entry's `rank`, as the results of an examination give it, once the entry is ranked, and, where several attempts may be made, `ranked_attempt`, whether everyone's `first` or `last` decides it. `rank_to_come` is `true` while the entry is to be ranked and has no rank, as before its result is final and while a [rescoring](#rescoring-an-examination) goes on; a [terminated](invigilation.md#terminating-an-attempt) attempt leaves it without one. Before the close it gives `rank_given_at` too, the examination's `closes_at`: until then the rank is the one so far. `attempts_left` counts the attempts the same access code still starts, and `solutions_readable` says whether the review shows the solutions by now. Before the release, it is answered with 409 and `results_not_released`:

```sh
resit_code=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations/$resit/access-codes" | jq --raw-output '.data[0].access_code')
resit_token=$(api "$PROVATIA_PLATFORM_URL/v1/entry" --json "{\"access_code\": \"$resit_code\"}" | jq --raw-output '.entry_token')
refused 409 results_not_released "$PROVATIA_PLATFORM_URL/v1/entry/results" --header "Authorization: Bearer $resit_token"
ani_token=$(api "$PROVATIA_PLATFORM_URL/v1/entry" --json "{\"access_code\": \"$ani_code\"}" | jq --raw-output '.entry_token')
api "$PROVATIA_PLATFORM_URL/v1/entry/results" --header "Authorization: Bearer $ani_token" | jq '{reviewable, result: .results[0]}'
```

```json
{
  "reviewable": false,
  "result": {
    "attempt": "att_01m9tjz4m8f1sv6b2q0k7d3xen",
    "examination_title": "Mars, second sitting",
    "completed_at": "2027-01-11T09:41:07.551902Z",
    "status": "final",
    "outcomes": [{ "identifier": "SCORE", "value": { "base": { "float": 3.0 } }, "maximum": 12.0 }]
  }
}
```

A score corrected after the release is read as corrected, with no second release.

In an examination with `marker_comments_shown`, a result also gives `marker_comments` where a marker wrote one [for the candidate](marking.md#who-reads-a-comment), in the order of the questions: the `comment`, as plain text, the `number` of its question where every attempt has one order, and `score_corrected`, whether a score of the response was corrected since. The reason of a correction is not in it, and neither a [QTI document](#results-as-qti-documents) nor a [score report](#score-reports) holds a comment.

## Reviewing an attempt

In an examination whose candidates read `score_and_responses` or `score_responses_and_solutions`, `reviewable` is true, and `POST /v1/entry/attempts/{attempt}/candidate-session-tokens` returns, for an attempt the results name, the kernel's base URL and a new candidate session token, as [taking the attempt](admission.md#candidate-session-token) does. With it, the player's review mode shows each item with the candidate's response, and, for `score_responses_and_solutions`, the correct response of an item whose test declares `show-solution` ([Reviewing the completed attempt](../kernel-api/candidate.md#reviewing-the-completed-attempt)). Of a test that declares it for no item, the entry tells its candidate `score_and_responses`, and `solutions_readable` is false, whatever the examination states. An examination whose candidates read the score alone is refused with 409 and `attempt_not_reviewable`:

```sh
attempt=$(api "$PROVATIA_PLATFORM_URL/v1/entry/results" --header "Authorization: Bearer $ani_token" | jq --raw-output '.results[0].attempt')
refused 409 attempt_not_reviewable "$PROVATIA_PLATFORM_URL/v1/entry/attempts/$attempt/candidate-session-tokens" \
  --request POST --header "Authorization: Bearer $ani_token"
```
