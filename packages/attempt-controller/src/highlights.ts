/**
 * The candidate's highlights of the text of an item or a shared stimulus,
 * each with its note, which the attempt controller holds on the device
 * with the attempt and sends nowhere (`specs/player/attempt-controller`
 * "Highlights and notes held with the attempt"); `highlight-holding.ts`
 * holds them, loaded once an attempt opens.
 */
import type { AttemptId } from "@provatia/kernel-client";

declare const identifies: unique symbol;

/** The identifier of a highlight, which the attempt controller gives it. */
export type HighlightId = string & { readonly [identifies]: "highlight" };

/**
 * The name of the IndexedDB database the attempt controller holds
 * highlights in, where the runtime has IndexedDB.
 */
export const HIGHLIGHTS_DATABASE_NAME = "provatia-highlights";

/**
 * Removes every highlight and note from the device, as a host does once
 * it learns that the attempt continues in another browser
 * (`specs/player/attempt-controller` "Highlights and notes leave the
 * device").
 */
export async function forgetHighlights(): Promise<void> {
  await (await import("./highlight-holding.js")).forget();
}

/**
 * The most highlights an attempt holds. Chosen: with a full note each, they
 * take about 2 MB of the device.
 */
export const MAX_HIGHLIGHTS = 500;

/** The most characters a note holds. Chosen with {@link MAX_HIGHLIGHTS}. */
export const MAX_NOTE_LENGTH = 2000;

/**
 * Where a highlight's text is: the body of the item whose key is
 * `identifier`, or the shared stimulus that the items referencing it name
 * by `identifier`, beside each of which the highlight is shown.
 */
export interface HighlightRegion {
  readonly kind: "item" | "stimulus";
  readonly identifier: string;
}

/** A passage of text the candidate highlighted. */
export interface Highlight {
  readonly id: HighlightId;
  readonly region: HighlightRegion;
  /**
   * Where the passage starts and ends in the text of its region, in UTF-16
   * code units, as the interface that shows the region counts them.
   */
  readonly start: number;
  readonly end: number;
  /**
   * The text of the passage, by which an interface checks that the region
   * still holds it before it shows the highlight.
   */
  readonly text: string;
  /** The candidate's note on it, empty where they wrote none. */
  readonly note: string;
}

/** A highlight as a store holds it, with its attempt. */
export interface HeldHighlight extends Highlight {
  readonly attempt: AttemptId;
}
