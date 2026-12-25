import { expect, test } from "vitest";

import {
  enteredDecimal,
  enteredNumber,
  enteredSeconds,
  writtenSeconds,
} from "../../../src/language/entered-number.ts";

test("a decimal number is read with a point or a comma, below zero, and with an exponent", () => {
  expect(
    ["4", " 0.5 ", "0,5", "-1,25", "1e-7", "1e+21"].map(enteredDecimal),
  ).toEqual([4, 0.5, 0.5, -1.25, 1e-7, 1e21]);
});

test("what is no number is given as it was entered, for the API to refuse", () => {
  expect(
    ["", "four", "1.000,5", "0x10", "1,", "--1"].map(enteredDecimal),
  ).toEqual(["", "four", "1.000,5", "0x10", "1,", "--1"]);
  expect(["12", "1.5", "-1", ""].map(enteredNumber)).toEqual([
    12,
    "1.5",
    "-1",
    "",
  ]);
});

test("a time is read as whole minutes, or as minutes and seconds", () => {
  expect(["100", " 42:30 ", "0:05", "0"].map(enteredSeconds)).toEqual([
    6000, 2550, 5, 0,
  ]);
  expect(
    ["42:3", "42:60", "1.5", "1:00:00", "an hour"].map(enteredSeconds),
  ).toEqual(["42:3", "42:60", "1.5", "1:00:00", "an hour"]);
});

test("a time is written as it is entered, and read back as the same seconds", () => {
  const times = [0, 5, 59, 60, 65, 2550, 6000];
  const written = times.map(writtenSeconds);
  expect(written).toEqual(["0", "0:05", "0:59", "1", "1:05", "42:30", "100"]);
  expect(written.map(enteredSeconds)).toEqual(times);
});
