/**
 * The screen of a group: its members, each of whom may be removed, the
 * search of the candidate records for those to add, its name, and its
 * deletion.
 */
import type {
  AddedMembers,
  Group,
  ListedCandidateRecord,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useChanging, useLoaded, usePages } from "../../api/loading.ts";
import { type Read, useOperation } from "../../api/operation.ts";
import { errorAt, RefusalNotice } from "../../api/refusal.tsx";
import {
  Button,
  headingAfter,
  Popover,
  Row,
  TextField,
} from "../../components/index.ts";
import { ConfirmedButton } from "../../forms/confirmed-button.tsx";
import { Form, useEntered } from "../../forms/form.tsx";
import { CandidateSearch } from "../../lists/candidate-search.tsx";
import { Listing } from "../../lists/listing.tsx";
import { SteadySection } from "../../lists/steady.tsx";
import { candidatesStrings } from "../../locales/candidates/strings.ts";
import { useStrings } from "../../locales/localization.tsx";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { Link, useNavigate } from "../../navigation/routing.tsx";
import { useToast } from "../../toast.tsx";

/** The candidate records to add to `group`. */
function AddMembers({
  group,
  onAdded,
}: {
  readonly group: Group;
  readonly onAdded: () => void;
}): ReactNode {
  const words = candidatesStrings.useStrings();
  const say = useToast();
  const adding = useOperation({ isOfRows: true });
  const add = async (records: readonly ListedCandidateRecord[]) => {
    const added = await adding.send<AddedMembers>(
      "POST",
      `/v1/groups/${group.id}/members`,
      { body: { candidate_records: records.map(({ id }) => id) } },
    );
    if (added !== undefined) {
      say(words.membersAdded(added.value.added.length));
      onAdded();
    }
  };
  return (
    <section className="staff-section">
      <h2>{words.addMembers}</h2>
      <RefusalNotice refusal={adding.refusal} isOfRows />
      <CandidateSearch
        onAdd={(records) => {
          // The operation shows a refusal, and never rejects.
          void add(records);
        }}
      />
    </section>
  );
}

/** The form that renames `group`. */
function RenameForm({
  group,
  read,
  onChanged,
}: {
  readonly group: Group;
  /** What a change of the group is made on. */
  readonly read: Read;
  readonly onChanged: (group: Group, tag?: string) => void;
}): ReactNode {
  const strings = useStrings();
  const words = candidatesStrings.useStrings();
  const rules = { ...words.groupRules, ...strings.problems };
  const say = useToast();
  const saving = useOperation();
  const [name, setName] = useEntered(group.name);
  const save = async () => {
    const saved = await saving.send<Group>("PATCH", `/v1/groups/${group.id}`, {
      body: { name },
      mediaType: "application/merge-patch+json",
      changes: read,
    });
    if (saved !== undefined) {
      say(strings.saved);
      onChanged(saved.value, saved.tag);
    }
  };
  return (
    <section className="staff-form">
      <h2>{words.renameGroup}</h2>
      <Form
        operation={saving}
        rules={rules}
        onSubmit={() => {
          // The operation shows a refusal, and never rejects.
          void save();
        }}
      >
        <TextField
          label={words.groupName}
          description={words.renameGroupDescription}
          name="name"
          autoComplete="off"
          isRequired
          value={name}
          onChange={setName}
          {...errorAt(saving.refusal, rules, "/name")}
        />
        <Button type="submit">{strings.save}</Button>
      </Form>
    </section>
  );
}

/** The deletion of `group`, confirmed first. */
function More({ group }: { readonly group: Group }): ReactNode {
  const strings = useStrings();
  const words = candidatesStrings.useStrings();
  const say = useToast();
  const deleting = useOperation();
  const navigate = useNavigate();
  const remove = async () => {
    const removed = await deleting.send<undefined>(
      "DELETE",
      `/v1/groups/${group.id}`,
    );
    if (removed !== undefined) {
      say(words.groupDeleted(group.name));
      navigate("/candidates/groups");
    }
  };
  return (
    <>
      <Popover look="text" label={strings.more}>
        <ConfirmedButton
          label={words.deleteGroup}
          variant="text"
          confirmation={{
            title: words.deleteGroupTitle(group.name),
            consequences: words.deleteGroupConsequences,
          }}
          onConfirm={() => {
            // The operation shows a refusal, and never rejects.
            void remove();
          }}
        />
      </Popover>
      <RefusalNotice refusal={deleting.refusal} />
    </>
  );
}

/** The screen of the group `id`; `isWriter` offers to change it. */
export function GroupScreen({
  id,
  isWriter,
}: {
  readonly id: string;
  readonly isWriter: boolean;
}): ReactNode {
  const words = candidatesStrings.useStrings();
  const loaded = useLoaded<Group>(`/v1/groups/${id}`);
  const { value: group, read, onChanged } = useChanging(loaded);
  const members = usePages<ListedCandidateRecord>(
    `/v1/candidate-records?${new URLSearchParams({ group: id }).toString()}`,
  );
  const say = useToast();
  const changing = useOperation({ isOfRows: true });
  const parent = { to: "/candidates/groups", title: words.groups };
  if (group === undefined) {
    return (
      <UnreadPage
        title={words.groups}
        parent={parent}
        refusal={loaded.refusal}
      />
    );
  }

  const addAgain = async (record: ListedCandidateRecord) => {
    await changing.send<AddedMembers>("POST", `/v1/groups/${id}/members`, {
      body: { candidate_records: [record.id] },
    });
    members.reload();
  };
  const remove = async (record: ListedCandidateRecord) => {
    const focusAfter = headingAfter();
    const removed = await changing.send<undefined>(
      "DELETE",
      `/v1/groups/${id}/members/${record.id}`,
    );
    if (removed !== undefined) {
      say(words.memberRemoved(record.name), () => {
        // The operation shows a refusal, and never rejects.
        void addAgain(record);
      });
      // The button pressed goes with the row of the member.
      focusAfter({ preventScroll: true });
      members.reload();
    }
  };

  return (
    <Page
      title={group.name}
      parent={parent}
      actions={isWriter ? <More group={group} /> : undefined}
    >
      <RefusalNotice refusal={changing.refusal} isOfRows />
      <SteadySection>
        <Listing<ListedCandidateRecord>
          label={words.members}
          pages={members}
          rowKey={(record) => record.id}
          emptyText={words.noMembers}
        >
          {(record) => (
            <Row
              title={<Link to={`/candidates/${record.id}`}>{record.name}</Link>}
              actions={
                isWriter ? (
                  <Button
                    label={words.removeMember(record.name)}
                    variant="text"
                    onPress={() => {
                      // The operation shows a refusal, and never rejects.
                      void remove(record);
                    }}
                  >
                    {words.remove}
                  </Button>
                ) : undefined
              }
            >
              {record.reference}
            </Row>
          )}
        </Listing>
      </SteadySection>
      {isWriter ? (
        <>
          <AddMembers
            group={group}
            onAdded={() => {
              members.reload();
            }}
          />
          <RenameForm group={group} read={read} onChanged={onChanged} />
        </>
      ) : null}
    </Page>
  );
}
