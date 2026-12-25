import { expect, test, vi } from "vitest";

import {
  codeAfter,
  codeAt,
  enrollmentCode,
  stepAt,
} from "../src/authenticator.ts";

/** The time of `Date.now()` that a mocked timer moves on. */
const clock = vi.hoisted(() => ({ now: 0 }));

/** A timer that ends a millisecond before its time, as one of Node can. */
vi.mock("node:timers/promises", () => ({
  setTimeout: (milliseconds: number) => {
    clock.now += Math.max(1, milliseconds - 1);
    return Promise.resolve();
  },
}));

/**
 * The secret of RFC 6238, Appendix B, for HMAC-SHA-1, the ASCII string
 * "12345678901234567890", in Base32.
 */
const APPENDIX_B = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

test("the HMAC-SHA-1 test vectors of RFC 6238, Appendix B, are computed", () => {
  for (const [seconds, code] of [
    [59, "94287082"],
    [1_111_111_109, "07081804"],
    [1_111_111_111, "14050471"],
    [1_234_567_890, "89005924"],
    [2_000_000_000, "69279037"],
    [20_000_000_000, "65353130"],
  ] as const) {
    expect(codeAt(APPENDIX_B, stepAt(seconds * 1000), 8)).toBe(code);
  }
});

test("a code has 6 digits unless asked for more, and a key may hold spaces", () => {
  const step = stepAt(59_000);
  expect(codeAt(APPENDIX_B, step)).toBe("287082");
  expect(codeAt("GEZD GNBV GY3T QOJQ GEZD GNBV GY3T QOJQ", step)).toBe(
    "287082",
  );
});

test("an enrolment takes the code of the step before, but near the end of a step", () => {
  vi.spyOn(Date, "now").mockImplementation(() => clock.now);
  for (const [now, step] of [
    [60_000, 1],
    [80_000, 1],
    [80_001, 2],
  ] as const) {
    clock.now = now;
    expect(enrollmentCode(APPENDIX_B)).toEqual({
      code: codeAt(APPENDIX_B, step),
      step,
    });
  }
});

test("the code after a step is one of a later step, though the timer ends early", async () => {
  vi.spyOn(Date, "now").mockImplementation(() => clock.now);
  const step = stepAt(59_000);
  clock.now = 59_000;
  expect(await codeAfter(APPENDIX_B, step)).toEqual({
    code: codeAt(APPENDIX_B, step + 1),
    step: step + 1,
  });
});
