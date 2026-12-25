/**
 * The global setup of a Vitest project whose tests run against a kernel: it
 * gives them the kernel's address, and has them fail at once without one.
 */
import type { TestProject } from "vitest/node";

import { kernelUrl } from "./environment.ts";

/** The path by which the configuration of a project names this setup. */
export const KERNEL_SETUP = import.meta.filename;

export default function setup(project: TestProject): void {
  project.provide("kernel", kernelUrl());
}

declare module "vitest" {
  export interface ProvidedContext {
    /** The kernel's base URL. */
    kernel: string;
  }
}
