/**
 * What a staff member has entered on a screen and not sent: it stays while
 * the page is open, so that a screen left by mistake, or for a look at
 * another, shows it again when it is returned to. What takes long to enter
 * stays in the browser too, which may be killed, until it is sent or thrown
 * away, or somebody signs out or another staff member signs in. The browser
 * asks before a page that alone holds any is closed or loaded again.
 *
 * The browser keeps one draft of each screen for all its tabs. A tab writes
 * over or deletes the one it wrote or read last, and no other's.
 */
import { createContext, type ReactNode, use, useEffect, useState } from "react";

/** What a draft is saved with: a `POST` of `body` to `path`. */
export interface Request {
  readonly path: string;
  readonly body: object;
}

/** A saving of a draft whose outcome is not known, with its idempotency key. */
interface Sent extends Request {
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
  /** Whether it holds no draft. */
  readonly isEmpty: () => boolean;
  /** Has the browser ask before the page is left, while that loses any. */
  readonly ask: () => void;
  /** Takes note of what another tab has kept or deleted. */
  readonly follow: (event: StorageEvent) => void;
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

/** The start of the names the browser keeps drafts under. */
const KEPT = "provatia-draft";

/**
 * Where the browser keeps the drafts of the staff member `owner`. The number
 * changes with what a draft holds, so that a release reads none of another.
 */
function placeOf(owner: string): string {
  return `${KEPT} 5 ${owner} `;
}

/** Deletes every draft the browser keeps, but for those at `place`. */
function deleteKept(place?: string): void {
  try {
    for (const name of Object.keys(localStorage)) {
      if (
        name.startsWith(KEPT) &&
        (place === undefined || !name.startsWith(place))
      ) {
        localStorage.removeItem(name);
      }
    }
  } catch {
    // A browser that keeps nothing for the page has nothing to delete.
  }
}

/** What the browser keeps at `place`, by key. */
function readKept(place: string): Map<string, string> {
  const kept = new Map<string, string>();
  try {
    for (const [name, written] of Object.entries(localStorage)) {
      if (name.startsWith(place)) {
        kept.set(name.slice(place.length), String(written));
      }
    }
  } catch {
    // A browser that keeps nothing for the page has nothing to give back.
  }
  return kept;
}

/** Asks the browser to confirm that the page is left. */
function confirmLeaving(event: BeforeUnloadEvent): void {
  event.preventDefault();
}

/** Asks no longer. */
function leaveFreely(): void {
  window.removeEventListener("beforeunload", confirmLeaving);
}

/** The drafts of the staff member `owner`. */
function createStore(owner: string): Store {
  const place = placeOf(owner);
  /** What this tab wrote or read last of what the browser keeps, by key. */
  const written = readKept(place);
  const drafts = new Map(
    [...written].map(([key, kept]) => [key, JSON.parse(kept) as Kept]),
  );
  /** The keys of those that were changed here. */
  const changed = new Set<string>();
  /** The keys of those that go with the page. */
  const heldHere = new Set<string>();
  const ask = () => {
    // A page that listens only while it must can be kept by the browser for
    // its back button (web.dev, "Back/forward cache").
    if (heldHere.size === 0) {
      leaveFreely();
    } else {
      window.addEventListener("beforeunload", confirmLeaving);
    }
  };
  /** Has the browser keep `kept`, unless it keeps another tab's. */
  const write = (key: string, kept: Kept) => {
    if (!KEPT_KEYS.test(key)) {
      return;
    }
    try {
      const there = localStorage.getItem(place + key);
      if (there === null || there === written.get(key)) {
        const text = JSON.stringify(kept);
        localStorage.setItem(place + key, text);
        written.set(key, text);
        heldHere.delete(key);
      }
    } catch {
      // The page holds it, and the browser asks before it is closed.
    }
  };
  const keepSent: Store["keepSent"] = (key, draft, sent) => {
    const kept = { draft, sent };
    drafts.set(key, kept);
    if (JSON.stringify(kept) !== written.get(key)) {
      changed.add(key);
    }
    heldHere.add(key);
    write(key, kept);
    ask();
  };
  return {
    read: (key) => drafts.get(key)?.draft,
    sent: (key) => drafts.get(key)?.sent,
    keep: (key, draft) => {
      keepSent(key, draft, drafts.get(key)?.sent);
    },
    keepSent,
    discard: (key) => {
      drafts.delete(key);
      changed.delete(key);
      heldHere.delete(key);
      if (KEPT_KEYS.test(key)) {
        try {
          if (localStorage.getItem(place + key) === written.get(key)) {
            localStorage.removeItem(place + key);
          }
        } catch {
          // It was not kept.
        }
        written.delete(key);
      }
      ask();
    },
    clear: () => {
      drafts.clear();
      changed.clear();
      written.clear();
      heldHere.clear();
      deleteKept();
      ask();
    },
    savings: new Map(),
    isEmpty: () => drafts.size === 0,
    ask,
    follow: ({ key: name, newValue }) => {
      if (name?.startsWith(place) !== true) {
        return;
      }
      const key = name.slice(place.length);
      if (changed.has(key)) {
        heldHere.add(key);
        ask();
      } else if (newValue === null) {
        drafts.delete(key);
        written.delete(key);
      } else {
        drafts.set(key, JSON.parse(newValue) as Kept);
        written.set(key, newValue);
      }
    },
  };
}

/** The drafts of the screens beneath it. */
const StoreContext = createContext<Store | undefined>(undefined);

/**
 * Holds the drafts of the screens `children` show, for a staff session of
 * the staff member `owner`.
 */
export function Drafts({
  owner,
  children,
}: {
  readonly owner: string;
  readonly children: ReactNode;
}): ReactNode {
  const [store] = useState(() => createStore(owner));
  // What a staff session held goes with it, and with it the question, which
  // returns with screens that were hidden while it had ended.
  useEffect(() => {
    store.ask();
    // Another staff member's are no business of this one's.
    deleteKept(placeOf(owner));
    window.addEventListener("storage", store.follow);
    return () => {
      window.removeEventListener("storage", store.follow);
      leaveFreely();
    };
  }, [store, owner]);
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
