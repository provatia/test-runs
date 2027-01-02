/**
 * An operation a staff member starts on a screen: one request at a time, its
 * refusal kept until the next, and a request that creates or acts sent again
 * under the same idempotency key, so that one whose answer was lost is carried
 * out once. A press while a request awaits its answer is left out of a form,
 * which would do the same twice, and waits its turn in a list, where it is of
 * another row. A change is made on what the screen read, and is refused when
 * someone changed it since, which the screen then reads again
 * (`specs/platform/staff-interface/actions` "A colleague's change first"). One
 * whose answer was lost is looked for before the next is sent ("Change found
 * though its answer is lost").
 */
import type { Answer, RequestOptions } from "@provatia/platform-client";
import { ignoreSecondPress } from "@provatia/tokens/presses";
import { useCallback, useEffect, useRef, useState } from "react";

import { endOffer, hush } from "../toast.tsx";
import { isAnswerLost, isUnconfirmed, request, requestFile } from "./api.ts";
import { isMerged, isUntouched } from "./merge-patch.ts";
import type { Refusal } from "./refusal.tsx";

/**
 * The method of an operation's request; a `GET` asks for what is shown once
 * the staff member asks, such as access codes.
 */
type Method = "GET" | "POST" | "PUT" | "PATCH" | "DELETE";

/** A resource as a screen read it, which a change is made on. */
export interface Read {
  /**
   * The resource as the screen shows it, by which a `PATCH` tells what
   * somebody else changed after one whose answer was lost.
   */
  readonly value?: unknown;
  /** The entity tag it was read with. */
  readonly tag: string | undefined;
  /** Reads it again, and resolves once that is answered. */
  readonly renew: () => Promise<void>;
}

type Sent = Pick<
  RequestOptions,
  "body" | "mediaType" | "file" | "timeoutMilliseconds"
> & {
  /**
   * What a `PATCH` changes, a signature or a publication is of, a score is
   * replaced on, rooms or a list are given on, or a deletion takes, as the
   * screen read it: its tag is sent as `If-Match`, and it is read again when
   * someone changed it since.
   */
  readonly changes?: Read;
  /**
   * The idempotency key of a request that may be sent again by another page,
   * which this operation cannot know of.
   */
  readonly key?: string;
  /**
   * What the request does, for one that may ask who the staff member is,
   * which names it.
   */
  readonly act?: string;
  /**
   * Whether each press is a request of its own, since what it does is taken
   * back by others too, as a pause is: one repeated after a lost answer finds
   * it done and does nothing, and one that a colleague took back meanwhile
   * is done again, where the platform would only repeat its first answer.
   */
  readonly isAnew?: boolean;
  /**
   * Reads whether all is still as the staff member was told as they were asked,
   * for a request that the platform does not refuse for what somebody else did
   * since: otherwise it is not sent. One whose answer was lost is sent again
   * unread, since what it did is no one else's.
   */
  readonly isAsTold?: () => Promise<Answer<boolean>>;
};

/** Answers {@link Sent.isAsTold}: whether `isSo` of what `reading` gives. */
export async function isStill<Value>(
  reading: Promise<Answer<Value>>,
  isSo: (now: Value) => boolean,
): Promise<Answer<boolean>> {
  const now = await reading;
  return now.ok ? { ...now, value: isSo(now.value) } : now;
}

/** The answer of a request that was carried out. */
export interface CarriedOut<Value> {
  readonly value: Value;
  /** The entity tag of what a change of the resource changes, if given. */
  readonly tag: string | undefined;
}

export interface Operation {
  /** Whether a request of it awaits its answer. */
  readonly isPending: boolean;
  /** Why the last request did not succeed, if it did not. */
  readonly refusal: Refusal | undefined;
  /**
   * Sends a request and resolves with the value of its answer, or with
   * `undefined` when it is refused, which `refusal` then holds, or when it is
   * left out. Never rejects.
   */
  readonly send: <Value>(
    method: Method,
    path: string,
    sent?: Sent,
  ) => Promise<CarriedOut<Value> | undefined>;
  /** Sends a request as `send` does, and resolves with its refusal too. */
  readonly answerTo: <Value>(
    method: Method,
    path: string,
    sent?: Sent,
  ) => Promise<(Answer<Value> & { readonly ok: true }) | Refusal | undefined>;
  /** Sends a request whose answer is a file, as `answerTo` does. */
  readonly sendForFile: (
    method: "GET" | "POST",
    path: string,
    sent?: Sent,
  ) => Promise<Answer<Blob> | undefined>;
  /**
   * Refuses the fields of the JSON pointers `fields` as the API would, for
   * a value the screen cannot send, such as a context variable without a
   * name; with no field, forgets the last refusal.
   */
  readonly refuse: (...fields: readonly string[]) => void;
  /** Refuses a file the screen found that the browser no longer reads. */
  readonly refuseFile: () => void;
}

/** The idempotency key of a request, with the file it sends, if any. */
interface Keyed {
  readonly content: Blob | undefined;
  readonly key: string;
}

/**
 * The refusal of a file the browser no longer reads: it reads none that was
 * changed or removed on the disk since it was chosen.
 */
function fileChanged(): Refusal {
  return { ok: false, status: 0, problem: undefined, isFileChanged: true };
}

/** The refusal of a request that is not sent, for what somebody else did. */
function overtaken(): Refusal {
  // The second of two presses would send it before that is read.
  ignoreSecondPress();
  return { ok: false, status: 0, problem: undefined, isOvertaken: true };
}

/** A change of which nobody knows whether it was made. */
interface Unanswered {
  /** The entity tag of what the screen showed. */
  readonly shown: string | undefined;
  /** The entity tag it was sent on. */
  readonly sentOn: string | undefined;
  readonly body: unknown;
}

/**
 * The last change of each path whose answer was lost. All operations share
 * them, since several forms of a screen change the same.
 */
const unanswered = new Map<string, Unanswered>();

/**
 * The tag on which to send the change `body` of `path`, of which the screen
 * shows what it read as `changes`, or the answer to it, where it needs no
 * sending. After a change whose answer was lost the resource is read first.
 * It may hold `body` already. Where nothing changed since the lost change was
 * sent, or it holds that one and the rest of what `body` changes is as the
 * screen shows it, `body` is sent on what was read, and otherwise on what the
 * screen shows, so that the platform refuses it for what somebody else changed.
 */
async function lookedFor<Value>(
  path: string,
  changes: Read | undefined,
  body: unknown,
): Promise<Answer<Value> | { readonly tag: string | undefined }> {
  const shown = changes?.tag;
  const before = unanswered.get(path);
  if (before === undefined || before.shown !== shown) {
    return { tag: shown };
  }
  const now = await request<Value>("GET", path);
  if (!now.ok || isMerged(now.value, body)) {
    return now;
  }
  const isOwn =
    now.tag === before.sentOn ||
    (isMerged(now.value, before.body) &&
      isUntouched(body, before.body, changes?.value, now.value));
  return { tag: isOwn ? now.tag : shown };
}

/** The refusal of a request whose fields `fields` are not valid. */
function refusalOf(fields: readonly string[]): Refusal {
  return {
    ok: false,
    status: 422,
    problem: {
      type: "about:blank",
      title: "Unprocessable Content",
      status: 422,
      code: "invalid_request",
      detail: "a field holds no value",
      errors: fields.map((field) => ({ field, detail: "holds no value" })),
    },
  };
}

/** Whether the browser still reads `file`. */
async function isReadable(file: Blob): Promise<boolean> {
  try {
    await file.slice(0, 1).arrayBuffer();
    return true;
  } catch {
    return false;
  }
}

/** The value of `answer`, if the request was carried out. */
function carriedOut<Value>(
  answer: Answer<Value> | undefined,
): CarriedOut<Value> | undefined {
  return answer?.ok === true
    ? { value: answer.value, tag: answer.tag }
    : undefined;
}

/**
 * An operation of the screen that calls this. With `isOfRows`, it is one of
 * the rows of a list: a press of another row while a request awaits its
 * answer is sent once that has come, and a refusal stays until all are
 * answered.
 */
export function useOperation({
  isOfRows = false,
}: { readonly isOfRows?: boolean } = {}): Operation {
  const [isPending, setIsPending] = useState(false);
  const [refusal, setRefusal] = useState<Refusal>();
  useEffect(() => {
    if (refusal !== undefined) {
      hush();
    }
  }, [refusal]);
  /** The requests that await their answer or their turn, each as it is sent. */
  const pending = useRef(new Set<string>());
  const last = useRef<Promise<unknown>>(Promise.resolve());
  const isRefused = useRef(false);
  /** The keys of the requests not known to be carried out, by each. */
  const keyed = useRef(new Map<string, Keyed>());
  /** The requests whose last answer was lost, each as it is sent. */
  const lost = useRef(new Set<string>());

  const carryOut = useCallback(
    async <Value>(
      sent: string,
      send: () => Promise<Answer<Value>>,
    ): Promise<Answer<Value> | undefined> => {
      const { current: requests } = pending;
      if (requests.has(sent) || (requests.size > 0 && !isOfRows)) {
        return undefined;
      }
      if (requests.size === 0) {
        isRefused.current = false;
      }
      requests.add(sent);
      endOffer();
      setIsPending(true);
      const turn = last.current.then(send);
      last.current = turn;
      const answer = await turn;
      requests.delete(sent);
      setIsPending(requests.size > 0);
      if (answer.ok) {
        keyed.current.delete(sent);
      }
      // A staff member who leaves the question who they are has taken back
      // what they pressed, and is told of no refusal.
      const refused = answer.ok || isUnconfirmed(answer) ? undefined : answer;
      if (refused !== undefined || !isRefused.current) {
        setRefusal(refused);
      }
      isRefused.current ||= refused !== undefined;
      return answer;
    },
    [isOfRows],
  );

  /**
   * The idempotency key of the request `sent`, with the file `content`: that
   * of the same request before, while the screen does not know it carried
   * out, whatever was pressed since; and a new one otherwise.
   */
  const keyOf = useCallback((sent: string, content?: Blob): string => {
    const before = keyed.current.get(sent);
    const key =
      before !== undefined && before.content === content
        ? before.key
        : crypto.randomUUID();
    keyed.current.set(sent, { content, key });
    return key;
  }, []);

  const answerTo = useCallback<Operation["answerTo"]>(
    <Value>(
      method: Method,
      path: string,
      sent: Sent = {},
    ): Promise<Answer<Value> | undefined> => {
      const { changes, key, act, isAnew, isAsTold, ...options } = sent;
      const named = JSON.stringify([method, path, sent.body]);
      const content = sent.file?.content;
      return carryOut(named, async () => {
        if (content !== undefined && !(await isReadable(content))) {
          return fileChanged();
        }
        if (isAsTold !== undefined && !lost.current.has(named)) {
          const told = await isAsTold();
          if (!told.ok) {
            return told;
          }
          if (!told.value) {
            await changes?.renew();
            return overtaken();
          }
        }
        const isChange = method === "PATCH";
        const on = isChange
          ? await lookedFor<Value>(path, changes, sent.body)
          : { tag: changes?.tag };
        if ("ok" in on) {
          return on;
        }
        const answer = await request<Value>(
          method,
          path,
          {
            ...options,
            ifMatch: on.tag,
            ...(method === "POST"
              ? {
                  idempotencyKey:
                    key ??
                    (isAnew === true
                      ? crypto.randomUUID()
                      : keyOf(named, content)),
                }
              : {}),
          },
          act,
        );
        const isLost = isAnswerLost(answer);
        lost.current[isLost ? "add" : "delete"](named);
        if (isChange && isLost) {
          unanswered.set(path, {
            shown: changes?.tag,
            sentOn: on.tag,
            body: sent.body,
          });
        }
        if (!answer.ok && (answer.status === 412 || answer.status === 409)) {
          // The refusal says that the screen shows it as it is now, or that it
          // takes no such change any more, and the next is made on that.
          await changes?.renew();
        }
        return answer;
      });
    },
    [carryOut, keyOf],
  );
  const send = useCallback<Operation["send"]>(
    async <Value>(method: Method, path: string, sent?: Sent) =>
      carriedOut(await answerTo<Value>(method, path, sent)),
    [answerTo],
  );
  const sendForFile = useCallback<Operation["sendForFile"]>(
    (method, path, { act, ...sent } = {}) =>
      carryOut(JSON.stringify([method, path, sent.body]), async () =>
        sent.file === undefined || (await isReadable(sent.file.content))
          ? requestFile(method, path, sent, act)
          : fileChanged(),
      ),
    [carryOut],
  );
  const refuse = useCallback((...fields: readonly string[]) => {
    setRefusal(fields.length === 0 ? undefined : refusalOf(fields));
  }, []);
  const refuseFile = useCallback(() => setRefusal(fileChanged()), []);
  return {
    isPending,
    refusal,
    send,
    answerTo,
    sendForFile,
    refuse,
    refuseFile,
  };
}
