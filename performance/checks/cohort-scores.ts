/**
 * `platform/performance#Cohort scores at two sizes`, at the larger: an
 * examination closes, and its cohort scores are computed and written.
 */
import { setTimeout as sleep } from "node:timers/promises";

import type { QtiValue } from "@provatia/kernel-client";
import type { ExaminationInFull } from "@provatia/platform-client";
import { asStaff } from "@provatia/platform-testing/staff-session";

import type { Check } from "../lib/check.ts";
import { generatedPackage } from "../lib/generated-test.ts";
import { counted } from "../lib/k6.ts";
import { SMALL_TEST_ITEMS } from "../lib/kernel.ts";
import { completeAttempts, publishExamination } from "../lib/platform.ts";

/** The time to the last score written. */
const MAX_SECONDS = 60;

const OUTCOME = "STANDARDISED";

/** The correct response to each item of a generated test. */
const CORRECT: QtiValue = { base: { identifier: "ChoiceA" } };

export const cohortScores: Check = {
  environment: "platform",
  async measure(short) {
    const attempts = short ? 10 : 1000;
    const { id, entries } = await publishExamination(
      attempts,
      {
        admitted_by: "automatic",
        cohort_scores: [
          {
            method: "standardised",
            source: "SCORE",
            mean: 500,
            standard_deviation: 100,
            target: OUTCOME,
          },
        ],
      },
      generatedPackage({ items: SMALL_TEST_ITEMS, cohortOutcome: OUTCOME }),
    );
    // A cohort whose scores are all alike has none to standardise.
    await completeAttempts(
      entries.map((entry, index) =>
        index % 2 === 0 ? entry : { ...entry, response: CORRECT },
      ),
    );
    const examination = `/v1/examinations/${id}`;
    const closed = performance.now();
    await asStaff("POST", `${examination}/close`);
    for (;;) {
      const { cohort_scoring: scoring } = await asStaff<ExaminationInFull>(
        "GET",
        examination,
      );
      const seconds = (performance.now() - closed) / 1000;
      const ended = scoring?.last_computation;
      if (ended !== undefined || seconds > MAX_SECONDS) {
        const outcome =
          ended === undefined
            ? "not computed"
            : (ended.refusal?.code ?? "written");
        return [
          {
            of: "`platform/performance#Cohort scores at two sizes`",
            measured: `the scores of ${counted(attempts, "attempts")} ${outcome} ${seconds.toFixed(1)} s after the close`,
            met: outcome === "written" && seconds <= MAX_SECONDS,
          },
        ];
      }
      await sleep(500);
    }
  },
};
