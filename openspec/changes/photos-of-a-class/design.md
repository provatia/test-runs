# Photos of a class: design

## Context

`PUT /v1/candidate-records/{record}/photo` stores one photo, makes a small copy of it, and drops its metadata. Records are listed by group and by the start of a name or a reference.

## Decisions

### Assessment platform

#### One request for each photo

The page stores the photos with the operation that stores one, a few at a time. What fails is told for each photo, what was stored stays stored, and sending it again changes nothing.

*Alternative: an archive in one request.* 300 photos of a telephone are a gigabyte, which a lost connection would begin again, and its faults would need a report of their own.

#### The file is named by the reference

Photographers of schools name files by the number of the student, and so do the national examinations. A reference with a character that no file name holds, such as `/`, is matched to none; its photo is stored on the page of the candidate.

*Alternative: match by the name of the candidate.* Two candidates may share one.

#### Small before it is sent

The assessment platform keeps 400 pixels and drops the rest, so the browser makes that copy first. The platform still makes its own from whatever it is sent: it cannot trust that a client did.

*Alternative: send the photo as it is.* A class whose telephone photos have 4 MB each would take an hour on a line of 3 Mbit/s.

#### Filters, not a search by many references

The page asks for each reference with one request.

*Alternative: a request that takes a list of references.* It would be the only one of its kind, and 500 small requests take seconds.
