import { test } from "../steps/runs.ts";
import { takeIelts } from "./ielts.ts";

test("a candidate of IELTS General Training takes Listening, Reading, and Writing in one attempt, ends, and reads the result once marked and released, as the journey sheet says", async ({
  browser,
  runs,
}) => {
  await takeIelts(runs, browser, {
    programme: "ielts-general-training",
    test: "IELTS General Training",
    lastTask: 82,
  });
});
