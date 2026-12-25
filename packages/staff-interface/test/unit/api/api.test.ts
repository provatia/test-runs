import { expect, test } from "vitest";

import { request, requestFile } from "../../../src/api/api.ts";
import { answerRequests } from "../../support.tsx";

test.for([
  "/v1/content/../users/me",
  "/v1/content/..\\users\\me",
  "/v1/examinations/%2E%2E/entries",
  "/v1/examinations/exm_1?a/entries",
  "/v1/examinations/exm_1?a/observation?room=Lab",
  "/v1/examinations/exm_1#a/entries",
  "/v1/tests/tst_1?a#b",
])("nothing is sent to %s, which names nothing", async (path) => {
  const requests = answerRequests(() => ({}));
  const refusal = { ok: false, status: 404, problem: undefined };
  expect(await request("DELETE", path)).toEqual(refusal);
  expect(await requestFile("GET", path)).toEqual(refusal);
  expect(requests()).toEqual([]);
});

test("what a screen encodes in a path is sent as it is", async () => {
  const paths = [
    `/v1/attempts/att_1/result/items/${encodeURIComponent("É/1?")}`,
    `/v1/content?${new URLSearchParams({ title: "../O'Brien? #1/2" }).toString()}`,
    "/v1/content?ids=itm_1,itm_2",
  ];
  const requests = answerRequests(() => ({}));
  for (const path of paths) {
    await request("GET", path);
  }
  expect(requests()).toEqual(paths);
});
