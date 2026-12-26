# platform/sign-in Specification

## Purpose

Defines how a staff member proves who they are: their password, two-step verification, the bound on failed sign-ins, staff sessions, and the confirmation that a sensitive request asks for.

## Requirements

### Requirement: Sign-in
The assessment platform SHALL start a staff session for an email address, its password, and a one-time password, and SHALL answer every sign-in it does not accept in the same way, with 401 and the code `sign_in_failed`: whichever of the three is wrong, whether or not the email address is a staff member's, and whether the staff member is deactivated, awaits a reset, or is refused by "Failed sign-ins".

#### Scenario: Deactivated staff member
- **WHEN** a deactivated staff member signs in with the correct password and code
- **THEN** the assessment platform refuses with 401 and `sign_in_failed`

#### Scenario: Wrong password and unknown email address
- **WHEN** a sign-in gives the wrong password for `ani@example.org`, and another gives `nobody@example.org`, which is no staff member's
- **THEN** both are refused with 401 and the code `sign_in_failed`, and neither response says which value was wrong

### Requirement: Delay of a refused sign-in
The assessment platform SHALL answer a sign-in it does not accept no sooner than half a second after it began, a time that is chosen, so that the time does not show which email addresses are staff members'.

#### Scenario: Time of a refused sign-in
- **WHEN** one sign-in gives the wrong password for a staff member's address, and another gives an address no staff member has
- **THEN** each is answered after half a second or more

### Requirement: Failed sign-ins
The assessment platform SHALL count a staff member's consecutive failed sign-ins apart for each of their device cookies and, in one count, for all browsers that present none. After every tenth failure in a count it SHALL refuse that count's sign-ins for 15 minutes, and after the hundredth until an administrator resets the staff member's sign-in. A sign-in refused in that time SHALL add nothing to the count, and a successful sign-in SHALL end it.

#### Scenario: Eleventh attempt
- **WHEN** 10 sign-ins for `ani@example.org` fail within 2 minutes from a browser with no device cookie, and an eleventh from that browser gives the correct password and code 1 minute later
- **THEN** the assessment platform refuses the eleventh with 401 and `sign_in_failed`, as it answers a wrong password, and accepts the correct password and the current code 15 minutes after the tenth

#### Scenario: Failures from elsewhere on the day of an examination
- **WHEN** 10 sign-ins for `ani@example.org` fail from a browser with no device cookie, and Ani then signs in with the correct password and code from the browser she signed in with the day before
- **THEN** the assessment platform accepts Ani's sign-in

#### Scenario: Hundredth failure
- **WHEN** the hundredth consecutive sign-in for a staff member from browsers with no device cookie fails
- **THEN** every later sign-in for that staff member from such a browser is refused until an administrator issues a reset link

### Requirement: Device cookies
A successful sign-in, and the use of an invitation link or a reset link, SHALL give the browser a device cookie of that staff member: a random secret in a cookie with the attributes of "Staff session cookie", valid for 90 days. A browser SHALL keep those of the 10 staff members who signed in there last. A device cookie SHALL authorise no request, and issuing a reset link SHALL end the staff member's device cookies.

#### Scenario: Device cookie without a staff session
- **WHEN** a request lists examinations with a device cookie and no staff session
- **THEN** the assessment platform refuses with 401

#### Scenario: Colleague at the same computer
- **WHEN** Budi signs in from the browser that Ani signed in from the day before, and 10 sign-ins for Ani then fail from a browser with no device cookie
- **THEN** the assessment platform accepts the correct password and code of Ani from the browser they share

#### Scenario: Lost computer
- **WHEN** an administrator issues a reset link for a staff member whose computer was stolen
- **THEN** a sign-in from that computer is counted with those of browsers that hold no device cookie

### Requirement: Sign-ins at once
An instance SHALL compute at most one password hash for each of its CPUs at a time, also when the clients that asked for them have left, and SHALL refuse a request whose password has waited 10 seconds for its turn with 503, the code `temporarily_unavailable`, and a `Retry-After` of 10 seconds. A sign-in refused so SHALL count as no failed sign-in. Sign-ins sent faster than they are checked then take a stated memory, and hold up no sign-in sent 10 seconds after them.

#### Scenario: Sign-ins sent faster than they are checked
- **WHEN** other sign-ins take every turn of an instance for 10 seconds, and a staff member signs in with the correct password and code meanwhile and again after them
- **THEN** the first is refused with 503 and `temporarily_unavailable` and adds nothing to a count of failed sign-ins, and the second is accepted

### Requirement: Password length
The assessment platform SHALL accept as a password any text of 15 to 128 Unicode code points, whatever characters it holds, and SHALL refuse a shorter or a longer one. It SHALL bring a password to Unicode Normalization Form C before it counts, compares, hashes, or checks it.

#### Scenario: Accented letter typed on another keyboard
- **WHEN** a staff member sets the password `kucing-oranye-é` with the `é` as one code point, and signs in with it written as `e` and a combining acute accent
- **THEN** the assessment platform accepts the sign-in

#### Scenario: Password of 14 characters
- **WHEN** a staff member sets the password `correct-horse-b`, 15 characters, and another sets `correct-horse-`, 14 characters
- **THEN** the first is accepted and the second is refused, naming the length required

#### Scenario: Password without digits or capitals
- **WHEN** a staff member sets the password `lima belas huruf saja`
- **THEN** the assessment platform accepts it

### Requirement: Password blocklist
The assessment platform SHALL refuse a password that the list of commonly used passwords its guide names holds, and one made of nothing but digits, marks, and words of the name `Provatia`, the organisation's name, the staff member's display name, or their email address. It SHALL compare the whole password, without regard to case.

#### Scenario: Email address as the password
- **WHEN** the staff member `ani.wijaya@example.org` sets the password `Ani.Wijaya@example.org`
- **THEN** the assessment platform refuses it with the code `password_too_common`

#### Scenario: Names as the password
- **WHEN** the staff member `ani.wijaya@example.org` of the organisation `Northfield` sets the password `northfield-ani-2027`, and then `northfield kucing oranye`
- **THEN** the assessment platform refuses the first with the code `password_too_common`, and accepts the second

### Requirement: Two-step verification
Every staff member SHALL enrol in two-step verification before their first staff session: a time-based one-time password of RFC 6238, of 6 digits, a time step of 30 seconds, HMAC-SHA-1, and a secret of 160 bits the assessment platform generates and discloses during enrolment only. Enrolment SHALL complete when the staff member enters a code the secret gives.

#### Scenario: Enrolment confirmed by a code
- **WHEN** a staff member opens an invitation link, sets a password, and enters the 6-digit code their authenticator shows for the disclosed secret
- **THEN** the enrolment completes and the secret is not disclosed again

#### Scenario: Enrolment without a correct code
- **WHEN** a staff member enters `000000` while their authenticator shows `492817`
- **THEN** the enrolment does not complete and the staff member cannot sign in

### Requirement: Staff session from an enrolment
Completing an enrolment SHALL sign an active staff member in: it SHALL start a staff session in the browser that sent the code, as a sign-in does, and SHALL use up both the code and the link. For a deactivated staff member, whom a reset link reaches too, it SHALL start none.

#### Scenario: First screen after the set-up
- **WHEN** a staff member confirms their enrolment with the code their authenticator shows
- **THEN** the staff session cookie of the response opens their first screen, and the audit trail holds the enrolment and, after it, the sign-in

#### Scenario: Enrolment confirmed a second time
- **WHEN** the request that confirmed an enrolment is sent again within the time step of its code
- **THEN** the assessment platform refuses it with 401 and sets no cookie

#### Scenario: Set-up before the activation
- **WHEN** a deactivated staff member completes an enrolment through a reset link
- **THEN** the response sets no staff session cookie, and they sign in once an administrator has activated them

### Requirement: One-time password acceptance
The assessment platform SHALL accept the one-time password of the current time step and of the one before it, and SHALL refuse a one-time password it has already accepted for that staff member.

#### Scenario: Code of the previous time step
- **WHEN** a staff member signs in with the code of the time step that ended 10 seconds earlier
- **THEN** the assessment platform accepts it

#### Scenario: Code of two time steps earlier
- **WHEN** a staff member signs in with the code of the time step that ended 40 seconds earlier
- **THEN** the assessment platform refuses the sign-in

#### Scenario: Code used twice
- **WHEN** a staff member signs in with a code, signs out, and signs in again with the same code within its time step
- **THEN** the assessment platform refuses the second sign-in

#### Scenario: Code of the enrolment used again
- **WHEN** a staff member signs in with the code that confirmed their enrolment
- **THEN** the sign-in is refused

### Requirement: Secrets of staff members
The assessment platform SHALL store a password only as an Argon2id hash computed with at least 19 MiB of memory, 2 iterations, and 1 degree of parallelism, SHALL store no invitation link or reset link in a form from which it can be read, and no log record, audit record, event, or response other than the one that discloses it SHALL hold a password, a link, a one-time password, or a two-step verification secret.

#### Scenario: Stored password
- **WHEN** a staff member sets a password
- **THEN** the database holds an Argon2id hash whose parameters are 19 MiB of memory, 2 iterations, and 1 degree of parallelism, and not the password

#### Scenario: Staff member listed after an invitation
- **WHEN** an administrator creates a staff member and then retrieves that staff member
- **THEN** the retrieval states that an invitation awaits use and holds no link

### Requirement: Staff sessions
A staff session SHALL end 1 hour after the staff member's last request and 12 hours after its start, whichever comes first, when the staff member signs out, and when another starts in the browser that holds it. The hour SHALL count from a moment at most 1 minute before the last request. A request with an ended staff session SHALL be refused as unauthenticated.

#### Scenario: Inactivity
- **WHEN** a staff member makes a request 61 minutes after their previous one
- **THEN** the assessment platform refuses it with 401

#### Scenario: Requests less than an hour apart
- **WHEN** a staff member makes a request 58 minutes after their previous one, and another 58 minutes after that
- **THEN** the assessment platform accepts both

#### Scenario: Two sign-outs at once
- **WHEN** two requests sign out of one staff session at once
- **THEN** both are answered as signed out, and the audit trail holds one sign-out

#### Scenario: Second sign-in from a browser
- **WHEN** a staff member signs in from the browser that holds the staff session of another
- **THEN** the other staff session is refused with 401, and the audit trail holds its sign-out

#### Scenario: Colleague set up on the same computer
- **WHEN** a staff member completes their enrolment in the browser that holds the staff session of an administrator
- **THEN** the administrator's staff session is refused with 401, and the audit trail holds its sign-out

#### Scenario: Whole working day
- **WHEN** a staff member who signed in at 08:00 and has made a request every 10 minutes makes one at 20:01
- **THEN** the assessment platform refuses it with 401

### Requirement: Requests of another staff member's screen
A request that names in the header `Provatia-Staff-Member` another staff member than the one signed in SHALL be refused as unauthenticated, since the tabs of a browser share the staff session.

#### Scenario: Screen of the staff member before
- **WHEN** a staff member signs in, in one tab of a browser, and another tab, which still shows a colleague's screen, sends what was pressed there, naming the colleague
- **THEN** the assessment platform refuses it with 401 and changes nothing, and the audit trail records it of neither

### Requirement: Staff session cookie
The assessment platform SHALL carry a staff session in a cookie whose name starts with `__Host-` and that has the attributes `Secure`, `HttpOnly`, `SameSite=Strict`, and `Path=/`, and SHALL accept a staff session by no other means.

#### Scenario: Cookie of a new staff session
- **WHEN** a staff member signs in
- **THEN** the response sets the staff session cookie, named with the prefix `__Host-`, with `Secure`, `HttpOnly`, `SameSite=Strict`, `Path=/`, and no `Domain`

### Requirement: One's own staff sessions
The assessment platform SHALL list a staff member's own staff sessions, each with its start, its last request, and the browser and system its sign-in named, marking the one of the request, and SHALL end one of them, or every other, at their request once "Confirming who one is" is met, recording it in the audit trail. It SHALL show and end nobody else's.

#### Scenario: Session left open on another computer
- **WHEN** a staff member signed in on a shared computer and on their own ends the first from the second
- **THEN** the next request of the shared computer is refused with 401, and the second staff session goes on

#### Scenario: Session of a colleague
- **WHEN** a staff member asks to end a staff session of a colleague of the same organisation by its identifier
- **THEN** the assessment platform refuses with 404, and the colleague's staff session goes on

#### Scenario: Every other session ended
- **WHEN** a staff member with three staff sessions ends every other in the second
- **THEN** the next requests of the first and the third are refused with 401, the second goes on, and the audit trail names the two that ended

### Requirement: Confirming who one is
The assessment platform SHALL refuse with 403 and the code `confirmation_required`, changing nothing, a request of a staff session that creates or imports staff members, changes one's email address or roles, resets one's sign-in, activates one, or issues a platform credential, unless the staff member signed in with that staff session, or confirmed with their password and a one-time password in it, within the last 10 minutes. A wrong confirmation SHALL count as "Failed password changes" says.

#### Scenario: Ten colleagues added
- **WHEN** an administrator who signed in an hour ago confirms with their password and code, and creates ten staff members and imports a file of two more within the next 10 minutes
- **THEN** every one is created, and no further confirmation is asked for

#### Scenario: Confirmation of 10 minutes ago
- **WHEN** an administrator issues a platform credential 10 minutes and 1 second after they confirmed
- **THEN** the assessment platform refuses it with the code `confirmation_required` and issues none, and the same request succeeds once they confirm again

#### Scenario: Confirmation in another browser
- **WHEN** an administrator signed in on two browsers confirms on the first, and resets a colleague's sign-in on the second, on which they signed in an hour ago
- **THEN** the assessment platform refuses the reset, and the colleague stays signed in

#### Scenario: Unattended screen
- **WHEN** somebody at the screen an administrator left an hour ago makes a colleague an administrator, and gives a wrong password for the confirmation
- **THEN** the colleague's roles stay as they were, and the audit trail holds the failed confirmation

#### Scenario: Deactivated colleague activated
- **WHEN** an administrator who signed in an hour ago activates a deactivated staff member, and deactivates another
- **THEN** the assessment platform refuses the activation with the code `confirmation_required`, the first still cannot sign in, and the second is deactivated

#### Scenario: Colleague renamed
- **WHEN** an administrator who signed in an hour ago changes a staff member's display name, in a request that repeats the email address and the roles they have
- **THEN** the name is changed without a confirmation

### Requirement: Cookie after a confirmation
When a staff member confirms who they are, or changes their password, the assessment platform SHALL give the staff session another secret in its cookie and refuse the former one from then on, as OWASP ASVS 5.0.0, 7.2.4, asks of every authentication.

#### Scenario: Cookie taken before a confirmation
- **WHEN** a request with a staff session cookie from before the staff member's confirmation creates a staff member
- **THEN** it is refused with 401, and the staff session goes on in the browser that confirmed

### Requirement: Changing a password
The assessment platform SHALL change a signed-in staff member's password when the request carries the current password and a one-time password, and SHALL then end every other staff session of that staff member.

#### Scenario: Second browser
- **WHEN** a staff member signed in on two browsers changes the password on the first
- **THEN** the first staff session continues and the next request of the second is refused with 401

### Requirement: Failed password changes
The assessment platform SHALL count a request to change a password, or to confirm who one is, whose password or code is wrong among the failed sign-ins of the device cookie it presents, and SHALL refuse both while "Failed sign-ins" refuses that count's sign-ins, as it refuses a wrong password, since NIST SP 800-63B-4 section 3.2.2 bounds the consecutive failures of an authenticator wherever it is used.

#### Scenario: Guesses through a staff session
- **WHEN** 10 requests of a staff session to change the password give a wrong current password, and an eleventh gives the correct one with a correct code
- **THEN** the eleventh and a sign-in from the same browser are refused, and a change with both correct is made 15 minutes after the tenth
