## ADDED Requirements

### Requirement: Photos of many candidates at once
In an organisation that holds photos, a staff member with `candidates:write` SHALL choose up to 500 photo files at once, each named by the reference of its candidate, whose capitals may be small. Before any is stored, the staff interface SHALL show each photo beside its candidate's name and reference, say which replace one held, and name each file it leaves out with the reason: no photo in it, no candidate of that reference, or a second file for one candidate.

#### Scenario: Photos of a class
- **WHEN** a teacher chooses ten files, of which `2027-0041.jpg` to `2027-0045.jpg` and `2027-0048.jpg` are photos of candidates, the first of whom holds one, `2027-0046.jpg` holds text, `2027-0074.jpg` names nobody, `2027-0042.png` is a second one, and `IMG_2214.jpg` came from a camera
- **THEN** six faces are shown beside six names, one is said to replace the photo held, the other four files are named each with its reason, and nothing is stored

#### Scenario: Organisation without photos
- **WHEN** a staff member opens the candidates of an organisation whose photos are off
- **THEN** nothing offers photos

### Requirement: Photos stored one by one
Once they are confirmed, the staff interface SHALL store each photo on its own and say how many are stored while it works. Where some are not, it SHALL name them with the reason, and store those alone when asked again.

#### Scenario: Network lost half-way
- **WHEN** the network fails after 120 of 300 photos are stored, and the teacher presses the button again once it is back
- **THEN** the page said that 120 were stored and 180 were not, and the 180 alone are sent

### Requirement: Photo made small before it is sent
The staff interface SHALL send of a photo a JPEG copy whose longer side is at most 400 pixels, turned as the file says, whether it stores one or many.

#### Scenario: Photos of a telephone on a slow line
- **WHEN** a teacher stores 300 photos of 4,000 by 3,000 pixels and 4 MB each
- **THEN** less than 30 MB are sent

### Requirement: Candidates who still lack a photo
The page of photos SHALL list the candidates who have an entry in an examination that is not closed and hold no photo, each with the way to their record.

#### Scenario: Two left
- **WHEN** 300 photos of the 302 candidates of an examination to come are stored
- **THEN** the page names the two without one
