/**
 * The groups of candidate records, each a link to its screen, and the form
 * that creates one.
 */
import type { Group } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { usePages } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { errorAt } from "../../api/refusal.tsx";
import { Button, Row, TextField } from "../../components/index.ts";
import { Form } from "../../forms/form.tsx";
import { Listing } from "../../lists/listing.tsx";
import { candidatesStrings } from "../../locales/candidates/strings.ts";
import { useStrings } from "../../locales/localization.tsx";
import { Page } from "../../navigation/page.tsx";
import { Link, useNavigate } from "../../navigation/routing.tsx";

/** The form that creates a group, whose screen then opens. */
function CreateForm(): ReactNode {
  const strings = useStrings();
  const words = candidatesStrings.useStrings();
  const creating = useOperation();
  const navigate = useNavigate();
  const [name, setName] = useState("");
  const rules = { ...words.groupRules, ...strings.problems };
  const create = async () => {
    const created = await creating.send<Group>("POST", "/v1/groups", {
      body: { name },
    });
    if (created !== undefined) {
      navigate(`/candidates/groups/${created.value.id}`);
    }
  };
  return (
    <section className="staff-form">
      <h2>{words.newGroup}</h2>
      <Form
        operation={creating}
        rules={rules}
        onSubmit={() => {
          // The operation shows a refusal, and never rejects.
          void create();
        }}
      >
        <TextField
          label={words.groupName}
          name="name"
          autoComplete="off"
          isRequired
          value={name}
          onChange={setName}
          {...errorAt(creating.refusal, rules, "/name")}
        />
        <Button variant="primary" type="submit">
          {words.createGroup}
        </Button>
      </Form>
    </section>
  );
}

/** The screen of the groups; `isWriter` offers to create one. */
export function Groups({
  isWriter,
}: {
  readonly isWriter: boolean;
}): ReactNode {
  const strings = useStrings();
  const words = candidatesStrings.useStrings();
  const groups = usePages<Group>("/v1/groups");
  return (
    <Page
      title={words.groups}
      parent={{ to: "/candidates", title: strings.areas.candidates }}
      lead={<p>{words.groupsPurpose}</p>}
    >
      <Listing<Group>
        label={words.groups}
        pages={groups}
        rowKey={({ id }) => id}
        emptyText={words.noGroups}
      >
        {({ id, name }) => (
          <Row title={<Link to={`/candidates/groups/${id}`}>{name}</Link>} />
        )}
      </Listing>
      {isWriter ? <CreateForm /> : null}
    </Page>
  );
}
