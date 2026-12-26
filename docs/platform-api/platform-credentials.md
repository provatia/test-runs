# Platform credentials

How an administrator issues, lists, retrieves, and revokes the platform credentials of the organisation, and how a client acts with one, which `specs/platform/access` requires. A platform credential lets a client of the organisation, such as a proctoring service, call the staff endpoints with the scopes it was issued, but never a staff member's [own operations](staff.md#ones-own-staff-member) or the administration of staff members and platform credentials.

## Issuing a credential

Only an administrator's staff session issues, lists, retrieves, and revokes platform credentials. `POST /v1/platform-credentials` issues one with `name`, of 1 to 200 characters, `scopes`, one or more of the [scopes](conventions.md#roles-and-scopes), each once, and `expires_at`, an optional time to come, after which the credential authenticates no request. It is answered with 201, the credential, and `secret`, which no later response discloses:

```sh
issued=$(staff "$PROVATIA_PLATFORM_URL/v1/platform-credentials" \
  --json '{"name": "Proctoring", "scopes": ["examinations:read", "admission:write", "invigilation:read", "invigilation:write"]}')
credential=$(jq --raw-output '.platform_credential.id' <<<"$issued")
secret=$(jq --raw-output '.secret' <<<"$issued")
jq '.platform_credential | {name, scopes, expires_at}' <<<"$issued"
```

```json
{
  "name": "Proctoring",
  "scopes": ["examinations:read", "admission:write", "invigilation:read", "invigilation:write"],
  "expires_at": null
}
```

These four scopes are all that an adapter of the [1EdTech Proctoring Services Specification 1.0](https://www.imsglobal.org/spec/proctoring/v1p0) needs: it admits an entry, suspends, resumes, and terminates its attempt, grants it time, and records what the service flags as an incident.

An expiry that is not to come is refused with 422 and `invalid_request`, naming `/expires_at`:

```sh
refused 422 invalid_request "$PROVATIA_PLATFORM_URL/v1/platform-credentials" \
  --cookie "__Host-provatia-staff-session=$session" --header "Origin: $PROVATIA_PLATFORM_URL" \
  --json '{"name": "Proctoring", "scopes": ["examinations:read"], "expires_at": "2020-01-01T00:00:00Z"}'
```

## Acting with a credential

A client sends the secret in the `Authorization` header, as `Bearer` and the secret, and never in the path or the query; the request acts within the organisation with the credential's scopes, from any origin, and the changes it makes are recorded with the credential as their actor. A request outside the scopes is refused with 403 and `missing_scope`:

```sh
api "$PROVATIA_PLATFORM_URL/v1/examinations" --header "Authorization: Bearer $secret" | jq '.data | length'
refused 403 missing_scope "$PROVATIA_PLATFORM_URL/v1/candidate-records" --header "Authorization: Bearer $secret"
```

```json
9
```

## Listing, retrieving, and revoking

`GET /v1/platform-credentials` lists the credentials, revoked ones included, a page at a time, and `GET /v1/platform-credentials/{credential}` retrieves one; neither holds a secret:

```sh
staff "$PROVATIA_PLATFORM_URL/v1/platform-credentials/$credential" | jq --exit-status 'has("secret") | not' >/dev/null
```

`POST /v1/platform-credentials/{credential}/revocation` revokes a credential, which keeps its record, and answers with it, `revoked_at` set; a request with it is then refused with 401 and `unauthenticated`, as one with a credential past its expiry is:

```sh
staff --request POST "$PROVATIA_PLATFORM_URL/v1/platform-credentials/$credential/revocation" | jq --exit-status '.revoked_at != null' >/dev/null
refused 401 unauthenticated "$PROVATIA_PLATFORM_URL/v1/examinations" --header "Authorization: Bearer $secret"
```
