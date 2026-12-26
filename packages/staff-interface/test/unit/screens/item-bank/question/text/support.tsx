/** The text editor as its tests show it and write in it. */
import { createRef, useState } from "react";
import { expect } from "vitest";
import { cdp } from "vitest/browser";

import { ENGLISH } from "../../../../../../src/locales/text-editor/english.ts";
import type { MadePlace } from "../../../../../../src/screens/item-bank/question/text/places.ts";
import {
  type PlacesHandle,
  TextEditor,
} from "../../../../../../src/screens/item-bank/question/text/text-editor.tsx";
import { buttonOf, drawn, press, showScreen } from "../../../../../support.tsx";

/** What the button says that marks a place. */
export const MARK = "Mark";

/** An editor that begins with `text`, which its form holds. */
export function show(
  text = "",
  options: {
    readonly language?: string;
    readonly isLine?: boolean;
    readonly takesPictures?: boolean;
    /** What the text marks, if anything. */
    readonly marks?: "gap" | "word" | "help";
  } = {},
) {
  const values: string[] = [];
  const made: MadePlace[] = [];
  const sought: string[] = [];
  const handle = createRef<PlacesHandle>();
  const { marks } = options;
  function Question() {
    const [value, setValue] = useState(text);
    return (
      <>
        <TextEditor
          label="Question"
          language={options.language ?? "en"}
          isLine={options.isLine ?? false}
          takesPictures={options.takesPictures ?? true}
          {...(marks === undefined
            ? {}
            : {
                placesRef: handle,
                places: [
                  {
                    kind: marks,
                    label: MARK,
                    prefix: "",
                    taken: made.map(({ id }) => id),
                    wordsOf: (id: string) =>
                      made.find((place) => place.id === id)?.words ?? "",
                    onMade: (place: MadePlace) => {
                      made.push(place);
                    },
                    onShow: (id: string) => {
                      sought.push(id);
                    },
                  },
                ],
              })}
          value={value}
          onChange={(changed) => {
            values.push(changed);
            setValue(changed);
          }}
        />
        <button type="button" onClick={() => setValue("<p>Another</p>")}>
          Replace
        </button>
      </>
    );
  }
  const { host } = showScreen(<Question />);
  const field = host.querySelector<HTMLElement>("[role=textbox]");
  if (field === null) {
    throw new Error("the editor has no text field");
  }
  return {
    host,
    field,
    made,
    sought,
    handle,
    value: () => values.at(-1) ?? text,
  };
}

/** Selects from character `from` to `to` of the first text node of `field`. */
export async function choose(
  field: HTMLElement,
  from: number,
  to: number,
): Promise<void> {
  field.focus();
  const words = document.createTreeWalker(field, NodeFilter.SHOW_TEXT);
  const text = words.nextNode();
  if (text === null) {
    throw new Error("the text has no words");
  }
  getSelection()?.setBaseAndExtent(text, from, text, to);
  await drawn();
}

/** The keys that select the whole text. */
export const SELECT_ALL = "{ControlOrMeta>}a{/ControlOrMeta}";

/** The keys that undo what was done last. */
export const UNDO = "{ControlOrMeta>}z{/ControlOrMeta}";

/** Composes `text` as an input method does, by way of `steps`. */
export async function compose(
  steps: readonly string[],
  text: string,
): Promise<void> {
  for (const step of steps) {
    await cdp().send("Input.imeSetComposition", {
      text: step,
      selectionStart: step.length,
      selectionEnd: step.length,
    });
  }
  await cdp().send("Input.insertText", { text });
}

/**
 * A clipboard, into which and out of which a field cuts and pastes; it tells
 * the markup that it holds then.
 */
export function clipboard(): (
  type: "copy" | "cut" | "paste",
  field: HTMLElement,
) => string {
  const clipboardData = new DataTransfer();
  return (type, field) => {
    field.dispatchEvent(
      new ClipboardEvent(type, {
        clipboardData,
        bubbles: true,
        cancelable: true,
      }),
    );
    return clipboardData.getData("text/html");
  };
}

/** Pastes `html` into `field`, as the browser gives it from another program. */
export function paste(field: HTMLElement, html: string): void {
  const clipboardData = new DataTransfer();
  clipboardData.setData("text/html", html);
  field.dispatchEvent(
    new ClipboardEvent("paste", {
      clipboardData,
      bubbles: true,
      cancelable: true,
    }),
  );
}

/** The field of the formula being written in `host`, once it has the focus. */
export async function formulaField(host: HTMLElement): Promise<HTMLElement> {
  await expect.poll(() => host.querySelector("math-field")).not.toBeNull();
  const field = host.querySelector<HTMLElement>("math-field");
  if (field === null) {
    throw new Error("no formula is being written");
  }
  await expect.poll(() => document.activeElement).toBe(field);
  return field;
}

/** Begins a formula at the cursor of the text in `host`, and gives its field. */
export async function beginFormula(host: HTMLElement): Promise<HTMLElement> {
  buttonOf(host, ENGLISH.insert).click();
  await drawn();
  press(buttonOf(host, ENGLISH.formula));
  return formulaField(host);
}
