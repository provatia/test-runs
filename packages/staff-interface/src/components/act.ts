/**
 * What a control does once it is used. A promise it gives is waited for by
 * nobody and never rejects: it is an operation's, which shows its refusal.
 */
export type Act<Given extends readonly unknown[] = []> = (
  ...given: Given
) => unknown;
