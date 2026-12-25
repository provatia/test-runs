/**
 * What candidates read with each item of a test, a section, or a question
 * set. The text editor loads once the row it stands behind is opened.
 */
import type { ReactNode } from "react";

import { RefusedGroup } from "../../../api/refusal.tsx";
import { itemBankStrings } from "../../../locales/item-bank/strings.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { textEditorStrings } from "../../../locales/text-editor/strings.ts";
import {
  part,
  Parts,
  reloadPage,
  Unavailable,
} from "../../../navigation/parts.tsx";

const TextEditor = part(async (language) => {
  const [{ TextEditor: Loaded }] = await Promise.all([
    import("../question/text/text-editor.tsx"),
    textEditorStrings.load(language),
  ]);
  return Loaded;
});

/** The instructions `value`, a markup, empty for none. */
export function InstructionsField({
  value,
  description,
  isRefused,
  wasOpened,
  onChange,
}: {
  readonly value: string;
  /** With which questions candidates read them. */
  readonly description: string;
  readonly isRefused: boolean;
  /** Whether the row it stands behind was opened. */
  readonly wasOpened: boolean;
  readonly onChange: (value: string) => void;
}): ReactNode {
  const { assembly: words } = itemBankStrings.useStrings();
  const language = useLanguage();
  return (
    <>
      {isRefused ? (
        <RefusedGroup>{words.rules.instructions}</RefusedGroup>
      ) : null}
      {wasOpened ? (
        <Parts
          failed={<Unavailable language={language} onRetry={reloadPage} />}
        >
          <TextEditor
            label={words.instructions}
            description={description}
            takesPictures={false}
            language={language}
            value={value}
            onChange={onChange}
          />
        </Parts>
      ) : null}
    </>
  );
}
