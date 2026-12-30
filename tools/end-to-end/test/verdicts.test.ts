import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { afterAll, beforeAll, describe, expect, test } from "vitest";

import { VERDICTS, Verdicts } from "../simulations/steps/verdicts.ts";

describe("the verdicts of two programmes", () => {
  const directory = mkdtempSync(join(tmpdir(), "verdicts-"));
  let verdicts: Verdicts;

  beforeAll(() => {
    const write = (programme: string, demands: object) => {
      mkdirSync(join(directory, programme));
      writeFileSync(
        join(directory, programme, "verdicts.json"),
        JSON.stringify(demands),
      );
    };
    write("skd-cpns", {
      "identity-check": { verdict: "met", runs: ["browser: refused"] },
      "time-limit": { verdict: "met", runs: ["time.json", "browser: time"] },
    });
    write("eps-topik", {
      "identity-check": { verdict: "met", runs: ["skd-cpns/browser: refused"] },
      "one-play": {
        verdict: "unmet",
        runs: ["browser: play"],
        observed: "It plays twice.",
      },
    });
    verdicts = new Verdicts(pathToFileURL(`${directory}/`));
  });
  afterAll(() => {
    rmSync(directory, { recursive: true });
  });

  // programmes/coverage#Run of SKD CPNS on admission
  test("a run that fails is named with each verdict recorded met by it, that of another programme too", () => {
    expect(verdicts.problems("skd-cpns", "refused")).toEqual([]);
    expect(
      verdicts.problems("skd-cpns", "refused", "let in").toSorted(),
    ).toEqual(
      ["eps-topik", "skd-cpns"].map(
        (programme) =>
          `${programme}: /identity-check: recorded met, and its run "refused" failed: let in`,
      ),
    );
  });

  test("a run that passes is named with a verdict recorded unmet by it", () => {
    expect(verdicts.problems("eps-topik", "play", "twice")).toEqual([]);
    expect(verdicts.problems("eps-topik", "play")).toEqual([
      'eps-topik: /one-play: recorded unmet, and its run "play" passes: the demand is met',
    ]);
  });

  test("a run without a verdict, and a verdict whose run none performed, are named", () => {
    expect(verdicts.problems("eps-topik", "time")).toEqual([
      'no verdict names the run "time"',
    ]);
    expect(verdicts.missing("skd-cpns", ["refused"])).toEqual(["time"]);
    expect(verdicts.missing("skd-cpns", ["refused", "time"])).toEqual([]);
  });
});

test("each programme with a run in a browser has a file of tests that performs its runs", () => {
  expect(VERDICTS.programmes()).not.toEqual([]);
  const file = (programme: string) =>
    new URL(`../simulations/programmes/${programme}.spec.ts`, import.meta.url);
  expect(
    VERDICTS.programmes().filter((programme) => !existsSync(file(programme))),
  ).toEqual([]);
});
