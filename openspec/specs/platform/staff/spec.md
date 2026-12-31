# platform/staff Specification

## Purpose

Defines the staff members of an organisation: how they are invited, imported, changed, reset, deactivated, and activated, and how the name of one who left is removed.

## Requirements

### Requirement: Staff members
A staff member SHALL belong to one organisation and SHALL have an email address of at most 254 characters, the longest a mail server takes (RFC 5321, section 4.5.3.1.3), unique among the staff members of the installation and compared without regard to case, a display name of 1 to 200 characters, and one or more of the roles of `specs/platform/access` "Roles". Address and name SHALL stay until removed ("Removing the name of a staff member who left").

#### Scenario: Email address in use
- **WHEN** an administrator creates a staff member with the email address `Ani@Example.org` while a staff member of another organisation has `ani@example.org`
- **THEN** the assessment platform refuses with 409 and the code `email_address_in_use`

#### Scenario: Email address of 255 characters
- **WHEN** an administrator creates a staff member with an email address of 255 characters
- **THEN** the assessment platform refuses it, naming `/email_address`

### Requirement: Listing staff members
The assessment platform SHALL list the staff members of an organisation to its administrators, filterable by the start of the display name or of the email address, compared without regard to case.

#### Scenario: Search by email address and by name
- **WHEN** an administrator lists the staff members starting with `SARI`, of "Sari Dewi", `s.dewi@example.org`, "Budi Santoso", `sari.b@example.org`, and "Ani Sari", `ani@example.org`
- **THEN** the first two are returned and the third is not

### Requirement: First administrator
The assessment platform SHALL create a staff member with the administrator role at the operator's command, which prints that staff member's invitation link.

#### Scenario: New organisation
- **WHEN** the operator creates the administrator `rina@example.org` in an organisation with no staff member
- **THEN** the command prints an invitation link with which Rina sets a password and enrols in two-step verification

### Requirement: Invitation
Creating a staff member SHALL return an invitation link, disclosed in that response only (for a file of them, "Invitation links of an import"), with which the staff member sets a password and enrols in two-step verification. An invitation link SHALL be usable once and SHALL expire 72 hours after it is issued.

#### Scenario: Invitation used
- **WHEN** an administrator creates the staff member `ani@example.org`, and Ani opens the invitation link 2 hours later, sets a password, and enrols in two-step verification
- **THEN** Ani can sign in, and a second use of the link is refused

#### Scenario: Invitation expired
- **WHEN** a staff member opens an invitation link 72 hours and 1 minute after it was issued
- **THEN** the assessment platform refuses it and the staff member has no password

### Requirement: Import of staff members
An administrator SHALL be able to import staff members from UTF-8 comma-separated values with the columns `name`, `email_address`, `roles`, `examination`, and `room`: names of roles separated by `;`, and an assignment, or nothing in the last two. An address that no staff member has, compared without regard to case, SHALL create one, and every row SHALL add its assignment to those its staff member holds, so that several rows with one address are one staff member.

#### Scenario: Invigilator of two rooms
- **WHEN** an administrator imports `Sari Dewi,sari@example.org,invigilator,Final 2027,Lab 2`, `Sari Dewi,Sari@Example.org,invigilator,Final 2027,Lab 3`, and `Budi Santoso,budi@example.org,marker;author,,`
- **THEN** one invigilator "Sari Dewi" is created with an assignment to each room, and "Budi Santoso", a marker and an author, with none

#### Scenario: File imported again with another room
- **WHEN** the same file is imported again with one more row, which assigns Sari to "Lab 4"
- **THEN** Sari holds three assignments under the identifier she had, nobody is created, and the audit trail gains one record, `staff.update` naming Sari

#### Scenario: File sent twice at once
- **WHEN** two requests import the same file of 100 new staff members at the same time
- **THEN** both succeed, and the organisation has 100 staff members more

### Requirement: Import of staff members, whole or not at all
An import of staff members SHALL keep to "Import is atomic and bounded" of `specs/platform/candidates`, and SHALL refuse, naming the row and the column, a row that would leave its staff member with more than 1,000 assignments, one that names a room and no examination, and a cell that starts as a formula, since the file of the links holds it again.

#### Scenario: Unknown role in one row
- **WHEN** an administrator imports 200 rows of which row 57 has the role `proctor`
- **THEN** the assessment platform refuses with 422, naming row 57 and `roles`, and nobody is created or assigned

#### Scenario: Name that is a formula
- **WHEN** an administrator imports a row with the name `=HYPERLINK("https://elsewhere.example")`
- **THEN** the assessment platform refuses with 422, naming the row and `name`

### Requirement: Examination named in a file
A row of an import SHALL name an examination of the organisation that is not closed, by its title, or by its identifier where several of them have the title. A row that names none, or a title that several have, SHALL be refused, naming `examination`.

#### Scenario: Two examinations of one title
- **WHEN** an administrator imports a row that names the title of two examinations, neither of them closed, and then one that names the identifier of the second
- **THEN** the first import is refused, naming `examination`, and the second assigns the staff member to the second examination

#### Scenario: Closed examination in a file
- **WHEN** an administrator imports a row for an examination that is closed, one for an examination of another organisation by its identifier, and one for a title no examination has
- **THEN** the assessment platform refuses with 422, naming each of the rows and `examination`, and says of all three the same

### Requirement: Invitation links of an import
An import SHALL answer, as comma-separated values, with each row whose staff member has not enrolled, the invitation link it gave them, disclosed in that response only, in a sixth column, `invitation_link`, and when the link of theirs that works expires in a seventh, `expires_at`. It SHALL give one to each staff member it creates and, when the request asks for new links, to each of the file who has not enrolled, in place of any link of theirs; any other link SHALL stay usable.

#### Scenario: Links handed out before a second import
- **WHEN** a file is imported again, with another room for a staff member whose invitation link awaits use
- **THEN** the answer holds their rows with nothing in `invitation_link` and when the link handed out expires, and that link still sets a password

#### Scenario: Answer that was lost
- **WHEN** the answer to an import of 3 staff members is lost, one of them being enrolled already, and the administrator imports the file again, and then once more, asking for new links
- **THEN** the second answer holds the 2 who have not enrolled, without a link, and the third gives each of them one that sets a password, the links of the first answer are refused, and nobody is created

### Requirement: Rows that differ from the staff member
An import SHALL change no name, no role, and no deactivation, since an address given to someone else would else hand them a colleague's access: it SHALL refuse a row whose name or roles are not those of the staff member with its address, or of an earlier row with it, naming the column, and one whose address a deactivated staff member has, or one of another organisation, naming `email_address`. Of the latter, the log SHALL say who sent them and in how many rows, and name none.

#### Scenario: Another name and another role
- **WHEN** an administrator imports a row that names the invigilator `sari@example.org` "Sari Lestari" in place of "Sari Dewi", and one that gives the marker `budi@example.org` the role `administrator`
- **THEN** the assessment platform refuses with 422, naming the first row and `name`, and the second and `roles`, and both staff members are as they were

#### Scenario: Deactivated staff member in a file
- **WHEN** an administrator imports a row for a deactivated staff member, and one for a former staff member's address
- **THEN** the first is refused, naming `email_address`, and without it the second creates a staff member with another identifier

#### Scenario: Address of another organisation in a file
- **WHEN** an administrator imports two rows, the second with the address of a staff member of another organisation
- **THEN** the assessment platform refuses with 422, naming row 2 and `email_address`, and creates nobody, and its log holds the identifier of the administrator and that the file had 1 such row, without the address

### Requirement: Changing an email address
An administrator SHALL be able to give a staff member another email address, refused as at their creation when another staff member has it. The change SHALL end the staff sessions and any sign-in link of the staff member, SHALL leave their password and two-step verification, and SHALL be recorded as an action of its own in the audit trail, which holds neither address.

#### Scenario: Email address changed
- **WHEN** an administrator changes the email address of a signed-in marker from `ani@example.org` to `ani.w@example.org`
- **THEN** the marker's next request is refused with 401, `ani@example.org` signs nobody in, and the marker signs in as `ani.w@example.org` with the password and the authenticator they have

#### Scenario: Sign-in under way as the address changes
- **WHEN** a sign-in as `ani@example.org`, with the correct password and code, is still being checked when an administrator changes that address
- **THEN** the sign-in is refused with 401 and `sign_in_failed`

#### Scenario: Address mistyped in an invitation
- **WHEN** an administrator corrects the email address of a staff member who has not used their invitation link
- **THEN** that link is refused, and a reset gives a link with which the staff member enrols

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
The assessment platform SHALL refuse a request that would leave an organisation without an active administrator who has enrolled in two-step verification, but the reset of a sign-in: the link of one who has not enrolled may be lost or expire, and nobody there could then give them another. After a reset, the way back is its link ("Resetting a sign-in", scenario "Administrator with another telephone") and, where that is lost, "Recovery by command".

#### Scenario: Removing the last administrator's role
- **WHEN** the only active administrator of an organisation removes the administrator role from themselves
- **THEN** the assessment platform refuses with 409 and the code `last_administrator`

#### Scenario: Administrator who has not enrolled
- **WHEN** the only administrator who has enrolled removes the administrator role from themselves, and deactivates themselves, while another administrator has not used their invitation link
- **THEN** the assessment platform refuses both with 409 and the code `last_administrator`, and deactivates them once the other has enrolled

### Requirement: Removing the name of a staff member who left
An administrator SHALL be able to remove the display name and the email address of a deactivated staff member for good. Every audit record, mark, and intervention that named them SHALL still name them, by the same identifier, and nothing else that the assessment platform stores of them SHALL hold the name or the address, but for the name in a signature (`specs/platform/invigilation` "Signatures of the report"). Another staff member SHALL then be able to have the address.

#### Scenario: Name of a marker who left
- **WHEN** a staff member suspends an attempt, marks a response, and signs the report, and an administrator deactivates them and removes their name
- **THEN** the audit trail, the mark, and the suspension name the identifier they named before, and of every row of the database only that of the signature holds the name, and none holds the address

#### Scenario: Address given to someone else
- **WHEN** an administrator creates a staff member with the email address that was removed
- **THEN** the new staff member has another identifier, and the audit trail of the earlier one stays theirs alone

### Requirement: Name of an active staff member
The assessment platform SHALL refuse to remove the name of an active staff member with 409 and the code `staff_member_active`, and SHALL leave them as they were. Of a removal and an activation of one staff member at once, one SHALL be carried out whole and the other refused.

#### Scenario: Name of an invigilator at work
- **WHEN** an administrator removes the name of an active invigilator
- **THEN** the assessment platform refuses with 409 and the code `staff_member_active`, and the invigilator is returned with their name and address

#### Scenario: Removed and activated at once
- **WHEN** one administrator removes the name of a deactivated staff member while another activates them
- **THEN** either they are active with their name and address and the removal is refused, or they are deactivated without them and the activation is refused

### Requirement: Former staff member
A staff member whose name is removed SHALL be returned with neither a display name nor an email address, and SHALL stay deactivated: a change, a reset, and an activation of them SHALL be refused with 409 and the code `former_staff_member`. A second removal SHALL change nothing and leave no audit record.

#### Scenario: Former staff member activated
- **WHEN** an administrator changes, resets, and activates a staff member whose name is removed, each in its own request
- **THEN** each is refused with 409 and the code `former_staff_member`

#### Scenario: Name removed twice
- **WHEN** an administrator removes the name of a deactivated staff member twice
- **THEN** both answers give the staff member without a name, and the audit trail holds one removal
