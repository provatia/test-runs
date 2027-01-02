/**
 * What a screen reads from the API: the answer to a `GET`, read again on
 * request, such as after an operation that changes it.
 */
import { type Answer, whenShownAfter } from "@provatia/platform-client";
import { useCallback, useEffect, useRef, useState } from "react";

import { request } from "./api.ts";
import type { Read } from "./operation.ts";
import { useRead } from "./reads.tsx";
import type { Refusal } from "./refusal.tsx";

/**
 * How long something that is read again and again may go without an answer
 * before what was read last is said to be out of date, in milliseconds: the
 * answer is still awaited then. Chosen, not measured.
 */
export const SILENT_AFTER_MILLISECONDS = 8_000;

/** The refusal of what is not answered. */
export const NO_ANSWER: Refusal = { ok: false, status: 0, problem: undefined };

/** How a screen needs what it reads. */
export interface Need {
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

/** What a screen has read of a path. */
export interface Loaded<Value> {
  /**
   * The value read last, `undefined` until one is: while another path is
   * read, such as the next page of a list, the earlier value stays.
   */
  readonly value: Value | undefined;
  /**
   * Whether `value` is of another path than the one asked for, or is not whole
   * yet.
   */
  readonly isEarlier: boolean;
  /**
   * The entity tag `value` was read with, which a change of it sends, as
   * `Sent`'s `changes` does.
   */
  readonly tag: string | undefined;
  /** Why the last read of the path asked for did not succeed, if so. */
  readonly refusal: Refusal | undefined;
  /** Reads it again. */
  readonly reload: () => void;
  /** Reads it again, and resolves once that is answered. */
  readonly renew: () => Promise<void>;
  /**
   * Reads what failed again, which has not failed from then on; of what is
   * followed, `refusal` stays until an answer has come.
   */
  readonly retry: () => void;
}

/**
 * Reads a path until `signal` is aborted. It answers every failure, an abort
 * included, as a refusal, so that its promise never rejects, and may give
 * `onPart` what it has meanwhile, over what was read before.
 */
export type Reader<Value> = (
  path: string,
  signal: AbortSignal,
  onPart: (partOver: (earlier: Value | undefined) => Value) => void,
) => Promise<Answer<Value>>;

/**
 * What `reader`, which stays the same function, reads of `path` when the
 * screen shows and on `reload`; none while `path` is `undefined`.
 */
export function useReading<Value>(
  path: string | undefined,
  reader: Reader<Value>,
  { isAside = false, followedAfter }: Need = {},
): Loaded<Value> {
  const [read, setRead] = useState<{
    readonly value?: Value;
    readonly tag?: string | undefined;
    /** The path `value` is of, once it was read whole. */
    readonly path?: string;
    /** Why a path was not read, until it is read again. */
    readonly refused?:
      { readonly path: string; readonly refusal: Refusal } | undefined;
    /** Whether it is read again on request, with `refused` still said. */
    readonly isAgain?: boolean;
  }>({});
  const refusal =
    read.refused?.path === path ? read.refused?.refusal : undefined;
  const [readings, setReadings] = useState(0);
  /** Who waits for the next answer. */
  const awaited = useRef<(() => void)[]>([]);
  const reload = useCallback(() => setReadings((count) => count + 1), []);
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
    let isLate = false;
    const silence =
      followedAfter === undefined
        ? undefined
        : setTimeout(() => {
            isLate = true;
            setRead((earlier) =>
              earlier.path === path && earlier.refused === undefined
                ? { ...earlier, refused: { path, refusal: NO_ANSWER } }
                : earlier,
            );
          }, SILENT_AFTER_MILLISECONDS);
    void reader(path, reading.signal, (partOver) => {
      if (!reading.signal.aborted) {
        setRead((earlier) =>
          earlier.path === undefined
            ? { ...earlier, value: partOver(earlier.value) }
            : earlier,
        );
      }
    }).then((answer) => {
      clearTimeout(silence);
      if (!reading.signal.aborted) {
        setRead((earlier) =>
          answer.ok
            ? {
                value: answer.value,
                tag: answer.tag,
                path,
                // Were each late answer to end it, what is said would change
                // with each reading.
                refused:
                  isLate && earlier.path === path ? earlier.refused : undefined,
              }
            : {
                ...earlier,
                refused: { path, refusal: answer },
                isAgain: false,
              },
        );
        for (const resolve of awaited.current.splice(0)) {
          resolve();
        }
        if (followedAfter !== undefined) {
          callOff = whenShownAfter(followedAfter, reload);
        }
      }
    });
    return () => {
      reading.abort();
      clearTimeout(silence);
      callOff?.();
    };
  }, [path, reader, readings, followedAfter, reload]);
  const retry = useCallback(() => {
    setRead((earlier) =>
      followedAfter !== undefined && earlier.path === path
        ? { ...earlier, isAgain: true }
        : { ...earlier, refused: undefined },
    );
    reload();
  }, [path, followedAfter, reload]);
  useRead(
    !isAside &&
      path !== undefined &&
      (read.path === path ? read.isAgain === true : refusal === undefined),
    isAside ? undefined : refusal,
    retry,
  );
  return {
    value: read.value,
    isEarlier: read.value !== undefined && read.path !== path,
    tag: read.tag,
    refusal,
    reload,
    renew,
    retry,
  };
}

/** Reads the JSON value of `path`. */
function readValue<Value>(path: string, signal: AbortSignal) {
  return request<Value>("GET", path, { signal });
}

/** The value of `GET path`, as `useReading` reads it. */
export function useLoaded<Value>(
  path: string | undefined,
  need?: Need,
): Loaded<Value> {
  return useReading<Value>(path, readValue, need);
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
  const value = changed?.value ?? loaded.value;
  return {
    value,
    read: {
      value,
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
