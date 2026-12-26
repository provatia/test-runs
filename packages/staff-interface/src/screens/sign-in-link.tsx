/**
 * The screen of a sign-in link, an invitation, `invitation#<secret>`, or a
 * reset, `reset#<secret>`: the staff member chooses a password, then enrols
 * in two-step verification by adding the key the assessment platform
 * discloses to an authenticator app and entering the code it shows, which
 * signs them in. The secret is read from the fragment, which reaches no
 * server, kept in memory alone, and removed from the address, so that the
 * history keeps no usable link.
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
import { copyText } from "../clipboard.ts";
import { Button, ButtonLink, Notice, TextField } from "../components/index.ts";
import { CodeField } from "../forms/code-field.tsx";
import { onceSent } from "../forms/once-sent.ts";
import { grouped } from "../language/grouped.ts";
import { usePageTitle, useStrings } from "../locales/localization.tsx";
import { navigate } from "../navigation/routing.tsx";
import { useToast } from "../toast.tsx";
import { listenTo } from "../window-events.ts";

/** Where the staff member is in setting up their sign-in. */
type Step =
  | { readonly name: "password" }
  | {
      readonly name: "verification";
      readonly enrollment: Enrollment;
      /** The image of the key's QR code, if it has loaded. */
      readonly qrCode: string | undefined;
    };

/** A phone or a tablet, which cannot scan a code that it shows itself. */
const HAND_HELD = "(hover: none) and (pointer: coarse)";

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

/**
 * The key of `enrollment`, to add to an authenticator app: `qrCode` to scan
 * with a phone, or on one a link that opens the app with the key, which is
 * where most staff members open the link they are sent.
 */
function Key({
  enrollment,
  qrCode,
}: {
  readonly enrollment: Enrollment;
  readonly qrCode: string | undefined;
}): ReactNode {
  const words = useStrings().signInLink;
  const say = useToast();
  const [isHandHeld] = useState(() => window.matchMedia(HAND_HELD).matches);
  const shown = (
    <>
      {qrCode === undefined ? null : (
        <img className="staff-qr-code" src={qrCode} alt={words.qrCode} />
      )}
      <dl className="staff-key">
        <dt>{words.key}</dt>
        <dd>
          <code>{grouped(enrollment.secret)}</code>
        </dd>
      </dl>
      <p>{words.keyShownOnce}</p>
    </>
  );
  if (!isHandHeld) {
    return (
      <>
        <p>{words.verificationInstructions}</p>
        {shown}
      </>
    );
  }
  return (
    <>
      <p>{words.eachSignIn}</p>
      <div className="staff-actions">
        <ButtonLink href={enrollment.key_uri}>{words.openApp}</ButtonLink>
        <Button
          variant="text"
          onPress={async () => {
            const isCopied = await copyText(enrollment.secret);
            say(isCopied ? words.keyCopied : words.keyNotCopied);
          }}
        >
          {words.copyKey}
        </Button>
      </div>
      <details className="staff-details">
        <summary>{words.scanWithAnother}</summary>
        {shown}
      </details>
    </>
  );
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

  // The secret leaves the address before the screen is shown. Another link
  // opened in this tab changes the fragment alone, which loads no page.
  useLayoutEffect(() => {
    if (window.location.hash !== "") {
      window.history.replaceState(null, "", window.location.pathname);
    }
    return listenTo(["hashchange"], () => window.location.reload());
  }, []);

  // The second step takes the focus to its heading, which a screen reader
  // then reads.
  useEffect(() => {
    heading.current?.focus();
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
      navigate("/");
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
      ) : (
        <form
          className="staff-form"
          noValidate
          onSubmit={submit(() => confirm())}
        >
          <p>
            {strings.signInLink.signsInTo(
              step.enrollment.organization_name,
              window.location.host,
              step.enrollment.roles.map((role) => strings.roleNames[role]),
            )}
          </p>
          <h2 ref={heading} tabIndex={-1}>
            {strings.signInLink.verificationHeading}
          </h2>
          {notice}
          <Key enrollment={step.enrollment} qrCode={step.qrCode} />
          <CodeField
            value={code}
            onChange={setCode}
            onWhole={(whole) => start(() => confirm(whole))}
            errorMessage={fieldError?.text}
          />
          <Button variant="primary" type="submit">
            {strings.signIn.submit}
          </Button>
        </form>
      )}
    </main>
  );
}
