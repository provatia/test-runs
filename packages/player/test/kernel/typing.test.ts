import { indexedDbStore } from "@provatia/attempt-controller";
import { nextEvent } from "@provatia/browser-testing/events";
import { whenShown } from "@provatia/browser-testing/shadow-roots";
import { typeText } from "@provatia/browser-testing/typing";
import type {
  AttemptId,
  ItemKey,
  ResponseId,
  SaveId,
} from "@provatia/kernel-client";
import { providedAttempt } from "@provatia/kernel-testing/provided";
import {
  LIMIT_TEST_MILLISECONDS,
  LIMIT_WAIT_MILLISECONDS,
} from "@provatia/kernel-testing/waits";
import {
  ResponseChangedEvent,
  ResponseDelayedEvent,
} from "@provatia/player-components";
import { ENGLISH } from "@provatia/player-components/locales";
import { expect, test } from "vitest";
import { commands } from "vitest/browser";

import {
  AttemptCompletedEvent,
  PositionChangedEvent,
  type ProvatiaPlayer,
} from "../../src/index.ts";
import {
  candidateClient,
  interceptRequests,
  moveTo,
  noticesOf,
  placePlayer,
  recordRequests,
  textOf,
} from "./placed-player.ts";

/** The item of the sample test whose interaction is an extended text. */
const ESSAY = "EXTENDED_TEXT";

/** The place of that item among those of the test. */
const PLACE = { first: 8, last: 8 };

/**
 * The seconds until the end of the delivery in which a candidate types to it:
 * more than its start and the opening of the player took at a load of 30 on
 * 10 processors, which was over 7.
 */
const ENDING_SECONDS = 15;

/** The time between two keys, shorter than the pause a report waits for. */
const KEY_MILLISECONDS = 50;

/** The field of the essay `player` shows. */
async function fieldOf(player: ProvatiaPlayer): Promise<HTMLTextAreaElement> {
  return (await whenShown(player, "textarea")) as HTMLTextAreaElement;
}

/** player/rendering#Next pressed while typing */
test("200 characters typed before the candidate presses Next are sent in one save, before the move", async () => {
  const { candidateSessionToken } = providedAttempt("typed-before-moving");
  await moveTo(candidateSessionToken, ESSAY);
  const requests = recordRequests();
  const player = placePlayer(candidateSessionToken);
  const text = "Iron. ".repeat(34).slice(0, 200);
  typeText(await fieldOf(player), text);
  (await whenShown(player, '[part="next"]')).click();
  await expect
    .poll(() => textOf(player, ".qti-item-body"))
    .not.toContain("Explain why Mars looks red.");
  expect(
    requests()
      .filter(({ method }) => method === "POST")
      .map(({ url }) => new URL(url).pathname.split("/").at(-1)),
  ).toEqual(["responses", "moves"]);
  await moveTo(candidateSessionToken, ESSAY);
  const client = await candidateClient(candidateSessionToken);
  expect((await client.item()).responses).toEqual({
    RESPONSE: { base: { string: text } },
  });
});

test("text typed as the host removes the player is held, and sent when the attempt is opened again", async () => {
  const { candidateSessionToken } = providedAttempt("typed-when-removed");
  await moveTo(candidateSessionToken, ESSAY);
  const first = placePlayer(candidateSessionToken);
  typeText(await fieldOf(first), "Its dust holds iron.");
  first.remove();
  const second = placePlayer(candidateSessionToken);
  expect((await fieldOf(second)).value).toBe("Its dust holds iron.");
  await expect
    .poll(() => textOf(second, '[part="status"]'))
    .toBe(ENGLISH.strings.save.saved);
});

/**
 * A player showing the essay of a new attempt, in whose field the candidate
 * types after pressing Next, before the kernel's answer to the move, which
 * waits until `release` is called.
 */
async function typeAfterNext(opening: string, text: string) {
  const { candidateSessionToken } = providedAttempt(opening);
  await moveTo(candidateSessionToken, ESSAY);
  const answered = Promise.withResolvers<undefined>();
  const asked = Promise.withResolvers<undefined>();
  interceptRequests(
    ({ method, url }) => method === "POST" && url.endsWith("/moves"),
    async (send) => {
      const answer = await send();
      asked.resolve(undefined);
      await answered.promise;
      return answer;
    },
  );
  const player = placePlayer(candidateSessionToken);
  const field = await fieldOf(player);
  (await whenShown(player, '[part="next"]')).click();
  await asked.promise;
  typeText(field, text);
  return {
    player,
    client: await candidateClient(candidateSessionToken),
    release: () => {
      answered.resolve(undefined);
    },
  };
}

/** player/shell#Typing after Next */
test("text typed after Next, before the next item is shown, is saved with the item it was typed on", async () => {
  const { player, client, release } = await typeAfterNext(
    "typed-after-next",
    "Iron.",
  );
  release();
  await expect
    .poll(() => textOf(player, ".qti-item-body"))
    .not.toContain("Explain why Mars looks red.");
  const { item: from } = await client.item();
  await client.move({
    save: crypto.randomUUID() as SaveId,
    from,
    move: "item",
    item: ESSAY as ItemKey,
  });
  await expect
    .poll(async () => (await client.item()).responses)
    .toEqual({ RESPONSE: { base: { string: "Iron." } } });
  expect(noticesOf(player)).toEqual([]);
});

/**
 * player/shell#Typing as the attempt ends
 * player/composition#Answer given after the end
 */
test("text typed until the kernel has ended the attempt is not recorded, and the candidate and the host are told", async () => {
  const { candidateSessionToken } = providedAttempt("typed-after-end");
  await moveTo(candidateSessionToken, ESSAY);
  // The player learns that the attempt has ended, and that the kernel refuses
  // the last answer, each once the test lets it.
  const learnt = Promise.withResolvers<undefined>();
  const refused = Promise.withResolvers<undefined>();
  interceptRequests(
    ({ url }) => /\/state\?|\/responses$/.test(url),
    async (send, { url }) => {
      const answer = await send();
      await (url.endsWith("/responses") ? refused : learnt).promise;
      return answer;
    },
  );
  const player = placePlayer(candidateSessionToken);
  const field = await fieldOf(player);
  const completed = nextEvent<AttemptCompletedEvent>(
    player,
    AttemptCompletedEvent.type,
  );
  await (await candidateClient(candidateSessionToken)).end();
  typeText(field, "Iron.");
  learnt.resolve(undefined);
  await expect
    .poll(() => textOf(player, ".over"))
    .toBe(
      `${ENGLISH.strings.player.over.ended} ${ENGLISH.strings.player.sending}`,
    );
  // Said after the heading has taken the focus.
  expect(textOf(player, '.over [role="status"]')).toBe(
    ENGLISH.strings.player.sending,
  );
  refused.resolve(undefined);
  expect((await completed).allSaved).toBe(false);
  await expect
    .poll(() => noticesOf(player))
    .toEqual([ENGLISH.strings.notices.unsaved.ended(PLACE)]);
  expect(textOf(player, ".over")).toBe(ENGLISH.strings.player.over.ended);
});

/**
 * A player showing the essay of a new attempt, in whose field the candidate
 * typed "Iron." just before the player learnt that a client had suspended the
 * attempt.
 */
async function typeAsSuspended(opening: string) {
  const { attempt, candidateSessionToken } = providedAttempt(opening);
  await moveTo(candidateSessionToken, ESSAY);
  const typed = Promise.withResolvers<undefined>();
  interceptRequests(
    ({ url }) => url.includes("/state?"),
    async (send) => {
      const answer = await send();
      await typed.promise;
      return answer;
    },
  );
  const player = placePlayer(candidateSessionToken);
  const field = await fieldOf(player);
  await commands.suspendAttempt(attempt);
  typeText(field, "Iron.");
  typed.resolve(undefined);
  await expect
    .poll(() => noticesOf(player))
    .toEqual([ENGLISH.strings.notices.suspended]);
  return { attempt, candidateSessionToken, player };
}

/** player/rendering#Page closed while the attempt is suspended */
test("text typed as a client suspends the attempt is in its field, and in the kernel, where the page is closed before the attempt resumes", async () => {
  const { attempt, candidateSessionToken, player } = await typeAsSuspended(
    "closed-while-suspended",
  );
  player.remove();
  const again = placePlayer(candidateSessionToken);
  await commands.resumeAttempt(attempt);
  expect((await fieldOf(again)).value).toBe("Iron.");
  const client = await candidateClient(candidateSessionToken);
  await expect
    .poll(async () => (await client.item()).responses)
    .toEqual({ RESPONSE: { base: { string: "Iron." } } });
});

/** player/shell#Attempt ended while it is suspended */
test("text typed as a client suspends the attempt is told as not saved where the attempt ends before it resumes", async () => {
  const { attempt, player } = await typeAsSuspended("ended-while-suspended");
  const completed = nextEvent<AttemptCompletedEvent>(
    player,
    AttemptCompletedEvent.type,
  );
  await commands.terminateAttempt(attempt);
  expect((await completed).allSaved).toBe(false);
  await expect
    .poll(() => noticesOf(player))
    .toEqual([ENGLISH.strings.notices.unsaved.ended(PLACE)]);
});

/** player/shell#Page closed before the end was answered */
test("a page opened again tells of the last change that the end of the attempt overtook on the page before", async () => {
  const { attempt, candidateSessionToken } = providedAttempt(
    "overtaken-by-the-end",
  );
  await (await candidateClient(candidateSessionToken)).end();
  // What the page before left on the device.
  const store = indexedDbStore();
  await store.put({
    id: "overtaken" as SaveId,
    attempt: attempt as AttemptId,
    item: ESSAY as ItemKey,
    response: "RESPONSE" as ResponseId,
    value: { base: null },
    order: 0,
  });
  const player = placePlayer(candidateSessionToken);
  await expect
    .poll(() => noticesOf(player))
    .toEqual([ENGLISH.strings.notices.unsaved.ended(undefined)]);
  await expect
    .poll(async () => (await store.list(attempt as AttemptId)).saves)
    .toEqual([]);
});

/**
 * A player at an upload interaction whose candidate has chosen a file that the
 * device has to fetch first, and never reads.
 */
async function chooseFile(opening: string) {
  const { candidateSessionToken } = providedAttempt(opening);
  await moveTo(candidateSessionToken, "UPLOAD");
  const player = placePlayer(candidateSessionToken);
  const input = (await whenShown(
    player,
    'input[type="file"]',
  )) as HTMLInputElement;
  const file = new File(["%PDF"], "moons.pdf", { type: "application/pdf" });
  file.arrayBuffer = () => new Promise(() => undefined);
  Object.defineProperty(input, "files", { value: [file] });
  input.dispatchEvent(new Event("change"));
  await expect
    .poll(() => textOf(player, '[part="status"]'))
    .toBe(ENGLISH.strings.save.saving);
  return { player, candidateSessionToken };
}

/** player/shell#File read as the candidate answers beside it */
test("a file that is still being read is not said to be saved once another answer of the question is", async () => {
  const { player } = await chooseFile("file-beside-text");
  const saved = Promise.withResolvers<undefined>();
  interceptRequests(
    ({ method, url }) => method === "POST" && url.endsWith("/responses"),
    async (send) => {
      const answer = await send();
      saved.resolve(undefined);
      return answer;
    },
  );
  const told: (string | undefined)[] = [];
  // As another interaction of the item gives its response.
  const beside = document.createElement("span");
  player.append(beside);
  beside.dispatchEvent(
    new ResponseChangedEvent("RESPONSE" as ResponseId, { base: null }),
  );
  await saved.promise;
  for (const until = performance.now() + 500; performance.now() < until;) {
    told.push(textOf(player, '[part="status"]'));
    await new Promise(requestAnimationFrame);
  }
  expect(new Set(told)).toEqual(new Set([ENGLISH.strings.save.saving]));
});

test("a file still being read as the attempt moves on is no longer said to be saved, though the item gives another answer as it leaves", async () => {
  const { player, candidateSessionToken } = await chooseFile("file-left");
  const beside = document.createElement("span");
  player.append(beside);
  beside.dispatchEvent(new ResponseDelayedEvent());
  player.addEventListener(
    PositionChangedEvent.type,
    () => {
      queueMicrotask(() => {
        beside.dispatchEvent(
          new ResponseChangedEvent("RESPONSE" as ResponseId, { base: null }),
        );
      });
    },
    { once: true },
  );
  await moveTo(candidateSessionToken, ESSAY);
  await fieldOf(player);
  await expect
    .poll(() => textOf(player, '[part="status"]'))
    .not.toBe(ENGLISH.strings.save.saving);
});

/** player/shell#File read as the attempt ends */
test("a file that is still being read as the attempt ends is not said to be saved, and the host is told of the end", async () => {
  const { player, candidateSessionToken } = await chooseFile("file-after-end");
  const completed = nextEvent<AttemptCompletedEvent>(
    player,
    AttemptCompletedEvent.type,
  );
  await (await candidateClient(candidateSessionToken)).end();
  expect((await completed).allSaved).toBe(false);
  expect(textOf(player, ".over")).toBe(ENGLISH.strings.player.over.ended);
});

/** player/shell#Typing after Next on an item that closes */
test("text typed after Next on an item that has closed is not recorded, and the candidate is told of which item and why", async () => {
  const { player, client, release } = await typeAfterNext(
    "typed-after-closing",
    "Iron.",
  );
  // The item takes one attempt, so a submission closes it.
  await client.submit(ESSAY as ItemKey, {
    save: crypto.randomUUID() as SaveId,
    revision: 0,
  });
  release();
  await expect
    .poll(() => noticesOf(player))
    .toEqual([ENGLISH.strings.notices.unsaved.closed(PLACE)]);
  expect(textOf(player, '[part="status"]')).toBe(ENGLISH.strings.save.unsaved);
});

/** player/shell#Save state while the candidate types */
test("the save indicator shows text just typed as being saved, and as saved once the kernel has it", async () => {
  const { candidateSessionToken } = providedAttempt("typed-indicated");
  await moveTo(candidateSessionToken, ESSAY);
  const requests = recordRequests();
  const player = placePlayer(candidateSessionToken);
  const field = await fieldOf(player);
  const indicator = player.shadowRoot?.querySelector("provatia-save-indicator");
  const status = () => textOf(player, '[part="status"]');
  const saves = () => requests().filter(({ method }) => method === "POST");
  expect(status()).toBe("");
  typeText(field, "Iron");
  await player.updateComplete;
  await indicator?.updateComplete;
  expect(saves()).toEqual([]);
  expect(status()).toBe(ENGLISH.strings.save.saving);
  await expect.poll(status).toBe(ENGLISH.strings.save.saved);
  expect(saves()).toHaveLength(1);
});

/** player/rendering#Time ending while the candidate types */
test(
  "in the last 5 seconds until the delivery's end, what the candidate types is reported each second, and the kernel holds it",
  { timeout: LIMIT_TEST_MILLISECONDS },
  async () => {
    const { attempt, candidateSessionToken } =
      await commands.startEndingAttempt(ENDING_SECONDS);
    await moveTo(candidateSessionToken, ESSAY);
    const player = placePlayer(candidateSessionToken);
    const field = await fieldOf(player);
    let reports = 0;
    player.addEventListener(ResponseChangedEvent.type, () => {
      reports += 1;
    });
    let hasEnded = false;
    player.addEventListener(AttemptCompletedEvent.type, () => {
      hasEnded = true;
    });
    // A key every 50 ms leaves no pause, so that a report is made after 5 s
    // at the most, or for a second of the last 5 alone.
    const typing = setInterval(() => {
      typeText(field, "a");
    }, KEY_MILLISECONDS);
    try {
      for (const time of ["00:04", "00:01"]) {
        await expect
          .poll(() => textOf(player, '[part="time"]'), {
            timeout: LIMIT_WAIT_MILLISECONDS,
          })
          .toBe(time);
      }
      await expect
        .poll(() => hasEnded, { timeout: LIMIT_WAIT_MILLISECONDS })
        .toBe(true);
    } finally {
      clearInterval(typing);
    }
    expect(reports).toBeGreaterThanOrEqual(4);
    const { items } = (await commands.attemptResult(attempt)) as {
      items: { key: string; responses: { RESPONSE: unknown } }[];
    };
    expect(items.find(({ key }) => key === ESSAY)?.responses.RESPONSE).toEqual({
      base: { string: expect.stringMatching(/^a+$/) as string },
    });
  },
);
