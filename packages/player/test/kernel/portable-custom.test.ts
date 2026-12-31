/**
 * Portable custom interactions in the player, against a kernel: the test
 * of `content/portable/`, whose interactions run the first test module,
 * which reports each call it receives, and the test of the player guide's
 * example, `content/moons/`.
 */
import {
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import type { ItemKey, ItemView, SaveId } from "@provatia/kernel-client";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { jsonResponse } from "@provatia/kernel-testing/responses";
import {
  MOONS,
  PORTABLE,
  PORTABLE_LINEAR,
  PORTABLE_SIMULTANEOUS,
} from "@provatia/kernel-testing/test-packages";
import type { ProvatiaItem } from "@provatia/player-components";
import {
  type Report,
  reportCount,
  reportsUntil,
} from "@provatia/player-testing/api-reports";
import { beforeAll, expect, onTestFinished, test } from "vitest";
import { commands, page, userEvent } from "vitest/browser";

import "../../src/index.ts";
import type { ProvatiaPlayer } from "../../src/index.ts";
import {
  candidateClient,
  chooseDisplay,
  interceptRequests,
  isForItem,
  openPlayer,
  placePlayer,
  recordRequests,
} from "./placed-player.ts";

/** The frame of the portable custom interaction `player` shows, to act in. */
async function frameOf(player: ProvatiaPlayer) {
  const frame = await whenShown(player, "iframe");
  return page.frameLocator(page.elementLocator(frame));
}

/** The item a candidate of `candidateSessionToken` is at, as the kernel gives it. */
async function currentItem(candidateSessionToken: string): Promise<ItemView> {
  return (await candidateClient(candidateSessionToken)).item();
}

/**
 * Waits until the kernel records `value` for the response `RESPONSE` of
 * the item a candidate of `candidateSessionToken` is at.
 */
async function recorded(
  candidateSessionToken: string,
  value: unknown,
): Promise<void> {
  await expect
    .poll(
      async () =>
        (await currentItem(candidateSessionToken)).responses[
          "RESPONSE" as never
        ],
    )
    .toEqual(value);
}

/**
 * The member `member` of the state the first test module was last
 * constructed with among `reports`, as its state holds it: `text`, the
 * field's text, unless another is named.
 */
function constructedText(
  reports: readonly Report[],
  member: "text" | "note" = "text",
): unknown {
  const state = reports.findLast((report) => report.method === "getInstance")
    ?.received?.["state"];
  return typeof state === "string"
    ? (JSON.parse(state) as Record<string, unknown>)[member]
    : undefined;
}

/**
 * The note of the state the kernel records for the first portable custom
 * interaction of `view`, empty where it records none.
 */
function noteOf(view: ItemView): string {
  const state = view.portable_custom_interactions[0]?.state;
  return state === undefined
    ? ""
    : (JSON.parse(state) as { note: string }).note;
}

beforeAll(async () => {
  await commands.recordApiReports();
});

/**
 * player/portable-custom-interactions#Interaction constructed and responding
 */
test("the response an interaction reports reaches the kernel", async () => {
  const { candidateSessionToken } = await startAttemptOf(PORTABLE);
  const player = placePlayer(candidateSessionToken);
  await (await frameOf(player)).getByLabelText("Answer").fill("Phobos");
  await recorded(candidateSessionToken, { base: { string: "Phobos" } });
});

/** player/shell#Arrival at an interaction that nobody has answered */
test("nothing is told of a save until the candidate answers an interaction, though the kernel records the state it starts in", async () => {
  const { candidateSessionToken } = await startAttemptOf(PORTABLE);
  const player = placePlayer(candidateSessionToken);
  const shown = (await whenShown(player, "provatia-save-indicator")).shadowRoot;
  if (shown === null) {
    throw new Error("the save indicator shows nothing");
  }
  // What it shows already counts, as the interaction may have started before.
  const told = [shown.textContent.trim()];
  const observer = new MutationObserver(() => {
    told.push(shown.textContent.trim());
  });
  observer.observe(shown, {
    characterData: true,
    childList: true,
    subtree: true,
  });
  onTestFinished(() => observer.disconnect());
  const field = (await frameOf(player)).getByLabelText("Answer");
  await expect
    .poll(
      async () =>
        (await currentItem(candidateSessionToken))
          .portable_custom_interactions[0]?.state,
    )
    .toBeDefined();
  // The kernel's answer to the save reaches the page.
  await new Promise((resolve) => setTimeout(resolve, 500));
  expect(new Set(told)).toEqual(new Set([""]));

  await field.fill("Phobos");
  await expect.poll(() => told.at(-1)).toBe("Saved");
});

/** player/portable-custom-interactions#Default left as it is */
test("the state an interaction starts in reaches the kernel without the default of its response, which the candidate has not given", async () => {
  let held: ItemView | undefined;
  interceptRequests(isForItem, async (send) => {
    held = (await (await send()).json()) as ItemView;
    return jsonResponse({
      ...held,
      responses: { RESPONSE: { base: { string: "Phobos" } } },
    });
  });
  const { candidateSessionToken } = await startAttemptOf(PORTABLE);
  placePlayer(candidateSessionToken);
  await expect
    .poll(async () => {
      await currentItem(candidateSessionToken);
      return held?.portable_custom_interactions[0]?.state;
    })
    .toBeDefined();
  expect(JSON.stringify(held?.responses)).not.toContain("Phobos");
});

/** player/portable-custom-interactions#Support turned on */
test("turning on magnification, which the PNP document offers, tells the interaction the supports now active", async () => {
  const player = await openPlayer(PORTABLE, {
    pnpDocument: pnpDocument(
      '<magnification><all-content zoom-amount="2"/></magnification><activate-as-option-set><magnification/></activate-as-option-set>',
    ),
  });
  await whenShown(player, "iframe");
  // The item renderer's update completes once its interaction is
  // constructed.
  await player.shadowRoot?.querySelector("provatia-item")?.updateComplete;
  const count = await reportCount();
  await chooseDisplay(player, "200%");
  const reports = await reportsUntil(count, "setRenderingProperties");
  expect(reports.at(-1)).toEqual({
    method: "setRenderingProperties",
    properties: {
      pnp: {
        "access-for-all-pnp": {
          magnification: { "all-content": { "zoom-amount": "2" } },
        },
      },
      status: "interacting",
    },
  });
});

/**
 * player/portable-custom-interactions#Interaction reports its end
 * player/portable-custom-interactions#Item submitted
 * player/portable-custom-interactions#Responses not validated
 */
test("ondone records the response and submits the item, whose interaction is then told it is closed", async () => {
  const { candidateSessionToken } = await startAttemptOf(PORTABLE);
  const player = placePlayer(candidateSessionToken);
  const frame = await frameOf(player);
  await frame.getByLabelText("Answer").fill("42");
  const count = await reportCount();
  await frame.getByRole("button", { name: "Done" }).click();
  const reports = await reportsUntil(count, "setRenderingProperties");
  expect(reports.at(-1)).toEqual({
    method: "setRenderingProperties",
    properties: { pnp: { "access-for-all-pnp": {} }, status: "closed" },
  });
  expect(reports.map((report) => report.method)).not.toContain("checkValidity");
  await recorded(candidateSessionToken, { base: { string: "42" } });
});

/**
 * player/portable-custom-interactions#Interaction reports its end in a part that submits simultaneously
 */
test("ondone in a test part that submits simultaneously records the response and submits nothing", async () => {
  const requests = recordRequests();
  const { candidateSessionToken } = await startAttemptOf(PORTABLE_SIMULTANEOUS);
  const player = placePlayer(candidateSessionToken);
  const frame = await frameOf(player);
  await frame.getByLabelText("Answer").fill("42");
  await frame.getByRole("button", { name: "Done" }).click();
  await recorded(candidateSessionToken, { base: { string: "42" } });
  expect((await currentItem(candidateSessionToken)).item_state).toBe(
    "interacting",
  );
  // A submission follows the save of the response it ends with, and would
  // have been sent once the save was acknowledged, before the retrievals
  // above were answered.
  expect(requests().filter(({ url }) => url.endsWith("/submission"))).toEqual(
    [],
  );
});

/**
 * player/portable-custom-interactions#Invalid response under validate-responses
 */
test("an item whose interaction reports its response invalid is not submitted, and shows the interaction's message", async () => {
  const { candidateSessionToken } = await startAttemptOf(PORTABLE);
  const player = placePlayer(candidateSessionToken);
  const first = await whenShown(player, "iframe");
  await userEvent.click(await whenShown(player, '[part="next"]'));
  await expect
    .poll(() => findThroughShadowRoots(player, "iframe"))
    .not.toBe(first);
  const frame = await frameOf(player);
  await frame.getByLabelText("Answer").fill("42");
  await frame.getByRole("button", { name: "Done" }).click();
  const message = await whenShown(player, '[role="alert"]');
  expect(message.textContent.trim()).toBe("Plot at least three points");
  // The player submitted nothing, so the item's one attempt is still open
  // once the response ondone reported is saved.
  await recorded(candidateSessionToken, { base: { string: "42" } });
  expect(await currentItem(candidateSessionToken)).toMatchObject({
    item: "VALIDATED",
    item_state: "interacting",
  });
});

/**
 * player/portable-custom-interactions#Invalid response under validate-responses
 */
test("moving on in a linear part, which submits the item, is held back by an interaction that reports its response invalid", async () => {
  const { candidateSessionToken } = await startAttemptOf(PORTABLE_LINEAR);
  const player = placePlayer(candidateSessionToken);
  await (await frameOf(player)).getByLabelText("Answer").fill("42");
  const count = await reportCount();
  await userEvent.click(await whenShown(player, '[part="next"]'));
  await reportsUntil(count, "checkValidity");
  const message = await whenShown(player, '[role="alert"]');
  expect(message.textContent.trim()).toBe("Plot at least three points");
  await recorded(candidateSessionToken, { base: { string: "42" } });
  expect(await currentItem(candidateSessionToken)).toMatchObject({
    item: "VALIDATED",
    item_state: "interacting",
  });
});

/**
 * player/portable-custom-interactions#Next past an interaction that needs an answer
 */
test("no way on without an answer is offered in a linear part where the interaction calls an empty response invalid", async () => {
  const player = await openPlayer(PORTABLE_LINEAR);
  await frameOf(player);
  await userEvent.click(await whenShown(player, '[part="next"]'));
  const message = await whenShown(player, '[role="alert"]');
  expect(message.textContent.trim()).toBe("Plot at least three points");
  expect(
    findThroughShadowRoots(player, "provatia-answer-check")?.checkVisibility(),
  ).not.toBe(true);
});

/**
 * player/portable-custom-interactions#Interaction removed
 */
test("an interaction's oncompleted runs when the candidate moves away from its item", async () => {
  const { candidateSessionToken } = await startAttemptOf(PORTABLE);
  const player = placePlayer(candidateSessionToken);
  await (await frameOf(player)).getByLabelText("Answer").fill("Deimos");
  const count = await reportCount();
  await userEvent.click(await whenShown(player, '[part="next"]'));
  const reports = await reportsUntil(count, "oncompleted");
  expect(reports.map((report) => report.method)).toContain("oncompleted");
});

/**
 * player/portable-custom-interactions#Return to an item with reported state
 */
test("an interaction is constructed with the state it reported when the candidate returns to its item", async () => {
  const { candidateSessionToken } = await startAttemptOf(PORTABLE);
  const player = placePlayer(candidateSessionToken);
  await (await frameOf(player)).getByLabelText("Answer").fill("Phobos");
  await recorded(candidateSessionToken, { base: { string: "Phobos" } });
  const before = await reportCount();
  await userEvent.click(await whenShown(player, '[part="next"]'));
  // The next item's interaction is constructed before the candidate
  // returns.
  await reportsUntil(before, "getInstance");
  const count = await reportCount();
  await userEvent.click(await whenShown(player, '[part="previous"]'));
  expect(constructedText(await reportsUntil(count, "getInstance"))).toBe(
    "Phobos",
  );
});

test("an interaction is constructed with the state it reported when the attempt is opened again", async () => {
  const { candidateSessionToken } = await startAttemptOf(PORTABLE);
  const player = placePlayer(candidateSessionToken);
  await (await frameOf(player)).getByLabelText("Answer").fill("Deimos");
  await recorded(candidateSessionToken, { base: { string: "Deimos" } });
  player.remove();
  const count = await reportCount();
  placePlayer(candidateSessionToken);
  expect(constructedText(await reportsUntil(count, "getInstance"))).toBe(
    "Deimos",
  );
});

/**
 * player/portable-custom-interactions#State changed without an event
 */
test("a state an interaction changed without telling is recorded for its item when the candidate moves on", async () => {
  const { candidateSessionToken } = await startAttemptOf(PORTABLE);
  const { item: left } = await currentItem(candidateSessionToken);
  const player = placePlayer(candidateSessionToken);
  await (await frameOf(player)).getByLabelText("Note").fill("Mars");
  const before = await reportCount();
  await userEvent.click(await whenShown(player, '[part="next"]'));
  await reportsUntil(before, "getInstance");
  const next = await currentItem(candidateSessionToken);
  expect(next.item).toBe("VALIDATED");
  expect(next.responses).toEqual({ RESPONSE: { base: null } });
  expect(noteOf(next)).toBe("");
  // The kernel's own view of the item left, with the player and the
  // states it keeps on the device gone.
  player.remove();
  const client = await candidateClient(candidateSessionToken);
  await client.move({
    save: crypto.randomUUID() as SaveId,
    from: next.item,
    move: "item",
    item: left,
  });
  expect(noteOf(await client.item())).toBe("Mars");
});

test("the example of the player guide runs in the player", async () => {
  const { candidateSessionToken } = await startAttemptOf(MOONS);
  const player = placePlayer(candidateSessionToken);
  await (await frameOf(player)).getByLabelText("Number of moons").fill("2");
  await recorded(candidateSessionToken, { base: { integer: 2 } });
  const [interaction] = (await currentItem(candidateSessionToken))
    .portable_custom_interactions;
  expect(interaction?.state).toBe("2");
});

test("an interaction is constructed again with the state it reported when the player is moved in the page", async () => {
  const { candidateSessionToken } = await startAttemptOf(PORTABLE);
  const player = placePlayer(candidateSessionToken);
  await (await frameOf(player)).getByLabelText("Answer").fill("Phobos");
  await recorded(candidateSessionToken, { base: { string: "Phobos" } });
  const count = await reportCount();
  const holder = document.createElement("div");
  document.body.append(holder);
  onTestFinished(() => holder.remove());
  holder.append(player);
  expect(constructedText(await reportsUntil(count, "getInstance"))).toBe(
    "Phobos",
  );
});

/**
 * player/portable-custom-interactions#Markup changed by response processing
 */
test("an interaction whose markup response processing changes is constructed again with the new markup and its state", async () => {
  const { candidateSessionToken } = await startAttemptOf(PORTABLE);
  const client = await candidateClient(candidateSessionToken);
  const first = await client.item();
  await client.move({
    save: crypto.randomUUID() as SaveId,
    from: first.item,
    move: "item",
    item: "SCORED" as ItemKey,
  });
  const player = placePlayer(candidateSessionToken);
  const frame = await frameOf(player);
  await frame.getByLabelText("Answer").fill("Phobos");
  const count = await reportCount();
  await frame.getByRole("button", { name: "Done" }).click();
  const reports = await reportsUntil(count, "getInstance");
  expect(reports.map((report) => report.method)).toContain("oncompleted");
  const constructed = reports.findLast(
    (report) => report.method === "getInstance",
  )?.received;
  expect(constructed?.["markup"]).toMatch(/Score: .*1/);
  expect(constructedText(reports)).toBe("Phobos");
});

/**
 * player/portable-custom-interactions#Closed item after a reload
 */
test("an interaction of an item the kernel closed is constructed closed when the attempt is opened again", async () => {
  const { candidateSessionToken } = await startAttemptOf(PORTABLE);
  const player = placePlayer(candidateSessionToken);
  const frame = await frameOf(player);
  await frame.getByLabelText("Answer").fill("Phobos");
  const before = await reportCount();
  await frame.getByRole("button", { name: "Done" }).click();
  await reportsUntil(before, "setRenderingProperties");
  player.remove();
  const count = await reportCount();
  placePlayer(candidateSessionToken);
  const constructed = (await reportsUntil(count, "getInstance")).findLast(
    (report) => report.method === "getInstance",
  );
  expect(constructed?.received?.["status"]).toBe("closed");
});

/**
 * player/portable-custom-interactions#Item reviewed
 */
test("the review constructs an interaction with the state it reported and the status review, and saves no response it reports", async () => {
  const { candidateSessionToken } = await startAttemptOf(PORTABLE, {
    review_policy: "responses",
  });
  const player = placePlayer(candidateSessionToken);
  await (await frameOf(player)).getByLabelText("Answer").fill("Phobos");
  await recorded(candidateSessionToken, { base: { string: "Phobos" } });
  player.remove();
  const client = await candidateClient(candidateSessionToken);
  await client.end();
  const count = await reportCount();
  const requests = recordRequests();
  const reviewing = placePlayer(candidateSessionToken);
  const reports = await reportsUntil(count, "getInstance");
  const constructed = reports.findLast(
    (report) => report.method === "getInstance",
  );
  expect(constructed?.received?.["status"]).toBe("review");
  expect(constructedText(reports)).toBe("Phobos");
  // The interaction reports a response; once the frame has answered a
  // reading asked after it, the player has sent nothing to save.
  await (await frameOf(reviewing)).getByLabelText("Answer").fill("Titan");
  const reviewed = findThroughShadowRoots(reviewing, "provatia-item") as
    ProvatiaItem | undefined;
  await reviewed?.readResponses();
  expect(requests().filter(({ method }) => method !== "GET")).toEqual([]);
});
