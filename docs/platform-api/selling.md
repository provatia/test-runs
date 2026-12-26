# Selling a tryout

How a shop gives each buyer their way into an examination from a system of its own, with a [platform credential](platform-credentials.md): two requests for a sale, and one for a refund. The buyer needs no account, and the shop stores nothing of what is answered here.

## The tryout

Staff create the examination in the staff interface, or as here. One to practise with [admits automatically](admission.md#automatic-admission), so that a buyer begins when they choose, and [releases each result](results.md#release-at-completion) as its attempt is completed. Once published, it takes buyers until it closes, 30 days from now:

```sh
sold_item=$(staff "$PROVATIA_PLATFORM_URL/v1/content?kind=item&title=larger" | jq --raw-output '.data[0].id')
sold_test=$(staff "$PROVATIA_PLATFORM_URL/v1/tests" --json "{
  \"title\": \"Planets, tryout\", \"navigation_mode\": \"nonlinear\",
  \"parts\": [{\"title\": \"Planets\", \"sections\": [{\"title\": \"Moons\", \"items\": [{\"item\": \"$sold_item\"}]}]}]}" \
  | jq --raw-output '.id')
tryout=$(staff "$PROVATIA_PLATFORM_URL/v1/examinations" --json "{
  \"title\": \"Planets, tryout\", \"test\": \"$sold_test\", \"test_version\": 1,
  \"opens_at\": \"$(at 0)\", \"closes_at\": \"$(at 2592000)\", \"attempt_limit\": 1,
  \"admitted_by\": \"automatic\", \"results_released\": \"at_completion\",
  \"candidates_read\": \"score_responses_and_solutions\"}" | jq --raw-output '.id')
staff --request POST "$PROVATIA_PLATFORM_URL/v1/examinations/$tryout/publication" | jq '{state}'
```

```json
{ "state": "published" }
```

The scopes of the shop's credential reach every examination and candidate record of the organisation, so its secret stays on the shop's server, and stands in no page and no app:

```sh
shop_secret=$(staff "$PROVATIA_PLATFORM_URL/v1/platform-credentials" --json '{
  "name": "Shop", "scopes": ["candidates:read", "candidates:write", "examinations:read", "examinations:write"]
}' | jq --raw-output '.secret')
shop() {
  api --header "Authorization: Bearer $shop_secret" "$@"
}
```

## A sale

Once the buyer has paid, the shop enters them as a [list](examinations.md#from-a-list) of one, by the number it knows them by, and asks for the [access code](examinations.md#access-codes) of that number:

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
| 422 and `invalid_request`, naming `/candidates/0/name` | The customer bought before under another name | Leaves out the `name`, which keeps the one before, or [changes](candidates.md#changing-a-name-or-a-reference) it |
| `withdrawn` 1, and no access code is returned | The customer's money was returned before | [Reinstates](#a-refund) the entry |
| 409 and `examination_closed` | The examination is closed | Sells it no more |

The number is one of the customer rather than of the order, so that staff read [every result](results.md#results-of-a-candidate-record) of one customer together. An email address would stand in every list and on every slip.

## A refund

The shop finds the entry by the same number, and [withdraws](examinations.md#withdrawal) it, after which the link says that the buyer is no longer registered. `attempt_count` tells whether they began. An entry whose attempt is open is not withdrawn, but refused with 409 and `attempt_open`. Whoever buys again is reinstated, with the link they had:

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

A customer who asks to be forgotten is [erased](candidates.md#erasing-a-candidate-record) with everything they bought.
