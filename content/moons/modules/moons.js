// A portable custom interaction that counts: below the interaction's markup, a
// field labelled by its `data-label`, in which the candidate types a whole
// number. Its response is that number, of base type integer, undefined while
// the field holds none, which it then calls invalid with the message of its
// `data-validity-message`; its state is the field's text, which it restores.
define(["qtiCustomInteractionContext"], function (qtiCustomInteractionContext) {
  "use strict";

  var typeIdentifier = "urn:fdc:example.org:pci:moons";

  qtiCustomInteractionContext.register({
    typeIdentifier: typeIdentifier,
    getInstance: function (dom, configuration, state) {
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
      dom.append(label);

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
        checkValidity: function () {
          return instance.getResponse() !== undefined;
        },
        getCustomValidity: function () {
          return configuration.properties.validityMessage || "";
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
