/** The language of the words chosen in a text, or of the paragraph written. */
import type { ReactNode } from "react";

import { Select } from "../../../../components/index.ts";
import { useLanguageOptions } from "../../../../language/languages.ts";
import { textEditorStrings } from "../../../../locales/part-strings.ts";
import type { Writing } from "./commands.ts";

/** The field of the language of `writing`, in a text in `question`. */
export function LanguageOfWords({
  writing,
  question,
  onChoose,
}: {
  readonly writing: Writing | undefined;
  readonly question: string;
  readonly onChoose: (language: string) => void;
}): ReactNode {
  const words = textEditorStrings.useStrings();
  const value = writing?.language ?? question;
  const languages = useLanguageOptions(value);
  return (
    <Select
      label={
        writing?.hasChosen === true
          ? words.languageOfWords
          : words.languageOfParagraph
      }
      options={[
        { value: question, label: words.languageOfQuestion },
        ...languages.filter((language) => language.value !== question),
      ]}
      value={value}
      onChange={onChoose}
    />
  );
}
