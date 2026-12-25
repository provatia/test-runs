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
  /** Takes the MathML written, or an empty text for none. */
  readonly onDone: (markup: string) => void;
  readonly onCancel: () => void;
}

/** The place where a formula is written, which takes the focus. */
export function FormulaEditor({
  markup,
  onDone,
  onCancel,
}: FormulaEditorProps): ReactNode {
  const words = formulaEditorStrings.useStrings();
  const id = useId();
  const place = useRef<HTMLDivElement>(null);
  const field = useRef<MathfieldElement>(null);
  const latex = markup === undefined ? "" : latexOf(markup);
  const seen = useRef<HTMLSpanElement>(null);
  const [isEmpty, setIsEmpty] = useState(true);
  const [isRefused, setIsRefused] = useState(false);
  const read = () =>
    mathmlOf(field.current?.getValue("latex-without-placeholders") ?? "");
  const done = useStableCallback(() => {
    const written = read();
    if (written === undefined) {
      setIsRefused(true);
      field.current?.focus();
    } else {
      onDone(written);
    }
  });
  const showSeen = useStableCallback(() => {
    const now = read() ?? "";
    setIsEmpty(now === "");
    setIsRefused(false);
    seen.current?.replaceChildren(...(now === "" ? [] : [drawnFormula(now)]));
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
      }
    };
    written.addEventListener("input", showSeen);
    written.addEventListener("keydown", onKeyDown, { capture: true });
    place.current?.replaceChildren(written);
    written.menuItems = [];
    written.value = latex ?? "";
    written.focus();
    field.current = written;
    showSeen();
    return () => {
      written.remove();
      field.current = null;
    };
  }, [id, latex, words, done, cancel, showSeen]);

  return (
    <div className="staff-formula">
      <Toolbar label={words.parts} textId={`${id}-field`}>
        {PARTS.map(([name, shown, inserted]) => (
          <Button
            key={name}
            label={words.names[name]}
            onPress={() => {
              field.current?.insert(inserted, { focus: true });
              showSeen();
            }}
          >
            {shown}
          </Button>
        ))}
      </Toolbar>
      <div ref={place} />
      <p id={`${id}-hint`} className="provatia-field-description">
        {latex === undefined ? words.written : words.hint}
      </p>
      <p hidden={isEmpty}>
        {words.seen} <span ref={seen} />
      </p>
      {isRefused ? (
        <p role="alert" className="provatia-field-error">
          {words.incomplete}
        </p>
      ) : null}
      <div className="staff-formula-actions">
        <Button onPress={onCancel}>{words.cancel}</Button>
        <Button onPress={done}>{words.done}</Button>
      </div>
    </div>
  );
}
