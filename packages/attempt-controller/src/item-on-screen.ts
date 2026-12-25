import type {
  FileId,
  ItemView,
  Problem,
  QtiValue,
  ResponseConstraint,
  ResponseId,
} from "@provatia/kernel-client";

import {
  fileData,
  fileIdentifier,
  fileReference,
  withFileData,
} from "./file-response.js";
import type { HeldSave } from "./save-store.js";
import type { Snapshot } from "./snapshot.js";

/** What a snapshot shows of an item while none is on screen. */
export const NO_ITEM = {
  item: undefined,
  responses: {},
  states: {},
  comment: undefined,
  brokenConstraints: {},
} satisfies Partial<Snapshot>;

/** The responses and states a snapshot shows of an item just retrieved. */
interface PresentedItem {
  readonly responses: Readonly<Record<ResponseId, QtiValue>>;
  readonly states: Readonly<Record<ResponseId, string>>;
  /** The files the responses refer to without their bytes. */
  readonly missing: ReadonlyMap<ResponseId, FileId>;
}

/**
 * What to show of `view`: the responses and states the kernel recorded, with
 * those of `unsettled`, the saves it has not answered, over them. A file
 * takes its bytes from `shown`, the responses on screen until now, as the
 * kernel never changes a file.
 */
export function presented(
  view: ItemView,
  unsettled: readonly HeldSave[],
  shown: Snapshot["responses"],
): PresentedItem {
  const responses = { ...view.responses };
  const states: Record<ResponseId, string> = {};
  for (const interaction of view.portable_custom_interactions) {
    if (interaction.state !== undefined) {
      states[interaction.response_identifier as ResponseId] = interaction.state;
    }
  }
  for (const save of unsettled) {
    if (save.item === view.item) {
      responses[save.response] = save.value;
      if (save.state !== undefined) {
        states[save.response] = save.state;
      }
    }
  }
  const held = new Map(
    Object.values(shown).map((value) => [
      fileIdentifier(value),
      fileData(value),
    ]),
  );
  const missing = new Map<ResponseId, FileId>();
  for (const [response, value] of Object.entries(responses) as [
    ResponseId,
    QtiValue,
  ][]) {
    const file = fileReference(value);
    const data = file === undefined ? undefined : held.get(file);
    if (data !== undefined) {
      responses[response] = withFileData(value, data);
    } else if (file !== undefined) {
      missing.set(response, file);
    }
  }
  return { responses, states, missing };
}

/**
 * The constraints of their interactions that the responses `problem`
 * refuses break, by response identifier: those its `errors` name, each by
 * a JSON pointer to the response among the item's `responses`, whose last
 * token is the response's identifier, escaped as RFC 6901 escapes it.
 */
export function brokenConstraints(
  problem: Problem,
): Record<ResponseId, readonly ResponseConstraint[]> {
  // A map, as a response may be named `constructor`.
  const broken = new Map<ResponseId, ResponseConstraint[]>();
  for (const entry of problem.errors ?? []) {
    if (!("pointer" in entry) || entry.constraint === undefined) {
      continue;
    }
    const token = /^\/responses\/([^/]+)$/.exec(entry.pointer)?.[1];
    if (token !== undefined) {
      const response = token
        .replaceAll("~1", "/")
        .replaceAll("~0", "~") as ResponseId;
      broken.set(response, [...(broken.get(response) ?? []), entry.constraint]);
    }
  }
  return Object.fromEntries(broken);
}

/** The plays a media interaction's response counts: 0 while it is NULL. */
export function playsOf(value: QtiValue | undefined): number {
  const plays = value !== undefined && "base" in value ? value.base : null;
  return typeof plays?.["integer"] === "number" ? plays["integer"] : 0;
}
