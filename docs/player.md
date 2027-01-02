# Player

How a page embeds the player and changes it; how it keeps a candidate's answers; and how it runs code that content carries. What the player does is in `specs/player/`, and each component with its states in the [gallery](../packages/player-components/README.md#how-it-works).

```mermaid
flowchart LR
  page["host page"] -- "base-url, token" --> player["&lt;provatia-player&gt;"]
  player -- "events" --> page
  player --> item["&lt;provatia-item&gt;<br/>and the shell components"]
  player --> controller["AttemptController"]
  controller <-- "candidate endpoints" --> kernel[("kernel")]
  controller <--> device[("IndexedDB<br/>answers not yet saved,<br/>highlights and notes")]
  item --> frame["sandboxed frame<br/>portable custom interaction"]
```

## Embedding

```html
<script type="module" src="/provatia-player.js"></script>
<provatia-player base-url="https://kernel.example" token="ten_06hzp1s2bq4m9c7xk3d5r8tvwa_<64 hexadecimal digits>"></provatia-player>
```

| What | Is |
|---|---|
| `base-url` | The kernel, on this origin or another |
| `token` | The candidate session token that the start of an attempt answers with, `POST /v1/deliveries/<delivery>/attempts` |
| The bundle | Built by `pnpm build` into `packages/player/dist/bundle/`, and served whole from one directory, as `provatia-player.js` loads the code of each interaction from beside it when an item first uses it |
| The browser | Chrome or Edge from 135, Firefox from 136, or Safari from 16.4, the first that let a control name itself by an element outside its shadow root (`ariaLabelledByElements`) |
| A content security policy | None is needed to run the player. One whose `style-src`, `img-src`, `media-src`, and `font-src` name the kernel and the page's own origin alone is a second hold on what a stylesheet loads, which the player cannot see: the kernel refuses a stylesheet that names another site. One that restricts styles allows inline ones (`'unsafe-inline'`), which show the highlights; one that restricts scripts or frames allows what [Portable custom interactions](#portable-custom-interactions) lists |
| A translation by the browser | Offered on a phone in another language than the page, unless its head holds `<meta name="google" content="notranslate">`: it turns the passage of a reading test into the language of the phone |
| Pulling the page down on a phone | Loads it again, and stops a recording that may be heard once, unless the page has `overscroll-behavior-y: contain` on its root element |
| Safe Exam Browser | Nothing of the page: where the browser's JavaScript API is present, each request to the kernel carries what it gives, with the address the page was loaded from ([Safe Exam Browser](kernel-api/candidate.md#safe-exam-browser)) |

A page with no build of its own reaches everything below from the bundle, which exports what `@provatia/player-components` and `@provatia/attempt-controller` do. It never loads those packages beside the bundle: the components would be defined twice.

The player tells the page what happens through events, which [`@provatia/player`](../packages/player/README.md#exports) lists:

| On | The page |
|---|---|
| `provatia-player-failed` with status 401 | Sets `token` to a new candidate session token of the same attempt. The answers on the device are sent with it, and what the page alone has: a comment being typed, unless another was written elsewhere since, and an answer that the device did not take. A page that places another player with the new token instead removes the first in the same task, or before: while the first still stands, the next takes up nothing of what it alone has. Where its server says that the attempt is over, it calls the player's `leaveEnded()` instead, which removes from the device what it holds of the attempt, and says whether every answer is saved and which questions' last change the kernel may not have |
| `provatia-player-failed` with `isOpening` | Says that the test cannot be shown, as the kernel refused it and the player shows nothing. Without a connection there is no such event: the player says that the test is opening, and goes on trying |
| `provatia-attempt-completed` | Goes on, as to a page of the course. Its `change` says what ended the attempt, and its `allSaved` whether the kernel took every answer, so that the page promises no more than that. It comes once the kernel has answered for the last one |

## The life of an answer

```mermaid
stateDiagram-v2
  direction LR
  [*] --> Typed: the first key or point
  Typed --> Accepted: 1 s without a key, 5 s at most,<br/>or leaving the field, the item, or the page
  [*] --> Accepted: any other answer
  Accepted --> Held: written to the device
  Held --> Saved: the kernel acknowledges it
  Held --> Refused: the kernel refuses it
  Held --> Unsent: a proxy refuses it
  Unsent --> Held: the attempt opens again
  Saved --> [*]
  Refused --> [*]: the candidate is told
```

| When | The answer |
|---|---|
| The connection drops, the kernel does not answer or fails, a proxy asks for later with 408 or 429, or the page of a captive portal comes in place of its answer | Stays held, and is sent again under the same identifier, so that it counts once: after 1 to 30 seconds, or at most half the time left to the next time limit, or 16 once one has passed by the page's clock, since an [outage](kernel.md#outages) gives time back, and as soon as another request is answered. A `Retry-After`, which every 503 of the kernel carries, is waited for first, up to 60 seconds, and after a 429 or a 503 the candidate is told that the test is busy for a moment; a proxy on another origin than the page's names it in `Access-Control-Expose-Headers` |
| The candidate changes it before it is saved | Is sent in its newest version; the one before goes only where that is refused |
| The page reloads or closes, or the browser dies | Is sent as the attempt opens on the same device; text typed in the last 5 seconds before a crash is lost |
| Two pages of one device show the attempt | Is held in one store, and sent by the page it was given in. One that is saved removes those given before it, whichever page held them, and of those still held when both are closed, the one given last is sent. While both are open, the one given last wins, or of two given within 10 seconds the one that arrives last |
| Another device answers the same question while this one holds an answer to it | Gives way to the other's, and the player says which question it was. One given in the last 10 seconds takes the place of the other's, as does every later one |
| The candidate types on after Next, until the kernel answers, or until the attempt has ended | Is sent for the question left. Where that question or the attempt has closed, the kernel refuses it, and the player says which question and why |
| The candidate presses Next, or ends, without a connection | Is sent first, also one given while they wait. Then the question opens, or the attempt ends, with no second press. Where a client suspends the attempt first, it ends as it goes on, and the next question is to be asked for again |
| A file is still being read as the kernel takes its question away | Is lost, and the end of the attempt promises nothing of it |
| A refused answer is not given again, or its question has closed | Is not recorded, and the end of the attempt promises nothing of it |
| The page is closed after the attempt has ended, before the kernel has answered | Leaves the device; its save identifier stays, by which the page opened again learns whether the kernel took it, and says so if not |
| The time ends | Is reported each second of the last 5; one that arrives later is refused, and the candidate told |
| A client suspends the attempt | Is sent at once, with what was typed or recorded until then, since the kernel takes it for [90 seconds](kernel.md#limits). What it has not taken by then stays held, and is sent once the attempt resumes, also where the page was closed meanwhile. The candidate reads that their answers are kept only once the kernel has every one, and to leave the page open until then |
| The operator [suspends the tenant](kernel.md#suspending-a-tenant) | Stays held, and is sent within a minute of the reinstatement; the time goes on, and the candidate is told that the service is suspended and whom to ask |
| The candidate takes a break | Is saved before the break starts; what is typed or recorded as it starts is held, and sent once the question is back |
| The device cannot store it, or takes over 5 seconds to | Is sent from memory, and the page told through `provatia-player-failed`. Where the candidate would read that their answers are kept, they read to leave the page open until this one is saved |
| A proxy takes no body of its size | Stays held and unsent. The candidate is told of which question it is, and asked to give it again before going on, which would leave it unsaved; the end opens the first such question |
| A file is given again while the first is being sent | Takes its place at once: the first is sent no more |
| The time of a question ends while its file is being sent | Is sent no more, since the kernel would refuse it. The next question is shown at once, and the candidate is told where the file is not recorded |

What the candidate reads of it is one of these, and "Saved" only once the kernel has every answer:

| Shown | While |
|---|---|
| Saving | An answer is typed or recorded, or on its way |
| On this device | One is held there, and there is no connection |
| Saved | The kernel has recorded every one |
| Not saved | The kernel or a proxy refused one that the candidate can still give again, which a notice names, the device could not hold one that is still to be sent, or the question shows a text that gives none, as beside a field for a number |

The browser asks before the page is left while an answer or a comment is not saved. It asks only once the candidate has acted on the page. A comment is saved as its field is left, as a break or a move takes it off the screen, and each second of the last 5 of the time. During a break, and in a suspension once the kernel takes no more, it waits in the page, not on the device, and one that has not arrived before the end is told as not saved.

## The states of the attempt

```mermaid
stateDiagram-v2
  [*] --> Item
  Item --> Item: a move, or the end of a section's<br/>or, where the delivery says so, a question's time
  Item --> Paused: a client suspends the attempt
  Paused --> Item: it resumes
  Item --> Break: a candidate granted breaks takes one
  Break --> Item: they return, a client ends it,<br/>or the time of breaks is used up
  Break --> Paused: a client suspends the attempt
  Paused --> Break: a client gives the break back
  Item --> Waiting: the next stage is being chosen
  Waiting --> Item: the CAT engine answers
  Waiting --> Review: the CAT engine gives no more items or fails for 10 minutes,<br/>or a client or the end of the delivery ends the attempt
  [*] --> Scheduled: the first test part is not open
  Item --> Scheduled: a test part ends before the next opens
  Scheduled --> Item: the part opens
  Item --> Review: ended by the candidate, a client,<br/>or the end of the time or the delivery
  Paused --> Review
  Break --> Review
  Scheduled --> Review
```

The kernel decides every one of them, and the player follows with a request that waits for the next. Choices the specs leave open:

| Shown | Because |
|---|---|
| No control for a move the kernel does not offer, but the end, which the page before it offers while a minimum time holds it back | A linear part would otherwise show a way back that never works; only the kernel's refusal of the end says when it is allowed |
| A move that a minimum time holds back says when the candidate can go on, and names no part of the test | The kernel states the seconds alone, and the time may be that of the question, its section, or its test part |
| "2 of 3" is the question's number and that of the last of its test part, as the kernel states them, also in a linear part, where it is text and opens no list | A candidate with 45 minutes for 100 questions plans by both, and a screen reader says them as the question opens |
| "Question 2" stands alone where the kernel states no last | An adaptive section, or a rule ahead in a linear part, still decides how many are to come |
| A linear part says at its first question, and at the one it is opened at, that there is no way back, and asks before it leaves a question without an answer | Going on makes the answer final, and asking at every question would be noise |
| One time, unless a part of the test ends sooner | The attempt ends with the test's time or with its delivery, whichever is first, so the later of the two never comes |
| A time is rounded up | `00:00` then shows only once the time has run out |
| In a linear part, the next question takes the place of one whose time ends, and the notices say once that its time is up | WCAG 2.2, 2.2.1 Timing Adjustable: the time of a question is the examination's own, as EPS-TOPIK's is, so "extending it would invalidate the activity" (Essential Exception), and the additional time staff give an entry lengthens it for who needs it, as "a third party can control the time limits for the user (for example, granting double time on a test)" (Understanding Success Criterion 2.2.1) |
| For 500 milliseconds after the question changes, a press on the new one or on the controls that lead from it, such as "Next" or "Review", does nothing, unless the candidate asked for it within the 500 before | A tap just after "Go on without an answer" went with its question otherwise chooses an option of the next, as measured on EPS-TOPIK's Listening, and so does one that corrects an answer while a slow connection holds the next question back, or passes over that question where it falls on "Next", or hides it where it falls on "Review" at the last; two presses that far apart are one double click by the [default of Windows](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setdoubleclicktime) |
| For 500 milliseconds after the player moves the focus by itself to what a second press would undo, remove, or answer with, as to the next pair once one is undone or to a masked choice once revealed, Enter, the space bar, and a tap at the same place do nothing there, nor does the second click of a double click; nor do they after a press that plays, pauses, or rewinds media, clears an answer, or submits an item | The second of two presses would otherwise undo that pair too, choose what nobody has read, or use up a play. The browser counts the clicks of a mouse by the time the person has set, while WebKit on iOS counts every tap as a first one. A range and a canvas are answered as a button or a finger goes down, before the click, so what goes down does nothing either. Any other key ends it. A control that moves a choice up, and a highlight just made, whose note the next Enter opens, take each press |
| A lost connection is told after 3 seconds, and so is a move that is not answered yet | Most are back before the candidate could do anything |
| The time until the delivery's end stands above the questions, in the words of a break, and in the notices only in the last 24 hours before it, and only where it comes before the time limits of the test and its test parts can have ended the attempt | Until then nobody can come to it: a test of 100 minutes that may be taken for a month would show 743 hours as the time of the whole |
| A page shown again asks the kernel for the time left | The clock of a phone may stand still while it sleeps |
| The time left goes up only where time is granted, or after an [outage](kernel.md#outages) of the kernel | An answer of the kernel that a stalled network brings late reports more than there is |
| A time that others change by 30 seconds or more is told once, with what is left | The candidate may have hidden the clock, and a screen reader is not told as it jumps; an answer of the kernel is on its way for less |
| A hidden page keeps its waiting request, one a minute | A suspension, the end of a break, and that of the attempt stand there as the candidate comes back |
| Code of a question that did not load is told in its place, with "Try again" | The question would otherwise be missing without a word |
| Code loaded later that has several files runs once links have brought them all, and a page that builds the player itself does the same or shows such a question in Safari only once it loads anew | WebKit, measured in 27.2, asks again for a module whose `import()` failed, but keeps the failure of one that it imports |
| The code of the list of questions and of the page before the end loads after the first question. Until it is there, it is asked for again every 5 seconds, as are words that did not load, and the control of the list says that it loads, or that it did not. After 30 seconds without an answer the candidate is told to reload the page, unless an answer would be lost with it. The code that keeps the bars from covering the control that has the focus loads after the first question too, and is asked for again with the next | The candidate could not finish otherwise. A browser that is online may still reach nothing, and it asks for no code again while a request for it is open |
| Flags are kept on the device alone | In the kernel they would tell whoever reads an attempt where the candidate hesitated |
| An item that stands for several questions, as its `data-questions` states ([interpretation INT-124](../conformance/interpretations.md#int-124-how-many-questions-an-item-stands-for)), shows the numbers of its first and last wherever a question's number stands, and is counted as its questions: "11 to 20 of 40", "13 answered, 27 not". The list holds it once, "11 to 20", with how many are answered while some are and some are not, and one flag | A candidate of a paper of 40 questions reads "Questions 11 to 20" above ten gaps, and plans their time by 40, and one who controls by voice says what the list shows (WCAG 2.2, 2.5.3). Which gap is which question the item does not state |
| An item that stands for no question is named by its title wherever a question's number stands, and is counted nowhere | A page of instructions between two parts would otherwise be a question that nobody can answer, and the 60 questions a candidate was told of would be 62 |
| The list shows beside an answered question the labels of the choices chosen that the kernel gives, and those of the question on screen once the kernel has saved its answer | A label is the kernel's reading of the choice as the question shows it, so it never shows an answer the kernel does not have |
| While paused, controls stay in the order of focus, marked `aria-disabled` or read-only | A candidate who moves by the keyboard keeps their place |
| In the last 24 hours before the delivery's end, a pause stands beside the time until then: in whole hours above an hour and by 5 minutes above 10, both rounded down, and then by the minute, with the one under way counted as by the clock | No pause stops that time: whoever waits calmly for the pause to end would lose it, and can ask the invigilator while there is some left. A screen reader says each change, so there are few. The steps are chosen |
| A pause is said again to a screen reader a second after the last key that would have written, or the last press of a control that it closed, and at most every 8 seconds | A screen reader falls silent at the next key, so that whoever types on would never hear of the pause. Both times are chosen |
| A connection lost during a pause is told once in it, in words that do not ask to go on answering | Where the kernel can be read and an answer not sent, the notice would come again every 20 seconds, and a screen reader say it each time. What is not saved yet stands in the notice of the pause all along |
| A connection lost after the end is told while the last answer is still to be sent, and the words say nothing of the device | The device keeps no answer once the test is over, so that the answer is lost if the page is closed |
| A check or a hint that a pause came before is not done, which stands beneath the question; the page does not ask for it again by itself once the pause is over | A check may use up a try, and the candidate may want to change the answer first |
| What a notice begins to say over a recording, over an answer being spoken, or in the 15 seconds before one, is shown at once and said to a screen reader half a second after it is over; of a time whose notice has gone by then, what is left is said. The save state is not said over it at all | The sentence of a time warning lasts about 6 seconds, over what may be heard only once. What could not wait, a pause or the end, stops the recording itself. The half second is chosen: it is longer than the gap between two plays |
| What a notice begins to say while a dialog is open, such as that of the display settings, is said to a screen reader from within the dialog, once the code that no first question needs has loaded | The dialog takes the rest of the page from it, and a pause or the last minute would go unheard |
| A candidate whose PNP document grants breaks has "Take a break" in the toolbar at every question, and no other candidate a word of breaks | That a candidate may take one tells of a disability |
| On a break the question, the answers, the highlights, and the tools leave the page, and come back as they were, with media where it stopped | The time stands still, and the candidate would otherwise read on |
| The heading of a break, which takes the focus, is described by the time left of the breaks, and by the time until the test closes for everyone, each where it is shown | A screen reader says each once as the break begins or comes back, and not at each second |
| After a break that ended without the candidate, at its limit or by a client, the question stays hidden until they ask for it, also through a pause that came meanwhile | What they have not come back to is not shown to who passes by, and they learn first that the time runs |
| A return asked for without a connection says that the time may be running, and one whose limit has passed that it runs | The kernel may have the return already, and ends a break at its limit without the device |
| A break asked for without a connection starts once there is one, which stands beside the control, and until then the control cancels it; one that a pause came before does not start, which stands there too | The kernel alone stops the time |
| Where the kernel says that the end waits for every answer, the page before the end lists the questions not answered, says that the end comes once each is, or with the time, and offers no control that ends | The kernel would refuse the end, and a control that never works is a trap |
| While an adaptive section of a part with a list may present another stage, the page before the end says that more questions may follow, and leads to them in place of an end that waits for every answer | The last question listed is not the last of the part, and who took it for that would end without the others |
| A refusal, and the time of a question, name the question by its number, in the words of the locale, or as an earlier question where the page, loaded since, was never told its number | A title is the author's, and may tell the answer; the kernel's `detail` is for developers |
| A test part not yet open shows its title, or "The next part", the time of day it opens in the device's time zone, which it names, as the locale writes both, and the time until then, counted from the kernel's | The candidate knows their own clock, and that of a device may be wrong |
| The time until a part opens is not announced; that it opened is, and its first question takes the focus | A count read out each second would drown everything else |
| The test parts that closed before the attempt started are named at its first question, or while a part is awaited, with that no time is added for them | The candidate who came late learns why they start further on, before they begin |

## Changing the player

| To | Use | Where |
|---|---|---|
| Restyle | Design tokens, or a theme | [Themes](#themes) |
| Rearrange | Slots and parts of `<provatia-player>` | [Regions](#regions) |
| Replace | A renderer or a component of your own for a QTI element | [Replacing a component](#replacing-a-component) |
| Rebuild | The components, or the controller alone, in an interface of any technology | [Components](#components), [`@provatia/attempt-controller`](../packages/attempt-controller/README.md) |

None changes an outcome: the kernel decides content, scoring, and time.

### Themes

A token is a CSS custom property, `--provatia-<tier>-<name>`:

```mermaid
flowchart LR
  components["every component"] --> semantic["semantic<br/>--provatia-semantic-color-surface-default"]
  semantic --> primitive["primitive<br/>--provatia-primitive-color-neutral-0"]
```

Setting a semantic token changes every component that uses its role. Each variant has colours of its own:

| Variant | Applies when the system | Or on an element with |
|---|---|---|
| Light | asks for no other | `data-provatia-variant="light"` |
| Dark | prefers a dark scheme | `data-provatia-variant="dark"` |
| High contrast | asks for more contrast, whatever the scheme | `data-provatia-variant="high-contrast"` |

A theme sets its tokens in the same selectors and order as the default one, which the player adds in a layer, so that any rule outside of one overrides it:

```css
:root {
  --provatia-semantic-color-action-default: #0f5c4d;
}
@media (prefers-color-scheme: dark) {
  :root {
    --provatia-semantic-color-action-default: #6fd1bb;
  }
}
@media (prefers-contrast: more) {
  :root {
    --provatia-semantic-color-action-default: #063d33;
  }
}
[data-provatia-variant="dark"] {
  --provatia-semantic-color-action-default: #6fd1bb;
}
```

- A theme that sets only `:root` replaces the dark and high-contrast values too, as its rule comes last.
- An element that names a variant declares its colours again, so it takes no value of `:root`.
- The candidate's supports name a variant on the player. Where it stands in a shadow root, which no rule of the page reaches, your theme's rules for the variants stand there too.
- A picture of the content stands on `--provatia-semantic-color-surface-picture`, white in each variant, unless a stylesheet of the content gives it another ground.
- The default theme meets the contrast WCAG 2.2 asks for, which a theme of your own has to keep.

### Regions

Each region is a slot, whose content an element of yours replaces, and a part of the same name, which your stylesheet reaches:

| Region | Holds |
|---|---|
| `header` | Nothing, and hidden until you fill it, as with a title |
| `saves` | Whether the answers are saved |
| `timers` | The time left |
| `toolbar` | "Highlight", "Display" for size and colours, a toggle for each other support, "Take a break" for a candidate who is granted breaks, and your controls of the slot `tools`, each reached by Tab, while each can act: the page before the end has nothing to highlight. An element in `toolbar` replaces them all |
| `item` | The question, its test feedback, and its comment; in its place a break, the test part not yet open, or that the question is handed in and may not be reviewed; the review at the end |
| `check` | The page before the end, in place of the question. The page that asks before a question of a linear part is passed over is the player's own |
| `notices` | What the candidate has to know besides |
| `navigation` | The moves, and between them the list of questions and the flag |
| `footer` | Nothing, and hidden until you fill it |
| `dialogs` | Modal feedback |

```html
<style>
  provatia-player::part(navigation) {
    background: rgb(0, 51, 102);
  }
</style>
<provatia-player base-url="https://kernel.example" token="ten_06hzp1s2bq4m9c7xk3d5r8tvwa_<64 hexadecimal digits>">
  <header slot="header">Mathematics, paper 1</header>
  <button slot="tools">Calculator</button>
</provatia-player>
```

`toolbar`, `saves`, and `timers` stand in one bar, the tools first; on a screen narrower than 48 rem the tools follow under it. The bar stays at the top of the screen, and `notices` and `navigation` at its foot, as long as they leave the question at least half of it, or a third during a pause. Where they do not, as with large text on a phone, `navigation` stands after the question, and `notices` alone stay, in as much of that room as the bar leaves. On a screen less than 30 rem high, such as a laptop enlarged to 200%, the bar scrolls with the question too. While the player is shown, it adds the height of what stays in place to the `scroll-padding-top` and `scroll-padding-bottom` of what scrolls it, beside your own, so that neither Page Down nor the focus goes under a bar.

Your element acts on the attempt by dispatching the event the built-in one does, such as `new NavigateEvent({ move: "next" })`.

### Replacing a component

```ts
import { defaultRegistry, interactionRenderer, Registry } from "/provatia-player.js";

const registry = new Registry(defaultRegistry);
registry.define(
  "qti-choice-interaction",
  interactionRenderer("school-choice-interaction", () => import("/school-choice.js")),
);
document.querySelector("provatia-player").registry = registry;
```

The component is given what a built-in one is, an [`InteractionComponent`](../packages/player-components/src/interactions/renderer.ts), and its answers are saved alike.

### Components

The player is made of these and no others. `packages/player/test/kernel/host-shell.test.ts` builds another player from two of them. No first question needs `<provatia-answer-check>`, `<provatia-comment>`, `<provatia-modal-feedback>`, `<provatia-review>`, `<provatia-submission>`, and `<provatia-test-feedback>`, nor the list `<provatia-progress>` opens: `loadLaterComponents(locale)` defines them and loads their words and the list, which the player calls as it shows the first question, so that they are there without a connection too.

| Element | Dispatches |
|---|---|
| `<provatia-player>` | [Its events](../packages/player/README.md#exports) |
| `<provatia-item>` | `provatia-response-changed`, without a `value` where a portable custom interaction gives its state alone, `provatia-response-delayed` as typing or a recording begins, `provatia-response-kept` where the change it told of does not come, `provatia-media-played`, `provatia-submit-item`, `provatia-retrieve-file` for the bytes of a drawing recorded before, `provatia-highlight-text`, `provatia-change-highlight`, `provatia-rendering-failed` |
| `<provatia-navigation>` | `provatia-navigate`, `provatia-check-answers` for the page before the end |
| `<provatia-progress>` | The same, and `provatia-flag-item` |
| `<provatia-answer-check>` | `provatia-navigate`, `provatia-end-test` |
| `<provatia-comment>` | `provatia-save-comment` |
| `<provatia-submission>`, which the player places in `<provatia-item>`, where it stands beneath the question | `provatia-submit-item` |
| `<provatia-display>` and `<provatia-support-toggle>`, which `@provatia/player-components/supports` defines and the player loads with the first attempt whose candidate has a support | `provatia-choose-display`, `provatia-toggle-support` |
| `<provatia-break-control>` and `<provatia-break>`, which `@provatia/player-components/breaks` defines and the player loads with the first attempt that grants breaks | `provatia-take-break`, `provatia-return-from-break` |
| `<provatia-modal-feedback>`, `<provatia-test-feedback>` | `provatia-rendering-failed` |
| `<provatia-review>` | The same, and `provatia-retrieve-file` |
| `<provatia-notices>`, `<provatia-timers>`, `<provatia-toolbar>`, `<provatia-save-indicator>`, `<provatia-volume-control>`, `<provatia-media-start>`, `<provatia-wide-content>`, and `<provatia-part-schedule>`, which `@provatia/player-components/part-schedule` defines and the player loads with the first attempt that has a test part not yet open or closed before its start | Nothing |

Inside the item renderer, each interaction has a component: `<provatia-associate-interaction>`, `<provatia-choice-interaction>`, `<provatia-drawing-interaction>`, `<provatia-end-attempt-interaction>`, `<provatia-extended-text-interaction>`, `<provatia-gap-match-interaction>`, `<provatia-graphic-associate-interaction>`, `<provatia-graphic-gap-match-interaction>`, `<provatia-graphic-order-interaction>`, `<provatia-hotspot-interaction>`, `<provatia-hottext-interaction>`, `<provatia-inline-choice-interaction>`, `<provatia-match-interaction>`, `<provatia-media-interaction>`, `<provatia-order-interaction>`, `<provatia-portable-custom-interaction>`, `<provatia-position-object-interaction>`, `<provatia-recording-interaction>`, `<provatia-select-point-interaction>`, `<provatia-slider-interaction>`, `<provatia-text-entry-interaction>`, and `<provatia-upload-interaction>`.

A page that uses `<provatia-item>` alone gives it the snapshot's `highlights`, and as its `secondsLeft` a function that returns the controller's, by which a recording ends before the time does. While the attempt is suspended it sets its `readOnly`, and its `suspended` and that of the feedback beside it, by which what sounds in them stops. It calls its `highlight()` from a control of its own, and awaits its `readResponses()` before it leaves an item, so that text just typed is reported, and calls its `loadAgain()` once the connection is back, for files and code that did not load, as it calls that of `<provatia-modal-feedback>`, `<provatia-test-feedback>`, and `<provatia-review>`.

Where such a page keeps a bar of its own in sight above the question, it states the bar's height as `--provatia-component-item-covered-top` on `<provatia-item>` or around it, by which the headings of a [table of statements](#how-interactions-behave) stay in sight below the bar. `<provatia-player>` states that of its own bar, beside the `scroll-padding-top` of the page.

The kernel gives a file of a response by its identifier. A page that shows an answer in `<provatia-item>` or `<provatia-review>` without `<provatia-player>` answers `provatia-retrieve-file` with the file, or a drawing says that it cannot be shown:

```ts
item.addEventListener("provatia-retrieve-file", (event) => {
  event.bytes = controller.file(event.file);
});
```

### Language

The player shows its words in English or Indonesian, as the page names them:

```html
<provatia-player language="id" base-url="https://kernel.example" token="ten_06hzp1s2bq4m9c7xk3d5r8tvwa_<64 hexadecimal digits>"></provatia-player>
```

| The words are | When |
|---|---|
| The page's `locale` | It sets one, a `Locale` of its own |
| In the `language` it names | It names one the player ships, as a BCP 47 tag |
| In the first language of the PNP document the player ships | Neither |
| In the first of the browser's preferred languages the player ships | None of these, or, on a page that names no language, while an opening of more than 1 second is told before the PNP document is read |
| English | None of these |

Each language comes with a part of its own, which loads as the player first asks for it, so that a candidate loads the words of their language alone. The player shows nothing in a language until its part has loaded: a page that names Indonesian shows the player once its words have come, and the first item of a PNP document that asks for Indonesian waits for them, so that no word gives way to another. Where the part does not load, as without a connection, the player asks for it again with the next change it shows. The words of what no first question needs load with its code: those of the page before the end, the comment, the feedback, and the review, of highlights, of the schedule of test parts, and of the recording interaction. `loadLocale` gives a page the locale the player would show, and `@provatia/player-components/locales` both whole, for code that runs without a DOM or a build that holds one in its first code.

Each component takes its words from the `locale` its host gives it, and shows nothing until it has one: the player gives every component its own.

A `Locale` of your own adds a language or other words. A string that holds a value is a function of it, so that each language orders its words.

## Supports

The kernel returns the candidate's PNP document with the attempt, as the client that started it sent it. What it activates, or assigns and names in no support set, is on from the start, and what it prohibits is never offered. The candidate chooses the size and the colours under one control of the toolbar, "Display", and turns each other support on and off with a toggle beside it. What they choose stays so on the device over a reload, until the attempt ends.

| Support | Applied as |
|---|---|
| `text-appearance`, `magnification` | "Display": 100, 125, 150, and 200% of the theme's size, with `magnification` 300 and 400% too, and the document's own; and the document's fonts and spacing, or the theme's |
| `text-appearance`, `high-contrast`, `invert-display-polarity` | "Display": the high-contrast and the dark variant of the [theme](#themes) and the document's own colours, with `text-appearance` yellow on blue and black on cream too |
| `layout-single-column` | One column at every width |
| `line-reader` | A band over the line at the pointer or the focus |
| `answer-masking` | Each choice hidden until revealed, its control staying in its group |
| `captions` | The track in the item's language, else the first; no caption track where the document prohibits it |
| `spoken` | A control that reads the item aloud, and echoes typing; for the reading type `screen-reader`, recordings that wait for the candidate to play them |
| `spell-checker-on-screen` | The browser's own checking, off otherwise |
| `note-taking-on-screen` | A note on each [highlight](#highlights-and-notes) |
| Those of catalog cards, such as `glossary-on-screen`, `long-description`, or `sign-language` | The card beside the element that refers to it, a glossary entry behind a control |
| `language-of-interface` | The language of the player's own words |

These change nothing the player shows, and stay in the document for whoever starts the attempt:

| Support | Because |
|---|---|
| `alternative-text` | Every candidate's assistive technology is given the alternatives, whether or not the document asks |
| `word-wrapping` of `text-appearance` | Lines wrap for every candidate |
| `keyword-emphasis`, `item-translation`, `encouragement`, `replace-access-mode-*` | They need content written for them, and no catalog card serves them |
| `link-indication`, and each `restriction-type` of `spoken` but `skip-math-equations` | Read-aloud does not apply them |
| The settings of `braille` | Its card is shown as the content it holds |
| Every other `*-on-screen`, such as `calculator-on-screen` or `dictionary-on-screen` | The player has no such tool, nor shows what an item declares as its companion materials. A page that has one puts it in the slot `tools` |
| `hazard-avoidance`, `input-requirements`, `environment` | They concern the choice of content, the device, and the room |

### Highlights and notes

Every candidate highlights the text of a question or a shared stimulus; a candidate whose PNP document activates or offers `note-taking-on-screen` writes a note on a highlight. The [attempt controller](../packages/attempt-controller/README.md) holds both on the device with the attempt, and sends them nowhere (design decision "Highlights and notes stay on the device"). Where the device does not take one, it stays shown until the page closes, and the page is told through `provatia-player-failed`.

```mermaid
flowchart LR
  pointer["text selected<br/>by pointer or touch"] --> press["Highlight"]
  press -- "nothing selected" --> keys["words chosen<br/>by the arrow keys"]
  press --> mark["highlight,<br/>its words a control"]
  keys -- "Enter" --> mark
  mark -- "pressed" --> note["its note,<br/>and Take the highlight off"]
```

Choices the specs leave open:

| Shown | Because |
|---|---|
| "Highlight" in the toolbar acts on the text selected, and with nothing selected lets the arrow keys choose words, from the first in sight and by a word or a line, Shift with them more, Enter highlight them, and Escape stop | The keyboard has no other way to select text that is no field, and a phrase in the middle of a long text would take hundreds of presses by a word alone |
| How words are selected and chosen, and why no highlight was made, stands in a box in sight above the moves | A phone has no arrow keys, and a press that shows nothing seems broken |
| While words are chosen, the question is an application to assistive technology, and a status says the words chosen | A screen reader keeps the arrow keys for itself otherwise |
| A highlight is a `mark` with the highlighter and an underline, whose words are a control that opens its note below the question, with a sign where it has a note | `mark` is exposed as highlighted (HTML-AAM, `mark`), and the underline stays in forced colours; words in a sentence are a target of any size (WCAG 2.2, 2.5.8), where a button would break the line; below the question, the note scrolls into sight above the moves on any screen |
| Text already highlighted is left out of a new highlight | Two highlights of one word would hold two notes |
| Text in a control, as a choice or a field, is not highlighted | A mark would change what the control shows |
| Text hidden from a screen reader, as by `data-qti-suppress-tts`, and the annotation of a `ruby`, is not highlighted | The words of a highlight are a control, which would take the focus there without a name (WCAG 2.2, 4.1.2) |
| A highlight is shown again only where its region holds the same text at the same place | A highlight of another version of the text would mark other words |
| Two pages of one attempt each show what they make, and the other's once opened again | Each holds what it makes, and neither overwrites the other's |
| A note is kept as it is typed, and the place where it is written says that it stays on this device | A candidate who moves to another computer finds no note there |

## How interactions behave

Where QTI leaves the presentation open:

| Interaction | Behaves | Because |
|---|---|---|
| Every one that drags | Can be answered by pressing one thing and then another, or by the arrow keys | WCAG 2.2, 2.5.7 Dragging Movements |
| Select point, position object, drawing | Shows below the image what its keys do, from when the keyboard reaches it until the pointer presses it | Nothing else on the page says that the arrow keys move a cursor; were it gone as the focus leaves, a button below would move from under the pointer that presses it |
| Every one that takes one choice, point, or pair at most | Has the next replace it, whatever the cardinality of its response (INT-130) | Whoever changes their mind presses the other answer |
| Choice, hottext, hotspot, and match where they are answered by radio buttons, slider, order of every choice, drawing, and upload | Has a control beneath it, "Clear my answer", once it has an answer and unless a minimum asks for one, whose place is kept while it does not show | Where a wrong answer takes a mark and none takes nothing, whoever has chosen may think better of it; a press meant for what stands beneath must not land elsewhere |
| Match, order, drawing, and upload, once cleared | The same control, "Bring my answer back", restores the answer until the next one. The kernel deletes a file as it is cleared, so that the page sends it again, while it still holds it | A slip would cost as many presses as the table has statements, the whole drawing, or the file; a private file chosen by mistake is gone at once |
| Every one with a higher maximum | Refuses one more with the author's message, and keeps the others in the order of focus | A control that vanishes or goes dead tells a screen reader nothing |
| Slider | Names its two ends, and each step where `step-label` asks for it and the labels have room at 320 CSS pixels, and in the size of text the candidate has; says over the range that there is no answer, until one is chosen | QTI 3.0.1, 5.134.4, takes `step-label` for a request |
| Any | Counts the default an author gave a response as no answer until the candidate chooses it | They may not have seen that it was set |
| Any whose question has closed | Shows the answer the kernel holds, marks each option `aria-disabled`, and refuses another while it keeps the focus | The kernel would refuse it, and a control that goes dead tells a screen reader nothing |
| Any whose item's `time-dependent` is true | Has a sentence above its question, while it takes an answer, that the time spent on it counts towards the score | QTI 3 Best Practices and Implementation Guide, 4.3 |
| Portable custom | Is left at the second press of Next where it answers nothing | Its script may have failed, and the candidate could not go on |
| Choice | Describes a checkbox by its place, "1 of 4" | WAI-ARIA 1.2 gives a checkbox no `aria-posinset` |
| Order | Has no answer until a choice is first moved, or "Answer with this order" beneath it is pressed; until then it says that the order is not the answer yet. Each move is told with the place it led to | The order shown first is the author's, as QTI 3.0.1, 2.4.1.2, notes |
| Order of the class `qti-orientation-horizontal`, or of that `orientation` without a class of one | Has its choices side by side while all have room on one line, with "Left" and "Right" in the place of "Up" and "Down", and one under another elsewhere | On a second line, the place after the last of the first would be to neither side (INT-154) |
| Match | Is a row for each choice of the first set: radio buttons where it takes one match, and a control for each match where it takes several | A candidate answers each as a question of its own |
| Match of the class `qti-match-tabular` | Is a table while the longest words of its headings and a readable part of its statements have room, and rows elsewhere. Headings of up to three lines stay in sight as the rows go by. To a screen reader each statement is the same group in both, and each cell a radio button or a checkbox named by its heading | A table would scroll sideways on a narrow screen, and screen readers differ in how they reach the controls in the cells of an HTML table (shared vocabulary, 1.2.8.2; INT-153) |
| Match whose rows compete, as where a choice of the second set takes one match | Refuses a choice that another row holds, and names that row; a second press on a match takes it back, and the arrow keys move the focus alone | Taken from a row that may be out of sight, an answer would be lost unseen; an arrow key that matched would be refused each choice in use on its way |
| Gap match and graphic gap match | Give back the choice placed last where a gap that holds several is pressed, and tell a screen reader which, as they do of a choice that a new one takes out | The gap itself says only what it holds then |
| Inline choice | Has a first option that stands for no choice | A list always shows an option, and the candidate may take theirs back |
| Extended text | Records the format `xhtml` as paragraphs and line breaks, and white space alone as no answer | QTI 3.0.1, 8.42 |
| Extended text | Counts, as `qti-counter-up` and `qti-counter-down` ask, each character the candidate sees, spaces included and line breaks not; and words, what stands between spaces and line breaks, where `qti-counter-up` has `data-counter-unit="words"` | The shared vocabulary, 1.2.3.2, counts the text of `xhtml` alone, so that a paragraph's break is no character; IELTS and TOEFL iBT count words, and another player shows the same count in characters (INT-098) |
| Extended text with `data-clipboard="interaction"` | Keeps its written answer in its box: refuses text pasted or dropped from outside, and says so; keeps what is cut or copied in it from the system's clipboard; and offers above its fields Cut, Copy, Paste, Undo, and Redo, and their keys with Control or Command, which load with the first such interaction. Undo takes back a cut, a paste, or a run of typing or of deletion that a pause of 1 second ends, up to 100 changes | TOEIC Writing and PTE Academic keep the answer in its box with controls of their own; another player lets the candidate paste (INT-098) |
| Text entry | Gives the text without the white space around it and with one space between two words, and leaves what was typed in the field | A phone's keyboard adds a space after a word it suggests, which a candidate does not see, as they hardly see one typed twice (INT-121) |
| Text entry with `data-length-hint="dashes"` | Shows a dash for each character of an `expected-length` of 1 to 20 that is not typed yet, and describes the field by that length to a screen reader; says the length beside the field where the dashes have no room | A word whose last letters are missing tells how many; another player sizes the field for them (INT-123) |
| Text with `string-identifier` | Reports the text before the number it reads as | The kernel derives the number from the text (INT-039), and refuses another |
| Select point, position object, drawing | Show a cursor only while the keyboard operates them | The pointer is a cursor already |
| The same, for a screen reader | Tell where the arrow keys move the cursor, against the width and the height of the image, and that a point is placed or removed | What the image shows at that place nobody can tell, so that these questions rest on sight |
| Every graphic one | Draws nothing over an image that did not load, reports it, and asks for it again once the connection is back | A point would be recorded against a picture nobody saw |
| Media | Counts a play once it is heard or seen, and starts by itself only where the candidate can pause it | A play left early would go uncounted; WCAG 2.2, 1.4.2 and 2.2.2 |
| Media | Shows none of the browser's controls | They would let a candidate seek past a play limit. A phone and a browser put controls of their own over what plays, so that a recording with a play limit goes on from its place wherever they move it |
| Audio or video of content | Has the browser's controls where content gives it `controls`, or no `autoplay`; with `autoplay` alone it plays once, and wherever it stands still before its end, as where the browser refuses to start it, it does not load, or a call stops it, a Play control plays it on (INT-105) | A recording that serves several questions, which a stimulus holds without a media interaction, is heard once where content asks for that |
| The same, as the candidate returns to it | Goes on from where it stopped in a stimulus or a rubric block, and plays once more in a question's own body | What is to be heard once in all, also after a reload, belongs in a media interaction with `max-plays`, whose plays the kernel counts |
| Every recording | Stands still on a break, while a client has the attempt suspended, and while the dialog of a feedback lies over the question; that of a feedback, once its dialog is closed. Nothing plays it meanwhile, a key of a headset included. It goes on from its place afterwards, by its Play control or, where content gives it none that stops it, by itself, as the same play | Nobody can answer meanwhile, and what is heard only once would be used up |
| Every recording of a question that a submission leaves open, as with a hint | Plays on, and does not start again | The question is drawn anew with what the submission shows, and the recording would otherwise be gone, its play counted |
| Every recording that would start by itself | Waits until the candidate presses Play, also after a break or a pause, while `spoken` is on with the reading type `screen-reader` | Their screen reader speaks as the question is shown, over the first seconds of what may be heard only once |
| That Play control | Keeps the focus while the recording plays, and goes once the focus is elsewhere or the recording ends; the focus then goes to the control of the volume, and where an answer is recorded next it keeps its place | A screen reader says where the focus goes, over the first seconds of the recording, or into the answer |
| Every audio and video | Has a control of its volume beside its controls, from 0 to 100% in steps of 10%, which shows 0% while content mutes it, and starts at the volume set last, there, at the browser's own controls, or in the device check of the start page | A recording of a test of listening is heard at one volume throughout, and the browser's own control has neither those steps nor a name with its value |
| Every audio and video, where the browser leaves the volume to the buttons of the device, as an iPhone does | Has no control of its volume | It would move and change nothing |
| Drawing | Has a control that takes back the last line, as one finger draws on the canvas and scrolls nothing | A swipe that was meant to scroll would else cost the whole drawing |
| Drawing | Is recorded in the format of its canvas, or in PNG where the browser does not write that format | INT-035 |
| Text bound to a number | Takes a dash as the minus sign, and a space after it, and no text that is no number, such as one with a decimal comma, nor, where the language of the question or of the interface marks thousands with a point, one such as 1.500, which may mean 1500 or 1.5; says beside the field that it is not saved, and how to write it | The kernel would record no answer, or one that the candidate did not mean |
| Text entry with `data-takes="number"`, bound to a string | Does the same, but gives the text itself; takes a comma as well as a point before decimals, and thousands parted; and asks in every language which number is meant by 1.500 and by 1,500 | A question of the staff interface that accepts a number with decimals compares the text, so that a decimal comma counts. Without a word on the page, `2,5 cm` or `½` would score nothing (INT-161) |
| End attempt | Submits nothing in a part submitted at once | Its responses are processed when the part ends |

## How content is shown

```mermaid
flowchart TB
  item["&lt;provatia-item&gt;, its controls"] --> body["shadow root: item body<br/>with the item's stylesheets"]
  item --> stimulus["shadow root: each stimulus<br/>with its own"]
  item --> rubric["shadow root: each rubric block of the test<br/>with its own"]
  feedback["&lt;provatia-modal-feedback&gt;,<br/>&lt;provatia-test-feedback&gt;"] --> shown["shadow root: each feedback<br/>with the item's stylesheets, then its own"]
  body --> component["component of an interaction<br/>its content in the body's tree"]
```

An author's stylesheet, id, or ARIA reference therefore works across an item's content and its interactions, and never reaches the player's controls.

| Content | Shown as | Because |
|---|---|---|
| The ARIA attributes of an interaction | On its component, and on its field where it has one | Content then overrides the component's own role and name, as an author does a custom element's |
| The ARIA attributes of a choice | On the control that shows it, but not its role and state | The control reports what the candidate does |
| MathML, `sup`, and `sub` in what names a control, a field, or a group | In the name too, a formula by its `alttext` or else on one line, as in an option of a list; the formula itself takes no label | Chromium and Firefox leave a formula out of a name, and every browser runs 10<sup>2</sup> into "102". A label on the formula would override its braille (MathML 4, C.3.1.1), and words for its symbols would keep who speaks to the browser from choosing it (Understanding WCAG 2.2, 2.5.3 Label in Name) |
| `a` | Its text | A link would take the candidate out of the test |
| A `qti-printed-variable` of a URI or a file | The URI, or the name of the file, as text | The control that QTI describes would open what is outside the test |
| An `object` of SVG, or of a type that is no image, audio, or video | Its fallback content | Either can run script |
| SSML | Its text | The text is what read-aloud speaks |
| A stylesheet's `title` | Nothing | HTML would make the sheet one of a set of alternatives |
| Text whose `xml:lang` is `ja`, `ko`, or `ar` | In the font family the tokens name for that language, from the fonts the system installs; its `lang` and `dir` kept on the element | Kanji take their Japanese forms; a screen reader reads the text in a voice of its language; and right-to-left text is isolated from the text around it, so that the words before it keep their order |
| A body without a `dir`, and an element that states its `xml:lang` alone | In the direction of its language, from left to right where the browser knows no script of it | `auto`, the default of `dir`, is in HTML the direction of the first letter that has one, by which an Arabic question that begins with "DNA" would run from left to right (INT-139) |
| What a candidate writes: an answer, a comment, a note | In the direction of its first letter; in that of the question or the page while it holds no letter, or where it begins with a Latin word and goes on in Arabic | Nobody states its language. `dir="auto"` would run an Arabic answer that begins with "DNA" from left to right, and an empty field of an Arabic question too |
| `ruby` | Its annotations over its base, and, to assistive technology alone, their text in brackets after the base; so too for everyone where text alone can stand, as in the list of an inline choice | A candidate with a screen reader is given the reading a sighted one reads (WCAG 2.2, 1.3.1 Info and Relationships), once: Chromium exposes an annotation as a description, which VoiceOver does not read with the text. An item that tests the reading of a kanji gives it no furigana |
| A shared stimulus that the next item references too | Stays as it is, its recording playing, and comes back as it was left where a later item references it again | A recording of IELTS Listening plays across the questions that follow it; the stimulus is shown anew where the language or the PNP document changed |

### Shared vocabulary

The player applies the QTI 3 Standardized Shared Vocabulary and CSS Classes. [`later-shared-css.ts`](../packages/player-components/src/content/later-shared-css.ts) holds the classes of its section 2, but for the four in [`shared-css.ts`](../packages/player-components/src/content/shared-css.ts) that hide a text or mark a word, and says where it departs from them, and INT-062, INT-064, INT-153, and INT-154 record the readings of the rest. These present nothing:

| Class or attribute | Because |
|---|---|
| `qti-keyword-emphasis` | It is for the support `keyword-emphasis`, which no component applies |
| `data-qti-aria-*`, `data-qti-a11y-content-role` | The HTML subset carries no `data-` attribute but those of catalogs and of suppressed speech |
| `qti-input-control-hidden` on a hottext | A hottext has no control to hide |
| `qti-gap-placement` | The document names it and defines it nowhere |
| `qti-selections-light`, `qti-selections-dark` | A hotspot's outline already stands out from a light image and a dark one |

## Portable custom interactions

Such an interaction is code of the content's author. It runs in a frame that can reach neither the page nor the candidate session token:

```mermaid
sequenceDiagram
  participant I as item renderer
  participant F as frame, in an opaque origin
  participant K as kernel's asset route
  I->>F: srcdoc: the policy, RequireJS, and the bootstrap
  I->>F: construct: the modules, the markup, the configuration, the state
  F->>K: the modules, and what they load by relative paths
  F-->>I: ready, changed, done, size
  I->>F: render, validate, read, complete
  F-->>I: the answer to each
```

It follows the API of section 3.7.12 of the QTI 3 Best Practices and Implementation Guide. What the guide leaves open:

| The API's | In the player |
|---|---|
| Modules | Each location has the wait the content declares, 7 seconds unless it does, and its fallback follows |
| A module's own files, such as a picture | Load by their paths from the module. One that a document of the package names too is refused, and is taken from the markup of the item that shows it ([Assets](kernel-api/assets.md#asset-urls)) |
| `status` | `interacting`, `closed` once the item takes no more answers or the attempt is suspended, `review`, or `solution` |
| An interaction whose `status` is `closed` | Takes no key and no press, since one that does not heed the status would take what the kernel refuses: the `body` of its frame is `inert`. The frame still scrolls, but no part of the interaction that scrolls by itself does; and code that listens to presses on the whole document still hears of them, its changes dropped. A screen reader, which finds nothing in it then, is told the answer |
| `setRenderingProperties` | Is given the supports turned on as `{ "pnp": { "access-for-all-pnp": { … } }, "status": "…" }`, each with the document's values |
| `getResponse`, `getState` | Are read as the interaction reports a change, which is saved once for a pause, and again before the item is left |
| `onready` | Is waited for 30 seconds beyond the waits of the modules, after which the candidate is told; an interaction that reports a change counts as ready |
| The look of a module's controls | Is the module's own. The frame gives it the font and the colours of the page, the candidate's included, which a control takes by `inherit`, as the field of `content/sample/modules/count.js` does |
| `checkValidity` | Is asked before a submission where `validate-responses` is set; no answer within 1 second counts as invalid, but not twice in a row |
| `ondone` | Submits the item as an end-attempt interaction does |
| `oncompleted` | Is awaited for up to 1 second before the frame is removed |

A page whose content security policy restricts these allows them, as a `srcdoc` document keeps the policy of the page around it:

| Directive of the page | Allows |
|---|---|
| `script-src` | The hashes of `frame-script-hashes.json` in the bundle, or `FRAME_SCRIPT_HASHES` of `@provatia/player-components/frame-script-hashes`, and `<kernel>/v1/assets/` |
| `style-src` | `'unsafe-inline'` and `<kernel>/v1/assets/` |
| `img-src`, `media-src`, `font-src`, `connect-src` | `<kernel>/v1/assets/` |
| `base-uri` | The kernel's origin |

`frame-src 'none'`, or `default-src 'none'` without a `frame-src`, runs these interactions as well, and is what keeps one from sending its frame to another site with the question and the answer: the policy of the frame itself does not apply to where it goes. Each page that shows the player sends one of the two.

### The recording interaction

QTI has no interaction that records sound, so a package states one as a portable custom interaction of the type identifier `urn:provatia:interaction:recording`, bound to a single `file` response, with `data-response-seconds`, a number above 0, without which the kernel refuses the item, `data-preparation-seconds`, and, where the candidate goes at a pace of their own, `data-begin-early` and `data-playback`. The player runs it with a component of its own, loaded when an item first uses it, and loads nothing of the module the package names for it, which serves another player:

```mermaid
stateDiagram-v2
  [*] --> asking: told what the microphone is for
  asking --> refused: refused, or no microphone
  refused --> asking: Ask again
  asking --> listening: granted, and media of the item starts by itself
  listening --> preparing: heard, or still for 20 seconds
  listening --> refused: microphone unplugged
  asking --> preparing: granted
  asking --> ready: granted, recordings wait for a screen reader,<br/>and the preparation is 15 seconds or less
  ready --> preparing: Start the preparation
  ready --> recording: Start recording now,<br/>where there is no time to prepare
  preparing --> recording: preparation ends,<br/>or the candidate starts:<br/>a short tone, then the recording
  preparing --> refused: microphone unplugged
  preparing --> empty: the recorder does not start
  preparing --> unrecorded: no time is left to record,<br/>or the candidate goes on
  unrecorded --> recording: time is granted
  unrecorded --> asking: Ask again, where the question stayed
  recording --> recorded: response time ends, the candidate stops it,<br/>a time limit nears,<br/>the item is left, the test ends, or a break is confirmed
  recording --> cut: a suspension, or the microphone is unplugged
  cut --> asking: Answer again
  recording --> empty: ends by itself, or the candidate ends it,<br/>with nothing recorded
  recording --> asking: a time limit, a break, or a suspension<br/>stops it with nothing recorded
  empty --> asking: Ask again
  [*] --> recorded: the response holds a recording
  [*] --> cut: the response holds one cut short
  [*] --> impossible: the page may not ask for the microphone
```

| What | Is |
|---|---|
| The microphone | Asked for by the page itself, as the device check does: Safari on an iPhone asks the candidate anew for each frame that asks. A frame of the content has an opaque origin, to which no browser grants a microphone. A page that sets a permissions policy allows `microphone=(self)` |
| What is heard first | Where media of the item starts by itself, in an interaction, in its text, or in a passage beside it, the preparation starts once it has played to its end, with the plays that `loop` adds up to `max-plays`; or once it has stood still for 20 seconds, as where it does not load or is paused, so that no candidate waits for ever. The time limits run on meanwhile |
| The times | Multiplied by the `time-multiplier` of the PNP document's additional testing time; additional minutes leave them as stated. Where `data-preparation-seconds` is 0 or missing, the recording starts at once after the tone, and what is said before tells the candidate so. Where recordings wait for a screen reader, a preparation of 15 seconds or less, and that there is none, is told before the candidate plays the media, or, without media, before they press "Start the preparation" or "Start recording now": what is said as a preparation starts takes some 7 seconds, and would go on into the answer |
| `data-begin-early` of `true` | Gives the candidate a control, while they prepare, that starts the recording at once. Without it the preparation runs to its end |
| `data-playback` of `true` | Gives the candidate a control that ends the recording, and once it is recorded one that plays it and stops it, with the volume, as often as they like. It records no other. The bytes are those just recorded, or come from the kernel; a page whose content security policy restricts `media-src` allows `blob:` for it |
| A time limit that ends first | Ends the recording as early as the kernel needs to have it in time: 3 seconds, and as long as an upload of 750 kbit/s takes, which is 5 seconds before for 45 seconds of speech and 21 for 7 minutes. The interaction says the seconds that are left to speak, before the preparation too, and counts them. A time limit that leaves the whole response time is that much longer than the preparation, the tone, and the response |
| The tone | 0.2 seconds before the recorder starts, so that the answer holds none of it, as PTE Academic and TOEIC Speaking have it. Where the browser does not play it, as it may before the first press on a page loaded anew, the recording starts within a second all the same, and no voice tells of that |
| What is said | Each phase once, as it starts, through a live region, but the recording, which the tone tells of: a screen reader would speak into the answer. The words that show it are kept from assistive technology, so that the focus may be on them. For how long to speak is said before; the time left shows in a timer, which a screen reader reads when asked |
| Where it is seen | As a preparation, or a recording without one, starts by itself, and where an answer may be given again or nothing can be recorded, the page scrolls to what it says, and no further; it does not scroll again as the recording starts | In a page enlarged to 400% it stands below the window. Whoever has gone back to the question meanwhile reads on |
| The recording | AAC in MP4 where the browser records it, otherwise Opus in WebM, at 32 kbit/s; in memory alone while it is made, since one kept on the device would forbid a second try, and leave the voice of its candidate on a shared computer. A reload, which the browser asks to confirm, loses it, after which the interaction says so and starts again; once it has ended, it is held on the device as any answer until the kernel has it. One that holds nothing, as where its recorder was stopped within its first 0.1 seconds, or where the microphone gave no sound at all, is no answer |
| A microphone that hears nobody | Said beside the recording, which goes on, after 5 seconds in which nothing louder than -60 dB came, until something does. The page measures it with an audio context, in Chromium without a sound output, and keeps nothing of it. Where the browser runs none, as it may before the first press on the page, or holds it up, as another browser may whose sound output does not open, nothing is said, and a recording without a sound is given as the answer |
| An answer cut short, by a suspension or the loss of the microphone | Is kept, with the state `cut` and its seconds, and the candidate told so once the item takes an answer. They may answer again, from the start of the preparation. The new recording takes its place once it is given, and not where it holds nothing; where the new one is cut short too, or left for a break or a move, the longer stays. A time limit has gone on meanwhile but for the suspension: how long the second answer could be stands beside the control. Who pulls the microphone out may answer again as often, which an invigilator sees and the results do not tell |
| A hint, or an answer checked with tries left | Lets the preparation or the recording go on |
| Leaving the item, submitting it for the last time, or ending the test | Stops the recording and gives what was recorded before the kernel is asked, which takes none for a closed item. Before it records, and while the tone sounds, it stops what comes before, so that nothing is recorded while the kernel takes its time; the preparation starts again where the candidate comes back |

[`content/moons/`](../content/moons/) is a package with such an interaction, which a test of `@provatia/player` answers against a kernel:

| File | Holds |
|---|---|
| [`items/moons.xml`](../content/moons/items/moons.xml) | The item, which names the module and labels its field |
| [`modules/module_resolution.js`](../content/moons/modules/module_resolution.js) | Where the module's file is |
| [`modules/moons.js`](../content/moons/modules/moons.js) | The module, which reports changes, restores its state, and calls an empty field invalid |

## The example page

`packages/player/example/index.html` embeds the player in a school's green and in Indonesian. The [local start](../README.md#run-the-whole-system-locally), `pnpm serve-local`, serves it with the sample test, and prints its address.

## Growth

A question is loaded as the candidate comes to it, and takes the place of the one before. An answer, a play, and a move send as many requests in a test of a hundred questions as in one of ten. What does grow:

| Grows | With |
|---|---|
| What the kernel answers to the opening and to each move, and the list of questions once it is open | The questions the candidate may go to, each named by its key, with whether it is answered and the label of the option chosen |
| The review, which one request brings whole | The questions it shows, each with its text and its answer |
| What the device holds | The answers the kernel has not acknowledged, and the candidate's highlights, 500 at most, which take about 2 MB when each has a full note |

## Sources

| Fact | Source |
|---|---|
| The browsers that word a duration (`Intl.DurationFormat`), from Chrome 129, Firefox 136, and Safari 16.4 | MDN, [`Intl.DurationFormat`](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Intl/DurationFormat#browser_compatibility) |
| The browsers that have `ariaLabelledByElements` | MDN, [`Element.ariaLabelledByElements`](https://developer.mozilla.org/en-US/docs/Web/API/Element/ariaLabelledByElements#browser_compatibility) |
| When a browser asks before a page is left | HTML Living Standard, 7.4.2.4, Preventing navigation |
| A page reads `Retry-After` of another origin only where the response exposes it | Fetch Standard, "CORS-safelisted response-header name" |
| A canvas is written as PNG where the browser does not support the type asked for | HTML Living Standard, `toDataURL()` of the `canvas` element |
| The browsers that have `@scope` | MDN, [`@scope`](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/@scope#browser_compatibility) |
| A browser grants no microphone to a frame of an opaque origin | Chromium refuses it as of an invalid origin, `components/webrtc/media_stream_devices_controller.cc`, and WebKit as not allowed, which a request in each showed |
| Safari 16.4 records MP4 with AAC alone; Chrome records MP4 since 126, with AAC on Windows, macOS, and Android | WebKit, `MediaRecorderProvider.cpp`; Chrome Platform Status, "MP4 container support for MediaRecorder" |
| Safari plays Opus in WebM from 17.4 | caniuse, `opus` |
| A `srcdoc` document keeps the policy of the page around it | HTML Living Standard, "determine navigation params policy container" |
| A frame without `allow-same-origin` has an opaque origin | HTML Living Standard, 4.8.5, `sandbox` |
| A module's wait, 7 seconds unless given | RequireJS API, [`waitSeconds`](https://requirejs.org/docs/api.html#config-waitSeconds) |
| The form of the rendering properties | `PCI_ImplementationGuide_Examples/communication_bridge.js` of `1EdTech/qti-examples` |
| The supports and their parameters | AccessForAll PNP 3.0 information model, 4.1 and 5 |
| `mark` is exposed with the role `mark` | HTML Accessibility API Mappings 1.0, 3.5.89 `mark` |
| The browsers that read a selection inside a shadow root: `getComposedRanges` from Chrome 137, Firefox 142, and Safari 17; `ShadowRoot.getSelection()` in Chrome alone | MDN, [`Selection.getComposedRanges()`](https://developer.mozilla.org/en-US/docs/Web/API/Selection/getComposedRanges#browser_compatibility), and `api.ShadowRoot.getSelection` of MDN's browser compatibility data |
| The CSS Custom Highlight API, which paints a range without an element, comes with Chrome 105, and with Firefox 140 and Safari 17.2, later than the browsers served, and exposes nothing to assistive technology | MDN, [`HighlightRegistry`](https://developer.mozilla.org/en-US/docs/Web/API/HighlightRegistry#browser_compatibility); CSS Custom Highlight API Module Level 1 |
| The fonts each system installs for Japanese, Korean, and Arabic | Microsoft, "Font List Windows 11" and "Segoe UI font family"; Apple, "Fonts for Apple platforms"; Android, `frameworks/base/data/fonts/fonts.xml` |
| An element with `dir` runs in that direction and is isolated from the text around it, which the Unicode Bidirectional Algorithm orders | HTML Living Standard, 15.3.5 Bidirectional text; CSS Writing Modes Level 4, 2.1 and 2.2; Unicode Standard Annex #9 |
| The Indonesian words in which read-aloud says a formula | [MathCAT](https://github.com/daisy/MathCAT), `Rules/Languages/id` |
| The language of a passage is exposed by its `lang` | WCAG 2.2, 3.1.2 Language of Parts |
| A target in a sentence is exempt from the size of targets | WCAG 2.2, 2.5.8 Target Size (Minimum), "Inline" |

## Limits

| Limit | Consequence |
|---|---|
| A portable custom interaction can open a WebRTC connection to any host, which no policy that browsers apply prevents, and on a page without the `frame-src` [above](#portable-custom-interactions) it can send its frame to another site | The item's content and the answer to that interaction can leave with it, though never the token or another item. Review such content before delivering it |
| Read-aloud, answer masking, and the line reader stop at that frame | Its author presents what it shows |
| "Play" of a media interaction becomes "Pause" as it plays, under the focus | NVDA and JAWS with Firefox, and VoiceOver with Chrome, say the new name over the start of the recording, as an [issue of WAI-ARIA](https://github.com/w3c/aria/issues/2178) reports. Once the last pause that a question allows is used, that "Pause" is unavailable too. A name that stayed would be wrong |
| The start page of the assessment platform does not say that a test has recordings that start by themselves | A candidate with a screen reader learns of it at the first one. Whoever holds the examination records beforehand who [uses one](#supports), so that recordings wait |
| An option chosen in the half second after a question that came late, as on a slow connection, is not taken | It shows as not chosen. Who does not look and presses "Next" goes on without that answer, which the list of questions shows as missing |
| Where QTI does not allow a question to be skipped, the kernel refuses to go on from one whose interaction cannot be shown, or whose default the candidate chose | The candidate is told to answer, and cannot: such content ends only with the test |
| The colour of a PNP document's line reader marks no light text | In the dark variant, also that of a candidate's own light text on dark, the theme's band marks the line |
| Of MathML 3, an `mlongdiv`, the `mscarries` and the `position` of a row in an `mstack`, the `phasorangle` and the arrows of a `menclose`, an `mglyph`, the later states of an `maction`, and Content MathML are not drawn: a browser runs their parts together or leaves them out | A long division, and a sum with carried digits, are given as an image, and any other formula in Presentation MathML |
| The control that hides the time is named by the time it shows, as WCAG 2.2, 2.5.3 Label in Name asks | A screen reader that says a name as it changes, as NVDA does, says the time each second while the focus is on that control, until it moves on |
| The time limit of a section or of a question is told once it runs; the start page of the assessment platform names none | Tell the candidates of such a test before they start: the first time runs while a screen reader still says how long it is |
| The list of an inline choice shows text alone, and so no word in bold or italic type, no strike, and no box | Options that differ by it alone belong in a choice interaction, which draws them |
| The `format` of a text entry, such as `#,##0.#`, is not applied: the implementation guide lets a system show a typed number by it and still record what was typed | A candidate sees 12345678 as typed, and not as 12,345,678. No answer and no score differs |
| The stylesheets of a feedback, template, or rubric block in an item's body are not applied, though the information model has each format its block alone: a shadow root would cut the block off from the item's stylesheets and interactions, and `@scope` comes with Firefox 146 and Safari 26.4, later than the [browsers served](#embedding) | Its rules belong in the item's stylesheet |
| A portable custom interaction's state over 65,536 bytes | The answer is saved without it, and the state before is kept |
| Its answer over 1 MiB, or of another form than a QTI value | Is not saved, and the candidate and the page are told |
| Its message over 1,000 characters, or its height over 100,000 pixels | Is cut there |
| An item that holds such an interaction | Is rendered again as its asset URLs are renewed, after half an hour at the earliest, from the state it last gave; any other item stays as it is. What is playing or being recorded goes on, but a field loses the focus, so give such a question a time limit below half an hour |
| A portable custom interaction that plays sound | At a pause it is told the `status` `closed`, and falls silent only where it heeds that: a page cannot silence a frame. A hint builds its frame anew, which stops what plays |
| An adaptive item that a hint or a check completes while a spoken answer is recorded: the kernel does not tell beforehand which will | The kernel takes the recording no more, and the candidate is told that it is not saved. A spoken answer belongs in an item that is not adaptive |
| A recording made in Chrome on Linux, which records no AAC | Is Opus in WebM, which Safari plays from 17.4 alone |
| Two windows show one attempt, and the candidate goes on in the one whose candidate session token the other's has replaced | The page takes the attempt again at that press. An answer given with it stays chosen and is saved, while a move or the end asked for with it is dropped, and the candidate presses again |
| The page is reloaded during a break | Media that played as it began starts at its beginning, and its play stays counted |
| The page is loaded anew during a pause that came into a break, and the candidate resumed alone, which ends the break | The question opens at once, and nothing says that the break is over: the kernel tells the candidate's page of no break that a pause holds |
| The page of a recording interaction is closed or reloaded while it records | The recording is lost, and the candidate records again |
| The kernel does not tell of the time limit of a section whose `visible` is false | A recording that it cuts short comes after it, and is refused unless the section allows late submission |
| Firefox before 142 and Safari before 17 have no `getComposedRanges`, and give the selection inside a shadow root as the document's, which a browser may give at the item's element | Text selected there may not be highlighted, and the keyboard's way from "Highlight" highlights it |
