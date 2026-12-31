import { expect, test, vi } from "vitest";

import { AttemptController, type Snapshot } from "../src/index.ts";
import { pass } from "./clock.ts";
import { storeForEnvironment } from "./environment.ts";
import { firstSnapshot } from "./first-snapshot.ts";
import { CHOICE_B } from "./given-responses.ts";
import { pauses, takeWholePauses } from "./retries.ts";
import {
  CANDIDATE_SESSION_TOKEN,
  FIRST_ITEM,
  itemRetrievals,
  RESPONSE,
  ScriptedKernel,
  SECOND_ITEM,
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

/**
 * The attempt of `kernel`, on a page whose store is named `name`, and the
 * stand-in that answers the retrievals of its item once `isEarlier` is set: it
 * has the attempt as it was at first, as from a backup.
 */
async function openBesideEarlier(kernel: ScriptedKernel, name: string) {
  kernel.endsWaits = true;
  const kernels = { earlier: new ScriptedKernel(), isEarlier: false };
  const { earlier } = kernels;
  const controller = await AttemptController.open(
    {
      baseUrl: "https://kernel.example",
      candidateSessionToken: CANDIDATE_SESSION_TOKEN,
      fetch: (input, init) => {
        if (!kernels.isEarlier || !new Request(input).url.endsWith("/item")) {
          return kernel.fetch(input, init);
        }
        // Asked without a pause, it would answer without an end.
        return earlier.retrievedAt.length < 20
          ? earlier.fetch(input, init)
          : new Promise(() => undefined);
      },
    },
    { store: storeForEnvironment(name) },
  );
  return { controller, kernels };
}

/** player/attempt-controller#Kernel that went back to a backup */
test("an item older than the state that the kernel told of is retrieved again after pauses of 1, 2, 4, 8, 16, and 30 seconds", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const { controller, kernels } = await openBesideEarlier(
    kernel,
    "renewal-earlier",
  );
  try {
    await controller.navigate({ move: "next" });
    kernels.isEarlier = true;
    await pass(1_800_000 + 61_000);
    expect(pauses(kernels.earlier.retrievedAt)).toEqual([
      1000, 2000, 4000, 8000, 16_000, 30_000,
    ]);
    expect(controller.snapshot.item?.item).toBe(SECOND_ITEM);
    kernels.isEarlier = false;
    await pass(30_000);
    await firstSnapshot(controller, (snapshot) => shownGrant(snapshot, 2));
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Newer state than the one waited for */
test("a newer state ends the pause before the next retrieval of an item that was older, and the pauses begin anew", async () => {
  vi.useFakeTimers();
  const kernel = new ScriptedKernel();
  const { controller, kernels } = await openBesideEarlier(
    kernel,
    "renewal-newer",
  );
  try {
    kernels.isEarlier = true;
    kernel.move(SECOND_ITEM, "time_limit_elapsed");
    // Five pauses, and nine of the 30 seconds of the sixth.
    await pass(40_000);
    expect(pauses(kernels.earlier.retrievedAt)).toEqual([
      1000, 2000, 4000, 8000, 16_000,
    ]);
    kernel.closeItem();
    await pass(3000);
    expect(pauses(kernels.earlier.retrievedAt).slice(5)).toEqual([
      9000, 1000, 2000,
    ]);
    kernels.isEarlier = false;
    kernel.grant([]);
    await pass(0);
    expect(controller.snapshot.item?.item).toBe(SECOND_ITEM);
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
