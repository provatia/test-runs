/**
 * The audit trail: who did what, on what, and when, earliest first. It opens
 * on the records of the day, and one row above it limits it to an actor, an
 * action, and some days; the hour is looked for in the trail. A link from
 * the screen of a resource opens it on the records of that resource alone.
 */
import type {
  AuditRecord,
  CandidateRecord,
  ExaminationInFull,
  StaffMember,
} from "@provatia/platform-client";
import { type ReactNode, useCallback } from "react";

import {
  ActorName,
  staffMemberName,
  useActorNames,
} from "../../api/actor-names.tsx";
import { usePages } from "../../api/lists.ts";
import { useLoaded } from "../../api/loading.ts";
import { Row, Select } from "../../components/index.ts";
import { CommittedField } from "../../forms/committed-field.tsx";
import { isNamed } from "../../language/named.ts";
import { Listing } from "../../lists/listing.tsx";
import type { Strings } from "../../locales/locale.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import {
  examinationsStrings,
  settingsStrings,
} from "../../locales/part-strings.ts";
import { Page } from "../../navigation/page.tsx";
import {
  ActionLink,
  Link,
  replaceQuery,
  useQuery,
} from "../../navigation/routing.tsx";
import { currentTime } from "../../time/current.ts";
import { shownTime } from "../../time/shown.ts";
import { saidChanges } from "./changed-fields.ts";
import { useIsNarrow } from "./narrow.ts";

/** The actor the API names for a command of the operator. */
const OPERATOR = "operator";

/** The area whose screens show the resources of each identifier's prefix. */
const AREA_OF_PREFIX: Readonly<Record<string, string>> = {
  itm: "/item-bank",
  tst: "/item-bank",
  sec: "/item-bank",
  stm: "/item-bank",
  cnd: "/candidates",
  grp: "/candidates/groups",
  stf: "/settings/staff-members",
  pcr: "/settings/platform-credentials",
  exm: "/examinations",
};

/**
 * What limits the trail, as the page's query holds it: a resource, an
 * actor, an action, and the first and the last day, as `2027-01-11`, each
 * empty without it.
 */
interface Filter {
  readonly resource: string;
  readonly actor: string;
  readonly action: string;
  readonly from: string;
  readonly until: string;
}

/** `day` as a date field holds it. */
function written(day: Date): string {
  const two = (part: number) => String(part).padStart(2, "0");
  return [
    String(day.getFullYear()),
    two(day.getMonth() + 1),
    two(day.getDate()),
  ].join("-");
}

/**
 * The time at which the day `day` starts in the browser's time zone, or the
 * one `later` days after it.
 */
function startOf(day: string, later = 0): string {
  const [year = 0, month = 1, date = 1] = day.split("-").map(Number);
  return new Date(year, month - 1, date + later)
    .toISOString()
    .replace(".000Z", "Z");
}

/** The filter of `query`, or the records of the day when it gives none. */
function filterOf(query: URLSearchParams): Filter {
  const day = (name: string) => {
    const given = query.get(name) ?? "";
    // A day the calendar lacks runs on, as 30 February into March.
    return /^\d{4}-\d{2}-\d{2}$/.test(given) &&
      written(new Date(startOf(given))) === given
      ? given
      : "";
  };
  return {
    resource: query.get("resource") ?? "",
    actor: query.get("actor") ?? "",
    action: query.get("action") ?? "",
    from: query.size === 0 ? written(new Date(currentTime())) : day("from"),
    until: day("until"),
  };
}

/** The records `filter` names, as the API lists them. */
function pathOf({ resource, actor, action, from, until }: Filter): string {
  const limits = {
    ...(resource === "" ? {} : { resource }),
    ...(actor === "" ? {} : { actor }),
    ...(action === "" ? {} : { action }),
    ...(from === "" ? {} : { from: startOf(from) }),
    // The last day is shown whole.
    ...(until === "" ? {} : { to: startOf(until, 1) }),
  };
  return `/v1/audit-records?${new URLSearchParams(limits).toString()}`;
}

/** Where the API gives a resource that a screen links from, and its name. */
interface NamedResource {
  readonly path: (id: string) => string;
  readonly nameOf: (value: never, strings: Strings) => string;
}

/** Each of these resources, by the prefix of its identifier. */
const NAMED_RESOURCES: Readonly<Record<string, NamedResource>> = {
  exm: {
    path: (id) => `/v1/examinations/${id}`,
    nameOf: ({ title }: ExaminationInFull) => title,
  },
  cnd: {
    path: (id) => `/v1/candidate-records/${id}`,
    nameOf: ({ name }: CandidateRecord) => name,
  },
  stf: {
    path: (id) => `/v1/staff-members/${id}`,
    nameOf: (member: StaffMember, strings) => staffMemberName(member, strings),
  },
};

/**
 * The name of the resource `id`, `undefined` until it is read. One that is
 * deleted, or that the staff member may not read, is called by its
 * identifier, since its records remain.
 */
function useNameOf(id: string): string | undefined {
  const strings = useStrings();
  const named = NAMED_RESOURCES[id.split("_")[0] ?? ""];
  const { value, refusal } = useLoaded(named?.path(encodeURIComponent(id)));
  return named === undefined || refusal !== undefined
    ? id
    : value === undefined
      ? undefined
      : named.nameOf(value as never, strings);
}

/** What `id` names, by its name if it has one in `names`, linked to it. */
function Named({
  id,
  names,
}: {
  readonly id: string;
  readonly names: ReadonlyMap<string, string>;
}): ReactNode {
  const area = AREA_OF_PREFIX[id.split("_")[0] ?? ""];
  const name = <ActorName actor={id} names={names} />;
  return area === undefined ? name : <Link to={`${area}/${id}`}>{name}</Link>;
}

/** How many of the fields that a change changed stand open. Chosen. */
const OPEN_FIELDS = 5;

/** A line for each of `said`, those after the first few folded. */
function Changes({ said }: { readonly said: readonly string[] }): ReactNode {
  const { moreFields } = settingsStrings.useStrings().auditTrail;
  const lines = said.map((each) => <p key={each}>{each}</p>);
  const folded = lines.slice(OPEN_FIELDS);
  return (
    <>
      {lines.slice(0, OPEN_FIELDS)}
      {folded.length === 0 ? null : (
        <details className="staff-details">
          <summary>{moreFields(folded.length)}</summary>
          {folded}
        </details>
      )}
    </>
  );
}

/** The row that limits the trail, under a word of its own on a phone. */
function FilterRow({
  filter,
  names,
  onFilter,
}: {
  readonly filter: Filter;
  readonly names: ReadonlyMap<string, string>;
  readonly onFilter: (filter: Filter) => void;
}): ReactNode {
  const strings = useStrings();
  const words = settingsStrings.useStrings().auditTrail;
  const isNarrow = useIsNarrow();
  const { actor, action, from, until } = filter;
  const row = (
    <div className="staff-limits">
      <Select<string>
        label={words.actor}
        value={actor}
        options={[
          { value: "", label: words.anyone },
          { value: OPERATOR, label: strings.actors.operator },
          // An actor a link names is offered before the names are read.
          ...(actor === "" || actor === OPERATOR || names.has(actor)
            ? []
            : [{ value: actor, label: actor }]),
          ...[...names].map(([value, label]) => ({ value, label })),
        ]}
        onChange={(chosen) => onFilter({ ...filter, actor: chosen })}
      />
      <Select<string>
        label={words.action}
        value={action}
        options={[
          { value: "", label: words.anything },
          ...Object.entries(words.actions).map(([value, label]) => ({
            value,
            label,
          })),
        ]}
        onChange={(chosen) => onFilter({ ...filter, action: chosen })}
      />
      <CommittedField
        alone="date"
        label={words.from}
        value={from}
        onCommit={(day) => onFilter({ ...filter, from: day })}
      />
      <CommittedField
        alone="date"
        label={words.until}
        value={until}
        onCommit={(day) => onFilter({ ...filter, until: day })}
      />
    </div>
  );
  return isNarrow ? (
    <details className="staff-details">
      <summary>{words.filter}</summary>
      {row}
    </details>
  ) : (
    row
  );
}

export function AuditTrail(): ReactNode {
  const strings = useStrings();
  const areaStrings = settingsStrings.useStrings();
  const examinations = examinationsStrings.useStrings();
  const language = useLanguage();
  const query = useQuery();
  const filter = filterOf(query);
  const names = useActorNames();
  const records = usePages<AuditRecord>(pathOf(filter));
  const { resource } = filter;
  const nameOfResource = useNameOf(resource);
  const row = useCallback(
    (record: AuditRecord) => (
      <Row
        title={
          // The API's description lists no actions; a test compares those
          // named with those `docs/platform.md` lists.
          isNamed(areaStrings.auditTrail.actions, record.action) ? (
            areaStrings.auditTrail.actions[record.action]
          ) : (
            <code>{record.action}</code>
          )
        }
        value={shownTime(record.recorded_at, language, "second")}
      >
        <Named id={record.actor} names={names} />
        {record.resource === record.actor ||
        // The heading names it.
        record.resource === resource ? null : (
          <>
            {", "}
            <Named id={record.resource} names={names} />
          </>
        )}
        <Changes
          said={[
            ...saidChanges(
              record.changes ?? [],
              examinations,
              areaStrings,
              strings.roleNames,
              language,
            ),
          ]}
        />
      </Row>
    ),
    [areaStrings, examinations, language, names, resource],
  );
  const words = areaStrings.auditTrail;
  if (nameOfResource === undefined) {
    return null;
  }
  return (
    <Page
      title={resource === "" ? words.title : words.changesTo(nameOfResource)}
      parent={{ to: "/settings", title: strings.areas.settings }}
      lead={
        <>
          <p>{words.purpose}</p>
          {resource.startsWith("cnd_") ? (
            <p>
              {words.ofTheirResults}{" "}
              <Link to={`/candidates/${resource}`}>{words.theirResults}</Link>
            </p>
          ) : null}
        </>
      }
      actions={
        resource === "" ? undefined : (
          // A limit that is empty keeps the trail from opening on the day.
          <ActionLink to="/settings/audit-trail?from=">
            {words.everything}
          </ActionLink>
        )
      }
    >
      <FilterRow
        filter={filter}
        names={names}
        onFilter={(chosen) => {
          // Without a limit the query still says that this was chosen.
          replaceQuery(new URLSearchParams({ ...chosen }));
        }}
      />
      <Listing<AuditRecord>
        label={words.title}
        pages={records}
        rowKey={({ id }) => id}
        emptyText={resource === "" ? words.none : words.unchanged}
      >
        {row}
      </Listing>
    </Page>
  );
}
