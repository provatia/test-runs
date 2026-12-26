/**
 * A person's photo beside their name, as staff compare it with who has
 * come: a frame of a fixed size, so that a list of them does not move as
 * they load. Where there is no photo, the frame holds the outline of a
 * person and says so in words; where there is one that did not load, it says
 * that, and holds what loads it again.
 */
import "./portrait.css";
import { type ReactNode, useState } from "react";

/** The properties of a portrait. */
interface PortraitProps {
  /** The address of the photo, where it is known. */
  readonly src: string | undefined;
  /** Whether the address is still to come. */
  readonly isAwaited?: boolean;
  /** What the photo is, which names no one a text beside it names. */
  readonly alt: string;
  /** What stands in the frame when there is no photo to show. */
  readonly missingText: string;
  /** The control that loads a photo again, where there is one. */
  readonly retry?: ReactNode;
}

/** Where a portrait stands. */
type Standing = "loading" | "shown" | "missing";

/** A portrait of the photo at `src`. */
export function Portrait({
  src,
  isAwaited = false,
  alt,
  missingText,
  retry,
}: PortraitProps): ReactNode {
  const [standing, setStanding] = useState<{
    readonly src: string;
    readonly is: Standing;
  }>();
  const is =
    src === undefined && !isAwaited
      ? "missing"
      : standing !== undefined && standing.src === src
        ? standing.is
        : "loading";
  return (
    <div className="provatia-portrait" data-standing={is}>
      {is === "missing" ? (
        <>
          {retry === undefined ? (
            <svg viewBox="0 0 30 30" aria-hidden="true">
              <circle cx="15" cy="9" r="6" />
              <path d="M3 30c0-8 5-12.5 12-12.5S27 22 27 30z" />
            </svg>
          ) : null}
          <span>{missingText}</span>
          {retry}
        </>
      ) : src === undefined ? null : (
        <img
          src={src}
          alt={alt}
          onLoad={() => setStanding({ src, is: "shown" })}
          onError={() => setStanding({ src, is: "missing" })}
        />
      )}
    </div>
  );
}
