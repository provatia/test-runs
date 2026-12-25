// A portable custom interaction that states a distance from what its item
// gives it: the value of the response it is bound to, the text of the
// markup's paragraph, the property of `data-planet-name`, the template
// variable `DISTANCE`, the context variable `UNIT`, and the text of the
// markup's template. It reports that statement, of base type string, as its
// response once it is constructed, so that the response shows what it was
// given.
define(["qtiCustomInteractionContext"], function (qtiCustomInteractionContext) {
  "use strict";

  var typeIdentifier = "urn:fdc:provatia.com:2026:pci:distance";

  qtiCustomInteractionContext.register({
    typeIdentifier: typeIdentifier,
    getInstance: function (dom, configuration) {
      var paragraph = dom.querySelector("p");
      var template = dom.querySelector("template");
      var distance = configuration.templateVariables.DISTANCE;
      var unit = configuration.contextVariables.UNIT;
      var statement = [
        configuration.boundTo.base.string,
        paragraph === null ? "" : paragraph.textContent.trim(),
        configuration.properties.planetName,
        "at",
        distance === undefined || distance.base === null
          ? ""
          : String(distance.base.integer),
        unit === undefined || unit.base === null ? "" : unit.base.identifier,
        template === null ? "" : template.content.textContent.trim(),
      ].join(" ");

      var instance = {
        typeIdentifier: typeIdentifier,
        getResponse: function () {
          return { base: { string: statement } };
        },
        getState: function () {
          return "";
        },
      };
      configuration.onready(instance, instance.getState());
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
      return instance;
    },
  });
});
