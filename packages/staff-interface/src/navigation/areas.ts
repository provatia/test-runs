/**
 * The areas of the staff interface, each shown to a staff member whose roles
 * give it (`specs/platform/staff-interface/navigation` "Screens follow the
 * roles").
 */
import type { Me } from "@provatia/platform-client";

import type { AreaPath } from "./paths.ts";

/** The name of an area, by which its strings are found. */
export type AreaName = "examinations" | "itemBank" | "candidates" | "settings";

/** An area of the staff interface. */
export interface Area {
  readonly name: AreaName;
  /** The path of its screen, under which its other screens are. */
  readonly path: AreaPath;
  /** What shows it: one of these scopes, or the administrator role. */
  readonly needs: readonly Me["scopes"][number][] | "administrator";
}

/** The areas, in the order the navigation shows them. */
const AREAS: readonly Area[] = [
  {
    name: "examinations",
    path: "/examinations",
    // A marker is shown the examinations with a response to mark.
    needs: ["examinations:read", "marks:write"],
  },
  { name: "itemBank", path: "/item-bank", needs: ["content:read"] },
  { name: "candidates", path: "/candidates", needs: ["candidates:read"] },
  { name: "settings", path: "/settings", needs: "administrator" },
];

/**
 * The areas the roles of `me` give, of which the first is the one they
 * arrive at.
 */
export function areasOf(me: Pick<Me, "roles" | "scopes">): Area[] {
  return AREAS.filter(({ needs }) =>
    needs === "administrator"
      ? me.roles.includes(needs)
      : needs.some((scope) => me.scopes.includes(scope)),
  );
}
