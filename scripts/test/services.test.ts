import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";

import { expect, onTestFinished, test } from "vitest";

import { repositoryFiles, ROOT } from "../lib/workspace.ts";

/** A command that starts another every few milliseconds, as a suite does. */
const BUSY = "bash -c 'echo begun; while :; do sleep 60 & sleep 0.01; done'";

/** How many processes of the process group `group` there are. */
function countProcesses(group: number): number {
  const { stdout } = spawnSync("pgrep", ["-g", String(group)]);
  return stdout.toString().split("\n").filter(Boolean).length;
}

/**
 * Bash 5.3, stopped by a signal while a command runs in front, can wait for ever
 * in the first `$(...)` of its exit trap: this test hung in 2 of 111 runs on
 * GitHub. It runs once more then; a mistake of the library fails twice.
 */
const ONCE_MORE = { retry: 1, timeout: 15_000 };

test.each([
  ["in the background", "is told to stop", `sleep 60 & bounded 60 ${BUSY}`],
  ["in the background", "gets Ctrl-C", `sleep 60 & bounded 60 ${BUSY}`],
  ["in front", "is told to stop", BUSY],
])(
  "what a script started %s ends with it when it %s",
  ONCE_MORE,
  async (_, how, line) => {
    const script = spawn(
      "bash",
      [
        "-euc",
        `source scripts/lib/services.sh; trap 'echo stops; stop_started' EXIT; ${line} || true; echo went on`,
      ],
      // A process group of its own, as a terminal gives one.
      { cwd: ROOT, detached: true, stdio: ["ignore", "pipe", "inherit"] },
    );
    const { pid = 0, stdout } = script;
    onTestFinished(() => {
      try {
        process.kill(-pid, "SIGKILL");
      } catch {
        // Nothing is left of the group.
      }
    });
    let printed = "";
    stdout.setEncoding("utf8").on("data", (text: string) => {
      printed += text;
    });
    await once(stdout, "data");

    const stop = () =>
      how === "gets Ctrl-C"
        ? process.kill(-pid, "SIGINT")
        : script.kill("SIGTERM");
    stop();
    // Bash acts on a signal that comes just before it waits only with the next,
    // and has some hundred more processes to stop for each second until then.
    const again = setInterval(() => {
      if (!printed.includes("stops")) stop();
    }, 1_000);
    onTestFinished(() => {
      clearInterval(again);
    });

    await once(script, "exit");
    // Bash holds SIGTERM back while it starts a process, which then outlives it:
    // so ended 2 of 3,000 scripts on GitHub.
    await expect
      .poll(() => countProcesses(pid), { timeout: 10_000 })
      .toBeLessThanOrEqual(1);
    // A process that Bash has only just started has its shell's trap still, and
    // runs it too on Ctrl-C.
    expect(printed).toMatch(/^begun\n(stops\n)+$/);
  },
);

test("no script puts a bounded command in the background by & alone", () => {
  // Ctrl-C ends a function there in Bash 4.4 to 5.2, and CI has a later one.
  const bare = repositoryFiles(/\.sh$/).flatMap(({ path, text }) =>
    (
      text.replaceAll("\\\n", "").match(/^ *(?:\w+=\S* )*bounded .*[^&]&$/gm) ??
      []
    ).map((line) => `${path}: ${line.trim()}`),
  );
  expect(bare).toEqual([]);
});
