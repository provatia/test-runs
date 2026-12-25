import { expect, test } from "vitest";

import { differenceOf, scriptOf } from "../lib/guide.ts";

test.each([
  ["", undefined, 0],
  ["null\n", undefined, 1],
  ["null\n", { language: "json", text: '{ "state": "closed" }\n' }, 1],
  [
    '{"id":"ent_01mabnsrepe5faykcbnn3h8anx","entry_number":7,"at":"2026-12-21T06:49:37Z"}\n',
    {
      language: "json",
      text: '{ "id": "ent_01m9x6ggw8ery8v38can10tgrf", "entry_number": 731604, "at": "2027-01-11T08:00:00Z" }\n',
    },
    0,
  ],
  ["a,1\r\nb,2\r\n", { language: "csv", text: "a,1\nb,3\n" }, 1],
  [
    '{"markup":"<qti-assessment-item identifier=\\"I1\\"/>"}\n',
    { language: "json", text: '{ "markup": "<qti-assessment-item ...>" }\n' },
    0,
  ],
  [
    '{"markup":"<qti-assessment-stimulus/>"}\n',
    { language: "json", text: '{ "markup": "<qti-assessment-item ...>" }\n' },
    1,
  ],
])(
  "a guide's step that prints %j where its page shows %j differs %i times",
  (printed, shown, count) => {
    const step = { place: "a.md:1", commands: "", ...(shown && { shown }) };
    expect(differenceOf(step, printed)).toHaveLength(count);
  },
);

test("a guide's files are in the run's directory, also where that begins as their names do", () => {
  const steps = [
    { place: "a.md:1", commands: "cat /tmp/provatia-planets.zip\n" },
  ];
  expect(scriptOf(steps, "/tmp/provatia-guide-1")).toContain(
    "{\ncat /tmp/provatia-guide-1/planets.zip\n} >/tmp/provatia-guide-1/outputs/0",
  );
});
