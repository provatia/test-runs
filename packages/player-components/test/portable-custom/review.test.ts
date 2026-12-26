/**
 * A portable custom interaction in the review of a completed attempt: the
 * status and the state it is constructed with.
 */
import { findThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import type {
  AttemptReview,
  ItemKey,
  ResponseId,
} from "@provatia/kernel-client";
import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import {
  type Report,
  reportCount,
  reportsUntil,
} from "@provatia/player-testing/api-reports";
import { beforeAll, expect, test, vi } from "vitest";
import { commands, page } from "vitest/browser";

import "../../src/index.ts";
import { ResponseChangedEvent } from "../../src/index.ts";
import "../../src/shell/later-components.ts";
import { placeInPage } from "../placed-item.ts";
import { KERNEL_ORIGIN } from "./origins.ts";
import { itemMarkup, portableInteraction } from "./placed-interaction.ts";

beforeAll(async () => {
  await commands.standIn();
  await commands.recordApiReports();
});

/**
 * player/portable-custom-interactions#Item reviewed
 */
test("a reviewed interaction is constructed with its state and the status review, and with solution beside the correct response, and no response it reports is saved", async () => {
  const review: AttemptReview = {
    attempt: "att_06hzp1s9q4d4m8qz7v3d5r8tvw" as AttemptReview["attempt"],
    state: "completed",
    version: 4,
    position_change: "ended",
    awaiting_stage: false,
    remaining_times: [],
    time_warning_minutes: 5,
    asset_urls_valid_seconds: 5400,
    result_status: "final",
    review_policy: "responses_and_solutions",
    test_feedback: [],
    not_presented: [],
    not_reviewable: [],
    items: [
      {
        item: "MOON" as ItemKey,
        number: 1,
        markup: itemMarkup("api"),
        stimuli: [],
        responses: {
          ["RESPONSE" as ResponseId]: { base: { string: "Deimos" } },
        },
        correct_responses: {
          ["RESPONSE" as ResponseId]: { base: { string: "Phobos" } },
        },
        outcomes: { SCORE: { base: { float: 0 } } },
        portable_custom_interactions: [
          portableInteraction("api", {
            state: JSON.stringify({ text: "Deimos" }),
          }),
        ],
      },
    ],
  };
  const count = await reportCount();
  const element = document.createElement("provatia-review");
  element.base = KERNEL_ORIGIN;
  element.review = review;
  placeInPage(element);
  const constructed = await vi.waitFor(
    async () => {
      const received = (await reportsUntil(count, "getInstance"))
        .filter((report: Report) => report.method === "getInstance")
        .map((report: Report) => report.received);
      if (received.length < 2) {
        throw new Error("the review has constructed one interaction");
      }
      return received;
    },
    { timeout: MAX_WAIT_MILLISECONDS },
  );
  expect(
    constructed.map((received) => [
      received?.["status"],
      received?.["boundTo"],
      received?.["state"],
    ]),
  ).toEqual(
    expect.arrayContaining([
      [
        "review",
        { base: { string: "Deimos" } },
        JSON.stringify({ text: "Deimos" }),
      ],
      ["solution", { base: { string: "Phobos" } }, undefined],
    ]),
  );
  // The interaction reports a response; once the frame has answered a
  // reading asked after it, the review has dispatched nothing to save.
  const changes: Event[] = [];
  document.addEventListener(ResponseChangedEvent.type, (event) => {
    changes.push(event);
  });
  // The first interaction the review shows is the candidate's.
  const reviewed = findThroughShadowRoots(
    element,
    "provatia-portable-custom-interaction",
  ) as
    HTMLElementTagNameMap["provatia-portable-custom-interaction"] | undefined;
  const frame = reviewed?.shadowRoot?.querySelector("iframe");
  if (!reviewed || !frame) {
    throw new Error("the review shows no portable custom interaction");
  }
  await page
    .frameLocator(page.elementLocator(frame))
    .getByLabelText("Answer")
    .fill("Titan");
  await reviewed.readResponse();
  expect(changes).toEqual([]);
});
