import { findThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import {
  CandidateClient,
  type ItemKey,
  type ResponseId,
  type SaveId,
} from "@provatia/kernel-client";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { OPERATIONS } from "@provatia/kernel-testing/test-packages";
import { expect, inject, test } from "vitest";

import "../../src/index.ts";
import "../../src/shell/later-components.ts";
import { bodyRoot, placeInPage } from "../placed-item.ts";

/**
 * The item of the operations package whose feedback, and the test's, show
 * once it is answered right and submitted.
 */
const RED_PLANET = "I2" as ItemKey;

test("the item renderer and the test feedback show the feedback the kernel returns after a submission", async () => {
  const { candidateSessionToken } = await startAttemptOf(OPERATIONS);
  const client = await CandidateClient.connect({
    baseUrl: inject("kernel"),
    candidateSessionToken,
  });
  await client.move({
    save: crypto.randomUUID() as SaveId,
    from: "I1" as ItemKey,
    move: "next",
  });
  const { revision } = await client.item();
  const saved = await client.save(RED_PLANET, {
    save: "feedback-0001" as SaveId,
    revision,
    responses: {
      ["RESPONSE" as ResponseId]: { base: { identifier: "ChoiceB" } },
    },
  });
  const submitted = await client.submit(RED_PLANET, {
    save: crypto.randomUUID() as SaveId,
    revision: saved.revision,
  });

  const item = document.createElement("provatia-item");
  item.base = inject("kernel");
  item.markup = submitted.markup;
  item.responses = submitted.responses;
  const feedback = document.createElement("provatia-test-feedback");
  feedback.base = inject("kernel");
  feedback.feedback = submitted.test_feedback;
  placeInPage(item);
  placeInPage(feedback);
  await item.updateComplete;
  await feedback.updateComplete;

  const body = bodyRoot(item);
  expect(body.textContent).toContain("Mars is the red planet.");
  expect(body.textContent).not.toContain("Think of the colour of rust.");
  expect(
    findThroughShadowRoots(feedback, ".qti-test-feedback")?.textContent,
  ).toContain("You have found the red planet.");
});
