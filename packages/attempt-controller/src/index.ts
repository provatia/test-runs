/**
 * Headless attempt controller: the state of an attempt and the candidate's
 * operations on it, run through the candidate endpoints of the kernel, for
 * any interface technology and with no DOM.
 *
 * @packageDocumentation
 */
export { ProblemError, UnexpectedResponseError } from "@provatia/kernel-client";
export type {
  AttemptId,
  AttemptReview,
  AttemptState,
  AttemptStatus,
  Connection,
  FileId,
  ItemKey,
  ItemView,
  PositionChange,
  Problem,
  ProblemCode,
  QtiValue,
  RemainingTime,
  ResponseConstraint,
  ResponseId,
  SaveId,
  Supports,
} from "@provatia/kernel-client";
export { AttemptController } from "./controller.js";
export type { Move, OpenOptions, SnapshotListener } from "./controller.js";
export {
  asError,
  ControllerClosedError,
  ItemNotOnScreenError,
  NoDeviceStoreError,
  StoreUnansweredError,
  UnreadableSavesError,
  UnsentResponseError,
} from "./errors.js";
export { fileValue, givenFile } from "./file-response.js";
export type { GivenFile } from "./file-response.js";
export type { Highlighting } from "./highlight-holding.js";
export {
  forgetHighlights,
  MAX_HIGHLIGHTS,
  MAX_NOTE_LENGTH,
} from "./highlights.js";
export type {
  HeldHighlight,
  Highlight,
  HighlightId,
  HighlightRegion,
} from "./highlights.js";
export { isQtiValue } from "./qti-value.js";
export type {
  AwaitedTestPart,
  Breaks,
  NamedTestPart,
  Refusal,
  SaveState,
  Snapshot,
} from "./snapshot.js";
export { forgetHeldResponses, memoryStore } from "./save-store.js";
export type { HeldSave, HeldSaves, SaveStore } from "./save-store.js";
