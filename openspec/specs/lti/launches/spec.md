# lti/launches Specification

## Purpose

Defines what a launch from a learning platform leads to: a learner's attempt and its limit, the launches that start none, and the language and the words of the tool's pages.

## Requirements

### Requirement: Learner launch
On a valid resource link launch by a learner, a user whose roles include the context role `http://purl.imsglobal.org/vocab/lis/v2/membership#Learner`, its simple name `Learner`, or a sub-role `http://purl.imsglobal.org/vocab/lis/v2/membership/Learner#{sub-rolename}` (LTI 1.3 Core, appendices A.2.3 and A.2.3.1), the tool SHALL start or resume the learner's attempt in the delivery bound to the link, within the link's attempt limit, and SHALL present the player.

#### Scenario: First launch
- **WHEN** a learner launches a resource link for the first time
- **THEN** the tool starts an attempt and shows the first item in the player

#### Scenario: Relaunch mid-attempt
- **WHEN** a learner launches the same resource link while an attempt is open
- **THEN** the tool shows that attempt at the position where the learner left it

#### Scenario: Learner sub-role or simple name
- **WHEN** a user whose only role is `http://purl.imsglobal.org/vocab/lis/v2/membership/Learner#NonCreditLearner`, or the simple name `Learner`, launches a resource link
- **THEN** the tool treats the user as a learner

### Requirement: Attempt limit of a link
Once a learner has completed as many attempts as the link's attempt limit, the tool SHALL start none at a launch and SHALL show the latest completed attempt for review.

#### Scenario: Attempt limit reached
- **WHEN** a learner who has completed as many attempts as the link's limit launches the link
- **THEN** the tool starts no attempt and shows the latest completed attempt in the player's review mode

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

### Requirement: Refusals say what to do next
A page of the tool that refuses a login, a launch, a deep linking request, or a choice SHALL say what the person can do next, or whom to ask, since they stand in the learning platform's page with no other way on.

#### Scenario: Link that leads to no assessment
- **WHEN** a learner follows a resource link bound to no delivery
- **THEN** the page says that a teacher can choose an assessment in the learning platform

#### Scenario: Picker of a tenant without tests
- **WHEN** an instructor opens the picker of a tenant that holds no test, and then searches for a title
- **THEN** the picker first says that there is no test yet, and whom to ask, and then that no test matches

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
