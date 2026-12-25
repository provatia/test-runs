/**
 * The two ways to a new test: from a template, whose parts, times, and
 * scoring are ready, or from scratch
 * (`specs/platform/staff-interface` "Two ways to a new test").
 */
import type { ReactNode } from "react";

import { Row } from "../../../components/index.ts";
import { itemBankStrings } from "../../../locales/item-bank/strings.ts";
import { useStrings } from "../../../locales/localization.tsx";
import { newTestStrings } from "../../../locales/new-test/strings.ts";
import { Page } from "../../../navigation/page.tsx";
import { Link } from "../../../navigation/routing.tsx";

/** The screen that asks which of the two an author takes. */
export function NewTest(): ReactNode {
  const { areas } = useStrings();
  const { itemBank } = itemBankStrings.useStrings();
  const { ways: words } = newTestStrings.useStrings();
  return (
    <Page
      title={itemBank.newTest}
      parent={{ to: "/item-bank", title: areas.itemBank }}
    >
      <ul className="provatia-rows">
        <Row
          title={<Link to="/item-bank/templates">{words.fromTemplate}</Link>}
        >
          {itemBank.templatePurpose}
        </Row>
        <Row title={<Link to="/item-bank/assembly">{words.fromScratch}</Link>}>
          {words.fromScratchPurpose}
        </Row>
      </ul>
    </Page>
  );
}
