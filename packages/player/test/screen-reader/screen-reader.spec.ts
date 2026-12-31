import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { voiceOverTest as test } from "@guidepup/playwright";
import { expect, type Page } from "@playwright/test";
import { expectSpoken } from "@provatia/browser-testing/voice-over";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { SAMPLE } from "@provatia/kernel-testing/test-packages";
import { openHostPage } from "@provatia/player-testing/host-page";
import { sampleItemReferences } from "@provatia/player-testing/sample-test";
import { ENGLISH } from "@provatia/player-components/locales";

import type { ProvatiaItem } from "../../src/index.ts";

/** The directory of the rendering fixtures, which the item page shows. */
const FIXTURES = new URL(
  "../../../../conformance/fixtures/rendering/",
  import.meta.url,
);

/**
 * What VoiceOver says first of the control that leaves an item backwards,
 * which Tab reaches after its last control.
 */
const BACK = new RegExp(`^${ENGLISH.strings.navigation.previous} button`);

/** What it says first of the control that Tab reaches after an answer. */
const CLEAR = new RegExp(`^${ENGLISH.strings.answer.clear} button`);

/** The item references of the sample test, in its order. */
const SAMPLE_ITEMS = sampleItemReferences(
  readFileSync(
    new URL("../../../../content/sample/test.xml", import.meta.url),
    "utf8",
  ),
);

/** A key a candidate presses with VoiceOver running. */
interface Press {
  /** The key as Guidepup names it, or the character it types. */
  readonly key: string;
  /**
   * What VoiceOver says after the key; none after a key that gives a
   * response, when VoiceOver says the save indicator's status and the
   * control's own phrase in an order that differs between runs, and the
   * keys after it reach the control again to read its new state.
   */
  readonly spoken?: RegExp;
  /**
   * Whether all VoiceOver says until it falls silent is read, rather than
   * its first phrase, as after a key without `spoken`, so that none of it
   * is left to be said after the next key.
   */
  readonly untilSilent?: true;
}

/**
 * The keys a candidate presses on each item of the sample test, from the
 * start of the item, to reach its interaction's controls and give a
 * response, by the key of the item reference, and the phrase VoiceOver
 * says after each, as it words them on macOS 27 with Guidepup's
 * preferences: a control's name, its state, and its role, with the state
 * first where a key changed it; a radio button's or a checkbox's place in
 * its set as "1 of 4"; and a field's value before its name.
 */
const PRESSES: Readonly<Record<string, readonly Press[]>> = {
  CHOICE: [
    {
      key: "Tab",
      spoken:
        /^Jupiter 1 of 4 unchecked checkbox Which two of these planets are gas giants\? group/,
    },
    { key: "Space" },
    { key: "Tab", spoken: /^Mars 2 of 4 unchecked checkbox/ },
    { key: "Shift+Tab", spoken: /^Jupiter 1 of 4 checked checkbox/ },
  ],
  ORDER: [
    {
      key: "Tab",
      spoken:
        /^Up Earth dimmed button list Arrange the planets by their distance from the Sun, nearest first\. 3 items/,
    },
    { key: "Tab", spoken: /^Down Earth button/ },
    { key: "Space" },
    { key: "Shift+Tab", spoken: /^Up Earth button/ },
    { key: "Shift+Tab", spoken: /^Down Mars button/ },
  ],
  ASSOCIATE: [
    {
      key: "Tab",
      spoken:
        /^Mars toggle button Pair each planet with one of its moons\. group/,
    },
    { key: "Space", spoken: /^selected Mars toggle button/ },
    { key: "Tab", spoken: /^Phobos toggle button/ },
    { key: "Space" },
    { key: "Tab", spoken: /^Jupiter toggle button/ },
    { key: "Tab", spoken: /^Io toggle button/ },
    {
      key: "Tab",
      spoken: /^Remove Mars with Phobos button list Pairs 1 item/,
    },
  ],
  MATCH: [
    // A radio button, as a mission takes one body.
    { key: "Tab", spoken: /^Mars radio button, 1 of 3 Mariner 4 radio group/ },
    { key: "Space", spoken: /^selected Mars radio button, 1 of 3/ },
    { key: "Tab", spoken: /^Mars dimmed toggle button Luna 2 group/ },
    { key: "Shift+Tab", spoken: /^Mars selected radio button, 1 of 3/ },
  ],
  GAP_MATCH: [
    { key: "Tab", spoken: /^Deimos toggle button Choices group/ },
    { key: "Space", spoken: /^selected Deimos toggle button/ },
    { key: "Tab", spoken: /^Phobos toggle button/ },
    { key: "Tab", spoken: /^Titan toggle button/ },
    {
      key: "Tab",
      spoken: /^Answer 1 of \d Empty gap button Complete the sentence\. group/,
    },
    { key: "Space" },
    { key: "Tab", spoken: /^Answer 2 of \d Empty gap button/ },
    { key: "Shift+Tab", spoken: /^Answer 1 of \d Deimos button/ },
  ],
  INLINE_CHOICE: [
    {
      key: "Tab",
      spoken: /^Choose an answer Answer menu pop up collapsed button/,
    },
    // The browser opens the list as a menu of macOS, which VoiceOver
    // announces with its first option selected in one of two wordings,
    // the one it takes differing between runs.
    {
      key: "ArrowDown",
      spoken:
        /^(?:menu 4 items ✓ Choose an answer|Choose an answer selected menu item \(1 of 4\))/,
      untilSilent: true,
    },
    { key: "ArrowDown", spoken: /^one moon/, untilSilent: true },
    { key: "Enter" },
    { key: "Tab", spoken: BACK },
    {
      key: "Shift+Tab",
      spoken: /^one moon Answer menu pop up collapsed button/,
    },
  ],
  TEXT_ENTRY: [
    { key: "Tab", spoken: /^Answer A year on Mars lasts edit text/ },
    { key: "0" },
    { key: "Tab", spoken: BACK },
    {
      key: "Shift+Tab",
      spoken: /^0 contents selected Answer A year on Mars lasts edit text/,
    },
  ],
  EXTENDED_TEXT: [
    { key: "Tab", spoken: /^Explain why Mars looks red\. text entry area/ },
    { key: "R" },
    { key: "Tab", spoken: BACK },
    {
      key: "Shift+Tab",
      spoken: /^Explain why Mars looks red\. text entry area R/,
    },
  ],
  HOTTEXT: [
    {
      key: "Tab",
      spoken:
        /^orbit of the radio button, 1 of 3 Select the word for the path Mars takes around the Sun\. radio group/,
    },
    { key: "Space" },
    { key: "Tab", spoken: CLEAR },
    {
      key: "Shift+Tab",
      spoken: /^orbit of the selected radio button, 1 of 3/,
    },
  ],
  HOTSPOT: [
    {
      key: "Tab",
      spoken: /^Mercury radio button, 1 of 3 Select Mars\. radio group/,
    },
    { key: "ArrowDown" },
    { key: "Tab", spoken: CLEAR },
    { key: "Shift+Tab", spoken: /^Earth selected radio button, 2 of 3/ },
  ],
  SELECT_POINT: [
    {
      key: "Tab",
      spoken:
        /^A map of a region of Mars with two craters and a valley application/,
    },
    { key: "Enter" },
    { key: "Tab", spoken: /^Remove Point ?200, 150 button list 1 item/ },
  ],
  GRAPHIC_ORDER: [
    {
      key: "Tab",
      spoken:
        /^Mercury toggle button Order the planets from the largest to the smallest\. group/,
    },
    { key: "Space" },
    { key: "Tab", spoken: /^Earth toggle button/ },
    { key: "Shift+Tab", spoken: /^1 Mercury selected toggle button/ },
  ],
  GRAPHIC_ASSOCIATE: [
    {
      key: "Tab",
      spoken:
        /^Mercury toggle button Connect the planets nearest to and farthest from the Sun\. group/,
    },
    { key: "Space", spoken: /^selected Mercury toggle button/ },
    { key: "Tab", spoken: /^Earth toggle button/ },
    { key: "Tab", spoken: /^Mars toggle button/ },
    { key: "Space" },
    {
      key: "Tab",
      spoken: /^Remove Mercury with Mars button list Pairs 1 item/,
    },
  ],
  GRAPHIC_GAP_MATCH: [
    { key: "Tab", spoken: /^A planet with rings toggle button Choices group/ },
    { key: "Space", spoken: /^selected A planet with rings toggle button/ },
    { key: "Tab", spoken: /^A blue planet with one moon toggle button/ },
    {
      key: "Tab",
      spoken:
        /^Mercury button Place the ringed planet on the blue planet\. group/,
    },
    { key: "Tab", spoken: /^Earth button/ },
    { key: "Space" },
    { key: "Tab", spoken: /^Mars button/ },
    { key: "Shift+Tab", spoken: /^Earth A planet with rings button/ },
  ],
  POSITION_OBJECT: [
    {
      key: "Tab",
      spoken:
        /^A plain on Mars with a marked landing site at its centre application/,
    },
    { key: "Enter" },
    { key: "Tab", spoken: /^Remove Point ?200, 150 button list 1 item/ },
  ],
  SLIDER: [
    {
      key: "Tab",
      spoken: new RegExp(
        `^${ENGLISH.strings.answer.none} How many moons larger than 1,000 km across orbit Saturn\\? slider`,
      ),
    },
    { key: "ArrowRight" },
    { key: "Tab", spoken: CLEAR },
    {
      key: "Shift+Tab",
      spoken:
        /^1 How many moons larger than 1,000 km across orbit Saturn\? slider/,
    },
  ],
  DRAWING: [
    { key: "Tab", spoken: /^A blank canvas application/ },
    { key: "Space" },
    { key: "Tab", spoken: /^End the line button/ },
  ],
  UPLOAD: [
    {
      key: "Tab",
      spoken:
        /^Choose a file Upload your report on the moons of Mars as a PDF\. button/,
    },
  ],
  MEDIA: [
    {
      key: "Tab",
      spoken: /^Play Listen to the tone, which you may play twice\. button/,
    },
    // A play of the item's only interaction answers it (INT-100).
    { key: "Space" },
    { key: "Tab", spoken: /^100% Volume slider/ },
    {
      key: "Shift+Tab",
      spoken: /^Play Listen to the tone, which you may play twice\. button/,
    },
  ],
  END_ATTEMPT: [
    {
      key: "Tab",
      spoken:
        /^Venus radio button, 1 of 2 Which planet is known as the red planet\? radio group/,
    },
    { key: "Tab", spoken: /^Hint button/ },
  ],
  PORTABLE_CUSTOM: [
    { key: "Tab", spoken: /^Number of moons edit text/ },
    { key: "2" },
    { key: "Tab", spoken: BACK },
    {
      key: "Shift+Tab",
      spoken: /^2 contents selected Number of moons edit text/,
    },
  ],
};

/**
 * Resolves once the player shows the item of the reference `key` with
 * its interactions rendered.
 */
async function shown(page: Page, key: string): Promise<void> {
  const item = page.locator("provatia-item");
  await expect
    .poll(() => item.evaluate((element: ProvatiaItem) => element.itemKey))
    .toBe(key);
  await page
    .locator("provatia-item [data-response-identifier]")
    .first()
    .waitFor();
  await item.evaluate(async (element: ProvatiaItem) => {
    await element.updateComplete;
  });
}

/**
 * player/accessibility#Choice reached by a screen reader user
 * player/accessibility#Pair reached by a screen reader user
 */
test("VoiceOver says the name, state, and role of each control of every interaction of the sample test that the keyboard reaches, a choice's place in its set, and the state a response given with the keyboard leaves it in", async ({
  page,
  voiceOver,
}) => {
  const { candidateSessionToken } = await startAttemptOf(SAMPLE);
  await openHostPage(page, candidateSessionToken);
  await shown(page, SAMPLE_ITEMS[0]?.key ?? "");
  await voiceOver.navigateToWebContent();
  for (const [index, { key }] of SAMPLE_ITEMS.entries()) {
    const presses = PRESSES[key];
    if (presses === undefined) {
      throw new Error(`no keys are given for the sample item ${key}`);
    }
    if (index > 0) {
      await page.locator('[part="next"]').click();
      await shown(page, key);
    }
    await page.locator('[part="item"]').focus();
    await expectSpoken(
      `${String(index + 1)} of ${String(SAMPLE_ITEMS.length)}`,
    );
    const spoken: string[] = [];
    for (const { key: pressed, spoken: phrase, untilSilent } of presses) {
      await voiceOver.press(pressed, {
        capture: phrase === undefined || untilSilent === true || "initial",
      });
      spoken.push(await voiceOver.lastSpokenPhrase());
    }
    expect
      .soft(spoken, key)
      .toEqual(
        presses.map(({ spoken: phrase }) =>
          phrase === undefined
            ? expect.any(String)
            : expect.stringMatching(phrase),
        ),
      );
  }
});

/** player/accessibility#Alternative text and labels from content */
test("VoiceOver names an item's image by its alternative text and a choice by its aria-label", async ({
  page,
  voiceOver,
}) => {
  // The item page, and the files of the fixture it shows, from the origin
  // of the host page, whose server serves the bundle.
  await page.route(
    (url) => url.pathname === "/item",
    (route) =>
      route.fulfill({
        path: fileURLToPath(new URL("item-page.html", import.meta.url)),
      }),
  );
  await page.route(
    (url) => url.pathname.startsWith("/fixtures/"),
    (route) =>
      route.fulfill({
        path: fileURLToPath(
          new URL(
            new URL(route.request().url()).pathname.slice("/fixtures/".length),
            FIXTURES,
          ),
        ),
      }),
  );
  await page.goto(
    "/item?base=/fixtures/alternative-text/image-and-choice-label/",
  );
  await page.locator("provatia-choice-interaction input").first().waitFor();
  await voiceOver.navigateToWebContent();
  const spoken = [await voiceOver.itemText()];
  for (let step = 0; step < 6; step += 1) {
    await voiceOver.next({ capture: true });
    spoken.push(await voiceOver.lastSpokenPhrase());
  }
  // Between an image's name and "image" the browser puts a hint of its own
  // where it finds the name too short.
  expect(spoken).toEqual(
    expect.arrayContaining([
      expect.stringMatching(/^Mars\. .*image$/),
      expect.stringMatching(/^Red planet radio button, 2 of 2/),
    ]),
  );
});
