/**
 * What a screen reads from the API: the answer to a `GET`, read again on
 * request, such as after an operation that changes it, and a list read a
 * page at a time or whole.
 */
import { type Answer, whenShownAfter } from "@provatia/platform-client";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { request } from "./api.ts";
import type { Read } from "./operation.ts";
import { useRead } from "./reads.tsx";
import type { Refusal } from "./refusal.tsx";

/** How a screen needs what it reads. */
interface Need {
  /**
   * Whether the screen does without it, and says neither that it is awaited
   * nor that it failed, or says it where it would stand.
   */
  readonly isAside?: boolean;
  /**
   * After how many milliseconds it is read again, while the page is shown,
   * for a screen that follows what others do.
   */
  readonly followedAfter?: number;
}

/** Calls `reload` as `followedAfter` says; returns what calls it off. */
function follow(
  followedAfter: number | undefined,
  reload: () => void,
): (() => void) | undefined {
  return followedAfter === undefined
    ? undefined
    : whenShownAfter(followedAfter, reload);
}

/** What a screen has read of a path. */
export interface Loaded<Value> {
  /**
   * The value read last, `undefined` until one is: while another path is
   * read, such as the next page of a list, the earlier value stays.
   */
  readonly value: Value | undefined;
  /** Whether `value` is of another path than the one asked for. */
  readonly isEarlier: boolean;
  /**
   * The entity tag `value` was read with, which a change of it sends, as
   * `Sent`'s `changes` does.
   */
  readonly tag: string | undefined;
  /** Why the last read did not succeed, if it did not. */
  readonly refusal: Refusal | undefined;
  /** Reads it again. */
  readonly reload: () => void;
  /** Reads it again, and resolves once that is answered. */
  readonly renew: () => Promise<void>;
  /** Reads what failed again, which has not failed from then on. */
  readonly retry: () => void;
}

/** A page of a list of the API. */
interface Page<Value> {
  readonly data: readonly Value[];
  readonly next_cursor?: string;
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

/**
 * The list `rows`, which was read whole by `reading`, a page at a time from
 * the first of the list called `list`.
 */
export function usePagedRows<Value>(
  list: string,
  rows: readonly Value[] | undefined,
  reading: Pick<Pages<Value>, "refusal" | "reload">,
): Pages<Value> {
  const [shown, setShown] = useState({ list, page: 0 });
  const count = rows?.length ?? 0;
  const last = Math.max(0, Math.ceil(count / PAGE_ROWS) - 1);
  const page = shown.list === list ? Math.min(shown.page, last) : 0;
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
    onPrevious:
      page === 0
        ? undefined
        : () => {
            setShown({ list, page: page - 1 });
          },
    onNext:
      page === last
        ? undefined
        : () => {
            setShown({ list, page: page + 1 });
          },
  };
}

/**
 * The value of `GET path`, read when the screen shows and on `reload`; none
 * while `path` is `undefined`.
 */
export function useLoaded<Value>(
  path: string | undefined,
  { isAside = false, followedAfter }: Need = {},
): Loaded<Value> {
  const [read, setRead] = useState<{
    readonly value?: Value;
    readonly tag?: string | undefined;
    /** The path `value` is of. */
    readonly path?: string;
    readonly refusal?: Refusal | undefined;
  }>({});
  const [readings, setReadings] = useState(0);
  /** Who waits for the next answer. */
  const awaited = useRef<(() => void)[]>([]);
  const reload = useCallback(() => {
    setReadings((count) => count + 1);
  }, []);
  const renew = useCallback(
    () =>
      new Promise<void>((resolve) => {
        awaited.current.push(resolve);
        reload();
      }),
    [reload],
  );
  useEffect(() => {
    if (path === undefined) {
      return undefined;
    }
    const reading = new AbortController();
    let callOff: (() => void) | undefined;
    // request answers every failure, an abort included, as a refusal, so
    // its promise never rejects.
    void request<Value>("GET", path, { signal: reading.signal }).then(
      (answer) => {
        if (!reading.signal.aborted) {
          setRead((earlier) =>
            answer.ok
              ? { value: answer.value, tag: answer.tag, path }
              : { ...earlier, refusal: answer },
          );
          for (const resolve of awaited.current.splice(0)) {
            resolve();
          }
          callOff = follow(followedAfter, reload);
        }
      },
    );
    return () => {
      reading.abort();
      callOff?.();
    };
  }, [path, readings, followedAfter, reload]);
  const retry = useCallback(() => {
    setRead((earlier) => ({ ...earlier, refusal: undefined }));
    reload();
  }, [reload]);
  useRead(
    !isAside &&
      path !== undefined &&
      read.path !== path &&
      read.refusal === undefined,
    isAside ? undefined : read.refusal,
    retry,
  );
  return {
    value: read.value,
    isEarlier: read.value !== undefined && read.path !== path,
    tag: read.tag,
    refusal: read.refusal,
    reload,
    renew,
    retry,
  };
}

/** What a screen read of a resource it changes, with its changes since. */
export interface Changing<Value> {
  /** The resource as the last change answered, or as it was read. */
  readonly value: Value | undefined;
  /** What a change of it is made on. */
  readonly read: Read;
  /**
   * Takes `value`, which a request that changed it answered with, and
   * `tag`, when the answer gave one, as that of a `PATCH` does.
   */
  readonly onChanged: (value: Value, tag?: string) => void;
}

/**
 * The resource `loaded` read, as the changes of the screen answer it since;
 * read again, its earlier changes are forgotten.
 */
export function useChanging<Value>(loaded: Loaded<Value>): Changing<Value> {
  const [changed, setChanged] = useState<{
    readonly value: Value;
    readonly tag: string | undefined;
  }>();
  const { renew } = loaded;
  return {
    value: changed?.value ?? loaded.value,
    read: {
      tag: changed?.tag ?? loaded.tag,
      renew: useCallback(() => {
        setChanged(undefined);
        return renew();
      }, [renew]),
    },
    onChanged: useCallback(
      (value: Value, tag?: string) => {
        setChanged((earlier) => ({
          value,
          tag: tag ?? earlier?.tag ?? loaded.tag,
        }));
      },
      [loaded.tag],
    ),
  };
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
 * The list `path`, a page at a time from its first; none while it is
 * `undefined`. The API gives a cursor to the next page alone, so those of the
 * pages before are kept.
 */
export function usePages<Value>(
  path: string | undefined,
  need: Need = {},
): Pages<Value> & Pick<Loaded<Value>, "retry"> {
  const [shown, setShown] = useState<{
    readonly path: string | undefined;
    /** The cursor of each page after the first, up to the one shown. */
    readonly cursors: readonly string[];
  }>({ path, cursors: [] });
  const cursors = shown.path === path ? shown.cursors : [];
  const cursor = cursors.at(-1);
  const page = useLoaded<Page<Value>>(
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
    retry: page.retry,
    number: page.isEarlier ? read.number : number,
    hasOthers: cursors.length > 0 || next !== undefined,
    onPrevious:
      cursors.length === 0 || (page.isEarlier && page.refusal === undefined)
        ? undefined
        : () => {
            setShown({ path, cursors: cursors.slice(0, -1) });
          },
    onNext:
      next === undefined || page.isEarlier
        ? undefined
        : () => {
            setShown({ path, cursors: [...cursors, next] });
          },
  };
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
    const answer = await request<Page<Value>>(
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

/**
 * Every entry of the list `path`, as they are read; none while it is
 * `undefined`. Those of a path read before stay until all of the new one are
 * read.
 */
export function useEvery<Value>(
  path: string | undefined,
  { isAside = false, followedAfter }: Need = {},
): Every<Value> {
  const [read, setRead] = useState<Omit<Every<Value>, "reload" | "retry">>({
    entries: [],
    isRead: false,
    refusal: undefined,
  });
  const [readings, setReadings] = useState(0);
  const reload = useCallback(() => {
    setReadings((count) => count + 1);
  }, []);
  useEffect(() => {
    if (path === undefined) {
      return undefined;
    }
    const reading = new AbortController();
    let callOff: (() => void) | undefined;
    // request never rejects, so neither does readEvery; what was read is
    // shown when a later page is refused.
    void readEvery<Value>(path, {
      signal: reading.signal,
      onPage: (entries) => {
        if (!reading.signal.aborted) {
          setRead((earlier) =>
            earlier.isRead || entries.length < earlier.entries.length
              ? earlier
              : { ...earlier, entries },
          );
        }
      },
    }).then((answer) => {
      if (!reading.signal.aborted) {
        setRead((earlier) => ({
          entries: answer.ok ? answer.value : earlier.entries,
          isRead: answer.ok || earlier.isRead,
          refusal: answer.ok ? undefined : answer,
        }));
        callOff = follow(followedAfter, reload);
      }
    });
    return () => {
      reading.abort();
      callOff?.();
    };
  }, [path, readings, followedAfter, reload]);
  const retry = useCallback(() => {
    setRead((earlier) => ({ ...earlier, refusal: undefined }));
    reload();
  }, [reload]);
  useRead(
    !isAside &&
      path !== undefined &&
      !read.isRead &&
      read.refusal === undefined,
    isAside ? undefined : read.refusal,
    retry,
  );
  return { ...read, reload, retry };
}
