/**
 * The selectors of the parts of `@provatia/player-components`' interactions
 * that the candidate's actions drive, in a page with the browser's DOM or
 * through Playwright's locators.
 */

/** An interaction's element, which marks itself with its response's identifier. */
export function interactionPart(identifier: string): string {
  return `[data-response-identifier="${identifier}"]`;
}

/** The control or row of the choice `identifier`. */
export function choicePart(identifier: string): string {
  return `[data-choice-identifier="${identifier}"]`;
}

/** The control that associates the choices `first` and `second`. */
export function pairPart(first: string, second: string): string {
  return `[data-pair="${first} ${second}"]`;
}

/** The controls that associate a choice of a match interaction with another. */
export const PAIR_PARTS = "[data-pair]";

/** An order interaction's list `list`, such as `answer`. */
export function listPart(list: string): string {
  return `[data-list="${list}"]`;
}

/** The control of an order interaction's row that adds it to the order. */
export const ADD_PART = '[data-move="add"]';

/** The control of an order interaction's row that moves it up a place. */
export const UP_PART = '[data-move="up"]';

/** The overlay of a graphic interaction's image, whose `viewBox` states its coordinates. */
export const OVERLAY_PART = ".overlay";

/** The surface of a graphic interaction's image, which takes a point. */
export const SURFACE_PART = ".surface";

/** A media interaction's media. */
export const MEDIA_PART = "audio, video";

/** A media interaction's control that plays its media. */
export const PLAY_PART = "[data-play]";

/** A media interaction's control that returns its media to the start. */
export const REWIND_PART = "[data-rewind]";
