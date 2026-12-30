//! The templates, which `provatia-programmes write` writes.

/// What stands beside the documents.
pub(super) const TEMPLATES: &str = include_str!("templates.json");

/// The QTI document of each template, by its identifier.
#[rustfmt::skip]
pub(super) const DOCUMENTS: &[(&str, &str)] = &[
    ("civil-service-basic-competence", include_str!("civil-service-basic-competence.xml")),
    ("civil-service-job-competence", include_str!("civil-service-job-competence.xml")),
    ("civil-service-job-competence-with-psychological-test", include_str!("civil-service-job-competence-with-psychological-test.xml")),
    ("contract-civil-service-competence", include_str!("contract-civil-service-competence.xml")),
    ("service-college-basic-competence", include_str!("service-college-basic-competence.xml")),
    ("university-entry-reasoning-and-literacy", include_str!("university-entry-reasoning-and-literacy.xml")),
    ("graduate-entry-academic-potential-and-english", include_str!("graduate-entry-academic-potential-and-english.xml")),
    ("scholarship-scholastic-aptitude", include_str!("scholarship-scholastic-aptitude.xml")),
    ("upper-secondary-compulsory-subjects", include_str!("upper-secondary-compulsory-subjects.xml")),
    ("primary-and-lower-secondary-school", include_str!("primary-and-lower-secondary-school.xml")),
    ("upper-secondary-advanced-mathematics", include_str!("upper-secondary-advanced-mathematics.xml")),
    ("upper-secondary-advanced-indonesian", include_str!("upper-secondary-advanced-indonesian.xml")),
    ("upper-secondary-advanced-english", include_str!("upper-secondary-advanced-english.xml")),
    ("upper-secondary-physics", include_str!("upper-secondary-physics.xml")),
    ("upper-secondary-chemistry", include_str!("upper-secondary-chemistry.xml")),
    ("upper-secondary-biology", include_str!("upper-secondary-biology.xml")),
    ("upper-secondary-economics", include_str!("upper-secondary-economics.xml")),
    ("upper-secondary-sociology", include_str!("upper-secondary-sociology.xml")),
    ("upper-secondary-geography", include_str!("upper-secondary-geography.xml")),
    ("upper-secondary-history", include_str!("upper-secondary-history.xml")),
    ("upper-secondary-anthropology", include_str!("upper-secondary-anthropology.xml")),
    ("upper-secondary-pancasila-and-civic-education", include_str!("upper-secondary-pancasila-and-civic-education.xml")),
    ("upper-secondary-arabic", include_str!("upper-secondary-arabic.xml")),
    ("upper-secondary-german", include_str!("upper-secondary-german.xml")),
    ("upper-secondary-french", include_str!("upper-secondary-french.xml")),
    ("upper-secondary-japanese", include_str!("upper-secondary-japanese.xml")),
    ("upper-secondary-korean", include_str!("upper-secondary-korean.xml")),
    ("upper-secondary-mandarin-chinese", include_str!("upper-secondary-mandarin-chinese.xml")),
    ("upper-secondary-creative-products-and-entrepreneurship", include_str!("upper-secondary-creative-products-and-entrepreneurship.xml")),
    ("upper-secondary-theory-of-vocational-competence", include_str!("upper-secondary-theory-of-vocational-competence.xml")),
    ("english-for-university", include_str!("english-for-university.xml")),
    ("english-for-work-and-migration", include_str!("english-for-work-and-migration.xml")),
    ("academic-english-in-stages", include_str!("academic-english-in-stages.xml")),
    ("academic-english-multiple-choice", include_str!("academic-english-multiple-choice.xml")),
    ("academic-english-integrated-skills", include_str!("academic-english-integrated-skills.xml")),
    ("workplace-english-listening-and-reading", include_str!("workplace-english-listening-and-reading.xml")),
    ("workplace-english-speaking-and-writing", include_str!("workplace-english-speaking-and-writing.xml")),
    ("japanese-level-n5", include_str!("japanese-level-n5.xml")),
    ("japanese-for-life-and-work", include_str!("japanese-for-life-and-work.xml")),
    ("korean-for-work", include_str!("korean-for-work.xml")),
    ("indonesian-proficiency", include_str!("indonesian-proficiency.xml")),
    ("indonesian-proficiency-with-writing", include_str!("indonesian-proficiency-with-writing.xml")),
    ("indonesian-proficiency-with-writing-and-speaking", include_str!("indonesian-proficiency-with-writing-and-speaking.xml")),
];

/// The page of instructions that a section of 0 questions holds, by its QTI
/// identifier, which another text gives another.
pub const INSTRUCTIONS: (&str, &str) = (
    "instructions-486f945b60e381a7",
    include_str!("instructions.xml"),
);
