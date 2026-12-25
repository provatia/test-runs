/**
 * What each area gives the shell: for each of its paths, the screen shown
 * there, which the types hold to be one for every path of the table.
 */
import type { Me } from "@provatia/platform-client";
import type { ReactNode } from "react";

import type { PathParameters, ScreenPath } from "../navigation/paths.ts";

/**
 * The screen of each of `Paths`, given the parameters of the path, the
 * staff member, and what is given them again once a screen changed what
 * they read of themselves; or `undefined` when it is none for them.
 */
export type Screens<Paths extends ScreenPath> = {
  readonly [Path in Paths]: (
    parameters: PathParameters<Path>,
    me: Me,
    onMeChanged: (me: Me) => void,
  ) => ReactNode;
};

/** The paths of the area whose own screen is at `Area`. */
export type PathsOf<Area extends string> = Extract<
  ScreenPath,
  Area | `${Area}/${string}`
>;
