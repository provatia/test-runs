/** What VoiceOver says, for the tests of a screen with it running. */
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { expect } from "@playwright/test";

/** The AppleScript that asks VoiceOver for the phrase it said last. */
const LAST_PHRASE =
  'tell application "VoiceOver" to return content of last phrase';

/** Timeout of the wait for a phrase, which follows what is said before it. */
const PHRASE_TIMEOUT_MILLISECONDS = 20_000;

/** The time between two looks, well below what a phrase takes to say. */
const PHRASE_INTERVAL_MILLISECONDS = 100;

/** Timeout of one answer of VoiceOver's. */
const ANSWER_TIMEOUT_MILLISECONDS = 5_000;

const run = promisify(execFile);

/**
 * Expects VoiceOver to say a phrase that holds `text`, whether a key or a
 * change of the page brings it about: Guidepup reads what VoiceOver says
 * after an action of its own alone.
 */
export async function expectSpoken(text: string): Promise<void> {
  await expect
    .poll(
      async () => {
        const { stdout } = await run("osascript", ["-e", LAST_PHRASE], {
          timeout: ANSWER_TIMEOUT_MILLISECONDS,
        });
        return stdout;
      },
      {
        timeout: PHRASE_TIMEOUT_MILLISECONDS,
        intervals: [PHRASE_INTERVAL_MILLISECONDS],
      },
    )
    .toContain(text);
}
