# platform/organisations Specification

## Purpose

Defines the organisations of the assessment platform, each bound to one tenant of the kernel: how the operator creates, lists, and removes them, and how the data of one is kept from another.

## Requirements

### Requirement: Built on the public API
The assessment platform SHALL reach the kernel only through the kernel's public HTTP API, with the API credential of the organisation a request concerns.

#### Scenario: Kernel database unreachable from the assessment platform
- **WHEN** the assessment platform runs with no route to the kernel's database or object store and an invigilator admits a candidate
- **THEN** the candidate's attempt starts

### Requirement: Organisation creation
The assessment platform SHALL create an organisation at the operator's command, from a name of 1 to 200 characters and an API credential of the kernel, and SHALL bind the organisation to the tenant of that API credential. It SHALL refuse the command, creating nothing, when the kernel refuses the API credential.

#### Scenario: Organisation created
- **WHEN** the operator creates the organisation "Northfield Examinations Board" with an API credential of the tenant `ten_01`
- **THEN** the command answers with the organisation's identifier, and the organisation is listed with its name and the tenant `ten_01`

#### Scenario: Revoked API credential
- **WHEN** the operator creates an organisation with an API credential the kernel has revoked
- **THEN** the command fails, naming the kernel's refusal, and no organisation is listed

### Requirement: Renaming an organisation
The assessment platform SHALL give an organisation another name at the operator's command, with a record in its audit trail, and SHALL show the new name to its candidates from then on.

#### Scenario: Organisation renamed
- **WHEN** the operator renames the organisation "Northfeild" to "Northfield", and repeats the command
- **THEN** the organisation is listed as "Northfield" with the identifier it had, and its audit trail holds one `organization.rename`

### Requirement: Scopes of an organisation's API credential
The assessment platform SHALL refuse to bind an organisation to an API credential that lacks any of the kernel's scopes `content:read`, `content:write`, `deliveries:read`, `deliveries:write`, `attempts:read`, `attempts:write`, `results:read`, `results:score`, and `events:read`, naming each scope it lacks.

#### Scenario: API credential without two scopes
- **WHEN** the operator creates an organisation with an API credential that carries every scope but `results:score` and `events:read`
- **THEN** the command fails, naming `results:score` and `events:read`, and no organisation is created

### Requirement: One organisation for a tenant
The assessment platform SHALL refuse to create an organisation with an API credential of a tenant another organisation is bound to.

#### Scenario: Second organisation on a tenant
- **WHEN** an organisation is bound to the tenant `ten_01` and the operator creates another with a second API credential of `ten_01`
- **THEN** the command fails, naming the organisation bound to `ten_01`

### Requirement: Organisation isolation
Every staff member, platform credential, candidate record, group, examination, entry, incident, mark, audit record, and event SHALL belong to exactly one organisation, and the assessment platform SHALL answer a request that names a resource of another organisation as it answers one that names no resource. Row-level security forced on every table of these SHALL show a transaction only rows of the organisation it names, and the role that finds an organisation only what finds it and the work due.

#### Scenario: Examination of another organisation
- **WHEN** an administrator of one organisation retrieves, by its identifier, an examination of another organisation
- **THEN** the assessment platform responds with 404, as for an identifier that names no examination

#### Scenario: Listing across organisations
- **WHEN** two organisations each hold 3 candidate records and an invigilator of the first lists candidate records
- **THEN** the 3 candidate records of the first organisation are returned

#### Scenario: Transaction that names no organisation
- **WHEN** a transaction of the role that serves an organisation names no organisation, and one of the role that finds an organisation reads the table of organisations
- **THEN** the first finds no row, and the database refuses the second

#### Scenario: Role that finds an organisation
- **WHEN** a transaction of the role that finds an organisation looks for the staff member of an email address
- **THEN** the database lets it read the address, the organisation, and the identifier of a staff member, and refuses it their name, their password, and their two-step verification secret

### Requirement: Replacing an organisation's API credential
The assessment platform SHALL replace an organisation's API credential at the operator's command, and SHALL refuse one of another tenant or one "Scopes of an organisation's API credential" refuses.

#### Scenario: API credential of the same tenant
- **WHEN** the operator replaces the API credential of an organisation bound to `ten_01` with another API credential of `ten_01`
- **THEN** the assessment platform's next request to the kernel for that organisation carries the new API credential

#### Scenario: API credential of another tenant
- **WHEN** the operator replaces the API credential of an organisation bound to `ten_01` with one of `ten_02`
- **THEN** the command fails and the organisation keeps its API credential

### Requirement: Suspended organisation
While the operator suspends the tenant of an organisation in the kernel (`specs/kernel/access` "Tenant suspension"), the assessment platform SHALL refuse each staff and candidate request that needs the kernel with 403 and the code `organization_suspended`, and SHALL serve the others. Its interfaces SHALL say that the service is suspended and whom to ask, and SHALL NOT tell a candidate why. Once the tenant is reinstated, the requests SHALL be served again, with nothing to be set up anew.

#### Scenario: Staff of a suspended organisation
- **WHEN** the operator suspends an organisation's tenant, and a staff member lists the content of the item bank and the entries of an examination
- **THEN** the first is refused with 403 and `organization_suspended`, and the entries are listed

#### Scenario: Candidate of a suspended organisation
- **WHEN** an admitted candidate presses Start while the organisation is suspended, and again after its reinstatement
- **THEN** the first is refused with 403 and `organization_suspended`, and the second starts the attempt

### Requirement: Attempts during a suspension of the organisation
A suspension of the organisation SHALL leave its attempts open and SHALL NOT stop their time, which the kernel enforces as before (`specs/kernel/candidate-session` "Kernel-enforced time"); a candidate SHALL go on in the same page once the tenant is reinstated.

#### Scenario: Attempt that goes on after a suspension
- **WHEN** a candidate has 20 minutes left in a test, and the operator suspends the organisation's tenant for 5 minutes
- **THEN** the candidate session token is accepted again, and 15 minutes are left

### Requirement: Work of a suspended organisation
What the assessment platform does for a suspended organisation without a request, such as closing an examination or applying the kernel's events, SHALL wait, SHALL be carried out within 5 minutes of the reinstatement, and SHALL count and log no failure while it waits, nor report a lag of the event log.

#### Scenario: Close due while the organisation is suspended
- **WHEN** an examination's last attempt has ended after its `closes_at`, and the operator suspends the organisation's tenant before the close and reinstates it later
- **THEN** the examination stays published while the tenant is suspended, and is closed, with its delivery, within 5 minutes of the reinstatement

#### Scenario: No alarm for a suspended organisation
- **WHEN** an organisation with a close that is due stays suspended for more than a minute
- **THEN** no warning is logged, no failure of queued work is counted, and no lag is exported for the organisation

### Requirement: Organisation removal
The assessment platform SHALL remove an organisation at the operator's command with everything it stores of it, however much that is, and SHALL refuse while one of its examinations is published, unless the command says that those are removed too. The removal SHALL leave in the kernel what it holds of the tenant, until the operator deletes the tenant there (`specs/kernel/access` "Tenant deletion"), and SHALL name the tenant.

#### Scenario: Organisation with a published examination
- **WHEN** the operator removes an organisation that has a published examination
- **THEN** the command fails, naming the examination, and the organisation is unchanged

#### Scenario: Suspended organisation removed
- **WHEN** the operator removes a suspended organisation that has a published examination, and says that published examinations are removed too
- **THEN** the command prints its tenant, and the assessment platform's database holds nothing of the organisation

#### Scenario: Organisation removed
- **WHEN** the operator removes an organisation whose examinations are all closed, on an installation that holds another
- **THEN** the command prints its tenant, its staff members can no longer sign in, no table of the assessment platform's database holds a row of it, the other's rows are unchanged, and the kernel still returns the results of its deliveries

#### Scenario: Large organisation removed
- **WHEN** the operator removes an organisation whose rows take longer to delete than the 30 seconds after which a statement of a request is ended
- **THEN** the command completes, and nothing of the organisation is left
