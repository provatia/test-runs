/**
 * Prepares the launches: delivers the planets test, once without its review
 * and once with it, and the test of the player guide's portable custom
 * interaction in the kernel that
 * `PROVATIA_URL` names, starts the test learning platform, registers it
 * with the LTI tool on the migrated database `PROVATIA_LTI_DATABASE_URL`
 * names by an API credential issued for the tool, binds a resource link to
 * each delivery, and starts the tool. The
 * executables are those `cargo build` writes to `target/debug`. Both listen
 * on ports free when the run starts, so that runs share a machine, and the
 * learning platform's URL reaches the test through
 * `LEARNING_PLATFORM_URL_VARIABLE`. Returns the teardown, which stops both
 * and removes the registration; a step that fails does so first.
 */
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { freePort } from "@provatia/browser-testing/ports";
import {
  printedLine,
  type Service,
  startService,
  stopService,
  waitUntilAnswering,
} from "@provatia/browser-testing/services";
import {
  kernelUrl,
  operatorCredential,
  requiredEnvironmentVariable,
} from "@provatia/kernel-testing/environment";
import { deliverPackage, manage } from "@provatia/kernel-testing/management";
import { sendToKernel } from "@provatia/kernel-testing/requests";
import { MOONS, PLANETS } from "@provatia/kernel-testing/test-packages";

import {
  LEARNING_PLATFORM_URL_VARIABLE,
  PORTABLE_RESOURCE_LINK,
  RESOURCE_LINK,
  REVIEWED_RESOURCE_LINK,
} from "./learning-platform.ts";

/** The deployment the test learning platform launches from. */
const DEPLOYMENT_ID = "deployment-1";

/** Every scope of the LTI tool's API credential, which takes no other. */
const TOOL_SCOPES = [
  "content:read",
  "deliveries:read",
  "deliveries:write",
  "attempts:read",
  "attempts:write",
  "events:read",
  "results:read",
];

/** Timeout of a command of the LTI tool. */
const COMMAND_TIMEOUT_MILLISECONDS = 30_000;

/** The path of the executable `name` that `cargo build` writes. */
function executable(name: string): string {
  return fileURLToPath(
    new URL(`../../../target/debug/${name}`, import.meta.url),
  );
}

/**
 * Issues the LTI tool an API credential of the run's tenant, beside the one
 * the run itself starts attempts with.
 */
async function issueToolCredential(): Promise<string> {
  const { tenant } = await manage("GET", "/v1/credential");
  const { secret } = await sendToKernel(
    kernelUrl(),
    operatorCredential(),
    "POST",
    `/v1/tenants/${String(tenant)}/credentials`,
    { scopes: TOOL_SCOPES, even_if_another_starts_attempts: true },
  );
  return String(secret);
}

export default async function setup(): Promise<() => Promise<void>> {
  // The tool is told its public URL before it starts, so its port is
  // chosen first.
  const toolUrl = `http://127.0.0.1:${await freePort()}`;
  const toolEnvironment = {
    ...process.env,
    PROVATIA_LTI_DATABASE_URL: requiredEnvironmentVariable(
      "PROVATIA_LTI_DATABASE_URL",
      "the postgres:// URL of a database for the LTI tool",
    ),
    // The same on each run, since a run may find the database of another.
    PROVATIA_LTI_SECRET_KEY: "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=",
    PROVATIA_LTI_PUBLIC_URL: `${toolUrl}/`,
    PROVATIA_LTI_KERNEL_URL: kernelUrl(),
    PROVATIA_LTI_LISTEN_ADDRESS: new URL(toolUrl).host,
    PROVATIA_LTI_PLAYER_DIRECTORY: fileURLToPath(
      new URL("../../../packages/player/dist/bundle", import.meta.url),
    ),
  };
  const runTool = (args: string[], input?: string): void => {
    execFileSync(executable("provatia-lti-tool"), args, {
      env: toolEnvironment,
      input: input ?? "",
      stdio: ["pipe", "inherit", "inherit"],
      timeout: COMMAND_TIMEOUT_MILLISECONDS,
    });
  };

  const delivery = await deliverPackage(PLANETS);
  const reviewedDelivery = await deliverPackage(PLANETS, {
    review_policy: "responses",
  });
  const portableDelivery = await deliverPackage(MOONS);
  // A client identifier of the run's own, so that runs on one database
  // register the learning platform afresh.
  const clientId = `launch-${Date.now()}`;
  const services: Service[] = [];
  // The issuer the registration names, once the learning platform prints
  // it.
  let registeredIssuer: string | undefined;
  // Stops both, then removes the run's registration, so that the database
  // keeps no learning platform whose kernel credential has ended with the
  // run and whose event log the next run's tool would follow in vain.
  const stop = async (): Promise<void> => {
    await Promise.all(services.map(stopService));
    if (registeredIssuer !== undefined) {
      runTool(
        [
          ["platform", "remove"],
          ["--issuer", registeredIssuer],
          ["--client-id", clientId],
        ].flat(),
      );
    }
  };
  try {
    const learningPlatform = startService(
      executable("provatia-test-learning-platform"),
      [
        ["--listen", "127.0.0.1:0"],
        ["--client-id", clientId],
        ["--deployment-id", DEPLOYMENT_ID],
        ["--login-url", `${toolUrl}/login`],
        ["--launch-url", `${toolUrl}/launch`],
        ["--key-set-url", `${toolUrl}/jwks`],
      ].flat(),
    );
    services.push(learningPlatform);
    // It prints its issuer, the URL it listens on, once it serves.
    const learningPlatformUrl = await printedLine(learningPlatform, "issuer: ");
    process.env[LEARNING_PLATFORM_URL_VARIABLE] = learningPlatformUrl;
    runTool(
      [
        ["platform", "register"],
        ["--issuer", learningPlatformUrl],
        ["--client-id", clientId],
        ["--deployment-id", DEPLOYMENT_ID],
        ["--key-set-url", `${learningPlatformUrl}/jwks`],
        ["--authorization-url", `${learningPlatformUrl}/authorize`],
        ["--token-url", `${learningPlatformUrl}/token`],
      ].flat(),
      await issueToolCredential(),
    );
    registeredIssuer = learningPlatformUrl;
    for (const [link, bound] of [
      [RESOURCE_LINK, delivery],
      [REVIEWED_RESOURCE_LINK, reviewedDelivery],
      [PORTABLE_RESOURCE_LINK, portableDelivery],
    ] as const) {
      runTool(
        [
          ["link", "bind"],
          ["--issuer", learningPlatformUrl],
          ["--client-id", clientId],
          ["--deployment-id", DEPLOYMENT_ID],
          ["--resource-link-id", link],
          ["--delivery-id", bound],
        ].flat(),
      );
    }
    const tool = startService(
      executable("provatia-lti-tool"),
      ["serve"],
      toolEnvironment,
    );
    services.push(tool);
    await waitUntilAnswering(`${toolUrl}/configuration`, tool);
  } catch (error) {
    await stop();
    throw error;
  }
  return stop;
}
