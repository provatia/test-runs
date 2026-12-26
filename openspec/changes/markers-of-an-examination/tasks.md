## 1. A mark changed by its marker

- [ ] 1.1 Keep replaced marks: `replaced_at` and the generated column `counts` in `marks`, read wherever a mark counts, with the unique index on it. Check: the tests of `specs/platform/marking` pass unchanged, and one that inserts a second counted mark of a marker fails
- [ ] 1.2 Add `PUT /v1/responses/{response}/own-mark`, and give a response back to the marker of a mark that may be changed, with the mark, its tag, and its files. Check: a test for each scenario of `specs/platform/marking` "Mark changed by its marker", "Marks that their marker may change" "Mark that a colleague's differs from" and "Response that somebody else marked", and "Marker told that a mark stands at once"; a rank, an export, a release, and cohort scores read beside a response that awaits adjudication again
- [ ] 1.3 Name the last mark, as `last_mark`, with the marking progress, with a response taken, and with one marked, there the one before. Check: `specs/platform/marking` "Marks of an evening", and the plan of its query over 99,000 marks of 200 markers, which reads through the index of the marker's own
- [ ] 1.4 Name the last mark on the marking screen, and change it there. Check: the scenarios of `specs/platform/staff-interface/results` "Last mark within reach", in both languages, by keys and by pointer, at 320 px, and against the served platform
- [ ] 1.5 Describe it in `docs/platform-api/marking.md` with commands that run, in the diagram of its states, in `docs/platform-api/audit.md`, and in the staff guide in both languages. Check: the guide's commands run against a platform
- [ ] 1.6 Tell the marker of one of two marks nothing of whether they agree, neither in the answer to a mark nor in a count. Check: the scenarios of `specs/platform/marking` "Agreement kept from both markers" and "Marking progress"
- [ ] 1.7 Give nobody a response whose result is given up, and count it nowhere as one that awaits a mark. Check: the scenario of `specs/platform/marking` "Response whose result is given up"

## 2. The markers of an examination

- [ ] 2.1 Add `examination_markers`, and `GET` and `PUT /v1/examinations/{examination}/markers`, and give responses to whom it names. Check: a test for each scenario of `specs/platform/marking` "Markers of an examination" and "Marker who is not chosen any more"
- [ ] 2.2 Add the page that chooses them, reached from the settings and the marking. Check: the scenarios of `specs/platform/staff-interface/results` "Page of the markers of an examination", in both languages, and against the served platform
- [ ] 2.3 Describe it in `docs/platform-api/marking.md`, `docs/data-protection.md`, `docs/platform-api/audit.md`, and the staff guide in both languages. Check: the guide's commands run against a platform
