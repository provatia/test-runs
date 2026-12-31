# @provatia/player-components

The item renderer and the components of the Provatia player, as custom elements that importing the package defines. A host uses them on their own or through `@provatia/player`, which assembles them. The components wear the [parts of `@provatia/tokens`](../tokens/README.md#parts) and take every other value from its custom properties, whose stylesheet the host loads: in the page, and in a shadow root of its own that holds an item, on which a candidate's supports name a variant that no rule of the page reaches there.

## Use

```ts
import { CandidateClient } from "@provatia/kernel-client";
import { loadLocale } from "@provatia/player-components";
import "@provatia/tokens/tokens.css";

const client = await CandidateClient.connect({
  baseUrl: "https://kernel.example",
  candidateSessionToken:
    "ten_06hzp1s2bq4m9c7xk3d5r8tvwa_<64 hexadecimal digits>",
});
const item = document.createElement("provatia-item");
item.locale = await loadLocale(["en"]);
item.base = "https://kernel.example";
const view = await client.item();
item.markup = view.markup;
item.stimuli = view.stimuli;
item.rubricBlocks = view.rubric_blocks;
item.responses = view.responses;
item.addEventListener("provatia-response-changed", (event) => {
  console.log(event.identifier, event.value);
});
document.body.append(item);
```

## Exports

[`src/index.ts`](src/index.ts) names them. A host uses:

| Export | For |
|---|---|
| Each component, such as `ProvatiaItem` | The [elements](../../docs/player.md#components) importing the package defines |
| `loadLaterComponents` | The list of questions, the page before the end, the comment, the submission of a question, the feedback, and the review, which a page loads once it has shown its first question |
| Each event, such as `ResponseChangedEvent` | What they dispatch, and what an element of the host's dispatches in their place |
| `Registry`, `defaultRegistry`, `interactionRenderer` | Showing a QTI element or an interaction with a renderer of the host's |
| `Locale`, `loadLocale`, `shippedLanguage` | The words of the interface, which each component shows once its host gives it a locale: a shipped locale loads with a part of its own when asked for |
| `initialSupports` | The supports of a PNP document, in a player of the host's own |
| `@provatia/player-components/breaks` | `<provatia-break-control>` and `<provatia-break>`, which the package's entry leaves out so that a page loads them only for an attempt that grants breaks |
| `@provatia/player-components/part-schedule` | `<provatia-part-schedule>`, which the package's entry leaves out so that a page loads it only for an attempt that has a test part not yet open or closed before its start |
| `@provatia/player-components/supports` | What a player of the host's own needs for a candidate with supports, which the package's entry leaves out so that a page loads it only for one: `DisplayOffer`, the sizes, the colours, and the font that they choose in a `<provatia-display>`, whose choices `loadDisplayPanel` loads; `toggledSupports`, the other supports, each turned on and off with a `<provatia-support-toggle>`; and `supportedVariant`, `VariantOverride`, and `surroundingColors`, the variant of the theme and the colours they ask of what stands around the item |
| `@provatia/player-components/formula-on-one-line` | `formulaOnOneLine` and `scriptOnOneLine`, for a page that names a question or an answer by its words: an element of MathML, and a script of HTML, on one line |
| `@provatia/player-components/last-volume` | `forgetVolume`, for a page on which another candidate may follow: the media shown from then on starts at the whole volume, whatever the candidate before set |
| `@provatia/player-components/volume-control` | `<provatia-volume-control>`, which loads with the first audio or video of an item: a page that plays a sound before the test gives it as `media`, and the volume set there is that of the test |
| `@provatia/player-components/content-styles` | `CONTENT_STYLES`, for a page that shows a text of an item outside a player, such as an editor, as candidates see it |

| Module without a DOM | Exports |
|---|---|
| `@provatia/player-components/locales` | `ENGLISH` and `INDONESIAN`, and `ENGLISH_LATER` and `INDONESIAN_LATER`, the words of what `loadLaterComponents` loads |
| `@provatia/player-components/languages` | `selectLanguage`, which chooses a language without loading a locale |
| `@provatia/player-components/direction` | `directionOf`, the direction in which a language is written |
| `@provatia/player-components/word-count` | `wordsIn`, which counts the words of an essay as a candidate reads their number while they write |
| `@provatia/player-components/load-locale` | `loadLocale` and `shippedLanguage`, for a page that shows a component of the package's before it loads the rest |
| `@provatia/player-components/time-zone` | `timeZoneName`, what people call a time zone, and `localTimeZone`, for a page that shows a time of day |
| `@provatia/player-components/frame-script-hashes` | `FRAME_SCRIPT_HASHES`, for a host's content security policy |

## How it works

```mermaid
flowchart LR
  host["host"] -- "markup, responses" --> item["&lt;provatia-item&gt;"]
  item -- "each QTI element" --> registry["Registry"]
  registry --> renderer["the element's renderer"]
  renderer -- "an interaction, its module<br/>loaded at first use" --> component["interaction component"]
  component -- "ResponseDelayedEvent,<br/>ResponseChangedEvent,<br/>ResponseKeptEvent,<br/>MediaPlayedEvent,<br/>RetrieveFileEvent" --> host
```

| Module | Holds |
|---|---|
| `content/` | QTI content as elements, whichever document holds it: an item, a feedback, or a card. `registry.ts` holds which renderer shows a QTI element, and loads that of MathML when content first uses it; `content-changes.ts` tells whether content given again is shown anew, or kept with new asset URLs, and has `asset-renewal.ts` ask again for its files, loaded once their URLs are renewed or the connection is back |
| `item/` | The item renderer, `item.ts`, and an item as elements, `item-rendering.ts`. Each of its parts has a [shadow root](../../docs/player.md#how-content-is-shown) that keeps an author's stylesheets in. `default-registry.ts` holds the module of each interaction, loaded when an item first uses it |
| `highlights/` | The candidate's [highlights and notes](../../docs/player.md#highlights-and-notes) in an item, loaded once text is selected, "Highlight" is pressed, or the host gives a highlight |
| `shell/` | What stands around a question, or in its place. None asks the kernel for anything: each is given what it shows, and dispatches what the candidate asks for. `later-components.ts` holds those that load after the first question |
| `interactions/` | A component for each interaction, the recording interaction's among them. `InteractionElement` holds what all share; `DelayedReport`, `ChoiceSelection`, `Pairing`, `GapFilling`, and `PointInteraction` what some do |
| `accessibility/` | The supports of a PNP document, each loaded once it is on |
| `localized-element.ts`, `locales/` | The words of the interface, each language a part loaded when first asked for, and what a component shows nothing without |
| `frame/bootstrap.ts` | What runs in the frame of a portable custom interaction. `scripts/build-frame.ts` inlines it with RequireJS and hashes both, as a nonce would have to be known to every host. `requirejs-MIT.txt`, beside `src/`, is the licence of RequireJS, which its npm package leaves out and the build of each bundle writes beside it |

The conversation with that frame, each answer awaited for at most a second:

```mermaid
sequenceDiagram
  participant H as host
  participant I as item renderer
  participant C as component
  participant F as frame
  C->>F: construct
  F-->>C: ready
  F-->>C: changed, done
  C-->>H: ResponseChangedEvent with the state, SubmitItemEvent after done
  H->>I: status
  I->>C: status
  C->>F: render: setRenderingProperties
  H->>I: reportValidity()
  I->>C: reportValidity()
  C->>F: validate
  F-->>C: validity, shown when invalid
  I->>C: complete(), before other content replaces it
  C->>F: complete: oncompleted
  F-->>C: current
```

The gallery, built with Storybook from `gallery/*.stories.ts` and the entry of [`@provatia/player`](../player/README.md), documents each component and shows each of its states, in the variants of the theme:

```sh
pnpm --filter @provatia/tokens build
pnpm --filter @provatia/player-components serve-gallery
```

## Tests

| Command | Runs |
|---|---|
| `pnpm --filter @provatia/player-components test` | Each component, the [module](../../crates/provatia-authoring/src/questions/recording.js) that records a spoken answer in another player, and in `test/formulas/` how tall a root is drawn, in Chromium, Firefox, and WebKit, though what records with the module not in Playwright's WebKit for Linux, which has no recorder; in Chromium alone, what asks for its protocol, as a touch and the accessibility tree do; `test/portable-custom/`, whose modules stand-ins of the kernel and of another origin serve; and `test/recording/`, with Chromium's fake microphone granted or refused, and on a page whose permissions policy allows it to no origin |
| `pnpm --filter @provatia/player-components test-rendering` | The [rendering fixtures](../../conformance/README.md#rendering-fixtures) of the conformance suite, whose verdicts go into the player's report |
| `pnpm --filter @provatia/player-components test-kernel` | Tests against a kernel ([Testing](../../docs/testing.md#suites-against-a-kernel)) |
| `pnpm --filter @provatia/player-components build-gallery`, then `scripts/test-gallery.sh packages/player-components` | The tests of the gallery, in the container image that took the screenshots |

What the tests of the gallery hold every story to:

| Test | A story |
|---|---|
| `visual.spec.ts` | Looks as its screenshot in `test/gallery/screenshots/`, in the light variant, and in the others too where more than the colours of the light one changes. `scripts/test-gallery.sh packages/player-components --update-snapshots` takes them again |
| `accessibility.spec.ts` | Fails no axe-core rule of WCAG 2.2 level AA, in each variant. A result axe-core leaves open fails too, unless `test/wcag.ts` says why the criterion holds |
| `rebranding.spec.ts` | Takes every colour and font from the semantic tokens |
| `screen.spec.ts` | Fits 320 CSS pixels, also with its text at 200 %, with nothing cut short or over something else, and with targets of 44 by 44 |
| `drag.spec.ts` | Names in `data-drag-equivalent`, beside each element that starts a drag, the controls that do the same without one |
| `documentation.spec.ts` | Is on its component's page |
| `forced-colors.spec.ts` | Shows in forced colours what is selected, turned on, or matched, and what is not |

The criteria of WCAG 2.2 level A and AA, by what checks them:

| Criteria | Checked by |
|---|---|
| 1.1.1, 1.2.2, 1.3.1, 1.3.5, 1.4.1 to 1.4.4, 1.4.12, 2.1.1, 2.2.1, 2.2.2, 2.4.1, 2.4.2, 2.4.4, 2.5.3, 2.5.8, 3.1.1, 3.1.2, 3.3.2, 4.1.2 | The axe-core rules, in part |
| 1.4.10, 2.5.7, 2.5.8 | `screen.spec.ts`, `drag.spec.ts` |
| 1.4.11 | The tests of `@provatia/tokens`, on the colours the components put side by side |
| 2.1.1, 2.1.2, 2.4.3 | `packages/player/test/kernel/keyboard.test.ts`, which answers every interaction by the keyboard alone |
| 2.4.11 | `packages/player/test/small-screen/notice-room.spec.ts`, which keeps the controls in sight beside the notices |
| 3.3.4 | `answer-check.test.ts`, as the end and a move without an answer in a linear part are asked once |
| 4.1.3 | `notices.test.ts` and `save-indicator.test.ts`, which read what the status regions say |
| 1.2.1, 1.2.3 to 1.2.5, 1.3.2 to 1.3.4, 1.4.5, 1.4.13, 2.1.4, 2.3.1, 2.4.5 to 2.4.7, 2.5.1, 2.5.2, 2.5.4, 3.2.1 to 3.2.4, 3.2.6, 3.3.1, 3.3.3, 3.3.7, 3.3.8 | No test |
