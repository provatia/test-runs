import type { FileId, ItemKey, ResponseId } from "@provatia/kernel-client";
import { candidateFileOf } from "@provatia/kernel-testing/candidate-files";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { OPERATIONS } from "@provatia/kernel-testing/test-packages";
import { expect, inject, test } from "vitest";

import DESCRIPTION from "../../../../docs/kernel-api/openapi.json" with { type: "json" };
import { AttemptController } from "../../src/index.ts";
import { storeForEnvironment } from "../environment.ts";
import { firstSnapshot } from "../first-snapshot.ts";
import type { RecordedRequest } from "./recording-proxy.ts";

/** The tag of the candidate endpoints in the kernel's API description. */
const CANDIDATE_TAG = "candidate";

/** How long the test waits for the proxy to list what it recorded. */
const LISTING_TIMEOUT_MILLISECONDS = 4000;

/** An operation of the API description, as the test reads it. */
interface Operation {
  readonly tags?: readonly string[];
  readonly parameters?: readonly {
    readonly name: string;
    readonly in: string;
  }[];
}

/** A candidate endpoint: its method, its path's pattern, and its query. */
interface CandidateEndpoint {
  readonly method: string;
  readonly path: RegExp;
  readonly template: string;
  readonly query: ReadonlySet<string>;
}

/**
 * The candidate endpoints the kernel's API description,
 * `docs/kernel-api/openapi.json`, documents: the operations it tags
 * `candidate`.
 */
function candidateEndpoints(): CandidateEndpoint[] {
  const paths = DESCRIPTION.paths as Record<string, Record<string, Operation>>;
  return Object.entries(paths).flatMap(([template, operations]) =>
    Object.entries(operations)
      .filter(([, operation]) => operation.tags?.includes(CANDIDATE_TAG))
      .map(([method, operation]) => ({
        method: method.toUpperCase(),
        path: new RegExp(`^${template.replace(/\{[^}]+\}/g, "[^/]+")}$`),
        template,
        query: new Set(
          (operation.parameters ?? [])
            .filter((parameter) => parameter.in === "query")
            .map((parameter) => parameter.name),
        ),
      })),
  );
}

/**
 * The candidate endpoint `request` was sent to, if any; a CORS preflight is
 * taken for the request whose permission it asks.
 */
function endpointOf(
  request: RecordedRequest,
  endpoints: readonly CandidateEndpoint[],
): CandidateEndpoint | undefined {
  const method = request.preflightFor ?? request.method;
  const url = new URL(request.target, "http://kernel.invalid");
  return endpoints.find(
    (endpoint) =>
      endpoint.method === method &&
      endpoint.path.test(url.pathname) &&
      [...url.searchParams.keys()].every((name) => endpoint.query.has(name)),
  );
}

/** The requests that reached the kernel, as the recording proxy lists them. */
async function recordedRequests(): Promise<RecordedRequest[]> {
  const response = await fetch(inject("recordedRequests"), {
    signal: AbortSignal.timeout(LISTING_TIMEOUT_MILLISECONDS),
  });
  return (await response.json()) as RecordedRequest[];
}

/**
 * player/attempt-controller#Network activity during an attempt
 *
 * The controller reaches the kernel only through a proxy that records
 * every request arriving there, however it was sent.
 */
test("every request reaching the kernel during an attempt is to a documented candidate endpoint", async () => {
  const { candidateSessionToken } = await startAttemptOf(OPERATIONS, {
    review_policy: "responses_and_solutions",
  });
  const controller = await AttemptController.open(
    { baseUrl: inject("recordingProxy"), candidateSessionToken },
    { store: storeForEnvironment("kernel-requests") },
  );
  try {
    const response = "RESPONSE" as ResponseId;
    // The first line of a PDF document, as an upload interaction reports
    // it.
    controller.respond("I1" as ItemKey, response, {
      base: {
        file: {
          name: "report.pdf",
          mime: "application/pdf",
          data: btoa("%PDF-1.7\n"),
        },
      },
    });
    await controller.comment("I1" as ItemKey, "Check units");
    await controller.navigate({ move: "next" });
    controller.respond("I2" as ItemKey, response, {
      base: { identifier: "ChoiceB" },
    });
    await controller.submit();
    await controller.navigate({ move: "previous" });
    await controller.file(
      candidateFileOf(controller.snapshot.responses[response]) as FileId,
    );
    const media = "I4" as ItemKey;
    await controller.navigate({ move: "item", item: media });
    await controller.play(media, response);
    await controller.end();
    await firstSnapshot(
      controller,
      (snapshot) => snapshot.review !== undefined,
    );
  } finally {
    controller.close();
  }

  const sent = await recordedRequests();
  const endpoints = candidateEndpoints();
  for (const request of sent) {
    const described = `${request.method} ${request.target}`;
    expect(endpointOf(request, endpoints), described).toBeDefined();
    // A preflight asks permission for the request that carries the token.
    if (request.preflightFor === null) {
      expect(request.authorization, described).toBe(
        `Bearer ${candidateSessionToken}`,
      );
    }
  }
  expect(
    new Set(
      sent.map((request) => {
        const endpoint = endpointOf(request, endpoints);
        return `${request.preflightFor ?? request.method} ${endpoint?.template ?? ""}`;
      }),
    ),
  ).toEqual(
    new Set([
      "GET /v1/candidate-session",
      "GET /v1/attempts/{attempt}/state",
      "GET /v1/attempts/{attempt}/item",
      "POST /v1/attempts/{attempt}/items/{item_key}/files",
      "GET /v1/attempts/{attempt}/files/{file}",
      "POST /v1/attempts/{attempt}/items/{item_key}/comment",
      "POST /v1/attempts/{attempt}/items/{item_key}/responses",
      "POST /v1/attempts/{attempt}/items/{item_key}/plays",
      "POST /v1/attempts/{attempt}/moves",
      "POST /v1/attempts/{attempt}/items/{item_key}/submission",
      "POST /v1/attempts/{attempt}/end",
      "GET /v1/attempts/{attempt}/review",
    ]),
  );
});

/** player/attempt-controller#Answer changed on a page of another origin */
test("a changed answer reaches the kernel without another preflight", async () => {
  const { attempt, candidateSessionToken } = await startAttemptOf(OPERATIONS);
  const controller = await AttemptController.open(
    { baseUrl: inject("recordingProxy"), candidateSessionToken },
    { store: storeForEnvironment("kernel-preflights") },
  );
  try {
    await controller.navigate({ move: "next" });
    for (const choice of ["ChoiceA", "ChoiceB"]) {
      controller.respond("I2" as ItemKey, "RESPONSE" as ResponseId, {
        base: { identifier: choice },
      });
      await firstSnapshot(
        controller,
        ({ saves }) => saves["RESPONSE" as ResponseId] === "saved",
      );
    }
  } finally {
    controller.close();
  }

  const saves = (await recordedRequests()).filter(
    ({ target }) =>
      target.includes(`/${attempt}/`) && target.endsWith("/I2/responses"),
  );
  expect(saves.map(({ method }) => method)).toEqual(
    inject("environment") === "browser"
      ? ["OPTIONS", "POST", "POST"]
      : ["POST", "POST"],
  );
});
