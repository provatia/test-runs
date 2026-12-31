/**
 * The field that limits a list to what is typed in it, as it is typed: the
 * list is asked for once the typing pauses, or at once with Enter, or with
 * Tab, which leads to what is found.
 */
import { type ReactNode, useEffect, useState } from "react";

import { TextField } from "../components/index.ts";
import { asSeen } from "../language/entered-text.ts";
import { useStableCallback } from "../stable-callback.ts";

/**
 * How long the typing pauses before the list is asked for. Chosen: who types
 * more than 4 keys a second asks once; a longer pause would ask less often,
 * and show later what is found.
 */
const PAUSE_MILLISECONDS = 250;

/**
 * The field, whose text `onSearch` is given as a reader sees it,
 * and beside it the other fields that limit the list.
 */
export function SearchField({
  label,
  sought = "",
  onSearch,
  children,
}: {
  /** What is sought, which labels the field. */
  readonly label: string;
  /** What is sought at first, as in a list that was left. */
  readonly sought?: string;
  readonly onSearch: (text: string) => void;
  readonly children?: ReactNode;
}): ReactNode {
  const [text, setText] = useState<string>();
  const search = useStableCallback(onSearch);
  useEffect(() => {
    if (text === undefined) {
      return undefined;
    }
    const timer = setTimeout(() => search(asSeen(text)), PAUSE_MILLISECONDS);
    return () => clearTimeout(timer);
  }, [text, search]);
  return (
    <div
      role="search"
      className={children === undefined ? undefined : "staff-limits"}
      onKeyDown={(event) => {
        if (!(event.target instanceof HTMLInputElement)) {
          return;
        }
        if (event.key === "Enter") {
          // The field may stand in a form, which it does not submit.
          event.preventDefault();
        }
        if (event.key === "Enter" || event.key === "Tab") {
          search(asSeen(text ?? sought));
        }
      }}
    >
      <TextField
        label={label}
        type="search"
        autoComplete="off"
        value={text ?? sought}
        onChange={setText}
      />
      {children}
    </div>
  );
}
