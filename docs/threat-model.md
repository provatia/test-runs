# Threat model

The threats to an examination that Provatia guards against, each with the requirement that rules it out, whose scenarios the tests name. What no requirement rules out stands below the table it belongs to, and under [Limits](#limits).

```mermaid
flowchart LR
  candidate["Candidate's browser"] -- "candidate session token" --> kernel["Kernel"]
  frame["Portable custom interaction, in a sandboxed frame"] -- "messages" --> candidate
  client["Client of a tenant"] -- "API credential" --> kernel
  candidate -- "access code, then entry token" --> platform
  staff["Staff member's browser"] -- "staff session and device cookies" --> platform["Assessment platform, a client of a tenant"]
  proctor["Client of an organisation, such as a proctoring service"] -- "platform credential" --> platform
  platform -- "API credential" --> kernel
  platform --> records[("An organisation's data, under row-level security")]
  kernel --> data[("A tenant's data, under row-level security")]
```

## Item exposure

A candidate learns a correct response, a scoring rule, or another delivery's content before the delivery's review policy allows it.

| Threat | Requirement |
|---|---|
| The candidate view of an item holds its correct response or its response processing | `specs/qti/content-inspection` "Content the candidate view omits" |
| The item view the kernel sends holds what the candidate view leaves out | `specs/kernel/candidate-session` "Candidate view" |
| A templated item shows its template rules, from which a candidate derives the correct response | `specs/kernel/candidate-session` "Candidate view" |
| The review of a completed attempt shows the correct responses or the score when the review policy withholds them | `specs/kernel/review` "Review after completion" |
| The place at which the staff interface puts the right choice of a gap, match, or word tells it to a candidate | `specs/platform/staff-interface/questions` "Order that candidates find" |
| The name of a choice, a match, a word, or a place, the order of the places on a picture, or how often a word may be used tells the right one to a candidate who reads the source of the page | `specs/platform/staff-interface/questions` "Nothing sent tells what is right" |
| The review shows a solution the test does not declare for review | `specs/kernel/review` "Review bounded by the test" |
| An answer during the attempt carries the explanation of a question | `specs/kernel/review` "Explanation of each question" |
| A candidate in a later part reads the feedback of a part that submits simultaneously | `specs/kernel/review` "No feedback of a part that submits simultaneously" |
| A credential that may not change deliveries gives an attempt the solutions | `specs/kernel/access` "Write scopes" |
| A candidate still answering learns the solutions from one who has finished | `specs/platform/results-release` "Solutions after the close" |
| A candidate still answering reads the solutions given to one who has finished | `specs/platform/results-release` "Solutions at completion" |
| A candidate who has read the solutions raises their rank or their row of the score board by another attempt | `specs/platform/ranks` "Rank by the first attempt" and `specs/platform/score-board` "Row by the first attempt" |
| An asset URL, changed to name another file, opens a picture of a question not yet reached, the model answer that a rubric block shows to scorers, the feedback of an answer, or an asset of another delivery | `specs/kernel/candidate-session` "Asset access for candidates" |
| A module of a portable custom interaction loads the pictures of the questions to come | `specs/kernel/candidate-session` "Files that an asset loads" |
| The name of a picture, such as `answer-is-two.svg`, tells the answer to a candidate who reads the source of the page | `specs/kernel/candidate-session` "Asset access for candidates" |

## Client manipulation

A candidate changes their time or their outcomes from the device the attempt runs on.

| Threat | Requirement |
|---|---|
| A response sent after a time limit, as from a device kept offline, extends the candidate's time | `specs/kernel/candidate-session` "Responses after a time limit" |
| A candidate stops the clock by disconnecting | `specs/kernel/candidate-session` "Kernel-enforced time" |
| A response the item does not accept reaches response processing | `specs/kernel/candidate-session` "Recording responses" |
| A change from a stale browser tab overwrites a newer response | `specs/kernel/candidate-session` "Stale candidate writes are refused" |
| A candidate writes on through a pause, while their time stands still | `specs/kernel/attempts` "Changes given before a suspension" |
| An item is submitted again after its attempts are exhausted | `specs/kernel/candidate-session` "Submitting an item" |
| A portable custom interaction's state fills the kernel's storage | `specs/kernel/candidate-session` "Interaction state size" |
| Whoever knows the issuer of a learning platform registered with the LTI tool fills the tool's database with logins that name long storage frames, 6.9 GB for each learning platform | `specs/lti/messages` "Name of a storage frame" |
| A candidate session token reaches another attempt | `specs/kernel/access` "Candidate session tokens" |
| A learner reads the titles of the tests, or opens a delivery that shows the correct responses, in the picker of the LTI tool | `specs/lti/deep-linking` "Deep linking request of a learner" |
| Whoever takes a shared computer after a learner opens the learner's answers, or starts an attempt in their name, by the page of the LTI tool that asked them | `specs/lti/launches` "Life of the choice of a further attempt" |
| A candidate session token reaches a management endpoint | `specs/kernel/access` "Candidate session tokens" |
| A candidate session token taken from a device stays usable after the examination day | `specs/kernel/access` "Candidate session token lifetime" |
| A candidate session token copied to a second browser continues the attempt beside the browser a client admitted | `specs/kernel/attempts` "Issuing candidate session tokens" |
| A candidate saves responses so long that ending the attempt, or reading its result beside others, takes the memory of the kernel instance | `specs/kernel/candidate-session` "Length of an attempt's responses", `specs/kernel/results` "Retrieving and listing results" |

The kernel cannot tell an answer that was on its way as a client suspended the attempt from one written after. So a candidate who has altered their page can change the answers, comments, and plays of the items open to them for 90 seconds of a pause, while their time stands still. They are given no item, submit none, and go to none meanwhile, and the activity trail tells each such change by its time, after that of the suspension.

## Breaks

A candidate uses the breaks an accommodation grants to gain time or to look an answer up, or loses by them what they are granted.

| Threat | Requirement |
|---|---|
| A candidate to whom no breaks are granted stops the clock with one | `specs/kernel/breaks` "Break not granted" |
| A candidate stays away for longer than the delivery allows, or takes a short break at each hard question | `specs/kernel/breaks` "Limit of breaks" |
| A candidate reads the questions while their clock stands still | `specs/kernel/breaks` "Break of a candidate" |
| A candidate ends the suspension of a client by returning from a break | `specs/kernel/breaks` "Returning from a break" |
| A client ends a candidate's break, and nothing shows that it was not the candidate | `specs/kernel/breaks` "Breaks recorded" |
| A copy of an earlier request that arrives late ends a candidate's break, or uses up the time of their breaks | `specs/kernel/breaks` "Break repeated or at once with another request" |
| An invigilator who resumes everyone, as after a fire alarm, starts the time of a candidate who is away on a break, or was as everyone was paused | `specs/platform/invigilation` "Examination resumed beside a break" |
| An invigilator ends a candidate's break, or holds them after it, and nothing shows who did | `specs/platform/invigilation` "Breaks in the record and the report" |
| A reader of the results of an examination learns who took breaks, and so of a disability | `specs/platform/invigilation` "Breaks kept from readers of results" |
| A reader of results learns from one that its candidate took breaks, and so of a disability | `specs/kernel/breaks` "Breaks recorded" |

## Tenant isolation

One tenant reads, changes, or learns of another tenant's data, or a credential acts beyond what it was issued for.

| Threat | Requirement |
|---|---|
| A request names another tenant's resource and is answered differently from one naming no resource | `specs/kernel/access` "Tenant isolation" |
| A transaction that does not name its tenant reads tenant data | `specs/kernel/access` "Tenant isolation" |
| The role of the work across tenants reads the data of one | `specs/kernel/access` "Tenant isolation" |
| A worker processing one tenant's deadline reads another tenant's rows | `specs/kernel/access` "Tenant isolation" |
| A teacher or a learner of a learning platform opens an examination of the organisation, whose tenant the LTI tool holds an API credential of | `specs/kernel/access` "One client that starts attempts" and `specs/lti/registrations` "Scopes of a registration's API credential" |
| An API credential performs an operation its scopes do not authorise | `specs/kernel/access` "Scopes" |
| A revoked API credential keeps authenticating | `specs/kernel/access` "Revoked and expired API credentials" |
| An API credential keeps authenticating after its expiry time | `specs/kernel/access` "Revoked and expired API credentials" |
| An API credential copied from the database, as from a backup, authenticates | `specs/kernel/access` "Secrets the kernel compares" |
| A client creates a tenant, or issues itself another API credential | `specs/kernel/operations` "Operator command line" |
| The use of a tenant tells whoever bills it more than two numbers, the attempts that started in a month and the bytes stored, such as who its candidates are | `specs/kernel/access` "Use of a tenant" |
| A suspended tenant keeps acting through its API credentials | `specs/kernel/access` "Tenant suspension" |
| A suspended tenant's candidates keep acting through their candidate session tokens | `specs/kernel/access` "Tenant suspension" |
| A tenant erasing a candidate erases another tenant's candidate of the same identifier | `specs/kernel/access` "Tenant isolation" |
| A transaction of the LTI tool that does not name a registration reads a learning platform's data, the subject claims of its learners included | `specs/lti/registrations` "Registration isolation" |
| A table of the LTI tool lacks the row-level security that shows each registration its rows alone | `specs/lti/registrations` "Registration isolation" |
| The role of the LTI tool that finds a registration by its issuer, before a launch is validated, reads the registration's API credential | `specs/lti/registrations` "Transactions before a registration is known" |
| A copy of the LTI tool's database, as from a backup, gives a tenant's API credential or a private signing key | `specs/services/secrets` "Secrets a service reads back" |
| Another account of the machine that holds an installation reads its passwords and keys, or a backup | `specs/services/operations` "Installation by one command" and "Backup by one command" |
| Who can write the LTI tool's database, without its key, makes a registration act with the API credential of another tenant | `specs/services/secrets` "Key of the secrets" |
| The key of a copy of the LTI tool's database, once known, opens the secrets for ever | `specs/services/secrets` "Replacement of the key" |
| A client counts, from the gaps between the event positions it reads, the events of the other tenants on its database, which share the sequence a position is a number of | `specs/kernel/events` "Positions reveal no other tenant's activity" |

## Candidate files

A file a candidate uploads as a response exhausts storage, reaches someone it should not, or runs as a page.

| Threat | Requirement |
|---|---|
| A candidate uploads a file large enough to exhaust storage | `specs/kernel/candidate-session` "Candidate files" |
| A candidate uploads a file of a media type the interaction does not accept | `specs/kernel/candidate-session` "Candidate files" |
| A candidate, or a client without `results:read`, downloads a file of another attempt | `specs/kernel/candidate-session` "Access to candidate files" |
| A recording interaction's response is a file of another kind, which a marker would open as a recording | `specs/kernel/candidate-session` "Files of portable custom interactions" |
| An uploaded HTML file, opened by a reviewer, runs script in the kernel's origin | `specs/kernel/candidate-session` "Candidate files are downloaded" |

## Erased candidates

A candidate erased at their institution's request stays identifiable from what the kernel, the LTI tool, or the assessment platform keeps.

| Threat | Requirement |
|---|---|
| The kernel keeps the candidate identifier, a digest of it, the PNP document, an idempotency key, or a file of an erased candidate | `specs/kernel/attempts` "Completion of an erasure" |
| The LTI tool keeps an erased candidate's attempts with the learner's subject claim, and their scores and score timestamps, those of a delivery deleted before the erasure among them | `specs/lti/personal-data` "Attempts erased or deleted" |
| The assessment platform keeps the name, the reference, the candidate identifier, or a mark's comment of an erased candidate | `specs/platform/candidates` "Completion of an erasure" |
| The scores that a rank still counts of an erased candidate tell whose they are | `specs/platform/ranks` "Erased candidates in a rank" |
| The assessment platform keeps what an incident tells of an erased candidate | `specs/platform/candidates` "Erasure of a candidate record" |
| Staff write about one candidate in an incident of a room, which stays when that candidate is erased | `specs/platform/staff-interface/invigilation` "What happened to a room, written down once" |

## Candidates' photos

A candidate's photo, which an organisation holds where an administrator turns photos on, reaches someone who does not admit its candidate, says more than the face, or outlives its use.

| Threat | Requirement |
|---|---|
| An organisation that never chose to hold photos holds one | `specs/platform/candidates` "Photo of a candidate record" |
| A platform credential, or a staff member who is not an administrator, turns photos on | `specs/platform/candidates` "Photos held by choice" |
| A file made to take an instance's memory as it is decoded | `specs/platform/candidates` "Photo of a candidate record" |
| A photo tells where, when, or with what it was taken, by the metadata of its file | `specs/platform/candidates` "Photo stored without its metadata" |
| A photo is read long before its candidate's examination, or by a client that admits no one, such as a proctoring service | `specs/platform/candidates` "When a photo is shown" |
| A photo is read, and no record says by whom | `specs/platform/audit` "Disclosures recorded" |
| A photo is kept after its retention, or after photos are turned off | `specs/platform/candidates` "Photo retention", "Photos held by choice" |
| A photo stays after its candidate record is erased | `specs/platform/candidates` "Erasure of a candidate record" |

## Closed examinations

What is kept of candidates after an examination outlives its use, or goes though somebody still needs it.

| Threat | Requirement |
|---|---|
| A closed examination, with its answers and results, is kept after the retention its organisation chose | `specs/platform/examinations` "Retention of closed examinations" |
| A candidate stays registered when the last examination that held them is gone | `specs/platform/candidates` "Candidate records left by a retention" |
| A platform credential, or a staff member who is not an administrator, has examinations deleted | `specs/platform/examinations` "Retention of closed examinations" |
| A retention given by mistake, or by someone at an administrator's unlocked screen, deletes years of examinations at once | `specs/platform/examinations` "Retention of closed examinations", "Day an examination is deleted" |
| An examination is gone, and no record says by which setting, and whose | `specs/platform/audit` "Retentions recorded" |
| A failure half-way leaves results in the kernel that no examination names | `specs/platform/examinations` "Retention through a failure" |

## Third-party interaction code

Code carried in content runs in the candidate's browser with the candidate's authority, or changes after the content is reviewed.

| Threat | Requirement |
|---|---|
| An item body carries a `script` element that the player would run | `specs/qti/content-model` "Markup restricted to the QTI HTML subset" |
| An item body carries an event-handler attribute | `specs/qti/content-model` "Markup restricted to the QTI HTML subset" |
| An item body carries a URL with a scripting scheme | `specs/qti/content-model` "Markup restricted to the QTI HTML subset" |
| Content kept as written, such as a portable custom interaction's markup, opens an unsandboxed browsing context | `specs/qti/content-model` "Markup kept as written" |
| A portable custom interaction reads the candidate session token, the host page, or its storage, or calls the candidate API with the candidate's authority | `specs/player/portable-custom-interactions` "Isolation" |
| A portable custom interaction sends its frame to another site, with the question and the answer in the address | `specs/player/portable-custom-interactions` "Frame kept on the page" |
| A portable custom interaction loads its module from another site, which can change it after the content is reviewed and learns which candidates load it | `specs/qti/content-packages` "Module locations are files of the package" |
| Content loads a file from another site, which learns who is shown it | `specs/qti/content-packages` "Assets are files of the package", `specs/player/rendering` "Content loads from the kernel alone" |
| A stylesheet, of a package or uploaded alone, does so by `@import` or `url()` | `specs/qti/content-packages` "Stylesheets load files of the package", "Parts of images in stylesheets"; `specs/kernel/content-repository` "Assets" |
| It hides the URL in an encoding such as ISO-2022-JP or Shift JIS, which a browser reads and the library does not | `specs/qti/content-packages` "Stylesheets are UTF-8" |
| A sound or a film is a playlist, whose parts another site holds | `specs/qti/content-packages` "Playlists are rejected"; `specs/kernel/content-repository` "Assets" |

## The microphone

A candidate's voice is recorded where they do not know it, by code other than the player's and the start page's, or kept where another reads it; or the candidate is filmed, which Provatia never does.

| Threat | Requirement |
|---|---|
| A portable custom interaction of the content records the candidate | `specs/player/rendering` "Microphone for the recording interaction alone" |
| A page of the candidate interface gives the microphone to a frame of another origin | `specs/platform/candidate-interface` "Microphone of the candidate pages" |
| A page or its content films the candidate in Safe Exam Browser for Windows, which grants every request for the camera | `specs/platform/candidate-interface` "Microphone of the candidate pages" |
| The recording interaction records before the candidate is told, or during the preparation | `specs/player/rendering` "Recorded spoken answer" |
| A question, a response, or a result stays in the browser's cache of a shared computer | `specs/services/operations` "Answers a browser does not keep" |
| A recording that a reload cut off stays on a shared computer for the next candidate | `specs/player/rendering` "Recording lost with the page" |
| The recording of the device check on the start page leaves the browser, or stays on a shared computer for the next candidate | `specs/platform/candidate-interface` "Recording of the device check" |

## Staff sign-in

Someone other than a staff member signs in as them or acts with their staff session, or keeps them from signing in.

| Threat | Requirement |
|---|---|
| A staff member's password is guessed by repeated sign-ins | `specs/platform/sign-in` "Failed sign-ins" |
| Guessing goes on, 40 guesses an hour, until it finds the password | `specs/platform/sign-in` "Failed sign-ins" |
| A burst of sign-ins sent together has more guesses checked than a count allows before its refusal | `specs/platform/sign-in` "Failed sign-ins" |
| Whoever holds a staff session guesses the password by changing it | `specs/platform/sign-in` "Failed password changes" |
| A one-time password seen on the staff member's screen or on the way is replayed for a sign-in | `specs/platform/sign-in` "One-time password acceptance" |
| A one-time password is replayed to change the password | `specs/platform/sign-in` "Changing a password" |
| A script of a page, or another site, reads or receives the staff session cookie | `specs/platform/sign-in` "Staff session cookie" |
| A stolen staff session cookie is used after the staff member has stopped working | `specs/platform/sign-in` "Staff sessions" |
| A sign-in link that was used, or the code that completed its enrolment, gives whoever comes upon it a staff session | `specs/platform/sign-in` "Staff session from an enrolment" |
| A staff session left open on a shared computer stays usable once the next staff member has signed in there | `specs/platform/sign-in` "Staff sessions" |
| A stolen staff session cookie stays usable once the staff member changes their password | `specs/platform/sign-in` "Changing a password" |
| Whoever sits down at an administrator's unlocked screen makes a colleague an administrator, or takes over their address | `specs/platform/sign-in` "Confirming who one is" |
| Whoever holds an administrator's staff session issues a platform credential that outlasts it | `specs/platform/sign-in` "Confirming who one is" |
| Whoever took a staff session cookie waits until the staff member confirms who they are, and acts on it | `specs/platform/sign-in` "Cookie after a confirmation" |
| A staff session forgotten on another computer stays usable until it expires | `specs/platform/sign-in` "One's own staff sessions" |
| A staff member ends the staff session of a colleague | `specs/platform/sign-in` "One's own staff sessions" |
| A sign-in checked against the password a change then replaced keeps its staff session | `specs/platform/sign-in` "Changing a password" |
| A sign-in begun with an email address that a change then replaced keeps its staff session | `specs/platform/staff` "Changing an email address" |
| A stolen device cookie authorises a request | `specs/platform/sign-in` "Device cookies" |
| A stolen computer's device cookie gives its holder a count of failed sign-ins of their own | `specs/platform/sign-in` "Device cookies" |
| A person on the network answers a staff member's browser over HTTP, as when the address is typed without `https`, and reads the password and the code typed into the sign-in page | `specs/services/operations` "HTTPS alone" |
| A person on the network reads the access token and the scores that the LTI tool sends to a learning platform registered with an `http` address | `specs/lti/registrations` "Endpoints over HTTPS" |
| A page of another site makes a signed-in staff member's browser change something | `specs/platform/api-conventions` "Requests with a staff session from another origin" |
| Sign-ins failed by someone else keep a staff member out on the day of an examination, or at a computer that colleagues share | `specs/platform/sign-in` "Failed sign-ins", "Device cookies" |
| A sign-in's answer shows whether an email address is a staff member's | `specs/platform/sign-in` "Sign-in" |
| Sign-ins sent faster than they are checked, whose senders need not wait, take an instance's memory and keep the staff out long after they end | `specs/platform/sign-in` "Sign-ins at once" |
| One address sends sign-ins without end, which take the turns of the staff of every organisation | `specs/platform/operations` "Password requests of one address" |
| A refused sign-in's answer shows that someone is guessing a staff member's password | `specs/platform/sign-in` "Failed sign-ins" |
| The time of a refused sign-in shows which email addresses are staff members' | `specs/platform/sign-in` "Delay of a refused sign-in" |
| A link, a password, a code, a secret, or a device cookie of a staff member is kept in a log record, a record, an event, or another answer than the one that discloses it | `specs/platform/sign-in` "Secrets of staff members" |

Not ruled out: a staff member who types a password and a code into another's page gives both away. The code is accepted once and for at most 60 seconds, so the page's owner signs in at once or not at all; a passkey, which a browser gives to its own site alone, would rule it out, and the [proposal](../openspec/changes/archive/2026-12-25-provatia/proposal.md) leaves passkeys out.

Nor is it ruled out that whoever comes upon an invitation or a reset link before the staff member it is for uses it, and is signed in as them. The staff member, whose link is then refused, asks for a reset, which ends what the other set up.

## Admission

Someone takes an attempt that is another candidate's, or one no invigilator admitted.

| Threat | Requirement |
|---|---|
| An access code is guessed by entering many | `specs/platform/entries` "Access codes" |
| A candidate's access code, seen by another person before the examination, is used by them | `specs/platform/entries` "Replacing an access code" |
| Another person has started a candidate's attempt with their access code, and hands it in | `specs/platform/entries` "Somebody else who has started with the code" |
| Another person enters a candidate's access code while the candidate takes the attempt, and interrupts it or reads it | `specs/platform/admission` "Readmission" |
| Another person who entered a candidate's access code is given the attempt by an admission of the whole room | `specs/platform/admission` "Admitting every waiting entry" |
| An attempt moved to a second browser goes on in the first as well, as with a helper outside the room | `specs/platform/admission` "Readmission" |
| A copy of a candidate session token is used in another browser beside the candidate's | `specs/platform/admission` "Candidate session token after admission" |
| A candidate who waits takes the attempt before an invigilator admits them | `specs/platform/admission` "Readmission" |
| A person refused at the door reads the candidate's name with the entry token they were refused with | `specs/platform/admission` "How an entry token ended" |
| A person refused at the door acts as the candidate with that entry token | `specs/platform/admission` "How an entry token ended" |
| A candidate who waits starts an attempt before an invigilator admits them | `specs/platform/admission` "Start refused" |
| A person who holds a candidate's access code starts the attempt before the examination, or outside its room, in an examination that asks for a start code | `specs/platform/admission` "Start with a start code" |
| A start code is guessed: it has 30 bits, and two codes, of this period and the one before, are accepted, so a guess succeeds with a chance of 1 in 2^29, each guess a start with an admitted entry token | `specs/platform/admission` "Start with a start code" |
| A start code read out once is used two periods later, or in another examination | `specs/platform/admission` "Start with a start code" |
| An invigilator, or the staff of another examination's room, releases a start code | `specs/platform/access` "Write scope of coordination" and `specs/platform/assignments` "Operations on an examination within the assignments" |
| A start code is released days before the examination, and passed on | `specs/platform/admission` "Releasing a start code" |
| A report of an examination is signed by a program, as a proctoring service, in the name of nobody | `specs/platform/invigilation` "Signing the report" |
| A report is changed after its staff signed it, and still reads as signed | `specs/platform/invigilation` "Signatures of the report" |
| A candidate moved to a make-up examination takes the first one with their old access code | `specs/platform/admission` "Code of a moved entry" |
| A browser that entered a candidate's access code earlier starts the attempt after the code is entered in another, before the candidate's start | `specs/platform/admission` "Entry by access code" |
| A candidate has the kernel start an attempt past the assessment platform, beyond the attempt limit or outside the window | `specs/kernel/access` "Candidate session tokens" |
| A candidate saves responses so long that the completion of no attempt of the organisation is read any more | `specs/platform/operations` "Following the kernel" |
| Whoever knows the address alone, without an account or an access code, takes the memory of an instance with a few long requests, and ends it for everybody | `specs/platform/api-conventions` "Bodies without an account" |
| A candidate takes the memory of a kernel instance with a few requests of very many values | `specs/services/api-conventions` "JSON nesting" |
| A client takes the memory of an instance with a body of many strings that hold U+0000 under a long name | `specs/services/api-conventions` "JSON nesting" |
| A package of a few kilobytes, whose files expand to thousands of times that, takes the memory of an instance and ends it for everybody | `specs/qti/content-packages` "Archive limits", "Limit on all files", "Memory for the documents", "Size of a stylesheet" |
| An author delivers tests whose documents take the most memory for their length, and their candidates start at the same moment, which ends the kernel instance for everybody | `specs/kernel/content-repository` "Memory of the tests of attempts" |
| An attempt the kernel started that no entry names, as after a start that failed, goes on after the examination | `specs/platform/examinations` "What a close does" |

## Safe Exam Browser

A candidate of an examination taken in Safe Exam Browser answers from another browser, where other sites and programs are at hand.

| Threat | Requirement |
|---|---|
| A candidate session token copied out of Safe Exam Browser saves responses from an ordinary browser | `specs/kernel/safe-exam-browser` "Requests of an open attempt checked" |
| A request carries the headers Safe Exam Browser sent with another request, or hashes of a key the delivery does not list | `specs/kernel/safe-exam-browser` "Hashes of Safe Exam Browser" |
| A candidate reads the delivery's keys and computes the hashes in another browser | `specs/kernel/safe-exam-browser` "Keys of a delivery" |
| An entry token copied out of Safe Exam Browser takes the attempt on in an ordinary browser | `specs/platform/safe-exam-browser` "Attempt suspended outside Safe Exam Browser" |
| A person who types a candidate's access code in an ordinary browser stops the candidate's attempt in Safe Exam Browser | `specs/platform/safe-exam-browser` "Attempt suspended outside Safe Exam Browser" |
| A candidate reads the configuration, computes its Config Key, and sends it from another browser | `specs/platform/safe-exam-browser` "Browser Exam Keys of an examination" |
| A person reads an examination's configuration at an address the assessment platform did not give them | `specs/platform/safe-exam-browser` "Configuration served to the examination's candidates" |
| A candidate quits the browser in the middle of the attempt, uses the computer, and comes back; or switches the computer off and opens the browser again | `specs/platform/safe-exam-browser` "Quit password" |
| A candidate guesses the quit password from its SHA-256 in the configuration, at 60 random bits, or knows it from another examination | `specs/platform/safe-exam-browser` "Quit password" |
| A client that only reads examinations, or the staff of another examination's room, reads the quit password | `specs/platform/safe-exam-browser` "Reading the quit password", `specs/platform/assignments` "Operations on an examination within the assignments" |
| A person who is given the configuration reads a candidate's details in it | `specs/platform/safe-exam-browser` "Configuration served to the examination's candidates" |
| A request from another browser goes on while the kernel cannot be reached to suspend the attempt | `specs/platform/safe-exam-browser` "Suspension through a kernel failure" |

## Organisations and platform credentials

One organisation reads, changes, or learns of another's data in the assessment platform, or a platform credential or a staff member acts beyond their scopes.

| Threat | Requirement |
|---|---|
| A request names another organisation's resource and is answered differently from one naming no resource | `specs/platform/organisations` "Organisation isolation" |
| A transaction that does not name its organisation reads organisations' data | `specs/platform/organisations` "Organisation isolation" |
| A table of an organisation's data lacks the row-level security that shows each organisation its rows alone | `specs/platform/organisations` "Organisation isolation" |
| The role that finds an organisation for a sign-in or an access code reads the organisation's data | `specs/platform/organisations` "Organisation isolation" |
| A client counts another organisation's activity from the positions of the event log | `specs/platform/events` "Positions reveal no other organisation's activity" |
| A platform credential performs an operation its scopes do not authorise | `specs/platform/access` "Scopes" |
| Whoever takes the platform credential of a system that enters candidates, such as a shop's, closes an examination, or moves candidates out of it while they write | `specs/platform/access` "Write scope of entries" |
| A staff member performs an operation their roles do not give | `specs/platform/access` "Roles" |
| A staff member assigns themselves to an examination that they did not create, or to a room of it | `specs/platform/assignments` "Assignments of a staff member" |
| The staff of one room admit, refuse, or terminate another room's candidate, or read their access code, photo, or PNP document | `specs/platform/assignments` "Operations within the assignments" |
| The staff of one room list another room's entries, access codes, or candidate records | `specs/platform/assignments` "Lists within the assignments" |
| A staff member moves another room's candidate into their own room, and so reads their photo and access code | `specs/platform/assignments` "Room given within the assignments" |
| A staff member enters a candidate outside their rooms, and so reads the new entry's access code | `specs/platform/entries` "Entries" |
| A staff member enters another room's candidate in an examination of their own, by their identifier or by a group, and so reads their record and photo | `specs/platform/assignments` "Entering candidates within the assignments" |
| The staff of one room change, publish, close, or delete an examination that other rooms take | `specs/platform/assignments` "Operations on the whole of an examination" |
| A staff member removes the last room of an examination, and so is bound by no assignment | `specs/platform/assignments` "Last room of an examination" |
| A platform credential issues itself another, or creates a staff member to act as | `specs/platform/access` "Administration of staff and platform credentials" |
| Whoever may read a candidate's record alone reads their answers, marks, and incidents in the copy of what is held about them | `specs/platform/candidates` "Copy of what is held about a candidate" |
| A revoked platform credential keeps authenticating | `specs/platform/access` "Revoked and expired platform credentials" |
| A platform credential keeps authenticating after its expiry | `specs/platform/access` "Revoked and expired platform credentials" |
| The staff or a platform credential of one organisation reads its results without end, which takes an instance's memory and the time of the kernel from every other organisation | `specs/platform/results` "Turns of reading results" |
| A platform credential sent in a URL is kept by a proxy's log | `specs/platform/api-conventions` "Platform credentials are sent as bearer tokens" |

Not ruled out: whoever takes the credential of a [shop](platform-api/selling.md) reads each candidate's access code, which the shop has to hand on, and enters as them: at once where an examination admits automatically, and elsewhere once an invigilator lets them in. The audit trail names the credential and the examination at each reading of codes, so that whoever revokes it knows which codes to [replace](staff-guide.md#access-codes).

## Marking

A marker learns whose response they mark or what another marker gave it, or marks a response that is not theirs to mark.

| Threat | Requirement |
|---|---|
| A taken response names its candidate, entry, attempt, or result | `specs/platform/marking` "What a marker is shown" |
| Another answer to a marker, such as a refusal or the name of a file, names whose response it is | `specs/platform/marking` "What a marker is shown" |
| The identifier of a response or of its file tells a marker who saw a candidate leave whose it is | `specs/platform/marking` "Nothing of when a candidate answered" |
| A second marker is shown that the response has a mark, or its values | `specs/platform/marking` "What a marker is shown" |
| An adjudicator learns who gave the two marks they decide between | `specs/platform/marking` "Adjudication" |
| One marker gives both marks of a response, or adjudicates their own | `specs/platform/marking` "Adjudication" |
| A marker reads a response another has taken | `specs/platform/marking` "Reading a taken response" |
| A marker downloads a file of a response they have not taken | `specs/platform/marking` "What a marker is shown" |
| A marker records a mark for a response that passed to another | `specs/platform/marking` "Recording a mark" |
| A mark exceeds the maximum the item declares | `specs/platform/marking` "Recording a mark" |

## Results and exports

A result is read before its release or by someone it is not for, or a file of results acts on the computer that opens it.

| Threat | Requirement |
|---|---|
| A candidate reads their result before its release | `specs/platform/results-release` "Results are held back" |
| The copy of what is held about a candidate tells them a result before its release | `specs/platform/candidates` "Results left out of a copy" |
| A candidate reviews their attempt, once another entry is released, with a candidate session token of the examination | `specs/platform/results-release` "Review after release" |
| A candidate whose results are released reviews another candidate's attempt | `specs/platform/results-release` "Review after release" |
| Whoever releases results changes a score | `specs/platform/access` "Write scopes of results and records" |
| A candidate ended for misconduct is ranked again, and nobody learns who had it so | `specs/platform/invigilation` "Record of a lifting" |
| Whoever enters candidates gives one a better score of an earlier stage, which the final score weighs | `specs/platform/entries` "Score from elsewhere" |
| A staff member without `results:release` has the results of an examination held in a room shown at once, or, without `content:read` either, the solutions of a test | `specs/platform/examinations` "Practice examination" |
| An invigilator without `content:read` reads the solutions of a test by putting it in an author's draft of a practice examination that shows them | `specs/platform/examinations` "Practice examination" |
| A released candidate reads more than the examination lets its candidates read | `specs/platform/results-release` "What a candidate reads" |
| A candidate reads a comment its marker wrote for staff, once the examination shows comments | `specs/platform/marking` "Marker told who reads the comment" |
| A candidate's name or reference runs as a formula in the spreadsheet program that opens an export | `specs/platform/candidates` "Names and references are not formulas" |
| A text a test gives an outcome runs as a formula in the spreadsheet program that opens the results | `specs/platform/results` "Exported outcomes are not formulas" |
| An answer that a candidate typed runs as a formula in the spreadsheet program that opens the table of the answers | `specs/platform/results` "Exported outcomes are not formulas" |
| A staff member without `content:read` reads the questions and right answers of a test that is still held in the table of the answers | `specs/platform/results` "Content in the table of the answers" |

A staff member with `examinations:write` and `entries:write` alone may create a practice examination and enter candidates in it, whose results are released as each attempt is completed. They choose any test of the item bank, so a candidate they add reads the score of a test that is also held in a room, and with several attempts or entries finds by it which answers are right. The questions themselves were theirs to show before. The attempts of every other examination stay as they were: a release by staff, and admission by an invigilator with results at completion need `results:release`, the solutions at completion need it or `content:read`, which reads them in the item bank, and the staff member still reads no result, which needs `results:read`. Whoever adds a candidate to a practice examination that an author published with solutions can read those of its one test, which the author chose to show, and cannot put another test in its place. The audit trail names who created and published each examination.

## Score board

A score board discloses personal data to anyone with its address: each released result, by an entry number that names nobody, which the organisation turns on by an administrator's choice. What it leaves for someone to learn is who stands behind a number.

| Threat | Requirement |
|---|---|
| A person who is not staff reads a candidate's name, reference, access code, or the identifier or times of an attempt from a board | `specs/platform/score-board` "Board names no candidate" |
| A board is read once staff turned it off, or tells an examination without one from one that does not exist | `specs/platform/score-board` "Board reachable only while on" |
| A candidate learns whether an answer is right from a value that moves as they answer | `specs/platform/score-board` "What the board shows" |
| Many readers of a board, or one who asks for page after page, make the platform read its database or the kernel as often | `specs/platform/score-board` "Readings of a board" |
| An entry number tells whose entry it is by the order of the candidates' names or references | `specs/platform/entries` "Entry numbers" |
| A board is turned on by staff who may not release results, or after candidates started without being told of it | `specs/platform/score-board` "Score board setting" and "Score board turned on before the publication", `specs/platform/candidate-interface` "Score board told to the candidate" |

Not ruled out: a row that appears on the board soon after a person known to the reader ends their attempt can tell that it is theirs, since results are released as each attempt ends. The staff interface says so beside the switch that turns the board on (`specs/platform/staff-interface/examinations` "Settings of an examination by when they act"), and the organisation weighs it before it does.

## Score reports

A score report discloses personal data to whoever holds its number: the candidate's name, the examination's title, the completion date, and the values of a released result, which the candidate shows to whom they choose, such as an employer, and which an organisation turns on by an administrator's choice (`specs/platform/score-reports` "Reports of an examination"). A report is signed under the organisation's report key, an Ed25519 key whose private part is sealed under the key of `PROVATIA_PLATFORM_SECRET_KEY`, so that a forged one fails against the keys the organisation publishes.

| Threat | Requirement |
|---|---|
| A person who holds a number reads the candidate's reference, access code, or the identifier of an attempt or of the candidate, or an outcome the report does not show | `specs/platform/score-reports` "Looking up a report" |
| A person finds reports by trying numbers, of 80 bits, or tells an erased report from one never issued | `specs/platform/score-reports` "Report numbers" |
| A printed report is changed, its score, maximum, or title, or one is made for a result never released | `specs/platform/score-reports` "Signed statement of a report" |
| A report keeps showing a score that was corrected | `specs/platform/score-reports` "Report withdrawn when its values change" |
| A report keeps showing a name that was corrected | `specs/platform/score-reports` "Report withdrawn when its values change" |
| A candidate removed for misconduct shows a report of the attempt | `specs/platform/score-reports` "No report of a terminated attempt" |
| An entry token reads the report of another entry | `specs/platform/score-reports` "Report downloaded by its candidate" |
| A candidate has the assessment platform print a report's document in words they chose | `specs/platform/score-reports` "Report downloaded by its candidate" |
| An entry token downloads the document of another entry's report | `specs/platform/score-reports` "Report downloaded by its candidate" |
| Whoever prints an examination's reports learns who was absent in a room that their assignments leave out | `specs/platform/score-reports` "Candidates without a report listed" |
| A key whose private part leaked goes on signing statements that verify | `specs/platform/score-reports` "Report key revoked" |
| A withdrawn report passes for one that is signed and no longer kept, once a letter of the number in its address is changed | `specs/platform/score-reports` "Statement that says nothing" |
| The lookup page tells the server, or its log, what the statement of a report holds | `specs/platform/score-reports` "Statement kept in the browser" |
| A report outlives the erasure of its candidate | `specs/platform/score-reports` "Reports erased with their results" |

Not ruled out: whoever holds a number, from a report the candidate showed them or a photograph of it, reads the report as long as it is issued, and nothing tells the candidate who did. A lookup takes no token, so the assessment platform counts no failures: the 80 bits of a number bound guessing, and the proxy in front of the services bounds the lookups one address sends ([In front of the services](installing.md#in-front-of-the-services)). A QR code printed before a key's revocation verifies only on the lookup page from then on, which that page says. Whoever administers the PostgreSQL server and holds the key of `PROVATIA_PLATFORM_SECRET_KEY` can sign a statement in the organisation's name.

## Content of the item bank

Someone without `content:read` reads an item, as before candidates have taken it, or what an author wrote or uploaded harms who opens it.

| Threat | Requirement |
|---|---|
| A staff member who chooses a test for an examination reads its items | `specs/platform/access` "Tests named without their content" |
| The result of an attempt shows the responses, or a file, to a client that may read results alone | `specs/platform/results` "Outcomes without content" |
| A staff member who releases results reads the questions and their key in a result while candidates still answer them, or reads the item bank | `specs/platform/results` "Answers of a result" |
| Nobody knows which of them read the key of a test in a result | `specs/platform/audit` "Reading of questions recorded" |
| The observation of an examination shows its invigilators the titles or the bodies of its items | `specs/platform/invigilation` "Observing an examination" |
| A text of a question carries a script, an event handler, or a scripting URL to candidates | `specs/platform/questions` "Texts of a question" |
| A drawing that can run a script is uploaded as a picture | `specs/platform/questions` "Files of a question" |
| A drawing that an import brought runs a script with the staff session of who opens its address | `specs/services/operations` "Answers a browser does not run" |
| A picture whose header states more pixels than an instance has memory for exhausts it | `specs/platform/questions` "Memory of a picture" |
| A photograph tells candidates where it was taken | `specs/platform/questions` "Pictures stored" |
| A question is changed under an examination that offers it | `specs/platform/questions` "Changing a question" |
| A question of a test is exchanged under an examination that offers the test | `specs/platform/item-bank` "Exchanged questions" |
| Two authors exchange questions of one test at once, and one undoes unseen what the other did | `specs/platform/item-bank` "Exchanged questions" |
| Nobody knows who changed a right answer | `specs/platform/audit` "Questions recorded" |
| Questions are known before the day, and nobody can say who had read them | `specs/platform/audit` "Reading of questions recorded" |
| The next person at a shared computer reads a question, with its right answer, a question set, or the choices for a template that an author began and did not store | `specs/platform/staff-interface/actions` "Long entries outlive the browser" |
| The question of a preview left open stays, and is listed to others | `specs/platform/item-bank` "Previews are removed" |

## Records

Who did what is hidden or lost, or a record discloses what it is of.

| Threat | Requirement |
|---|---|
| The name or the address of a staff member who left stays in the database after an administrator removed it, or what they did no longer tells that one person did it | `specs/platform/staff` "Removing the name of a staff member who left" |
| An audit record is changed or deleted | `specs/platform/audit` "Audit trail is unalterable" |
| The deletion of an examination removes the records of what was done to it | `specs/platform/audit` "Audit trail is unalterable" |
| A change takes effect without its audit record | `specs/platform/audit` "Change and record together" |
| An intervention the kernel carried out leaves no record when its answer is lost | `specs/platform/audit` "Change and record together" |
| Content enters the item bank, and no record says who brought it, when the answer to its import is lost | `specs/platform/audit` "Imports, assemblies, and outcomes recorded first" |
| Access codes are read, or everything held about a candidate is taken out, and no record says by whom | `specs/platform/audit` "Disclosures recorded" |
| Requests beyond a client's scopes go unnoticed | `specs/platform/audit` "Refusals for a missing scope recorded" |
| A client that repeats a request beyond its scopes buries the audit trail under its refusals | `specs/platform/audit` "Refusals for a missing scope recorded" |
| The audit trail names a candidate, or holds an access code, a mark, or content | `specs/platform/audit` "Audit records hold no secret and no name" |
| An event names a candidate, or holds an access code, a token, a mark, or a text someone wrote | `specs/platform/events` "Events hold no secret and no name" |
| The log holds an access code, a token, or a candidate's name or reference | `specs/platform/operations` "Log contents" |
| A copy of the database, as from a backup, gives the organisation's API credential, a two-step verification secret, an access code, a start code, a quit password, a photo, or the private part of a report key | `specs/services/secrets` "Secrets a service reads back" |
| The key of a copy of the kernel's database, once known, opens the credentials of CAT engines for ever | `specs/services/secrets` "Replacement of the key" |
| The key of a copy of the database, once known, opens the secrets for ever | `specs/services/secrets` "Replacement of the key" |
| A copy of the database gives a platform credential's secret or an entry token | `specs/platform/operations` "Secrets the assessment platform compares" |

## Pages of the assessment platform

Another site shows a page of the assessment platform as its own, runs a script in it, or reads what it reads.

| Threat | Requirement |
|---|---|
| The document of an item, or a file a candidate uploaded, runs a script with the staff session of who opens its address | `specs/services/operations` "Answers a browser does not run" |
| Another site frames the staff interface, so that a staff member's click does what they do not see | `specs/platform/staff-interface/navigation` "Content of the page is restricted" |
| The staff interface runs a script of another origin | `specs/platform/staff-interface/navigation` "Content of the page is restricted" |
| An access code in the address of a printed QR code reaches a log, another site, or whoever reads the page's address later | `specs/platform/candidate-interface` "Access code in the address" |
| Another site frames the candidate pages, and has an access code entered there | `specs/platform/candidate-interface` "Content of the candidate pages is restricted" |
| The candidate pages run a script of another origin, which would read the entry token | `specs/platform/candidate-interface` "Content of the candidate pages is restricted" |
| A page of another site reads what a staff endpoint answers a signed-in staff member's browser | `specs/platform/api-conventions` "No cross-origin access for staff" |

## Limits

Responses stay on the candidate's device while the kernel has not acknowledged them ([attempt controller](../packages/attempt-controller/README.md)): each is deleted from the page's store, though not at once from the browser's files, once the kernel acknowledges it, or a later one in its place, or refuses it, and every response held for an attempt once the attempt controller learns the attempt is completed (`specs/player/attempt-controller` "Responses leave the device when the attempt ends"). Of one not answered by then, its identifiers stay without the response until the attempt is opened there again (`specs/player/attempt-controller` "Change overtaken by the end is told of"). A response is held longer only when its device never reaches the kernel again for that attempt, as when a candidate goes offline and never reopens the attempt there, when a proxy refuses its save without a problem document of the kernel's, or when a later version of the attempt controller wrote it and no player of that version opens the attempt there again; it then stays in the browser profile's IndexedDB, or in its local storage where it was given as the page was left, until the attempt is opened there again or the profile's storage is cleared, so a shared device is cleared between candidates. A response held after a refusal with status 401, as when the candidate session token expires, is kept so that the candidate can send it again under a new token. The candidate interface has it removed once it learns, while it shows the attempt, that this is over (`specs/player/attempt-controller` "Responses leave the device when the attempt ends"), or that it continues in another browser, from which nothing more can be sent (`specs/player/attempt-controller` "Responses leave a browser the attempt has left"). Where its page was closed before the end and is opened after it, the response stays until the review of the attempt is opened there or the profile's storage is cleared.

A candidate's highlights and notes stay in the browser profile's IndexedDB, in the database `provatia-highlights`, for the attempt alone ([Highlights and notes](player.md#highlights-and-notes)): the attempt controller removes them once it learns that the attempt is completed, removes those of any other attempt as it opens one, and the candidate interface removes them once the attempt continues in another browser (`specs/player/attempt-controller` "Highlights and notes leave the device"). A note is the candidate's own text, which may name them. It stays on a shared computer when the page is closed before the attempt ends and no attempt is opened there again, until the profile's storage is cleared, so a shared device is cleared between candidates as for responses. No request carries a note (`specs/player/attempt-controller` "Highlights and notes held with the attempt").

The questions a candidate flagged, the supports they turned on and off, and the size and colours they chose stay in the profile's local storage, for the attempt alone, and leave it at the same moments as the highlights (`specs/player/shell` "Flagged questions"). A support turned on may tell of a disability, which is one more reason to clear a shared device where a page was closed before its attempt ended.

What a page deletes can still be read in the files of the browser's profile, by whoever uses the same account of the computer. Measured once the browser was closed: a text deleted from IndexedDB stood there in plain writing in Chromium and in Firefox, and not in WebKit. No page can wipe these files. Clearing the site's data did in Chromium. So a shared computer needs a browser profile that is thrown away after each candidate, or its data cleared, also where every attempt on it ended; the [staff guide](staff-guide.md#closing-and-the-report) asks for it once the examination is closed.

For 10 minutes after an administrator signs in or confirms who they are, whoever takes their place at the screen adds colleagues, one or a file of them, and credentials, gives a colleague other roles or another email address, resets their sign-in, and activates who was deactivated, without being asked; `staff.create`, `staff.update`, which names the roles before and after, `staff.reset`, `staff.activate`, and `platform_credential.issue` in the audit trail show it (`specs/platform/sign-in` "Confirming who one is"). Deactivating a colleague, removing the name of one who left, and revoking a credential ask for no confirmation, since each gives nobody a way in. A name removed so is lost, and `staff.remove_name` in the audit trail shows who removed it. Whoever reads a report that a former staff member signed learns from it whose identifier the audit trail names, until the examination is deleted ([What is kept](data-protection.md#what-is-kept)).

No file a candidate uploads is scanned for harmful code. The kernel takes the media type the candidate's browser declares and never reads whether the bytes are of it, so a document may hold a macro, or a file be of another kind than it says. A browser runs none of it, since the file is only ever downloaded; the risk is that of a marker or reviewer who saves the file and opens it, with a program of their own or, where the candidate named it as one, such as `essay.exe`, as a program itself. The button that saves a file names its extension. [Files of candidates](platform.md#files-of-candidates) says where an operator scans them.

A sound or a video of a question is stored as it was uploaded, its metadata included, which may say who recorded it and where. Whoever holds `content:write` changes any question of the organisation without a second person's approval; `content.write` in the audit trail names who did. The refusal of an import tells them the title of what has the same QTI identifier here, also without `content:read`.

A new question or passage that an author has begun, and questions being pasted, stay with their right answers in the browser's local storage until they are stored or thrown away, the author signs out, or another staff member signs in there (`specs/platform/staff-interface/actions` "Long entries outlive the browser"), so an author at a shared computer signs out.

A mark that a marker has begun, with its comment, stays in the browser's local storage until it is recorded or thrown away, the marker signs out, or another staff member signs in there (`specs/platform/staff-interface/actions` "Long entries outlive the browser"). It names its response by identifier, and no candidate unless the comment does, so a marker at a shared computer signs out.

Nothing tells the kernel where a candidate on a break is, whom they speak to, or whether they think of a question they have read: the limit of breaks bounds the time, and the trail tells at which item each break started. A delivery that states no `break_seconds` bounds neither (design decision "A break is a suspension that its candidate starts and ends").

An asset URL needs no credential, so whoever is given one opens its file for the hour or two that it [is valid](kernel-api/assets.md#validity-and-caching), as they would read a question that a candidate copied. That of a module, or of a web page among the companion materials, also opens each module of its package, and each file that no document has named and the package does not declare as metadata or usage data, since the kernel cannot tell what a module loads: one that the author left there unused, and one that only the stylesheet of another question names. A package whose questions hold a module is therefore made without files that candidates may not see.

A portable custom interaction can open a WebRTC connection to any host ([player guide](player.md#limits)), which can carry the item content the candidate sees and the candidate's response to the interaction, though never the candidate session token or another item, so content whose interactions are untrusted is reviewed before it is delivered. Chromium 159, Firefox 159, and WebKit 27.2 each let the frame reach a STUN server under a policy of `default-src 'none'`, and under `webrtc 'block'` of Content Security Policy Level 3 too. Taking `RTCPeerConnection` from the frame's global object does not close the way: the code finds another in a `srcdoc` frame that it adds and loads its own module in. A page that embeds the player with neither `frame-src 'none'` nor `default-src 'none'` leaves the interaction a second way, to send its frame to another site.

An administrator who creates a staff member learns whether the email address is a staff member's in another organisation, which `email_address_in_use` answers, or the fault of its row for each address of an import, which leaves nothing in the audit trail when it is refused, and in the log who sent it and [how many such rows](operating.md#logs-and-telemetry) it had, since an address belongs to one staff member of the installation so that a sign-in, which names no organisation, finds one (`specs/platform/staff` "Staff members"). The answer names neither the organisation nor the staff member, and only an administrator can ask it. A sign-in that is not accepted is answered no sooner than half a second after it began, several times what a hash and its statements take, so that its time shows no more than its answer; on an instance that computes many hashes at once each waits its turn, and the time may exceed the half second. A staff member who signs in from a browser that holds no device cookie of theirs, such as a new computer, shares a count with whoever fails sign-ins for them, and an administrator resets their sign-in when the count refuses them.

A crate or an npm package that somebody has taken over, and whose version has reached a lockfile, runs in the service or the page that holds it, with all that this one may read. A lockfile names each version by its checksum, so none is replaced unseen, and [advisories are looked for](../SECURITY.md#flaws-in-dependencies) once a day. What only builds the images runs in containers, away from the secrets and the databases of the machine that installs (`specs/services/operations` "Installation by one command").

No service counts the requests one address holds open: an address that opens tens of thousands takes the memory of an instance from everyone else, which the proxy in front of the services bounds ([In front of the services](installing.md#in-front-of-the-services)).

Nothing tells the assessment platform who types an access code: a person who enters a candidate's code before the candidate does waits as that candidate, so an invigilator compares the person with the entry before admitting it, and one who admits every waiting entry vouches for the room. An examination that admits automatically gives up that check (`specs/platform/admission` "Admission by an invigilator or automatic"): whoever enters the code starts the attempt, or takes over the one open, at once, and the candidate's browser only says that the attempt continues in another. The risk is accepted for simulations, whose candidates hold their codes alone; an examination that needs the check keeps admission by an invigilator. Where candidates may cancel a result, whoever enters the code before the candidate chooses reads the result's outcomes and may keep or cancel it, for good (`specs/platform/results-release` "Access code while the choice is open"); the choice is the candidate's for as long as the code is theirs alone. Guessing is bounded by the code's 60 bits and not by a count of failures, since the candidates of a room share one network address.

An examination's configuration is not encrypted, and holds nothing of a candidate: whoever is given its address for 10 minutes, or downloads it as staff, computes its Config Key, which is why an examination also lists Browser Exam Keys, which the browser computes from its own code. Safe Exam Browser hashes each key with an address, so the hashes of one address are the same for every request to it: a person who records the requests of the browser, with a proxy on the candidate's computer, sends them again from another browser, and passes the check of each address they recorded. The browser keeps a candidate from other sites and programs while it runs; it does not keep a second device, or a person beside the candidate, from helping, which the invigilator in the room watches for.

Safe Exam Browser for Windows empties the computer's clipboard as it starts and as it ends, and leaves it to the pages in between, or no answer could be edited with it (`specs/platform/safe-exam-browser` "Clipboard in Safe Exam Browser"): what a program in the background, or another device that shares the clipboard, puts there meanwhile can be pasted, but into an answer whose item [keeps the clipboard to itself](player.md#how-interactions-behave). In an examination that asks for a file, the browser's window names the files of every drive of the computer, a candidate's stick among them, and any of them can be handed in; the invigilator sees who inserts one. The browser shares the computer's usual desktop with the programs that run already, so that a screen reader goes on speaking (`specs/platform/safe-exam-browser` "Screen reader in Safe Exam Browser"): it ends those of its own list, and hides the window of any other within 2 seconds, in which a candidate reads what it shows. Who comes with a computer of their own is seen by the invigilator, as with a second device.

The quit password of Safe Exam Browser is one for the whole examination and cannot change once it is published, so a candidate who sees it typed, or is told it by staff of another room, quits the browser as they like for the rest of the examination; the audit trail names who read it, and the invigilator types it unseen. That the browser asks for it is [checked by hand](testing.md#safe-exam-browser). The assessment platform is told of no one who quits, or switches the computer off: the attempt's time goes on, and staff see the return alone, as an access code entered again, which waits for an invigilator.

A browser keeps the address a QR code opened in its list of visited pages, with the access code after its `#`, which no page can remove; measured in Chromium. Whoever reads that list has what the printed slip says, so on a device that candidates share, the code is typed, or the browser is one that keeps no history, such as a private window.

A marker may recognise a candidate by what a response holds, such as a handwriting or a name the candidate wrote, be it after the last dot of a file's name, which nothing removes from it; the marker then returns the response, and another takes it (`specs/platform/marking` "Returning a response").

An administrator holds every scope, and so reads every result before its release; the audit trail names them for what they change, for the access codes, results, and content they export, and for each question, photo, and code they read, and not for the scores they read. The assessment platform's roles in the database add and read audit records alone, but whoever administers the PostgreSQL server can change or delete one, and nothing shows it.

A photo shown on the invigilation screen, or printed on a slip, is outside the assessment platform once seen: the audit trail says to whom it was returned, and a printed slip is kept as its access code is. Who may admit an entry sees its photo from the day before the examination, and who may read everything held about its candidate gets it at any time with the [copy](platform-api/data-export.md#one-candidate) of that; an organisation that chooses to hold photos chooses both.

A platform credential acts for whoever holds its secret, from any address, until it expires or an administrator revokes it, so it is issued with the scopes its client needs and an expiry. A file of access codes or results, once downloaded, is outside the assessment platform: the audit trail says who downloaded it.

### Departures from ASVS

The services meet level 2 of OWASP ASVS 5.0.0 but for these requirements:

| Requirement | What is so, and why | What it costs |
|---|---|---|
| 2.4.1, excessive calls | Costly work waits for a turn, and the proxy bounds the requests of an address ([In front of the services](installing.md#in-front-of-the-services)). An account has no bound: one would stop a room or a marker before it stopped a copy | Whoever has signed in copies what their scopes let them read as fast as an instance answers |
| 3.4.3, `base-uri 'none'` | A page that shows the player names the kernel's origin, and in the assessment platform its own, since the frame of a portable custom interaction keeps the policy of the page around it and has its base at the kernel ([player guide](player.md#portable-custom-interactions)). An asset has the policy `sandbox` alone | A `base` element put into a page could point its relative addresses at the kernel |
| 3.4.6, `frame-ancestors` | The pages of the LTI tool name none: a learning platform frames them from an address that no message states, and Canvas's is not its issuer's. Nor does an asset, which the pages of a tenant's own client show | Any site can frame them. A page of the tool that does something needs an ID token, or the secret address of a picker |
| 3.5.4, a host for each application | One service serves the staff and the candidate interface at one address. The staff cookie is out of reach of scripts, and the code of an interaction runs in a frame of an opaque origin | A flaw that ran a script in a candidate's page would act as the staff member signed in in that browser |
| 4.1.1, the encoding of text | An asset states the type its extension gives, or the one its upload declared, and a QTI document `application/xml`, neither with an encoding but a stylesheet's: the kernel does not know in which an asset was written, and XML states its own | A browser guesses the encoding of an asset that is a text |
| 5.2.2, 5.4.3, files | The bytes of a candidate's file, but for a drawing, and of an asset are not compared with the type stated, and no file is scanned. A browser is told to trust the type and to run nothing ([Files of candidates](platform.md#files-of-candidates)) | A marker may open a harmful file with a program of their own, or start it, since it is saved with the extension the candidate gave it, such as `.exe`, which the button that saves it names |
| 5.4.1, the name of a file | The answer with a candidate's file says `attachment` without a name. Its address ends with the file's identifier, and one that the database does not know is answered with 404, so no address gives the saved file another name | Opened by its address, a plain text is saved without an ending in Firefox. The interfaces name what they save themselves |
| 6.2.8, the password as received | A password is brought to Unicode Normalization Form C before it is compared or hashed, as NIST SP 800-63B-4, section 3.1.1.2, recommends: keyboards write one accented letter in two ways | Nothing: two passwords that differ in that alone look alike |
| 6.2.12, breached passwords | A new password is compared with the 3,000 most common of 15 characters or more in a published set ([dependencies](dependencies.md)). A longer list adds little where attempts are bounded, says NIST SP 800-63B-4, section 3.1.1.2 | A password that leaked and is not common is taken; the one-time password still stands before the staff session |
| 6.3.3, two factors | A candidate enters with an access code alone. Where an invigilator admits them, the invigilator compares the person with the entry; automatic admission has no such check, so that a simulation is taken whenever its candidate chooses ([Limits](#limits)) | Whoever learns the code of an examination that admits automatically takes the candidate's place |
| 6.5.5, a code for 30 seconds | A one-time password is taken in its time step and the next, once, as RFC 6238, section 5.2, recommends for the delay of a network | Whoever reads a code has up to a minute to be the first to use it |
| 7.3.1, inactivity | A candidate session token has no bound of inactivity, since a candidate reads or loses the connection for long | An attempt left open at a shared computer stays open until its time ends, for 12 hours at most |
| 7.1.3, 7.4.4, 7.6.1, a sign-out on every page, and with the learning platform | The staff interface links the account, which has one, from every page. A candidate's pages have none: who left an examination by mistake would have to be admitted again while their time runs. The entry token stands in the browser's tab alone, for 12 hours at most. The player that a learning platform opens has none either, and its page stays when the learner signs out there, which the LTI tool does not learn | Whoever comes to a tab that a candidate left open reads what it shows, the released result included, and can press what it offers |
| 11.3.1, 11.3.2, block modes | A position of the event log is [one block of AES-256](data-protection.md#secrets-kept-as-they-are) | Nothing: it is no secret, and equal positions are to look equal |
| 11.4.1, hash functions | A one-time password is computed with HMAC-SHA-1, the default of RFC 6238, section 1.2, which appendix C of ASVS calls legacy: an authenticator app may ignore a key that names another function, as [Google's](https://github.com/google/google-authenticator/wiki/Key-Uri-Format) does | Nothing known: attacks on SHA-1 have not been extended to HMAC-SHA-1 (RFC 6194, section 3.3) |
| 11.5.1, 128 bits | People type an access code and a quit password of 60 bits, a start code of 30, and a report number of 80 ([Admission](#admission), [Safe Exam Browser](#safe-exam-browser), [Score reports](#score-reports)) | Each is guessed sooner than a secret a program sends |
| 12.3.1, 12.3.3, 12.3.4, TLS inside | A service speaks HTTP to the proxy and to its collector ([Between the services](data-protection.md#between-the-services)) | Whoever reads the network between two machines reads everything, unless that network encrypts |
| 13.2.1, 13.3.1, secrets | The credentials of databases, of the bucket, and of the kernel's clients last until they are replaced, and come from the environment, which any secret store can fill ([Keys and secrets](data-protection.md#keys-and-secrets)) | One that leaks works until somebody replaces it |
| 13.2.4, 13.2.5, a list of destinations | The kernel calls a CAT engine at whichever public `https` address the tenant's client names, and refuses an internal one, since each tenant chooses its engines | Whoever holds `deliveries:write` has the kernel send requests to any public host. An operator who knows the engines limits the kernel's way out |
| 14.2.1, nothing sensitive in an address | An address holds the start of the name, the reference, or the email address a list is searched by, a candidate identifier, the number of a report, the grant of an asset, which an `<img>` cannot send otherwise, the login hint of a launch, and the secret of a picker, which lasts an hour and one choice. No service takes a credential or a token there. No service logs an address, nor does the proxy of the example | A proxy that logs addresses keeps them, and so does the history of a browser |
| 14.3.1, 14.3.3, data left in the browser | Answers not yet saved, a candidate's notes, and what a staff member has begun, as [Limits](#limits) says, so that nothing typed is lost | The next person at a shared computer whose browser was not cleared may read them |
| 15.3.4, 16.2.1, from where | No service reads or records the address of a client, which is personal data and which only the proxy knows for certain. The proxy of the example logs none | The logs and the audit trails tell who did what and when, and not from where; an operator who has to know logs it at the proxy |
| 16.4.3, logs elsewhere | A service writes its log to standard output, for the operator to send on. The audit trail is in the assessment platform's own database, whose roles only add to it and read it | Whoever administers PostgreSQL can change the trail, and nothing shows it |
