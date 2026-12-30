import type { Me } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { examinationsScreens } from "../../../../src/screens/examinations/index.tsx";

const PARAMETERS = {
  examination: "exm_1",
  entry: "ent_1",
  room: "Lab 2",
  item: "itm_1",
  taken: "rsp_1",
  attempt: "att_1",
  scored: "rsp_1",
};

/** The paths whose screen opens for a staff member who holds `scopes`. */
function openedWith(...scopes: Me["scopes"]): string[] {
  const me = { scopes, roles: [] } as Partial<Me> as Me;
  return Object.entries(examinationsScreens)
    .filter(
      ([, screen]) => screen(PARAMETERS, me, () => undefined) !== undefined,
    )
    .map(([path]) => path);
}

test("a screen of an examination opens for whom its scopes let read all that it shows", () => {
  expect(openedWith()).toEqual(["/examinations"]);
  expect(openedWith("invigilation:read")).toEqual([
    "/examinations",
    "/examinations/:examination/invigilation",
    "/examinations/:examination/invigilation/:entry",
    "/examinations/:examination/report",
  ]);
  expect(openedWith("candidates:read", "entries:write")).toEqual([
    "/examinations",
    "/examinations/:examination/absent",
    "/examinations/:examination/room-division",
    "/examinations/:examination/access-codes",
  ]);
});
