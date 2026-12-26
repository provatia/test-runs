import { startTransition, useState } from "react";
import { expect, test } from "vitest";

import { useRefusalFocus } from "../../../src/forms/form.tsx";
import { buttonOf, press, showScreen } from "../../support.tsx";

/** A form that is refused once React has time to draw why. */
function RefusedLater() {
  const [refusal, setRefusal] = useState<object>();
  const fields = useRefusalFocus<HTMLDivElement>(refusal);
  return (
    <div ref={fields}>
      <input aria-invalid={refusal !== undefined} />
      {refusal === undefined ? null : <p role="alert">Write what happened</p>}
      <button onClick={() => startTransition(() => setRefusal({}))}>
        Record
      </button>
    </div>
  );
}

test("a refused field has the focus as its reason comes into the page, so that nothing typed from then on is lost", async () => {
  const { host } = showScreen(<RefusedLater />);
  const focused = await new Promise((resolve) => {
    new MutationObserver(() => {
      if (host.querySelector("[role='alert']") !== null) {
        resolve(document.activeElement);
      }
    }).observe(host, { childList: true, subtree: true });
    press(buttonOf(host, "Record"));
  });
  expect(focused).toBe(host.querySelector("input"));
});
