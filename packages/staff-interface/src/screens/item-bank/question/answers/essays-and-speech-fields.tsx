/** What an essay and a spoken answer ask, and how markers mark them. */
import type { ReactNode } from "react";

import { Checkbox, TextField } from "../../../../components/index.ts";
import { useStrings } from "../../../../locales/localization.tsx";
import { questionStrings } from "../../../../locales/part-strings.ts";
import { TextEditor } from "../text/text-editor.tsx";
import type { AnswersProps } from "./props.ts";
import { Range } from "./range.tsx";

/** The guide by which markers mark the answers to `draft`. */
function Guide({ draft, place, faults, onChange }: AnswersProps): ReactNode {
  const { guideForMarkers } = useStrings();
  const words = questionStrings.useStrings();
  return (
    <div id={place("guide")}>
      <TextEditor
        label={guideForMarkers}
        description={words.guideDescription}
        language={draft.language}
        value={draft.guide}
        isChecked={faults.isChecked}
        onChange={(guide) => onChange({ guide })}
      />
    </div>
  );
}

/** The range of words of an essay, and its guide. */
export function Essay(props: AnswersProps): ReactNode {
  const { draft, place, faults, onChange } = props;
  const words = questionStrings.useStrings();
  return (
    <>
      <Range
        id={place("words")}
        label={words.lengthOfEssay}
        ends={[
          {
            label: words.leastWords,
            value: draft.leastWords,
            onChange: (leastWords) => onChange({ leastWords }),
          },
          {
            label: words.greatestWords,
            value: draft.greatestWords,
            onChange: (greatestWords) => onChange({ greatestWords }),
          },
        ]}
        description={words.wordsDescription}
        {...faults.at(place("words"))}
      />
      <Guide {...props} />
    </>
  );
}

/** The seconds of a spoken answer, what it lets a candidate do, and its guide. */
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
            onChange={(prepareSeconds) => onChange({ prepareSeconds })}
            {...faults.at(place("prepare"))}
          />
        </div>
        <div id={place("speak")}>
          <TextField
            label={words.speakSeconds}
            inputMode="numeric"
            autoComplete="off"
            value={draft.speakSeconds}
            onChange={(speakSeconds) => onChange({ speakSeconds })}
            {...faults.at(place("speak"))}
          />
        </div>
      </div>
      <Checkbox
        label={words.beginEarly}
        isSelected={draft.beginEarly}
        onChange={(beginEarly) => onChange({ beginEarly })}
      />
      <Checkbox
        label={words.playback}
        isSelected={draft.playback}
        onChange={(playback) => onChange({ playback })}
      />
      <Guide {...props} />
    </>
  );
}
