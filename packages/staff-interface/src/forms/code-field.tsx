/**
 * The field of the code an authenticator app shows, which a form that asks
 * for nothing after it sends by itself once its 6 digits are whole.
 */
import type { ReactNode } from "react";

import { type Act, TextField } from "../components/index.ts";
import { plain } from "../language/entered-text.ts";
import { useStrings } from "../locales/localization.tsx";

/** The digits of a code. */
const CODE_LENGTH = 6;

/** The field; `onWhole`, if given, takes a code as soon as it is whole. */
export function CodeField({
  value,
  onChange,
  onWhole,
  errorMessage,
}: {
  readonly value: string;
  readonly onChange: (code: string) => void;
  readonly onWhole?: Act<[code: string]>;
  readonly errorMessage?: string | undefined;
}): ReactNode {
  const { signIn: words } = useStrings();
  return (
    <TextField
      label={words.code}
      description={words.codeDescription}
      name="code"
      autoComplete="one-time-code"
      inputMode="numeric"
      isRequired
      value={value}
      onChange={(typed) => {
        // An app may show a space between its halves, which a paste keeps, as
        // it does what a page holds and does not show.
        const code = plain(typed).replaceAll(" ", "").slice(0, CODE_LENGTH);
        onChange(code);
        if (/^\d+$/.test(code) && code.length === CODE_LENGTH) {
          onWhole?.(code);
        }
      }}
      {...(errorMessage === undefined ? {} : { errorMessage })}
    />
  );
}
