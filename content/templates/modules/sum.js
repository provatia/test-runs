// A portable custom interaction that adds: below the interaction's markup,
// the sum of the integer template variables it is bound to, `A` and `B`, as
// "A + B =", and a field labelled by its `data-label`, in which the candidate
// types a whole number, reported with `qti-interaction-changed` at each
// change. Its response is that number, of base type integer, undefined while
// the field holds none; its state is the field's text, which it restores.
define(["qtiCustomInteractionContext"], function (qtiCustomInteractionContext) {
  "use strict";

  var typeIdentifier = "urn:fdc:provatia.com:2026:pci:sum";

  qtiCustomInteractionContext.register({
    typeIdentifier: typeIdentifier,
    getInstance: function (dom, configuration, state) {
      var variables = configuration.templateVariables;
      var operands = document.createElement("p");
      operands.textContent =
        variables.A.base.integer + " + " + variables.B.base.integer + " =";
      var label = document.createElement("label");
      label.textContent = configuration.properties.label + " ";
      var field = document.createElement("input");
      field.inputMode = "numeric";
      field.size = 4;
      field.value = state === undefined ? "" : state;
      // As high as a finger needs, in the font and the colours that the page
      // gives the frame, so that it suits a light, a dark, and a large text.
      field.style.cssText =
        "box-sizing: border-box; min-height: 2.75rem; max-width: 100%;" +
        "padding: 0 0.75rem; border-radius: 0.5rem;" +
        "border: 1px solid color-mix(in srgb, currentColor 60%, transparent);" +
        "background: transparent; color: inherit; font: inherit;";
      label.append(field);
      dom.append(operands, label);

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
