# platform/item-bank Specification

## Purpose

Defines the item bank of an organisation, which is the content its tenant holds in the kernel: importing and exporting content packages, listing content by kind and topic, previewing it, keeping question sets, and deleting it.

## Requirements

### Requirement: The item bank is the tenant's content
The item bank of an organisation SHALL hold exactly the content objects of its tenant in the kernel, and the assessment platform SHALL keep no copy of a document or an asset.

#### Scenario: Item created by another client
- **WHEN** another client of the tenant creates the item `q9` through the kernel's API, and an author then lists the items of the item bank
- **THEN** `q9` is listed

### Requirement: Package import
The assessment platform SHALL import a QTI content package of at most 128 MiB into the item bank, and SHALL answer with its items, tests, sections, and stimuli, each with its identifier and version, whether it is unchanged, and which earlier version it brought back. While the instance has no room for the package beside those of other imports, the import SHALL wait, and SHALL be refused within 1 minute, saying when it may be repeated.

#### Scenario: Package of three items and a test
- **WHEN** an author imports a package holding the items `q1`, `q2`, and `q3` and a test that references them
- **THEN** the response lists four content objects, each with its kind, QTI identifier, title, and version 1

#### Scenario: Package with one changed question
- **WHEN** an author imports a package, then that package with one question changed, and then the first again
- **THEN** the second answer marks each other question unchanged, the third says that the question has the document of version 1 again, and an event stands for each version stored alone

#### Scenario: Package of 129 MiB
- **WHEN** an author imports a package of 129 MiB
- **THEN** the assessment platform refuses with 413 and the code `body_too_large`

#### Scenario: Import without room
- **WHEN** an author imports a package while the instance receives another of 128 MiB, which has not arrived 30 seconds later
- **THEN** the assessment platform refuses with 503, the code `temporarily_unavailable`, and the header `Retry-After`

### Requirement: Refused packages
When the kernel refuses a package, the assessment platform SHALL import nothing and SHALL return the kernel's diagnostics, each with its file and, where the kernel gives them, its line and column.

#### Scenario: Item with an undeclared response
- **WHEN** an author imports a package whose item `q2` binds an interaction to the undeclared response `RESPONSE_2`
- **THEN** the assessment platform refuses with 422, names the file of `q2` with the line and column of the interaction, and the item bank is unchanged

#### Scenario: Items whose score is never set
- **WHEN** an author imports a package whose three items each set `SCORE`, a single float, to a single integer
- **THEN** the assessment platform refuses with 422, names each of the three rules with its file, line, and column, says that `qti-integer-to-float` makes a float of the integer, and the item bank is unchanged

### Requirement: Packages of the same identifiers
An import SHALL say whether the documents whose QTI identifiers are in use here are new versions of that content, and MAY give a prefix that keeps them apart from it, both as the kernel takes them. Without the first, the assessment platform SHALL refuse a package with a document that differs from that content with 409 and the code `qti_identifier_in_use`, import nothing, and return what the kernel names: each document with its title, and the content here with its title and version.

#### Scenario: Questions of two sellers
- **WHEN** an author imports a package whose question `q1` is another than the `q1` here, without a word of how they are related, and then with the prefix `kings-`
- **THEN** the first is refused, naming both questions by their titles, and the item bank is unchanged, and the second stores `kings-q1` beside `q1`, each at version 1

#### Scenario: Prefix that no identifier begins with
- **WHEN** an author imports a package with the prefix `2nd-`
- **THEN** the assessment platform refuses with 422 and names `identifier_prefix`

### Requirement: Listing content
The assessment platform SHALL list to a request with `content:read` the content objects of the item bank with their kind, QTI identifier, title, and versions, filterable by kind, by title, and by up to 100 identifiers, and SHALL return one of them by its identifier.

#### Scenario: Tests only
- **WHEN** an author lists content with the kind `test` in an item bank holding 2 tests and 30 items
- **THEN** the 2 tests are returned, each with its versions

#### Scenario: Questions chosen last week
- **WHEN** an author lists the content objects of 40 identifiers, of which a colleague has deleted 1 and given 2 a new version
- **THEN** 39 are returned, the 2 as of their new versions

#### Scenario: Content object by its identifier
- **WHEN** an author requests the item `q1`, at version 2, by its identifier
- **THEN** its kind, QTI identifier, title, and versions are returned as the list shows them

### Requirement: Kinds of listed questions
The list of content SHALL give each item its kinds, among `choice`, `statements`, `typed`, `essay`, `spoken`, `gaps`, `words`, `picture`, and `other`, SHALL be filterable by one, and SHALL give the content created last first. An item in parts SHALL have the kind of each part, media interactions SHALL count as none, the portable custom interaction that records an answer SHALL count as `spoken`, and any other portable custom interaction as `other`.

#### Scenario: Essays alone
- **WHEN** an author lists the items of the kind `essay` in an item bank of 30 choice items and 2 essays
- **THEN** the 2 essays are returned

#### Scenario: Imported slider item
- **WHEN** an author imports an item with a slider interaction and lists the items
- **THEN** it is listed first, of the kind `other`

#### Scenario: Spoken question
- **WHEN** an author writes a spoken question and lists the items of the kind `spoken`
- **THEN** that question is returned

#### Scenario: Imported custom interaction
- **WHEN** an author imports an item with a portable custom interaction that does not record, and lists the items of the kind `spoken` and those of the kind `other`
- **THEN** it is among those of the kind `other` alone

#### Scenario: Question in two parts
- **WHEN** an author lists the items of the kind `words`, among them one whose parts are marked words and a choice
- **THEN** that item is returned, with the kinds `words` and `choice`

### Requirement: Points of a listed question
The list of content SHALL give each item the points it gives at most, as its latest version declares them, and none where it declares none; and what one answer to that version gives (`specs/qti/content-inspection` "Scores of one answer"), where its document shows it.

#### Scenario: Questions of 5 and of 10 points
- **WHEN** an author lists an item of 5 points, one of 10, and an imported one that declares no maximum
- **THEN** the first is listed with 5 points, the second with 10, and the third without points

#### Scenario: Options of 1 to 5 points
- **WHEN** an author lists a question whose five options give 1 to 5 points, and a question set of it and of one whose wrong answers take 1 of its 4 points away
- **THEN** the question is listed with answers that give 1 to 5 points, and the set with those and with answers that give -1 to 4

### Requirement: Topic of a question
A request with `content:write` SHALL state, change, and remove the topic of an item, as `specs/kernel/content-repository` "Topic of an item" defines it, and a request with `content:read` SHALL list the topics in use and the items of a topic, of a kind, and with words in their title, together.

#### Scenario: Choice questions of a topic
- **WHEN** an author lists the items of the kind `choice` and the topic `Ratios`, in an item bank with 3 choice items and 1 essay of that topic and 20 items of others
- **THEN** the 3 choice items are returned

### Requirement: Reading content
The assessment platform SHALL return to a request with `content:read`, for a content version, its document as stored and its description: its title, the kinds of question it asks, its outcome declarations with their ranges, the outcomes scored externally, whether it declares a context variable, and the vendor-defined extensions of the version and of what it pins (`specs/kernel/content-repository` "Content description"), each of another document with that document's title.

#### Scenario: Essay item
- **WHEN** an author reads the description of an item whose outcome `SCORE` is scored by a human with a maximum of 5
- **THEN** the description lists `SCORE` as externally scored with the maximum 5

#### Scenario: Item with a portable custom interaction
- **WHEN** an author reads the description of an item that holds a portable custom interaction
- **THEN** the description gives the kind of question `other`

#### Scenario: Test with an item written for another system
- **WHEN** an author reads the description of a test whose item "Map" holds a `qti-custom-interaction`
- **THEN** the description lists the extension with the title "Map"

### Requirement: Entries of a table that no score reaches
The description of a content version SHALL give, with each outcome that is looked up in a table, the source values of the entries that no score reaches (`specs/qti/content-inspection` "Entries that no number reaches").

#### Scenario: Grades of an imported question from the lowest bound up
- **WHEN** an author imports a question whose table gives `GRADE` the value `C` from 0 and `A` from 50, in this order
- **THEN** its description gives 50 for `GRADE`

### Requirement: Entries of a mapping that no answer reaches
The description of an item version SHALL give, for each response variable, the keys of the entries of its mapping that no answer reaches (`specs/qti/content-inspection` "Entries of a mapping that no answer reaches").

#### Scenario: Imported question with an exact spelling after any
- **WHEN** an author imports a question whose mapping gives 0.5 for `York` in any case, and after it 1 for `York` in its exact case
- **THEN** its description gives `York` for its response variable

### Requirement: What will not work in an item
The answer of an import and the description of an item version SHALL say whether nobody can score on it, or else its key holds an answer that no candidate can give, and which kinds of companion material it declares, which Provatia does not show to candidates. The description SHALL also give each such answer, the number allowed where the key holds more, the options, the line and column of the key, and what the author calls each material. The import SHALL store such an item as any other.

#### Scenario: Package with a key that names no option
- **WHEN** an author imports a package whose item `q2` has the key `C` over the options `A` and `B`
- **THEN** the package is imported, the answer says of `q2` that nobody can score on it, and the description of `q2` gives `C` and both options

#### Scenario: Question with a calculator
- **WHEN** an author imports a package whose item `q1` declares a calculator described as "A scientific calculator"
- **THEN** the answer gives a calculator for `q1`, and the description of `q1` gives it with its description

### Requirement: Where content is used
The assessment platform SHALL return to a request with `content:read` the tests whose latest version holds a version of an item, a section, or a stimulus, each with its title and the version it holds, and for each test the number of examinations that offer a version of it. It SHALL also return the sections kept as documents of their own that hold it, and for a stimulus the items that refer to it. A test of a preview SHALL not be among them.

#### Scenario: Question used in an earlier version
- **WHEN** an author reads where a question at version 2 is used, which the test "Planets" holds at version 1, and which two examinations offer
- **THEN** the answer names "Planets", version 1 of the question, and 2 examinations

#### Scenario: Question used nowhere
- **WHEN** an author reads where a question is used that no test holds
- **THEN** the answer names nothing

### Requirement: Question sets through which a test holds a question
Each test that the answer of "Where content is used" names SHALL name each question set through which it holds the content object, with the versions of the object that the latest version of the set holds.

#### Scenario: Question of a set in a test
- **WHEN** an author reads where a question is used that the set "Ratios" holds at version 1, through which the test "Planets" holds it
- **THEN** the answer names "Ratios", and "Planets" through "Ratios" with version 1

### Requirement: Examinations that offer a test
The assessment platform SHALL return to a request with `content:read` each published and each closed examination that offers a test, in any version, in pages and the latest created first, with what "Examinations that hold a question" states of each. The version of each SHALL be the one it was published with, or that of its last rescoring with the test (`specs/platform/rescoring`).

#### Scenario: Test changed after a publication
- **WHEN** an examination offers version 1 of a test and is closed, version 2 is stored, a second examination is published with it, and an author reads which examinations offer the test
- **THEN** the answer names the second with version 2, then the first with version 1, and once the first is rescored with version 2 of the test, both with version 2

### Requirement: Examinations that hold a question
The assessment platform SHALL return to a request with `content:read` each published and each closed examination whose test holds an item, whatever version of the test it offers, in pages and the latest published first: its title, its state, when it opens, the versions of the item that score it, and how many of its entries have started an attempt and have a released result.

#### Scenario: Test given the corrected question after an examination
- **WHEN** the question of the closed examination "Tryout 1" is corrected as version 2, its test is saved with version 2, a second examination of the test is published, and an author reads which examinations hold the question
- **THEN** the answer names the second examination with version 2, and "Tryout 1" with version 1

#### Scenario: Question exchanged for another
- **WHEN** a question of the test of a closed examination is exchanged for another, and an author reads which examinations hold each
- **THEN** the examination is named for the first question, and for the second none is

### Requirement: Examinations that present a passage
The assessment platform SHALL return the examinations whose test holds a passage as it does those of a question, each with the versions of the passage that whoever starts next is presented (`specs/kernel/content-repository` "Deliveries of a stimulus").

#### Scenario: Passage of an open examination
- **WHEN** an author corrects the passage of a published examination as version 2, stores the next version of its test, and reads which examinations hold the passage, before and after an administrator rescores the examination with that version of the test
- **THEN** the examination is named with version 1 before, and with version 2 after

### Requirement: Preview
The assessment platform SHALL let a request with `content:read` take a test version, or an item version presented in a test of that one item, as a candidate would, in a preview attempt of the kernel that belongs to no examination, started with any environment identifier and context variable values the request states, and, for a test with adaptive sections, with the CAT engine credentials the request carries as a publication carries them.

#### Scenario: Preview of a test
- **WHEN** an author previews version 2 of a test and answers its three items
- **THEN** the author sees each item as a candidate would, and no examination lists the attempt or its result

#### Scenario: Preview of an item
- **WHEN** an author previews an item that holds a choice interaction
- **THEN** the author answers it in the player as the only item of a test

#### Scenario: Preview of an adaptive test
- **WHEN** an author previews a test with an adaptive section, with the credentials of its CAT engine, and another author previews it without them
- **THEN** the first sees the first item, and the second is refused with 422, naming the engine reference

#### Scenario: Preview with a context
- **WHEN** an author previews a test whose item prints the context variable `COHORT`, stating `"B2"` for it
- **THEN** the item the author sees shows `B2`

#### Scenario: Preview of a test whose parts are chosen
- **WHEN** a client previews a test whose parts `physics`, `chemistry`, and `biology` are each chosen by `SUBJECTS`, first without a value for it, and then with `chemistry`
- **THEN** the platform refuses the first with 409 and `nothing_presented`, and the second begins at the item of `chemistry`

### Requirement: Preview of an unsaved question
The assessment platform SHALL let a request with `content:write` preview a question it carries and has not saved, as "Preview" states for an item version, SHALL refuse one it would refuse to save, and SHALL list the item of the preview nowhere.

#### Scenario: Question previewed before it is saved
- **WHEN** an author previews a question of four options that is not saved, and lists the items
- **THEN** the author answers it in the player, and the list does not hold it

#### Scenario: Change previewed
- **WHEN** an author previews a changed text of a question at version 1
- **THEN** the preview shows the changed text, and the question stays at version 1

### Requirement: Previewed item versions
The assessment platform SHALL preview the item version named, also one that a later version replaced at its path in its root.

#### Scenario: Item version replaced at its path
- **WHEN** an author previews version 1 of an item whose version 2 another client stored at the same path of the same root
- **THEN** the preview presents version 1

### Requirement: Previews are removed
The assessment platform SHALL delete what it created in the kernel for a preview, its delivery, the test of one item, and the item of an unsaved question, when the preview is ended, and no later than 24 hours after it began, terminating an attempt still open, also where the kernel's answer to a creation was lost. Neither the item bank nor the tests an examination may offer SHALL list that test. A removal the kernel refuses SHALL keep no other preview from its own.

#### Scenario: Preview left open
- **WHEN** an author starts a preview of an item and closes the browser without ending it
- **THEN** 24 hours later the tenant holds neither the preview's delivery nor its test of one item

#### Scenario: Preview of an unsaved question left open
- **WHEN** an author starts a preview of a question that is not saved and closes the browser without ending it
- **THEN** 24 hours later the tenant holds neither the preview's delivery, its test of one item, nor its item

#### Scenario: Examination created during a preview
- **WHEN** an invigilator lists the tests for an examination while an author previews an item
- **THEN** the list holds the tests of the item bank, and not the one created for the preview

### Requirement: Package export
The assessment platform SHALL export to a request with `content:read` a test version, or a set of item versions with the stimuli they refer to, as the QTI content package the kernel exports.

#### Scenario: Export of a test version
- **WHEN** an author exports version 1 of a test that references three items
- **THEN** the response is a content package that, imported into the item bank of another organisation, creates that test and its three items

### Requirement: Metadata of exported questions
An exported package SHALL state for each item, in QTI's own metadata, the kinds of its interactions, whether it is composite, templated, and time dependent, its feedback, whether it holds a solution, who scores it, and the tool that wrote it, as far as the metadata it was imported with does not (`specs/kernel/content-repository` "Metadata computed at an export").

#### Scenario: Essay written here
- **WHEN** an author exports an essay written in the item bank
- **THEN** its resource states the interaction type `extendedTextInteraction`, the scoring mode `human`, and that it is not composite

### Requirement: Deleting content
The assessment platform SHALL delete a content object with all its versions at a request with `content:write`, and SHALL refuse while a test version, an examination that is not deleted, or a delivery references one of its versions, or the latest version of a question or a question set refers to it. It SHALL refuse to give an examination a test whose deletion it has asked the kernel for and not settled, naming `/test`.

#### Scenario: Unreferenced item
- **WHEN** an author deletes an item that no test references
- **THEN** the item is no longer listed

#### Scenario: Draft given a test as it is deleted
- **WHEN** an invigilator gives a draft the test "Planets" while an author deletes that test
- **THEN** either the deletion is refused with 409, stating one examination, or the change is refused with 422, naming `/test`, and no examination offers a test the item bank no longer holds

### Requirement: Deletion of what was read
A deletion that names as `If-Match` the `ETag` of the content object as its client read it SHALL be refused once the object has another version or topic.

#### Scenario: Version stored since the content was read
- **WHEN** an author reads a question, a colleague stores another version of it, and the author deletes it with the `If-Match` of the `ETag` read
- **THEN** the assessment platform refuses with 412 and `precondition_failed`, and both versions are kept

### Requirement: What keeps content from being deleted
A refused deletion SHALL state, of a test, how many examinations offer it, or else the deliveries that another client of the tenant created of it, and of other content the test versions that reference it, each with the title of its test, and the questions and question sets whose latest version refers to it, each with its title.

#### Scenario: Item of a published examination
- **WHEN** an author deletes an item that the test "Planets" of a published examination references
- **THEN** the assessment platform refuses with 409, and names version 1 of "Planets"

#### Scenario: Test that examinations offer
- **WHEN** an author deletes a test that a published examination and a draft offer
- **THEN** the assessment platform refuses with 409, and states 2 examinations and the title of neither

#### Scenario: Passage of a question in a question set
- **WHEN** an author deletes a passage about which one question asks, then that question, which the question set "Planets" holds, and then the set, the question, and the passage, while no test has any of them
- **THEN** the assessment platform refuses the first with 409, naming the question, and the second with 409, naming "Planets", and deletes the other three

### Requirement: Content deleted while it is previewed
A preview SHALL keep nothing from being deleted. A deletion that only previews hold up SHALL be refused with nothing named, SHALL end them, and SHALL be carried out when it is asked for again, once the kernel has removed what they held.

#### Scenario: Question deleted while it is previewed
- **WHEN** an author deletes a question that a colleague previews, and asks for it again each second
- **THEN** the first request is refused with 409 and nothing named, the preview ends, and a request within 15 seconds deletes the question

#### Scenario: Previewed question of a test
- **WHEN** an author deletes a question that the test "Planets" holds, while a colleague previews it
- **THEN** the refusal names "Planets" alone, and the preview goes on

### Requirement: Structure of a test
The assessment platform SHALL return with a test version the structure that `specs/qti/content-inspection` "Structure of a test" describes, a part without a title being called by those of its sections, with how many questions each test part and section holds in the place of its item references, an item counting as the questions it states. It SHALL say how many of them a candidate is given whom no rule leads past one, unless a CAT engine chooses the items or a selection draws among unequal ones.

#### Scenario: Structure returned
- **WHEN** an author reads an imported test version of one `nonlinear` test part without a title, of the sections `TWK` of 30 items, `TIU` of 35, and `TKP` of 45
- **THEN** the test version is returned with that test part, titled "TWK, TIU, TKP", which holds and gives 110 questions, and its three sections in that order, with 30, 35, and 45

#### Scenario: Text of ten gaps and a page of instructions
- **WHEN** an author reads a test whose section holds a page of instructions, a question, and a text that states 10 questions
- **THEN** the section holds 11 questions, and gives 11

#### Scenario: One question of each pair
- **WHEN** an author reads a test with a section that holds two sections, each of which presents one of its 2 items
- **THEN** the section holds 4 questions and gives 2, and each of the two holds 2 and gives 1

#### Scenario: Question or text of ten gaps
- **WHEN** an author reads a test whose section presents one of two items, a question and a text that states 10
- **THEN** the section holds 11 questions, and the description does not say how many it gives

### Requirement: Questions of a test
A request with `content:read` SHALL read which questions of the latest version of a test can be exchanged: its test parts and sections in order, and of each place the identifier of its item reference, the question the version holds there with its title and its kinds, the points that it and one answer to it give, where its document shows them, and whether it can be exchanged. A question of a question set SHALL be one that cannot, since the set stands whole in its version.

#### Scenario: Question set among the questions
- **WHEN** an author reads the questions of a test that holds one question of 1 point, one whose `SCORE` declares no maximum, and a question set of two
- **THEN** four places are returned in the order of the test, the first with 1 point and the second without points, and the two of the set as ones that cannot be exchanged

#### Scenario: Page of instructions among the questions
- **WHEN** an author reads the questions of a test that holds a page of instructions, an item that stands for no question
- **THEN** the page is not among them

### Requirement: Exchanged questions
A request with `content:write` SHALL create, from a version of a test that was imported or made from a template, the next version, in which the items it names stand in the places it names, and everything else is as before, the weight and the time of each place included. An examination SHALL keep the version it was published with. The request SHALL name the version it was read at, and SHALL be refused with 409 and `test_changed` when the test has a later one.

#### Scenario: First question of a section exchanged
- **WHEN** an author exchanges the first question of version 1 of an imported test, which an open examination uses
- **THEN** version 2 presents the new question in that place and every other question as before, and the examination's candidates are still presented the old one

#### Scenario: Two authors at once
- **WHEN** two authors read version 1, and one exchanges a question and then the other another
- **THEN** the second request is refused with 409 and the code `test_changed`, and version 2 holds the first exchange alone

### Requirement: Later passages and question sets in an exchange
The version that an exchange creates SHALL also hold each passage of the test in the latest version that the questions about it find (`specs/kernel/content-repository` "Content paths"), and each question set that the request names in the version it names, whose points are compared as "Points of an exchanged question" says. An exchange that names neither a question nor a question set SHALL be refused with 422, naming `/questions`, unless a passage of the test has a later version.

#### Scenario: Passage of an imported test corrected
- **WHEN** an author corrects the passage of an imported test, sends an exchange that names no question, and sends another in the version it created
- **THEN** that version presents the corrected passage and every question as before, and the second exchange is refused

#### Scenario: Question set of a test made from a template
- **WHEN** an author corrects a question of a question set that a test made from a template holds, changes the set to hold the correction, and sends an exchange that names the set in its new version
- **THEN** the next version of the test presents the corrected question

#### Scenario: Question set that gives other points
- **WHEN** an author takes a question out of a question set that a test made from a template holds, and sends an exchange that names the set in its new version
- **THEN** the assessment platform refuses with 422, naming the version of the set, and the test has no new version

### Requirement: Answer to a version of a test
The answer to a request that creates a test or a version of one, by an assembly, a revision (`specs/platform/test-assembly`), a template (`specs/platform/test-templates`), or an exchange ("Exchanged questions"), SHALL give the test as of the version the request created, with its number, whatever versions the test was given since.

#### Scenario: Colleague's version before the repeat
- **WHEN** the answer to an author's revision of a test at version 1 is lost, a colleague revises the test, and the author's request is repeated with its idempotency key
- **THEN** the answer gives version 2 with the title the author gave it, and not the colleague's version 3

### Requirement: Places of an exchange
An exchange SHALL be refused with 422, naming what it names wrongly, where it names a place twice, one of a question set, one that "Questions of a test" does not show, or a question the item bank lacks.

#### Scenario: Place of a page of instructions
- **WHEN** a request puts a question in the place of a page of instructions
- **THEN** the assessment platform refuses with 422, naming the place, and the test has no new version

#### Scenario: Question of a question set
- **WHEN** a request exchanges a question that a test holds in a question set
- **THEN** the assessment platform refuses with 422, naming the place, and an exchange of a question beside the set leaves the set in its version

### Requirement: Points of an exchanged question
An exchanged question SHALL give the points of the one whose place it takes: for the whole, by the maxima both declare, and for one answer, compared as `specs/platform/test-templates` "Points of an answer" compares a question with a section. One that gives others, or declares no maximum, SHALL be refused with 422, naming it.

#### Scenario: Two points for one
- **WHEN** an author puts a question of 2 points in the place of one of 1 point
- **THEN** the assessment platform refuses with 422, naming the question, and the test has no new version

#### Scenario: Wrong answer that begins to cost
- **WHEN** an author puts a question of 1 point whose wrong answers take 1 point away in the place of one of 1 point whose wrong answers take none
- **THEN** the assessment platform refuses with 422, naming the question, and the test has no new version

### Requirement: Exchange whose points are not known
Where the question in the place declares no maximum, or the document of either question does not show what an answer gives, the exchange SHALL be made without that comparison, and its answer SHALL name the place as one whose points are not checked.

#### Scenario: New question that does not show what an answer gives
- **WHEN** an author puts an imported question, whose rules multiply, in the place of one of as many points
- **THEN** the test gains a version, and the answer names that place as not checked

#### Scenario: Imported question without a maximum
- **WHEN** an author exchanges a question whose `SCORE` declares no maximum
- **THEN** the test gains a version, and the answer names that place as not checked

### Requirement: Tests whose questions cannot be exchanged
An exchange, and a read of "Questions of a test", SHALL be refused with 409 and `questions_not_exchangeable` for a test whose own document names a file beside it, such as the settings of a CAT engine, a picture, or a section that its package brought, and for one that names more than 1,000 questions itself. Both SHALL be refused with 409 and `test_assembled` for a test the assessment platform assembled, whose assembly is revised instead.

#### Scenario: Adaptive test
- **WHEN** an author exchanges a question of an imported test with an adaptive section whose settings are a file of the package
- **THEN** the assessment platform refuses with 409 and the code `questions_not_exchangeable`, and the test has no new version

### Requirement: Question sets
A request with `content:write` SHALL store a question set, a title with 1 to 200 items of the item bank in order, how many of them are presented, whether they are shuffled, and instructions, as a section of the item bank with versions; a request with `content:read` SHALL read it. Items SHALL be named and refused as those of a section of an assembly are.

#### Scenario: Set of twenty
- **WHEN** an author stores the set "Ratios" of 20 items of which 5 are presented, shuffled
- **THEN** the item bank lists the set at version 1, and an export of a test that holds it holds the set as a document of its own

#### Scenario: Set corrected
- **WHEN** an author stores version 2 of a set that a published test holds
- **THEN** the candidates of that test are presented version 1

#### Scenario: Change of a set cut off
- **WHEN** the kernel has stored version 2 of a set, and the assessment platform fails before it records what the version is made of
- **THEN** version 1 is what a request reads, an assembly of a test that names the set is refused with 422, and both the same change with its idempotency key and another change store a version that tests hold

#### Scenario: Set out of its bounds
- **WHEN** an author stores a set of 2 items of which 3 are presented
- **THEN** the assessment platform refuses with 422, naming `/select`

### Requirement: Points of a question set
A question set SHALL be read and listed with the most points to reach in it, where each of its items declares its maximum and the most is the same for every candidate, and without points otherwise. It SHALL be listed with what one answer to its items gives, each range once, where the document of each item shows it.

#### Scenario: Set filled over several days
- **WHEN** an author stores a set of 12 items of 5 points each, and a colleague adds 18 more of 5 points the next day
- **THEN** the set is listed with 60 points at version 1 and with 150 at version 2
