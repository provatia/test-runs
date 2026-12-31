import type { ItemView, QtiValue } from "@provatia/kernel-client";
import { SEMANTIC_TOKENS } from "@provatia/tokens";
import {
  css,
  html,
  nothing,
  type PropertyValues,
  type TemplateResult,
} from "lit";

import { activeMembers } from "../../accessibility/active-members.js";
import { languageOf } from "../../accessibility/languages.js";
import { contentStylesheets } from "../../content/content-stylesheets.js";
import type { RenderContext } from "../../content/registry.js";
import { isSame, responseOf } from "../../content/response-values.js";
import {
  InteractionConstructionError,
  UnreadableResponseError,
} from "../../errors.js";
import {
  RenderingFailedEvent,
  ResponseChangedEvent,
  ResponseKeptEvent,
  SubmitItemEvent,
} from "../../events.js";
import { DelayedReport } from "../delayed-report.js";
import {
  INTERACTION_STYLES,
  InteractionElement,
} from "../interaction-element.js";
import type {
  ItemStatus,
  PortableCustomInteractionComponent,
} from "../renderer.js";
import {
  frameDocument,
  moduleLocation,
  type Writing,
} from "./frame-document.js";
import {
  type Construct,
  type Current,
  type FrameMessage,
  frameMessage,
  type PlayerMessage,
  type RenderingProperties,
  type Reported,
  type Validity,
} from "./messages.js";

/**
 * How long the component waits for the frame to answer a question, such
 * as whether the interaction's response is valid, in milliseconds: the
 * second of `specs/player/portable-custom-interactions` "Unanswered
 * validity check". The frame answers as its next task, so only a frame
 * that no longer answers, as one that navigated to another document or
 * runs content that does not return, makes the component wait so long.
 */
const ANSWER_WAIT_MILLISECONDS = 1000;

/**
 * How long an interaction may take to say that it is ready, beyond the waits
 * of its modules, before the candidate is told that it does not start: one may
 * load much of its own first, on a slow network.
 */
const READY_WAIT_MILLISECONDS = 30_000;

/**
 * The media features the theme's variants follow, as the stylesheet of
 * `@provatia/tokens` declares them.
 */
const THEME_MEDIA = [
  "(prefers-color-scheme: dark)",
  "(prefers-contrast: more)",
];

/**
 * The values that `held`, a response or a part of one, holds: a file by its
 * name, or its media type without one, and a field of a record without the name
 * that content gave it. Of its form, which content's code chooses, only the
 * outermost member is certain.
 */
function valuesIn(held: unknown): unknown[] {
  if (typeof held !== "object") {
    return [held];
  }
  const { mime, name, ...parts } = { ...held } as Record<string, unknown>;
  return mime ? [name ?? mime] : Object.values(parts).flatMap(valuesIn);
}

/** A question the component asks the frame, by the type of its message. */
type Question = "validate" | "read" | "complete";

/** An answer of the frame to a question. */
type Answer = Validity | Current;

/** What the item view gives a portable custom interaction. */
type PortableInteraction = ItemView["portable_custom_interactions"][number];

/** The frame of an interaction: its document, and what it constructs. */
interface Frame {
  readonly document: string;
  readonly construct: Construct;
}

/** What the frame of an interaction is built from besides its element. */
interface FrameSource extends Pick<
  Construct,
  "markup" | "configuration" | "state"
> {
  readonly portable: PortableInteraction | undefined;
  readonly base: URL;
  readonly writing: Writing;
}

/**
 * `element` and its content as HTML elements of the same names and
 * attributes: the content of a `template`, which may hold any HTML markup.
 */
function htmlCopy(element: Element): Element {
  const copy = document.createElement(element.localName);
  for (const { name, value } of element.attributes) {
    copy.setAttribute(name, value);
  }
  for (const child of element.childNodes) {
    if (child instanceof Element) {
      copy.append(htmlCopy(child));
    } else if (child.nodeType === Node.TEXT_NODE) {
      copy.append(child.textContent ?? "");
    }
  }
  return copy;
}

/**
 * The HTML of the `qti-interaction-markup` of `interaction`, rendered in
 * `context` as the item renderer renders content, and the content of each
 * `template` it holds copied into a `template` element.
 */
function interactionMarkup(
  interaction: Element,
  context: RenderContext,
): string {
  const markup = interaction.querySelector(":scope > qti-interaction-markup");
  if (markup === null) {
    return "";
  }
  const templates = [...markup.children].filter(
    (child) => child.localName === "template",
  );
  const holder = document.createElement("div");
  holder.append(context.renderChildren(markup, templates));
  for (const template of templates) {
    const copy = document.createElement("template");
    copy.content.append(...htmlCopy(template).childNodes);
    holder.append(copy);
  }
  return holder.innerHTML;
}

/**
 * The frame of the interaction `interaction` from `source`: RequireJS loads
 * each module from its primary location, and from its fallback when that fails
 * or sends nothing for the seconds the item view gives it, and looks up any
 * other module by its path in the package of the interaction's first module,
 * as a file which that module loads. The modules loaded first are the one the
 * interaction's `module` names, and otherwise every module it declares. Each
 * module URL the item view gives ends in `.js`, which the kernel appends to a
 * location of a package that names none, so a path RequireJS is given leaves it
 * out, as RequireJS appends it again. Throws an `InteractionConstructionError`
 * when the item view gives the interaction no module, or its first at a URL
 * that is not the kernel's of a module.
 */
function frameOf(interaction: Element, source: FrameSource): Frame {
  const { portable, base, writing, ...given } = source;
  const modules = Object.entries(portable?.modules ?? {}).map(
    ([name, { primary, fallback }]) =>
      [
        name,
        [primary, fallback]
          .filter((location) => location !== undefined)
          .map(({ url, wait_seconds }) => ({
            url: new URL(url, base),
            waitSeconds: wait_seconds,
          })),
      ] as const,
  );
  const locations = modules.flatMap(([, located]) => located);
  const [first] = locations.map(({ url }) => url);
  if (first === undefined) {
    throw new InteractionConstructionError(
      `the interaction bound to ${given.configuration.responseIdentifier} is given no module`,
    );
  }
  const { route, root } = moduleLocation(first);
  const main = interaction.getAttribute("module");
  return {
    document: frameDocument(route, base, writing),
    construct: {
      ...given,
      type: "construct",
      baseUrl: root,
      paths: Object.fromEntries(
        modules.map(([name, located]) => [
          name,
          located.map(({ url }) => url.href.replace(/\.js$/, "")),
        ]),
      ),
      waits: Object.fromEntries(
        locations.map(({ url, waitSeconds }) => [url.href, waitSeconds]),
      ),
      modules: main === null ? modules.map(([name]) => name) : [main],
      typeIdentifier:
        interaction.getAttribute("custom-interaction-type-identifier") ?? "",
      classes: interaction.getAttribute("class") ?? "",
      stylesheets: contentStylesheets([interaction], base).links.map(
        ({ outerHTML }) => outerHTML,
      ),
    },
  };
}

/**
 * Calls `changed` whenever the variant of the theme may change at
 * `element`: when `data-provatia-variant` changes on it or on an element
 * around it, across the shadow roots it is in, or when a media feature the
 * variants follow changes. Returns what stops watching.
 */
function watchTheme(element: Element, changed: () => void): () => void {
  const variants = new MutationObserver(changed);
  for (
    let at: Node | null = element;
    at !== null;
    at = at instanceof ShadowRoot ? at.host : at.parentNode
  ) {
    if (at instanceof Element) {
      variants.observe(at, { attributeFilter: ["data-provatia-variant"] });
    }
  }
  const watching = new AbortController();
  for (const query of THEME_MEDIA) {
    matchMedia(query).addEventListener("change", changed, {
      signal: watching.signal,
    });
  }
  return () => {
    variants.disconnect();
    watching.abort();
  };
}

/**
 * The portable custom interaction, run in a frame of its own: a sandbox
 * that allows scripts alone, which places the frame in an opaque origin,
 * so that the content's code reaches neither the page around it, its
 * storage, its cookies, nor the candidate session token. The frame's
 * document carries a content security policy that limits what it loads to
 * the kernel's asset route, and RequireJS, which loads the interaction's
 * modules from the asset URLs the item view gives. The component and the
 * frame exchange messages through a port of their own.
 *
 * The interaction is constructed through the bridge
 * `qtiCustomInteractionContext`, in an element holding its markup, with what
 * section 3.7.12.7.1 of the QTI 3 Best Practices and Implementation Guide
 * lists: its properties, the values of the variables it binds and of its
 * response, or NULL before one is recorded, its response's identifier, the
 * item's status, and the state it last reported. Each `qti-interaction-changed`
 * it sends, once for a pause as typing gives one for each key, and its call of
 * ondone, is reported as a `ResponseChangedEvent` with what its `getResponse`
 * returns, NULL while it returns nothing, and its state, but for one that
 * cannot be read, of which the candidate and the host are told; ondone then
 * asks the host to submit the item, as an end-attempt interaction does, unless
 * the interaction is being removed. The state onready gives, that of a change
 * to no response where there was none, and the response and state read before
 * the item is left or the interaction removed, are
 * reported where they differ from those last reported; while the item is
 * read-only, or its status is other than `interacting`, nothing is reported or
 * submitted. A change of the item's status is passed to its
 * `setRenderingProperties`, and a component moved in the page constructs the
 * interaction again. The frame is given the values of the theme's tokens again
 * whenever the supports, the variant named around the component, or a media
 * feature the variants follow change. An interaction given another response or
 * state than its own, as one that another page has recorded since, is
 * constructed again with it.
 */
class ProvatiaPortableCustomInteraction
  extends InteractionElement
  implements PortableCustomInteractionComponent
{
  static override properties = {
    ...InteractionElement.properties,
    portable: { attribute: false },
    state: { attribute: false },
    status: { attribute: false },
  };

  static override styles = [
    INTERACTION_STYLES,
    css`
      :host {
        display: block;
      }
      /* The height of the viewport is to the content that of the page, as it
         would be without a frame: the frame is as high, or as high as its
         content where that is higher, and is cut off where the content
         ends. An empty graphic as high as the content holds its place. */
      [part="frame"] {
        position: relative;
        overflow: clip;
      }
      svg {
        display: block;
      }
      iframe {
        position: absolute;
        inset: 0;
        width: 100%;
        height: 100vh;
        min-height: 100%;
        border: 0;
      }
      [role="alert"] {
        margin-block-start: var(--provatia-semantic-space-gap-medium);
      }
    `,
  ];

  declare portable: PortableInteraction | undefined;

  declare state: string | undefined;

  declare status: ItemStatus;

  /**
   * Settles once the interaction has called onready, and rejects with an
   * `InteractionConstructionError` when it cannot be constructed.
   */
  constructed: Promise<void>;

  /** Settles {@link constructed}, until that has rejected. */
  #construction:
    | {
        readonly resolve: () => void;
        readonly reject: (reason: unknown) => void;
      }
    | undefined;
  /** The interaction's frame, once the component has its data. */
  #frame: Frame | undefined;
  /** The response and the state the interaction has. */
  #own: readonly unknown[] = [];
  /** The port the component holds of its channel to the frame. */
  #port: MessagePort | undefined;
  /** Whether the interaction has called onready. */
  #isReady = false;
  /** Tells the candidate that the interaction does not start. */
  #starting: ReturnType<typeof setTimeout> | undefined;
  /** Whether the last question whether the response is valid got no answer. */
  #isUnchecked = false;
  /** The change last told of, until it is reported. */
  #changed: Reported | undefined;
  readonly #delayed = new DelayedReport(this, () => {
    const { response, state } = this.#changed ?? {};
    if (this.#isNone(response) && this.#isNone(this.response)) {
      // As of one that tells of a change as it starts, before any answer.
      this.#reportChange(response, state);
      this.dispatchEvent(new ResponseKeptEvent());
    } else {
      this.#report(response, state);
    }
  });
  /** The rendering properties the interaction was last told, as their JSON. */
  #told: string | undefined;
  /** The number of the next question asked of the frame. */
  #nextRequest = 0;
  /**
   * What takes the frame's answer to each question still waited for, by
   * the question's number.
   */
  readonly #answers = new Map<number, (answer: Answer) => void>();
  /** What `complete` returns, once it is first called. */
  #completion: Promise<void> | undefined;
  /**
   * What the candidate is told is wrong, that the interaction has not started
   * or what is wrong with the response last reported, with the language of the
   * locale where the locale gave it, or none where the content's message
   * inherits the content's.
   */
  #alert:
    | { readonly text: string | TemplateResult; readonly lang?: string }
    | undefined;
  /** The height the interaction's content reports, in CSS pixels, once it does. */
  #height: number | undefined;
  /** Stops watching the theme around the component, while it is connected. */
  #unwatchTheme: (() => void) | undefined;

  constructor() {
    super();
    this.portable = undefined;
    this.state = undefined;
    this.status = "interacting";
    this.constructed = this.#awaitConstruction();
  }

  /**
   * Has the interaction constructed again where it could not be, and gives
   * {@link constructed}.
   */
  construct(): Promise<void> {
    if (this.#construction === undefined) {
      this.constructed = this.#awaitConstruction();
      // Moved in the page, if only to its own place, it is constructed again.
      this.replaceWith(this);
    }
    return this.constructed;
  }

  /**
   * Asks the interaction whether its response is valid, through the bridge's
   * `checkValidity`, and shows the message of its `getCustomValidityMessage`,
   * which asks the interaction's `getCustomValidity`, or the locale's for an
   * invalid response when that is empty, when it is not. An interaction not
   * constructed cannot tell its response invalid; one whose frame does not
   * answer within `ANSWER_WAIT_MILLISECONDS` is taken as invalid, with the
   * locale's message that it did not answer, so that its item is not submitted
   * with a response the interaction might refuse; but not a second time in a
   * row, as one that no longer runs would hold the candidate at its item for
   * good.
   */
  async reportValidity(): Promise<boolean> {
    if (!this.#isReady) {
      return true;
    }
    const answer = await this.#ask("validate");
    if (answer?.type !== "validity") {
      if (this.#isUnchecked) {
        return true;
      }
      this.#isUnchecked = true;
      this.#warn(this.locale.strings.portableCustom.unanswered);
      return false;
    }
    this.#isUnchecked = false;
    const { valid, message } = answer;
    if (valid || message !== "") {
      this.#alert = valid ? undefined : { text: message };
      this.requestUpdate();
    } else {
      this.#warn(this.locale.strings.portableCustom.invalid);
    }
    return valid;
  }

  /**
   * Reads the interaction's response and state through its `getResponse`
   * and `getState`, and reports those that changed since it last reported
   * them; resolves once they are read, or once the frame has not answered
   * within `ANSWER_WAIT_MILLISECONDS`.
   */
  readResponse(): Promise<void> {
    return this.#read("read");
  }

  /**
   * Has the frame read the interaction's response and state, reported as
   * `readResponse` reports them, and then call its oncompleted; resolves
   * once the frame acknowledges it, or after `ANSWER_WAIT_MILLISECONDS`.
   */
  complete(): Promise<void> {
    this.#completion ??= this.#read("complete").then(() => {
      // A change it told of as it completed came before its answer.
      this.#delayed.flush();
    });
    return this.#completion;
  }

  override connectedCallback(): void {
    super.connectedCallback();
    // A frame moved in the page loads its document again, with neither a
    // port nor an interaction, which the next update builds anew.
    this.requestUpdate();
    this.#unwatchTheme = watchTheme(this, () => this.#present());
  }

  override disconnectedCallback(): void {
    super.disconnectedCallback();
    this.#unwatchTheme?.();
    // Removing the frame ends the document in it, and the interaction with
    // it; the frame is built again, with the state last reported, if the
    // component is connected again.
    this.#port?.close();
    this.#port = undefined;
    this.#isReady = false;
    this.#isUnchecked = false;
    this.#stopWaiting();
    this.#frame = undefined;
  }

  protected override willUpdate(changed: PropertyValues<this>): void {
    super.willUpdate(changed);
    if (changed.has("status")) {
      // What was typed last counts before it is told.
      this.#delayed.flush();
      // A closed interaction is hidden from a screen reader.
      this.tell(({ strings }) => {
        const given = valuesIn(this.response).join(", ");
        return this.status !== "closed"
          ? ""
          : given
            ? strings.portableCustom.answer(given)
            : strings.answer.none;
      });
      // From the frame to what stands around it: a field would take keys on.
      const { activeElement } = this.renderRoot as ShadowRoot;
      activeElement?.parentElement?.focus();
    }
    if (this.#frame === undefined) {
      this.#own = [this.response, this.state];
      this.#told = JSON.stringify(this.#renderingProperties);
      try {
        this.#frame = frameOf(this.interaction, {
          portable: this.portable,
          base: this.context.base,
          writing: {
            language: languageOf(this),
            direction: getComputedStyle(this).direction,
          },
          markup: interactionMarkup(this.interaction, this.context),
          configuration: {
            properties: this.portable?.properties ?? {},
            templateVariables: this.portable?.template_variables ?? {},
            contextVariables: this.portable?.context_variables ?? {},
            boundTo: this.response ?? this.#none,
            responseIdentifier: this.responseIdentifier,
            status: this.status,
          },
          state: this.state,
        });
      } catch (error) {
        this.#fail(error);
      }
    }
  }

  protected override updated(changed: PropertyValues<this>): void {
    if (changed.has("supports")) {
      this.#present();
    }
    this.#tellRenderingProperties();
    // A change the candidate has made since is reported, over what is given.
    if (
      !this.#delayed.isPending &&
      [this.response, this.state].some(
        (given, index) =>
          given !== undefined && !isSame(given, this.#own[index]),
      )
    ) {
      // Moved in the page, if only to its own place, it is constructed again.
      this.replaceWith(this);
    }
  }

  /** The active supports and the item's status, as the interaction has them. */
  get #renderingProperties(): RenderingProperties {
    return {
      pnp: { "access-for-all-pnp": activeMembers(this.supports) },
      status: this.status,
    };
  }

  /**
   * Passes the rendering properties to the interaction's
   * `setRenderingProperties`, once it is constructed, when they differ from
   * those it was last told.
   */
  #tellRenderingProperties(): void {
    const properties = this.#renderingProperties;
    const told = JSON.stringify(properties);
    if (!this.#isReady || told === this.#told) {
      return;
    }
    this.#told = told;
    this.#port?.postMessage({
      type: "render",
      properties,
    } satisfies PlayerMessage);
  }

  /**
   * Passes the frame the presentation of the page around it: the values
   * of the theme's semantic tokens at the component and its text's
   * appearance, which the candidate's supports may change.
   */
  #present(): void {
    const style = getComputedStyle(this);
    this.#port?.postMessage({
      type: "present",
      presentation: {
        tokens: Object.fromEntries(
          SEMANTIC_TOKENS.map((name) => [name, style.getPropertyValue(name)]),
        ),
        fontSize: style.fontSize,
        letterSpacing: style.letterSpacing,
        wordSpacing: style.wordSpacing,
      },
    } satisfies PlayerMessage);
  }

  /**
   * Opens the channel to the frame whose document has loaded and tells it
   * what to construct, once: a later load is of a document the frame
   * navigated to, which is not the interaction's.
   */
  #connect(frame: HTMLIFrameElement, construct: Construct): void {
    if (this.#port !== undefined) {
      return;
    }
    const channel = new MessageChannel();
    this.#port = channel.port1;
    this.#port.onmessage = (event: MessageEvent) => {
      this.#receive(frameMessage(event.data));
    };
    // The frame's origin is opaque, which no target origin but "*" names;
    // the message carries only the port, which the bootstrap takes before
    // the content's code runs.
    frame.contentWindow?.postMessage(null, "*", [channel.port2]);
    this.#port.postMessage(construct);
    this.#present();
    const waits = Object.values(construct.waits).reduce(
      (total, seconds) => total + seconds * 1000,
      READY_WAIT_MILLISECONDS,
    );
    this.#starting = setTimeout(() => {
      this.#warn(this.locale.strings.portableCustom.silent);
      this.dispatchEvent(
        new RenderingFailedEvent(
          new InteractionConstructionError(
            `the interaction bound to ${this.responseIdentifier} has not called onready`,
          ),
        ),
      );
    }, waits);
  }

  /** Waits no more for the interaction to say that it is ready. */
  #stopWaiting(): void {
    clearTimeout(this.#starting);
    this.#alert = undefined;
    this.requestUpdate();
  }

  #awaitConstruction(): Promise<void> {
    return new Promise((resolve, reject) => {
      this.#construction = { resolve, reject };
    });
  }

  /** Tells those who wait for the interaction that it is not constructed. */
  #fail(error: unknown): void {
    this.#stopWaiting();
    this.#construction?.reject(error);
    this.#construction = undefined;
  }

  /**
   * Asks the frame `question`, once the interaction is constructed, and
   * resolves with its answer, or with `undefined` when it gives none
   * within `ANSWER_WAIT_MILLISECONDS`; a later answer is dropped.
   */
  async #ask(question: Question): Promise<Answer | undefined> {
    if (!this.#isReady) {
      return undefined;
    }
    const request = this.#nextRequest;
    this.#nextRequest += 1;
    const answer = await new Promise<Answer | undefined>((resolve) => {
      this.#answers.set(request, resolve);
      setTimeout(resolve, ANSWER_WAIT_MILLISECONDS);
      this.#port?.postMessage({
        type: question,
        request,
      } satisfies PlayerMessage);
    });
    this.#answers.delete(request);
    return answer;
  }

  /**
   * Whether the interaction takes responses: not while it is read-only, nor
   * once its item is no longer interacting, when the kernel would refuse
   * them.
   */
  get #takesResponses(): boolean {
    return !this.readOnly && this.status === "interacting";
  }

  /**
   * The place of the interaction, counted from 1, among the portable
   * custom interactions of the document it belongs to.
   */
  get #place(): number {
    return (
      [
        ...this.interaction.ownerDocument.getElementsByTagName(
          this.interaction.localName,
        ),
      ].indexOf(this.interaction) + 1
    );
  }

  /** The response that holds no value. */
  get #none(): QtiValue {
    const cardinality = this.declaration?.cardinality ?? "single";
    return cardinality === "record"
      ? { record: null }
      : responseOf([], "identifier", cardinality);
  }

  /** Whether `response` holds no value. */
  #isNone(response: QtiValue | undefined): boolean {
    return isSame(response ?? this.#none, this.#none);
  }

  /**
   * Reports `response`, NULL where it is undefined, with `state`, as the
   * interaction's response, and hides the message of an invalid one.
   */
  #report(response: QtiValue | undefined, state: string | undefined): void {
    const value = response ?? this.#none;
    if (state !== undefined) {
      this.state = state;
    }
    this.#own = [value, this.state];
    this.#alert = undefined;
    this.report(value, state);
  }

  /**
   * Reports `response` and `state` as `#report` does where the interaction
   * takes responses and the response differs from the one last reported or
   * given; and `state` alone where only that differs, since the response may be
   * a default of the content, which the candidate never gave.
   */
  #reportChange(response: QtiValue | undefined, state: string | undefined) {
    if (!this.#takesResponses) {
      return;
    }
    if (!isSame(response ?? this.#none, this.response ?? this.#none)) {
      this.#report(response, state);
    } else if (state !== undefined && state !== this.state) {
      this.state = state;
      this.#own = [this.response, state];
      this.dispatchEvent(
        new ResponseChangedEvent(this.responseIdentifier, undefined, state),
      );
    }
  }

  /**
   * Reports the change last told of, asks `question` for the response and the
   * state, and reports them where they changed or cannot be read.
   */
  async #read(question: "read" | "complete"): Promise<void> {
    this.#delayed.flush();
    const answer = await this.#ask(question);
    if (answer?.type !== "current") {
      return;
    }
    if (answer.isUnreadable) {
      this.#refuseUnreadable();
    } else {
      this.#reportChange(answer.response, answer.state);
    }
  }

  /** Shows `text`, a string of the locale, as what is wrong. */
  #warn(text: string): void {
    this.#alert = {
      text: html`<bdi>${text}</bdi>`,
      lang: this.locale.language,
    };
    this.requestUpdate();
  }

  /**
   * Tells the candidate and the host that the interaction gave an answer that
   * cannot be read, in whose place the one recorded before stays.
   */
  #refuseUnreadable(): void {
    if (!this.#takesResponses) {
      return;
    }
    this.#delayed.flush();
    this.#alert = undefined;
    this.refuse(({ strings }) => strings.portableCustom.unreadable, true);
    this.dispatchEvent(
      new RenderingFailedEvent(
        new UnreadableResponseError(
          `the interaction bound to ${this.responseIdentifier} gave an unreadable response`,
        ),
      ),
    );
  }

  /** Acts on `message` from the frame, ignoring one it cannot read. */
  #receive(message: FrameMessage | undefined): void {
    const type = this.#frame?.construct.typeIdentifier ?? "";
    switch (message?.type) {
      case "ready":
        this.#isReady = true;
        this.#stopWaiting();
        this.#construction?.resolve();
        this.#tellRenderingProperties();
        // Section 3.7.12.7.2 of the guide: the state onready gives "can be
        // passed back by the delivery engine in a getInstance call to
        // recreate the PCI in the same state".
        this.#reportChange(this.response, message.state);
        break;
      case "changed":
        if (message.isUnreadable) {
          this.#refuseUnreadable();
        } else if (this.#takesResponses) {
          this.#changed = message;
          this.#delayed.delay();
        }
        break;
      case "done":
        if (message.isUnreadable) {
          this.#refuseUnreadable();
        } else if (this.#takesResponses) {
          this.#delayed.cancel();
          this.#report(message.response, message.state);
          // An interaction being removed is no longer the item's to submit:
          // the host has moved on from it.
          if (this.#completion === undefined) {
            this.dispatchEvent(new SubmitItemEvent());
          }
        }
        break;
      case "validity":
      case "current":
        this.#answers.get(message.request)?.(message);
        break;
      case "size":
        this.#height = message.height;
        this.requestUpdate();
        break;
      case "unloaded":
        this.#fail(
          new InteractionConstructionError(
            `no location of ${message.modules.join(", ")} delivered it`,
          ),
        );
        break;
      case "unregistered":
        this.#fail(
          new InteractionConstructionError(
            `the modules register no interaction of ${type}`,
          ),
        );
        break;
      case "unconstructed":
        this.#fail(
          new InteractionConstructionError(`the getInstance of ${type} failed`),
        );
        break;
      case undefined:
        break;
    }
  }

  protected override render() {
    const frame = this.#frame;
    return html` ${this.promptTemplate()}
    ${
      frame === undefined
        ? nothing
        : html`<div part="frame" tabindex="-1">
            <svg width="0" height=${this.#height ?? nothing}></svg>
            <iframe
              sandbox="allow-scripts"
              title=${this.locale.strings.portableCustom.frame(this.#place)}
              lang=${this.locale.language}
              srcdoc=${frame.document}
              @load=${(event: Event) => {
                this.#connect(
                  event.currentTarget as HTMLIFrameElement,
                  frame.construct,
                );
              }}
            ></iframe>
          </div>`
    }
    ${
      this.#alert === undefined
        ? nothing
        : html`<p role="alert" lang=${this.#alert.lang ?? nothing}>
            ${this.#alert.text}
          </p>`
    }
    ${this.messagesTemplate()}`;
  }
}

customElements.define(
  "provatia-portable-custom-interaction",
  ProvatiaPortableCustomInteraction,
);

declare global {
  interface HTMLElementTagNameMap {
    "provatia-portable-custom-interaction": ProvatiaPortableCustomInteraction;
  }
}
