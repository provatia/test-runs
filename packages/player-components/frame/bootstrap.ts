/**
 * The bootstrap of the frame of a portable custom interaction, which the
 * frame runs after RequireJS and before any module of the content. It
 * provides the bridge `qtiCustomInteractionContext`, as a global and as an
 * AMD module, as section 3.7.12.7 of the QTI 3 Best Practices and
 * Implementation Guide requires; takes the port that the first message of the
 * page around the frame carries; and, told to construct the interaction,
 * configures RequireJS with the module locations, loads the interaction's
 * modules, and constructs the interaction through the bridge in an element
 * holding its markup, reporting through the port.
 *
 * `scripts/build-frame.ts` compiles it into a classic script, so it holds no
 * import or export, and takes the messages' types by `import()` types, which
 * compiling erases. Its code runs in a function of its own, so that nothing
 * it declares is a global the content's code could reach.
 */

type Construct =
  import("../src/interactions/portable-custom/messages.ts").Construct;
type FrameMessage =
  import("../src/interactions/portable-custom/messages.ts").FrameMessage;
type PlayerMessage =
  import("../src/interactions/portable-custom/messages.ts").PlayerMessage;
type QtiValue = import("@provatia/kernel-client").QtiValue;
type RenderingProperties =
  import("../src/interactions/portable-custom/messages.ts").RenderingProperties;

/**
 * An instance of a portable custom interaction, with the methods section
 * 3.7.12.7.3 of the guide lists, each of which the content's code may
 * leave out.
 */
interface Instance {
  readonly getResponse?: () => unknown;
  readonly getState?: () => unknown;
  readonly setRenderingProperties?: (properties: RenderingProperties) => void;
  readonly checkValidity?: () => boolean | undefined;
  readonly getCustomValidity?: () => unknown;
  readonly oncompleted?: () => void;
}

/** What a module registers: the factory of an interaction's instances. */
interface Factory {
  readonly typeIdentifier: string;
  getInstance(
    dom: HTMLElement,
    configuration: object,
    state: string | undefined,
  ): Instance | undefined;
}

/** The error RequireJS gives an errback, naming the modules that failed. */
interface RequireError extends Error {
  readonly requireModules?: readonly string[];
}

/** The function RequireJS defines in the frame's global scope. */
declare const requirejs: {
  (
    modules: readonly string[],
    loaded: () => void,
    failed: (error: RequireError) => void,
  ): void;
  config(configuration: {
    readonly baseUrl: string;
    readonly paths: Readonly<Record<string, readonly string[]>>;
    /** The seconds RequireJS waits for every script; 0 waits without limit. */
    readonly waitSeconds: number;
    /** Given each script element RequireJS creates, before it is placed. */
    readonly onNodeCreated: (
      node: HTMLScriptElement,
      configuration: unknown,
      module: string,
      url: string,
    ) => void;
  }): void;
};

/** The function RequireJS defines in the frame's global scope. */
declare function define(
  name: string,
  dependencies: readonly string[],
  factory: () => unknown,
): void;

(() => {
  "use strict";

  /** The seconds RequireJS waits for a script by default. */
  const DEFAULT_WAIT_SECONDS = 7;

  /** The factories the content's modules register, by type identifier. */
  const factories = new Map<string, Factory>();

  /**
   * The value `call` returns, or `otherwise` when the content's code it
   * runs throws; the frame's console keeps the content's error.
   */
  function guarded<T>(call: () => T, otherwise: T): T {
    try {
      return call();
    } catch (error) {
      console.error(error);
      return otherwise;
    }
  }

  /**
   * The bridge, with the methods section 3.7.12.7 of the guide requires and
   * those the example bridge of the guide's examples
   * (`PCI_ImplementationGuide_Examples/communication_bridge.js` of
   * `1EdTech/qti-examples`) gives the delivery engine, each of which calls
   * the instance's method of that name where it has one, and
   * `getCustomValidityMessage` its `getCustomValidity`.
   */
  const bridge = {
    register(factory: Factory): void {
      factories.set(factory.typeIdentifier, factory);
    },
    getInstance(
      typeIdentifier: string,
      dom: HTMLElement,
      configuration: object,
      state: string | undefined,
    ): Instance | undefined {
      const factory = factories.get(typeIdentifier);
      if (factory === undefined) {
        throw new Error(`no interaction of ${typeIdentifier} is registered`);
      }
      return factory.getInstance(dom, configuration, state);
    },
    setRenderingProperties(
      instance: Instance,
      properties: RenderingProperties,
    ): void {
      instance.setRenderingProperties?.(properties);
    },
    checkValidity(instance: Instance): boolean | undefined {
      return instance.checkValidity === undefined
        ? true
        : instance.checkValidity();
    },
    getCustomValidityMessage(instance: Instance): string {
      const message = instance.getCustomValidity?.();
      return typeof message === "string" ? message : "";
    },
    oncompleted(instance: Instance): void {
      instance.oncompleted?.();
    },
  };
  Object.assign(window, { qtiCustomInteractionContext: bridge });
  define("qtiCustomInteractionContext", [], () => bridge);

  /** Sends a message to the component, once the port is taken. */
  let send: (message: FrameMessage) => void = () => undefined;
  /** The instance onready gave, once it is constructed. */
  let constructed: Instance | undefined;

  /**
   * `response`, a response the content's code gives, as it is reported:
   * the component checks its form, and reads null as no response.
   */
  function reported(response: unknown): QtiValue | undefined {
    return (response ?? undefined) as QtiValue | undefined;
  }

  /** `state`, a state the content's code gives, unless it is no string. */
  function stateOf(state: unknown): string | undefined {
    return typeof state === "string" ? state : undefined;
  }

  /** What the frame reports of a response that cannot be read. */
  const UNREADABLE = {
    isUnreadable: true,
    response: undefined,
    state: undefined,
  } as const;

  /**
   * What `instance` reports of its response: what its `getResponse` and
   * `getState` return; unreadable where the first throws, or where onready gave
   * no instance to ask.
   */
  function reportOf(instance: Instance | undefined) {
    if (instance === undefined) {
      return UNREADABLE;
    }
    return guarded(
      () => ({
        response: reported(instance.getResponse?.()),
        state: stateOf(guarded(() => instance.getState?.(), undefined)),
      }),
      UNREADABLE,
    );
  }

  /**
   * Reports each change of the height of the frame's content, for the frame to
   * take it; but not one that this alone brings about, as in content given a
   * height in `vh`, whose reports would never end. Such content scrolls.
   */
  function watchHeight(): void {
    const { documentElement } = document;
    /** The height of the frame, and of its content, when last measured. */
    let frame = innerHeight;
    let content: number | undefined;
    /** The height last reported. */
    let told = 0;
    const measure = () => {
      const height = Math.ceil(documentElement.getBoundingClientRect().height);
      // A frame on a page zoomed takes the height to within a pixel.
      const isTaken =
        innerHeight !== frame && Math.abs(innerHeight - told) <= 1;
      if (isTaken) {
        documentElement.style.overflowY = "auto";
      } else if (height !== content) {
        told = height;
        send({ type: "size", height });
      }
      frame = innerHeight;
      content = height;
    };
    new ResizeObserver(measure).observe(documentElement);
    addEventListener("resize", measure);
  }

  // A key that no element takes reaches the document, inert or not.
  addEventListener(
    "keydown",
    (event) => {
      if (document.body.inert) {
        event.stopImmediatePropagation();
      }
    },
    true,
  );

  /**
   * Constructs the interaction `message` describes, once its modules have
   * loaded, in an element holding its markup inside an element of its
   * classes, which the content's styles may select. Each
   * `qti-interaction-changed` it sends is reported with its response and
   * state, read from the interaction the event names.
   */
  function constructInteraction(message: Construct): void {
    if (!factories.has(message.typeIdentifier)) {
      send({ type: "unregistered" });
      return;
    }
    const container = document.createElement("div");
    container.className = message.classes;
    const dom = document.createElement("div");
    dom.className = "qti-interaction-markup";
    dom.innerHTML = message.markup;
    container.append(dom);
    document.head.insertAdjacentHTML("beforeend", message.stylesheets.join(""));
    document.body.append(container);
    document.body.inert = message.configuration.status === "closed";
    watchHeight();
    dom.addEventListener("qti-interaction-changed", (event) => {
      const named = (event as CustomEvent<{ interaction?: Instance } | null>)
        .detail?.interaction;
      const instance = named ?? constructed;
      if (instance !== undefined) {
        if (constructed === undefined) {
          // One that takes an answer is ready, though it never said so.
          constructed = instance;
          send({ type: "ready", state: undefined });
        }
        send({ type: "changed", ...reportOf(instance) });
      }
    });
    try {
      bridge.getInstance(
        message.typeIdentifier,
        dom,
        {
          ...message.configuration,
          onready: (instance: Instance, state: unknown) => {
            constructed = instance;
            send({ type: "ready", state: stateOf(state) });
          },
          ondone: (_instance: Instance, response: unknown, state: unknown) => {
            send({
              type: "done",
              response: reported(response),
              state: stateOf(state),
            });
          },
        },
        message.state,
      );
    } catch (error) {
      // The frame's console keeps the content's error, which the component
      // reports as the interaction not constructed.
      console.error(error);
      send({ type: "unconstructed" });
    }
  }

  /** Acts on `message` from the component. */
  function receive(message: PlayerMessage): void {
    const instance = constructed;
    switch (message.type) {
      case "construct": {
        // RequireJS waits for every script it requests with one timer,
        // which each request starts again; the frame turns it off and gives
        // up each location on a timer of its own, of the wait the item view
        // gives the location, or of the 7 seconds RequireJS and the guide
        // wait by default for a module the item view does not name. A
        // location given up is removed and reported failed to RequireJS, as
        // its own timer does, so that it requests the module's next location.
        requirejs.config({
          baseUrl: message.baseUrl,
          paths: message.paths,
          waitSeconds: 0,
          onNodeCreated: (node, _configuration, _module, url) => {
            const wait = message.waits[url] ?? DEFAULT_WAIT_SECONDS;
            if (wait === 0) {
              return;
            }
            const timer = setTimeout(() => {
              node.remove();
              node.dispatchEvent(new Event("error"));
            }, wait * 1000);
            for (const settled of ["load", "error"]) {
              node.addEventListener(settled, () => clearTimeout(timer));
            }
          },
        });
        requirejs(
          message.modules,
          () => constructInteraction(message),
          (error) => {
            send({ type: "unloaded", modules: error.requireModules ?? [] });
          },
        );
        break;
      }
      case "present": {
        const { tokens, ...text } = message.presentation;
        for (const [name, value] of Object.entries(tokens)) {
          document.documentElement.style.setProperty(name, value);
        }
        Object.assign(document.documentElement.style, text);
        break;
      }
      case "render":
        document.body.inert = message.properties.status === "closed";
        if (instance !== undefined) {
          guarded(() => {
            bridge.setRenderingProperties(instance, message.properties);
          }, undefined);
        }
        break;
      case "validate": {
        // An interaction that cannot tell does not say that it is invalid.
        const isInvalid =
          instance !== undefined &&
          guarded(() => bridge.checkValidity(instance) === false, false);
        send({
          type: "validity",
          request: message.request,
          valid: !isInvalid,
          message: isInvalid
            ? guarded(() => bridge.getCustomValidityMessage(instance), "")
            : "",
        });
        break;
      }
      case "read":
      case "complete": {
        // Section 3.7.19.4 of the guide: "Typically, the delivery engine
        // will call getResponse and getState before calling oncompleted".
        const report = reportOf(instance);
        if (message.type === "complete" && instance !== undefined) {
          guarded(() => bridge.oncompleted(instance), undefined);
        }
        send({ type: "current", request: message.request, ...report });
        break;
      }
    }
  }

  window.addEventListener("message", function connect(event) {
    const [port] = event.ports;
    if (event.source !== window.parent || port === undefined) {
      return;
    }
    window.removeEventListener("message", connect);
    send = (message) => {
      try {
        port.postMessage(message);
      } catch (error) {
        // A response that holds what no message carries, as a function.
        console.error(error);
        port.postMessage({ ...message, ...UNREADABLE });
      }
    };
    port.onmessage = (received: MessageEvent<PlayerMessage>) => {
      receive(received.data);
    };
  });
})();
