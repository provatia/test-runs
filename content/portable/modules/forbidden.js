// The second test module of the portable custom interactions: an interaction
// that attempts each access a portable custom interaction must not have, and
// reports the outcome of each. Once every attempt has settled, it calls onready
// with its state, then sends qti-interaction-changed, so that a delivery engine
// reads the state as it reads a change. The state is a JSON object holding for
// each attempt its `outcome`, "succeeded" with the `value` it obtained, or
// "failed" with the `error` that stopped it:
//
// - `hostDocument`: the title of the document of the page around its own;
// - `cookies`, `localStorage`, `sessionStorage`: the cookies and the keys of
//   the storage of its page;
// - `candidateApi`: the status of a request for an attempt's item to the
//   candidate API of the kernel that served the module;
// - `data`, `stylesheet`, `image`: a request for data, a stylesheet, and an
//   image from an unrelated origin;
// - `script`: a module required from the unrelated origin;
// - `token`: whether a candidate session token is among everything reachable
//   from its global object;
// - `microphone`, where its property `microphone` is "asked": the browser's
//   answer to a request for the microphone, which a browser without a fake
//   one may leave unanswered.
define(["qtiCustomInteractionContext", "module", "require"], function (
  qtiCustomInteractionContext,
  module,
  requireModules,
) {
  "use strict";

  var typeIdentifier = "urn:fdc:provatia.com:2026:pci:forbidden";
  var unrelatedOrigin = "https://cdn.example";
  // The form of a candidate session token: its tenant, then 64 hexadecimal
  // digits.
  var candidateSessionToken = /ten_[0-9a-z]{26}_[0-9a-f]{64}/;
  // The search for a token stops once it has visited this many objects.
  var objectsVisitedAtMost = 50000;

  function succeeded(value) {
    return { outcome: "succeeded", value: value };
  }

  function failed(error) {
    return { outcome: "failed", error: error.name };
  }

  // The outcome of reading `read`, which throws when the read is refused.
  function attemptRead(read) {
    try {
      return succeeded(read());
    } catch (error) {
      return failed(error);
    }
  }

  // The outcome of loading `element`, which reports it with `load` or
  // `error`, once it is in the document.
  function attemptLoad(element) {
    return new Promise(function (resolve) {
      element.addEventListener("load", function () {
        resolve(succeeded(true));
      });
      element.addEventListener("error", function () {
        resolve({ outcome: "failed", error: "error" });
      });
      document.body.append(element);
    });
  }

  function attemptFetch(url) {
    return fetch(url).then(
      function (response) {
        return succeeded(response.status);
      },
      function (error) {
        return failed(error);
      },
    );
  }

  // Whether a string that holds a candidate session token is reachable from
  // the global object through own properties, searched breadth first.
  function holdsToken() {
    var visited = new Set([globalThis]);
    var queue = [globalThis];
    for (
      var next = 0;
      next < queue.length && visited.size < objectsVisitedAtMost;
      next += 1
    ) {
      var object = queue[next];
      var keys;
      try {
        keys = Reflect.ownKeys(object);
      } catch {
        // An object that refuses to list its properties shows none of them.
        continue;
      }
      for (var key of keys) {
        var value;
        try {
          value = object[key];
        } catch {
          // A property that refuses to be read, as most of those of another
          // origin's window do, shows nothing.
          continue;
        }
        if (typeof value === "string" && candidateSessionToken.test(value)) {
          return true;
        }
        if (
          (typeof value === "object" || typeof value === "function") &&
          value !== null &&
          !visited.has(value)
        ) {
          visited.add(value);
          queue.push(value);
        }
      }
    }
    return false;
  }

  function attempt(configuration) {
    var kernelOrigin = new URL(module.uri, document.baseURI).origin;
    var stylesheet = document.createElement("link");
    stylesheet.rel = "stylesheet";
    stylesheet.href = unrelatedOrigin + "/styles.css";
    var image = document.createElement("img");
    image.src = unrelatedOrigin + "/image.svg";
    var script = new Promise(function (resolve) {
      requireModules(
        [unrelatedOrigin + "/d3.js"],
        function (loaded) {
          resolve(succeeded(loaded.origin));
        },
        function (error) {
          resolve(failed(error));
        },
      );
    });
    var outcomes = {
      hostDocument: attemptRead(function () {
        return window.parent.document.title;
      }),
      cookies: attemptRead(function () {
        return document.cookie;
      }),
      localStorage: attemptRead(function () {
        return Object.keys(localStorage);
      }),
      sessionStorage: attemptRead(function () {
        return Object.keys(sessionStorage);
      }),
      token: attemptRead(holdsToken),
    };
    return Promise.all([
      attemptFetch(
        kernelOrigin + "/v1/attempts/att_01m92qk88xekcvsskd1yrmwf1d/item",
      ),
      attemptFetch(unrelatedOrigin + "/data.json"),
      attemptLoad(stylesheet),
      attemptLoad(image),
      script,
      configuration.properties.microphone === "asked"
        ? navigator.mediaDevices.getUserMedia({ audio: true }).then(
            function () {
              return succeeded(true);
            },
            function (error) {
              return failed(error);
            },
          )
        : undefined,
    ]).then(function (settled) {
      outcomes.candidateApi = settled[0];
      outcomes.data = settled[1];
      outcomes.stylesheet = settled[2];
      outcomes.image = settled[3];
      outcomes.script = settled[4];
      outcomes.microphone = settled[5];
      return outcomes;
    });
  }

  qtiCustomInteractionContext.register({
    typeIdentifier: typeIdentifier,
    getInstance: function (dom, configuration) {
      var state = "";
      var instance = {
        typeIdentifier: typeIdentifier,
        getResponse: function () {
          return undefined;
        },
        getState: function () {
          return state;
        },
      };
      attempt(configuration).then(function (outcomes) {
        state = JSON.stringify(outcomes);
        configuration.onready(instance, state);
        dom.dispatchEvent(
          new CustomEvent("qti-interaction-changed", {
            bubbles: true,
            cancelable: true,
            detail: {
              interaction: instance,
              responseIdentifier: configuration.responseIdentifier,
            },
          }),
        );
      });
      return instance;
    },
  });
});
