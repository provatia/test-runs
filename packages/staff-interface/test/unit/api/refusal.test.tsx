import "@provatia/tokens/tokens.css";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { type Refusal, RefusalNotice } from "../../../src/api/refusal.tsx";
import "../../../src/components/components.css";
import { ENGLISH } from "../../../src/locales/english.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { LocaleContext } from "../../../src/locales/localization.tsx";
import "../../../src/staff.css";
import { arrived, drawn, enlargeText, showScreen } from "../../support.tsx";

/** platform/organisations#Staff of a suspended organisation */
test("a staff member of a suspended organisation reads that its service is suspended, and whom to ask", () => {
  const refusal: Refusal = {
    ok: false,
    status: 403,
    problem: {
      type: "about:blank",
      title: "Forbidden",
      status: 403,
      code: "organization_suspended",
      detail: "the operator of the installation has suspended the organisation",
    },
  };
  const { host } = showScreen(<RefusalNotice refusal={refusal} />);
  expect(host.textContent).toBe(
    "Your organisation’s service is suspended, so this cannot be done now. Ask who runs this installation.",
  );
});

/** platform/staff-interface/actions#Candidate already in the other examination */
test("a move to an examination that holds the candidate, and one a colleague made first, are refused in the words of the interface", () => {
  const said = ["entry_exists", "entry_moved"].map((code) => {
    const detail = "the candidate record has an entry in the examination";
    const problem = { status: 409, code, detail } as Refusal["problem"];
    const { host } = showScreen(
      <RefusalNotice refusal={{ ok: false, status: 409, problem }} />,
    );
    return host.textContent;
  });
  expect(said).toEqual([
    "The candidate is in that examination already. Choose another.",
    "The candidate was moved to another examination already.",
  ]);
});

/** The notice, in Indonesian, of a request refused with `problem`. */
function noticeInIndonesian(problem: object): HTMLElement {
  return showScreen(
    <LocaleContext value={{ language: "id", strings: INDONESIAN }}>
      <RefusalNotice
        refusal={{
          ok: false,
          status: 422,
          problem: problem as Refusal["problem"],
        }}
      />
    </LocaleContext>,
  ).host;
}

/** platform/staff-interface/actions#Candidate deleted since the list was read */
test.each([
  ["/candidate_records/3", INDONESIAN.fields["/candidate_records/*"]],
  ["/group", INDONESIAN.fields["/group"]],
])(
  "what is wrong with %s, which no field shows, is said in the language of the interface",
  (field, said) => {
    const host = noticeInIndonesian({
      code: "invalid_request",
      detail: "a member is invalid",
      errors: [{ field, detail: "is refused" }],
    });
    expect([...host.querySelectorAll("p")].map((p) => p.textContent)).toEqual([
      INDONESIAN.problems.invalid_request,
      said,
    ]);
    expect(host.textContent).not.toContain("is refused");
  },
);

/** platform/staff-interface/actions#Reason in the words of the API */
test.each([
  [
    { code: "content_not_deliverable", detail: "it uses template processing" },
    INDONESIAN.problems.content_not_deliverable,
    "it uses template processing",
  ],
  [
    {
      code: "invalid_request",
      detail: "a member is invalid",
      errors: [{ field: "/rules/0", detail: "names no outcome" }],
    },
    INDONESIAN.problems.invalid_request,
    "/rules/0 names no outcome",
  ],
])(
  "a reason only the API words stands in English below what to do with it: %o",
  (problem, said, reason) => {
    const host = noticeInIndonesian(problem);
    const [inEnglish, ...others] = host.querySelectorAll("[lang='en']");
    expect(others).toEqual([]);
    expect(inEnglish?.textContent).toBe(reason);
    inEnglish?.remove();
    expect(host.textContent).toBe(`${said}${INDONESIAN.technicalDetails}`);
  },
);

/** platform/staff-interface/loading#Too many requests of one address */
test.each([
  ["no answer", 0, ENGLISH.unavailable],
  ["a path that names nothing", 404, ENGLISH.problems.not_found],
  ["too many requests of one network", 429, ENGLISH.tooManyRequests],
  ["a service that is gone", 502, ENGLISH.problems.temporarily_unavailable],
  ["a body too large for the proxy", 413, ENGLISH.refused],
])("%s, which holds no problem, is said for what it is", (_, status, said) => {
  const { host } = showScreen(
    <RefusalNotice refusal={{ ok: false, status, problem: undefined }} />,
  );
  expect(host.textContent).toBe(said);
});

/** platform/staff-interface/accessibility#Long refusal of a list */
test.each([
  ["100%", 640],
  ["200%", 640],
  ["100%", 256],
])(
  "with the text at %s in a window %i pixels high, what a list refuses hides no control that has the focus, and at most a third of the window",
  async (size, height) => {
    await page.viewport(320, height);
    enlargeText(size);
    const problem = {
      status: 412,
      code: "precondition_failed",
    } as Refusal["problem"];
    const { host } = showScreen(
      <main className="staff-main">
        <RefusalNotice refusal={{ ok: false, status: 412, problem }} isOfRows />
        {Array.from({ length: 30 }, (_, row) => (
          <button key={row} className="provatia-button">
            Withdraw
          </button>
        ))}
      </main>,
    );
    await drawn();
    await arrived();
    const refused = () =>
      host.querySelector(".staff-refusal-of-rows")?.getBoundingClientRect()
        .bottom ?? NaN;
    const buttons = [...host.querySelectorAll("button")].reverse();
    buttons[0]?.focus();
    expect(refused()).toBeGreaterThan(0);
    expect(refused()).toBeLessThanOrEqual(height / 3);
    for (const button of buttons.slice(1)) {
      await userEvent.tab({ shift: true });
      expect(document.activeElement).toBe(button);
      expect(button.getBoundingClientRect().top).toBeGreaterThanOrEqual(
        refused(),
      );
    }
  },
);
