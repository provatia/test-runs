/**
 * The language of the pages, in a browser that prefers English: the one the
 * candidate's PNP document asks for, and the one they choose.
 */
import { expect, test } from "@playwright/test";
import { stringsOutsideLocale } from "@provatia/platform-testing/screen-check";
import { refusal } from "@provatia/platform-testing/stand-in";
import { INDONESIAN as PLAYER_INDONESIAN } from "@provatia/player-components/locales";

import { ENTRY_TOKEN_KEY } from "../../src/entry/flow.ts";
import { BOARD_STRINGS } from "../../src/locales/board.ts";
import { ENGLISH } from "../../src/locales/english.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
import { REPORT_STRINGS } from "../../src/locales/report.ts";
import { expectPage, PAGES } from "../page.ts";
import {
  ADMITTED,
  answerWith,
  entered,
  ITEM_TEXT,
  OPEN_ATTEMPT,
  REFUSED,
  WAITING,
} from "./stand-in.ts";
import { CODE, WITH_CODE } from "./states.ts";

/** What an entry reads whose PNP document asks for Javanese, then Indonesian. */
const ASKS_FOR_INDONESIAN = { interface_languages: ["jv", "id"] };

/** platform/candidate-interface#PNP document over the browser */
test("a candidate whose PNP document asks for Indonesian reads the pages and the player in it, after a reload too, and the entry page after a refusal in the browser's", async ({
  page,
}) => {
  const entry = { ...ADMITTED, ...ASKS_FOR_INDONESIAN };
  await answerWith(page, {
    ...OPEN_ATTEMPT,
    "POST /v1/entry": entered(entry),
    "GET /v1/entry": { ...entry, attempt_open: true },
  });
  const html = page.locator("html");
  const item = page.locator("provatia-item [part=body]");
  await page.goto(PAGES);
  await expect(html).toHaveAttribute("lang", "en");
  await page.goto(WITH_CODE);
  await expectPage(page, INDONESIAN.start.heading(entry.name));
  await expect(html).toHaveAttribute("lang", "id");
  await page.getByRole("button", { name: INDONESIAN.start.start }).click();
  await expect(item).toBeVisible();
  expect(
    await stringsOutsideLocale(
      page,
      { pages: INDONESIAN, player: PLAYER_INDONESIAN.strings },
      ITEM_TEXT,
    ),
  ).toEqual([]);

  // A page loaded again reads the language with the entry.
  await page.reload();
  await expect(item).toBeVisible();
  await expect(html).toHaveAttribute("lang", "id");

  // platform/candidate-interface#Refused while the page asks nothing
  await answerWith(page, {
    "GET /v1/entry": { ...REFUSED, ...ASKS_FOR_INDONESIAN },
  });
  await page.reload();
  await expectPage(page, INDONESIAN.refused.title);
  await expect(html).toHaveAttribute("lang", "id");
  await page.getByRole("button", { name: INDONESIAN.toEntry }).click();
  await expectPage(page, ENGLISH.entry.title);
  await expect(html).toHaveAttribute("lang", "en");
});

test.describe("in a browser that prefers Indonesian", () => {
  test.use({ locale: "id" });

  /** platform/candidate-interface#Entry page heard in Firefox */
  test("the entry page states its language before its heading is there", async ({
    page,
  }) => {
    await page.addInitScript(() => {
      const changes: string[] = [];
      Object.assign(globalThis, { changes });
      const observer = new MutationObserver((records) => {
        for (const { type, addedNodes } of records) {
          if (type === "attributes") {
            changes.push(document.documentElement.lang);
          } else if (
            Array.from(addedNodes).some(
              (node) =>
                node instanceof Element &&
                (node.matches("h1") || node.querySelector("h1") !== null),
            )
          ) {
            changes.push("heading");
          }
        }
      });
      observer.observe(document, {
        subtree: true,
        attributeFilter: ["lang"],
      });
      const attachShadow = Object.getOwnPropertyDescriptor(
        Element.prototype,
        "attachShadow",
      )?.value as Element["attachShadow"];
      Element.prototype.attachShadow = function (options) {
        const root = attachShadow.call(this, options);
        observer.observe(root, { subtree: true, childList: true });
        return root;
      };
    });
    await answerWith(page, {});
    await page.goto(PAGES);
    await expectPage(page, INDONESIAN.entry.title);
    expect(
      await page.evaluate(
        () => (globalThis as unknown as { changes: string[] }).changes[0],
      ),
    ).toBe("id");
  });
});

/**
 * platform/candidate-interface#Language chosen before the access code
 * platform/candidate-interface#Candidate who reads Indonesian in a browser that prefers English
 */
test("a candidate who chooses Indonesian keeps what they typed and the focus on the choice, and reads every page after it in Indonesian, one loaded again, the score board, and the lookup page included", async ({
  page,
}) => {
  await answerWith(page, {
    "POST /v1/entry": entered(WAITING),
    "GET /v1/entry": WAITING,
  });
  const choice = page.getByRole("combobox");
  /** Chooses `language`, as a keyboard reaches the choice. */
  const choose = async (language: "en" | "id") => {
    await choice.focus();
    await choice.selectOption(language);
  };
  await page.goto(PAGES);
  await page.getByLabel(ENGLISH.entry.accessCode).fill("7K3M");
  await choose("id");
  await expectPage(page, INDONESIAN.entry.title);
  await expect(choice).toBeFocused();
  const field = page.getByLabel(INDONESIAN.entry.accessCode);
  await expect(field).toHaveValue("7K3M");
  await field.fill(CODE);
  await expectPage(page, INDONESIAN.waiting.heading(WAITING.name));

  await choose("en");
  await expectPage(page, ENGLISH.waiting.heading(WAITING.name));
  await choose("id");
  await expectPage(page, INDONESIAN.waiting.heading(WAITING.name));
  await expect(choice).toBeFocused();
  await page.reload();
  await expectPage(page, INDONESIAN.waiting.heading(WAITING.name));
  await expect(page.locator("html")).toHaveAttribute("lang", "id");

  await answerWith(page, {
    "GET /v1/score-boards/exm_1": refusal(404, "not_found"),
  });
  await page.goto(`${PAGES}board.html#exm_1`);
  await expectPage(page, BOARD_STRINGS.id.gone.title);
  await page.goto("/reports/");
  await expectPage(page, REPORT_STRINGS.id.lookUp.title);
  await choose("en");
  await expectPage(page, REPORT_STRINGS.en.lookUp.title);
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
});

/** platform/candidate-interface#Language chosen on a closed examination */
test("a closed examination says so in the language chosen, as does the entry page it leads back to", async ({
  page,
}) => {
  await answerWith(page, {
    "POST /v1/entry": entered({ ...WAITING, examination_state: "closed" }),
  });
  await page.goto(WITH_CODE);
  await expectPage(page, ENGLISH.closed.title);
  await page.getByRole("combobox").selectOption("id");
  await expectPage(page, INDONESIAN.closed.title);
  await page.getByRole("button", { name: INDONESIAN.toEntry }).click();
  await expectPage(page, INDONESIAN.entry.title);
});

test("a language chosen while the page after the access code loads is that of the page, which is shown", async ({
  page,
}) => {
  await answerWith(page, { "POST /v1/entry": entered(WAITING) });
  await page.goto(PAGES);
  await expectPage(page, ENGLISH.entry.title);
  const loaded = Promise.withResolvers<undefined>();
  // The strings of the pages after the code; what decides which comes first.
  const strings = "**/assets/english-*.js";
  await page.route(strings, async (route) => {
    await loaded.promise;
    await route.fallback();
  });
  const asked = page.waitForRequest(strings);
  await page.getByLabel(ENGLISH.entry.accessCode).fill(CODE);
  await asked;
  // The page keeps the entry token as it asks for the page after the code.
  await page.waitForFunction(
    (key) => sessionStorage.getItem(key) !== null,
    ENTRY_TOKEN_KEY,
  );
  await page.getByRole("combobox").selectOption("id");
  loaded.resolve(undefined);

  await expectPage(page, INDONESIAN.waiting.heading(WAITING.name));
});

/** platform/candidate-interface#Language named with enlarged text */
test("the choice names the language whole 360 pixels wide with text at 200%", async ({
  page,
}) => {
  await answerWith(page, {});
  await page.setViewportSize({ width: 360, height: 720 });
  await page.goto(PAGES);
  const choice = page.getByRole("combobox");
  await choice.selectOption("id");
  await page.evaluate(() => {
    document.documentElement.style.fontSize = "200%";
  });
  const [shown, whole] = await choice.evaluate((list) => {
    const { clientWidth } = list;
    list.style.maxInlineSize = "none";
    list.style.inlineSize = "max-content";
    return [clientWidth, list.clientWidth];
  });
  expect(shown).toBe(whole);
});
