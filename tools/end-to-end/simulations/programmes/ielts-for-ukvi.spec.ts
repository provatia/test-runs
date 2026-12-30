import { takenByEachHand } from "../steps/each-hand.ts";
import { test } from "../steps/runs.ts";
import { takeIelts } from "./ielts.ts";

test("a candidate of IELTS for UKVI in its Academic form takes Listening, Reading, and Writing in one attempt, ends, and reads the result once marked and released, as the journey sheet says", async ({
  browser,
  runs,
}) => {
  await takeIelts(runs, browser, {
    programme: "ielts-for-ukvi",
    test: "IELTS for UKVI",
    // The Reading of General Training stands between, which a candidate of
    // the Academic form does not meet.
    lastTask: 122,
    chosen: ["Reading, Academic", "Writing, Academic"],
    scores: [
      ["Listening", "2 of 9"],
      ["Reading", "1.5 of 9"],
      ["Writing", "9 of 9"],
      ["Writing, CEFR", "C2"],
    ],
  });
});

takenByEachHand({
  programme: "ielts-for-ukvi",
  test: "IELTS for UKVI",
  offersSupports: true,
  entries: [{ needed: { parts: ["Reading, Academic", "Writing, Academic"] } }],
});
