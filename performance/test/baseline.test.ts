import { expect, test } from "vitest";

import { recorded } from "../lib/baseline.ts";

const DOCUMENT = `# Baseline

| Scenario | Measured | Met | On |
|---|---|---|---|
| Saves | 3 ms | Yes | 1 May |
| Starts | 9 ms | Yes | 1 May |
`;

test("a measurement takes the place of the one before, and a new one the end", () => {
  expect(
    recorded(
      DOCUMENT,
      [
        { of: "Saves", measured: "40 ms", met: false },
        { of: "Moves", measured: "5 ms", met: true },
      ],
      "2 May",
    ),
  ).toBe(`# Baseline

| Scenario | Measured | Met | On |
|---|---|---|---|
| Saves | 40 ms | **No** | 2 May |
| Starts | 9 ms | Yes | 1 May |
| Moves | 5 ms | Yes | 2 May |
`);
});
