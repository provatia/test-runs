import { CandidateClient } from "@provatia/kernel-client";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { OPERATIONS, PLANETS } from "@provatia/kernel-testing/test-packages";
import { expect, inject, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ResponseChangedEvent } from "../../src/index.ts";
import { bodyRoot, placeInPage } from "../placed-item.ts";

/**
 * player/rendering#Content stylesheet
 */
test("the item renderer shows an item with its stylesheet, which reaches its content and nothing outside it", async () => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  const client = await CandidateClient.connect({
    baseUrl: inject("kernel"),
    candidateSessionToken,
  });
  const item = document.createElement("provatia-item");
  item.base = inject("kernel");
  item.markup = (await client.item()).markup;
  placeInPage(item);
  await item.updateComplete;

  const root = bodyRoot(item);
  const choices = root.querySelector("provatia-choice-interaction");
  // The prompt is rendered into the component's children, which its part
  // `prompt` shows through a slot.
  expect(choices?.querySelector('[slot="prompt"]')?.textContent.trim()).toBe(
    "Which planet is known as the red planet?",
  );
  const image = root.querySelector("img");
  await expect
    .poll(() => image?.complete && image.naturalWidth)
    .toBeGreaterThan(0);
  expect(image?.alt).toBe("A rust-coloured planet lit from the upper left");
  // The item's stylesheet, loaded from the kernel, applies to its content
  // and to nothing outside it.
  const backdrop = root.querySelector(".backdrop");
  await expect
    .poll(() => backdrop && getComputedStyle(backdrop).backgroundColor)
    .toBe("rgb(10, 12, 32)");
  const outside = document.createElement("div");
  outside.className = "backdrop";
  placeInPage(outside);
  expect(getComputedStyle(outside).backgroundColor).toBe("rgba(0, 0, 0, 0)");
});

/** player/rendering#Printed variable */
test("the item renderer shows the value the kernel returns for a printed template variable", async () => {
  const { candidateSessionToken } = await startAttemptOf(OPERATIONS);
  const client = await CandidateClient.connect({
    baseUrl: inject("kernel"),
    candidateSessionToken,
  });
  const item = document.createElement("provatia-item");
  item.base = inject("kernel");
  item.markup = (await client.item()).markup;
  placeInPage(item);
  await item.updateComplete;
  expect(bodyRoot(item).querySelector("p")?.textContent.trim()).toBe(
    "Your report on Mars has at most 4 pages.",
  );
});

/** player/composition#One item inside a lesson page */
test("the item renderer placed alone shows an item view and gives the host the candidate's responses as events", async () => {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  const client = await CandidateClient.connect({
    baseUrl: inject("kernel"),
    candidateSessionToken,
  });
  const view = await client.item();
  const lesson = document.createElement("article");
  const item = document.createElement("provatia-item");
  item.base = inject("kernel");
  item.markup = view.markup;
  item.stimuli = view.stimuli;
  item.rubricBlocks = view.rubric_blocks;
  item.responses = view.responses;
  const given: ResponseChangedEvent[] = [];
  lesson.addEventListener(ResponseChangedEvent.type, (event) => {
    given.push(event);
  });
  lesson.append(item);
  placeInPage(lesson);
  await item.updateComplete;
  const choice = bodyRoot(item)
    .querySelector("provatia-choice-interaction")
    ?.shadowRoot?.querySelector<HTMLElement>(
      '[data-choice-identifier="ChoiceB"]',
    );
  if (choice == null) {
    throw new Error("the item renderer shows no choice ChoiceB");
  }
  await userEvent.click(choice);
  expect(given.map(({ identifier, value }) => ({ identifier, value }))).toEqual(
    [{ identifier: "RESPONSE", value: { base: { identifier: "ChoiceB" } } }],
  );
});
