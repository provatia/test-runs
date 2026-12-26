/**
 * The photo beside who waits: read where one is held, and said not to have
 * loaded where it does not come, with the button that reads it again, so that
 * nobody takes it for one that is not held
 * (`specs/platform/staff-interface/invigilation` "Photo that is not beside the
 * waiting entry").
 */
import type { ObservedEntry } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useFile, useImageAddress } from "../../../api/file.ts";
import { RetryInPlace, useRead } from "../../../api/reads.tsx";
import { Portrait } from "../../../components/index.ts";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { nameOf, referenceOf } from "./observation.ts";

/** The photo of the candidate of `entry`, of the examination `id`. */
export function Photo({
  id,
  entry,
}: {
  readonly id: string;
  readonly entry: ObservedEntry;
}): ReactNode {
  const words = examinationsStrings.useStrings().invigilation;
  const isHeld = entry.has_photo === true;
  const { file, refusal, retry } = useFile(
    isHeld ? `/v1/examinations/${id}/entries/${entry.id}/photo` : undefined,
  );
  const address = useImageAddress(file);
  const isAwaited = isHeld && address === undefined && refusal === undefined;
  // The screen says it once, however many photos are awaited.
  useRead(isAwaited);
  // The button stays while the photo is read again, and the focus with it.
  const [isAgain, setIsAgain] = useState(false);
  if (isAgain && !isAwaited) {
    setIsAgain(false);
  }
  // One removed since the entry was read is held no more.
  const isNone = !isHeld || refusal?.status === 404;
  return (
    <Portrait
      src={address}
      isAwaited={isAwaited && !isAgain}
      alt={words.photo}
      missingText={isNone ? words.noPhoto : words.photoNotLoaded}
      retry={
        isNone ? undefined : (
          <RetryInPlace
            variant="text"
            label={words.loadPhotoAgain(nameOf(entry), referenceOf(entry))}
            onPress={() => {
              setIsAgain(true);
              retry();
            }}
          />
        )
      }
    />
  );
}
