/**
 * The preview of a version of an item or of a test, or of a question that is
 * not saved, in the player, as a candidate would take it: a preview attempt
 * starts as the screen opens, and ends as it is left or as another starts in
 * its place. Of the parts that candidates choose among it presents each, until
 * the author chooses. A preview the kernel refuses for what it was not given,
 * such as the credentials of a CAT engine, asks for it.
 */
import type {
  ContentDescription,
  PreviewAccess,
  Test,
} from "@provatia/platform-client";
import {
  AttemptCompletedEvent,
  AttemptLoadedEvent,
  PlayerFailedEvent,
  ProblemError,
} from "@provatia/player";
import {
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";

import { request } from "../../api/api.ts";
import { useLoaded } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Button, Notice } from "../../components/index.ts";
import {
  type AttemptContext,
  contextFaults,
  ContextFields,
  contextMembers,
  contextRules,
  NO_CONTEXT,
} from "../../forms/attempt-context.tsx";
import {
  type CatEngine,
  CatEngineFields,
  engineMembers,
  engineRules,
  lacksEngines,
} from "../../forms/cat-engines.tsx";
import { useDrafts } from "../../forms/draft-store.tsx";
import { Form } from "../../forms/form.tsx";
import { focusHeading, headingAfter } from "../../heading.ts";
import { useElementLocale } from "../../language/element-locale.ts";
import { useStrings } from "../../locales/localization.tsx";
import {
  itemBankStrings,
  questionStrings,
} from "../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { useQuery } from "../../navigation/routing.tsx";
import { currentTime } from "../../time/current.ts";
import { offeredPath } from "../examinations/offered.ts";
import {
  changeKey,
  type Draft,
  newQuestionAt,
  requestOf,
} from "./question/draft.ts";

/** What a preview is given besides its content. */
interface PreviewOptions {
  readonly context: AttemptContext;
  readonly engines: readonly CatEngine[];
}

/** A preview given nothing but its content. */
const NO_OPTIONS: PreviewOptions = { context: NO_CONTEXT, engines: [] };

/** Every part that candidates choose among in `test`, as if chosen. */
function everyPartOf({ candidate_needs: { parts } }: Test): PreviewOptions {
  const variables = new Set(parts.map(({ variable }) => variable));
  return {
    ...NO_OPTIONS,
    context: {
      ...NO_CONTEXT,
      variables: [...variables].map((name) => ({
        key: name,
        name,
        baseType: "identifiers",
        value: parts
          .filter(({ variable }) => variable === name)
          .map(({ identifier }) => identifier)
          .join(" "),
      })),
    },
  };
}

function end(id: string): void {
  // A preview whose end is refused or not answered is removed by the
  // assessment platform within 24 hours, so nothing is lost.
  void request("POST", `/v1/previews/${id}/end`);
}

/** The player of the attempt `access` gives. */
function Player({
  access,
  onEnded,
}: {
  readonly access: PreviewAccess;
  /** Called once the attempt ends, with whether the platform ended it. */
  readonly onEnded: (isByPlatform: boolean) => void;
}): ReactNode {
  const strings = useStrings();
  const locale = useElementLocale();
  const host = useRef<HTMLDivElement>(null);
  const [player] = useState(() => document.createElement("provatia-player"));
  const [isUnread, setIsUnread] = useState(false);

  useEffect(() => {
    player.setAttribute("base-url", access.kernel_url);
    player.setAttribute("token", access.candidate_session_token);
    host.current?.replaceChildren(player);
    return () => player.remove();
  }, [player, access]);
  useEffect(() => {
    player.locale = locale;
  }, [player, locale]);
  useEffect(() => {
    let isLoaded = false;
    const loaded = () => {
      isLoaded = true;
      setIsUnread(false);
    };
    const completed = ({ change }: AttemptCompletedEvent) =>
      onEnded(change === "terminated");
    const failed = ({ error }: PlayerFailedEvent) => {
      if (error instanceof ProblemError && error.status === 404) {
        // The platform removes an attempt as soon as it has ended it, which
        // may be before the player hears of the end.
        onEnded(true);
      } else {
        // The player tells the candidate of a failure once it shows the
        // attempt; one that kept it from showing any is the screen's to tell.
        setIsUnread(!isLoaded);
      }
    };
    player.addEventListener(AttemptLoadedEvent.type, loaded);
    player.addEventListener(PlayerFailedEvent.type, failed);
    player.addEventListener(AttemptCompletedEvent.type, completed);
    return () => {
      player.removeEventListener(AttemptLoadedEvent.type, loaded);
      player.removeEventListener(PlayerFailedEvent.type, failed);
      player.removeEventListener(AttemptCompletedEvent.type, completed);
    };
  }, [player, onEnded]);

  return (
    <>
      {isUnread ? (
        <Notice tone="error">{strings.problems.kernel_unavailable}</Notice>
      ) : null}
      <div ref={host} className="staff-player" />
    </>
  );
}

/**
 * Where a preview is; `deleted` once the deletion of what it shows ended it.
 */
type Stage =
  "starting" | "taken" | "completed" | "deleted" | "refused" | "options";

/** What a preview shows, as its request names it. */
type Previewed =
  | { readonly item: string; readonly version: number }
  | { readonly test: string; readonly test_version: number }
  | { readonly question: object }
  | { readonly item: string; readonly change: object };

/** The preview of `content`, which starts with `begunWith` as it is shown. */
export function Preview({
  content,
  begunWith = NO_OPTIONS,
  declaresContext = false,
}: {
  readonly content: Previewed;
  readonly begunWith?: PreviewOptions | undefined;
  readonly declaresContext?: boolean;
}): ReactNode {
  const strings = useStrings();
  const { itemBank: words } = itemBankStrings.useStrings();
  const starting = useOperation();
  const [begun] = useState(begunWith);
  const [options, setOptions] = useState(begun);
  const [stage, setStage] = useState<Stage>("starting");
  const [access, setAccess] = useState<PreviewAccess>();
  const isOpen = useRef(false);
  const rules = {
    ...contextRules(options.context, strings),
    ...engineRules(options.engines, strings),
  };

  /** Starts a preview, and resolves with whether it asks for its options. */
  const start = async (given: PreviewOptions): Promise<boolean> => {
    setStage("starting");
    setAccess(undefined);
    const started = await starting.answerTo<PreviewAccess>(
      "POST",
      "/v1/previews",
      {
        body: {
          ...content,
          ...contextMembers(given.context),
          ...engineMembers(given.engines),
        },
      },
    );
    if (started?.ok !== true) {
      // Another refusal is mended by none of the options, which stay in sight
      // of whoever entered any.
      const isOfOptions = lacksEngines(started) || given !== begun;
      setStage(isOfOptions ? "options" : "refused");
      return isOfOptions;
    }
    if (isOpen.current) {
      setAccess(started.value);
      setStage("taken");
    } else {
      end(started.value.id);
    }
    return false;
  };
  const startAgain = async () => {
    const focusAfter = headingAfter();
    if (await start(options)) {
      // The form of the options takes the place of the button pressed.
      focusAfter();
    }
  };

  const open = useRef(start);
  useEffect(() => {
    isOpen.current = true;
    // The operation shows a refusal, and never rejects.
    void open.current(begun);
    return () => {
      isOpen.current = false;
    };
  }, []);
  // The preview shown ends with the screen, and before another takes its
  // place.
  useEffect(
    () => (access === undefined ? undefined : () => end(access.id)),
    [access],
  );
  // What else the platform ends is a preview left open until it expires.
  const expiresAt = access?.expires_at ?? "";
  const ended = useCallback(
    (isByPlatform: boolean) =>
      setStage(
        isByPlatform && currentTime() < Date.parse(expiresAt)
          ? "deleted"
          : "completed",
      ),
    [expiresAt],
  );

  return (
    <>
      {stage === "starting" ? <Notice>{words.previewStarting}</Notice> : null}
      {stage === "completed" ? (
        <Notice>
          {words.previewCompleted}
          {"test" in content ? ` ${words.previewTestEnd}` : null}
        </Notice>
      ) : null}
      {stage === "deleted" ? <Notice>{words.previewDeleted}</Notice> : null}
      {stage === "options" ? (
        <Form
          operation={starting}
          rules={rules}
          layout="section"
          onSubmit={async () => {
            const faults = contextFaults(options.context);
            if (faults.length > 0) {
              starting.refuse(...faults);
              return;
            }
            const started = start(options);
            focusHeading();
            await started;
          }}
        >
          <ContextFields
            context={options.context}
            rules={rules}
            refusal={starting.refusal}
            onChange={(context) => setOptions({ ...options, context })}
          />
          {/* The one item of an item's preview is chosen by no engine. */}
          {"test" in content ? (
            <CatEngineFields
              engines={options.engines}
              rules={rules}
              refusal={starting.refusal}
              onChange={(engines) => setOptions({ ...options, engines })}
            />
          ) : null}
          <Button variant="primary" type="submit">
            {words.previewStart}
          </Button>
        </Form>
      ) : stage === "deleted" ? null : (
        <>
          <RefusalNotice refusal={starting.refusal} />
          <div className="staff-actions">
            <Button
              onPress={async () => {
                if (!starting.isPending) {
                  await startAgain();
                }
              }}
            >
              {words.previewAgain}
            </Button>
            {declaresContext || options !== begun ? (
              <Button
                onPress={() => {
                  if (!starting.isPending) {
                    setAccess(undefined);
                    setStage("options");
                    focusHeading();
                  }
                }}
              >
                {words.previewOptions}
              </Button>
            ) : null}
          </div>
        </>
      )}
      {access === undefined || stage === "deleted" ? null : (
        <Player key={access.id} access={access} onEnded={ended} />
      )}
    </>
  );
}

/** The screen of the preview of version `version` of `id`. */
export function PreviewScreen({
  id,
  version,
}: {
  readonly id: string;
  readonly version: number;
}): ReactNode {
  const strings = useStrings();
  const { itemBank: words } = itemBankStrings.useStrings();
  const description = useLoaded<ContentDescription>(
    `/v1/content/${id}/versions/${String(version)}/description`,
  );
  const isTest = id.startsWith("tst_");
  const outline = useLoaded<Test>(
    isTest ? offeredPath(id, version) : undefined,
  );
  const title = description.value?.title;
  if (title === undefined || (isTest && outline.value === undefined)) {
    return (
      <UnreadPage
        title={words.preview}
        parent={{ to: "/item-bank", title: strings.areas.itemBank }}
        refusal={description.refusal ?? outline.refusal}
      />
    );
  }
  return (
    <Page
      title={words.previewTitle(title)}
      parent={{ to: `/item-bank/${id}/versions/${String(version)}`, title }}
      lead={<p>{words.previewPurpose}</p>}
    >
      <Preview
        content={
          isTest ? { test: id, test_version: version } : { item: id, version }
        }
        begunWith={outline.value && everyPartOf(outline.value)}
        declaresContext={description.value?.declares_context ?? false}
      />
    </Page>
  );
}

/** The preview of the question written under `draftKey` on the screen `from`. */
function WrittenPreview({
  draftKey,
  from,
}: {
  readonly draftKey: string;
  readonly from: string;
}): ReactNode {
  const words = questionStrings.useStrings();
  const drafts = useDrafts();
  const [content] = useState((): Previewed | undefined => {
    const draft = drafts.read(draftKey) as Draft | undefined;
    const request = draft && requestOf(draft);
    if (request === undefined) {
      return undefined;
    }
    return draft?.changes === undefined
      ? { question: request }
      : { item: draft.changes.item, change: request };
  });
  return (
    <Page
      title={words.preview}
      parent={{ to: `${from}#preview`, title: words.back }}
      lead={
        <p>{content === undefined ? words.notWhole : words.previewPurpose}</p>
      }
    >
      {content === undefined ? null : <Preview content={content} />}
    </Page>
  );
}

/** The screen of the preview of the new question the author is writing. */
export function QuestionPreviewScreen(): ReactNode {
  const { draftKey, path } = newQuestionAt(useQuery());
  return <WrittenPreview draftKey={draftKey} from={path} />;
}

/** The screen of the preview of the change of the question `id`. */
export function ChangePreviewScreen({
  id,
}: {
  readonly id: string;
}): ReactNode {
  return (
    <WrittenPreview
      draftKey={changeKey(id)}
      from={`/item-bank/${id}/revision`}
    />
  );
}
