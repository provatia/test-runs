import { nextEvent } from "@provatia/browser-testing/events";
import {
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import { providedAttempt } from "@provatia/kernel-testing/provided";
import { SubmitItemEvent } from "@provatia/player-components";
import { ENGLISH } from "@provatia/player-components/locales";
import { expect, test } from "vitest";
import { commands, userEvent } from "vitest/browser";

import { AttemptCompletedEvent } from "../../src/index.ts";
import {
  candidateClient,
  checkAnswers,
  endTest,
  interceptRequests,
  moveTo,
  noticesOf,
  placePlayer,
  recordRequests,
  textOf,
} from "./placed-player.ts";

test("a candidate completes the planets test in the player, and the kernel holds the result", async () => {
  const { attempt, candidateSessionToken } = providedAttempt("completion");
  const element = placePlayer(candidateSessionToken);
  await userEvent.click(
    await whenShown(element, '[data-choice-identifier="ChoiceB"]'),
  );
  await userEvent.click(await whenShown(element, '[part="next"]'));
  await expect
    .poll(() => textOf(element, '[slot="prompt"]'))
    .toBe("Which planet is the largest?");
  await endTest(element);
  await expect
    .poll(() => findThroughShadowRoots(element, ".qti-item-body *"))
    .toBeUndefined();
  const result = await commands.attemptResult(attempt);
  expect(result).toMatchObject({
    status: "final",
    test_outcomes: { SCORE: { base: { float: 1 } } },
  });
});

test("ending the test asked for twice ends the attempt once", async () => {
  const requests = recordRequests();
  const element = placePlayer(providedAttempt("ending").candidateSessionToken);
  const page = await checkAnswers(element);
  const end = await whenShown(page, '[part="end-test"]');
  const navigation = await whenShown(element, "provatia-navigation");
  const completed = nextEvent(element, AttemptCompletedEvent.type);
  end.click();
  end.click();
  await completed;
  // The navigation is busy until every end asked for is settled.
  await expect.poll(() => navigation.hasAttribute("busy")).toBe(false);
  const ends = requests().filter(
    ({ method, url }) => method === "POST" && url.endsWith("/end"),
  );
  expect(ends).toHaveLength(1);
});

test("a request to submit the item, as an end-attempt interaction makes, submits it after the response given before it is saved", async () => {
  const requests = recordRequests();
  const element = placePlayer(
    providedAttempt("submission").candidateSessionToken,
  );
  await userEvent.click(
    await whenShown(element, '[data-choice-identifier="ChoiceB"]'),
  );
  const item = await whenShown(element, "provatia-item");
  item.dispatchEvent(new SubmitItemEvent());
  const sent = () =>
    requests()
      .filter(({ method }) => method === "POST")
      .map(({ url }) => new URL(url).pathname.split("/").at(-1));
  await expect.poll(() => sent().includes("submission")).toBe(true);
  expect(sent().indexOf("responses")).toBeLessThan(
    sent().indexOf("submission"),
  );
  expect(sent().indexOf("responses")).not.toBe(-1);
});

/** player/rendering#End attempt */
test("activating an end-attempt interaction submits its item through the interaction, and the kernel's result records its response as true", async () => {
  const requests = recordRequests();
  const { attempt, candidateSessionToken } = providedAttempt("end-attempt");
  await moveTo(candidateSessionToken, "END_ATTEMPT");
  const element = placePlayer(candidateSessionToken);
  const hint = await whenShown(element, '[data-response-identifier="HINT"]');
  await userEvent.click(await whenShown(hint, "button"));
  const submissions = () =>
    requests().filter(
      ({ method, url }) => method === "POST" && url.endsWith("/submission"),
    );
  await expect.poll(() => submissions().length).toBe(1);
  expect(
    requests().filter(
      ({ method, url }) => method === "POST" && url.endsWith("/responses"),
    ),
  ).toEqual([]);
  const completed = nextEvent(element, AttemptCompletedEvent.type);
  await endTest(element);
  await completed;
  const { items } = (await commands.attemptResult(attempt)) as {
    items: { key: string; responses: Record<string, unknown> }[];
  };
  expect(items.find(({ key }) => key === "END_ATTEMPT")?.responses).toEqual(
    expect.objectContaining({ HINT: { base: { boolean: true } } }),
  );
});

/** player/rendering#End attempt in a part that submits simultaneously */
test("activating an end-attempt interaction in a test part that submits simultaneously submits nothing, and the item stays open", async () => {
  const requests = recordRequests();
  const { candidateSessionToken } = providedAttempt("end-attempt-simultaneous");
  const element = placePlayer(candidateSessionToken);
  const hint = await whenShown(element, '[data-response-identifier="HINT"]');
  await userEvent.click(await whenShown(hint, "button"));
  const client = await candidateClient(candidateSessionToken);
  expect(await client.item()).toMatchObject({
    submission_mode: "simultaneous",
    item_state: "interacting",
  });
  // A submission, with no save before it, would have been sent as the
  // click was handled, before the retrieval above was answered.
  expect(requests().filter(({ url }) => url.endsWith("/submission"))).toEqual(
    [],
  );
});

/**
 * player/shell#Refused response
 * player/shell#Author's message for a broken constraint
 */
test("a submission the kernel refuses for a broken constraint is told of where the candidate goes on, and the interaction shows its author's message as its description", async () => {
  const { candidateSessionToken } = providedAttempt("validated");
  // The item I5 of the operations package validates its responses.
  await moveTo(candidateSessionToken, "I5");
  const element = placePlayer(candidateSessionToken);
  await userEvent.click(
    await whenShown(element, '[data-choice-identifier="ChoiceA"]'),
  );
  const item = await whenShown(element, "provatia-item");
  item.dispatchEvent(new SubmitItemEvent());
  await expect
    .poll(() => noticesOf(element))
    .toEqual([ENGLISH.strings.notices.invalid]);
  const interaction = await whenShown(
    element,
    '[data-response-identifier="RESPONSE"]',
  );
  const messages = interaction.querySelector(':scope > [slot="messages"]');
  await expect
    .poll(() => messages?.textContent.trim())
    .toBe("Choose two answers");
  const internals = (interaction as unknown as { internals: ElementInternals })
    .internals;
  expect(internals.ariaInvalid).toBe("true");
  expect(internals.ariaDescribedByElements).toEqual([messages]);
});

/**
 * player/shell#Author's message for a broken constraint
 */
test("a move on in a linear part, which submits the item, is refused as its submission is, and the interaction shows its author's message", async () => {
  const element = placePlayer(
    providedAttempt("validated-moving-on").candidateSessionToken,
  );
  await userEvent.click(
    await whenShown(element, '[data-choice-identifier="ChoiceA"]'),
  );
  await userEvent.click(await whenShown(element, '[part="next"]'));
  await expect
    .poll(() => noticesOf(element))
    .toEqual([
      ENGLISH.strings.notices.noReturn,
      ENGLISH.strings.notices.invalid,
    ]);
  const interaction = await whenShown(
    element,
    '[data-response-identifier="RESPONSE"]',
  );
  const messages = interaction.querySelector(':scope > [slot="messages"]');
  await expect
    .poll(() => messages?.textContent.trim())
    .toBe("Choose two answers");
});

/** player/shell#Going on past a response no longer sent */
test("pressing Next while an intermediary has refused the save of a response keeps the item and tells the candidate to give it again", async () => {
  interceptRequests(
    ({ method, url }) => method === "POST" && url.endsWith("/responses"),
    () =>
      Promise.resolve(
        new Response("<html><body>413 Request Entity Too Large</body></html>", {
          status: 413,
          headers: { "Content-Type": "text/html" },
        }),
      ),
  );
  const requests = recordRequests();
  const element = placePlayer(providedAttempt("unsent").candidateSessionToken);
  await userEvent.click(
    await whenShown(element, '[data-choice-identifier="ChoiceB"]'),
  );
  await userEvent.click(await whenShown(element, '[part="next"]'));
  await expect
    .poll(() => noticesOf(element))
    .toEqual([ENGLISH.strings.notices.unsent]);
  expect(textOf(element, '[part="status"]')).toBe(ENGLISH.strings.save.unsaved);
  expect(textOf(element, '[slot="prompt"]')).toBe(
    "Which planet is known as the red planet?",
  );
  expect(
    requests().filter(
      ({ method, url }) => method === "POST" && url.endsWith("/moves"),
    ),
  ).toEqual([]);
});
