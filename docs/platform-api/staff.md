# Staff

How a staff member sets a password and enrols through a sign-in link, signs in and out, reads and changes their own staff member, changes their password, confirms who they are, and sees and ends their staff sessions, and how an administrator creates, lists, changes, resets, deactivates, and activates the staff members, which `specs/platform/staff`, `sign-in`, and `assignments` require.

## Sign-in link

A staff member sets a password and enrols in two-step verification through a sign-in link: an invitation, issued with the staff member, usable once within 72 hours, which the operator's command prints for the first administrator ([The first organisation](../installing.md#the-first-organisation)) and [creating a staff member](#staff-members) or [importing](#importing-staff-members) several discloses for the others, or a reset link, which [resetting a staff member](#staff-members) discloses. An invitation is the page `invitation` under the staff interface's address, and a reset link the page `reset`; a link's fragment is a secret its requests carry as a bearer token, so that the secret reaches no server in the URL:

| Request | Does |
|---|---|
| `POST /v1/sign-in-link/password` | Sets the password, `password`, that the rules of [passwords](#passwords) allow |
| `POST /v1/sign-in-link/enrollment` | Once a password is set, generates a two-step verification key of 160 bits, which replaces any the link disclosed before, and discloses it as `secret`, in Base32 without padding, and `key_uri`, the `otpauth://totp/` URI an authenticator app reads from a QR code (Google Authenticator, "Key Uri Format"), beside the `organization_name` and the staff member's `roles` |
| `POST /v1/sign-in-link/enrollment/confirmation` | Completes the enrolment when `code` is the code of 6 digits the key gives for the current time step of 30 seconds or the one before, by HMAC-SHA-1 (RFC 6238); the key becomes the staff member's, the link is used up, and a staff session starts as at a [sign-in](#sign-in), but for a deactivated staff member |

The [walk-through](README.md#enrol-and-sign-in) makes the three requests. A password that is [too common](#passwords) is refused with 422 and `password_too_common`; an enrolment before the password is refused with 409 and `password_not_set`, a confirmation before the enrolment with 409 and `enrollment_not_started`, and a request with a link that is unknown, expired, or used up, as the walk-through's is now, with 401 and `unauthenticated`:

```sh
refused 401 unauthenticated "$PROVATIA_PLATFORM_URL/v1/sign-in-link/password" \
  --header "Authorization: Bearer $link" --json '{"password": "lima belas huruf saja"}'
```

## Passwords

A password is any text of 15 to 128 characters but one that is too common, and is stored only as an Argon2id hash. It is too common, without regard to case, when it is one of [the commonly used](../../crates/provatia-platform/src/staff/common-passwords.txt), whose source and licence [Dependencies](../dependencies.md) records, or when it is made of nothing but digits, marks, and names: Provatia, the organisation's name, and the staff member's display name and email address. In the organisation Northfield, `northfield-ani-2027` is refused and `northfield kucing oranye` is not. It is counted, compared, and hashed in Unicode Normalization Form C, as NIST SP 800-63B-4 asks in section 3.1.1.2, so that an `é` typed on another keyboard is the same letter.

## Sign-in

A staff member signs in with `POST /v1/sign-in`, `email_address`, compared without regard to case, `password`, and `code`, a code of the current time step or the one before, later than the last one accepted for them. An accepted sign-in is answered with 204 and starts a staff session, whose secret the response sets in the [cookie](conventions.md#secrets) `__Host-provatia-staff-session`, and gives the browser a new device cookie of theirs, in `__Host-provatia-device`, in place of the one it presented; completing an enrolment through a sign-in link gives one too. A browser keeps those of the 10 staff members who signed in there last, so that colleagues share a computer and each keep their own. A staff member may be signed in from any number of browsers, with one staff session in each: a sign-in ends the one its browser held.

A staff member's failed sign-ins in a row are counted apart for each device cookie of theirs that a browser presents and, together, for the browsers that present none, so that someone else's guesses leave the browser they sign in from usable:

| In a count | Then |
|---|---|
| Every tenth failure | Its sign-ins are refused for 15 minutes, and add nothing to it |
| The hundredth | They are refused until an administrator [resets](#staff-members) the staff member |
| An accepted sign-in | The count ends |

An instance checks a password for each of its CPUs at once. A sign-in, or a password to set or change, that has waited 10 seconds for its turn is refused with 503 and `temporarily_unavailable`, and may be repeated after the seconds that the header `Retry-After` names; a sign-in refused so counts as no failure.

A sign-in that is not accepted is answered with 401 and `sign_in_failed` whatever was wrong, a refusal included, and no sooner than half a second after it began, so that neither the answer nor its time shows which addresses are staff members':

```sh
refused 401 sign_in_failed "$PROVATIA_PLATFORM_URL/v1/sign-in" \
  --json "{\"email_address\": \"rina@example.org\", \"password\": \"not the password set\", \"code\": \"$(node scripts/lib/authenticator-code.ts "$key")\"}"
refused 401 sign_in_failed "$PROVATIA_PLATFORM_URL/v1/sign-in" \
  --json "{\"email_address\": \"nobody@example.org\", \"password\": \"lima belas huruf saja\", \"code\": \"000000\"}"
```

## One's own staff member

Whatever their roles, a staff member reads their own staff member with `GET /v1/me`: their roles, the scopes the roles give ([Roles and scopes](conventions.md#roles-and-scopes)), the locale they chose, `null` until they choose one, their [assignments](#assignments), and whether their organisation holds its candidates' [photos](candidates.md#photos):

```sh
staff "$PROVATIA_PLATFORM_URL/v1/me" | jq 'del(.id, .scopes)'
```

```json
{
  "email_address": "rina@example.org",
  "display_name": "Rina Halim",
  "roles": ["administrator"],
  "locale": null,
  "assignments": [],
  "photos_held": true
}
```

`PATCH /v1/me`, with a JSON merge patch, chooses the locale, `en` or `id`, and `null` removes the choice; until a staff member chooses, the staff interface follows their browser's languages:

```sh
change "$PROVATIA_PLATFORM_URL/v1/me" --data '{"locale": "id"}' | jq '{locale}'
change "$PROVATIA_PLATFORM_URL/v1/me" --data '{"locale": null}' | jq '{locale}'
```

```json
{ "locale": "id" }
{ "locale": null }
```

## Changing one's password

`POST /v1/me/password` changes the password of the staff session's staff member, given `current_password` and `code`, a code of the current time step or the one before, later than the last one accepted for them, and ends every other staff session of theirs. The new `password` follows the rules of the [sign-in link](#sign-in-link)'s. A wrong current password and a wrong code are refused alike, with 403 and `reauthentication_failed`. They are counted with the failed [sign-ins](#sign-in) of the browser, and while those are refused, so is a change:

```sh
refused 403 reauthentication_failed "$PROVATIA_PLATFORM_URL/v1/me/password" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --json "{\"current_password\": \"not the password set\", \"password\": \"tujuh belas huruf baru\", \"code\": \"$(node scripts/lib/authenticator-code.ts "$key")\"}"
```

The change takes the code of the next time step, later than any accepted so far, and answers with 204; the staff session that made it continues with another cookie, which the answer sets, and the former one is refused:

```sh
session=$(staff --dump-header - --output /dev/null "$PROVATIA_PLATFORM_URL/v1/me/password" \
  --json "{\"current_password\": \"lima belas huruf saja\", \"password\": \"tujuh belas huruf baru\", \"code\": \"$(node scripts/lib/authenticator-code.ts "$key" --next)\"}" \
  | tr -d '\r' | sed -n 's/^set-cookie: __Host-provatia-staff-session=\([^;]*\).*/\1/Ip')
staff "$PROVATIA_PLATFORM_URL/v1/me" | jq '{display_name}'
```

```json
{ "display_name": "Rina Halim" }
```

## Confirming who one is

A request that changes who can sign in, or what they may do then, needs the password and a code within the last 10 minutes, so that whoever finds a screen unlocked, or takes a cookie, makes no lasting access of it:

| Request | Needs a confirmation |
|---|---|
| `POST /v1/staff-members`, `POST /v1/staff-members/import`, `POST /v1/staff-members/{staff_member}/reset`, `POST /v1/platform-credentials` | Always |
| `POST /v1/staff-members/{staff_member}/activation` | When the staff member is deactivated |
| `PATCH /v1/staff-members/{staff_member}` | When it gives another email address or other roles than the staff member has |
| `DELETE /v1/me/staff-sessions/{staff_session}`, `POST /v1/me/staff-sessions/end-others` | Always |

The sign-in is the first confirmation of a staff session. Later ones are `POST /v1/me/confirmation` with `password` and `code`, a code later than the last one accepted. It is answered with 204 and another cookie for the staff session, in place of the former one, which is refused from then on. It counts for that staff session alone, and one confirmation serves every request of its 10 minutes:

```mermaid
sequenceDiagram
  participant browser as Staff member's browser
  participant platform as Assessment platform
  browser->>platform: POST /v1/staff-members
  platform-->>browser: 403 confirmation_required, nothing changed
  browser->>platform: POST /v1/me/confirmation, password and code
  platform-->>browser: 204, another cookie
  browser->>platform: POST /v1/staff-members, the same request
  platform-->>browser: 201
```

A refused request leaves its `Idempotency-Key` unused, so the repeat carries the same one. A wrong password or code is refused and counted as in a [change of the password](#changing-ones-password):

```sh
refused 403 reauthentication_failed "$PROVATIA_PLATFORM_URL/v1/me/confirmation" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --json '{"password": "not the password set", "code": "000000"}'
```

A request already under way with the former cookie, such as that of another tab, is refused with 401 while the staff session goes on.

## One's own staff sessions

A staff member may be signed in with any number of browsers at once, each with a staff session of its own. `GET /v1/me/staff-sessions` lists those that have not ended, a page at a time: when each `started_at` and made its last request, up to a minute early, the `user_agent` its browser named at the sign-in, up to 512 characters or `null`, and whether it is the `current` one:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/me/staff-sessions" | jq '[.data[] | {current}]'
```

```json
[{ "current": true }]
```

`DELETE /v1/me/staff-sessions/{staff_session}` ends one, with 204, and `POST /v1/me/staff-sessions/end-others` ends every one but the current, and answers with how many it `ended`. Another staff member's is answered as not found:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/me/staff-sessions/end-others"
refused 404 not_found "$PROVATIA_PLATFORM_URL/v1/me/staff-sessions/ses_01m92pkxq2ebc9va3d6mefk9v4" --request DELETE \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL"
```

```json
{ "ended": 0 }
```

## Staff members

Only an administrator creates, [imports](#importing-staff-members), lists, retrieves, changes, resets, deactivates, and activates the organisation's staff members, and removes their names. `POST /v1/staff-members` creates one with `email_address`, of at most 254 characters, `display_name`, of 1 to 200 characters, and `roles`, one or more of the [roles](conventions.md#roles-and-scopes), each once. It is answered with 201, the staff member, and `invitation_link`, their [sign-in link](#sign-in-link), which no later response discloses and which the administrator hands to them:

```sh
created=$(staff "$PROVATIA_PLATFORM_URL/v1/staff-members" \
  --json '{"email_address": "ani@example.org", "display_name": "Ani Wijaya", "roles": ["invigilator"]}')
ani=$(jq --raw-output '.staff_member.id' <<<"$created")
jq '.staff_member | del(.id, .created_at, .sign_in_link.expires_at)' <<<"$created"
```

```json
{
  "email_address": "ani@example.org",
  "display_name": "Ani Wijaya",
  "roles": ["invigilator"],
  "enrolled": false,
  "active": true,
  "sign_in_link": { "kind": "invitation" },
  "assignments": []
}
```

An email address is unique among the installation's staff members, of every organisation, compared without regard to case, and one in use is refused with 409 and `email_address_in_use`:

```sh
refused 409 email_address_in_use "$PROVATIA_PLATFORM_URL/v1/staff-members" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --json '{"email_address": "Ani@Example.org", "display_name": "Ani Wijaya", "roles": ["marker"]}'
```

`GET /v1/staff-members` lists the staff members a page at a time, and `GET /v1/staff-members/{staff_member}` retrieves one; `enrolled` is `true` once they have confirmed their enrolment through the link, from when they can sign in, and `sign_in_link` states the `kind`, `invitation` or `reset`, and the `expires_at` of a link of theirs that awaits use, `null` once it is used or expired, and never the link itself:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/staff-members" | jq --exit-status '[.data[].email_address] | sort == ["ani@example.org", "rina@example.org"]' >/dev/null
staff "$PROVATIA_PLATFORM_URL/v1/staff-members/$ani" | jq --exit-status '.enrolled == false' >/dev/null
```

`starts_with` limits the list to the staff members whose display name or email address starts with the text, compared without regard to case:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/staff-members?starts_with=RINA" | jq '[.data[].display_name]'
```

```json
["Rina Halim"]
```

`PATCH /v1/staff-members/{staff_member}`, with a JSON merge patch, replaces any of `email_address`, `display_name`, `roles`, and [`assignments`](#assignments):

```sh
change "$PROVATIA_PLATFORM_URL/v1/staff-members/$ani" --data '{"roles": ["invigilator", "marker"]}' | jq '{roles}'
```

```json
{ "roles": ["invigilator", "marker"] }
```

Another email address is refused as at a creation when another staff member has it. The change ends the staff member's sessions, the administrator's own if it is theirs, and leaves their password and authenticator, with which they sign in under the new address:

```sh
change "$PROVATIA_PLATFORM_URL/v1/staff-members/$ani" --data '{"email_address": "ani.w@example.org"}' \
  | jq '{email_address, sign_in_link}'
```

```json
{ "email_address": "ani.w@example.org", "sign_in_link": null }
```

An invitation or reset link that awaits use goes with the earlier address, so hand over the one a reset gives. Reset the sign-in too when somebody else may have enrolled through a link sent to a mistyped address, since the password they set stays otherwise. The change is recorded as `staff.change_email_address`, the others as `staff.update`.

`POST /v1/staff-members/{staff_member}/reset` [resets the sign-in](../operating.md#recovering-a-staff-members-sign-in) of a staff member who lost their authenticator or their password, and answers with the staff member and `reset_link`, a [sign-in link](#sign-in-link) of the page `reset`, which no later response discloses:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/staff-members/$ani/reset" \
  | jq --exit-status --arg page "${PROVATIA_PLATFORM_URL%/}/reset#" '.reset_link | startswith($page)' >/dev/null
```

`POST /v1/staff-members/{staff_member}/deactivation` deactivates a staff member: their staff sessions end, any sign-in link of theirs is deleted, and their sign-ins are refused as a wrong password is, while every record that names them, such as a mark they recorded, keeps naming them. `POST /v1/staff-members/{staff_member}/activation` activates them again, and they sign in as before. Each answers with the staff member, whose `active` shows which they are; a repeat changes nothing:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/staff-members/$ani/deactivation" | jq '{active}'
staff --request POST "$PROVATIA_PLATFORM_URL/v1/staff-members/$ani/activation" | jq '{active}'
```

```json
{ "active": false }
{ "active": true }
```

No change leaves the organisation without an active staff member holding the administrator role: removing that role from the last such staff member, or deactivating them, is refused with 409 and `last_administrator`:

```sh
rina=$(staff "$PROVATIA_PLATFORM_URL/v1/me" | jq --raw-output '.id')
refused 409 last_administrator "$PROVATIA_PLATFORM_URL/v1/staff-members/$rina/deactivation" --request POST \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL"
```

### Assignments

`assignments`, given in the same patch, puts in the place of a staff member's assignments up to 1,000, each to an `examination`, or to one `room` of it, `null` standing for every entry. In an examination with [rooms](examinations.md#rooms), an invigilator or a coordinator who is not an administrator acts on and reads the entries their assignments cover alone. Assignments bind nobody else, and nobody's reading and releasing of [results](results.md):

```sh
change "$PROVATIA_PLATFORM_URL/v1/staff-members/$ani" \
  --data "{\"assignments\": [{\"examination\": \"$resit\", \"room\": \"Lab 2\"}]}" | jq '.assignments | length'
```

```json
1
```

An examination the organisation does not hold is refused with 422, naming `/assignments/0/examination`.

An invigilator or a coordinator who [creates an examination](examinations.md#creating-an-examination), and is no administrator, is assigned to the whole of it as it is created, so that they give it its first room. A patch takes that assignment away as any other. Whoever holds 1,000 is given none.

### Importing staff members

`POST /v1/staff-members/import` takes a file of comma-separated values as the [import of candidate records](candidates.md#importing-candidate-records) does: whole or not at all, with each fault named by its `row` and `column_name`, at most 10,000 rows and 2 MiB, and no `Idempotency-Key`. Its first line is `name,email_address,roles,examination,room`:

| Column | Holds |
|---|---|
| `name` | The display name |
| `email_address` | The address to sign in with. Rows with one address, compared without regard to case, are one staff member |
| `roles` | One or more [roles](conventions.md#roles-and-scopes), separated by `;` |
| `examination` | The title of an examination that is not closed, or its identifier where several have the title; or nothing |
| `room` | The room of that examination the row assigns the staff member to, or nothing for every room |

An address that no staff member has creates one, and each row adds its assignment to those its staff member holds. The answer is a file too, of the rows whose staff member received an [invitation link](#sign-in-link), with two columns more: `invitation_link`, which no later response discloses, and `expires_at`:

```sh
held "Mars, finals" "$citra_id" >/dev/null
staff "$PROVATIA_PLATFORM_URL/v1/staff-members/import" --header "Content-Type: text/csv" --data-binary @- <<'CSV' | cut -d '#' -f 1 | cut -d ',' -f 1-3
name,email_address,roles,examination,room
Sari Dewi,sari@example.org,invigilator,"Mars, finals",Lab 2
Sari Dewi,sari@example.org,invigilator,"Mars, finals",Lab 3
Budi Santoso,budi@example.org,marker,,
CSV
```

```text
name,email_address,roles
Sari Dewi,sari@example.org,invigilator
Sari Dewi,sari@example.org,invigilator
Budi Santoso,budi@example.org,marker
```

What a file cannot do, and where it is done instead:

| A row | Is refused in | Instead |
|---|---|---|
| Whose name or roles are not those of the staff member with its address, or of an earlier row with it | `name`, `roles` | Change the [staff member](#staff-members), or the row |
| Whose address a deactivated staff member has | `email_address` | Activate them first |
| Whose address a staff member of another organisation has | `email_address` | Another address |
| Whose examination is closed or not held, or whose title several have | `examination` | The identifier of one that is not closed |
| That starts a cell with `=`, `+`, `-`, or `@`, which a spreadsheet program would run as a formula | The column of the cell | Create that staff member by themselves |

A file imported again creates nobody, adds the assignments that are new, and leaves every link handed out as it is. `new_links=true` asks for an invitation for each staff member of the file who has not enrolled, in place of the link they have and of a password set through it, which serves when the answer was lost, when the 72 hours have passed before a link was handed out, or when the file came into other hands:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/staff-members/import?new_links=true" --header "Content-Type: text/csv" \
  --data-binary $'name,email_address,roles,examination,room\nBudi Santoso,budi@example.org,marker,,\n' \
  | jq --raw-input --slurp 'split("\r\n") | length - 2'
```

```json
1
```

The audit trail holds `staff.create` for each staff member created, `staff.update` for each other who gained an assignment, and `staff.reset` for each who received a new link.

### Removing a name

`DELETE /v1/staff-members/{staff_member}/name` removes the display name and the email address of a deactivated staff member for good, with their password and authenticator. Every record keeps naming them by their identifier, the signature of a [report](invigilation.md#report-of-an-examination) keeps the name they signed it with, and another staff member may be given the address. It answers with the staff member, and a repeat changes nothing:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/staff-members/$ani/deactivation" >/dev/null
staff --request DELETE "$PROVATIA_PLATFORM_URL/v1/staff-members/$ani/name" | jq '{display_name, email_address, active}'
```

```json
{ "display_name": null, "email_address": null, "active": false }
```

A former staff member is changed, reset, and activated no more, which is refused with 409 and `former_staff_member`, and the name of one who is active is not removed, which is refused with 409 and `staff_member_active`:

```sh
refused 409 former_staff_member "$PROVATIA_PLATFORM_URL/v1/staff-members/$ani/activation" --request POST \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL"
refused 409 staff_member_active "$PROVATIA_PLATFORM_URL/v1/staff-members/$rina/name" --request DELETE \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL"
```

## Sign-out

`POST /v1/sign-out` ends the staff session and removes its cookie, with 204; a request with the ended session is refused with 401 and `unauthenticated`:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/sign-out"
refused 401 unauthenticated "$PROVATIA_PLATFORM_URL/v1/me" --cookie "__Host-provatia-staff-session=$session"
```
