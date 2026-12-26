## MODIFIED Requirements

### Requirement: Write scopes of the conduct of an examination
Each of these scopes SHALL authorise these operations:

| Scope | Operations |
|---|---|
| `admission:write` | Admitting and refusing waiting entries, and seeing their photos |
| `invigilation:write` | Suspending, resuming, granting time, terminating, recording incidents, reading the quit password of Safe Exam Browser, and signing reports |
| `marks:write` | Listing the examinations to mark, reading marking progress, taking, reading, and returning responses, and recording and changing marks |

#### Scenario: Marking with the invigilation scope
- **WHEN** a platform credential with only `invigilation:write` takes a response to mark
- **THEN** the assessment platform refuses with 403 and names `marks:write`
