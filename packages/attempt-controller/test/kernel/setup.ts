import { kernelUrl } from "@provatia/kernel-testing/environment";
import { OPERATIONS } from "@provatia/kernel-testing/management";
import { kernelTestSetup } from "@provatia/kernel-testing/setup";
import type { TestProject } from "vitest/node";

import { RECORDED_PATH, startRecordingProxy } from "./recording-proxy.ts";

/** A PNP document that grants breaks. */
const BREAKS =
  '<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><environment><breaks>true</breaks></environment></access-for-all-pnp>';

/** Starts the attempts the tests open. */
const startAttempts = kernelTestSetup([
  { name: "breaks", secondConnection: true, pnpDocument: BREAKS },
  { name: "completion", secondConnection: true },
  { name: "ending", secondConnection: true },
  { name: "position", secondConnection: true },
  {
    name: "operations",
    testPackage: OPERATIONS,
    reviewPolicy: "responses_and_solutions",
  },
  {
    name: "requests",
    testPackage: OPERATIONS,
    reviewPolicy: "responses_and_solutions",
  },
  { name: "upload", testPackage: OPERATIONS },
  { name: "playing", testPackage: OPERATIONS },
  { name: "drawing", testPackage: OPERATIONS },
]);

/**
 * Starts the attempts, and a proxy in front of the kernel that records the
 * requests reaching it; returns the teardown, which stops the proxy.
 */
export default async function setup(project: TestProject): Promise<() => void> {
  await startAttempts(project);
  const proxy = await startRecordingProxy(kernelUrl());
  project.provide("recordingProxy", proxy.url);
  project.provide("recordedRequests", `${proxy.url}${RECORDED_PATH}`);
  return proxy.close;
}

declare module "vitest" {
  export interface ProvidedContext {
    /**
     * The base URL of the proxy that records the requests reaching the
     * kernel.
     */
    recordingProxy: string;
    /** Where the proxy lists the requests it recorded. */
    recordedRequests: string;
  }
}
