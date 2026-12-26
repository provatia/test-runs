## MODIFIED Requirements

### Requirement: Listing candidate records
The assessment platform SHALL list candidate records to a request with `candidates:read`, filterable by group, by the start of the name or of the reference, by the whole of the reference, both compared without regard to case, and by lacking a photo while the record has an entry in an examination that is not closed, each with its name, its reference, and whether it holds a PNP document and a photo.

#### Scenario: Search by reference
- **WHEN** an invigilator lists candidate records whose reference starts with `2027-00`
- **THEN** the candidate records `2027-0041` and `2027-0042` are returned and `2026-0007` is not

#### Scenario: One reference among those that begin with it
- **WHEN** 200 candidate records have references that begin with `1`, one of them `1` itself, and an invigilator lists those whose reference is `1`
- **THEN** that one alone is returned

#### Scenario: Photos that are still missing
- **WHEN** of three candidate records without a photo one has an entry in a draft, one in an open examination it was withdrawn from, and one in a closed examination alone, and an invigilator lists those that lack a photo
- **THEN** the first alone is returned
