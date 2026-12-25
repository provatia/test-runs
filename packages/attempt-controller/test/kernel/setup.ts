import { kernelUrl } from "@provatia/kernel-testing/environment";
import provideKernel from "@provatia/kernel-testing/setup";
import type { TestProject } from "vitest/node";

import { RECORDED_PATH, startRecordingProxy } from "./recording-proxy.ts";

/**
 * Gives the tests the kernel's address, and that of a proxy in front of it,
 * which records the requests reaching it; returns the teardown, which stops
 * the proxy.
 */
export default async function setup(project: TestProject): Promise<() => void> {
  provideKernel(project);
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
