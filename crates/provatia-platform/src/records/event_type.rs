//! The types of the events of an organisation's log, which holds no other
//! (`specs/platform/events`).

provatia_api::named_values! {
    /// What changed, as an event names it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum EventType("an event type", "What changed, as an event of the log names it.") {
        /// A candidate record was created.
        CandidateCreated = "candidate.created",
        /// A candidate record's name, reference, or PNP document was changed.
        CandidateChanged = "candidate.changed",
        /// The kernel removed the data of an erased candidate record.
        CandidateErased = "candidate.erased",
        /// A version of a content object was stored.
        ContentVersioned = "content.versioned",
        /// A content object was deleted.
        ContentDeleted = "content.deleted",
        /// An examination was created.
        ExaminationCreated = "examination.created",
        /// An examination's settings were changed.
        ExaminationChanged = "examination.changed",
        /// An examination was published.
        ExaminationPublished = "examination.published",
        /// An examination was closed, on request or at its end.
        ExaminationClosed = "examination.closed",
        /// A rescoring of an examination ended.
        ExaminationRescored = "examination.rescored",
        /// An examination was deleted.
        ExaminationDeleted = "examination.deleted",
        /// A candidate was entered in an examination.
        EntryAdded = "entry.added",
        /// An entry was withdrawn.
        EntryWithdrawn = "entry.withdrawn",
        /// A withdrawn entry was reinstated.
        EntryReinstated = "entry.reinstated",
        /// An entry of a draft was deleted.
        EntryDeleted = "entry.deleted",
        /// An access code was accepted, and its entry waits.
        EntryWaiting = "entry.waiting",
        /// A waiting entry was admitted.
        EntryAdmitted = "entry.admitted",
        /// A waiting entry was refused, by a request or by the end of admission.
        EntryRefused = "entry.refused",
        /// An entry's attempt was completed.
        EntryCompleted = "entry.completed",
        /// The candidate of an admitted entry started an attempt.
        AttemptStarted = "attempt.started",
        /// An attempt was suspended.
        AttemptSuspended = "attempt.suspended",
        /// A suspended attempt was resumed.
        AttemptResumed = "attempt.resumed",
        /// A timed unit of an attempt was given time.
        AttemptTimeGranted = "attempt.time_granted",
        /// An attempt was terminated.
        AttemptTerminated = "attempt.terminated",
        /// The termination of an attempt was lifted.
        AttemptTerminationLifted = "attempt.termination_lifted",
        /// An incident was recorded.
        IncidentRecorded = "incident.recorded",
        /// A completed attempt left a response to mark.
        ResponseCreated = "response.created",
        /// Two marks of a response gave it no score.
        ResponseAwaitingAdjudication = "response.awaiting_adjudication",
        /// The marks of a response gave it its scores.
        ResponseSettled = "response.settled",
        /// A rescoring gave an outcome of a response another range than marks
        /// of it were given in, and it awaits a mark again.
        ResponseReopened = "response.reopened",
        /// A score of a settled response was replaced.
        ScoreCorrected = "score.corrected",
        /// The result of an entry's attempt became final.
        ResultFinalized = "result.finalized",
        /// A final result came to hold other outcomes, or to await a score
        /// again.
        ResultRevised = "result.revised",
        /// The candidate of an entry cancelled the result of an attempt.
        ResultCancelled = "result.cancelled",
        /// Results of an examination were released.
        ResultsReleased = "results.released",
    }
}
