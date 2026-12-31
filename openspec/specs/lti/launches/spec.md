# lti/launches Specification

## Purpose

Defines what a launch from a learning platform leads to: a learner's attempt and its limit, the launches that start none, and the language and the words of the tool's pages.

## Requirements

### Requirement: Learner launch
On a valid resource link launch by a learner, a user whose roles include the context role `http://purl.imsglobal.org/vocab/lis/v2/membership#Learner`, its simple name `Learner`, or a sub-role `http://purl.imsglobal.org/vocab/lis/v2/membership/Learner#{sub-rolename}` (LTI 1.3 Core, appendices A.2.3 and A.2.3.1), the tool SHALL resume the learner's open attempt in the delivery bound to the link, or start their first, and SHALL present the player.

#### Scenario: First launch
- **WHEN** a learner launches a resource link for the first time
- **THEN** the tool starts an attempt and shows the first item in the player, on a page that asks the browser to offer no translation

#### Scenario: Relaunch mid-attempt
- **WHEN** a learner launches the same resource link while an attempt is open
- **THEN** the tool shows that attempt at the position where the learner left it

#### Scenario: Learner sub-role or simple name
- **WHEN** a user whose only role is `http://purl.imsglobal.org/vocab/lis/v2/membership/Learner#NonCreditLearner`, or the simple name `Learner`, launches a resource link
- **THEN** the tool treats the user as a learner

### Requirement: Launch after a completed attempt
When a learner who has completed an attempt, and has none open, launches a link that lets them complete another, the tool SHALL start none by itself. It SHALL say how many they have completed and, where the link has a limit, how many are left, and SHALL offer to start another, and to see the answers of the latest where the delivery's review policy shows them.

#### Scenario: Finished quiz opened again
- **WHEN** a learner who completed an attempt with a score of 1 launches its link, which has no limit, and closes the page
- **THEN** the kernel holds one attempt of theirs, and the gradebook keeps the 1

#### Scenario: Answers seen again
- **WHEN** that learner chooses to see their answers, in a delivery whose review policy is `responses`
- **THEN** the tool shows the completed attempt in the player's review mode, and starts none

#### Scenario: Another attempt
- **WHEN** they choose to take it again, and press twice
- **THEN** the kernel starts one attempt, and the tool shows it at both

#### Scenario: Answers not shown
- **WHEN** a learner who has completed 1 of 3 attempts launches a link to a delivery whose review policy is `none`
- **THEN** the page says that they have completed it once and may take it 2 more times, and offers to take it again, and nothing else

#### Scenario: Launch through a second link
- **WHEN** a learner who completed an attempt launches a second link of its delivery, with a line item of its own, and is asked
- **THEN** the second line item receives the score of the completed attempt, whatever they choose

### Requirement: Score of a further attempt
Where a launch that asks before a further attempt names a line item its score goes to, the page SHALL say that the new score replaces the one in the gradebook, even a higher one, or, while the latest attempt awaits a mark, that only the new one goes there.

#### Scenario: Score to be replaced
- **WHEN** a learner is asked after an attempt with a final score, once by a launch with a line item and once by one without
- **THEN** the first page says that the new score replaces the one in the gradebook, even if it is lower, and the second says nothing of a gradebook

#### Scenario: Test without a score
- **WHEN** a learner is asked after an attempt of a test that declares no maximum for `SCORE`, by a launch with a line item
- **THEN** the page says nothing of a gradebook

#### Scenario: Latest attempt not yet marked
- **WHEN** the result of the latest attempt awaits the mark of an essay, and the launch names a line item
- **THEN** the page says that the answers are still being marked, and that only the new score goes to the gradebook

### Requirement: Life of the choice of a further attempt
The tool SHALL keep the choice for 10 minutes, as long as a login, under a random identifier of 256 bits in the address that the page posts to. Where the learner has a later attempt than the one that the choice was offered after, the tool SHALL show it and start none. After the 10 minutes, or once that attempt is gone (`specs/lti/personal-data` "Attempts erased or deleted"), it SHALL start none, and SHALL say to open the assessment again from the learning platform.

#### Scenario: Page left open
- **WHEN** a learner chooses to take it again 11 minutes after the launch
- **THEN** the tool refuses with 404, says to open it again from the learning platform, and starts no attempt

#### Scenario: Learner erased meanwhile
- **WHEN** the kernel erases a learner after the launch that asked them, and they choose to take it again
- **THEN** the tool refuses as after 10 minutes, and the kernel starts no attempt

#### Scenario: Pressed again after the attempt
- **WHEN** a learner chooses to take it again, completes that attempt within the 10 minutes, and their browser posts the choice once more
- **THEN** the tool shows the attempt they completed, and starts none

#### Scenario: Tool stopped after the attempt was started
- **WHEN** the tool is stopped while it records an attempt that a choice started, the learner launches the link again and completes that attempt, and the choice is posted once more within the 10 minutes
- **THEN** the tool shows the attempt they completed, and starts none

### Requirement: Attempt limit of a link
Once a learner has completed as many attempts as the link's attempt limit, or has completed one and the delivery is closed, the tool SHALL start none at a launch. It SHALL show the latest completed attempt for review, or, where the delivery's review policy is `none`, say how many they have completed, and that none is left or that the assessment is closed.

#### Scenario: Attempt limit reached
- **WHEN** a learner who has completed as many attempts as the link's limit launches the link
- **THEN** the tool starts no attempt and shows the latest completed attempt in the player's review mode

#### Scenario: Nothing left and nothing to see
- **WHEN** a learner who has completed 3 attempts launches a link with a limit of 3 to a delivery whose review policy is `none`
- **THEN** the page says that they have completed it 3 times and that no attempt is left, and offers nothing

#### Scenario: Assessment closed after an attempt
- **WHEN** a learner who has completed an attempt launches a link without a limit to its delivery, which was closed since
- **THEN** the tool starts no attempt and shows the completed one in the player's review mode, or, where the review policy is `none`, says that the assessment is closed

### Requirement: Candidate identifier from the launch
The tool SHALL give the kernel, for a learner, a candidate identifier that is the same at every launch by the same issuer and subject claim, differs for another issuer or subject claim, and contains neither the issuer nor the subject claim.

#### Scenario: Two launches of one learner
- **WHEN** the learner with subject claim `a6d5c443` of issuer `https://platform.example` launches two links of deliveries of the same tenant
- **THEN** both attempts carry the same candidate identifier, which contains neither `a6d5c443` nor `platform.example`

#### Scenario: Same subject claim at another issuer
- **WHEN** users with subject claim `a6d5c443` of issuers `https://platform.example` and `https://other.example` each launch a link
- **THEN** their attempts carry different candidate identifiers

### Requirement: Learner whose session ended
Once the kernel refuses the candidate session token of a page that shows the player, such as one left open for longer than the 12 hours the token is valid, the page SHALL say in the player's place, in the page's language, that the session has ended, that the learner launches again from the learning platform in the same browser, and that the answers not sent yet are kept on the device and sent then.

#### Scenario: Answer after the session ended
- **WHEN** a learner whose page is in Indonesian answers a question after the token was revoked
- **THEN** the page says in Indonesian that the session has ended and how to go on, and once the learner launches the link again in that browser, the question shows the answer and the kernel holds it

### Requirement: Breaks of a learner
The LTI tool starts attempts without a PNP document, since no launch carries one, so its page SHALL offer the learner no break. An attempt that another client of the kernel suspended SHALL show as suspended until that client resumes it.

#### Scenario: Launch by a learner
- **WHEN** a learner launches a resource link and takes its test
- **THEN** the page names no break, and a request for one with the attempt's candidate session token is refused with 403 and the code `breaks_not_granted`

### Requirement: Anonymous launch
On a valid resource link launch by a learner without a subject claim, which LTI 1.3 Core allows for an anonymous launch, or with a blank one, which would be the same for everyone, the tool SHALL start no attempt and SHALL show that an anonymous launch cannot take the assessment.

#### Scenario: Launch without a subject
- **WHEN** a learner's launch carries no `sub` claim
- **THEN** the tool starts no attempt and shows that an anonymous launch cannot take the assessment

#### Scenario: Launch with a blank subject
- **WHEN** the launches of two learners carry the `sub` claim `""`
- **THEN** the tool takes both as launches without a subject, and shows neither the attempt of the other

### Requirement: Non-learner launch
On a valid resource link launch by a user whose roles hold none of the learner roles of "Learner launch", the tool SHALL start no attempt and SHALL show the delivery's title and review policy and the link's attempt limit.

#### Scenario: Launch by an instructor
- **WHEN** an instructor launches a resource link
- **THEN** the tool shows the delivery's title, review policy, and attempt limit, and no attempt is created

#### Scenario: Launch with only the institution learner role
- **WHEN** a user whose only role is the institution role `http://purl.imsglobal.org/vocab/lis/v2/institution/person#Learner` launches a resource link
- **THEN** the tool shows the delivery's title, review policy, and attempt limit, and no attempt is created

#### Scenario: Instructor launch without a subject
- **WHEN** an instructor's launch carries no `sub` claim
- **THEN** the tool shows the delivery's title, review policy, and attempt limit, and no attempt is created

### Requirement: Launch of an unbound link
On a valid resource link launch of a link bound to no delivery, whatever the user's roles, the tool SHALL start no attempt and SHALL answer 404 with a page stating that the link leads to no assessment yet, and that a teacher can choose one.

#### Scenario: Link never bound
- **WHEN** a learner launches a resource link that neither deep linking nor the binding command has bound
- **THEN** the tool answers 404 with that page, and no request reaches the kernel

#### Scenario: Unbound link launched by an instructor
- **WHEN** an instructor launches a resource link that neither deep linking nor the binding command has bound
- **THEN** the tool answers 404 with that page, and no request reaches the kernel

### Requirement: Latest choice for a link
A launch SHALL lead to the delivery chosen last for its link, by an instructor in the picker or by an operator with the binding command, in the order of the times that the tool's database gave the choices, so that none is lost to an earlier one by the clock of the computer that took it.

#### Scenario: Assessment chosen again
- **WHEN** an instructor chooses delivery `dlv_01` for a link, an operator then binds it to `dlv_02`, an instructor then chooses `dlv_03` for it, and a learner launches it after each
- **THEN** the launches lead to `dlv_01`, `dlv_02`, and `dlv_03`

#### Scenario: Computers whose clocks differ
- **WHEN** an instance of the tool on a computer whose clock is an hour ahead takes an instructor's choice for a link, another instance takes a later choice for it, and a learner launches it
- **THEN** the launch leads to the later choice

### Requirement: Launch of a link whose choice the tool does not hold
A resource link returned by deep linking SHALL name its choice by an identifier that the tool, restored from a backup too, gives to no other. On a valid launch naming a choice made after the link was bound, or never bound, that the tool does not hold, as one made after the backup it is restored from, the tool SHALL start no attempt, whatever the user's roles, and SHALL answer 404 with a page saying that a teacher can choose the assessment again.

#### Scenario: Link chosen after the backup
- **WHEN** an instructor links a delivery, the tool is restored from a backup taken before, another delivery is linked, and a learner launches the first link
- **THEN** the tool answers 404 with that page, and no request reaches the kernel

#### Scenario: Link chosen again after the backup
- **WHEN** an instructor chooses another delivery for a link bound before the backup, the tool is restored from it, and a learner launches the link
- **THEN** the tool answers 404 with that page, and does not open the delivery the link was bound to before

#### Scenario: Link bound by command after the restoration
- **WHEN** an operator then binds that link to a delivery
- **THEN** its launch opens that delivery

### Requirement: Pages a browser does not keep
A page of the tool SHALL carry `Cache-Control: no-store`, which "Answers a browser does not keep" in `specs/services/operations` asks of no page: the player's page holds a candidate session token, which the next person at the same computer could read in the browser's cache.

#### Scenario: Page on a shared computer
- **WHEN** a browser receives a page of the tool
- **THEN** it carries `Cache-Control: no-store`

### Requirement: Refusals say what to do next
A page of the tool that refuses a login, a launch, a deep linking request, or a choice SHALL say what the person can do next, or whom to ask, since they stand in the learning platform's page with no other way on. It SHALL ask nobody to try again where only somebody else can mend the cause.

#### Scenario: Link that leads to no assessment
- **WHEN** a learner follows a resource link bound to no delivery
- **THEN** the page says that a teacher can choose an assessment in the learning platform

#### Scenario: Credential revoked
- **WHEN** a learner launches a link whose registration's API credential the kernel refuses, or whose tenant is suspended
- **THEN** the tool refuses with 502, and the page says that the tool may no longer open the school's assessments, and to tell the school's administrator

#### Scenario: Kernel out of reach
- **WHEN** a learner launches a link while the kernel does not answer
- **THEN** the tool refuses with 502, and the page says to launch again in a moment

#### Scenario: Assessment closed before the first attempt
- **WHEN** a learner without an attempt launches a link to a closed delivery
- **THEN** the tool refuses with 409, and the page says that the assessment is closed, and to ask the teacher

#### Scenario: Assessment whose every part is chosen
- **WHEN** a learner launches a link to a test of which each candidate takes the test parts they chose, which no launch names
- **THEN** the tool refuses with 409, and the page says that the assessment has no part for the learner, and to tell the teacher

#### Scenario: Assessment deleted
- **WHEN** a learner launches a link whose delivery the kernel no longer holds
- **THEN** the tool refuses with 404, and the page says that a teacher can choose it again

#### Scenario: Picker of a tenant without tests
- **WHEN** an instructor opens the picker of a tenant that holds no test and no delivery, and then searches for a title
- **THEN** the picker first says that no assessment is open, that there is no test yet, and whom to ask, and then that no title matches

### Requirement: Language of the pages
The tool SHALL show its pages, the player included, in English or Indonesian, with the language stated in the page: the one that the `locale` of the launch presentation claim names (LTI 1.3 Core section 5.4.4); else, as before the ID token is validated, the one of the two that the browser's `Accept-Language` prefers; else English.

#### Scenario: Language of the launch
- **WHEN** a browser that prefers English launches a link that is not bound, with the `locale` `id-ID`
- **THEN** the page says in Indonesian that the link is not bound, and its `lang` is `id`

#### Scenario: Language of the browser
- **WHEN** a launch names no `locale`, and the browser sends `Accept-Language: fr,id;q=0.9,en;q=0.8`
- **THEN** the page is in Indonesian

#### Scenario: Language the tool does not speak
- **WHEN** a launch names the `locale` `fr`, and the browser accepts French alone
- **THEN** the page is in English

#### Scenario: Picker in the language of the launch
- **WHEN** an instructor whose browser prefers English opens the picker from a deep linking request with the `locale` `id`, and then makes a choice
- **THEN** the picker and the page that answers the choice are in Indonesian

#### Scenario: Player in the language of the launch
- **WHEN** a learner is launched with the `locale` `id`
- **THEN** the player's controls are in Indonesian

### Requirement: Accessibility of the pages
The pages that the tool draws itself, which are the picker of `specs/lti/deep-linking`, the page of a learner who has completed an attempt, and each refusal, SHALL conform to WCAG 2.2 level AA, SHALL be operable with a keyboard alone, and SHALL need no horizontal scrolling in a viewport 320 CSS pixels wide, also with their text enlarged to 200%.

#### Scenario: Picker by keyboard
- **WHEN** an instructor chooses a test in the picker with a keyboard alone, in a viewport 320 CSS pixels wide
- **THEN** Tab reaches every control, each shows that it has the focus, nothing scrolls sideways, and the learning platform creates the link

#### Scenario: Answers opened by keyboard
- **WHEN** a learner who completed an attempt launches the link again and asks for their answers with a keyboard alone, in a viewport 320 CSS pixels wide
- **THEN** nothing scrolls sideways, and the player shows the answers

#### Scenario: Refusal in a narrow window
- **WHEN** a learner whom the tool refuses the picker reads its page in a viewport 320 CSS pixels wide, with the text enlarged to 200%
- **THEN** nothing scrolls sideways
