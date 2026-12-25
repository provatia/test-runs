import type { Me } from "@provatia/platform-client";
import type { ReactNode } from "react";
import { expect, test } from "vitest";

import {
  ActorName,
  ActorNames,
  useActorNames,
  useRenewActorNames,
} from "../../../src/api/actor-names.tsx";
import { answerRequests, drawn, showScreen } from "../../support.tsx";

const ADMINISTRATOR: Me = {
  id: "stf_1",
  email_address: "ani@example.org",
  display_name: "Ani Wijaya",
  roles: ["administrator"],
  scopes: ["audit:read"],
  locale: null,
  photos_held: false,
  assignments: [],
};

/** A screen that names the staff member `stf_2`. */
function Screen(): ReactNode {
  return <ActorName actor="stf_2" names={useActorNames()} />;
}

test("the names of actors are read once for the screens of a staff session, and again after one is given", async () => {
  let name = "Budi Santoso";
  const requests = answerRequests((path) => ({
    data: path.startsWith("/v1/staff-members")
      ? [{ id: "stf_2", display_name: name }]
      : [],
  }));
  const held: { renew?: () => void } = {};
  function Renewing(): ReactNode {
    held.renew = useRenewActorNames();
    return null;
  }
  const session = (screen: ReactNode) => (
    <ActorNames me={ADMINISTRATOR}>{screen}</ActorNames>
  );
  const { host, show } = showScreen(session(<Renewing />));
  expect(requests()).toEqual([]);
  show(session(<Screen key="first" />));
  await expect.poll(() => host.textContent).toBe("Budi Santoso");
  show(session(<Screen key="second" />));
  await drawn();
  expect(host.textContent).toBe("Budi Santoso");
  expect([...requests()].sort()).toEqual([
    "/v1/platform-credentials",
    "/v1/staff-members",
  ]);

  name = "Budi Hartono";
  held.renew?.();
  show(session(<Screen key="third" />));
  await expect.poll(() => host.textContent).toBe("Budi Hartono");
  expect(requests()).toHaveLength(4);
});

test("a staff member who has renamed themselves is named as they are now", async () => {
  answerRequests((path) => ({
    data: path.startsWith("/v1/staff-members")
      ? [
          { id: "stf_1", display_name: "Ani Wijaya" },
          { id: "stf_2", display_name: "Budi Santoso" },
        ]
      : [],
  }));
  function Both(): ReactNode {
    const names = useActorNames();
    return ["stf_1", "stf_2"].map((actor) => (
      <p key={actor}>
        <ActorName actor={actor} names={names} />
      </p>
    ));
  }
  const session = (me: Me) => (
    <ActorNames me={me}>
      <Both />
    </ActorNames>
  );
  const { host, show } = showScreen(session(ADMINISTRATOR));
  await expect.poll(() => host.textContent).toBe("Ani WijayaBudi Santoso");
  show(session({ ...ADMINISTRATOR, display_name: "Ani Hartono" }));
  expect(host.textContent).toBe("Ani HartonoBudi Santoso");
});

test("two former staff members are told apart by the end of their identifiers", async () => {
  answerRequests((path) => ({
    data: path.startsWith("/v1/staff-members")
      ? [
          { id: "stf_01mam48gt5e9bsdz83g2aad6gt", display_name: null },
          { id: "stf_01mam48rf4e1gbmayvcp9j98xj", display_name: null },
        ]
      : [],
  }));
  function Both(): ReactNode {
    const names = useActorNames();
    return [
      "stf_01mam48gt5e9bsdz83g2aad6gt",
      "stf_01mam48rf4e1gbmayvcp9j98xj",
    ].map((actor) => (
      <p key={actor}>
        <ActorName actor={actor} names={names} />
      </p>
    ));
  }
  const { host } = showScreen(
    <ActorNames me={ADMINISTRATOR}>
      <Both />
    </ActorNames>,
  );
  await expect
    .poll(() => host.textContent)
    .toBe("Former staff member d6gtFormer staff member 98xj");
});

test("a staff member who is no administrator is named themselves, and another a colleague, with no request", () => {
  const requests = answerRequests(() => ({ data: [] }));
  function Own(): ReactNode {
    const names = useActorNames();
    return ["stf_1", "stf_2"].map((actor) => (
      <p key={actor}>
        <ActorName actor={actor} names={names} />
      </p>
    ));
  }
  const { host } = showScreen(
    <ActorNames me={{ ...ADMINISTRATOR, roles: ["invigilator"] }}>
      <Own />
    </ActorNames>,
  );
  expect(host.textContent).toBe("Ani WijayaA colleague");
  expect(requests()).toEqual([]);
});
