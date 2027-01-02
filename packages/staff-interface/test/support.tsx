/**
 * What the unit tests of screens share: a screen shown in English, and the
 * API's answers to its requests.
 */
import { DOUBLE_CLICK_MILLISECONDS } from "@provatia/tokens/presses";
import type { ReactNode } from "react";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { expect, onTestFinished, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { Drafts, keepDraftsOf } from "../src/forms/draft-store.tsx";
import { ENGLISH } from "../src/locales/english.ts";
import { LocaleContext } from "../src/locales/localization.tsx";
import {
  accessNeedsStrings,
  accountStrings,
  candidatesStrings,
  examinationsStrings,
  itemBankStrings,
  listEntryStrings,
  newTestStrings,
  settingsStrings,
} from "../src/locales/part-strings.ts";
import { readWorkbook } from "../src/spreadsheets/workbook.ts";

// A screen is shown at once, as it is where its area was loaded before.
await itemBankStrings.load("en");
await newTestStrings.load("en");
await candidatesStrings.load("en");
await listEntryStrings.load("en");
await examinationsStrings.load("en");
await settingsStrings.load("en");
await accessNeedsStrings.load("en");
await accountStrings.load("en");

/** A screen in the page. */
export interface Shown {
  readonly host: HTMLElement;
  /** Shows `content` in the place of what is shown. */
  readonly show: (content: ReactNode) => void;
}

/**
 * Shows `content` in English, as a page does that the staff member `owner`
 * has just opened, until the test that calls this finishes, after which the
 * browser keeps nothing of it.
 */
export function showScreen(content: ReactNode, owner = "stf_ani"): Shown {
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  onTestFinished(() => {
    root.unmount();
    host.remove();
    localStorage.clear();
    window.history.replaceState(null, "", "/");
  });
  keepDraftsOf(owner);
  const show = (shown: ReactNode) => {
    flushSync(() => {
      root.render(
        <LocaleContext value={{ language: "en", strings: ENGLISH }}>
          <Drafts owner={owner}>{shown}</Drafts>
        </LocaleContext>,
      );
    });
  };
  show(content);
  return { host, show };
}

/** Shows the text of the page at `size` until the test finishes. */
export function enlargeText(size: string): void {
  const { style } = document.documentElement;
  style.fontSize = size;
  onTestFinished(() => {
    style.fontSize = "";
  });
}

/** The words within `element` that break over more than one line. */
export function brokenWords(element: Element | null): readonly string[] {
  if (element === null) {
    throw new Error("nothing is there to hold words");
  }
  const broken: string[] = [];
  const texts = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  for (let text = texts.nextNode(); text !== null; text = texts.nextNode()) {
    for (const { 0: word, index } of (text.textContent ?? "").matchAll(
      /\S+/g,
    )) {
      const range = document.createRange();
      range.setStart(text, index);
      range.setEnd(text, index + word.length);
      if (range.getClientRects().length > 1) {
        broken.push(word);
      }
    }
  }
  return broken;
}

/** Resolves once a screen stands still, which moves a little as it arrives. */
export async function arrived(): Promise<void> {
  await Promise.all(document.getAnimations().map(({ finished }) => finished));
}

/**
 * Resolves once the browser has drawn a frame after the next, by when React
 * has run the effects of what is shown and rendered what they change.
 */
export async function drawn(): Promise<void> {
  for (let frames = 0; frames < 2; frames += 1) {
    await new Promise((resolve) => {
      requestAnimationFrame(resolve);
    });
  }
}

/** Where the selection of the page begins and ends. */
function selected(): readonly unknown[] {
  const selection = document.getSelection();
  return [
    selection?.anchorNode,
    selection?.anchorOffset,
    selection?.focusNode,
    selection?.focusOffset,
  ];
}

/**
 * Gives `text`, the field of a text editor, the focus, and moves its cursor
 * with `keys`. The browser says a moment later where the cursor stands: until
 * then the editor would put it back as it had it, or a button would act on
 * the words chosen before.
 */
export async function moveCursor(
  text: HTMLElement,
  keys: string,
): Promise<void> {
  text.focus();
  // So long after the focus the editor puts its own cursor back, if that of
  // the page stands where the focus put it: at the start, where `{Home}` leads.
  await new Promise((resolve) => {
    setTimeout(resolve, 20);
  });
  let said = selected();
  const note = () => {
    said = selected();
  };
  document.addEventListener("selectionchange", note);
  await userEvent.keyboard(keys);
  await expect
    .poll(() => selected().every((value, index) => value === said[index]))
    .toBe(true);
  document.removeEventListener("selectionchange", note);
  await drawn();
}

/** The names under which the browser keeps drafts. */
export function keptDrafts(): readonly string[] {
  return Object.keys(localStorage).filter((name) =>
    name.startsWith("provatia-draft"),
  );
}

/** The storage of the browser as another tab holds it. */
export function otherTab(): Storage {
  const frame = document.createElement("iframe");
  document.body.append(frame);
  onTestFinished(() => frame.remove());
  const { contentWindow: tab } = frame;
  if (tab === null) {
    throw new Error("the frame has no page");
  }
  return tab.localStorage;
}

/**
 * Answers each request of the page with what `answer` gives for its path, its
 * body, and its headers, a response or what one holds, until the test
 * finishes; the returned function lists the paths asked for.
 */
export function answerRequests(
  answer: (path: string, body: string | undefined, headers: Headers) => unknown,
): () => readonly string[] {
  const paths: string[] = [];
  const fetching = vi
    .spyOn(window, "fetch")
    .mockImplementation((input, init) => {
      const { pathname, search } = new URL(
        input instanceof Request ? input.url : input,
        window.location.href,
      );
      paths.push(`${pathname}${search}`);
      const body = typeof init?.body === "string" ? init.body : undefined;
      const headers = new Headers(init?.headers);
      const answered = answer(`${pathname}${search}`, body, headers);
      return Promise.resolve(answered).then((given) => {
        // As the browser does, so that no screen of a test that has ended
        // reads what another test answers.
        init?.signal?.throwIfAborted();
        return given instanceof Response ? given : Response.json(given);
      });
    });
  onTestFinished(() => fetching.mockRestore());
  return () => paths;
}

/**
 * The files that the page saves from here on, each under its name, none of
 * which leaves it.
 */
export function savedFiles(): readonly File[] {
  const saved: File[] = [];
  let content = new Blob();
  const address = vi
    .spyOn(URL, "createObjectURL")
    .mockImplementation((given) => {
      content = given instanceof Blob ? given : content;
      return "blob:saved";
    });
  const click = vi
    .spyOn(HTMLAnchorElement.prototype, "click")
    .mockImplementation(function (this: HTMLAnchorElement) {
      saved.push(new File([content], this.download));
    });
  onTestFinished(() => {
    address.mockRestore();
    click.mockRestore();
  });
  return saved;
}

/** The cells of the rows of `workbook`. */
export async function cellsOf(
  workbook: Blob | undefined,
): Promise<readonly (readonly string[])[]> {
  const { rows } = await readWorkbook(workbook ?? new Blob());
  return rows.map(({ cells }) => cells);
}

/** The text of the link in `host` to `path`, if it holds one. */
export function linkTo(host: Element, path: string): string | undefined {
  return host.querySelector(`a[href="${path}"]`)?.textContent;
}

/**
 * A refusal by the API with `status` and `code`, which names `fields`, and
 * `attempts` where it is for some.
 */
export function refused(
  status: number,
  code: string,
  fields: readonly string[] = [],
  attempts?: readonly string[],
): Response {
  const detail = "refused";
  return Response.json(
    {
      status,
      code,
      detail,
      errors: fields.map((field) => ({ field, detail })),
      attempts,
    },
    { status, headers: { "Content-Type": "application/problem+json" } },
  );
}

/**
 * Refuses the requests of the page whose path `isRefused` holds of, as a
 * platform that is too busy does, and answers each other with an empty
 * list; the returned function lists the paths asked for.
 */
export function refuseRequests(
  isRefused: (path: string) => boolean,
): () => readonly string[] {
  return answerRequests((path) =>
    isRefused(path) ? refused(503, "temporarily_unavailable") : { data: [] },
  );
}

/** Refuses the entering of a group that holds candidates of other rooms. */
export function groupOfOtherRooms(): Response {
  const detail =
    "the group holds candidate records no assignment of the staff member covers";
  return Response.json(
    {
      status: 403,
      code: "not_assigned",
      detail,
      errors: [{ field: "/group", detail }],
    },
    {
      status: 403,
      headers: { "Content-Type": "application/problem+json" },
    },
  );
}

/** Refuses a question as one that is not written here, for `detail`. */
export function notEditable(detail: string): Response {
  return Response.json(
    {
      status: 409,
      code: "question_not_editable",
      detail: "no",
      errors: [{ file: "items/red.xml", detail }],
    },
    {
      status: 409,
      headers: { "Content-Type": "application/problem+json" },
    },
  );
}

/**
 * The button of `host` whose accessible name is `name`, or whose text is, or
 * its title where it says more beneath that.
 */
export function buttonOf(host: HTMLElement, name: string): HTMLElement {
  const button = [...host.querySelectorAll("button")].find(
    (each) =>
      (each.ariaLabel ??
        (each.querySelector(".staff-option-told > span") ?? each)
          .textContent) === name,
  );
  if (button === undefined) {
    throw new Error(`no button is named ${name}`);
  }
  return button;
}

/**
 * The button of `host` that `name` names, once it is shown and takes a press.
 * A loaded machine takes seconds to read the files of a class before that.
 */
export async function shownButton(
  host: HTMLElement,
  name: string,
): Promise<HTMLElement> {
  await expect
    .poll(() => buttonOf(host, name).matches(":enabled"), { timeout: 10_000 })
    .toBe(true);
  return buttonOf(host, name);
}

/** Presses `button` as a mouse does, which counts its clicks. */
export function press(button: HTMLElement): void {
  button.dispatchEvent(
    new PointerEvent("click", {
      bubbles: true,
      cancelable: true,
      detail: 1,
      pointerType: "mouse",
    }),
  );
}

/**
 * Moves the clock a press is judged by on by `milliseconds`, at first past the
 * time a row that has moved must stand still, without waiting for it: the clock
 * stays where it is put until the test finishes.
 */
export function settle(milliseconds = DOUBLE_CLICK_MILLISECONDS + 1): void {
  if (!vi.isFakeTimers()) {
    vi.useFakeTimers({ toFake: ["Date"] });
    onTestFinished(() => {
      vi.useRealTimers();
    });
  }
  vi.setSystemTime(Date.now() + milliseconds);
}

/** Types `text` in `field` at once, in the place of what it holds. */
export function typeAtOnce(
  field: HTMLInputElement | HTMLTextAreaElement,
  text: string,
): void {
  Object.getOwnPropertyDescriptor(
    Object.getPrototypeOf(field) as object,
    "value",
  )?.set?.call(field, text);
  field.dispatchEvent(new InputEvent("input", { bubbles: true }));
}

/** A PNG of one pixel. */
export const PIXEL =
  "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

/** A file named `name` that holds a picture. */
export function picture(name: string): File {
  const bytes = atob(PIXEL.slice(PIXEL.indexOf(",") + 1));
  return new File([Uint8Array.from(bytes, (byte) => byte.charCodeAt(0))], name);
}

/** Chooses `files` where `host` takes some. */
export function giveFiles(host: HTMLElement, ...files: readonly File[]): void {
  const chooser = host.querySelector<HTMLInputElement>("[type=file]");
  if (chooser === null) {
    throw new Error("nothing here takes a file");
  }
  const chosen = new DataTransfer();
  for (const file of files) {
    chosen.items.add(file);
  }
  chooser.files = chosen.files;
  chooser.dispatchEvent(new Event("change", { bubbles: true }));
}

/** Chooses a file named `name` in the form that the button `submit` sends. */
export async function chooseFile(
  submit: HTMLElement,
  name: string,
): Promise<void> {
  const form = submit.closest("form");
  if (form === null) {
    throw new Error("the button sends no form");
  }
  giveFiles(form, picture(name));
  await expect.poll(() => form.textContent).toContain(name);
}

/** Chooses the list `content`, a file named `name`, where `host` takes one. */
export function giveList(
  host: HTMLElement,
  content: BlobPart,
  name: string,
): void {
  giveFiles(host, new File([content], name));
}

/** An answer that a test gives when it chooses to. */
export interface HeldAnswer {
  /**
   * What {@link answerRequests} is given for the request, taken as that is
   * made and no sooner: `give` waits for it.
   */
  readonly answer: Promise<Response>;
  /**
   * Answers with `value` once the page has asked, which it does of a file only
   * after the browser has read it, and resolves once the page has taken it,
   * before React draws what that changes.
   */
  readonly give: (value: unknown, init?: ResponseInit) => Promise<void>;
}

/** An answer held until it is given. */
export function heldAnswer(): HeldAnswer {
  const asked = Promise.withResolvers<undefined>();
  const { promise, resolve } = Promise.withResolvers<Response>();
  return {
    get answer() {
      asked.resolve(undefined);
      return promise;
    },
    give: async (value, init) => {
      await asked.promise;
      const response = Response.json(value, init);
      // A body is read in later tasks, and React draws in one of its own.
      response.json = () => Promise.resolve(value);
      resolve(response);
      for (let turns = 0; turns < 100; turns += 1) {
        await Promise.resolve();
      }
    },
  };
}
