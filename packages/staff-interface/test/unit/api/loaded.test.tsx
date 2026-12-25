/** What a screen says of a path it has read, or not, once it asks for another. */
import { type ReactNode, useState } from "react";
import { expect, test } from "vitest";

import { useLoaded } from "../../../src/api/loading.ts";
import { answerRequests, buttonOf, drawn, showScreen } from "../../support.tsx";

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
