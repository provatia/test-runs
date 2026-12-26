import { expect, onTestFinished, test, vi } from "vitest";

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

/** platform/staff-interface/navigation#Link opened in a new tab */
test("a link opened in a new tab leaves the screen it stands on as it is", () => {
  const { pathname } = window.location;
  const onFollow = vi.fn();
  const { host } = showScreen(
    <Link to="/candidates" onFollow={onFollow}>
      Candidates
    </Link>,
  );
  let isTheBrowsers: boolean | undefined;
  const notice = (event: Event) => {
    isTheBrowsers = !event.defaultPrevented;
    event.preventDefault();
  };
  window.addEventListener("click", notice, { once: true });
  host.querySelector("a")?.dispatchEvent(
    new MouseEvent("click", {
      bubbles: true,
      cancelable: true,
      ctrlKey: true,
    }),
  );
  expect(isTheBrowsers).toBe(true);
  expect(window.location.pathname).toBe(pathname);
  expect(onFollow).not.toHaveBeenCalled();
});
