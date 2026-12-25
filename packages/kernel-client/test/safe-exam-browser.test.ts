import { afterEach, expect, test } from "vitest";

import { safeExamBrowserHeaders } from "../src/index.ts";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "SafeExamBrowser");
  Reflect.deleteProperty(globalThis, "location");
});

test("outside Safe Exam Browser no header is sent", () => {
  expect(safeExamBrowserHeaders()).toEqual({});
});

/** kernel/safe-exam-browser#Browser on macOS without headers */
test("in Safe Exam Browser the hashes of its JavaScript API are sent with the address the page was loaded from", () => {
  Object.assign(globalThis, {
    SafeExamBrowser: {
      security: { configKey: "c".repeat(64), browserExamKey: "b".repeat(64) },
    },
  });
  // The access code of a printed slip, in the fragment, is never sent.
  Object.assign(globalThis, {
    location: { href: "https://platform.example/candidate/#ABCD-EFGH-JKLM" },
  });
  expect(safeExamBrowserHeaders()).toEqual({
    "Safe-Exam-Browser-Page": "https://platform.example/candidate/",
    "Safe-Exam-Browser-Config-Key-Hash": "c".repeat(64),
    "Safe-Exam-Browser-Request-Hash": "b".repeat(64),
  });
});
