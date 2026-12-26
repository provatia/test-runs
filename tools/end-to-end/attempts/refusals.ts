/**
 * The kernel's refusals of the tests' requests: of a management
 * request, which `@provatia/kernel-testing` sends, and of a candidate's,
 * which `@provatia/kernel-client` sends.
 */
import { ProblemError } from "@provatia/kernel-client";
import { KernelRequestError } from "@provatia/kernel-testing/requests";

/** What `action` rejects with, or `undefined` when it resolves. */
async function rejection(action: Promise<unknown>): Promise<unknown> {
  return action.then(
    () => undefined,
    (thrown: unknown) => thrown,
  );
}

/**
 * The error a management request `action` rejects with, which must be the
 * kernel's refusal.
 */
export async function refusal(
  action: Promise<unknown>,
): Promise<KernelRequestError> {
  const error = await rejection(action);
  if (!(error instanceof KernelRequestError)) {
    throw new Error(`expected the kernel to refuse, and it ${String(error)}`);
  }
  return error;
}

/**
 * The problem a candidate's request `action` rejects with, which must be
 * the kernel's refusal.
 */
export async function candidateRefusal(
  action: Promise<unknown>,
): Promise<ProblemError> {
  const error = await rejection(action);
  if (!(error instanceof ProblemError)) {
    throw new Error(`expected the kernel to refuse, and it ${String(error)}`);
  }
  return error;
}
