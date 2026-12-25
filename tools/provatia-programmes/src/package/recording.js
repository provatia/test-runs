// The module of the recording interaction for a player that does not run
// its own: it records nothing, says so, and gives no response.
define(["qtiCustomInteractionContext"], function (qtiCustomInteractionContext) {
  "use strict";

  var typeIdentifier = "urn:provatia:interaction:recording";

  qtiCustomInteractionContext.register({
    typeIdentifier: typeIdentifier,
    getInstance: function (dom, configuration) {
      var notice = document.createElement("p");
      notice.textContent = "Pemutar ini tidak dapat merekam jawaban lisan.";
      dom.append(notice);
      var instance = {
        typeIdentifier: typeIdentifier,
        getResponse: function () {
          return undefined;
        },
        getState: function () {
          return "";
        },
      };
      configuration.onready(instance, instance.getState());
      return instance;
    },
  });
});
