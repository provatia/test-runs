/**
 * The global setup of a Vitest project whose tests run against a kernel,
 * and what it provides to them, which `provided.ts` reads.
 */
import type { TestProject } from "vitest/node";

import { kernelUrl } from "./environment.ts";
import {
  deliverPackage,
  issueCandidateSessionToken,
  PLANETS,
  type ReviewPolicy,
  startAttempt,
  type StartedAttempt,
  type TestPackage,
} from "./management.ts";

/**
 * An attempt the global setup starts for a test, named by its opening: a
 * name alone, for an attempt of the planets test without a PNP document in a
 * delivery whose review policy is `none`, or a name with what differs from
 * that: a second connection to the attempt, which has a candidate session
 * token of its own; the package whose test is delivered; the delivery's
 * review policy; and the candidate's PNP document.
 */
type Opening =
  | string
  | {
      readonly name: string;
      readonly secondConnection?: true;
      readonly testPackage?: TestPackage;
      readonly reviewPolicy?: ReviewPolicy;
      readonly pnpDocument?: string;
    };

/** An attempt the global setup started for a test. */
export interface ProvidedAttempt extends StartedAttempt {
  /**
   * The candidate session token of the second connection, when the
   * opening asks for one.
   */
  readonly otherCandidateSessionToken?: string;
}

/** The attempt `opening` names, started of `delivery` for `candidate`. */
async function provide(
  delivery: string,
  candidate: string,
  opening: Opening,
): Promise<ProvidedAttempt> {
  const started = await startAttempt(
    delivery,
    candidate,
    typeof opening === "string" ? undefined : opening.pnpDocument,
  );
  return typeof opening === "string" || opening.secondConnection !== true
    ? started
    : {
        ...started,
        otherCandidateSessionToken: await issueCandidateSessionToken(
          started.attempt,
        ),
      };
}

/**
 * A global setup that starts an attempt for each of `openings`, in one
 * delivery for each package and review policy they name. It runs in
 * Node.js, which holds the API credential: a test in the browser has only
 * candidate session tokens. The candidates are named after the project, so
 * that projects running the same tests have attempts of their own.
 */
export function kernelTestSetup(
  openings: readonly Opening[],
): (project: TestProject) => Promise<void> {
  return async (project) => {
    const deliveries = new Map<string, Promise<string>>();
    const deliveryOf = (
      testPackage: TestPackage,
      reviewPolicy: ReviewPolicy,
    ): Promise<string> => {
      const key = `${testPackage.test} ${reviewPolicy}`;
      let delivery = deliveries.get(key);
      if (delivery === undefined) {
        delivery = deliverPackage(testPackage, reviewPolicy);
        deliveries.set(key, delivery);
      }
      return delivery;
    };
    const attempts = await Promise.all(
      openings.map(async (opening) => {
        const {
          name,
          testPackage = PLANETS,
          reviewPolicy = "none",
        } = typeof opening === "string" ? { name: opening } : opening;
        const candidate = `candidate-${project.name}-${name}`.replaceAll(
          " ",
          "-",
        );
        const delivery = await deliveryOf(testPackage, reviewPolicy);
        return [name, await provide(delivery, candidate, opening)] as const;
      }),
    );
    project.provide("kernel", kernelUrl());
    project.provide("attempts", Object.fromEntries(attempts));
  };
}

declare module "vitest" {
  export interface ProvidedContext {
    /** The kernel's base URL. */
    kernel: string;
    /** An attempt for each opening the project's setup names. */
    attempts: Readonly<Record<string, ProvidedAttempt>>;
  }
}
