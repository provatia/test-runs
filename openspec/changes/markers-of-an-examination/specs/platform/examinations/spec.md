## MODIFIED Requirements

### Requirement: What an examination awaits
With each examination it lists, and with one read alone, the assessment platform SHALL return what it awaits of the staff: the number of its entries that wait for admission; to a request that has `marks:write`, that of its responses that await a mark, or, without `marks:read`, of those its marker may mark; and to one that has `results:read`, that of its completed entries whose results are not released. With one read alone it SHALL return the number of its entries that are not withdrawn.

#### Scenario: What an invigilator is told
- **WHEN** a staff member holding only the invigilator role lists the examinations that await something in an organisation in which an entry of the first waits, a response of the second awaits a mark, and the results of the closed third are not released
- **THEN** the first alone is returned, without a number of responses to mark or of results to release

#### Scenario: What an invigilator who marks is told
- **WHEN** two marks settle a response, and one that differs from its first awaits adjudication, and a staff member holding the invigilator and the marker role, who gave the second mark of each, lists the examinations that await something, as does another holding both, who marked neither
- **THEN** the first is not returned the examination, which awaits nothing of them whether or not the two marks agree, and the other is, with 1 response to mark
