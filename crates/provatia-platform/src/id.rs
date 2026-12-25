//! The identifiers of the assessment platform's resources, and of the
//! kernel's test an examination offers, each written as `provatia_api::Id`
//! writes it with the prefix of its resource.

use provatia_api::Id;

/// The resources the assessment platform identifies, each with the prefix
/// of its identifiers and what it is.
pub(crate) mod resource {
    use provatia_api::resource;

    resource!(pub Organization, "org", "an organisation", "OrganizationId");
    resource!(pub StaffMember, "stf", "a staff member", "StaffMemberId");
    resource!(pub StaffSession, "ses", "a staff session", "StaffSessionId");
    resource!(pub PlatformCredential, "pcr", "a platform credential", "PlatformCredentialId");
    resource!(pub CandidateRecord, "cnd", "a candidate record", "CandidateRecordId");
    resource!(pub Group, "grp", "a group", "GroupId");
    resource!(pub Examination, "exm", "an examination", "ExaminationId");
    resource!(pub Entry, "ent", "an entry", "EntryId");
    resource!(pub Incident, "inc", "an incident", "IncidentId");
    resource!(pub ResponseToMark, "rsp", "a response to mark", "ResponseToMarkId");
    resource!(pub Mark, "mrk", "a mark", "MarkId");
    resource!(pub Correction, "cor", "a correction", "CorrectionId");
    resource!(pub AuditRecord, "aud", "an audit record", "AuditRecordId");
    resource!(pub Test, "tst", "a test of the item bank", "TestId");
    resource!(pub Item, "itm", "an item of the item bank", "ItemId");
    resource!(pub Section, "sec", "a question set of the item bank", "SectionId");
    resource!(pub Stimulus, "stm", "a passage of the item bank", "StimulusId");
    resource!(pub Root, "rot", "a root of the item bank", "RootId");
    resource!(pub Attempt, "att", "an attempt", "AttemptId");
    resource!(pub File, "fil", "a file a candidate uploaded", "FileId");
    resource!(pub Preview, "prv", "a preview", "PreviewId");
    resource!(pub Erasure, "ers", "an erasure", "ErasureId");
    resource!(pub Publication, "pbl", "a publication", "PublicationId");
    resource!(pub Rescoring, "rsc", "a rescoring", "RescoringId");
    resource!(pub KernelRequest, "krq", "a request to the kernel", "KernelRequestId");
    resource!(pub Intervention, "int", "an intervention", "InterventionId");
}

/// The identifier of an organisation.
pub type OrganizationId = Id<resource::Organization>;
/// The identifier of a staff member.
pub type StaffMemberId = Id<resource::StaffMember>;
/// The identifier of a staff session.
pub type StaffSessionId = Id<resource::StaffSession>;
/// The identifier of a platform credential.
pub type PlatformCredentialId = Id<resource::PlatformCredential>;
/// The identifier of a candidate record.
pub type CandidateRecordId = Id<resource::CandidateRecord>;
/// The identifier of a group of candidate records.
pub type GroupId = Id<resource::Group>;
/// The identifier of an examination.
pub type ExaminationId = Id<resource::Examination>;
/// The identifier of an entry of a candidate record in an examination.
pub type EntryId = Id<resource::Entry>;
/// The identifier of an incident of an entry.
pub(crate) type IncidentId = Id<resource::Incident>;
/// The identifier of a candidate's response to an item that markers mark.
pub type ResponseToMarkId = Id<resource::ResponseToMark>;
/// The identifier of a marker's mark of a response.
pub(crate) type MarkId = Id<resource::Mark>;
/// The identifier of a correction of a score.
pub(crate) type CorrectionId = Id<resource::Correction>;
/// The identifier of an audit record.
pub(crate) type AuditRecordId = Id<resource::AuditRecord>;
/// The identifier the kernel gives a test of the item bank.
pub type TestId = Id<resource::Test>;
/// The identifier the kernel gives an item of the item bank.
pub type ItemId = Id<resource::Item>;
/// The identifier the kernel gives a question set of the item bank, a section.
pub type SectionId = Id<resource::Section>;
/// The identifier the kernel gives a passage of the item bank, a stimulus.
pub type StimulusId = Id<resource::Stimulus>;
/// The identifier the kernel gives a root, which holds the documents and the
/// files that refer to each other.
pub type RootId = Id<resource::Root>;
/// The identifier the kernel gives an attempt.
pub type AttemptId = Id<resource::Attempt>;
/// The identifier the kernel gives a file a candidate uploaded.
pub type FileId = Id<resource::File>;
/// The identifier of a preview.
pub type PreviewId = Id<resource::Preview>;
/// The identifier of an erasure of a candidate record.
pub type ErasureId = Id<resource::Erasure>;
/// The identifier of a publication asked of the kernel.
pub(crate) type PublicationId = Id<resource::Publication>;
/// The identifier of a rescoring asked of the kernel.
pub(crate) type RescoringId = Id<resource::Rescoring>;
/// The identifier of a request to the kernel that changes an examination.
pub(crate) type KernelRequestId = Id<resource::KernelRequest>;
/// The identifier of an intervention in an attempt.
pub(crate) type InterventionId = Id<resource::Intervention>;

#[cfg(test)]
mod tests {
    use super::*;

    use provatia_api::Resource;

    /// Checks that an identifier of `R` is written with `prefix`, read back,
    /// and refused as an identifier of each resource of `others`.
    fn read_with_its_prefix_alone<R: Resource>(prefix: &str, others: &[fn(&str) -> bool]) {
        let written = Id::<R>::generate().to_string();
        assert!(written.starts_with(&format!("{prefix}_")), "{written}");
        assert!(written.parse::<Id<R>>().is_ok(), "{written}");
        let refused = others.iter().filter(|reads| !reads(&written)).count();
        assert_eq!(
            refused,
            others.len() - 1,
            "{written} is read as one resource alone"
        );
    }

    /// Whether `text` is read as an identifier of `R`.
    fn reads<R: Resource>(text: &str) -> bool {
        text.parse::<Id<R>>().is_ok()
    }

    #[test]
    fn each_identifier_is_read_with_its_prefix_and_refused_with_another() {
        use resource::*;
        let all: [fn(&str) -> bool; 26] = [
            reads::<Organization>,
            reads::<StaffMember>,
            reads::<StaffSession>,
            reads::<PlatformCredential>,
            reads::<CandidateRecord>,
            reads::<Group>,
            reads::<Examination>,
            reads::<Entry>,
            reads::<Incident>,
            reads::<ResponseToMark>,
            reads::<Mark>,
            reads::<Correction>,
            reads::<AuditRecord>,
            reads::<Test>,
            reads::<Item>,
            reads::<Section>,
            reads::<Stimulus>,
            reads::<Root>,
            reads::<Attempt>,
            reads::<File>,
            reads::<Preview>,
            reads::<Erasure>,
            reads::<Publication>,
            reads::<Rescoring>,
            reads::<KernelRequest>,
            reads::<Intervention>,
        ];
        read_with_its_prefix_alone::<Organization>("org", &all);
        read_with_its_prefix_alone::<StaffMember>("stf", &all);
        read_with_its_prefix_alone::<StaffSession>("ses", &all);
        read_with_its_prefix_alone::<PlatformCredential>("pcr", &all);
        read_with_its_prefix_alone::<CandidateRecord>("cnd", &all);
        read_with_its_prefix_alone::<Group>("grp", &all);
        read_with_its_prefix_alone::<Examination>("exm", &all);
        read_with_its_prefix_alone::<Entry>("ent", &all);
        read_with_its_prefix_alone::<Incident>("inc", &all);
        read_with_its_prefix_alone::<ResponseToMark>("rsp", &all);
        read_with_its_prefix_alone::<Mark>("mrk", &all);
        read_with_its_prefix_alone::<Correction>("cor", &all);
        read_with_its_prefix_alone::<AuditRecord>("aud", &all);
        read_with_its_prefix_alone::<Test>("tst", &all);
        read_with_its_prefix_alone::<Item>("itm", &all);
        read_with_its_prefix_alone::<Section>("sec", &all);
        read_with_its_prefix_alone::<Stimulus>("stm", &all);
        read_with_its_prefix_alone::<Root>("rot", &all);
        read_with_its_prefix_alone::<Attempt>("att", &all);
        read_with_its_prefix_alone::<File>("fil", &all);
        read_with_its_prefix_alone::<Preview>("prv", &all);
        read_with_its_prefix_alone::<Erasure>("ers", &all);
        read_with_its_prefix_alone::<Publication>("pbl", &all);
        read_with_its_prefix_alone::<Rescoring>("rsc", &all);
        read_with_its_prefix_alone::<KernelRequest>("krq", &all);
        read_with_its_prefix_alone::<Intervention>("int", &all);
    }
}
