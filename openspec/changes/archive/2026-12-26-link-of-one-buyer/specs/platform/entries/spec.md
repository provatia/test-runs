## ADDED Requirements

### Requirement: Entry and code of one reference
The assessment platform SHALL limit, on request, the list of an examination's entries and its access codes to the one candidate of a reference, whose case counts, so that a system that enters its customers by their numbers there keeps neither the entry nor the code. A request for it without `candidates:read` SHALL be refused with 403 and the code `missing_scope`.

#### Scenario: Link of one buyer
- **WHEN** the credential of a shop reads the access codes of an examination limited to the reference `customer-1`, which has entries for `customer-1`, `Customer-1`, and `customer-10`
- **THEN** the code of `customer-1` alone is returned, with its link

#### Scenario: Entry of one buyer whose money was returned
- **WHEN** the entry of `customer-1` is withdrawn, and the shop reads the codes and then the entries of that reference
- **THEN** no code is returned, and the one entry, `withdrawn`, whose identifier its reinstatement takes

#### Scenario: Reference without candidate records
- **WHEN** a platform credential with `examinations:write` and `examinations:read`, and without `candidates:read`, limits either list to a reference
- **THEN** the assessment platform refuses with 403 and the code `missing_scope`, naming `candidates:read`

## MODIFIED Requirements

### Requirement: Disclosing access codes
The assessment platform SHALL return the access codes of a published examination, each with its entry's number and the link that enters with it (`specs/platform/candidate-interface` "Access code in the address"), a page at a time, to a request with `examinations:write` and to no other, with the candidate's name and reference where it also has `candidates:read`. Every other answer that discloses a code SHALL hold its link too.

#### Scenario: List for the examination room
- **WHEN** an invigilator reads the access codes of an examination with 30 entries
- **THEN** there are 30, each with an entry number, a reference, a name, an access code, and the link that enters with it

#### Scenario: List without candidate records
- **WHEN** a platform credential with `examinations:write` and without `candidates:read` reads the access codes of that examination
- **THEN** there are 30, each with an entry number, an access code, and its link, and no name or reference

#### Scenario: Link of a new code
- **WHEN** an invigilator adds a candidate record to a published examination, and then replaces the access code of the entry
- **THEN** each answer holds the code and the link that enters with it

#### Scenario: Access codes a page at a time
- **WHEN** an invigilator reads the access codes of an examination with 5 entries with a `limit` of 2, and follows the cursors
- **THEN** the pages hold 2, 2, and 1 codes, each entry's once

#### Scenario: Entry read without the scope
- **WHEN** a platform credential with only `examinations:read` retrieves an entry
- **THEN** the response holds no access code

### Requirement: What a list would change
On request, the assessment platform SHALL answer what a list would do, and change nothing: how many candidates it would enter and register, how many of its rows change nothing, how many name a withdrawn entry, which stays withdrawn, how many released results it changes, and, of each entry it changes, its room, values, and scores as they are now.

#### Scenario: Two corrected scores among three
- **WHEN** an administrator asks what a list would change that gives P001 398, P002 387, and P003 366 for `SKD`, of whose entries the first holds 398, the second 377, and the third none
- **THEN** the answer says that 1 row changes nothing, that P002 has 377, and that P003 has no score, and the entries hold what they held

#### Scenario: Somebody withdrawn in the list
- **WHEN** a list names P001, whose entry was withdrawn, and P004, who is not entered
- **THEN** P004 alone is entered, the entry of P001 is still withdrawn, and the answer says that 1 row names a withdrawn entry
