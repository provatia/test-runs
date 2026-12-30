import { afterEach, expect, test } from "vitest";

import { safeExamBrowserHeaders } from "../src/index.ts";

afterEach(() => {
  Reflect.deleteProperty(globalThis, "SafeExamBrowser");
  Reflect.deleteProperty(globalThis, "location");
});

test("outside Safe Exam Browser no header is sent", async () => {
  expect(await safeExamBrowserHeaders()).toEqual({});
});

/** kernel/safe-exam-browser#Browser on macOS without headers */
test("in Safe Exam Browser the hashes of its JavaScript API are sent, once it gives them, with the address the page was loaded from", async () => {
  const security = { configKey: "", browserExamKey: "" };
  Object.assign(globalThis, { SafeExamBrowser: { security } });
  // The access code of a printed slip, in the fragment, is never sent.
  Object.assign(globalThis, {
    location: { href: "https://platform.example/candidate/#ABCD-EFGH-JKLM" },
  });
  const headers = safeExamBrowserHeaders();
  setTimeout(() => {
    security.configKey = "c".repeat(64);
    security.browserExamKey = "b".repeat(64);
  }, 100);
  expect(await headers).toEqual({
    "Safe-Exam-Browser-Page": "https://platform.example/candidate/",
    "Safe-Exam-Browser-Config-Key-Hash": "c".repeat(64),
    "Safe-Exam-Browser-Request-Hash": "b".repeat(64),
  });
});
