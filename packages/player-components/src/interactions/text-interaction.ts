import type { QtiValue, ResponseId } from "@provatia/kernel-client";
import { type PropertyValues } from "lit";

import { readAloudElement } from "../accessibility/active-supports.js";
import { languageOf } from "../accessibility/languages.js";
import { isNull, valuesOf } from "../content/response-values.js";
import { ResponseChangedEvent } from "../events.js";
import { DelayedReport } from "./delayed-report.js";
import { FieldInteraction } from "./field-interaction.js";
import type { Words } from "./interaction-element.js";
import { textResponse, twoNumbers, typedStrings } from "./text-response.js";

/** The interactions into which the candidate types. */
const TEXT_INTERACTIONS =
  "qti-text-entry-interaction, qti-extended-text-interaction";

/** The number base of a text interaction that declares none. */
const DECIMAL = 10;

/** The whole number that shows a candidate how one is written. */
const EXAMPLE = 1500;

/** The characters of a text as a reader tells them apart. */
const GRAPHEMES = new Intl.Segmenter(undefined, { granularity: "grapheme" });

/**
 * The code of speech, asked for once: what the candidate types while it loads
 * is echoed in its order, which a browser does not keep between several
 * imports of one module.
 */
let speech: Promise<typeof import("../accessibility/speech.js")> | undefined;

/**
 * The characters of `text` that the candidate sees: each but a line break,
 * spaces included, so that a paragraph of the format `xhtml` counts as the
 * text of its markup does.
 */
export function charactersIn(text: string): number {
  return [...GRAPHEMES.segment(text.replaceAll("\n", ""))].length;
}

/**
 * What the text entry and the extended text interaction share: the strings
 * the candidate types into their fields, the response those strings give,
 * and, when the interaction declares `string-identifier`, the strings as
 * typed, reported for the response it names.
 */
export abstract class TextInteraction extends FieldInteraction {
  /** The strings the fields show, one for each field. */
  protected texts: readonly string[] = [];
  /** The response the component reported last, which the fields show. */
  #reported: QtiValue | undefined;
  readonly #delayed = new DelayedReport(this, () => this.#report());

  /** Reports what the candidate has typed since the last report, if any. */
  readResponse(): Promise<void> {
    this.#delayed.flush();
    return Promise.resolve();
  }

  /** How a number is written, beside the first field of an item for one. */
  protected override get hint(): Words | undefined {
    const { interaction, context } = this;
    const isDecimal = (text: Element) =>
      this.takesDecimal(
        text,
        context.declarations.get(
          text.getAttribute("response-identifier") as ResponseId,
        )?.baseType,
      );
    const [first] = [
      ...interaction.ownerDocument.querySelectorAll(TEXT_INTERACTIONS),
    ].filter(isDecimal);
    return this.wasOpen && first === interaction
      ? ({ strings }) => strings.answer.number
      : undefined;
  }

  /**
   * Whether the text interaction `_text`, whose response has the base type
   * `baseType`, takes a decimal.
   */
  protected takesDecimal(_text: Element, baseType?: string): boolean {
    return baseType === "float";
  }

  /**
   * Shows the strings of the response the item renderer gives, unless it is
   * the one the candidate's typing gave, or is older than typing that waits
   * for its report.
   */
  protected override willUpdate(changed: PropertyValues<this>): void {
    if (
      changed.has("response") &&
      this.response !== this.#reported &&
      !this.#delayed.isPending
    ) {
      this.texts = this.#textsOf(this.response).map((text) =>
        this.shownText(text),
      );
      this.noteChange();
    }
    super.willUpdate(changed);
  }

  /** The number base in which a number typed is read. */
  get #base(): number {
    return Number(this.interaction.getAttribute("base") ?? DECIMAL);
  }

  /**
   * The text a component records for the text `typed` in a field: the text
   * as typed by default.
   */
  protected recordedText(typed: string): string {
    return typed;
  }

  /**
   * The text a field shows for `recorded`, a string of a response: the
   * string itself by default.
   */
  protected shownText(recorded: string): string {
    return recorded;
  }

  /**
   * Whether the browser checks and corrects the spelling of the component's
   * fields, by their `spellcheck` and `autocorrect`: only while the
   * supports turn on `spell-checker-on-screen`, as
   * `specs/player/accessibility` "Browser spell checking" requires.
   */
  protected checksSpelling(): boolean {
    return this.supports.names.has("spell-checker-on-screen");
  }

  /**
   * Speaks what the candidate's typing `event` into `field` echoes, in
   * the field's language, while read-aloud is on, as the PNP document's
   * typing echo asks. The code of speech loads with the first echo.
   */
  protected echo(
    event: Event,
    field: HTMLInputElement | HTMLTextAreaElement,
  ): void {
    const spoken = readAloudElement(this.supports);
    if (
      spoken === undefined ||
      !(event instanceof InputEvent) ||
      event.inputType !== "insertText"
    ) {
      return;
    }
    const typed = event.data ?? "";
    const caret = field.selectionStart ?? field.value.length;
    const typing = {
      typed,
      before: field.value.slice(0, caret - typed.length),
    };
    const language = languageOf(field);
    speech ??= import("../accessibility/speech.js");
    speech.then(
      ({ echoTyping }) => {
        echoTyping(typing, language, spoken);
      },
      // An echo the code of speech fails to load for is not spoken; the
      // candidate's typing is recorded all the same, and the next echo asks
      // for the code again.
      () => {
        speech = undefined;
      },
    );
  }

  /**
   * Records that the candidate typed `text` into the field at `index`,
   * which is reported once the typing pauses.
   */
  protected type(index: number, text: string): void {
    this.texts = Array.from(
      { length: Math.max(this.texts.length, index + 1) },
      (_, field) => (field === index ? text : (this.texts[field] ?? "")),
    );
    this.noteChange();
    this.#delayed.delay();
  }

  /**
   * Why no string of `typed` is read, in words for the candidate: one may be
   * two numbers, in the language of the content or of the interface.
   * `undefined` where each is read.
   */
  protected refusalOf(typed: readonly string[]): Words | undefined {
    const languages = [languageOf(this) ?? "", this.locale.language];
    const two =
      this.declaration?.baseType === "float"
        ? typed.map((text) => twoNumbers(text, languages)).find(Boolean)
        : undefined;
    return two && (({ strings }) => strings.answer.twoNumbers(...two));
  }

  /** Whether `text`, as typed in one field, is read as the answer asked for. */
  protected isRead(text: string): boolean {
    const typed = [this.recordedText(text)];
    return (
      typed[0] === "" ||
      this.declaration === undefined ||
      (this.refusalOf(typed) === undefined &&
        !isNull(textResponse(typed, this.declaration, this.#base)))
    );
  }

  /**
   * Reports the strings as typed for the response `string-identifier`
   * names, then the response the strings give: a number the interaction
   * is bound to is the one its strings read as, so a recipient that checks
   * it against them, as the kernel does, holds them first. Text that is no
   * such number gives no response, and none gives either where one of them is
   * refused, which the candidate is told.
   */
  #report(): void {
    const typed = this.texts.map((text) => this.recordedText(text));
    const refusal = this.refusalOf(typed);
    const recorded = refusal === undefined ? typed : [];
    const stringIdentifier = this.interaction.getAttribute(
      "string-identifier",
    ) as ResponseId | null;
    const declaration =
      stringIdentifier === null
        ? undefined
        : this.context.declarations.get(stringIdentifier);
    if (stringIdentifier !== null && declaration !== undefined) {
      this.dispatchEvent(
        new ResponseChangedEvent(
          stringIdentifier,
          typedStrings(recorded, declaration),
        ),
      );
    }
    if (this.declaration !== undefined) {
      const response = textResponse(recorded, this.declaration, this.#base);
      this.#reported = response;
      this.report(response);
      if (isNull(response) && typed.some((text) => text !== "")) {
        const isWhole = this.declaration.baseType === "integer";
        this.refuse(
          refusal ??
            (({ strings: { answer } }) =>
              isWhole
                ? answer.notWhole(EXAMPLE.toString(this.#radix))
                : answer.notNumber),
          true,
        );
      }
    }
  }

  /**
   * The number base in which an integer is shown: that of the interaction, or
   * 10 where that is not one from 2 to 36, in which the candidate types no
   * integer.
   */
  get #radix(): number {
    const base = this.#base;
    return Number.isInteger(base) && base >= 2 && base <= 36 ? base : DECIMAL;
  }

  /**
   * The strings `response` shows: the `stringValue` of a record, and
   * otherwise its values, an integer written in the interaction's number
   * base.
   */
  #textsOf(response: QtiValue | undefined): string[] {
    const radix = this.#radix;
    if (response !== undefined && "record" in response) {
      const field = response.record?.find(
        (candidate) => candidate.name === "stringValue",
      );
      const text = field?.base?.["string"];
      return typeof text === "string" ? [text] : [];
    }
    return [
      ...valuesOf(response, "string").map(String),
      ...valuesOf(response, "integer").map((value) =>
        Number(value).toString(radix),
      ),
      ...valuesOf(response, "float").map(String),
    ];
  }
}
