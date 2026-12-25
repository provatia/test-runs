/** The screen of a new passage, and a question about one. */
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH } from "../../../../../src/locales/question/english.ts";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
} from "../../../../support.tsx";
import { insertPicture, open } from "./support.tsx";

test("a passage whose saving was not answered is changed once it is known to be stored", async () => {
  const sent: string[] = [];
  answerRequests((path, body) => {
    if (body === undefined) {
      return { data: [] };
    }
    sent.push(path);
    return sent.length === 1
      ? Promise.reject(new TypeError("Failed to fetch"))
      : { id: "itm_1", version: sent.length - 1, root: "root_1", path: "p" };
  });
  const { host, labelled, textOf } = await open("/item-bank/passages/new");
  await userEvent.fill(labelled(ENGLISH.passage.title), "Rivers");
  await userEvent.fill(textOf(ENGLISH.passage.one), "Mars is dry.");
  press(buttonOf(host, ENGLISH.passage.save));
  await expect.poll(() => host.querySelector("[role=alert]")).not.toBeNull();
  await userEvent.fill(labelled(ENGLISH.passage.title), "Rivers of Mars");
  press(buttonOf(host, ENGLISH.passage.save));
  await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_1");
  expect(sent).toEqual([
    "/v1/passages",
    "/v1/passages",
    "/v1/passages/itm_1/versions",
  ]);
});

test("a passage half written is there after the browser was killed, and is saved with its title", async () => {
  let sent: unknown;
  answerRequests((path, body) => {
    if (path === "/v1/passages") {
      sent = JSON.parse(body ?? "");
      return Response.json({ id: "itm_1", version: 1 }, { status: 201 });
    }
    return { data: [] };
  });
  const first = await open("/item-bank/passages/new");
  await userEvent.fill(
    first.labelled(ENGLISH.passage.title),
    "The rivers of Mars",
  );
  await userEvent.fill(first.textOf(ENGLISH.passage.one), "Mars is dry.");
  await drawn();
  const second = await open("/item-bank/passages/new");
  expect(second.textOf(ENGLISH.passage.one).textContent).toBe("Mars is dry.");
  press(buttonOf(second.host, ENGLISH.passage.save));
  await expect.poll(() => sent).toBeDefined();
  expect(sent).toEqual({
    title: "The rivers of Mars",
    language: "en",
    text: "<p>Mars is dry.</p>",
  });
  // The page of what was saved follows, and would be that of the next test.
  await expect.poll(() => window.location.pathname).toBe("/item-bank/itm_1");
});

/** platform/questions#Imported item without a language */
test("an imported passage without a language is saved in that of a new one", async () => {
  let sent: unknown;
  const passage = { title: "The rivers of Mars", text: "<p>Mars is dry.</p>" };
  answerRequests((path, body) => {
    if (path === "/v1/passages/stm_1/versions") {
      sent = JSON.parse(body ?? "");
      return Response.json({ id: "stm_1", version: 2 }, { status: 201 });
    }
    return path === "/v1/passages/stm_1"
      ? { id: "stm_1", version: 1, root: "root_1", path: "p", passage }
      : { data: [] };
  });
  const { host } = await open("/item-bank/stm_1/revision");
  await expect.poll(() => host.querySelector("[role=textbox]")).not.toBeNull();
  press(buttonOf(host, ENGLISH.saveChange));
  await expect.poll(() => sent).toBeDefined();
  expect(sent).toEqual({ ...passage, language: "en", version: 1 });
});

test("a picture of a question about a passage is stored in the root of the passage, where the question is", async () => {
  let storedAt = "";
  answerRequests((path) => {
    if (path === "/v1/passages/itm_1") {
      return {
        id: "itm_1",
        version: 1,
        root: "root_7",
        path: "stimuli/rivers.xml",
        passage: { title: "The rivers of Mars", language: "en", text: "" },
      };
    }
    if (path.startsWith("/v1/question-files?")) {
      storedAt = path;
      return Response.json(
        { root: "root_7", path: "file-1.png" },
        { status: 201 },
      );
    }
    return { data: [] };
  });
  const { host } = await open("/item-bank/questions/new?passage=itm_1");
  await expect.poll(() => host.querySelector("#question-text")).not.toBeNull();
  await insertPicture(host);
  expect(storedAt).toBe("/v1/question-files?root=root_7");
});
