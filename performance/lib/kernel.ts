/**
 * What the checks prepare in the kernel: tenants, deliveries of generated
 * tests, attempts, and loads.
 */
import type { ItemView } from "@provatia/kernel-client";
import {
  type KernelMethod,
  type RequestBody,
  sendToKernel,
} from "@provatia/kernel-testing/requests";
import { forEachOf } from "@provatia/platform-testing/examinations";
import { CREDENTIAL_SCOPES } from "@provatia/platform-testing/platform";

import { BUDGETS, type Operation } from "../k6/budgets.ts";
import type { Attempt, Instance, Load } from "../k6/script-input.ts";
import { ADDRESSES, compose, query } from "./environment.ts";
import { generatedPackage, type GeneratedTest } from "./generated-test.ts";

/** Both instances, for a load that is spread over them. */
export const INSTANCES: readonly Instance[] = ["kernel-1", "kernel-2"];

/**
 * The items of the tests the operations are driven in, as "Submit item in a
 * 100-item test" of "Kernel performance budget" says.
 */
const TEST_ITEMS = 100;

/** The items of a test whose length a scenario leaves open. */
export const SMALL_TEST_ITEMS = 3;

/** A tenant, and an API credential of every scope. */
export interface Tenant {
  readonly tenant: string;
  readonly credential: string;
}

/** A delivery of a generated test. */
export interface Delivery extends Tenant {
  readonly delivery: string;
}

/** The answer of `instance` to a request with `bearerToken`. */
export function send(
  bearerToken: string,
  method: KernelMethod,
  path: string,
  body?: RequestBody,
  instance: Instance = "kernel-1",
): Promise<Record<string, unknown>> {
  return sendToKernel(ADDRESSES[instance], bearerToken, method, path, body);
}

/** What the kernel's command `args` prints. */
function command(...args: string[]): Promise<string> {
  return compose(["exec", "-T", "kernel-1", "provatia-kernel", ...args]);
}

/** Creates a tenant. */
export async function prepareTenant(): Promise<Tenant> {
  const tenant = await command("tenant", "create", "--name", "Performance");
  const credential = await command(
    ...["credential", "issue", "--tenant", tenant],
    ...CREDENTIAL_SCOPES.map((scope) => `--scope=${scope}`),
  );
  return { tenant, credential };
}

/**
 * Issues `count` API credentials of `tenant` that read its event log, stored
 * as the command stores one: it would take minutes for a thousand.
 */
export async function issueFollowers(
  tenant: string,
  count: number,
): Promise<string[]> {
  const issued = await query(
    `WITH issued AS (
       SELECT 'pvk_${tenant}_' || encode(sha256(number::text::bytea), 'hex') AS secret
       FROM generate_series(1, ${String(count)}) AS number
     ), stored AS (
       INSERT INTO api_credentials (tenant_id, credential_id, secret_digest, scopes)
       SELECT tenant_id, gen_random_uuid(), sha256(secret::bytea), '{events:read}'
       FROM tenants, issued
     )
     SELECT secret FROM issued`,
  );
  return issued.flat();
}

/** Creates a tenant, and delivers `test` in it, until `endsAt` if given. */
export async function prepareDelivery(
  test: GeneratedTest,
  endsAt?: Date,
): Promise<Delivery> {
  const { tenant, credential } = await prepareTenant();
  const imported = await send(
    credential,
    "POST",
    "/v1/packages",
    generatedPackage(test),
  );
  const [{ id, version }] = imported["tests"] as [
    { id: string; version: number },
  ];
  const delivery = await send(credential, "POST", "/v1/deliveries", {
    test: id,
    test_version: version,
    ends_at: endsAt,
  });
  return { tenant, credential, delivery: delivery["id"] as string };
}

/** An attempt nobody has opened yet. */
type StartedAttempt = Pick<Attempt, "id" | "token">;

/** Starts an attempt for `candidate` through `kernel-2`. */
export async function startAttempt(
  { credential, delivery }: Delivery,
  candidate: string,
): Promise<StartedAttempt> {
  const started = await send(
    credential,
    "POST",
    `/v1/deliveries/${delivery}/attempts`,
    { candidate },
    "kernel-2",
  );
  return {
    id: (started["attempt"] as { id: string }).id,
    token: (started["candidate_session_token"] as { token: string }).token,
  };
}

/** Starts attempts for `count` candidates. */
export function startAttempts(
  delivery: Delivery,
  count: number,
): Promise<StartedAttempt[]> {
  return forEachOf(
    Array.from({ length: count }, (_, index) => `candidate-${String(index)}`),
    (candidate) => startAttempt(delivery, candidate),
  );
}

/**
 * A load of `operation` at its budgeted rate on each of `instances`, in a
 * delivery of its own of `test`, until `endsAt` if given: an attempt that
 * another load moved on or completed is not met again. Each virtual user has
 * an attempt at its first item, unless the operation starts one.
 */
export async function prepareLoad(
  operation: Operation,
  instances: readonly Instance[],
  test: GeneratedTest = { items: TEST_ITEMS },
  endsAt?: Date,
): Promise<Omit<Load, "seconds">> {
  const delivery = await prepareDelivery(test, endsAt);
  const rate = BUDGETS[operation].rate * instances.length;
  const startsItsOwn = operation === "start" || operation === "complete";
  const started = await startAttempts(delivery, startsItsOwn ? 0 : rate);
  return {
    operation,
    instances,
    rate,
    credential: delivery.credential,
    delivery: delivery.delivery,
    items: test.items,
    attempts: await forEachOf(started, async ({ id, token }) => {
      const { item, revision } = (await send(
        token,
        "GET",
        `/v1/attempts/${id}/item`,
      )) as unknown as ItemView;
      return { id, token, item, revision };
    }),
  };
}
