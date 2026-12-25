/**
 * Each reference simulation taken by candidates from the access code to
 * the end page by each hand: the keyboard alone, and touch on a small
 * screen. Each answers every kind of interaction its package holds, and
 * every screen met is checked as that hand needs it.
 */
import {
  type BrowserContextOptions,
  expect,
  type Page,
  test,
} from "@playwright/test";

import { type Hand, keyboard, touch } from "../steps/hands.ts";
import {
  givePnp,
  KEYWORDS_IN_INDONESIAN,
  newPage,
  publishExamination,
  TIME_ZONE,
} from "../steps/simulation.ts";
import { chooseFor } from "../steps/staff.ts";
import { kindsOfPackage, take } from "../steps/take.ts";

test.use({ timezoneId: TIME_ZONE });
test.describe.configure({ mode: "parallel" });

/** What an entry holds beyond its candidate. */
interface Entry {
  /** A context variable of the entry, its values, and their type. */
  readonly chosen?: readonly [
    string,
    readonly string[],
    ("identifiers" | "float")?,
  ];
  /** The PNP document of its candidate. */
  readonly pnp?: string;
}

/**
 * Each reference simulation, by its directory and its test, with the
 * settings of its examination and the entries whose attempts by one hand
 * between them present every kind of interaction of its package. The one
 * whose questions hold a candidate the longest comes first, so that the
 * run does not end on it alone.
 */
const PROGRAMMES: readonly {
  readonly programme: string;
  readonly test: string;
  readonly settings?: Partial<Parameters<typeof publishExamination>[1]>;
  readonly entries?: readonly Entry[];
}[] = [
  {
    programme: "eps-topik",
    test: "EPS-TOPIK",
    settings: { finalWhenChosen: true },
  },
  { programme: "tbs-lpdp", test: "TBS LPDP" },
  { programme: "skd-cpns", test: "SKD CPNS" },
  { programme: "seleksi-kedinasan", test: "Seleksi Kedinasan" },
  {
    programme: "simak-ui",
    test: "SIMAK UI",
    settings: { checksMicrophone: true },
  },
  {
    programme: "skb-cpns",
    test: "SKB CPNS",
    entries: [{ chosen: ["SKD", ["440"], "float"] }],
  },
  {
    programme: "ielts-academic",
    test: "IELTS Academic",
    settings: { offersSupports: true },
  },
  {
    programme: "ielts-general-training",
    test: "IELTS General Training",
    settings: { offersSupports: true },
  },
  {
    programme: "ielts-for-ukvi",
    test: "IELTS for UKVI",
    settings: { offersSupports: true },
    entries: [
      { chosen: ["CHOSEN_PARTS", ["reading-academic", "writing-academic"]] },
    ],
  },
  {
    programme: "jft-basic",
    test: "JFT-Basic",
    entries: [{ pnp: KEYWORDS_IN_INDONESIAN }],
  },
  { programme: "jlpt", test: "JLPT" },
  { programme: "pppk", test: "PPPK" },
  { programme: "tka", test: "TKA" },
  { programme: "utbk-snbt", test: "UTBK SNBT" },
  { programme: "tka-sd-smp", test: "TKA SD/MI and SMP/MTs" },
  { programme: "toefl-itp", test: "TOEFL ITP" },
  {
    programme: "ukbi-adaptif",
    test: "UKBI Adaptif",
    entries: [{}, { chosen: ["CHOSEN_PARTS", ["menulis", "berbicara"]] }],
  },
  {
    programme: "toeic",
    test: "TOEIC",
    entries: [
      { chosen: ["CHOSEN_PARTS", ["listening", "reading"]] },
      {
        chosen: [
          "CHOSEN_PARTS",
          ["speaking", "writing-sentences", "writing-tasks"],
        ],
      },
    ],
  },
  { programme: "toefl-ibt", test: "TOEFL iBT" },
  {
    programme: "pte-academic",
    test: "PTE Academic",
    settings: { checksMicrophone: true },
  },
];

/** The names of the candidates of an examination. */
const NAMES = ["Ani Wulandari", "Budi Santoso", "Citra Lestari", "Dewi Utami"];

/** The hands, each with the browser context it takes an attempt in. */
const HANDS: readonly {
  readonly name: string;
  readonly on: (page: Page) => Promise<Hand>;
  readonly context: BrowserContextOptions;
}[] = [
  { name: "the keyboard alone", on: keyboard, context: {} },
  {
    name: "touch on a small screen",
    on: touch,
    // A small phone, as the player's tests take it.
    context: {
      viewport: { width: 320, height: 560 },
      hasTouch: true,
      isMobile: true,
    },
  },
];

for (const { programme, test: title, settings, entries = [{}] } of PROGRAMMES) {
  // player/accessibility#Keyboard-only candidate
  test(`candidates of ${title} take it from the access code to the end page by the keyboard alone and by touch on a small screen, answering every kind of question of its package`, async ({
    browser,
  }) => {
    const mark = crypto.randomUUID().slice(0, 8);
    const attempts = HANDS.flatMap((hand) =>
      entries.map((entry) => ({ hand, entry })),
    ).map((attempt, index) => ({
      ...attempt,
      candidate: {
        name: NAMES[index] ?? "",
        reference: `${mark}-${String(index + 1)}`,
      },
    }));
    const { administrator, id, codeOf } = await publishExamination(browser, {
      programme,
      test: title,
      candidates: attempts.map(({ candidate }) => candidate),
      mark,
      ...settings,
    });
    for (const { entry, candidate } of attempts) {
      if (entry.chosen !== undefined) {
        const [variable, values, type] = entry.chosen;
        await chooseFor(administrator, id, candidate, [variable, values], type);
      }
      if (entry.pnp !== undefined) {
        await givePnp(administrator, candidate.reference, entry.pnp);
      }
    }
    const wanted = kindsOfPackage(programme);
    // Side by side, since a question may hold each for as long as its
    // recording plays.
    await Promise.all(
      HANDS.map((hand) =>
        test.step(hand.name, async () => {
          const answered = new Set<string>();
          for (const attempt of attempts.filter((each) => each.hand === hand)) {
            const page = await newPage(browser, hand.context);
            for (const kind of await take(
              page,
              await hand.on(page),
              codeOf(attempt.candidate),
              wanted,
            )) {
              answered.add(kind);
            }
          }
          expect(
            [...wanted].filter((kind) => !answered.has(kind)),
            `kinds of question not met by ${hand.name}`,
          ).toEqual([]);
        }),
      ),
    );
  });
}
