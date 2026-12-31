# lti/messages Specification

## Purpose

Defines how the LTI tool trusts a message of a learning platform and signs its own: the login and the browser it is bound to, the validation of an ID token, the learning platform's key sets, and the tool's signing keys.

## Requirements

### Requirement: Launch validation
The tool SHALL implement the LTI 1.3 third-party-initiated OpenID Connect login and SHALL accept a launch only when its ID token has a valid signature from the learning platform's key set; the registered issuer, audience, and deployment; an `exp` claim at most 60 seconds past, within the leeway for clock skew of "a few minutes" that 1EdTech Security Framework 1.0 section 5.1.2 allows; and the state and nonce the tool issued, each nonce accepted once.

#### Scenario: Valid launch
- **WHEN** the learning platform registered with issuer `https://platform.example`, client identifier `provatia-tool`, and deployment `deployment-1` sends a launch whose ID token it signed with a key of its key set, carrying that issuer, audience, and deployment, an `exp` 5 minutes ahead, and the nonce of the state the tool issued
- **THEN** the tool accepts the launch

#### Scenario: Signature by another key
- **WHEN** an ID token is signed with a key that is not in the learning platform's key set, even after the key set is fetched again
- **THEN** the tool refuses the launch

#### Scenario: Wrong issuer
- **WHEN** an ID token's issuer is `https://other.example` and the state was issued for `https://platform.example`
- **THEN** the tool refuses the launch

#### Scenario: Unregistered deployment
- **WHEN** an ID token names deployment `deployment-2` and the learning platform is registered with `deployment-1` only
- **THEN** the tool refuses the launch

#### Scenario: ID token expired within the leeway
- **WHEN** a launch arrives 30 seconds after its ID token's `exp`
- **THEN** the tool accepts the launch

#### Scenario: Expired ID token
- **WHEN** a launch arrives 61 seconds after its ID token's `exp`
- **THEN** the tool refuses the launch

#### Scenario: Unknown state
- **WHEN** a launch carries a state the tool did not issue
- **THEN** the tool refuses the launch

#### Scenario: Wrong nonce
- **WHEN** an ID token carries a nonce other than the one the tool issued with the launch's state
- **THEN** the tool refuses the launch

#### Scenario: Replayed launch
- **WHEN** a launch is submitted a second time with the same ID token
- **THEN** the tool refuses it

#### Scenario: Wrong audience
- **WHEN** an ID token's audience is not the registered client identifier
- **THEN** the tool refuses the launch

### Requirement: Time of issue of an ID token
The tool SHALL refuse a launch whose ID token has no `iat` claim that is a number, as 1EdTech Security Framework 1.0 section 5.1.2 requires ("REQUIRED. Time at which the Issuer generated the JWT. Its value is a JSON number"), or one more than 60 seconds ahead, the leeway of "Launch validation". Section 5.1.3 leaves the range to the tool: "The Tool MAY define its own acceptable time range".

#### Scenario: ID token without a time of issue
- **WHEN** an ID token has no `iat` claim, or one that is a string of digits
- **THEN** the tool refuses the launch

#### Scenario: ID token issued ahead within the leeway
- **WHEN** a launch arrives 30 seconds before its ID token's `iat`
- **THEN** the tool accepts the launch

#### Scenario: ID token issued ahead of its launch
- **WHEN** a launch arrives 90 seconds before its ID token's `iat`
- **THEN** the tool refuses the launch

### Requirement: Challenge of a refused launch
A launch refused with 401 SHALL carry in `WWW-Authenticate` the challenge `Bearer realm="id_token"` (RFC 9110, section 15.5.2), for which a browser opens no dialog.

#### Scenario: Launch refused for its state
- **WHEN** a launch arrives with a state the tool never issued
- **THEN** the tool responds with 401 and the challenge `Bearer realm="id_token"`

### Requirement: Launch bound to its browser
At a login initiation, the tool SHALL bind the login's state to the browser through a cookie and, when `lti_storage_target` names a frame of the learning platform, through that frame's postMessage storage as well, since a browser may refuse a framed tool's cookies, and a new tab has no such frame. It SHALL go on with a login whose storage does not answer, and SHALL refuse a launch posted with neither the cookie of its state nor, by the tool's own page, the state the storage held.

#### Scenario: Launch posted from another browser
- **WHEN** a launch is posted with a valid state and ID token but without the cookie the tool set for that state
- **THEN** the tool refuses the launch with 401 and keeps the login waiting

#### Scenario: Launch in a tab of its own
- **WHEN** a login initiation names the storage frame `_parent`, and the launch is opened in a tab that no page of the learning platform frames or opened
- **THEN** the tool accepts the launch by the cookie of the login's state

#### Scenario: Launch through postMessage storage
- **WHEN** a login initiation names the storage frame `_parent`, and the browser of the launch holds no cookie of the tool
- **THEN** the tool's page stores the login's state in that frame with `lti.put_data`, its page at the launch reads it back with `lti.get_data`, and the tool accepts the launch

#### Scenario: State held nowhere
- **WHEN** a login initiation names the storage frame `_parent`, and the launch is opened in a tab that no page frames or opened, by a browser that holds no cookie of the tool
- **THEN** the page says that the browser holds no record of the launch, and what to do next

#### Scenario: Stored state posted from another site
- **WHEN** a launch of a login bound through postMessage storage is posted by a page of another site, with the login's state as the value read from the storage
- **THEN** the tool refuses the launch with 401 and keeps the login waiting

### Requirement: Cookie of a login's state
Over HTTPS, the cookie that binds a login's state to the browser SHALL have a name that begins with `__Host-`, and the attributes `Secure`, `HttpOnly`, `SameSite=None`, and `Path=/`, and no `Domain`, so that no other host of the tool's domain can set it and have a learner answer in another person's attempt (OWASP ASVS 5.0, requirement 3.3.3).

#### Scenario: Cookie of another host of the domain
- **WHEN** a launch at `https://lti.example` is posted with a cookie that names its login's state without the prefix `__Host-`, as another host under `example` can set one
- **THEN** the tool does not take the cookie as its own

### Requirement: Origin of a storage frame
The tool's pages SHALL send what they keep in a storage frame, and what they ask of it, to the origin of the learning platform's authorisation URL alone, and SHALL take an answer from that origin alone (LTI postMessage Storage, section 1.1.1.1), so that a page of another site that frames a login learns nothing of it.

#### Scenario: Login framed by another site
- **WHEN** a page of another origin frames a login initiation that names the storage frame `_parent`
- **THEN** no message of the tool reaches that page, and the login goes on

### Requirement: Name of a storage frame
The tool SHALL refuse a login initiation that names a storage frame of more than 255 bytes, since it keeps the name with the login, and 100,000 waiting logins of a learning platform then take at most 60 MB.

#### Scenario: Storage frame of a long name
- **WHEN** a login initiation names a storage frame of 256 bytes, and another one of 255 bytes
- **THEN** the tool refuses the first and keeps no login for it, and keeps the second's login

### Requirement: Waiting logins are bounded
The tool SHALL keep a begun login for 10 minutes, time for the learning platform, as identity provider (1EdTech Security Framework 1.0 section 5.1.1), to have its user sign in; SHALL hold at most 100,000 waiting logins per learning platform, more than the 90,000 attempts the reference environment of `specs/kernel/performance` starts in 10 minutes at its budgeted rate; and while that many wait SHALL refuse a further login initiation with 503 and `Retry-After: 600`, the login lifetime in seconds.

#### Scenario: Login completed late
- **WHEN** a launch arrives 11 minutes after the login initiation it answers
- **THEN** the tool refuses the launch

#### Scenario: Too many logins waiting
- **WHEN** 100,000 logins of a learning platform are waiting and it sends another login initiation
- **THEN** the tool answers 503 with `Retry-After: 600` and keeps no new login

### Requirement: Launch request size
The tool SHALL refuse with 413 a request to its login initiation or launch endpoint whose body exceeds 64 KiB, which bounds the memory a request takes before it is validated.

#### Scenario: Oversized launch request
- **WHEN** a launch is posted with a body of 65 KiB
- **THEN** the tool answers 413 and validates nothing

### Requirement: Null characters
The tool SHALL refuse with 400 a request whose address or form holds the control character U+0000, which its database takes in no text, so that nobody can have it log a failure of its own.

#### Scenario: Null character from a stranger
- **WHEN** a login initiation names an issuer that holds U+0000, a launch a state, and the address of a picker or of a choice an identifier
- **THEN** the tool answers each with 400, and logs no `error`

### Requirement: Length of the identifiers of a launch
The tool SHALL refuse a launch whose subject claim or resource link identifier is longer than 255 bytes, since LTI Core 1.3 sections 5.3.6 and 5.3.5 let neither "exceed 255 ASCII characters", or whose `lineitem` is longer than 2,048 bytes, so that the database can hold every score that waits, by its line item and user, and none stops those after it.

#### Scenario: Identifiers beyond their length
- **WHEN** a launch carries a subject claim of 256 bytes, another a resource link identifier of 256 bytes, and a third a `lineitem` of 2,049 bytes
- **THEN** the tool refuses each

#### Scenario: Identifiers of the longest length
- **WHEN** a launch carries a subject claim and a resource link identifier of 255 bytes each, and a `lineitem` of 2,048 bytes, and its attempt is completed
- **THEN** the tool accepts the launch, and the score waits to be published

### Requirement: URLs of a message over HTTPS
The tool SHALL refuse a launch whose `lineitem`, and a deep linking request whose `deep_link_return_url`, is not an `https` URL, but for a URL "Endpoints over HTTPS" in `specs/lti/registrations` allows on a loopback address, since the first receives the access token and the learner's score, and LTI Core 1.3 section 3 requires that "implementers MUST use HTTPS for all URLs to resources included in messages and services".

#### Scenario: Line item over plain HTTP
- **WHEN** an ID token's Assignment and Grade Services claim carries the `lineitem` `http://platform.example/lineitems/7`
- **THEN** the tool refuses the launch

#### Scenario: Return URL over plain HTTP
- **WHEN** a deep linking request carries the `deep_link_return_url` `http://platform.example/return`
- **THEN** the tool refuses it

### Requirement: Line item of a launch
The tool SHALL refuse a launch whose Assignment and Grade Services claim carries a `lineitem` that is not a URL with a path, since Assignment and Grade Services 2.0 section 3.4.1 requires the score service endpoint to be "the line item resource URL with the path appended with '/scores'".

#### Scenario: Line item without a path
- **WHEN** an ID token's Assignment and Grade Services claim carries the `lineitem` `urn:lineitem:7`
- **THEN** the tool refuses the launch

### Requirement: Learning platform key sets
The tool SHALL keep a learning platform's key set for the `max-age` its response gives (1EdTech Security Framework 1.0 section 6.3), raised to 30 seconds, the interval "Key set fetches" sets between fetches, or lowered to 24 hours, so that a key the learning platform has withdrawn is trusted for at most a day; and SHALL keep it for 10 minutes, a chosen period, when the response gives no `max-age`.

#### Scenario: Key set kept for its max-age
- **WHEN** a key set was fetched with `Cache-Control: max-age=3600` and a launch arrives 30 minutes later with an ID token signed by a key of that set
- **THEN** the tool accepts the launch without fetching the key set

#### Scenario: Short max-age
- **WHEN** a key set was fetched with `Cache-Control: max-age=5` and a launch arrives 20 seconds later with an ID token signed by a key of that set
- **THEN** the tool accepts the launch without fetching the key set

#### Scenario: Long max-age
- **WHEN** a key set was fetched with `Cache-Control: max-age=604800` and a launch arrives 25 hours later
- **THEN** the tool fetches the key set again before validating the launch

#### Scenario: Key set without a max-age
- **WHEN** a key set was fetched without a `max-age` and a launch arrives 11 minutes later
- **THEN** the tool fetches the key set again before validating the launch

### Requirement: Key set fetches
The tool SHALL fetch a learning platform's key set again when an ID token is signed by a key the kept set lacks, and SHALL NOT fetch it within 30 seconds of its last fetch, successful or not, so that launches signed by unknown keys cause at most 2 fetches a minute, refusing meanwhile a launch that needs the fetch.

#### Scenario: Key the kept set lacks
- **WHEN** a launch arrives, 1 minute after the last fetch, with an ID token signed by a key absent from the kept key set
- **THEN** the tool fetches the key set again and accepts the launch signed by the new key

#### Scenario: Unknown key within 30 seconds of a fetch
- **WHEN** a launch arrives 10 seconds after a fetch with an ID token signed by a key the fetched set lacks
- **THEN** the tool refuses the launch without fetching the key set

### Requirement: Signing key rotation
The tool SHALL rotate its signing key when an operator runs the command of its executable that stores a new key, SHALL publish the new key in its key set once the command completes, and SHALL sign every message with the new key on every instance from 1 minute after. It SHALL send its key set with the `Cache-Control` directive `max-age=30` (RFC 9111 section 5.2.2.1), so that a learning platform that keeps the key set that long fetches the new key before it signs.

#### Scenario: Message signed after rotation
- **WHEN** an operator rotates the signing key and the tool signs a deep linking response 2 minutes later
- **THEN** the response's `kid` header names the new key, which the tool's published key set holds

#### Scenario: Key set lifetime
- **WHEN** a learning platform requests the tool's key set
- **THEN** the response carries `Cache-Control: max-age=30`

### Requirement: Previous signing key
The tool SHALL publish its previous signing key for 10 minutes after a rotation and then withdraw it, the overlap 1EdTech Security Framework 1.0 section 6.4 recommends without giving a duration: the 10 minutes, chosen, hold the 1 minute "Signing key rotation" allows before every instance signs with the new key, the 5 minutes of "Signed message lifetime", and 4 minutes of the leeway for clock skew that section 5.2.2 lets a learning platform allow.

#### Scenario: Message signed before rotation
- **WHEN** a learning platform validates, 9 minutes after a rotation, a deep linking response that the previous key signed within the minute after it
- **THEN** the key is still present in the tool's published key set

#### Scenario: Previous key withdrawn
- **WHEN** a learning platform requests the tool's key set 11 minutes after a rotation
- **THEN** the key set holds the current key and not the previous one

### Requirement: Signed message lifetime
Every message the tool signs, a deep linking response or a client assertion for an access token, SHALL expire 5 minutes after it is signed, the expiry 1EdTech Security Framework 1.0 section 4.1.1 gives as typical for a client assertion.

#### Scenario: Client assertion
- **WHEN** the tool signs a client assertion to obtain an access token
- **THEN** the assertion's `exp` claim is 5 minutes after its `iat` claim

#### Scenario: Deep linking response
- **WHEN** the tool signs a deep linking response
- **THEN** the response's `exp` claim is 5 minutes after its `iat` claim
