// The first test module of the portable custom interactions: an interaction
// that implements every method and callback of the API of the QTI 3 Best
// Practices and Implementation Guide, section 3.7.12, calls each callback the
// delivery engine gives it, sends its event, and reports what it received.
//
// It shows a field, labelled "Answer", whose text is its response, of base
// type string, sent with a qti-interaction-changed event as it changes; and a
// button "Done", which calls ondone with the response and the state; and a
// field, labelled "Note", whose text its state holds and whose change it tells
// no one of, as an interaction keeping working state of its own may. Its state
// holds the two texts and the report: the markup and configuration getInstance
// received, with the state it was given, and every call made to the instance,
// in order. Each call, getInstance included, is also written to the console as
// it is made, as a line "api " followed by the call in JSON, so that a call
// made as the interaction is removed is seen too.
//
// Its properties steer it: `valid` is what checkValidity returns, "true" or
// "false", and undefined without it; `validityMessage` the custom validity
// message it starts with; and `height` the height of its content, in CSS
// pixels.
define(["qtiCustomInteractionContext"], function (qtiCustomInteractionContext) {
  "use strict";

  var typeIdentifier = "urn:fdc:provatia.com:2026:pci:api";

  qtiCustomInteractionContext.register({
    typeIdentifier: typeIdentifier,
    getInstance: function (dom, configuration, state) {
      var properties = configuration.properties;
      var report = {
        received: {
          markup: dom.innerHTML,
          properties: properties,
          templateVariables: configuration.templateVariables,
          contextVariables: configuration.contextVariables,
          boundTo: configuration.boundTo,
          responseIdentifier: configuration.responseIdentifier,
          status: configuration.status,
          state: state,
        },
        calls: [],
      };
      var validityMessage = properties.validityMessage || "";

      function record(call) {
        report.calls.push(call);
        console.info("api " + JSON.stringify(call));
      }

      console.info(
        "api " +
          JSON.stringify({ method: "getInstance", received: report.received }),
      );

      var label = document.createElement("label");
      label.textContent = "Answer";
      var field = document.createElement("input");
      field.type = "text";
      label.append(field);
      var noteLabel = document.createElement("label");
      noteLabel.textContent = "Note";
      var note = document.createElement("input");
      note.type = "text";
      noteLabel.append(note);
      if (state !== undefined) {
        var restored = JSON.parse(state);
        field.value = restored.text;
        note.value = restored.note === undefined ? "" : restored.note;
      }
      var done = document.createElement("button");
      done.type = "button";
      done.textContent = "Done";
      dom.append(label, done, noteLabel);
      if (properties.height !== undefined) {
        dom.style.display = "block";
        dom.style.height = properties.height + "px";
      }

      function response() {
        return field.value === ""
          ? undefined
          : { base: { string: field.value } };
      }

      function currentState() {
        return JSON.stringify({
          text: field.value,
          note: note.value,
          report: report,
        });
      }

      function validity() {
        return properties.valid === undefined
          ? undefined
          : properties.valid === "true";
      }

      var instance = {
        typeIdentifier: typeIdentifier,
        getResponse: function () {
          record({ method: "getResponse" });
          return response();
        },
        getState: function () {
          record({ method: "getState" });
          return currentState();
        },
        checkValidity: function () {
          record({ method: "checkValidity" });
          var isValid = validity();
          if (isValid === false) {
            field.dispatchEvent(new Event("invalid", { cancelable: true }));
          }
          return isValid;
        },
        reportValidity: function () {
          record({ method: "reportValidity" });
          var isValid = validity();
          field.setCustomValidity(isValid === false ? validityMessage : "");
          field.reportValidity();
          return isValid;
        },
        setCustomValidity: function (message) {
          record({ method: "setCustomValidity", message: message });
          validityMessage = message;
        },
        getCustomValidity: function () {
          record({ method: "getCustomValidity" });
          return validityMessage;
        },
        setRenderingProperties: function (renderingProperties) {
          record({
            method: "setRenderingProperties",
            properties: renderingProperties,
          });
        },
        oncompleted: function () {
          record({ method: "oncompleted" });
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
              valid: validity(),
              value: response(),
            },
          }),
        );
      });
      done.addEventListener("click", function () {
        configuration.ondone(instance, response(), currentState());
      });
      configuration.onready(instance, currentState());
      return instance;
    },
  });
});
