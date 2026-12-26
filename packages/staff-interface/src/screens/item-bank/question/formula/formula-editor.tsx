/**
 * The place where a formula is written, with MathLive, whose own keyboard,
 * menu, and sounds are left out: it shows names in few languages, and the
 * buttons here have the names of the locale.
 */
import { useStableCallback } from "../../../../stable-callback.ts";
import "./formula-editor.css";
// The fonts it draws with, of which the browser fetches those a formula needs.
import "mathlive/fonts.css";
import { MathfieldElement } from "mathlive";
import {
  type ReactNode,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { Button } from "../../../../components/index.ts";
import {
  type FormulaEditorStrings,
  formulaEditorStrings,
} from "../../../../locales/part-strings.ts";
import { Toolbar } from "../text/toolbar.tsx";
import { hasUnreadFormula } from "../words.ts";
import { mathmlOf } from "./convert.ts";
import { drawnFormula, latexOf } from "./mathml.ts";

MathfieldElement.soundsDirectory = null;
MathfieldElement.fontsDirectory = null;

/**
 * The buttons: the name of each, what it shows, and the LaTeX it writes,
 * in which `#@` is what stands before and `#?` a place to fill in.
 */
const PARTS: readonly (readonly [
  keyof FormulaEditorStrings["names"],
  string,
  string,
])[] = [
  ["fraction", "a⁄b", String.raw`\frac{#@}{#?}`],
  ["power", "xⁿ", "#@^{#?}"],
  ["index", "xₙ", "#@_{#?}"],
  ["squareRoot", "√", String.raw`\sqrt{#0}`],
  ["root", "ⁿ√", String.raw`\sqrt[#?]{#0}`],
  ["sum", "∑", String.raw`\sum_{#?}^{#?}`],
  ["integral", "∫", String.raw`\int_{#?}^{#?}`],
  ["matrix", "[⋮⋮]", String.raw`\begin{pmatrix}#?&#?\\#?&#?\end{pmatrix}`],
  ["times", "×", String.raw`\times`],
  ["divided", "÷", String.raw`\div`],
  ["plusMinus", "±", String.raw`\pm`],
  ["atMost", "≤", String.raw`\le`],
  ["atLeast", "≥", String.raw`\ge`],
  ["unequal", "≠", String.raw`\ne`],
  ["approximately", "≈", String.raw`\approx`],
  ["pi", "π", String.raw`\pi`],
  ["degree", "°", String.raw`#@^{\circ}`],
  ["infinity", "∞", String.raw`\infty`],
];

/** The properties of a formula editor. */
export interface FormulaEditorProps {
  /** The MathML of the formula to change; none for a new one. */
  readonly markup?: string | undefined;
  /**
   * Takes the MathML of what is written each time it changes: an empty text
   * for a formula that was emptied, and nothing while nothing is written.
   */
  readonly onWrite: (markup: string | undefined) => void;
  readonly onDone: () => void;
  readonly onCancel: () => void;
}

/** The place where a formula is written, which takes the focus. */
export function FormulaEditor({
  markup,
  onWrite,
  onDone,
  onCancel,
}: FormulaEditorProps): ReactNode {
  const words = formulaEditorStrings.useStrings();
  const id = useId();
  const place = useRef<HTMLDivElement>(null);
  const field = useRef<MathfieldElement>(null);
  const latex = markup === undefined ? "" : latexOf(markup);
  const seen = useRef<HTMLSpanElement>(null);
  const [isRefused, setIsRefused] = useState(false);
  /** Shows what candidates see of what is written, and gives its MathML. */
  const show = useStableCallback(() => {
    const now = mathmlOf(
      field.current?.getValue("latex-without-placeholders") ?? "",
    );
    const isUnread = hasUnreadFormula(now);
    const isSeen = now !== "" && !isUnread;
    setIsRefused(isUnread);
    seen.current?.replaceChildren(...(isSeen ? [drawnFormula(now)] : []));
    return now;
  });
  const write = useStableCallback(() => {
    const now = show();
    // A formula that the field does not show stays until another is written.
    onWrite(now === "" && (latex ?? "") === "" ? undefined : now);
    return now;
  });
  /** Takes the LaTeX command being typed, which the field's value lacks. */
  const takeCommand = useStableCallback(() => {
    if (field.current?.mode === "latex") {
      field.current.executeCommand(["complete", "accept"]);
      write();
    }
  });
  const done = useStableCallback(() => {
    takeCommand();
    if (hasUnreadFormula(write())) {
      field.current?.focus();
    } else {
      onDone();
    }
  });
  const cancel = useStableCallback(onCancel);

  useLayoutEffect(() => {
    const written = new MathfieldElement({
      mathVirtualKeyboardPolicy: "manual",
      popoverPolicy: "off",
    });
    written.id = `${id}-field`;
    written.className = "provatia-field-control";
    written.ariaLabel = words.formula;
    written.setAttribute("aria-describedby", `${id}-hint`);
    // MathLive takes Escape for typing LaTeX, before a listener of its own.
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.isComposing) {
        return;
      }
      if (event.key === "Enter" || event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        (event.key === "Enter" ? done : cancel)();
      } else if (event.key === "Tab") {
        // The field would keep the key while a command is being typed.
        takeCommand();
      }
    };
    written.addEventListener("input", write);
    written.addEventListener("focusout", takeCommand);
    written.addEventListener("keydown", onKeyDown, { capture: true });
    place.current?.replaceChildren(written);
    written.menuItems = [];
    written.value = latex ?? "";
    written.focus();
    field.current = written;
    show();
    return () => {
      // It says that it is left as it goes, when nothing is written any more.
      field.current = null;
      written.remove();
    };
  }, [id, latex, words, done, cancel, show, write, takeCommand]);

  return (
    <div className="staff-formula">
      <Toolbar label={words.parts} textId={`${id}-field`}>
        {PARTS.map(([name, shown, inserted]) => (
          <Button
            key={name}
            label={words.names[name]}
            onPress={() => {
              field.current?.insert(inserted, { focus: true });
              write();
            }}
          >
            {shown}
          </Button>
        ))}
      </Toolbar>
      <div ref={place} />
      {isRefused ? (
        <p
          key="refused"
          id={`${id}-hint`}
          role="alert"
          className="provatia-field-error"
        >
          {words.incomplete}
        </p>
      ) : (
        <p key="hint" id={`${id}-hint`} className="provatia-field-description">
          {latex === undefined ? words.written : words.hint}
        </p>
      )}
      <p className="staff-formula-seen">
        {words.seen} <span ref={seen} />
      </p>
      <div className="staff-formula-actions">
        <Button onPress={onCancel}>{words.cancel}</Button>
        <Button onPress={done}>{words.done}</Button>
      </div>
    </div>
  );
}
