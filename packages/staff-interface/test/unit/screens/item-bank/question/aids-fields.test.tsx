/** The help given to the words of a text, and the captions of its videos. */
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH } from "../../../../../src/locales/question/english.ts";
import { ENGLISH as TEXT_EDITOR } from "../../../../../src/locales/text-editor/english.ts";
import {
  answerRequests,
  buttonOf,
  drawn,
  heldAnswer,
  moveCursor,
  press,
  settle,
} from "../../../../support.tsx";
import {
  chooseFile,
  chooseFurther,
  contentPage,
  open,
  stored,
  UNDO,
  write,
} from "./support.tsx";

/** Answers the storing of files, named in turn by `ends`, and gives what is sent. */
function storeFiles(...ends: readonly string[]): () => unknown {
  let sent: unknown;
  let stored = 0;
  answerRequests((path, body) => {
    if (path.startsWith("/v1/question-files")) {
      const file = `file-${String(stored + 1)}.${ends[stored] ?? ""}`;
      stored += 1;
      return Response.json({ root: "root_1", path: file }, { status: 201 });
    }
    if (path === "/v1/questions" || path === "/v1/passages") {
      sent = JSON.parse(body ?? "");
      return Response.json({ id: "itm_1", version: 1 }, { status: 201 });
    }
    return { data: [] };
  });
  return () => sent;
}

test("a word is given help with the keyboard, which takes the focus, says what stands for it, and is taken away", async () => {
  const sent = storeFiles("mp4");
  const shown = await open();
  const { host, labelled, textOf } = shown;
  await write(shown);
  const { help } = ENGLISH;
  const text = textOf(ENGLISH.text);
  await moveCursor(text, "{ArrowDown}{ArrowLeft}");
  await moveCursor(text, "{Shift>}{ArrowLeft}{ArrowLeft}{ArrowLeft}{/Shift}");
  buttonOf(host, TEXT_EDITOR.insert).focus();
  await userEvent.keyboard("{Enter}");
  await drawn();
  buttonOf(host, help.make).focus();
  await userEvent.keyboard("{Enter}");
  const row = () =>
    host.querySelector<HTMLDetailsElement>("[id^=question-help-] > *");
  const summary = () => row()?.querySelector("summary");
  await expect.poll(() => row()?.open).toBe(true);
  expect(document.activeElement).toBe(summary());
  expect(summary()?.textContent).toBe(`red${help.needs}`);
  press(buttonOf(host, ENGLISH.save));
  const missing = () =>
    [...host.querySelectorAll<HTMLElement>("[role=alert] a")].map(
      ({ textContent }) => textContent,
    );
  await expect.poll(missing).toEqual([ENGLISH.missing.help]);
  host.querySelector<HTMLElement>("[role=alert] a")?.click();
  expect(document.activeElement).toBe(textOf(help.explanation));
  await userEvent.keyboard("A colour.");
  press(buttonOf(host, help.add));
  await drawn();
  // English is the language of the question, and of no translation.
  const first = labelled(help.language);
  expect(first.value).not.toBe("en");
  await userEvent.selectOptions(first, "Indonesian");
  await userEvent.fill(textOf(help.translationIn("Indonesian")), "merah");
  chooseFile(
    host.querySelector("[id^=question-help-][id$=-signed]"),
    "red.mp4",
  );
  await expect.poll(() => host.textContent).toContain(help.signs);
  await userEvent.selectOptions(labelled(help.signs), "Quebec Sign Language");
  expect(summary()?.textContent).toBe(
    `red${[help.explained, help.translated(1), help.isSigned].join(" \u00b7 ")}`,
  );
  press(buttonOf(host, ENGLISH.save));
  await expect.poll(sent).toBeDefined();
  const id = row()?.parentElement?.id.replace("question-help-", "") ?? "";
  expect(sent()).toMatchObject({
    text: `<p>Which planet is <span data-catalog-idref="${id}">red</span>?</p>`,
    root: "root_1",
    help: [
      {
        id,
        explanation: "A colour.",
        translations: [{ language: "id", text: "merah" }],
        signed: { file: "file-1.mp4", language: "fcs" },
      },
    ],
  });
  // The page of what was saved follows, and would be that of the next test.
  await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_1");
});

test("a translation of two paragraphs keeps them as the one before it is removed", async () => {
  let sent: unknown;
  const two = "<p>merah</p><p>warna Mars</p>";
  contentPage(1, (path, body) => {
    if (path === "/v1/questions/itm_2/versions") {
      sent = JSON.parse(body ?? "");
      return Response.json(stored(2), { status: 201 });
    }
    const read = stored(1);
    const question = {
      ...read.question,
      text: '<p>Is Mars <span data-catalog-idref="h1">red</span>?</p>',
      help: [
        {
          id: "h1",
          translations: [
            { language: "ja", text: "\u8d64" },
            { language: "id", text: two },
          ],
        },
      ],
    };
    return path.startsWith("/v1/questions/itm_2")
      ? { ...read, question }
      : undefined;
  });
  const { host, textOf } = await open("/item-bank/itm_2/revision");
  await expect.poll(() => host.querySelector("[role=textbox]")).not.toBeNull();
  const { help } = ENGLISH;
  const name = ENGLISH.moreAbout(help.translationIn("Japanese"));
  press(buttonOf(host, name));
  await drawn();
  press(buttonOf(host, ENGLISH.remove));
  await drawn();
  const left = textOf(help.translationIn("Indonesian"));
  expect(left.querySelectorAll("p")).toHaveLength(2);
  press(buttonOf(host, ENGLISH.saveChange));
  await expect.poll(() => sent).toBeDefined();
  expect(sent).toMatchObject({
    help: [
      {
        id: "h1",
        translations: [{ language: "id", text: two }],
      },
    ],
  });
  await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_2");
});

test("words whose help is taken away are like the others again, and have it as it was once that is undone", async () => {
  const shown = await open();
  const { host, textOf } = shown;
  await write(shown);
  const text = textOf(ENGLISH.text);
  await moveCursor(text, "{Home}");
  press(buttonOf(host, TEXT_EDITOR.insert));
  await drawn();
  press(buttonOf(host, ENGLISH.help.make));
  await expect
    .poll(() => text.querySelector(".staff-text-helped")?.textContent)
    .toBe("Which");
  textOf(ENGLISH.help.explanation).focus();
  await userEvent.keyboard("One of them.");
  // Changes on end are undone together, for half a second after each.
  settle(600);
  press(buttonOf(host, ENGLISH.help.unmake));
  await expect
    .poll(() => host.querySelector("[id^=question-help-]"))
    .toBeNull();
  expect(text.querySelector(".staff-text-helped")).toBeNull();
  expect(document.activeElement).toBe(text);
  await userEvent.keyboard(UNDO);
  await expect
    .poll(() => host.querySelector("[id^=question-help-] summary")?.textContent)
    .toBe(`Which${ENGLISH.help.explained}`);
});

/** platform/staff-interface/questions#Word with help made a gap */
test("a word with help that becomes a gap is a choice without that help, which would tell the right one", async () => {
  const sent = storeFiles();
  const shown = await open();
  const { host, textOf } = shown;
  await write(shown);
  await chooseFurther(shown, "gaps");
  const text = textOf(ENGLISH.markedText);
  await moveCursor(text, "{ArrowDown}{ArrowLeft}{ArrowLeft}");
  press(buttonOf(host, TEXT_EDITOR.insert));
  await drawn();
  press(buttonOf(host, ENGLISH.help.make));
  await expect
    .poll(() => text.querySelector(".staff-text-helped")?.textContent)
    .toBe("red");
  text.focus();
  press(buttonOf(host, ENGLISH.makeGap));
  // The row of a gap follows the gap.
  await expect.poll(() => host.textContent).toContain(ENGLISH.column(2));
  await userEvent.fill(textOf(ENGLISH.column(2)), "blue");
  press(buttonOf(host, ENGLISH.save));
  await expect.poll(sent).toBeDefined();
  // The names of the choices, drawn by chance, order them.
  const [gap] = (sent() as { gaps: { choices: { text: string }[] }[] }).gaps;
  expect(gap?.choices.map((choice) => choice.text).sort()).toEqual([
    "blue",
    "red",
  ]);
  await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_1");
});

/** platform/staff-interface/questions#Listening ticked by mistake */
test("a video of a passage asks for its captions, or that nothing is said in it", async () => {
  const sent = storeFiles("mp4", "vtt");
  const { host, labelled, textOf } = await open("/item-bank/passages/new");
  const { videos } = ENGLISH;
  await userEvent.fill(labelled(ENGLISH.passage.title), "The rivers of Mars");
  await userEvent.fill(textOf(ENGLISH.passage.one), "Mars is dry.");
  press(buttonOf(host, TEXT_EDITOR.insert));
  await drawn();
  press(buttonOf(host, TEXT_EDITOR.video));
  chooseFile(host.querySelector("#question-text"), "mars.mp4");
  const asked = () => host.querySelector("#question-video-0");
  await expect.poll(asked).not.toBeNull();
  press(buttonOf(host, ENGLISH.passage.save));
  await expect
    .poll(() => host.querySelector("[role=alert] a")?.textContent)
    .toBe(ENGLISH.missing.captions);
  expect(asked()?.textContent).toContain(ENGLISH.rules.captions);
  chooseFile(asked(), "mars.vtt");
  await expect
    .poll(() => asked()?.textContent)
    .toContain(videos.captionsLanguage);
  await userEvent.selectOptions(
    labelled(videos.captionsLanguage),
    "Indonesian",
  );
  const says = labelled(videos.saysNothing);
  await userEvent.click(says);
  expect(asked()?.textContent).not.toContain(videos.captionsLanguage);
  await userEvent.click(says);
  press(buttonOf(host, ENGLISH.passage.save));
  await expect.poll(sent).toBeDefined();
  expect(sent()).toMatchObject({
    text: '<p>Mars is dry.</p><video src="file-1.mp4"></video>',
    videos: [
      {
        file: "file-1.mp4",
        captions: { file: "file-2.vtt", language: "id" },
      },
    ],
  });
  // The page of what was saved follows, and would be that of the next test.
  await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_1");
});

/**
 * platform/staff-interface/questions#Listening ticked by mistake
 * platform/staff-interface/questions#Picture of what is heard
 */
test("a picture of what is heard asks what it shows, as one of the text does", async () => {
  const sent = storeFiles("mp3", "png");
  const { host, labelled, textOf } = await open("/item-bank/passages/new");
  await userEvent.fill(labelled(ENGLISH.passage.title), "The rivers of Mars");
  press(buttonOf(host, TEXT_EDITOR.insert));
  await drawn();
  press(buttonOf(host, TEXT_EDITOR.sound));
  chooseFile(host.querySelector("#question-text"), "mars.mp3");
  const heard = () => host.querySelector("#question-sound-0");
  await expect.poll(heard).not.toBeNull();
  await userEvent.fill(textOf(ENGLISH.sounds.transcript), "Mars is dry.");
  const tests = labelled(ENGLISH.sounds.testsListening);
  await userEvent.click(tests);
  expect(heard()?.textContent).not.toContain("Mars is dry.");
  await userEvent.click(tests);
  expect(textOf(ENGLISH.sounds.transcript).textContent).toBe("Mars is dry.");
  chooseFile(heard(), "mars.png");
  await expect.poll(() => heard()?.querySelector("img[src]")).not.toBeNull();
  press(buttonOf(host, ENGLISH.passage.save));
  await expect
    .poll(() => host.querySelector("[role=alert] a")?.textContent)
    .toBe(ENGLISH.missing.description);
  expect(heard()?.textContent).toContain(TEXT_EDITOR.describeRule);
  host.querySelector<HTMLElement>("[role=alert] a")?.click();
  expect(document.activeElement).toBe(labelled(TEXT_EDITOR.describe(1, 1)));
  expect(sent()).toBeUndefined();
});

/** Types `text` at the cursor of a text, all at once. */
function insertAtOnce(text: string): void {
  // Nothing else types in a text without giving up the thread.
  // eslint-disable-next-line @typescript-eslint/no-deprecated
  document.execCommand("insertText", false, text);
}

/**
 * A question a word of which has help, whose video in a sign language is
 * stored once `stored` gives the answer.
 */
async function openHelped() {
  const stored = heldAnswer();
  answerRequests((path) =>
    path === "/v1/question-files" ? stored.answer : { data: [] },
  );
  const shown = await open();
  const { host, textOf } = shown;
  await userEvent.fill(textOf(ENGLISH.text), "red");
  await moveCursor(
    textOf(ENGLISH.text),
    "{Shift>}{ArrowLeft}{ArrowLeft}{/Shift}",
  );
  press(buttonOf(host, TEXT_EDITOR.insert));
  await drawn();
  press(buttonOf(host, ENGLISH.help.make));
  const signed = () => host.querySelector("[id^=question-help-][id$=-signed]");
  await expect.poll(signed).not.toBeNull();
  return { ...shown, signed: signed(), stored };
}

/** platform/staff-interface/questions#Video in a sign language */
test("the focus stays at the video of a word as it is stored, shown, and removed by the keys alone", async () => {
  const { help, videos } = ENGLISH;
  const { host, signed, stored } = await openHelped();
  buttonOf(host, videos.choose).focus();
  chooseFile(signed, "red.mp4");
  await drawn();
  expect(document.activeElement).toBe(buttonOf(host, videos.choose));
  await stored.give({ root: "root_1", path: "red.mp4" }, { status: 201 });
  await expect.poll(() => signed?.textContent).toContain(help.signs);
  expect(document.activeElement).toBe(buttonOf(host, videos.choose));
  buttonOf(host, videos.showOf(help.signed)).focus();
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => signed?.querySelector("video")).not.toBeNull();
  expect(document.activeElement?.ariaLabel).toBe(help.signed);
  expect(document.activeElement?.querySelector("video")).not.toBeNull();
  buttonOf(host, help.removeSigned).focus();
  await userEvent.keyboard("{Enter}");
  await drawn();
  expect(document.activeElement).toBe(buttonOf(host, videos.choose));
});

test("what is typed of a word at the moment its video in a sign language is stored leaves both", async () => {
  const { help } = ENGLISH;
  const { host, textOf, signed, stored } = await openHelped();
  chooseFile(signed, "red.mp4");
  await drawn();
  textOf(help.explanation).focus();
  await stored.give({ root: "root_1", path: "red.mp4" }, { status: 201 });
  insertAtOnce("A colour.");
  await drawn();
  expect(textOf(help.explanation).textContent).toBe("A colour.");
  expect(
    host.querySelector("[id^=question-help-] summary")?.textContent,
  ).toContain(help.isSigned);
});
