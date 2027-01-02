/** What is entered in a form while what it sent awaits its answer. */
import type { ReactNode } from "react";
import { expect, onTestFinished, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH as ACCOUNT } from "../../../src/locales/account/english.ts";
import { ENGLISH as NEEDS } from "../../../src/locales/access-needs/english.ts";
import { ENGLISH as CANDIDATES } from "../../../src/locales/candidates/english.ts";
import { ENGLISH } from "../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../src/locales/examinations/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../src/locales/item-bank/english.ts";
import { ENGLISH as SETTINGS } from "../../../src/locales/settings/english.ts";
import { Account } from "../../../src/screens/account.tsx";
import { CandidateRecordScreen } from "../../../src/screens/candidates/candidate-record.tsx";
import { RegisterCandidate } from "../../../src/screens/candidates/register.tsx";
import { IncidentForm } from "../../../src/screens/examinations/invigilation/incident-form.tsx";
import { IdentityQuestion } from "../../../src/screens/identity/question.tsx";
import { ImportPackage } from "../../../src/screens/item-bank/import.tsx";
import { NewQuestionSet } from "../../../src/screens/item-bank/assembly/question-set.tsx";
import { NewAssembly } from "../../../src/screens/item-bank/assembly/screens.tsx";
import { PhotoSettings } from "../../../src/screens/settings/photos.tsx";
import { StaffMemberScreen } from "../../../src/screens/settings/staff-members/staff-member.tsx";
import { SignInLink } from "../../../src/screens/sign-in-link.tsx";
import { SignIn } from "../../../src/screens/sign-in.tsx";
import {
  answerRequests,
  buttonOf,
  chooseFile,
  drawn,
  heldAnswer,
  type HeldAnswer,
  press,
  shownButton,
  showScreen,
  typeAtOnce,
} from "../../support.tsx";
import { roomWith } from "./examinations/support.ts";

/** What refuses a code. */
const REFUSED: ResponseInit = {
  status: 403,
  headers: { "Content-Type": "application/problem+json" },
};

/**
 * Shows `content`, whose reads `read` answers; the answer to what it sends,
 * or to the file it sends to `filePath`, is held.
 */
function sending(
  content: ReactNode,
  read: (path: string) => unknown = () => ({ data: [] }),
  filePath?: string,
): { readonly host: HTMLElement; readonly sent: HeldAnswer } {
  const sent = heldAnswer();
  answerRequests((path, body) =>
    body === undefined && path !== filePath ? read(path) : sent.answer,
  );
  return { host: showScreen(<main>{content}</main>).host, sent };
}

/** The field of `host` labelled `label`, once it is shown. */
async function fieldOf(
  host: HTMLElement,
  label: string,
): Promise<HTMLInputElement> {
  const found = () =>
    [...host.querySelectorAll("label")].find(
      ({ textContent }) => textContent === label,
    )?.control;
  await expect.poll(found).toBeDefined();
  return found() as HTMLInputElement;
}

/** A candidate whose record holds nothing but a name. */
const RECORD = {
  id: "cnd_budi",
  candidate: "budi",
  reference: "2027-0042",
  name: "Budi",
  has_photo: false,
  pnp_document: null as string | null,
  access_needs: {
    breaks: false,
    interface_languages: [],
    active: [],
    offered: [],
  },
  other_needs: { stated: [], prohibited: [] },
  created_at: "2027-01-11T08:00:00Z",
};

/** What is read of that candidate, whom no examination gives a time. */
const readRecord = (path: string): unknown =>
  path.endsWith("/additional-times") ? { data: [] } : RECORD;

const RECORD_SCREEN = (
  <CandidateRecordScreen
    id="cnd_budi"
    scopes={["candidates:write"]}
    arePhotosHeld
  />
);

test("a need entered while others are saved stays entered", async () => {
  const { host, sent } = sending(RECORD_SCREEN, readRecord);
  const breaks = await fieldOf(host, NEEDS.breaks);
  breaks.closest("details")?.setAttribute("open", "");
  const time = (await fieldOf(
    host,
    NEEDS.time,
  )) as unknown as HTMLSelectElement;
  breaks.click();
  press(buttonOf(host, NEEDS.save));
  await drawn();
  await userEvent.selectOptions(time, NEEDS.times.double);
  await sent.give({
    ...RECORD,
    pnp_document: "<access-for-all-pnp/>",
    access_needs: { ...RECORD.access_needs, breaks: true },
  });
  await drawn();
  expect(host.querySelector(".staff-said-needs")).not.toBeNull();
  expect(time.selectedOptions[0]?.text).toBe(NEEDS.times.double);
  expect(breaks.checked).toBe(true);
});

test("a retention typed while another is saved stays typed", async () => {
  const { host, sent } = sending(
    <PhotoSettings
      me={{ photos_held: true } as never}
      onMeChanged={() => undefined}
    />,
    () => ({ photo_retention_days: 30 }),
  );
  const days = await fieldOf(host, SETTINGS.photos.retention);
  await userEvent.fill(days, "60");
  press(buttonOf(host, ENGLISH.save));
  typeAtOnce(days, "90");
  await sent.give({ photo_retention_days: 60 });
  await drawn();
  expect(host.textContent).toContain(SETTINGS.photos.held(60));
  expect(days.value).toBe("90");
});

test("an incident typed while another is recorded stays typed, and one recorded leaves the form empty", async () => {
  const words = EXAMINATIONS.incidents;
  const { host, sent } = sending(
    <IncidentForm path="/v1/x" onRecorded={() => undefined} />,
  );
  const text = await fieldOf(host, words.text);
  await userEvent.fill(text, "The light failed.");
  press(buttonOf(host, words.record));
  typeAtOnce(text, "A phone rang.");
  await sent.give({});
  await drawn();
  expect(text.value).toBe("A phone rang.");
  press(buttonOf(host, words.record));
  await expect.poll(() => text.value).toBe("");
});

test("the room of an assignment is asked for once the rooms of its examination are read", async () => {
  const words = SETTINGS.staffMembers;
  const rooms = heldAnswer();
  answerRequests((path) =>
    path.endsWith("/examinations/exm_1")
      ? rooms.answer
      : path.includes("/examinations")
        ? {
            data: path.includes("state=draft")
              ? [
                  {
                    id: "exm_1",
                    title: "Mars",
                    opens_at: "2027-01-11T02:00:00Z",
                  },
                ]
              : [],
          }
        : {
            id: "stf_ani",
            email_address: "ani@example.org",
            display_name: "Ani",
            roles: ["invigilator"],
            active: true,
            enrolled: true,
            sign_in_link: null,
            assignments: [],
          },
  );
  const { host } = showScreen(
    <StaffMemberScreen
      id="stf_ani"
      me={{ id: "stf_budi" } as never}
      onMeChanged={() => undefined}
    />,
  );
  const examination = await fieldOf(host, words.examination);
  await expect.poll(() => examination.textContent).toContain("Mars");
  await userEvent.selectOptions(examination, "exm_1");
  await drawn();
  const labels = () =>
    [...host.querySelectorAll("label")].map(({ textContent }) => textContent);
  expect(labels()).not.toContain(words.room);
  await rooms.give({
    id: "exm_1",
    title: "Mars",
    rooms: [roomWith("Lab 2", 20)],
  });
  await expect.poll(labels).toContain(words.room);
  expect((await fieldOf(host, words.room)).tagName).toBe("SELECT");
});

test("a room chosen while another is assigned stays chosen", async () => {
  const words = SETTINGS.staffMembers;
  const member = {
    id: "stf_ani",
    email_address: "ani@example.org",
    display_name: "Ani",
    roles: ["invigilator"],
    active: true,
    enrolled: true,
    sign_in_link: null,
    assignments: [] as object[],
    created_at: "2027-01-11T08:00:00Z",
  };
  const { host, sent } = sending(
    <StaffMemberScreen
      id="stf_ani"
      me={{ id: "stf_budi" } as never}
      onMeChanged={() => undefined}
    />,
    (path) =>
      path.includes("state=draft")
        ? {
            data: [
              { id: "exm_1", title: "Mars", opens_at: "2027-01-11T02:00:00Z" },
            ],
          }
        : path.includes("/examinations")
          ? { data: [], rooms: [] }
          : member,
  );
  const examination = await fieldOf(host, words.examination);
  await expect.poll(() => examination.textContent).toContain("Mars");
  await userEvent.selectOptions(examination, "exm_1");
  const room = await fieldOf(host, words.room);
  await userEvent.fill(room, "Lab 2");
  press(buttonOf(host, words.assign));
  typeAtOnce(room, "Lab 3");
  await sent.give({
    ...member,
    assignments: [{ examination: "exm_1", room: "Lab 2" }],
  });
  await drawn();
  expect(host.textContent).not.toContain(words.noAssignments);
  expect(room.value).toBe("Lab 3");
});

test("the name of the next candidate typed while one is registered stays typed", async () => {
  const words = CANDIDATES;
  const { host, sent } = sending(<RegisterCandidate />);
  const name = await fieldOf(host, words.name);
  const reference = await fieldOf(host, words.reference);
  await userEvent.fill(name, "Budi");
  await userEvent.fill(reference, "2027-0042");
  press(buttonOf(host, words.submit));
  typeAtOnce(name, "Citra");
  await sent.give(RECORD, { status: 201 });
  await drawn();
  expect(host.querySelector("a[href$=cnd_budi]")).not.toBeNull();
  expect(name.value).toBe("Citra");
  expect(reference.value).toBe("");
});

test.for<[string, ReactNode, string, string, unknown]>([
  [
    "a package",
    <ImportPackage />,
    "/v1/packages",
    ENGLISH.files.import,
    { content: [] },
  ],
  [
    "a photo",
    RECORD_SCREEN,
    "/v1/candidate-records/cnd_budi/photo",
    CANDIDATES.storePhoto,
    RECORD,
  ],
  ["a PNP document", RECORD_SCREEN, "", NEEDS.addDocument, RECORD],
])(
  "%s chosen while another is sent stays chosen",
  async ([, screen, path, submit, answer]) => {
    const { host, sent } = sending(screen, readRecord, path);
    const button = await shownButton(host, submit);
    await chooseFile(button, "first.png");
    press(button);
    await chooseFile(button, "second.png");
    await sent.give(answer);
    await drawn();
    expect(button.closest("form")?.textContent).toContain("second.png");
  },
);

test("a code typed anew while the one before it is refused stays typed", async () => {
  const { sent } = sending(
    <IdentityQuestion act={undefined} onAnswered={() => undefined} />,
  );
  const password = await fieldOf(document.body, ENGLISH.signIn.password);
  await userEvent.fill(password, "secret");
  const code = await fieldOf(document.body, ENGLISH.signIn.code);
  typeAtOnce(code, "000000");
  typeAtOnce(code, "12345");
  await sent.give({ status: 403, code: "reauthentication_failed" }, REFUSED);
  await drawn();
  expect(code.value).toBe("12345");
});

test("a code typed anew while a sign-in is refused stays typed", async () => {
  const words = ENGLISH.signIn;
  const { host, sent } = sending(<SignIn onSignedIn={() => undefined} />);
  await userEvent.fill(await fieldOf(host, words.emailAddress), "a@b.example");
  await userEvent.fill(await fieldOf(host, words.password), "secret");
  press(buttonOf(host, words.continue));
  const code = await fieldOf(host, words.code);
  typeAtOnce(code, "000000");
  typeAtOnce(code, "12345");
  await sent.give({ status: 503, code: "busy" }, { ...REFUSED, status: 503 });
  await drawn();
  expect(code.value).toBe("12345");
});

test("a code typed anew while a sign-in link refuses one stays typed", async () => {
  const words = ACCOUNT.signInLink;
  const refused = heldAnswer();
  answerRequests((path) =>
    path.endsWith("/confirmation")
      ? refused.answer
      : path.endsWith("/enrollment")
        ? {
            organization_name: "Northfield",
            roles: ["administrator"],
            secret: "ABCD",
            key_uri: "otpauth://totp/a?secret=ABCD",
          }
        : new Response(null, { status: 204 }),
  );
  history.replaceState(null, "", "#secret");
  onTestFinished(() => {
    history.replaceState(null, "", window.location.pathname);
  });
  const { host } = showScreen(<SignInLink />);
  typeAtOnce(await fieldOf(host, words.password), "seventeen letters");
  press(buttonOf(host, words.continue));
  const code = await fieldOf(host, ENGLISH.signIn.code);
  typeAtOnce(code, "000000");
  typeAtOnce(code, "12345");
  await refused.give({ status: 422 }, { ...REFUSED, status: 422 });
  await drawn();
  expect(host.textContent).toContain(words.codeNotAccepted);
  expect(code.value).toBe("12345");
});

test("a password typed while another is refused stays typed, with its code", async () => {
  const words = ACCOUNT.account;
  const { host, sent } = sending(
    <Account
      me={{ display_name: "Ani", roles: [] } as never}
      onChanged={() => undefined}
      onSignedOut={() => undefined}
    />,
  );
  await userEvent.fill(await fieldOf(host, words.currentPassword), "one");
  await userEvent.fill(await fieldOf(host, words.newPassword), "two");
  const code = await fieldOf(host, ENGLISH.signIn.code);
  await userEvent.fill(code, "000000");
  press(buttonOf(host, words.change));
  typeAtOnce(code, "12345");
  await sent.give({ status: 403, code: "reauthentication_failed" }, REFUSED);
  await drawn();
  expect(code.value).toBe("12345");
});

test.for<[string, ReactNode, string]>([
  ["a test", <NewAssembly />, ITEM_BANK.assembly.submitNew],
  ["a question set", <NewQuestionSet />, ITEM_BANK.questionSet.save],
])(
  "%s takes nothing while it is saved, and does again once that is refused",
  async ([, screen, submit]) => {
    const { host, sent } = sending(screen);
    const title = host.querySelector("input[name=title]");
    const save = buttonOf(host, submit);
    save.focus();
    press(save);
    await drawn();
    expect(title?.closest("[inert]")).not.toBeNull();
    expect(document.activeElement).toBe(save);
    await sent.give({ status: 503, code: "busy" }, { ...REFUSED, status: 503 });
    await drawn();
    expect(title?.closest("[inert]")).toBeNull();
  },
);
