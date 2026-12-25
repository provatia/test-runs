/**
 * Serves the assessment platform, with the build of the candidate
 * interface, on the port the Playwright configuration chose, and signs a
 * staff member in, with whom the tests prepare their examinations.
 * Returns the teardown.
 */
import { runPort } from "@provatia/browser-testing/ports";
import { startPlatform } from "@provatia/platform-testing/platform";
import { enrolledAdministrator } from "@provatia/platform-testing/staff-members";
import { signInForTests } from "@provatia/platform-testing/staff-session";

export default async function setup(): Promise<() => Promise<void>> {
  const stop = await startPlatform(
    await runPort("PROVATIA_CANDIDATE_INTERFACE_PORT"),
  );
  try {
    await signInForTests(
      await enrolledAdministrator(
        `invigilator.${crypto.randomUUID()}@example.org`,
        "Rina Halim",
      ),
    );
  } catch (error) {
    await stop();
    throw error;
  }
  return stop;
}
