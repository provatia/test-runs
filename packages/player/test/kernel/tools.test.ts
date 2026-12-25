import { nextEvent } from "@provatia/browser-testing/events";
import { whenShown } from "@provatia/browser-testing/shadow-roots";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import {
  COMPANION_TOOLS,
  PLANETS,
  type TestPackage,
} from "@provatia/kernel-testing/test-packages";
import { jsonResponse } from "@provatia/kernel-testing/responses";
import type { AnnouncedTool } from "@provatia/player-components";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import {
  PositionChangedEvent,
  type ProvatiaPlayer,
  ToolAnnouncedEvent,
  ToolRenewedEvent,
  ToolWithdrawnEvent,
} from "../../src/index.ts";
import { interceptRequests, openPlayer } from "./placed-player.ts";

/** The tools the item `ORBIT` declares, by name with the calculator's type. */
const ORBIT_TOOLS = [
  ["calculator", "scientific"],
  ["digital-material", undefined],
];

/** A tool by its name and the calculator's type. */
type Named = readonly [string, string | undefined];

/**
 * A player of an attempt of the test of `testPackage`, whose candidate's PNP
 * document holds `supports`, or who has none, and the tools it announces and
 * withdraws as it does, each by name with the calculator's type.
 */
async function placeAnnouncing(
  testPackage: TestPackage,
  supports?: string,
): Promise<{
  player: ProvatiaPlayer;
  announced: Named[];
  withdrawn: Named[];
}> {
  const player = await openPlayer(testPackage, {
    pnpDocument: supports && pnpDocument(supports),
  });
  const announced: Named[] = [];
  const withdrawn: Named[] = [];
  const named = (tool: AnnouncedTool): Named => [
    tool.name,
    tool.calculatorType,
  ];
  player.addEventListener(ToolAnnouncedEvent.type, (event) => {
    announced.push(named(event.tool));
  });
  player.addEventListener(ToolWithdrawnEvent.type, (event) => {
    withdrawn.push(named(event.tool));
  });
  return { player, announced, withdrawn };
}

/** Moves `player` to the next item with its control, once the move is made. */
async function moveNext(player: ProvatiaPlayer): Promise<void> {
  const next = await whenShown(player, '[part="next"]');
  const moved = nextEvent(player, PositionChangedEvent.type);
  next.click();
  await moved;
}

/** player/accessibility#Scientific calculator declared by an item */
test("a calculator the item's companion materials declare is announced, and the host's element for it is shown beside the toolbar", async () => {
  const { player, announced } = await placeAnnouncing(COMPANION_TOOLS);
  await whenShown(player, "[data-choice-identifier]");
  expect(announced).toEqual(ORBIT_TOOLS);
  const calculator = document.createElement("button");
  calculator.slot = "tool-calculator";
  calculator.textContent = "Calculator";
  player.append(calculator);
  await expect.poll(() => calculator.checkVisibility()).toBe(true);
  expect(calculator.assignedSlot?.name).toBe("tool-calculator");
  // A tool keeps its own keys, outside the toolbar's arrow keys.
  expect(calculator.assignedSlot?.closest("provatia-toolbar")).toBeNull();
  expect(
    player.shadowRoot
      ?.querySelector('[part="toolbar"]')
      ?.hasAttribute("hidden"),
  ).toBe(false);
});

/** player/accessibility#Calculator from the PNP document */
test("a calculator the PNP document activates is announced with its type when the attempt loads", async () => {
  const { player, announced } = await placeAnnouncing(
    PLANETS,
    '<calculator-on-screen calculator-type="scientific"/><activate-at-initialization-set><calculator-on-screen/></activate-at-initialization-set>',
  );
  await whenShown(player, "[data-choice-identifier]");
  expect(announced).toEqual([["calculator", "scientific"]]);
});

/** player/accessibility#Note-taking supplied by the player */
test("note-taking the PNP document activates is announced to no host, and a note is written on a highlight at the first item", async () => {
  const { player, announced } = await placeAnnouncing(
    PLANETS,
    "<note-taking-on-screen/><activate-at-initialization-set><note-taking-on-screen/></activate-at-initialization-set>",
  );
  await whenShown(player, "[data-choice-identifier]");
  const item = player.shadowRoot?.querySelector("provatia-item");
  const highlight = [
    ...(player.shadowRoot?.querySelectorAll<HTMLButtonElement>(
      "provatia-toolbar button",
    ) ?? []),
  ].find((button) => button.textContent.trim() === "Highlight");
  if (item == null || highlight === undefined) {
    throw new Error("the player shows no item or no control to highlight");
  }
  expect(item.supports.names.has("note-taking-on-screen")).toBe(true);
  highlight.click();
  await expect
    .poll(() => item.shadowRoot?.querySelector(".layout")?.getAttribute("role"))
    .toBe("application");
  await userEvent.keyboard("{ArrowRight}{Enter}");
  const control = await whenShown(
    item,
    '[role="button"][data-provatia-highlight]',
  );
  control.click();
  const note = await whenShown(item, "#highlight-note");
  expect(note.localName).toBe("textarea");
  expect(announced).toEqual([]);
});

/** player/accessibility#Tools of an attempt that is closed */
test("a tool is withdrawn once the player is no longer given its attempt", async () => {
  const { player, announced, withdrawn } = await placeAnnouncing(
    PLANETS,
    '<calculator-on-screen calculator-type="scientific"/><activate-at-initialization-set><calculator-on-screen/></activate-at-initialization-set>',
  );
  await whenShown(player, "[data-choice-identifier]");
  player.token = undefined;
  await player.updateComplete;
  expect(withdrawn).toEqual(announced);
  expect(withdrawn).toEqual([["calculator", "scientific"]]);
});

/** player/accessibility#Companion material withdrawn */
test("a calculator the item left declared is withdrawn when the next item declares none, and its slot shows nothing", async () => {
  const { player, announced, withdrawn } =
    await placeAnnouncing(COMPANION_TOOLS);
  await whenShown(player, "[data-choice-identifier]");
  const calculator = document.createElement("button");
  calculator.slot = "tool-calculator";
  calculator.textContent = "Calculator";
  player.append(calculator);
  await expect.poll(() => calculator.checkVisibility()).toBe(true);
  await moveNext(player);
  expect(announced).toEqual(ORBIT_TOOLS);
  expect(withdrawn).toEqual(ORBIT_TOOLS);
  await expect.poll(() => calculator.assignedSlot).toBeNull();
  expect(calculator.checkVisibility()).toBe(false);
});

/** player/accessibility#Asset URLs of a companion material renewed */
test("a digital material whose grant is renewed stays announced, and the host is given its new URL", async () => {
  // The item's asset URLs are valid for 2 s, so the player retrieves it
  // again after 1 s, and each retrieval carries a grant of its own.
  let retrievals = 0;
  interceptRequests(
    ({ method, url }) => method === "GET" && url.endsWith("/item"),
    async (send) => {
      const view = (await (await send()).json()) as {
        markup: string;
        asset_urls_valid_seconds: number;
      };
      retrievals += 1;
      return jsonResponse({
        ...view,
        markup: view.markup.replaceAll(
          /\/v1\/assets\/([^/]+)\//g,
          `/v1/assets/$1-${String(retrievals)}/`,
        ),
        asset_urls_valid_seconds: 2,
      });
    },
  );
  const { player, announced, withdrawn } =
    await placeAnnouncing(COMPANION_TOOLS);
  const renewed = nextEvent<ToolRenewedEvent>(player, ToolRenewedEvent.type);
  const choice = await whenShown(player, "[data-choice-identifier]");
  const { tool } = await renewed;
  await player.updateComplete;
  expect(choice.isConnected).toBe(true);
  expect(tool.name).toBe("digital-material");
  expect(tool.materials).toEqual([
    expect.stringMatching(
      /\/v1\/assets\/[^/]+-2\/rot_[0-9a-z]+\/materials\/periods\.txt/,
    ),
  ]);
  expect(announced).toEqual(ORBIT_TOOLS);
  expect(withdrawn).toEqual([]);
});

/** player/accessibility#No tool supplied by the host */
test("an item whose calculator the host supplies nothing for is shown without one", async () => {
  const { player, announced } = await placeAnnouncing(COMPANION_TOOLS);
  await whenShown(player, "[data-choice-identifier]");
  expect(announced).toEqual(ORBIT_TOOLS);
  expect(
    player.shadowRoot
      ?.querySelector<HTMLSlotElement>('slot[name="tool-calculator"]')
      ?.assignedElements(),
  ).toEqual([]);
  expect(
    [
      ...(player.shadowRoot?.querySelectorAll(
        "provatia-toolbar > :not(slot)",
      ) ?? []),
    ].map((control) => control.textContent.trim()),
  ).toEqual(["Highlight"]);
});
