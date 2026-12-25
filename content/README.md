# Content

QTI content packages written for this repository, stored unpacked. Each directory but `test/` is the root of one package, with its `imsmanifest.xml`.

## Commands

| Command | Does |
|---|---|
| `conformance/validate-documents.sh content` | Validates every QTI document against the QTI 3.0.1 XSD and every manifest against the QTI 3 content package manifest XSD |
| `pnpm generate-sample-items` | Copies the files of `sample/` from the rendering fixtures they come from, which `sample/imsmanifest.xml` names by their paths |
| `pnpm generate-planet-images` | Draws both images of `planets/`, so the package holds no third-party material; every run draws the same pixels, though another zlib may compress them differently |
| `pnpm generate-media` | Draws the tone of `operations/`, among the [media of the fixtures](../conformance/README.md#commands) |

`pnpm test` runs `test/`, which checks that the committed files of `sample/` and `planets/` hold what their scripts copy and draw.

## Packages

| Package | Holds what the others do not | Read by |
|---|---|---|
| `planets/` | The least that every part of Provatia runs: choice items, a score, and images and a stylesheet shared through dependencies | The tests of the libraries, the kernel, the assessment platform, and the LTI tool, and the [end-to-end tests](../tools/end-to-end/README.md) |
| `sample/` | An item of each standard interaction and a portable custom interaction, copied byte for byte from the rendering fixtures | The [local start](../docs/kernel.md#local-start), and the tests of `@provatia/player` and the assessment platform |
| `operations/` | Uploads, plays, comments, feedback, solutions, and validated responses | The tests of `@provatia/kernel-client`, `@provatia/attempt-controller`, `@provatia/player-components`, and `@provatia/player` |
| `moons/` | The example of the player guide's [Portable custom interactions](../docs/player.md#portable-custom-interactions) | The gallery of `@provatia/player-components`, the tests of `@provatia/player`, and the end-to-end tests |
| `portable/` | Two modules that test the frame of a portable custom interaction | The tests of `@provatia/player-components`, `@provatia/player`, and the assessment platform |
| `companion-tools/` | An item whose companion materials declare a scientific calculator and a digital material, and one that declares none | The tests of `@provatia/player` |
| `timing/` | Time limits that end, and that come to their last five minutes, while a test waits | The tests of `@provatia/player` |
| `adaptive/` | An adaptive section with a stage of two items | The tests of `@provatia/player` and the assessment platform |
| `templates/` | Template variables, a branch rule, and recorded durations | The end-to-end tests |
| `examination/` | Items a marker scores | The tests of `provatia-kernel-client` and the assessment platform, the end-to-end tests, and the [performance](../performance/README.md) runs |

## Tests of the packages

Navigation is nonlinear and submission individual where the table names no other.

| Test | Presents | Of note |
|---|---|---|
| `planets` | Three choice items | Sums the item scores into `SCORE`, declared with a normal maximum of 3 |
| `sample` | Every item of `sample/` | Submitted individually, so that the end-attempt interaction of `END_ATTEMPT` can submit its item |
| `sample-simultaneous`, submitted simultaneously | `END_ATTEMPT` | The interaction submits nothing |
| `operations-mars` | The five [items](#items-of-operations) of `operations/` | Open to comments, with feedback and solutions shown, and test feedback at its end |
| `operations-linear`, linear | `I5`, then `I2` | Moving on submits `I5`, which its validation may refuse |
| `moons` | `MOONS` | `modules/moons.js` calls its field invalid while it holds no whole number |
| `portable-moons` | The four [items](#items-of-portable) of `portable/` | |
| `portable-linear`, linear | `VALIDATED`, then `MOON` | Moving on submits `VALIDATED` |
| `portable-simultaneous`, submitted simultaneously | `MOON` | Its `ondone` submits nothing |
| `companion-tools-mars` | `ORBIT`, then `MOONS` | `ORBIT` declares the tools, the material being `materials/periods.txt`, and holds a choice and a text entry; `MOONS` holds an extended text |
| `timing-planets`, linear | Three choice items in two sections | A `max-time` of 306 s leaves 5 minutes 6 s after the start, and the first section's, 2 s, moves the candidate to the second |
| `adaptive-planets`, linear | `A1`, then `A2` and `A3` | [Adaptive](#adaptive-tests), whose engine sets the ability `THETA` |
| `templates-mars`, linear | The [items](#items-of-templates) `SUM`, `MOONS`, `PRODUCT`, `LARGER`, and `ESSAY` | A branch rule skips `MOONS` once `SUM` is right, which moving on, by submitting the item, lets it read |
| `templates-adaptive`, linear | `MOONS`, then `LARGER` | [Adaptive](#adaptive-tests), whose engine sets the ability `THETA`, in a section with a `max-time` of 600 s; outcome processing records the durations of the test and of the section |
| `examination-mars` | Two choice items, an essay, and an upload of a PDF document or a PNG image | A marker gives the last two a `SCORE` of at most 5, with a rubric block of the `scorer` view; the test sums the scores to at most 12 and has a time limit of 90 minutes |

### Adaptive tests

The [test CAT engine](../tools/provatia-test-cat-engine/README.md), which the tests name at its default address, `http://127.0.0.1:7310/`, and the suites at the address of their run's engine in its place, selects the items as the package's `cat/S1.json` scripts, and holds each stage until a test releases it, as an engine still selecting the stage would.

### Items of `operations`

| Item | Holds |
|---|---|
| `I1` | An upload interaction that accepts a PDF document or a PNG image, and a template variable `N` of 4 that the body prints |
| `I2` | A choice whose feedback shows after its submission, as does a test feedback with access `during` when it is right |
| `I3` | A drawing interaction on the SVG canvas of the fixture `rendering/drawing/svg-canvas` |
| `I4` | A media interaction that plays the tone of the fixture `rendering/media/max-plays` at most twice |
| `I5` | A choice of two, with a message for fewer and one for more, whose item session control validates responses |

### Items of `portable`

| Item | Holds |
|---|---|
| `MOON` | `items/moon.xml`, whose interaction runs `modules/api.js`, which reports every call of the portable custom interaction API it receives and calls its response invalid |
| `VALIDATED` | `items/moon.xml`, with responses validated |
| `FORBIDDEN` | `items/forbidden.xml`, whose interaction runs `modules/forbidden.js`, which attempts every access a portable custom interaction must not have and reports each outcome |
| `SCORED` | `items/scored.xml`, of two attempts, whose interaction runs `modules/api.js` with markup that prints `SCORE`, 1 for the response `Phobos` |

### Items of `templates`

| Item | Holds |
|---|---|
| `SUM` | A portable custom interaction, `modules/sum.js`, that shows the sum of the template variables `A`, which the test's item reference gives a default of 5, and `B`, drawn from 1 to 9, with a field for the candidate's answer |
| `PRODUCT` | A template variable drawn from 2 to 9 that it prints, asking for twice it |
| `LARGER` | A choice, alone in a section whose `max-time` of 2 s ends while the player is open |
| `ESSAY` | A `SCORE` a person gives from 0 to 5 |
