# player/composition Specification

## Purpose

Defines how a host uses the player whole or in parts: the complete player element, its public components, slots and parts, replaceable renderers, the standalone item renderer, and host events.

## Requirements

### Requirement: Complete player element
The complete player SHALL be a custom element that runs an attempt, given the kernel's base URL and a candidate session token, in any web page and with no application framework. Without either, it SHALL tell, as a status in its locale, that it has no test to show.

#### Scenario: Embedding in a plain page
- **WHEN** a page includes the player's script and places the player element with a base URL and a valid candidate session token
- **THEN** the player loads the attempt and shows the candidate's current item

#### Scenario: Player without an attempt
- **WHEN** a page places the player element with no base URL or no candidate session token
- **THEN** the player sends no request and tells, as a status in its locale, that it has no test to show

### Requirement: Slots and parts
Every region of the complete player (header, saves, timers, toolbar, item area, check, notices, navigation, footer, dialogs) SHALL be replaceable through a named slot and styleable through a named part. The header and the footer SHALL be empty, and take no room, until the host fills them, so that a title of the host's takes nothing from the candidate. The check region SHALL hold the page before the end.

#### Scenario: Host header
- **WHEN** a host assigns its own element to the header slot
- **THEN** the player shows the host's header, and still shows whether the answers are saved

#### Scenario: Region styled through its part
- **WHEN** a host stylesheet sets `provatia-player::part(navigation) { background: rgb(0, 51, 102); }`
- **THEN** the navigation region's background is `rgb(0, 51, 102)`

### Requirement: Dialogs region
The dialogs region SHALL hold the player's dialogs, such as the modal feedback of the item on screen.

#### Scenario: Modal feedback in the dialogs region
- **WHEN** the item on screen shows modal feedback
- **THEN** its dialog is in the dialogs region, and an element a host assigns to the dialogs slot is shown in its place

### Requirement: Replaceable renderers
A host SHALL be able to register its own component for any interaction or content element; the item renderer SHALL then use it in place of the built-in one, with the same data and the same response contract.

#### Scenario: Custom choice interaction
- **WHEN** a host registers its own component for the choice interaction
- **THEN** choice interactions are rendered by the host's component, and the responses it reports are saved to the kernel

### Requirement: Composed from public components
The complete player SHALL be assembled only from public, documented components (item renderer, navigation, progress, answer check, timers, save indicator, notices, toolbar, feedback, review, and tool slots), from which a host SHALL be able to assemble a different player.

#### Scenario: Shell assembled by a host
- **WHEN** a host page places the item renderer and the timer component in its own layout and omits the navigation component
- **THEN** the candidate sees items and timers in the host's layout, and the host drives navigation through the attempt controller

#### Scenario: Complete player built from public components
- **WHEN** the custom elements the complete player renders are listed
- **THEN** each is a public component documented in the player guide

### Requirement: Standalone item renderer
The item renderer SHALL present a single item view and report the candidate's responses without the rest of the player. At the host's word it SHALL report what the candidate has typed and it has not reported, as before the host leaves the item, and ask again for the images and the code that did not load.

#### Scenario: One item inside a lesson page
- **WHEN** a host places only the item renderer with an item view
- **THEN** the item is shown and the host receives the candidate's responses as events

#### Scenario: Text typed as the host leaves the item
- **WHEN** a candidate types in an item placed alone and the host at once asks the item renderer for the responses
- **THEN** the host receives the text before the item renderer has answered

### Requirement: Host events
The player SHALL dispatch a DOM event to the host page when the attempt is loaded, when the position changes, when the attempt is completed, and when an unrecoverable error occurs, besides the tool events of `specs/player/accessibility` "Tools are supplied by the host" and "Tools withdrawn". The completion event SHALL follow the kernel's answer to every response given before it, and SHALL say whether the kernel recorded them all.

#### Scenario: Attempt loaded
- **WHEN** the player loads an attempt whose first item is `item-1`
- **THEN** the player dispatches a loaded event carrying the attempt identifier and the position of `item-1`

#### Scenario: Attempt completed
- **WHEN** the candidate ends the attempt
- **THEN** the player dispatches a completion event carrying the attempt identifier, which says that every answer is saved

#### Scenario: Answer given after the end
- **WHEN** a candidate types on until the kernel has ended the attempt
- **THEN** the completion event says that not every answer is saved

#### Scenario: Unrecoverable error
- **WHEN** the player is given a candidate session token the kernel does not know
- **THEN** the player dispatches an error event carrying the kernel's refusal, with status 401 and code `unauthenticated`

#### Scenario: Position changes
- **WHEN** the candidate moves to another item
- **THEN** the player dispatches a position event carrying the new position
