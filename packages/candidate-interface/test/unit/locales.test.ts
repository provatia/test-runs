import { pairs } from "@provatia/platform-testing/string-pairs";
import { expect, test } from "vitest";

import { BOARD_STRINGS } from "../../src/locales/board.ts";
import { COMMENT_STRINGS } from "../../src/locales/comments.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
import { REPORT_STRINGS } from "../../src/locales/report.ts";

/** platform/candidate-interface#Unknown code at home */
test("only the pages that an invigilator serves speak of one", () => {
  const strays = [ENGLISH, INDONESIAN].flatMap((strings) => {
    const { waiting, start, deviceCheck, ...others } = strings;
    // What a waiting candidate reads of their result does not hang on who
    // admits them.
    const { resultReleased, resultAtEnd, resultTold } = waiting;
    const texts = pairs(
      {},
      {
        ...others,
        waiting: { resultReleased, resultAtEnd, resultTold },
        start: { suspended: start.suspended, ...start.automatic },
        deviceCheck: deviceCheck.automatic,
      },
    );
    return texts.filter(([, text]) => /invigilator|pengawas/i.test(text));
  });
  expect(strays).toEqual([]);
});

/** platform/candidate-interface#Start after a withdrawal */
test("a candidate who was not let in is promised no use of a code that a withdrawal refuses", () => {
  const promises = [ENGLISH, INDONESIAN]
    .map(({ refused }) => refused.explanation)
    .filter((explanation) => /again|lagi/i.test(explanation));
  expect(promises).toEqual([]);
});

test("in Indonesian, a score is skor, a mark is nilai, and a result is neither", () => {
  const strays = [
    ...pairs(ENGLISH, INDONESIAN),
    ...pairs(BOARD_STRINGS.en, BOARD_STRINGS.id),
    ...pairs(COMMENT_STRINGS.en, COMMENT_STRINGS.id),
    ...pairs(REPORT_STRINGS.en, REPORT_STRINGS.id),
  ].filter(
    ([english, indonesian]) =>
      (/\bnilai/i.test(indonesian) && !/\bmark/i.test(english)) ||
      (/\bskor/i.test(indonesian) && !/\bscore/i.test(english)),
  );
  expect(strays).toEqual([]);
});
