/** The fake microphones of the browsers, for what records a candidate's voice. */

/**
 * The launch options of Chromium with its fake microphone, which the browser
 * grants each page where `isAllowed`, as a candidate allows it, and refuses
 * otherwise. On macOS, Chromium asks the system for a microphone, fake or
 * not, so the terminal the tests run from needs access to it (System
 * Settings, Privacy & Security, Microphone).
 */
export function fakeMicrophone(isAllowed: boolean) {
  return {
    args: [
      "--use-fake-device-for-media-stream",
      `--use-fake-ui-for-media-stream${isAllowed ? "" : "=deny"}`,
    ],
  };
}

/** The launch options of Firefox with its fake microphone, granted each page. */
export const FIREFOX_FAKE_MICROPHONE = {
  firefoxUserPrefs: {
    "media.navigator.streams.fake": true,
    "media.navigator.permission.disabled": true,
  },
};
