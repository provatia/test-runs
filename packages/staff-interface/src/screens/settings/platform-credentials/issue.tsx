/**
 * Issuing a platform credential: its name, its scopes, and when it
 * expires, and then the secret that its issue discloses once.
 */
import type { IssuedCredential, Scope } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useRenewActorNames } from "../../../api/actor-names.tsx";
import { useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import {
  Button,
  CheckboxGroup,
  DateTimeField,
  focusHeading,
  Notice,
  TextField,
} from "../../../components/index.ts";
import { Form } from "../../../forms/form.tsx";
import { useStrings } from "../../../locales/localization.tsx";
import { settingsStrings } from "../../../locales/settings/strings.ts";
import { Page } from "../../../navigation/page.tsx";
import { ActionLink } from "../../../navigation/routing.tsx";
import { ShownOnce } from "../shown-once.tsx";

/** Every scope, those of one subject together. */
const SCOPES: readonly Scope[] = [
  "content:read",
  "content:write",
  "candidates:read",
  "candidates:write",
  "examinations:read",
  "examinations:write",
  "admission:write",
  "invigilation:read",
  "invigilation:write",
  "coordination:write",
  "marks:read",
  "marks:write",
  "results:read",
  "results:release",
  "results:write",
  "records:delete",
  "events:read",
  "audit:read",
];

/** The form; `onIssued` is given the credential it issues. */
function IssueForm({
  onIssued,
}: {
  readonly onIssued: (issued: IssuedCredential) => void;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = settingsStrings.useStrings();
  const issuing = useOperation();
  const renewNames = useRenewActorNames();
  const [name, setName] = useState("");
  const [scopes, setScopes] = useState<readonly Scope[]>([]);
  const [expiresAt, setExpiresAt] = useState<string | null>();
  const { rules, scopeDescriptions } = areaStrings.platformCredentials;

  const issue = async () => {
    if (expiresAt === null) {
      // A time half entered would leave a credential that never expires.
      issuing.refuse("/expires_at");
      return;
    }
    const issued = await issuing.send<IssuedCredential>(
      "POST",
      "/v1/platform-credentials",
      {
        body: {
          name,
          scopes,
          ...(expiresAt === undefined ? {} : { expires_at: expiresAt }),
        },
        act: areaStrings.platformCredentials.issueTitle(name),
      },
    );
    if (issued !== undefined) {
      renewNames();
      onIssued(issued.value);
    }
  };

  return (
    <Form
      operation={issuing}
      rules={rules}
      onSubmit={() => {
        // The operation shows a refusal, and never rejects.
        void issue();
      }}
    >
      <TextField
        label={areaStrings.platformCredentials.name}
        description={areaStrings.platformCredentials.nameDescription}
        name="name"
        autoComplete="off"
        isRequired
        value={name}
        onChange={setName}
        {...errorAt(issuing.refusal, rules, "/name")}
      />
      <CheckboxGroup<Scope>
        label={areaStrings.platformCredentials.scopes}
        options={SCOPES.map((scope) => ({
          value: scope,
          label: scopeDescriptions[scope],
          description: <code>{scope}</code>,
        }))}
        value={scopes}
        onChange={setScopes}
        {...errorAt(issuing.refusal, rules, "/scopes")}
      />
      <DateTimeField
        label={areaStrings.platformCredentials.expiresAt}
        partLabels={strings.time.parts}
        description={areaStrings.platformCredentials.expiresAtDescription}
        onChange={setExpiresAt}
        {...errorAt(issuing.refusal, rules, "/expires_at")}
      />
      <Button variant="primary" type="submit">
        {areaStrings.platformCredentials.submit}
      </Button>
    </Form>
  );
}

/** The screen that issues a platform credential. */
export function IssuePlatformCredential(): ReactNode {
  const areaStrings = settingsStrings.useStrings();
  const [issued, setIssued] = useState<IssuedCredential>();
  const parent = {
    to: "/settings/platform-credentials",
    title: areaStrings.platformCredentials.title,
  };
  if (issued === undefined) {
    return (
      <Page
        key="form"
        title={areaStrings.platformCredentials.issue}
        parent={parent}
      >
        <IssueForm
          onIssued={(credential) => {
            setIssued(credential);
            focusHeading();
          }}
        />
      </Page>
    );
  }
  return (
    <Page
      key="issued"
      title={areaStrings.platformCredentials.issuedTitle(
        issued.platform_credential.name,
      )}
      parent={parent}
    >
      <div className="staff-form">
        {issued.secret === undefined ? (
          <Notice tone="error">
            {areaStrings.platformCredentials.secretLost}
          </Notice>
        ) : (
          <>
            <p>{areaStrings.platformCredentials.secretInstructions}</p>
            <ShownOnce
              kind="secret"
              label={areaStrings.platformCredentials.secret}
              value={issued.secret}
            />
          </>
        )}
        <div className="staff-actions">
          <ActionLink to="/settings/platform-credentials">
            {areaStrings.platformCredentials.toList}
          </ActionLink>
        </div>
      </div>
    </Page>
  );
}
