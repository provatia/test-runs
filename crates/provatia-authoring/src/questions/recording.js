// The module of the recording interaction for a player that does not run its
// own. Once the candidate presses Start and the browser gives the microphone,
// it counts down the seconds of `data-preparation-seconds`, then records for
// those of `data-response-seconds`, once. Its response is the recording, a
// file, and its state is that response as JSON. It restores either. Where the
// browser has no recorder, or the player gives no microphone, it says so.
define(["qtiCustomInteractionContext"], (qtiCustomInteractionContext) => {
  "use strict";

  const typeIdentifier = "urn:provatia:interaction:recording";
  // Every browser plays AAC in MP4; one that cannot record it chooses.
  const aac = "audio/mp4;codecs=mp4a.40.2";
  // In both languages, since a module is not told the candidate's.
  const texts = {
    start: { en: "Start", id: "Mulai" },
    ready: {
      en: "Your answer is recorded with the microphone, once. Press Start, and allow the microphone when the browser asks.",
      id: "Jawaban Anda direkam dengan mikrofon, satu kali. Tekan Mulai, lalu izinkan mikrofon saat browser meminta.",
    },
    preparing: {
      en: "Prepare your answer. Recording starts by itself when the time is up.",
      id: "Siapkan jawaban Anda. Perekaman dimulai sendiri saat waktu habis.",
    },
    recording: {
      en: "Recording. Speak now, and stay on this question until the time is up.",
      id: "Merekam. Bicaralah sekarang, dan tetaplah di soal ini sampai waktu habis.",
    },
    recorded: {
      en: "Your answer is recorded.",
      id: "Jawaban Anda sudah direkam.",
    },
    failed: {
      en: "Nothing was recorded. Allow the microphone in the browser, or connect one, then press Start again. If that does not help, this player cannot record a spoken answer.",
      id: "Tidak ada yang terekam. Izinkan mikrofon di browser, atau sambungkan mikrofon, lalu tekan Mulai lagi. Jika tidak membantu, pemutar ini tidak dapat merekam jawaban lisan.",
    },
    unrecorded: {
      en: "No answer was recorded.",
      id: "Tidak ada jawaban yang direkam.",
    },
    impossible: {
      en: "This player cannot record a spoken answer.",
      id: "Pemutar ini tidak dapat merekam jawaban lisan.",
    },
  };

  /** Writes `text` into `element`, a line for each language. */
  function write(element, text) {
    const lines = Object.entries(text).map(([language, words]) => {
      const line = document.createElement("span");
      line.lang = language;
      line.style.display = "block";
      line.textContent = words;
      return line;
    });
    element.replaceChildren(...lines);
  }

  qtiCustomInteractionContext.register({
    typeIdentifier,
    getInstance(dom, configuration, state) {
      const { boundTo, properties, responseIdentifier } = configuration;
      const { preparationSeconds, responseSeconds } = properties;
      // A player that kept no state gives the value of the response, alone or,
      // as PCI 1.0 has it, under its identifier.
      const held = boundTo?.[responseIdentifier] ?? boundTo;
      let response = held?.base?.file ? held : undefined;
      if (state) {
        response = JSON.parse(state);
      }
      let isRemoved = false;
      let microphone;
      let ticks;
      const status = document.createElement("p");
      status.setAttribute("role", "status");
      status.tabIndex = -1;
      const timer = document.createElement("p");
      timer.setAttribute("role", "timer");
      const start = document.createElement("button");
      start.type = "button";
      // As high as a finger needs, in the font of the page.
      start.style.cssText =
        "min-height: 2.75rem; padding: 0 1rem; font: inherit";
      write(start, texts.start);
      dom.append(status, timer, start);

      /** Shows the button to start, or takes it away with its focus. */
      function offerStart(isOffered) {
        if (!isOffered && start.matches(":focus")) {
          status.focus();
        }
        start.hidden = !isOffered;
      }

      /** Says `text`, and offers to start after `ready` and `failed`. */
      function say(text) {
        clearInterval(ticks);
        timer.hidden = true;
        write(status, text);
        offerStart(text === texts.ready || text === texts.failed);
      }

      /** Says `text`, and counts `seconds` down, or until the microphone goes. */
      function countDown(text, seconds) {
        say(text);
        timer.hidden = false;
        const end = performance.now() + seconds * 1000;
        return new Promise((resolve) => {
          const tick = () => {
            const left = Math.ceil((end - performance.now()) / 1000);
            timer.textContent = `${Math.max(0, left)} s`;
            if (left <= 0 || !microphone.active) {
              resolve();
            }
          };
          ticks = setInterval(tick, 200);
          tick();
        });
      }

      function release() {
        microphone?.getTracks().forEach((track) => track.stop());
      }

      const instance = {
        typeIdentifier,
        getResponse: () => response,
        getState: () =>
          response === undefined ? "" : JSON.stringify(response),
        oncompleted() {
          isRemoved = true;
          clearInterval(ticks);
          release();
        },
      };

      /** Records once, and gives the answer. */
      async function record() {
        offerStart(false);
        try {
          microphone = await navigator.mediaDevices.getUserMedia({
            audio: true,
          });
          if (isRemoved) {
            return;
          }
          await countDown(texts.preparing, preparationSeconds);
          const recorder = new MediaRecorder(microphone, {
            mimeType: MediaRecorder.isTypeSupported(aac) ? aac : "",
            audioBitsPerSecond: 32_000,
          });
          const parts = [];
          recorder.ondataavailable = ({ data }) => parts.push(data);
          // At the time, or by itself where it fails or the microphone goes.
          const stopped = new Promise((resolve) => {
            recorder.onstop = resolve;
          });
          // A part each second: Safari's last is empty once the microphone went.
          recorder.start(1000);
          await Promise.race([
            countDown(texts.recording, responseSeconds),
            stopped,
          ]);
          if (recorder.state !== "inactive") {
            recorder.stop();
          }
          await stopped;
          const recorded = new Blob(parts, { type: parts[0]?.type });
          if (recorded.size === 0) {
            throw new Error("nothing was recorded");
          }
          if (isRemoved) {
            return;
          }
          const url = await new Promise((resolve, reject) => {
            const reader = new FileReader();
            reader.onload = () => resolve(reader.result);
            reader.onerror = reject;
            reader.readAsDataURL(recorded);
          });
          const mime = recorded.type.split(";")[0];
          response = {
            base: {
              file: {
                data: url.split(",").pop(),
                mime,
                name: `recording.${mime.split("/")[1]}`,
              },
            },
          };
          say(texts.recorded);
          dom.dispatchEvent(
            new CustomEvent("qti-interaction-changed", {
              bubbles: true,
              cancelable: true,
              detail: {
                interaction: instance,
                responseIdentifier,
                value: response,
              },
            }),
          );
        } catch {
          // The microphone is refused, missing, or gone, or heard nothing.
          if (!isRemoved) {
            say(texts.failed);
          }
        } finally {
          release();
        }
      }

      start.addEventListener("click", record);
      const canRecord =
        navigator.mediaDevices !== undefined &&
        window.MediaRecorder !== undefined &&
        // A player that gives its frame no microphone, where Chromium says so.
        document.featurePolicy?.allowsFeature("microphone") !== false;
      const isOpen = (configuration.status ?? "interacting") === "interacting";
      if (response !== undefined) {
        say(texts.recorded);
      } else if (!isOpen) {
        say(texts.unrecorded);
      } else {
        say(canRecord ? texts.ready : texts.impossible);
      }
      configuration.onready(instance, instance.getState());
      return instance;
    },
  });
});
