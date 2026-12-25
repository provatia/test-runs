/** An examination among others to choose from. */
import type { ListedExamination } from "@provatia/platform-client";

import type { Language } from "../locales/locale.ts";
import { shownTime } from "../language/time.ts";

/**
 * The option that chooses `examination`: by its title, and by when it opens,
 * since a make-up examination may have the title of the first.
 */
export function examinationChoice(
  { id, title, opens_at: opens }: ListedExamination,
  language: Language,
): { readonly value: string; readonly label: string } {
  return { value: id, label: `${title}, ${shownTime(opens, language)}` };
}
