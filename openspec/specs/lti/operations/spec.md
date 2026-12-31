# lti/operations Specification

## Purpose

Defines how the LTI tool is run beside what every service does (`specs/services/operations`, `specs/services/secrets`): what it is built on, its readiness, what its logs and telemetry hold, and the loss of its key.

## Requirements

### Requirement: Built on the public API
The tool SHALL reach the kernel only through the public HTTP API, including its event log, authenticated with an API credential of the tenant.

#### Scenario: Requests made by the tool
- **WHEN** the tool handles a deep linking request, a learner launch, and a score publication
- **THEN** every request it made to the kernel was to a documented public endpoint with its API credential

### Requirement: Requests sent to the kernel again
Where the kernel answers with 503, or its answer is lost on its way, the tool SHALL send the request again as the assessment platform does ("Requests the kernel is too busy for" and "Kernel's answer lost on its way" in `specs/platform/api-conventions`), before it refuses a launch or a choice, or holds a score back.

#### Scenario: Kernel busy for a moment
- **WHEN** an instructor launches a link, and the kernel answers the tool's first request with 503 and the next with the delivery
- **THEN** the page shows the delivery's title

### Requirement: Player bundle
The tool SHALL read the hash sources of the player bundle, which the content security policy of the player's page names, once when it starts, and SHALL NOT start without them, so that no attempt starts for a page that cannot be shown.

#### Scenario: Directory without the player bundle
- **WHEN** an operator starts the tool with a player directory that holds no `frame-script-hashes.json`
- **THEN** it exits with status 2, and names the file

### Requirement: Readiness of the tool
Beside its database, an instance of the tool SHALL be ready ("Health reporting" in `specs/services/operations`) only when it reads the key it signs with.

#### Scenario: Signing key that cannot be read
- **WHEN** the tool's database answers and holds no signing key that the instance can read
- **THEN** `/health/ready` answers 503 and `/health/live` still answers 200

### Requirement: Metrics of the tool
The tool SHALL export its launches and score publications by outcome, and the age of the oldest score waiting to be published, 0 when none waits, which it SHALL read only while it exports.

#### Scenario: Telemetry exported
- **WHEN** the tool exports to a collector, a learner's launch is validated, another is posted by a browser that does not hold the state of its login, and a waiting score's publication fails
- **THEN** the collector receives the first launch counted as `accepted` and the second as `state_mismatch`, the publication counted as retried, the duration of the request to `/launch`, and the age of the score waiting

#### Scenario: Tool without a collector
- **WHEN** the tool runs with no OpenTelemetry endpoint configured
- **THEN** it reads nothing of the scores waiting in its database

### Requirement: Log contents
The tool's log SHALL NOT contain an ID token, an access token, a client assertion, a candidate session token, an API credential, a subject claim, or a name or email claim.

#### Scenario: Launch and publication logged
- **WHEN** a learner with subject claim `a6d5c443` launches, completes an attempt whose score is published, and the tool logs each step at every level
- **THEN** no log record contains the ID token, the access token, the client assertion, the candidate session token, the tenant's API credential, or `a6d5c443`

#### Scenario: Subject claim of the wrong type
- **WHEN** a launch's ID token carries the subject claim as the number `73510294`
- **THEN** the tool refuses the launch, and the reason it logs does not contain `73510294`

### Requirement: Reason of a refused launch
The tool SHALL log why it refuses a launch with 401, which its page leaves out, since the reason tells an operator what to correct and a stranger what to forge.

#### Scenario: Browser that keeps no cookie of the tool
- **WHEN** a launch is posted by a browser that does not hold the cookie of its login's state
- **THEN** the tool refuses it, and logs, with the learning platform's issuer, that the browser does not hold the state of the login

### Requirement: Level of a failure
The tool SHALL log as a `warning` a failure that passes by itself or that a metric counts, such as a score that is retried or a database without a free connection, and as an `error` any other, such as an event log that cannot be read, and a fault of its own, which it answers with 500. An error that comes back then tells an operator of what no alarm of a metric does.

#### Scenario: Key set that cannot be fetched
- **WHEN** a learner launches from a learning platform whose key set is answered with 404
- **THEN** the tool answers 502, and logs a warning that names the learning platform

#### Scenario: Database without a free connection
- **WHEN** a launch waits in vain for a free connection to the tool's database, and another meets a fault of the tool
- **THEN** the tool logs a warning of the first and an error of the second

### Requirement: Loss of the key
The tool SHALL record, at the operator's command `provatia-lti-tool replace-lost-key`, the key of `PROVATIA_LTI_SECRET_KEY` in the place of one that is lost, SHALL print how many signing keys went with that one, and SHALL then start with the new key and a new signing key. A learning platform SHALL be served again, with its links and attempts, once its registration is given a new API credential.

#### Scenario: Tool that goes on under another key
- **WHEN** an operator who has lost the key records another, starts the tool, and gives a registration a new API credential
- **THEN** the command prints that 1 signing key is deleted, the tool serves with a new one, and the registration's logins, refused before its credential was given, are sent to its learning platform
