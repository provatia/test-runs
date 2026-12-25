import "@provatia/tokens/tokens.css";

import { expect, onTestFinished, test } from "vitest";

import "../../../../../src/components/components.css";
import { ENGLISH } from "../../../../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../../../src/locales/item-bank/english.ts";
import { SetPicker } from "../../../../../src/screens/item-bank/picking/set-picker.tsx";
import "../../../../../src/staff.css";
import {
  answerRequests,
  press,
  shownButton,
  showScreen,
} from "../../../../support.tsx";

test.for([
  ["that came with a package", ITEM_BANK.questionSet.isImported("Set 60")],
  ["that could not be read", ENGLISH.unavailable],
] as const)(
  "why a set far down the list %s was not added is said in view",
  async ([, reason]) => {
    const isImported = reason !== ENGLISH.unavailable;
    answerRequests((path) =>
      path.startsWith("/v1/content")
        ? {
            data: Array.from({ length: 60 }, (_, index) => ({
              id: `sec_${String(index + 1)}`,
              kind: "section",
              title: `Set ${String(index + 1)}`,
              qti_identifier: `set-${String(index + 1)}`,
              version: 1,
              created_at: "2026-12-05T09:00:00Z",
            })),
          }
        : isImported
          ? Response.json(
              { status: 409, code: "not_a_question_set", detail: "imported" },
              {
                status: 409,
                headers: { "Content-Type": "application/problem+json" },
              },
            )
          : Promise.reject(new TypeError("Failed to fetch")),
    );
    const { host } = showScreen(
      <SetPicker taken={new Set()} onAdd={() => undefined} />,
    );
    onTestFinished(() => {
      window.scrollTo({ top: 0 });
    });
    const button = await shownButton(
      host,
      ITEM_BANK.assembly.addItem("Set 60"),
    );
    button.scrollIntoView({ block: "center" });

    press(button);

    await expect
      .poll(() => host.querySelector("[role=alert]")?.textContent)
      .toBe(reason);
    const said = host.querySelector("[role=alert]")?.getBoundingClientRect();
    expect(said?.top).toBeGreaterThanOrEqual(0);
    expect(said?.bottom).toBeLessThanOrEqual(window.innerHeight);
  },
);
