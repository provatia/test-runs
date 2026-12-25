// The module of the recording interaction for a player that does not run
// its own: it records nothing, says so, and gives no response.
/* global define, document */
define(["qtiCustomInteractionContext"], function (qtiCustomInteractionContext) {
  "use strict";

  var typeIdentifier = "urn:provatia:interaction:recording";
  var notices = {
    en: "This player cannot record a spoken answer.",
    id: "Pemutar ini tidak dapat merekam jawaban lisan.",
  };

  qtiCustomInteractionContext.register({
    typeIdentifier: typeIdentifier,
    getInstance: function (dom, configuration) {
      Object.keys(notices).forEach(function (language) {
        var notice = document.createElement("p");
        notice.lang = language;
        notice.textContent = notices[language];
        dom.append(notice);
      });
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
