import { expect } from "@playwright/test";
import { layoutFailures } from "@provatia/browser-testing/layout";
import { reach } from "@provatia/platform-testing/screen-check";
import { asStaff } from "@provatia/platform-testing/staff-session";

import { ENGLISH } from "../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../src/locales/item-bank/english.ts";
import { ENGLISH as QUESTION } from "../../src/locales/question/english.ts";
import { ENGLISH as TEXT_EDITOR } from "../../src/locales/text-editor/english.ts";
import {
  handsOn,
  importMarkedPackage,
  languageNames,
  LANGUAGES,
  administratorTest as test,
  uniqueMark,
} from "./support.ts";

/** The kinds of a question that stand behind the first ones. */
const FURTHER_KINDS = Object.keys(
  QUESTION.kindDescriptions,
) as (keyof typeof QUESTION.kindDescriptions)[];

for (const { language, browserLocale, strings } of LANGUAGES) {
  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    /** platform/staff-interface/questions#Preview of an unsaved question */
    test("a question is written, previewed, and saved with the keyboard alone, each screen passing the screen check", async ({
      page,
    }) => {
      test.setTimeout(180_000);
      const words = strings.question;
      const text = `${uniqueMark()} Which planet is known as the red planet?`;
      const topic = `${uniqueMark()} Planets`;
      // The points, and the languages, which the browser names.
      const data: (string | RegExp)[] = [
        text,
        "Venus",
        "Mars",
        "Jupiter",
        topic,
        /^1$/,
      ];
      const { heading, press, follow, type, open, check, expectSaid } = handsOn(
        page,
        strings,
        data,
      );
      const field = (label: string) => page.getByLabel(label, { exact: true });

      // An organisation that has content is offered it beside its list.
      await importMarkedPackage();
      await page.goto("/item-bank");
      await follow(strings.itemBank.newQuestion);
      await expect(heading).toHaveText(words.title);
      await expect(heading).toBeFocused();
      data.push(...(await languageNames(page, strings)));
      await check();
      await press(words.save);
      await expect(page.getByText(words.notSaved(3))).toBeVisible();
      await check();

      await follow(words.missing.text);
      await expect(field(words.text)).toBeFocused();
      await page.keyboard.type(text);
      await type(words.option(1), "Venus");
      await type(words.option(2), "Mars");
      await type(words.option(3), "Jupiter");
      await type(strings.content.topic, topic);
      await page.goto("/item-bank/questions/new");
      await expect(field(words.option(3))).toHaveText("Jupiter");
      await check();
      await reach(page, field(words.isRight(1)));
      await page.keyboard.press("ArrowDown");
      await expect(field(words.isRight(2))).toBeChecked();
      await open(words.language);
      await expect(field(words.language)).toHaveValue(language);

      await press(words.preview);
      await expect(heading).toHaveText(words.preview);
      const shown = page.getByRole("radio", { name: "Mars" });
      await expect(shown).toBeVisible();
      await expect(page.getByRole("radio")).toHaveCount(3);
      await shown.press(" ");
      await expect(shown).toBeChecked();
      const ended = page.waitForResponse((response) =>
        /\/v1\/previews\/prv_\w+\/end$/.test(response.url()),
      );
      await follow(words.back);
      expect((await ended).status()).toBe(204);
      await expect(
        page.getByRole("button", { name: words.preview, exact: true }),
      ).toBeFocused();
      await expect(field(words.text)).toHaveText(text);
      await expect(field(words.option(2))).toHaveText("Mars");
      await expect(field(words.isRight(2))).toBeChecked();

      await press(words.save);
      await expectSaid(words.saved);
      await expect(heading).toHaveText(text);
      const { choice, essay } = strings.content.questionKinds;
      await expect(page.locator(".staff-lead")).toContainText(
        `${choice} \u00b7 ${topic}`,
      );
      await check();

      await page.goto("/item-bank");
      await field(strings.content.topic).selectOption(topic);
      const found = page
        .getByRole("list", { name: strings.itemBank.items })
        .getByRole("listitem");
      await expect(found).toHaveCount(1);
      await expect(found).toContainText(text);
      await expect(found).toContainText(`${choice} \u00b7 ${topic}`);
      await check();
      await field(strings.content.questionKind).selectOption(essay);
      await expect(page.getByText(strings.content.noneFound)).toBeVisible();
      await page.goto("/item-bank/questions/new");
      await expect(field(words.text)).toHaveText("");
    });

    /** platform/staff-interface/questions#Question written with the keyboard */
    test("a question with a superscript, a picture, and an option moved up is written and saved with the keyboard alone", async ({
      page,
    }) => {
      const { question: words, textEditor } = strings;
      const text = `${uniqueMark()} How far is 10`;
      const shows = "A red planet";
      const { heading, press, type, expectSaid } = handsOn(page, strings);
      const field = (label: string) => page.getByLabel(label, { exact: true });
      const first = page.getByRole("toolbar").first();
      /** Presses the button `name` of the first toolbar, from its text. */
      const pressAbove = async (name: string) => {
        const button = first.getByRole("button", { name, exact: true });
        await page.keyboard.press("Shift+Tab");
        await page.keyboard.press("Home");
        const buttons = await first.getByRole("button").count();
        for (let at = 0; at < buttons; at += 1) {
          if (await button.evaluate((it) => it === document.activeElement)) {
            break;
          }
          await page.keyboard.press("ArrowRight");
        }
        await expect(button).toBeFocused();
        await page.keyboard.press("Enter");
      };

      await page.goto("/item-bank/questions/new");
      await type(words.text, text);
      await pressAbove(textEditor.styles.sup);
      await expect(field(words.text)).toBeFocused();
      await page.keyboard.type("8");
      await pressAbove(textEditor.insert);
      const chooser = page.waitForEvent("filechooser");
      await press(textEditor.picture);
      await (
        await chooser
      ).setFiles(
        new URL("../../../../content/planets/images/mars.png", import.meta.url)
          .pathname,
      );
      await expect(field(textEditor.describe(1, 1))).toBeFocused();
      await page.keyboard.type(shows);
      const options = ["Mercury", "Venus", "Earth", "Mars"];
      for (const [index, option] of options.entries()) {
        await type(words.option(index + 1), option);
      }
      await press(words.moreAbout(words.option(4)));
      await press(words.moveUp);
      await expect(field(words.option(3))).toHaveText("Mars");
      // Tab stops at the one behind it, from which an arrow key goes to it.
      await reach(page, field(words.isRight(4)));
      await page.keyboard.press("ArrowUp");
      await expect(field(words.isRight(3))).toBeChecked();
      await press(words.save);
      await expectSaid(words.saved);
      await expect(heading).toContainText(text);

      await page.goto(`${page.url()}/revision`);
      await expect(field(words.text).locator("sup")).toHaveText("8");
      await expect(field(textEditor.describe(1, 1))).toHaveValue(shows);
      const order = ["Mercury", "Venus", "Mars", "Earth"];
      for (const [index, option] of order.entries()) {
        await expect(field(words.option(index + 1))).toHaveText(option);
      }
      await expect(field(words.isRight(3))).toBeChecked();
    });

    /** platform/staff-interface/questions#Question written on a phone */
    test("a new question on a phone has controls a finger hits, and does not scroll sideways", async ({
      page,
    }) => {
      const { question: words } = strings;
      const { heading } = handsOn(page, strings);
      await page.setViewportSize({ width: 320, height: 640 });
      await page.goto("/item-bank/questions/new");
      await expect(heading).toBeVisible();
      await expect(
        page.getByLabel(words.option(4), { exact: true }),
      ).toBeVisible();
      expect(await layoutFailures(page)).toEqual([]);
      const missed = await page.getByRole("main").evaluate((main) => {
        const controls = main.querySelectorAll<HTMLElement>(
          "a, button, input, select, summary, [contenteditable=true]",
        );
        return [...controls]
          .filter((control) => control.checkVisibility())
          .filter((control) => {
            control.scrollIntoView({ block: "center" });
            const { left, right, top, bottom } =
              control.getBoundingClientRect();
            const x = (left + right) / 2;
            const y = (top + bottom) / 2;
            const label = control.closest("label") ?? control;
            // Within the edges of 44 pixels around its middle, by the one
            // pixel that a box between two pixels may be drawn off.
            return ![
              [-21, 0],
              [21, 0],
              [0, -21],
              [0, 21],
            ].every(([across = 0, down = 0]) =>
              label.contains(document.elementFromPoint(x + across, y + down)),
            );
          })
          .map((control) => control.outerHTML.slice(0, 160));
      });
      expect(missed).toEqual([]);
    });

    test("a passage is written, a question with a picture asked about it, and both corrected, with the keyboard alone, each screen passing the screen check", async ({
      page,
    }) => {
      test.setTimeout(240_000);
      const { question: words, textEditor } = strings;
      const { contentPage, used } = strings;
      const mark = uniqueMark();
      const title = `${mark} The rivers of Mars`;
      const passage = "Mars is dry today.";
      const text = `${mark} Why were the stones round?`;
      const shows = "A round stone";
      const guide = "Water rolled them.";
      const topic = `${mark} Rivers`;
      const data = [title, passage, text, shows, guide, topic, /^\d+$/];
      const { heading, press, follow, type, open, check, expectSaid } = handsOn(
        page,
        strings,
        data,
      );
      const field = (label: string) => page.getByLabel(label, { exact: true });

      await page.goto("/item-bank/passages/new");
      await expect(heading).toBeVisible();
      data.push(...(await languageNames(page, strings)));
      await press(words.passage.save);
      await expect(page.getByText(words.passage.notSaved(2))).toBeVisible();
      await check();
      await type(words.passage.title, title);
      await type(words.passage.one, passage);
      await press(words.passage.save);
      await expectSaid(words.passage.saved);
      await expect(heading).toHaveText(title);
      await expect(page.getByText(passage)).toBeVisible();
      await check();

      await follow(contentPage.addQuestion);
      await expect(heading).toHaveText(words.title);
      await field(words.kind).selectOption("essay");
      await type(words.text, text);
      // The keys go from the text to its toolbar, whose last button it is.
      await page.keyboard.press("Shift+Tab");
      await page.keyboard.press("End");
      await expect(
        page.getByRole("button", { name: textEditor.insert }).first(),
      ).toBeFocused();
      await page.keyboard.press("Enter");
      const chooser = page.waitForEvent("filechooser");
      await press(textEditor.picture);
      await (
        await chooser
      ).setFiles(
        new URL("../../../../content/planets/images/mars.png", import.meta.url)
          .pathname,
      );
      await expect(field(textEditor.describe(1, 1))).toBeFocused();
      await page.keyboard.type(shows);
      await type(words.leastWords, "20");
      await type(strings.guideForMarkers, guide);
      await check();
      await press(words.save);
      await expectSaid(words.saved);
      await expect(heading).toHaveText(text);
      // The browser still holds the picture of the page that stored it.
      await page.reload();
      const picture = page.getByRole("img", { name: shows });
      await expect(picture).toBeVisible();
      expect(
        await picture.evaluate((image: HTMLImageElement) => image.naturalWidth),
      ).toBeGreaterThan(0);
      await expect(page.getByText(guide)).toBeVisible();
      await expect(page.getByText(used.nowhere)).toBeVisible();
      await type(strings.content.topic, topic);
      await press(strings.save);
      await expectSaid(strings.saved);
      await expect(page.locator(".staff-lead")).toContainText(topic);
      await check();

      await follow(contentPage.change);
      await expect(field(words.leastWords)).toHaveValue("20");
      await expect(field(strings.guideForMarkers)).toHaveText(guide);
      await type(words.points, "4");
      await open(words.explanation);
      await type(words.explanation, guide);
      await check();
      await press(words.preview);
      await expect(page.getByRole("textbox")).toBeVisible();
      await expect(page.getByText(passage)).toBeVisible();
      await follow(words.back);
      await expect(field(words.points)).toHaveValue("4");
      await press(words.saveChange);
      await expectSaid(words.saved);
      await expect(page.locator(".staff-lead")).toContainText(
        strings.content.versionNumber(2),
      );

      await page.goto("/item-bank");
      await type(strings.content.titleContains, title);
      await follow(title);
      await expect(page.getByRole("link", { name: text })).toBeVisible();
      await follow(contentPage.changePassage);
      await expect(heading).toHaveText(words.passage.changeTitle);
      await type(words.passage.one, `${passage} It was not.`);
      await check();
      await press(words.saveChange);
      await expectSaid(words.passage.saved);
      await expect(page.getByText(used.reachedByPassage)).toBeVisible();
      await check();
    });

    /** platform/staff-interface/questions#Two columns of an imported question */
    test("an imported question keeps its two columns as a word of it, its look, and its instructions are changed with the keyboard, each screen passing the screen check", async ({
      page,
    }) => {
      const { question: words } = strings;
      const mark = await importMarkedPackage([
        {
          path: "items/moons.xml",
          from: /<qti-item-body>/g,
          to: '<qti-item-body><div class="qti-layout-row"><div class="qti-layout-col6">Deimos</div><div class="qti-layout-col6">Phobos</div></div>',
        },
      ]);
      const title = `${mark} Moons of Mars`;
      const asked = "How many moons does Mars have?";
      const data: (string | RegExp)[] = [
        title,
        `${asked}${asked}`,
        asked,
        "Deimos",
        "Phobos",
        "One",
        "Two",
        "Three",
        /^\d+$/,
      ];
      const { heading, press, follow, type, open, check, expectSaid } = handsOn(
        page,
        strings,
        data,
      );
      const field = (label: string) => page.getByLabel(label, { exact: true });
      const columns = page.locator("[class^=qti-layout-col]");
      await page.goto("/item-bank");
      await type(strings.content.titleContains, title);
      await follow(title);
      await follow(strings.contentPage.change);
      await expect(columns).toHaveText(["Deimos", "Phobos"]);
      data.push(...(await languageNames(page, strings)));
      await reach(page, field(words.text));
      await page.keyboard.press("ControlOrMeta+End");
      await page.keyboard.type(asked);
      await open(words.look.title);
      await field(words.look.labels).selectOption("capital_letters");
      await field(words.look.columns).selectOption("2");
      await open(words.instructions);
      await type(words.instructions, "Two");
      await check();
      await press(words.saveChange);
      await expectSaid(words.saved);
      await expect(heading).toHaveText(title);
      await expect(columns).toHaveText(["Deimos", "Phobos"]);
      await expect(page.getByText(`${asked}${asked}`)).toBeVisible();
      await expect(page.locator(".qti-labels-upper-alpha")).toHaveCount(1);
      await check();
    });

    test("a word is given help and a video its captions with the keyboard, and both are there in a change, each screen passing the screen check", async ({
      page,
    }) => {
      test.setTimeout(120_000);
      const { question: words, textEditor } = strings;
      const { help, videos } = words;
      const text = `${uniqueMark()} What is an orbit`;
      const means = "A path around a star.";
      const said = "\u8ecc\u9053";
      const japanese =
        new Intl.DisplayNames(browserLocale, { type: "language" }).of("ja") ??
        "";
      const data = [text, "orbit", means, said, /^1$/];
      const { heading, press, type, open, check, expectSaid } = handsOn(
        page,
        strings,
        data,
      );
      const field = (label: string) => page.getByLabel(label, { exact: true });
      const insert = page.getByRole("button", { name: textEditor.insert });
      /** Chooses `file` with the button `button`. */
      const choose = async (button: string, file: string, bytes: string) => {
        const chooser = page.waitForEvent("filechooser");
        await press(button);
        const buffer = Buffer.from(bytes, "latin1");
        const mimeType = "application/octet-stream";
        await (await chooser).setFiles({ name: file, mimeType, buffer });
      };
      const film = "\0\0\0\x18ftypisom\0\0\0\0isommp42";

      await page.goto("/item-bank/questions/new");
      await expect(heading).toBeVisible();
      data.push(...(await languageNames(page, strings)));
      await field(words.kind).selectOption("essay");
      await type(words.text, text);
      await insert.first().press("Enter");
      await press(help.make);
      const row = page.locator("summary", { hasText: "orbit" });
      await expect(row).toBeFocused();
      await press(words.save);
      await expect(page.getByText(help.needs)).toBeVisible();
      await check();
      await type(help.explanation, means);
      await press(help.add);
      await page
        .locator("[id^=question-help-] > details")
        .getByLabel(help.language, { exact: true })
        .selectOption("ja");
      await type(help.translationIn(japanese), said);
      await choose(videos.choose, "orbit.mp4", film);
      await field(help.signs).selectOption("inl");
      await insert.first().press("Enter");
      await choose(textEditor.video, "planets.mp4", film);
      await expect(field(videos.saysNothing)).toBeVisible();
      await press(words.save);
      await expect(page.getByText(words.rules.captions)).toBeVisible();
      await choose(videos.chooseCaptions, "planets.vtt", "WEBVTT\n");
      await expect(field(videos.captionsLanguage)).toHaveValue(language);
      await check();
      await press(words.save);
      await expectSaid(words.saved);
      await expect(heading).toHaveText(text);

      await page.goto(`${page.url()}/revision`);
      await open("orbit");
      await expect(field(help.explanation)).toHaveText(means);
      await expect(field(help.translationIn(japanese))).toHaveText(said);
      await expect(field(help.signs)).toHaveValue("inl");
      await expect(field(videos.captionsLanguage)).toHaveValue(language);
      await check();
    });

    for (const kind of FURTHER_KINDS) {
      test(`a question of the further kind "${kind}" is written, looked at as candidates see it, and changed, each screen passing the screen check`, async ({
        page,
      }) => {
        const { question: words } = strings;
        const mark = uniqueMark();
        const lines = ["Mercury", "Venus", "Earth", "Mars"];
        const known = ["Its craters", "Its clouds", "Its seas"];
        const data = [mark, ...lines, ...known, /^\d+$/];
        const { heading, press, follow, type, check, expectSaid } = handsOn(
          page,
          strings,
          data,
        );
        await page.goto("/item-bank/questions/new");
        await expect(heading).toBeVisible();
        data.push(...(await languageNames(page, strings)));
        const field = (label: string) =>
          page.getByLabel(label, { exact: true });
        /** Takes a picture and puts a place on it, by the keys alone. */
        const writePicture = async () => {
          const { onPicture } = words;
          const chooser = page.waitForEvent("filechooser");
          await press(onPicture.choose);
          await (
            await chooser
          ).setFiles(
            new URL(
              "../../../../content/planets/images/mars.png",
              import.meta.url,
            ).pathname,
          );
          await type(strings.textEditor.describe(1, 1), known[0] ?? "");
          await press(onPicture.addCircle);
          const place = page.getByRole("button", {
            name: onPicture.placeCalled(1, ""),
            exact: true,
          });
          await expect(place).toBeFocused();
          await page.keyboard.press("ArrowLeft");
          await page.keyboard.press("Shift+ArrowDown");
          await expect(field(onPicture.left)).not.toHaveValue("40");
          await type(onPicture.nameOf(1), lines[0] ?? "");
        };
        const kinds: Readonly<
          Record<(typeof FURTHER_KINDS)[number], () => Promise<void>>
        > = {
          pairs: async () => {
            for (const [index, line] of known.entries()) {
              await type(words.entry(index + 1), lines[index] ?? "");
              await type(words.matchOf(index + 1), line);
            }
            await press(words.addExtra);
            await type(words.extra(1), lines[3] ?? "");
          },
          gaps: async () => {
            // The cursor is still behind the last word, which it makes a gap.
            await press(words.makeGap);
            await type(words.column(2), lines[0] ?? "");
            for (const filled of [words.filled.fromBank, words.filled.typed]) {
              await page
                .getByLabel(words.filled.label, { exact: true })
                .selectOption({ label: filled });
              await check();
            }
            const dashes = field(words.filled.dashes);
            await dashes.press(" ");
            await expect(dashes).toBeChecked();
            await expect(
              page.getByText(/^\S+, [1-9]\d* (?:dash(?:es)?|garis)$/),
            ).toBeVisible();
            await check();
            await page
              .getByLabel(words.filled.label, { exact: true })
              .selectOption({ label: words.filled.fromList });
          },
          words: async () => {
            await press(words.markWords);
            await page.keyboard.press(" ");
            for (const row of [words.pointsFor, words.choose]) {
              await page.locator("summary", { hasText: row }).press("Enter");
            }
            await check();
            await page.getByRole("radio", { name: words.forEachRight }).check();
            await expect(field(words.chooseGreatest)).toHaveCount(0);
          },
          places: async () => {
            await writePicture();
            await field(words.onPicture.isRight(1)).press(" ");
          },
          labels: async () => {
            await writePicture();
            for (const [index, line] of lines.slice(0, 2).entries()) {
              await press(words.addWord);
              await type(words.word(index + 1), line);
            }
            await field(words.onPicture.wordOf(1)).selectOption({
              label: lines[1] ?? "",
            });
          },
          parts: async () => {
            const texts = page.locator("[id^=question-part-][id$=-text]");
            const kindOf = page.getByLabel(words.kind, { exact: true });
            await kindOf
              .nth(1)
              .selectOption({ label: strings.questionKinds.words });
            await texts.nth(0).getByRole("textbox").fill(lines.join(" "));
            await press(words.markWords);
            await page.keyboard.press(" ");
            await kindOf
              .nth(2)
              .selectOption({ label: strings.questionKinds.typed });
            await texts
              .nth(1)
              .getByRole("textbox")
              .fill(lines[0] ?? "");
            await type(words.accepted(1), "4");
            await page
              .locator("summary", { hasText: words.pointsFor })
              .last()
              .press("Enter");
            await check();
            await page.getByRole("radio", { name: words.forAllParts }).check();
          },
        };
        const textOf: Readonly<Record<string, string>> = {
          gaps: words.markedText,
          words: words.markedText,
          parts: words.textBefore,
        };
        const name = strings.questionKinds[kind];
        const text = `${mark} ${name}`;
        data.push(text, ...text.split(" "), text.replace(/ \S+$/, ""));
        await page.goto("/item-bank/questions/new");
        const choice = page.getByLabel(words.kind, { exact: true });
        await choice.selectOption({ label: words.moreKinds });
        await check();
        await press(`${name} ${words.kindDescriptions[kind]}`);
        await type(textOf[kind] ?? words.text, text);
        await press(words.save);
        await expect(page.getByRole("alert").first()).toBeVisible();
        await check();
        await kinds[kind]();
        await check();
        await press(words.preview);
        await expect(page.locator("provatia-item").first()).toBeVisible();
        await follow(words.back);
        await press(words.save);
        await expectSaid(words.saved);
        await expect(heading).toContainText(mark);
        await expect(page.locator("provatia-item").first()).toBeVisible();
        await check();
        await follow(strings.contentPage.change);
        await type(kind === "gaps" ? words.pointsOfGap : words.points, "2");
        await press(words.saveChange);
        await expectSaid(words.saved);
      });
    }
  });
}

test("a formula being written is drawn in the fonts it needs, each a file of the interface", async ({
  page,
}) => {
  const fonts: string[] = [];
  const refused: string[] = [];
  page.on("response", (response) => {
    const name = /KaTeX_\w+-\w+(?=[^/]*\.woff2$)/.exec(response.url())?.[0];
    if (name !== undefined && response.ok()) {
      fonts.push(name);
    }
  });
  page.on("console", (message) => {
    if (message.text().includes("Content Security Policy")) {
      refused.push(message.text());
    }
  });
  await page.goto("/item-bank/questions/new");
  await page.getByLabel(QUESTION.text, { exact: true }).click();
  expect(fonts).toEqual([]);
  await page.getByRole("button", { name: TEXT_EDITOR.insert }).first().click();
  await page.getByRole("button", { name: TEXT_EDITOR.formula }).click();
  await expect(page.locator("math-field")).toBeFocused();
  await page.keyboard.type("x+1");
  await expect
    .poll(() => [...fonts].sort())
    .toEqual(["KaTeX_Main-Regular", "KaTeX_Math-Italic"]);
  expect(refused).toEqual([]);
});

/** platform/staff-interface/actions#Answer to a save lost, and the page opened again */
test("a question and a question set that are stored, and whose answers are lost, are changed and not stored twice once the page is loaded again", async ({
  page,
}) => {
  const mark = await importMarkedPackage();
  /** Has the platform store what is sent to `path` next, and loses its answer. */
  const loseNext = (path: string) =>
    page.route(
      `**${path}`,
      async (route) => {
        await route.fetch();
        await route.abort();
      },
      { times: 1 },
    );
  const lost = page.getByRole("alert");
  /** The content objects of `kind` whose title begins with `title`. */
  const listed = async (kind: string, title: string) => {
    const { data } = await asStaff<{
      data: { title: string; version: number }[];
    }>("GET", `/v1/content?kind=${kind}&title=${encodeURIComponent(title)}`);
    return data.map((each) => [each.title, each.version]);
  };

  const question = `${uniqueMark()} Which planet is red?`;
  const field = (label: string) => page.getByLabel(label, { exact: true });
  await page.goto("/item-bank/questions/new");
  await field(QUESTION.text).fill(question);
  await field(QUESTION.option(1)).fill("Mars");
  await field(QUESTION.option(2)).fill("Venus");
  await field(QUESTION.isRight(1)).check();
  await loseNext("/v1/questions");
  await page.getByRole("button", { name: QUESTION.save }).click();
  await expect(lost).toBeVisible();
  await page.reload();
  await field(QUESTION.option(2)).fill("Jupiter");
  await page.getByRole("button", { name: QUESTION.save }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(question);
  await expect(page.getByText("Jupiter")).toBeVisible();
  expect(await listed("item", question)).toEqual([[question, 2]]);

  const { assembly, questionSet } = ITEM_BANK;
  const title = `${mark} Ratios`;
  await page.goto("/item-bank/question-sets/new");
  await field(questionSet.title).fill(title);
  await field(ENGLISH.content.titleContains).fill(mark);
  await page.getByRole("button", { name: assembly.addShown(4) }).click();
  await loseNext("/v1/question-sets");
  await page.getByRole("button", { name: questionSet.save }).click();
  await expect(lost).toBeVisible();
  await page.reload();
  await field(questionSet.title).fill(`${title} and rates`);
  await page.getByRole("button", { name: questionSet.save }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    `${title} and rates`,
  );
  expect(await listed("section", title)).toEqual([[`${title} and rates`, 2]]);
});
