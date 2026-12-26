import type { ReactiveController, ReactiveControllerHost } from "lit";

import { ResponseDelayedEvent } from "../events.js";

/**
 * How long the candidate's input pauses before it is reported, which also ends
 * a run of typing that Undo takes back at once. Each report is a save: an
 * essay typed at 4 characters a second makes one in 5 seconds, where a report
 * of each key would make 20. Chosen, not measured. The pause is made here,
 * since the attempt controller writes each response it is given to the device
 * whole.
 */
export const PAUSE_MILLISECONDS = 1000;

/**
 * The longest an input waits for its report while more input follows it: the
 * most a candidate types again after a fault of the device. Chosen, not
 * measured.
 */
const MAX_DELAY_MILLISECONDS = 5000;

/** A component that reports a response after the input that changes it. */
type DelayingHost = ReactiveControllerHost & HTMLElement;

/**
 * The report of a response that changes with each key or point the
 * candidate enters, made once for a pause: 1 second after the last change,
 * and 5 seconds after the first change not reported; and at once when the
 * focus leaves the component, and when the page is hidden or about to be
 * left. A `ResponseDelayedEvent` tells the host of the first change not
 * reported. A component made read-only meanwhile, as while the attempt is
 * suspended, reports what was entered before.
 */
export class DelayedReport implements ReactiveController {
  readonly #host: DelayingHost;
  readonly #report: () => void;
  #isPending = false;
  #pause: ReturnType<typeof setTimeout> | undefined;
  #deadline: ReturnType<typeof setTimeout> | undefined;
  readonly #flush: () => void;
  readonly #flushWhenHidden: () => void;

  /** A report of the response of `host`, which `report` makes. */
  constructor(host: DelayingHost, report: () => void) {
    this.#host = host;
    this.#report = report;
    this.#flush = () => this.flush();
    this.#flushWhenHidden = () => {
      if (document.visibilityState === "hidden") {
        this.flush();
      }
    };
    host.addController(this);
    host.addEventListener("focusout", this.#flush);
  }

  /** Whether a change waits for its report. */
  get isPending(): boolean {
    return this.#isPending;
  }

  /** Has the change the candidate just made reported after a pause. */
  delay(): void {
    clearTimeout(this.#pause);
    this.#pause = setTimeout(this.#flush, PAUSE_MILLISECONDS);
    if (this.#isPending) {
      return;
    }
    this.#isPending = true;
    this.#deadline = setTimeout(this.#flush, MAX_DELAY_MILLISECONDS);
    document.addEventListener("visibilitychange", this.#flushWhenHidden);
    window.addEventListener("beforeunload", this.#flush);
    this.#host.dispatchEvent(new ResponseDelayedEvent());
  }

  /** Reports now the change that waits, if any. */
  flush(): void {
    if (!this.#isPending) {
      return;
    }
    this.cancel();
    this.#report();
  }

  /** Drops the report that waits, which another has taken the place of. */
  cancel(): void {
    clearTimeout(this.#pause);
    clearTimeout(this.#deadline);
    this.#isPending = false;
    document.removeEventListener("visibilitychange", this.#flushWhenHidden);
    window.removeEventListener("beforeunload", this.#flush);
  }

  /**
   * Drops what waits: the item renderer had it reported before it removed the
   * component, whose events reach the page no more.
   */
  hostDisconnected(): void {
    this.cancel();
  }
}
