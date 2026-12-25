/**
 * The messages the component of a portable custom interaction and the
 * bootstrap of its frame exchange through the port of a `MessageChannel`,
 * and how the component reads those of the frame, where the content's code
 * runs.
 */
import { isQtiValue } from "@provatia/attempt-controller";
import { MAX_STATE_BYTES, type QtiValue } from "@provatia/kernel-client";

import type { ItemStatus } from "../renderer.js";

/**
 * What getInstance gives the interaction in its configuration, besides the
 * callbacks, as section 3.7.12.7.1 of the guide lists it: its `data-`
 * properties, the values of the template and context variables it binds
 * and of the response it is bound to, in the JSON binding of Appendix C,
 * the identifier of that response, and the item's status.
 */
export interface Configuration {
  readonly properties: Readonly<Record<string, string>>;
  readonly templateVariables: Readonly<Record<string, QtiValue>>;
  readonly contextVariables: Readonly<Record<string, QtiValue>>;
  readonly boundTo: QtiValue;
  readonly responseIdentifier: string;
  readonly status: ItemStatus;
}

/**
 * What the frame is told to construct: the modules to load with RequireJS,
 * which looks up a module named nowhere else under `baseUrl`, the
 * locations of each module, its primary first, without the `.js` RequireJS
 * appends, and the seconds to wait for each location's file, by its URL;
 * then the interaction of `typeIdentifier`, in an element holding `markup`
 * inside one of the interaction's `classes`, to which the `stylesheets` the
 * interaction declares apply, each the HTML of its link, with
 * `configuration` and the state it last reported, if any.
 */
export interface Construct {
  readonly type: "construct";
  readonly baseUrl: string;
  readonly paths: Readonly<Record<string, readonly string[]>>;
  readonly waits: Readonly<Record<string, number>>;
  readonly modules: readonly string[];
  readonly typeIdentifier: string;
  readonly classes: string;
  readonly markup: string;
  readonly stylesheets: readonly string[];
  readonly configuration: Configuration;
  readonly state: string | undefined;
}

/**
 * What `setRenderingProperties` of the interaction is given, in the form
 * of the example bridge of the guide's examples
 * (`PCI_ImplementationGuide_Examples/communication_bridge.js` of
 * `1EdTech/qti-examples`): the active supports, as the members of an
 * `access-for-all-pnp`, and the item's status.
 */
export interface RenderingProperties {
  readonly pnp: {
    readonly "access-for-all-pnp": Readonly<Record<string, unknown>>;
  };
  readonly status: ItemStatus;
}

/**
 * How the frame shows its document, as the page around it is shown: the
 * values the active theme gives its semantic design tokens, by name, and
 * the size of the font and the spacing of letters and words that the
 * candidate's text appearance gives the interaction's text.
 */
interface Presentation {
  readonly tokens: Readonly<Record<string, string>>;
  readonly fontSize: string;
  readonly letterSpacing: string;
  readonly wordSpacing: string;
}

/** A presentation for the frame's document. */
interface Present {
  readonly type: "present";
  readonly presentation: Presentation;
}

/** New rendering properties for `setRenderingProperties`. */
interface Render {
  readonly type: "render";
  readonly properties: RenderingProperties;
}

/**
 * A question the component asks the frame, which the frame's answer names
 * by `request`, a number the component gives one question alone.
 */
interface Question {
  readonly request: number;
}

/** Asks whether the response is valid, through `checkValidity`. */
interface Validate extends Question {
  readonly type: "validate";
}

/** A request for the response and the state as they stand. */
interface Read extends Question {
  readonly type: "read";
}

/**
 * The notice that the component is about to be removed, on which the frame
 * reads the response and the state and then has `oncompleted` run.
 */
interface Complete extends Question {
  readonly type: "complete";
}

/** A message of the component to the frame. */
export type PlayerMessage =
  Construct | Present | Render | Validate | Read | Complete;

/** A call of onready, with the state it was given. */
interface Ready {
  readonly type: "ready";
  readonly state: string | undefined;
}

/** A response and a state, as `getResponse` and `getState` return them. */
export interface Reported {
  /** Whether they could not be read, which is then not that there is none. */
  readonly isUnreadable?: true;
  /** The response, undefined while there is none. */
  readonly response: QtiValue | undefined;
  readonly state: string | undefined;
}

/**
 * A change of the response, as a `qti-interaction-changed` event told:
 * what `getResponse` and `getState` then return.
 */
interface Changed extends Reported {
  readonly type: "changed";
}

/** A call of ondone, with the response and the state it was given. */
interface Done extends Reported {
  readonly type: "done";
}

/**
 * The answer to `Validate`: whether the response is valid, as it is unless
 * `checkValidity` returns false, and the custom validity message given for
 * one that is not.
 */
export interface Validity extends Question {
  readonly type: "validity";
  readonly valid: boolean;
  readonly message: string;
}

/** The answer to `Read`: what `getResponse` and `getState` return. */
export interface Current extends Question, Reported {
  readonly type: "current";
}

/**
 * The answer to `Complete`: what `getResponse` and `getState` returned
 * before `oncompleted` ran.
 */
export interface Completed extends Question, Reported {
  readonly type: "completed";
}

/** The height of the frame's content, in CSS pixels. */
interface Size {
  readonly type: "size";
  readonly height: number;
}

/** A failure of the modules named to load from every location of theirs. */
interface Unloaded {
  readonly type: "unloaded";
  readonly modules: readonly string[];
}

/** No interaction of the type constructed registered by the modules. */
interface Unregistered {
  readonly type: "unregistered";
}

/** A getInstance that threw. */
interface Unconstructed {
  readonly type: "unconstructed";
}

/** A message of the frame to the component. */
export type FrameMessage =
  | Ready
  | Changed
  | Done
  | Validity
  | Current
  | Completed
  | Size
  | Unloaded
  | Unregistered
  | Unconstructed;

/**
 * The longest response the component takes, in bytes of its JSON in
 * UTF-8: half the 2 MiB document the kernel accepts
 * (`docs/kernel-api/conventions.md`), so that a save carrying it with a state
 * of `MAX_STATE_BYTES` fits in one.
 */
const MAX_RESPONSE_BYTES = 1_048_576;

/**
 * The longest custom validity message, and module name, the component
 * takes, in UTF-16 code units: a message the candidate reads beside the
 * interaction, cut at this length.
 */
const MAX_TEXT_LENGTH = 1000;

/**
 * How many module names the component takes, at most, from a report that
 * modules failed to load, which it names in an error.
 */
const MAX_NAMED_MODULES = 16;

/**
 * The height above which the component shows the frame no higher, in CSS
 * pixels, so that a frame cannot make the page around it arbitrarily long.
 */
const MAX_HEIGHT = 100_000;

/** Whether `value` is an array of strings. */
function isStrings(value: unknown): value is readonly string[] {
  return (
    Array.isArray(value) &&
    value.every((entry: unknown) => typeof entry === "string")
  );
}

/** The length of `text` in bytes of UTF-8. */
function utf8Length(text: string): number {
  return new TextEncoder().encode(text).length;
}

/**
 * Whether the JSON of `response` takes no more than `MAX_RESPONSE_BYTES`;
 * a response that has no JSON, as one that holds itself, takes more.
 */
function isWithinBound(response: QtiValue): boolean {
  let json: string;
  try {
    json = JSON.stringify(response);
  } catch {
    // A value that holds itself, or nests too deeply to be written, has no
    // JSON to send, which is the answer.
    return false;
  }
  return utf8Length(json) <= MAX_RESPONSE_BYTES;
}

/** `state`, unless it is longer than the kernel keeps. */
function keptState(state: string | undefined): string | undefined {
  return state === undefined || utf8Length(state) > MAX_STATE_BYTES
    ? undefined
    : state;
}

/**
 * The response and the state `message` holds, which cannot be read when they do
 * not have the forms they take, the response is longer than
 * `MAX_RESPONSE_BYTES`, or the frame could not read them. A state longer than
 * the kernel keeps, `MAX_STATE_BYTES`, is left out, so that the response is
 * saved and the state last saved is kept.
 */
function reported(message: Readonly<Record<string, unknown>>): Reported {
  const { isUnreadable, response, state } = message;
  return isUnreadable === true ||
    !(
      response === undefined ||
      (isQtiValue(response) && isWithinBound(response))
    ) ||
    !(state === undefined || typeof state === "string")
    ? { isUnreadable: true, response: undefined, state: undefined }
    : { response, state: keptState(state) };
}

/** The number of the question `message` answers, if it names one. */
function requestOf(
  message: Readonly<Record<string, unknown>>,
): number | undefined {
  const { request } = message;
  return typeof request === "number" && Number.isSafeInteger(request)
    ? request
    : undefined;
}

/**
 * The message `data` holds, as the frame sent it, or `undefined` when it
 * holds none: the frame runs the content's code, which may send anything.
 */
export function frameMessage(data: unknown): FrameMessage | undefined {
  if (typeof data !== "object" || data === null) {
    return undefined;
  }
  const message = data as Readonly<Record<string, unknown>>;
  const type = message["type"];
  switch (type) {
    case "ready": {
      const state = message["state"];
      return typeof state === "string" || state === undefined
        ? { type, state: keptState(state) }
        : undefined;
    }
    case "changed":
    case "done":
      return { type, ...reported(message) };
    case "validity": {
      const { valid, message: text } = message;
      const request = requestOf(message);
      return request !== undefined &&
        typeof valid === "boolean" &&
        typeof text === "string"
        ? { type, request, valid, message: text.slice(0, MAX_TEXT_LENGTH) }
        : undefined;
    }
    case "current":
    case "completed": {
      const request = requestOf(message);
      return request === undefined
        ? undefined
        : { type, request, ...reported(message) };
    }
    case "size": {
      const { height } = message;
      return typeof height === "number" &&
        Number.isFinite(height) &&
        height >= 0
        ? { type, height: Math.min(height, MAX_HEIGHT) }
        : undefined;
    }
    case "unloaded":
      return isStrings(message["modules"])
        ? {
            type,
            modules: message["modules"]
              .slice(0, MAX_NAMED_MODULES)
              .map((module) => module.slice(0, MAX_TEXT_LENGTH)),
          }
        : undefined;
    case "unregistered":
    case "unconstructed":
      return { type };
    default:
      return undefined;
  }
}
