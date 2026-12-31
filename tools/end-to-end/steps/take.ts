/**
 * A candidate's attempt of a reference simulation taken by one hand, from
 * the access code to the end page: every screen met is checked as the hand
 * needs it, the first interaction of each kind is answered, and the rest
 * is gone through as quickly as the test allows.
 */
import { readdirSync, readFileSync } from "node:fs";

import { expect, type Locator, type Page } from "@playwright/test";
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";

import { checkDevice } from "./candidate.ts";
import type { Hand } from "./hands.ts";
import { writeSimulation } from "./written-simulations.ts";

/** The type identifier of the recording interaction. */
const RECORDING = "urn:provatia:interaction:recording";

/**
 * The kinds of interaction the items of the reference simulation of the
 * programme `programme` hold, each as the player's component names it:
 * `choice` for `qti-choice-interaction`, `recording` for the recording
 * interaction.
 */
export function kindsOfPackage(programme: string): ReadonlySet<string> {
  const items = new URL("package/items/", writeSimulation(programme));
  const kinds = new Set<string>();
  for (const name of readdirSync(items)) {
    const item = readFileSync(new URL(name, items), "utf8");
    for (const [, kind = ""] of item.matchAll(
      /<qti-(?!portable-custom)([a-z-]+)-interaction\b/g,
    )) {
      kinds.add(kind);
    }
    if (item.includes(RECORDING)) {
      kinds.add("recording");
    }
  }
  return kinds;
}

/** A step of the candidate, as the screen shown tells it. */
type Step = "entry" | "device check" | "start" | "item" | "check" | "end";

/** What tells each step, in the order they are looked for. */
function steps(page: Page): readonly (readonly [Step, Locator])[] {
  const button = (name: string) =>
    page.getByRole("button", { name, exact: true });
  return [
    ["end", page.getByRole("heading", { level: 1, name: /^Done\./ })],
    ["check", page.locator('provatia-answer-check [part="check"]')],
    ["item", page.locator("provatia-item [part=body]")],
    [
      "device check",
      button("Play the sound")
        .or(button("Yes, I heard it"))
        .or(button("Record")),
    ],
    ["start", button("Start")],
    ["entry", page.getByLabel("Code on your slip")],
  ];
}

/** The step that `page` shows, once it shows one. */
async function stepOf(page: Page): Promise<Step | undefined> {
  let shown: Step | undefined;
  await expect
    .poll(
      async () => {
        shown = undefined;
        for (const [step, tell] of steps(page)) {
          if (shown === undefined && (await tell.first().isVisible())) {
            shown = step;
          }
        }
        return shown;
      },
      { message: "a step of the candidate" },
    )
    .toBeDefined();
  return shown;
}

/**
 * What tells the screen shown from the one before: its step, the name of the
 * question shown, such as "Question 2 of 100", and what the page before an
 * end says. They are read in one query, which does not wait: the screen may
 * move on after it is told, and a wait for what it took away lasts the
 * step's whole timeout.
 */
async function fingerprint(page: Page): Promise<string> {
  const step = await stepOf(page);
  const said = page.locator(
    'provatia-player #item-label, provatia-answer-check [part="check"]',
  );
  return [step, ...(await said.allTextContents())].join("\n");
}

/** Waits until no navigation shown is busy with a move. */
async function settled(page: Page): Promise<void> {
  await expect(page.locator("provatia-navigation[busy]")).toHaveCount(0);
}

/**
 * The milliseconds for which `notice` says that a least time holds the
 * candidate yet, which it rounds up.
 */
async function millisecondsHeld(notice: Locator): Promise<number> {
  const text = await notice.innerText();
  const [, count, unit] = / in (\d+) (second|minute)/.exec(text) ?? [];
  if (count === undefined) {
    throw new Error(`the notice says no time: ${text}`);
  }
  return Number(count) * (unit === "minute" ? 60_000 : 1000);
}

/**
 * Presses `control`, and once more after the time that the player says a
 * least time holds the candidate, and expects another screen.
 */
async function move(page: Page, hand: Hand, control: Locator): Promise<void> {
  const before = await fingerprint(page);
  const moved = async () => (await fingerprint(page)) !== before;
  const held = page.locator('[data-notice="minimum-time"]');
  let pressedAt = -Infinity;
  const press = async () => {
    try {
      await hand.press(control);
      pressedAt = Date.now();
    } catch (error) {
      // A question whose time is up takes its control with it before the
      // press.
      if (!(await moved())) {
        throw error;
      }
    }
    await expect
      .poll(async () => (await moved()) || (await held.isVisible()), {
        message: "another screen, or how long the question holds",
      })
      .toBe(true);
    // A control pressed while the move is under way would take no press.
    await settled(page);
  };
  await press();
  if (!(await moved())) {
    await page.waitForTimeout(await millisecondsHeld(held));
    // It may have moved on by itself meanwhile.
    if (!(await moved())) {
      await press();
    }
  }
  await expect.poll(moved).toBe(true);
  // The player takes no press for as long on a question that comes later than
  // that, or by itself (`docs/player.md`). A press is noted after it is made.
  if (Date.now() - pressedAt > DOUBLE_CLICK_MILLISECONDS / 2) {
    await page.waitForTimeout(DOUBLE_CLICK_MILLISECONDS);
  }
  await hand.expectFocusShown();
}

/** The kinds of interaction of the question shown. */
function kindsShown(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const found = new Set<string>();
    const visit = (root: Document | ShadowRoot) => {
      for (const element of root.querySelectorAll("*")) {
        const kind = /^provatia-(.+)-interaction$/.exec(
          element.tagName.toLowerCase(),
        )?.[1];
        if (kind !== undefined && element.checkVisibility()) {
          found.add(kind);
        }
        if (element.shadowRoot !== null) {
          visit(element.shadowRoot);
        }
      }
    };
    visit(document);
    return [...found];
  });
}

/** The controls of `interaction` that take an activation. */
function enabled(interaction: Locator): Locator {
  return interaction
    .locator('button:not([aria-disabled="true"])')
    .filter({ visible: true });
}

/** Answers `interaction`, of the kind `kind`, by `hand`. */
async function answer(
  page: Page,
  hand: Hand,
  kind: string,
  interaction: Locator,
): Promise<void> {
  switch (kind) {
    case "choice":
    case "hottext": {
      const choice = interaction
        .getByRole("radio")
        .or(interaction.getByRole("checkbox"))
        .first();
      await hand.press(choice, "Space");
      await expect(choice).toBeChecked();
      return;
    }
    case "inline-choice": {
      const list = interaction.getByRole("combobox");
      const word = await list.locator("option").nth(1).textContent();
      await hand.choose(list, word?.trim() ?? "");
      await expect(list).not.toHaveValue("");
      return;
    }
    case "text-entry": {
      const field = interaction.getByRole("textbox").first();
      await hand.type(field, "1");
      await expect(field).toHaveValue(/1$/);
      return;
    }
    case "extended-text": {
      const field = interaction.getByRole("textbox").first();
      const text = "Mars has two moons.";
      await hand.type(field, text);
      await expect(field).toHaveValue(new RegExp(`${text}$`));
      // The controls that keep a written answer in its box.
      const undo = page.getByRole("button", { name: "Undo", exact: true });
      if (await undo.isVisible()) {
        await hand.press(undo);
        await expect(field).not.toHaveValue(new RegExp(`${text}$`));
        await hand.press(
          page.getByRole("button", { name: "Redo", exact: true }),
        );
        await expect(field).toHaveValue(new RegExp(`${text}$`));
      }
      return;
    }
    case "media": {
      const play = interaction.locator("button[data-play]");
      if ((await play.getAttribute("aria-disabled")) !== "true") {
        const plays = await interaction.ariaSnapshot();
        await hand.press(play);
        // A play may start after a delay; one under way pauses.
        await expect.poll(() => interaction.ariaSnapshot()).not.toBe(plays);
      }
      return;
    }
    case "recording": {
      const phase = interaction.locator("[data-phase]");
      await expect(phase).toHaveAttribute(
        "data-phase",
        /^(preparing|recording|recorded)$/,
      );
      return;
    }
    default: {
      // Match, order, and every kind of pressing one thing and another.
      const before = await interaction.ariaSnapshot();
      await hand.press(enabled(interaction).first(), "Space");
      await expect.poll(() => interaction.ariaSnapshot()).not.toBe(before);
    }
  }
}

/** Turns the volume of a recording shown down a step, and up again. */
async function turnVolume(page: Page, hand: Hand): Promise<void> {
  const volume = page.getByRole("slider", { name: /^Volume/ }).first();
  const before = await volume.inputValue();
  await hand.press(volume, "ArrowDown");
  await expect(volume).not.toHaveValue(before);
  await hand.key("ArrowUp");
  await expect(volume).toHaveValue(before);
}

/**
 * Goes on from the question shown: to the next where it is `onward`, and
 * otherwise to the page before the end of the part where the part offers
 * it, from the list of questions or from the moves.
 */
async function goOn(page: Page, hand: Hand, onward: boolean): Promise<void> {
  const navigation = page.locator("provatia-navigation");
  const next = navigation.locator('[part="next"]');
  const place = navigation.locator('[part="place"]');
  const end = navigation.locator('[part="check"], [part="end-test"]').first();
  if (onward && (await next.isVisible())) {
    await move(page, hand, next);
  } else if (await place.isVisible()) {
    await hand.press(place);
    await hand.checkScreen(true);
    await move(page, hand, page.locator('provatia-progress [part="check"]'));
  } else if (await end.isVisible()) {
    await move(page, hand, end);
  } else {
    await move(page, hand, next);
  }
}

/** The controls of the page before the end, in the order the walk takes them. */
const WAYS_ON = ["go-on", "end-test-part", "to-end-test-part", "end-test"];

/**
 * Takes the attempt whose access code is `accessCode`, by `hand` on `page`,
 * from the entry page to the end page, and returns the kinds of interaction
 * answered. Once each kind of `wanted` is answered, each part is ended from
 * the question it is at.
 */
export async function take(
  page: Page,
  hand: Hand,
  accessCode: string,
  wanted: ReadonlySet<string>,
): Promise<ReadonlySet<string>> {
  const answered = new Set<string>();
  let isVolumeTurned = false;
  await page.goto("/candidate/");
  for (;;) {
    const step = await stepOf(page);
    await hand.checkScreen();
    switch (step) {
      case "end":
        await hand.expectFocusShown();
        return answered;
      case "entry":
        await hand.type(page.getByLabel("Code on your slip"), accessCode);
        await expect(page.getByLabel("Code on your slip")).toBeHidden();
        break;
      case "device check":
        await checkDevice(page, (control) => hand.press(control));
        break;
      case "start":
        await move(
          page,
          hand,
          page.getByRole("button", { name: "Start", exact: true }),
        );
        break;
      case "check": {
        const check = page.locator("provatia-answer-check");
        const ways = WAYS_ON.map((part) => check.locator(`[part="${part}"]`));
        const way = await (async () => {
          for (const control of ways) {
            if (await control.isVisible()) {
              return control;
            }
          }
          return undefined;
        })();
        if (way !== undefined) {
          await move(page, hand, way);
        } else if (await check.locator('[part="check"]').isVisible()) {
          throw new Error("The page before the end offers no way on");
        }
        // Otherwise the question's time ran out while the page was checked,
        // and took the page with it: the next round finds the screen shown.
        break;
      }
      case "item": {
        for (const kind of await kindsShown(page)) {
          if (!answered.has(kind)) {
            await answer(
              page,
              hand,
              kind,
              page
                .locator(`provatia-${kind}-interaction`)
                .filter({ visible: true })
                .first(),
            );
            answered.add(kind);
          }
        }
        const volume = page.getByRole("slider", { name: /^Volume/ });
        if (
          hand.by === "keyboard" &&
          !isVolumeTurned &&
          (await volume.first().isVisible())
        ) {
          await turnVolume(page, hand);
          isVolumeTurned = true;
        }
        await goOn(
          page,
          hand,
          [...wanted].some((kind) => !answered.has(kind)),
        );
        break;
      }
    }
  }
}
