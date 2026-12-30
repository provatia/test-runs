import { takenByEachHand } from "../steps/each-hand.ts";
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
    scores: [
      ["CEFR", "B1"],
      ["Listening", "2 of 9"],
      ["Reading", "1 of 9"],
      ["Writing", "9 of 9"],
    ],
  });
});

takenByEachHand({
  programme: "ielts-general-training",
  test: "IELTS General Training",
  offersSupports: true,
});
