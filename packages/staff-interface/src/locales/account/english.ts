/**
 * The strings in English of the screen of one's own account, which load with it,
 * and with the settings, which lead to it.
 */
import { counted } from "../english.ts";

export const ENGLISH = {
  account: {
    title: "Your account",
    purpose: "Your language, your password, and where you are signed in.",
    signOut: "Sign out",
    signOutTitle: "Sign out, and lose what you have not saved?",
    signOutConsequences:
      "Something you entered on another page is not saved yet. It is still there if you go back to it now.",
    language: "Language",
    browserLanguage: "Your browser's language",
    keys: "Keys do what buttons do",
    keysDescription:
      "Such as a digit that gives a mark. Turn them off if you speak to your computer, or if keys are pressed by accident. This browser keeps your choice.",
    passwordHeading: "Change your password",
    currentPassword: "Current password",
    newPassword: "New password",
    change: "Change the password",
    changed: "Your password is changed. Every other browser is signed out.",
    rules: {
      "/current_password": "Enter your current password.",
      "/password": "Enter a password of 15 to 128 characters.",
      "/code": "Enter the 6 digits your authenticator app shows.",
    },
  },
  ownSessions: {
    heading: "Where you are signed in",
    purpose:
      "Sign out one that you do not know, or that you left open somewhere else.",
    browserOn: (browser: string, system: string) => `${browser} on ${system}`,
    unknown: "Unknown browser",
    current: "This one",
    times: (start: string, last: string) =>
      `Signed in: ${start}. Last used: ${last}.`,
    end: "Sign out",
    endOf: (name: string) => `Sign out ${name}`,
    endTitle: (name: string) => `Sign out ${name}?`,
    endOthers: "Sign out all others",
    endOthersTitle: "Sign out all others?",
    ended: (count: number) =>
      `Signed out in ${counted(count, "other browser")}.`,
  },
};
