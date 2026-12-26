import {
  CandidateClient,
  type QtiValue,
  type ResponseId,
  type SaveId,
} from "@provatia/kernel-client";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { SAMPLE } from "@provatia/kernel-testing/test-packages";
import { expect, inject, test } from "vitest";

import { isSame } from "../../src/same-response.ts";

const RESPONSE = "RESPONSE" as ResponseId;

/** An answer of every form that the items of the sample package take. */
const ANSWERS: Readonly<Record<string, QtiValue>> = {
  CHOICE: { list: { identifier: ["ChoiceD", "ChoiceB"] } },
  ORDER: { list: { identifier: ["C", "A", "B"] } },
  ASSOCIATE: { list: { pair: [["B", "A"]] } },
  MATCH: { list: { directedPair: [["M", "R2"]] } },
  GAP_MATCH: { list: null },
  INLINE_CHOICE: { base: { identifier: "Y" } },
  EXTENDED_TEXT: { base: { string: " It rusts.\r\nTwice\t\u{1F534} \uD83D" } },
  HOTTEXT: { base: null },
  SELECT_POINT: { base: { point: [12, 30] } },
  SLIDER: { base: { integer: 4 } },
};

/** The item after which no other has an answer of another form. */
const LAST = "SLIDER";

/** player/attempt-controller#Same answer on both devices */
test("the kernel gives back every form of answer as one that is the same", async () => {
  const { candidateSessionToken } = await startAttemptOf(SAMPLE);
  const client = await CandidateClient.connect({
    baseUrl: inject("kernel"),
    candidateSessionToken,
  });
  const same: Record<string, boolean> = {};
  for (let view = await client.item(); ; view = await client.item()) {
    const { item, revision } = view;
    const given = ANSWERS[item];
    if (given !== undefined) {
      const save = crypto.randomUUID() as SaveId;
      const answer = { save, revision, responses: { [RESPONSE]: given } };
      const { responses } = await client.save(item, answer);
      same[item] = isSame(given, responses[RESPONSE]);
    }
    if (item === LAST) {
      break;
    }
    const save = crypto.randomUUID() as SaveId;
    await client.move({ save, from: item, move: "next" });
  }
  expect(same).toEqual(
    Object.fromEntries(Object.keys(ANSWERS).map((item) => [item, true])),
  );
});
