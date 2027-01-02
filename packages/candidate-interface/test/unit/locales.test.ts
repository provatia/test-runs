import { pairs } from "@provatia/platform-testing/string-pairs";
import { expect, test } from "vitest";

import { ATTEMPT_STRINGS } from "../../src/locales/attempt.ts";
import { BOARD_STRINGS } from "../../src/locales/board.ts";
import { COMMENT_STRINGS } from "../../src/locales/comments.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
import { REPORT_STRINGS } from "../../src/locales/report.ts";

/** Every text in English beside the one in Indonesian. */
const PAIRS = [
  ...pairs(ENGLISH, INDONESIAN),
  ...pairs(ATTEMPT_STRINGS.en, ATTEMPT_STRINGS.id),
  ...pairs(BOARD_STRINGS.en, BOARD_STRINGS.id),
  ...pairs(COMMENT_STRINGS.en, COMMENT_STRINGS.id),
  ...pairs(REPORT_STRINGS.en, REPORT_STRINGS.id),
];

/** platform/candidate-interface#Unknown code at home */
test("only the pages that an invigilator serves speak of one", () => {
  const strays = [ENGLISH, INDONESIAN].flatMap((strings) => {
    const { start, deviceCheck, ...others } = strings;
    const texts = pairs(
      {},
      {
        ...others,
        waiting: {},
        start: { suspended: start.suspended, ...start.automatic },
        deviceCheck: deviceCheck.automatic,
      },
    );
    return texts.filter(([, text]) => /invigilator|pengawas/i.test(text));
  });
  expect(strays).toEqual([]);
});

/** platform/candidate-interface#Whom a candidate is told to ask */
test("a page that tells the candidate to ask names whoever gave them the access code", () => {
  const strays = [
    ...pairs({}, ENGLISH).filter(([, text]) =>
      /\bask your (?!invigilator)/i.test(text),
    ),
    ...pairs({}, INDONESIAN).filter(([, text]) =>
      /\bminta penyelenggara\b/i.test(text),
    ),
  ];
  expect(strays).toEqual([]);
});

/** platform/candidate-interface#Start after a withdrawal */
test("a candidate who was not let in is promised no use of a code that a withdrawal refuses", () => {
  const promises = [ENGLISH, INDONESIAN]
    .map(({ refused }) => refused.explanation)
    .filter((explanation) => /again|lagi/i.test(explanation));
  expect(promises).toEqual([]);
});

test("no text is left in English", () => {
  const strays = PAIRS.filter(
    ([english, indonesian]) => english === indonesian,
  );
  expect(strays).toEqual([]);
});

test("in Indonesian, a score is skor, a mark is nilai, and a result is neither", () => {
  const strays = PAIRS.filter(
    ([english, indonesian]) =>
      (/\bnilai/i.test(indonesian) && !/\bmark/i.test(english)) ||
      (/\bskor/i.test(indonesian) && !/\bscore/i.test(english)),
  );
  expect(strays).toEqual([]);
});

test("in Indonesian, an attempt is kesempatan, and a browser is browser", () => {
  const strays = PAIRS.filter(([, indonesian]) =>
    /percobaan|peramban/i.test(indonesian),
  );
  expect(strays).toEqual([]);
});

test.each([
  ["first", /\bfirst\b/i, /\b(?:pertama|dulu)\b/i],
  ["last", /\blast\b/i, /\bterakhir\b/i],
  [
    "all",
    /\b(?:all|each|every|everyone|everything|whole)\b/i,
    /\b(?:semua|semuanya|seluruh|setiap|tiap)\b/i,
  ],
  [
    "not",
    /\b(?:cannot|never|no|nobody|none|not|nothing|unanswered|without)\b/i,
    /\b(?:belum|bukan|jangan|tanpa|tidak)\b/i,
  ],
])(
  "a text that says %s in one language says so in the other",
  (_, english, indonesian) => {
    const strays = PAIRS.filter(
      ([one, other]) => english.test(one) !== indonesian.test(other),
    );
    expect(strays).toEqual([]);
  },
);
