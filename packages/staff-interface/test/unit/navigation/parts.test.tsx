import { expect, test, vi } from "vitest";

import { part, Parts } from "../../../src/navigation/parts.tsx";
import { showScreen } from "../../support.tsx";

/** platform/staff-interface/loading#Link neared without a connection */
test("a part whose code did not come as its link was neared is loaded as it is shown", async () => {
  let isConnected = false;
  const Candidates = part(() =>
    isConnected
      ? Promise.resolve(() => <h1>Candidates</h1>)
      : Promise.reject(new TypeError("Failed to fetch")),
  );
  await Candidates.preload("en");
  isConnected = true;

  const { host } = showScreen(
    <Parts failed="not loaded">
      <Candidates />
    </Parts>,
  );

  await expect.poll(() => host.textContent).toBe("Candidates");
});

/** platform/staff-interface/loading#Area that does not load */
test("a part whose code does not come as it is shown is asked for once, and said not to load", async () => {
  let asked = 0;
  const Candidates = part(() => {
    asked += 1;
    return Promise.reject(new TypeError("Failed to fetch"));
  });

  const { host } = showScreen(
    <Parts failed="not loaded">
      <Candidates />
    </Parts>,
  );

  await expect.poll(() => host.textContent).toBe("not loaded");
  expect(asked).toBe(1);
  // React writes what a part was shown the failure of.
  expect(console.error).toHaveBeenCalledOnce();
  vi.mocked(console.error).mockClear();
});
