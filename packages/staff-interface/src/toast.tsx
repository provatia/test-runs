/**
 * What an operation did, said over whatever screen is shown then, with the
 * way to take it back where the API has one. It goes after 6 seconds, or once
 * the screen says what it refused, and stays while the pointer or the focus is
 * on it. What it says is on the screen too, and what it takes back has a
 * control of its own there. The way back goes with that screen, which alone
 * would say why it was refused.
 */
import {
  createContext,
  type ReactNode,
  use,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";

import { Button, focusHeading } from "./components/index.ts";
import { useStrings } from "./locales/localization.tsx";
import { usePath } from "./navigation/routing.tsx";
import { listenTo } from "./window-events.ts";

/** How long it is shown. */
const SHOWN_MILLISECONDS = 6000;

/** The event of a screen that says what it refused. */
const REFUSED = "provatia-refused";

/** Has what was done be said no longer, as the screen says what it refused. */
export function hush(): void {
  window.dispatchEvent(new Event(REFUSED));
}

/** What is said. */
interface Said {
  readonly text: string;
  /** Takes back what was done, where the API has a way to. */
  readonly undo: (() => void) | undefined;
  /** The path of the screen that says it. */
  readonly path: string;
}

/** Shows what is said, and nothing on no screen. */
const SayContext = createContext<(said: Said) => void>(() => undefined);

/** Shows `children`, and over them what they say. */
export function Toasts({
  children,
}: {
  readonly children: ReactNode;
}): ReactNode {
  const strings = useStrings();
  const path = usePath();
  const [said, setSaid] = useState<Said>();
  /** The path of the screen on which the pointer or the focus came to it. */
  const [heldAt, setHeldAt] = useState<string>();
  const isHeld = heldAt === path;
  useEffect(() => {
    if (said === undefined || isHeld) {
      return undefined;
    }
    const end = () => {
      setSaid(undefined);
    };
    const timer = setTimeout(end, SHOWN_MILLISECONDS);
    const stopListening = listenTo([REFUSED], end);
    return () => {
      clearTimeout(timer);
      stopListening();
    };
  }, [said, isHeld]);
  /** What had the focus before it came here, which is given it back. */
  const cameFrom = useRef<EventTarget>(null);
  const hold = () => {
    setHeldAt(path);
  };
  const release = () => {
    setHeldAt(undefined);
  };
  return (
    <SayContext value={setSaid}>
      {children}
      <div
        className="staff-toast"
        role="status"
        onPointerEnter={hold}
        onPointerLeave={release}
        onFocus={(event) => {
          hold();
          cameFrom.current = event.relatedTarget;
        }}
        onBlur={release}
      >
        {said === undefined ? null : (
          <div>
            <span>{said.text}</span>
            {said.undo === undefined || said.path !== path ? null : (
              <Button
                onPress={() => {
                  said.undo?.();
                  // The button goes, and the focus with it.
                  if (
                    cameFrom.current instanceof HTMLElement &&
                    cameFrom.current.isConnected
                  ) {
                    cameFrom.current.focus({ preventScroll: true });
                  } else {
                    focusHeading({ preventScroll: true });
                  }
                  setSaid(undefined);
                  release();
                }}
              >
                {strings.undo}
              </Button>
            )}
          </div>
        )}
      </div>
    </SayContext>
  );
}

/**
 * Says what an operation of the screen did: the text it is given, with the
 * button that calls `undo` when it is given.
 */
export function useToast(): (text: string, undo?: () => void) => void {
  const say = use(SayContext);
  const path = usePath();
  return useCallback(
    (text, undo) => {
      say({ text, undo, path });
    },
    [say, path],
  );
}
