/**
 * What some content waits for until it is whole, such as the code of its
 * interactions, and asks for again where it did not come.
 */
export class Loads {
  readonly #unloaded: (error: unknown) => void;
  /** Each load asked for so far, by the function that asks for it. */
  readonly #asked = new Map<() => Promise<unknown>, Promise<unknown>>();
  /** The functions of those that failed, until they are asked again. */
  readonly #failed = new Set<() => Promise<unknown>>();

  /** `unloaded` hears of each load that fails, however late it began. */
  constructor(unloaded: (error: unknown) => void) {
    this.#unloaded = unloaded;
  }

  /**
   * Resolves once all that was asked for so far has loaded, and rejects with
   * the error of the first that fails to.
   */
  get loaded(): Promise<void> {
    return Promise.all(this.#asked.values()).then(() => undefined);
  }

  /** Asks for what `load` loads, once however often it is given. */
  waitFor(load: () => Promise<unknown>): void {
    if (!this.#asked.has(load)) {
      this.#ask(load);
    }
  }

  /** Asks again for all that failed. */
  loadAgain(): void {
    const failed = [...this.#failed];
    this.#failed.clear();
    for (const load of failed) {
      this.#ask(load);
    }
  }

  #ask(load: () => Promise<unknown>): void {
    const loading = load();
    this.#asked.set(load, loading);
    loading.catch((error: unknown) => {
      this.#failed.add(load);
      this.#unloaded(error);
    });
  }
}
