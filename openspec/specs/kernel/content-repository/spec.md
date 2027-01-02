# kernel/content-repository Specification

## Purpose

Defines storage of a tenant's items, tests, sections, stimuli, and assets as immutable versions, with description, topics, package import, and export.

## Requirements

### Requirement: Content is stored as QTI
The kernel SHALL accept items, tests, sections, and stimuli as QTI 3.0.1 XML, store only content that passes validation, and store and return each document byte for byte as submitted, but for the rules that "Response processing templates of a package" writes into an item, and the prefix that "Package kept apart" writes into an identifier.

#### Scenario: Valid item
- **WHEN** a client submits a valid item
- **THEN** the kernel stores it and returns its identifier and version

#### Scenario: Invalid item
- **WHEN** a client submits an item that fails validation
- **THEN** the kernel stores nothing and returns the validation diagnostics

#### Scenario: Retrieving a stored item
- **WHEN** a client submits an item whose prompt holds `<p>Choose <em>one</em>.</p>` and retrieves its first version
- **THEN** the returned XML is equivalent to the submitted document, its prompt holding `<p>Choose <em>one</em>.</p>`

### Requirement: Content identity
A content object SHALL be identified within its tenant by its kind (item, test, section, or stimulus), which the root element of its documents gives, and its QTI identifier. The kernel SHALL refuse with 409 the creation of a content object whose kind and QTI identifier are already in use; a new version SHALL be of the kind and declare the QTI identifier of its object, and each version of an object has a root and path of its own.

#### Scenario: QTI identifier in use
- **WHEN** a client creates an item with the QTI identifier `q1` in a tenant that already holds an item `q1`
- **THEN** the kernel responds with 409 and the code `qti_identifier_in_use`

#### Scenario: Version of another QTI identifier
- **WHEN** a client creates a new version of the item `red-planet` from a document whose identifier is `another-planet`
- **THEN** the kernel refuses with 422 and the code `invalid_content`, and stores nothing

#### Scenario: Version of another kind
- **WHEN** a client creates a new version of the item `red-planet` from a stimulus whose identifier is `red-planet`
- **THEN** the kernel refuses with 422 and the code `invalid_content`, and stores nothing

#### Scenario: Document of no kind
- **WHEN** a client creates content from a document whose root element is `qti-outcome-declaration`
- **THEN** the kernel refuses with 422 and the code `invalid_content`, naming the element and the four it takes, and stores nothing

### Requirement: Packages that use the same identifiers
The kernel SHALL refuse with 409 and the code `qti_identifier_in_use` a package with a document that differs from the content of its kind with its QTI identifier ("Unchanged documents of a package"), unless the import says that such documents are new versions of this content, and SHALL store nothing. The problem SHALL count them and list 100 at most, tests before sections, items, and stimuli, each with its path and title, and the content with its title and latest version.

#### Scenario: Two packages sharing an item identifier
- **WHEN** a package whose test pins the item `q1` is imported, and then a second one that holds the same passage and another question `q1`, without a word of how they are related
- **THEN** the kernel refuses the second, naming `q1` alone, by its path and its title and with the title and version 1 of the question here, and stores nothing

#### Scenario: Package of new versions
- **WHEN** the second package is imported as one of new versions
- **THEN** item `q1` has two versions, the second at its path in the second package's root, and the first package's test still pins the first version

#### Scenario: Import repeated as something else
- **WHEN** an import refused for its identifiers is sent again with its idempotency key and a prefix, and then with the key, and another prefix, none, or as one of new versions
- **THEN** the first is stored, and each of the others is refused as a key used again

#### Scenario: More shared identifiers than a problem lists
- **WHEN** a test, 101 items, and a stimulus of a package have identifiers of others here
- **THEN** the problem counts 103 and lists 100, the test first

### Requirement: Package kept apart
An import MAY give a prefix, which the kernel SHALL put before the QTI identifier of each test, section, item, and stimulus of the package, in the root element of the document stored, leaving the rest of it as it was. Everything the kernel states of identifiers SHALL hold for the whole. A package SHALL be refused with 422 and the code `invalid_content` where an identifier is too long with it, or where a test names a section document by the document's own identifier and not by the reference's.

#### Scenario: Other questions of the same names
- **WHEN** a package whose test includes a section document, whose item presents a passage, and whose documents all have identifiers in use, is imported with the prefix `B-`
- **THEN** each is a new content object, whose document has `B-` before its identifier and is otherwise the package's, and the content here is as it was

#### Scenario: Prefix given again
- **WHEN** the same package is imported with the prefix again, and then corrected in one question, as it is and as one of new versions
- **THEN** the first import stores no version, the second is refused, naming that question with its prefix, and the third stores version 2 of that question, of its section, and of its test

#### Scenario: Export of a package kept apart
- **WHEN** the test imported with the prefix is exported, and its package imported where the identifiers without the prefix are in use, and again where it came from
- **THEN** the first import stores each document as a new content object, and the second stores no version

#### Scenario: Adaptive test kept apart
- **WHEN** a test with an adaptive section is imported with a prefix and delivered
- **THEN** its CAT engine receives the identifiers of the item references, and the attempt presents the stages it answers

#### Scenario: Identifier too long with its prefix
- **WHEN** a package is imported with a prefix of 1,023 bytes
- **THEN** the kernel refuses it, naming each document whose identifier passes 1,024 bytes, and stores nothing

#### Scenario: Test that names a section document by its own identifier
- **WHEN** a package is imported with a prefix, whose test includes the section document `moons` by the reference `R`, and counts the items of `moons`
- **THEN** the kernel refuses it, naming the test's file, line, and column, and accepts it where the test counts those of `R`

### Requirement: Immutable versions
Every change to a content object SHALL create a new version, and retrieving a version SHALL always return the same content. A repeated creation of a version SHALL be answered with the version the first request stored, also when a later one exists. A request for a version MAY name the version it follows, and SHALL then be refused with 409 and the code `stale_version` when the object has a later one.

#### Scenario: Updating an item
- **WHEN** a client updates an item that has one version
- **THEN** the item has two versions and the first is unchanged

#### Scenario: Version repeated after a later one
- **WHEN** a client stores version 2 of an item with an idempotency key, another stores version 3, and the first repeats its request
- **THEN** the kernel answers with the item as of version 2, and stores nothing

#### Scenario: Two versions that follow one
- **WHEN** two clients each store a version of a test that follows version 1
- **THEN** one stores version 2, and the other is refused with 409 and the code `stale_version`

### Requirement: Tests pin their references
A test version SHALL record the exact version of every section, item, and stimulus it references, resolved when the test version is created, so that later versions of referenced content do not alter it.

#### Scenario: Item updated after the test is created
- **WHEN** an item referenced by a test version is updated
- **THEN** the existing test version still resolves to the earlier item version

### Requirement: Number of versions a test pins
A test version SHALL pin at most 100,000 versions, each counted for every reference and path that leads to it; and the tests of a package, with its section documents that nothing in it includes, SHALL lead to at most as many together, counted for each of them. The kernel SHALL refuse more with 422 and the code `invalid_content`, saying the limit, and store nothing.

#### Scenario: Tests that share a large section document
- **WHEN** a client imports a package of 25 tests that each include one section document of 5,000 item references
- **THEN** the kernel refuses the package, saying the limit, and stores nothing

#### Scenario: Stimuli of an item that many sections lead to
- **WHEN** a client creates a test of 101 section documents that each lead, at a path of its own, to one item that presents 1,000 stimuli
- **THEN** the kernel refuses the test, saying the limit, and stores nothing

### Requirement: References to content that is there
The kernel SHALL refuse with 422 and the code `invalid_content` a document of which a reference to other content resolves to nothing of its kind within the root, naming each such reference: those of a test, at any depth, the stimulus references of an item, and the item and section references of a section document. "Deletion preserves content in use" keeps what they resolve to.

#### Scenario: Unresolved reference
- **WHEN** a client submits a test that references an item absent from the tenant's repository
- **THEN** the kernel refuses the test and identifies the unresolved reference

#### Scenario: Item created before its stimulus
- **WHEN** a client creates an item that presents a stimulus at a path of its root that holds nothing, and a section document that refers to that path as to an item
- **THEN** the kernel refuses both, naming each reference, and stores nothing

#### Scenario: Item deleted under a placed section document
- **WHEN** a client creates a test that refers to a section document placed in its root, whose latest version no longer refers to an item that was deleted since
- **THEN** the kernel refuses the test, naming the section document by its path in that root, and the reference

#### Scenario: Stimulus deleted while an item that presents it is stored
- **WHEN** a client deletes a stimulus at the moment at which another creates an item that presents it
- **THEN** the kernel stores the item and refuses the deletion, or deletes the stimulus and refuses the item

### Requirement: Stored content is deliverable
The kernel SHALL refuse to store a test or an item a delivery would not run for one of these reasons, naming the document's file, and the line and column where the library gives them: a test the QTI library rejects read with the section documents and items its references resolve to, and an item whose area in percentages lies on an image whose size neither the item declares nor its file gives, or whose drawing canvas states no format and whose file is no image a browser shows.

#### Scenario: Test that reads what its item does not declare
- **WHEN** a client imports a package whose test's outcome processing reads `I1.NOPE`, which the item of `I1` does not declare
- **THEN** the kernel refuses the package, naming the test's file, line, and column, and stores nothing

#### Scenario: Image whose size no file gives
- **WHEN** a client imports a package whose item maps an area in percentages of an image whose item declares no size and whose file is an AVIF image, or whose drawing interaction's canvas is an audio file
- **THEN** the kernel refuses the package, naming the item's file and the reason, and stores nothing

### Requirement: Recording states its length
The kernel SHALL refuse to store an item whose recording interaction (`specs/player/rendering` "Recorded spoken answer") states no number above 0 in its `data-response-seconds`, naming the document's file, the line and column of the interaction, and the attribute, since nobody could answer it.

#### Scenario: Recording without a length
- **WHEN** a client imports a package whose recording interaction has no `data-response-seconds`, or states "thirty" there
- **THEN** the kernel refuses the package, naming the item's file and the attribute, and stores nothing

### Requirement: Adaptive section files are stored
The kernel SHALL refuse to store a test whose adaptive section, inline or in a section document the test pins, names in its selection a file that is no asset of the root, or an asset larger than the 16 MiB a delivery sends the section's CAT engine, naming the document's file and the file's reference.

#### Scenario: Adaptive section file a CAT engine is not sent
- **WHEN** a client imports a package, or creates a test, whose adaptive section names settings that are no asset of the root, or an asset larger than 16 MiB
- **THEN** the kernel refuses it, naming the document's file and the settings, and stores nothing

### Requirement: Content description
The kernel SHALL return, for any content version, the root and path that hold it and what `specs/qti/content-inspection` defines of it: its document description, a test's structure, its vendor-defined extensions, the keys that no candidate can give, whether no response scores, the entries of a mapping that no answer reaches, and the companion materials. For a test version it SHALL also return the QTI identifier and title of each item it pins, and the item's outcomes scored externally.

#### Scenario: Client reads a test's score range
- **WHEN** a client requests the description of a test version that declares a `SCORE` outcome with a maximum of 40
- **THEN** the description lists `SCORE` with a maximum of 40

#### Scenario: Location of a version
- **WHEN** a client requests the description of the version of a test that an import stored at `test.xml`
- **THEN** the description gives the root the import created and the path `test.xml`

#### Scenario: Client reads a test's structure
- **WHEN** a client requests the description of a test version of one nonlinear test part holding one section titled "Planets" of three item references
- **THEN** the description gives the part with its navigation and submission modes, and the section with its title and the identifiers of its 3 item references

#### Scenario: Client reads a test's context variables
- **WHEN** a client requests the description of a test version that declares the context variable `COHORT`, and pins a section document whose item declares `SUBJECTS`
- **THEN** the description lists `COHORT` and `SUBJECTS`, each with its cardinality and base type

#### Scenario: Client reads the items a test version pins
- **WHEN** a client requests the description of a test version whose reference `I1` pins the item `q1`, and which pins a section document whose reference `I2` pins the item `q2`
- **THEN** the description lists the items `q1` and `q2`, each with its title

#### Scenario: Client reads which items of a test need a score from outside
- **WHEN** a client requests the description of a test version that pins `q1`, which response processing scores, and `q2`, whose `SCORE` is `human`
- **THEN** the description gives `SCORE` with its type and range for `q2`, and no outcome for `q1`

#### Scenario: Client reads a key that names no option
- **WHEN** a client requests the description of an item of the options `A` and `B` whose correct response is `C`
- **THEN** the description says that nobody scores, and gives `C`, both options, and the line and column of the declaration

#### Scenario: Client reads a wrong key on which some score
- **WHEN** a client requests the description of an item of the options `A` and `B` whose mapping gives 1 point for `A` and 1 for `E`
- **THEN** the description says that its key holds a value that no candidate can give, gives `E`, and does not say that nobody scores

#### Scenario: Client reads a key of more options than may be chosen
- **WHEN** a client requests the description of an item of the options `A`, `B`, and `C`, of which a candidate may choose 2, whose correct response is all three
- **THEN** the description says that nobody scores, and gives the number 2 and the line and column of the declaration

#### Scenario: Client reads an entry that no answer reaches
- **WHEN** a client reads the description of an item whose mapping gives 0.5 for `Mimas` in any case, and after it 1 for `Mimas` in its exact case
- **THEN** the description gives the key `Mimas` for the response variable

#### Scenario: Client reads a question's companion materials
- **WHEN** a client requests the description of an item that declares a scientific calculator and the digital material "Orbital periods"
- **THEN** the description lists the calculator with its description, and the digital material with its label

### Requirement: Extensions in the documents of a test
Beside the vendor-defined extensions of the version itself, the description of a test version SHALL list the first one of each item and section document that the version pins, and the description of a section document the first one of each that its references name, with the path and the title of the document that holds it. One is enough to keep the test from a delivery, and a description SHALL list 100 at most, so that it stays short however many a document holds.

#### Scenario: Extension in an item of a test
- **WHEN** a client requests the description of a test version whose item at `items/q2.xml`, titled "Map", holds two uses of `qti-custom-interaction`
- **THEN** the description lists the first of them, with the path `items/q2.xml`, the title "Map", and its line and column

### Requirement: Questions in a test's description
The description of a test version SHALL give, for each item reference whose item stands for several questions (`specs/kernel/candidate-session` "Questions an item stands for") or for none ("Items that stand for no question" there), how many.

#### Scenario: Client reads which items stand for several questions
- **WHEN** a client requests the description of a test version whose references `I1` and `I2` name an item that states 10 questions, and whose reference `I3` one that states 0
- **THEN** the description gives 10 questions for each of the first two, and 0 for the third

### Requirement: Sounds in a test's description
The description of a content version SHALL say whether it plays a sound (`specs/qti/content-inspection` "Sounds of a document"), and that of a test version SHALL count the shared stimuli it pins.

#### Scenario: Recording in a shared stimulus
- **WHEN** a client requests the descriptions of a test version, of its one item, and of the shared stimulus of that item, which holds an `audio`
- **THEN** those of the test version and of the stimulus say that they play a sound, and that of the item says that it plays none

### Requirement: Listing content
The kernel SHALL list a tenant's content objects, each with the number of its latest version, filterable by kind, QTI identifier, title, and up to 100 identifiers. The filter by title SHALL give the objects whose title contains the text, both in lower case and Unicode Normalization Form C (Unicode Standard Annex #15), whatever the locale of the database.

#### Scenario: Listing filtered by kind
- **WHEN** a client lists content with the kind `test`
- **THEN** only tests are returned

#### Scenario: Three objects by their identifiers
- **WHEN** a client lists content with the identifiers of two items and a stimulus, in a tenant that holds other objects and has deleted one of the two items
- **THEN** the other item and the stimulus are returned

#### Scenario: Title whose accents are characters of their own
- **WHEN** a client lists content with a title typed in composed letters, and a stored title has the same letters with each accent as a combining character
- **THEN** the object of that title is returned

#### Scenario: Title in another case than its letters
- **WHEN** a client lists content with the title `GÉOM`, in a database whose locale knows the case of ASCII alone
- **THEN** the object titled `Géométrie` is returned

#### Scenario: Object of two versions
- **WHEN** a client lists content after an item's second version is stored
- **THEN** the item is listed with version 2

### Requirement: Reading a content object
The kernel SHALL return a content object by its identifier, as of its latest version, or of an earlier one when the client names it. It SHALL give a test with the version of each section, item, and stimulus that its version pins, and the path at which the root of the test holds each section.

#### Scenario: Test read with what it pins
- **WHEN** a client reads by its identifier a test whose second version pins version 2 of a section document
- **THEN** the response gives the test at version 2 with the section at version 2, and the items and stimuli it pins

#### Scenario: Test read as of an earlier version
- **WHEN** a client reads as of version 1 a test whose version 2 pins version 2 of an item, and version 1 its first
- **THEN** the response gives the test at version 1 with the item at version 1

### Requirement: Wrong keys and companion materials of an item
Where the kernel returns an item as of a version, on its own or in the answer of the import that stored it, it SHALL say whether no response to that version scores ("Items that score nobody" of `specs/qti/content-inspection`), or else its key holds a value that no candidate can give ("Keys that no candidate can give" there), and SHALL give the kinds of companion material the version declares.

#### Scenario: Item mended by a second version
- **WHEN** the first version of an item has the key `C` over the options `A` and `B`, and its second the key `B`
- **THEN** the item as of its first version says that nobody scores, and as of its second says nothing of its key

#### Scenario: Import repeated after the question was mended
- **WHEN** a client imports, with an idempotency key, a package of an item whose key names no option and that declares two calculators and a globe, stores a version without a fault, and repeats the import with the same key
- **THEN** both answers say of the item that nobody scores, and give a calculator and a physical material, each once

### Requirement: Kinds and order of listed items
The list of content SHALL give each item the kinds of interaction its latest version holds, each once: the name of the element, and for a portable custom interaction its type identifier too. It SHALL be filterable by up to 30 kinds of which an item holds at least one, and by up to 30 beside which it holds another. It SHALL give the items of one import in the order of their paths, and the objects created last first when the request asks for them so.

#### Scenario: Items with an extended text interaction
- **WHEN** a client lists the items with the interaction `qti-extended-text-interaction` in a tenant whose item `q1` holds a choice interaction and whose item `q2` holds a media interaction and an extended text interaction
- **THEN** `q2` alone is returned, with `qti-media-interaction` and `qti-extended-text-interaction`

#### Scenario: Interaction of a later version
- **WHEN** the second version of an item holds a text entry interaction in the place of the choice interaction of its first, and a client lists the items with the interaction `qti-choice-interaction`
- **THEN** the item is not returned

#### Scenario: Custom interactions of two types
- **WHEN** a client lists the items with the interaction `qti-portable-custom-interaction:urn:fdc:example.org:graph` in a tenant that holds an item of that type and one of another
- **THEN** the first alone is returned, with that kind

#### Scenario: Items beyond the kinds a client knows
- **WHEN** a client lists the items that hold an interaction other than `qti-choice-interaction` and `qti-extended-text-interaction`
- **THEN** an item of a media interaction and an extended text interaction is returned, and an item of a choice interaction, an item without an interaction, and a stimulus are not

#### Scenario: Newest first
- **WHEN** a client lists 60 items, the newest first, in pages of 50, and another client creates an item between the two pages
- **THEN** the two pages hold the 60 items once each, the last created before the first request leading

#### Scenario: Items of one package
- **WHEN** a client imports a package of the item `venus` at `items/1.xml` and the item `mars` at `items/2.xml`, and lists the items
- **THEN** `venus` comes before `mars`, and after it when the newest is to come first

### Requirement: Greatest score of a listed item
The list of content SHALL give each item the maximum that its latest version declares for the outcome variable `SCORE`, and none where it declares none.

#### Scenario: Item worth more in its second version
- **WHEN** the first version of an item declares a `SCORE` of at most 5 and its second one of at most 10, and a client lists content
- **THEN** the item is listed with 10

#### Scenario: Item without a maximum
- **WHEN** a client lists an item whose `SCORE` declares no maximum
- **THEN** the item is listed without one

### Requirement: Scores of an answer to an item
The list of content SHALL give each item what one answer to its latest version gives (`specs/qti/content-inspection` "Scores of one answer"), and the description of a version of an item SHALL give what one answer to that version gives.

#### Scenario: Cost that a second version adds
- **WHEN** the second version of an item differs from the first only in that a wrong answer takes 1 point away, and a client lists content
- **THEN** the item is listed with what an answer to the second version gives, from -1, and the description of its first version gives it from 0

### Requirement: Who scores a listed test
The list of content SHALL give each test who, other than processing, scores an outcome of its latest version or of an item it pins: a person, a machine, both, or nobody.

#### Scenario: Test that gains an essay
- **WHEN** a client lists a test of choice questions, and again after its second version pins an essay whose `SCORE` a person gives
- **THEN** the first answer names nobody, and the second a person

#### Scenario: Test scored by a machine
- **WHEN** a client lists a test that declares an outcome which a machine gives, and whose items processing scores
- **THEN** the answer names a machine alone

### Requirement: Pinned content with a later version
The kernel SHALL return to a client holding `content:read`, in pages, each item, section, and stimulus that a version of a test pins in an earlier version than its latest: its kind, its title there, the version pinned, the latest, and the last version before the one pinned that the latest is again, if any. The latest of a stimulus SHALL be the latest stored at the path of the version pinned, where its items find it. It SHALL leave out one whose latest version is the same document in its root.

#### Scenario: Question, passage, and section revised after the test
- **WHEN** a client revises an item, a section, and a stimulus that version 1 of a test pins, reads what of version 1 has a later version, stores version 2 of the test, and reads the same of it
- **THEN** version 1 names the three, each at version 1 with 2 as the latest, and version 2 names nothing

#### Scenario: Question put back after the test
- **WHEN** a client stores an item, corrects it, creates a test that pins version 2, stores the document of version 1 again, and reads what of the test has a later version
- **THEN** the item is named at version 2, with 3 as the latest, which is version 1 again

#### Scenario: Picture revised beneath the same document
- **WHEN** a package is imported again in which only the picture that an item shows is another, and a client reads what of a test that pins version 1 of the item has a later version
- **THEN** the item is named, with 2 as the latest version

#### Scenario: Passage revised beside one of its questions
- **WHEN** a package is imported that revises a stimulus and one of the two items about it, a client creates a test of both items, each in its latest version, and then stores a version of the stimulus in the root of that import
- **THEN** nothing of the test is named before that version is stored, and the stimulus after it, at the version the revised item found

#### Scenario: Same document stored again
- **WHEN** a client stores the document of version 1 of an item at its path again, and reads what of a test that pins version 1 has a later version
- **THEN** the item is not named

### Requirement: What refers to a content object
The kernel SHALL return to a client holding `content:read` the latest version of each content object that refers to a version of a content object, with the version it refers to, in pages: the tests and sections that refer to an item or a section, and the items and tests that refer to a stimulus.

#### Scenario: Item of two tests
- **WHEN** a client reads what refers to an item whose version 1 the latest version of the test `t1` pins and whose version 2 the latest version of the test `t2` pins
- **THEN** both tests are returned, `t1` with version 1 of the item and `t2` with version 2

#### Scenario: Items of a stimulus
- **WHEN** a client reads what refers to a stimulus to which three items refer
- **THEN** the three items are returned

#### Scenario: Object of another tenant
- **WHEN** a client reads what refers to a content object of another tenant
- **THEN** the kernel responds with 404

### Requirement: Sections through which a test refers to an object
Each test among what refers to a content object SHALL name each section document it pins whose own latest version refers to the object, with the versions that one refers to, since a later version of the object reaches the test through that section alone.

#### Scenario: Item held through a section
- **WHEN** a client reads what refers to an item whose version 1 the test `t1` pins through the section document `planets`, which holds version 1 still
- **THEN** `t1` names `planets`, with version 1

### Requirement: Deliveries of an item
The kernel SHALL return to a client holding `deliveries:read`, in pages and the latest first, each delivery whose test version pins a version of an item, with the versions of the item that score its attempts: the one the last rescoring with the item put in place, and otherwise those the test version pins, and whether the item is annulled there. A delivery being deleted SHALL NOT be among them.

#### Scenario: Item of two deliveries, one of them rescored
- **WHEN** a client reads the deliveries of an item whose version 1 the test of two deliveries pins, the first of which was rescored with version 2
- **THEN** both are returned, the second first with version 1, and the first with version 2

#### Scenario: Item annulled in one of its deliveries
- **WHEN** a client reads the deliveries of an item that is annulled in the first of two
- **THEN** the first says so with the version it had, and the second does not

### Requirement: Deliveries of a stimulus
The kernel SHALL return the deliveries of a stimulus as it does those of an item, each with the versions of the stimulus that whoever starts next is presented (`specs/kernel/results` "Stimuli that a corrected test brings").

#### Scenario: Passage of three deliveries
- **WHEN** a client creates two deliveries of a test that pins version 1 of a stimulus and one of its next version, which pins version 2, rescores the first with that version of the test, and reads the deliveries of the stimulus
- **THEN** the third and the first are returned with version 2, and the second with version 1

### Requirement: Topic of an item
An item SHALL have at most one topic, which belongs to the item and to none of its versions. A client holding `content:write` SHALL be able to state, change, and remove it, by a change conditional on the item as read; a client holding `content:read` SHALL read it with the item, list the items of one topic, and list the topics in use. The kernel SHALL refuse a topic for a test, a section, or a stimulus.

#### Scenario: Items of a topic
- **WHEN** a client states the topic `Ratios` for the items `q1` and `q2`, and lists the items of the topic `ratios`
- **THEN** `q1` and `q2` are returned, each with the topic `Ratios` and no new version

#### Scenario: Topic changed by two clients
- **WHEN** two clients read an item and each states another topic for it, conditional on what they read
- **THEN** the first is accepted, and the second is refused with 412

#### Scenario: Topic of a test
- **WHEN** a client states the topic `Ratios` for a test
- **THEN** the kernel refuses with 422 and the code `invalid_request`, naming the member

#### Scenario: Topics in use
- **WHEN** the last item of the topic `Ratios` is given the topic `Percentages`, and a client lists the topics
- **THEN** `Percentages` is listed and `Ratios` is not

### Requirement: Text of a topic
A topic SHALL be a text of 1 to 100 characters, each a character of XML 1.0 (production 2, `Char`), since an export states it in the manifest. Two topics that differ in case or in surrounding white space alone, or that are equal in Unicode Normalization Form C (Unicode Standard Annex #15), SHALL be one, written as it was first.

#### Scenario: Topic with a vertical tab
- **WHEN** a client states a topic that holds a vertical tab (U+000B), which no XML document can hold
- **THEN** the kernel refuses it with 422, naming the member, and the item keeps the topic it has

#### Scenario: Accent given as a character of its own
- **WHEN** a client gives `q1` the topic `Géométrie` in composed letters, and `q2` the same topic with each accent as a combining character
- **THEN** both items have the one topic, and the list of either spelling holds both

### Requirement: Assets
The kernel SHALL store the binary assets content references, each in the media type that its extension gives, or else in the one its upload declares. It SHALL refuse one that no package may hold, by the rules of `specs/qti/content-packages` for one file, such as a stylesheet that loads from another host, a playlist, and a file of more than 100 MB, so that whatever a root holds can be exported.

#### Scenario: Oversized asset
- **WHEN** a client uploads an asset of 101 MB, and a stylesheet of 2 MiB and one byte
- **THEN** the kernel refuses each with 413 and the code `body_too_large`

#### Scenario: Asset that no package may hold
- **WHEN** a client uploads to `a.css` a stylesheet that imports `https://other.example/x.css`, and to `film.mp4` a file that begins with `#EXTM3U`
- **THEN** the kernel refuses each with 422 and the code `invalid_content`, naming the file, and the path holds nothing

#### Scenario: Media type of an uploaded asset
- **WHEN** a client uploads a file to `graph.js` as `application/x-javascript`, and one to `moons.csv` as `text/csv`
- **THEN** the first is served as `text/javascript`, as it is once it is exported and imported, and the second as `text/csv`

### Requirement: Files that an uploaded stylesheet names
Since it serves the files that a stylesheet names (`specs/kernel/candidate-session` "Files that an asset loads"), the kernel SHALL refuse an uploaded one that names more than 1,000 with 422 and the code `invalid_content`.

#### Scenario: Stylesheet naming more than 1,000 files
- **WHEN** a client uploads a stylesheet with 1,001 rules, each with a background image of its own
- **THEN** the kernel refuses it with 422 and the code `invalid_content`

### Requirement: Content paths
Every content document and asset SHALL have a path within a root, and the kernel SHALL refuse a request to create one that names no root or no path. A reference from a document to another document or an asset SHALL resolve by relative path within that root, to the latest version stored at that path, to the one placed there, or to that of "Unchanged documents of a package". A package import SHALL create one root holding the package's documents and assets at their paths in the package.

#### Scenario: Assets of an imported package
- **WHEN** a package containing `items/q1.xml` and `images/a.png` is imported and the item refers to `../images/a.png`
- **THEN** both are placed under one root and the item's reference resolves to that image

#### Scenario: Two packages with the same path
- **WHEN** two imported packages each contain `images/a.png` with different content
- **THEN** each item resolves the path to the image of its own package

#### Scenario: Test created through the API
- **WHEN** a client creates an item at `items/q1.xml` and then a test at `test.xml` in the same root, the test referring to `items/q1.xml`
- **THEN** the test version pins that item

#### Scenario: Item updated twice at one path
- **WHEN** a client creates the item `q1` at `items/q1.xml` in a root, updates it twice at that path, and then creates a test in the same root referring to `items/q1.xml`
- **THEN** the test version pins the third version of `q1`

#### Scenario: Item created without a path
- **WHEN** a client creates an item naming a root and no path
- **THEN** the kernel refuses the request, naming the path, and stores nothing

### Requirement: One object at a path
A path of a root SHALL hold the versions of at most one content object, or one asset, and the kernel SHALL refuse with 409 and the code `path_in_use` a document or asset created at a path that holds another or lies in the directory of a placement ("Items placed in a root").

#### Scenario: Path held by another item
- **WHEN** a client creates the item `q2` at `items/q1.xml` in a root where the item `q1` is stored at that path
- **THEN** the kernel responds with 409 and the code `path_in_use`, and stores nothing

#### Scenario: Asset at a path in use
- **WHEN** a client uploads an asset to a path that holds another asset, without an idempotency key or with one that an earlier request used for another resource
- **THEN** the kernel responds with 409 and the code `path_in_use` without reading the body

#### Scenario: Two assets sent to one path at once
- **WHEN** two clients upload different images to one path of a root at once
- **THEN** one is stored, and the other is refused with 409 and the code `path_in_use`

### Requirement: Path of the manifest
The kernel SHALL refuse a document or an asset created at `imsmanifest.xml`, where a package holds its manifest, so that an export of the root has a place for one.

#### Scenario: Item at the path of the manifest
- **WHEN** a client creates an item at `imsmanifest.xml`
- **THEN** the kernel refuses the request, naming the path, and stores nothing

### Requirement: Package import is atomic
Importing a content package SHALL store either every item, test, section, stimulus, and asset in the package, as new versions where "Content identity" finds the object already in the tenant and "Unchanged documents of a package" does not say otherwise, or nothing, and SHALL answer with the root, each content object as of the version it stored or found unchanged, and each asset.

#### Scenario: Package with one invalid item
- **WHEN** a package containing nine valid items and one invalid item is imported
- **THEN** nothing is stored and the diagnostics identify the invalid item

#### Scenario: Two imports of the same items at once
- **WHEN** two instances import at once two packages that revise the same three items, the paths of one in the contrary order of the other's
- **THEN** both packages are stored, each with a version of its own of each item

#### Scenario: Package of many documents imported again
- **WHEN** a client imports a package of 10,000 items a second time, each item revised
- **THEN** the kernel stores a second version of each, and holds locks of the database server that do not grow with the items

#### Scenario: Import repeated after a later version
- **WHEN** a client imports a package with an idempotency key, imports a second package that adds a version of one of its items, and repeats the first import with the same key and body
- **THEN** the answer lists that item as of the version the first import stored, in the first import's root

### Requirement: Unchanged documents of a package
An import SHALL store no version of a document that is byte for byte its object's latest version, at that version's path or below one more directory, and whose references find the same: files of the same bytes and media type, documents that are themselves unchanged, and, of a test, the versions its latest version pins. The path SHALL then hold what that version's path holds, until a version is stored at the path itself, and the answer SHALL name the object in `unchanged`.

#### Scenario: Package imported twice
- **WHEN** a client imports a package a second time
- **THEN** the second import stores no version, and lists each content object as of the first import's version, in the second import's root, and in `unchanged`

#### Scenario: Re-importing a revised package
- **WHEN** a client imports a package again in which one item is revised
- **THEN** that item and each test and section that leads to it gain a version, and every other document is unchanged

#### Scenario: Picture that changed beneath the same document
- **WHEN** a client imports a package again in which the picture that an item shows is another, and the item's document is the same
- **THEN** the item gains a version, which shows the new picture

#### Scenario: Passage that changed beneath the same question
- **WHEN** a client imports a package again in which only the stimulus that an item refers to is revised
- **THEN** the stimulus and the item each gain a version

#### Scenario: Test that pins an earlier version
- **WHEN** an item of an imported test is revised through the API, and the package is imported again with that revision
- **THEN** the item is unchanged, and the test gains a version that pins the revision

#### Scenario: Unchanged question revised after the import
- **WHEN** a client stores a version of an item at the path at which an import found it unchanged
- **THEN** the path holds the new version, and a test created then in that root pins it

#### Scenario: Unchanged passage revised after the import
- **WHEN** a package is imported twice more in which one of two questions about a stimulus is revised, a client stores two versions of the stimulus at its path in the first import's root, and a candidate takes a test created then in the last import's root
- **THEN** the candidate sees the latest version of the stimulus with that question, and nothing that the test pins has a later version

#### Scenario: Passage revised after a test was delivered
- **WHEN** a client stores versions of a stimulus in the roots of both imports after a test of the second was delivered, and one candidate goes on with an attempt begun before while another begins
- **THEN** both see the version of the stimulus that the test pins with each question

#### Scenario: Package from before the revision of a passage
- **WHEN** a client revises a stimulus that an import found unchanged, and imports that package again
- **THEN** the stimulus and each question about it gain a version, a test created then in the last import's root shows the stimulus of the package, and `restored` names the stimulus with the version it was

#### Scenario: Passage revised in the roots of both imports
- **WHEN** a package is imported again in which one of two questions about a stimulus is revised, a client stores a version of the stimulus in the second import's root and then one in the first's, and a candidate takes a test created then in a new root in which both questions are placed
- **THEN** the candidate sees the version stored in the second import's root with the question that import revised, and that in the first's with the other

#### Scenario: Section of an import placed in a root
- **WHEN** a client creates a root holding a section that an import revised, by itself or beside the item it refers to, which the import found unchanged
- **THEN** the export of a test there that refers to the section holds the item once, with its pictures

#### Scenario: Changed question of an unchanged passage
- **WHEN** a candidate takes a test of an import that stored a version of a question and found the stimulus that the question refers to unchanged
- **THEN** the candidate sees the stimulus with the question

### Requirement: One version at a path of a test
The kernel SHALL refuse with 422 and the code `invalid_content` a test or a section document whose references, at any depth, lead to two versions at one path, as they do where a document that an import found unchanged finds another version in the root it was stored in, naming the path.

#### Scenario: Path that leads to two versions
- **WHEN** a package is imported again in which one of two questions about a stimulus is revised, a client stores a version of the stimulus in the second import's root, creates a test of both questions there, and creates it again once the unchanged question is stored at its path there too
- **THEN** the kernel refuses the first, naming the path of the stimulus, and a candidate who takes the second sees that version with both questions

#### Scenario: Section that leads to an earlier version of a question
- **WHEN** an import finds a section and the item it refers to unchanged, a client stores a version of the item in that import's root, and creates a test there that refers to the section and to the item
- **THEN** the kernel refuses the test, naming the path of the item

### Requirement: Files that a module may load
An import SHALL take an item with a portable custom interaction, or a document that names a module or a web page, for unchanged only at the path of its latest version and where the package holds the same assets, each at the same path, as the root of that version, since such a file loads others by names that no document states.

#### Scenario: File that a module may load changed
- **WHEN** a client imports a package again in which a file that no document names is another, and one of whose items has a portable custom interaction
- **THEN** that item gains a version, and an item without such an interaction does not

### Requirement: Earlier documents that a package brings back
The answer to an import SHALL name in `restored` each content object of which the import stored a version that corrects the one before it and not an earlier one (`specs/kernel/results` "What counts as a correction"), with the number of the latest such version.

#### Scenario: Package that brings an earlier document back
- **WHEN** a client imports a package of an item, then one that revises the item, and then the first again
- **THEN** the item gains a third version, and `restored` names it with version 1

#### Scenario: Package that brings an earlier picture back
- **WHEN** a client imports a package of a test, then the same with another picture, and then the first again
- **THEN** `restored` names the item, the stimulus, the section, or the test that shows the picture, with version 1, and nothing else

### Requirement: Response processing templates of a package
An import SHALL store an item that takes its rules from a template of the package (`specs/qti/content-packages` "Response processing templates in the package") with these rules in the place of its reference to the template, and otherwise byte for byte. It SHALL refuse a package with an item that these rules make invalid, naming the item's file, and one whose items would hold more than 500 MB of such rules together.

#### Scenario: Package with a template
- **WHEN** a package is imported whose item names in its `template-location` a response processing template of the package, which sets `SCORE` to 0.5
- **THEN** the kernel stores the item with the template's rules in the place of the `qti-response-processing` that named it, and a wrong answer scores 0.5

#### Scenario: Package with a template imported again
- **WHEN** a client imports such a package twice, and then with another score in the template alone
- **THEN** the second import makes no version of the item, and the third makes its version 2

#### Scenario: Item that its template makes invalid
- **WHEN** the template sets `BONUS`, which the item does not declare
- **THEN** the kernel responds with 422 and the code `invalid_content`, naming the item's file, and stores nothing

#### Scenario: Package whose items would hold too many rules
- **WHEN** 101 items of a package name one template whose rules hold 5 MB
- **THEN** the kernel responds with 422 and the code `invalid_content`, and stores nothing

### Requirement: Template of an item sent alone
The kernel SHALL refuse with 422 and the code `invalid_content` an item that a client creates and that takes its rules from a template that is not standard, giving the line and column of the reference to it: the rules belong in the item.

#### Scenario: Item that names a template the kernel does not hold
- **WHEN** a client creates an item whose `template` is `https://example.org/rptemplates/half-credit.xml`, in the root of an imported package that holds the file its `template-location` names
- **THEN** the kernel refuses it, naming the template, and stores nothing

### Requirement: Resources of other types
Importing a content package SHALL store each file of a resource of any other type of the content package schema, such as a response processing template, external metadata, usage data, or a pronunciation lexicon, as an asset, which an export declares with that type again. It SHALL refuse a package with an LTI resource link, naming the resource: another tool shows what a test names there in the place of an item, which the kernel can neither deliver nor score.

#### Scenario: Files that are neither content nor shown
- **WHEN** a client imports a package of an item and a resource of each such type, and exports the item
- **THEN** the import lists the file of each resource among its assets, and the export declares each with the type it came with

#### Scenario: LTI resource link in an import
- **WHEN** a client imports a package with a resource of type `imsbasiclti_xmlv1p3`
- **THEN** the kernel refuses it with 422 and the code `invalid_content`, naming the resource, and stores nothing

### Requirement: Assets named as files
The kernel SHALL refuse with 422 and the code `invalid_content` a document a client creates of which a reference to an asset (`specs/qti/content-packages` "Assets are files of the package"), an absolute URL among them, resolves to no asset of its root, giving once each such reference as it is written, with the line and the column of the first. A link the candidate follows, `href` of `a`, is no asset. An import SHALL refuse a document that names another or the manifest as an asset.

#### Scenario: Item created with an image of another host
- **WHEN** a client creates an item whose body holds `<img src="https://other.example/mars.png" alt="Mars"/>` and a link to `https://other.example/`
- **THEN** the kernel refuses, giving the line and the column of the image's URL and not of the link's, and stores nothing

#### Scenario: Document created before its image
- **WHEN** a client creates at `items/a.xml` of a root an item that shows `../images/mars.png`, uploads `images/mars.png` to the root, and creates the item again
- **THEN** the kernel refuses the first, naming `../images/mars.png`, its line, and its column, and creates the second

#### Scenario: Document shown as an image
- **WHEN** a client imports a package of which an item shows another item's document with `object`
- **THEN** the kernel refuses the package, naming the item and the reference, and stores nothing

### Requirement: Modules resolved within the root
For each portable custom interaction of an item a client creates, the kernel SHALL find its modules among the assets of the item's root, as `specs/qti/content-packages` "Portable custom interaction modules" finds them in a package, and SHALL refuse with 422 and the code `invalid_content` an item that names a module without a location there, or module resolution files of more than 1 MiB together, naming the file at fault.

#### Scenario: Item created beside its modules
- **WHEN** a client uploads a module resolution file and the modules it locates to a root, and creates there an item whose portable custom interaction names them
- **THEN** the item is created, and a candidate's item view carries the asset URL of each module

#### Scenario: Item created without its modules
- **WHEN** a client creates, in an empty root, an item whose portable custom interaction names the modules `axes` and `graph`
- **THEN** the kernel refuses, naming each module

#### Scenario: Module resolution files past 1 MiB
- **WHEN** a client creates an item that names two module resolution files of its root, of 600 kB each
- **THEN** the kernel refuses, naming the second

### Requirement: Package size
The kernel SHALL refuse with 413 and the code `body_too_large` a content package larger than 128 MiB, which holds a file at the 100 MB of "Assets" with room for the package's other files.

#### Scenario: Oversized package
- **WHEN** a client imports a content package of 129 MiB
- **THEN** the kernel responds with 413 and the code `body_too_large`

### Requirement: Length of a document in a package
The kernel SHALL refuse with 422 and the code `invalid_content` a package that holds a QTI document of more than 2 MiB, the most that one sent alone takes, naming it, since a client that reads a version is sent its document whole.

#### Scenario: Package with a document longer than one sent alone
- **WHEN** a client imports a package whose item `items/long.xml` takes 2 MiB and one byte
- **THEN** the kernel responds with 422 and the code `invalid_content`, names `items/long.xml` and the limit, and stores nothing

### Requirement: Memory of a package's documents
The kernel SHALL refuse with 422 and the code `invalid_content` a package whose documents, read, would take more than 256 MiB of memory less the length of the package ("Memory for the documents" in `specs/qti/content-packages`), naming the limit and that the package is to be split, so that an import holds at most 256 MiB, whatever its documents hold.

#### Scenario: Package whose documents take too much memory
- **WHEN** a client imports a content package of 178 kB that holds ten items of 900,000 empty paragraphs each
- **THEN** the kernel responds with 422 and the code `invalid_content`, names the first item and the limit, and stores nothing

### Requirement: Memory for content
An instance SHALL read one at a time of the QTI documents and stylesheets that are sent alone and of the documents that a client asks it to describe, a further request waiting for its turn after the instance received its body; of documents that wait it SHALL hold at most 16 MiB. Content then takes a stated memory however many requests carry it, and no operation of a candidate waits for that turn.

#### Scenario: Many documents sent at once
- **WHEN** clients send at once 12 items of 99,000 elements and text, and 4 tests of 33,000 item references
- **THEN** the kernel stores each, and takes at most 272 MiB for them

#### Scenario: Many descriptions at once
- **WHEN** clients ask at once for 12 descriptions of an item of 99,000 elements and text
- **THEN** the kernel answers each, and takes at most 128 MiB for them, as it does for 12 of an item of 40,000 vendor-defined operators whose title has 1,024 characters

### Requirement: Assets streamed to the object store
The kernel SHALL send each asset of a package to the object store as it expands it, holding at most 64 MiB of them.

#### Scenario: Package of large assets
- **WHEN** a client imports a package of three assets of 90 MB
- **THEN** the kernel stores each, and takes at most 72 MiB for the import

### Requirement: Memory of a test
A test version, read with the section documents, items, and shared stimuli that it pins, SHALL take at most 128 MiB of memory, since an instance that delivers the test keeps them all; so SHALL a section document, read with those that its references lead to, and an item, read with the shared stimuli that it presents. Each version SHALL count once, as "Memory for the documents" in `specs/qti/content-packages` counts it.

#### Scenario: Test whose section documents take too much memory
- **WHEN** a client creates a test that refers to two section documents of 90,000 empty paragraphs each
- **THEN** the kernel responds with 422 and the code `invalid_content`, naming the test, what it takes, and the limit

#### Scenario: Test of items that take too much memory
- **WHEN** a client imports a package of a test and three items of 50,000 empty paragraphs each that it refers to, or creates the test beside those items
- **THEN** the kernel responds with 422 and the code `invalid_content`, naming the test, what it takes, and the limit, and stores nothing of what was sent

### Requirement: Memory of the tests of attempts
An instance SHALL keep the test versions and shared stimuli that it has read for attempts in the memory that `docs/kernel.md` states, whatever their documents hold. It SHALL read at once those that take at most 128 MiB of memory together, each counted as "Memory of a test" counts it until it is built, and SHALL read one that takes more, as a test with its corrections may, alone. A request for which there is no room SHALL wait, and be refused, as "Waiting for content's turn" says.

#### Scenario: Large tests kept
- **WHEN** a client creates a delivery of each of three tests that take nearly the 128 MiB that one may
- **THEN** the instance keeps no more than 128 MiB of them

#### Scenario: Large tests asked for at once
- **WHEN** clients start at once an attempt of each of those three deliveries
- **THEN** the kernel starts each, and takes at most 128 MiB more to read their tests

### Requirement: Waiting for the tests of attempts
A request for an attempt, a start included, SHALL hold neither a connection to the database nor a lock while its test waits for room or is read for another request, and SHALL read it once, also where the instance has no room to keep it. A rescoring or a change of a delivery SHALL read what it needs before it locks the delivery. A reading of at most 16 MiB, as an ordinary test takes, SHALL wait behind at most one of the larger ones that wait.

#### Scenario: Crowd at large tests
- **WHEN** an instance reads a test that takes all of the 128 MiB, more clients than it has connections to the database start attempts of that test and of another as large, and the candidate of an attempt of a third test saves a response
- **THEN** the kernel stores the response meanwhile, and starts each of the attempts once its test is read

#### Scenario: Test that there is no room to keep
- **WHEN** an instance that keeps a test of 96 MiB reads another as large for a start, and has no room to keep it as well
- **THEN** the start goes on with what was read for it, and does not read the test again

#### Scenario: Ordinary test behind large ones
- **WHEN** an instance reads a test that takes all of the 128 MiB, two more as large wait for room, and then one that takes 16 MiB does
- **THEN** it is read once the first of the two has been, before the second

#### Scenario: Delivery whose test is being read
- **WHEN** a client rescores a delivery, or changes its part schedule, and the instance has yet to read the version that this needs
- **THEN** the kernel starts an attempt of the delivery meanwhile

### Requirement: Content that takes too much memory
The kernel SHALL refuse with 422 and the code `invalid_content` a test, a section document, or an item that takes more than "Memory of a test" allows, when it is sent, alone or in a package, naming the document, what it takes, and the limit, and SHALL store nothing. It SHALL refuse so to describe a section document whose items have grown past the limit since.

#### Scenario: Section document that leads to too much
- **WHEN** a client sends a section document that refers to three items of 50,000 empty paragraphs each, in a package or beside them, or asks for the description of one whose items have grown to as much since it was stored
- **THEN** the kernel responds with 422 and the code `invalid_content`, naming the section document, what it takes, and the limit

#### Scenario: Item whose stimuli take too much memory
- **WHEN** a client sends an item that presents two stimuli of 90,000 empty paragraphs each, in a package or beside them
- **THEN** the kernel responds with 422 and the code `invalid_content`, naming the item, what it takes, and the limit

### Requirement: Text of an item
An item SHALL hold at most 8 MiB of text, its own and that of each shared stimulus at every reference to it, since a candidate who opens the item is sent all of it. The kernel SHALL refuse one that holds more with 422 and the code `invalid_content`, when it is sent, alone or in a package, and when a test that would pin it is, naming the item, what it holds, and the limit, and store nothing.

#### Scenario: Item that refers to a long stimulus many times
- **WHEN** a client sends an item that refers nine times to a stimulus of a million letters, in a package or beside it
- **THEN** the kernel refuses it, naming the item, what it holds, and the limit

#### Scenario: Stimulus that grew since its item was stored
- **WHEN** a client creates a test of an item whose stimulus has a later version, with which the item holds more than 8 MiB of text
- **THEN** the kernel refuses the test, naming the item, what it holds, and the limit

### Requirement: Package export
The kernel SHALL export a test version, or a set of 1 to 1,000 item versions, as a QTI 3 content package containing every referenced document byte for byte as stored, the assets of its root, and the manifest metadata each was imported with. Roots that hold the same bytes at one path SHALL give the package that file once; roots that hold different bytes at one path SHALL make the kernel refuse the export, since a package holds one file at a path.

#### Scenario: Export of a test version
- **WHEN** a client exports a test version
- **THEN** the kernel returns a content package that, imported into an empty tenant, yields content equivalent to the exported version, as `specs/qti/content-model` "Equivalence of written XML" defines it

#### Scenario: Export of roots holding one file at one path
- **WHEN** a client exports item versions of two roots that hold the same bytes at one path, or different bytes at one path
- **THEN** the package holds that file once in the first case, and the kernel refuses the export in the second, naming the path, a document of each root, and the member of the request that names the content

#### Scenario: Export of 1,000 item versions
- **WHEN** a client exports a set of 1,000 item versions, and one of 1,001
- **THEN** the package of the first holds each of them, and the kernel refuses the second with 422, naming `/items`

### Requirement: Export of unchanged documents
An export SHALL take a version that an import found unchanged from that import's root, where the root that stored the version stored no other document of the export, and SHALL hold each document once, so that content of several imports of one package is exported as one package.

#### Scenario: Export of the tenant imported again
- **WHEN** a client exports a test assembled of items of two roots, and imports the export into the same tenant
- **THEN** the import stores no version, though the package holds each item below one more directory

#### Scenario: Export of a test whose picture changed
- **WHEN** a client imports a package of three items again in which the picture that one of them shows is another, and exports the test, or the three items alone
- **THEN** the package holds the new picture and the three items

#### Scenario: Export of questions that share a passage
- **WHEN** a client exports two items that refer to one stimulus, of which a later import stored one and found the other and the stimulus unchanged
- **THEN** the package holds the stimulus once, and yields both items and the stimulus in an empty tenant

#### Scenario: Export of a passage revised after an import found it unchanged
- **WHEN** a client then stores a version of the stimulus, which shows a picture uploaded for it, and exports the item of the later import, and a test of both items created then
- **THEN** each package holds the stimulus once, as revised, with its picture

#### Scenario: Export of a passage revised with another picture than its question's
- **WHEN** a package is imported again in which a question about a stimulus now shows a picture, a client stores a version of the stimulus in the first import's root with another picture at the same path, and exports a test of the question
- **THEN** the kernel refuses the export, naming the path

### Requirement: Export that no package can hold
The kernel SHALL refuse an export whose files break a rule of `specs/qti/content-packages` with 422 and the code `invalid_content`, naming each file and what is wrong with it.

#### Scenario: Export of a file that no package may hold
- **WHEN** a client exports an item whose root holds a file `film.mp4` that begins with `#EXTM3U`
- **THEN** the kernel refuses the export, naming `film.mp4`

### Requirement: Stimuli of exported items
The kernel SHALL export with an item version the stimulus it refers to, in the latest version at that path of the item's root, as a test created then would pin it.

#### Scenario: Export of questions about one passage
- **WHEN** a client exports an item that refers to a shared stimulus, and then that item with a second one that refers to it
- **THEN** each package holds the stimulus once, and imported into an empty tenant, yields the items that present it

#### Scenario: Export of an item whose stimulus is deleted
- **WHEN** a client exports an earlier version of an item, which refers to `../stimuli/passage.xml`, whose stimulus was deleted once no latest version referred to it
- **THEN** the kernel refuses with 422, naming `/items`, the path of the item, and the reference

### Requirement: Package export size
The kernel SHALL refuse an export whose files, with the assets of their roots, hold more than the 128 MiB of "Package size", before it reads any of them, or whose package would be larger than those 128 MiB, so that every package it exports can be imported and an export holds no more in memory than an import. It SHALL refuse one whose documents, read, would take more memory than the kernel allows an import of as many bytes.

#### Scenario: Export longer than an import takes
- **WHEN** a client exports content whose package would be larger than 128 MiB
- **THEN** the kernel refuses the export with `invalid_request`

#### Scenario: Export whose documents take too much memory
- **WHEN** a client exports content whose documents, read, take more memory than 256 MiB less the length of its files
- **THEN** the kernel refuses the export with `invalid_request`, naming the limit

#### Scenario: Export whose files exceed the package size
- **WHEN** a client exports content whose files, with the assets of their roots, hold more than 128 MiB
- **THEN** the kernel refuses the export with `invalid_request` before it reads any asset

### Requirement: Manifests of an export
An export SHALL read the manifests of the imports that its content came from one after the other, and SHALL keep of each the resources of the files it holds alone, so that what an import says of other content takes no memory beyond the reading of one manifest. It SHALL refuse an export whose resources take more memory than "Package export size" allows the documents, before it holds more of them.

#### Scenario: Items of many imports
- **WHEN** a client exports an item of each of 24 imports, whose manifests describe another item in 4 MB of metadata
- **THEN** the kernel returns the package, and takes less than 48 MiB of memory for it

#### Scenario: Metadata that takes too much memory
- **WHEN** a client exports those 24 other items, whose metadata takes more memory together than an export may
- **THEN** the kernel refuses with `invalid_request`, naming the limit, and takes less than 160 MiB

### Requirement: One version of a content object in a package
The kernel SHALL refuse an export that would hold two versions of one content object, naming the object, the versions, and where the test's root holds each, before it reads any file. An import knows an object by its QTI identifier, so another identifier would make a second object of one.

#### Scenario: Two versions of an item in an export
- **WHEN** a client exports a test that refers to versions 1 and 2 of one item, or a set of both versions
- **THEN** the kernel refuses with 422, naming the item, both versions, and, for the test, the path of each

### Requirement: Topic in a package
The kernel SHALL export the topic of an item in the metadata of its resource in the manifest, as a classification of the purpose `discipline`, beside the metadata the item was imported with, in the place of an earlier classification of that purpose. A package import SHALL give an item without a topic the first entry of the first such classification of its resource, and SHALL change no topic an item has.

#### Scenario: Topic exported and imported
- **WHEN** a client exports an item of the topic `Ratios` and imports the package into an empty tenant
- **THEN** the item has the topic `Ratios` there

#### Scenario: Import of an item that has a topic
- **WHEN** a client imports a new version of an item of the topic `Ratios` whose manifest classifies it as `Fractions`
- **THEN** the item has two versions and the topic `Ratios`

### Requirement: Metadata computed at an export
The kernel SHALL write for each item of an exported package the QTI metadata that can be read from its document: `itemTemplate`, `timeDependent`, `composite`, `interactionType`, `feedbackType`, `solutionAvailable`, `scoringMode`, and the tool's name and version where the document states them. An element the item's resource was imported with SHALL be exported as it was imported.

#### Scenario: Item of two interactions
- **WHEN** a client exports an item created through the API that holds a hot text and a choice interaction, correct responses, and response processing
- **THEN** its resource states both interaction types, `composite` true, `solutionAvailable` true, and `scoringMode` `responseprocessing`

#### Scenario: Metadata of an import
- **WHEN** a client exports an item whose resource was imported with `solutionAvailable` false and no `composite`
- **THEN** the resource states `solutionAvailable` false, and `composite` as the document has it

### Requirement: Deletion preserves content in use
The kernel SHALL refuse with 409 and the code `content_in_use` to delete a content object while a delivery or a test version references any of its versions, or a reference of the latest version of another content object resolves to it, naming the first 100 of each and counting the rest, and SHALL otherwise delete the object and all its versions permanently.

#### Scenario: Delivered item
- **WHEN** a client deletes an item that a delivery references
- **THEN** the kernel refuses and identifies the referencing delivery

#### Scenario: Test of a delivery being removed
- **WHEN** a client deletes a test whose only delivery's deletion was accepted and whose removal has not ended
- **THEN** the kernel refuses, lists no delivery, and says that the removal of its deliveries is in progress

#### Scenario: Stimulus that an item presents
- **WHEN** a client deletes a stimulus that the latest version of an item presents, stores a version of the item that presents none, and deletes the stimulus again
- **THEN** the kernel refuses the first deletion, naming the item and the number of its version, and makes the second

#### Scenario: Item placed for a section document
- **WHEN** a client deletes an item that a root places at a path to which a section document of that root refers
- **THEN** the kernel refuses, naming the section document, and deletes the item once the section document is deleted

#### Scenario: Unreferenced item
- **WHEN** a client deletes an item that nothing references
- **THEN** the item and all its versions are removed

### Requirement: Roots without content
The first "Object store collection" to begin 30 days or more after a root, and the last asset in it, were created SHALL delete the root with its assets and paths when it stores no version of a content object, its content deleted or none ever created in it, and SHALL remove the bytes that no asset left names. It SHALL keep every root that stores a version, whether the latest or not, since a version stays readable, deliverable, and exportable. A placed version is stored in another root.

#### Scenario: Root whose content was deleted
- **WHEN** the content of an imported package is deleted, and 30 days after the import the object store is collected
- **THEN** the root, its assets, and their bytes are gone, and a request to create an item in the root is refused, naming the root

#### Scenario: Bytes another root holds
- **WHEN** a second import stored the same image, and its content stays
- **THEN** the collection that deletes the first import's root leaves the second's image readable

#### Scenario: Bytes stored again while their root is deleted
- **WHEN** a client uploads the bytes of an asset whose root a collection deletes at that moment
- **THEN** the upload is stored whole, or refused with 503, `temporarily_unavailable`, and `Retry-After: 1`, and stored when the client repeats it

#### Scenario: Root of placed items alone
- **WHEN** the object store is collected while a root of 31 days holds a placed item, and no document was created in it
- **THEN** the root is gone, and the item stays in the root that stores it

#### Scenario: Root in use or recent
- **WHEN** the object store is collected while a root of 31 days stores an item of which a later version is in another root, a root of 31 days without content holds an asset created 29 days ago, and a root of 29 days holds nothing
- **THEN** all three roots stay

### Requirement: Items placed in a root
A client SHALL be able to create a root that holds up to 1,000 items of the tenant, each in the version the request names or, when it names none, the item's latest version at that moment. The kernel SHALL place each version at a path made of a directory and the path the version was stored at, SHALL keep the directory for what is placed in it, where a test finds what a placed version refers to, and SHALL answer with the version and the path of each item, in the order of the request.

#### Scenario: Two versions of one path
- **WHEN** a client creates a root that holds versions 1 and 2 of one item, both stored at one path
- **THEN** the kernel answers with two paths, and a test that refers to both pins both versions

#### Scenario: Item the tenant does not hold
- **WHEN** a client creates a root whose second item names a version the tenant does not hold
- **THEN** the kernel refuses with 422, naming `/items/1`, and creates no root

#### Scenario: Document at the path of a placed item
- **WHEN** a client creates a document or an asset at a path that holds a placed item
- **THEN** the kernel responds with 409 and the code `path_in_use`

#### Scenario: Stimulus beside a placed item
- **WHEN** a client creates a stimulus of its own at the path, in the directory of a placed item, by which the item refers to one of the root that stored it
- **THEN** the kernel responds with 409 and the code `path_in_use`

### Requirement: Paths of placed items
The kernel SHALL refuse with 422 to place an item whose path in the root would be longer than the 1,024 bytes a path of a package holds (`specs/qti/content-packages` "Entry names a file system may refuse"), and a test that leads, through the documents it refers to, to one whose path in the test's root would be, naming the reference, since no export can hold it.

#### Scenario: Placed path too long
- **WHEN** a client creates a root that holds an item stored at a path of 1,000 bytes
- **THEN** the kernel refuses with 422, naming `/items/0`, and creates no root

#### Scenario: Path too long through a placed section
- **WHEN** a client creates a root that holds a section whose item is stored at a path of 1,000 bytes, and creates there a test that refers to the section
- **THEN** the kernel refuses the test with 422 and the code `invalid_content`, naming the section's file and its item reference

### Requirement: References to placed items
A reference from a document of a root to the path of a placed item SHALL resolve to the version placed there, whatever versions the item gains, and the references of the item SHALL resolve in the root that stored it. A placement alone SHALL keep no item from being deleted, and its path holds nothing after the deletion.

#### Scenario: Items of two imports
- **WHEN** a client creates a root that holds the item `q1` of one import and the item `q2` of another, and then a test in it that refers to both at the paths the kernel answered with
- **THEN** the test version pins the two versions, and a candidate is presented `q1` and `q2`, each with the images of its own import

#### Scenario: Earlier version of an item
- **WHEN** a client creates a root that holds version 1 of an item whose version 2 was stored at the same path of the same root, and a test in it that refers to the item
- **THEN** the test version pins version 1

#### Scenario: Placed item deleted
- **WHEN** a client deletes an item placed in a root, which no test version references, and then creates a test in the root that refers to the item's path
- **THEN** the item is deleted, and the kernel refuses the test, naming the reference

### Requirement: Sections placed in a root
A client SHALL be able to create a root that holds sections of the tenant beside its items, under the rules of "Items placed in a root". A reference of a test to the path of a placed section SHALL pin that version, and the references of the section SHALL resolve in the root that stored it.

#### Scenario: Section that many paths lead to
- **WHEN** a client stores in each of two roots a section that refers to both sections below it, placed there, and so on for 20 levels, asks for the description of a last one, and creates a test that refers to it
- **THEN** the kernel describes it as it does one of its lowest sections, and refuses the test with 422 and the code `invalid_content`, since it includes sections twice

#### Scenario: Item that many sections lead to
- **WHEN** a client creates a test that refers to 40 placed sections, each stored in a root of its own, and each refers to one item, placed there, that names a stimulus 1,000 times
- **THEN** the kernel creates the test, and takes less than 8 MiB of memory for it

#### Scenario: Section of another root
- **WHEN** a client stores a section of three items in one root, and creates a second root that holds the section and a test in it that refers to the section
- **THEN** the test version pins the section and its three items, and an export of it imported into an empty tenant yields an equivalent test

### Requirement: Export of placed items
The package of a test version SHALL hold each item placed in the test's root at the path it is placed at, and the stimuli the item refers to and the assets of the root that stored it under the same directory, so that every reference resolves in the package. The kernel SHALL refuse an export in which a file would be at a path of more than 1,024 bytes there, naming the item and the path.

#### Scenario: Export of a test of placed items
- **WHEN** a client exports a version of a test that refers to two items placed in its root, which two imports stored, each referring to an image of its own at `images/a.png`
- **THEN** the package holds both images, and imported into an empty tenant, it yields the test with both items, each presented with its own image

#### Scenario: File whose path in an export is too long
- **WHEN** a client exports a test of a placed item whose root holds an image at a path of 1,011 bytes
- **THEN** the kernel refuses with 422, naming `/test_version`, the item, and the path of the image in the package

### Requirement: Version a test reaches in several ways
The package of a test version SHALL hold once an item, a section, or a stimulus that the test reaches in several ways, with the files of its root, in the shortest of the directories the test's root holds the files of that root in, the first of several. A reference of the test or of a section that names another of its paths SHALL name that one in the package. Every document SHALL otherwise be byte for byte as stored.

#### Scenario: One version reached in several ways
- **WHEN** a client exports a test that refers to an item placed in its root and to two sections placed there, both of which refer to that item and to another
- **THEN** the package holds each item and the stimulus once, and imported into an empty tenant, it yields a test that presents the same items with the same files in the same order

#### Scenario: Root held in two directories
- **WHEN** a client exports a test that reaches one item of a root in a directory of three levels, and another, whose path takes nearly 1,024 bytes, in a directory of one level
- **THEN** the package holds the files of the root in the directory of one level, in which every path is one of a package

### Requirement: Modules of exported placed items
The package of a test version SHALL also hold the module resolution files and the modules of the portable custom interactions of each placed item at their paths in the root that stored them, since a module location is a path from the top of a package. Roots that hold different files at one such path SHALL make the kernel refuse the export, as "Package export" states.

#### Scenario: Placed item with a module
- **WHEN** a client exports a version of a test that refers to a placed item with a portable custom interaction, whose module `graph` its root's `modules/module_resolution.js` locates at `modules/graph`
- **THEN** the package holds both files at those paths, and imported into an empty tenant, it yields the test with the item, whose interaction loads its module

### Requirement: Content work whose client leaves
The kernel SHALL carry an import or the creation of a document whose turn has come to its end though its client leaves, and SHALL keep the turn until then, so that the instance works on one at a time and a repeat with the same idempotency key is answered with what was stored. An export SHALL count towards the packages an instance holds until its client has received it, and the kernel SHALL end the response of one not received within 10 minutes.

#### Scenario: Client that leaves
- **WHEN** a client closes its connections while the kernel stores the package and the item it sent on them, and sends both again with the same idempotency keys
- **THEN** the kernel has stored the content of both, and answers each repeat with 201, storing nothing

#### Scenario: Export a client does not receive
- **WHEN** a client reads nothing of an export for 10 minutes
- **THEN** the kernel ends the response before its stated length, and the export no longer counts towards the packages the instance holds

### Requirement: Waiting for content's turn
A request that imports or exports a package, or creates or describes a document, SHALL wait at most 10 seconds for the room its body or its export takes, reading none of the body meanwhile, and at most 10 seconds for its turn, and the kernel SHALL then refuse it with 503, the code `temporarily_unavailable`, and a `Retry-After` of 10 seconds. A request refused so SHALL hold neither room nor a place among those that wait, and stores nothing.

#### Scenario: Turn that does not come
- **WHEN** a client imports a package while another import stores its assets in an object store that does not answer, and a second client creates an item
- **THEN** the kernel answers the waiting import after 10 seconds with 503, `temporarily_unavailable`, and `Retry-After: 10`, and stores the item at once

#### Scenario: Room that does not come
- **WHEN** a client sends a package while an instance holds the 256 MiB of packages it may, and no room comes for 10 seconds
- **THEN** the kernel answers 503 with `Retry-After: 10`, having kept nothing of the body

### Requirement: Files of a root
The kernel SHALL return to a client holding `content:read` the file at a path of a root, byte for byte: the latest version of the document stored there, the version of an item placed there, or an asset in its media type. It SHALL answer 404 for a path that holds nothing, and SHALL send a file so that a browser neither sniffs its media type nor runs it with the privileges of the kernel's origin.

#### Scenario: Asset read by its path
- **WHEN** a client reads the path `images/mars.png` of the root of an imported package
- **THEN** the response holds the asset with its media type, `X-Content-Type-Options: nosniff`, and `Content-Security-Policy: sandbox`
