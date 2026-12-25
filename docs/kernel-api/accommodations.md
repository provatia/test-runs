# Accommodations

Starting an attempt with a candidate's PNP document, the additional testing time the kernel gives it, the supports and catalog cards the candidate is given, and the document returned as sent, which `specs/kernel/accommodations` requires.

A PNP document states a candidate's needs and preferences in the QTI 3 profile of AccessForAll PNP 3.0. The [design decision](../../openspec/changes/archive/2026-12-25-provatia/design.md) "A PNP document comes with each attempt" says why a client sends one with each start, and which supports the kernel, the player, and the host page deliver, and which nobody does.

```mermaid
flowchart LR
  start["Start, with pnp_document"] --> time["Additional testing time:<br/>every maximum time limit"]
  start --> session["Candidate session:<br/>pnp_document, supports"]
  start --> view["Each item view and review:<br/>catalog_cards"]
  start --> returned["Attempt and result:<br/>pnp_document as sent"]
```

## Starting an attempt with a PNP document

The member `pnp_document` of a start holds the document as XML text, of at most 65,536 bytes of UTF-8:

```json
{ "candidate": "candidate-9e41", "pnp_document": "<access-for-all-pnp xmlns=\"http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0\"><sign-language xml:lang=\"ase\"/><additional-testing-time><fixed-minutes>15</fixed-minutes></additional-testing-time><activate-at-initialization-set><sign-language/></activate-at-initialization-set></access-for-all-pnp>" }
```

The document is in the namespace the profile's XSD declares, `http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0`; the examples of the QTI 3 Best Practices and Implementation Guide are written in another, which is refused (interpretation INT-007 of [`conformance/interpretations.md`](../../conformance/interpretations.md)). A document that is not well-formed XML or violates the profile is refused with `invalid_request`, whose `errors` name `/pnp_document` with the line and column of each violation in the text, as for a `zoom-amount` that is not a number:

```json
{ "type": "about:blank", "title": "Unprocessable Entity", "status": 422, "code": "invalid_request", "detail": "the PNP document is not valid in the QTI 3 profile of AccessForAll PNP 3.0; errors lists each violation", "errors": [ { "field": "/pnp_document", "line": 1, "column": 116, "detail": "attribute zoom-amount of all-content is \"large\"; expected a number" } ] }
```

```sh
refused 422 invalid_request "$PROVATIA_URL/v1/deliveries/$delivery/attempts" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json '{"candidate": "candidate-9e41", "pnp_document": "<access-for-all-pnp xmlns=\"http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0\"><magnification><all-content zoom-amount=\"large\"/></magnification></access-for-all-pnp>"}'
```

The walk-through starts an attempt with the document above:

```sh
pnp='<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><sign-language xml:lang="ase"/><additional-testing-time><fixed-minutes>15</fixed-minutes></additional-testing-time><activate-at-initialization-set><sign-language/></activate-at-initialization-set></access-for-all-pnp>'
accommodated=$(api "$PROVATIA_URL/v1/deliveries/$delivery/attempts" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  --json "$(jq --null-input --arg pnp "$pnp" '{candidate: "candidate-9e41", pnp_document: $pnp}')")
accommodated_attempt=$(jq --raw-output '.attempt.id' <<<"$accommodated")
accommodated_token=$(jq --raw-output '.candidate_session_token.token' <<<"$accommodated")
```

## Additional testing time

The document's `additional-testing-time` adjusts every maximum time limit of the attempt, the test's and those of its test parts, sections, and items: `time-multiplier` multiplies each maximum time, `fixed-minutes` adds its minutes to each, and `unlimited` removes them. It applies whether or not a support set names `additional-testing-time`, and not when the `prohibit-set` does (interpretation INT-065). A test with a maximum time of 30 minutes, started with 15 additional minutes, reports 45 minutes in `remaining_times` at its start.

The AccessForAll PNP 3.0 information model gives the support as "additional time to complete the test" (section 4.1.20), and the multiplier "as a multiplier of the set time" (section 5.6.1). A multiplier below 1 or not finite, and a negative number of minutes, are therefore refused with `invalid_request` naming `/pnp_document`, whether or not the candidate has an open attempt in the delivery. The planets test sets no maximum time, so the walk-through's attempt reports none:

```sh
jq --exit-status '.attempt.remaining_times == []' <<<"$accommodated" >/dev/null
```

A start may give some timed units time of their own, as a programme sets other allowances for a long part than for a short one: `additional_seconds` names each unit by its identifier, the test's or that of a test part, section, or item reference, those of its section documents included, with the whole seconds added to its maximum time in place of what the document's `additional-testing-time` gives it; every other unit takes the document's. A unit the test does not hold is refused with `invalid_request`, naming it as `/additional_seconds/P3`, and a number of seconds below 0 naming its unit, as `/additional_seconds/P1`:

```json
{ "candidate": "candidate-7f3a", "additional_seconds": { "P1": 1800, "P2": 300 } }
```

## Breaks

A document that gives `breaks` of its `environment` as true lets the candidate pause the attempt and return to it by themselves ([Taking a break](candidate.md#taking-a-break)), in every delivery, for as long as its `break_seconds` allows. No support set names `breaks`, so none has to.

## Supports for the candidate

The [candidate session](candidate.md#the-candidate-session) of an attempt started with a PNP document carries the document as sent, and the supports its support sets name:

```json
{ "attempt": "att_01m92qq4hbfz8tp5xwbm2n7k0e", "state": "in_progress", "version": 0, "position": "I1", "position_change": "started", "awaiting_stage": false, "remaining_times": [], "time_warning_minutes": 5, "pnp_document": "<access-for-all-pnp ...>", "supports": { "active": ["sign-language"], "offered": [], "prohibited": [] } }
```

| Member | Holds |
|---|---|
| `pnp_document` | The PNP document as the client sent it, absent for an attempt without one. A support's parameters are those its element there gives, such as the zoom amount of `magnification` |
| `supports` | The supports the document names in its `activate-at-initialization-set`, `active`, its `activate-as-option-set`, `offered`, and its `prohibit-set`, `prohibited`, each in the order written, by the name of its element, or for an element of another namespace by `ext:` and its local name, as a card names a custom support. A support both prohibited and activated or offered is listed as prohibited alone, and a support the document assigns without naming it in a set is listed in none, `additional-testing-time` included, which applies all the same (interpretation INT-065). All three are empty for an attempt without a PNP document |

```sh
api "$PROVATIA_URL/v1/candidate-session" --header "Authorization: Bearer $accommodated_token" \
  | jq --exit-status --arg pnp "$pnp" \
    '.pnp_document == $pnp and .supports == {active: ["sign-language"], offered: [], prohibited: []}' >/dev/null
```

## Catalog cards

Each [item view](candidate.md#the-current-item) of an attempt started with a PNP document carries in `catalog_cards` the cards that the document selects in the catalogs of the documents the view carries: those of a support it activates at initialisation or offers as an option and does not prohibit, the item's, then each stimulus's, rubric block's, and test feedback's, each in the order of its document. A card is given with its `document`, the item or the one at `index`, counted from 0, in `stimuli`, `rubric_blocks`, or `test_feedback`; the `id` of its catalog, by which that document's content refers to the catalog in `data-catalog-idref`; and the XML of its `qti-card`, whose asset references are replaced as the document's are:

```json
{ "document": { "kind": "item" }, "catalog": "moons", "card": "<qti-card xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" support=\"sign-language\">\n  <qti-file-href mime-type=\"video/mp4\">/v1/assets/<grant>/rot_01m92pq3sxe6tb3ng8fkd2ymwa/signs/moons.mp4</qti-file-href>\n</qti-card>" }
```

The [review](candidate.md#reviewing-the-completed-attempt) of such an attempt carries the cards the same way: each item reviewed in its own `catalog_cards`, those of the item and then of each of its `stimuli`, and the review in its `catalog_cards`, those of its `test_feedback`.

No markup the kernel returns to a candidate, in an item view, a submission's answer, or a review, holds a catalog, so a card the document does not select never reaches the candidate. An item view or a review of an attempt without a PNP document, and each item it reviews, has no `catalog_cards`. The planets test's items hold no catalog, so the walk-through's item view carries none:

```sh
api "$PROVATIA_URL/v1/attempts/$accommodated_attempt/item" --header "Authorization: Bearer $accommodated_token" \
  | jq --exit-status '.catalog_cards == []' >/dev/null
```

## Returning the PNP document

An [attempt](attempts.md#observing-attempts), wherever it is returned but in a list of attempts, and its [result](results.md#the-result-of-an-attempt) carry `pnp_document`, the document as the client sent it, supports the kernel does not act on included, such as a physical environment the candidate needs; it is absent for an attempt without one. [Erasing the candidate](attempts.md#erasing-a-candidate) erases it with the attempt.

```sh
api --request POST "$PROVATIA_URL/v1/attempts/$accommodated_attempt/termination" \
  --header "Authorization: Bearer $PROVATIA_CREDENTIAL" | jq --exit-status --arg pnp "$pnp" '.pnp_document == $pnp' >/dev/null
api "$PROVATIA_URL/v1/attempts/$accommodated_attempt/result" --header "Authorization: Bearer $PROVATIA_CREDENTIAL" \
  | jq --exit-status --arg pnp "$pnp" '.pnp_document == $pnp' >/dev/null
```
