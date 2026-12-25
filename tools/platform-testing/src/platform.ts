/**
 * The assessment platform a suite in a browser runs against: the
 * executable `cargo build` writes, serving the builds of both interfaces
 * that `pnpm build` writes, on the migrated database
 * `PROVATIA_PLATFORM_DATABASE_URL` names, with an organisation of the
 * suite's own, bound to a tenant created for it in the kernel
 * `PROVATIA_URL` names, so that suites run at once, and again, on one
 * database and one kernel. The setup that starts it gives the tests what its
 * commands need through the environment, which Playwright's workers inherit.
 */
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import {
  startService,
  stopService,
  waitUntilAnswering,
} from "@provatia/browser-testing/services";
import {
  kernelUrl,
  operatorCredential,
  requiredEnvironmentVariable,
} from "@provatia/kernel-testing/environment";
import { sendToKernel } from "@provatia/kernel-testing/requests";

/**
 * The key the platform seals its secrets with in the tests: the
 * development key of `docs/platform.md`, which a database records the
 * first time it is given one.
 */
const SECRET_KEY = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=";

/** The variable through which the setup gives the tests the organisation. */
const ORGANIZATION_VARIABLE = "PROVATIA_TEST_ORGANIZATION";

/** The scopes of an organisation's API credential, as `docs/platform.md` lists them. */
export const CREDENTIAL_SCOPES = [
  "content:read",
  "content:write",
  "deliveries:read",
  "deliveries:write",
  "attempts:read",
  "attempts:write",
  "events:read",
  "results:read",
  "results:score",
];

/** Timeout of a command. */
const COMMAND_TIMEOUT_MILLISECONDS = 60_000;

/** The platform's executable. */
const EXECUTABLE = fileURLToPath(
  new URL("../../../target/debug/provatia-platform", import.meta.url),
);

/** The directory of the build of the package `name` of `packages/`. */
function bundle(name: string): string {
  return fileURLToPath(
    new URL(`../../../packages/${name}/dist`, import.meta.url),
  );
}

/**
 * The fonts of the documents of score reports, which
 * `crates/provatia-platform/fonts/fetch-fonts.sh` fetches.
 */
const FONTS = fileURLToPath(
  new URL("../../../crates/provatia-platform/fonts/fetched", import.meta.url),
);

/** The environment of the platform's commands. */
function environment(): NodeJS.ProcessEnv {
  return {
    ...process.env,
    PROVATIA_PLATFORM_DATABASE_URL: requiredEnvironmentVariable(
      "PROVATIA_PLATFORM_DATABASE_URL",
      "the postgres:// URL of a database for the assessment platform",
    ),
    PROVATIA_PLATFORM_KERNEL_URL: kernelUrl(),
    PROVATIA_PLATFORM_SECRET_KEY: SECRET_KEY,
  };
}

/** What the platform's command `args` prints, given `input`. */
function command(args: readonly string[], input = ""): string {
  return execFileSync(EXECUTABLE, args, {
    env: environment(),
    input,
    encoding: "utf8",
    stdio: ["pipe", "pipe", "inherit"],
    timeout: COMMAND_TIMEOUT_MILLISECONDS,
  }).trim();
}

/**
 * Creates an organisation bound to a tenant of its own, and returns its
 * identifier.
 */
async function createOrganization(): Promise<string> {
  const tenant = await sendToKernel(
    kernelUrl(),
    operatorCredential(),
    "POST",
    "/v1/tenants",
    { name: "Platform suite", database: "main" },
  );
  const credential = await sendToKernel(
    kernelUrl(),
    operatorCredential(),
    "POST",
    `/v1/tenants/${String(tenant["id"])}/credentials`,
    { scopes: CREDENTIAL_SCOPES },
  );
  return command(
    ["organization", "create", "--name", "Northfield Examinations Board"],
    String(credential["secret"]),
  );
}

/**
 * Creates the suite's organisation, and serves the platform, with the pages
 * of both interfaces, on `port` of the loopback interface, the port the
 * suite's Playwright configuration chose; returns its teardown.
 */
export async function startPlatform(
  port: string,
): Promise<() => Promise<void>> {
  const url = `http://127.0.0.1:${port}/`;
  process.env["PROVATIA_PLATFORM_PUBLIC_URL"] = url;
  process.env[ORGANIZATION_VARIABLE] = await createOrganization();
  const service = startService(EXECUTABLE, ["serve"], {
    ...environment(),
    PROVATIA_PLATFORM_LISTEN_ADDRESS: new URL(url).host,
    PROVATIA_PLATFORM_STAFF_INTERFACE_DIRECTORY: bundle("staff-interface"),
    PROVATIA_PLATFORM_CANDIDATE_INTERFACE_DIRECTORY: bundle(
      "candidate-interface",
    ),
    PROVATIA_PLATFORM_FONT_DIRECTORY: FONTS,
  });
  await waitUntilAnswering(`${url}health/ready`, service);
  return () => stopService(service);
}

/**
 * Creates an administrator of the suite's organisation by the operator's
 * command, and returns their invitation link.
 */
export function createAdministrator(
  emailAddress: string,
  displayName: string,
): string {
  return command([
    ...["staff", "create-administrator"],
    ...[
      "--organization",
      requiredEnvironmentVariable(
        ORGANIZATION_VARIABLE,
        "the organisation the setup created",
      ),
    ],
    ...["--email-address", emailAddress],
    ...["--display-name", displayName],
  ]);
}

/**
 * Resets the sign-in of the staff member `emailAddress` by the operator's
 * command, and returns their reset link.
 */
export function resetSignIn(emailAddress: string): string {
  return command(["staff", "reset", "--email-address", emailAddress]);
}
