/** The feedback whose dialog lies over the page, while one does. */
let covering: Element | undefined;

/** What has shown itself in a dialog, open or closed. */
const dialogs = new WeakSet<Element>();

/** Called as what lies over the page changes. */
const followers = new Set<() => void>();

/** Says whether the dialog of `feedback` lies over the page. */
export function coverPage(feedback: Element, isOpen: boolean): void {
  if (isOpen) {
    dialogs.add(feedback);
  }
  if (isOpen !== (covering === feedback)) {
    covering = isOpen ? feedback : undefined;
    followers.forEach((follow) => follow());
  }
}

/**
 * Whether nobody reaches `element`: the dialog of another lies over the page,
 * or its own is closed.
 */
export function isCovered(element: Element): boolean {
  return (
    covering !== element && (covering !== undefined || dialogs.has(element))
  );
}

/** Calls `follow` as what lies over the page changes, until it is told not to. */
export function followCover(follow: () => void): () => void {
  followers.add(follow);
  return () => {
    followers.delete(follow);
  };
}
