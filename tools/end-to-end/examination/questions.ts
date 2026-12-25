/**
 * Each kind of question as its author writes it on the screen of the editor,
 * and as a candidate answers it rightly.
 */
import { expect, type Locator, type Page } from "@playwright/test";
import { selectWords } from "@provatia/platform-testing/staff-screens";
import { ENGLISH as WORDS } from "@provatia/staff-interface/strings";
import { ENGLISH as ITEM_BANK } from "@provatia/staff-interface/strings/item-bank";
import { ENGLISH as QUESTION } from "@provatia/staff-interface/strings/question";
import { ENGLISH as TEXT_EDITOR } from "@provatia/staff-interface/strings/text-editor";

import type { Subject } from "./subjects.ts";

/** A question that is written, answered, and, of some kinds, corrected. */
export interface Written {
  /** What its author writes, as the text of the question. */
  readonly text: string;
  readonly kind: keyof typeof ITEM_BANK.questionKinds;
  /** The points of a whole right answer. */
  readonly points: number;
  /** Writes what the kind asks beside the text. */
  readonly write: (page: Page) => Promise<void>;
  /** What only its question screen shows: its text, unless it is broken up. */
  readonly shown?: (page: Page) => Locator;
  /** Answers it on the question screen `page` shows. */
  readonly answer: (page: Page) => Promise<void>;
  /** Makes another answer the right one, by which the candidate loses a point. */
  readonly correct?: (page: Page) => Promise<void>;
  /** Whether a person marks it. */
  readonly isMarked?: boolean;
}

const { onPicture, help, videos } = QUESTION;

/** The picture of the places. */
const PICTURE = new URL(
  "../../../content/planets/images/mars.png",
  import.meta.url,
).pathname;

/** The first bytes of an MP4, by which it is known as one; it shows nothing. */
const FILM = Buffer.from("\0\0\0\x18ftypisom\0\0\0\0isommp42", "latin1");

/** The editor, or one part of a question in it. */
type Fields = Page | Locator;

/** The field `label` of `fields`. */
export function field(fields: Fields, label: string): Locator {
  return fields.getByLabel(label, { exact: true });
}

/** Presses the button `name` of `fields`. */
async function press(fields: Fields, name: string): Promise<void> {
  await fields.getByRole("button", { name, exact: true }).press("Enter");
}

/**
 * Fills each field that `label` names by its number with one of `texts`,
 * the button `add` adding those the editor does not show at first.
 */
export async function fillEach(
  fields: Fields,
  label: (number: number) => string,
  texts: readonly string[],
  add?: string,
): Promise<void> {
  for (const [index, text] of texts.entries()) {
    if (
      add !== undefined &&
      (await field(fields, label(index + 1)).count()) === 0
    ) {
      await press(fields, add);
    }
    await field(fields, label(index + 1)).fill(text);
  }
}

/** Marks the field `label`, whose control hides the input it draws. */
export async function check(fields: Fields, label: string): Promise<void> {
  await field(fields, label).check({ force: true });
}

/** The text of the question, in its editor. */
function questionText(page: Page): Locator {
  return page.locator("#question-text [role=textbox]");
}

/** Opens the row `name` of the editor. */
async function openRow(page: Page, name: string): Promise<void> {
  await page.locator("summary", { hasText: name }).press("Enter");
}

/**
 * Takes the picture `places` are on, and adds and names a rectangle at its
 * upper and its lower edge.
 */
async function markEdges(
  fields: Fields,
  { description, names }: Subject["places"],
): Promise<void> {
  await fields
    .locator("[id$=-picture] input[type=file]")
    .setInputFiles(PICTURE);
  await fields.locator("[id$=-picture-shows] input").fill(description);
  // A place is added once the picture, which gives its size, is there.
  await expect(
    fields.getByRole("button", { name: onPicture.addRectangle, exact: true }),
  ).toBeEnabled();
  for (const top of ["5", "75"]) {
    await press(fields, onPicture.addRectangle);
    await field(fields, onPicture.top).fill(top);
  }
  await fillEach(fields, onPicture.nameOf, names);
}

/** Writes what is chosen of `places`. */
async function writePlaces(fields: Fields, { places }: Subject): Promise<void> {
  await markEdges(fields, places);
  await check(fields, onPicture.isRight(1));
}

/** Writes the words of `labels`, each right on one of the places. */
async function writeLabels(
  fields: Fields,
  { places, labels }: Subject,
): Promise<void> {
  await markEdges(fields, places);
  for (const [index, word] of labels.words.entries()) {
    await press(fields, QUESTION.addWord);
    await field(fields, QUESTION.word(index + 1)).fill(word);
    await field(fields, onPicture.wordOf(index + 1)).selectOption({
      label: word,
    });
  }
}

/** Chooses the right one of `places`. */
async function answerPlaces(page: Page, { places }: Subject): Promise<void> {
  await page
    .getByRole("radio", { name: places.names[0], exact: true })
    .press(" ");
}

/** Puts each word of `labels` on its place. */
async function answerLabels(
  page: Page,
  { places, labels }: Subject,
): Promise<void> {
  for (const [index, word] of labels.words.entries()) {
    await press(page, word);
    await press(page, places.names[index] ?? "");
  }
}

/** Chooses a file with the button `name`, or the entry of a menu. */
async function chooseFile(
  page: Page,
  name: string,
  file: { readonly name: string; readonly buffer: Buffer },
): Promise<void> {
  const chooser = page.waitForEvent("filechooser");
  await press(page, name);
  await (
    await chooser
  ).setFiles({ ...file, mimeType: "application/octet-stream" });
}

/** Gives a word of the text of `essay` help, and the text a video. */
async function writeAids(
  page: Page,
  { language, essay }: Subject,
): Promise<void> {
  const insert = page
    .getByRole("button", { name: TEXT_EDITOR.insert, exact: true })
    .first();
  await selectWords(questionText(page), essay.helped);
  await insert.press("Enter");
  await press(page, help.make);
  await field(page, help.explanation).fill(essay.explanation);
  await press(page, help.add);
  await page
    .locator("[id^=question-help-] > details")
    .getByLabel(help.language, { exact: true })
    .selectOption(essay.translatedInto);
  const named = new Intl.DisplayNames("en", { type: "language" });
  await field(
    page,
    help.translationIn(named.of(essay.translatedInto) ?? ""),
  ).fill(essay.translation);
  await insert.press("Enter");
  await chooseFile(page, TEXT_EDITOR.video, {
    name: "mars.mp4",
    buffer: FILM,
  });
  await chooseFile(page, videos.chooseCaptions, {
    name: "mars.vtt",
    buffer: Buffer.from("WEBVTT\n"),
  });
  await expect(field(page, videos.captionsLanguage)).toHaveValue(language);
}

/** The gaps of the question on `page`, in the order of its text. */
function gapsOf(page: Page): Locator {
  return page.locator("[id^=question-gap-] > details");
}

/** The control that explains the word of `essay` that has help. */
function explaining(page: Page, { essay }: Subject): Locator {
  return page.getByRole("button", { name: `Definition of ${essay.helped}` });
}

/** The part `number` of the question in the editor. */
function partOf(page: Page, number: number): Locator {
  return page.getByRole("listitem").filter({
    has: page.getByRole("heading", {
      level: 2,
      name: QUESTION.part(number),
      exact: true,
    }),
  });
}

/** A question of each kind on `subject`, in the order a test asks them. */
export function questionsOf(subject: Subject): readonly Written[] {
  const { one, several, statements, typed, essay, spoken } = subject;
  const { pairs, gaps, words, places, labels, parts } = subject;
  return [
    // Its parts say what two kinds below ask, so it is looked for first.
    {
      ...parts,
      kind: "parts",
      points: 2,
      write: async (page) => {
        for (const [index, kind] of (["places", "labels"] as const).entries()) {
          const part = partOf(page, index + 1);
          await field(part, QUESTION.kind).selectOption(kind);
          await field(part, QUESTION.text).fill(subject[kind].text);
        }
        await writePlaces(partOf(page, 1), subject);
        await writeLabels(partOf(page, 2), subject);
      },
      answer: async (page) => {
        await answerPlaces(page, subject);
        await answerLabels(page, subject);
      },
    },
    {
      ...one,
      kind: "one_answer",
      points: 1,
      write: async (page) => {
        await fillEach(page, QUESTION.option, one.options);
        await check(page, QUESTION.isRight(1));
      },
      answer: (page) =>
        page.getByRole("radio", { name: one.options[0] }).press(" "),
      correct: (page) => check(page, QUESTION.isRight(2)),
    },
    {
      ...several,
      kind: "several_answers",
      points: 1,
      write: async (page) => {
        await fillEach(page, QUESTION.option, several.options);
        await check(page, QUESTION.isRight(1));
        await check(page, QUESTION.isRight(2));
      },
      answer: async (page) => {
        for (const option of several.options.slice(0, 2)) {
          await page.getByRole("checkbox", { name: option }).press(" ");
        }
      },
      correct: (page) => check(page, QUESTION.isRight(3)),
    },
    {
      ...statements,
      kind: "statements",
      points: 1,
      write: async (page) => {
        await openRow(page, QUESTION.columns);
        await fillEach(page, QUESTION.column, statements.judgements);
        await fillEach(page, QUESTION.statement, statements.statements);
        for (const [index, judgement] of statements.judgements.entries()) {
          await page
            .getByRole("radiogroup", {
              name: QUESTION.judged(index + 1),
              exact: true,
            })
            .getByRole("radio", { name: judgement, exact: true })
            .check({ force: true });
        }
      },
      answer: async (page) => {
        for (const [index, statement] of statements.statements.entries()) {
          await page
            .getByRole("radiogroup", { name: statement, exact: true })
            .getByRole("radio", {
              name: statements.judgements[index] ?? "",
              exact: true,
            })
            .press("Enter");
        }
      },
    },
    {
      ...typed,
      kind: "typed",
      points: 1,
      write: async (page) => {
        await check(page, QUESTION.typedText);
        // What was copied from a document ends in a space.
        await field(page, QUESTION.accepted(1)).fill(`${typed.accepted} `);
      },
      answer: (page) => page.getByRole("textbox").fill(typed.accepted),
      correct: (page) =>
        field(page, QUESTION.accepted(1)).fill(`${typed.accepted} 2`),
    },
    {
      ...essay,
      kind: "essay",
      points: 1,
      isMarked: true,
      // Around the control, whose own name is English and left to right.
      shown: (page) => page.locator("[data-support=glossary-on-screen]"),
      write: async (page) => {
        await field(page, QUESTION.guide).fill(essay.guide);
        await writeAids(page, subject);
      },
      answer: async (page) => {
        await expect(page.getByText(essay.translation)).toBeVisible();
        await expect(page.getByText(essay.explanation)).toBeHidden();
        await explaining(page, subject).press("Enter");
        await expect(page.getByText(essay.explanation)).toBeVisible();
        await expect(page.locator("video track")).toHaveAttribute(
          "srclang",
          subject.language,
        );
        await page.getByRole("textbox").fill(essay.answer);
      },
    },
    {
      ...spoken,
      kind: "spoken",
      points: 1,
      isMarked: true,
      write: async (page) => {
        await field(page, QUESTION.prepareSeconds).fill("0");
        await field(page, QUESTION.speakSeconds).fill("2");
      },
      answer: (page) =>
        expect(page.locator('[data-phase="recorded"]')).toBeVisible(),
    },
    {
      ...pairs,
      kind: "pairs",
      points: 1,
      write: async (page) => {
        await fillEach(
          page,
          QUESTION.entry,
          pairs.pairs.map(([entry]) => entry),
        );
        await fillEach(
          page,
          QUESTION.matchOf,
          pairs.pairs.map(([, match]) => match),
        );
        await press(page, QUESTION.addExtra);
        await field(page, QUESTION.extra(1)).fill(pairs.extra);
      },
      answer: async (page) => {
        for (const [entry, match] of pairs.pairs) {
          await page
            .getByRole("radiogroup", { name: entry, exact: true })
            .getByRole("radio", { name: match, exact: true })
            .press("Enter");
        }
      },
    },
    {
      ...gaps,
      kind: "gaps",
      points: 2,
      shown: (page) => page.getByRole("combobox").first(),
      write: async (page) => {
        for (const [index, [word, other]] of gaps.gaps.entries()) {
          await selectWords(questionText(page), word);
          await press(page, QUESTION.makeGap);
          const gap = gapsOf(page).nth(index);
          await gap.getByLabel(QUESTION.column(2), { exact: true }).fill(other);
        }
      },
      answer: async (page) => {
        for (const [index, [word]] of gaps.gaps.entries()) {
          await page
            .getByRole("combobox")
            .nth(index)
            .selectOption({ label: word });
        }
      },
      correct: async (page) => {
        const gap = gapsOf(page).first();
        await gap.locator("> summary").press("Enter");
        // The order of the choices was drawn, so either may be the right one.
        await gap.getByRole("radio", { checked: false }).check({ force: true });
      },
    },
    {
      ...words,
      kind: "words",
      points: 1,
      shown: (page) =>
        page.getByRole("checkbox", { name: words.marked[0], exact: true }),
      write: async (page) => {
        for (const word of words.marked) {
          await selectWords(questionText(page), word);
          await press(page, QUESTION.markWords);
        }
        await page
          .getByRole("checkbox", { name: words.marked[0] })
          .check({ force: true });
      },
      answer: (page) =>
        page.getByRole("checkbox", { name: words.marked[0] }).press(" "),
      correct: async (page) => {
        const [right, other] = words.marked;
        await page
          .getByRole("checkbox", { name: other })
          .check({ force: true });
        await page
          .getByRole("checkbox", { name: right })
          .uncheck({ force: true });
      },
    },
    {
      ...places,
      kind: "places",
      points: 1,
      write: (page) => writePlaces(page, subject),
      answer: (page) => answerPlaces(page, subject),
    },
    {
      ...labels,
      kind: "labels",
      points: 1,
      write: (page) => writeLabels(page, subject),
      answer: (page) => answerLabels(page, subject),
    },
  ];
}

/** Writes `question` on the page of a new question, and saves it. */
export async function writeQuestion(
  page: Page,
  { language, topic }: { readonly language: string; readonly topic: string },
  { kind, text, write }: Pick<Written, "kind" | "text" | "write">,
): Promise<void> {
  await page.goto("/item-bank/questions/new");
  await openRow(page, QUESTION.language);
  await field(page, QUESTION.language).selectOption(language);
  const kinds = field(page, QUESTION.kind);
  if (kind in QUESTION.kindDescriptions) {
    await kinds.selectOption({ label: QUESTION.moreKinds });
    await page
      .getByRole("button", {
        name: new RegExp(`^${ITEM_BANK.questionKinds[kind]}`),
      })
      .press("Enter");
  } else {
    await kinds.selectOption(kind);
  }
  const labelOf: Readonly<Partial<Record<Written["kind"], string>>> = {
    gaps: QUESTION.markedText,
    words: QUESTION.markedText,
    parts: QUESTION.textBefore,
  };
  await field(page, labelOf[kind] ?? QUESTION.text).fill(text);
  await write(page);
  await field(page, WORDS.content.topic).fill(topic);
  await press(page, QUESTION.save);
  await expect(page.locator(".staff-toast")).toContainText(QUESTION.saved);
}
