/** What two people have changed of the same, each on a screen of their own. */
import type {
  CandidateRecord,
  Group,
  ListedContent,
  Me,
  Organization,
  StaffMember,
} from "@provatia/platform-client";
import type { ReactNode } from "react";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import {
  type Changing,
  useChanging,
  useLoaded,
} from "../../../src/api/loading.ts";
import { ENGLISH as NEEDS } from "../../../src/locales/access-needs/english.ts";
import { ENGLISH as CANDIDATES } from "../../../src/locales/candidates/english.ts";
import { ENGLISH } from "../../../src/locales/english.ts";
import { ENGLISH as SETTINGS } from "../../../src/locales/settings/english.ts";
import { AccessNeedsSection } from "../../../src/screens/candidates/access-needs.tsx";
import { GroupScreen } from "../../../src/screens/candidates/group.tsx";
import { TopicForm } from "../../../src/screens/item-bank/topic.tsx";
import { ClosedExaminationSettings } from "../../../src/screens/settings/closed-examinations.tsx";
import { StaffMemberScreen } from "../../../src/screens/settings/staff-members/staff-member.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  refused,
  showScreen,
} from "../../support.tsx";

/** `held` once the merge patch `patch` is made to it (RFC 7396, section 2). */
function merged(held: unknown, patch: unknown): unknown {
  if (typeof patch !== "object" || patch === null || Array.isArray(patch)) {
    return patch;
  }
  const object = { ...(held as Record<string, unknown> | undefined) };
  for (const [name, value] of Object.entries(patch)) {
    object[name] = value === null ? undefined : merged(object[name], value);
  }
  return object;
}

/**
 * A platform that holds `resource` at `path`, and refuses a change sent on
 * what it no longer holds. `change` changes it as somebody else does.
 */
function platformOf<Resource extends object>(path: string, resource: Resource) {
  const kept = { resource, changes: 0, sent: [] as unknown[] };
  const change = (changed: object) => {
    kept.resource = merged(kept.resource, changed) as Resource;
    kept.changes += 1;
  };
  answerRequests((asked, body, headers) => {
    if (asked !== path) {
      return { data: [] };
    }
    if (body !== undefined) {
      if (headers.get("if-match") !== `"${String(kept.changes)}"`) {
        return refused(412, "precondition_failed");
      }
      const changed = JSON.parse(body) as object;
      kept.sent.push(changed);
      change(changed);
    }
    return Response.json(kept.resource, {
      headers: { ETag: `"${String(kept.changes)}"` },
    });
  });
  return { kept, change };
}

/** Shows `children` once the resource of `path` is read. */
function Read<Resource>({
  path,
  children,
}: {
  readonly path: string;
  readonly children: (
    resource: Resource,
    changing: Omit<Changing<Resource>, "value">,
  ) => ReactNode;
}): ReactNode {
  const { value, ...changing } = useChanging(useLoaded<Resource>(path));
  return value === undefined ? null : children(value, changing);
}

/** The field of `host` whose label is `label`, once it is shown. */
async function fieldOf(
  host: HTMLElement,
  label: string,
): Promise<HTMLInputElement> {
  const labelled = () =>
    [...host.querySelectorAll("label")].find(
      (each) => each.textContent === label,
    )?.control;
  await expect.poll(labelled).toBeInstanceOf(HTMLInputElement);
  return labelled() as HTMLInputElement;
}

/** What `field` says beneath it, as a screen reader reads it with the field. */
function saidBy(field: HTMLElement): string {
  return (field.getAttribute("aria-describedby") ?? "")
    .split(" ")
    .map((id) => document.getElementById(id)?.textContent ?? "")
    .join(" ");
}

/** platform/staff-interface/actions#Topic changed by two people */
test("a topic changed over a colleague's stays in its field, which says what the colleague's was, and is stored at the next press", async () => {
  const { kept, change } = platformOf("/v1/content/itm_waves", {
    id: "itm_waves",
    topic: "Light",
  } as ListedContent);
  const { host } = showScreen(
    <Read<ListedContent> path="/v1/content/itm_waves">
      {(question, changing) => <TopicForm question={question} {...changing} />}
    </Read>,
  );
  const field = await fieldOf(host, ENGLISH.content.topic);
  await userEvent.fill(field, "Waves");
  change({ topic: "Sound" });
  press(buttonOf(host, ENGLISH.save));

  await expect
    .poll(() => saidBy(field))
    .toContain(ENGLISH.changedMeanwhile("Sound"));
  expect(field.value).toBe("Waves");
  await expect.poll(() => document.activeElement).toBe(field);
  expect(kept.resource.topic).toBe("Sound");
  press(buttonOf(host, ENGLISH.save));
  await expect.poll(() => kept.resource.topic).toBe("Waves");
  await expect.poll(() => field.getAttribute("aria-invalid")).toBeNull();
  expect(host.querySelector("[role='alert']")).toBeNull();
});

/** platform/staff-interface/actions#Topic changed by two people */
test("a retention says what a colleague changed it to", async () => {
  const { kept, change } = platformOf<Organization>("/v1/organization", {
    photo_retention_days: null,
    examination_retention_days: 365,
    next_examination_deletion: null,
  });
  const { host } = showScreen(<ClosedExaminationSettings />);
  const field = await fieldOf(host, SETTINGS.closedExaminations.retention);
  await userEvent.fill(field, "90");
  change({ examination_retention_days: 730 });
  press(buttonOf(host, ENGLISH.save));

  await expect
    .poll(() => saidBy(field))
    .toContain(ENGLISH.changedMeanwhile("730"));
  expect(field.value).toBe("90");
  expect(kept.resource.examination_retention_days).toBe(730);
});

/** platform/staff-interface/actions#Topic changed by two people */
test("the name of a group says what a colleague changed it to", async () => {
  const { kept, change } = platformOf("/v1/groups/grp_a", {
    id: "grp_a",
    name: "Class A",
  } as Group);
  const { host } = showScreen(<GroupScreen id="grp_a" isWriter />);
  const field = await fieldOf(host, CANDIDATES.groupName);
  await userEvent.fill(field, "Class 10A");
  change({ name: "Class A, morning" });
  press(buttonOf(host, ENGLISH.save));

  await expect
    .poll(() => saidBy(field))
    .toContain(ENGLISH.changedMeanwhile("Class A, morning"));
  expect(field.value).toBe("Class 10A");
  press(buttonOf(host, ENGLISH.save));
  await expect.poll(() => kept.resource.name).toBe("Class 10A");
});

/** platform/staff-interface/actions#Topic changed by two people */
test("the roles of a staff member say which a colleague left them", async () => {
  const { kept, change } = platformOf("/v1/staff-members/stf_citra", {
    id: "stf_citra",
    display_name: "Citra",
    email_address: "citra@example.com",
    roles: ["administrator", "marker"],
    assignments: [],
  } as unknown as StaffMember);
  const { host } = showScreen(
    <StaffMemberScreen
      id="stf_citra"
      me={{ id: "stf_ani", scopes: [] } as unknown as Me}
      onMeChanged={() => undefined}
    />,
  );
  press(await fieldOf(host, ENGLISH.roleNames.author));
  change({ roles: ["marker"] });
  press(buttonOf(host, ENGLISH.save));

  await expect
    .poll(() => host.textContent)
    .toContain(ENGLISH.changedMeanwhile(ENGLISH.roleNames.marker));
  expect(kept.sent).toEqual([]);
});

/** platform/staff-interface/actions#Access needs changed by two people */
test("the time a colleague gave a candidate meanwhile stays when another need is saved", async () => {
  const none = { breaks: false, interface_languages: [], active: [] };
  const { kept, change } = platformOf("/v1/candidate-records/rec_dewi", {
    id: "rec_dewi",
    name: "Dewi",
    pnp_document: null,
    access_needs: { ...none, offered: [] },
    other_needs: { stated: [], prohibited: [] },
  } as unknown as CandidateRecord);
  const { host } = showScreen(
    <Read<CandidateRecord> path="/v1/candidate-records/rec_dewi">
      {(record, changing) => (
        <AccessNeedsSection record={record} isWriter {...changing} />
      )}
    </Read>,
  );
  await expect.poll(() => host.querySelector("details")).not.toBeNull();
  host.querySelector("details")?.setAttribute("open", "");
  press(await fieldOf(host, NEEDS.supports["high-contrast"].label));
  const half = { kind: "multiplier", multiplier: 1.5 };
  change({ access_needs: { ...none, offered: [], more_time: half } });
  press(buttonOf(host, NEEDS.save));
  await expect
    .poll(() => host.textContent)
    .toContain(ENGLISH.problems.precondition_failed);
  expect(host.textContent).not.toContain(ENGLISH.changedMeanwhile());
  press(buttonOf(host, NEEDS.save));

  await expect.poll(() => kept.sent.length).toBe(1);
  expect(kept.sent[0]).toEqual({
    access_needs: { active: [{ support: "high-contrast" }] },
  });
});
