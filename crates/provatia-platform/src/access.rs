//! Scopes, each authorising operations on an organisation's data, and the
//! six roles of staff members with the scopes each gives.

provatia_api::named_values! {
    /// A permission of a staff session or a platform credential, which every
    /// operation on an organisation's data but a staff member's own requires
    /// one of.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Scope("a scope", "A scope of a staff session or a platform credential.") {
        /// Reading, listing, exporting, and previewing content.
        ContentRead = "content:read",
        /// Importing packages, assembling tests, and deleting content.
        ContentWrite = "content:write",
        /// Reading and listing candidate records and groups.
        CandidatesRead = "candidates:read",
        /// Creating, changing, and importing candidate records, and changing
        /// groups.
        CandidatesWrite = "candidates:write",
        /// Reading and listing examinations and their entries.
        ExaminationsRead = "examinations:read",
        /// Creating, changing, publishing, and closing examinations, and what
        /// else the access spec lists for it.
        ExaminationsWrite = "examinations:write",
        /// Admitting and refusing waiting entries, and seeing their photos.
        AdmissionWrite = "admission:write",
        /// Observing attempts, and reading incidents and records of entries.
        InvigilationRead = "invigilation:read",
        /// Suspending, resuming, granting time, terminating, and recording
        /// incidents.
        InvigilationWrite = "invigilation:write",
        /// Releasing an examination's start code.
        CoordinationWrite = "coordination:write",
        /// Reading the marks of an examination with their markers.
        MarksRead = "marks:read",
        /// Marking: the examinations to mark, their progress, responses, and
        /// marks.
        MarksWrite = "marks:write",
        /// Reading and exporting results.
        ResultsRead = "results:read",
        /// Releasing results, and stating what candidates are shown without a
        /// release.
        ResultsRelease = "results:release",
        /// Correcting a score, giving an outcome, rescoring, and computing
        /// cohort scores again.
        ResultsWrite = "results:write",
        /// Erasing candidate records and deleting closed examinations.
        RecordsDelete = "records:delete",
        /// Reading the event log.
        EventsRead = "events:read",
        /// Reading the audit trail.
        AuditRead = "audit:read",
    }
}

provatia_api::named_values! {
    /// A role, which gives a staff member's staff sessions its scopes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Role("a role", "A role of a staff member.") {
        /// Every scope.
        Administrator = "administrator",
        /// The item bank.
        Author = "author",
        /// Candidates, examinations, admission, and invigilation.
        Invigilator = "invigilator",
        /// What the invigilator does, and releasing start codes.
        Coordinator = "coordinator",
        /// Marking.
        Marker = "marker",
        /// Reading and releasing results.
        Results = "results",
    }
}

impl Role {
    /// The scopes the role gives.
    #[must_use]
    pub const fn scopes(self) -> &'static [Scope] {
        match self {
            Self::Administrator => &Scope::ALL,
            Self::Author => &[Scope::ContentRead, Scope::ContentWrite],
            Self::Invigilator => &INVIGILATION,
            Self::Coordinator => &COORDINATION,
            Self::Marker => &[Scope::MarksWrite],
            Self::Results => &[
                Scope::ExaminationsRead,
                Scope::MarksRead,
                Scope::ResultsRead,
                Scope::ResultsRelease,
            ],
        }
    }
}

/// The scopes of the invigilator.
const INVIGILATION: [Scope; 7] = [
    Scope::CandidatesRead,
    Scope::CandidatesWrite,
    Scope::ExaminationsRead,
    Scope::ExaminationsWrite,
    Scope::AdmissionWrite,
    Scope::InvigilationRead,
    Scope::InvigilationWrite,
];

/// The scopes of the coordinator: the invigilator's, and releasing start
/// codes.
const COORDINATION: [Scope; 8] = [
    Scope::CandidatesRead,
    Scope::CandidatesWrite,
    Scope::ExaminationsRead,
    Scope::ExaminationsWrite,
    Scope::AdmissionWrite,
    Scope::InvigilationRead,
    Scope::InvigilationWrite,
    Scope::CoordinationWrite,
];

/// The scopes `roles` give together, each once, in the order of
/// [`Scope::ALL`].
#[must_use]
pub fn scopes_of(roles: &[Role]) -> Vec<Scope> {
    Scope::ALL
        .into_iter()
        .filter(|scope| roles.iter().any(|role| role.scopes().contains(scope)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_role_gives_the_scopes_of_its_row() {
        assert_eq!(scopes_of(&[Role::Administrator]), Scope::ALL);
        assert_eq!(scopes_of(&[Role::Marker]), [Scope::MarksWrite]);
        assert_eq!(
            scopes_of(&[Role::Author, Role::Marker]),
            [Scope::ContentRead, Scope::ContentWrite, Scope::MarksWrite]
        );
        assert!(!scopes_of(&[Role::Invigilator]).contains(&Scope::ResultsRead));
        assert!(!scopes_of(&[Role::Invigilator]).contains(&Scope::CoordinationWrite));
        assert_eq!(
            scopes_of(&[Role::Coordinator]),
            [&INVIGILATION[..], &[Scope::CoordinationWrite]].concat()
        );
        assert!(!scopes_of(&[Role::Marker]).contains(&Scope::CandidatesWrite));
        assert_eq!(
            scopes_of(&[Role::Results]),
            [
                Scope::ExaminationsRead,
                Scope::MarksRead,
                Scope::ResultsRead,
                Scope::ResultsRelease
            ]
        );
        for role in Role::ALL {
            assert_eq!(role.name().parse(), Ok(role));
        }
        assert!("proctor".parse::<Role>().is_err());
    }
}
