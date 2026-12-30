import { expect, test, vi } from "vitest";

import { type Snapshot } from "../src/index.ts";
import { pass } from "./clock.ts";
import { storeForEnvironment } from "./environment.ts";
import { firstSnapshot } from "./first-snapshot.ts";
import { CHOICE_B } from "./given-responses.ts";
import { pauses, takeWholePauses } from "./retries.ts";
import {
  FIRST_ITEM,
  itemRetrievals,
  RESPONSE,
  ScriptedKernel,
} from "./scripted-kernel.ts";

takeWholePauses();

/**
 * Whether the item on screen shows the asset URLs of the stand-in's
 * retrieval `retrieval`.
 */
function shownGrant(snapshot: Snapshot, retrieval: number): boolean {
  return snapshot.item?.markup?.includes(`/grant-${retrieval}/`) ?? false;
}

/** player/attempt-controller#Item on screen until half its asset URLs' time has passed */
test("the item on screen is retrieved again once half its asset URLs' time has passed, and shown with the new URLs", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("renewal"));
  try {
    expect(controller.snapshot.item?.markup).toContain("/grant-1/");
    await pass(1_799_999);
    expect(itemRetrievals(kernel)).toBe(1);
    await pass(1);
    const renewed = await firstSnapshot(controller, (snapshot) =>
      shownGrant(snapshot, 2),
    );
    expect(renewed.item?.item).toBe("I1");
    expect(renewed.responses).toEqual({ RESPONSE: { base: null } });
    // The renewed view's time is counted from its own arrival.
    await pass(1_800_000);
    await firstSnapshot(controller, (snapshot) => shownGrant(snapshot, 3));
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Answers given meanwhile */
test("a candidate who goes on answering does not put off the retrieval of the item", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("renewal-answers"));
  try {
    await pass(1_000_000);
    controller.respond(FIRST_ITEM, RESPONSE, CHOICE_B);
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.saves[RESPONSE] === "saved",
    );
    await pass(800_000);
    expect(itemRetrievals(kernel)).toBe(2);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Device clock behind the kernel's */
test("an item is retrieved again after half its asset URLs' time, whatever the device's clock reads", async () => {
  vi.useFakeTimers({ now: Date.now() - 600_000 });
  const kernel = new ScriptedKernel();
  kernel.assetValidSeconds = 600;
  const controller = await kernel.open(storeForEnvironment("renewal-clock"));
  try {
    await pass(299_999);
    expect(itemRetrievals(kernel)).toBe(1);
    await pass(1);
    expect(itemRetrievals(kernel)).toBe(2);
  } finally {
    controller.close();
  }
});

test("a retrieval of the item on screen that the kernel fails is sent again after pauses of 1, 2, 4, 8, and 16 seconds", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(storeForEnvironment("renewal-failed"));
  try {
    kernel.failsRetrievals = true;
    await pass(1_800_000 + 30_999);
    kernel.failsRetrievals = false;
    await pass(1);
    // The retrieval on opening, then the renewal and its five resends.
    expect(pauses(kernel.retrievedAt.slice(1))).toEqual([
      1000, 2000, 4000, 8000, 16_000,
    ]);
    await firstSnapshot(controller, (snapshot) => shownGrant(snapshot, 7));
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Suspended as the asset URLs are to be renewed */
test("an item to be retrieved again while the attempt is suspended is retrieved as it goes on, and not before", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(
    storeForEnvironment("renewal-suspended"),
  );
  try {
    kernel.suspend();
    await firstSnapshot(controller, ({ state }) => state === "suspended");
    await pass(3_600_000);
    expect(itemRetrievals(kernel)).toBe(1);
    kernel.resume();
    await firstSnapshot(controller, (snapshot) => shownGrant(snapshot, 2));
  } finally {
    controller.close();
  }
});
