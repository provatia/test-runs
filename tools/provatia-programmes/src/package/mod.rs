//! Writing the reference simulation of a testing programme from its format
//! sheet: for each section, the items of its layout, each with the numbers of
//! its questions in its title and an explanation, and the passages,
//! recordings, and schedules that they share; the test of the sheet's parts,
//! sections, time limits, and scores; and the manifest.
//!
//! What a test scores, and when its parts open and close, the scripts of the
//! testing programmes show. The tests here hold what no script sees: what the
//! writer refuses, and what a candidate sees of an item.

mod cohort_scores;
mod directions;
mod element;
mod item;
mod manifest;
mod media;
mod processing;
mod question;
mod refusal;
mod right_parts;
mod scores;
mod scoring_rules;
mod test_document;
mod texts;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use self::cohort_scores::cohort_units;
pub(crate) use self::cohort_scores::{COHORT, cohort_scores};
use self::item::item;
pub(crate) use self::item::{instructions_page, right_answers};
use self::manifest::manifest;
use self::media::{Media, shared_recording, stimulus};
pub(crate) use self::question::chosen;
pub(crate) use self::scores::SCALED;
#[cfg(test)]
pub(crate) use self::test_document::CHOSEN;
pub(crate) use self::test_document::test;
use self::texts::{passage, schedule};
use crate::Result;
use crate::format_sheet::{FormatSheet, Part, QuestionKind, Recording, Section, Shared};
use crate::layout::{Group, Item};
use crate::sheets::Programme;

/// The directory of the package, in that of a reference simulation.
pub(crate) const PACKAGE: &str = "package";

/// The test document, at the root of the package.
pub(crate) const TEST: &str = "test.xml";

/// The cohort scores that the examinations of a reference simulation state,
/// beside its package, as `POST /v1/examinations` takes them.
const COHORT_SCORES: &str = "cohort-scores.json";

/// The namespace and schema of a QTI document, as attributes of its root.
const SCHEMA: &str = r#"xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
    xsi:schemaLocation="http://www.imsglobal.org/xsd/imsqtiasi_v3p0 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_asiv3p0p1_v1p0.xsd""#;

/// Writes the reference simulation of `programme` to `directory`, in place of
/// what an earlier one left there.
pub(crate) fn write_simulation(programme: &Programme, directory: &Path) -> Result<()> {
    let Programme { name, sheet, .. } = programme;
    write(&directory.join(PACKAGE), &files(name, sheet)?)?;
    let cohort = directory.join(COHORT_SCORES);
    match cohort_scores(sheet)? {
        Some(scores) => fs::write(cohort, scores)?,
        None if cohort.exists() => fs::remove_file(cohort)?,
        None => {}
    }
    Ok(())
}

/// The files of the package of the programme `name`, whose format sheet is
/// `sheet`, by their paths in it.
pub(crate) fn files(name: &str, sheet: &FormatSheet) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut files = BTreeMap::new();
    let mut items = Vec::new();
    let mut stimuli = Vec::new();
    let mut number = 0;
    let estimated: Vec<&str> = cohort_units(sheet)
        .into_iter()
        .flat_map(|unit| unit.estimated)
        .collect();
    for part in &sheet.parts {
        if let Some(recording) = part.recording() {
            let identifier = part_recording(part);
            files.insert(
                stimulus_path(&identifier),
                stimulus(
                    &declared(name, &identifier),
                    &part.title,
                    shared_recording(recording),
                )
                .into_bytes(),
            );
            stimuli.push(Stimulus {
                identifier,
                recording: Some(recording),
            });
        }
        for section in &part.sections {
            // The number through the test of the section's first question.
            let start = number + 1;
            for group in section.groups() {
                let identifier = shared_identifier(section, &group);
                let recording = group.sharing.recording();
                let body = match (group.shares, recording) {
                    (_, Some(recording)) => shared_recording(recording),
                    (Shared::Schedule, None) => schedule(),
                    (shares, None) => {
                        passage(&identifier, &group, shares == Shared::GappedPassage)?
                    }
                };
                files.insert(
                    stimulus_path(&identifier),
                    stimulus(&declared(name, &identifier), &section.title, body).into_bytes(),
                );
                stimuli.push(Stimulus {
                    identifier,
                    recording,
                });
            }
            for placed in section.items()? {
                let refers_to: Vec<_> = part
                    .recording()
                    .iter()
                    .map(|_| part_recording(part))
                    .chain(placed.group.map(|group| shared_identifier(section, &group)))
                    .collect();
                for identifier in versions(section, &placed) {
                    let path = item_path(&identifier);
                    files.insert(
                        path.clone(),
                        item(
                            (name, &identifier),
                            start + placed.first,
                            &placed,
                            section,
                            &refers_to,
                            estimated.contains(&section.identifier.as_str()),
                        )?
                        .into_bytes(),
                    );
                    items.push(PackageItem {
                        identifier,
                        path,
                        kind: placed.kind,
                        stimuli: refers_to.clone(),
                    });
                }
            }
            number += section.numbered_questions();
        }
    }
    let mut media: BTreeSet<Media> = items.iter().flat_map(|item| Media::of(item.kind)).collect();
    let shared = stimuli.iter().filter_map(|stimulus| stimulus.recording);
    media.extend(shared.map(Media::Recording));
    files.extend(media.iter().map(|media| (media.path(), media.content())));
    files.insert(TEST.to_owned(), test(name, sheet)?.into_bytes());
    files.insert(
        "imsmanifest.xml".to_owned(),
        manifest(name, &items, &stimuli, &media).into_bytes(),
    );
    Ok(files)
}

/// The QTI identifier that the item or stimulus `identifier` of the package
/// `package` declares, which no other simulation has: an item bank holds the
/// questions of several, each by its own.
fn declared(package: &str, identifier: &str) -> String {
    format!("{package}-{identifier}")
}

/// An item of the package, by its identifier and path.
struct PackageItem<'a> {
    identifier: String,
    path: String,
    kind: &'a QuestionKind,
    /// The stimuli it refers to.
    stimuli: Vec<String>,
}

/// A stimulus of the package, and the recording it plays.
struct Stimulus {
    identifier: String,
    recording: Option<Recording>,
}

/// The path of the stimulus `identifier`.
fn stimulus_path(identifier: &str) -> String {
    format!("stimuli/{identifier}.xml")
}

/// The identifier of the recording that every question of `part` shares.
fn part_recording(part: &Part) -> String {
    format!("{}-recording", part.identifier)
}

/// The identifier of what the questions of `group` share: that of the
/// first of them, and what it is.
fn shared_identifier(section: &Section, group: &Group<'_>) -> String {
    let what = match group.shares {
        Shared::Passage | Shared::GappedPassage => "passage",
        Shared::Recording => "recording",
        Shared::Schedule => "schedule",
    };
    format!("{}-{what}", item_identifier(section, group.first))
}

/// The identifier of the item of `section` whose first question is at
/// `index`, from 0.
pub(crate) fn item_identifier(section: &Section, index: usize) -> String {
    let width = section.questions.count.to_string().len().max(2);
    format!("{}-{:0width$}", section.identifier, index + 1)
}

/// The path of the item `identifier`.
pub(crate) fn item_path(identifier: &str) -> String {
    format!("items/{identifier}.xml")
}

/// The items of the place of `item` in `section`: the item alone, or each
/// of its parallel versions, numbered from 1 after it.
pub(crate) fn versions(section: &Section, item: &Item<'_>) -> Vec<String> {
    let question = item_identifier(section, item.first);
    match &section.parallel_forms {
        None => vec![question],
        Some(forms) => (1..=forms.count.get())
            .map(|version| format!("{question}-{version}"))
            .collect(),
    }
}

/// The identifiers of the items of `section`, each version of a question
/// among them.
pub(crate) fn item_identifiers(section: &Section) -> Result<Vec<String>> {
    let items = section.items()?;
    let identifiers = items.iter().flat_map(|item| versions(section, item));
    Ok(identifiers.collect())
}

/// Writes `files` to `directory`, after removing what it held.
pub(crate) fn write(directory: &Path, files: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    if directory.exists() {
        fs::remove_dir_all(directory)?;
    }
    for (path, content) in files {
        let path = directory.join(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, content)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::test_material::{cited, estimated, programme, sheet};

    /// programmes/coverage#Written over an earlier one
    #[test]
    fn a_simulation_written_over_an_earlier_one_leaves_nothing_of_it() {
        let directory = tempfile::tempdir().expect("a directory");
        let mut earlier = programme();
        earlier.format["parts"][0]["sections"][0]["questionKinds"][0]["recording"] = json!(true);
        write_simulation(&earlier.read(), directory.path()).expect("the simulation is written");
        fs::write(directory.path().join(COHORT_SCORES), "[]").expect("the file is written");
        write_simulation(&programme().read(), directory.path()).expect("the simulation is written");
        let names = |path: &str| -> BTreeSet<String> {
            let entries = fs::read_dir(directory.path().join(path)).expect("a directory");
            let entries = entries.map(|entry| entry.expect("an entry").file_name());
            entries
                .map(|name| name.to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(names("."), BTreeSet::from([PACKAGE.to_owned()]));
        assert_eq!(
            names(PACKAGE),
            ["imsmanifest.xml", "items", TEST].map(str::to_owned).into()
        );
        assert_eq!(names("package/items").len(), 100);
    }

    /// programmes/coverage#Simulations of two programmes
    #[test]
    fn the_questions_of_two_simulations_have_identifiers_of_their_own() {
        let mut format = programme().format;
        format["parts"][0]["recording"] = estimated(json!({ "seconds": 1920 }));
        let declared = |name: &str| -> BTreeSet<String> {
            let files = files(name, &sheet(&format)).expect("the package is written");
            let documents = files.iter().filter(|(path, _)| path.contains('/'));
            documents
                .filter_map(|(_, document)| {
                    let (_, rest) = str::from_utf8(document).ok()?.split_once("identifier=\"")?;
                    rest.split('"').next().map(str::to_owned)
                })
                .collect()
        };
        let (first, second) = (declared("toefl-itp"), declared("toeic"));
        assert_eq!(first.len(), second.len());
        assert!(first.len() > 100, "{first:?}");
        assert!(first.is_disjoint(&second), "{first:?}");
    }

    #[test]
    fn a_question_that_plays_a_recording_counts_its_plays_up_to_one_and_the_package_holds_the_recording()
     {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["questionKinds"][0]["recording"] = json!(true);
        let files = files("toefl-itp", &sheet(&format)).expect("the package is written");
        let item = String::from_utf8(files["items/listening1-01.xml"].clone()).expect("text");
        assert!(
            item.contains(
                r#"  <qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-media-interaction response-identifier="PLAYS" autostart="true" max-plays="1">
      <audio src="../media/recording-10.wav" controls="controls"/>
    </qti-media-interaction>
    <qti-choice-interaction"#
            ),
            "{item}"
        );
        let reading = String::from_utf8(files["items/reading1-01.xml"].clone()).expect("text");
        assert!(!reading.contains("PLAYS"), "{reading}");
        let wave = &files["media/recording-10.wav"];
        assert_eq!(wave.len(), 44 + 80_000, "a header and 10 seconds");
        assert_eq!(&wave[..4], b"RIFF");
        let manifest = String::from_utf8(files["imsmanifest.xml"].clone()).expect("text");
        assert!(
            manifest.contains(
                r#"      <file href="items/listening1-01.xml"/>
      <dependency identifierref="recording-10"/>"#
            ) && manifest.contains(
                r#"    <resource identifier="recording-10" type="webcontent" href="media/recording-10.wav">"#
            ),
            "{manifest}"
        );
    }

    #[test]
    fn a_recording_lasts_as_the_sheet_says_after_the_silence_in_which_its_question_is_read() {
        // programmes/coverage#Recording as long as the owner's samples
        let mut format = programme().format;
        for (part, silent, sounding) in [(0, 7, 25), (1, 3, 4)] {
            let kind = &mut format["parts"][part]["sections"][0]["questionKinds"][0];
            kind["recording"] = json!(true);
            kind["silentSeconds"] = json!(silent);
            kind["recordingSeconds"] = json!(sounding);
        }
        let files = files("toefl-itp", &sheet(&format)).expect("the package is written");
        let item = String::from_utf8(files["items/listening1-01.xml"].clone()).expect("text");
        assert!(
            item.contains(
                r#"<audio src="../media/recording-25-after-7.wav" controls="controls"/>"#
            ),
            "{item}"
        );
        let wave = &files["media/recording-25-after-7.wav"];
        let (silence, sound) = wave[44..].split_at(56_000);
        assert!(silence.iter().all(|sample| *sample == 128));
        assert_eq!(sound.len(), 200_000, "25 seconds");
        assert_ne!(sound[..4_000], silence[..4_000], "the tone begins");
        let manifest = String::from_utf8(files["imsmanifest.xml"].clone()).expect("text");
        assert!(
            manifest.contains(
                r#"      <file href="items/reading1-01.xml"/>
      <dependency identifierref="recording-4-after-3"/>"#
            ) && manifest.contains(
                r#"    <resource identifier="recording-4-after-3" type="webcontent" href="media/recording-4-after-3.wav">"#
            ),
            "{manifest}"
        );
    }

    #[test]
    fn the_questions_of_a_part_with_one_recording_refer_to_the_stimulus_that_plays_it_once_by_itself()
     {
        let mut format = programme().format;
        format["parts"][0]["recording"] = estimated(json!({ "seconds": 1920 }));
        let files = files("toefl-itp", &sheet(&format)).expect("the package is written");
        let stimulus =
            String::from_utf8(files["stimuli/listening-recording.xml"].clone()).expect("text");
        assert!(
            stimulus.contains(
                r#"    identifier="toefl-itp-listening-recording" title="listening" xml:lang="id">
  <qti-stimulus-body>
    <audio src="../media/recording-1920.wav" autoplay="autoplay"/>
  </qti-stimulus-body>"#
            ),
            "{stimulus}"
        );
        let item = String::from_utf8(files["items/listening1-50.xml"].clone()).expect("text");
        assert!(
            item.contains(
                r#"  <qti-assessment-stimulus-ref identifier="listening-recording" href="../stimuli/listening-recording.xml"/>
  <qti-item-body>"#
            ),
            "{item}"
        );
        let reading = String::from_utf8(files["items/reading1-01.xml"].clone()).expect("text");
        assert!(!reading.contains("stimulus"), "{reading}");
        let manifest = String::from_utf8(files["imsmanifest.xml"].clone()).expect("text");
        assert!(
            manifest.contains(
                r#"    <resource identifier="listening-recording" type="imsqti_stimulus_xmlv3p0" href="stimuli/listening-recording.xml">
      <file href="stimuli/listening-recording.xml"/>
      <dependency identifierref="recording-1920"/>"#
            ) && manifest.contains(
                r#"      <file href="items/listening1-01.xml"/>
      <dependency identifierref="listening-recording"/>"#
            ) && files.contains_key("media/recording-1920.wav"),
            "{manifest}"
        );
    }

    #[test]
    fn a_group_of_questions_refers_to_the_passage_or_recording_it_shares() {
        // programmes/coverage#Questions on one passage
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["sharing"] = cited(json!([
            { "questions": [40] },
            { "questions": [4], "shares": "recording", "recordingSeconds": 40 },
            { "questions": [6], "shares": "gappedPassage", "length": 100, "text": "en" },
        ]));
        format["parts"][1]["sections"][0]["sharing"] = cited(json!([
            { "questions": [20, 30], "shares": "passage", "length": 200, "paragraphs": 6, "text": "en" },
        ]));
        let sheet = sheet(&format);
        let files = files("toefl-itp", &sheet).expect("the package is written");
        let text = |path: &str| String::from_utf8(files[path].clone()).expect("text");
        assert!(!text("items/listening1-40.xml").contains("stimulus"));
        for (item, stimulus) in [
            ("listening1-44", "listening1-41-recording"),
            ("listening1-45", "listening1-45-passage"),
            ("reading1-20", "reading1-01-passage"),
            ("reading1-21", "reading1-21-passage"),
        ] {
            let reference = format!(
                r#"  <qti-assessment-stimulus-ref identifier="{stimulus}" href="../stimuli/{stimulus}.xml"/>"#
            );
            assert!(
                text(&format!("items/{item}.xml")).contains(&reference),
                "{item}"
            );
        }
        let passage = text("stimuli/reading1-01-passage.xml");
        let words = passage.split_whitespace().count();
        assert!((200..280).contains(&words), "{words} words: {passage}");
        assert!(
            passage.contains("<strong>Paragraph F</strong>"),
            "{passage}"
        );
        let gapped = text("stimuli/listening1-45-passage.xml");
        assert!(gapped.contains("Every visitor (6) ____ a name"), "{gapped}");
        assert!(
            text("items/listening1-50.xml").contains("rumpang (6)."),
            "the question names its blank"
        );
        let manifest = text("imsmanifest.xml");
        assert_eq!(
            manifest
                .matches(r#"<dependency identifierref="recording-40"/>"#)
                .count(),
            1,
            "the shared recording alone: {manifest}"
        );
    }
}
