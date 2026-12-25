import type { Me } from "@provatia/platform-client";
import type { ReactNode } from "react";
import { expect, test } from "vitest";

import {
  ActorName,
  renewActorNames,
  useActorNames,
} from "../../../src/api/actor-names.tsx";
import { MeContext } from "../../../src/api/staff-session.ts";
import { answerRequests, drawn, showScreen } from "../../support.tsx";

/** The administrator `id`, another for each test: the names are kept by it. */
function administrator(id: string): Me {
  return {
    id,
    email_address: "ani@example.org",
    display_name: "Ani Wijaya",
    roles: ["administrator"],
    scopes: ["audit:read"],
    locale: null,
    photos_held: false,
    assignments: [],
  };
}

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
  const me = administrator("stf_once");
  const session = (screen: ReactNode) => (
    <MeContext value={me}>{screen}</MeContext>
  );
  const { host, show } = showScreen(session(null));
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
  renewActorNames();
  show(session(<Screen key="third" />));
  // Those known stay until the others are read.
  expect(host.textContent).toBe("Budi Santoso");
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
    <MeContext value={me}>
      <Both />
    </MeContext>
  );
  const me = administrator("stf_1");
  const { host, show } = showScreen(session(me));
  await expect.poll(() => host.textContent).toBe("Ani WijayaBudi Santoso");
  show(session({ ...me, display_name: "Ani Hartono" }));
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
    <MeContext value={administrator("stf_former")}>
      <Both />
    </MeContext>,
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
    <MeContext value={{ ...administrator("stf_1"), roles: ["invigilator"] }}>
      <Own />
    </MeContext>,
  );
  expect(host.textContent).toBe("Ani WijayaA colleague");
  expect(requests()).toEqual([]);
});

test("names that were refused are asked for again by the next screen, and none are shown to who signs in after", async () => {
  let isRefused = true;
  const requests = answerRequests((path) =>
    isRefused
      ? new Response(null, { status: 500 })
      : {
          data: path.startsWith("/v1/staff-members")
            ? [{ id: "stf_2", display_name: "Budi Santoso" }]
            : [],
        },
  );
  const session = (me: Me, name: string) => (
    <MeContext value={me}>
      <Screen key={name} />
    </MeContext>
  );
  const { host, show } = showScreen(
    session(administrator("stf_refused"), "first"),
  );
  await expect.poll(() => requests().length).toBe(2);
  await drawn();
  expect(host.textContent).toBe("A colleague");
  isRefused = false;
  show(session(administrator("stf_refused"), "second"));
  await expect.poll(() => host.textContent).toBe("Budi Santoso");

  isRefused = true;
  show(session(administrator("stf_next"), "third"));
  await drawn();
  expect(host.textContent).toBe("A colleague");
});
