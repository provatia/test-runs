/**
 * The components of a player that no first question needs, which
 * `loadLaterComponents` loads: the page before the end, the comment on an
 * item, its submission, the feedback of an item and of the test, and the
 * review. Importing this module defines them, and has the notices heard where
 * their status does not reach.
 */
import "./heard-notices.js";

export { LATER_WORDS } from "../locales/later-words.js";
export { ProvatiaAnswerCheck } from "./answer-check.js";
export { ProvatiaComment } from "./comment.js";
export { ProvatiaModalFeedback } from "./modal-feedback.js";
export { ProvatiaReview } from "./review.js";
export { ProvatiaSubmission } from "./submission.js";
export { ProvatiaTestFeedback } from "./test-feedback.js";
