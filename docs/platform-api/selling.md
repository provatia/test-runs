# Selling a tryout

How a shop gives each buyer their way into an examination from a system of its own, with a [platform credential](conventions.md#secrets): two requests for a sale, and two for a refund. The buyer needs no account, and the shop stores nothing of what is answered here.

## The tryout

Staff create the examination in the staff interface, where the address of its page holds its identifier, or as here. One to practise with admits automatically, so that a buyer begins when they choose, and releases each result as its attempt is completed.

The shop sells it from its publication until `closes_at`, 30 days from now, after which nobody begins. It goes by that time rather than by a refusal, since a list is taken until the examination closes, which it does once no attempt is open, or at `ends_at`, a day later, at the latest:

```sh
sold_item=$(staff "$PROVATIA_PLATFORM_URL/v1/content?kind=item&title=larger" | jq --raw-output '.data[0].id')
sold_test=$(staff "$PROVATIA_PLATFORM_URL/v1/tests" --json "{
  \"title\": \"Planets, tryout\", \"navigation_mode\": \"nonlinear\",
  \"parts\": [{\"title\": \"Planets\", \"sections\": [{\"title\": \"Moons\", \"items\": [{\"item\": \"$sold_item\"}]}]}]}" \
  | jq --raw-output '.id')
tryout=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations" --json "{
  \"title\": \"Planets, tryout\", \"test\": \"$sold_test\", \"test_version\": 1,
  \"opens_at\": \"$(at 0)\", \"closes_at\": \"$(at 2592000)\", \"ends_at\": \"$(at 2678400)\",
  \"attempt_limit\": 1, \"admitted_by\": \"automatic\", \"results_released\": \"at_completion\",
  \"candidates_read\": \"score_responses_and_solutions\"}" | jq --raw-output '.id')
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$tryout/publication" | jq '{state}'
```

```json
{ "state": "published" }
```

An administrator issues the shop's credential. It changes, closes, and deletes no examination, but it enters and withdraws candidates in every one, reads the link by which each of them enters, and reads every candidate record of the organisation. So its secret stays on the shop's server, and stands in no page and no app:

```sh
shop_secret=$(staff "$PROVATIA_PLATFORM_URL/v1/platform-credentials" --json '{
  "name": "Shop", "scopes": ["candidates:read", "candidates:write", "examinations:read", "entries:write"]
}' | jq --raw-output '.secret')
shop() {
  api --header "Authorization: Bearer $shop_secret" "$@"
}
```

### The same test again

An examination keeps the version of the test it was published with. A question whose key was corrected since is in a later one, once the test was changed, so another tryout of the test begins with the latest:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/tests/$sold_test" | jq '{version}'
```

```json
{ "version": 1 }
```

The platform says what the program did not take over, and refuses nothing for it:

| Read | Names |
|---|---|
| `latest_test_version` of the draft | The latest version of its test, greater than its `test_version` where the test was changed since |
| `superseded_content` of the draft | The questions, passages, and question sets that its test holds in an earlier version than the item bank has, each with both versions, and with `restored_version` where the latest is an earlier one again, as after an older package was imported: that is no correction |
| `annulled` in `shared_items` of the draft | How many of its questions were annulled in another examination |
| `corrected_content` in the answer to the publication | What was corrected, or annulled elsewhere, and is not in force in the examination published |

A buyer of an examination that `corrected_content` names something for can read a wrong key as the right answer, or a passage as it was before its correction. [Rescore it](../staff-guide.md#rescore) before the first sale, or publish another with the later version. What is corrected during the sale, `GET /v1/examinations/{examination}/corrected-content` lists.

## A sale

Once the buyer has paid, the shop enters them as a list of one, by the number it knows them by, and asks for the access code of that number:

```sh
shop "$PROVATIA_PLATFORM_URL/v1/examinations/$tryout/entries/import" \
  --json '{"candidates": [{"reference": "customer-1042", "name": "Sari Utami"}]}' | jq '{entered, withdrawn}'
shop "$PROVATIA_PLATFORM_URL/v1/examinations/$tryout/access-codes?reference=customer-1042" \
  | jq '.data[] | {reference, access_code, entry_url}'
```

```json
{ "entered": 1, "withdrawn": 0 }
{ "reference": "customer-1042", "access_code": "M4X9T2QW7RCD", "entry_url": "http://127.0.0.1:8082/candidate/#..." }
```

Either may be sent again at any time, as after an answer that was lost: the list changes nothing the second time, and the link stays the same. So the shop asks for it whenever the buyer opens their order.

The buyer follows `entry_url`, on any device, and is in. Whoever else has it enters as them, so the shop shows it to the buyer alone. The same link opens the attempt again on another device, and the result once the attempt is completed.

| The list is answered with | Because | The shop |
|---|---|---|
| `entered` 0 and `withdrawn` 0 | It was sent before, or the customer has this tryout already and gets no further attempt by buying it again | Shows them the link |
| `withdrawn` 1, and no access code is returned | The customer's money was returned before | [Reinstates](#a-refund) the entry |
| 409 and `examination_closed` | The examination is closed or being closed | Sells it no more |
| 422 and `invalid_request`, naming `/candidates/0/name` | The number is held here with another name, unless the name is outside its bounds | Shows nobody a link, and has staff compare the two people: the record held is that of `GET /v1/candidate-records?reference=customer-1042`. Is it the customer, who bought before under another name, it leaves out the `name`, which keeps the one before, or changes it, with `PATCH /v1/candidate-records/{record}`. Is it somebody else, it sends the customer under another number: without the name, they would be given that person's link, answers, and score |

The number is the whole organisation's: another shop, or a school's own roll, may count from 1 as well. So each shop puts a mark of its own before its numbers, as `customer-` is here, which no other uses. And it sends the name with every sale, which is how the platform finds two people under one number.

It is one of the customer rather than of the order, so that staff read every result of one customer together, with `GET /v1/candidate-records/{record}/results`. Its case counts: `aB3` and `AB3` are two customers. An email address would stand in every list and on every slip, and a telephone number is [refused](conventions.md#representation) with its `+`.

## A refund

The shop finds the entry by the same number, and withdraws it, after which the link says that the buyer is no longer registered. `attempt_count` tells whether they began. An entry whose attempt is open is not withdrawn, but refused with 409 and `attempt_open`, and once the examination is closed [staff withdraw it](../staff-guide.md#withdraw-a-result). Whoever buys again is reinstated, with the link they had:

```sh
bought=$(shop "$PROVATIA_PLATFORM_URL/v1/examinations/$tryout/entries?reference=customer-1042")
jq '.data[] | {reference, state, attempt_count}' <<<"$bought"
bought=$PROVATIA_PLATFORM_URL/v1/examinations/$tryout/entries/$(jq --raw-output '.data[0].id' <<<"$bought")
shop --request POST "$bought/withdrawal" | jq '{state}'
shop --request POST "$bought/reinstatement" | jq '{state}'
```

```json
{ "reference": "customer-1042", "state": "absent", "attempt_count": 0 }
{ "state": "withdrawn" }
{ "state": "absent" }
```

An administrator [erases](../staff-guide.md#candidates) a customer who asks to be forgotten, with everything they bought.
