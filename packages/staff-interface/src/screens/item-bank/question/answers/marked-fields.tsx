/** What an essay and a spoken answer ask, and how markers mark them. */
import type { ReactNode } from "react";

import {
  FieldNotes,
  useFieldIds,
} from "../../../../components/field-parts.tsx";
import { TextField } from "../../../../components/index.ts";
import { questionStrings } from "../../../../locales/question/strings.ts";
import { TextEditor } from "../text/text-editor.tsx";
import type { AnswersProps } from "./fields.tsx";

/** The guide by which markers mark the answers to `draft`. */
function Guide({ draft, place, faults, onChange }: AnswersProps): ReactNode {
  const words = questionStrings.useStrings();
  return (
    <div id={place("guide")}>
      <TextEditor
        label={words.guide}
        description={words.guideDescription}
        language={draft.language}
        value={draft.guide}
        isChecked={faults.isChecked}
        onChange={(guide) => {
          onChange({ guide });
        }}
      />
    </div>
  );
}

/** The range of words of an essay, and its guide. */
export function Essay(props: AnswersProps): ReactNode {
  const { draft, place, faults, onChange } = props;
  const words = questionStrings.useStrings();
  const ids = useFieldIds();
  const { errorMessage } = faults.at(place("words"));
  return (
    <>
      <div id={place("words")} className="provatia-field">
        <div className="staff-question-numbers">
          <TextField
            label={words.leastWords}
            inputMode="numeric"
            autoComplete="off"
            value={draft.leastWords}
            onChange={(leastWords) => {
              onChange({ leastWords });
            }}
          />
          <TextField
            label={words.greatestWords}
            inputMode="numeric"
            autoComplete="off"
            value={draft.greatestWords}
            onChange={(greatestWords) => {
              onChange({ greatestWords });
            }}
          />
        </div>
        <FieldNotes
          ids={ids}
          description={words.wordsDescription}
          errorMessage={errorMessage}
        />
      </div>
      <Guide {...props} />
    </>
  );
}

/** The seconds of a spoken answer, and its guide. */
export function Spoken(props: AnswersProps): ReactNode {
  const { draft, place, faults, onChange } = props;
  const words = questionStrings.useStrings();
  return (
    <>
      <div className="staff-question-numbers">
        <div id={place("prepare")}>
          <TextField
            label={words.prepareSeconds}
            inputMode="numeric"
            autoComplete="off"
            value={draft.prepareSeconds}
            onChange={(prepareSeconds) => {
              onChange({ prepareSeconds });
            }}
            {...faults.at(place("prepare"))}
          />
        </div>
        <div id={place("speak")}>
          <TextField
            label={words.speakSeconds}
            inputMode="numeric"
            autoComplete="off"
            value={draft.speakSeconds}
            onChange={(speakSeconds) => {
              onChange({ speakSeconds });
            }}
            {...faults.at(place("speak"))}
          />
        </div>
      </div>
      <Guide {...props} />
    </>
  );
}
