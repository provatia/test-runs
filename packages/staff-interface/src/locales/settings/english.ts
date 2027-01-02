/**
 * The strings in English that only the settings show, which load with them.
 */
import { counted, shown } from "../english.ts";

export const ENGLISH = {
  staffMembers: {
    title: "Staff",
    purpose: "Who works here, and what each may do.",
    startsWith: "Find by the start of a name or address",
    noMatch: "Nobody's name or address starts with this.",
    add: "Add someone",
    addTitle: (name: string) => `Add ${name}?`,
    changeTitle: (name: string) => `Change ${name}?`,
    name: "Name",
    emailAddress: "Email address",
    roles: "What they do",
    roleDescriptions: {
      administrator:
        "Everything the others do, and correcting scores, and these settings.",
      author: "Writes, imports, and tries out content, and assembles tests.",
      invigilator:
        "Registers candidates, prepares examinations, and watches over them.",
      coordinator:
        "What the invigilator does, and releases the start code that the invigilator announces.",
      marker: "Marks responses, without seeing whose they are.",
      results:
        "Reads the results and their marks, releases them, withdraws a candidate after the close, and clears one of misconduct, without changing a score.",
    },
    signInReady: "Ready",
    signInInvited: (until: string) => `Invited. The link works until ${until}`,
    signInReset: (until: string) => `Reset. The link works until ${until}`,
    signInExpired: "Not set up, and the link is too old",
    signInDeactivated: "Deactivated",
    signInFormer: "Name and address removed",
    submit: "Add",
    rules: {
      "/email_address": "Enter an email address, such as ani@example.org.",
      "/display_name": "Enter a name of 1 to 200 characters.",
      "/roles": "Choose one at least.",
      former_staff_member:
        "Their name and address were removed, so nothing of them can be changed. Reload the page.",
      staff_member_active:
        "Someone activated them again, so their name and address stay. Reload the page.",
    },
    addedTitle: (name: string) => `${name} is added`,
    invitationLink: "Invitation link",
    invitationInstructions: (until: string) =>
      `Send them this link. It lets them choose a password, once, until ${until}.`,
    invitationLost:
      "The link did not arrive here. Open the person's page, and reset their sign-in to get another.",
    addAnother: "Add someone else",
    detailsHeading: "Name, address, and roles",
    addressConsequence:
      "They sign in with it. A change signs them out everywhere, and a link they have not used stops working.",
    signInHeading: "Sign-in",
    resetExplanation:
      "For someone who has lost their password or their phone, or whose link is too old.",
    reset: "Reset the sign-in",
    resetTitle: (name: string) => `Reset the sign-in of ${name}?`,
    resetConsequences:
      "They are signed out everywhere, and their password and app stop working. They sign in again with a new link, which you send them.",
    resetLink: "New link",
    resetInstructions: (until: string) =>
      `Send them this link. It lets them set up their sign-in again, once, until ${until}.`,
    resetLost:
      "The sign-in is reset, but the link did not arrive here. Reset it again to get another.",
    accessHeading: "Access",
    deactivateExplanation:
      "For someone who leaves. What they did keeps their name.",
    deactivate: "Deactivate",
    deactivateTitle: (name: string) => `Deactivate ${name}?`,
    deactivateConsequences:
      "They are signed out everywhere, and cannot sign in until an administrator activates them again.",
    deactivated: (name: string) => `${name} can no longer sign in.`,
    activateExplanation: "They cannot sign in.",
    activate: "Activate",
    activateTitle: (name: string) => `Activate ${name}?`,
    activated: (name: string) => `${name} can sign in again.`,
    removeNameExplanation:
      "Their name and email address can be removed for good, once nobody needs to know who they were.",
    removeName: "Remove the name and address",
    removeNameTitle: (name: string) =>
      `Remove the name and address of ${name}?`,
    removeNameConsequences: (former: string) =>
      `Nothing brings them back, and this person can never be activated again. What they did stays, and is shown as done by \u201c${former}\u201d. A report they signed keeps their name until its examination is deleted. Someone else can be given the address.`,
    nameRemoved: "The name and address are removed.",
    assignmentsHeading: "Examinations and rooms",
    assignmentsPurpose:
      "In an examination whose candidates have rooms, they see and act on only the candidates of what they are assigned to. Whoever creates an examination is assigned to all of it. An administrator is bound by none.",
    noAssignments: "They are assigned to none.",
    everyRoom: "every room",
    assignment: (title: string, room: string) => `${title}, ${room}`,
    unassign: "Remove",
    unassignOf: (assignment: string) => `Remove ${assignment}`,
    examination: "Examination",
    chooseExamination: "Choose an examination",
    room: "Room",
    roomDescription: "Leave it empty for every room of the examination.",
    wholeExamination: "Every room",
    otherRoom: "Another room",
    otherRoomRule:
      "Enter a room of 1 to 100 characters, or choose every room above.",
    assign: "Assign",
    examinationRule: "Choose an examination of this organisation.",
    roomRule: "Enter a room of 1 to 100 characters, or leave it empty.",
  },
  staffImport: {
    title: "Enter a list of staff",
    /** The name of an empty list. */
    fileName: "staff",
    notes: (roles: string) => [
      `Roles are ${roles}. Put ; between two.`,
      "Someone who watches over several rooms has a line for each.",
      "An empty room is every room, and an empty examination assigns them to none.",
    ],
    rules: {
      name: "1 to 200 characters, or the name they have if they are here already",
      email_address:
        "The address of someone who may sign in, which no other organisation uses here",
      roles: (roles: string) =>
        `${roles}, with ; between two, or the roles they have if they are here already`,
      examination:
        "The title of an examination that is not closed, or nothing. When several have the title, the last part of the address of its page",
      room: "A room of the examination in this line, or nothing",
    },
    toImport: (count: number) => `${counted(count, "line")} to enter`,
    import: (count: number) => `Enter ${counted(count, "line")}`,
    notYet: (file: string) => `Nothing of ${file} has been entered yet.`,
    confirmTitle: "Enter this list of staff?",
    links: (count: number, until: string) =>
      `The links of ${counted(count, "person", "people")} are saved to a file. Each works once, until ${until}.`,
    handOut:
      "Send each person their own link and no other, since whoever has it can sign in as them. The file cannot be had again once you leave this page.",
    entered: "The list is entered.",
    noLinks:
      "The list is entered. Everyone in it has set up their sign-in already.",
    waiting: (count: number) =>
      count === 1
        ? "1 person in the list was given a link before, and has not set up their sign-in yet. If you do not have the link, or it is too old, give a new one: the one before then stops working."
        : `${shown(count)} people in the list were given a link before, and have not set up their sign-in yet. If you do not have the links, or they are too old, give new ones: those before then stop working.`,
    newLinks: (count: number): string =>
      count === 1 ? "Give a new link" : "Give new links",
    linksFile: "invitation-links",
    /** The headings of what the file of links adds to the list. */
    linkColumns: ["Invitation link", "Works until"],
    saveAgain: "Save the links again",
    toList: "See the staff",
  },
  platformCredentials: {
    title: "Platform credentials",
    purpose:
      "Which other systems act here, such as a proctoring service, and what each may do.",
    issue: "Issue a credential",
    issueTitle: (name: string) => `Issue the credential \u201c${name}\u201d?`,
    none: "No other system acts here.",
    name: "Name",
    nameDescription: "The system that uses it, such as Proctoring.",
    scopes: "What it may do",
    scopeDescriptions: {
      "content:read": "Read, preview, and export questions and tests.",
      "content:write":
        "Write, change, import, and delete content, and assemble tests.",
      "candidates:read": "Read candidates and groups.",
      "candidates:write": "Register and change candidates and groups.",
      "examinations:read": "Read examinations and who takes them.",
      "examinations:write": "Create, change, publish, and close examinations.",
      "entries:write":
        "Add, move, and withdraw the candidates of an examination, and read their access codes.",
      "admission:write":
        "Admit and refuse those who wait, and see their photos.",
      "invigilation:read":
        "Follow who writes, and read start codes, everything that happened, with each score from outside the test, and reports.",
      "invigilation:write":
        "Pause, resume, and end attempts, give time, record incidents, read the quit password of Safe Exam Browser, and sign reports.",
      "coordination:write": "Release the start code of an examination.",
      "marks:read": "Read marks, and who gave them.",
      "marks:write": "Mark responses.",
      "results:read": "Read and export results.",
      "results:release":
        "Release results, hold them back, or have them released as candidates finish, and withdraw and reinstate candidates after the close.",
      "results:write":
        "Correct scores, rescore, and compute cohort scores again.",
      "records:delete": "Erase candidates, and delete closed examinations.",
      "events:read": "Read the event log.",
      "audit:read": "Read the audit trail.",
    },
    valid: "Valid",
    validUntil: (time: string) => `Valid until ${time}`,
    expired: (time: string) => `Expired: ${time}`,
    revoked: (time: string) => `Revoked: ${time}`,
    issued: (time: string) => `Issued: ${time}`,
    expiresAt: "Until when",
    expiresAtDescription: "Leave it empty for one that does not expire.",
    submit: "Issue",
    rules: {
      "/name": "Enter a name of 1 to 200 characters.",
      "/scopes": "Choose one at least.",
      "/expires_at":
        "Enter a date and a time to come, or leave all of it empty.",
    },
    issuedTitle: (name: string) => `${name} is issued`,
    secret: "Secret",
    secretInstructions:
      "Enter this in the system that uses it, and keep it as you would a password.",
    secretLost:
      "The secret did not arrive here. Revoke this credential, and issue another.",
    toList: "Back to the credentials",
    revoke: "Revoke",
    revokeExplanation:
      "When the system no longer needs it, or someone else may know the secret.",
    revokeTitle: (name: string) => `Revoke ${name}?`,
    revokeConsequences:
      "The system that uses it is refused from now on. It cannot be made valid again.",
    revokedNow: (name: string) => `${name} is revoked.`,
  },
  auditTrail: {
    title: "Audit trail",
    purpose: "Who did what, and when. Nothing here is changed or deleted.",
    actor: "Who",
    anyone: "Anyone",
    action: "What they did",
    anything: "Anything",
    from: "From",
    until: "Until",
    filter: "Show only some of it",
    none: "Nothing is recorded. Try a longer time, or a wider choice.",
    ofActor: "What they did",
    changesTo: (name: string) => `Who changed ${name}`,
    /** Of a candidate, before the link to the page that lists their results. */
    ofTheirResults:
      "What was done to a result of theirs is not listed here. It stands with the result, under “How this result came about”.",
    theirResults: "See their results",
    everything: "See the whole audit trail",
    unchanged: "Nothing is recorded of it for this choice.",
    /** What a change gave another value, with the one after and before it. */
    changed: (name: string, after: string, before: string) =>
      `${name}: ${after}, instead of ${before}`,
    noValue: "none",
    /** A room or a test part that is new, or gone, with its times. */
    added: (name: string, hours: string) => `${name}: new, ${hours}`,
    removed: (name: string, hours: string) => `${name}: removed, ${hours}`,
    ofRoom: (name: string, place: string) => `${name}, room ${place}`,
    ofPart: (name: string, place: string) => `${name}, part ${place}`,
    contextValues: "What the questions read",
    /** Before the fields of a change that are folded. */
    moreFields: (count: number) => `And ${shown(count)} more`,
    qtiIdentifier: "QTI identifier",
    actions: {
      "staff.sign_in": "Signed in",
      "staff.sign_in_failed": "Failed to sign in",
      "staff.sign_in_refused": "Was refused sign-in after repeated failures",
      "staff.sign_out": "Signed out",
      "staff.set_password": "Set a password through a link",
      "staff.change_password": "Changed their password",
      "staff.confirm": "Confirmed who they are",
      "staff.end_session": "Ended one of their sessions",
      "staff.start_enrollment": "Started to add an authenticator app",
      "staff.enroll": "Added an authenticator app",
      "staff.set_locale": "Chose a language",
      "staff.create": "Added a staff member",
      "staff.update": "Changed a staff member's name, roles, or examinations",
      "staff.change_email_address": "Changed a staff member's email address",
      "staff.reset": "Reset a staff member's sign-in",
      "staff.deactivate": "Deactivated a staff member",
      "staff.activate": "Activated a staff member",
      "staff.remove_name": "Removed a former staff member's name and address",
      "access.refused": "Was refused for a missing role",
      "platform_credential.issue": "Issued a platform credential",
      "platform_credential.revoke": "Revoked a platform credential",
      "content.import": "Imported a package",
      "content.import_unconfirmed":
        "Asked to import a package, outcome unknown",
      "content.assemble": "Assembled a test",
      "content.assemble_unconfirmed":
        "Asked to assemble a test, outcome unknown",
      "content.write": "Wrote a question or a passage",
      "content.write_unconfirmed":
        "Asked to store a question or a passage, outcome unknown",
      "content.classify": "Changed the topic of a question",
      "content.classify_unconfirmed":
        "Asked to change the topic of a question, outcome unknown",
      "content.export": "Exported content",
      "content.read": "Read a question or a passage",
      "content.delete": "Deleted content",
      "preview.start": "Started a preview",
      "preview.end": "Ended a preview",
      "candidate.create": "Registered a candidate",
      "candidate.update": "Changed a candidate",
      "candidate.store_photo": "Stored a candidate's photo",
      "candidate.remove_photo": "Removed a candidate's photo",
      "candidate.export": "Downloaded a copy of a candidate's data",
      "candidate.erase": "Erased a candidate",
      "candidate.expire":
        "Erased a candidate, by the setting for closed examinations",
      "group.create": "Created a group",
      "group.update": "Renamed a group",
      "group.delete": "Deleted a group",
      "group.add_members": "Added candidates to a group",
      "group.remove_members": "Removed candidates from a group",
      "examination.create": "Created an examination",
      "examination.update": "Changed an examination",
      "examination.choose_markers": "Chose who marks an examination",
      "examination.publish": "Published an examination",
      "examination.disclose_access_codes": "Saw the access codes",
      "examination.disclose_quit_password": "Saw the quit password",
      "examination.release_start_code": "Released the start code",
      "examination.sign_report": "Signed the report of an examination",
      "entry.move": "Moved a candidate to another examination",
      "examination.suspend": "Paused an examination",
      "examination.resume": "Let an examination go on",
      "examination.close": "Closed an examination",
      "examination.delete": "Deleted an examination",
      "examination.expire":
        "Deleted an examination, by the setting for closed examinations",
      "entry.add": "Entered a candidate in an examination",
      "entry.replace_access_code": "Replaced an access code",
      "entry.delete": "Removed a candidate from a draft",
      "entry.set_context": "Changed what a candidate's questions read",
      "entry.set_additional_time": "Changed a candidate's additional time",
      "entry.set_room": "Changed a candidate's room",
      "entry.withdraw": "Withdrew a candidate from an examination",
      "entry.reinstate": "Reinstated a candidate",
      "entry.admit": "Admitted a candidate",
      "entry.refuse": "Refused a candidate",
      "entry.view_photo": "Saw a candidate's photo",
      "attempt.suspend": "Paused a candidate",
      "attempt.resume": "Let a candidate go on",
      "attempt.grant_time": "Gave a candidate more time",
      "attempt.terminate": "Ended a candidate's examination",
      "attempt.lift_termination": "Cleared a candidate of misconduct",
      "incident.record": "Wrote down what happened",
      "response.take": "Took a response to mark",
      "response.return": "Returned a response",
      "mark.record": "Recorded a mark",
      "mark.change": "Changed a mark they had given",
      "score.correct": "Corrected a score",
      "outcome.supply": "Gave a score from outside the test",
      "outcome.supply_unconfirmed":
        "Asked to give a score from outside the test, outcome unknown",
      "outcome.remove": "Removed a score from outside the test",
      "results.release": "Released results",
      "results.hold": "Held back results",
      "examination.export_results": "Downloaded the results",
      "examination.rescore": "Rescored an examination",
      "examination.annul_item": "Gave everyone the points of a question",
      "examination.confirm_key": "Said that the key of a question is right",
      "examination.compute_cohort_scores": "Asked for the cohort scores again",
      "organization.create": "Created the organisation",
      "organization.rename": "Renamed the organisation",
      "organization.replace_credential":
        "Replaced the organisation's API credential",
      "organization.revoke_report_key": "Revoked a report key",
      "organization.rotate_report_key": "Made a new report key",
      "organization.set_examination_retention":
        "Changed when closed examinations are deleted",
      "organization.set_photo_retention":
        "Changed whether photos of candidates are held",
    },
  },
  closedExaminations: {
    title: "Closed examinations",
    purpose:
      "Whether closed examinations are deleted by themselves, and after how many days.",
    kept: "Closed examinations are kept until someone deletes them.",
    deleted: (days: number) =>
      `Each examination is deleted ${counted(days, "day")} after it closes.`,
    next: (title: string, day: string, more: number) =>
      more === 0
        ? `${title} will be deleted on ${day}.`
        : `${title} will be deleted on ${day}, and ${shown(more)} more within a day.`,
    whatGoes:
      "Once its days have passed, an examination goes for good with its answers, marks, results, and score reports, and so does each candidate who is in no other examination and in no group. Download the results you need before then. Whoever checks one of those score reports by its number or its QR code no longer finds it, so keep examinations for as long as their reports are to be checked.",
    retention: "Days a closed examination is kept",
    retentionDescription:
      "From 30 to 3,650. Nothing is deleted sooner than 7 days after you save.",
    retentionRule: "Enter whole days, from 30 to 3,650.",
    turnOn: "Delete them after these days",
    turnOff: "Keep closed examinations",
    turnedOff: "Closed examinations are kept.",
  },
  photos: {
    title: "Photos of candidates",
    purpose:
      "Whether photos of candidates are held, for those who admit them to compare with who comes, and for how long.",
    notHeld: "Photos of candidates are not held.",
    held: (days: number) =>
      `Each photo is held for ${counted(days, "day")} after its candidate's last examination closes, or after it was stored where that is later.`,
    whoSees:
      "A photo is shown to those who admit its candidate, from the day before each examination until it closes, and each time is recorded.",
    choose: "Choose photos of candidates",
    retention: "Days each photo is held",
    retentionDescription:
      "From 1 to 1,095, counted from the close of the candidate's last examination, or from the day the photo was stored where that is later.",
    retentionRule: "Enter whole days, from 1 to 1,095.",
    turnOn: "Hold photos",
    turnOff: "Stop holding photos",
    turnOffTitle: "Stop holding photos of candidates?",
    turnOffConsequences:
      "Every photo of every candidate is erased at once. Nothing brings them back.",
    turnedOff: "Photos are not held any more, and every one is erased.",
  },
};
