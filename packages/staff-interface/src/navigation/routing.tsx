/**
 * The path of the page, and moving between the staff interface's screens
 * through the History API without loading a page, so that the browser's
 * back and forward buttons move between screens.
 */
import { moveFocus } from "@provatia/tokens/presses";
import {
  type MouseEvent,
  type ReactNode,
  useCallback,
  useMemo,
  useSyncExternalStore,
} from "react";

import { ButtonLink, type ButtonLinkProps } from "../components/index.ts";
import { moveOn } from "../heading.ts";
import type { Language } from "../locales/locale.ts";
import { useLanguage } from "../locales/localization.tsx";
import { listenTo } from "../window-events.ts";
import { keep, keptOf } from "./kept.ts";

/**
 * The event a change of the address made here dispatches on the window, as
 * the browser dispatches `popstate` when its own buttons move through the
 * history.
 */
const NAVIGATED = "provatia-navigated";

/** What changes the address. */
const MOVES = ["popstate", NAVIGATED];

listenTo(MOVES, moveOn);

/** The name a screen's entry keeps the link under that was followed from it. */
const FOLLOWED = "followed";

/** The name a screen's entry keeps the path under that it was opened from. */
const OPENED_FROM = "opened from";

/**
 * The address of the link that was followed from the screen gone back to, until
 * it has the focus, or the staff member has done something else.
 */
let followed: unknown;
listenTo(["popstate"], () => {
  followed = keptOf(FOLLOWED);
});
listenTo([NAVIGATED, "keydown", "pointerdown"], () => {
  followed = undefined;
});

/** Gives `link`, as it is shown, the focus if it was followed from here. */
function focusFollowed(link: HTMLAnchorElement | null): void {
  if (followed !== undefined && link?.getAttribute("href") === followed) {
    followed = undefined;
    moveFocus(() => link.focus());
  }
}

/**
 * Starts loading the code of the screen at a path, and its strings in a
 * language, before it is shown.
 */
type Preloader = (path: string, language: Language) => void;

/** What starts loading the screen a staff member is about to open. */
const preloaders = new Set<Preloader>();

/**
 * Has `preload` start loading the screen at each path a staff member is
 * about to open, until the function returned is called.
 */
export function preloadWhenNeared(preload: Preloader): () => void {
  preloaders.add(preload);
  return () => {
    preloaders.delete(preload);
  };
}

/**
 * Starts loading the screen at a path, which a staff member is to open, in
 * the language shown.
 */
export function useNearing(): (path: string) => void {
  const language = useLanguage();
  return (path) => {
    for (const preload of preloaders) {
      preload(path, language);
    }
  };
}

/**
 * Shows the screen of `path`, as a new entry of the history unless it is the
 * one shown, for which a browser makes none either.
 */
export function navigate(path: string): void {
  const { href } = window.location;
  if (new URL(path, href).href !== href) {
    const { pathname } = window.location;
    window.history.pushState(null, "", path);
    keep(OPENED_FROM, pathname);
  }
  window.dispatchEvent(new Event(NAVIGATED));
}

/**
 * Shows the screen of `path` for a look from the element with the identifier
 * `from` of the screen shown, which has the focus again on the way back, by
 * the browser's button or by a link to that element.
 */
export function leaveFrom(from: string, path: string): void {
  window.history.replaceState(window.history.state, "", `#${from}`);
  navigate(path);
}

/**
 * Gives the page's address the query `query` in place of the one it has,
 * for a screen that shows something else of the same, such as another
 * selection of a list: the browser's back button then leaves the screen,
 * and its forward button returns to what it showed last.
 */
export function replaceQuery(query: URLSearchParams): void {
  window.history.replaceState(
    window.history.state,
    "",
    `${window.location.pathname}?${query.toString()}`,
  );
  window.dispatchEvent(new Event(NAVIGATED));
}

/**
 * What a press of a link to the screen of `to` does: one with no modifier
 * key shows the screen in place; any other, such as one that opens a new
 * tab, is the browser's. A link back, `isBack`, goes back to the screen where
 * the one shown was opened from it. `onFollow` is called before.
 */
function follow(
  to: string,
  isBack = false,
  onFollow?: () => void,
): (event: MouseEvent<HTMLAnchorElement>) => void {
  return (event) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) {
      return;
    }
    event.preventDefault();
    onFollow?.();
    const { pathname } = new URL(to, window.location.href);
    if (isBack && keptOf(OPENED_FROM) === pathname) {
      window.history.back();
    } else {
      keep(FOLLOWED, to);
      navigate(to);
    }
  };
}

/** Calls `listener` whenever the path changes; returns its removal. */
function subscribe(listener: () => void): () => void {
  return listenTo(MOVES, listener);
}

/** The path of the page, such as `/item-bank`, kept current. */
export function usePath(): string {
  return useSyncExternalStore(subscribe, () => window.location.pathname);
}

/**
 * Shows another screen as long as the one that calls this is shown: an answer
 * that comes once the staff member has gone elsewhere does not call them away.
 */
export function useNavigate(): (to: string) => void {
  const path = usePath();
  return useCallback(
    (to) => {
      if (window.location.pathname === path) {
        navigate(to);
      }
    },
    [path],
  );
}

/** The query of the page's address, kept current. */
export function useQuery(): URLSearchParams {
  const search = useSyncExternalStore(subscribe, () => window.location.search);
  return useMemo(() => new URLSearchParams(search), [search]);
}

/** A link to the screen of `to`. */
export function Link({
  to,
  isBack = false,
  isCurrent = false,
  isBeside = false,
  onFollow,
  children,
}: {
  readonly to: string;
  /** Whether the link is to the screen above the one shown. */
  readonly isBack?: boolean;
  /** Whether the screen opens in a new tab, and this one stays as it is. */
  readonly isBeside?: boolean;
  /** What is done before the link shows the screen in place of this one. */
  readonly onFollow?: (() => void) | undefined;
  /** Whether the link is to the screen shown, which it then announces. */
  readonly isCurrent?: boolean;
  readonly children: ReactNode;
}): ReactNode {
  const nearing = useNearing();
  return (
    <a
      ref={focusFollowed}
      className="staff-link"
      href={to}
      aria-current={isCurrent ? "page" : undefined}
      {...(isBeside
        ? { target: "_blank" }
        : { onClick: follow(to, isBack, onFollow) })}
      onPointerEnter={() => nearing(to)}
      onFocus={() => nearing(to)}
    >
      {children}
    </a>
  );
}

/** A link that looks like a button, to the screen of an operation, `to`. */
export function ActionLink({
  to,
  ...link
}: {
  readonly to: string;
} & Omit<ButtonLinkProps, "href" | "onClick" | "onNearing">): ReactNode {
  const nearing = useNearing();
  return (
    <ButtonLink
      {...link}
      href={to}
      onClick={follow(to)}
      onNearing={() => nearing(to)}
    />
  );
}
