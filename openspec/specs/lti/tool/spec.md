# lti/tool Specification

## Purpose

Defines the LTI 1.3 tool that connects learning platforms to the kernel: registration, launch, deep linking, and returning scores to the learning platform's gradebook.

## Requirements

### Requirement: Built on the public API
The tool SHALL reach the kernel only through the public HTTP API, including its event log, authenticated with an API credential of the tenant.

#### Scenario: Requests made by the tool
- **WHEN** the tool handles a deep linking request, a learner launch, and a score publication
- **THEN** every request it made to the kernel was to a documented public endpoint with its API credential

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

### Requirement: Addresses kept from other sites
A page of the tool SHALL carry `Referrer-Policy: strict-origin`, and every other response `Referrer-Policy: same-origin`, so that a browser names to no other site an address of the tool, which may hold a user's login hint (OWASP ASVS 5.0, requirement 3.4.5). A page names the tool's origin, since under `same-origin` a browser posts a deep linking response with `Origin: null`, which a learning platform may refuse.

#### Scenario: Page and answer opened in a browser
- **WHEN** a login request arrives from an issuer that is not registered, and a browser opens the key set
- **THEN** the page that refuses the login carries `Referrer-Policy: strict-origin`, and the key set `Referrer-Policy: same-origin`

### Requirement: Answers a browser does not run
A response of the tool that is no page SHALL carry `Content-Security-Policy: default-src 'none'; base-uri 'none'; frame-ancestors 'none'; sandbox`, so that a browser that opens it runs nothing of it and shows it in no frame (OWASP ASVS 5.0.0, requirements 3.4.3 and 3.4.6).

#### Scenario: Key set opened in a browser
- **WHEN** a browser opens the tool's key set
- **THEN** the response carries that policy

### Requirement: Changing and removing a registration
Through commands of its executable, the tool SHALL let an operator change a registration's deployment identifiers, key set URL, authorisation and token endpoints, audience of client assertions, and API credential, refusing an API credential of another tenant than the registration's and deleting the resource links of a deployment the change leaves out, and remove a registration, deleting everything the tool stores about the learning platform and refusing its messages afterwards.

#### Scenario: Registration changed
- **WHEN** an operator changes a registration with deployments `deployment-1` and `deployment-2`, and a link bound in `deployment-1`, to deployments `deployment-2` and `deployment-3`, a new token endpoint, and a new API credential of its tenant
- **THEN** the registration holds the new deployments, token endpoint, and credential, keeps its key set URL, and the link is deleted

#### Scenario: Deployment added
- **WHEN** an operator adds a deployment to a registration that lacked it
- **THEN** a launch from that deployment, refused before the change, is accepted

#### Scenario: Credential of another tenant
- **WHEN** an operator changes a registration's API credential to one of another tenant
- **THEN** the command fails and nothing of the registration changes

#### Scenario: Registration removed
- **WHEN** an operator removes a registration with a bound link
- **THEN** a login request from the learning platform is refused, and the tool holds none of its deployments, links, or waiting logins

### Requirement: Binding a resource link by command
The tool SHALL let an operator bind a resource link, named by its learning platform, deployment, and resource link identifier, to a delivery of the learning platform's tenant, with an attempt limit when the operator gives one, through a command of its executable, SHALL refuse a delivery the tenant does not have, and SHALL replace the delivery of a link bound again, keeping its attempt limit unless the operator gives one.

#### Scenario: Link bound by command
- **WHEN** an operator binds resource link `200d101f` of deployment `deployment-1` to delivery `dlv_01` of the learning platform's tenant, and a learner then launches that link
- **THEN** the tool starts the learner's attempt in delivery `dlv_01`

#### Scenario: Delivery the tenant does not have
- **WHEN** an operator binds a resource link to a delivery identifier the learning platform's tenant does not have
- **THEN** the command fails naming the delivery and binds nothing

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
- **WHEN** a learning platform validates, 1 minute after a rotation, a deep linking response signed before it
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

### Requirement: Challenge of a refused launch
A launch refused with 401 SHALL carry in `WWW-Authenticate` the challenge `Bearer realm="id_token"` (RFC 9110, section 15.5.2), for which a browser opens no dialog.

#### Scenario: Launch refused for its state
- **WHEN** a launch arrives with a state the tool never issued
- **THEN** the tool responds with 401 and the challenge `Bearer realm="id_token"`

### Requirement: Line item of a launch
The tool SHALL refuse a launch whose Assignment and Grade Services claim carries a `lineitem` that is not a URL with a path, since Assignment and Grade Services 2.0 section 3.4.1 requires the score service endpoint to be "the line item resource URL with the path appended with '/scores'".

#### Scenario: Line item without a path
- **WHEN** an ID token's Assignment and Grade Services claim carries the `lineitem` `urn:lineitem:7`
- **THEN** the tool refuses the launch

### Requirement: URLs of a message over HTTPS
The tool SHALL refuse a launch whose `lineitem`, and a deep linking request whose `deep_link_return_url`, is not an `https` URL, but for a URL "Endpoints over HTTPS" allows on a loopback address, since the first receives the access token and the learner's score, and LTI Core 1.3 section 3 requires that "implementers MUST use HTTPS for all URLs to resources included in messages and services".

#### Scenario: Line item over plain HTTP
- **WHEN** an ID token's Assignment and Grade Services claim carries the `lineitem` `http://platform.example/lineitems/7`
- **THEN** the tool refuses the launch

#### Scenario: Return URL over plain HTTP
- **WHEN** a deep linking request carries the `deep_link_return_url` `http://platform.example/return`
- **THEN** the tool refuses it

### Requirement: Length of the identifiers of a launch
The tool SHALL refuse a launch whose subject claim or resource link identifier is longer than 255 bytes, since LTI Core 1.3 sections 5.3.6 and 5.3.5 let neither "exceed 255 ASCII characters", or whose `lineitem` is longer than 2,048 bytes, so that the database can hold every score that waits, by its line item and user, and none stops those after it.

#### Scenario: Identifiers beyond their length
- **WHEN** a launch carries a subject claim of 256 bytes, another a resource link identifier of 256 bytes, and a third a `lineitem` of 2,049 bytes
- **THEN** the tool refuses each

#### Scenario: Identifiers of the longest length
- **WHEN** a launch carries a subject claim and a resource link identifier of 255 bytes each, and a `lineitem` of 2,048 bytes, and its attempt is completed
- **THEN** the tool accepts the launch, and the score waits to be published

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

#### Scenario: Stored state posted from another site
- **WHEN** a launch of a login bound through postMessage storage is posted by a page of another site, with the login's state as the value read from the storage
- **THEN** the tool refuses the launch with 401 and keeps the login waiting

### Requirement: Cookie of a login's state
Over HTTPS, the cookie that binds a login's state to the browser SHALL have a name that begins with `__Host-`, and the attributes `Secure`, `HttpOnly`, `SameSite=None`, and `Path=/`, and no `Domain`, so that no other host of the tool's domain can set it and have a learner answer in another person's attempt (OWASP ASVS 5.0, requirement 3.3.3).

#### Scenario: Cookie of another host of the domain
- **WHEN** a launch at `https://lti.example` is posted with a cookie that names its login's state without the prefix `__Host-`, as another host under `example` can set one
- **THEN** the tool does not take the cookie as its own

### Requirement: Name of a storage frame
The tool SHALL refuse a login initiation that names a storage frame of more than 255 bytes, since it keeps the name with the login, and 100,000 waiting logins of a learning platform then take at most 60 MB.

#### Scenario: Storage frame of a long name
- **WHEN** a login initiation names a storage frame of 256 bytes, and another one of 255 bytes
- **THEN** the tool refuses the first and keeps no login for it, and keeps the second's login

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

### Requirement: Bounded requests
Every request the tool makes to the kernel or a learning platform SHALL fail when no connection is made within 10 seconds, or when its response is not read within 30 seconds of sending, beyond the wait a waiting read of the event log asks for.

#### Scenario: Key set URL that never answers
- **WHEN** a launch needs a key set whose URL accepts the connection and never answers
- **THEN** the tool refuses the launch 30 seconds after sending the request for the key set

#### Scenario: Score service that accepts no connection
- **WHEN** the learning platform's score service accepts no connection
- **THEN** the request to the score service fails 10 seconds after the tool began to connect, and the score stays waiting

### Requirement: Redirects not followed
The tool SHALL follow no redirect that the kernel or a learning platform answers a request with, and SHALL treat it as a failure, since the addresses an operator registered are the ones trusted with an access token and a score, and a browser's rule turns a redirected `POST` into a `GET`, whose answer says nothing of the score.

#### Scenario: Score service that redirects
- **WHEN** the learning platform's score service answers a score with 303 and the address of its sign-in page, which answers 200
- **THEN** the score stays waiting and is retried on the schedule, and the tool logs an error naming the learning platform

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

### Requirement: Deep linking
On a valid deep linking request, the tool SHALL let the user choose an open delivery of the tenant, or create one with a review policy from a test without adaptive sections, SHALL let the user set the link's attempt limit, a whole number of 1 or more, or none, the default, and SHALL return a deep linking response containing one LTI resource link bound to that delivery. A choice it refuses while the session is open SHALL be answered with a page that says why and links back to the picker.

#### Scenario: Delivery created from a test by an instructor
- **WHEN** an instructor selects a test, a review policy, and an attempt limit, and confirms
- **THEN** a delivery is created and the learning platform receives a signed deep linking response with a resource link for it

#### Scenario: Existing delivery linked by an instructor
- **WHEN** an instructor selects an existing delivery that has an adaptive section
- **THEN** the learning platform receives a resource link for that delivery and no new delivery is created

#### Scenario: Test with adaptive sections
- **WHEN** an instructor selects a test that has adaptive sections to create a delivery from
- **THEN** the tool explains that such a delivery must be created through the API, links back to the picker, and creates nothing

#### Scenario: No attempt limit chosen
- **WHEN** an instructor creates a link without setting an attempt limit
- **THEN** a learner of the link can start a fourth attempt after completing three

### Requirement: Deep linking request of a learner
The tool SHALL refuse with 403 a deep linking request of a user whose roles hold one of the learner roles of "Learner launch", as from a learning platform that lets learners open the picker, with a page saying that a learner cannot link an assessment, since the picker lists the tenant's open deliveries and tests and creates deliveries.

#### Scenario: Deep linking request of a learner
- **WHEN** a user with the role `membership#Learner` opens a deep linking request
- **THEN** the tool answers 403 with that page, and no request reaches the kernel

### Requirement: Cancelled choice
The picker SHALL offer to cancel, and the tool SHALL then return a signed deep linking response without a content item, since LTI Deep Linking 2.0 section 2.3 has a tool send the browser back "even if the user selects or creates no items".

#### Scenario: Choice cancelled
- **WHEN** an instructor cancels in the picker
- **THEN** the learning platform receives a signed deep linking response without a resource link, and the tool creates no deep link

### Requirement: Deep linking request without resource links
The tool SHALL refuse with 400 a deep linking request whose `accept_types` lacks `ltiResourceLink`, the only content item the tool returns, with a page saying so, and SHALL keep no deep linking session for it.

#### Scenario: Learning platform accepting no resource link
- **WHEN** an instructor's deep linking request accepts the type `file` alone
- **THEN** the tool answers 400 with a page saying that the learning platform accepts no resource link, and keeps no deep linking session

### Requirement: Repeated choice
A deep linking choice posted again in a session whose choice has been made SHALL return a response with the resource link of the first choice's deep link, and create nothing. A session SHALL end 1 hour after the request that began it, time for an instructor to browse the picker, and the tool SHALL then refuse its picker and a choice posted in it.

#### Scenario: Choice posted twice
- **WHEN** an instructor's choice is posted twice in one deep linking session, the second with another attempt limit
- **THEN** both posts answer a signed deep linking response whose resource link names the same deep link, with the first post's attempt limit, and the picker of the session is refused

#### Scenario: Choice after an hour
- **WHEN** an instructor posts a choice 61 minutes after the deep linking request
- **THEN** the tool answers 404 with a page, and creates no deep link

### Requirement: Line items
The resource link returned by deep linking SHALL carry a line item when, and only when, the delivery's test declares a `SCORE` outcome with a maximum above 0, since LTI Deep Linking 2.0 section 3.2 requires the line item's `scoreMaximum` to be a "Positive decimal value", and the line item's `scoreMaximum` SHALL be that maximum.

#### Scenario: Test with a declared maximum score
- **WHEN** the test declares `SCORE` with a maximum of 40
- **THEN** the resource link carries a line item with a maximum score of 40

#### Scenario: Test without a declared maximum score
- **WHEN** the test declares no maximum for `SCORE`
- **THEN** the resource link carries no line item

#### Scenario: Test with a declared maximum of 0
- **WHEN** the test declares `SCORE` with a maximum of 0
- **THEN** the resource link carries no line item

### Requirement: Learner launch
On a valid resource link launch by a learner, a user whose roles include the context role `http://purl.imsglobal.org/vocab/lis/v2/membership#Learner`, its simple name `Learner`, or a sub-role `http://purl.imsglobal.org/vocab/lis/v2/membership/Learner#{sub-rolename}` (LTI 1.3 Core, appendices A.2.3 and A.2.3.1), the tool SHALL start or resume the learner's attempt in the delivery bound to the link, within the link's attempt limit, and SHALL present the player.

#### Scenario: First launch
- **WHEN** a learner launches a resource link for the first time
- **THEN** the tool starts an attempt and shows the first item in the player

#### Scenario: Relaunch mid-attempt
- **WHEN** a learner launches the same resource link while an attempt is open
- **THEN** the tool shows that attempt at the position where the learner left it

#### Scenario: Learner sub-role or simple name
- **WHEN** a user whose only role is `http://purl.imsglobal.org/vocab/lis/v2/membership/Learner#NonCreditLearner`, or the simple name `Learner`, launches a resource link
- **THEN** the tool treats the user as a learner

### Requirement: Learner whose session ended
Once the kernel refuses the candidate session token of a page that shows the player, such as one left open for longer than the 12 hours the token is valid, the page SHALL say in the player's place, in the page's language, that the session has ended, that the learner launches again from the learning platform in the same browser, and that the answers not sent yet are kept on the device and sent then.

#### Scenario: Answer after the session ended
- **WHEN** a learner whose page is in Indonesian answers a question after the token was revoked
- **THEN** the page says in Indonesian that the session has ended and how to go on, and once the learner launches the link again in that browser, the question shows the answer and the kernel holds it

### Requirement: Breaks of a learner
The LTI tool starts attempts without a PNP document, since no launch carries one, so its page SHALL offer the learner no break. An attempt that another client of the kernel suspended SHALL show as suspended until that client resumes it.

#### Scenario: Launch by a learner
- **WHEN** a learner launches a resource link and takes its test
- **THEN** the page names no break, and a request for one with the attempt's candidate session token is refused with 403 and the code `breaks_not_granted`

### Requirement: Attempt limit of a link
Once a learner has completed as many attempts as the link's attempt limit, the tool SHALL start none at a launch and SHALL show the latest completed attempt for review.

#### Scenario: Attempt limit reached
- **WHEN** a learner who has completed as many attempts as the link's limit launches the link
- **THEN** the tool starts no attempt and shows the latest completed attempt in the player's review mode

### Requirement: Candidate identifier from the launch
The tool SHALL give the kernel, for a learner, a candidate identifier that is the same at every launch by the same issuer and subject claim, differs for another issuer or subject claim, and contains neither the issuer nor the subject claim.

#### Scenario: Two launches of one learner
- **WHEN** the learner with subject claim `a6d5c443` of issuer `https://platform.example` launches two links of deliveries of the same tenant
- **THEN** both attempts carry the same candidate identifier, which contains neither `a6d5c443` nor `platform.example`

#### Scenario: Same subject claim at another issuer
- **WHEN** users with subject claim `a6d5c443` of issuers `https://platform.example` and `https://other.example` each launch a link
- **THEN** their attempts carry different candidate identifiers

### Requirement: Launch of an unbound link
On a valid resource link launch of a link bound to no delivery, whatever the user's roles, the tool SHALL start no attempt and SHALL answer 404 with a page stating that the link leads to no assessment yet, and that a teacher can choose one.

#### Scenario: Link never bound
- **WHEN** a learner launches a resource link that neither deep linking nor the binding command has bound
- **THEN** the tool answers 404 with that page, and no request reaches the kernel

#### Scenario: Unbound link launched by an instructor
- **WHEN** an instructor launches a resource link that neither deep linking nor the binding command has bound
- **THEN** the tool answers 404 with that page, and no request reaches the kernel

### Requirement: Launch of a link whose choice the tool does not hold
A resource link returned by deep linking SHALL name its choice by an identifier that the tool, restored from a backup too, gives to no other. On a valid launch naming a choice made after the link was bound, or never bound, that the tool does not hold, as one made after the backup it is restored from, the tool SHALL start no attempt, whatever the user's roles, and SHALL answer 404 with a page saying that a teacher can choose the assessment again.

#### Scenario: Link chosen after the backup
- **WHEN** an instructor links a delivery, the tool is restored from a backup taken before, another delivery is linked, and a learner launches the first link
- **THEN** the tool answers 404 with that page, and no request reaches the kernel

#### Scenario: Link chosen again after the backup
- **WHEN** an instructor chooses another delivery for a link bound before the backup, the tool is restored from it, and a learner launches the link
- **THEN** the tool answers 404 with that page, and does not open the delivery the link was bound to before

#### Scenario: Link bound by command after the restoration
- **WHEN** an operator then binds that link to a delivery
- **THEN** its launch opens that delivery

### Requirement: Anonymous launch
On a valid resource link launch by a learner without a subject claim, which LTI 1.3 Core allows for an anonymous launch, or with a blank one, which would be the same for everyone, the tool SHALL start no attempt and SHALL show that an anonymous launch cannot take the assessment.

#### Scenario: Launch without a subject
- **WHEN** a learner's launch carries no `sub` claim
- **THEN** the tool starts no attempt and shows that an anonymous launch cannot take the assessment

#### Scenario: Launch with a blank subject
- **WHEN** the launches of two learners carry the `sub` claim `""`
- **THEN** the tool takes both as launches without a subject, and shows neither the attempt of the other

### Requirement: Non-learner launch
On a valid resource link launch by a user whose roles hold none of the learner roles of "Learner launch", the tool SHALL start no attempt and SHALL show the delivery's title and review policy and the link's attempt limit.

#### Scenario: Launch by an instructor
- **WHEN** an instructor launches a resource link
- **THEN** the tool shows the delivery's title, review policy, and attempt limit, and no attempt is created

#### Scenario: Launch with only the institution learner role
- **WHEN** a user whose only role is the institution role `http://purl.imsglobal.org/vocab/lis/v2/institution/person#Learner` launches a resource link
- **THEN** the tool shows the delivery's title, review policy, and attempt limit, and no attempt is created

#### Scenario: Instructor launch without a subject
- **WHEN** an instructor's launch carries no `sub` claim
- **THEN** the tool shows the delivery's title, review policy, and attempt limit, and no attempt is created

### Requirement: Score publication
For an attempt whose test declares a `SCORE` maximum above 0, the tool SHALL publish a score each time its result is created awaiting external scoring, finalised, or revised, to each line item of its launches: the `lineitem` of a launch's Assignment and Grade Services claim, with which the launch is associated (Assignment and Grade Services 2.0 section 3.1), when the claim carries the scope `https://purl.imsglobal.org/spec/lti-ags/scope/score`. For any other attempt it SHALL publish none.

#### Scenario: Machine-scored attempt completes
- **WHEN** the result of a learner's attempt is finalised with a score of 8 out of 10
- **THEN** the learning platform receives a score of 8 with a maximum of 10 marked `FullyGraded`

#### Scenario: Result revised after rescoring
- **WHEN** rescoring changes a learner's result from 8 to 9
- **THEN** the learning platform receives a score of 9

#### Scenario: Link without a line item
- **WHEN** an attempt is completed whose launch carried an Assignment and Grade Services claim with no `lineitem`
- **THEN** the tool publishes no score

#### Scenario: Claim without the score scope
- **WHEN** an attempt is completed whose launch carried an Assignment and Grade Services claim with `lineitem` `https://platform.example/lineitems/7/lineitem` and only the scope `https://purl.imsglobal.org/spec/lti-ags/scope/lineitem`
- **THEN** the tool publishes no score, keeps none waiting, and logs nothing about it

#### Scenario: Read past events of other types
- **WHEN** the tool's read of the event log returns no event and a position past events of types the tool does not publish
- **THEN** the tool stores that position, and its next read starts after it

### Requirement: Several line items of one attempt
Links of one delivery show a learner the same attempt, as when a teacher places a test twice, or deletes an activity and adds it again. A launch that gives an attempt a line item it had not SHALL add the score of the result the attempt has, and the tool SHALL send no line item the score of one revision again because of a later launch. A line item that the learning platform refuses SHALL hold back no score of another.

#### Scenario: Completed attempt launched through a new link
- **WHEN** an attempt whose score went to the line item of a first link is launched through a second link with another line item
- **THEN** the second line item receives the score, and the first none again

#### Scenario: Launches through two links in turn
- **WHEN** the learner then launches the first link, the second, and the first again
- **THEN** neither line item receives a further score

#### Scenario: Result revised after launches through two links
- **WHEN** a mark is then corrected
- **THEN** both line items receive the revised score

#### Scenario: One of two line items deleted
- **WHEN** a result is revised, and the learning platform answers 404 for the first of its attempt's two line items
- **THEN** the second receives the revised score

### Requirement: Scores of launches not recorded
The tool SHALL publish the score of an attempt the kernel started for a launch, once for each change of its result, whether it reads the result's event before or after it has recorded the attempt, or never records it because it stopped or the kernel's answer did not arrive. It SHALL store what a launch's scores need before its first request to the kernel for the learner, and SHALL wait for no launch while it reads events. A launch SHALL be recorded though the learner's browser has left.

#### Scenario: Result read before its launch is recorded
- **WHEN** an attempt is completed, and the tool reads the event of its result while the launch that started it still waits for the kernel's answer
- **THEN** the learning platform receives the attempt's score before the launch ends, and no second score once it has ended

#### Scenario: Tool stopped before a launch is recorded
- **WHEN** the tool is killed after the kernel started a launch's attempt and before the tool recorded it, and the attempt is completed
- **THEN** the learning platform receives the attempt's score once the tool runs again

#### Scenario: Events of a launch cut off deleted
- **WHEN** the tool is killed as in the scenario before, and the kernel has deleted the event of the attempt's result when the tool runs again
- **THEN** the learning platform receives the attempt's score

#### Scenario: No launch under way
- **WHEN** the tool reads the event of a result of another client's attempt while no launch is under way or was cut off
- **THEN** it asks the kernel nothing about the attempt

### Requirement: Launches cut off
The tool SHALL settle a launch that has not ended an hour after it began, longer than any launch can run: it SHALL ask the kernel for the learner's attempts in the delivery, record those the launch would have, and delete the launch. It SHALL look for such launches when it starts and before each read of the event log.

#### Scenario: Launch cut off an hour ago
- **WHEN** a launch was cut off 61 minutes ago, after the kernel started its attempt
- **THEN** the tool, once it runs, records the attempt and no longer holds the launch, and the learning platform receives one score when the attempt is completed

### Requirement: Scores of an attempt taken over
When a launch through one registration takes over an attempt launched before through another of the same tenant, the tool SHALL publish the score of each change of the attempt's result once to each line item, through the registration that last launched the attempt with it, whichever of their reads of the event comes first, and though both come before or after the launch.

#### Scenario: Attempt taken over between two reads
- **WHEN** two registrations of one issuer act for one tenant, an attempt of the first is completed, and a launch through the second takes it over after one registration has read the event of the result and before the other has
- **THEN** the learning platform receives one score of the attempt

#### Scenario: Takeover cut off
- **WHEN** the tool is stopped after a launch took such an attempt over and before it asked the kernel for the result
- **THEN** the learning platform receives one score of the attempt once the launch is settled

### Requirement: Access tokens reused
The tool SHALL request an access token with a client assertion that names the deployment of the attempt's latest launch with the line item, as LTI Core 1.3 section 6.2.1 has a tool do, SHALL use a token for every score of that deployment until 60 seconds before the token's stated expiry, as 1EdTech Security Framework 1.0 section 4.1 allows, a new one after, and SHALL replace a kept token the score service refuses with 401 and send the score with the new one.

#### Scenario: Access token reused
- **WHEN** the tool publishes three scores of one deployment to a learning platform within an hour of a token granted for an hour
- **THEN** it requests one access token

#### Scenario: Scores of two deployments
- **WHEN** the tool publishes a score of the deployment `deployment-1`, and one of `deployment-2` of the same learning platform
- **THEN** it requests an access token for each, with a client assertion whose `https://purl.imsglobal.org/spec/lti/claim/deployment_id` names the deployment

#### Scenario: Access token expired
- **WHEN** the score service refuses a kept access token with 401
- **THEN** the tool requests a new token and the score is recorded

### Requirement: Retrying a score
The tool SHALL retry a score whose publication failed for any cause other than those for which "Discarding a waiting score" deletes it, such as an unreachable kernel or learning platform, a timeout, or a 5xx status. It SHALL wait 1 minute before the first retry, so that a brief outage delays a score by about a minute, and twice the previous wait before each next, up to 1 hour. It SHALL hold a score back alone, unless "Learning platform held as a whole" applies.

#### Scenario: Learning platform temporarily unavailable
- **WHEN** the learning platform's score service answers 503 to a score four times and then accepts it
- **THEN** the tool sends the score again 1, 2, 4, and 8 minutes after each failure, and the learning platform records it

#### Scenario: Kernel temporarily unavailable
- **WHEN** the kernel answers 503 when the tool reads a finalised result, and answers normally a minute later
- **THEN** the score stays waiting, and the learning platform receives it after the retry

#### Scenario: API credential revoked
- **WHEN** the kernel answers 401 when the tool reads a finalised result, because the tenant's API credential the tool uses was revoked
- **THEN** the score stays waiting and is retried on the schedule, and the tool logs an error naming the learning platform

### Requirement: Publication failures are logged
Of the failures "Retrying a score" retries, the tool SHALL log as an `error` naming the learning platform those that only an operator or the learning platform's administrator can correct: an answer with a 4xx status from the token endpoint or from the kernel, an answer 401 or 403 from the score service, a redirect from either endpoint of the learning platform, and a client assertion the tool could not sign. It SHALL log any other as a `warning`.

#### Scenario: Access token refused
- **WHEN** the learning platform's token endpoint answers 401 to the tool's request for an access token
- **THEN** the score stays waiting and is retried on the schedule, and the tool logs an error naming the learning platform

#### Scenario: Score service that takes no access token
- **WHEN** the learning platform's score service answers 403 to a score sent with a token just granted, as while an administrator has the tool switched off
- **THEN** the score stays waiting and is retried on the schedule, and the tool logs an error naming the learning platform

#### Scenario: Token endpoint unavailable
- **WHEN** the learning platform's token endpoint answers 503 to the tool's request for an access token
- **THEN** the score stays waiting, and the tool logs a warning

#### Scenario: Score service unavailable
- **WHEN** the learning platform's score service answers 503 to a score
- **THEN** the score stays waiting, and the tool logs a warning

### Requirement: Discarding a waiting score
The tool SHALL delete a waiting score only: once it is published or a later score replaces it, as "Score order" states; once the score service answers it with a 4xx status other than 401, 403, 408, and 429, or the kernel answers 404 for its result or attempt, logging a `warning`; 7 days after its first failure, logging an `error` that it was not published; and with its attempt, as "Erasure of a candidate's attempts" states.

#### Scenario: Score refused by the learning platform
- **WHEN** the learning platform's score service answers 400 to a score
- **THEN** the tool deletes the score and logs the refusal as a warning

#### Scenario: Attempt erased before publication
- **WHEN** the candidate of an attempt whose score is waiting is erased, and the kernel answers that the attempt's result does not exist
- **THEN** the tool deletes the score and logs the refusal as a warning

#### Scenario: Learning platform down for a week
- **WHEN** the learning platform's score service fails every request for 7 days after a score's first failure
- **THEN** the tool deletes the score and logs an error stating that it was not published

### Requirement: Score order
The tool SHALL send the scores of one line item and user one at a time, in the order the kernel recorded the changes of the result they publish, and SHALL replace a waiting score with a later one of the same line item and user, since Assignment and Grade Services 2.0 section 3.4.9 requires the timestamps a platform receives to be "strictly increasing" in the order they were sent.

#### Scenario: Later score while one waits
- **WHEN** a score of 8 whose change the kernel recorded at `2026-12-07T10:00:00.000Z` waits for a retry after a 503, and rescoring records a score of 9 at `2026-12-07T10:01:00.000Z`
- **THEN** the tool deletes the waiting score of 8, and the learning platform receives only the score of 9, with the timestamp `2026-12-07T10:01:00.000Z`

### Requirement: Score of the latest attempt
Of a user's attempts whose launches declared one line item, the one the kernel started last that has a result SHALL give the line item its score: once a score of it is added, the tool SHALL send none of an earlier attempt, and a waiting one is replaced.

#### Scenario: Earlier attempt rescored after a later one was scored
- **WHEN** a line item has received a score of 1 for a learner's first attempt and one of 2 for their second, and rescoring changes the result of the first to 3
- **THEN** the learning platform receives no further score, and its gradebook keeps the 2

#### Scenario: Both attempts rescored
- **WHEN** rescoring then changes the result of the second attempt to 1, and after it that of the first again
- **THEN** the learning platform receives the score of 1 of the second attempt alone

### Requirement: Score timestamps
The tool SHALL give each score it sends a `timestamp`, with millisecond precision, at least 1 second later than every timestamp it has sent for the score's line item and user: the time the kernel recorded the result's change, or 1 second after the latest sent when that is later, since Assignment and Grade Services 2.0 section 3.4.9 requires it to "always be strictly increasing", and a learning platform that keeps whole seconds, as Moodle does, refuses a second score within one.

#### Scenario: Score sent again after a failure
- **WHEN** a score sent with the timestamp `2026-12-07T10:00:00.000Z` is answered 503 and sent again 1 minute later
- **THEN** the second send carries the timestamp `2026-12-07T10:00:01.000Z`

#### Scenario: Result revised within a second
- **WHEN** a score is sent with the timestamp `2026-12-07T10:00:00.000Z`, and the kernel records a revision of its result at `2026-12-07T10:00:00.400Z`
- **THEN** the score of the revision carries the timestamp `2026-12-07T10:00:01.000Z`

#### Scenario: Score sent again after a stop
- **WHEN** the learning platform accepts a score with the timestamp `2026-12-07T10:00:00.000Z`, and the tool stops before deleting the score and sends it again after it restarts
- **THEN** the send after the restart carries the timestamp `2026-12-07T10:00:01.000Z`

### Requirement: Published score
A published score SHALL state the test's `SCORE` as the score given, or 0 when `SCORE` is negative, since Assignment and Grade Services 2.0 section 3.4.4 requires every `scoreGiven` to be a "positive number (including 0)"; the maximum the test declares for `SCORE` as the score maximum; the activity progress `Completed`; and the grading progress `FullyGraded` for a final result or `PendingManual` for a result awaiting external scoring.

#### Scenario: Result awaiting external scoring
- **WHEN** an attempt containing an externally scored item is completed
- **THEN** the learning platform receives the test's `SCORE` marked `PendingManual`

#### Scenario: Negative test score
- **WHEN** the result of a learner's attempt is finalised with a `SCORE` of -2 and the test declares a maximum of 10
- **THEN** the learning platform receives a score given of 0 with a maximum of 10

### Requirement: Minimal personal data
The tool SHALL store, about a learning platform user, only the issuer, the subject claim, and the identifiers needed to return scores, and SHALL NOT store names or email addresses. It SHALL keep a launched attempt, with its learner's subject claim, until the learning platform's registration is removed or the kernel erases the attempt's candidate, and the subject claim of a launch that recorded no attempt for about an hour.

#### Scenario: Launch cut off without an attempt
- **WHEN** a launch was cut off 61 minutes ago, and the kernel holds no attempt of its candidate in the delivery
- **THEN** the tool, once it runs, no longer holds the learner's subject claim

#### Scenario: Launch carrying a name and email
- **WHEN** a launch includes the user's name and email claims
- **THEN** neither is stored

### Requirement: Erasure of a candidate's attempts
In the transaction that stores the position past a `candidate.erased` event, the tool SHALL delete each attempt the event names, with its waiting score and the timestamps of the scores sent for it, whatever line items its launches declared, since `specs/kernel/attempts` "Completion of an erasure" leaves no row of the kernel holding the candidate. An event naming no attempt SHALL change nothing and SHALL NOT be logged as an `error`.

#### Scenario: Candidate erased
- **WHEN** the tool reads a `candidate.erased` event naming an attempt whose score waits for a retry and whose line item and user have a score timestamp
- **THEN** the tool's database no longer holds the attempt, its learner's subject claim, the waiting score, or the timestamp

#### Scenario: Candidate without attempts erased
- **WHEN** the tool reads a `candidate.erased` event whose `attempts` is empty
- **THEN** the tool deletes nothing and logs no `error`

### Requirement: Erasure around a launch
A launch SHALL record no attempt that the kernel erased while the launch was under way: when the tool has read an erasure since the launch began, the launch SHALL first ask the kernel whether it still holds the attempt, and for another when it does not. The erasure of one candidate SHALL lose no score of another's.

#### Scenario: Candidate erased while a launch is under way
- **WHEN** the tool reads the `candidate.erased` event of an attempt while the launch that started it still waits for the kernel's answer
- **THEN** the tool does not record the attempt erased, and the launch shows an attempt started anew

#### Scenario: Another candidate erased while a launch is under way
- **WHEN** the tool reads the `candidate.erased` event of another candidate before a launch's attempt is started, and the attempt is completed before the launch has recorded it
- **THEN** the learning platform receives one score of the attempt

### Requirement: Erasure during score publication
A score whose attempt is deleted while it is being published SHALL be neither given a timestamp nor sent.

#### Scenario: Candidate erased while a score is published
- **WHEN** one instance has claimed an attempt's score and fetched its result, and another instance then stores the position past the `candidate.erased` event naming the attempt
- **THEN** the score is not sent, and the tool's database holds no timestamp of the attempt's line item and user

### Requirement: Version of a release
The tool's executable SHALL print its name and the version of its release when it is run with `--version`, and SHALL name that version in the log record it writes once it listens, so that an operator can tell which release an instance runs.

#### Scenario: Version of a running instance
- **WHEN** an operator runs `provatia-lti-tool --version`, and starts `provatia-lti-tool serve`
- **THEN** the command prints the version and exits with status 0, and the instance's record `listening` names the same version

### Requirement: Log contents
The tool's log SHALL NOT contain an ID token, an access token, a client assertion, a candidate session token, an API credential, a subject claim, or a name or email claim.

#### Scenario: Launch and publication logged
- **WHEN** a learner with subject claim `a6d5c443` launches, completes an attempt whose score is published, and the tool logs each step at every level
- **THEN** no log record contains the ID token, the access token, the client assertion, the candidate session token, the tenant's API credential, or `a6d5c443`

#### Scenario: Subject claim of the wrong type
- **WHEN** a launch's ID token carries the subject claim as the number `73510294`
- **THEN** the tool refuses the launch, and the reason it logs does not contain `73510294`

### Requirement: Telemetry
The tool SHALL export, to the OpenTelemetry endpoint its configuration sets, if any, each request's span and duration, its launches and score publications by outcome, the number of scores waiting to be published and the age of the oldest, and the share of its database connections in use.

#### Scenario: Telemetry exported
- **WHEN** the tool exports to a collector, a learner's launch is validated, and a waiting score's publication fails
- **THEN** the collector receives the launch counted as accepted, the publication counted as retried, the duration of the request to `/launch`, and the gauges of the scores waiting

#### Scenario: Database connections in use
- **WHEN** 4 connections of an instance's pool of 10 are in use
- **THEN** the collector receives the share of its connections in use as 0.4

### Requirement: Trace context
The tool SHALL make each request's span a child of the W3C Trace Context the request's headers carry, SHALL send the current trace context with each request it makes, and SHALL write the trace and span identifiers in each log record written within a span.

#### Scenario: Trace context of a request
- **WHEN** a request reaches the tool with the `traceparent` `00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01`
- **THEN** the request's log record has the `trace_id` `4bf92f3577b34da6a3ce929d0e0e4736`

#### Scenario: Trace context of a request the tool makes
- **WHEN** the tool fetches a learning platform's key set within the trace `4bf92f3577b34da6a3ce929d0e0e4736`
- **THEN** the request carries a `traceparent` that names the trace

### Requirement: Release image
The tool SHALL be distributed as a container image that runs the tool's executable and takes its configuration only from its environment variables.

#### Scenario: Installation from the image
- **WHEN** an operator runs the image's migration command against a PostgreSQL database, registers the test learning platform and binds a link with the image's commands, and runs the image with the kernel's URL
- **THEN** a learner's launch from the test learning platform shows the player

### Requirement: Health reporting
The tool SHALL serve two endpoints that take no credential: a liveness endpoint, `/health/live`, that answers 200 while the process runs, and a readiness endpoint, `/health/ready`, that answers 200 when the instance reads its signing key from the tool's database, and 503 otherwise and from a termination signal on, while the instance still accepts requests for the 5 seconds the kernel's "Graceful shutdown" in `specs/kernel/operations` gives.

#### Scenario: Database reachable
- **WHEN** an orchestrator requests `/health/ready` and `/health/live` without a credential from a tool instance whose database is reachable
- **THEN** both answer 200

#### Scenario: Database unreachable
- **WHEN** the tool's database becomes unreachable
- **THEN** `/health/ready` answers 503 and `/health/live` still answers 200

#### Scenario: Termination while routed
- **WHEN** a termination signal reaches a tool instance
- **THEN** `/health/ready` answers 503, and a request that reaches the instance before the 5 seconds have passed is answered

### Requirement: Stopping
After the 5 seconds "Health reporting" gives, the tool SHALL stop accepting connections, let the requests in progress finish within 20 seconds, as the kernel's "Graceful shutdown" in `specs/kernel/operations` does, stop following event logs, leaving each claimed score to be published again once its claim ends, and exit with status 0.

#### Scenario: Termination while idle
- **WHEN** a termination signal reaches a tool instance serving no request
- **THEN** the instance exits with status 0 within 25 seconds of the signal

### Requirement: Configuration from the environment
The tool SHALL read its configuration from environment variables, each command only those it uses, and SHALL stop before doing anything, with exit status 2 and a message naming the variable, when a variable it needs is missing or holds an invalid value.

#### Scenario: Required variable missing
- **WHEN** an operator runs `provatia-lti-tool serve` with the database's URL and without `PROVATIA_LTI_PUBLIC_URL`
- **THEN** the command exits with status 2, naming `PROVATIA_LTI_PUBLIC_URL`, and the tool's database is unchanged

#### Scenario: Address of the kernel with a path
- **WHEN** an operator runs `provatia-lti-tool serve` with `https://tool.example/kernel/` as the address of the kernel, whose paths a learner's browser asks for at the root of its origin
- **THEN** the command exits with status 2, naming `PROVATIA_LTI_KERNEL_URL`

### Requirement: Exit status of a command
A command of the tool SHALL exit with status 0 when it did what it was given, with status 2 when it refused and changed nothing, since what it was given or what it found must change before it can succeed, and with status 1 when it failed otherwise, such as at a database or a kernel that does not answer. A refusal or a failure SHALL be written to standard error.

#### Scenario: Refusal and failure of a command
- **WHEN** an operator registers a learning platform with a revoked API credential, and then with a working one while the kernel does not answer
- **THEN** the first exits with status 2 and the second with status 1, and no learning platform is registered

### Requirement: Addresses without a password
The tool SHALL refuse a user name or a password in every address it is given but its database's, since it logs the addresses it calls and gives some to browsers.

#### Scenario: Password in the address of an endpoint
- **WHEN** an operator registers a learning platform whose token endpoint is given as `https://tool:secret@platform.example/token`
- **THEN** the command exits with status 2, and no learning platform is registered

### Requirement: Database over a network
The tool SHALL refuse to start, with exit status 2 and naming the variable, when the URL of its database names a host other than the machine it runs on and states no `sslmode`, so that no connection goes on unencrypted, or trusts any certificate, without the operator having written so.

#### Scenario: Database on another machine
- **WHEN** an operator starts `provatia-lti-tool serve` with a database URL whose host is `db.example` and that states no `sslmode`
- **THEN** it exits with status 2, naming the variable and `sslmode` and not the password, and starts once the URL states `sslmode=verify-full` or `sslmode=disable`

### Requirement: Database migrations
The tool SHALL apply the migrations of its schema to its database through a command of its executable, and applying them again SHALL change nothing. Every other command, `provatia-lti-tool serve` among them, SHALL refuse a database that lacks a migration of its release, or holds one as it stood before an edit, with exit status 2.

#### Scenario: Migrations applied twice
- **WHEN** an operator runs `provatia-lti-tool migrate` twice on an empty database
- **THEN** both runs exit with status 0, and the database holds each table of the tool's schema, with each migration recorded once

#### Scenario: Migration forgotten
- **WHEN** an operator runs `provatia-lti-tool serve`, `provatia-lti-tool key rotate`, or a command on a learning platform or a link on an empty database, or on one that lacks the last migration of the release
- **THEN** the command exits with status 2, naming the migration it lacks and `provatia-lti-tool migrate`, and changes nothing

### Requirement: Files of the player
The tool SHALL send a script or the stylesheet of the player bundle as a copy compressed when the bundle was built, with Brotli or else gzip, to a browser that accepts the coding. It SHALL let a browser keep a file whose name is derived from its content for a year without asking for it again, SHALL have a browser ask whether any other file changed before each use, and SHALL answer 404 for a file of that kind it does not hold.

#### Scenario: First load of the player
- **WHEN** a browser that accepts gzip alone loads the player page for the first time
- **THEN** each script of the player arrives compressed with gzip

#### Scenario: Player loaded again
- **WHEN** the browser loads the player page again on the next day, after no new release
- **THEN** it asks whether `provatia-player.js` changed, and asks for no script of an interaction it has loaded

#### Scenario: File of an earlier player
- **WHEN** a player page open since an earlier release asks for the script of an interaction that the release installed since does not hold
- **THEN** the tool answers 404 with no instruction to keep the answer

### Requirement: Publication of several scores
The tool SHALL publish at most 8 scores of one learning platform at once on an instance, a number that is chosen, and the first alone, so that the others use the access token granted for it. It SHALL read the delivery and the test of the scores it publishes together once for each delivery. Publishing SHALL NOT delay the reading of the event log.

#### Scenario: Several scores at once
- **WHEN** 17 scores of one delivery wait for a learning platform that answers the first, and then answers only once 8 scores wait for its answer
- **THEN** every score is published, at most 8 at once, with one access token and one read of the delivery and of its test

#### Scenario: Candidate erased while the learning platform does not answer
- **WHEN** the tool is sending a score to a learning platform that takes the connection and does not answer, and the kernel records the `candidate.erased` event of another attempt
- **THEN** the tool deletes the attempt erased while the score is still being sent

### Requirement: Scores of a suspended tenant
While the kernel refuses the requests of a learning platform's tenant as suspended (`specs/kernel/access` "Tenant suspension"), the tool SHALL keep every waiting score, and SHALL publish it within 5 minutes of the reinstatement, unless an earlier failure still holds it back. The suspension SHALL count as no failure of a score, and those before it SHALL count no more, so that the 7 days of "Discarding a waiting score" begin anew. While it waits, the tool SHALL log the suspension once, as `info`.

#### Scenario: Score that waits through a suspension
- **WHEN** the tenant of a waiting score, whose publication failed before, is suspended for 8 days and then reinstated
- **THEN** the learning platform receives the score within 5 minutes of the reinstatement

#### Scenario: No alarm for a suspended tenant
- **WHEN** a tenant with a waiting score stays suspended while the tool asks the kernel for its events twice
- **THEN** the tool has logged the suspension once, and no warning or error

### Requirement: Learning platform held as a whole
A failure that every score of a learning platform shares SHALL hold them all for one wait on the schedule of "Retrying a score": no answer from the learning platform or the kernel, no access token, a client assertion not signed, or a 401 or 403 from the kernel. The tool SHALL then try one score, another than the last while others wait, and the others once it is answered. The failure SHALL count as the first of every waiting score that had none.

#### Scenario: Learning platform that does not answer
- **WHEN** 20 scores wait for a learning platform at whose address nothing accepts a connection
- **THEN** the tool tries one of them, and one again 1, 2, 4, and 8 minutes after each failure, and logs each failure once

### Requirement: Language of the pages
The tool SHALL show its pages, the player included, in English or Indonesian, with the language stated in the page: the one that the `locale` of the launch presentation claim names (LTI 1.3 Core section 5.4.4); else, as before the ID token is validated, the one of the two that the browser's `Accept-Language` prefers; else English.

#### Scenario: Language of the launch
- **WHEN** a browser that prefers English launches a link that is not bound, with the `locale` `id-ID`
- **THEN** the page says in Indonesian that the link is not bound, and its `lang` is `id`

#### Scenario: Language of the browser
- **WHEN** a launch names no `locale`, and the browser sends `Accept-Language: fr,id;q=0.9,en;q=0.8`
- **THEN** the page is in Indonesian

#### Scenario: Language the tool does not speak
- **WHEN** a launch names the `locale` `fr`, and the browser accepts French alone
- **THEN** the page is in English

#### Scenario: Picker in the language of the launch
- **WHEN** an instructor whose browser prefers English opens the picker from a deep linking request with the `locale` `id`, and then makes a choice
- **THEN** the picker and the page that answers the choice are in Indonesian

#### Scenario: Player in the language of the launch
- **WHEN** a learner is launched with the `locale` `id`
- **THEN** the player's controls are in Indonesian

### Requirement: Refusals say what to do next
A page of the tool that refuses a login, a launch, a deep linking request, or a choice SHALL say what the person can do next, or whom to ask, since they stand in the learning platform's page with no other way on.

#### Scenario: Link that leads to no assessment
- **WHEN** a learner follows a resource link bound to no delivery
- **THEN** the page says that a teacher can choose an assessment in the learning platform

#### Scenario: Picker of a tenant without tests
- **WHEN** an instructor opens the picker of a tenant that holds no test, and then searches for a title
- **THEN** the picker first says that there is no test yet, and whom to ask, and then that no test matches

### Requirement: Picker of many tests
The picker SHALL list the open deliveries and the tests a page at a time, with a link to the next page of each, and SHALL find tests by their titles, which a next page keeps to.

#### Scenario: Test on a later page
- **WHEN** an instructor searches the picker for the title `algebra`, which more tests match than a page holds, and follows the link to more tests
- **THEN** the picker lists the next page of the tests that match, and links to no further page after the last

### Requirement: Titles in no stated language
The tool's pages SHALL stand the title of a delivery or a test, which its author wrote in a language nobody stated, in an element whose language is stated as unknown, by an empty `lang` attribute, so that no voice of the page's language reads it.

#### Scenario: Titles of deliveries and tests
- **WHEN** the picker lists the delivery `Placement` and the test `Placement test`, and an instructor launches a link bound to the delivery `Planets, resit`
- **THEN** each of the three titles stands in an element whose `lang` is empty

### Requirement: Stored position no longer held
When the kernel refuses the tool's stored position because events after it are deleted (`specs/kernel/events` "Events kept for 90 days"), the tool SHALL ask the kernel for each attempt launched through the learning platform: it SHALL publish to each line item the score of a result revised since that line item's was last sent or deleted, send no other again, and delete each attempt the kernel holds no more; and SHALL then follow the log from the position the refusal gives.

#### Scenario: Events deleted before they are read
- **WHEN** the events after the stored position are deleted, and of five attempts one has a result whose score was never sent, one a result sent as it is, one a result revised since, one no result yet, and one was erased
- **THEN** the learning platform receives a score of the first and of the third alone, and the tool holds nothing of the fifth

### Requirement: Service through a database failure
A request whose database server is gone SHALL be answered with 503 and a page that tells the user to try again within 1 minute, and the instance SHALL serve requests as soon as a server answers again. The tool SHALL read each event log again, and try each score again, though the server went while it did either.

#### Scenario: Database server gone during requests
- **WHEN** the host of the database server is replaced while the tool reads its keys for as many requests as it has connections
- **THEN** each request is answered with 503, and the tool then serves the next

#### Scenario: Database server stopped during requests
- **WHEN** the database server ends the connection on which the tool reads its keys for a request, as it does when it stops, and answers on new connections
- **THEN** the request is answered with 503 and a page that says to try again in a moment, and the tool then serves the next

#### Scenario: Database server gone while scores are followed
- **WHEN** the host of the database server is replaced while a follower reads its position
- **THEN** the tool reads the learning platform's event log again within 1 minute

#### Scenario: Request while the database server is gone
- **WHEN** the host of the database server is gone as a user follows a login initiation
- **THEN** the tool answers with 503 and a page that says to try again in a moment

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

### Requirement: Scopes of a registration's API credential
The commands that register a learning platform and that change a registration's API credential SHALL ask the kernel for the credential, and SHALL refuse one that the kernel does not return with each of `content:read`, `deliveries:read`, `deliveries:write`, `attempts:read`, `attempts:write`, `events:read`, and `results:read`, naming every one it lacks and changing nothing.

#### Scenario: Credential without a scope the tool uses
- **WHEN** an operator registers a learning platform with an API credential that carries every scope the tool uses but `events:read` and `results:read`
- **THEN** the command fails naming `events:read` and `results:read`, and the learning platform is not registered

### Requirement: Secrets the tool reads back
The tool SHALL store the API credential of a registration and the private part of a signing key only encrypted under the key of `PROVATIA_LTI_SECRET_KEY`, 32 bytes written in base64, each so that it decrypts in its own row alone, and an API credential for its registration's tenant alone. `provatia-lti-tool serve`, and each command that uses these secrets or changes the database, SHALL refuse with exit status 2 when the keys it is given do not decrypt what the database holds.

#### Scenario: Copy of the database
- **WHEN** a person reads a dump of the database of a tool with a registered learning platform and a signing key, without the key
- **THEN** it holds neither the registration's API credential nor the private part of the signing key in a form that can be read

#### Scenario: Secret moved to another row
- **WHEN** a person who can write the database, without the key, copies the encrypted API credential of one registration to another, or an encrypted signing key to another row
- **THEN** the tool uses neither, and a login of the registration fails

#### Scenario: Another key
- **WHEN** an operator runs `provatia-lti-tool serve` with a key other than the one the database's secrets were encrypted under
- **THEN** the command exits with status 2, naming `PROVATIA_LTI_SECRET_KEY` and not its value, and saying which key to give

### Requirement: Replacement of the key
The tool SHALL also read what is encrypted under the key of `PROVATIA_LTI_SECOND_SECRET_KEY`, and encrypt under that of `PROVATIA_LTI_SECRET_KEY` alone. `provatia-lti-tool replace-key` SHALL encrypt every stored secret again under the latter while instances serve, and SHALL exit with status 0, printing how many it encrypted, once none is left under the second key. Run again, it SHALL go on where it stopped.

#### Scenario: Key replaced while the tool serves
- **WHEN** an instance that seals under the old key and reads the new one serves, the signing key is rotated and a learning platform registered under the new key, and an operator runs `provatia-lti-tool replace-key`
- **THEN** the instance answers the logins of every registration and publishes every signing key, during the run and after it, and the command prints the number of secrets it encrypted again, after which no row holds one encrypted under the old key

#### Scenario: Replacement interrupted
- **WHEN** a run of `provatia-lti-tool replace-key` is killed after it encrypted some of the secrets, and the operator runs it again
- **THEN** each secret is still read after the first run, and the second encrypts the rest

#### Scenario: Second key taken away too soon
- **WHEN** an operator starts `provatia-lti-tool serve` with the new key alone before `provatia-lti-tool replace-key` has ended, and again after it
- **THEN** the first start exits with status 2, naming `PROVATIA_LTI_SECRET_KEY`, and the second serves

### Requirement: Loss of the key
The tool SHALL record, at the operator's command `provatia-lti-tool replace-lost-key`, the key of `PROVATIA_LTI_SECRET_KEY` in the place of one that is lost, and SHALL then start with it and a new signing key. A learning platform SHALL be served again, with its links and attempts, once its registration is given a new API credential.

#### Scenario: Tool that goes on under another key
- **WHEN** an operator who has lost the key records another, starts the tool, and gives a registration a new API credential
- **THEN** the tool serves with a signing key of its own, and the registration's logins, refused before its credential was given, are sent to its learning platform
