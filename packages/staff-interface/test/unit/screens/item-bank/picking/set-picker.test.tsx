import "@provatia/tokens/tokens.css";

import type {
  ListedContent,
  QuestionSetVersion,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";
import { expect, onTestFinished, test } from "vitest";

import "../../../../../src/components/components.css";
import { ENGLISH } from "../../../../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../../../src/locales/item-bank/english.ts";
import { SetPicker } from "../../../../../src/screens/item-bank/picking/set-picker.tsx";
import "../../../../../src/staff.css";
import {
  answerRequests,
  buttonOf,
  drawn,
  heldAnswer,
  press,
  refused,
  settle,
  shownButton,
  showScreen,
} from "../../../../support.tsx";

/** The question set `number`, as the item bank lists it. */
function listed(number: number): ListedContent {
  return {
    id: `sec_${String(number)}`,
    kind: "section",
    title: `Set ${String(number)}`,
    qti_identifier: `set-${String(number)}`,
    version: 1,
    created_at: "2026-12-05T09:00:00Z",
  };
}

/** The question set `number`, as it is read to be added. */
function stored(number: number): QuestionSetVersion {
  return {
    id: `sec_${String(number)}`,
    qti_identifier: `set-${String(number)}`,
    version: 1,
    question_set: { title: `Set ${String(number)}`, items: [], shuffle: false },
  };
}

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
            data: Array.from({ length: 60 }, (_, index) => listed(index + 1)),
          }
        : isImported
          ? refused(409, "not_a_question_set")
          : Promise.reject(new TypeError("Failed to fetch")),
    );
    const { host } = showScreen(
      <SetPicker taken={new Set()} onAdd={() => undefined} />,
    );
    onTestFinished(() => window.scrollTo({ top: 0 }));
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

test("each set pressed while the one before is read is added too, or says why not, by the room there is then", async () => {
  const reads = [1, 2, 3].map(() => heldAnswer());
  answerRequests((path) => {
    const [, number] = /sec_(\d)$/.exec(path) ?? [];
    return number === undefined
      ? { data: [1, 2, 3].map(listed) }
      : reads[Number(number) - 1]?.answer;
  });
  const added: string[] = [];
  /** A test with room for one set, whose first is of too many points. */
  function OneOfThree(): ReactNode {
    const [taken, setTaken] = useState<readonly string[]>([]);
    return (
      <SetPicker
        taken={new Set(taken)}
        barOf={({ title }) =>
          title === "Set 1"
            ? "Set 1 gives too much"
            : taken.length > 0
              ? `${title} has no room`
              : undefined
        }
        onAdd={({ id }) => {
          added.push(id);
          setTaken((before) => [...before, id]);
        }}
      />
    );
  }
  const { host } = showScreen(<OneOfThree />);
  const refusal = () => host.querySelector("[role=alert]")?.textContent;
  await shownButton(host, ITEM_BANK.assembly.addItem("Set 1"));
  for (const number of [1, 2, 3]) {
    settle();
    press(buttonOf(host, ITEM_BANK.assembly.addItem(`Set ${String(number)}`)));
  }
  await reads[0]?.give(stored(1));
  await reads[1]?.give(stored(2));
  await expect.poll(() => added).toEqual(["sec_2"]);
  await drawn();
  expect(refusal()).toBe("Set 1 gives too much");
  await reads[2]?.give(stored(3));
  await expect.poll(refusal).toBe("Set 3 has no room");
  expect(added).toEqual(["sec_2"]);
});
