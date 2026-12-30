/** Whether the page is read in Safe Exam Browser, which gives it an API. */
export function isInSafeExamBrowser(): boolean {
  return "SafeExamBrowser" in globalThis;
}
