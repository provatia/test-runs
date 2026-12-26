# @provatia/staff-interface

The staff interface of the assessment platform: the single-page application in which the staff members of an organisation sign in and do their work, a React application on [components](#the-components) of its own that makes every request through the assessment platform's API. What it does is in the specs of `specs/platform/staff-interface/`, and how it looks and behaves in [Interface design](../../docs/interface-design.md).

## Use

With the [whole system served locally](../../README.md#run-the-whole-system-locally) by the first command, the second in another terminal:

```sh
PROVATIA_PLATFORM_PUBLIC_URL=http://127.0.0.1:5173/ pnpm serve-local
pnpm --filter @provatia/staff-interface serve
```

Vite serves the interface on port 5173 and sends the API's requests to the platform `PROVATIA_PLATFORM_URL` names, `http://127.0.0.1:8082` when it is unset. `pnpm --filter @provatia/staff-interface build` writes the bundle to `dist/`, with `frame-script-hashes.json`, the hash sources of the scripts the frame of a portable custom interaction runs inline, which the platform adds to the page's content security policy. The invitation link `staff create-administrator` prints opens the interface's invitation screen.

It needs a browser with the [Popover API](https://developer.mozilla.org/en-US/docs/Web/API/Popover_API#browser_compatibility): Chrome or Edge from 114, Firefox from 125, Safari from 17, and Safari on an iPhone from 18.3. In Safari a sign-in holds over HTTPS alone, so not at the addresses above ([Run the whole system locally](../../README.md#run-the-whole-system-locally)). A preview and marking need what [the player needs](../../docs/player.md) besides. A browser without [`position-area`](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/position-area#browser_compatibility) opens a popover in the middle of the page instead of beside its button.

## Where things are

Its build is the bundle of `index.html`. What the package exports are its English strings, by which the [end-to-end tests](../../tools/end-to-end/README.md) find what they press.

| Path | Holds |
|---|---|
| `src/app.tsx` | The application: the screen of a sign-in link, or the sign-in screen or the shell, as `GET /v1/me` answers, in the language of the staff member's locale |
| `src/navigation/` | The four areas and the scope that shows each, `areas.ts`; the paths of the screens, each with the names of its parameters, `paths.ts`; moving between them, `routing.tsx`; what stays with an entry of the browser's history, so that a list is as it was left on the way back, `kept.ts`; a screen under its heading, which takes the focus when the screen is moved to, `page.tsx`; and the parts of the interface that load when they are first shown, with the strings they alone show, `parts.tsx` |
| `src/screens/shell.tsx` | The frame of every screen of a staff session: the areas, one's own name, what is said of an operation, and the time zone |
| `src/screens/sign-in.tsx`, `src/screens/sign-in-link.tsx`, `src/screens/account.tsx` | The sign-in; the screen of an invitation or a reset; and one's own account |
| `src/screens/examinations/` | The examinations, `stage.ts` telling where each stands; creating one by completing a sentence; the screen of one, its candidates and the screen of each, `needs.tsx` what the test needs of them, access codes and slips, settings (`settings/`, `settings.ts` in it as they are entered and sent), cohort scores, and report |
| `src/screens/examinations/invigilation/` | The invigilation screen, `queue.ts` the order of those who need the invigilator and `observation.ts` the observation read while it is shown; the screen of one entry, and its move |
| `src/screens/examinations/marking/` | The examinations to mark, the questions of one, and a taken response with its mark, `mark.ts` the marks that buttons and keys give |
| `src/screens/examinations/results/` | The results of an examination, their release, the result of an attempt, the correction of a score, and the rescoring with a corrected item or test |
| `src/screens/item-bank/` | The item bank, the import of a package, a version, and its preview in the player; `assembly/` assembling a test, `draft.ts` the assembly as it is edited and the request it is sent as; `question/text/` the editor of a question's texts, `markup.ts` what one may hold; `question/formula/` the editor of a formula in one |
| `src/screens/candidates/` | The candidate records, their import, the record of one with its photo, the photos of many, and the groups |
| `src/screens/settings/` | The staff members, their import, and their assignments, the platform credentials, the audit trail, how long closed examinations are kept, and the photos of candidates |
| `src/components/` | The [components](#the-components) the screens are built of, and their styles, `components.css` |
| `src/api/` | What a screen reads from the API, once or again and again, `loading.ts`; a list of it, a page at a time or whole, `lists.ts`; what the screen shown still waits for, `reads.tsx`; a request a staff member starts, under an idempotency key, `operation.ts`, or many of one operation, `several.ts`; its refusal, in the words of the locale, at the field the API names, `refusal.tsx`; and whose staff session the tabs of a browser share, `staff-session.ts` |
| `src/forms/` | The form of a request, `form.tsx`; what was entered and not sent, which waits for the staff member who left its screen, `drafts.tsx`, and where it is kept, `draft-store.tsx`; the button of what is asked about first, `confirmed-button.tsx`; the buttons that add to a list, which say when it is full, `add-buttons.tsx`; the screens of a list that is entered from a file, `list-entry.tsx`; and the fields that several screens have, such as those of the access needs, `access-needs/` |
| `src/spreadsheets/` | The files of spreadsheets: a workbook, `workbook.ts`, in its archive, `zip.ts`; separated values; and a list that somebody filled in, with its faults, `lists.ts` |
| `src/lists/` | The rows of a list, `listing.tsx`; those chosen, `choices.tsx`; the searches; an examination to choose, `examination-choice.ts`; and a list whose rows are acted on at once, which leaves out a press meant for what stood there a moment before, `steady.tsx` |
| `src/locales/` | The strings, English and Indonesian, whose names the English ones give, and `localization.tsx`, which gives a screen those of the language shown; those that only some screens show stand in a directory of their own, one for each area, such as `examinations/`, and for what several share, such as `access-needs/`, are read through `part-strings.ts`, and load with those screens |
| `src/item/` | An item as a candidate had it, with an answer to it, and a recording, which the examinations and the item bank show |
| `src/language/` | The languages by their names, and how numbers and names are written in the one shown |
| `src/time/` | How a time is written in the language shown, `shown.ts`, in the time zone of the browser; the instant of a time that is entered, `wall-clock.ts`; and the units of time |
| `src/toast.tsx`, `src/keys.ts`, `src/heading.ts`, `src/in-place.ts` | What an operation did, with the way to take it back where the API has one; the keys that do what a button does, with the choice that turns them off; the focus on the heading, once the control that had it is gone; and the height of what stays in place as a page scrolls |
| `src/staff.css` | The layout that the screens share, on the tokens of [`@provatia/tokens`](../tokens/README.md); what one area alone has stands with its screens, in `examinations.css` and `item-bank.css` |

## How it works

```mermaid
flowchart LR
  link["invitation#secret or reset#secret"] --> invitation["Sign-in link screen<br/>password, two-step verification"]
  invitation -- "the first code signs in" --> shell["The screen asked for,<br/>or the first of their work"]
  page["Any other path"] -- "GET /v1/me: 401" --> signin["Sign-in screen"]
  signin -- "POST /v1/sign-in" --> shell
  page -- "GET /v1/me: 200" --> shell
```

The interface and the API share an origin: the staff session's cookie is a `__Host-` cookie of that origin, and the platform accepts a changing request only from the origin of its `PROVATIA_PLATFORM_PUBLIC_URL` ([Requests from another origin](../../docs/platform-api/conventions.md#requests-from-another-origin)). The platform serves the build at the root of its public URL ([Pages](../../docs/platform.md#pages)), and Vite's development server sends `/v1` to the platform for the same reason. A screen sends its requests through `src/api/api.ts`, which a lint rule holds it to, so that a refusal for an ended staff session shows the sign-in screen over the screens, which stay as they were, hidden by React's `Activity`, until the same staff member is back. The tabs of a browser share the session, so each follows what is done in another.

The interface moves between screens with the History API, in `src/navigation/routing.tsx`, and takes no router library. `src/navigation/paths.ts` lists the path of every screen, and the `index.tsx` of each area gives the screen of each of its paths and the scopes that show it; the types hold the two to each other, so that a path without a screen, and a screen without a path, do not compile. The page first loads the sign-in screen, the shell, and the strings of one language. Each area, the preview and a taken response with the player, the screen of a sign-in link, and the QR code are parts that a dynamic `import()` loads when they are first shown, an area with the strings and the layout that no other area has.

A list renders a row again when the row or the function that shows it is another than before. A screen that is rendered often, by a reading or by what is typed, therefore keeps that function with `useCallback`, gives it functions from `useStableCallback`, and holds what is chosen in `src/lists/choices.tsx`.

```mermaid
flowchart LR
  form["Form"] -- "POST, with an idempotency key" --> answer{"Answer"}
  answer -- "carried out" --> next["What it made,<br/>a link or a secret shown once"]
  answer -- "errors name a field" --> field["The field's rule beside it,<br/>and the focus on the first"]
  answer -- "another refusal" --> head["Why, at the form's head"]
  answer -- "none" --> again["The form as it was:<br/>sent again, it is carried out once"]
  again --> form
```

A form checks nothing the API does not: it sends what was entered, and shows the refusal. One whose `CommittedField` holds a date that does not exist is not sent, since it would send the date before. The API words its refusals in English, so the locale has a sentence for each code a screen meets and for what each field must hold, by the JSON pointer under which the API names the field; a refusal it has no words for is shown as the API words it, below what to do with it. A request that creates or acts carries an [idempotency key](../../docs/platform-api/conventions.md#idempotency), which stays the same while the same request is sent again after a refusal or a lost answer.

Those who need the invigilator keep the place they came to, so that no row moves under a thumb about to press (`queue.ts`), and a press within 500 ms of a row's move is left out (`src/lists/steady.tsx`):

```mermaid
stateDiagram-v2
  [*] --> Needing: comes, after those already there
  Needing --> Served: admitted, refused, or resumed
  Served --> [*]: once the list is left alone for 4 seconds
  note right of Needing: announced, counted in the heading
  note right of Served: keeps its row, so that no other moves
```

Where a secret passes through the browser:

| Secret | Kept |
|---|---|
| The secret of an invitation or a reset link | Read from the address's fragment, which reaches no server, then removed from the address, and held in memory |
| An access code in a slip's QR code | In the fragment of the entry page's address; the browser's list of visited pages keeps it, so on a device candidates share the code is typed |
| A platform credential's secret, an invitation or reset link that is issued | In the memory of the screen that asked for it, until it is left |
| The credentials of a CAT engine for a preview or a publication | In the memory of the screen |
| A draft of what takes long to enter: new or pasted content of the item bank, or a mark and its comment | In local storage, until it is sent or thrown away, the staff member signs out, or another signs in (`src/forms/draft-store.tsx`) |

No marking screen names the candidate, since the API gives a marker nothing that does: a file is saved under the response's identifier and its place.

## The components

`src/components/index.ts` names those a screen uses, and the gallery shows each in each of its states, in the variants of the theme:

```sh
pnpm --filter @provatia/staff-interface serve-gallery
```

| Component | Is |
|---|---|
| `Button` | A button: `primary` for the operation a screen is for, `text` for what is seldom used, and `secondary` otherwise; with the key that presses it, where one does |
| `ButtonLink` | A native link that looks like a button, to the screen of an operation |
| `TextField` | A text field, of one line or, with `lines`, several |
| `TextEditor` | A text of a question, with its markup, of `src/screens/item-bank/question/text/` |
| `Checkbox`, `CheckboxGroup`, `RadioGroup`, `Select` | Each choice of a group has a description of what it means, and a radio group starts with none chosen |
| `DateTimeField` | A day, a month, a year, an hour, and a minute, entered in the browser's time zone or the one it is given, and given back as an instant in UTC; or, with `alone`, a date or a time of the day. What names none is given back as it was entered |
| `FileField` | A button that opens the browser's file chooser, for one file, whose name it then shows, or for several |
| `CopyField` | A value to hand on, shown whole, with a button that copies it and says whether it did |
| `Choice` | A check box or a radio button apart from its group, as beside each option of a question |
| `Modal`, `Dialog` | A modal `dialog`, and the one that asks for the confirmation of the action it names |
| `Rows`, `Row` | A list of things, each with what is to be known of it and what is done with it, which stands under the rest on a phone, and with a figure before them, such as a portrait. One that opens something has a small arrow after its title |
| `Portrait` | A person's photo of three by four, in a frame that keeps its place while it loads and says in words where there is none, or that it did not load, beside the control that loads it again |
| `AudioPlayer` | A recording, with buttons that play it, pause it, and move within it by 10 seconds, and its length |
| `Popover` | A button and what it opens: a choice of a few things, or what is seldom done. A blank of a sentence looks like a word to fill in |
| `Table` | A table, in a region that takes the focus and scrolls when the table is wider than the page |
| `Pagination` | A button to the previous page and one to the next, for a list whose API gives a cursor and no count |
| `OrderedList` | Numbered entries, each with an arrow that moves it up and one that moves it down |
| `OrderedRows` | A list of `Row`s whose order counts and stays, each after its number |
| `Icon` | An icon of `@provatia/tokens/icons`, [where the design has one](../../docs/interface-design.md#looks) |
| `Highlight` | The highlighter, over the words that say what needs someone now |
| `Notice` | What an operation did, as a status, or why it was refused, as an alert |

They wear the [parts of `@provatia/tokens`](../tokens/README.md#parts), set no `style`, and take every value from a token, which `scripts/check-component-styles.ts` checks. Why they are as they are:

- **They are native elements.** The browser gives them their keys, their focus, and their place in the accessibility tree, and every string they show or announce comes from the screen.
- **A key or a press too soon confirms nothing.** The dialog starts with the focus on the button that cancels, as the [dialog pattern](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) advises for a step not easily reversed. Escape cancels it, and the focus returns to the control that opened it. A press of a pointer within 500 ms of its opening, as the second of two, is left out.
- **The focus is not lost, nor taken.** A popover gives it to the first thing it holds, and an answer to the heading or to the next row, only while it is where it was: the browser tells that a popover is open some time after, when a person may be at a field in it. A button that leads to no page, or moves an entry no further, stays focusable, and the focus stays on the button of the entry moved. A status announces the page or the entry's new place.
- **A time reads the same in every browser.** The date and time field has a field for each part, as the date input of the GOV.UK Design System. As RFC 5545 reads a local time, one that a clock shows twice is the earlier, and one it skips is taken by the offset before the change, so that 02:30 on a night whose clocks skip from 02:00 to 03:00 is 03:30. `wall-clock.ts` converts them with the browser's time zone data.
- **A value can be copied on any page.** Where the browser does not let the page write to the clipboard, as on one that is not [secure](https://w3c.github.io/clipboard-apis/#clipboard-interface), the copy field selects the value.

## Tests

| Command | Runs |
|---|---|
| `pnpm --filter @provatia/staff-interface test`, after `pnpm build` | The unit tests, in Chromium, of the components and of the modules that hold a rule of their own, each in `test/unit/` at its module's place |
| `pnpm --filter @provatia/staff-interface test-kernel` | The tests of the screens in `test/screens/`, against a running kernel and the assessment platform their setup starts, on the bundle `pnpm build` writes |
| `pnpm --filter @provatia/staff-interface build-gallery`, then `scripts/test-gallery.sh packages/staff-interface` | The tests of the gallery: each story as its screenshot, in the light variant, and in the others too where more than the colours of the light one changes, and by the axe-core rules of WCAG 2.2 level AA, in each variant, in the [container image that took the screenshots](../player-components/README.md#tests); and each entry's page of documentation |
| `scripts/test-gallery.sh packages/staff-interface --config test/pictures`, after `pnpm build` | `test/pictures/`: each screen in each state that looks otherwise, as `screens.ts` lists them and `stand-in.ts` answers them, in the same image: as its screenshot 1,280 pixels wide, and in its first state 320 wide; and with nothing cut, covered, or too wide, in every state at both widths |
| `pnpm --filter @provatia/staff-interface test-screen-reader` | `test/screen-reader/`, the staff interface's part of the [screen reader run](../../docs/testing.md#screen-reader-run), after `build-gallery`, on a macOS host, never in CI |
| `pnpm check-bundle-size`, after `pnpm build` | Fails when the compressed first load exceeds `platform/staff-interface/loading#First load of the staff interface` |

The tests of the screens need the variables and the kernel of [Suites against a kernel](../../docs/testing.md#suites-against-a-kernel), `PROVATIA_KERNEL_COMMAND` and `PROVATIA_PLATFORM_DATABASE_URL` among them, the test CAT engine at its default address, and `provatia-platform` built by `cargo build`. Their setup starts the platform with [`@provatia/platform-testing`](../../tools/platform-testing/README.md), serving the bundle on a port free when the run starts, and signs an administrator in once, whose staff session the tests share. `test/screens/every-screen.spec.ts` goes through every path of `src/navigation/paths.ts`, in English and Indonesian, and runs the screen check of each: the keyboard alone, the axe-core rules of WCAG 2.2 level AA in each variant, no horizontal scrolling at 320 CSS pixels, every string from a locale, and every request to an endpoint `docs/platform-api/openapi.json` names. A run of every file fails for an operation that no test requested from the screen `test/screens/operations.ts` gives it.

The criteria of WCAG 2.2 level A and AA, by what checks them:

| Criteria | Checked by |
|---|---|
| 1.1.1, 1.2.2, 1.3.1, 1.3.5, 1.4.1 to 1.4.4, 1.4.12, 2.1.1, 2.2.1, 2.2.2, 2.4.1, 2.4.2, 2.4.4, 2.5.3, 2.5.8, 3.1.1, 3.1.2, 3.3.2, 4.1.2 | The axe-core rules, in part: each screen in `every-screen.spec.ts`, and each story of the gallery |
| 1.4.4, 1.4.10 | `every-screen.spec.ts`: each screen 320 pixels wide, and with its text at 200 % |
| 1.4.11 | The tests of `@provatia/tokens`, on the colours the components put side by side |
| 2.1.1, 2.1.2, 2.4.3 | The tests of `test/screens/` that finish a task with the keyboard alone, and `test/unit/screens/focus.test.tsx`, where the focus goes once its control is gone |
| 2.1.4 | `test/unit/keys.test.tsx`, which turns the keys off |
| 2.4.11 | `shell.test.tsx`, `refusal.test.tsx`, `filling.test.tsx`, and `mark-form.test.tsx`, which keep each control clear of the areas of a phone, of what a list refuses, of the sum of a new test, and in view in the form of a mark |
| 2.5.7 | `picture-places.test.tsx`, which adds a place to a picture by a button and moves it by its position |
| 3.1.2 | `language.test.tsx`, which gives words and paragraphs of a question a language of their own |
| 3.3.1, 3.3.3 | `sign-in.spec.ts` and `sign-in-link.spec.ts`, which read what is said beside each field |
| 3.3.4 | `confirmation.spec.ts` |
| 4.1.3 | `copy-field`, `ordered-list`, and `pagination.test.tsx`, which read what the status says |
| 1.2.1, 1.2.3 to 1.2.5, 1.3.2 to 1.3.4, 1.4.5, 1.4.13, 2.3.1, 2.4.5 to 2.4.7, 2.5.1, 2.5.2, 2.5.4, 3.2.1 to 3.2.4, 3.2.6, 3.3.7, 3.3.8 | No test |
