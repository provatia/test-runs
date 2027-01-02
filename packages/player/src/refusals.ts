/**
 * Which failures of what the candidate asked for are the kernel's answer, told
 * where the candidate goes on, and which the host is told of.
 */
import {
  ControllerClosedError,
  ItemNotOnScreenError,
  ProblemError,
} from "@provatia/attempt-controller";

/** Whether `error` refuses a play or a comment of what is no longer shown. */
export function isLateInput(error: unknown): boolean {
  return (
    error instanceof ItemNotOnScreenError ||
    error instanceof ControllerClosedError
  );
}

/**
 * Whether `error` is the kernel's refusal to submit an answer that breaks a
 * constraint, which the candidate is told of beside the interaction, rather
 * than a failure the host is told of.
 */
export function isBrokenConstraint(error: unknown): boolean {
  return (
    error instanceof ProblemError && error.problem.code === "invalid_response"
  );
}

/**
 * Whether `error` refuses a move that the test does not allow yet, or an end
 * that waits for an answer.
 */
export function isHeldBack(error: unknown): boolean {
  return (
    error instanceof ProblemError &&
    (error.problem.code === "move_not_available" ||
      error.problem.code === "items_unanswered")
  );
}

/** Whether `error` refuses what a pause of the test came before. */
export function isOvertaken(error: unknown): boolean {
  return (
    error instanceof ProblemError && error.problem.code === "attempt_suspended"
  );
}

/**
 * The seconds until a minimum time allows the move or the end that `error`
 * refuses, or `undefined` where it refuses nothing for a minimum time.
 */
export function secondsUntilAllowed(error: unknown): number | undefined {
  return error instanceof ProblemError &&
    error.problem.code === "minimum_time_not_elapsed"
    ? (error.problem.seconds_until_allowed ?? 0)
    : undefined;
}

/**
 * Whether `error` is the kernel's refusal of what the candidate asked for,
 * which the candidate is told of, rather than a failure the host is told
 * of: a problem other than the refusal of the candidate session token and
 * a failure of the kernel.
 */
export function isRefusal(error: unknown): boolean {
  return (
    error instanceof ProblemError && error.status !== 401 && error.status < 500
  );
}
