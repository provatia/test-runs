/** A list that a screen reads from the API, a page at a time or whole. */
import type { Answer } from "@provatia/platform-client";
import { useMemo, useState } from "react";

import { useKept } from "../navigation/kept.ts";
import { request } from "./api.ts";
import {
  type Loaded,
  type Need,
  type Reader,
  useLoaded,
  useReading,
} from "./loading.ts";
import type { Refusal } from "./refusal.tsx";

/** A page of a list of the API. */
export interface ListPage<Value> {
  readonly data: readonly Value[];
  readonly next_cursor?: string;
}

/** `path` with the query parameter `name` set to `value`. */
export function withParameter(
  path: string,
  name: string,
  value: string,
): string {
  return `${path}${path.includes("?") ? "&" : "?"}${name}=${encodeURIComponent(value)}`;
}

/**
 * Reads every entry of the list `path`, a page after another, each once its
 * cursor is known. `onPage` is given the entries read so far. Answers with
 * them, or with the refusal of a page.
 */
export async function readEvery<Value>(
  path: string,
  {
    signal,
    onPage,
  }: {
    readonly signal?: AbortSignal;
    readonly onPage?: (entries: readonly Value[]) => void;
  } = {},
): Promise<Answer<readonly Value[]>> {
  const entries: Value[] = [];
  let cursor: string | undefined;
  do {
    const answer = await request<ListPage<Value>>(
      "GET",
      cursor === undefined ? path : withParameter(path, "cursor", cursor),
      signal === undefined ? {} : { signal },
    );
    if (!answer.ok) {
      return answer;
    }
    entries.push(...answer.value.data);
    cursor = answer.value.next_cursor;
    onPage?.([...entries]);
  } while (cursor !== undefined);
  return { ok: true, value: entries };
}

/** A list read whole. */
export interface Every<Value> {
  /** The entries of the pages read so far. */
  readonly entries: readonly Value[];
  /** Whether they are the whole list, as it was read last. */
  readonly isRead: boolean;
  /** Why the last page asked for was not read, if it was not. */
  readonly refusal: Refusal | undefined;
  /** Reads the list again, the entries read before staying meanwhile. */
  readonly reload: () => void;
  /** Reads what failed again, which has not failed from then on. */
  readonly retry: () => void;
}

/** A list read a page at a time. */
export interface Pages<Value> {
  /**
   * The entries of the page read last, `undefined` until one is, and once
   * another list is asked for that was refused, or after an empty one.
   */
  readonly rows: readonly Value[] | undefined;
  /**
   * Whether `rows` are of the list asked for before, such as for another
   * search: they stay so that the screen does not jump, and nothing is done
   * with them.
   */
  readonly isOfEarlierList: boolean;
  readonly refusal: Refusal | undefined;
  /** Reads the page again. */
  readonly reload: () => void;
  /** The number of the page `rows` are of, from 1. */
  readonly number: number;
  /** Whether the list has another page than the one shown. */
  readonly hasOthers: boolean;
  /** Shows the page before, when there is one. */
  readonly onPrevious: (() => void) | undefined;
  /** Shows the page after, when there is one. */
  readonly onNext: (() => void) | undefined;
}

/**
 * The rows of a page of a list read whole: as many as the API gives in a page
 * of the others, so that both turn alike.
 */
const PAGE_ROWS = 100;

/** Nothing of a list, the same at each render. */
const NONE: readonly never[] = [];

/**
 * The list `rows`, which was read whole by `reading`, a page at a time from
 * the first of the list called `list`.
 */
export function usePagedRows<Value>(
  list: string,
  rows: readonly Value[] | undefined,
  reading: Pick<Pages<Value>, "refusal" | "reload">,
): Pages<Value> {
  const [turned, turn] = useKept(`page of ${list}`, 0);
  const count = rows?.length ?? 0;
  const last = Math.max(0, Math.ceil(count / PAGE_ROWS) - 1);
  const page = Math.min(turned, last);
  return {
    rows: useMemo(
      () => rows?.slice(page * PAGE_ROWS, (page + 1) * PAGE_ROWS),
      [rows, page],
    ),
    isOfEarlierList: false,
    refusal: reading.refusal,
    reload: reading.reload,
    number: page + 1,
    hasOthers: last > 0,
    onPrevious: page === 0 ? undefined : () => turn(page - 1),
    onNext: page === last ? undefined : () => turn(page + 1),
  };
}

/**
 * The list `path`, a page at a time from its first; none while it is
 * `undefined`. The API gives a cursor to the next page alone, so those of the
 * pages before are kept.
 */
export function usePages<Value>(
  path: string | undefined,
  need: Need = {},
): Pages<Value> & Pick<Loaded<Value>, "renew" | "retry"> {
  // The cursor of each page after the first, up to the one shown.
  const [cursors, turn] = useKept<readonly string[]>(
    `cursors of ${path ?? "no list"}`,
    NONE,
  );
  const cursor = cursors.at(-1);
  const page = useLoaded<ListPage<Value>>(
    cursor === undefined || path === undefined
      ? path
      : withParameter(path, "cursor", cursor),
    need,
  );
  const next = page.value?.next_cursor;
  // The page before is shown with its own number until the one asked for is
  // read, and leads to none meanwhile; one refused leads back.
  const [read, setRead] = useState({ path, number: 1 });
  const number = cursors.length + 1;
  if (!page.isEarlier && (read.path !== path || read.number !== number)) {
    setRead({ path, number });
  }
  const rows = page.value?.data;
  const isOfEarlierList = page.isEarlier && read.path !== path;
  return {
    // That another list is empty says nothing of this one.
    rows:
      isOfEarlierList && (page.refusal !== undefined || rows?.length === 0)
        ? undefined
        : rows,
    isOfEarlierList,
    refusal: page.refusal,
    reload: page.reload,
    renew: page.renew,
    retry: page.retry,
    number: page.isEarlier ? read.number : number,
    hasOthers: cursors.length > 0 || next !== undefined,
    onPrevious:
      cursors.length === 0 || (page.isEarlier && page.refusal === undefined)
        ? undefined
        : () => turn(cursors.slice(0, -1)),
    onNext:
      next === undefined || page.isEarlier
        ? undefined
        : () => turn([...cursors, next]),
  };
}

/** Reads the list `path`, whose entries read before stay until it has more. */
const readList = <Value>(
  path: string,
  signal: AbortSignal,
  onPart: Parameters<Reader<readonly Value[]>>[2],
) =>
  readEvery<Value>(path, {
    signal,
    onPage: (entries) => {
      onPart((earlier = []) =>
        entries.length < earlier.length ? earlier : entries,
      );
    },
  });

/**
 * Every entry of the list `path`, as they are read; none while it is
 * `undefined`.
 */
export function useEvery<Value>(
  path: string | undefined,
  need?: Need,
): Every<Value> {
  const { value, isEarlier, refusal, reload, retry } = useReading<
    readonly Value[]
  >(path, readList, need);
  return {
    entries: value ?? NONE,
    isRead: value !== undefined && !isEarlier,
    refusal,
    reload,
    retry,
  };
}
