/**
 * What the screen shown waits for, and what it did not get: each read of it
 * is counted here, so that every screen says the same way that something is
 * still on its way, and offers to try again what failed. What a read was
 * refused for is said where the screen shows it.
 */
import {
  type ReactNode,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";

import { Button, type ButtonVariant } from "../components/index.ts";
import { focusHeading } from "../heading.ts";
import { useStrings } from "../locales/localization.tsx";
import { type Refusal, RefusalNotice } from "./refusal.tsx";

/**
 * How long a read takes before it is said: 1 second, up to which a wait
 * needs no word (Jakob Nielsen, *Usability Engineering*, 1993, chapter 5).
 */
const DELAY_MILLISECONDS = 1000;

/** The reads of the screens shown, by what each is called here. */
interface Reads {
  /** Those whose answer is awaited. */
  readonly awaited: ReadonlySet<string>;
  /** What sends each again that failed. */
  readonly failed: ReadonlyMap<string, () => void>;
}

/** The reads as they are now, replaced by each change. */
let reads: Reads = { awaited: new Set(), failed: new Map() };

/** Who is told of a change. */
const listeners = new Set<() => void>();

/** Puts the read `id` where it is now, and tells who listens. */
function place(id: string, isAwaited: boolean, retry?: () => void): void {
  const awaited = new Set(reads.awaited);
  const failed = new Map(reads.failed);
  awaited.delete(id);
  failed.delete(id);
  if (isAwaited) {
    awaited.add(id);
  }
  if (retry !== undefined) {
    failed.set(id, retry);
  }
  reads = { awaited, failed };
  for (const listener of listeners) {
    listener();
  }
}

/** Calls `listener` at each change; returns its removal. */
function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** Whether sending a request again may give what `refusal` refused. */
function mayPass(refusal: Refusal): boolean {
  return refusal.problem === undefined || refusal.status >= 500;
}

/**
 * Counts a read of the screen that calls this: whether its first answer is
 * awaited, and, once it was refused with `refusal`, what sends it again.
 */
export function useRead(
  isAwaited: boolean,
  refusal?: Refusal,
  retry?: () => void,
): void {
  const id = useId();
  const again = refusal !== undefined && mayPass(refusal) ? retry : undefined;
  useEffect(() => {
    place(id, isAwaited, again);
    return () => place(id, false);
  }, [id, isAwaited, again]);
}

/** Says `text` once `isAwaited` has held for a while, to a screen reader too. */
export function Fetching({
  isAwaited,
  text,
}: {
  readonly isAwaited: boolean;
  readonly text: string;
}): ReactNode {
  const [isLong, setIsLong] = useState(false);
  useEffect(() => {
    if (!isAwaited) {
      return undefined;
    }
    const timer = setTimeout(() => setIsLong(true), DELAY_MILLISECONDS);
    return () => {
      clearTimeout(timer);
      setIsLong(false);
    };
  }, [isAwaited]);
  return (
    <p className="staff-fetching" role="status">
      {isAwaited && isLong ? text : null}
    </p>
  );
}

/**
 * The button that reads a part again, which stands in its place once it is
 * read, and which it hands the focus to then.
 */
export function RetryInPlace({
  onPress,
  ...look
}: {
  readonly onPress: () => void;
  /** Its accessible name where it stands beside others. */
  readonly label?: string;
  readonly variant?: ButtonVariant;
}): ReactNode {
  const strings = useStrings();
  const own = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const { current: shown } = own;
    return () => {
      if (shown?.contains(document.activeElement) !== true) {
        return;
      }
      // What says that it is awaited stands before it, or has gone already;
      // what was read comes next, or why it will not be.
      const { parentElement: place, previousElementSibling: before } = shown;
      queueMicrotask(() => {
        const read =
          before === null
            ? place?.firstElementChild
            : before.nextElementSibling;
        if (
          read instanceof HTMLElement &&
          document.activeElement === document.body
        ) {
          if (read.tabIndex < 0) {
            // It is no control, and takes the focus from a script alone.
            read.tabIndex = -1;
          }
          read.focus({ preventScroll: true });
        }
      });
    };
  }, []);
  return (
    <div ref={own} data-stays-open="">
      <Button {...look} onPress={onPress}>
        {strings.retry}
      </Button>
    </div>
  );
}

/**
 * What a part of a screen waits for where it would stand, such as a question
 * of a result: the same words, and why it failed with the same button, which
 * stays while it is read again.
 */
export function ReadInPlace({
  isAwaited,
  refusal,
  onRetry,
}: {
  readonly isAwaited: boolean;
  readonly refusal: Refusal | undefined;
  readonly onRetry: () => void;
}): ReactNode {
  const strings = useStrings();
  const [isAgain, setIsAgain] = useState(false);
  if (isAgain && !isAwaited) {
    setIsAgain(false);
  }
  return (
    <>
      <Fetching isAwaited={isAwaited} text={strings.fetching} />
      <RefusalNotice refusal={refusal} />
      {(refusal === undefined ? isAgain : mayPass(refusal)) ? (
        <RetryInPlace
          onPress={() => {
            setIsAgain(true);
            onRetry();
          }}
        />
      ) : null}
    </>
  );
}

/** A part of the interface whose code is awaited. */
export function AwaitedPart(): ReactNode {
  useRead(true);
  return null;
}

/** What the screen shown waits for, and the button that tries again. */
export function ReadsOfScreen(): ReactNode {
  const strings = useStrings();
  const { awaited, failed } = useSyncExternalStore(subscribe, () => reads);
  return (
    <>
      <Fetching isAwaited={awaited.size > 0} text={strings.fetching} />
      {failed.size === 0 ? null : (
        <div>
          <Button
            onPress={() => {
              for (const retry of failed.values()) {
                retry();
              }
              // The button goes, and the focus with it.
              focusHeading();
            }}
          >
            {strings.retry}
          </Button>
        </div>
      )}
    </>
  );
}
