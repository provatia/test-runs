# @provatia/player

`<provatia-player>` runs, in any web page, the attempt a candidate session token is for. The LTI tool serves it to learners; any host page can embed it.

## Use

```html
<script type="module" src="/provatia-player.js"></script>
<provatia-player base-url="https://kernel.example" token="ten_06hzp1s2bq4m9c7xk3d5r8tvwa_<64 hexadecimal digits>"></provatia-player>
```

`pnpm build` writes the bundle to `dist/bundle/`:

| File | Holds |
|---|---|
| `provatia-player.js` | The entry, which names what the bundle exports |
| `assets/player-<digest>.js` | The code every attempt runs |
| `assets/<part>-<digest>.js` | An interaction, a support, or the classes of the shared vocabulary that few items name, loaded when an item or the candidate first uses it, or what no first question needs, loaded once one is shown. The digest names the content, so a server may let browsers keep it |
| `assets/late-parts-<digest>.js` | The files each part of several needs, and what loads the part once they have all come |
| `tokens.css` | The tokens, for a page that shows them without the player |
| `frame-script-hashes.json` | What a [content security policy](../../docs/player.md#portable-custom-interactions) allows the frame of a portable custom interaction to run |
| `third-party-notices.md` | The notices of the packages the bundle includes, which are served with it |
| `<file>.br`, `<file>.gz` | Each script and stylesheet compressed, for a server that sends them |

## Exports

| Attribute | Holds |
|---|---|
| `base-url` | The kernel's base URL |
| `token` | The candidate session token; setting another opens the attempt it is for |
| `language` | The language of the player's words, as a BCP 47 tag, over those of the PNP document ([Language](../../docs/player.md#language)) |

| Property | Holds |
|---|---|
| `locale` | The `Locale` of `@provatia/player-components` the interface strings come from, over `language`; a shipped locale when the host sets none |
| `registry` | The `Registry` of `@provatia/player-components` that renders the content, in which a host replaces the renderer of a QTI element; `defaultRegistry` when the host sets none |

| Method | Does |
|---|---|
| `focusQuestion()` | Moves the focus to the question on screen once all of it is there. The player leaves the focus where the host has it as the first question comes, so a host whose page is there for the attempt alone calls it then, for a screen reader to say the question |

| Event | Class | Dispatched when |
|---|---|---|
| `provatia-attempt-loaded` | `AttemptLoadedEvent` | The attempt is shown, or is completed already |
| `provatia-position-changed` | `PositionChangedEvent` | The candidate is at another item |
| `provatia-attempt-completed` | `AttemptCompletedEvent` | The attempt is completed, by the candidate, an end of its time, a client that terminated it, or its delivery's end, which `change` names, and the kernel has answered for the last response; `allSaved` says whether it took them all, and what was typed last of a comment |
| `provatia-player-failed` | `PlayerFailedEvent` | The attempt has a new failure, or the kernel refused to open it, which `isOpening` says, or a move, a submission, an end, a break, a play, or the save of a comment or a highlight failed, other than by a refusal that the player explains to the candidate, or content cannot be shown, or code did not load; status 401 means a new candidate session token is needed |

The bundle also exports what `@provatia/player-components` and `@provatia/attempt-controller` do, and `forgetFlagsAndSupports`, which drops what the device keeps of the attempt opened last, for a host that learns that it continues in another browser. The [player guide](../../docs/player.md) shows the regions, a theme, and a locale.

## How it works

The player is assembled from the public parts of the other packages, which a host can use on their own instead:

```mermaid
flowchart LR
  host["host page"] -- "base-url, token" --> player["@provatia/player<br/>&lt;provatia-player&gt;"]
  player --> components["@provatia/player-components<br/>item renderer, interactions, shell components"]
  player --> controller["@provatia/attempt-controller<br/>AttemptController"]
  player --> tokens["@provatia/tokens<br/>CSS custom properties"]
  components --> controller
  controller --> client["@provatia/kernel-client<br/>CandidateClient"]
  client -- "candidate endpoints" --> kernel[("kernel")]
```

## Tests

They run against a kernel ([Testing](../../docs/testing.md#suites-against-a-kernel)), and those of Playwright drive the built bundle, so `pnpm build` comes first.

| Command | Runs |
|---|---|
| `pnpm --filter @provatia/player test-kernel` | `test/kernel/`, the player in a page, each test of which also holds every link, form, `target`, and window the player renders to none but a file it saves; `test/resume/`, a page reloaded, closed, or left; `test/motion/`, reduced motion; `test/small-screen/`, where things lie on a phone; `test/example/`, the example page, with what its bundle downloads; and `test/budget/code.spec.ts`, the compressed code a browser loads before the first item, against its budget. `test/small-screen/` and `test/example/` run in WebKit too, the engine of every browser on an iPhone |
| `pnpm --filter @provatia/player test-budget` | `test/budget/budget.spec.ts`, the times of `specs/player/performance` on its reference device. [Measuring](../../performance/README.md#measuring) runs it, and never CI |
| `pnpm --filter @provatia/player test-screen-reader` | `test/screen-reader/`, what VoiceOver says ([Screen reader run](../../docs/testing.md#screen-reader-run)). It takes over the Mac it runs on |
| `pnpm check-bundle-size`, after `pnpm build` | The code of each part loaded later, and of all together, against their budgets |

The [gallery of `@provatia/player-components`](../player-components/README.md) shows the complete player from `gallery/player.stories.ts`, whose attempts `gallery/kernel-stand-in.ts` serves, and its tests check its stories with those of the other components.
