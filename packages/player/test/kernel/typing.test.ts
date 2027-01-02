import { nextEvent } from "@provatia/browser-testing/events";
import {
  focusedElement,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import type {
  FileId,
  ItemKey,
  ResponseId,
  SaveId,
} from "@provatia/kernel-client";
import {
  attemptResult,
  issueCandidateSessionToken,
  resumeAttempt,
  startAttemptOf,
  suspendAttempt,
  terminateAttempt,
} from "@provatia/kernel-testing/management";
import { SAMPLE } from "@provatia/kernel-testing/test-packages";
import {
  LIMIT_TEST_MILLISECONDS,
  LIMIT_WAIT_MILLISECONDS,
} from "@provatia/kernel-testing/waits";
import {
  ResponseChangedEvent,
  ResponseDelayedEvent,
} from "@provatia/player-components";
import { ENGLISH } from "@provatia/player-components/locales";
import { storedSaves } from "@provatia/player-testing/indexed-db";
import { typeText } from "@provatia/player-testing/typing";
import { expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import {
  AttemptCompletedEvent,
  AttemptLoadedEvent,
  PositionChangedEvent,
  type ProvatiaPlayer,
} from "../../src/index.ts";
import {
  candidateClient,
  interceptRequests,
  moveTo,
  noticesOf,
  openPlayer,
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
  const { candidateSessionToken } = await startAttemptOf(SAMPLE);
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
  const { candidateSessionToken } = await startAttemptOf(SAMPLE);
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
async function typeAfterNext(text: string) {
  const { candidateSessionToken } = await startAttemptOf(SAMPLE);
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
    candidateSessionToken,
    player,
    client: await candidateClient(candidateSessionToken),
    release: () => answered.resolve(undefined),
  };
}

/** player/shell#Typing after Next */
test("text typed after Next, before the next item is shown, is saved with the item it was typed on", async () => {
  const { player, client, release } = await typeAfterNext("Iron.");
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
  const { candidateSessionToken } = await startAttemptOf(SAMPLE);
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
 * attempt, and whose saves leave the device once `saving` resolves. Resolves
 * once the candidate is told `notice`.
 */
async function typeAsSuspended(
  notice: "suspended" | "suspendedUnsent",
  saving: Promise<unknown> = Promise.resolve(),
) {
  const { attempt, candidateSessionToken } = await startAttemptOf(SAMPLE);
  await moveTo(candidateSessionToken, ESSAY);
  const typed = Promise.withResolvers<undefined>();
  interceptRequests(
    ({ url }) => url.includes("/state?") || url.endsWith("/responses"),
    async (send, { url }) => {
      if (url.endsWith("/responses")) {
        await saving;
        return send();
      }
      const answer = await send();
      await typed.promise;
      return answer;
    },
  );
  const player = placePlayer(candidateSessionToken);
  const field = await fieldOf(player);
  await suspendAttempt(attempt);
  typeText(field, "Iron.");
  typed.resolve(undefined);
  await expect
    .poll(() => noticesOf(player))
    .toEqual([ENGLISH.strings.notices[notice]]);
  return { attempt, candidateSessionToken, player };
}

/** The response of a result, or of an item view, that holds what was typed. */
const TYPED = { RESPONSE: { base: { string: "Iron." } } };

/** player/rendering#Suspended while typing */
test("text typed as a client suspends the attempt is in the kernel before the player says that the answers are kept, for another computer to go on with", async () => {
  const { attempt, player } = await typeAsSuspended("suspended");
  player.remove();
  const client = await candidateClient(
    await issueCandidateSessionToken(attempt),
  );
  await resumeAttempt(attempt);
  expect((await client.item()).responses).toEqual(TYPED);
});

/** player/shell#Attempt ended a moment after a pause */
test("text typed as a client suspends the attempt counts where the attempt ends before it resumes", async () => {
  const { attempt, player } = await typeAsSuspended("suspended");
  const completed = nextEvent<AttemptCompletedEvent>(
    player,
    AttemptCompletedEvent.type,
  );
  await terminateAttempt(attempt);
  expect((await completed).allSaved).toBe(true);
  expect(noticesOf(player)).toEqual([]);
  const { items } = (await attemptResult(attempt)) as {
    items: { key: string; responses: unknown }[];
  };
  expect(items.find(({ key }) => key === ESSAY)?.responses).toEqual(TYPED);
});

/**
 * player/rendering#Page closed while the attempt is suspended
 * player/shell#Answer that does not go during a pause
 */
test("text typed as a client suspends the attempt that has not reached the kernel is told as not saved, and is in its field, and in the kernel, where the page is closed and opened again", async () => {
  const saving = Promise.withResolvers<undefined>();
  const { attempt, candidateSessionToken, player } = await typeAsSuspended(
    "suspendedUnsent",
    saving.promise,
  );
  player.remove();
  saving.resolve(undefined);
  const again = placePlayer(candidateSessionToken);
  await resumeAttempt(attempt);
  expect((await fieldOf(again)).value).toBe("Iron.");
  const client = await candidateClient(candidateSessionToken);
  await expect.poll(async () => (await client.item()).responses).toEqual(TYPED);
});

/** player/shell#Attempt ended while it is suspended */
test("text typed as a client suspends the attempt is told as not saved where it has not reached the kernel as the attempt ends", async () => {
  const saving = Promise.withResolvers<undefined>();
  const { attempt, player } = await typeAsSuspended(
    "suspendedUnsent",
    saving.promise,
  );
  const completed = nextEvent<AttemptCompletedEvent>(
    player,
    AttemptCompletedEvent.type,
  );
  await terminateAttempt(attempt);
  saving.resolve(undefined);
  expect((await completed).allSaved).toBe(false);
  await expect
    .poll(() => noticesOf(player))
    .toEqual([ENGLISH.strings.notices.unsaved.ended(PLACE)]);
});

/** player/shell#Page closed before the end was answered */
test("a page opened again tells of the last change that the end of the attempt overtook on the page before", async () => {
  const { attempt, candidateSessionToken } = await startAttemptOf(SAMPLE);
  await (await candidateClient(candidateSessionToken)).end();
  await nextEvent(await openPlayer(SAMPLE), AttemptLoadedEvent.type);
  // What the page before left on the device, in the database that the player
  // of another attempt made.
  await storedSaves({
    put: [
      {
        version: 1,
        id: "overtaken",
        attempt,
        item: ESSAY,
        response: "RESPONSE",
        value: { base: null },
        order: 0,
      },
    ],
  });
  const player = placePlayer(candidateSessionToken);
  await expect
    .poll(() => noticesOf(player))
    .toEqual([ENGLISH.strings.notices.unsaved.ended(undefined)]);
  await expect
    .poll(() => storedSaves({}))
    .not.toContainEqual(expect.objectContaining({ attempt }));
});

/**
 * A player at an upload interaction whose candidate has chosen a file that the
 * device has to fetch first, and never reads.
 */
async function chooseFile() {
  const { candidateSessionToken } = await startAttemptOf(SAMPLE);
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

/** player/rendering#File cleared */
test("a file the candidate clears is gone from the kernel, which holds it again once they restore it", async () => {
  const { candidateSessionToken } = await startAttemptOf(SAMPLE);
  await moveTo(candidateSessionToken, "UPLOAD");
  const client = await candidateClient(candidateSessionToken);
  /** The candidate file the kernel holds as the response, if any. */
  const held = async () => {
    const { responses } = await client.item();
    const response = responses["RESPONSE" as ResponseId] as
      { base: { file: { id: FileId } } | null } | undefined;
    return response?.base?.file.id;
  };
  const player = placePlayer(candidateSessionToken);
  const input = await whenShown(player, 'input[type="file"]');
  await userEvent.upload(
    input,
    new File(["%PDF"], "moons.pdf", { type: "application/pdf" }),
  );
  const first = await vi.waitUntil(held);
  const control = await whenShown(player, ".clear[data-shown]");
  await userEvent.click(control);
  await expect.poll(held).toBeUndefined();
  await expect(client.file(first)).rejects.toMatchObject({
    problem: { code: "not_found" },
  });
  await userEvent.click(control);
  const second = await vi.waitUntil(held);
  expect(await (await client.file(second)).text()).toBe("%PDF");
});

/**
 * player/shell#Answer on its way at a pause
 * player/shell#Attempt ended a moment after a pause
 */
test("a file on its way as a client suspends the attempt is told as not saved until the kernel has it, and counts where the attempt ends before it resumes", async () => {
  const sent = Promise.withResolvers<undefined>();
  const arriving = Promise.withResolvers<undefined>();
  interceptRequests(
    ({ url }) => url.includes("/files?"),
    async (send) => {
      sent.resolve(undefined);
      await arriving.promise;
      return send();
    },
  );
  const { attempt, candidateSessionToken } = await startAttemptOf(SAMPLE);
  await moveTo(candidateSessionToken, "UPLOAD");
  const player = placePlayer(candidateSessionToken);
  await userEvent.upload(
    await whenShown(player, 'input[type="file"]'),
    new File(["%PDF"], "moons.pdf", { type: "application/pdf" }),
  );
  await sent.promise;
  await suspendAttempt(attempt);
  await expect
    .poll(() => noticesOf(player))
    .toEqual([ENGLISH.strings.notices.suspendedUnsent]);
  arriving.resolve(undefined);
  await expect
    .poll(() => noticesOf(player))
    .toEqual([ENGLISH.strings.notices.suspended]);
  const completed = nextEvent<AttemptCompletedEvent>(
    player,
    AttemptCompletedEvent.type,
  );
  await terminateAttempt(attempt);
  expect((await completed).allSaved).toBe(true);
  const { items } = (await attemptResult(attempt)) as {
    items: { key: string; responses: unknown }[];
  };
  expect(items.find(({ key }) => key === "UPLOAD")?.responses).toEqual({
    RESPONSE: { base: { file: expect.anything() as unknown } },
  });
});

/** player/shell#File read as the candidate answers beside it */
test("a file that is still being read is not said to be saved once another answer of the question is", async () => {
  const { player } = await chooseFile();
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
  const { player, candidateSessionToken } = await chooseFile();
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
  const { player, candidateSessionToken } = await chooseFile();
  const completed = nextEvent<AttemptCompletedEvent>(
    player,
    AttemptCompletedEvent.type,
  );
  await (await candidateClient(candidateSessionToken)).end();
  expect((await completed).allSaved).toBe(false);
  expect(textOf(player, ".over")).toBe(ENGLISH.strings.player.over.ended);
});

/**
 * player/shell#Typing after Next on an item that closes
 * player/shell#Question that closes while the candidate types
 */
test("text typed after Next on an item that has closed is not recorded, and the candidate is told of which item and why, once, while what they answer next is saved", async () => {
  const { candidateSessionToken, player, client, release } =
    await typeAfterNext("Iron.");
  // The item takes one attempt, so a submission closes it.
  await client.submit(ESSAY as ItemKey, {
    save: crypto.randomUUID() as SaveId,
    revision: 0,
  });
  release();
  await expect
    .poll(() => noticesOf(player))
    .toEqual([ENGLISH.strings.notices.unsaved.closed(PLACE)]);
  const status = () => textOf(player, '[part="status"]');
  expect(status()).toBe("");
  await moveTo(candidateSessionToken, "TEXT_ENTRY");
  typeText((await whenShown(player, "input")) as HTMLInputElement, "687");
  await expect.poll(status).toBe(ENGLISH.strings.save.saved);
  expect(noticesOf(player)).toEqual([]);
});

/** player/attempt-controller#Answer with characters the kernel refuses */
test.each([
  {
    interaction: "provatia-extended-text-interaction",
    item: ESSAY,
    response: "RESPONSE" as ResponseId,
    state: ENGLISH.strings.save.saved,
  },
  {
    // It asks for a whole number, which the text is not.
    interaction: "provatia-text-entry-interaction",
    item: "TEXT_ENTRY",
    response: "TYPED" as ResponseId,
    state: ENGLISH.strings.save.unsaved,
  },
])(
  "text with half a surrogate pair and U+0000 in a $interaction is recorded, and so is what the candidate types after it",
  async ({ interaction, item, response, state }) => {
    const { candidateSessionToken } = await startAttemptOf(SAMPLE);
    await moveTo(candidateSessionToken, item);
    const player = placePlayer(candidateSessionToken);
    const field = (await whenShown(
      await whenShown(player, interaction),
      "input, textarea",
    )) as HTMLInputElement | HTMLTextAreaElement;
    const client = await candidateClient(candidateSessionToken);
    const recorded = async () => (await client.item()).responses[response];
    typeText(field, "687 \ud83d\0");
    await expect
      .poll(recorded)
      .toEqual({ base: { string: "687 \ufffd\ufffd" } });
    typeText(field, " days");
    await expect
      .poll(recorded)
      .toEqual({ base: { string: "687 \ufffd\ufffd days" } });
    await expect.poll(() => textOf(player, '[part="status"]')).toBe(state);
  },
);

/** player/shell#Save state while the candidate types */
test("the save indicator shows text just typed as being saved, and as saved once the kernel has it", async () => {
  const { candidateSessionToken } = await startAttemptOf(SAMPLE);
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
    const { attempt, candidateSessionToken } = await startAttemptOf(SAMPLE, {
      endsInSeconds: ENDING_SECONDS,
    });
    await moveTo(candidateSessionToken, ESSAY);
    const player = placePlayer(candidateSessionToken);
    const field = await fieldOf(player);
    let reports = 0;
    player.addEventListener(ResponseChangedEvent.type, () => {
      const left = textOf(player, '[part="time"]');
      if (left !== undefined && left < "00:05") {
        reports += 1;
      }
    });
    let hasEnded = false;
    player.addEventListener(AttemptCompletedEvent.type, () => {
      hasEnded = true;
    });
    // A key every 50 ms leaves no pause, so that a report is made after 5 s
    // at the most, once in the last 4, or for a second of the last 5 alone.
    const typing = setInterval(() => typeText(field, "a"), KEY_MILLISECONDS);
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
    expect(reports).toBeGreaterThanOrEqual(3);
    const { items } = (await attemptResult(attempt)) as {
      items: { key: string; responses: { RESPONSE: unknown } }[];
    };
    expect(items.find(({ key }) => key === ESSAY)?.responses.RESPONSE).toEqual({
      base: { string: expect.stringMatching(/^a+$/) as string },
    });
  },
);

/**
 * player/portable-custom-interactions#Answer that cannot be read
 * player/shell#Text that gives no answer
 */
test("text that gives no answer is told as not saved, keeps the candidate at the question where they go on at once, and then lets them go", async () => {
  const { candidateSessionToken } = await startAttemptOf(SAMPLE);
  await moveTo(candidateSessionToken, "TEXT_ENTRY");
  const player = placePlayer(candidateSessionToken);
  const field = (await whenShown(player, "input")) as HTMLInputElement;
  const status = () => textOf(player, '[part="status"]');
  const next = async () => {
    const control = await whenShown(player, '[part="next"]');
    // A press takes the focus out of the field before it clicks, and so brings
    // the words beside it.
    control.focus();
    control.click();
  };
  const requests = recordRequests();
  const moves = () => requests().filter(({ url }) => url.endsWith("/moves"));
  field.focus();
  typeText(field, "1.500");
  await next();
  await expect.poll(focusedElement).toBe(field);
  expect(moves()).toEqual([]);
  const why = ENGLISH.strings.answer.notWhole("1500");
  expect(textOf(player, '[slot="messages"]')).toBe(why);
  expect(
    field.ariaDescribedByElements?.map(({ textContent }) => textContent.trim()),
  ).toContain(why);
  expect(status()).toBe(ENGLISH.strings.save.unsaved);
  const leave = new Event("beforeunload", { cancelable: true });
  window.dispatchEvent(leave);
  expect(leave.defaultPrevented).toBe(true);
  await next();
  await expect.poll(() => moves().length).toBe(1);
  await expect.poll(status).not.toBe(ENGLISH.strings.save.unsaved);
});
