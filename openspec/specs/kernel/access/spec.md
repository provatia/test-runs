# kernel/access Specification

## Purpose

Defines who may act on what: tenants and their isolation, the operator, API credentials and their scopes, and candidate session tokens.

## Requirements

### Requirement: Tenant isolation
Every resource SHALL belong to exactly one tenant, and no request SHALL read, change, or learn of the existence of a resource belonging to another tenant. Row-level security forced on every table of tenants' data SHALL show a transaction only the rows of the tenant it names, and the role that reads the tenant directory no resource of a tenant.

#### Scenario: Identifier from another tenant
- **WHEN** a client of tenant A requests a delivery that belongs to tenant B
- **THEN** the kernel responds exactly as it does for a delivery that does not exist

#### Scenario: Transaction that names no tenant
- **WHEN** a transaction of the role that serves a tenant names no tenant, and one of the role that reads the tenant directory reads the API credentials of tenants
- **THEN** the first finds no row, and the database refuses the second

### Requirement: API credentials
Each API credential SHALL belong to one tenant, and its secret SHALL be disclosed only in the response that issues it.

#### Scenario: Secret shown once
- **WHEN** an API credential is issued and API credentials are later listed
- **THEN** the issuing response contains the secret and the listing does not

### Requirement: Secrets the kernel compares
The kernel SHALL store the secret of an API credential and a candidate session token only as a digest, from which neither can be read.

#### Scenario: Copy of the database
- **WHEN** someone holds a copy of a database in which an API credential and a candidate session token were issued
- **THEN** no row holds either secret, and each is stored as its SHA-256 digest

### Requirement: Revoked and expired API credentials
An API credential SHALL stop authenticating when it is revoked and, when it has an expiry time, at that time.

#### Scenario: Revoked API credential
- **WHEN** a request is made with a revoked API credential
- **THEN** the kernel refuses it as unauthenticated

#### Scenario: Expired API credential
- **WHEN** a request is made with an API credential 1 second after its expiry time
- **THEN** the kernel refuses it as unauthenticated

### Requirement: Scopes
Each API credential SHALL carry a set of the scopes of "Read scopes" and "Write scopes", and the kernel SHALL refuse, as forbidden and naming the scope required, any operation its scopes do not authorise.

#### Scenario: Missing scope
- **WHEN** an API credential with only `results:read` lists content
- **THEN** the kernel refuses the request as forbidden and names `content:read`

### Requirement: Read scopes
Each read scope SHALL authorise these operations:

| Scope | Operations |
|---|---|
| `content:read` | Retrieving, listing, describing, and exporting content |
| `deliveries:read` | Retrieving and listing deliveries |
| `attempts:read` | Observing attempts, with their PNP documents, and reading activity trails |
| `results:read` | Reading results, with their PNP documents, revisions, role views, and candidate files |
| `events:read` | Reading the event log |

#### Scenario: Activity trail
- **WHEN** an API credential with only `results:read` requests an activity trail
- **THEN** the kernel refuses the request and names `attempts:read`

### Requirement: Write scopes
Each write scope SHALL authorise:

| Scope | Operations |
|---|---|
| `content:write` | Creating, updating, importing, and deleting content |
| `deliveries:write` | Creating, updating, closing, rescoring, and deleting deliveries, and setting an attempt's own review policy |
| `attempts:write` | Starting attempts, issuing and revoking candidate session tokens, suspending, resuming, granting time, terminating, and erasing candidates |
| `results:score` | Supplying external scores |

#### Scenario: Rescoring
- **WHEN** an API credential with only `results:score` rescores a delivery
- **THEN** the kernel refuses the request and names `deliveries:write`

#### Scenario: Revoking candidate session tokens
- **WHEN** an API credential with only `attempts:read` revokes the candidate session tokens of an attempt
- **THEN** the kernel refuses the request and names `attempts:write`

#### Scenario: Review policy of an attempt
- **WHEN** an API credential with only `attempts:write` gives a completed attempt the review policy `responses_and_solutions`
- **THEN** the kernel refuses the request and names `deliveries:write`, and the attempt's review is as before

### Requirement: One client that starts attempts
The kernel SHALL refuse to issue an API credential with `attempts:write` to a tenant that has another with it which is neither revoked nor expired, naming that one, unless the request says that both are wanted. This SHALL hold for the command and for the operator endpoint, and for two requests at once.

#### Scenario: Second client of a tenant
- **WHEN** an operator issues a tenant that has a valid API credential with `attempts:write` another with it
- **THEN** the kernel refuses, naming the first, and issues none

#### Scenario: Credential of a client replaced
- **WHEN** an operator issues the second and says that both are wanted
- **THEN** the kernel issues it, and the first authenticates until it is revoked

#### Scenario: First credential revoked or expired
- **WHEN** an operator issues one with `attempts:write` after the only other with it was revoked or has expired
- **THEN** the kernel issues it

#### Scenario: Client that starts nothing
- **WHEN** an operator issues a credential without `attempts:write` to a tenant that has one with it
- **THEN** the kernel issues it

#### Scenario: Two issued at once
- **WHEN** two requests at once each issue a credential with `attempts:write` to a tenant without one
- **THEN** one is issued, and the other refused, naming it

### Requirement: Candidate session tokens
A candidate session token SHALL authorise only the candidate operations of the single attempt it was issued for, and SHALL grant no access to any other resource or to results beyond the review policy that holds for that attempt (`specs/kernel/review` "Review policy of an attempt").

#### Scenario: Candidate session token used on another attempt
- **WHEN** a candidate session token is used to retrieve a different attempt
- **THEN** the kernel refuses the request

#### Scenario: Candidate session token used on a management endpoint
- **WHEN** a candidate session token is used to list deliveries
- **THEN** the kernel refuses the request

### Requirement: Attempt of a candidate session token
The kernel SHALL return, to a request that carries a candidate session token, the identifier and the state of the attempt it is for, so that a player given only the kernel's address and the candidate session token opens the attempt.

#### Scenario: Player given a candidate session token
- **WHEN** a candidate's browser requests the candidate session with the candidate session token of an attempt
- **THEN** the response carries the attempt's identifier and state

### Requirement: Candidate session token lifetime
A candidate session token SHALL expire 12 hours after it is issued, and SHALL NOT expire sooner for want of requests, since a candidate who reads a long passage, or has lost the connection, sends none. The time limits of the attempt and the end of its delivery bound what the token can change, and a client revokes the token before it expires (`specs/kernel/attempts` "Revoking candidate session tokens").

#### Scenario: Expired candidate session token
- **WHEN** a candidate session token is used 12 hours and 1 second after it was issued
- **THEN** the kernel refuses the request as unauthenticated

### Requirement: Operator endpoints
The kernel SHALL expose operator endpoints to create, list, retrieve, suspend, and reinstate tenants, to read the use of each, and to issue, list, retrieve, and revoke their API credentials.

#### Scenario: Tenant created by a control plane
- **WHEN** a request with the operator credential creates a tenant and issues an API credential for it
- **THEN** that API credential authenticates requests for the new tenant

#### Scenario: Listing tenants
- **WHEN** the operator creates the tenants `Northfield` and `Southfield` and lists tenants
- **THEN** the list holds both, each with its identifier, its name, and the database that holds it

#### Scenario: Retrieving a tenant and an API credential
- **WHEN** the operator creates the tenant `Northfield`, issues it an API credential, and retrieves each
- **THEN** the tenant is returned as its creation answered, and the credential as its issuing answered without its secret

#### Scenario: Reinstating a tenant
- **WHEN** a suspended tenant is reinstated
- **THEN** requests with its API credentials are accepted again

### Requirement: Tenant placement
In an installation with several databases, the request that creates a tenant SHALL name the database that holds it, and the tenant's data SHALL be stored only on that database. A creation that is refused SHALL leave no data of the tenant on that database, and one naming a database the installation does not configure SHALL be refused.

#### Scenario: Tenant created on a named database
- **WHEN** the operator creates a tenant on the database `eu_2` of an installation configured with `main` and `eu_2`, and the tenant creates a delivery
- **THEN** the delivery is stored on `eu_2` and nothing of it on `main` other than the tenant's entry in the directory

#### Scenario: Creation whose directory entry fails
- **WHEN** the operator creates a tenant on the database `eu_2` and the entry in the tenant directory on `main` cannot be written
- **THEN** the request is refused, and `eu_2` holds no row of the tenant

#### Scenario: Database not configured
- **WHEN** the operator creates a tenant on the database `eu_2` of an installation configured with `main` alone
- **THEN** the request is refused, naming the database, and no tenant is created

### Requirement: Operator credential
The operator endpoints SHALL be authorised only by an operator credential that is set by configuration and differs from every API credential, and the operator credential SHALL authorise no other endpoint. It SHALL have 43 characters or more, those of 32 random bytes in base64, and while none is set the kernel SHALL refuse every request to an operator endpoint.

#### Scenario: API credential on an operator endpoint
- **WHEN** an API credential is used to list tenants
- **THEN** the kernel refuses the request

#### Scenario: Operator credential on a management endpoint
- **WHEN** the operator credential is used to list deliveries
- **THEN** the kernel refuses the request

#### Scenario: Short operator credential
- **WHEN** a kernel is started with an operator credential of 42 characters
- **THEN** it exits with status 2 before it serves, naming `PROVATIA_OPERATOR_CREDENTIAL`

#### Scenario: No operator credential
- **WHEN** a kernel configured without an operator credential receives a request to an operator endpoint
- **THEN** it refuses the request as unauthenticated

### Requirement: Use of a tenant
The kernel SHALL return to the operator, for a tenant and a month in UTC, how many attempts of the tenant started in it, previews left out, and how many bytes the tenant's content and candidate files take at the moment of the request, each stored object counted once. The answer SHALL name no candidate, no content, and no delivery.

#### Scenario: Attempts on both sides of a month's end
- **WHEN** a tenant starts 3 attempts and 1 preview on 30 November 2026 and 2 attempts on 1 December, all in UTC, and the operator reads its use of `2026-11`
- **THEN** the answer states 3 attempts

#### Scenario: Start sent three times
- **WHEN** a client sends the start of one attempt three times with the same `Idempotency-Key`
- **THEN** the use of that month states 1 attempt

#### Scenario: Recording in two packages
- **WHEN** a tenant that stores nothing else imports two packages that hold the same recording of 1,000,000 bytes
- **THEN** the recording adds 1,000,000 bytes to its use, and not 2,000,000

### Requirement: Use after an erasure
The erasure of a candidate and the deletion of a delivery SHALL leave the attempts of a month as they were counted, and SHALL lower the stored bytes by those of the files removed.

#### Scenario: Candidate with a file erased
- **WHEN** a candidate with 2 of a month's 5 attempts and a file of 4,000,000 bytes is erased, and the erasure is complete
- **THEN** the use of that month states 5 attempts, and 4,000,000 bytes fewer than before

### Requirement: Months whose use can be read
The kernel SHALL refuse with 422, naming `month`, a month whose first day in UTC lies more than 89 days back, whose events may be gone (`specs/kernel/events` "Events kept for 90 days"), and one that has not begun.

#### Scenario: Month that is too long ago
- **WHEN** the operator reads on 15 December 2026 the use of `2026-08`, and then that of `2026-11`
- **THEN** the kernel refuses the first, naming `month`, and answers the second

### Requirement: Tenant suspension
From the answer to a tenant's suspension on, every kernel instance SHALL refuse every request it receives with the tenant's API credentials, candidate session tokens, or asset URLs as forbidden with the code `tenant_suspended`, a request whose secret is invalid being refused as unauthenticated instead. A request received before, such as one that waits for a change, SHALL be answered as an active tenant's.

#### Scenario: Suspended tenant
- **WHEN** a request to create a delivery is made with an API credential of a suspended tenant
- **THEN** the kernel refuses it with 403 and the code `tenant_suspended`, and no delivery is created

#### Scenario: Suspension seen by another instance
- **WHEN** a tenant is suspended through one kernel instance, and a request with its API credential then reaches another instance
- **THEN** the other instance refuses the request

#### Scenario: Asset URL of a suspended tenant
- **WHEN** an asset URL of a suspended tenant is retrieved within its validity
- **THEN** the kernel refuses the request with 403 and the code `tenant_suspended`

#### Scenario: Candidate of a suspended tenant
- **WHEN** a candidate session token of a suspended tenant is used
- **THEN** the kernel refuses the request with 403 and the code `tenant_suspended`

### Requirement: What a suspension does not stop
The kernel SHALL keep the data of a suspended tenant, and its times and its queued work SHALL go on: its attempts are completed, its deliveries close, and its candidates are erased as an active tenant's.

#### Scenario: Attempt that ends during a suspension
- **WHEN** the end of a delivery passes while its tenant is suspended
- **THEN** its attempt is completed, and the tenant reads the result once it is reinstated

#### Scenario: Data kept through suspension
- **WHEN** a tenant holding two deliveries is suspended and then reinstated
- **THEN** listing its deliveries returns the same two deliveries

### Requirement: Suspension that fails half-way
When a database fails while the kernel suspends or reinstates a tenant, the kernel SHALL show the tenant as suspended only while it refuses the tenant's requests, and SHALL complete the change when the same request is given again, with its idempotency key or without.

#### Scenario: Suspension not recorded in the tenant directory
- **WHEN** a tenant on the database `eu_2` is suspended, and `main` refuses the commit in the tenant directory
- **THEN** the operator's request is answered with 500, and the tenant is shown as `active` while its requests are refused, until the suspension given again shows it as `suspended`

#### Scenario: Reinstatement not recorded on the tenant's database
- **WHEN** the tenant is reinstated, and `eu_2` refuses the commit
- **THEN** the operator's request is answered with 500, and the tenant is shown as `active` while its requests are refused, until the reinstatement given again has them accepted

### Requirement: Tenant deletion
The kernel SHALL delete a tenant at the operator's command line, and through no endpoint, with everything it holds of it: its entry in the tenant directory, API credentials, content, deliveries, attempts, results, events, and objects in the object store. It SHALL refuse, naming how many there are and changing nothing, while a delivery of the tenant is open or an attempt of it is not completed, unless the command says that they are deleted too.

#### Scenario: Tenant deleted
- **WHEN** the operator deletes a tenant whose deliveries are closed and whose attempts are completed, one with a candidate file, on an installation that holds another tenant
- **THEN** no database holds a row of the tenant but the record of its deletion, the object store holds no object of it, its API credential is refused as unauthenticated, and the other tenant's rows and objects are unchanged

#### Scenario: Tenant with an open delivery
- **WHEN** the operator deletes a tenant that has an open delivery
- **THEN** the command fails, saying that 1 delivery is open, and the tenant's API credential is accepted as before

#### Scenario: Delivery created as its tenant is deleted
- **WHEN** the operator deletes a tenant with nothing open while the kernel stores a delivery that a client creates for it
- **THEN** the command waits for the delivery and fails, saying that 1 delivery is open, and the client's request is answered with 201

#### Scenario: Tenant with an open delivery deleted all the same
- **WHEN** the operator deletes that tenant, and the command says that what is open is deleted too
- **THEN** no database holds a row of the tenant but the record of its deletion

### Requirement: Course of a tenant's deletion
From the start of a tenant's deletion the kernel SHALL refuse its requests as those of a suspended tenant, show its state as `deleting`, and refuse to suspend it, to reinstate it, or to read its use. No transaction of the deletion SHALL grow with what the tenant holds. The command given again SHALL complete a deletion that was interrupted, and SHALL change nothing once the tenant is deleted. The log SHALL name the tenant by its identifier alone.

#### Scenario: Deletion interrupted
- **WHEN** the deletion of a tenant with an open delivery stops once some of its rows are deleted, and the operator gives the command again without saying that what is open is deleted too
- **THEN** the tenant is listed as `deleting` in between, reinstating it and reading its use are refused with 409 and the code `tenant_deleting`, and the second command deletes what is left

#### Scenario: Deletion given again
- **WHEN** the operator deletes a tenant that is already deleted
- **THEN** the command succeeds and changes nothing

#### Scenario: Row written during the deletion
- **WHEN** a request accepted before a tenant's deletion began commits a row of it once the deletion has gone through that row's table
- **THEN** the deletion ends with no row of the tenant left but the record of its deletion

#### Scenario: Object written during the deletion
- **WHEN** a request accepted before a tenant's deletion began writes an object of it after the deletion has ended
- **THEN** the first collection that begins 45 minutes or more after the object was written removes it

### Requirement: Reading the API credential of a request
The kernel SHALL return, to a request that carries an API credential and whatever its scopes, that API credential's identifier, tenant, scopes, and expiry, and no secret.

#### Scenario: Client checks its scopes
- **WHEN** a client with an API credential of the tenant `ten_01` that carries `content:read` and `events:read` reads its API credential
- **THEN** the kernel returns the tenant `ten_01` and those two scopes, and the response holds no secret
