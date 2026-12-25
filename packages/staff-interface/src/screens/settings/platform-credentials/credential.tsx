/**
 * The screen of a platform credential: its scopes, whether it is valid,
 * and its revocation. Its secret is shown on no screen but the one that
 * issued it.
 */
import type { PlatformCredential } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { headingAfter, Notice, Popover } from "../../../components/index.ts";
import { ConfirmedButton } from "../../../forms/confirmed-button.tsx";
import { shownMoment } from "../../../language/time.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { settingsStrings } from "../../../locales/settings/strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { ActionLink } from "../../../navigation/routing.tsx";
import { credentialState } from "./list.tsx";

/** The screen of the platform credential `id`. */
export function PlatformCredentialScreen({
  id,
}: {
  readonly id: string;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = settingsStrings.useStrings();
  const language = useLanguage();
  const loaded = useLoaded<PlatformCredential>(
    `/v1/platform-credentials/${id}`,
  );
  const revoking = useOperation();
  const [revoked, setRevoked] = useState<PlatformCredential>();
  const credential = revoked ?? loaded.value;
  const parent = {
    to: "/settings/platform-credentials",
    title: areaStrings.platformCredentials.title,
  };
  if (credential === undefined) {
    return (
      <UnreadPage
        title={parent.title}
        parent={parent}
        refusal={loaded.refusal}
      />
    );
  }

  const revoke = async () => {
    const focusAfter = headingAfter();
    const answer = await revoking.send<PlatformCredential>(
      "POST",
      `/v1/platform-credentials/${id}/revocation`,
    );
    if (answer !== undefined) {
      setRevoked(answer.value);
      focusAfter();
    }
  };

  return (
    <Page
      title={credential.name}
      parent={parent}
      lead={
        <>
          <p>{credentialState(credential, areaStrings, language)}</p>
          <p>
            {areaStrings.platformCredentials.issued(
              shownMoment(credential.created_at, language),
            )}
          </p>
        </>
      }
      actions={
        <Popover look="text" label={strings.more}>
          <ActionLink
            to={`/settings/audit-trail?actor=${credential.id}`}
            variant="text"
          >
            {areaStrings.auditTrail.ofActor}
          </ActionLink>
        </Popover>
      }
    >
      <section className="staff-form">
        <h2>{areaStrings.platformCredentials.scopes}</h2>
        <dl className="staff-definitions">
          {credential.scopes.map((scope) => (
            <div key={scope}>
              <dt>
                <code>{scope}</code>
              </dt>
              <dd>
                {areaStrings.platformCredentials.scopeDescriptions[scope]}
              </dd>
            </div>
          ))}
        </dl>
      </section>
      {credential.revoked_at === null ? (
        <section className="staff-form">
          <RefusalNotice refusal={revoking.refusal} />
          <p>{areaStrings.platformCredentials.revokeExplanation}</p>
          <ConfirmedButton
            label={areaStrings.platformCredentials.revoke}
            confirmation={{
              title: areaStrings.platformCredentials.revokeTitle(
                credential.name,
              ),
              consequences: areaStrings.platformCredentials.revokeConsequences,
            }}
            onConfirm={() => {
              // The operation shows a refusal, and never rejects.
              void revoke();
            }}
          />
        </section>
      ) : revoked === undefined ? null : (
        <Notice>
          {areaStrings.platformCredentials.revokedNow(credential.name)}
        </Notice>
      )}
    </Page>
  );
}
