/** A file of the API that a screen shows, read as the screen opens. */
import { useEffect, useState } from "react";

import { requestFile } from "./api.ts";
import { type Loaded, useReading } from "./loading.ts";

/** Reads the file of `path`. */
function readFile(path: string, signal: AbortSignal) {
  return requestFile("GET", path, { signal });
}

/**
 * The file that `GET path` answers with, `undefined` until it is read, and
 * why it was not, which is said where the file would stand.
 */
export function useFile(path: string): Pick<
  Loaded<Blob>,
  "refusal" | "retry"
> & {
  readonly file: Blob | undefined;
} {
  const { value, isEarlier, refusal, retry } = useReading(path, readFile, {
    isAside: true,
  });
  return { file: isEarlier ? undefined : value, refusal, retry };
}

/** The address at which the page finds `file`, while it is shown. */
export function useAddress(file: Blob | undefined): string | undefined {
  const [address, setAddress] = useState<string>();
  useEffect(() => {
    if (file === undefined) {
      return undefined;
    }
    const made = URL.createObjectURL(file);
    setAddress(made);
    return () => {
      setAddress(undefined);
      URL.revokeObjectURL(made);
    };
  }, [file]);
  return address;
}
