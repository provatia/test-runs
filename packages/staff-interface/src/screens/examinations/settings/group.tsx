/** What the fields of the settings have in common. */
import type { ReactNode } from "react";

import type { FieldRules, Refusal } from "../../../api/refusal.tsx";
import type { Settings } from "./settings.ts";

/** What a field shows and changes. */
export interface FieldsProps {
  readonly settings: Settings;
  readonly rules: FieldRules;
  readonly refusal: Refusal | undefined;
  readonly onChange: (settings: Settings) => void;
}

/** Settings that act together on a candidate, under a heading. */
export function SettingsGroup({
  title,
  children,
}: {
  readonly title: string;
  readonly children: ReactNode;
}): ReactNode {
  return (
    <fieldset className="staff-group">
      <legend>
        <h2>{title}</h2>
      </legend>
      {children}
    </fieldset>
  );
}

/** Settings that no longer change, `children`, and why, `reason`. */
export function Fixed({
  label,
  reason,
  children,
}: {
  readonly label?: string;
  readonly reason: string;
  readonly children: ReactNode;
}): ReactNode {
  return (
    <div className="provatia-field">
      {label === undefined ? null : (
        <span className="provatia-field-label">{label}</span>
      )}
      {children}
      <p className="provatia-field-description">{reason}</p>
    </div>
  );
}
