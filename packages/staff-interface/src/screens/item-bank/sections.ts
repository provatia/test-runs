/**
 * What the page of a test says of the whole of it, and what it lists of its
 * test parts and sections: each once, and only where it says more than the
 * one that holds it or those it holds
 * (`specs/platform/staff-interface/tests` "Sections on the page of a test").
 */
import type { ContentDescription } from "@provatia/platform-client";

/** The structure of a test, as its description gives it. */
export type TestStructure = NonNullable<ContentDescription["structure"]>;

type Part = TestStructure["parts"][number];
type Section = Part["sections"][number];
type Limits = TestStructure["time_limits"];

/** How many questions something holds, and how many a candidate is given. */
export type Questions = Pick<Section, "questions" | "questions_given">;

/** How a candidate moves through a section, and to it. */
export interface Moves {
  readonly mode: Part["navigation_mode"];
  /** Whether nobody goes back from it to the section before. */
  readonly isOneWay: boolean;
}

/** A test part or a section that the page lists. */
export interface Row extends Questions {
  readonly title: string;
  /** How many of the rows above it hold it. */
  readonly depth: number;
  /** The title of the nearest that does. */
  readonly within?: string;
  readonly time_limits: Limits;
  /** How a candidate moves through it, unless one that holds it says so. */
  readonly moves?: Moves;
}

/** What the page of a test says of the whole of it, and what it lists. */
interface Overview {
  /** The only test part, since not everybody may be given each of several. */
  readonly questions?: Questions;
  readonly time_limits: Limits;
  /** How a candidate moves through every section, where that is one way. */
  readonly moves?: Moves;
  readonly rows: readonly Row[];
}

/** Whether `limits` states a time. */
export function isLimited(limits: Limits): boolean {
  return Object.keys(limits).length > 0;
}

/**
 * The title `title` of a test part whose sections have `titles`, where it says
 * more than these, which the assessment platform joins for a part without one
 * (`specs/platform/test-assembly` "Title of a test part").
 */
export function ownTitle(
  title: string | undefined,
  titles: readonly string[],
): string | undefined {
  const joined = titles.join(", ");
  const isJoined =
    title === joined ||
    (title?.endsWith("…") === true && joined.startsWith(title.slice(0, -1)));
  return isJoined ? undefined : title;
}

/** The title of `part`, one of `parts`, where a page says it above its sections. */
export function partTitle(
  part: {
    readonly title?: string | undefined;
    readonly sections: readonly {
      readonly title: string;
      readonly depth?: number;
    }[];
  },
  parts: readonly unknown[],
): string | undefined {
  const outer = part.sections.filter(({ depth = 0 }) => depth === 0);
  return parts.length === 1
    ? undefined
    : ownTitle(
        part.title,
        outer.map(({ title }) => title),
      );
}

/** The time limits of what is held to both `one` and `other`. */
function both(one: Limits, other: Limits): Limits {
  const most = Math.min(
    one.maximum_seconds ?? Infinity,
    other.maximum_seconds ?? Infinity,
  );
  const least = Math.max(one.minimum_seconds ?? 0, other.minimum_seconds ?? 0);
  return {
    ...(most === Infinity ? {} : { maximum_seconds: most }),
    ...(least === 0 ? {} : { minimum_seconds: least }),
  };
}

/** `sections` without those that only repeat the title of what holds them. */
function withoutRepeated(sections: readonly Row[]): readonly Row[] {
  const rows: Row[] = [];
  // From the last to the first, since each stands before those it holds.
  for (const section of sections.toReversed()) {
    const next = rows.findIndex((row) => row.depth <= section.depth);
    const held = rows.splice(0, next === -1 ? rows.length : next);
    const isRepeated = held.every(
      (row) => row.title === section.title && !isLimited(row.time_limits),
    );
    rows.unshift(
      section,
      ...(isRepeated
        ? []
        : held.map((row) => ({ within: section.title, ...row }))),
    );
  }
  return rows;
}

/** The rows of `part`, one of `parts`, and of its sections. */
function rowsOf(part: Part, parts: readonly Part[]): readonly Row[] {
  const { time_limits: limits } = part;
  const isOne = part.sections.filter(({ depth }) => depth === 0).length === 1;
  const isListed =
    partTitle(part, parts) !== undefined ||
    (parts.length > 1 && !isOne && isLimited(limits));
  const listed = isListed
    ? [
        { ...part, depth: 0 },
        ...part.sections.map((each) => ({ ...each, depth: each.depth + 1 })),
      ]
    : part.sections.map((each) =>
        isOne && each.depth === 0
          ? { ...each, time_limits: both(limits, each.time_limits) }
          : each,
      );
  return withoutRepeated(listed).map((row, index) =>
    row.depth > 0
      ? row
      : {
          ...row,
          moves: {
            mode: part.navigation_mode,
            isOneWay: index === 0 && part !== parts[0],
          },
        },
  );
}

/** What the page of a test of the structure `structure` says. */
export function overviewOf({ time_limits, parts }: TestStructure): Overview {
  const rows = parts.flatMap((part) => rowsOf(part, parts));
  const [part, another] = parts;
  const only = another === undefined ? part : undefined;
  const moves = rows.flatMap((row) => row.moves ?? []);
  const last = moves.at(-1);
  const isAlike = moves.every(
    ({ mode, isOneWay }, index) =>
      mode === last?.mode && (index === 0 || isOneWay === last.isOneWay),
  );
  return {
    ...(only === undefined ? {} : { questions: only }),
    time_limits: [only, rows.length === 1 ? rows[0] : undefined].reduce(
      (limits, each) => both(limits, each?.time_limits ?? {}),
      time_limits,
    ),
    ...(isAlike && last !== undefined ? { moves: last } : {}),
    rows,
  };
}
