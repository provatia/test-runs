# lti/registrations Specification

## Purpose

Defines how an operator binds learning platforms and their links to tenants of the kernel, what the tool tells a learning platform of itself, and how registrations are kept apart.

## Requirements

### Requirement: Learning platform registration
The tool SHALL let an operator register a learning platform by its issuer, client identifier, deployment identifiers, key set URL, and authorisation and token endpoints, bound to one Provatia tenant, and SHALL refuse messages from learning platforms that are not registered, and a login whose issuer has several registrations when it names no client identifier.

#### Scenario: Registering a learning platform
- **WHEN** an operator registers a learning platform with its issuer, client identifier, a deployment identifier, key set URL, and endpoints, for a tenant, and the learning platform then sends a login request with that issuer and client identifier
- **THEN** the tool answers by redirecting to the registered authorisation endpoint

#### Scenario: Launch from an unregistered learning platform
- **WHEN** a login request arrives from an issuer and client identifier that are not registered
- **THEN** the tool refuses it

#### Scenario: Login without a client identifier of an issuer registered twice
- **WHEN** a login request names no client identifier, which LTI Core 1.3 section 4.1.3 makes optional ("The new optional parameter client_id specifies the client id for the authorization server that should be used to authorize the subsequent LTI message request"), and its issuer has two registrations
- **THEN** the tool refuses it, saying that the login names no client identifier, and keeps no login

### Requirement: Audience of client assertions
A registration SHALL hold the audience of the client assertions sent to the learning platform when an operator gives one, and the token endpoint SHALL be the audience otherwise, since 1EdTech Security Framework 1.0 section 4.1.1 has the two parties agree on it: "The precise strings to be used as the audience for a given authorization server MUST be configured out of band".

#### Scenario: Audience of a learning platform's own
- **WHEN** an operator registers a learning platform with the audience `https://api.platform.example/token`, and the tool publishes a score to it
- **THEN** the client assertion the tool sends to the token endpoint carries that audience

### Requirement: Endpoints over HTTPS
The commands that register a learning platform and that change a registration SHALL refuse a key set URL, an authorisation endpoint, and a token endpoint that is not an `https` URL, unless its host is a loopback address, from which nothing leaves the machine, since 1EdTech Security Framework 1.0 section 3 requires that both parties "MUST send all requests and responses using Transport Layer Security".

#### Scenario: Token endpoint without TLS
- **WHEN** an operator registers a learning platform with the token endpoint `http://platform.example/token`
- **THEN** the command fails, names the option, and stores no registration

### Requirement: Addresses without a password
The tool SHALL refuse a user name or a password in every address it is given but its database's, since it logs the addresses it calls and gives some to browsers.

#### Scenario: Password in the address of an endpoint
- **WHEN** an operator registers a learning platform whose token endpoint is given as `https://tool:secret@platform.example/token`
- **THEN** the command exits with status 2, and no learning platform is registered

#### Scenario: Password in a URL of a message
- **WHEN** a launch carries the `lineitem` `https://:secret@platform.example/lineitems/7`, and a deep linking request the `deep_link_return_url` `https://tool@platform.example/return`
- **THEN** the tool refuses each

### Requirement: Scopes of a registration's API credential
The commands that register a learning platform and that change a registration's API credential SHALL ask the kernel for the credential, and SHALL refuse one that the kernel does not return with each of `content:read`, `deliveries:read`, `deliveries:write`, `attempts:read`, `attempts:write`, `events:read`, and `results:read`, naming every one it lacks and changing nothing. They SHALL refuse one with any other scope too, saying that it is another client's.

#### Scenario: Credential without a scope the tool uses
- **WHEN** an operator registers a learning platform with an API credential that carries every scope the tool uses but `events:read` and `results:read`
- **THEN** the command fails naming `events:read` and `results:read`, and the learning platform is not registered

#### Scenario: Credential of the assessment platform
- **WHEN** an operator registers a learning platform with an API credential that carries every scope the tool uses, and `content:write` and `results:score` too
- **THEN** the command fails naming these two, says that the credential is another client's and that the tool needs one of a tenant that holds no examinations, and the learning platform is not registered

### Requirement: Registrations listed
A command of the tool's executable SHALL print each registration, as a JSON object on a line, with the number by which the log names it, its issuer, client identifier, tenant, endpoints, audience of client assertions, and deployments, each with the number of links bound in it, and nothing of its API credential.

#### Scenario: Registrations listed
- **WHEN** an operator lists two registrations with the deployments `deployment-1` and `deployment-2` each, and a link is bound in `deployment-1` of the first
- **THEN** the command prints both with their numbers and endpoints, 1 link for that deployment, and 0 for the three others

### Requirement: Changing and removing a registration
Commands of the tool's executable SHALL change a registration's deployment identifiers, key set URL, authorisation and token endpoints, audience of client assertions, and API credential, refusing one of another tenant than the registration's, and SHALL remove a registration with everything the tool stores about its learning platform, refusing its messages afterwards. A deployment that a change leaves out SHALL be deleted with the links bound in it, and printed with their number.

#### Scenario: Registration changed
- **WHEN** an operator changes a registration with deployments `deployment-1` and `deployment-2`, and a link bound in `deployment-1`, to deployments `deployment-2` and `deployment-3`, a new token endpoint, and a new API credential of its tenant
- **THEN** the registration holds the new deployments, token endpoint, and credential, keeps its key set URL, and the command prints that `deployment-1` is deleted with 1 link

#### Scenario: Deployment added
- **WHEN** an operator adds a deployment to a registration that lacked it
- **THEN** a launch from that deployment, refused before the change, is accepted

#### Scenario: Credential of another tenant
- **WHEN** an operator changes a registration's API credential to one of another tenant
- **THEN** the command fails and nothing of the registration changes

#### Scenario: Registration removed
- **WHEN** an operator removes a registration with a bound link, beside another registration
- **THEN** a login request from the learning platform is refused, no table of the tool's database holds a row of the registration, and the other's rows are unchanged

#### Scenario: Registration with many attempts removed
- **WHEN** an operator removes a registration whose rows take longer to delete than the 30 seconds after which a statement of a request is ended
- **THEN** the command completes, and nothing of the registration is left

### Requirement: Binding a resource link by command
The tool SHALL let an operator bind a resource link, named by its learning platform, deployment, and resource link identifier, to a delivery of the learning platform's tenant, with an attempt limit when the operator gives one, through a command of its executable, SHALL refuse a deployment the registration does not name and a delivery the tenant does not have, and SHALL replace the delivery of a link bound again, keeping its attempt limit unless the operator gives one.

#### Scenario: Link bound by command
- **WHEN** an operator binds resource link `200d101f` of deployment `deployment-1` to delivery `dlv_01` of the learning platform's tenant, and a learner then launches that link
- **THEN** the tool starts the learner's attempt in delivery `dlv_01`

#### Scenario: Delivery the tenant does not have
- **WHEN** an operator binds a resource link to a delivery identifier the learning platform's tenant does not have
- **THEN** the command fails naming the delivery and binds nothing

#### Scenario: Link of a deployment that is not registered
- **WHEN** an operator binds a resource link of a deployment that the learning platform's registration does not name
- **THEN** the command exits with status 2, says that the deployment is not registered, and binds nothing

#### Scenario: Link bound again
- **WHEN** an operator binds a link bound to delivery `dlv_01` to delivery `dlv_02`
- **THEN** a later launch of the link starts its attempt in delivery `dlv_02`

#### Scenario: Attempt limit kept when bound again
- **WHEN** an operator binds a link with an attempt limit of 2, then binds it again to another delivery without an attempt limit
- **THEN** the link's attempt limit is 2

### Requirement: Tool configuration for learning platforms
The tool SHALL publish its public key set, and a configuration document stating its login initiation URL, redirect URL, target link URL, and key set URL.

#### Scenario: Learning platform fetches the key set
- **WHEN** a learning platform requests the tool's key set URL
- **THEN** it receives the tool's current public keys

#### Scenario: Configuration document
- **WHEN** a learning platform's administrator requests the configuration document of a tool published at `https://lti.example/`
- **THEN** it states `https://lti.example/login` as the login initiation URL, `https://lti.example/launch` as the redirect and target link URL, and `https://lti.example/jwks` as the key set URL

### Requirement: Registration isolation
The tool SHALL keep in its database each registration's data under row-level security forced on every table that holds it, so that a transaction reads and writes only the rows of the registration it acts for, and, of the attempts and their line items, the rows of that registration's tenant, since two registrations of one tenant share a learner's attempts.

#### Scenario: Transaction of another registration
- **WHEN** a transaction acts for a registration of another tenant than a registration with rows in every table of a registration's data
- **THEN** it reads none of those rows, and its own registration and deployment

### Requirement: Transactions before a registration is known
A transaction that names no registration SHALL read none of the registrations' rows, and the transactions that look a registration up before it is known SHALL NOT read its API credential.

#### Scenario: Transaction naming no registration
- **WHEN** a transaction of the tool names no registration, and a registration has rows in every table of a registration's data
- **THEN** the transaction reads none of them

#### Scenario: Lookup of a registration
- **WHEN** the transaction that finds a registration by its issuer reads the registration's API credential
- **THEN** the database refuses it
