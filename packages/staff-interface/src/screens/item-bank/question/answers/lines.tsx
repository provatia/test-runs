/**
 * The lines of a question, such as its options: each a text of its own, and
 * behind "More" what moves it and takes it out.
 */
import { type ReactNode, useLayoutEffect, useRef, useState } from "react";

import { Button } from "../../../../components/index.ts";
import { AddButtons } from "../../../../forms/add-buttons.tsx";
import { useRemoval } from "../../../../forms/form.tsx";
import { useStrings } from "../../../../locales/localization.tsx";
import { questionStrings } from "../../../../locales/question/strings.ts";
import type { Faults } from "../faults.ts";
import { TextEditor } from "../text/text-editor.tsx";
import { wordsOf } from "../words.ts";
import { type DraftOption, type Place, twinOf, withMoved } from "./asked.ts";

/** The properties of the lines of a question. */
export interface LinesProps<Line extends DraftOption> {
  /** What the places of the lines begin with, such as `option`. */
  readonly name: string;
  readonly place: Place;
  readonly lines: readonly Line[];
  /** The language they are written in. */
  readonly language: string;
  readonly faults: Faults;
  /** How many there are at the least and at the most. */
  readonly least: number;
  readonly most: number;
  /** Why there may be no more though they are fewer, where that is so. */
  readonly full?: string | undefined;
  /** What the line with a number is called. */
  readonly label: (number: number) => string;
  /** What the button that adds one shows. */
  readonly addLabel: string;
  /** What stands before the text of a line. */
  readonly before?: (line: Line, number: number) => ReactNode;
  /** What else may be done with a line, behind its "More". */
  readonly actions?: (line: Line) => ReactNode;
  /** What stands after it. */
  readonly after?: (line: Line, number: number) => ReactNode;
  readonly onChange: (lines: readonly Line[]) => void;
  readonly onAdd: () => void;
}

/** The lines of a question. */
export function Lines<Line extends DraftOption>({
  name,
  place,
  lines,
  language,
  faults,
  least,
  most,
  full,
  label,
  addLabel,
  before,
  actions,
  after,
  onChange,
  onAdd,
}: LinesProps<Line>): ReactNode {
  const { order } = useStrings();
  const words = questionStrings.useStrings();
  const [list, removeOne] = useRemoval<HTMLDivElement>();
  const rows = useRef<HTMLDivElement>(null);
  const movedTo = useRef<number>(undefined);
  const [said, setSaid] = useState("");
  // The browser takes the focus from an element that moves in the page.
  useLayoutEffect(() => {
    if (movedTo.current !== undefined) {
      rows.current?.children[movedTo.current]
        ?.querySelector<HTMLElement>(".staff-text-row > [popovertarget]")
        ?.focus();
      movedTo.current = undefined;
    }
  });
  const asTwin = (index: number) => {
    const twin = twinOf(lines, index);
    return twin && { description: words.readsAs(label(twin)) };
  };
  const move = (from: number, to: number) => {
    const line = lines[from];
    if (line === undefined) {
      return;
    }
    movedTo.current = to;
    setSaid(order.movedTo(wordsOf(line.text) || label(from + 1), to + 1));
    onChange(withMoved(lines, from, to));
  };
  return (
    <div ref={list} className="provatia-field">
      <div ref={rows} className="staff-question-lines">
        {lines.map((line, index) => (
          <div key={line.id} className="staff-question-line">
            {before?.(line, index + 1)}
            <div id={place(`${name}-${line.id}`)}>
              <TextEditor
                label={label(index + 1)}
                isLabelHidden
                isLine
                language={language}
                value={line.text}
                isChecked={faults.isChecked}
                {...faults.at(place(`${name}-${line.id}`))}
                {...asTwin(index)}
                onChange={(text) => {
                  onChange(lines.with(index, { ...line, text }));
                }}
                more={{
                  name: words.moreAbout(label(index + 1)),
                  children: (
                    <>
                      {actions?.(line)}
                      {index === 0 ? null : (
                        <Button
                          variant="text"
                          onPress={() => {
                            move(index, index - 1);
                          }}
                        >
                          {words.moveUp}
                        </Button>
                      )}
                      {index === lines.length - 1 ? null : (
                        <Button
                          variant="text"
                          onPress={() => {
                            move(index, index + 1);
                          }}
                        >
                          {words.moveDown}
                        </Button>
                      )}
                      {lines.length <= least ? null : (
                        <Button
                          variant="text"
                          onPress={() => {
                            removeOne(() => {
                              onChange(lines.toSpliced(index, 1));
                            });
                          }}
                        >
                          {words.remove}
                        </Button>
                      )}
                    </>
                  ),
                }}
              />
            </div>
            {after?.(line, index + 1)}
          </div>
        ))}
      </div>
      <span role="status" className="provatia-visually-hidden">
        {said}
      </span>
      <AddButtons
        full={full ?? (lines.length < most ? undefined : words.atMost(most))}
        buttons={[{ label: addLabel, onPress: onAdd }]}
      />
    </div>
  );
}
