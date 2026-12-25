# Operator endpoints

Creating, listing, retrieving, suspending, and reinstating tenants, reading what each uses, and issuing, retrieving, listing, and revoking their API credentials, which "Operator endpoints", "Operator credential", "Tenant placement", "Use of a tenant", "Tenant suspension", and "API credentials" in `specs/kernel/access` require. A control plane, such as one that signs up and bills customers, uses these endpoints; on the host, without the operator credential, each command of `provatia-kernel tenant` and `provatia-kernel credential` but `tenant delete` has the effect of the endpoint of the same name ([Commands](../operating.md#commands)).

```mermaid
sequenceDiagram
  participant plane as Control plane, with the operator credential
  participant kernel as Kernel
  participant client as Client, with the API credential
  plane->>kernel: POST /v1/tenants
  kernel-->>plane: the tenant
  plane->>kernel: POST /v1/tenants/{tenant}/credentials
  kernel-->>plane: the API credential, with its secret
  plane-->>client: the secret
  client->>kernel: management endpoints
  plane->>kernel: POST /v1/tenants/{tenant}/credentials/{credential}/revocation
```

## The operator credential

An operator endpoint takes only the operator credential, which `PROVATIA_OPERATOR_CREDENTIAL` sets ([Configuration](../installing.md#configuration)), as a bearer token. Each operation that creates or changes a tenant or a credential accepts an [idempotency key](conventions.md#idempotency). It authorises no other endpoint, and no API credential authorises an operator endpoint: each is refused with `unauthenticated` and the challenge [Secrets and scopes](conventions.md#secrets-and-scopes) describes, whose realm here is `operator_credential`. A kernel configured without one refuses every request to an operator endpoint. A request whose database does not answer in time is refused with `503` and `temporarily_unavailable` ([Errors](conventions.md#errors)), and may be repeated.

```http
Authorization: Bearer <operator credential>
```

## Creating a tenant

`POST /v1/tenants` creates a tenant named `name`, of 1 to 255 characters, whose data the configured database `database` holds, and records it in the tenant directory on `main`. Nothing of the tenant but its directory entry is stored on any other database:

```http
POST /v1/tenants
Content-Type: application/json

{ "name": "Example School", "database": "main" }
```

The answer is `201 Created`, with `Location: /v1/tenants/<tenant>` and the tenant:

```json
{ "id": "ten_01m92pkxq2ebc9va3d6mefk9v4", "name": "Example School", "database": "main", "state": "active", "created_at": "2026-12-05T08:59:58.120374Z" }
```

A `database` that names no configured database is refused with `invalid_request`, naming `/database`. A creation refused once the tenant's row is stored on its database deletes that row, so that the database holds nothing of a tenant the directory does not place.

## Retrieving and listing tenants

`GET /v1/tenants/<tenant>` returns a tenant, and `GET /v1/tenants` lists every tenant of the installation, oldest first, a page at a time ([Pagination](conventions.md#pagination)).

## Reading the use of a tenant

`GET /v1/tenants/<tenant>/usage?month=2026-11` returns what a tenant used in a month in UTC, by which to bill it:

```json
{ "month": "2026-11", "attempts_started": 1204, "stored_bytes": 734003200 }
```

| Member | Counts |
|---|---|
| `attempts_started` | The attempts that started in the month, previews left out. One whose candidate was erased or whose delivery was deleted since still counts |
| `stored_bytes` | The bytes of the content and the candidate files stored at the moment of the request, whatever the month. An asset in several packages counts once. Responses, activity trails, results, and what the database adds to a row are left out |

- Read each month soon after it ends, and keep the answer. It can be read until its first day lies 89 days back, as `2026-11` until the end of 29 January 2027, since the events it is counted by are [kept for 90 days](events.md#how-long-events-are-kept). An earlier month, and one that has not begun, is refused with `invalid_request`, naming `month`.
- To bill by the bytes of a whole month, read them each day.
- Read the use before you [delete the tenant](../kernel.md#deleting-a-tenant), which deletes what it is counted by.

## Suspending and reinstating a tenant

`POST /v1/tenants/<tenant>/suspension` suspends a tenant, and `POST /v1/tenants/<tenant>/reinstatement` reinstates it; each returns the tenant, whose `state` is `suspended` or `active`. Suspending or reinstating a tenant again changes nothing.

```mermaid
stateDiagram-v2
  [*] --> active: POST /v1/tenants
  active --> suspended: POST /v1/tenants/{tenant}/suspension
  suspended --> active: POST /v1/tenants/{tenant}/reinstatement
  active --> deleting: provatia-kernel tenant delete
  suspended --> deleting: provatia-kernel tenant delete
  deleting --> [*]
```

While a tenant is suspended, its data is kept, and requests are answered so:

| Request | Answered with |
|---|---|
| With a valid API credential or candidate session token of the tenant | `403` and `tenant_suspended` |
| With any other secret | `401` and `unauthenticated` |

Every instance refuses the requests it receives after the answer to the suspension; one received before, such as a read that waits for an event, is answered. Once the tenant is reinstated, the same credentials and tokens are accepted. The suspension stops no time and no work asked for before: an attempt whose time ends meanwhile is completed, a delivery closes at its `ends_at`, and an erasure is carried out.

The state is stored on the tenant's database, where each request finds it, and in the tenant directory on `main`, which these endpoints show. When a database fails between the two, the answer is `internal_error` or `temporarily_unavailable`, and the tenant may be shown as `active` while its requests are refused, never as `suspended` while they are accepted. Give the request again, with the same idempotency key or without, to complete it.

No endpoint deletes a tenant; [a command on the host](../kernel.md#deleting-a-tenant) does. Meanwhile its `state` is `deleting`, its requests are answered as a suspended tenant's, and suspending it, reinstating it, or reading its use is refused with `409` and `tenant_deleting`. Then no endpoint knows it.

## Issuing an API credential

`POST /v1/tenants/<tenant>/credentials` issues the tenant an API credential with `scopes`, one or more of the scopes of [Secrets and scopes](conventions.md#secrets-and-scopes), each named once. With `expires_at`, an RFC 3339 time that has not passed, the credential stops authenticating at that time; without it, it authenticates until revoked:

```http
POST /v1/tenants/ten_01m92pkxq2ebc9va3d6mefk9v4/credentials
Content-Type: application/json

{ "scopes": ["content:read", "deliveries:read"], "expires_at": "2027-07-31T23:59:59Z" }
```

The answer is `201 Created`, with `Location: /v1/tenants/<tenant>/credentials/<credential>` and the credential with its `secret`, which no other response holds:

```json
{ "id": "crd_01m92pkxv0e2gsdxbq5m1vj0hw", "scopes": ["content:read", "deliveries:read"], "created_at": "2026-12-05T09:00:02.744105Z", "expires_at": "2027-07-31T23:59:59Z", "revoked_at": null, "secret": "pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_<64 hexadecimal digits>" }
```

A tenant has one client that starts attempts, since whoever holds a second credential with `attempts:write` starts attempts in every delivery of the tenant, those of the other client included. While one is neither revoked nor expired, another is refused with `409` and `another_starts_attempts`, whose `detail` names the first: create a tenant for the new client. To replace the credential of the client there is, add `"even_if_another_starts_attempts": true`, and revoke the old one once the client has the new.

A repeat with an idempotency key returns the credential the first request issued, without its secret, and issues no second one. The credential is committed on the tenant's database before the key is recorded in the tenant directory, so a request answered with `internal_error` or `temporarily_unavailable` may have issued a credential whose secret no response held: listing the tenant's credentials shows it, as does a repeat refused with `another_starts_attempts`, and revoking it ends it. An unknown tenant is answered with `not_found`, and a request is refused with `invalid_request` when:

| Condition | Names |
|---|---|
| `scopes` is missing or empty, names a scope that does not exist, or names one twice | `/scopes` |
| `expires_at` is not an RFC 3339 time, or has passed | `/expires_at` |
| `even_if_another_starts_attempts` is neither `true` nor `false` | `/even_if_another_starts_attempts` |

## Retrieving and listing API credentials

`GET /v1/tenants/<tenant>/credentials/<credential>` returns a credential, and `GET /v1/tenants/<tenant>/credentials` lists the tenant's credentials, revoked and expired ones included, oldest first, a page at a time. Neither holds a secret.

## Revoking an API credential

`POST /v1/tenants/<tenant>/credentials/<credential>/revocation` revokes the credential, which authenticates no request from then on, and returns it with `revoked_at`. Revoking it again keeps the time of the first revocation.
