/**
 * A network between a page and a stand-in for the kernel that loses,
 * delays, and doubles requests and answers, and so lets them overtake each
 * other. A request on its way reaches the kernel though its page has closed.
 */
import type { ReceivedRequest } from "./recording-kernel.ts";

/** What the network does to a request; its times are in milliseconds. */
export interface Fate {
  /** How long the request takes to the kernel; it never arrives without. */
  readonly there: number | undefined;
  /** How long after the first a second copy arrives, if one does. */
  readonly again: number | undefined;
  /** How long the answer takes to the page; it never arrives without. */
  readonly back: number | undefined;
}

const PROMPT: Fate = { there: 0, again: undefined, back: 0 };

const elapsed = (milliseconds: number) =>
  new Promise<void>((resolve) => {
    setTimeout(resolve, milliseconds);
  });

export class UnreliableNetwork {
  readonly #answer: (request: ReceivedRequest) => Promise<Response>;
  readonly #fates: Fate[];

  /**
   * A network to the kernel that gives `answer`, which does to each request
   * what the next of `fates` says, and carries the later ones promptly.
   */
  constructor(
    answer: (request: ReceivedRequest) => Promise<Response>,
    fates: readonly Fate[],
  ) {
    this.#answer = answer;
    this.#fates = [...fates];
  }

  /** Carries every request from now on promptly. */
  recover(): void {
    this.#fates.length = 0;
  }

  readonly fetch = (
    input: RequestInfo | URL,
    init?: RequestInit,
  ): Promise<Response> =>
    new Promise((resolve, reject) => {
      init?.signal?.addEventListener("abort", () => {
        reject(new DOMException("the request was aborted", "AbortError"));
      });
      const request = {
        method: init?.method ?? "GET",
        url: new URL(input instanceof Request ? input.url : input),
        body:
          typeof init?.body === "string"
            ? (JSON.parse(init.body) as unknown)
            : undefined,
      };
      const { there, again, back } = this.#fates.shift() ?? PROMPT;
      const carry = async () => {
        if (there === undefined) {
          throw new TypeError("Failed to fetch");
        }
        await elapsed(there);
        if (again !== undefined) {
          void elapsed(again).then(() => this.#answer(request));
        }
        const answer = await this.#answer(request);
        if (back === undefined) {
          throw new TypeError("Failed to fetch");
        }
        await elapsed(back);
        return answer;
      };
      carry().then(resolve, reject);
    });
}
