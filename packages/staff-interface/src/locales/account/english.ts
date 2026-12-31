/**
 * The strings in English of the screen of one's own account and of a sign-in
 * link, which load with either, and with the settings, which lead to the first.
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
  signInLink: {
    title: "Set up your sign-in",
    linkMissing: "Open the link you were given to set up your sign-in.",
    linkNotValid:
      "This link has been used, or is too old. Ask an administrator for a new one.",
    passwordHeading: "Choose a password",
    password: "Password",
    passwordDescription: "15 to 128 characters, of any kind.",
    passwordLength: "Enter a password of 15 to 128 characters.",
    continue: "Continue",
    /** Where they will sign in, and as what. */
    signsInTo: (
      organization: string,
      address: string,
      roles: readonly string[],
    ) =>
      `${organization}, at ${address}. Your ${roles.length === 1 ? "role" : "roles"}: ${roles.join(", ")}`,
    verificationHeading: "Add your authenticator app",
    verificationInstructions:
      "Scan this with an authenticator app on your phone, such as Google Authenticator, or type the key into it. Then enter the 6 digits it shows.",
    /** On a device that cannot scan its own screen. */
    eachSignIn:
      "Each time you sign in, you type 6 digits from that app. If you have none, install one first, such as Google Authenticator.",
    openApp: "Open the app",
    copyKey: "Copy the key",
    keyCopied: "The key is copied.",
    keyNotCopied:
      "The browser did not let the key be copied. It stands under “Scan with another device”.",
    scanWithAnother: "Scan with another device",
    qrCode: "QR code of your key",
    key: "Key",
    keyShownOnce: "The key is shown here only.",
    codeNotAccepted:
      "This code was not accepted. Enter the one your app shows now.",
  },
};
