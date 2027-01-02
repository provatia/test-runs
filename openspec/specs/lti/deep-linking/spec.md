# lti/deep-linking Specification

## Purpose

Defines how an instructor places a delivery in a course through LTI Deep Linking 2.0: the picker, what it creates, and the line item it declares.

## Requirements

### Requirement: Deep linking
On a valid deep linking request, the tool SHALL let the user choose an open delivery of the tenant, or create one with a review policy from a test without adaptive sections, SHALL let the user set the link's attempt limit, a whole number of 1 or more, or none, the default, and SHALL return a deep linking response containing one LTI resource link bound to that delivery. A choice it refuses while the session is open SHALL be answered with a page that says why and links back to the picker.

#### Scenario: Delivery created from a test by an instructor
- **WHEN** an instructor selects a test, a review policy, and an attempt limit, and confirms
- **THEN** a delivery is created and the learning platform receives a signed deep linking response with a resource link for it

#### Scenario: Existing delivery linked by an instructor
- **WHEN** an instructor selects an existing delivery that has an adaptive section
- **THEN** the learning platform receives a resource link for that delivery and no new delivery is created

#### Scenario: Delivery closed after the picker was opened
- **WHEN** an instructor chooses a delivery that was closed since the picker was opened
- **THEN** the tool refuses with 409, says that the assessment is closed, links back to the picker, and binds nothing

#### Scenario: Test with adaptive sections
- **WHEN** an instructor selects a test that has adaptive sections to create a delivery from
- **THEN** the tool explains that such a delivery must be created through the API, links back to the picker, and creates nothing

#### Scenario: No attempt limit chosen
- **WHEN** an instructor creates a link without setting an attempt limit
- **THEN** a learner of the link can start a fourth attempt after completing three

### Requirement: Tests that a person must mark
The picker SHALL list a test of which an outcome, its own or that of an item it presents, is scored by a person (`external-scored` `human`), without letting the user choose it, and SHALL say beside it that nobody can mark it here. It SHALL refuse the choice of such a test with 422, saying the same, and create nothing. An open delivery of such a test SHALL stay a choice, since who made it through the API can have a scorer of their own.

#### Scenario: Test with an essay
- **WHEN** an instructor opens the picker of a tenant with a test whose essay a person marks, and one of choice questions
- **THEN** the first stands without a choice, with the reason, and the second can be chosen

#### Scenario: Essay added after the picker was opened
- **WHEN** an instructor chooses a test whose latest version gained an essay since the picker was opened
- **THEN** the tool says that nobody can mark it here, links back to the picker, and creates no delivery

#### Scenario: Open delivery of a test with an essay
- **WHEN** an instructor chooses an open delivery of a test whose essay a person marks
- **THEN** the learning platform receives a resource link for that delivery

### Requirement: Picker of many titles
The picker SHALL list the open deliveries and the tests, the newest of each first, a page at a time, with a link to the next page of each, and SHALL find both by their titles, which a next page keeps to.

#### Scenario: Title on a later page
- **WHEN** an instructor searches the picker for the title `algebra`, which more open deliveries and more tests match than a page holds, and follows the link to more of either
- **THEN** the picker lists the next page of those that match, and links to no further page after the last

### Requirement: Open deliveries told apart
The picker SHALL say under the title of each open delivery what a learner sees after an attempt, and when it was created, since each delivery it creates has the title of its test. Of a test, which another author may have given the same title, it SHALL say when it was created.

#### Scenario: Two open deliveries of one title
- **WHEN** an instructor opens the picker of a tenant with two open deliveries titled `Placement`, whose review policies are `none` and `responses`
- **THEN** the picker says that a learner sees nothing after an attempt of the first, and the questions and their responses after one of the second, and when each was created

#### Scenario: Two tests of one title
- **WHEN** an instructor opens the picker of a tenant in which two authors each created a test titled `Placement` on one day
- **THEN** the picker says under each the day and the time at which it was created

### Requirement: Titles in no stated language
The tool's pages SHALL stand the title of a delivery or a test, which its author wrote in a language nobody stated, in an element whose language is stated as unknown, by an empty `lang` attribute, so that no voice of the page's language reads it.

#### Scenario: Titles of deliveries and tests
- **WHEN** the picker lists the delivery `Placement` and the test `Placement test`, and an instructor launches a link bound to the delivery `Planets, resit`
- **THEN** each of the three titles stands in an element whose `lang` is empty

### Requirement: Titles as text
The tool's pages SHALL show the title of a delivery or a test, and what an instructor searched for, as text, whatever markup it holds.

#### Scenario: Title that holds markup
- **WHEN** an instructor searches the picker for `"><img src=x onerror=alert(1)>`, which a test has as its title
- **THEN** the picker shows the title and the search as they were written, and holds no image

### Requirement: Line items
The resource link returned by deep linking SHALL carry a line item when, and only when, the version of the test that scores the delivery's attempts declares a `SCORE` outcome with a maximum above 0, since LTI Deep Linking 2.0 section 3.2 requires the line item's `scoreMaximum` to be a "Positive decimal value", and the line item's `scoreMaximum` SHALL be that maximum.

#### Scenario: Test with a declared maximum score
- **WHEN** the test declares `SCORE` with a maximum of 40
- **THEN** the resource link carries a line item with a maximum score of 40

#### Scenario: Assessment rescored with another maximum
- **WHEN** an instructor links a delivery whose test version declares no maximum for `SCORE`, and which was rescored with a version that declares 40
- **THEN** the resource link carries a line item with a maximum score of 40

#### Scenario: Test without a declared maximum score
- **WHEN** the test declares no maximum for `SCORE`
- **THEN** the resource link carries no line item

#### Scenario: Test with a declared maximum of 0
- **WHEN** the test declares `SCORE` with a maximum of 0
- **THEN** the resource link carries no line item

### Requirement: Cancelled choice
The picker SHALL offer to cancel, and the tool SHALL then return a signed deep linking response without a content item, since LTI Deep Linking 2.0 section 2.3 has a tool send the browser back "even if the user selects or creates no items".

#### Scenario: Choice cancelled
- **WHEN** an instructor cancels in the picker
- **THEN** the learning platform receives a signed deep linking response without a resource link, and the tool creates no deep link

### Requirement: Repeated choice
A deep linking choice posted again in a session whose choice has been made SHALL return a response with the resource link of the first choice's deep link, and create nothing. A session SHALL end 1 hour after the request that began it, time for an instructor to browse the picker, and the tool SHALL then refuse its picker and a choice posted in it.

#### Scenario: Choice posted twice
- **WHEN** an instructor's choice is posted twice in one deep linking session, the second with another attempt limit
- **THEN** both posts answer a signed deep linking response whose resource link names the same deep link, with the first post's attempt limit, and the picker of the session is refused

#### Scenario: Choice after an hour
- **WHEN** an instructor posts a choice 61 minutes after the deep linking request
- **THEN** the tool answers 404 with a page, and creates no deep link

### Requirement: Deep linking request without resource links
The tool SHALL refuse with 400 a deep linking request whose `accept_types` lacks `ltiResourceLink`, the only content item the tool returns, with a page saying so, and SHALL keep no deep linking session for it.

#### Scenario: Learning platform accepting no resource link
- **WHEN** an instructor's deep linking request accepts the type `file` alone
- **THEN** the tool answers 400 with a page saying that the learning platform accepts no resource link, and keeps no deep linking session

### Requirement: Deep linking request of a learner
The tool SHALL refuse with 403 a deep linking request of a user whose roles hold one of the learner roles of "Learner launch" in `specs/lti/launches`, as from a learning platform that lets learners open the picker, with a page saying that a learner cannot link an assessment, since the picker lists the tenant's open deliveries and tests and creates deliveries.

#### Scenario: Deep linking request of a learner
- **WHEN** a user with the role `membership#Learner` opens a deep linking request
- **THEN** the tool answers 403 with that page, and no request reaches the kernel

### Requirement: Deep linking request of who only learns at the institution
The tool SHALL refuse as a learner's the deep linking request of a user whose roles say of them only that they learn at the institution: `Student`, `Learner`, or `ProspectiveStudent` of the institution roles (LTI 1.3 Core, appendix A.2.2), beside no role but `User` and `None` of the system roles (appendix A.2.1), which give nobody a task.

#### Scenario: Deep linking request of an institution's student
- **WHEN** a user opens a deep linking request whose only roles are the institution role `http://purl.imsglobal.org/vocab/lis/v2/institution/person#Student`, or its `Learner`, and the system role `User`
- **THEN** the tool answers 403 with that page, and no request reaches the kernel

#### Scenario: Deep linking request of an institution's instructor
- **WHEN** a user opens a deep linking request whose only role is `Instructor` or `Administrator` of the institution, or who is `Student` of the institution and `Instructor` in the context
- **THEN** the tool shows the picker
