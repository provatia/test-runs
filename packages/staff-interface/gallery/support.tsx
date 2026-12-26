/**
 * What the entries of the gallery share: the frames that show a control
 * focused or laid out from right to left, and a face.
 */
import {
  type ReactNode,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { FilesContext } from "../src/screens/item-bank/question/files.tsx";

/**
 * Shows `children` with the first element `selector` finds focused, once
 * it is rendered. The frame carries `data-focus-pending` until then, which
 * the gallery's tests wait for.
 */
export function FocusFrame({
  selector,
  children,
}: {
  readonly selector: string;
  readonly children: ReactNode;
}): ReactNode {
  const frame = useRef<HTMLDivElement>(null);
  const [focused, setFocused] = useState(false);
  useEffect(() => {
    frame.current?.querySelector<HTMLElement>(selector)?.focus();
    setFocused(true);
  }, [selector]);
  return (
    <div ref={frame} data-focus-pending={focused ? undefined : true}>
      {children}
    </div>
  );
}

/** Shows `children` laid out from right to left. */
export function RightToLeftFrame({
  children,
}: {
  readonly children: ReactNode;
}): ReactNode {
  return <div dir="rtl">{children}</div>;
}

/** A drawn face of three by four, which stands for a candidate's photo. */
export const FACE = `data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 40"><rect width="30" height="40" fill="#c9d6e3"/><circle cx="15" cy="15" r="7" fill="#7a5a44"/><path d="M3 40c0-9 5-14 12-14s12 5 12 14z" fill="#2f4a66"/></svg>',
)}`;

/** A pendulum in black lines on a transparent ground, as authors draw one. */
const DRAWING = `data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="160" fill="none" stroke="#000" stroke-width="3"><path d="M100 10h120M160 10 240 120"/><path stroke-dasharray="6" d="M160 10v130"/><circle cx="246" cy="128" r="10"/></svg>',
)}`;

/** Shows `children`, for whose texts each file is one drawing. */
export function DrawingFrame({
  children,
}: {
  readonly children: ReactNode;
}): ReactNode {
  return (
    <FilesContext
      value={{ addressOf: () => DRAWING, add: () => Promise.resolve() }}
    >
      {children}
    </FilesContext>
  );
}

/**
 * Shows `children` in a page laid out from right to left, as a page of such
 * a locale is.
 */
export function RightToLeftPage({
  children,
}: {
  readonly children: ReactNode;
}): ReactNode {
  useLayoutEffect(() => {
    document.documentElement.dir = "rtl";
  }, []);
  return children;
}
