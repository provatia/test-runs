/**
 * The sign-in screen: an email address and a password, and then, on a step of
 * its own, the code of an authenticator app, which is sent once it is whole.
 * Every sign-in the assessment platform does not accept is answered with one
 * message, whatever was wrong (`specs/platform/staff-interface/navigation`
 * "Sign-in that is not accepted"), and the email address entered is kept. One
 * that gets no answer asks for the next code alone.
 */
import { request } from "@provatia/platform-client";
import wordmark from "@provatia/tokens/wordmark.svg";
import { type ReactNode, useLayoutEffect, useRef, useState } from "react";

import { type Refusal, RefusalNotice } from "../api/refusal.tsx";
import { Button, Notice, TextField } from "../components/index.ts";
import { CodeField } from "../forms/code-field.tsx";
import { onceSent } from "../forms/once-sent.ts";
import { moveOn } from "../heading.ts";
import { usePageTitle, useStrings } from "../locales/localization.tsx";

/** The step: the email address with the password, or the code. */
type Step = "password" | "code";

/** The sign-in screen; `onSignedIn` is called once a staff session starts. */
export function SignIn({
  endedFor,
  onSignedIn,
}: {
  /**
   * The email address of the staff member whose staff session has ended,
   * when the screen asks them to sign in again.
   */
  readonly endedFor?: string;
  readonly onSignedIn: () => void;
}): ReactNode {
  const strings = useStrings();
  const words = strings.signIn;
  usePageTitle(words.title);
  const [step, setStep] = useState<Step>("password");
  const [emailAddress, setEmailAddress] = useState(endedFor ?? "");
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  const [isMissing, setIsMissing] = useState(false);
  const [refusal, setRefusal] = useState<Refusal>();
  const [presses, setPresses] = useState(0);
  const pending = useRef(false);
  const form = useRef<HTMLFormElement>(null);

  // Each step, each refusal, and each press of its button take the focus to
  // the first field left to fill in, which a press names when it is empty.
  useLayoutEffect(() => {
    [...(form.current?.querySelectorAll("input") ?? [])]
      .find(({ value }) => value === "")
      ?.focus();
  }, [step, refusal, presses]);

  // The focus goes with its field, to the screen that takes its place.
  useLayoutEffect(() => moveOn, []);

  const signIn = async (entered: string) => {
    if (pending.current) {
      return;
    }
    pending.current = true;
    // What is said again of the next is then announced again.
    setRefusal(undefined);
    const answer = await request<undefined>("POST", "/v1/sign-in", {
      body: { email_address: emailAddress, password, code: entered },
    });
    pending.current = false;
    if (answer.ok) {
      onSignedIn();
      return;
    }
    setCode(onceSent(entered, ""));
    if (answer.status === 401) {
      setPassword(onceSent(password, ""));
      setStep("password");
    }
    setRefusal(answer);
  };
  const submit = () => {
    setPresses((before) => before + 1);
    if (step === "password") {
      const isWhole = emailAddress !== "" && password !== "";
      setIsMissing(!isWhole);
      if (isWhole) {
        setRefusal(undefined);
        setStep("code");
      }
    } else if (code === "") {
      setIsMissing(true);
    } else {
      // signIn shows a refusal, and request never rejects.
      void signIn(code);
    }
  };
  const missing = (value: string, errorMessage: string) =>
    isMissing && value === "" ? { errorMessage } : {};

  return (
    <main className="staff-narrow">
      <img className="staff-wordmark" src={wordmark} alt={strings.product} />
      <h1>{words.title}</h1>
      {endedFor === undefined ? null : (
        // Announced, since the focus goes to the password.
        <p role="alert">{words.ended}</p>
      )}
      <form
        ref={form}
        className="staff-form"
        noValidate
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        {refusal?.status === 401 ? (
          <Notice tone="error">{words.notAccepted}</Notice>
        ) : (
          <RefusalNotice refusal={refusal} />
        )}
        {step === "password" ? (
          <>
            <TextField
              label={words.emailAddress}
              type="email"
              name="email_address"
              autoComplete="username"
              inputMode="email"
              isRequired
              value={emailAddress}
              onChange={setEmailAddress}
              {...missing(emailAddress, words.missingEmailAddress)}
            />
            <TextField
              label={words.password}
              type="password"
              name="password"
              autoComplete="current-password"
              isRequired
              value={password}
              onChange={setPassword}
              {...missing(password, words.missingPassword)}
            />
            <Button variant="primary" type="submit">
              {words.continue}
            </Button>
          </>
        ) : (
          <>
            <p>{emailAddress}</p>
            <CodeField
              value={code}
              onChange={setCode}
              onWhole={(whole) => {
                // signIn shows a refusal, and request never rejects.
                void signIn(whole);
              }}
              {...missing(code, words.missingCode)}
            />
            <div className="staff-actions">
              <Button variant="primary" type="submit">
                {words.submit}
              </Button>
              <Button
                variant="text"
                onPress={() => {
                  setIsMissing(false);
                  setStep("password");
                }}
              >
                {words.back}
              </Button>
            </div>
          </>
        )}
      </form>
    </main>
  );
}
