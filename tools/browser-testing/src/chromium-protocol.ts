/** The Chrome DevTools Protocol, for what a test asks of Chromium alone. */
import { TestRunner } from "vitest";
import { cdp, server } from "vitest/browser";

/**
 * The page's session of the protocol, the one way to it for a test that runs
 * in every engine: Firefox and WebKit speak none, so there the test ends as
 * skipped, once what it asserted before has held.
 */
export function chromiumProtocol(): ReturnType<typeof cdp> {
  if (server.browser !== "chromium") {
    TestRunner.getCurrentTest()?.context.skip("needs Chromium's protocol");
  }
  return cdp();
}
