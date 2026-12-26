import { expect, test } from "vitest";

import { differenceOf, scriptOf, stepsOf } from "../lib/guide.ts";

test("each shell block of a page is a step, also where one directly follows another", () => {
  const text = "A\n\n```sh\none\n```\n\n```sh\ntwo\n```\n\n```json\n{}\n```\n";
  expect(stepsOf({ path: "a.md", text })).toEqual([
    { place: "a.md:3", commands: "one\n" },
    {
      place: "a.md:7",
      commands: "two\n",
      shown: { language: "json", text: "{}\n" },
    },
  ]);
});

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
  ["seconds\r\n5\r\n", { language: "csv", text: "seconds\n4\n" }, 0],
  ["seconds\r\n5,6\r\n", { language: "csv", text: "seconds\n4\n" }, 1],
  ["one\n", { language: "text", text: "two\n" }, 1],
  ["one, two, three\n", { language: "text", text: "one, ... three\n" }, 0],
  ['{"score":3}\n', { language: "json", text: '{ "score": 4 }\n' }, 1],
  ['{"seconds":""}\n', { language: "json", text: '{ "seconds": 4 }\n' }, 1],
  ['{"a":1}\n', { language: "json", text: '{ "a": 1, "b": 2 }\n' }, 1],
  ['{"a":1,"b":2}\n', { language: "json", text: '{ "a": 1 }\n' }, 1],
  ['{"a":{}}\n', { language: "json", text: '{ "a": [] }\n' }, 1],
  ['{"a":{}}\n', { language: "json", text: '{ "a": null }\n' }, 1],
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
