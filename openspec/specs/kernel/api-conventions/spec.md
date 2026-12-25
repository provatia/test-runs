# kernel/api-conventions Specification

## Purpose

Defines what the kernel's HTTP API states beside the rules of both APIs (`specs/services/api-conventions`): its kinds of endpoint, the length of a text, and the client libraries built on it.

## Requirements

### Requirement: Kinds of endpoint
Every endpoint of the HTTP API SHALL be of one of three kinds, each accepting only its own credential: a management endpoint, an API credential; a candidate endpoint, a candidate session token; an operator endpoint, the operator credential. The exceptions are the asset route, authorised by the signed grant in its path, and the published API description and the health endpoints, `/health/live` and `/health/ready` of `specs/services/operations` "Health reporting", which need none.

#### Scenario: Credential of each endpoint in the description
- **WHEN** the security requirement of every operation in the published API description is read
- **THEN** each operation other than the asset route and the description itself names exactly one of the API credential, the candidate session token, and the operator credential, and neither `/health/live` nor `/health/ready` is described

### Requirement: Length of a text
The kernel SHALL refuse with 422 and the code `invalid_request`, naming the member, a text of a request that names or identifies something, such as a title, a candidate identifier, an environment identifier, a save identifier, or a scorer identifier, when it is empty or longer than 255 characters.

#### Scenario: Candidate identifier of 256 characters
- **WHEN** a client starts an attempt for a candidate identifier of 256 characters
- **THEN** the kernel responds with 422, naming `/candidate`, and starts no attempt

### Requirement: Client libraries
Provatia SHALL provide a TypeScript client library of every candidate endpoint and a Rust client library of the management endpoints the LTI tool uses: listing tests and retrieving a test's latest version, describing a test version, listing, retrieving, and creating deliveries, listing a delivery's attempts by candidate, starting attempts and issuing candidate session tokens, and reading the event log and results. Both SHALL conform to the API description and report a refusal by its `code`.

#### Scenario: Attempt started through the Rust client library
- **WHEN** a launch tool starts an attempt of a delivery for the candidate `candidate-7f3a` through the Rust client library
- **THEN** the library returns the attempt's identifier and its candidate session token as the kernel's response carries them

#### Scenario: Refusal reported by the TypeScript client library
- **WHEN** a candidate's save sent through the TypeScript client library states an item session revision that is no longer current
- **THEN** the library reports the refusal with the code `stale_revision`

### Requirement: Errors of the Rust client library
An error of the Rust client library SHALL hold no candidate identifier, since a service logs it.

#### Scenario: Attempts of a candidate while the kernel cannot be reached
- **WHEN** a launch tool lists the attempts of the candidate `candidate-7f3a` through the Rust client library, and the kernel cannot be reached
- **THEN** the error the library returns does not hold `candidate-7f3a`
