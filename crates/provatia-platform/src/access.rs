//! Scopes, each authorising operations on an organisation's data, and the
//! six roles of staff members with the scopes each gives.

provatia_api::named_values! {
    /// A permission of a staff session or a platform credential. Every
    /// operation on an organisation's data requires one, but a staff member's
    /// own and the administration of staff and platform credentials.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Scope("a scope", "A scope of a staff session or a platform credential.") {
        /// Reading, listing, exporting, and previewing content.
        ContentRead = "content:read",
        /// Importing, writing, classifying, assembling, and deleting content.
        ContentWrite = "content:write",
        /// Reading and listing candidate records and groups.
        CandidatesRead = "candidates:read",
        /// Creating, changing, and importing candidate records, and creating,
        /// changing, and deleting groups.
        CandidatesWrite = "candidates:write",
        /// Reading and listing examinations and their entries.
        ExaminationsRead = "examinations:read",
        /// Creating, changing, publishing, and closing examinations, deleting
        /// draft ones, and listing tests.
        ExaminationsWrite = "examinations:write",
        /// Creating, changing, moving, withdrawing, reinstating, and deleting
        /// entries, and disclosing and replacing access codes.
        EntriesWrite = "entries:write",
        /// Admitting and refusing waiting entries, and seeing their photos.
        AdmissionWrite = "admission:write",
        /// Observing attempts, and reading the start code, incidents, records
        /// of entries, with each score from elsewhere they were given, and
        /// reports.
        InvigilationRead = "invigilation:read",
        /// Suspending, resuming, granting time, terminating, recording
        /// incidents, reading the quit password of Safe Exam Browser, and
        /// signing reports.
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
        /// Releasing results and holding them back, turning score boards on or
        /// off, setting `candidates_may_cancel` or `score_reports` to true, or,
        /// beyond a practice examination, `results_released` or
        /// `solutions_shown` to `at_completion`, withdrawing and reinstating
        /// entries of a closed examination, and lifting the termination of an
        /// attempt.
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

/// The scopes of the invigilator: the coordinator's but the last.
const INVIGILATION: [Scope; 8] = {
    let [invigilation @ .., _] = COORDINATION;
    invigilation
};

/// The scopes of the coordinator: the invigilator's, and releasing start
/// codes.
const COORDINATION: [Scope; 9] = [
    Scope::CandidatesRead,
    Scope::CandidatesWrite,
    Scope::ExaminationsRead,
    Scope::ExaminationsWrite,
    Scope::EntriesWrite,
    Scope::AdmissionWrite,
    Scope::InvigilationRead,
    Scope::InvigilationWrite,
    Scope::CoordinationWrite,
];

/// The scopes `roles` give together, each once, in the order of
/// [`Scope::ALL`].
pub(crate) fn scopes_of(roles: &[Role]) -> Vec<Scope> {
    Scope::ALL
        .into_iter()
        .filter(|scope| roles.iter().any(|role| role.scopes().contains(scope)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As the tables of `specs/platform/access` "Roles" and of the guide say:
    /// `tests/platform/roles.rs` takes the scopes of a role from here.
    #[test]
    fn each_role_gives_the_scopes_of_its_row_and_no_other() {
        for tables in [
            include_str!("../../../openspec/specs/platform/access/spec.md"),
            include_str!("../../../docs/platform-api/conventions.md"),
        ] {
            let stated = |role: Role| -> Vec<&str> {
                let row = tables
                    .lines()
                    .filter_map(|line| line.strip_prefix("| ")?.split_once(" | "))
                    .find(|(name, _)| name.to_lowercase() == role.name());
                let (_, scopes) = row.expect("a row of the role");
                scopes.split('`').skip(1).step_by(2).collect()
            };
            for role in Role::ALL {
                let expected = match role {
                    Role::Administrator => Scope::ALL.map(Scope::name).to_vec(),
                    // Its row names the scopes it shares by the other role.
                    Role::Coordinator => [stated(Role::Invigilator), stated(role)].concat(),
                    _ => stated(role),
                };
                let given: Vec<&str> = role.scopes().iter().map(|scope| scope.name()).collect();
                assert_eq!(given, expected, "{role:?}");
            }
        }
        assert_eq!(
            scopes_of(&[Role::Marker, Role::Author]),
            [Scope::ContentRead, Scope::ContentWrite, Scope::MarksWrite]
        );
    }
}
