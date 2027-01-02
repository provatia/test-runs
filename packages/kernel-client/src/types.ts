import type * as Schemas from "./openapi.js";

declare const identifies: unique symbol;

/**
 * A string that identifies one kind of thing: a string of another kind, or
 * any string, is not assignable to it, which keeps an attempt identifier
 * from being passed as an item key.
 */
type Identifier<Kind extends string> = string & {
  readonly [identifies]: Kind;
};

/**
 * The identifier of an attempt, such as `att_06hzp1s9q4d4m8qz7v3d5r8tvw`.
 */
export type AttemptId = Identifier<"attempt">;

/**
 * The key of an item of an attempt: the identifier of its reference in the
 * test, such as `I1`, followed, in a section that selects with
 * replacement, by the number of its instance in brackets, such as `I1[2]`.
 * The candidate's position is an item key.
 */
export type ItemKey = Identifier<"item key">;

/**
 * The identifier of a response an item declares, such as `RESPONSE`.
 */
export type ResponseId = Identifier<"response">;

/**
 * A save identifier: the sender's name for one save, move, or other change of
 * a candidate, from 1 to 255 characters, with which a repeat is recognised.
 */
export type SaveId = Identifier<"save">;

/**
 * The identifier of a candidate file, such as
 * `fil_01m92qm4c5f3nsz7q8vbe7x2kd`, which a file response binds as its `id`.
 */
export type FileId = Identifier<"file">;

/**
 * The time left in an active timed unit: the unit's QTI identifier, its
 * title where it has one, and the seconds left before its maximum time
 * elapses.
 */
export type RemainingTime = Schemas.RemainingTime;

/**
 * The breaks of a candidate who is granted them: the seconds left of them
 * where the delivery limits them, and, on a break, the save identifier of
 * the request that started it.
 */
export type CandidateBreaks = Omit<Schemas.CandidateBreaks, "current"> & {
  readonly current?: SaveId;
};

/**
 * The attempt as the candidate follows it, which every response to the
 * candidate carries: its state; its version, which increases with every
 * change that ends a wait; the candidate's position; and the time left in
 * each active timed unit the candidate sees, the test's first.
 */
export type AttemptStatus = Omit<
  Schemas.AttemptStatus,
  "attempt" | "position" | "breaks"
> & {
  readonly attempt: AttemptId;
  readonly position?: ItemKey;
  readonly breaks?: CandidateBreaks;
};

/** The members of a response that carry the attempt's status. */
type StatusMember = keyof Schemas.AttemptStatus;

/**
 * What a candidate session token authorises: its attempt, until its
 * expiry.
 */
export type CandidateSession = Omit<Schemas.CandidateSession, StatusMember> &
  AttemptStatus;

/**
 * The supports an attempt's PNP document names, each by the name of its
 * element: `active` from the start, `offered` for the candidate to turn on,
 * and `prohibited`, which neither of the others holds.
 */
export type Supports = Schemas.Supports;

/**
 * A catalog card the attempt's PNP document selects in a document of an
 * item view or a review: the `qti-card`, the `id` of the catalog that holds
 * it, and the document whose content refers to the catalog.
 */
export type CatalogCard = Schemas.CatalogCard;

/** The moves available at the candidate's position. */
export type AvailableMoves = Omit<
  Schemas.AvailableMoves,
  "items" | "answered"
> & {
  readonly items: ItemKey[];
  readonly answered: ItemKey[];
};

/**
 * A variable value in the JSON binding of QTI values of the QTI 3 Best
 * Practices and Implementation Guide, Appendix C.
 */
export type QtiValue = Schemas.QtiValue;

/**
 * The item the candidate is at, as the candidate sees it: its markup
 * without what reveals a correct response, the responses recorded, and the
 * moves available.
 */
export type ItemView = Omit<
  Schemas.ItemView,
  StatusMember | "item" | "moves" | "responses"
> &
  AttemptStatus & {
    readonly item: ItemKey;
    readonly moves: AvailableMoves;
    readonly responses: Readonly<Record<ResponseId, QtiValue>>;
  };

/**
 * Responses to save to an item. A save based on a revision other than the
 * item session's current one is refused as stale.
 */
export type SaveResponses = Omit<
  Schemas.SaveResponses,
  "save" | "responses"
> & {
  readonly save: SaveId;
  readonly responses: Readonly<Record<ResponseId, QtiValue>>;
};

/**
 * The acknowledgement of a save, an upload, a play, or a comment: the item
 * session's revision after it, every response recorded for the item, and
 * the candidate's comment on it.
 */
export type SavedResponses = Omit<
  Schemas.SavedResponses,
  StatusMember | "item" | "responses"
> &
  AttemptStatus & {
    readonly item: ItemKey;
    readonly responses: Readonly<Record<ResponseId, QtiValue>>;
  };

/**
 * An upload of a file as the response to an upload or drawing interaction,
 * stating the revision of the item session it is based on and carrying a
 * save identifier, as a save does, the file's name, as the candidate's device
 * gives it, and the state that the recording interaction reports with its
 * recording, each from 1 to 255 characters.
 */
export interface UploadFile {
  readonly response: ResponseId;
  readonly save: SaveId;
  readonly revision: number;
  readonly name?: string;
  readonly state?: string;
}

/**
 * A play of the media of a media interaction, counted in the response the
 * interaction is bound to, stating the revision of the item session it is
 * based on and carrying a save identifier, as a save does.
 */
export type PlayMedia = Omit<Schemas.PlayMedia, "response" | "save"> & {
  readonly response: ResponseId;
  readonly save: SaveId;
};

/**
 * A comment on an item, in place of any saved before, stating the revision
 * of the item session it is based on and carrying a save identifier, as a
 * save does.
 */
export type SaveComment = Omit<Schemas.SaveComment, "save"> & {
  readonly save: SaveId;
};

/**
 * A move, stated from the item the candidate was at, so that a move made
 * from a position another connection has left is refused, and carrying an
 * identifier, as a save does, so that one sent again moves them once.
 */
export type MoveCandidate = Omit<
  Schemas.MoveCandidate,
  "save" | "from" | "item"
> & {
  readonly save: SaveId;
  readonly from: ItemKey;
  readonly item?: ItemKey;
};

/**
 * A submission of an item, based on a revision of its session and carrying an
 * identifier, as a save does, so that one sent again submits it once.
 */
export type SubmitItem = Omit<Schemas.SubmitItem, "save"> & {
  readonly save: SaveId;
};

/**
 * A request for a break, which carries an identifier, as a save does, so
 * that one sent again starts no other.
 */
export type TakeBreak = Omit<Schemas.TakeBreak, "save"> & {
  readonly save: SaveId;
};

/**
 * A return from the break that `break`, the save identifier of the request
 * that started it, names.
 */
export type ReturnFromBreak = Omit<Schemas.ReturnFromBreak, "break"> & {
  readonly break: SaveId;
};

/**
 * An item after its submission, whose `item_state` says whether it accepts
 * further responses: an adaptive item, or one allowing further attempts,
 * stays `interacting`.
 */
export type SubmittedItem = Omit<Schemas.SubmittedItem, StatusMember | "item"> &
  AttemptStatus & {
    readonly item: ItemKey;
  };

/**
 * What a move leads to: the item moved to, presented, or the attempt where it
 * presents no item: completed by a move out of its last test part, or awaiting
 * the opening of the next or a stage of an adaptive section.
 */
export type MoveOutcome = ItemView | AttemptStatus;

/**
 * What a candidate may see of a completed attempt besides the test feedback
 * shown at its end.
 */
export type ReviewPolicy = Schemas.ReviewPolicy;

/**
 * An item as the candidate reviews it: its markup and responses, the
 * catalog cards the attempt's PNP document selects in it and its stimuli,
 * and, where the review policy and its session control show solutions,
 * its correct responses and outcomes.
 */
export type ReviewedItem = Omit<
  Schemas.ReviewedItem,
  "item" | "responses" | "correct_responses"
> & {
  readonly item: ItemKey;
  readonly responses: Readonly<Record<ResponseId, QtiValue>>;
  readonly correct_responses?: Readonly<Record<ResponseId, QtiValue>>;
};

/**
 * What the candidate may see of a completed attempt: the test feedback
 * shown at its end, with the catalog cards the attempt's PNP document
 * selects in it, and the items the review policy and each item's session
 * control let the candidate review.
 */
export type AttemptReview = Omit<
  Schemas.AttemptReview,
  StatusMember | "items"
> &
  AttemptStatus & {
    readonly items: ReviewedItem[];
  };

/** Where an attempt stands. */
export type AttemptState = Schemas.AttemptState;

/** Why the candidate's position last changed. */
export type PositionChange = Schemas.PositionChange;

/**
 * A problem document, RFC 9457, with which the kernel refuses a request.
 */
export type Problem = Schemas.Problem;

/**
 * The kind of a problem, which a client acts on rather than on its
 * `detail`.
 */
export type ProblemCode = Schemas.ProblemCode;

/**
 * The constraint an interaction declares that a refused response breaks,
 * named for its QTI attribute, such as `min_choices` for `min-choices`,
 * which an entry of an `invalid_response` problem's `errors` gives.
 */
export type ResponseConstraint = Schemas.ResponseConstraint;
