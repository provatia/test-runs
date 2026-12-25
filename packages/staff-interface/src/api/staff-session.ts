/**
 * Whose staff session the browser holds. Its tabs share the session's cookie,
 * which no page can read, so the tab in which somebody signs in or out writes
 * down for the others who holds it.
 */
import type { Me } from "@provatia/platform-client";
import { createContext } from "react";

/** The staff member whose screens are shown. */
export const MeContext = createContext<Me | undefined>(undefined);

/**
 * The name under which the browser keeps the identifier of the staff member
 * who signed in last, until they sign out.
 */
const HOLDER = "provatia-staff-member";

/** Whether the browser's staff session is that of the staff member `id`. */
export function isHolder(id: string): boolean {
  return localStorage.getItem(HOLDER) === id;
}

/** Writes down that the staff member `id` has signed in, or, with none, out. */
export function writeHolder(id?: string): void {
  if (id === undefined) {
    localStorage.removeItem(HOLDER);
  } else {
    localStorage.setItem(HOLDER, id);
  }
}
