import { fileValue } from "@provatia/attempt-controller";
import { MAX_FILE_BYTES, type QtiValue } from "@provatia/kernel-client";
import { css, html, nothing } from "lit";

import { valuesOf } from "../content/response-values.js";
import { ResponseDelayedEvent, ResponseKeptEvent } from "../events.js";
import type { Locale } from "../locales/locale.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "./interaction-element.js";

/**
 * Whether a file of the media type `type` is one of `accepted`, media types
 * or patterns of a whole type, as `image/*`, compared without regard to
 * case; any type is accepted where `accepted` is empty.
 */
function isAccepted(type: string, accepted: readonly string[]): boolean {
  const lower = type.toLowerCase();
  return (
    accepted.length === 0 ||
    accepted.some((pattern) => {
      const expected = pattern.toLowerCase();
      return expected.endsWith("/*")
        ? lower.startsWith(expected.slice(0, -1))
        : lower === expected;
    })
  );
}

/**
 * `file` with the type among `accepted` that is called after the extension of
 * its name, as `application/x-ipynb+json` is, where the browser knows none for
 * it, as for ".ipynb" on macOS; otherwise as it is.
 */
function typed(file: File, accepted: readonly string[]): File {
  const extension = /\.([\w-]+)$/.exec(file.name)?.[1]?.toLowerCase();
  const type =
    file.type === "" && extension !== undefined
      ? accepted.find(
          (named) =>
            /\/(?:x-)?([^+]+)/.exec(named.toLowerCase())?.[1] === extension,
        )
      : undefined;
  return type === undefined ? file : new File([file], file.name, { type });
}

/**
 * Why a file chosen is refused: its media type, its size, or a failure to
 * read it.
 */
type Refusal = "type" | "size" | "unreadable";

/** The bytes of a megabyte. */
const MEGABYTE_BYTES = 1_000_000;

/** What states each refusal, of the strings of the upload interaction. */
const REFUSALS: Readonly<
  Record<Refusal, (strings: Locale["strings"]["upload"]) => string>
> = {
  type: ({ refused }) => refused,
  size: ({ tooLarge }) => tooLarge(MAX_FILE_BYTES / MEGABYTE_BYTES),
  unreadable: ({ unreadable }) => unreadable,
};

/**
 * The upload interaction: the candidate chooses a file, of one of the
 * media types the interaction's `type` lists where it lists any, which the
 * response holds with its name, its media type, and its bytes. A file of
 * another type, one larger than the kernel accepts, and one the browser
 * cannot read are each refused with a message, and the file chosen before
 * stays. A status tells that a file is being read, and then its name; a file
 * chosen later replaces one still being read.
 */
class ProvatiaUploadInteraction extends InteractionElement {
  static override styles = [
    INTERACTION_STYLES,
    css`
      :host {
        display: block;
      }
      .upload {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: var(--provatia-semantic-space-gap-medium);
      }
      input {
        font: inherit;
      }
      .chosen {
        overflow-wrap: anywhere;
      }
    `,
  ];

  /** Why the last file chosen was refused, if it was. */
  #refusal: Refusal | undefined;
  /** Counts the answers given, by which a file read too late is told. */
  #choices = 0;
  /** Whether a file is being read. */
  #isReading = false;
  /** Settles once every file chosen is read, or cannot be. */
  #reading: Promise<unknown> = Promise.resolve();

  /** Resolves once a file being read is recorded. */
  async readResponse(): Promise<void> {
    await this.#reading;
  }

  /**
   * Records `value`, no file or the one that the control beneath restores, in
   * place of a file still being read.
   */
  override respond(value: QtiValue): void {
    this.#choices += 1;
    this.#isReading = false;
    this.#refusal = undefined;
    super.respond(value);
  }

  /** The media types the interaction accepts, none for any (INT-136). */
  get #accepted(): string[] {
    const types = (this.interaction.getAttribute("type") ?? "")
      .split(/\s+/)
      .filter((type) => type !== "");
    return types.includes("*/*") ? [] : types;
  }

  /** The file chosen, if any, with its bytes where the page holds them. */
  get #chosen(): { name?: string; data?: string } | undefined {
    const [file] = valuesOf(this.response, "file") as {
      name?: string;
      data?: string;
    }[];
    return file;
  }

  /**
   * Records the file chosen in `input`, unless it is refused, once its
   * bytes are read, if nothing else was answered meanwhile.
   */
  async #choose(input: HTMLInputElement): Promise<void> {
    const [chosen] = input.files ?? [];
    input.value = "";
    if (chosen === undefined) {
      return;
    }
    const file = typed(chosen, this.#accepted);
    this.#refusal = !isAccepted(file.type, this.#accepted)
      ? "type"
      : file.size > MAX_FILE_BYTES
        ? "size"
        : undefined;
    this.requestUpdate();
    if (this.#refusal !== undefined) {
      return;
    }
    this.#choices += 1;
    const choice = this.#choices;
    this.#isReading = true;
    this.dispatchEvent(new ResponseDelayedEvent());
    let value: QtiValue | undefined;
    try {
      value = await fileValue(file, file.name);
    } catch {
      // The browser cannot read the file, as when it was removed after it
      // was chosen: the refusal shows, and the file chosen before stays.
    }
    if (choice !== this.#choices) {
      return;
    }
    this.#isReading = false;
    this.requestUpdate();
    if (value === undefined) {
      this.#refusal = "unreadable";
      // The answer told of is the one before, unless the kernel alone has it.
      const before = this.#chosen;
      if (before !== undefined && before.data === undefined) {
        this.dispatchEvent(new ResponseKeptEvent());
        return;
      }
      value = this.response ?? { base: null };
    }
    this.report(value);
  }

  protected override render() {
    const strings = this.locale.strings.upload;
    const { name: chosen, data } = this.#chosen ?? {};
    const accepted = this.#accepted;
    return html` ${this.promptTemplate()}
      <input
        id="file"
        type="file"
        hidden
        accept=${accepted.length === 0 ? nothing : accepted.join(",")}
        @change=${(event: Event) => {
          this.#reading = Promise.all([
            this.#reading,
            this.#choose(event.currentTarget as HTMLInputElement),
          ]);
        }}
      />
      <div class="upload">
        <button
          class="provatia-button"
          id="choose"
          lang=${this.locale.language}
          aria-disabled=${this.readOnly ? "true" : nothing}
          aria-describedby=${this.hasPrompt ? "prompt" : nothing}
          @click=${() => {
            if (!this.readOnly) {
              this.renderRoot.querySelector<HTMLInputElement>("#file")?.click();
            }
          }}
        >
          ${strings.choose}
        </button>
        <span class="chosen" role="status">
          ${
            this.#isReading
              ? html`<span lang=${this.locale.language}
                  >${strings.reading}</span
                >`
              : chosen === undefined
                ? nothing
                : html`<bdi lang=${this.locale.language}>${strings.chosen}</bdi>
                    <bdi>${chosen}</bdi>`
          }
        </span>
      </div>
      ${
        this.#refusal === undefined
          ? nothing
          : html`<p role="alert" lang=${this.locale.language}>
              <bdi>${REFUSALS[this.#refusal](strings)}</bdi>
            </p>`
      }
      ${this.clearTemplate(() => (data === undefined ? undefined : this.response))}
      ${this.messagesTemplate()}`;
  }
}

customElements.define("provatia-upload-interaction", ProvatiaUploadInteraction);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-upload-interaction": ProvatiaUploadInteraction;
  }
}
