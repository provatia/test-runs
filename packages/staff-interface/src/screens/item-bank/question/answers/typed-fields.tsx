/** The answers accepted of what candidates type. */
import type { ReactNode } from "react";

import { Button, RadioGroup, TextField } from "../../../../components/index.ts";
import { AddButtons } from "../../../../forms/add-buttons.tsx";
import { useRemoval } from "../../../../forms/form.tsx";
import { questionStrings } from "../../../../locales/question/strings.ts";
import { directionOf } from "../text/direction.ts";
import type { Asked } from "./asked.ts";
import type { AnswersProps } from "./fields.tsx";
import { MAX_ACCEPTED, maybeThousands } from "./typed.ts";

/** Whether candidates type a number or a text, and what is right of it. */
export function TypedAnswer({
  typed: { answer, accepted },
  language,
  place,
  faults,
  onChange,
}: Pick<AnswersProps, "place" | "faults"> & {
  readonly typed: Pick<Asked, "answer" | "accepted">;
  readonly language: string;
  readonly onChange: (
    change: Partial<Pick<Asked, "answer" | "accepted">>,
  ) => void;
}): ReactNode {
  const words = questionStrings.useStrings();
  const [list, removeOne] = useRemoval<HTMLDivElement>();
  const readAs = (text: string) => {
    const read = answer === "number" ? maybeThousands(text) : undefined;
    return read && { description: words.countsAs(read.value, read.thousands) };
  };
  return (
    <>
      <RadioGroup
        label={words.typed}
        isRow
        options={[
          { value: "number", label: words.typedNumber },
          { value: "text", label: words.typedText },
        ]}
        value={answer}
        description={
          answer === "number"
            ? words.typedNumberDescription
            : words.typedTextDescription
        }
        onChange={(chosen) => {
          onChange({ answer: chosen });
        }}
      />
      <div ref={list} className="provatia-field">
        {accepted.map((text, index) => (
          <div
            key={index}
            id={place(`accepted-${String(index)}`)}
            className="staff-question-line"
          >
            <TextField
              label={words.accepted(index + 1)}
              isLabelHidden={index > 0}
              autoComplete="off"
              {...(answer === "number"
                ? { inputMode: "decimal" }
                : { lang: language, dir: directionOf(language) })}
              value={text}
              {...readAs(text)}
              onChange={(typed) => {
                onChange({ accepted: accepted.with(index, typed) });
              }}
              {...faults.at(place(`accepted-${String(index)}`))}
            />
            {index === 0 ? null : (
              <Button
                variant="text"
                label={words.removeAccepted(index + 1)}
                onPress={() => {
                  removeOne(() => {
                    onChange({ accepted: accepted.toSpliced(index, 1) });
                  });
                }}
              >
                {words.remove}
              </Button>
            )}
          </div>
        ))}
        <AddButtons
          full={
            accepted.length < MAX_ACCEPTED
              ? undefined
              : words.atMost(MAX_ACCEPTED)
          }
          buttons={[
            {
              label: words.addAccepted,
              onPress: () => {
                onChange({ accepted: [...accepted, ""] });
              },
            },
          ]}
        />
      </div>
    </>
  );
}

/** The answers accepted of what candidates type to `draft`. */
export function Typed({ draft, ...props }: AnswersProps): ReactNode {
  return <TypedAnswer {...props} typed={draft} language={draft.language} />;
}
