/** How long the candidate waits before they are told of it. */

/**
 * The longest wait of which the candidate is told nothing, in milliseconds: 1
 * second, up to which a wait needs no word (Jakob Nielsen, *Usability
 * Engineering*, 1993, chapter 5).
 */
export const QUICK_MILLISECONDS = 1_000;

/**
 * How long code that the candidate waits for may take to load before they are
 * told to load the whole page again: a browser asks for no code again while a
 * request for it is open, however long that takes.
 */
export const UNLOADED_MILLISECONDS = 30_000;

/** How long after code did not load it is asked for again, while it is wanted. */
export const AGAIN_MILLISECONDS = 5_000;
