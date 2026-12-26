/**
 * What a staff member has entered on a screen and not sent: it stays while
 * the page is open, so that a screen left by mistake, or for a look at
 * another, shows it again when it is returned to. What takes long to enter
 * stays in the browser too, which may be killed, until it is sent or thrown
 * away, or somebody signs out or another staff member signs in. The browser
 * asks before a page that alone holds any is closed or loaded again.
 *
 * The browser keeps one draft of each screen for all its tabs. A tab writes
 * over or deletes the one it wrote, or read for the screen it shows, and no
 * other's. A draft that all tabs share is no tab's own: each changes it as the
 * others left it.
 */
import { createContext, type ReactNode, use, useEffect, useState } from "react";

import { isHolder, writeHolder } from "../api/staff-session.ts";

/** What a draft is saved with: a `POST` of `body` to `path`. */
export interface SaveRequest {
  readonly path: string;
  readonly body: object;
}

/** A saving of a draft whose outcome is not known, with its idempotency key. */
interface Sent extends SaveRequest {
  readonly key: string;
}

/** What is kept of a screen. */
interface Kept {
  readonly draft: unknown;
  readonly sent?: Sent | undefined;
}

/** The drafts of a staff session, each under the key of its screen. */
interface Store {
  readonly read: (key: string) => unknown;
  /** Keeps `draft`, with the saving that is kept beside it. */
  readonly keep: (key: string, draft: unknown) => void;
  /** The saving of the draft of `key` whose outcome is not known, if any. */
  readonly sent: (key: string) => Sent | undefined;
  /** Keeps `draft` with the saving `sent`, or with none. */
  readonly keepSent: (
    key: string,
    draft: unknown,
    sent: Sent | undefined,
  ) => void;
  readonly discard: (key: string) => void;
  /** The savings that await their answer, by the key of the draft each sends. */
  readonly savings: Map<string, Promise<void>>;
  /** Discards every draft, as the staff member signs out. */
  readonly clear: () => void;
  /** Whether neither it nor the browser holds a draft. */
  readonly isEmpty: () => boolean;
  /** Has the browser ask before the page is left, if that loses any. */
  readonly ask: (leaving: Event) => void;
}

/**
 * The keys of the drafts the browser keeps: the assembly of a new test, what is
 * chosen for the test of a template, a new question, passage, or question set,
 * pasted questions, those saved without what a paste left out, and a mark with
 * its comment. A change of what is saved, found again days later, would be saved
 * over a version a colleague has made since. The others are short, and an
 * incident or the reason of a correction may name a candidate.
 */
const KEPT_KEYS =
  /^(assembly( |$)|template |question( |$)|passage$|pasted( |$)|mark )/;

/**
 * Whether all tabs share the draft of `key`: the sections of a template are
 * screens of their own, which an author may open side by side, and one test.
 */
export function isShared(key: string): boolean {
  return key.startsWith("template ");
}

/**
 * The start of the names the browser keeps drafts under. The number changes
 * with what a draft holds, so that a release reads none of another.
 */
const KEPT = "provatia-draft 1 ";

/**
 * Calls `onChange` whenever another tab has changed the draft of `key`;
 * returns what ends that.
 */
export function followDraft(key: string, onChange: () => void): () => void {
  const take = ({ key: name }: StorageEvent) => {
    if (name === KEPT + key) {
      onChange();
    }
  };
  window.addEventListener("storage", take);
  return () => {
    window.removeEventListener("storage", take);
  };
}

/** Deletes every draft the browser keeps, of an earlier release too. */
function deleteKept(): void {
  for (const name of Object.keys(localStorage)) {
    if (name.startsWith("provatia-draft")) {
      localStorage.removeItem(name);
    }
  }
}

/**
 * Has the browser keep the drafts of the staff member `owner`, who has signed
 * in, and of nobody else.
 */
export function keepDraftsOf(owner: string): void {
  if (!isHolder(owner)) {
    deleteKept();
  }
  writeHolder(owner);
}

/** The drafts of the staff member `owner`. */
function createStore(owner: string): Store {
  /** What was entered here, by key, but for what all tabs share and hold. */
  const entered = new Map<string, Kept>();
  /** What this tab wrote or read last of what the browser keeps, by key. */
  const seen = new Map<string, string | null>();
  /** What the browser keeps of `key`. */
  const keptOf = (key: string) =>
    isHolder(owner) ? localStorage.getItem(KEPT + key) : null;
  const heldOf = (key: string) =>
    entered.get(key) ?? (JSON.parse(seen.get(key) ?? "null") as Kept | null);
  const keepSent: Store["keepSent"] = (key, draft, sent) => {
    const kept = { draft, sent };
    const text = JSON.stringify(kept);
    if (!entered.has(key) && text === seen.get(key)) {
      return;
    }
    entered.set(key, kept);
    const there = keptOf(key);
    if (
      KEPT_KEYS.test(key) &&
      isHolder(owner) &&
      (there === null || there === seen.get(key))
    ) {
      try {
        localStorage.setItem(KEPT + key, text);
        seen.set(key, text);
        if (isShared(key)) {
          entered.delete(key);
        }
      } catch {
        // The browser has no room for it: the page holds it alone.
      }
    }
  };
  return {
    read: (key) => {
      if (!entered.has(key)) {
        // Another tab may have changed it since.
        seen.set(key, keptOf(key));
      }
      return heldOf(key)?.draft;
    },
    sent: (key) => heldOf(key)?.sent,
    keep: (key, draft) => keepSent(key, draft, heldOf(key)?.sent),
    keepSent,
    discard: (key) => {
      if (keptOf(key) === seen.get(key)) {
        localStorage.removeItem(KEPT + key);
      }
      entered.delete(key);
      seen.delete(key);
    },
    clear: () => {
      entered.clear();
      seen.clear();
      if (isHolder(owner)) {
        deleteKept();
        writeHolder();
      }
    },
    savings: new Map(),
    isEmpty: () =>
      entered.size === 0 &&
      !Object.keys(localStorage).some((name) => name.startsWith(KEPT)),
    ask: (leaving) => {
      if (
        [...entered].some(([key, kept]) => keptOf(key) !== JSON.stringify(kept))
      ) {
        leaving.preventDefault();
      }
    },
  };
}

/** The drafts of the screens beneath it. */
const StoreContext = createContext<Store | undefined>(undefined);

/**
 * Holds the drafts of the screens `children` show, for the staff member
 * `owner`, also while their staff session has ended and the screens are hidden.
 */
export function Drafts({
  owner,
  children,
}: {
  readonly owner: string;
  readonly children: ReactNode;
}): ReactNode {
  const [store] = useState(() => createStore(owner));
  useEffect(() => {
    window.addEventListener("beforeunload", store.ask);
    return () => {
      window.removeEventListener("beforeunload", store.ask);
    };
  }, [store]);
  return <StoreContext value={store}>{children}</StoreContext>;
}

/** The drafts of the staff session. */
export function useDrafts(): Store {
  const store = use(StoreContext);
  if (store === undefined) {
    throw new Error("a screen that keeps drafts is shown within Drafts");
  }
  return store;
}
