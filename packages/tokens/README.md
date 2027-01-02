# @provatia/tokens

How Provatia looks, as [the design](../../docs/interface-design.md) decides it: the design tokens with their default theme, the parts every interface wears, the wordmark, and the icon of a tab. A host overrides the tokens to theme the player.

## Use

```ts
import "@provatia/tokens/tokens.css";
```

A page loads the tokens once. A part is a stylesheet of classes, given in two forms:

| In | Take | Then |
|---|---|---|
| A page, or a React component | `@provatia/tokens/parts/button.css` | `<button className="provatia-button" data-variant="primary">` |
| A Lit component | `BUTTON` from `@provatia/tokens/parts/button`, in its `styles` | `<button class="provatia-button" data-variant="primary">` |

## Parts

| Part | On | Looks |
|---|---|---|
| `focus` | Nothing to wear: the ring of whatever the keyboard is on, and the band of the surface's colour that it lies on | One for each shadow root |
| `frame` | `provatia-frame` around a control that is not seen, or beneath whose own ring a browser paints no band: a range, and what is drawn in SVG; nothing on what a page places in a component's slot | The same ring, around what stands for the control. For the player |
| `cover` | `provatia-cover` around a link that a press anywhere in the positioned element about it follows; `provatia-text-frame` around a text and the buttons that change it | The same, for the staff interface |
| `button` | `provatia-button` on a `button` or an `a` | Outlined; `data-variant="primary"` filled, for the one job of a screen; `data-variant="text"`, for what is seldom used; `aria-pressed="true"` filled, for a tool that is on. `disabled`, or `aria-disabled="true"` to keep it focusable |
| `field` | `provatia-field` around `provatia-field-label`, `provatia-field-control` on the native control, `provatia-field-description`, and `provatia-field-error` | `aria-invalid="true"` on the control shows it refused |
| `select` | `provatia-select` around a `select` that wears `provatia-field-control` | The chevron is the part's |
| `check` | `provatia-check` on an `input` of the type `checkbox` or `radio` | `aria-invalid="true"` on it, or on the group around it. `disabled`, or `data-refused` with `aria-disabled="true"` to keep it focusable; `aria-disabled` alone keeps the look, for an answer that is read and no longer given |
| `mark` | `provatia-mark` in a `button` of the role `radio` or `checkbox` that holds no words, as in a cell of a table | `aria-checked="true"` on the button shows it chosen, and `data-refused` that it cannot be, as `check` shows an `input` |
| `pick` | `provatia-pick` on a `button` that is a choice of a question, picked up or paired by a press | `aria-pressed="true"`, or `aria-checked="true"`, shows it selected, and `data-refused` that it cannot be, as for `check` |
| `notice` | `provatia-notice` | `data-tone="error"` for a refusal |
| `formula` | Nothing to wear: a `math` element | The [font of formulas](#the-font-of-formulas) |
| `grid` | `provatia-grid` around a text | The tables of the text have a line around each cell and room within it, for its author as for its readers; any style of the text's own decides |
| `highlight` | `provatia-highlight` on a `mark` | What needs someone now, or the text a candidate highlights, and nothing else |
| `floating` | `provatia-floating` | What floats: a dialog, a menu |
| `dialog` | `provatia-dialog`, with `provatia-floating`, on a `dialog` that holds `provatia-dialog-title`, what it says, and `provatia-dialog-actions`, or a form that holds the three | Over a scrim, the title above the text, and the buttons below it at the start, the filled one first |
| `table` | `provatia-table-region` around a `table` that wears `provatia-table` | The region scrolls sideways on a narrow screen, and the table is as wide as its text on one line |
| `icon` | `provatia-icon` on an `svg` with the view box `0 0 20 20`, whose `path` draws a constant of `@provatia/tokens/icons` | A line in the ink of the text it stands in. [When a control has one](../../docs/interface-design.md#looks) |
| `page` | Nothing to wear: the body, the headings, and the paragraphs of a page of the staff interface, of the candidate interface, and of the LTI tool | Not for the player, whose headings are its content's |

What a part does, such as what a press sends or a key moves, belongs to the component that wears it.

## Exports

| Export | Holds |
|---|---|
| `@provatia/tokens/tokens.css` | Every token as a CSS custom property `--provatia-<tier>-<name>` |
| `@provatia/tokens/parts/<part>.css`, `@provatia/tokens/parts/<part>` | A part, as a stylesheet and as a `CSSStyleSheet` |
| `loadFormulaFont`, from `@provatia/tokens/formula-font` | What gives the page the font of formulas, before it shows its first |
| `@provatia/tokens/icons` | What each icon draws, as the data of a `path`, for an `svg` that wears the part `icon` |
| `DOUBLE_CLICK_MILLISECONDS`, from `@provatia/tokens/presses` | How long after what stood in a place has changed a press there may still be meant for it |
| `ignoreSecondPress`, from `@provatia/tokens/presses` | Ignores the second of two presses at once, of Enter, the space bar, or a pointer, after one that changed what the next would do |
| `moveFocus`, from `@provatia/tokens/presses` | Moves the focus as the page does by itself, and ignores the second of two presses, which comes to what stands there then |
| `@provatia/tokens/wordmark.svg` | The name, drawn, in the ink of the colour scheme around it. The player shows no mark |
| `assets/favicon.svg` | The icon of the tab of the assessment platform's pages, whose HTML names it by its path |
| `STYLESHEET`, from `@provatia/tokens` | The rules of `tokens.css` as a string, for a page whose bundler does not import CSS |
| `SEMANTIC_TOKENS`, from `@provatia/tokens` | The names of the semantic tokens, as the custom properties of the stylesheet |
| `VARIANTS`, `Variant`, from `@provatia/tokens` | `light`, `dark`, and `high-contrast`, the values of `data-provatia-variant` |
| `@provatia/tokens/tokens/*` | The token files, in the Design Tokens Community Group format |

## How it works

An arrow points from a file to one whose tokens it refers to:

```mermaid
flowchart LR
  parts["src/parts/*.css<br/>and the components"] --> semantic["semantic.tokens.json<br/>what each value is for"]
  parts --> colours["variants/light, dark, high-contrast.tokens.json<br/>the colours and the shadow of each variant"]
  parts --> component["component.tokens.json<br/>the few values that one component alone has"]
  semantic --> primitive["primitive.tokens.json<br/>palette and scales"]
  colours --> primitive
  motion["reduced-motion.tokens.json<br/>the durations when the system<br/>asks for reduced motion"] --> primitive
```

`pnpm --filter @provatia/tokens build` runs `scripts/build.ts`, whose head says what it writes and how the variants apply. The [player guide](../../docs/player.md#themes) shows the rules a host's theme needs.

A component refers to semantic tokens, so that a host which sets them restyles all of them alike. A component token exists where no semantic one gives the value, such as the size of a check box, and refers to no other token.

The player carries `STYLESHEET` in the code that loads before the first item, and each part in the code of the components that wear it, whose sizes its [bundle check](../player/README.md#tests) bounds.

## The font of formulas

A browser draws a root or a bracket as tall as what it holds only with a font that has mathematics tables, which Android does not bring. `loadFormulaFont` takes the device's, and where it has none, Noto Sans Math from this package, whose 205 kB load then alone. They come as a script and not as a file of a font, so that they load, fail, and are asked for again as the code of a formula is, and a page's content security policy needs no `font-src` for them.

`assets/formulas.woff2` is committed. To cut it again:

```sh
crates/provatia-platform/fonts/fetch-fonts.sh --formulas
node packages/tokens/scripts/cut-formula-font.ts
```

`assets/formulas-OFL.txt` is its licence, which the build of each bundle writes beside it.

## Tests

| Command | Runs |
|---|---|
| `pnpm --filter @provatia/tokens test` | Checks the stylesheet the build writes, with its references, variants, and colour schemes; that each token has a value, a type of the Design Tokens Format Module 2025.10, and a tier, in every variant; and that the colour pairs the components use meet the contrast WCAG 2.2 requires, on their own and beneath the line reader's bands |

The galleries of [`@provatia/staff-interface`](../staff-interface/README.md#the-components) and [`@provatia/player-components`](../player-components/README.md#tests) show each part in its states.
