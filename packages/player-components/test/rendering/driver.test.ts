/**
 * The browser driver of the rendering fixtures: each fixture under
 * `conformance/fixtures/rendering/` is a test, which shows what the fixture
 * gives the player in the item renderer and the test feedback, performs the
 * candidate's actions, and compares what the player shows, and the
 * responses the renderer reports, with what the fixture expects. A
 * fixture with actions runs once in each modality, without them once.
 * `conformance/README.md` describes the format.
 */
import { findThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import type { QtiValue } from "@provatia/kernel-client";
import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import { perform } from "@provatia/player-testing/actions";
import type {
  BreakAction,
  DisplayAction,
} from "@provatia/player-testing/fixture-actions";
import {
  activate,
  modalitiesOf,
  type Modality,
} from "@provatia/player-testing/modalities";
import { beforeAll, expect, test, vi } from "vitest";
import { commands } from "vitest/browser";

import {
  MediaPlayedEvent,
  ResponseChangedEvent,
  SubmitItemEvent,
} from "../../src/index.ts";
import { ENGLISH } from "../../src/locales/index.ts";
import { recordSpeech, type Spoken } from "../recorded-speech.ts";
import { DEFAULT_VIEWPORT, resizeViewport } from "../viewport.ts";
import {
  type Observation,
  type Presentation,
  presentation,
  RENDERING_FIXTURES,
  type RenderingFixture,
  responsesOf,
} from "./fixtures.ts";
import {
  type Appearance,
  defaultAppearances,
  expectHidden,
  expectShown,
  isRelative,
  mediaSettled,
} from "./observations.ts";
import { activatePage, show, type Shown } from "./shown.ts";

/** The cardinality of each response the item declares, by identifier. */
function cardinalities(markup: string): Map<string, string> {
  const item = new DOMParser().parseFromString(markup, "application/xml");
  return new Map(
    [...item.getElementsByTagName("qti-response-declaration")].map(
      (declaration) => [
        declaration.getAttribute("identifier") ?? "",
        declaration.getAttribute("cardinality") ?? "",
      ],
    ),
  );
}

/**
 * `value` as it is compared, its order removed where it carries none: the
 * values of a response of multiple cardinality form a multiset, the two
 * identifiers of a pair are undirected, and the fields of a record are
 * named, so each is compared sorted.
 */
function comparable(
  value: QtiValue | undefined,
  cardinality: string | undefined,
): unknown {
  if (value === undefined) {
    return value;
  }
  if ("record" in value) {
    return {
      record:
        value.record === null
          ? null
          : [...value.record].sort((first, second) =>
              first.name.localeCompare(second.name),
            ),
    };
  }
  if ("base" in value) {
    const pair = value.base?.["pair"];
    return Array.isArray(pair)
      ? { base: { pair: [...(pair as string[])].sort() } }
      : value;
  }
  if (value.list === null) {
    return value;
  }
  return {
    list: Object.fromEntries(
      Object.entries(value.list).map(([baseType, values]) => {
        const unordered =
          baseType === "pair"
            ? values.map((pair) => [...(pair as string[])].sort())
            : values;
        return [
          baseType,
          cardinality === "multiple"
            ? [...unordered].sort((first, second) =>
                JSON.stringify(first).localeCompare(JSON.stringify(second)),
              )
            : unordered,
        ];
      }),
    ),
  };
}

/** The file that `value`, of single cardinality, holds. */
function fileOf(
  value: QtiValue | undefined,
): Readonly<Record<string, unknown>> | undefined {
  const file =
    value !== undefined && "base" in value ? value.base?.["file"] : undefined;
  return typeof file === "object" && file !== null
    ? (file as Record<string, unknown>)
    : undefined;
}

/**
 * Of `recorded`, the members `expected` checks: a file states the members
 * that are checked, so a recorded file keeps only those an expected file
 * of a response of single cardinality states.
 */
function checked(
  recorded: QtiValue | undefined,
  expected: QtiValue,
): QtiValue | undefined {
  const file = fileOf(expected);
  const given = fileOf(recorded);
  if (file === undefined || given === undefined) {
    return recorded;
  }
  return {
    base: {
      file: Object.fromEntries(
        Object.keys(file).map((member) => [member, given[member]]),
      ),
    },
  };
}

/** The colours of the picture at `url` at `points`, in its coordinates. */
async function colorsAt(
  url: string,
  points: readonly (readonly [number, number])[],
): Promise<string[]> {
  const picture = new Image();
  picture.src = url;
  await picture.decode();
  const { naturalWidth: width, naturalHeight: height } = picture;
  const context = new OffscreenCanvas(width, height).getContext("2d");
  context?.drawImage(picture, 0, 0);
  return points.map(
    ([x, y]) => context?.getImageData(x, y, 1, 1).data.join(" ") ?? "",
  );
}

/**
 * Expects that `response`, of the drawing interaction bound to `identifier`,
 * is a file that shows every line `fixture` draws there: at each of its
 * points, another colour than the image drawn on has.
 */
async function expectDrawn(
  identifier: string,
  response: QtiValue | undefined,
  { actions = [] }: RenderingFixture,
  { markup = "", base }: Presentation,
): Promise<void> {
  const points = actions.flatMap((action) =>
    action.type === "draw" && action.interaction === identifier
      ? action.points
      : [],
  );
  const image = new DOMParser()
    .parseFromString(markup, "application/xml")
    .querySelector(`[response-identifier="${identifier}"] img`);
  const blank = await colorsAt(
    new URL(image?.getAttribute("src") ?? "", base).href,
    points,
  );
  const { mime, data } = fileOf(response) ?? {};
  const drawn = await colorsAt(
    `data:${String(mime)};base64,${String(data)}`,
    points,
  );
  for (const [index, point] of points.entries()) {
    expect(
      drawn[index],
      `the colour of the file of ${identifier} at ${point.join(" ")}`,
    ).not.toBe(blank[index]);
  }
}

/**
 * How the player shows the element of each relative observation of `fixture`
 * without the fixture's PNP document.
 */
async function shownByDefault(
  fixture: RenderingFixture,
  shown: Presentation,
): Promise<Map<Observation, Appearance>> {
  const observations = fixture.expect.shown ?? [];
  if (!observations.some(isRelative)) {
    return new Map();
  }
  const { page } = await show(fixture, shown, responsesOf(fixture), false);
  try {
    await mediaSettled();
    return defaultAppearances(observations);
  } finally {
    page.remove();
  }
}

/**
 * Pauses the assessment that `player` shows, or returns to it, by its own
 * control, in `modality`.
 */
async function pressOfBreak(
  player: Shown,
  { type }: BreakAction,
  modality: Modality,
): Promise<void> {
  const part = type === "pause" ? "break" : "return";
  const control = findThroughShadowRoots(player.page, `[part="${part}"]`);
  if (control === undefined) {
    throw new Error(`the player shows no control to ${type}`);
  }
  await player.item.readResponses();
  await activate(control, modality);
  await (
    type === "pause" ? player.page.querySelector("provatia-break") : player.item
  )?.updateComplete;
}

/**
 * Performs `action` in `modality` in "Display", the control beside the item: it
 * opens it, chooses the size, or other colours of the text and its background,
 * and closes it.
 */
async function chooseInDisplay(
  { page, item }: Shown,
  action: DisplayAction,
  modality: Modality,
): Promise<void> {
  const sample =
    action.type === "magnify"
      ? `[data-size="${action.size}"]`
      : '[data-colors="yellow-on-blue"]';
  for (const selector of [
    '[part="open"]',
    `label:has(${sample}) input`,
    '[part="close"]',
  ]) {
    const control = await vi.waitFor(
      () => {
        const found = page
          .querySelector("provatia-display")
          ?.shadowRoot?.querySelector(selector);
        if (found?.checkVisibility() !== true) {
          throw new Error(`"Display" shows no ${selector}`);
        }
        return found;
      },
      { timeout: MAX_WAIT_MILLISECONDS },
    );
    await activate(control, modality);
  }
  await item.updateComplete;
}

/**
 * Resolves once the reading aloud that `item` has been asked for ends:
 * something is in `spoken`, and the control offers to read again.
 */
async function readToTheEnd(
  item: HTMLElement,
  spoken: readonly Spoken[],
): Promise<void> {
  await expect.poll(() => spoken.length).toBeGreaterThan(0);
  await expect
    .poll(() =>
      item.shadowRoot?.querySelector('[part="read-aloud"]')?.textContent.trim(),
    )
    .toBe(ENGLISH.strings.readAloud.start);
}

/**
 * Shows what `fixture` gives the player, performs its actions in
 * `modality`, and expects what it expects.
 */
async function run(
  id: string,
  fixture: RenderingFixture,
  modality: Modality,
): Promise<void> {
  const shown = presentation(id, fixture);
  if (fixture.viewportWidth !== undefined) {
    await resizeViewport(fixture.viewportWidth, DEFAULT_VIEWPORT.height);
  }
  await activatePage();
  const defaults = await shownByDefault(fixture, shown);
  const recorded = responsesOf(fixture);
  const player = await show(fixture, shown, recorded, true);
  const { page } = player;
  let isSubmitted = false;
  // An end-attempt interaction's response is the true its submission
  // sets, which the event names.
  page.addEventListener(SubmitItemEvent.type, (event) => {
    isSubmitted = true;
    if (event.interaction !== undefined) {
      recorded.set(event.interaction, { base: { boolean: true } });
    }
  });
  page.addEventListener(ResponseChangedEvent.type, (event) => {
    if (event.value !== undefined) {
      recorded.set(event.identifier, event.value);
    }
  });
  // A media interaction's response is the plays it counts, which it
  // reports as plays.
  page.addEventListener(MediaPlayedEvent.type, (event) => {
    recorded.set(event.identifier, { base: { integer: event.plays } });
  });
  const spoken = recordSpeech();
  try {
    for (const action of fixture.actions ?? []) {
      if (action.type === "pause" || action.type === "return") {
        await pressOfBreak(player, action, modality);
        continue;
      }
      if (action.type === "magnify" || action.type === "recolor") {
        await chooseInDisplay(player, action, modality);
        continue;
      }
      await perform(player.item, action, modality);
      if (action.type === "listen") {
        await readToTheEnd(player.item, spoken);
      }
    }
    const { item } = player;
    // A portable custom interaction reports its response from its frame,
    // which the item renderer reads as it stands; a frame that does not
    // answer leaves the response unreported, which the expectation finds.
    await item.readResponses();
    const declared = cardinalities(shown.markup ?? "");
    for (const [identifier, expected] of Object.entries(
      fixture.expect.responses ?? {},
    )) {
      const cardinality = declared.get(identifier);
      expect(
        comparable(checked(recorded.get(identifier), expected), cardinality),
        `the response ${identifier}`,
      ).toEqual(comparable(expected, cardinality));
    }
    for (const identifier of fixture.expect.drawn ?? []) {
      await expectDrawn(identifier, recorded.get(identifier), fixture, shown);
    }
    if (fixture.expect.submitted !== undefined) {
      expect(isSubmitted, "whether the item is submitted").toBe(
        fixture.expect.submitted,
      );
    }
    const read = () => spoken.map(({ text }) => text).join("\n");
    let from = 0;
    for (const text of fixture.expect.spoken ?? []) {
      // The code of speech loads with the first echo of the typing.
      await expect
        .poll(() => read().slice(from), {
          message: "what is read aloud from there on",
        })
        .toContain(text);
      from = read().indexOf(text, from) + text.length;
    }
    for (const text of fixture.expect.unspoken ?? []) {
      expect(read(), "what is read aloud").not.toContain(text);
    }
    await mediaSettled();
    for (const observation of fixture.expect.shown ?? []) {
      expectShown(item, observation, shown.base, defaults);
    }
    for (const observation of fixture.expect.hidden ?? []) {
      expectHidden(item, observation, shown.base);
    }
  } finally {
    page.remove();
  }
}

// The kernel's stand-in serves the modules of portable custom interactions.
beforeAll(async () => {
  await commands.standIn();
});

for (const { id, fixture } of RENDERING_FIXTURES) {
  if (fixture.actions === undefined) {
    test(`${id}: ${fixture.title}`, async () => {
      await run(id, fixture, "pointer");
    });
  } else {
    for (const modality of modalitiesOf(
      presentation(id, fixture).markup ?? "",
      fixture.actions,
    )) {
      /**
       * player/design-system#Gap match by tapping
       */
      test(`${id} by ${modality}: ${fixture.title}`, async () => {
        await run(id, fixture, modality);
      });
    }
  }
}
