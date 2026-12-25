// Keeps a login's state in the learning platform's postMessage storage, and
// reads it back at the launch: sends lti.put_data or lti.get_data (LTI
// postMessage Storage, section 2) to the frame that data-target names, for
// the origin that data-origin names alone, and takes only the answer from
// that origin to the message it sent (section 1.1.1.1).
//
// Without a form #launch it stores the state and goes on to data-next, also
// when the storage refuses or does not answer, as in a tab that no page
// framed or opened, since the browser may hold the login's cookie. With the
// form, which only a browser without the cookie is sent, it reads the state
// into stored_state, clears the key, since a learning platform need keep only
// 4096 bytes for a tool (section 3.2), and posts the form, or shows #refusal.
//
// The learning platform answers without a request of its own (LTI OIDC Login
// with LTI Client Side postMessages, section 2.4), so 2 s is long for an
// answer; no document of 1EdTech bounds it.
"use strict";
(() => {
  const TIMEOUT_MILLISECONDS = 2000;
  const storage = document.getElementById("platform-storage");
  const { target, origin, key } = storage.dataset;
  const host = window.parent === window ? window.opener : window.parent;
  const send = (message) =>
    new Promise((resolve, reject) => {
      const id = crypto.randomUUID();
      const done = new AbortController();
      setTimeout(() => {
        done.abort();
        reject(new Error("the storage did not answer"));
      }, TIMEOUT_MILLISECONDS);
      addEventListener(
        "message",
        (event) => {
          const answer = event.data;
          if (
            event.origin !== origin ||
            typeof answer !== "object" ||
            answer === null ||
            answer.subject !== `${message.subject}.response` ||
            answer.message_id !== id
          ) {
            return;
          }
          done.abort();
          if (answer.error === undefined) {
            resolve(answer);
          } else {
            reject(new Error(String(answer.error.code)));
          }
        },
        { signal: done.signal },
      );
      try {
        const frame = target === "_parent" ? host : host.frames[target];
        frame.postMessage({ ...message, message_id: id }, origin);
      } catch (error) {
        done.abort();
        reject(error);
      }
    });
  const launch = document.getElementById("launch");
  if (launch === null) {
    const goOn = () => location.replace(storage.dataset.next);
    send({ subject: "lti.put_data", key, value: storage.dataset.value }).then(
      goOn,
      goOn,
    );
  } else {
    send({ subject: "lti.get_data", key }).then(
      async (answer) => {
        launch.elements.namedItem("stored_state").value = String(answer.value);
        // A key that stays is dropped with the learning platform's frame
        // (LTI postMessage Storage, section 4.1).
        await send({ subject: "lti.put_data", key }).catch(() => undefined);
        launch.submit();
      },
      () => {
        const refusal = document.getElementById("refusal");
        document.title = refusal.dataset.title;
        refusal.hidden = false;
      },
    );
  }
})();
