import { UNAVAILABLE } from "./unavailable.ts";

/** `count` with the commas English writes in a number of thousands. */
export function shown(count: number): string {
  return count.toLocaleString("en");
}

/** `count` of a thing called `one` or, when they are several, `many`. */
export function counted(count: number, one: string, many = `${one}s`): string {
  return `${shown(count)} ${count === 1 ? one : many}`;
}

/** The strings in English. Each is read aloud before it is changed. */
export const ENGLISH = {
  product: "Provatia",
  /** The names of the languages, each in its own language. */
  languages: { en: "English", id: "Bahasa Indonesia" },
  ...UNAVAILABLE.en,
  cancel: "Cancel",
  more: "More",
  save: "Save",
  saved: "Saved.",
  undo: "Undo",
  whoChanged: "Who changed this",
  restored: "This is what you had, and did not save.",
  startOver: "Throw it away and start over",
  /** The names of the areas. */
  areas: {
    examinations: "Examinations",
    itemBank: "Questions",
    candidates: "Candidates",
    settings: "Settings",
  },
  shell: {
    navigation: "Areas",
    notFoundTitle: "Page not found",
    notFound: "No page of yours has this address.",
    notLoadedTitle: "This page could not be loaded",
    toStart: "Go to the start",
    timeZone: (zone: string) => `Times are those of ${zone}.`,
  },
  signIn: {
    title: "Sign in",
    ended: "You were signed out. Sign in again to go on where you were.",
    emailAddress: "Email address",
    password: "Password",
    continue: "Continue",
    code: "Code",
    codeDescription: "The 6 digits your authenticator app shows.",
    submit: "Sign in",
    back: "Back",
    // It names no reason, and the refusal after repeated failures.
    notAccepted:
      "These were not accepted. Check your email address, your password, and the code. After several failures, sign-ins are refused for 15 minutes.",
    missingEmailAddress: "Enter your email address.",
    missingPassword: "Enter your password.",
    missingCode: "Enter the code your authenticator app shows.",
  },
  signInLink: {
    title: "Set up your sign-in",
    linkMissing: "Open the link you were given to set up your sign-in.",
    linkNotValid:
      "This link has been used, or is too old. Ask an administrator for a new one.",
    passwordHeading: "Choose a password",
    password: "Password",
    passwordDescription: "15 to 128 characters, of any kind.",
    passwordLength: "Enter a password of 15 to 128 characters.",
    continue: "Continue",
    /** Where they will sign in, and as what. */
    signsInTo: (
      organization: string,
      address: string,
      roles: readonly string[],
    ) =>
      `${organization}, at ${address}. Your ${roles.length === 1 ? "role" : "roles"}: ${roles.join(", ")}`,
    verificationHeading: "Add your authenticator app",
    verificationInstructions:
      "Scan this with an authenticator app, or type the key into it. Then enter the 6 digits it shows.",
    /** On a device that cannot scan its own screen. */
    eachSignIn: "Each time you sign in, you type 6 digits from that app.",
    openApp: "Open the app",
    copyKey: "Copy the key",
    keyCopied: "The key is copied.",
    keyNotCopied:
      "The browser did not let the key be copied. It stands under “Scan with another device”.",
    scanWithAnother: "Scan with another device",
    qrCode: "QR code of your key",
    key: "Key",
    keyShownOnce: "The key is shown here only.",
    codeNotAccepted:
      "This code was not accepted. Enter the one your app shows now.",
  },
  time: {
    parts: {
      day: "Day",
      month: "Month",
      year: "Year",
      hour: "Hour",
      minute: "Minute",
    },
    /** What a date, and a time of the day, must be. */
    rules: {
      date: "Enter a day, a month, and a year of 4 digits that exist.",
      time: "Enter an hour from 0 to 23, and a minute from 0 to 59.",
    },
  },
  refused: "This was refused.",
  tooManyRequests:
    "Too many requests come from this network. Try again in a minute.",
  fileChanged: "The file has changed since you chose it. Choose it again.",
  /**
   * What a field says that keeps what was entered over what has been changed
   * since, to `now` where that can be said.
   */
  changedMeanwhile: (now?: string) =>
    `This was ${now === undefined ? "changed" : now === "" ? "emptied" : `changed to “${now}”`} after you opened it. Saving puts yours in its place.`,
  /** What each problem of the API means to who meets it. */
  problems: {
    administrator_required:
      "Only an administrator does this. Your roles may have changed: reload the page.",
    admission_closed:
      "Its time has passed, so nobody could start. Choose a later time first.",
    attempt_changed:
      "The candidate has begun or ended the test since this page was read. See where they stand now, and press again if they are still to go.",
    attempt_not_suspended: "They are not paused.",
    attempt_open: "They are writing, or were on another computer.",
    attempt_started: "Someone has started already, so this stays as it is.",
    attempt_suspended: "They are paused already.",
    body_too_large: "This is too large to be taken.",
    body_too_slow:
      "This took too long to arrive. Send a smaller file, or use a faster connection.",
    cat_engine_failed:
      "A CAT engine did not answer, or refused. Check its addresses and credentials, and try again.",
    cat_engine_refused:
      "A CAT engine at this address may not be called. Ask who runs this installation.",
    cohort_scoring_in_progress:
      "The cohort scores are being computed now. Look again in a minute.",
    content_in_use: "This is in use, so it was not deleted.",
    content_not_deliverable: "This test cannot be shown to candidates.",
    cross_origin_request:
      "This is not the address of this installation. Open the one you were given, and sign in there.",
    email_address_in_use: "Someone else has this email address.",
    entry_exists:
      "The candidate is in that examination already. Choose another.",
    entry_moved: "The candidate was moved to another examination already.",
    entry_not_waiting: "They are not waiting any more.",
    entry_waiting: "They are waiting to be admitted.",
    examination_changed:
      "The examination was changed at the same moment. Look at it again, and repeat this.",
    examination_closed: "The examination is closed, so this cannot be done.",
    examination_not_closed: "The examination is still open. Close it first.",
    report_not_printable:
      "Some letters of this report cannot be printed. Write the name or the title in Latin letters, and another report is issued.",
    reports_off: "This examination issues no score reports.",
    request_timeout: "The connection was interrupted. Try again.",
    room_not_finished:
      "A candidate in this room may still start, or has not finished. The report is there once everyone has.",
    examination_not_published:
      "The examination is not published, so this cannot be done.",
    examination_published:
      "The examination is published, so this cannot be done.",
    group_name_in_use: "Another group has this name.",
    photo_not_shown:
      "A photo is shown from the day before the examination until it closes.",
    photos_off:
      "Photos of candidates are not held here. An administrator turns them on in the settings.",
    internal_error: "Something failed on our side. Try again.",
    invalid_content: "This was not accepted, and nothing was stored.",
    invalid_request: "Something is to be corrected.",
    item_pool_mismatch:
      "A CAT engine holds other questions than its section of the test.",
    kernel_unavailable:
      "The service that holds the tests and the answers did not respond. Try again.",
    last_administrator:
      "No other administrator can sign in yet. Make someone else one, and wait until they have set up their sign-in.",
    missing_scope:
      "Your roles do not let you do this. They may have changed: reload the page.",
    no_open_attempt: "They are not writing any more.",
    no_quit_password:
      "Its quit password can no longer be read: the key that sealed it is lost. The browser is left by the link on the last page alone.",
    no_response_to_mark:
      "Nothing more is yours to mark here: the rest is with other markers, or you have marked it.",
    no_time_limit: "This part has no time limit, so it takes no more time.",
    not_found: "This is no longer there, or never was.",
    nothing_presented:
      "No part of this test is shown with this context. Set a context whose variables choose at least one.",
    organization_suspended:
      "Your organisation’s service is suspended, so this cannot be done now. Ask who runs this installation.",
    password_too_common:
      "This password is easily guessed: many people use it, or it is made of your name, your email address, your organisation’s name, or Provatia. Choose another.",
    precondition_failed:
      "This was changed after you opened it, so yours was not saved. The screen shows it as it is now, and keeps what you entered: check it, and save again.",
    precondition_required:
      "This was sent without what it changes as you saw it. Reload the page, and do it again.",
    qti_identifier_in_use:
      "Another test has this QTI identifier. Enter another, or leave it empty.",
    reauthentication_failed:
      "Your current password or the code was not accepted. Enter both again.",
    result_cancelled:
      "The candidate cancelled this result, so it cannot be downloaded as QTI.",
    not_a_question_set:
      "This section was imported. It is changed where its package was made.",
    not_assigned:
      "You are not assigned to this. An administrator assigns staff to examinations and rooms.",
    reference_in_use: "Another candidate has this number.",
    response_not_reserved:
      "This response is no longer with you, so your mark was not recorded.",
    response_not_settled:
      "This response is not marked yet, or its score is still being stored, so its score cannot be corrected.",
    result_not_final:
      "One of those chosen is not final any more, so none was released. Look at the list again.",
    results_released:
      "Results were released, so what candidates see stays as it is.",
    temporarily_unavailable: "It is too busy to answer now. Try again.",
    test_not_assembled:
      "This test was not assembled here. Only its questions can be exchanged.",
    timed_unit_ended:
      "Their time in this part is over, so it takes no more time.",
    too_many_entries:
      "An examination has at most 999,999 candidates. Create another for the rest.",
    too_many_reports:
      "One file holds at most 10,000 score reports. If the examination has rooms, download them one room at a time.",
    too_many_rows:
      "The list has more than 10,000 lines. Divide it, and enter each part.",
    unauthenticated: "You were signed out, so this was not done. Do it again.",
  },
  /**
   * What is wrong with a field that the screen does not show, by its pointer,
   * the place in a list as `*`.
   */
  fields: {
    "/candidate_records/*":
      "A candidate chosen has been deleted. Reload the page, and choose again.",
    "/group": "This group has been deleted. Choose another.",
  },
  /** What to do with what the API says in English alone, which follows. */
  technicalDetails:
    "If these details do not help you, send them to whoever runs this installation:",
  /** Those who act and have no name of a person. */
  actors: {
    operator: "The operator",
    candidate: "The candidate",
    colleague: "A colleague",
    assessment_platform: "Provatia",
    kernel: "Provatia",
  },
  formerStaffMember: (end: string) => `Former staff member ${end}`,
  pages: {
    label: (list: string) => `Pages of ${list}`,
    number: (page: number) => `Page ${String(page)}`,
    previous: "Previous",
    next: "Next",
  },
  handover: {
    copyLink: "Copy the link",
    copySecret: "Copy the secret",
    copyKey: "Copy the key",
    copied: "Copied.",
    notCopied:
      "Your browser did not copy it. It is selected: copy it from here.",
    shownOnce: "It is not shown again once you leave this page.",
  },
  identity: {
    title: "Confirm that it is you",
    purpose:
      "To do this, enter your password and a new code. For the next 10 minutes you are not asked again.",
    confirm: "Confirm",
  },
  /** What a staff member works as. */
  roleNames: {
    administrator: "Administrator",
    author: "Author",
    invigilator: "Invigilator",
    coordinator: "Coordinator",
    marker: "Marker",
    results: "Results",
  },
  markingGuide: "Marking guide",
  /** The player of a recording. */
  recording: {
    play: "Play",
    pause: "Pause",
    back: "Back 10 seconds",
    forward: "Forward 10 seconds",
    place: (reached: string, length: string) => `${reached} of ${length}`,
    unplayable:
      "This browser cannot play this recording. Play it in another browser.",
  },
  context: {
    environment: "Environment identifier",
    environmentDescription:
      "What questions read as the place the test is taken in.",
    environmentRule: "Enter an identifier that is accepted.",
    variables: "Context variables",
    variablesDescription:
      "Values that questions print or use, such as the name of a class. Only those the content declares.",
    variableName: "Variable",
    variableType: "Type",
    baseTypes: {
      string: "Text",
      integer: "Whole number",
      float: "Number",
      boolean: "true or false",
      identifier: "Identifier",
      identifiers: "Identifiers, separated by spaces",
    },
    variableValue: "Value",
    variableRule:
      "Give each variable once, by a name the content declares, with a value it takes.",
    variablesRule: "Give fewer or shorter values: they are too long in all.",
    addVariable: "Add a variable",
    removeVariable: (name: string) => `Remove: variable ${name}`,
    remove: "Remove",
  },
  catEngines: {
    title: "CAT engines",
    description:
      "This test lets another service choose its questions. Enter what that service gave you: it is passed on, and not kept here.",
    rule: "Enter each CAT engine the test names, and no other.",
    engine: "Address of the engine",
    tokenEndpoint: "Address of its token endpoint",
    clientId: "Client identifier",
    clientSecret: "Client secret",
    engineRule: "Enter the value the provider of the engine gave you.",
    addEngine: "Add a CAT engine",
    removeEngine: (engine: string) => `Remove: engine ${engine}`,
    remove: "Remove",
  },
  content: {
    titleContains: "Find by title",
    empty: "Nothing is here yet.",
    choose: "Choose",
    chooseItem: (title: string) => `Choose ${title}`,
    latestVersion: (version: number) => `${String(version)} (latest)`,
    versionNumber: (version: number) => `version ${String(version)}`,
    found: "Questions found",
    noneFound: "No question matches.",
    topic: "Topic",
    everyTopic: "Every topic",
    questionKind: "Kind",
    everyKind: "Every kind",
    questionKinds: {
      choice: "Multiple choice",
      statements: "Statements or matching pairs",
      typed: "Typed answer",
      essay: "Essay",
      spoken: "Spoken answer",
      gaps: "Gaps in a text",
      words: "Marking words",
      picture: "On a picture",
      other: "Other kind",
    },
  },
  files: {
    choose: "Choose a file",
    none: "No file chosen",
    import: "Import",
  },
  diagnostics: {
    heading: "What to correct in the package",
    purpose:
      "Correct these where the file was made, or send this list to whoever made it.",
    file: "File",
    line: "Line",
    column: "Column",
    fault: "What is wrong",
    place: (line: number, column: number) =>
      `at line ${String(line)}, column ${String(column)}`,
  },
  unequalPapers: {
    worth: (least: number, most: number) =>
      `Candidates' papers are worth ${shown(least)} to ${counted(most, "point")}.`,
    drawn: (section: string, select: number, items: number) =>
      `Section ${section} gives each candidate ${shown(select)} of ${counted(items, "question")}, and their points differ.`,
    evened: "With a score out of 100, everybody's full score is the same.",
    even: "Score out of 100",
  },
  /** What the scores of a test are called that it gives no label. */
  scores: {
    total: "Total",
    passed: "Passed",
    /** One whose name another has, with the sections it is the score of. */
    ofSections: (name: string, first: number, last: number) =>
      first === last
        ? `${name} (section ${String(first)})`
        : `${name} (sections ${String(first)} to ${String(last)})`,
  },
  order: {
    moveUp: (name: string) => `Move ${name} up`,
    moveDown: (name: string) => `Move ${name} down`,
    movedTo: (name: string, place: number) =>
      `${name} is now number ${String(place)}.`,
  },
};
