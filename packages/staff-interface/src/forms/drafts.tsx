/** The state of a form as a draft: kept, saved, and taken up again. */
import {
  type Dispatch,
  Fragment,
  type ReactNode,
  type SetStateAction,
  useCallback,
  useEffect,
  useState,
} from "react";

import { isSame } from "../api/merge-patch.ts";
import type { Operation } from "../api/operation.ts";
import type { Refusal } from "../api/refusal.tsx";
import { Button, Notice } from "../components/index.ts";
import { focusHeading } from "../heading.ts";
import { useStrings } from "../locales/localization.tsx";
import {
  followDraft,
  isShared,
  type SaveRequest,
  useDrafts,
} from "./draft-store.tsx";
import { type Entered, followed } from "./form.tsx";

/**
 * A state of a screen that is kept under `key` while it is another than the
 * `initial` the screen started with: the one kept when the screen was left,
 * or `initial`, what changes it, and what discards it. One that all tabs share
 * is changed as the others left it, and shown as they change it.
 */
export function useDraft<Value>(
  key: string,
  initial: Value,
): readonly [Value, Dispatch<SetStateAction<Value>>, () => void] {
  const drafts = useDrafts();
  const [first] = useState(initial);
  const read = useCallback(
    () => (drafts.read(key) as Value | undefined) ?? first,
    [drafts, key, first],
  );
  const [draft, show] = useState(read);
  const discard = useCallback(() => drafts.discard(key), [drafts, key]);
  const keep = useCallback(
    (value: Value) => {
      if (value === first) {
        discard();
      } else {
        drafts.keep(key, value);
      }
    },
    [drafts, key, first, discard],
  );
  useEffect(() => keep(draft), [keep, draft]);
  useEffect(
    () => (isShared(key) ? followDraft(key, () => show(read())) : undefined),
    [key, read],
  );
  const changeShared = useCallback(
    (change: SetStateAction<Value>) => {
      const changed = change instanceof Function ? change(read()) : change;
      // Before another change, of this tab or of another, begins from it.
      keep(changed);
      show(changed);
    },
    [read, keep],
  );
  return [draft, isShared(key) ? changeShared : show, discard];
}

/** What is entered over a value that the resource holds, kept as a draft. */
interface EnteredDraft<Value> {
  readonly entered: Value;
  readonly change: (change: (before: Value) => Value) => void;
  /** The JSON pointers of what was changed there meanwhile too. */
  readonly changed: readonly string[];
  /** Whether it was entered before the screen was left, and not saved. */
  readonly isRestored: boolean;
  /** Shows what the resource holds in its place. */
  readonly startOver: () => void;
  /** Keeps it no longer, once saved: it is shown until that is read. */
  readonly discard: () => void;
}

/**
 * What is entered over `held`, a value as the resource holds it, which it
 * follows as {@link followed} has it, kept under `key` as {@link useDraft}
 * keeps a draft.
 */
export function useEnteredDraft<Value>(
  key: string,
  held: Value,
): EnteredDraft<Value> {
  const [kept, keep, discard] = useDraft<Entered<Value> | undefined>(
    key,
    undefined,
  );
  const [isRestored, setIsRestored] = useState(kept !== undefined);
  const untouched: Entered<Value> = { held, value: held, changed: [] };
  /** `entered`, or nothing where it is what the resource holds. */
  const unlessHeld = (entered: Entered<Value>) =>
    isSame(entered.value, held) ? undefined : entered;
  const { value, changed } = followed(kept ?? untouched, held);
  if (kept !== undefined && !isSame(kept.held, held)) {
    keep(unlessHeld({ held, value, changed }));
  }
  return {
    entered: value,
    change: (change) => {
      keep((before = untouched) =>
        unlessHeld({ ...before, value: change(before.value) }),
      );
    },
    changed,
    isRestored,
    startOver: () => {
      setIsRestored(false);
      keep(undefined);
    },
    discard: () => {
      setIsRestored(false);
      discard();
    },
  };
}

/** A draft whose fields take no entry while it is sent. */
interface SentDraft<Value> {
  readonly draft: Value;
  readonly setDraft: Dispatch<SetStateAction<Value>>;
  /**
   * Whether it is being saved, also by a screen that was left since. Its
   * fields are `inert` meanwhile, since what was entered would not be saved.
   */
  readonly isSaving: boolean;
  /**
   * Saves it with `send`, unless that is under way, and discards it once that
   * resolves with whether it was saved, which never rejects.
   */
  readonly save: (send: () => Promise<boolean>) => void;
}

/** A draft kept under `key`, as {@link useDraft} keeps it, until it is saved. */
export function useSentDraft<Value>(
  key: string,
  initial: Value,
): SentDraft<Value> {
  const drafts = useDrafts();
  const { savings } = drafts;
  const [draft, setDraft, discard] = useDraft(key, initial);
  const [isSaving, setIsSaving] = useState(() => savings.has(key));
  useEffect(() => {
    void savings.get(key)?.then(() => {
      // The screen that was left may have made it a change.
      setDraft((held) => (drafts.read(key) as Value | undefined) ?? held);
      setIsSaving(false);
    });
  }, [drafts, savings, key, setDraft]);
  const save: SentDraft<Value>["save"] = (send) => {
    if (savings.has(key)) {
      return;
    }
    setIsSaving(true);
    savings.set(
      key,
      send().then((isSaved) => {
        if (isSaved) {
          discard();
        }
        savings.delete(key);
        setIsSaving(false);
      }),
    );
  };
  return { draft, setDraft, isSaving, save };
}

/** How a draft is saved. */
interface Saving<Value, Stored> {
  /**
   * What the draft `draft`, which is whole, is saved with: a `POST`, or, with
   * `isPatch`, a `PATCH` of what it changes, on the resource as it then is.
   */
  readonly requestOf: (
    draft: Value,
  ) => SaveRequest & { readonly isPatch?: boolean };
  /**
   * `draft` as a change of `stored`, which an earlier saving of it made, or
   * `undefined` where that takes no change: the draft then stays as it is.
   */
  readonly asChangeOf: (draft: Value, stored: Stored) => Value | undefined;
}

/** Shows what was stored of a draft. */
type OnSaved<Value, Stored> = (
  stored: Stored,
  draft: Value,
  isEarlier: boolean,
) => Promise<void> | void;

/** A draft that is saved whole, by {@link useSavedDraft}. */
interface SavedDraft<Value, Stored> extends Omit<SentDraft<Value>, "save"> {
  /**
   * Saves it, unless that is under way, and discards it once `onSaved` has
   * shown what the API stored of the draft given with it, which never
   * rejects. The operation shows a refusal. `isEarlier` says that what was
   * stored is of an earlier saving, without what was entered since.
   */
  readonly save: (onSaved: OnSaved<Value, Stored>) => void;
}

/**
 * Whether `refusal` says that nothing was carried out of a request, or of the
 * one it repeats: a repeat may be refused before the first is looked for, as
 * for a staff session that has ended.
 */
function isOfNothing({ status }: Refusal, isRepeat: boolean): boolean {
  return isRepeat
    ? [404, 409, 422].includes(status)
    : status >= 400 && status < 500;
}

/**
 * A draft kept under `key`, as {@link useDraft} keeps it, until `operation`
 * has saved it as `saving` says. A saving that was not answered is sent
 * again before anything else is, so that what it may have stored is changed
 * and not stored twice.
 */
export function useSavedDraft<Value, Stored>(
  key: string,
  initial: Value,
  operation: Operation,
  { requestOf, asChangeOf }: Saving<Value, Stored>,
): SavedDraft<Value, Stored> {
  const drafts = useDrafts();
  const { draft, setDraft, isSaving, save } = useSentDraft(key, initial);

  /** The answer to `request`, which saves `whole`, if it was carried out. */
  const send = async (whole: Value, request: SaveRequest) => {
    const before = drafts.sent(key);
    const isRepeat =
      JSON.stringify([before?.path, before?.body]) ===
      JSON.stringify([request.path, request.body]);
    const sent = {
      ...request,
      key: isRepeat && before ? before.key : crypto.randomUUID(),
    };
    drafts.keepSent(key, whole, sent);
    const answer = await operation.answerTo<Stored>("POST", sent.path, {
      body: sent.body,
      key: sent.key,
    });
    if (answer?.ok === false && isOfNothing(answer, isRepeat)) {
      drafts.keepSent(key, whole, undefined);
    }
    return answer;
  };
  /**
   * The answer to a `PATCH` of `path` with `body`. The resource is read for
   * its tag each time, so that one whose answer was lost is made again, and is
   * not refused for the change it made itself.
   */
  const patch = async ({ path, body }: SaveRequest) => {
    const read = await operation.answerTo<unknown>("GET", path);
    return read?.ok === true
      ? operation.answerTo<Stored>("PATCH", path, {
          body,
          mediaType: "application/merge-patch+json",
          changes: { tag: read.tag, renew: () => Promise.resolve() },
        })
      : undefined;
  };
  const carryOut = async (
    onSaved: OnSaved<Value, Stored>,
  ): Promise<boolean> => {
    let whole = draft;
    const unknown = drafts.sent(key);
    if (
      unknown !== undefined &&
      JSON.stringify(unknown.body) !== JSON.stringify(requestOf(whole).body)
    ) {
      const answer = await send(whole, unknown);
      if (answer?.ok === true) {
        const changed = asChangeOf(whole, answer.value);
        drafts.keepSent(key, changed ?? whole, undefined);
        if (changed === undefined) {
          await onSaved(answer.value, whole, true);
          return false;
        }
        whole = changed;
        setDraft(whole);
      } else if (drafts.sent(key) !== undefined) {
        return false;
      }
    }
    const { isPatch = false, ...request } = requestOf(whole);
    const answer = await (isPatch ? patch(request) : send(whole, request));
    if (answer?.ok !== true) {
      return false;
    }
    await onSaved(answer.value, whole, false);
    return true;
  };
  return {
    draft,
    setDraft,
    isSaving,
    save: (onSaved) => save(() => carryOut(onSaved)),
  };
}

/**
 * Says that a form shows what was entered before the screen was left, since
 * that is not seen at a glance, with the button that throws it away.
 */
export function Restored({
  onStartOver,
}: {
  /** Shows the form as it starts. */
  readonly onStartOver: () => void;
}): ReactNode {
  const strings = useStrings();
  return (
    <>
      <Notice>{strings.restored}</Notice>
      <div>
        <Button
          onPress={() => {
            onStartOver();
            focusHeading();
          }}
        >
          {strings.startOver}
        </Button>
      </div>
    </>
  );
}

/**
 * The form `children`, which shows the draft kept under `draftKey`, and says
 * so where it does, as {@link Restored} does.
 */
export function Restorable({
  draftKey,
  children,
}: {
  readonly draftKey: string;
  readonly children: ReactNode;
}): ReactNode {
  const drafts = useDrafts();
  const [starts, setStarts] = useState(0);
  const [isRestored, setIsRestored] = useState(
    () => drafts.read(draftKey) !== undefined,
  );
  return (
    <>
      {isRestored ? (
        <Restored
          onStartOver={() => {
            drafts.discard(draftKey);
            setIsRestored(false);
            setStarts(starts + 1);
          }}
        />
      ) : null}
      <Fragment key={starts}>{children}</Fragment>
    </>
  );
}
