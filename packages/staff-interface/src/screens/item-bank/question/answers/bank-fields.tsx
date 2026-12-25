/** The words that candidates put in gaps, or on the places of a picture. */
import type { ReactNode } from "react";

import {
  describedBy,
  FieldNotes,
  useFieldIds,
} from "../../../../components/field-parts.tsx";
import { Select } from "../../../../components/index.ts";
import { questionStrings } from "../../../../locales/question/strings.ts";
import type { Faults } from "../faults.ts";
import { wordsOf } from "../words.ts";
import type { DraftBank, Place } from "./asked.ts";
import { MAX_WORDS, shownWords, withWord } from "./bank.ts";
import { Lines } from "./lines.tsx";
import { Shown, Used } from "./rows.tsx";

/** The properties of what shows a bank. */
interface BankProps {
  readonly bank: DraftBank;
  readonly place: Place;
  readonly faults: Faults;
  readonly onChange: (bank: DraftBank) => void;
}

/** The words of `bank`, of which none added has an `id` of `taken`. */
export function Bank({
  bank,
  taken,
  description,
  language,
  place,
  faults,
  onChange,
}: BankProps & {
  readonly taken: readonly (string | undefined)[];
  /** What the words are for. */
  readonly description: string;
  readonly language: string;
}): ReactNode {
  const words = questionStrings.useStrings();
  const ids = useFieldIds();
  const { errorMessage } = faults.at(place("bank"));
  return (
    <div
      id={place("bank")}
      className="provatia-field"
      role="group"
      aria-labelledby={ids.control}
      aria-describedby={describedBy(ids, description, errorMessage)}
    >
      <span id={ids.control} className="provatia-field-label">
        {words.bank}
      </span>
      <span id={ids.description} className="provatia-field-description">
        {description}
      </span>
      <Lines
        name="word"
        place={place}
        lines={bank.words}
        language={language}
        faults={faults}
        least={0}
        most={MAX_WORDS}
        label={words.word}
        addLabel={words.addWord}
        onChange={(changed) => {
          onChange({ ...bank, words: changed });
        }}
        onAdd={() => {
          onChange(withWord(bank, taken));
        }}
      />
      <FieldNotes
        ids={ids}
        description={undefined}
        errorMessage={errorMessage}
      />
    </div>
  );
}

/** Which word of `bank` is right in the place that is called `label`. */
export function RightWord({
  bank,
  label,
  value,
  errorMessage,
  onChange,
}: {
  readonly bank: DraftBank;
  readonly label: string;
  /** The `id` of the word, if one is chosen. */
  readonly value: string | undefined;
  readonly errorMessage?: string;
  readonly onChange: (word: string | undefined) => void;
}): ReactNode {
  const words = questionStrings.useStrings();
  const written = shownWords(bank);
  return (
    <Select
      label={label}
      options={[
        { value: "", label: words.noWord },
        ...written.map(({ id, text }) => ({
          value: id,
          label: wordsOf(text) || words.picture,
        })),
      ]}
      value={written.some(({ id }) => id === value) ? (value ?? "") : ""}
      onChange={(chosen) => {
        onChange(chosen === "" ? undefined : chosen);
      }}
      {...(errorMessage === undefined ? {} : { errorMessage })}
    />
  );
}

/** How candidates find the words of `bank`, and how often each is used. */
export function BankRows({
  bank,
  onChange,
}: Pick<BankProps, "bank" | "onChange">): ReactNode {
  const words = questionStrings.useStrings();
  return (
    <>
      <Shown
        label={words.shownWords}
        lines={bank.words}
        shown={bank.shown}
        onOrder={(shown) => {
          onChange({ ...bank, shown });
        }}
      />
      <Used
        label={words.usedWords}
        lines={bank.words}
        onChange={(changed) => {
          onChange({ ...bank, words: changed });
        }}
      />
    </>
  );
}
