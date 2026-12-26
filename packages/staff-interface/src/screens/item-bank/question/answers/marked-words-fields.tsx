/** The words of a text that candidates may mark, and which are right. */
import type { ReactNode } from "react";

import {
  describedBy,
  FieldNotes,
  useFieldIds,
} from "../../../../components/field-parts.tsx";
import { Button, Checkbox } from "../../../../components/index.ts";
import { questionStrings } from "../../../../locales/part-strings.ts";
import { Said } from "../said.tsx";
import { markedPlacesOf } from "../words.ts";
import type { AnswersProps } from "./props.ts";

/** The marked words of `draft`, in the order of its text. */
export function MarkedWords({
  draft: { text, language, rightWords },
  place,
  faults,
  onChange,
  onUnmark,
  rowRef,
}: AnswersProps): ReactNode {
  const words = questionStrings.useStrings();
  const ids = useFieldIds();
  const marked = markedPlacesOf(text, "word");
  const { errorMessage } = faults.at(place("marked"));
  return marked.length === 0 ? null : (
    <div
      id={place("marked")}
      className="provatia-field"
      role="group"
      aria-labelledby={ids.control}
      aria-describedby={describedBy(ids, words.markedDescription, errorMessage)}
    >
      <span id={ids.control} className="provatia-field-label">
        {words.marked}
      </span>
      <span id={ids.description} className="provatia-field-description">
        {words.markedDescription}
      </span>
      {marked.map(({ id, words: said }, index) => (
        <div
          key={id}
          ref={rowRef}
          id={place(`marked-${id}`)}
          className="staff-question-marked"
        >
          <Checkbox
            label={
              <>
                {index + 1} {"\u00b7"} <Said words={said} language={language} />
              </>
            }
            isSelected={rightWords.includes(id)}
            onChange={(isRight) => {
              onChange({
                rightWords: isRight
                  ? [...rightWords, id]
                  : rightWords.filter((each) => each !== id),
              });
            }}
          />
          <Button
            variant="text"
            label={words.unmarkOf(said || words.picture)}
            onPress={() => onUnmark(id)}
          >
            {words.unmark}
          </Button>
        </div>
      ))}
      <FieldNotes
        ids={ids}
        description={undefined}
        errorMessage={errorMessage}
      />
    </div>
  );
}
