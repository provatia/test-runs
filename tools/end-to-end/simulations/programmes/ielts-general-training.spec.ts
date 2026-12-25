import { test } from "@playwright/test";

import { exposureLimitRun } from "../steps/delivery.ts";
import { TIME_ZONE } from "../../steps/simulation.ts";
import { takeIelts } from "./ielts.ts";

test.use({ timezoneId: TIME_ZONE });

test("a candidate of IELTS General Training takes Listening, Reading, and Writing in one attempt, ends, and reads the result once marked and released, as the journey sheet says", async ({
  browser,
}) => {
  await takeIelts(browser, {
    programme: "ielts-general-training",
    test: "IELTS General Training",
    lastTask: 82,
    ownRuns: (runs) =>
      exposureLimitRun(runs, browser, {
        programme: "ielts-general-training",
        test: "IELTS General Training",
        section: "READING",
      }),
  });
});
