/** The words of breaks, in English. */
export const ENGLISH_BREAKS = {
  take: "Take a break",
  /** Stands in place of `take` while the break asked for has not started. */
  cancel: "Cancel the break",
  waiting: "Your break has not started yet. Until it does, the time runs.",
  overtaken:
    "Your break did not start, because the test was paused first. After the pause, you can ask for it again.",
  usedUp: "Break time used up",
  endsRecording:
    "A break ends your recording now. What was recorded for this question is kept as your answer.",
  keepRecording: "Keep recording",
  endRecording: "End it and take a break",
  running: "You are on a break. Your time stands still.",
  left: (time: string) => `${time} of break time left`,
  untilEnd: (time: string) => `The test closes for everyone in ${time}`,
  lastMinute:
    "The last minute of your break time has begun. After it, the time of the test runs again by itself.",
  offline:
    "You are offline. You can go on with the test once the network is back.",
  returning: "You have asked to go on with the test.",
  returningOffline:
    "You are offline. The question opens by itself once the network is back. The time of the test may already be running.",
  over: "Your break is over. The time of the test is running.",
  testLeft: (time: string) => `${time} left in the test`,
  return: "Go on with the test",
};
