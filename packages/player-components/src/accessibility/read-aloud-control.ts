import { asError } from "@provatia/attempt-controller";
import {
  html,
  nothing,
  type ReactiveController,
  type ReactiveControllerHost,
} from "lit";

import { RenderingFailedEvent } from "../events.js";
import type { Locale } from "../locales/locale.js";
import { type ActiveSupports, readAloudElement } from "./active-supports.js";
import { localeOf } from "./languages.js";

/** A component whose content the candidate may have read aloud. */
interface ReadAloudHost extends ReactiveControllerHost, HTMLElement {
  readonly supports: ActiveSupports;
  readonly suspended: boolean;
  readonly locale: Locale;
}

/** Stops the reading last started, as speech synthesis speaks one at a time. */
let stopReading: (() => void) | undefined;

/** Whether the browser was asked for its voices. */
let hasAskedForVoices = false;

/**
 * Has the browser look for the voices of the device, which it does once asked
 * for them, so that they are there at the first press and the first echo.
 */
function askForVoices(): void {
  if (!hasAskedForVoices) {
    hasAskedForVoices = true;
    speechSynthesis.getVoices();
  }
}

/**
 * The control of a component that reads its content aloud, and stops it,
 * while the supports turn read-aloud on. Reading ends as another control
 * starts to, as the supports turn it off, as a client suspends the attempt, and
 * as the component leaves the page. The code that reads loads once the candidate
 * asks for it; a failure to load it is reported with a `RenderingFailedEvent` of
 * the component. For which languages the device has no voice stands beneath the
 * control.
 */
export class ReadAloudControl implements ReactiveController {
  readonly #host: ReadAloudHost;
  readonly #roots: () => readonly (ParentNode | null | undefined)[];
  /** Aborts the reading, while there is one. */
  #reading: AbortController | undefined;
  /** The names of the languages that the last reading found no voice for. */
  #voiceless: readonly (string | undefined)[] = [];
  #wasSuspended = false;

  /** The control of `host`, which reads the content of `roots` in turn. */
  constructor(
    host: ReadAloudHost,
    roots: () => readonly (ParentNode | null | undefined)[],
  ) {
    this.#host = host;
    this.#roots = roots;
    host.addController(this);
  }

  hostUpdate(): void {
    const { supports, suspended } = this.#host;
    if (readAloudElement(supports) === undefined) {
      this.stop();
    } else {
      askForVoices();
      if (suspended && !this.#wasSuspended) {
        this.stop();
      }
    }
    this.#wasSuspended = suspended;
  }

  hostDisconnected(): void {
    this.stop();
  }

  /** Stops the reading, if there is one. */
  stop(): void {
    if (this.#reading !== undefined) {
      this.#reading.abort();
      this.#reading = undefined;
      this.#host.requestUpdate();
    }
  }

  /**
   * Stops the reading, and says no more what the device had no voice for, as
   * other content comes in place of what was read.
   */
  clear(): void {
    this.stop();
    if (this.#voiceless.length > 0) {
      this.#voiceless = [];
      this.#host.requestUpdate();
    }
  }

  /** The button that starts the reading, saying `start`, or stops it. */
  button(start: string) {
    const { locale, supports } = this.#host;
    const spoken = readAloudElement(supports);
    return spoken === undefined
      ? nothing
      : html`<button
            class="provatia-button"
            part="read-aloud"
            lang=${locale.language}
            @click=${() => {
              if (this.#reading === undefined) {
                this.#start(spoken);
              } else {
                this.stop();
              }
            }}
          >
            ${
              this.#reading === undefined
                ? start
                : locale.strings.readAloud.stop
            }
          </button>
          <div part="voiceless" role="status" lang=${locale.language}>
            ${this.#voiceless.map((language) => html`<span>${locale.strings.readAloud.noVoice(language)}</span> `)}
          </div>`;
  }

  /** The name of `language` in that of the interface, where it has one. */
  #nameOf(language: string | undefined): string | undefined {
    const tag = language && localeOf(language)?.language;
    return tag
      ? new Intl.DisplayNames([this.#host.locale.language], {
          type: "language",
        }).of(tag)
      : undefined;
  }

  /** Reads the content aloud at the settings of the element `spoken`. */
  #start(spoken: Element): void {
    stopReading?.();
    stopReading = () => this.stop();
    const reading = new AbortController();
    this.#reading = reading;
    this.#voiceless = [];
    this.#host.requestUpdate();
    void import("./read-aloud.js")
      .then(({ readAloud }) =>
        reading.signal.aborted
          ? undefined
          : readAloud(
              this.#roots().filter((root) => root != null),
              spoken,
              reading.signal,
              (language) => {
                const names = new Set(this.#voiceless);
                this.#voiceless = [...names.add(this.#nameOf(language))];
                this.#host.requestUpdate();
              },
            ),
      )
      .catch((error: unknown) => {
        this.#host.dispatchEvent(new RenderingFailedEvent(asError(error)));
      })
      .finally(() => {
        if (this.#reading === reading) {
          this.stop();
        }
      });
  }
}
