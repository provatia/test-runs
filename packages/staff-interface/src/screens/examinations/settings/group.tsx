/** What the fields of the settings have in common. */
import type { Scope } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import type { FieldRules, Refusal } from "../../../api/refusal.tsx";
import { asPermitted, mayRelease, type Settings } from "./settings.ts";

/** What a field shows and changes. */
export interface FieldsProps {
  readonly settings: Settings;
  readonly rules: FieldRules;
  readonly refusal: Refusal | undefined;
  readonly onChange: (settings: Settings) => void;
}

/**
 * `value`, or the last there was while there is none: what a choice that is
 * made again gives back.
 */
export function useLast<Value>(value: Value | undefined): Value | undefined {
  const [last, setLast] = useState(value);
  if (value !== undefined && value !== last) {
    setLast(value);
  }
  return value ?? last;
}

/**
 * What changes `settings`, those of a draft, make them for a staff member with
 * `scopes`, as {@link asPermitted} gives them.
 */
export function usePermitted(
  settings: Settings,
  scopes: readonly Scope[],
): (changed: Settings) => Settings {
  const last = useLast(mayRelease(settings, scopes) ? settings : undefined);
  return (changed) => asPermitted(changed, settings, last ?? changed, scopes);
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
