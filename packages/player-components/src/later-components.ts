/**
 * The components of a player that no first question needs, which
 * `loadLaterComponents` loads: the page before the end, the comment on an
 * item, the feedback of an item and of the test, and the review. Importing
 * this module defines them.
 */
export { LATER_WORDS } from "./locales/later-words.js";
export { ProvatiaAnswerCheck } from "./shell/answer-check.js";
export { ProvatiaComment } from "./shell/comment.js";
export { ProvatiaModalFeedback } from "./shell/modal-feedback.js";
export { ProvatiaReview } from "./shell/review.js";
export { ProvatiaTestFeedback } from "./shell/test-feedback.js";
