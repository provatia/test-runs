/**
 * The staff member's own account, whatever their roles: the language the
 * interface shows them, whether keys do what buttons do, their password,
 * which they change with their current one and a code of their authenticator
 * app, where they are signed in, and signing out.
 */
import type { Me } from "@provatia/platform-client";
import { type ReactNode, useState, useSyncExternalStore } from "react";

import { request } from "../api/api.ts";
import { useLoaded } from "../api/loading.ts";
import { type Read, useOperation } from "../api/operation.ts";
import { errorAt, RefusalNotice } from "../api/refusal.tsx";
import { Button, Checkbox, Select, TextField } from "../components/index.ts";
import { CodeField } from "../forms/code-field.tsx";
import { ConfirmedButton } from "../forms/confirmed-button.tsx";
import { useDrafts } from "../forms/draft-store.tsx";
import { Form, onceSent } from "../forms/form.tsx";
import { useKeysSetting } from "../keys.ts";
import type { Language } from "../locales/locale.ts";
import { useStrings } from "../locales/localization.tsx";
import { Page } from "../navigation/page.tsx";
import { useToast } from "../toast.tsx";
import { listenTo } from "../window-events.ts";
import { OwnSessions } from "./own-sessions.tsx";

/** The language chosen, or none, which follows the browser. */
type LanguageChoice = Language | "browser";

/** The choice of the interface's language, which takes effect at once. */
function LanguageField({
  me,
  onChanged,
}: {
  readonly me: Me;
  readonly onChanged: (me: Me) => void;
}): ReactNode {
  const strings = useStrings();
  const choosing = useOperation();
  // The staff member the page holds has no tag, which this read gives; the
  // choice is offered once it has come.
  const own = useLoaded<Me>("/v1/me");
  const [tag, setTag] = useState<string>();
  const read: Read = {
    tag: tag ?? own.tag,
    renew: async () => {
      const again = await request<Me>("GET", "/v1/me");
      if (again.ok) {
        setTag(again.tag);
        onChanged(again.value);
      }
    },
  };
  const choose = async (choice: LanguageChoice) => {
    const changed = await choosing.send<Me>("PATCH", "/v1/me", {
      body: { locale: choice === "browser" ? null : choice },
      mediaType: "application/merge-patch+json",
      changes: read,
    });
    if (changed !== undefined) {
      setTag(changed.tag);
      onChanged(changed.value);
    }
  };
  if (read.tag === undefined) {
    return <RefusalNotice refusal={own.refusal} />;
  }
  return (
    <>
      <RefusalNotice refusal={choosing.refusal} />
      <Select<LanguageChoice>
        label={strings.account.language}
        value={me.locale ?? "browser"}
        options={[
          { value: "browser", label: strings.account.browserLanguage },
          { value: "en", label: strings.languages.en },
          { value: "id", label: strings.languages.id },
        ]}
        onChange={choose}
      />
    </>
  );
}

/** The form that changes the staff member's password. */
function PasswordForm(): ReactNode {
  const strings = useStrings();
  const say = useToast();
  const changing = useOperation();
  const [current, setCurrent] = useState("");
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  const { rules } = strings.account;

  const change = async () => {
    const changed = await changing.send<undefined>("POST", "/v1/me/password", {
      body: { current_password: current, password, code },
    });
    // A code is accepted once, so the next attempt takes another.
    setCode(onceSent(code, ""));
    if (changed !== undefined) {
      setCurrent(onceSent(current, ""));
      setPassword(onceSent(password, ""));
      say(strings.account.changed);
    }
  };

  return (
    <section className="staff-form">
      <h2>{strings.account.passwordHeading}</h2>
      <Form operation={changing} rules={rules} onSubmit={change}>
        <TextField
          label={strings.account.currentPassword}
          type="password"
          name="current_password"
          autoComplete="current-password"
          isRequired
          value={current}
          onChange={setCurrent}
          {...errorAt(changing.refusal, rules, "/current_password")}
        />
        <TextField
          label={strings.account.newPassword}
          description={strings.signInLink.passwordDescription}
          type="password"
          name="password"
          autoComplete="new-password"
          isRequired
          value={password}
          onChange={setPassword}
          {...errorAt(changing.refusal, rules, "/password")}
        />
        <CodeField
          value={code}
          onChange={setCode}
          {...errorAt(changing.refusal, rules, "/code")}
        />
        <Button variant="primary" type="submit">
          {strings.account.change}
        </Button>
      </Form>
    </section>
  );
}

/** The choice whether keys do what buttons do. */
function KeysField(): ReactNode {
  const words = useStrings().account;
  const [isOn, setIsOn] = useKeysSetting();
  return (
    <Checkbox
      label={words.keys}
      description={words.keysDescription}
      isSelected={isOn}
      onChange={setIsOn}
    />
  );
}

/** Calls `changed` when another tab has kept or deleted a draft. */
function onDraftsChanged(changed: () => void): () => void {
  return listenTo(["storage"], changed);
}

/**
 * The screen of the account of `me`, given back by `onChanged` changed, and
 * the end of the staff session, which `onSignedOut` is told of.
 */
export function Account({
  me,
  onChanged,
  onSignedOut,
}: {
  readonly me: Me;
  readonly onChanged: (me: Me) => void;
  readonly onSignedOut: () => void;
}): ReactNode {
  const strings = useStrings();
  const leaving = useOperation();
  const drafts = useDrafts();
  const losesNothing = useSyncExternalStore(onDraftsChanged, drafts.isEmpty);
  const words = strings.account;
  const signOut = async () => {
    const answer = await leaving.answerTo<undefined>("POST", "/v1/sign-out");
    // A staff session that had ended before is signed out as well.
    if (answer?.ok === true || answer?.status === 401) {
      drafts.clear();
      onSignedOut();
    }
  };
  return (
    <Page
      title={me.display_name}
      lead={
        <p>
          {[
            me.email_address,
            ...me.roles.map((role) => strings.roleNames[role]),
          ].join(", ")}
        </p>
      }
      actions={
        <ConfirmedButton
          label={words.signOut}
          {...(losesNothing
            ? {}
            : {
                confirmation: {
                  title: words.signOutTitle,
                  consequences: words.signOutConsequences,
                },
              })}
          onConfirm={signOut}
        />
      }
    >
      <RefusalNotice refusal={leaving.refusal} />
      <div className="staff-form">
        <LanguageField me={me} onChanged={onChanged} />
        <KeysField />
      </div>
      <PasswordForm />
      <OwnSessions />
    </Page>
  );
}
