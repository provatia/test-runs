/**
 * A plain RequireJS page, with nothing of Provatia's: a frame of the test
 * page's own origin, without a sandbox, that holds RequireJS and a
 * `qtiCustomInteractionContext` constructing the interaction a module
 * registers, as section 3.7.12.7 of the QTI 3 Best Practices and
 * Implementation Guide defines the bridge.
 */
import REQUIRE_JS from "requirejs/require.js?raw";
import { onTestFinished } from "vitest";

/** What getInstance is given besides its element and state. */
export interface Configuration {
  readonly properties: Readonly<Record<string, string>>;
  readonly templateVariables: Readonly<Record<string, unknown>>;
  readonly contextVariables: Readonly<Record<string, unknown>>;
  readonly boundTo: Readonly<Record<string, unknown>>;
  readonly responseIdentifier: string;
  readonly status: string;
}

/** An instance of a portable custom interaction, as the guide defines it. */
export interface PortableInstance {
  readonly typeIdentifier: string;
  getResponse(): unknown;
  getState(): string;
}

/** A factory a module registers. */
interface Factory {
  readonly typeIdentifier: string;
  getInstance(
    dom: HTMLElement,
    configuration: object,
    state: string | undefined,
  ): PortableInstance;
}

/** The globals RequireJS defines in the page that loads it. */
interface AmdWindow extends Window {
  readonly requirejs: { config(configuration: object): void };
  define(name: string, dependencies: string[], factory: () => unknown): void;
  require(
    modules: string[],
    loaded: () => void,
    failed: (error: Error) => void,
  ): void;
}

/** An interaction constructed in a plain page. */
export interface PlainInteraction {
  /** The page's window. */
  readonly window: Window;
  /** The element the interaction was constructed in. */
  readonly dom: HTMLElement;
  /** The instance getInstance returned. */
  readonly instance: PortableInstance;
  /** The state the instance gave onready. */
  readonly state: string;
  /** Resolves with the response and the state once the instance calls ondone. */
  readonly done: Promise<readonly [unknown, string]>;
}

/**
 * The interaction of type `typeIdentifier` that the module `module`
 * registers, loaded by RequireJS from `url` in a plain page and constructed
 * through the page's bridge with `configuration`; it resolves once the
 * instance calls onready. The page is removed when the test finishes.
 */
export async function constructInPlainPage(
  module: string,
  url: string,
  typeIdentifier: string,
  configuration: Configuration,
): Promise<PlainInteraction> {
  const frame = document.createElement("iframe");
  frame.srcdoc = `<!doctype html><script>${REQUIRE_JS}</script>`;
  const loaded = new Promise((resolve) => {
    frame.addEventListener("load", resolve, { once: true });
  });
  document.body.append(frame);
  onTestFinished(() => {
    frame.remove();
  });
  await loaded;
  // A frame of the page's origin without a sandbox is reachable.
  const page = frame.contentWindow as AmdWindow;
  const factories = new Map<string, Factory>();
  const bridge = {
    register: (factory: Factory) => {
      factories.set(factory.typeIdentifier, factory);
    },
    getInstance: (
      type: string,
      dom: HTMLElement,
      given: object,
      state: string | undefined,
    ) => {
      const factory = factories.get(type);
      if (factory === undefined) {
        throw new Error(`no interaction of ${type} is registered`);
      }
      return factory.getInstance(dom, given, state);
    },
  };
  page.define("qtiCustomInteractionContext", [], () => bridge);
  page.requirejs.config({ paths: { [module]: url.replace(/\.js$/, "") } });
  await new Promise<void>((resolve, reject) => {
    page.require([module], resolve, reject);
  });
  const dom = page.document.createElement("div");
  page.document.body.append(dom);
  const ready = Promise.withResolvers<string>();
  const done = Promise.withResolvers<readonly [unknown, string]>();
  const instance = bridge.getInstance(
    typeIdentifier,
    dom,
    {
      ...configuration,
      onready: (_instance: PortableInstance, state: string) => {
        ready.resolve(state);
      },
      ondone: (
        _instance: PortableInstance,
        response: unknown,
        state: string,
      ) => {
        done.resolve([response, state]);
      },
    },
    undefined,
  );
  return {
    window: page,
    dom,
    instance,
    state: await ready.promise,
    done: done.promise,
  };
}
