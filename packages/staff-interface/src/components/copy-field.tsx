/**
 * A copy field of the staff interface: a value to hand on, such as a link
 * or a secret, shown whole, with a button that copies it to the clipboard
 * and says whether it did.
 */
import "./copy-field.css";
import { type ReactNode, useRef, useState } from "react";

import { copyText } from "../clipboard.ts";
import { Button } from "./button.tsx";
import { FieldNotes, useFieldIds } from "./field-parts.tsx";

/** The properties of a copy field. */
interface CopyFieldProps {
  /** The label, the accessible name of the value with its button. */
  readonly label: string;
  /** The value. */
  readonly value: string;
  /** What the button that copies the value shows. */
  readonly copyLabel: string;
  /** What is said once the value is copied. */
  readonly copiedText: string;
  /**
   * What is said when the browser does not let the page copy: the value is
   * then selected, for the staff member to copy.
   */
  readonly notCopiedText: string;
  /** What the value is for, shown under it. */
  readonly description?: string;
}

/** A copy field. */
export function CopyField({
  label,
  value,
  copyLabel,
  copiedText,
  notCopiedText,
  description,
}: CopyFieldProps): ReactNode {
  const ids = useFieldIds();
  const shown = useRef<HTMLElement>(null);
  /** What became of the last copy, and of which value. */
  const [copied, setCopied] = useState({ value, said: "" });

  const copy = async () => {
    // The same words are announced again only where they were gone.
    setCopied({ value, said: "" });
    const isCopied = await copyText(value);
    if (!isCopied && shown.current !== null) {
      // The staff member copies the selected value.
      getSelection()?.selectAllChildren(shown.current);
    }
    setCopied({ value, said: isCopied ? copiedText : notCopiedText });
  };

  return (
    <div
      className="provatia-field"
      role="group"
      aria-labelledby={ids.control}
      aria-describedby={description === undefined ? undefined : ids.description}
    >
      <span id={ids.control} className="provatia-field-label">
        {label}
      </span>
      <code ref={shown} className="provatia-copy-value">
        {value}
      </code>
      <FieldNotes
        ids={ids}
        description={description}
        errorMessage={undefined}
      />
      <div className="provatia-copy-action">
        <Button
          onPress={() => {
            void copy();
          }}
        >
          {copyLabel}
        </Button>
        <span role="status">{copied.value === value ? copied.said : ""}</span>
      </div>
    </div>
  );
}
