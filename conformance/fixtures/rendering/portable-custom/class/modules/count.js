// A portable custom interaction that counts in the base its classes name:
// a field, labelled by the interaction's `data-label`, in which the candidate
// types a whole number, below the interaction's markup. An interaction of the
// class `binary` reads the number in base 2, any other in base 10, as the
// module's styles and code may select the element of the interaction's
// classes around the element they are given. Its response is the number
// typed, of base type integer, and is undefined while the field holds no whole
// number of its base.
define(["qtiCustomInteractionContext"], function (qtiCustomInteractionContext) {
  "use strict";

  var typeIdentifier = "urn:fdc:provatia.com:2026:pci:count-in-base";

  qtiCustomInteractionContext.register({
    typeIdentifier: typeIdentifier,
    getInstance: function (dom, configuration, state) {
      var isBinary = dom.closest(".binary") !== null;
      var digits = isBinary ? /^[01]+$/ : /^[0-9]+$/;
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
          return digits.test(field.value)
            ? { base: { integer: parseInt(field.value, isBinary ? 2 : 10) } }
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
