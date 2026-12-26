## 1. Photos of a class

- [ ] 1.1 Add the filters `reference` and `lacks_photo` to `GET /v1/candidate-records`, each served by an index. Check: `specs/platform/candidates` "Listing candidate records", and the plan of each over 100,000 records
- [ ] 1.2 Make the small copy in the browser wherever a photo is stored. Check: `specs/platform/staff-interface/candidates` "Photo made small before it is sent", in Chromium, Firefox, and WebKit, with a photo that its metadata turns
- [ ] 1.3 Add the page of photos, reached from the candidates and from the settings that turn photos on. Check: the other scenarios of `specs/platform/staff-interface/candidates`, in both languages, at 320 px, and against the served platform with 300 photos
- [ ] 1.4 Describe it in `docs/platform-api/candidates.md` and in the staff guide in both languages. Check: the guide's commands run against a platform
- [ ] 1.5 Give a person their photo with the copy of what is held about them. Check: the scenario of `specs/platform/candidates` "Candidate who asks for their data"
- [ ] 1.6 Delete the photos that only a lost key opens as another is recorded. Check: the scenario of `specs/platform/operations` "Photos sealed under a lost key"
