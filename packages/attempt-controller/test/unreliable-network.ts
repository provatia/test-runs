/**
 * A network between a page and a stand-in for the kernel that loses,
 * delays, and doubles requests and answers, and so lets them overtake each
 * other, and that answers in the kernel's place. A request on its way reaches
 * the kernel though its page has closed.
 */
/** What the network does to a request; its times are in milliseconds. */
export interface Fate {
  /** How long the request takes to the kernel; it never arrives without. */
  readonly there: number | undefined;
  /** How long after the first a second copy arrives, if one does. */
  readonly again: number | undefined;
  /** How long the answer takes to the page; it never arrives without. */
  readonly back: number | undefined;
  /**
   * The status with which an intermediary answers, with a page of its own, in
   * place of whatever would arrive, if one does.
   */
  readonly instead?: number | undefined;
}

/** Carried at once, there and back. */
export const PROMPT: Fate = { there: 0, again: undefined, back: 0 };

const elapsed = (milliseconds: number) =>
  new Promise<void>((resolve) => {
    setTimeout(resolve, milliseconds);
  });

export class UnreliableNetwork {
  readonly #answer: typeof fetch;
  readonly #fates: Fate[];

  /**
   * A network to the kernel that gives `answer`, which does to each request
   * what the next of `fates` says, and carries the later ones promptly.
   */
  constructor(answer: typeof fetch, fates: readonly Fate[]) {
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
      const answer = () => this.#answer(input, { ...init, signal: null });
      const { there, again, back, instead } = this.#fates.shift() ?? PROMPT;
      const carry = async () => {
        if (there === undefined) {
          throw new TypeError("Failed to fetch");
        }
        await elapsed(there);
        if (again !== undefined) {
          void elapsed(again).then(answer);
        }
        const answered = await answer();
        if (back === undefined) {
          throw new TypeError("Failed to fetch");
        }
        await elapsed(back);
        return answered;
      };
      const carried = carry();
      const arriving =
        instead === undefined
          ? carried
          : carried
              .catch(() => undefined)
              .then(
                () =>
                  new Response("<html></html>", {
                    status: instead,
                    headers: { "Content-Type": "text/html" },
                  }),
              );
      arriving.then(resolve, reject);
    });
}
