/**
 * The parts the fields share: a description and an error, each referred to
 * from the control by the identifiers `useFieldIds` gives.
 */
import { type ReactNode, useId } from "react";

/** The identifiers of a field's control, description, and error. */
export interface FieldIds {
  readonly control: string;
  readonly description: string;
  readonly error: string;
}

/** The identifiers of a field's parts, unique in the page. */
export function useFieldIds(): FieldIds {
  const id = useId();
  return {
    control: `${id}-control`,
    description: `${id}-description`,
    error: `${id}-error`,
  };
}

/**
 * The value of `aria-describedby` of a control with a description and an
 * error when they are given.
 */
export function describedBy(
  ids: FieldIds,
  description: string | undefined,
  errorMessage: string | undefined,
): string | undefined {
  const parts = [];
  if (description !== undefined) {
    parts.push(ids.description);
  }
  if (errorMessage !== undefined) {
    parts.push(ids.error);
  }
  return parts.join(" ") || undefined;
}

/**
 * A field's description and error, when they are given. The error is said as
 * it comes, since a field that has the focus already does not take it again
 * to be read with it.
 */
export function FieldNotes({
  ids,
  description,
  errorMessage,
}: {
  readonly ids: FieldIds;
  readonly description: string | undefined;
  readonly errorMessage: string | undefined;
}): ReactNode {
  return (
    <>
      {description === undefined ? null : (
        <span id={ids.description} className="provatia-field-description">
          {description}
        </span>
      )}
      {errorMessage === undefined ? null : (
        <span id={ids.error} className="provatia-field-error" role="alert">
          {errorMessage}
        </span>
      )}
    </>
  );
}
