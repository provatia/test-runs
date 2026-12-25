import { expect, onTestFinished, test } from "vitest";

import { Link } from "../../../src/navigation/routing.tsx";
import { showScreen } from "../../support.tsx";

/** platform/staff-interface/navigation#Area pressed twice */
test("the link to the screen shown adds nothing to go back through, as a browser adds nothing", async () => {
  window.history.replaceState(null, "", "/item-bank");
  onTestFinished(() => window.history.replaceState(null, "", "/"));
  const { host } = showScreen(<Link to="/candidates">Candidates</Link>);
  const link = host.querySelector("a");
  link?.click();
  link?.click();
  link?.click();
  expect(window.location.pathname).toBe("/candidates");
  window.history.back();
  await expect.poll(() => window.location.pathname).toBe("/item-bank");
});
