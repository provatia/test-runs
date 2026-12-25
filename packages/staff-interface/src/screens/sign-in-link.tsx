/**
 * The screen of a sign-in link, an invitation, `invitation#<secret>`, or a
 * reset, `reset#<secret>`: the staff member chooses a password, then enrols
 * in two-step verification by adding the key the assessment platform
 * discloses to an authenticator app and entering the code it shows. The
 * secret is read from the fragment, which reaches no server, kept in memory
 * alone, and removed from the address, so that the history keeps no usable
 * link.
 */
import { type Enrollment, request } from "@provatia/platform-client";
import wordmark from "@provatia/tokens/wordmark.svg";
import {
  type ReactNode,
  type SubmitEvent,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { type Refusal, RefusalNotice } from "../api/refusal.tsx";
import { Button, Notice, TextField } from "../components/index.ts";
import { CodeField } from "../forms/code-field.tsx";
import { onceSent } from "../forms/form.tsx";
import { grouped } from "../language/grouped.ts";
import { usePageTitle, useStrings } from "../locales/localization.tsx";
import { Link } from "../navigation/routing.tsx";

/** Where the staff member is in setting up their sign-in. */
type Step =
  | { readonly name: "password" }
  | {
      readonly name: "verification";
      readonly enrollment: Enrollment;
      /** The image of the key's QR code, if it has loaded. */
      readonly qrCode: string | undefined;
    }
  | { readonly name: "ready" };

/**
 * The image of the QR code of `keyUri`; none where its code does not load,
 * since the key is shown beside it, to be entered by hand.
 */
async function loadQrCode(keyUri: string): Promise<string | undefined> {
  try {
    return (await import("../qr-code.ts")).qrCodeImage(keyUri);
  } catch {
    return undefined;
  }
}

/** The screen of a sign-in link. */
export function SignInLink(): ReactNode {
  const strings = useStrings();
  usePageTitle(strings.signInLink.title);
  const [secret] = useState(() => window.location.hash.slice(1));
  const [step, setStep] = useState<Step>({ name: "password" });
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  /** Why the field is refused, or else why the request was. */
  const [fieldError, setFieldError] = useState<{ readonly text: string }>();
  const [refusal, setRefusal] = useState<Refusal>();
  const pending = useRef(false);
  /** Whether a code was sent and no answer came. */
  const unanswered = useRef(false);
  /** Whether a code was refused, which empties the field. */
  const refused = useRef(false);
  const heading = useRef<HTMLHeadingElement>(null);
  const main = useRef<HTMLElement>(null);
  const shownStep = useRef(step.name);

  // The secret leaves the address before the screen is shown.
  useLayoutEffect(() => {
    if (window.location.hash !== "") {
      window.history.replaceState(null, "", window.location.pathname);
    }
  }, []);

  // A new step takes the focus to its heading, which a screen reader then
  // reads.
  useEffect(() => {
    if (shownStep.current !== step.name) {
      shownStep.current = step.name;
      heading.current?.focus();
    }
  }, [step.name]);

  // A refused field takes the focus, so that its reason is read at once.
  useEffect(() => {
    if (fieldError !== undefined) {
      main.current
        ?.querySelector<HTMLElement>("input[aria-invalid='true']")
        ?.focus();
    }
  }, [fieldError]);

  const choosePassword = async () => {
    const set = await request<undefined>("POST", "/v1/sign-in-link/password", {
      body: { password },
      bearer: secret,
    });
    if (!set.ok) {
      if (set.status === 422) {
        setFieldError({
          text:
            set.problem?.code === "password_too_common"
              ? strings.problems.password_too_common
              : strings.signInLink.passwordLength,
        });
      } else {
        setRefusal(set);
      }
      return;
    }
    const enrollment = await request<Enrollment>(
      "POST",
      "/v1/sign-in-link/enrollment",
      { bearer: secret },
    );
    if (enrollment.ok) {
      setStep({
        name: "verification",
        enrollment: enrollment.value,
        qrCode: await loadQrCode(enrollment.value.key_uri),
      });
    } else {
      setRefusal(enrollment);
    }
  };

  const confirm = async (entered = code) => {
    if (entered === "") {
      // Enter after the last digit may come after the refusal, whose reason
      // stays.
      setFieldError({
        text: refused.current
          ? strings.signInLink.codeNotAccepted
          : strings.signIn.missingCode,
      });
      return;
    }
    const confirmed = await request<undefined>(
      "POST",
      "/v1/sign-in-link/enrollment/confirmation",
      { body: { code: entered }, bearer: secret },
    );
    // The link ends with the enrolment: refused after a code whose answer was
    // lost, it was that code that ended it.
    if (confirmed.ok || (confirmed.status === 401 && unanswered.current)) {
      setStep({ name: "ready" });
    } else if (confirmed.status === 422) {
      refused.current = true;
      setCode(onceSent(entered, ""));
      setFieldError({ text: strings.signInLink.codeNotAccepted });
    } else {
      unanswered.current ||= confirmed.status === 0;
      setRefusal(confirmed);
    }
  };

  const start = (action: () => Promise<void>) => {
    if (!pending.current) {
      pending.current = true;
      // What refused the last attempt goes, and the same words said again are
      // announced again.
      setFieldError(undefined);
      setRefusal(undefined);
      // Each action shows its refusal, and request never rejects.
      void action().finally(() => {
        pending.current = false;
      });
    }
  };
  const submit = (action: () => Promise<void>) => (event: SubmitEvent) => {
    event.preventDefault();
    start(action);
  };

  const mark = (
    <img className="staff-wordmark" src={wordmark} alt={strings.product} />
  );
  const notice =
    refusal?.status === 401 ? (
      <Notice tone="error">{strings.signInLink.linkNotValid}</Notice>
    ) : (
      <RefusalNotice refusal={refusal} />
    );

  if (secret === "") {
    return (
      <main className="staff-narrow">
        {mark}
        <h1>{strings.signInLink.title}</h1>
        <p>{strings.signInLink.linkMissing}</p>
      </main>
    );
  }

  return (
    <main ref={main} className="staff-narrow">
      {mark}
      <h1>{strings.signInLink.title}</h1>
      {step.name === "password" ? (
        <form
          className="staff-form"
          noValidate
          onSubmit={submit(choosePassword)}
        >
          <h2>{strings.signInLink.passwordHeading}</h2>
          {notice}
          <TextField
            label={strings.signInLink.password}
            description={strings.signInLink.passwordDescription}
            type="password"
            name="password"
            autoComplete="new-password"
            isRequired
            value={password}
            onChange={setPassword}
            {...(fieldError === undefined
              ? {}
              : { errorMessage: fieldError.text })}
          />
          <Button variant="primary" type="submit">
            {strings.signInLink.continue}
          </Button>
        </form>
      ) : step.name === "verification" ? (
        <form
          className="staff-form"
          noValidate
          onSubmit={submit(() => confirm())}
        >
          <h2 ref={heading} tabIndex={-1}>
            {strings.signInLink.verificationHeading}
          </h2>
          {notice}
          <p>{strings.signInLink.verificationInstructions}</p>
          {step.qrCode === undefined ? null : (
            <img
              className="staff-qr-code"
              src={step.qrCode}
              alt={strings.signInLink.qrCode}
            />
          )}
          <dl className="staff-key">
            <dt>{strings.signInLink.key}</dt>
            <dd>
              <code>{grouped(step.enrollment.secret, " ")}</code>
            </dd>
          </dl>
          <p>{strings.signInLink.keyShownOnce}</p>
          <CodeField
            value={code}
            onChange={setCode}
            onWhole={(whole) => {
              start(() => confirm(whole));
            }}
            errorMessage={fieldError?.text}
          />
          <Button variant="primary" type="submit">
            {strings.signInLink.confirm}
          </Button>
        </form>
      ) : (
        <section className="staff-form">
          <h2 ref={heading} tabIndex={-1}>
            {strings.signInLink.readyHeading}
          </h2>
          <p>{strings.signInLink.ready}</p>
          <Link to="/">{strings.signInLink.toSignIn}</Link>
        </section>
      )}
    </main>
  );
}
