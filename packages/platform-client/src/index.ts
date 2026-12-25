/**
 * Client of the Provatia assessment platform's HTTP API: a request
 * function, and the types of its requests and responses, generated from
 * the API's OpenAPI description.
 *
 * @packageDocumentation
 */
import type { components } from "./openapi.js";

export type { components, operations, paths } from "./openapi.js";
export {
  type Answer,
  request,
  requestFile,
  type RequestOptions,
} from "./request.js";
export { whenShownAfter } from "./shown.js";

/** The schemas of the API, by name. */
type Schemas = components["schemas"];

/**
 * A variable value in the JSON binding of QTI values, the schema the
 * kernel's API names `QtiValue` too.
 */
export type QtiValue = Schemas["QtiValue"];
/** A staff member as they read themselves. */
export type Me = Schemas["Me"];
/** One of a staff member's own staff sessions. */
export type OwnStaffSession = Schemas["OwnStaffSession"];
/** How many of them were ended. */
export type EndedStaffSessions = Schemas["EndedStaffSessions"];
/** Whether an organisation holds its candidates' photos, and how long. */
export type Organization = Schemas["Organization"];
/** What binds a staff member to an examination, or to one room of it. */
export type Assignment = Schemas["Assignment"];
/** A staff member, as an administrator reads them. */
export type StaffMember = Schemas["StaffMember"];
/** A staff member just created, with their invitation link. */
export type InvitedStaffMember = Schemas["InvitedStaffMember"];
/** A staff member whose sign-in was reset, with their reset link. */
export type ResetStaffMember = Schemas["ResetStaffMember"];
/** A platform credential, without its secret. */
export type PlatformCredential = Schemas["PlatformCredential"];
/** A platform credential just issued, with its secret. */
export type IssuedCredential = Schemas["IssuedCredential"];
/** An audit record. */
export type AuditRecord = Schemas["AuditRecord"];
/** The two-step verification secret an enrolment discloses. */
export type Enrollment = Schemas["Enrollment"];
/** What a package's import stored. */
export type ImportedPackage = Schemas["ImportedPackage"];
/** A content object an import stored. */
export type ImportedContent = Schemas["ImportedContent"];
/** A content object as a list of the item bank shows it. */
export type ListedContent = Schemas["ListedContent"];
/** What a content version declares and uses. */
export type ContentDescription = Schemas["ContentDescription"];
/** What a test is assembled from. */
export type Assembly = Schemas["Assembly"];
/** A version of an assembled test. */
export type AssembledTest = Schemas["AssembledTest"];
/** The items of an assembly, as the item bank lists them. */
export type ItemsOfAssembly = Schemas["ItemsOfAssembly"];
/** The questions of a test held as a document, by their places. */
export type QuestionsOfTest = Schemas["QuestionsOfTest"];
/** A question in its place in such a test. */
export type PlacedQuestion = Schemas["PlacedQuestion"];
/** Such a test after an exchange of its questions. */
export type ExchangedTest = Schemas["ExchangedTest"];
/** A question set, as its author states it. */
export type QuestionSet = Schemas["QuestionSet"];
/** A version of a question set. */
export type QuestionSetVersion = Schemas["QuestionSetVersion"];
/** The items of a question set, as the item bank lists them. */
export type ItemsOfQuestionSet = Schemas["ItemsOfQuestionSet"];
/** The test templates of the release. */
export type TestTemplates = Schemas["TestTemplates"];
/** A test template as the list of them shows it. */
export type TemplateSummary = Schemas["TemplateSummary"];
/** A test template, with its test parts. */
export type TestTemplate = Schemas["TestTemplate"];
/** A section of a test template. */
export type TemplateSection = Schemas["TemplateSection"];
/** What references content a deletion would remove. */
export type ReferencedBy = Schemas["ReferencedBy"];
/** A topic that a question has. */
export type Topic = Schemas["Topic"];
/** A kind of question, as the item bank narrows its questions by it. */
export type QuestionKind = Schemas["QuestionKind"];
/** What the player takes a preview's attempt with. */
export type PreviewAccess = Schemas["PreviewAccess"];
/** A question, as its author states it. */
export type Question = Schemas["Question"];
/** A version of an item, as a question. */
export type StoredQuestion = Schemas["StoredQuestion"];
/** A sound of a text, with what stands for it. */
export type Sound = Schemas["Sound"];
/** A sound of a question, with what stands for it and how it is played. */
export type PlayedSound = Schemas["PlayedSound"];
/** A passage, a text that several questions are about. */
export type Passage = Schemas["Passage"];
/** A version of a stimulus, as a passage. */
export type StoredPassage = Schemas["StoredPassage"];
/** Where a file of a question or a passage is stored. */
export type QuestionFile = Schemas["QuestionFile"];
/** A content object whose latest version holds another. */
export type ReferringContent = Schemas["ReferringContent"];
/** A test of the item bank, with the outline of its latest version. */
export type Test = Schemas["Test"];
/** An outcome variable a test declares at test level. */
export type DeclaredOutcome = Schemas["DeclaredOutcome"];
/** A content object, as of its latest version. */
export type Content = Schemas["Content"];
/** The kind of a content object. */
export type ContentKind = Schemas["ContentKind"];
/** A candidate record. */
export type CandidateRecord = Schemas["CandidateRecord"];
/** What a candidate needs in an attempt. */
export type AccessNeeds = Schemas["AccessNeeds"];
/** A support the player gives a candidate. */
export type Need = Schemas["Need"];
/** A support, with the one setting it takes, if it takes one. */
export type SupportNeed = Schemas["SupportNeed"];
/** What a PNP document states that is no access need of the platform. */
export type OtherNeeds = Schemas["OtherNeeds"];
/** A candidate record in a list. */
export type ListedCandidateRecord = Schemas["ListedCandidateRecord"];
/** What an import of candidate records did with the rows of its file. */
export type ImportedCandidateRecords = Schemas["ImportedCandidateRecords"];
/** A group of candidate records. */
export type Group = Schemas["Group"];
/** The candidate records one request made members of a group. */
export type AddedMembers = Schemas["AddedMembers"];
/** An examination. */
export type Examination = Schemas["Examination"];
/** The state of an examination. */
export type ExaminationState = Schemas["ExaminationState"];
/** What a candidate reads with their access code once their result is released. */
export type CandidatesRead = Schemas["CandidatesRead"];
/** When an examination's results are released. */
export type ResultsReleased = Schemas["ResultsReleased"];
/** When the candidates of an examination who read the solutions read them. */
export type SolutionsShown = Schemas["SolutionsShown"];
/** An entry's access code, with the candidate it admits. */
export type DisclosedAccessCode = Schemas["DisclosedAccessCode"];
/** How the responses of an examination are marked. */
export type MarkingSettings = Schemas["MarkingSettings"];
/** The score two marks within the tolerance give. */
export type Resolution = Schemas["Resolution"];
/** An entry whose access code was replaced. */
export type ReplacedAccessCode = Schemas["ReplacedAccessCode"];
/** An entry of a candidate record in an examination. */
export type Entry = Schemas["Entry"];
/** The entries one request added. */
export type AddedEntries = Schemas["AddedEntries"];
/** What a candidate reads of their entry. */
export type CandidateEntry = Schemas["CandidateEntry"];
/** All that an entry token reads once it has ended: how, and what the page says of it. */
export type EndedEntryToken = Schemas["EndedEntryToken"];
/** An entry waiting for admission, and the token with which the candidate follows it. */
export type Entered = Schemas["Entered"];
/** Who admits the entries of an examination. */
export type Admission = Schemas["Admission"];
/** What the candidates of an examination check before Start. */
export type DeviceCheck = Schemas["DeviceCheck"];
/** What an admission of every waiting entry did. */
export type AdmittedEvery = Schemas["AdmittedEvery"];
/** An entry a request on every entry of an examination did not act on, and why. */
export type EntryRefusal = Schemas["EntryRefusal"];
/** An entry under observation, with its open attempt. */
export type ObservedEntry = Schemas["ObservedEntry"];
/** How many entries of an observation stand each way. */
export type ObservationCounts = Schemas["ObservationCounts"];
/** What an intervention in every attempt of an examination did. */
export type Intervened = Schemas["Intervened"];
/** An incident recorded for an entry. */
export type Incident = Schemas["Incident"];
/** An incident as a list gives it, with its candidate's name. */
export type ListedIncident = Schemas["ListedIncident"];
/** What happened to an entry, in order of time. */
export type EntryRecord = Schemas["EntryRecord"];
/** What the player of an admitted entry takes its attempt with. */
export type AttemptAccess = Schemas["AttemptAccess"];
/** The start code of an examination's current period, and when it changes. */
export type StartCode = Schemas["StartCode"];
/** The password that quits Safe Exam Browser in an examination taken in it. */
export type QuitPassword = Schemas["QuitPassword"];
/** An entry moved, and the entry added in its place. */
export type MovedEntry = Schemas["MovedEntry"];
/** The report of a closed examination. */
export type Report = Schemas["Report"];
/** An examination that has responses to mark. */
export type ExaminationToMark = Schemas["ExaminationToMark"];
/** The progress of an examination's marking, item by item. */
export type MarkingProgress = Schemas["MarkingProgress"];
/** An item that has responses to mark. */
export type ItemToMark = Schemas["ItemToMark"];
/** A response a marker has taken, named by nothing of its candidate. */
export type TakenResponse = Schemas["TakenResponse"];
/** An outcome a marker gives a value, with what the value may be. */
export type OutcomeToMark = Schemas["OutcomeToMark"];
/** A mark recorded. */
export type RecordedMark = Schemas["RecordedMark"];
/** The results of an entry, with each attempt it made. */
export type ResultsOfEntry = Schemas["ResultsOfEntry"];
/** An attempt of an entry, with its result as it stands. */
export type ResultOfAttempt = Schemas["ResultOfAttempt"];
/** Where an attempt's result stands. */
export type Standing = Schemas["Standing"];
/** The results of an entry, with its examination. */
export type ResultsInExamination = Schemas["ResultsInExamination"];
/** An outcome of a test, with its declared maximum. */
export type TestOutcome = Schemas["TestOutcome"];
/** The result of an attempt, with its revisions and its items. */
export type ResultOfOneAttempt = Schemas["ResultOfOneAttempt"];
/** An item of a result, as the candidate was asked it and answered it. */
export type AnsweredItem = Schemas["AnsweredItem"];
/** An item of a result. */
export type ItemOfResult = Schemas["ItemOfResult"];
/** The marks of a response, with the corrections of its scores. */
export type MarksOfResponse = Schemas["MarksOfResponse"];
/** A mark, with its marker. */
export type Mark = Schemas["Mark"];
/** A correction of a score. */
export type Correction = Schemas["Correction"];
/** Something that happened to an entry. */
export type Happening = Schemas["Happening"];
/** An examination in a list, with what it awaits of the staff. */
export type ListedExamination = Schemas["ListedExamination"];
/** An examination read alone, with its entries and what it awaits. */
export type ExaminationInFull = Schemas["ExaminationInFull"];
/** An examination with what its rescorings did. */
export type RescoredExamination = Schemas["RescoredExamination"];
/** A cohort score an examination states. */
export type CohortScore = Schemas["CohortScore"];
/** Where the cohort scores of an examination stand. */
export type CohortScoring = Schemas["CohortScoring"];
/** What a release of every entry would do. */
export type ReleaseCounts = Schemas["ReleaseCounts"];
/** What a release did. */
export type Released = Schemas["Released"];
/** The results a candidate reads of their entry. */
export type CandidateResults = Schemas["CandidateResults"];
/** A result a candidate reads, of one completed attempt. */
export type CandidateResult = Schemas["CandidateResult"];
/** An outcome a candidate reads of a result. */
export type CandidateOutcome = Schemas["CandidateOutcome"];
/** A comment of a marker, as its candidate reads it. */
export type MarkerComment = Schemas["MarkerComment"];
/** What a candidate chose to do with a result. */
export type Choice = Schemas["Choice"];
/** The choice made of the result of an attempt. */
export type ChosenResult = Schemas["ChosenResult"];
/** How an examination ranks its entries. */
export type Rank = Schemas["Rank"];
/** When one test part of an examination's test opens and closes. */
export type ScheduledPart = Schemas["ScheduledPart"];
/** Where an entry stands among those its examination ranks. */
export type RankOfEntry = Schemas["RankOfEntry"];
/** A page of the score board of an examination, read without a token. */
export type ScoreBoard = Schemas["ScoreBoard"];
/** A score report as its candidate downloads it, with what it prints. */
export type CandidateReport = Schemas["CandidateReport"];
/** What a browser asks the PDF document of a score report to print. */
export type ReportDocumentRequest = Schemas["ReportDocumentRequest"];
/** A score report as anyone with its number reads it, without a token. */
export type LookedUpReport = Schemas["LookedUpReport"];
/** A score report of an entry, as its examination's results list it. */
export type ListedReport = Schemas["ListedReport"];
/** An entry of a problem's `errors`: a field, a file, or a row at fault. */
export type ProblemEntry = Schemas["ProblemEntry"];
/** The stable code of a problem. */
export type ProblemCode = Schemas["Code"];
/** A role of a staff member. */
export type Role = Schemas["Role"];
/** A scope. */
export type Scope = Schemas["Scope"];
/** A locale of the staff interface. */
export type Locale = Schemas["Locale"];
