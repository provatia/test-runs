/**
 * What the checks prepare in the kernel: tenants, deliveries of generated
 * tests, and attempts.
 */
import {
  type KernelMethod,
  type RequestBody,
  sendToKernel,
} from "@provatia/kernel-testing/requests";
import type { StartedAttempt } from "@provatia/kernel-testing/management";
import { CREDENTIAL_SCOPES } from "@provatia/platform-testing/platform";

import type { Instance } from "../k6/script-input.ts";
import { ADDRESSES } from "./environment.ts";
import { generatedPackage, type GeneratedTest } from "./generated-test.ts";

/** The operator credential that `environment/compose.yaml` sets. */
const OPERATOR_CREDENTIAL = "performance-performance-performance-performance";

/** Both instances, for a load that is spread over them. */
export const INSTANCES: readonly Instance[] = ["kernel-1", "kernel-2"];

/**
 * The items of the tests the operations are driven in, as "Submit item in a
 * 100-item test" of "Kernel performance budget" says.
 */
export const TEST_ITEMS = 100;

/** The items of a test whose length a scenario leaves open. */
export const SMALL_TEST_ITEMS = 3;

/** A tenant, and an API credential of every scope. */
export interface Tenant {
  readonly tenant: string;
  readonly credential: string;
}

/** A delivery of a generated test of `items` items. */
export interface Delivery extends Tenant {
  readonly delivery: string;
  readonly items: number;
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

/** Issues an API credential of `tenant` with `scopes`. */
export async function issueCredential(
  tenant: string,
  scopes: readonly string[],
): Promise<string> {
  const issued = await send(
    OPERATOR_CREDENTIAL,
    "POST",
    `/v1/tenants/${tenant}/credentials`,
    { scopes },
  );
  return issued["secret"] as string;
}

/** Creates a tenant. */
export async function prepareTenant(): Promise<Tenant> {
  const created = await send(OPERATOR_CREDENTIAL, "POST", "/v1/tenants", {
    name: "Performance",
    database: "main",
  });
  const tenant = created["id"] as string;
  return {
    tenant,
    credential: await issueCredential(tenant, CREDENTIAL_SCOPES),
  };
}

/** Creates a tenant, and delivers `test` in it. */
export async function prepareDelivery(test: GeneratedTest): Promise<Delivery> {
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
  });
  return {
    tenant,
    credential,
    delivery: delivery["id"] as string,
    items: test.items,
  };
}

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
    attempt: (started["attempt"] as { id: string }).id,
    candidateSessionToken: (
      started["candidate_session_token"] as { token: string }
    ).token,
  };
}

/**
 * The result of `task` for each of `items`, in order, 100 at a time: more
 * than an instance's pool has connections, so that it holds them all after.
 */
export async function forEachOf<T, R>(
  items: readonly T[],
  task: (item: T) => Promise<R>,
): Promise<R[]> {
  const results: R[] = [];
  for (let first = 0; first < items.length; first += 100) {
    results.push(
      ...(await Promise.all(items.slice(first, first + 100).map(task))),
    );
  }
  return results;
}
