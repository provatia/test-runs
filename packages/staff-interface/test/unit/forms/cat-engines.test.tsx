import { useState } from "react";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import {
  type CatEngine,
  CatEngineFields,
  engineMembers,
} from "../../../src/forms/cat-engines.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { showScreen } from "../../support.tsx";

/** platform/staff-interface/accessibility#Entry of a form taken out */
test("the credentials of each CAT engine are sent as they are entered, and one taken out leaves the focus on the button that adds one", async () => {
  let entered: readonly CatEngine[] = [];
  function Fields() {
    const [engines, setEngines] = useState(entered);
    entered = engines;
    return (
      <CatEngineFields
        engines={engines}
        rules={{}}
        refusal={undefined}
        onChange={setEngines}
      />
    );
  }
  showScreen(<Fields />);
  await userEvent.keyboard("{Tab}{Enter}{Enter}");
  await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
  expect(document.activeElement?.textContent).toBe(ENGLISH.catEngines.remove);
  await userEvent.keyboard("{Enter}");
  expect(document.activeElement?.textContent).toBe(
    ENGLISH.catEngines.addEngine,
  );
  await userEvent.keyboard("{Shift>}{Tab}{Tab}{Tab}{Tab}{Tab}{/Shift}");
  await userEvent.keyboard(
    "https://cat.example{Tab}https://id.example/token{Tab}provatia{Tab}secret",
  );
  expect(engineMembers(entered)).toEqual({
    cat_engine_credentials: [
      {
        engine: "https://cat.example",
        token_endpoint: "https://id.example/token",
        client_id: "provatia",
        client_secret: "secret",
      },
    ],
  });
});
