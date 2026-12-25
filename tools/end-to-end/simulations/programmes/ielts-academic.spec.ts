import { test } from "@playwright/test";

import { TIME_ZONE } from "../../steps/simulation.ts";
import { takeIelts } from "./ielts.ts";

test.use({ timezoneId: TIME_ZONE });

test("a candidate of IELTS Academic takes Listening, Reading, and Writing in one attempt, ends, and reads the result once marked and released, as the journey sheet says", async ({
  browser,
}) => {
  await takeIelts(browser, {
    programme: "ielts-academic",
    test: "IELTS Academic",
    lastTask: 82,
  });
});
