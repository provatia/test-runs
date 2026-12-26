/** Who marks an examination, and the choice of them. */
import type {
  Me,
  PlatformCredential,
  StaffMember,
} from "@provatia/platform-client";
import { page, userEvent } from "vitest/browser";
import { expect, test } from "vitest";

import { MeContext } from "../../../../../src/api/staff-session.ts";
import { ENGLISH } from "../../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import {
  MarkersScreen,
  WhoMarks,
} from "../../../../../src/screens/examinations/marking/markers.tsx";
import {
  answerRequests,
  refused,
  shownButton,
  showScreen,
} from "../../../../support.tsx";
import { DRAFT } from "../support.ts";

const WORDS = EXAMINATIONS.markers;

/** A staff member named `name`, who marks unless `changes` say otherwise. */
function member(name: string, changes: Partial<StaffMember> = {}): StaffMember {
  return {
    id: `stf_${name}`,
    display_name: name,
    active: true,
    roles: ["marker"],
    assignments: [],
    ...changes,
  } as unknown as StaffMember;
}

/** A credential of the program `name`, which marks unless `changes` say otherwise. */
function credential(
  name: string,
  changes: Partial<PlatformCredential> = {},
): PlatformCredential {
  return {
    id: `cred_${name}`,
    name,
    scopes: ["marks:write"],
    expires_at: null,
    revoked_at: null,
    ...changes,
  } as unknown as PlatformCredential;
}

/** What the platform holds, and each choice it was sent, with its version. */
interface Held {
  chosen: readonly string[];
  readonly members: StaffMember[];
  readonly credentials?: readonly PlatformCredential[];
  readonly choices: (readonly [unknown, string | null])[];
  /** What a choice is answered with in the place of being kept. */
  refusal?: Response | undefined;
}

/** Answers for the platform that holds `held`. */
function answerFor(held: Held): void {
  answerRequests((path, body, headers) => {
    if (path === "/v1/examinations/exm_1") {
      return { ...DRAFT, state: "published" };
    }
    if (path.startsWith("/v1/staff-members")) {
      return { data: held.members };
    }
    if (path.startsWith("/v1/platform-credentials")) {
      return { data: held.credentials ?? [] };
    }
    if (body !== undefined) {
      held.choices.push([JSON.parse(body), headers.get("If-Match")]);
      if (held.refusal !== undefined) {
        return held.refusal;
      }
      held.chosen = (JSON.parse(body) as { markers: string[] }).markers;
    }
    return Response.json(
      { markers: held.chosen },
      { headers: { ETag: `"${String(held.choices.length)}"` } },
    );
  });
}

/** The boxes shown, each with its name and whether it is ticked. */
function boxes(host: HTMLElement): readonly (readonly [string, boolean])[] {
  return [
    ...host.querySelectorAll<HTMLInputElement>("input[type=checkbox]"),
  ].map((box) => [box.labels?.[0]?.textContent ?? "", box.checked]);
}

/** platform/staff-interface/results#Marker chosen before the examination */
test("whoever can mark is offered by name, and those ticked are chosen on the choice that was read", async () => {
  const held: Held = {
    chosen: [],
    members: [
      member("Gita"),
      member("Dewi"),
      member("Fajar", { roles: ["invigilator"] }),
      member("Hana", { active: false }),
    ],
    credentials: [
      credential("Essay scorer"),
      credential("Reader", { scopes: ["results:read"] }),
      credential("Old scorer", { revoked_at: "2026-12-01T08:00:00Z" }),
      credential("Lapsed scorer", { expires_at: "2020-12-01T08:00:00Z" }),
    ],
    choices: [],
  };
  answerFor(held);
  const { host } = showScreen(<MarkersScreen id="exm_1" />);
  await expect
    .poll(() => boxes(host))
    .toEqual([
      ["Dewi", false],
      ["Gita", false],
      [WORDS.program("Essay scorer"), false],
    ]);
  expect(host.textContent).toContain(WORDS.explanation);

  await userEvent.click(page.getByRole("checkbox", { name: "Dewi" }));
  await userEvent.click(await shownButton(host, ENGLISH.save));

  await expect
    .poll(() => held.choices)
    .toEqual([[{ markers: ["stf_Dewi"] }, '"0"']]);
  expect(host.textContent).not.toContain(WORDS.nobodyCan);
});

/** platform/staff-interface/results#Chosen marker who can no longer mark */
test("one chosen who can mark no more stays ticked with the reason, and the page says when nobody ticked can", async () => {
  const held: Held = {
    chosen: ["stf_Hana", "cred_Old scorer"],
    members: [member("Dewi"), member("Hana", { active: false })],
    credentials: [
      credential("Old scorer", { revoked_at: "2026-12-01T08:00:00Z" }),
    ],
    choices: [],
  };
  answerFor(held);
  const { host } = showScreen(<MarkersScreen id="exm_1" />);
  await expect
    .poll(() => boxes(host))
    .toEqual([
      ["Dewi", false],
      ["Hana", true],
      [WORDS.program("Old scorer"), true],
    ]);
  const hana = page.getByRole("checkbox", { name: "Hana" });
  await expect
    .element(hana)
    .toHaveAccessibleDescription(`${WORDS.cannot} ${WORDS.marksStay}`);
  expect(host.textContent).toContain(WORDS.nobodyCan);

  await userEvent.click(page.getByRole("checkbox", { name: "Dewi" }));
  await expect.poll(() => host.textContent).not.toContain(WORDS.nobodyCan);
  await userEvent.click(await shownButton(host, ENGLISH.save));
  await expect
    .poll(() => held.choices)
    .toEqual([
      [{ markers: ["stf_Dewi", "stf_Hana", "cred_Old scorer"] }, '"0"'],
    ]);
});

test("a marker who left as they were ticked is named by the refusal, and what was ticked stays", async () => {
  const held: Held = {
    chosen: [],
    members: [member("Dewi"), member("Gita")],
    choices: [],
    refusal: refused(422, "invalid_request", ["/markers/0"]),
  };
  answerFor(held);
  const { host } = showScreen(<MarkersScreen id="exm_1" />);
  await expect.poll(() => boxes(host)).toHaveLength(2);
  await userEvent.click(page.getByRole("checkbox", { name: "Dewi" }));
  await userEvent.click(await shownButton(host, ENGLISH.save));
  await expect
    .poll(() => host.textContent)
    .toContain(ENGLISH.fields["/markers/*"]);
  expect(boxes(host)).toEqual([
    ["Dewi", true],
    ["Gita", false],
  ]);
});

test("an organisation in which nobody marks is told so, and led to its staff", async () => {
  answerFor({
    chosen: [],
    members: [member("Fajar", { roles: ["invigilator"] })],
    choices: [],
  });
  const { host } = showScreen(<MarkersScreen id="exm_1" />);
  await expect.poll(() => host.textContent).toContain(WORDS.none);
  await expect
    .element(page.getByRole("link", { name: WORDS.toStaff }))
    .toHaveAttribute("href", "/settings/staff-members");
  expect(boxes(host)).toEqual([]);
});

test("who marks an examination is said by name, ten at most, with the way to choose", async () => {
  const many = Array.from({ length: 12 }, (_, index) =>
    member(`Marker ${String(index + 1)}`),
  );
  const held: Held = {
    chosen: [],
    members: [member("Dewi"), member("Gita"), ...many],
    choices: [],
  };
  answerFor(held);
  const administrator = {
    id: "stf_ani",
    display_name: "Ani Wijaya",
    roles: ["administrator"],
  } as unknown as Me;
  const shown = (key: string) => (
    <MeContext key={key} value={administrator}>
      <WhoMarks id="exm_1" />
    </MeContext>
  );
  const { host, show } = showScreen(shown("nobody"));
  await expect.poll(() => host.textContent).toContain(WORDS.everyMarker);

  held.chosen = ["stf_Dewi", "stf_Gita"];
  show(shown("two"));
  await expect
    .poll(() => host.textContent)
    .toContain(WORDS.markedBy("Dewi and Gita"));

  held.chosen = many.map(({ id }) => id);
  show(shown("many"));
  await expect
    .poll(() => host.textContent)
    .toContain(`Marker 10, and ${EXAMINATIONS.absences.others(2)}.`);
  expect(host.textContent).not.toContain("Marker 11");
  await expect
    .element(page.getByRole("link", { name: WORDS.choose }))
    .toHaveAttribute("href", "/examinations/exm_1/markers");
});
