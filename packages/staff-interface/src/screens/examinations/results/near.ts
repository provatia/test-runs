/** What a long screen reads only once it is about to be seen. */
import { type RefObject, useEffect, useRef, useState } from "react";

/** How far below what is shown counts as near, as a part of its height. */
const MARGIN = "100%";

/**
 * Whether the element that the reference is given to has come near what the
 * page shows. Once it has, it stays so.
 */
export function useNear<Shown extends Element>(): readonly [
  RefObject<Shown | null>,
  boolean,
] {
  const place = useRef<Shown>(null);
  const [isNear, setIsNear] = useState(false);
  useEffect(() => {
    const { current: shown } = place;
    if (shown === null || isNear) {
      return undefined;
    }
    const watching = new IntersectionObserver(
      (seen) => {
        if (seen.some(({ isIntersecting }) => isIntersecting)) {
          setIsNear(true);
        }
      },
      { rootMargin: MARGIN },
    );
    watching.observe(shown);
    return () => {
      watching.disconnect();
    };
  }, [isNear]);
  return [place, isNear];
}
