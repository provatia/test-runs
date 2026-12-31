/**
 * Client for the candidate endpoints of the Provatia kernel API: what a
 * candidate's player requests during an attempt. `docs/kernel-api/candidate.md`
 * describes the endpoints; the types are generated from the kernel's OpenAPI
 * description.
 *
 * @packageDocumentation
 */
export {
  CandidateClient,
  MAX_WAIT_SECONDS,
  MAX_COMMENT_BYTES,
  MAX_FILE_BYTES,
  MAX_STATE_BYTES,
  secondsOnWay,
  UNKNOWN_MEDIA_TYPE,
} from "./client.js";
export type { Connection, RequestOptions, Wait } from "./client.js";
export { ProblemError, UnexpectedResponseError } from "./errors.js";
export {
  pauseBeforeRetry,
  REQUEST_TIMEOUT_MILLISECONDS,
  WAIT_MARGIN_MILLISECONDS,
} from "./request-times.js";
export { safeExamBrowserHeaders } from "./safe-exam-browser.js";
export { jsonText, numberOf } from "./values.js";
export type {
  AttemptId,
  AttemptReview,
  AttemptState,
  AttemptStatus,
  AvailableMoves,
  CandidateBreaks,
  CandidateSession,
  CatalogCard,
  FileId,
  ItemKey,
  ItemView,
  MoveCandidate,
  MoveOutcome,
  PlayMedia,
  PositionChange,
  Problem,
  ProblemCode,
  QtiValue,
  RemainingTime,
  ResponseConstraint,
  ResponseId,
  ReturnFromBreak,
  ReviewedItem,
  ReviewPolicy,
  SaveComment,
  SavedResponses,
  SaveId,
  SaveResponses,
  SubmitItem,
  SubmittedItem,
  Supports,
  TakeBreak,
  UploadFile,
} from "./types.js";
