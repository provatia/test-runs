// A portable custom interaction that counts: a field, labelled by the
// interaction's `data-label`, in which the candidate types a whole number,
// below the interaction's markup. Its response is the number typed, of base
// type integer, and is undefined while the field holds no whole number.
define(["qtiCustomInteractionContext"], function (qtiCustomInteractionContext) {
  "use strict";

  var typeIdentifier = "urn:fdc:provatia.com:2026:pci:count";

  qtiCustomInteractionContext.register({
    typeIdentifier: typeIdentifier,
    getInstance: function (dom, configuration, state) {
      var field = document.createElement("input");
      field.type = "text";
      field.inputMode = "numeric";
      field.setAttribute("aria-label", configuration.properties.label);
      field.value = state === undefined ? "" : state;
      // As high as a finger needs, in the font and the colours that the page
      // gives the frame, so that it suits a light, a dark, and a large text.
      field.style.cssText =
        "box-sizing: border-box; min-height: 2.75rem; max-width: 100%;" +
        "padding: 0 0.75rem; border-radius: 0.5rem;" +
        "border: 1px solid color-mix(in srgb, currentColor 60%, transparent);" +
        "background: transparent; color: inherit; font: inherit;";
      dom.append(field);

      var instance = {
        typeIdentifier: typeIdentifier,
        getResponse: function () {
          return /^[0-9]+$/.test(field.value)
            ? { base: { integer: Number(field.value) } }
            : undefined;
        },
        getState: function () {
          return field.value;
        },
      };
      field.addEventListener("input", function () {
        dom.dispatchEvent(
          new CustomEvent("qti-interaction-changed", {
            bubbles: true,
            cancelable: true,
            detail: {
              interaction: instance,
              responseIdentifier: configuration.responseIdentifier,
              value: instance.getResponse(),
            },
          }),
        );
      });
      configuration.onready(instance, instance.getState());
      return instance;
    },
  });
});
