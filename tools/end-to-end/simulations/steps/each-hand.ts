/**
 * A reference simulation taken by candidates from the access code to the
 * end page by each hand: the keyboard alone, and touch on a small screen.
 * Each answers every kind of interaction its package holds, and every screen
 * met is checked as that hand needs it.
 */
import {
  test as base,
  type Browser,
  type BrowserContextOptions,
  expect,
  type Page,
} from "@playwright/test";

import { type Hand, keyboard, touch } from "../../steps/hands.ts";
import { newPage, publishExamination } from "../../steps/simulation.ts";
import { giveAccessNeeds, giveNeeded, type Needed } from "../../steps/staff.ts";
import { kindsOfPackage, take } from "../../steps/take.ts";

/**
 * A test whose staff have a browser of their own, Chromium in every project:
 * WebKit keeps no `Secure` cookie, as that of a staff session is, of an
 * address without TLS, and the suite is served at one.
 */
const test = base.extend<object, { staffBrowser: Browser }>({
  staffBrowser: [
    async ({ playwright }, use) => {
      const browser = await playwright.chromium.launch();
      await use(browser);
      await browser.close();
    },
    { scope: "worker" },
  ],
});

/** What an entry holds beyond its candidate. */
interface Entry {
  /** What the test needs of its candidate. */
  readonly needed?: Needed;
  /** The PNP document of its candidate. */
  readonly pnp?: string;
}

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

/**
 * Has the test `test` of `programme` taken by each hand, in an examination
 * with `settings`: the journey of the programme has one of its own, whose
 * ranks and admission more candidates would change. The attempts of the
 * `entries` by one hand between them present every kind of interaction of its
 * package.
 */
export function takenByEachHand({
  entries = [{}],
  ...settings
}: Omit<Parameters<typeof publishExamination>[1], "candidates" | "mark"> & {
  readonly entries?: readonly Entry[];
}): void {
  // player/accessibility#Keyboard-only candidate
  // platform/candidate-interface#Test taken in the engines of Firefox and Safari
  test(`candidates of ${settings.test} take it from the access code to the end page by the keyboard alone and by touch on a small screen, answering every kind of question of its package`, async ({
    browser,
    browserName,
    staffBrowser,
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
    const { administrator, id, codeOf } = await publishExamination(
      staffBrowser,
      {
        ...settings,
        candidates: attempts.map(({ candidate }) => candidate),
        mark,
      },
    );
    for (const { entry, candidate } of attempts) {
      if (entry.needed !== undefined) {
        await giveNeeded(administrator, id, candidate, entry.needed);
      }
      if (entry.pnp !== undefined) {
        await giveAccessNeeds(administrator, candidate, entry.pnp);
      }
    }
    const wanted = kindsOfPackage(settings.programme);
    // Side by side, since a question may hold each for as long as its
    // recording plays.
    await Promise.all(
      HANDS.map((hand) =>
        test.step(hand.name, async () => {
          const answered = new Set<string>();
          for (const attempt of attempts.filter((each) => each.hand === hand)) {
            const page = await newPage(browser, {
              ...hand.context,
              // Playwright gives Firefox no phone's viewport.
              ...(browserName === "firefox" && { isMobile: false }),
            });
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
