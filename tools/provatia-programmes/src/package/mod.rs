//! Writing the reference simulation of a testing programme from its format
//! sheet: for each section, the items of its layout, each with the numbers of
//! its questions in its prompt and an explanation, and the passages,
//! recordings, and schedules that they share;
//! the test of the sheet's parts, sections, time limits, and scores; and the
//! manifest.

mod cohort_scores;
mod item;
mod manifest;
mod media;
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
pub(crate) use self::item::instructions_page;
use self::item::item;
use self::manifest::manifest;
use self::media::{
    FIGURE, OPTION_FIGURES, RECORDING_MODULE, RECORDING_MODULE_SCRIPT, figure, option_figure,
    recording, recording_path, shared_recording, stimulus,
};
pub(crate) use self::scores::{LEVEL, SCALED};
pub(crate) use self::test_document::{CHOSEN, test};
use self::texts::{passage, schedule};
use crate::Result;
use crate::format_sheet::{FormatSheet, Part, QuestionKind, Section, Shared};
use crate::layout::{Group, Item};

/// The directory of the reference simulation, in that of its programme.
pub(crate) const PACKAGE: &str = "package";

/// The test document, at the root of the package.
pub(crate) const TEST: &str = "test.xml";

/// The cohort scores an examination of the reference simulation states,
/// beside its package, as `POST /v1/examinations` takes them.
pub(crate) const COHORT_SCORES: &str = "cohort-scores.json";

/// The namespace and schema of a QTI document, as attributes of its root.
const SCHEMA: &str = r#"xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
    xsi:schemaLocation="http://www.imsglobal.org/xsd/imsqtiasi_v3p0 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_asiv3p0p1_v1p0.xsd""#;

/// The files of the reference simulation of the programme `name`, whose
/// format sheet is `sheet`, by their paths in the package.
pub(crate) fn files(name: &str, sheet: &FormatSheet) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut files = BTreeMap::new();
    let mut resources = Vec::new();
    let mut number = 0;
    let mut stimuli = Vec::new();
    let estimated: Vec<&str> = cohort_units(sheet)?
        .into_iter()
        .flat_map(|unit| unit.estimated)
        .collect();
    for part in &sheet.parts {
        if part.recording.is_some() {
            let identifier = part_recording(part);
            files.insert(
                stimulus_path(&identifier),
                stimulus(&identifier, &part.title, shared_recording()).into_bytes(),
            );
            stimuli.push(Stimulus {
                identifier,
                recording: true,
            });
        }
        for section in &part.sections {
            // The number through the test of the section's first question.
            let start = number + 1;
            for group in section.groups() {
                let identifier = shared_identifier(section, &group);
                let from = start + group.first;
                let body = match group.shares {
                    Shared::Passage => passage(&group, from, false),
                    Shared::GappedPassage => passage(&group, from, true),
                    Shared::Recording => shared_recording(),
                    Shared::Schedule => schedule(),
                };
                files.insert(
                    stimulus_path(&identifier),
                    stimulus(&identifier, &section.title, body).into_bytes(),
                );
                stimuli.push(Stimulus {
                    identifier,
                    recording: group.shares == Shared::Recording,
                });
            }
            for placed in section.items()? {
                let refers_to: Vec<_> = part
                    .recording
                    .iter()
                    .map(|_| part_recording(part))
                    .chain(placed.group.map(|group| shared_identifier(section, &group)))
                    .collect();
                for identifier in versions(section, &placed) {
                    let path = format!("items/{identifier}.xml");
                    files.insert(
                        path.clone(),
                        item(
                            &identifier,
                            start + placed.first,
                            &placed,
                            section,
                            &refers_to,
                            estimated.contains(&section.identifier.as_str()),
                        )?
                        .into_bytes(),
                    );
                    resources.push(Resource {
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
    if resources.iter().any(|resource| resource.kind.figure) {
        files.insert(FIGURE.to_owned(), figure().into_bytes());
    }
    if resources
        .iter()
        .any(|resource| resource.kind.has_option_figures())
    {
        for (path, _, shape) in OPTION_FIGURES {
            files.insert(path.to_owned(), option_figure(shape).into_bytes());
        }
    }
    let recordings = recordings(&resources, &stimuli);
    for &silent in &recordings {
        files.insert(recording_path(silent), recording(silent));
    }
    if resources.iter().any(|resource| resource.kind.is_spoken()) {
        files.insert(
            RECORDING_MODULE.to_owned(),
            RECORDING_MODULE_SCRIPT.as_bytes().to_vec(),
        );
    }
    files.insert(TEST.to_owned(), test(name, sheet)?.into_bytes());
    files.insert(
        "imsmanifest.xml".to_owned(),
        manifest(name, &resources, &stimuli, &recordings).into_bytes(),
    );
    Ok(files)
}

/// An item of the package, by its identifier and path.
struct Resource<'a> {
    identifier: String,
    path: String,
    kind: &'a QuestionKind,
    /// The stimuli it refers to.
    stimuli: Vec<String>,
}

/// A stimulus of the package, and whether it plays the recording.
struct Stimulus {
    identifier: String,
    recording: bool,
}

/// The seconds of silence with which each recording of `items` and `stimuli`
/// begins.
fn recordings(items: &[Resource<'_>], stimuli: &[Stimulus]) -> BTreeSet<u32> {
    let played = items.iter().filter(|item| item.kind.recording);
    let shared = stimuli.iter().filter(|stimulus| stimulus.recording);
    played
        .map(|item| item.kind.silent_seconds)
        .chain(shared.map(|_| 0))
        .collect()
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
fn item_identifier(section: &Section, index: usize) -> String {
    let width = section.questions.count.to_string().len().max(2);
    format!("{}-{:0width$}", section.identifier, index + 1)
}

/// The items of the place of `item` in `section`: the item alone, or each
/// of its parallel versions, numbered from 1 after it.
pub(crate) fn versions(section: &Section, item: &Item<'_>) -> Vec<String> {
    let question = item_identifier(section, item.first);
    match &section.parallel_forms {
        None => vec![question],
        Some(forms) => (1..=forms.count)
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

/// `lines` indented by one step.
fn indented(lines: Vec<String>) -> impl Iterator<Item = String> {
    lines.into_iter().map(|line| format!("  {line}"))
}

/// The text of `lines`, each ended by a line feed.
fn document(lines: &[String]) -> String {
    lines
        .iter()
        .flat_map(|line| [line.as_str(), "\n"])
        .collect()
}

/// Each file of `directory`, shown as `path`, that differs from `files`:
/// one they do not hold, one they hold otherwise, and one they hold and the
/// directory lacks.
pub(crate) fn differences(
    directory: &Path,
    path: &str,
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<Vec<String>> {
    let mut held = BTreeMap::new();
    if directory.exists() {
        collect(directory, directory, &mut held)?;
    }
    let mut problems = Vec::new();
    for (name, content) in &held {
        match files.get(name) {
            None => problems.push(format!(
                "{path}/{name}: the command does not write the file"
            )),
            Some(written) if written != content => {
                problems.push(format!(
                    "{path}/{name}: differs from what the command writes"
                ));
            }
            Some(_) => {}
        }
    }
    problems.extend(
        files
            .keys()
            .filter(|name| !held.contains_key(*name))
            .map(|name| {
                format!("{path}/{name}: the command writes the file, and the directory lacks it")
            }),
    );
    Ok(problems)
}

/// Adds each file below `directory` to `held`, by its path from `root`.
fn collect(root: &Path, directory: &Path, held: &mut BTreeMap<String, Vec<u8>>) -> Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(root, &path, held)?;
        } else {
            let name = path
                .strip_prefix(root)?
                .components()
                .map(|component| component.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            held.insert(name, fs::read(&path)?);
        }
    }
    Ok(())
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
    use super::*;
    use crate::test_material::{Scratch, programme};

    const PATH: &str = "programmes/toefl-itp/package";

    fn written() -> BTreeMap<String, Vec<u8>> {
        let sheet = FormatSheet::new(&programme().format).expect("the sheet is read");
        files("toefl-itp", &sheet).expect("the package is written")
    }

    #[test]
    fn a_file_the_command_does_not_write_is_named() {
        // programmes/coverage#File the command does not write
        let scratch = Scratch::new();
        let files = written();
        write(scratch.path(), &files).expect("the package is written");
        fs::create_dir_all(scratch.path().join("sounds")).expect("the directory is made");
        fs::write(scratch.path().join("sounds/recording.ogg"), b"OggS")
            .expect("the file is written");
        fs::write(scratch.path().join(TEST), b"<qti-assessment-test/>")
            .expect("the file is written");
        fs::remove_file(scratch.path().join("imsmanifest.xml")).expect("the file is removed");
        assert_eq!(
            differences(scratch.path(), PATH, &files).expect("the package is read"),
            [
                format!("{PATH}/sounds/recording.ogg: the command does not write the file"),
                format!("{PATH}/test.xml: differs from what the command writes"),
                format!(
                    "{PATH}/imsmanifest.xml: the command writes the file, and the directory lacks it"
                ),
            ]
        );
    }

    #[test]
    fn writing_a_package_again_changes_no_file() {
        // programmes/coverage#Written twice
        let scratch = Scratch::new();
        write(scratch.path(), &written()).expect("the package is written");
        let mut first = BTreeMap::new();
        collect(scratch.path(), scratch.path(), &mut first).expect("the package is read");
        write(scratch.path(), &written()).expect("the package is written again");
        let mut second = BTreeMap::new();
        collect(scratch.path(), scratch.path(), &mut second).expect("the package is read");
        assert_eq!(first, second);
        assert_eq!(first.len(), 102, "100 items, the test, and the manifest");
    }

    #[test]
    fn a_question_that_plays_a_recording_counts_its_plays_up_to_one_and_the_package_holds_the_recording()
     {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["questionKinds"][0]["recording"] =
            serde_json::json!(true);
        let files = files(
            "toefl-itp",
            &FormatSheet::new(&format).expect("the sheet is read"),
        )
        .expect("the package is written");
        let item = String::from_utf8(files["items/listening1-01.xml"].clone()).expect("text");
        assert!(
            item.contains(
                r#"  <qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-media-interaction response-identifier="PLAYS" autostart="true" max-plays="1">
      <audio src="../media/recording.wav" controls="controls"/>
    </qti-media-interaction>
    <qti-choice-interaction"#
            ),
            "{item}"
        );
        let reading = String::from_utf8(files["items/reading1-01.xml"].clone()).expect("text");
        assert!(!reading.contains("PLAYS"), "{reading}");
        let wave = &files["media/recording.wav"];
        assert_eq!(wave.len(), 44 + 80_000, "a header and 10 seconds");
        assert_eq!(&wave[..4], b"RIFF");
        let manifest = String::from_utf8(files["imsmanifest.xml"].clone()).expect("text");
        assert!(
            manifest.contains(
                r#"      <file href="items/listening1-01.xml"/>
      <dependency identifierref="recording"/>"#
            ) && manifest.contains(
                r#"    <resource identifier="recording" type="webcontent" href="media/recording.wav">"#
            ),
            "{manifest}"
        );
    }

    #[test]
    fn a_question_read_before_its_recording_plays_one_that_begins_with_that_silence() {
        let mut format = programme().format;
        for (part, seconds) in [(0, 7), (1, 3)] {
            let kind = &mut format["parts"][part]["sections"][0]["questionKinds"][0];
            kind["recording"] = serde_json::json!(true);
            kind["silentSeconds"] = serde_json::json!(seconds);
        }
        let files = files(
            "toefl-itp",
            &FormatSheet::new(&format).expect("the sheet is read"),
        )
        .expect("the package is written");
        let item = String::from_utf8(files["items/listening1-01.xml"].clone()).expect("text");
        assert!(
            item.contains(r#"<audio src="../media/recording-after-7.wav" controls="controls"/>"#),
            "{item}"
        );
        assert!(!files.contains_key("media/recording.wav"));
        let wave = &files["media/recording-after-7.wav"];
        let (silence, sound) = wave[44..].split_at(56_000);
        assert!(silence.iter().all(|sample| *sample == 128));
        assert_eq!(sound.len(), 80_000, "10 seconds");
        assert_ne!(sound[..4_000], silence[..4_000], "the tone begins");
        let manifest = String::from_utf8(files["imsmanifest.xml"].clone()).expect("text");
        assert!(
            manifest.contains(
                r#"      <file href="items/reading1-01.xml"/>
      <dependency identifierref="recording-after-3"/>"#
            ) && manifest.contains(
                r#"    <resource identifier="recording-after-3" type="webcontent" href="media/recording-after-3.wav">"#
            ),
            "{manifest}"
        );
    }

    #[test]
    fn the_questions_of_a_part_with_one_recording_refer_to_the_stimulus_that_plays_it_once_by_itself()
     {
        let mut format = programme().format;
        format["parts"][0]["recording"] = serde_json::json!({ "demands": [] });
        let files = files(
            "toefl-itp",
            &FormatSheet::new(&format).expect("the sheet is read"),
        )
        .expect("the package is written");
        let stimulus =
            String::from_utf8(files["stimuli/listening-recording.xml"].clone()).expect("text");
        assert!(
            stimulus.contains(
                r#"    identifier="listening-recording" title="listening" xml:lang="id">
  <qti-stimulus-body>
    <audio src="../media/recording.wav" autoplay="autoplay"/>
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
      <dependency identifierref="recording"/>"#
            ) && manifest.contains(
                r#"      <file href="items/listening1-01.xml"/>
      <dependency identifierref="listening-recording"/>"#
            ) && files.contains_key("media/recording.wav"),
            "{manifest}"
        );
    }

    #[test]
    fn a_section_of_parallel_forms_draws_one_version_of_each_question_in_its_place() {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["parallelForms"] =
            serde_json::json!({ "count": 2, "demands": [] });
        let files = files(
            "toefl-itp",
            &FormatSheet::new(&format).expect("the sheet is read"),
        )
        .expect("the package is written");
        let test = String::from_utf8(files[TEST].clone()).expect("text");
        assert!(
            test.contains(
                r#"    <qti-assessment-section identifier="listening1" title="listening" visible="true">
      <qti-assessment-section identifier="listening1-01" title="listening" visible="false">
        <qti-selection select="1"/>
        <qti-assessment-item-ref identifier="listening1-01-1" href="items/listening1-01-1.xml"/>
        <qti-assessment-item-ref identifier="listening1-01-2" href="items/listening1-01-2.xml"/>
      </qti-assessment-section>
      <qti-assessment-section identifier="listening1-02" title="listening" visible="false">"#
            ),
            "{test}"
        );
        assert_eq!(test.matches("<qti-selection ").count(), 50, "{test}");
        // The versions of a question are of its kind and have its answer.
        let first = String::from_utf8(files["items/listening1-01-1.xml"].clone()).expect("text");
        let second = String::from_utf8(files["items/listening1-01-2.xml"].clone()).expect("text");
        assert_eq!(first.replace("listening1-01-1", "listening1-01-2"), second);
        assert!(!files.contains_key("items/listening1-01.xml"));
        assert_eq!(
            crate::compare::problems("test.xml", &FormatSheet::new(&format).expect("read"), &test),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_group_of_questions_refers_to_the_passage_or_recording_it_shares() {
        // programmes/coverage#Questions on one passage
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["sharing"] = serde_json::json!([
            { "questions": [40] },
            { "questions": [4], "shares": "recording" },
            { "questions": [6], "shares": "gappedPassage", "text": "en" },
        ]);
        format["parts"][1]["sections"][0]["sharing"] = serde_json::json!([
            { "questions": [20, 30], "shares": "passage", "length": 200, "paragraphs": 6, "text": "en" },
        ]);
        let sheet = FormatSheet::new(&format).expect("the sheet is read");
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
        assert!(
            gapped.contains("Every visitor (50) ____ a name"),
            "{gapped}"
        );
        assert!(
            text("items/listening1-50.xml").contains("rumpang (50)."),
            "the question names its blank"
        );
        let manifest = text("imsmanifest.xml");
        assert_eq!(
            manifest
                .matches(r#"<dependency identifierref="recording"/>"#)
                .count(),
            1,
            "the shared recording alone: {manifest}"
        );
    }
}
