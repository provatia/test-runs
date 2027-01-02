# player/portable-custom-interactions Specification

## Purpose

Defines how the player runs portable custom interactions, the third-party code QTI allows content to carry, and how it isolates that code.

## Requirements

### Requirement: Portable custom interaction API
The player SHALL run a portable custom interaction as the QTI 3 Best Practices and Implementation Guide defines: resolve and load its AMD modules through the primary and fallback module resolution; provide the `qtiCustomInteractionContext` bridge; construct the instance with its properties, template and context variables, bound value, state, and status; obtain its response and state; and call `oncompleted` before removing it.

#### Scenario: Interaction constructed and responding
- **WHEN** an item with a portable custom interaction is shown and the candidate interacts with it
- **THEN** the player constructs the interaction through the bridge, receives its `qti-interaction-changed` events, and sends the value of `getResponse()` to the kernel

#### Scenario: Template and context variables passed
- **WHEN** an item whose template variable `N` is 4 and whose context variable `REGION` is `"EU"` shows a portable custom interaction bound to both
- **THEN** the interaction is constructed with `N` 4 and `REGION` `"EU"`

#### Scenario: Return to an item with reported state
- **WHEN** the candidate returns to an item whose portable custom interaction reported state earlier
- **THEN** the player constructs the interaction with that state

#### Scenario: Interaction removed
- **WHEN** the candidate moves away from an item with a portable custom interaction
- **THEN** the player calls the instance's `oncompleted` before removing it

### Requirement: State without a response
Where the state of a portable custom interaction changes and its response does not, as when it gives the one it starts in, the player SHALL record that state alone, and tell the candidate of no save. The response may be a default of the content, which is an answer only once the candidate has given it.

#### Scenario: Default left as it is
- **WHEN** an interaction whose response has the default `Phobos` gives the state it starts in, and the candidate leaves it as it is
- **THEN** the kernel records that state and no response, so that the question counts as not answered

#### Scenario: Change told of as an interaction starts
- **WHEN** an interaction that holds no response sends `qti-interaction-changed` as it starts, and its `getResponse` returns none
- **THEN** the player records its state alone

### Requirement: Response read before leaving
The player SHALL read the response and state of each portable custom interaction of the item on screen before the candidate leaves the item, and of an interaction before calling its `oncompleted`, and SHALL record for the item that showed the interaction those that changed since it last reported them.

#### Scenario: State changed without an event
- **WHEN** a portable custom interaction's state changes without a `qti-interaction-changed` event and the candidate moves to the next item
- **THEN** the kernel records that state for the item the candidate left, and nothing for the next item

### Requirement: Module location timeout
The player SHALL give up a module location that has not delivered its module within the seconds the item view gives that location, the `waitSeconds` of the module resolution file that gives it (`specs/kernel/candidate-session` "Portable custom interactions"), and SHALL then try the module's fallback location; a location given 0 seconds is waited for without limit.

#### Scenario: Primary module location timing out
- **WHEN** the item view gives a module's primary location 2 seconds, the location sends nothing for 2 seconds, and a fallback location is configured
- **THEN** the player loads the module from the fallback location

### Requirement: Interaction display
The player SHALL show a portable custom interaction as high as its content is, and as high as it becomes. A height that the content takes from the viewport SHALL be one of the page's viewport.

#### Scenario: Sized to its content
- **WHEN** the content of a portable custom interaction is 480 CSS pixels high
- **THEN** the player shows it 480 CSS pixels high, without a scroll bar of its own

#### Scenario: Content sized by the viewport
- **WHEN** a portable custom interaction gives its content a height of `80vh` on a page whose viewport is 800 CSS pixels high
- **THEN** the player shows it 640 CSS pixels high, and it stays so high

### Requirement: Language of the interaction
The document of a portable custom interaction SHALL have the language and the direction of the text around it, whether an element around the interaction, the item, or the page states them.

#### Scenario: Language that the item alone states
- **WHEN** an item declares `xml:lang="ar"`, its body `dir="rtl"`, and the portable custom interaction in it neither
- **THEN** a screen reader reads the interaction in an Arabic voice, and its text runs from right to left

#### Scenario: Fonts of the languages in an interaction
- **WHEN** the markup of a portable custom interaction in an Arabic item holds a paragraph that declares `xml:lang="ja"`
- **THEN** the interaction's text has the font family and the line height of the Arabic tokens, and the paragraph the family of the Japanese one

### Requirement: Interaction constructed again after a markup change
The player SHALL construct a portable custom interaction again, with its last reported state, when the interaction markup it was given changes after response processing.

#### Scenario: Markup changed by response processing
- **WHEN** response processing changes a printed variable inside the interaction's markup
- **THEN** the player constructs the interaction again with the new markup and its last reported state

### Requirement: Interaction constructed again with a newer answer
The player SHALL construct a portable custom interaction again when it is given a response or a state other than the interaction's own, as when the candidate has changed it on another page, and SHALL NOT record the response or state that the interaction had before. A change the candidate has made in the interaction since SHALL be recorded instead.

#### Scenario: Answer changed by another page
- **WHEN** an interaction shows `Phobos`, and the player is given the response `Deimos` and its state, which another page recorded
- **THEN** the player constructs the interaction with `Deimos` and that state, and does not record `Phobos` again as the candidate leaves the item

### Requirement: Interaction done
When a portable custom interaction calls the `ondone` callback of its configuration with a response and a state, the player SHALL record that response and state as for a reported change and, in a test part with individual submission, SHALL submit the item, as an end-attempt interaction does. In a test part with simultaneous submission, whose responses are processed when it ends, the player SHALL record the response and state and submit nothing, which the item view's `submission_mode` tells it.

#### Scenario: Interaction reports its end
- **WHEN** a portable custom interaction in a test part with individual submission calls `ondone` with the response `"42"`
- **THEN** the kernel records the response `"42"` for the interaction and the item is submitted

#### Scenario: Interaction reports its end in a part that submits simultaneously
- **WHEN** a portable custom interaction in a test part with simultaneous submission calls `ondone` with the response `"42"`
- **THEN** the kernel records the response `"42"` for the interaction, the player sends no submission, and the item stays open

### Requirement: Rendering properties
After constructing a portable custom interaction, the player SHALL call its `setRenderingProperties`, when it has one, whenever the candidate's active supports or the item's status changes, with the active supports as the `pnp` member, in the `access-for-all-pnp` form of the guide's example bridge, and the status `interacting`, `closed`, `review`, or `solution` as the `status` member.

#### Scenario: Support turned on
- **WHEN** a portable custom interaction is shown and the candidate turns on magnification, which the PNP document offers as an option
- **THEN** the player calls `setRenderingProperties` with a `pnp` member that holds `magnification` and the `status` `interacting`

#### Scenario: Item submitted
- **WHEN** the candidate submits an item holding a portable custom interaction and the item stays on screen
- **THEN** the player calls `setRenderingProperties` with the `status` `closed`

#### Scenario: Closed item after a reload
- **WHEN** the candidate reloads the page on an item holding a portable custom interaction that the kernel has closed
- **THEN** the player constructs the interaction with the `status` `closed`

#### Scenario: Item reviewed
- **WHEN** the candidate reviews a completed attempt whose items include one holding a portable custom interaction
- **THEN** the player constructs the interaction with the state it last reported and the `status` `review`, and with `solution` where it shows the correct responses, and saves no response the interaction reports

### Requirement: Closed interaction
While the status of a portable custom interaction is `closed`, the player SHALL keep the candidate's input from it, also that of a candidate who types in it as it closes, whatever the interaction does with the status; its frame SHALL still scroll. Since that hides the interaction from assistive technology, the player SHALL tell it there what the candidate answered, or that they gave no answer.

#### Scenario: Pause while an answer is typed
- **WHEN** a candidate has typed "1" into an interaction without a `setRenderingProperties`, a client suspends the attempt, they type "2" on, and the attempt resumes
- **THEN** the interaction holds "1" throughout, a screen reader is told "Your answer: 1" during the pause, and Tab leads into the interaction again after it

#### Scenario: Pause right after the last key
- **WHEN** a client suspends the attempt a tenth of a second after a candidate has typed "1" into an interaction, their first answer to it
- **THEN** the answer is reported at once, and a screen reader is told "Your answer: 1", and at no time that there is no answer

#### Scenario: Closed interaction wider than a phone
- **WHEN** a candidate returns on a phone to a question that takes no more answers, whose interaction is wider than the screen
- **THEN** the interaction scrolls across to its end, and takes no key and no press

### Requirement: Unreadable answer
Where an interaction gives an answer that cannot be read, as its `getResponse` throws or returns no QTI value, or one over 1 MiB, the player SHALL keep the answer recorded before, SHALL tell the candidate at that interaction that the answer is not saved, and SHALL report it to the host. Where that happens as the candidate leaves the item, the player SHALL stay at it the first time, so that they read it, and SHALL go on when they ask again.

#### Scenario: Answer that cannot be read
- **WHEN** the `getResponse` of an interaction throws as the candidate leaves its item, and they ask to leave it again
- **THEN** the interaction says that the answer is not saved, the player stays at the item the first time and goes on the second, and the kernel keeps the answer recorded before

### Requirement: Interaction validity
When the candidate submits an item whose effective `validate-responses` is true, the player SHALL call `checkValidity` of each portable custom interaction of the item, and when one returns false SHALL NOT submit the item and SHALL show at that interaction the message its `getCustomValidity` returns, or the locale's message for an invalid response when that is empty. When `validate-responses` is false, the player SHALL submit the item without calling them.

#### Scenario: Invalid response under validate-responses
- **WHEN** `validate-responses` is true and the candidate submits an item whose portable custom interaction's `checkValidity` returns false and whose `getCustomValidity` returns "Plot at least three points"
- **THEN** the item is not submitted and the player shows "Plot at least three points" at the interaction

#### Scenario: Responses not validated
- **WHEN** `validate-responses` is false and the candidate submits an item whose portable custom interaction would report its response invalid
- **THEN** the item is submitted

### Requirement: Unanswered validity check
When the effective `validate-responses` is true and the frame of a portable custom interaction does not answer `checkValidity` within 1 second, the player SHALL NOT submit the item, and SHALL show at that interaction the locale's message that it did not answer. Where it does not answer the next time either, the player SHALL submit the item: an interaction that no longer runs would otherwise hold the candidate at it for good.

#### Scenario: Interaction that does not answer
- **WHEN** `validate-responses` is true and the candidate submits an item whose portable custom interaction's frame does not answer `checkValidity` within 1 second, and then submits it again
- **THEN** the item is not submitted the first time, the player shows at the interaction the locale's message that it did not answer, and the item is submitted the second time

### Requirement: Isolation
The player SHALL run the code of a portable custom interaction of the content in a sandboxed browsing context of an opaque origin, from which it can reach neither the host page's document, storage, or cookies, nor the candidate session token, nor the microphone, and in which requests for scripts, styles, media, and data are limited to the kernel's asset route.

#### Scenario: Read of host storage
- **WHEN** a portable custom interaction's code tries to read the host page's cookies or local storage
- **THEN** the read fails

#### Scenario: Access to the host document
- **WHEN** a portable custom interaction's code reads `window.parent.document`
- **THEN** the read throws and returns nothing of the host page

#### Scenario: Request to the candidate API
- **WHEN** a portable custom interaction's code issues a request to a candidate endpoint
- **THEN** the browser blocks the request

#### Scenario: Script from another origin
- **WHEN** a portable custom interaction's module requires `https://cdn.example/d3.js`
- **THEN** the browser blocks the request and the frame loads nothing from `cdn.example`

#### Scenario: Enumeration of the global object
- **WHEN** a portable custom interaction's code enumerates everything reachable from its global object
- **THEN** the candidate session token is not among it

#### Scenario: Microphone asked for in the sandbox
- **WHEN** a portable custom interaction's code asks for the microphone, which the candidate has allowed the page
- **THEN** the browser refuses it

### Requirement: Host page policy
A host page whose content security policy allows, in `script-src`, the SHA-256 hashes of the frame's inline scripts that `@provatia/player-components` exports and the kernel's asset route, and allows the rest of what the player guide lists, SHALL run portable custom interactions, since the frame keeps the policy of the page around it as well as its own.

#### Scenario: Interaction in the LTI tool's player page
- **WHEN** a learner launched through the LTI tool changes the response of a portable custom interaction
- **THEN** the interaction is constructed in the tool's player page and the kernel records its response and state

### Requirement: Frame kept on the page
The LTI tool's player page and the pages of the candidate interface SHALL let no frame load a document of any site, by their content security policy, so that a portable custom interaction cannot send its frame to another site with the question or the answer: a browser applies the page's `frame-src`, and no policy of the frame's own, to where the frame goes.

#### Scenario: Frame sent to another site
- **WHEN** a portable custom interaction's code sets the location of its frame to `https://elsewhere.example/?answer=Phobos`
- **THEN** the browser requests nothing from `elsewhere.example`

### Requirement: Presentation settings reach the interaction
The player SHALL apply the magnification of all content to a portable custom interaction from outside it and SHALL supply the active theme's design tokens and the candidate's text appearance settings, and the stylesheets the interaction declares, to the interaction's document.

#### Scenario: Magnified interaction
- **WHEN** magnification of all content is set to 2 on an item containing a portable custom interaction
- **THEN** the interaction is shown at twice the size

#### Scenario: Theme and text appearance inside the frame
- **WHEN** the dark theme variant is active and the PNP document sets `font-size` 18
- **THEN** the interaction's document receives the dark variant's design token values and a font size 1.5 times the default

#### Scenario: Stylesheet of the interaction
- **WHEN** a portable custom interaction declares a stylesheet whose rule is `html, p { text-indent: 3px; }`
- **THEN** the rule styles the interaction's document, and no paragraph of the item around it

### Requirement: Script that fails
Where the script of a portable custom interaction does not load, throws, registers no interaction, or does not start one, the player SHALL say in the question's place that a part of it cannot be shown, and how to go on, and SHALL offer a control that tries again. Where an interaction has not called `onready` 30 seconds after the waits of its modules, the player SHALL say so until it does, or gives an answer. None of these SHALL keep the candidate from leaving the item.

#### Scenario: Interaction whose script fails
- **WHEN** the script of an item's portable custom interaction throws as it loads, as it is defined, or as it starts
- **THEN** the player says that a part of the question cannot be shown, with a control that tries again, and lets the candidate go on

#### Scenario: Interaction that never starts
- **WHEN** the interaction of a module with a wait of 7 seconds has not called `onready` after 37 seconds, and then sends `qti-interaction-changed`
- **THEN** the player says that the part has not started, no longer once the interaction gives its answer, and gives that answer

### Requirement: Changes given once for a pause
The player SHALL give the attempt controller the changes an interaction tells of as "What is typed is given once for a pause" of `specs/player/rendering` has it give typing, and at once as the candidate leaves the item or the page: an interaction may send `qti-interaction-changed` for each key.

#### Scenario: Change at each key
- **WHEN** an interaction sends 50 changes at once, and the responses of the item are read
- **THEN** the player gives one response, the last

### Requirement: Empty answer that is not valid
In a test part navigated in linear mode whose effective `validate-responses` is true, the player SHALL NOT offer to go on without an answer from an item whose portable custom interaction calls its empty response invalid, and SHALL show at that interaction why.

#### Scenario: Next past an interaction that needs an answer
- **WHEN** a candidate asks for the next item without an answer to one whose interaction's `checkValidity` returns false
- **THEN** the player stays at the item, which shows the interaction's message, and offers no way on without an answer
