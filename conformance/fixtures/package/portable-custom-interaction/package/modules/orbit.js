define(["qtiCustomInteractionContext"], function (qtiCustomInteractionContext) {
  "use strict";

  var typeIdentifier = "urn:fdc:provatia.com:2026:pci:orbit";

  qtiCustomInteractionContext.register({
    typeIdentifier: typeIdentifier,
    getInstance: function (dom, configuration, state) {
      var distance = state === undefined ? null : Number(state);
      var instance = {
        typeIdentifier: typeIdentifier,
        getResponse: function () {
          return distance === null ? undefined : { base: { float: distance } };
        },
        getState: function () {
          return distance === null ? "" : String(distance);
        }
      };
      configuration.onready(instance, instance.getState());
      return instance;
    }
  });
});
