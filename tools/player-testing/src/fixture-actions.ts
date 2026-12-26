/**
 * The candidate's actions of the format of the rendering fixtures,
 * `conformance/schemas/rendering-fixture.schema.json`, as types alone, so
 * that a test in a browser and one that drives a browser from Node.js
 * read one definition.
 */

/**
 * A candidate action on a choice of an interaction: the candidate selects
 * it, clears its selection, or moves the line reader to its line.
 */
interface ChoiceAction {
  readonly type: "select" | "deselect" | "read";
  readonly interaction: string;
  readonly choice: string;
}

/** The candidate types text into an interaction. */
interface TypeAction {
  readonly type: "type";
  readonly interaction: string;
  readonly text: string;
  readonly string?: number;
}

/** The candidate arranges choices of an interaction in an order. */
interface OrderAction {
  readonly type: "order";
  readonly interaction: string;
  readonly choices: readonly string[];
}

/** The candidate associates two choices of an interaction. */
interface AssociateAction {
  readonly type: "associate";
  readonly interaction: string;
  readonly pair: readonly [string, string];
}

/** The candidate marks or places at a point of an interaction's image. */
interface PointAction {
  readonly type: "point";
  readonly interaction: string;
  readonly point: readonly [number, number];
}

/** The candidate moves a slider to a value. */
interface SlideAction {
  readonly type: "slide";
  readonly interaction: string;
  readonly value: number;
}

/** The candidate plays the media of a media interaction to its end. */
interface PlayAction {
  readonly type: "play";
  readonly interaction: string;
}

/** The candidate chooses a file for an upload interaction. */
interface UploadAction {
  readonly type: "upload";
  readonly interaction: string;
  readonly file: {
    readonly name: string;
    readonly mime: string;
    readonly data: string;
  };
}

/** The candidate draws a line through points of a drawing's canvas. */
interface DrawAction {
  readonly type: "draw";
  readonly interaction: string;
  readonly points: readonly (readonly [number, number])[];
}

/** The candidate activates an end-attempt interaction. */
interface ActivateAction {
  readonly type: "activate";
  readonly interaction: string;
}

/** The candidate reveals a choice that answer masking hides. */
export interface RevealAction {
  readonly type: "reveal";
  readonly interaction: string;
  readonly choice: string;
}

/**
 * The candidate opens, at the element showing `text`, the content of the
 * card of `support` that the player shows on request.
 */
export interface OpenAction {
  readonly type: "open";
  readonly support: string;
  readonly text: string;
}

/** The candidate has the item read aloud to its end. */
export interface ListenAction {
  readonly type: "listen";
}

/** The candidate, whose PNP document grants breaks, pauses the assessment. */
interface PauseAction {
  readonly type: "pause";
}

/** The candidate returns to the assessment they paused. */
interface ReturnAction {
  readonly type: "return";
}

/** A candidate action on the assessment, by a control beside the item. */
export type BreakAction = PauseAction | ReturnAction;

/** The candidate chooses to see the content `size` times its size. */
interface MagnifyAction {
  readonly type: "magnify";
  readonly size: number;
}

/** The candidate chooses other colours for the text and for its background. */
interface RecolorAction {
  readonly type: "recolor";
}

/** A candidate action on how the item is shown, by a control beside it. */
export type DisplayAction = MagnifyAction | RecolorAction;

/** A candidate action on an interaction. */
type InteractionAction =
  | ChoiceAction
  | TypeAction
  | OrderAction
  | AssociateAction
  | PointAction
  | SlideAction
  | PlayAction
  | UploadAction
  | DrawAction
  | ActivateAction
  | RevealAction;

/** A candidate action on the item the player shows. */
export type ItemAction = InteractionAction | OpenAction | ListenAction;

/** A candidate action of the fixture format. */
export type Action = ItemAction | BreakAction | DisplayAction;
