/**
 * A file field of the staff interface: a button that opens the browser's
 * file chooser, with the name of the file chosen beside it. The native
 * control shows words of the browser's, in its language and not in that of
 * the interface.
 */
import { type ReactNode, useRef } from "react";

import type { Act } from "./act.ts";
import type { ButtonVariant } from "./button.tsx";
import { describedBy, FieldNotes, useFieldIds } from "./field-parts.tsx";

/** The properties of a file field. */
interface FileFieldProps {
  /** What the button shows, its accessible name. */
  readonly label: string;
  /** The name of the file chosen, if one is. */
  readonly fileName?: string;
  /**
   * What the field shows while no file is chosen, unless choosing one is all
   * it does.
   */
  readonly emptyText?: string;
  /** How the button looks. */
  readonly variant?: ButtonVariant;
  /** The media types and extensions the chooser offers, such as `.zip`. */
  readonly acceptedFileTypes?: readonly string[];
  /** What choosing a file does. */
  readonly onSelect?: Act<[file: File]>;
  /** What choosing several at once does, which the field then lets do. */
  readonly onSelectSeveral?: Act<[files: readonly File[]]>;
  /** What the field is for, shown under it. */
  readonly description?: string;
  /** Why the file is refused; the field is shown invalid while it is given. */
  readonly errorMessage?: string;
  /** Whether the field takes no file until it is possible. */
  readonly isDisabled?: boolean;
}

/** A file field. */
export function FileField({
  label,
  fileName,
  emptyText,
  variant = "secondary",
  acceptedFileTypes,
  onSelect,
  onSelectSeveral,
  description,
  errorMessage,
  isDisabled = false,
}: FileFieldProps): ReactNode {
  const ids = useFieldIds();
  const chooser = useRef<HTMLInputElement>(null);
  const notes = describedBy(ids, description, errorMessage);
  const chosen = fileName ?? emptyText;
  return (
    // A button is not announced as invalid, so the field says it for the form
    // that focuses the first one refused.
    <div
      className="provatia-field"
      data-invalid={errorMessage === undefined ? undefined : true}
    >
      <div className="provatia-file-field-row">
        <input
          ref={chooser}
          type="file"
          hidden
          accept={acceptedFileTypes?.join(",")}
          multiple={onSelectSeveral !== undefined}
          onChange={(event) => {
            const files = [...(event.target.files ?? [])];
            const [file] = files;
            if (file !== undefined) {
              onSelect?.(file);
              onSelectSeveral?.(files);
            }
            // The same file, corrected and chosen again, is a change too.
            event.target.value = "";
          }}
        />
        <button
          className="provatia-button"
          data-variant={variant}
          type="button"
          disabled={isDisabled}
          aria-describedby={
            [chosen === undefined ? undefined : ids.control, notes]
              .filter((part) => part !== undefined)
              .join(" ") || undefined
          }
          onClick={() => chooser.current?.click()}
        >
          {label}
        </button>
        {chosen === undefined ? null : (
          <span id={ids.control} className="provatia-field-description">
            {chosen}
          </span>
        )}
      </div>
      <FieldNotes
        ids={ids}
        description={description}
        errorMessage={errorMessage}
      />
    </div>
  );
}
