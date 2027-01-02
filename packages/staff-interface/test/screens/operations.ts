/**
 * Where the staff interface offers each operation of the assessment
 * platform's API that a staff session performs, so that none is lost as the
 * screens change: the tests record from which screen each was requested, and
 * a run of all of them fails for one that was not requested from its own.
 */
import { appendFileSync, existsSync, readdirSync, readFileSync } from "node:fs";
import type { Page } from "@playwright/test";

import { SCREEN_PATHS, type ScreenPath } from "../../src/navigation/paths.ts";

/** The screen that offers each operation, by the identifier of it. */
export const SCREENS_OF_OPERATIONS: Readonly<Record<string, ScreenPath>> = {
  // One's own staff session.
  get_own_staff_member: "/account",
  update_own_staff_member: "/account",
  change_own_password: "/account",
  list_own_staff_sessions: "/account",
  end_own_staff_session: "/account",
  end_other_own_staff_sessions: "/account",
  sign_out: "/account",

  // The item bank.
  list_content: "/item-bank",
  export_content: "/item-bank",
  import_package: "/item-bank/import",
  create_question: "/item-bank/questions/new",
  list_topics: "/item-bank",
  store_question_file: "/item-bank/questions/new",
  get_question_file: "/item-bank/:content",
  get_question: "/item-bank/:content",
  change_question: "/item-bank/:content/revision",
  create_passage: "/item-bank/passages/new",
  create_question_set: "/item-bank/question-sets/new",
  get_question_set: "/item-bank/:content",
  change_question_set: "/item-bank/:content/revision",
  get_passage: "/item-bank/:content",
  change_passage: "/item-bank/:content/revision",
  get_content: "/item-bank/:content",
  update_content: "/item-bank/:content",
  list_content_references: "/item-bank/:content",
  list_content_examinations: "/item-bank/:content",
  get_annulment: "/item-bank/:content",
  describe_content_version: "/item-bank/:content",
  get_content_version: "/item-bank/:content",
  delete_content: "/item-bank/:content",
  start_preview: "/item-bank/:content/versions/:version/preview",
  end_preview: "/item-bank/:content/versions/:version/preview",
  list_test_templates: "/item-bank/templates",
  get_test_template: "/item-bank/templates/:template",
  make_test_from_template: "/item-bank/templates/:template",
  assemble_test: "/item-bank/assembly",
  get_assembly: "/item-bank/:content",
  revise_test: "/item-bank/:content/revision",
  list_test_questions: "/item-bank/:content",
  exchange_questions: "/item-bank/:content/revision",

  // The candidates.
  list_candidate_records: "/candidates",
  create_candidate_record: "/candidates/new",
  import_candidate_records: "/candidates/import",
  get_candidate_record: "/candidates/:record",
  update_candidate_record: "/candidates/:record",
  export_candidate_record: "/candidates/:record",
  erase_candidate_record: "/candidates/:record",
  list_candidate_record_results: "/candidates/:record",
  list_candidate_record_additional_times: "/candidates/:record",
  store_photo: "/candidates/:record",
  remove_photo: "/candidates/:record",
  list_groups: "/candidates/groups",
  create_group: "/candidates/groups",
  get_group: "/candidates/groups/:group",
  update_group: "/candidates/groups/:group",
  delete_group: "/candidates/groups/:group",
  add_group_members: "/candidates/groups/:group",
  remove_group_member: "/candidates/groups/:group",

  // An examination, before it is held.
  list_examinations: "/examinations",
  list_tests: "/examinations/new",
  create_examination: "/examinations/new",
  get_test: "/examinations/new",
  get_examination: "/examinations/:examination",
  publish_examination: "/examinations/:examination",
  close_examination: "/examinations/:examination",
  delete_examination: "/examinations/:examination",
  update_examination: "/examinations/:examination/settings",
  get_safe_exam_browser_configuration: "/examinations/:examination/settings",
  list_entries: "/examinations/:examination/candidates",
  add_entries: "/examinations/:examination/candidates",
  import_entries: "/examinations/:examination/candidates",
  update_entry: "/examinations/:examination/candidates/:entry",
  give_entry_outcome: "/examinations/:examination/candidates/:entry",
  delete_entry: "/examinations/:examination/candidates/:entry",
  withdraw_entry: "/examinations/:examination/candidates/:entry",
  reinstate_entry: "/examinations/:examination/candidates/:entry",
  change_rooms: "/examinations/:examination/room-division",
  disclose_access_codes: "/examinations/:examination/access-codes",
  replace_access_code: "/examinations/:examination/access-codes",

  // While it is held.
  observe_examination: "/examinations/:examination/invigilation",
  count_observation: "/examinations/:examination/invigilation",
  admit_entry: "/examinations/:examination/invigilation",
  refuse_entry: "/examinations/:examination/invigilation",
  admit_every_waiting_entry: "/examinations/:examination/invigilation",
  suspend_examination: "/examinations/:examination/invigilation",
  resume_examination: "/examinations/:examination/invigilation",
  grant_time_to_examination: "/examinations/:examination/invigilation",
  list_incidents: "/examinations/:examination/invigilation",
  get_photo: "/examinations/:examination/invigilation",
  release_start_code: "/examinations/:examination/invigilation",
  disclose_quit_password: "/examinations/:examination/invigilation",
  get_entry: "/examinations/:examination/invigilation/:entry/move",
  move_entry: "/examinations/:examination/invigilation/:entry/move",
  get_report: "/examinations/:examination/report",
  sign_report: "/examinations/:examination/report",
  get_start_code: "/examinations/:examination/invigilation",
  observe_entry: "/examinations/:examination/invigilation/:entry",
  suspend_attempt: "/examinations/:examination/invigilation/:entry",
  resume_attempt: "/examinations/:examination/invigilation/:entry",
  grant_time: "/examinations/:examination/invigilation/:entry",
  terminate_attempt: "/examinations/:examination/invigilation/:entry",
  record_incident: "/examinations/:examination/invigilation/:entry",
  record_shared_incident: "/examinations/:examination/invigilation/incident",
  get_entry_record: "/examinations/:examination/invigilation/:entry",

  // Its marking.
  read_markers: "/examinations/:examination/markers",
  choose_markers: "/examinations/:examination/markers",
  list_examinations_to_mark: "/examinations",
  list_examinations_marked: "/examinations",
  read_marking_progress: "/examinations/:examination/marking",
  list_own_marks: "/examinations/:examination/marking",
  compare_markers: "/examinations/:examination/marking",
  take_next_response: "/examinations/:examination/marking",
  take_next_adjudication: "/examinations/:examination/marking",
  get_taken_response: "/examinations/:examination/marking/:item/:taken",
  get_taken_response_file: "/examinations/:examination/marking/:item/:taken",
  record_mark: "/examinations/:examination/marking/:item/:taken",
  change_own_mark: "/examinations/:examination/marking/:item/:taken",
  return_response: "/examinations/:examination/marking/:item/:taken",

  // Its results.
  list_results: "/examinations/:examination/results",
  count_release: "/examinations/:examination/results",
  confirm_key: "/examinations/:examination/results",
  release_results: "/examinations/:examination/results",
  export_results: "/examinations/:examination/results",
  export_answers: "/examinations/:examination/results",
  download_score_reports: "/examinations/:examination/results",
  get_result: "/examinations/:examination/results/:attempt",
  download_score_report: "/examinations/:examination/results/:attempt",
  get_result_item: "/examinations/:examination/results/:attempt",
  get_result_file: "/examinations/:examination/results/:attempt",
  give_result_outcome: "/examinations/:examination/results/:attempt",
  lift_termination: "/examinations/:examination/results/:attempt/termination",
  hold_results: "/examinations/:examination/results",
  list_marks: "/examinations/:examination/results/:attempt/:scored",
  correct_score: "/examinations/:examination/results/:attempt/:scored",
  list_corrected_content: "/examinations/:examination/results/rescoring",
  rescore_examination: "/examinations/:examination/results/rescoring",
  list_rescoring_changes:
    "/examinations/:examination/results/rescoring/changes",
  compute_cohort_scores: "/examinations/:examination/cohort-scores",

  // The organisation.
  list_staff_members: "/settings/staff-members",
  create_staff_member: "/settings/staff-members/new",
  import_staff_members: "/settings/staff-members/import",
  confirm_own_staff_member: "/settings/staff-members/new",
  get_staff_member: "/settings/staff-members/:member",
  update_staff_member: "/settings/staff-members/:member",
  reset_staff_member: "/settings/staff-members/:member",
  activate_staff_member: "/settings/staff-members/:member",
  deactivate_staff_member: "/settings/staff-members/:member",
  remove_staff_member_name: "/settings/staff-members/:member",
  list_platform_credentials: "/settings/platform-credentials",
  issue_platform_credential: "/settings/platform-credentials/new",
  get_platform_credential: "/settings/platform-credentials/:credential",
  revoke_platform_credential: "/settings/platform-credentials/:credential",
  list_audit_records: "/settings/audit-trail",
  get_organization: "/settings/photos",
  update_organization: "/settings/photos",
};

/**
 * The operations a staff session may perform and no screen offers, each with
 * why.
 */
export const WITHOUT_A_SCREEN: Readonly<Record<string, string>> = {
  list_events:
    "Another program reads the event log, to follow what happens; a staff member reads the audit trail and the record of an entry.",
};

/** An operation of the API, as a method and a pattern of its path. */
interface Operation {
  readonly id: string;
  readonly method: string;
  readonly path: RegExp;
  readonly isOfStaffSession: boolean;
}

/** The pattern of the paths that `template` names with `parameter`. */
function pattern(template: string, parameter: RegExp): RegExp {
  return new RegExp(`^${template.replace(parameter, "[^/]+")}$`);
}

/** The operations the published description names. */
export function operations(): readonly Operation[] {
  const { paths } = JSON.parse(
    readFileSync(
      new URL("../../../../docs/platform-api/openapi.json", import.meta.url),
      "utf8",
    ),
  ) as {
    readonly paths: Readonly<
      Record<
        string,
        Readonly<
          Record<
            string,
            {
              readonly operationId: string;
              readonly security?: readonly object[];
            }
          >
        >
      >
    >;
  };
  return Object.entries(paths).flatMap(([path, methods]) =>
    Object.entries(methods).map(
      ([method, { operationId: id, security = [] }]) => ({
        id,
        method: method.toUpperCase(),
        // The path of a file in its root has directories.
        path: pattern(path.replace(/\{path\}$/, ".+"), /\{\w+\}/g),
        isOfStaffSession: security.some((scheme) => "staff_session" in scheme),
      }),
    ),
  );
}

/**
 * The file in which a run keeps each test file that ran, and from which
 * screen it requested which operation. The setup of the run names it.
 */
function record(): string {
  return process.env["PROVATIA_OPERATIONS_RECORD"] ?? "";
}

/** Records the operations `page`, of the test file `file`, requests. */
export function recordOperations(page: Page, file: string): void {
  const described = operations();
  appendFileSync(record(), `${file}\n`);
  page.on("request", (request) => {
    const { pathname } = new URL(request.url());
    const operation = described.find(
      ({ method, path }) => method === request.method() && path.test(pathname),
    );
    const shown = new URL(page.url()).pathname;
    const screen = SCREEN_PATHS.find((path) =>
      pattern(path, /:\w+/g).test(shown),
    );
    if (operation !== undefined && screen !== undefined) {
      appendFileSync(record(), `${file} ${operation.id} ${screen}\n`);
    }
  });
}

/**
 * The operations that the tests of every file of this directory requested
 * from another screen than their own, or from none; nothing for a run of
 * some of the files.
 */
export function operationsNotOffered(): readonly string[] {
  const lines = existsSync(record())
    ? readFileSync(record(), "utf8").split("\n")
    : [];
  const ran = new Set(lines.map((line) => line.split(" ")[0]));
  const requested = new Set(
    lines.map((line) => line.split(" ").slice(1).join(" ")),
  );
  const isWhole = readdirSync(new URL(".", import.meta.url))
    .filter((name) => name.endsWith(".spec.ts"))
    .every((name) => ran.has(name));
  return !isWhole
    ? []
    : Object.entries(SCREENS_OF_OPERATIONS)
        .filter(([id, screen]) => !requested.has(`${id} ${screen}`))
        .map(([id, screen]) => `no test requests ${id} from ${screen}`);
}
