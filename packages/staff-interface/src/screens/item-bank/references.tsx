/** What keeps a content object from being deleted. */
import type { ReferencedBy, Scope } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLoaded } from "../../api/loading.ts";
import { itemBankStrings } from "../../locales/item-bank/strings.ts";
import { useStrings } from "../../locales/localization.tsx";
import { Link } from "../../navigation/routing.tsx";

/**
 * The title of what `GET path` answers with, called `id` until it is read
 * and where it is not.
 */
function TitleOf({
  path,
  id,
}: {
  readonly path: string;
  readonly id: string;
}): ReactNode {
  const { value } = useLoaded<{ readonly title: string }>(`${path}/${id}`, {
    isAside: true,
  });
  return value?.title ?? id;
}

/** What `referencedBy` names, which keeps content from being deleted. */
export function References({
  referencedBy,
  scopes,
}: {
  readonly referencedBy: ReferencedBy;
  readonly scopes: readonly Scope[];
}): ReactNode {
  const strings = useStrings();
  const { itemBank: words } = itemBankStrings.useStrings();
  const { examinations, test_versions: tests, deliveries } = referencedBy;
  const isShown = scopes.includes("examinations:read");
  return (
    <dl className="staff-facts">
      {examinations.length === 0 ? null : (
        <>
          <dt>{words.usedByExaminations}</dt>
          <dd>
            <ul className="staff-list">
              {examinations.map((examination) => (
                <li key={examination}>
                  {isShown ? (
                    <Link to={`/examinations/${examination}`}>
                      <TitleOf path="/v1/examinations" id={examination} />
                    </Link>
                  ) : (
                    examination
                  )}
                </li>
              ))}
            </ul>
          </dd>
        </>
      )}
      {tests.length === 0 ? null : (
        <>
          <dt>{words.usedByTests}</dt>
          <dd>
            <ul className="staff-list">
              {tests.map(({ test, version }) => (
                <li key={`${test} ${String(version)}`}>
                  <Link to={`/item-bank/${test}/versions/${String(version)}`}>
                    <TitleOf path="/v1/content" id={test} />{" "}
                    {strings.content.versionNumber(version)}
                  </Link>
                </li>
              ))}
            </ul>
          </dd>
        </>
      )}
      {deliveries.length === 0 ? null : (
        <>
          <dt>{words.usedByDeliveries}</dt>
          <dd>{deliveries.join(", ")}</dd>
        </>
      )}
    </dl>
  );
}
