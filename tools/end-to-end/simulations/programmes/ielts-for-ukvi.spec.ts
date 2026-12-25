import { test } from "@playwright/test";

import { TIME_ZONE } from "../../steps/simulation.ts";
import { takeIelts } from "./ielts.ts";

test.use({ timezoneId: TIME_ZONE });

test("a candidate of IELTS for UKVI in its Academic form takes Listening, Reading, and Writing in one attempt, ends, and reads the result once marked and released, as the journey sheet says", async ({
  browser,
}) => {
  await takeIelts(browser, {
    programme: "ielts-for-ukvi",
    test: "IELTS for UKVI",
    // The Reading of General Training stands between, which a candidate of
    // the Academic form does not meet.
    lastTask: 122,
    chosen: ["Reading, Academic", "Writing, Academic"],
  });
});
