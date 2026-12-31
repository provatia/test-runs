import { asRecorded } from "./recorded.ts";
import { nextEvent } from "@provatia/browser-testing/events";
import {
  allThroughShadowRoots,
  focusedElement,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import {
  attemptResult,
  startAttemptOf,
} from "@provatia/kernel-testing/management";
import { SAMPLE } from "@provatia/kernel-testing/test-packages";
import { perform } from "@provatia/player-testing/actions";
import type { ItemAction } from "@provatia/player-testing/fixture-actions";
import { activate, MAX_TAB_PRESSES } from "@provatia/player-testing/modalities";
import { sampleItemReferences } from "@provatia/player-testing/sample-test";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import SAMPLE_TEST from "../../../../content/sample/test.xml?raw";
import {
  AttemptCompletedEvent,
  PositionChangedEvent,
  ProvatiaItem,
} from "../../src/index.ts";
import { placePlayer } from "./placed-player.ts";

/** What a rendering fixture holds of the candidate's actions on its item. */
interface FixtureActions {
  readonly actions: readonly ItemAction[];
  readonly expect: { readonly responses: Readonly<Record<string, unknown>> };
}

/** The rendering fixtures, by the path of their file. */
const FIXTURES = import.meta.glob<FixtureActions>(
  "../../../../conformance/fixtures/rendering/*/*/fixture.json",
  { eager: true, import: "default" },
);

/**
 * The items of the sample test, in its order, each by the key of its item
 * reference, with the candidate's actions of the rendering fixture its
 * item is made after, at the fixture's path below `items/`, and the
 * responses they give.
 */
const SAMPLE_ITEMS = sampleItemReferences(SAMPLE_TEST).map(
  ({ key, fixture }) => {
    const found =
      FIXTURES[
        `../../../../conformance/fixtures/rendering/${fixture}/fixture.json`
      ];
    if (found === undefined) {
      throw new Error(`the sample item ${key} names no fixture ${fixture}`);
    }
    return { key, actions: found.actions, responses: found.expect.responses };
  },
);

/** The control of the player that `part` names, once it is shown. */
async function control(
  player: HTMLElement,
  part: string,
): Promise<HTMLElement> {
  return whenShown(player, `[part="${part}"]`);
}

/**
 * Resolves once the navigation of `player` is no longer busy with an
 * operation, such as the submission an end-attempt interaction asks for,
 * and takes a move.
 */
async function settled(player: HTMLElement): Promise<void> {
  const navigation = await whenShown(player, "provatia-navigation");
  await expect.poll(() => navigation.hasAttribute("busy")).toBe(false);
}

/**
 * Resolves once `item` and every component it shows have rendered: each
 * renders once its update completes.
 */
async function rendered(item: ProvatiaItem): Promise<void> {
  await item.updateComplete;
  await Promise.all(
    allThroughShadowRoots(item, "*")
      .filter((element) => element.localName.startsWith("provatia-"))
      .map(
        (element) =>
          (element as HTMLElement & { updateComplete: Promise<boolean> })
            .updateComplete,
      ),
  );
}

/**
 * Makes the move of the navigation control `part` of `player` with the
 * keyboard, once the navigation takes a move, and resolves to the key of
 * the item moved to.
 */
async function move(player: HTMLElement, part: string): Promise<string> {
  await settled(player);
  const moved = nextEvent<PositionChangedEvent>(
    player,
    PositionChangedEvent.type,
  );
  await activate(await control(player, part), "keyboard");
  return (await moved).position;
}

/** Whether `element` is `ancestor` or lies inside it, through shadow roots. */
function isWithin(element: Element, ancestor: Element): boolean {
  for (
    let at: Node | null = element;
    at !== null;
    at = at instanceof ShadowRoot ? at.host : at.parentNode
  ) {
    if (at === ancestor) {
      return true;
    }
  }
  return false;
}

/**
 * The elements of the flat tree of `root`, in its order: each shadow root
 * in place of its host's children, and the nodes assigned to a slot in the
 * slot's place. The HTML Standard's sequential focus navigation follows
 * this order where no element sets a positive `tabindex`, and the reading
 * order of assistive technology follows it too.
 */
function flatTreeOrder(root: Element): Element[] {
  const order: Element[] = [];
  const visit = (node: Node): void => {
    if (node instanceof Element) {
      order.push(node);
    }
    const assigned =
      node instanceof HTMLSlotElement ? node.assignedNodes() : [];
    const children =
      assigned.length > 0
        ? assigned
        : node instanceof Element && node.shadowRoot !== null
          ? node.shadowRoot.childNodes
          : node.childNodes;
    for (const child of children) {
      visit(child);
    }
  };
  visit(root);
  return order;
}

/**
 * The controls of `item` that Tab reaches from the start of the player's
 * item region, `region`, in the order it reaches them, each once however
 * many presses it takes inside it, as within the controls of a video or the
 * frame of a portable custom interaction.
 */
async function tabOrder(
  region: HTMLElement,
  item: ProvatiaItem,
): Promise<Element[]> {
  region.focus();
  const reached: Element[] = [];
  for (let presses = 0; presses < MAX_TAB_PRESSES; presses += 1) {
    await userEvent.tab();
    const focused = focusedElement();
    if (focused === null || !isWithin(focused, item)) {
      return reached;
    }
    if (reached.at(-1) !== focused) {
      reached.push(focused);
    }
  }
  throw new Error("the keyboard does not leave the item");
}

/**
 * Checks that Tab meets the controls of `item` in the order of its flat
 * tree, each once, and a control of each of its interactions among them,
 * as WCAG 2.2 success criterion 2.4.3 asks of the order of focus.
 */
async function checkFocusOrder(
  region: HTMLElement,
  item: ProvatiaItem,
): Promise<void> {
  const reached = await tabOrder(region, item);
  const order = flatTreeOrder(item);
  const places = reached.map((control) => order.indexOf(control));
  expect(places.every((place) => place >= 0)).toBe(true);
  expect(places).toEqual(
    [...new Set(places)].sort((one, other) => one - other),
  );
  for (const interaction of allThroughShadowRoots(
    item,
    "[data-response-identifier]",
  )) {
    expect(
      reached.some((control) => isWithin(control, interaction)),
      `the keyboard reaches a control of ${interaction.localName}`,
    ).toBe(true);
  }
}

/** player/accessibility#Keyboard-only candidate */
test("a candidate answers every interaction of the sample test, meeting each item's controls in their order, moves back and on, and ends the test with the keyboard alone, and the kernel holds every response", async () => {
  const { attempt, candidateSessionToken } = await startAttemptOf(SAMPLE);
  const player = placePlayer(candidateSessionToken);
  expect(SAMPLE_ITEMS).toHaveLength(21);
  const region = await control(player, "item");
  for (const [index, { key, actions }] of SAMPLE_ITEMS.entries()) {
    if (index === 1) {
      // The test part's navigation is nonlinear, so the candidate may go
      // back to the item answered before and on again.
      expect(await move(player, "next")).toBe(key);
      expect(await move(player, "previous")).toBe(SAMPLE_ITEMS[0]?.key);
    }
    if (index > 0) {
      expect(await move(player, "next")).toBe(key);
    }
    const item = await whenShown(player, "provatia-item");
    if (!(item instanceof ProvatiaItem)) {
      throw new Error("the player shows no item");
    }
    await whenShown(item, "[data-response-identifier]");
    await rendered(item);
    await checkFocusOrder(region, item);
    for (const action of actions) {
      await perform(item, action, "keyboard");
    }
  }
  await settled(player);
  const completed = nextEvent(player, AttemptCompletedEvent.type);
  await activate(await whenShown(player, 'button[part="check"]'), "keyboard");
  const page = await whenShown(player, "provatia-answer-check");
  await expect.poll(() => page.checkVisibility()).toBe(true);
  await activate(await whenShown(page, '[part="end-test"]'), "keyboard");
  await completed;
  // Two of the 16 fixtures with an answer do not give the right one.
  expect(await attemptResult(attempt)).toMatchObject({
    test_outcomes: { SCORE: { base: { float: 14 } } },
    items: SAMPLE_ITEMS.map(({ key, responses }) => ({
      key,
      responses: asRecorded(responses),
    })),
  });
});
