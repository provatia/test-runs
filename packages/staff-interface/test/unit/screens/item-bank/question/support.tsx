/**
 * What the tests of a question's and a passage's screens share: the screens
 * at their paths, what is written on them, and a question the item bank holds.
 * Importing it loads the editor before the first test, and clears what the
 * browser keeps before each.
 */
import type { Me, Scope, StoredQuestion } from "@provatia/platform-client";
import type { ReactNode } from "react";
import { beforeAll, expect } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH as ITEM_BANK } from "../../../../../src/locales/item-bank/english.ts";
import {
  questionStrings,
  textEditorStrings,
} from "../../../../../src/locales/part-strings.ts";
import { ENGLISH } from "../../../../../src/locales/question/english.ts";
import { Parts } from "../../../../../src/navigation/parts.tsx";
import { screenAt } from "../../../../../src/navigation/paths.ts";
import { navigate, usePath } from "../../../../../src/navigation/routing.tsx";
import { itemBankScreens } from "../../../../../src/screens/item-bank/index.tsx";
import { Toasts } from "../../../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
  showScreen,
} from "../../../../support.tsx";

const ANI: Me = {
  id: "stf_ani",
  email_address: "ani@example.org",
  display_name: "Ani Wulandari",
  roles: ["author"],
  scopes: [
    "content:read",
    "content:write",
    "examinations:read",
    "results:write",
  ],
  locale: null,
  photos_held: false,
  assignments: [],
};

/** The screen of the page's path, as the shell shows it to `me`. */
function Shown({ me }: { readonly me: Me }): ReactNode {
  const path = usePath();
  const screen = screenAt(path)?.screen;
  if (
    screen === "/item-bank/questions/new" ||
    screen === "/item-bank/questions/new/preview" ||
    screen === "/item-bank/passages/new"
  ) {
    return itemBankScreens[screen]({}, me, () => undefined);
  }
  return screen === "/item-bank/:content/revision" ||
    screen === "/item-bank/:content/revision/preview" ||
    (screen === "/item-bank/:content" && path !== "/item-bank/itm_1")
    ? itemBankScreens[screen](
        { content: path.split("/")[2] ?? "" },
        me,
        () => undefined,
      )
    : null;
}

beforeAll(async () => {
  // The editor's code arrives here, and no test waits for it.
  await import("../../../../../src/screens/item-bank/question/editor.tsx");
  await questionStrings.load("en");
  await textEditorStrings.load("en");
});

/** The screen at `path`, in a page that `ANI` with `scopes` has just opened. */
export async function open(
  path = "/item-bank/questions/new",
  scopes: readonly Scope[] = ANI.scopes,
) {
  navigate(path);
  const { host, show } = showScreen(
    <main>
      <Parts>
        <Toasts>
          <Shown me={{ ...ANI, scopes: [...scopes] }} />
        </Toasts>
      </Parts>
    </main>,
  );
  await expect.poll(() => host.querySelector("h1")?.textContent).toBeDefined();
  await drawn();
  const labelled = (label: string) => {
    const found = [...host.querySelectorAll("label")].find(
      ({ textContent }) => textContent === label,
    )?.control;
    if (found == null) {
      throw new Error(`no field is labelled ${label}`);
    }
    return found as HTMLInputElement;
  };
  const textOf = (label: string) => {
    const found = [
      ...host.querySelectorAll<HTMLElement>("[role=textbox]"),
    ].find(
      (field) =>
        document.getElementById(field.getAttribute("aria-labelledby") ?? "")
          ?.textContent === label,
    );
    if (found === undefined) {
      throw new Error(`no text is labelled ${label}`);
    }
    return found;
  };
  return {
    host,
    close: () => show(null),
    labelled,
    textOf,
    option: (number: number) => textOf(ENGLISH.option(number)),
    /** The texts of the options, in their order. */
    options: () =>
      [
        ...host.querySelectorAll(
          ".staff-question-line > [id^=question-option] [role=textbox]",
        ),
      ].map(({ textContent }) => textContent),
    more: async (number: number, action: string) => {
      const more = buttonOf(host, ENGLISH.moreAbout(ENGLISH.option(number)));
      more.focus();
      more.click();
      await drawn();
      if (!(more instanceof HTMLButtonElement && more.popoverTargetElement)) {
        throw new Error("the button opens nothing");
      }
      press(buttonOf(more.popoverTargetElement as HTMLElement, action));
      await drawn();
    },
  };
}

/** Writes a whole question on the screen `shown`. */
export async function write({
  labelled,
  textOf,
  option,
}: Awaited<ReturnType<typeof open>>): Promise<void> {
  await userEvent.fill(textOf(ENGLISH.text), "Which planet is red?");
  await userEvent.fill(option(1), "Venus");
  await userEvent.fill(option(2), "Mars");
  await userEvent.click(labelled(ENGLISH.isRight(2)));
}

/** Chooses the further kind `kind` for the question on the screen. */
export async function chooseFurther(
  { labelled }: Awaited<ReturnType<typeof open>>,
  kind: keyof typeof ENGLISH.kindDescriptions,
): Promise<void> {
  await userEvent.selectOptions(labelled(ENGLISH.kind), ENGLISH.moreKinds);
  await userEvent.click(
    page.getByRole("button", {
      name: `${ITEM_BANK.questionKinds[kind]} ${ENGLISH.kindDescriptions[kind]}`,
      exact: true,
    }),
  );
}

/** Undoes the last change of the text that has the focus. */
export const UNDO = "{ControlOrMeta>}z{/ControlOrMeta}";

/** Chooses the file `name` in the field that `holder` has for one. */
export function chooseFile(holder: Element | null, name: string): void {
  const chooser = holder?.querySelector<HTMLInputElement>("[type=file]");
  if (chooser == null) {
    throw new Error("nothing takes a file");
  }
  const chosen = new DataTransfer();
  chosen.items.add(new File(["x"], name));
  chooser.files = chosen.files;
  chooser.dispatchEvent(new Event("change", { bubbles: true }));
}

/** Chooses a picture for the question's text in `host`. */
export async function insertPicture(host: HTMLElement): Promise<void> {
  const text = host.querySelector("#question-text");
  chooseFile(text, "mars.png");
  await expect
    .poll(() => text?.querySelector("img:not(.ProseMirror-separator)"))
    .not.toBeNull();
}

/** A question as the API reads it, of version `version`. */
export function stored(version: number): StoredQuestion {
  return {
    id: "itm_2",
    version,
    root: "root_2",
    path: "items/red.xml",
    question: {
      kind: "one_answer",
      language: "en",
      title: "Red planet",
      text: '<p>Which is <span class="x">red</span>?</p>',
      options: [
        { id: "A", text: "Venus" },
        { id: "B", text: "Mars" },
      ],
      right: "A",
      points: 2,
    },
  };
}

/** The content object of {@link stored}. */
export const RED = {
  id: "itm_2",
  kind: "item",
  title: "Red planet",
  qti_identifier: "red",
  version: 1,
  created_at: "2026-01-05T08:00:00Z",
};

/** Answers what the screens of {@link RED} read, but as `answer` does. */
export function contentPage(
  version: number,
  answer: (path: string, body?: string) => unknown,
): void {
  answerRequests(
    (path, body) =>
      answer(path, body) ??
      (path.endsWith("/description")
        ? {
            title: "Red planet",
            vendor_extensions: [],
            companion_materials: [],
            question_kinds: ["choice"],
            outcomes: [],
          }
        : /\/(references|examinations|topics)$/.test(path)
          ? { data: [] }
          : { ...RED, version }),
  );
}
