/**
 * The content objects of the item bank that an assembly names by their
 * identifiers: their titles and latest versions, read as they are needed.
 */
import type {
  ItemsOfQuestionSet,
  ListedContent,
} from "@provatia/platform-client";
import { useCallback, useEffect, useRef, useState } from "react";

import { request } from "../../../api/api.ts";
import { listed, runsOf } from "../listed.ts";
import type { PlacedSet } from "./draft.ts";

/** The content objects read, by identifier. */
export type Contents = ReadonlyMap<string, ListedContent>;

/**
 * The content objects of `ids`, as far as they are read, with those `known`
 * before, and the means to add those a list has shown, which need no request
 * of their own either.
 */
export function useContents(
  ids: readonly string[],
  known: readonly ListedContent[],
): {
  readonly contents: Contents;
  readonly add: (found: readonly ListedContent[]) => void;
} {
  const [contents, setContents] = useState<Contents>(
    () => new Map(known.map((content) => [content.id, content])),
  );
  const asked = useRef(new Set<string>());
  const reading = useRef<AbortController>(undefined);

  const add = useCallback((found: readonly ListedContent[]) => {
    for (const { id } of found) {
      asked.current.add(id);
    }
    setContents(
      (before) =>
        new Map([
          ...before,
          ...found.map((content) => [content.id, content] as const),
        ]),
    );
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    const sent = asked.current;
    reading.current = controller;
    return () => {
      controller.abort();
      // What was asked for and not read is asked for again.
      sent.clear();
    };
  }, []);

  useEffect(() => {
    const signal = reading.current?.signal;
    if (signal === undefined) {
      return;
    }
    const held = new Set(known.map(({ id }) => id));
    const missing = [...new Set(ids)].filter(
      (id) => !held.has(id) && !asked.current.has(id),
    );
    for (const id of missing) {
      asked.current.add(id);
    }
    const read = async (run: readonly string[]) => {
      const answer = await listed(run, signal);
      // An item that is not read is shown by its identifier, and the API
      // refuses one the item bank lacks.
      if (answer.ok && !signal.aborted) {
        add(answer.value.data);
      }
    };
    for (const run of runsOf(missing)) {
      // request never rejects, so neither does read.
      void read(run);
    }
  }, [ids, known, add]);

  return { contents, add };
}

/** The path of the items of `set`: of the version it names, or the latest. */
export function itemsPath({ id, version }: PlacedSet): string {
  const query = version === undefined ? "" : `?version=${String(version)}`;
  return `/v1/question-sets/${id}/items${query}`;
}

/**
 * The items of each of the question sets `sets` that is read, by the path of
 * them, so that a test counts them as its own; `onRead` is given them.
 */
export function useItemsOfSets(
  sets: readonly PlacedSet[],
  onRead: (items: readonly ListedContent[]) => void,
): ReadonlyMap<string, readonly string[]> {
  const [read, setRead] = useState<ReadonlyMap<string, readonly string[]>>(
    () => new Map(),
  );
  const joined = sets.map(itemsPath).join(" ");
  useEffect(() => {
    const controller = new AbortController();
    for (const path of joined.split(" ").filter(Boolean)) {
      // request never rejects. A set that is not read shows why itself.
      void request<ItemsOfQuestionSet>("GET", path, {
        signal: controller.signal,
      }).then((answer) => {
        if (answer.ok && !controller.signal.aborted) {
          const { items } = answer.value;
          onRead(items);
          setRead(
            (before) =>
              new Map([...before, [path, items.map((item) => item.id)]]),
          );
        }
      });
    }
    return () => {
      controller.abort();
    };
  }, [joined, onRead]);
  return read;
}
