/** The language a question is written in, said with its name until opened. */
import type { ReactNode } from "react";

import { Select } from "../../../components/index.ts";
import { Details } from "../../../forms/form.tsx";
import { useLanguageOptions } from "../../../language/languages.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { questionStrings } from "../../../locales/question/strings.ts";

/** The language of what was saved last while the page is open. */
let lastLanguage: string | undefined;

/** Has the next question begin in `language`, as the one just saved. */
export function rememberLanguage(language: string): void {
  lastLanguage = language;
}

/** The language a question begins in, at first the interface's. */
export function useFirstLanguage(): string {
  const shown = useLanguage();
  return lastLanguage ?? shown;
}

/** The field of the language `value`. */
export function LanguageField({
  value,
  onChange,
}: {
  readonly value: string;
  readonly onChange: (language: string) => void;
}): ReactNode {
  const words = questionStrings.useStrings();
  const languages = useLanguageOptions(value);
  return (
    <Details
      label={words.language}
      value={
        languages.find((language) => language.value === value)?.label ?? value
      }
      refusal={undefined}
    >
      <Select
        label={words.language}
        description={words.languageDescription}
        options={languages}
        value={value}
        onChange={onChange}
      />
    </Details>
  );
}
