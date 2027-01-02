/**
 * The paths of the screens a staff session shows, each with its parameters
 * as `:name`. The shell finds the screen of the page's path here, so a
 * screen has its path in this table or is shown at none.
 */

/**
 * The paths, of which the first that matches is taken: one that names a
 * screen stands before one whose parameter would take its name.
 */
export const SCREEN_PATHS = [
  "/account",
  "/examinations",
  "/examinations/new",
  "/examinations/:examination",
  "/examinations/:examination/settings",
  "/examinations/:examination/markers",
  "/examinations/:examination/cohort-scores",
  "/examinations/:examination/candidates",
  "/examinations/:examination/candidates/:entry",
  "/examinations/:examination/absent",
  "/examinations/:examination/rooms",
  "/examinations/:examination/rooms/:room",
  "/examinations/:examination/room-times",
  "/examinations/:examination/room-division",
  "/examinations/:examination/access-codes",
  "/examinations/:examination/invigilation",
  "/examinations/:examination/invigilation/incident",
  "/examinations/:examination/invigilation/move",
  "/examinations/:examination/invigilation/:entry",
  "/examinations/:examination/invigilation/:entry/move",
  "/examinations/:examination/report",
  "/examinations/:examination/marking",
  "/examinations/:examination/marking/:item/:taken",
  "/examinations/:examination/results",
  "/examinations/:examination/results/rescoring",
  "/examinations/:examination/results/rescoring/changes",
  "/examinations/:examination/results/:attempt",
  "/examinations/:examination/results/:attempt/withdrawal",
  "/examinations/:examination/results/:attempt/termination",
  "/examinations/:examination/results/:attempt/hold",
  "/examinations/:examination/results/:attempt/:scored",
  "/item-bank",
  "/item-bank/import",
  "/item-bank/new-test",
  "/item-bank/templates",
  "/item-bank/templates/:template",
  "/item-bank/templates/:template/sections/:section",
  "/item-bank/assembly",
  "/item-bank/questions/new",
  "/item-bank/questions/paste",
  "/item-bank/questions/new/preview",
  "/item-bank/passages/new",
  "/item-bank/question-sets/new",
  "/item-bank/:content",
  "/item-bank/:content/revision",
  "/item-bank/:content/revision/preview",
  "/item-bank/:content/versions/:version",
  "/item-bank/:content/versions/:version/preview",
  "/candidates",
  "/candidates/new",
  "/candidates/import",
  "/candidates/photos",
  "/candidates/groups",
  "/candidates/groups/:group",
  "/candidates/:record",
  "/settings",
  "/settings/staff-members",
  "/settings/staff-members/new",
  "/settings/staff-members/import",
  "/settings/staff-members/:member",
  "/settings/platform-credentials",
  "/settings/platform-credentials/new",
  "/settings/platform-credentials/:credential",
  "/settings/audit-trail",
  "/settings/closed-examinations",
  "/settings/photos",
] as const;

export type ScreenPath = (typeof SCREEN_PATHS)[number];

/** The first segment of `Path`, which an area's paths share. */
type FirstSegment<Path extends string> =
  Path extends `/${infer Segment}/${string}` ? `/${Segment}` : Path;

/** The path of an area's own screen: that of one's account is of none. */
export type AreaPath = Exclude<FirstSegment<ScreenPath>, "/account">;

/** The names of the parameters of the path `Path`. */
type ParameterOf<Path extends string> =
  Path extends `${infer Head}/${infer Rest}`
    ? ParameterOf<Head> | ParameterOf<Rest>
    : Path extends `:${infer Name}`
      ? Name
      : never;

/** The values of the parameters of the path `Path`, by name. */
export type PathParameters<Path extends string> = Readonly<
  Record<ParameterOf<Path>, string>
>;

/** The segments of `path`, without the empty ones a slash at its end gives. */
function segmentsOf(path: string): readonly string[] {
  return path.split("/").filter((segment) => segment !== "");
}

/** What `segment` of an address encodes, `undefined` when it does nothing. */
function decoded(segment: string): string | undefined {
  try {
    return decodeURIComponent(segment);
  } catch {
    // A percent sign in an address typed by hand may encode no character.
    return undefined;
  }
}

/**
 * The parameters that hold what a person or a test named, in any characters.
 * A screen encodes them where it asks for what they name.
 */
const NAMES: readonly string[] = [":item", ":room", ":section"];

/**
 * Whether `value` can be an identifier of the platform. A link can hold
 * anything in the place of one, such as `../users/me`, which would lead a
 * request whose path is made with it to another address.
 */
export function isIdentifier(value: string): boolean {
  return /^[\w-]+$/.test(value);
}

/** The parameters `path` gives those of `screen`, if it is a path of it. */
function parametersIn(
  path: readonly string[],
  screen: readonly string[],
): Readonly<Record<string, string>> | undefined {
  if (path.length !== screen.length) {
    return undefined;
  }
  const parameters: Record<string, string> = {};
  for (const [index, segment] of screen.entries()) {
    const given = path[index] ?? "";
    if (!segment.startsWith(":")) {
      if (given !== segment) {
        return undefined;
      }
      continue;
    }
    const value = decoded(given);
    if (
      value === undefined ||
      !(NAMES.includes(segment) || isIdentifier(value))
    ) {
      return undefined;
    }
    parameters[segment.slice(1)] = value;
  }
  return parameters;
}

/** The screen of the page's path `path`, with the parameters it gives. */
export function screenAt(path: string):
  | {
      readonly screen: ScreenPath;
      readonly parameters: Readonly<Record<string, string>>;
    }
  | undefined {
  const segments = segmentsOf(path);
  for (const screen of SCREEN_PATHS) {
    const parameters = parametersIn(segments, segmentsOf(screen));
    if (parameters !== undefined) {
      return { screen, parameters };
    }
  }
  return undefined;
}
