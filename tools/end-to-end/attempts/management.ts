/**
 * The management requests of these tests beyond those
 * `@provatia/kernel-testing` makes, with the members of each answer the
 * tests read, as `docs/kernel-api/` describes them.
 */
import type { QtiValue } from "@provatia/kernel-client";
import {
  attemptResult,
  manage,
  pages,
} from "@provatia/kernel-testing/management";
import { packageArchive } from "@provatia/kernel-testing/package-archive";

/** An item of a result, as `docs/kernel-api/results.md` lists its members. */
interface ResultItem {
  readonly key: string;
  readonly item: string;
  readonly delivered_version: number;
  readonly scored_version: number;
  readonly outcomes: Readonly<Record<string, QtiValue>>;
  readonly responses: Readonly<Record<string, QtiValue>>;
  readonly template_values: Readonly<Record<string, QtiValue>>;
}

/** The scores one scorer gives outcomes of items of a result. */
interface SuppliedScores {
  readonly scorer: string;
  readonly scores: readonly {
    readonly key: string;
    readonly outcome: string;
    readonly value: QtiValue;
  }[];
}

/** What a revision of a result changed, as `docs/kernel-api/results.md` lists it. */
type ResultChange =
  | ({ readonly kind: "external_score" } & SuppliedScores)
  | {
      readonly kind: "rescoring";
      readonly replacements: readonly {
        readonly item: string;
        readonly version: number;
      }[];
    };

/** A result as of its current revision. */
export interface AttemptResult {
  readonly id: string;
  readonly status: "pending_external_scoring" | "final";
  readonly revision: number;
  readonly reason: string;
  readonly change: ResultChange | null;
  readonly pnp_document?: string;
  readonly test_outcomes: Readonly<Record<string, QtiValue>>;
  readonly items: readonly ResultItem[];
}

/** The content objects a tenant holds, by identifier, with their kind. */
type HeldContent = ReadonlyMap<string, string>;

/** The result of `attempt`, as of its current revision. */
export async function result(attempt: string): Promise<AttemptResult> {
  return (await attemptResult(attempt)) as unknown as AttemptResult;
}

/** An entry of an attempt's activity trail, with the members the tests read. */
export interface TrailEntry {
  readonly kind: string;
  readonly unit?: string;
}

/** The activity trail of `attempt`, read a page at a time. */
export async function activityTrail(attempt: string): Promise<TrailEntry[]> {
  const entries: TrailEntry[] = [];
  for await (const page of pages<TrailEntry>(`/v1/attempts/${attempt}/trail`)) {
    entries.push(...page);
  }
  return entries;
}

/** Retrieves `attempt`, which throws once the attempt is erased. */
export async function retrieveAttempt(attempt: string): Promise<void> {
  await manage("GET", `/v1/attempts/${attempt}`);
}

/** Every content object of the tenant, read a page at a time. */
export async function heldContent(): Promise<HeldContent> {
  const held = new Map<string, string>();
  for await (const page of pages<{ id: string; kind: string }>("/v1/content")) {
    for (const content of page) {
      held.set(content.id, content.kind);
    }
  }
  return held;
}

/** The test `test` as of its latest version, with what it pins. */
export function retrieveTest(test: string): Promise<Record<string, unknown>> {
  return manage("GET", `/v1/tests/${test}`);
}

/** Imports the content package in `directory`. */
export async function importPackage(directory: string | URL): Promise<void> {
  await manage("POST", "/v1/packages", packageArchive(directory));
}

/**
 * Adds `document`, a QTI item, as the next version of `item`, at the root
 * and path of its latest, and returns the number of that version.
 */
export async function addItemVersion(
  item: string,
  document: string,
): Promise<number> {
  const { root, path } = (await manage("GET", `/v1/items/${item}`)) as {
    root: string;
    path: string;
  };
  const query = new URLSearchParams({ root, path });
  const added = await manage(
    "POST",
    `/v1/items/${item}/versions?${query.toString()}`,
    document,
  );
  return added["version"] as number;
}

/**
 * Supplies `scores` to the result of `attempt`, and returns the result as of
 * the revision that records them.
 */
export async function supplyScores(
  attempt: string,
  scores: SuppliedScores,
): Promise<AttemptResult> {
  return (await manage("POST", `/v1/attempts/${attempt}/result/scores`, {
    ...scores,
  })) as unknown as AttemptResult;
}

/** Rescores `delivery` with `version` of `item` in the place of its own. */
export async function rescoreDelivery(
  delivery: string,
  item: string,
  version: number,
): Promise<void> {
  await manage("POST", `/v1/deliveries/${delivery}/rescoring`, {
    item,
    version,
  });
}

/** Terminates `attempt`, which completes it, as a proctor does. */
export async function terminateAttempt(attempt: string): Promise<void> {
  await manage("POST", `/v1/attempts/${attempt}/termination`);
}

/** Erases every attempt of `candidate`, and returns the erasure's identifier. */
export async function eraseCandidate(candidate: string): Promise<string> {
  const erasure = await manage("POST", "/v1/erasures", { candidate });
  return erasure["id"] as string;
}
