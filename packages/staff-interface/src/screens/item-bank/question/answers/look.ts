/** How the answers of a question look to candidates. */
import type { Question } from "@provatia/platform-client";

import {
  type Asked,
  type DraftLook,
  type Fault,
  isWithin,
  type Kind,
  type Place,
  whole,
} from "./asked.ts";

type Look = NonNullable<Question["look"]>;

/** What an author may state of the look of answers. */
export type LookSetting = keyof Omit<DraftLook, "read">;

/** The look that candidates see where a question states none. */
export const NO_LOOK: DraftLook = { width: "", lines: "" };

/** What is asked of the look of each kind that has any. */
const SETTINGS: Readonly<Partial<Record<Kind, readonly LookSetting[]>>> = {
  one_answer: ["labels", "columns"],
  several_answers: ["labels", "columns"],
  typed: ["width"],
  essay: ["lines"],
  gaps: ["words_side"],
  labels: ["words_side"],
};

/** What is asked of the look of the answers of `asked`. */
export function lookSettings({ kind, gaps }: Asked): readonly LookSetting[] {
  return kind === "gaps" && gaps.filled !== "from_bank"
    ? []
    : (SETTINGS[kind] ?? []);
}

/** The look that a question of the kind `kind` was read with. */
export function lookRead(kind: Kind, look: Look | undefined): DraftLook {
  const { labels, columns, words_side, width, lines } = look ?? {};
  return {
    ...(labels === undefined ? {} : { labels }),
    ...(columns === undefined ? {} : { columns }),
    ...(words_side === undefined ? {} : { words_side }),
    width: width?.toString() ?? "",
    lines: lines?.toString() ?? "",
    ...(look === undefined ? {} : { read: { kind, look } }),
  };
}

/** What the look of `asked` lacks. */
export function lookFaults(asked: Asked, place: Place): readonly Fault[] {
  return lookSettings(asked).some(
    (setting) =>
      (setting === "width" || setting === "lines") &&
      asked.look[setting].trim() !== "" &&
      !isWithin(asked.look[setting], 1, Infinity),
  )
    ? [{ kind: "look", at: place("look") }]
    : [];
}

/**
 * The member of the look of `asked`: what is stated here, and what was read
 * of the same kind and is not asked here.
 */
export function lookOf(asked: Asked): { readonly look?: Look } {
  const { kind, look, gaps } = asked;
  if (kind === "parts" || (kind === "gaps" && gaps.filled !== "from_bank")) {
    return {};
  }
  const { read, ...stated } = look;
  const members: Record<string, unknown> =
    read?.kind === kind ? { ...read.look } : {};
  for (const setting of lookSettings(asked)) {
    members[setting] =
      setting === "width" || setting === "lines"
        ? whole(stated[setting])
        : stated[setting];
  }
  const named = Object.entries(members).filter(
    ([, value]) => value !== undefined,
  );
  return named.length === 0 ? {} : { look: Object.fromEntries(named) };
}
