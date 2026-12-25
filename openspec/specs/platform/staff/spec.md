# platform/staff Specification

## Purpose

Defines the staff members of an organisation and how each proves who they are: invitation, passwords, two-step verification, staff sessions, and recovery.

## Requirements

### Requirement: Staff members
A staff member SHALL belong to one organisation and SHALL have an email address of at most 254 characters, the longest a mail server takes (RFC 5321, section 4.5.3.1.3), unique among the staff members of the installation and compared without regard to case, a display name of 1 to 200 characters, and one or more of the roles of `specs/platform/access` "Roles". Address and name SHALL stay until removed (`specs/platform/access` "Removing the name of a staff member who left").

#### Scenario: Email address in use
- **WHEN** an administrator creates a staff member with the email address `Ani@Example.org` while a staff member of another organisation has `ani@example.org`
- **THEN** the assessment platform refuses with 409 and the code `email_address_in_use`

#### Scenario: Email address of 255 characters
- **WHEN** an administrator creates a staff member with an email address of 255 characters
- **THEN** the assessment platform refuses it, naming `/email_address`

### Requirement: Changing an email address
An administrator SHALL be able to give a staff member another email address, refused as at their creation when another staff member has it. The change SHALL end the staff sessions and any sign-in link of the staff member, SHALL leave their password and two-step verification, and SHALL be recorded as an action of its own in the audit trail, which holds neither address.

#### Scenario: Email address changed
- **WHEN** an administrator changes the email address of a signed-in marker from `ani@example.org` to `ani.w@example.org`
- **THEN** the marker's next request is refused with 401, `ani@example.org` signs nobody in, and the marker signs in as `ani.w@example.org` with the password and the authenticator they have

#### Scenario: Address mistyped in an invitation
- **WHEN** an administrator corrects the email address of a staff member who has not used their invitation link
- **THEN** that link is refused, and a reset gives a link with which the staff member enrols

### Requirement: Invitation
Creating a staff member SHALL return an invitation link, disclosed in that response only (for a file of them, `specs/platform/access` "Invitation links of an import"), with which the staff member sets a password and enrols in two-step verification. An invitation link SHALL be usable once and SHALL expire 72 hours after it is issued.

#### Scenario: Invitation used
- **WHEN** an administrator creates the staff member `ani@example.org`, and Ani opens the invitation link 2 hours later, sets a password, and enrols in two-step verification
- **THEN** Ani can sign in, and a second use of the link is refused

#### Scenario: Invitation expired
- **WHEN** a staff member opens an invitation link 72 hours and 1 minute after it was issued
- **THEN** the assessment platform refuses it and the staff member has no password

### Requirement: First administrator
The assessment platform SHALL create a staff member with the administrator role at the operator's command, which prints that staff member's invitation link.

#### Scenario: New organisation
- **WHEN** the operator creates the administrator `rina@example.org` in an organisation with no staff member
- **THEN** the command prints an invitation link with which Rina sets a password and enrols in two-step verification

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

### Requirement: Sign-ins at once
An instance SHALL compute at most one password hash for each of its CPUs at a time, also when the clients that asked for them have left, and SHALL refuse a request whose password has waited 10 seconds for its turn with 503, the code `temporarily_unavailable`, and a `Retry-After` of 10 seconds. A sign-in refused so SHALL count as no failed sign-in. Sign-ins sent faster than they are checked then take a stated memory, and hold up no sign-in sent 10 seconds after them.

#### Scenario: Sign-ins sent faster than they are checked
- **WHEN** other sign-ins take every turn of an instance for 10 seconds, and a staff member signs in with the correct password and code meanwhile and again after them
- **THEN** the first is refused with 503 and `temporarily_unavailable` and adds nothing to a count of failed sign-ins, and the second is accepted

### Requirement: Device cookies
A successful sign-in, and the use of an invitation link or a reset link, SHALL give the browser a device cookie of that staff member: a random secret in a cookie with the attributes of "Staff session cookie", valid for 90 days. A device cookie SHALL authorise no request, and issuing a reset link SHALL end the staff member's device cookies.

#### Scenario: Device cookie without a staff session
- **WHEN** a request lists examinations with a device cookie and no staff session
- **THEN** the assessment platform refuses with 401

#### Scenario: Lost computer
- **WHEN** an administrator issues a reset link for a staff member whose computer was stolen
- **THEN** a sign-in from that computer is counted with those of browsers that hold no device cookie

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

### Requirement: Staff sessions
A staff session SHALL end 1 hour after the staff member's last request and 12 hours after its start, whichever comes first, when the staff member signs out, and when somebody signs in from the browser that holds it. The hour SHALL count from a moment at most 1 minute before the last request. A request with an ended staff session SHALL be refused as unauthenticated.

#### Scenario: Inactivity
- **WHEN** a staff member makes a request 61 minutes after their previous one
- **THEN** the assessment platform refuses it with 401

#### Scenario: Requests less than an hour apart
- **WHEN** a staff member makes a request 58 minutes after their previous one, and another 58 minutes after that
- **THEN** the assessment platform accepts both

#### Scenario: Second sign-in from a browser
- **WHEN** a staff member signs in from the browser that holds the staff session of another
- **THEN** the other staff session is refused with 401, and the audit trail holds its sign-out

#### Scenario: Whole working day
- **WHEN** a staff member who signed in at 08:00 and has made a request every 10 minutes makes one at 20:01
- **THEN** the assessment platform refuses it with 401

### Requirement: Staff session cookie
The assessment platform SHALL carry a staff session in a cookie whose name starts with `__Host-` and that has the attributes `Secure`, `HttpOnly`, `SameSite=Strict`, and `Path=/`, and SHALL accept a staff session by no other means.

#### Scenario: Cookie of a new staff session
- **WHEN** a staff member signs in
- **THEN** the response sets the staff session cookie, named with the prefix `__Host-`, with `Secure`, `HttpOnly`, `SameSite=Strict`, `Path=/`, and no `Domain`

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

### Requirement: Confirming who one is
The assessment platform SHALL refuse with 403 and the code `confirmation_required`, changing nothing, a request of a staff session that creates or imports staff members, changes one's email address or roles, resets one's sign-in, or issues a platform credential, unless the staff member signed in with that staff session, or confirmed with their password and a one-time password in it, within the last 10 minutes. A wrong confirmation SHALL count as "Failed password changes" says.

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

#### Scenario: Colleague renamed
- **WHEN** an administrator who signed in an hour ago changes a staff member's display name, in a request that repeats the email address and the roles they have
- **THEN** the name is changed without a confirmation

### Requirement: Cookie after a confirmation
When a staff member confirms who they are, or changes their password, the assessment platform SHALL give the staff session another secret in its cookie and refuse the former one from then on, as OWASP ASVS 5.0.0, 7.2.4, asks of every authentication.

#### Scenario: Cookie taken before a confirmation
- **WHEN** a request with a staff session cookie from before the staff member's confirmation creates a staff member
- **THEN** it is refused with 401, and the staff session goes on in the browser that confirmed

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

### Requirement: Resetting a sign-in
An administrator SHALL be able to issue, for a staff member, themselves included, a reset link disclosed in that response only, usable once within 24 hours, with which the staff member sets a new password and enrols in two-step verification again. Issuing it SHALL end the staff member's staff sessions and refuse their sign-ins until the link is used.

#### Scenario: Lost authenticator
- **WHEN** an administrator issues a reset link for a staff member who lost their authenticator, and the staff member opens it within 24 hours
- **THEN** the staff member sets a new password, enrols a new secret, and the earlier secret gives no accepted code

#### Scenario: Administrator with another telephone
- **WHEN** the only administrator of an organisation issues a reset link for themselves
- **THEN** the response discloses the link, their staff session ends, and they enrol again through the link

### Requirement: Recovery by command
The assessment platform SHALL issue, at the operator's command, a reset link for a staff member, so that an organisation whose administrators cannot sign in recovers.

#### Scenario: Only administrator locked out
- **WHEN** the only administrator of an organisation has lost their authenticator and the operator issues a reset link by command
- **THEN** the command prints a reset link with which the administrator signs in again

### Requirement: Deactivating a staff member
An administrator SHALL be able to deactivate a staff member, which ends their staff sessions and refuses their sign-ins, and to activate them again. The assessment platform SHALL keep a deactivated staff member's identifier in every record that names it.

#### Scenario: Marker deactivated
- **WHEN** an administrator deactivates a marker who has recorded 40 marks
- **THEN** the marker's next request is refused with 401 and each of the 40 marks still names the marker

### Requirement: Last administrator
The assessment platform SHALL refuse a request that would leave an organisation without an active staff member holding the administrator role.

#### Scenario: Removing the last administrator's role
- **WHEN** the only active administrator of an organisation removes the administrator role from themselves
- **THEN** the assessment platform refuses with 409 and the code `last_administrator`

### Requirement: Secrets of staff members
The assessment platform SHALL store a password only as an Argon2id hash computed with at least 19 MiB of memory, 2 iterations, and 1 degree of parallelism, SHALL store no invitation link or reset link in a form from which it can be read, and no log record, audit record, event, or response other than the one that discloses it SHALL hold a password, a link, a one-time password, or a two-step verification secret.

#### Scenario: Stored password
- **WHEN** a staff member sets a password
- **THEN** the database holds an Argon2id hash whose parameters are 19 MiB of memory, 2 iterations, and 1 degree of parallelism, and not the password

#### Scenario: Staff member listed after an invitation
- **WHEN** an administrator creates a staff member and then retrieves that staff member
- **THEN** the retrieval states that an invitation awaits use and holds no link
