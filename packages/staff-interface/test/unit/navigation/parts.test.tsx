import type { ReactNode } from "react";
import { expect, test, vi } from "vitest";

import { ENGLISH } from "../../../src/locales/english.ts";
import { part, Parts } from "../../../src/navigation/parts.tsx";
import { buttonOf, showScreen } from "../../support.tsx";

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
    <Parts>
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
    <Parts>
      <Candidates />
    </Parts>,
  );

  await expect.poll(() => host.textContent).toContain(ENGLISH.unavailable);
  expect(asked).toBe(1);
  // React writes what a part was shown the failure of.
  expect(console.error).toHaveBeenCalledOnce();
  vi.mocked(console.error).mockClear();
});

/** platform/staff-interface/loading#Screen that fails as it is shown */
test("a screen that fails as it is shown says so in its place, and the rest stays", async () => {
  const Candidates = part(() =>
    Promise.resolve((): ReactNode => {
      throw new Error("a defect");
    }),
  );
  const { host } = showScreen(
    <>
      <p>Provatia</p>
      <Parts around={(said) => <section>{said}</section>}>
        <Candidates />
      </Parts>
    </>,
  );
  await expect
    .poll(() => host.querySelector("section [role=alert]")?.textContent)
    .toBe(ENGLISH.problems.internal_error);
  expect(host.textContent).toContain("Provatia");
  expect(buttonOf(host, ENGLISH.retry)).toBeDefined();
  // React writes what a part was shown the failure of.
  expect(console.error).toHaveBeenCalledOnce();
  vi.mocked(console.error).mockClear();
});
