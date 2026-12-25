/** A file of the API that a screen shows, read as the screen opens. */
import { useEffect, useState } from "react";

import { requestFile } from "./api.ts";
import type { Refusal } from "./refusal.tsx";

/** What is known of a file. */
interface LoadedFile {
  /** The file, `undefined` until it is read. */
  readonly file: Blob | undefined;
  /** Why it was not read, until it is read again. */
  readonly refusal: Refusal | undefined;
  /** Reads it again. */
  readonly retry: () => void;
}

/** The file that `GET path` answers with. */
export function useFile(path: string): LoadedFile {
  const [read, setRead] = useState<{
    readonly path: string;
    readonly file?: Blob;
    readonly refusal?: Refusal;
  }>();
  const [readings, setReadings] = useState(0);
  useEffect(() => {
    const reading = new AbortController();
    // requestFile answers every failure, an abort included, as a refusal,
    // so its promise never rejects.
    void requestFile("GET", path, { signal: reading.signal }).then((answer) => {
      if (!reading.signal.aborted) {
        setRead(
          answer.ok ? { path, file: answer.value } : { path, refusal: answer },
        );
      }
    });
    return () => {
      reading.abort();
    };
  }, [path, readings]);
  const shown = read?.path === path ? read : undefined;
  return {
    file: shown?.file,
    refusal: shown?.refusal,
    retry: () => {
      setRead(undefined);
      setReadings((count) => count + 1);
    },
  };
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
