/** What a screen says of a path it has read, or not, once it asks for another. */
import { type ReactNode, useState } from "react";
import { expect, test } from "vitest";

import { useChanging, useLoaded } from "../../../src/api/loading.ts";
import {
  answerRequests,
  buttonOf,
  drawn,
  heldAnswer,
  showScreen,
} from "../../support.tsx";

/** What is read of the first path, and then of the second. */
function Things(): ReactNode {
  const [path, setPath] = useState("/v1/things/1");
  const { value, isEarlier, refusal } = useLoaded<string>(path);
  return (
    <>
      <output>
        {value} {isEarlier ? "of the earlier" : ""}
        {refusal === undefined ? "" : "refused"}
      </output>
      <button onClick={() => setPath("/v1/things/2")}>Second</button>
    </>
  );
}

test("the refusal of a path is not said of the one asked for next", async () => {
  answerRequests((path) =>
    path.endsWith("1")
      ? new Response(null, { status: 404 })
      : new Promise(() => undefined),
  );
  const { host } = showScreen(<Things />);
  const shown = () => host.querySelector("output")?.textContent.trim();
  await expect.poll(shown).toBe("refused");
  buttonOf(host, "Second").click();
  await drawn();
  expect(shown()).toBe("");
});

test("an answer that comes late is not shown in the place of what was asked for since", async () => {
  const late = heldAnswer();
  answerRequests((path) =>
    path.endsWith("1") ? late.answer : Response.json("the second"),
  );
  const { host } = showScreen(<Things />);
  await drawn();
  buttonOf(host, "Second").click();
  const shown = () => host.querySelector("output")?.textContent.trim();
  await expect.poll(shown).toBe("the second");
  await late.give("the first");
  await drawn();
  expect(shown()).toBe("the second");
});

test("a change is made on what the change before it answered", async () => {
  function Thing(): ReactNode {
    const { read, onChanged } = useChanging(useLoaded<string>("/v1/things/1"));
    return (
      <>
        <output>{read.tag}</output>
        <button onClick={() => onChanged("renamed", '"2"')}>Rename</button>
      </>
    );
  }
  answerRequests(() => Response.json("named", { headers: { ETag: '"1"' } }));
  const { host } = showScreen(<Thing />);
  const tag = () => host.querySelector("output")?.textContent;
  await expect.poll(tag).toBe('"1"');
  buttonOf(host, "Rename").click();
  await expect.poll(tag).toBe('"2"');
});
