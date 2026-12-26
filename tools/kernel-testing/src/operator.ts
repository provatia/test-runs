/** What the operator of the kernel under test does by its commands. */
import { execFileSync } from "node:child_process";

import { requiredEnvironmentVariable } from "./environment.ts";

const COMMAND_TIMEOUT_MILLISECONDS = 60_000;

/** What the kernel's command `args` prints. */
function command(...args: string[]): string {
  const program = requiredEnvironmentVariable(
    "PROVATIA_KERNEL_COMMAND",
    "a program that runs the kernel under test with the arguments given",
  );
  return execFileSync(program, args, {
    encoding: "utf8",
    timeout: COMMAND_TIMEOUT_MILLISECONDS,
  }).trim();
}

/** Creates a tenant named `name`, and returns its identifier. */
export function createTenant(name: string): string {
  return command("tenant", "create", "--name", name);
}

/**
 * Issues `tenant` an API credential with `scopes`, whether or not another
 * starts attempts already, and returns it.
 */
export function issueCredential(
  tenant: string,
  scopes: readonly string[],
): string {
  return command(
    ...["credential", "issue", "--tenant", tenant],
    "--even-if-another-starts-attempts",
    ...scopes.map((scope) => `--scope=${scope}`),
  );
}
