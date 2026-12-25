import { asError, StoreUnansweredError } from "./errors.js";

/**
 * How long a store of the device may take to answer. What the candidate gave
 * is sent after its write, and waits no longer for it. Safari has left
 * requests of IndexedDB unanswered for as long as the page was open
 * (https://bugs.webkit.org/show_bug.cgi?id=226547) or for half an hour
 * (https://bugs.webkit.org/show_bug.cgi?id=315804).
 */
const STORE_WAIT_MILLISECONDS = 5000;

/** The waits for one store of the device, which may never answer. */
export class StoreWait {
  readonly #onFailure: (failure: Error) => void;
  /** Whether the store owes an answer that took too long. */
  #isSilent = false;

  constructor(onFailure: (failure: Error) => void) {
    this.#onFailure = onFailure;
  }

  /**
   * What the store answers `request`, or `undefined` where it fails or takes
   * too long, which is reported. A store that took too long is not waited for
   * again, nor reported, until it answers.
   */
  async answer<T>(request: Promise<T>): Promise<T | undefined> {
    const heard = () => {
      this.#isSilent = false;
    };
    request.then(heard, heard);
    if (this.#isSilent) {
      return undefined;
    }
    let timer: ReturnType<typeof setTimeout> | undefined;
    try {
      return await Promise.race([
        request,
        new Promise<never>((_, reject) => {
          timer = setTimeout(() => {
            reject(new StoreUnansweredError());
          }, STORE_WAIT_MILLISECONDS);
        }),
      ]);
    } catch (error) {
      this.#fail(asError(error));
      return undefined;
    } finally {
      clearTimeout(timer);
    }
  }

  #fail(failure: Error): void {
    const isUnanswered = failure instanceof StoreUnansweredError;
    if (!isUnanswered || !this.#isSilent) {
      this.#onFailure(failure);
    }
    this.#isSilent = isUnanswered;
  }
}
