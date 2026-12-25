/**
 * A form of an examination that is left, or shows something else, once it is
 * saved: the settings, a mark, or a score. Its fields take nothing meanwhile.
 */
import { type ReactNode, useRef } from "react";

import type { Operation } from "../../api/operation.ts";
import type { FieldRules } from "../../api/refusal.tsx";
import type { Act } from "../../components/index.ts";
import { Form } from "../../forms/form.tsx";

/** The form, whose fields are `children`. */
export function SavedForm({
  layout,
  operation,
  rules,
  isAlone = false,
  isSaving,
  buttons,
  onSubmit,
  children,
}: {
  readonly layout: "column" | "section";
  /** The operation that saves them. */
  readonly operation: Operation;
  readonly rules: FieldRules;
  /** Whether its head gives the rules, as that of {@link Form} does. */
  readonly isAlone?: boolean;
  readonly isSaving: boolean;
  /** What stands under the fields, the button that saves them first. */
  readonly buttons: ReactNode;
  readonly onSubmit: Act;
  readonly children: ReactNode;
}): ReactNode {
  const end = useRef<HTMLDivElement>(null);
  return (
    <Form
      operation={operation}
      rules={rules}
      isAlone={isAlone}
      layout={layout}
      onSubmit={() => {
        // Enter in a field submits too, and fields that take nothing lose
        // the focus.
        end.current?.querySelector("button")?.focus({ preventScroll: true });
        onSubmit();
      }}
    >
      <div
        className={layout === "column" ? "staff-form" : "staff-section"}
        inert={isSaving}
      >
        {children}
      </div>
      <div ref={end} className="staff-section">
        {buttons}
      </div>
    </Form>
  );
}
