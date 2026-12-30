//! The test templates: each the format sheet of a testing programme with
//! the test parts one candidate takes, written as the writer of the
//! reference simulations writes a test, without its questions.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;
use std::path::Path;
use std::{fs, mem};

use provatia_authoring::templates::{
    TemplateGroup, TemplateId, TemplatePart, TemplatePlace, TemplateSection, TemplateSummary,
    TemplateText, TestTemplate,
};
use provatia_authoring::{CohortScore, QuestionKind};
use provatia_conformance::read_json;
use provatia_qti::decimal;
use serde::Deserialize;
use serde_json::Value;

use crate::cited::{Cited, read};
use crate::format_sheet::{
    CandidateScore, CohortRule, FormatSheet, Interaction, Reported, Seconds, Section,
};
use crate::layout::Item;
use crate::matrix::{row, table};
use crate::package::{self, COHORT, SCALED};
use crate::sheets::Programme;
use crate::{PROGRAMMES, Result, estimates};

/// The names of the templates, in the directory of the testing programmes.
pub(crate) const TEMPLATES: &str = "templates.json";

/// The directory the templates are written to, from the repository root.
pub(crate) const WRITTEN: &str = "crates/provatia-authoring/src/templates/written";

/// The file of the page of instructions, in [`WRITTEN`].
const INSTRUCTIONS: &str = "instructions.xml";

/// The templates, with what the list says beside them.
#[derive(Debug)]
pub(crate) struct Templates {
    pub(crate) written: Vec<Template>,
    without: Vec<WithoutTemplate>,
    marks: Vec<String>,
}

impl Templates {
    /// Each template that serves candidates of the testing programme of the
    /// directory `programme`, with the test parts of the programme it has,
    /// in their order.
    pub(crate) fn serving(&self, programme: &str) -> Vec<(&Template, Vec<String>)> {
        let own = self.written.iter().filter(|of| of.programme == programme);
        let own = own.map(|template| {
            let parts = template.sheet.parts.iter();
            (
                template,
                parts.map(|part| part.identifier.clone()).collect(),
            )
        });
        let without = self.without.iter().filter(|of| of.programme == programme);
        let others = without.flat_map(|of| &of.served_by).filter_map(|served| {
            let named = |template: &&Template| template.stated.summary.id == served.template;
            let template = self.written.iter().find(named);
            template.map(|template| (template, served.parts.clone()))
        });
        own.chain(others).collect()
    }
}

/// A template, as the command writes it.
#[derive(Debug)]
pub(crate) struct Template {
    /// The directory of its testing programme.
    pub(crate) programme: String,
    /// What stands beside its document.
    pub(crate) stated: TestTemplate,
    /// The format sheet its document is written from.
    pub(crate) sheet: FormatSheet,
    pub(crate) document: String,
}

/// The templates that `programmes/templates.json`, below `root`, lists for
/// `programmes`.
pub(crate) fn templates(root: &Path, programmes: &[Programme]) -> Result<Templates> {
    written(&read_json(&root.join(TEMPLATES))?, programmes)
        .map_err(|error| format!("{PROGRAMMES}/{TEMPLATES}: {error}").into())
}

/// The templates that `list` lists for `programmes`.
pub(crate) fn written(list: &Value, programmes: &[Programme]) -> Result<Templates> {
    let List {
        marks,
        without_template,
        templates,
    } = read(list.clone())?;
    let of = |name: &str| {
        programmes
            .iter()
            .find(|programme| programme.name == name)
            .ok_or_else(|| format!("no testing programme {name}"))
    };
    for without in &without_template {
        of(&without.programme)?;
        for ServedBy { template, .. } in &without.served_by {
            if templates.iter().all(|listed| listed.id != *template) {
                return Err(format!("{}: no template {template}", without.programme).into());
            }
        }
    }
    let written = templates
        .into_iter()
        .map(|listed| {
            let id = listed.id.clone();
            of(&listed.programme)
                .map_err(Into::into)
                .and_then(|programme| template(listed, &programme.sheet))
                .map_err(|error| format!("{id}: {error}").into())
        })
        .collect::<Result<_>>()?;
    Ok(Templates {
        written,
        without: without_template,
        marks,
    })
}

/// What `programmes/templates.json` holds.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct List {
    /// The names that no text of a template holds.
    marks: Vec<String>,
    /// The testing programmes that have no template of their own.
    without_template: Vec<WithoutTemplate>,
    /// The templates, in the order they are offered.
    templates: Vec<Listed>,
}

/// A testing programme that has no template of its own.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WithoutTemplate {
    /// Its directory.
    programme: String,
    /// The templates of other testing programmes that serve its candidates.
    served_by: Vec<ServedBy>,
    reason: String,
}

/// A template that serves the candidates of another testing programme.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ServedBy {
    /// Its identifier.
    template: TemplateId,
    /// The test parts of that testing programme for which its own stand, in
    /// their order.
    parts: Vec<String>,
}

/// A template of the list.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Listed {
    /// The directory of its testing programme.
    programme: String,
    id: TemplateId,
    group: TemplateGroup,
    name: TemplateText,
    description: TemplateText,
    search_words: Vec<String>,
    /// The test parts it keeps, where a candidate chooses among those of the
    /// testing programme; otherwise it keeps each that no candidate chooses.
    parts: Option<Vec<String>>,
}

/// The template `listed` of the testing programme whose format sheet is
/// `whole`.
fn template(listed: Listed, whole: &FormatSheet) -> Result<Template> {
    let mut sheet = kept(whole, listed.parts.as_deref())?;
    listed.name.en.clone_into(&mut sheet.programme);
    let parts = sheet
        .parts
        .iter()
        .map(|part| {
            Ok(TemplatePart {
                title: part.title.clone(),
                time_limit_seconds: seconds(part.time_limit.as_ref()),
                sections: part.sections.iter().map(section).collect::<Result<_>>()?,
            })
        })
        .collect::<Result<_>>()?;
    let cohort_scores: Vec<CohortScore> = match package::cohort_scores(&sheet)? {
        Some(scores) => serde_json::from_str(&scores)?,
        None => Vec::new(),
    };
    let stated = TestTemplate {
        time_limit_seconds: seconds(sheet.time_limit.as_ref()),
        parts,
        estimated_scores: sheet
            .reported
            .iter()
            .flat_map(|reported| reported.read())
            .filter(|read| estimates::is_named(&read.label))
            .map(|read| read.label.clone())
            .collect(),
        cohort_scores,
        summary: TemplateSummary {
            id: listed.id,
            group: listed.group,
            name: listed.name,
            description: listed.description,
            search_words: listed.search_words,
        },
    };
    for section in sheet.parts.iter_mut().flat_map(|part| &mut part.sections) {
        if !has_places(section) {
            section.questions.count = 0;
            section.sharing.clear();
            for kind in &mut section.question_kinds {
                kind.count = None;
            }
        }
    }
    Ok(Template {
        programme: listed.programme,
        document: package::test(stated.summary.id.as_str(), &sheet)?,
        stated,
        sheet,
    })
}

/// The seconds of a time limit.
fn seconds(limit: Option<&Cited<Seconds>>) -> Option<u32> {
    limit.map(|limit| limit.seconds.get())
}

/// The format sheet `whole` with the test `parts` named, or with each that
/// no candidate chooses where none is: without the sections that neither
/// count nor hold instructions, and the time of their questions, the versions
/// of a question, and the times that its recording sets, what a candidate is
/// told of the real test, and what they must answer to have a score, with one
/// score for a response that has several traits, with the scores of the
/// sections kept alone, each named an estimate only where a value kept is one,
/// and with the cohort scores that candidates read, which need no parameters
/// of an item, since an author's questions carry none. Such a score then says
/// where a candidate stands among the others, so it has no level, and its
/// points stand beside it.
pub(crate) fn kept(whole: &FormatSheet, parts: Option<&[String]>) -> Result<FormatSheet> {
    let mut sheet = whole.clone();
    sheet.join_traits();
    sheet.leave_out_recording_times();
    leave_out_uncounted_time(&mut sheet)?;
    sheet.needs_answers = None;
    let known = |named: &&String| sheet.parts.iter().any(|part| part.identifier == **named);
    if let Some(unknown) = parts.into_iter().flatten().find(|named| !known(named)) {
        return Err(format!("no part {unknown}").into());
    }
    let mut left_out = scored(&sheet);
    sheet.parts.retain(|part| match parts {
        Some(parts) => parts.contains(&part.identifier),
        None => part.chosen.is_none(),
    });
    let chosen = sheet.parts.iter().filter(|part| part.chosen.is_some());
    let chosen: BTreeSet<String> = chosen.map(|part| part.identifier.clone()).collect();
    for part in &mut sheet.parts {
        part.chosen = None;
        part.sections.retain(is_kept);
        for section in &mut part.sections {
            section.parallel_forms = None;
            section.told.clear();
        }
    }
    sheet.parts.retain(|part| !part.sections.is_empty());
    let sections: BTreeSet<String> = sheet
        .sections()
        .map(|section| section.identifier.clone())
        .collect();
    sheet
        .scores
        .retain(|score| score.sections.iter().all(|of| sections.contains(of)));
    for kept in scored(&sheet) {
        left_out.remove(&kept);
    }
    let points = sections_points(&sheet)?;
    let are_kept = |choices: BTreeSet<&str>| choices.into_iter().eq(&chosen);
    sheet.total = sheet.total.and_then(|mut total| {
        if let Some(forms) = &mut total.of {
            keep_form(forms, |form| are_kept(whole.choices(form)));
            // The writer refuses a form of which only some are kept.
            forms.retain(|form| !form.iter().all(|score| left_out.contains(score)));
            return (!forms.is_empty()).then_some(total);
        }
        total.maximum = Some(points);
        Some(total)
    });
    if sheet.total.is_none() {
        left_out.insert("SCORE".to_owned());
    }
    let gives = |outcome: &str| {
        let score = whole.level(outcome).map_or(outcome, |(_, of)| of);
        let score = [SCALED, COHORT]
            .iter()
            .find_map(|suffix| score.strip_suffix(suffix))
            .unwrap_or(score);
        !left_out.contains(score)
    };
    for levels in &mut sheet.levels {
        levels
            .of
            .retain(|score| gives(score) && !is_ability(whole, score));
    }
    sheet.levels.retain(|levels| !levels.of.is_empty());
    for reported in &mut sheet.reported {
        if let Reported::Read { read, .. } = &mut **reported {
            read.retain(|read| gives(&read.outcome) && !is_level_of_ability(whole, &read.outcome));
            let shown = mem::take(read).into_iter();
            *read = shown.flat_map(|read| with_points(whole, read)).collect();
        }
    }
    if let Some(stages) = sheet.stages.as_deref_mut() {
        let forms = &mut stages.percents;
        keep_form(forms, |form| are_kept(whole.choices(form.keys())));
        let is_weighed = |score: &String| forms.iter().any(|form| form.contains_key(score));
        stages.given.retain(|given| is_weighed(&given.identifier));
    }
    let mut read = sheet.reported.iter().flat_map(|reported| reported.read());
    let reads_cohort = read.any(|read| {
        let score = whole.level(&read.outcome).map(|(_, of)| of);
        score.unwrap_or(&read.outcome).ends_with(COHORT)
    });
    sheet.cohort_score = sheet.cohort_score.filter(|_| reads_cohort);
    if let Some(cohort) = &mut sheet.cohort_score {
        cohort.method.method = CohortRule::Standardised;
        cohort.scale = None;
    }
    name_estimates_alone(&mut sheet);
    Ok(sheet)
}

/// Takes the words for an estimate from the label of each score of `sheet`
/// that is none.
fn name_estimates_alone(sheet: &mut FormatSheet) {
    let mut reported = mem::take(&mut sheet.reported);
    for reported in &mut reported {
        if let Reported::Read { read, .. } = &mut **reported {
            for read in read {
                if !estimates::is_estimated(sheet, &read.outcome) {
                    read.label = estimates::without_estimate(&read.label).to_owned();
                }
            }
        }
    }
    sheet.reported = reported;
}

/// Leaves out of the time of each test part of `sheet` the share that its
/// questions which do not count have of all its questions.
pub(crate) fn leave_out_uncounted_time(sheet: &mut FormatSheet) -> Result<()> {
    for part in &mut sheet.parts {
        let questions = |sections: &mut dyn Iterator<Item = &Section>| -> Result<u32> {
            let number: usize = sections.map(Section::numbered_questions).sum();
            Ok(number.try_into()?)
        };
        let all = questions(&mut part.sections.iter())?;
        let counted = questions(&mut part.sections.iter().filter(|of| of.counted()))?;
        if let Some(limit) = &mut part.time_limit
            && let Some(seconds) = NonZeroU32::new(limit.seconds.get() * counted / all.max(1))
        {
            limit.seconds = seconds;
        }
    }
    Ok(())
}

/// Whether the score `outcome` of `sheet` is placed from an ability.
fn is_ability(sheet: &FormatSheet, outcome: &str) -> bool {
    let score = sheet.cohort_score.as_ref();
    score.is_some_and(|score| score.method.method == CohortRule::Irt2pl)
        && outcome.ends_with(COHORT)
}

/// Whether `outcome` is the level of a score of `sheet` that is placed from
/// an ability.
pub(crate) fn is_level_of_ability(sheet: &FormatSheet, outcome: &str) -> bool {
    let level = sheet.level(outcome);
    level.is_some_and(|(_, score)| is_ability(sheet, score))
}

/// The score `read`, and after it, where `sheet` places it from an ability,
/// the points that it is of.
fn with_points(sheet: &FormatSheet, read: CandidateScore) -> Vec<CandidateScore> {
    let of = is_ability(sheet, &read.outcome).then(|| read.outcome.strip_suffix(COHORT));
    let points = of.flatten().map(|of| CandidateScore {
        outcome: of.to_owned(),
        label: format!(
            "{}, poin (points)",
            estimates::without_estimate(&read.label)
        ),
    });
    [read].into_iter().chain(points).collect()
}

/// Leaves of `forms`, one for each choice of parts, the one that `is_own`, if
/// there is such a one.
fn keep_form<T>(forms: &mut Vec<T>, is_own: impl Fn(&T) -> bool) {
    if let Some(place) = forms.iter().position(is_own) {
        *forms = vec![forms.swap_remove(place)];
    }
}

/// Whether a template holds `section`: one that counts, or a page of
/// instructions.
fn is_kept(section: &Section) -> bool {
    section.counted() || section.is_instructions()
}

/// The identifiers of the sections of `sheet` and of its scores of several.
fn scored(sheet: &FormatSheet) -> BTreeSet<String> {
    sheet
        .sections()
        .map(|section| &section.identifier)
        .chain(sheet.scores.iter().map(|score| &score.identifier))
        .cloned()
        .collect()
}

/// The points that the sections of `sheet` give together.
fn sections_points(sheet: &FormatSheet) -> Result<f64> {
    let points: Result<Vec<f64>> = sheet.sections().map(Section::most).collect();
    Ok(decimal::sum(&points?))
}

/// What an author reads of `section`.
fn section(section: &Section) -> Result<TemplateSection> {
    let mut question_kinds = Vec::new();
    for kind in &section.question_kinds {
        if let Some(kind) = question_kind(kind.interaction)
            && !question_kinds.contains(&kind)
        {
            question_kinds.push(kind);
        }
    }
    Ok(TemplateSection {
        qti_identifier: section.identifier.clone(),
        title: section.title.clone(),
        time_limit_seconds: seconds(section.time_limit.as_ref()),
        question_count: u32::try_from(section.numbered_questions())?,
        question_kinds,
        points: section.most()?,
        answer_points: section.scoring.answer_points(),
        places: if has_places(section) {
            places(section)?
        } else {
            Vec::new()
        },
    })
}

/// Whether each question of `section` has marks or a time of its own.
fn has_places(section: &Section) -> bool {
    section.question_marks.is_some() || section.question_time_limit.is_some()
}

/// The places of the items of `section`, in order.
fn places(section: &Section) -> Result<Vec<TemplatePlace>> {
    let place = |item: Item<'_>| {
        let (points, weight) = section.most_of(item)?;
        Ok(TemplatePlace {
            points,
            weight,
            time_limit_seconds: section.limit_of(&item),
        })
    };
    section.items()?.into_iter().map(place).collect()
}

/// The kind under which the item bank lists a question answered by
/// `interaction`. A page of instructions has no kind, as it is no question.
fn question_kind(interaction: Interaction) -> Option<QuestionKind> {
    let kind = match interaction {
        Interaction::Choice | Interaction::MultipleChoice => QuestionKind::Choice,
        Interaction::Match | Interaction::Matching => QuestionKind::Statements,
        Interaction::MatchingGaps
        | Interaction::BuildSentence
        | Interaction::DropDowns
        | Interaction::WordBank => QuestionKind::Gaps,
        Interaction::TextEntry
        | Interaction::CompleteText
        | Interaction::CompleteWords
        | Interaction::TypedWords => QuestionKind::Typed,
        Interaction::WrongPart | Interaction::WrongWords => QuestionKind::Words,
        Interaction::ExtendedText | Interaction::Dictation => QuestionKind::Essay,
        Interaction::SpokenAnswer => QuestionKind::Spoken,
        Interaction::Order => QuestionKind::Other,
        Interaction::Instructions => return None,
    };
    Some(kind)
}

/// The files of `templates`, by their paths in [`WRITTEN`]: the document of
/// each, what stands beside the documents, the page of instructions that
/// they hold, and the module that takes all of it into the assessment
/// platform.
pub(crate) fn files(templates: &[Template]) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut files = BTreeMap::new();
    let mut module = vec![
        "//! The templates, which `provatia-programmes write` writes.".to_owned(),
        String::new(),
        "/// What stands beside the documents.".to_owned(),
        r#"pub(super) const TEMPLATES: &str = include_str!("templates.json");"#.to_owned(),
        String::new(),
        "/// The QTI document of each template, by its identifier.".to_owned(),
        "#[rustfmt::skip]".to_owned(),
        "pub(super) const DOCUMENTS: &[(&str, &str)] = &[".to_owned(),
    ];
    for template in templates {
        let id = &template.stated.summary.id;
        let document = template.document.clone().into_bytes();
        if files.insert(document_file(id), document).is_some() {
            return Err(format!("{PROGRAMMES}/{TEMPLATES}: two templates {id}").into());
        }
        module.push(format!(r#"    ("{id}", include_str!("{id}.xml")),"#));
    }
    module.push("];".to_owned());
    let (identifier, page) = package::instructions_page();
    module.extend([
        String::new(),
        "/// The page of instructions that a section of 0 questions holds, by its QTI".to_owned(),
        "/// identifier, which another text gives another.".to_owned(),
        "pub const INSTRUCTIONS: (&str, &str) = (".to_owned(),
        format!(r#"    "{identifier}","#),
        format!(r#"    include_str!("{INSTRUCTIONS}"),"#),
        ");".to_owned(),
        String::new(),
    ]);
    files.insert(INSTRUCTIONS.to_owned(), page.into_bytes());
    files.insert("mod.rs".to_owned(), module.join("\n").into_bytes());
    let stated: Vec<&TestTemplate> = templates.iter().map(|template| &template.stated).collect();
    let stated = serde_json::to_string_pretty(&stated)? + "\n";
    files.insert(TEMPLATES.to_owned(), stated.into_bytes());
    Ok(files)
}

/// The file of the document of the template `id`.
fn document_file(id: &TemplateId) -> String {
    format!("{id}.xml")
}

/// Each way the files of `directory` depart from what the command writes of
/// `templates`; each mark that a text of a template holds; and what of
/// `programmes` no template serves.
pub(crate) fn problems(
    directory: &Path,
    programmes: &[Programme],
    templates: &Templates,
) -> Result<Vec<String>> {
    let mut problems = differences(directory, &files(&templates.written)?)?;
    for template in &templates.written {
        problems.extend(marked(template, &templates.marks));
    }
    problems.extend(unserved(programmes, templates));
    Ok(problems)
}

/// Each file of `directory`, shown as [`WRITTEN`], that the command does not
/// write, writes otherwise, or writes and the directory lacks: `files` is what
/// it writes.
fn differences(directory: &Path, files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<String>> {
    let mut held = BTreeSet::new();
    for entry in fs::read_dir(directory)? {
        held.insert(entry?.file_name().to_string_lossy().into_owned());
    }
    let mut problems = Vec::new();
    for name in held.iter().chain(files.keys()).collect::<BTreeSet<_>>() {
        let problem = match files.get(name) {
            None => "`write` does not write it",
            Some(_) if !held.contains(name) => "`write` writes it, and the directory lacks it",
            Some(file) if fs::read(directory.join(name))? != *file => "`write` writes it otherwise",
            Some(_) => continue,
        };
        problems.push(format!("{WRITTEN}/{name}: {problem}"));
    }
    Ok(problems)
}

/// Each text of `template` that holds one of `marks`, whole words apart from
/// their case: what it is found and chosen by, and each title and label that
/// a candidate reads in its test.
fn marked(template: &Template, marks: &[String]) -> Vec<String> {
    let summary = &template.stated.summary;
    let sheet = &template.sheet;
    let texts = [
        summary.id.as_str(),
        &summary.name.en,
        &summary.name.id,
        &summary.description.en,
        &summary.description.id,
    ];
    let titles = sheet.parts.iter().map(|part| &part.title);
    let titles = titles.chain(sheet.sections().map(|section| &section.title));
    let labels = sheet.reported.iter().flat_map(|reported| reported.read());
    let read = titles.chain(labels.map(|read| &read.label));
    let read = read.chain(&summary.search_words).map(String::as_str);
    let texts: BTreeSet<&str> = texts.into_iter().chain(read).collect();
    texts
        .into_iter()
        .flat_map(|text| {
            let held = words(text);
            let held = move |mark: &&String| {
                let mark = words(mark);
                held.windows(mark.len()).any(|words| *words == *mark)
            };
            marks.iter().filter(held).map(move |mark| {
                format!(
                    "{PROGRAMMES}/{TEMPLATES}: {}: the mark {mark} stands in \"{text}\"",
                    summary.id
                )
            })
        })
        .collect()
}

/// The words of `text`, in lower case.
fn words(text: &str) -> Vec<String> {
    text.split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Each of `programmes` for which the list has neither a template nor a
/// reason, and each test part with a section that counts which none of the
/// templates that serve its testing programme keeps.
fn unserved(programmes: &[Programme], templates: &Templates) -> Vec<String> {
    let mut problems = Vec::new();
    for Programme { name, sheet, .. } in programmes {
        let serving = templates.serving(name);
        if serving.is_empty() {
            if templates.without.iter().all(|of| of.programme != *name) {
                problems.push(format!(
                    "{PROGRAMMES}/{TEMPLATES}: {name} has neither a template nor a reason for none"
                ));
            }
            continue;
        }
        let kept: BTreeSet<String> = serving.into_iter().flat_map(|(_, parts)| parts).collect();
        for part in &sheet.parts {
            if part.sections.iter().any(Section::counted) && !kept.contains(&part.identifier) {
                problems.push(format!(
                    "{PROGRAMMES}/{TEMPLATES}: no template keeps the part {} of {name}",
                    part.identifier
                ));
            }
        }
    }
    problems
}

/// Whether the total of `sheet` is of every section that counts, of the test
/// parts that a candidate chose among them.
pub(crate) fn total_of_choices(sheet: &FormatSheet) -> bool {
    let of_every_section = sheet.total.as_ref().is_some_and(|total| total.of.is_none());
    of_every_section && sheet.parts.iter().any(|part| part.chosen.is_some())
}

/// Whether the test of `sheet` has the elements or the attributes `name` for
/// something that the templates leave out.
pub(crate) fn is_left_out(sheet: &FormatSheet, name: &str) -> bool {
    let mut having = LEFT_OUT.iter().filter(|left_out| (left_out.of)(sheet));
    having.any(|left_out| left_out.names.contains(&name))
}

/// The section of the coverage matrix on what `templates` leave out of
/// `programmes`.
pub(crate) fn section_of_matrix(programmes: &[Programme], templates: &Templates) -> Vec<String> {
    let mut rows = Vec::new();
    let mut served = Vec::new();
    for programme in programmes {
        let mut without = templates.without.iter();
        match without.find(|of| of.programme == programme.name) {
            Some(without) => rows.push(row(&[
                "The whole test".to_owned(),
                programme.title().to_owned(),
                without.reason.clone(),
            ])),
            None => served.push(programme),
        }
    }
    for LeftOut { what, why, of, .. } in LEFT_OUT {
        let having = served.iter().filter(|programme| of(&programme.sheet));
        let titles: Vec<&str> = having.map(|programme| programme.title()).collect();
        if !titles.is_empty() {
            rows.push(row(&[what.to_owned(), titles.join(", "), why.to_owned()]));
        }
    }
    table(
        "Left out of the templates",
        "| Left out | Testing programmes | Why |",
        rows,
        "The templates leave nothing out.",
    )
}

/// Something that a template leaves out of its format sheet.
struct LeftOut {
    what: &'static str,
    why: &'static str,
    /// Whether a format sheet has it.
    of: fn(&FormatSheet) -> bool,
    /// The elements and the attributes that a test has for it alone.
    names: &'static [&'static str],
}

/// The elements of what a candidate reads above the questions of a section.
const DIRECTIONS: &[&str] = &["p", "qti-content-body", "qti-rubric-block"];

/// What the templates leave out.
const LEFT_OUT: [LeftOut; 9] = [
    LeftOut {
        what: "Sections that count for nothing, such as practice and surveys",
        why: "An author fills what gives points.",
        of: |sheet| !sheet.sections().all(is_kept),
        names: DIRECTIONS,
    },
    LeftOut {
        what: "What a candidate is told of the real test",
        why: "It is a rule of the owner's test, and none of an author's.",
        of: |sheet| sheet.sections().any(|section| !section.told.is_empty()),
        names: DIRECTIONS,
    },
    LeftOut {
        what: "The choice of parts",
        why: "A template is whole for one candidate, and each choice has its own.",
        of: |sheet| sheet.parts.iter().any(|part| part.chosen.is_some()),
        names: &[
            "qti-and",
            "qti-base-value",
            "qti-context-declaration",
            "qti-is-null",
            "qti-member",
            "qti-not",
            "qti-null",
            "qti-or",
            "qti-outcome-condition",
            "qti-outcome-else",
            "qti-outcome-else-if",
            "qti-outcome-if",
            "qti-pre-condition",
        ],
    },
    LeftOut {
        what: "The total of every part that a candidate takes",
        why: "The total of a template is of its own parts.",
        of: total_of_choices,
        names: &[],
    },
    LeftOut {
        what: "The versions of a question, of which each candidate meets one",
        why: "An author writes a question for every candidate of the test.",
        of: |sheet| {
            sheet
                .sections()
                .any(|section| section.parallel_forms.is_some())
        },
        names: &["qti-selection"],
    },
    LeftOut {
        what: "The times of a question that its recording sets",
        why: "An author's recordings have lengths of their own, and the time of the test part stays.",
        of: |sheet| sheet.sections().any(Section::has_recording_times),
        names: &["min-time"],
    },
    LeftOut {
        what: "That a candidate without an answer has no score",
        why: "It is asked of the answers to each question, and an author has yet to write these.",
        of: |sheet| sheet.needs_answers.is_some(),
        names: &[
            "qti-and",
            "qti-is-null",
            "qti-null",
            "qti-or",
            "qti-outcome-condition",
            "qti-outcome-if",
        ],
    },
    LeftOut {
        what: "A score for each trait of a response",
        why: "A question of the editor has one score, which its marker gives for the traits together.",
        of: |sheet| {
            let mut sections = sheet.sections();
            sections.any(|section| !section.scoring.traits().is_empty())
        },
        names: &[
            "qti-and",
            "qti-base-value",
            "qti-gt",
            "qti-outcome-condition",
            "qti-outcome-if",
            "weight-identifier",
        ],
    },
    LeftOut {
        what: "A score computed from abilities, and its level",
        why: "An author's question has no parameters of item response theory. A score that candidates read is standardised over the cohort, says where one stands among the others and not what they can do, and has the points beside it.",
        of: |sheet| is_ability(sheet, COHORT),
        names: &[
            "external-scored",
            "normal-minimum",
            "qti-interpolation-table",
            "qti-interpolation-table-entry",
            "qti-lookup-outcome-value",
            "qti-variable",
        ],
    },
];

#[cfg(test)]
mod tests {
    use std::thread;

    use provatia_authoring::templates::AnswerPoints;
    use provatia_conformance::assert_scores_are_read_as_run;
    use provatia_qti::AssessmentItem;
    use serde_json::json;

    use super::*;
    use crate::test_material::{add_instructions, cited, estimated, programme, template_list};

    /// The one template of the testing programme of `format` that keeps the
    /// test parts no candidate chooses.
    fn whole(format: &Value) -> Template {
        let mut sheets = programme();
        sheets.format = format.clone();
        let programmes = [sheets.read()];
        let mut templates = written(&template_list(&[Value::Null]), &programmes).expect("written");
        templates.written.remove(0)
    }

    #[test]
    fn a_programme_whose_parts_are_chosen_has_a_template_of_each_choice_that_asks_for_none() {
        // programmes/coverage#Chosen parts
        let mut programme = programme();
        for part in programme.format["parts"].as_array_mut().expect("the parts") {
            part["chosen"] = cited(json!({}));
        }
        let listed = template_list(&[json!(["listening"]), json!(["reading"])]);
        let templates = written(&listed, &[programme.read()])
            .expect("written")
            .written;
        let held: Vec<Vec<&str>> = templates
            .iter()
            .map(|template| {
                assert!(!template.document.contains("qti-pre-condition"));
                assert!(!template.document.contains(package::CHOSEN));
                let parts = template.stated.parts.iter();
                parts.map(|part| part.title.as_str()).collect()
            })
            .collect();
        assert_eq!(held, [["listening"], ["reading"]]);
        assert!(
            templates[0].document.contains(
                r#"identifier="SCORE" view="candidate" interpretation="Total" cardinality="single" base-type="float" normal-maximum="50""#
            ),
            "the total is of the part kept: {}",
            templates[0].document
        );
    }

    #[test]
    fn a_template_gives_the_total_of_the_parts_that_it_keeps() {
        // programmes/coverage#Total of the parts kept
        let mut programme = programme();
        programme.format["parts"][1]["chosen"] = cited(json!({}));
        programme.format["total"]["of"] = json!([["listening1"], ["listening1", "reading1"]]);
        let listed = template_list(&[Value::Null, json!(["listening", "reading"])]);
        let templates = written(&listed, &[programme.read()]).expect("written");
        let totals = templates.written.iter().map(|template| {
            let document = &template.document;
            let (_, rule) = document
                .rsplit_once(r#"<qti-set-outcome-value identifier="SCORE">"#)
                .expect("the total");
            ["listening1", "reading1"]
                .map(|score| rule.contains(&format!(r#"<qti-variable identifier="{score}"/>"#)))
        });
        assert_eq!(totals.collect::<Vec<_>>(), [[true, false], [true, true]]);
    }

    #[test]
    fn a_score_is_an_estimate_in_the_templates_that_hold_the_placeholder() {
        // platform/test-templates#Estimate of a part left out
        let mut programme = programme();
        let format = &mut programme.format;
        format["parts"][1]["chosen"] = cited(json!({}));
        let maximum = format["parts"][1]["sections"][0]["maximum"].take();
        let points = maximum["points"].clone();
        format["parts"][1]["sections"][0]["maximum"] = estimated(json!({ "points": points }));
        format["total"]["of"] = json!([["listening1"], ["listening1", "reading1"]]);
        let label = "Total (with Reading: perkiraan simulasi, simulation estimate)";
        format["reported"][0]["read"] = json!([{ "outcome": "SCORE", "label": label }]);
        let listed = template_list(&[Value::Null, json!(["listening", "reading"])]);
        let templates = written(&listed, &[programme.read()]).expect("written");
        let [without, with] = &templates.written[..] else {
            panic!("two templates");
        };
        assert_eq!(without.stated.estimated_scores, Vec::<String>::new());
        assert_eq!(with.stated.estimated_scores, [label]);
        for (template, label) in [(without, "Total"), (with, label)] {
            let named = format!(r#"interpretation="{label}""#);
            assert!(template.document.contains(&named), "{}", template.document);
        }
    }

    #[test]
    fn a_template_names_no_estimate_of_what_its_author_sets() {
        // programmes/coverage#Estimate in a template
        let mut programme = programme();
        add_instructions(&mut programme.format);
        let part = &mut programme.format["parts"][2];
        part["timeLimit"] = estimated(json!({ "seconds": 2400 }));
        let section = &mut part["sections"][0];
        section["questions"] = estimated(json!({ "count": 50 }));
        section["scoring"] = estimated(json!({ "correct": 1, "incorrect": 0, "unanswered": 0 }));
        let listed = template_list(&[Value::Null]);
        let templates = written(&listed, &[programme.read()]).expect("written");
        let read = templates.written[0].document.lines().map(str::trim);
        let read = read.filter(|line| line.starts_with(r#"<p xml:lang="en">"#));
        assert_eq!(
            read.collect::<Vec<_>>(),
            [
                r#"<p xml:lang="en">Next: reading, 40 minutes (an estimate). In that part you can go back to an earlier question.</p>"#,
                r#"<p xml:lang="en">The owner of the real test does not state precisely the time of this part. This test uses estimates.</p>"#,
            ]
        );
    }

    #[test]
    fn a_template_that_differs_from_its_sheet_is_named() {
        // programmes/coverage#Template that differs from its sheet
        let scratch = tempfile::tempdir().expect("a directory");
        let mut sheets = programme();
        sheets.format["parts"][0]["timeLimit"]["seconds"] = json!(2400);
        let programmes = [sheets.read()];
        let templates = written(&template_list(&[Value::Null]), &programmes).expect("written");
        let mut held = files(&templates.written).expect("the files");
        let document = templates.written[0]
            .document
            .replace(r#""2400""#, r#""2100""#);
        held.insert("template-0.xml".to_owned(), document.into_bytes());
        held.insert("template-1.xml".to_owned(), Vec::new());
        held.remove(INSTRUCTIONS);
        package::write(scratch.path(), &held).expect("the templates are written");
        assert_eq!(
            problems(scratch.path(), &programmes, &templates).expect("the templates are read"),
            [
                format!("{WRITTEN}/{INSTRUCTIONS}: `write` writes it, and the directory lacks it"),
                format!("{WRITTEN}/template-0.xml: `write` writes it otherwise"),
                format!("{WRITTEN}/template-1.xml: `write` does not write it"),
            ]
        );
    }

    /// The problems of `list` and `programmes`, with the templates written as
    /// the command writes them.
    fn problems_of(list: &Value, programmes: &[Programme]) -> Vec<String> {
        let scratch = tempfile::tempdir().expect("a directory");
        let templates = written(list, programmes).expect("written");
        let files = files(&templates.written).expect("the files");
        package::write(scratch.path(), &files).expect("the templates are written");
        problems(scratch.path(), programmes, &templates).expect("the templates are read")
    }

    #[test]
    fn a_programme_that_no_template_serves_has_a_reason_which_the_matrix_gives() {
        // programmes/coverage#Programme without a template
        let mut listed = template_list(&[]);
        assert_eq!(
            problems_of(&listed, &[programme().read()]),
            ["programmes/templates.json: toefl-itp has neither a template nor a reason for none"]
        );
        listed["withoutTemplate"] =
            json!([{ "programme": "toefl-itp", "servedBy": [], "reason": "It is a sample." }]);
        assert_eq!(
            problems_of(&listed, &[programme().read()]),
            Vec::<String>::new()
        );
        let templates = written(&listed, &[programme().read()]).expect("written");
        let matrix = section_of_matrix(&[programme().read()], &templates);
        assert_eq!(
            matrix.last().expect("a row"),
            "| The whole test | TOEFL ITP | It is a sample. |"
        );
        listed["withoutTemplate"][0]["servedBy"] =
            json!([{ "template": "template-0", "parts": ["listening"] }]);
        let error = written(&listed, &[programme().read()]).expect_err("no such template");
        assert_eq!(error.to_string(), "toefl-itp: no template template-0");
    }

    #[test]
    fn a_part_that_no_template_keeps_is_named() {
        let mut programme = programme();
        programme.format["parts"][1]["chosen"] = cited(json!({}));
        let programmes = [programme.read()];
        assert_eq!(
            problems_of(&template_list(&[Value::Null]), &programmes),
            ["programmes/templates.json: no template keeps the part reading of toefl-itp"]
        );
        let both = template_list(&[Value::Null, json!(["reading"])]);
        assert_eq!(problems_of(&both, &programmes), Vec::<String>::new());
    }

    #[test]
    fn two_templates_of_one_identifier_are_refused() {
        let mut listed = template_list(&[Value::Null, Value::Null]);
        listed["templates"][1]["id"] = listed["templates"][0]["id"].clone();
        let templates = written(&listed, &[programme().read()]).expect("written");
        let refused = files(&templates.written).expect_err("one file for two");
        assert_eq!(
            refused.to_string(),
            "programmes/templates.json: two templates template-0"
        );
    }

    #[test]
    fn a_mark_in_a_text_of_a_template_is_named_with_the_template() {
        // platform/test-templates#Mark in a description
        let mut listed = template_list(&[Value::Null]);
        listed["marks"] = json!(["TOEFL", "General Training"]);
        listed["templates"][0]["description"]["en"] = json!("Two parts, as in the toefl-itp");
        listed["templates"][0]["searchWords"] = json!(["toeflike", "general", "training"]);
        assert_eq!(
            problems_of(&listed, &[programme().read()]),
            [
                r#"programmes/templates.json: template-0: the mark TOEFL stands in "Two parts, as in the toefl-itp""#
            ]
        );
        for (member, text) in [
            ("/id", "general-training"),
            ("/name/en", "General training"),
            ("/name/id", "GENERAL TRAINING"),
            ("/description/id", "Untuk General Training."),
            ("/searchWords", "general training"),
        ] {
            let mut listed = template_list(&[Value::Null]);
            listed["marks"] = json!(["General Training"]);
            let held = &mut listed["templates"][0];
            *held.pointer_mut(member).expect("the member") = if member == "/searchWords" {
                json!([text])
            } else {
                json!(text)
            };
            let problems = problems_of(&listed, &[programme().read()]);
            assert_eq!(problems.len(), 1, "{member}: {problems:?}");
            assert!(problems[0].ends_with(&format!("stands in \"{text}\"")));
        }
    }

    #[test]
    fn a_mark_in_what_a_candidate_reads_of_the_test_is_named_with_the_template() {
        // platform/test-templates#Mark in a title of the test
        for (member, text) in [
            ("/parts/0/title", "Listening of TOEFL"),
            ("/parts/1/sections/0/title", "TOEFL Reading"),
            ("/reported/0/read/0/label", "TOEFL, total"),
        ] {
            let mut programme = programme();
            *programme.format.pointer_mut(member).expect("the member") = json!(text);
            assert_eq!(
                problems_of(&template_list(&[Value::Null]), &[programme.read()]),
                [format!(
                    "programmes/templates.json: template-0: the mark TOEFL stands in \"{text}\""
                )]
            );
        }
    }

    #[test]
    fn the_matrix_names_what_the_templates_leave_out() {
        // programmes/coverage#Part that a template leaves out
        let mut programme = programme();
        let mut practice = programme.format["parts"][0].clone();
        practice["sections"][0]["scoring"] = cited(json!({ "counted": false }));
        let parts = programme.format["parts"].as_array_mut().expect("the parts");
        parts.push(practice);
        parts[0]["sections"][0]["parallelForms"] = cited(json!({ "count": 2 }));
        parts[0]["sections"][0]["questionTimeLimit"] =
            cited(json!({ "seconds": 20, "afterRecording": true }));
        parts[0]["sections"][0]["told"] = cited(json!([{ "id": "Aturan.", "en": "A rule." }]));
        parts[1]["chosen"] = cited(json!({}));
        parts[1]["sections"][0]["scoring"] =
            cited(json!({ "traits": [{ "outcome": "CONTENT", "maximum": 1 }] }));
        programme.format["cohortScore"] = json!({
            "method": estimated(json!({ "method": "irt_2pl" })),
            "placement": cited(json!({ "mean": 500, "standardDeviation": 100 })),
        });
        programme.format["needsAnswers"] = cited(json!({ "parts": [["listening"]] }));
        let programmes = [programme.read()];
        let templates = Templates {
            written: Vec::new(),
            without: Vec::new(),
            marks: Vec::new(),
        };
        let left_out = |programmes: &[Programme]| -> Vec<String> {
            let lines = section_of_matrix(programmes, &templates);
            let rows = lines
                .into_iter()
                .filter(|line| line.contains("| TOEFL ITP |"));
            rows.collect()
        };
        let rows = left_out(&programmes);
        assert_eq!(rows.len(), LEFT_OUT.len());
        assert_eq!(
            rows[0],
            "| Sections that count for nothing, such as practice and surveys | TOEFL ITP | An author fills what gives points. |"
        );
        assert_eq!(left_out(&[self::programme().read()]), Vec::<String>::new());
    }

    /// platform/test-templates#Attitude asked with one right option
    /// platform/test-templates#Wrong answer that costs nothing
    #[test]
    fn what_a_section_says_an_answer_gives_is_what_the_items_of_its_simulation_score() {
        let root = &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../programmes");
        let programmes = Programme::discover(root).expect("the testing programmes");
        thread::scope(|scope| {
            for programme in &programmes {
                scope.spawn(|| each_answer_scores_as_its_section_says(programme));
            }
        });
    }

    /// Checks every item of `programme` that processing scores.
    fn each_answer_scores_as_its_section_says(Programme { name, sheet, .. }: &Programme) {
        let files = package::files(name, sheet).expect("the simulation");
        for section in sheet.sections() {
            let asks = section.scoring.answer_points();
            if section.scoring.is_marked() || asks.most == 0.0 {
                continue;
            }
            for item in package::item_identifiers(section).expect("the items") {
                let document = str::from_utf8(&files[&package::item_path(&item)]);
                let document = document.expect("a document");
                assert_scores_are_read_as_run(document);
                let read = AssessmentItem::read(document).expect("an item");
                let read = read.answer_scores().into_iter();
                let read: Vec<_> = read
                    .map(|of| AnswerPoints {
                        least: of.minimum,
                        most: of.maximum,
                    })
                    .collect();
                assert!(
                    AnswerPoints::are_alike(&read, &[asks]),
                    "{name}: {item} gives {read:?}, and its section says {asks:?}"
                );
            }
        }
    }

    #[test]
    fn a_template_holds_no_question_no_practice_and_no_score_of_a_part_left_out() {
        let mut format = programme().format;
        format["parts"][0]["sections"][0]["scoring"]["incorrect"] = json!(-1);
        let mut practice = format["parts"][0].clone();
        practice["identifier"] = json!("practice");
        practice["sections"][0]["identifier"] = json!("PRACTICE");
        practice["sections"][0]["scoring"] = cited(json!({ "counted": false }));
        practice["sections"][0]
            .as_object_mut()
            .expect("the section")
            .remove("maximum");
        let parts = format["parts"].as_array_mut().expect("the parts");
        parts.insert(0, practice);
        parts[2]["chosen"] = cited(json!({}));
        format["total"]["of"] = json!(["reading1"]);
        format["levels"] =
            cited(json!([{ "of": ["listening1", "reading1"], "table": [[0, "A"]] }]));
        format["reported"][0]["read"] = json!([
            { "outcome": "SCORE", "label": "Total" },
            { "outcome": "reading1_LEVEL", "label": "Reading" },
            { "outcome": "listening1_LEVEL", "label": "Listening" },
        ]);
        let Template {
            stated, document, ..
        } = whole(&format);
        assert_eq!(stated.parts.len(), 1);
        assert_eq!(
            stated.parts[0].sections,
            [TemplateSection {
                qti_identifier: "listening1".to_owned(),
                title: "listening".to_owned(),
                time_limit_seconds: None,
                question_count: 50,
                question_kinds: vec![QuestionKind::Choice],
                points: 50.0,
                answer_points: AnswerPoints {
                    least: -1.0,
                    most: 1.0,
                },
                places: Vec::new(),
            }]
        );
        for left_out in [
            "qti-assessment-item-ref",
            "reading1",
            "PRACTICE",
            "SCORE\" ",
        ] {
            let declared = document.replace(r#"variable-identifier="SCORE" "#, "");
            assert!(!declared.contains(left_out), "{left_out}: {document}");
        }
        assert!(
            document.contains(r#"identifier="listening1_LEVEL" view="candidate""#),
            "{document}"
        );
    }

    #[test]
    fn a_page_of_instructions_keeps_its_place_and_its_least_time_and_asks_for_no_question() {
        // platform/test-templates#Instructions between two subtests
        let mut programme = programme();
        add_instructions(&mut programme.format);
        let programmes = [programme.read()];
        let templates = written(&template_list(&[Value::Null]), &programmes).expect("written");
        let Template {
            stated, document, ..
        } = &templates.written[0];
        let sections = stated.parts.iter().flat_map(|part| &part.sections);
        let sections = sections.map(|section| {
            let TemplateSection {
                qti_identifier,
                question_count,
                question_kinds,
                points,
                ..
            } = section;
            (
                qti_identifier.as_str(),
                *question_count,
                question_kinds.len(),
                *points,
            )
        });
        assert_eq!(
            sections.collect::<Vec<_>>(),
            [
                ("listening1", 50, 1, 50.0),
                ("BEFORE_READING", 0, 0, 0.0),
                ("reading1", 50, 1, 50.0),
            ]
        );
        assert!(
            document.contains(r#"<qti-time-limits min-time="60"/>"#),
            "{document}"
        );
        let matrix = section_of_matrix(&programmes, &templates);
        let left_out = matrix.iter().filter(|row| row.contains("TOEFL ITP"));
        assert_eq!(left_out.count(), 0, "{matrix:?}");
    }

    #[test]
    fn each_question_with_a_weight_or_a_time_of_its_own_has_a_place() {
        let mut format = programme().format;
        let section = &mut format["parts"][1]["sections"][0];
        section["questions"]["count"] = json!(2);
        section["scoring"] = cited(json!({ "markedOutOf": 9 }));
        section["questionMarks"] = cited(json!({ "marks": [9, 18] }));
        section["questionTimeLimit"] = cited(json!({ "seconds": 600 }));
        section["maximum"]["points"] = json!(27);
        let Template {
            stated, document, ..
        } = whole(&format);
        let section = &stated.parts[1].sections[0];
        let place = |weight| TemplatePlace {
            points: 9.0,
            weight,
            time_limit_seconds: Some(600),
        };
        assert_eq!(section.places, [place(1.0), place(2.0)]);
        assert!((section.points - 27.0).abs() < f64::EPSILON);
        assert_eq!(document.matches("<qti-assessment-item-ref").count(), 2);
        assert!(document.contains(r#"<qti-weight identifier="WEIGHT" value="2"/>"#));
    }

    #[test]
    fn a_question_has_no_time_that_rests_on_the_recording_of_the_simulation() {
        // programmes/coverage#Times that a recording sets
        let mut format = programme().format;
        for (part, after_recording) in [(0, true), (1, false)] {
            format["parts"][part]["sections"][0]["questionTimeLimit"] =
                cited(json!({ "seconds": 27, "afterRecording": after_recording }));
        }

        let Template {
            stated, document, ..
        } = whole(&format);

        let [heard, read] = [0, 1].map(|part| &stated.parts[part].sections[0].places);
        assert_eq!((heard.len(), read.len()), (0, 50));
        assert!(
            document.contains(r#"<qti-time-limits max-time="2550"/>"#),
            "{document}"
        );
    }

    #[test]
    fn a_part_has_the_time_of_the_questions_that_its_template_keeps() {
        // programmes/coverage#Time of questions that do not count
        let mut format = programme().format;
        let mut unscored = format["parts"][0]["sections"][0].clone();
        unscored["identifier"] = json!("UNSCORED");
        unscored["questions"]["count"] = json!(25);
        unscored["scoring"] = cited(json!({ "counted": false }));
        unscored
            .as_object_mut()
            .expect("a section")
            .remove("maximum");
        let sections = format["parts"][0]["sections"].as_array_mut();
        sections.expect("the sections").push(unscored);
        let parts = whole(&format).stated.parts;
        let seconds: Vec<_> = parts.iter().map(|part| part.time_limit_seconds).collect();
        assert_eq!(seconds, [Some(1700), Some(3300)]);
    }

    #[test]
    fn a_place_has_the_points_of_every_right_part_and_one_score_in_the_place_of_its_traits() {
        let mut format = programme().format;
        let [heard, read] = [0, 1].map(|part| {
            let section = &mut format["parts"][part]["sections"][0];
            section["questions"]["count"] = json!(1);
            section.clone()
        });
        let places = |mut section: Value, kind: Value, scoring: Value| {
            section["questionKinds"] = json!([kind]);
            section["scoring"] = scoring;
            section
        };
        format["parts"][0]["sections"][0] = places(
            heard,
            cited(json!({ "interaction": "dictation", "answers": 8 })),
            cited(json!({ "correct": 1, "incorrect": 0, "unanswered": 0 })),
        );
        format["parts"][1]["sections"][0] = places(
            read,
            cited(json!({ "interaction": "extendedText" })),
            cited(json!({ "traits": [
                { "outcome": "CONTENT", "maximum": 4 },
                { "outcome": "GRAMMAR", "maximum": 2 },
            ] })),
        );
        for (part, points) in [(0, 8), (1, 6)] {
            format["parts"][part]["sections"][0]["maximum"]["points"] = json!(points);
        }
        let Template {
            stated, document, ..
        } = whole(&format);
        let points = stated.parts.iter().map(|part| part.sections[0].points);
        assert_eq!(points.collect::<Vec<_>>(), [8.0, 6.0]);
        let one_score = r#"variable-identifier="SCORE" section-identifier="reading1"/>"#;
        assert!(document.contains(one_score) && !document.contains("GRAMMAR"));
    }

    #[test]
    fn points_and_weights_of_tenths_give_the_decimals_an_author_reaches() {
        let mut format = programme().format;
        let section = &mut format["parts"][0]["sections"][0];
        section["questions"]["count"] = json!(9);
        section["questionKinds"][0]["together"] = json!(3);
        section["scoring"]["correct"] = json!(0.2);
        section["questionTimeLimit"] = cited(json!({ "seconds": 60 }));
        section["maximum"]["points"] = json!(1.8);
        let section = &mut format["parts"][1]["sections"][0];
        section["questions"]["count"] = json!(3);
        section["questionKinds"][0]["together"] = json!(3);
        section["questionMarks"] = cited(json!({ "marks": [0.7] }));
        section["maximum"]["points"] = json!(2.1);
        let Template {
            stated, document, ..
        } = whole(&format);
        // Floats give 0.6000000000000001, 1.7999999999999998,
        // 2.0999999999999996, and 3.9000000000000004.
        let [heard, read] = [0, 1].map(|part| &stated.parts[part].sections[0]);
        assert_eq!(
            json!([heard.places[0].points, heard.points, read.points]),
            json!([0.6, 1.8, 2.1])
        );
        assert!(
            document.contains(r#"base-type="float" normal-maximum="3.9""#),
            "{document}"
        );
    }

    #[test]
    fn an_ability_becomes_a_score_standardised_over_the_cohort_but_for_what_a_marker_gives() {
        // platform/test-templates#Subject of TKA
        let mut format = programme().format;
        format["parts"][1]["sections"][0]["scoring"] = cited(json!({ "markedOutOf": 1 }));
        let score = |identifier: &str, section: &str| {
            cited(json!({
                "identifier": identifier, "sections": [section],
                "maximum": 50 }))
        };
        format["scores"] = json!([score("HEARD", "listening1"), score("MARKED", "reading1")]);
        format["cohortScore"] = json!({
            "method": estimated(json!({ "method": "irt_2pl" })),
            "placement": cited(json!({ "mean": 500, "standardDeviation": 100 })),
        });
        format["levels"] = cited(json!([{
            "of": ["HEARD_COHORT"],
            "table": [[500, "Baik"], [0, "Kurang"]],
        }]));
        let named = |label: &str| format!("{label}, perkiraan simulasi (simulation estimate)");
        format["reported"][0]["read"] = json!([
            { "outcome": "HEARD_COHORT", "label": named("Listening") },
            { "outcome": "HEARD_COHORT_LEVEL", "label": named("Kategori Listening") },
            { "outcome": "SCORE", "label": "Total" },
        ]);
        let Template {
            stated, document, ..
        } = whole(&format);
        assert_eq!(
            serde_json::to_value(&stated.cohort_scores).expect("JSON"),
            json!([{
                "method": "standardised", "source": "HEARD", "mean": 500.0,
                "standard_deviation": 100.0, "target": "HEARD_COHORT",
            }])
        );
        assert!(!document.contains("MARKED_COHORT"), "{document}");
        assert_eq!(stated.estimated_scores, [named("Listening")]);
        assert!(!document.contains("HEARD_COHORT_LEVEL"), "{document}");
        assert!(
            document.contains(
                r#"identifier="HEARD" view="candidate" interpretation="Listening, poin (points)""#
            ),
            "{document}"
        );
    }

    #[test]
    fn a_template_states_the_cohort_scores_that_candidates_read() {
        // platform/test-templates#Cohort score that staff alone read
        let mut format = programme().format;
        format["cohortScore"] = json!({
            "method": cited(json!({ "method": "standardised" })),
            "placement": cited(json!({ "mean": 500, "standardDeviation": 100 })),
        });
        let mut stated = |read: &str| {
            format["reported"][0]["read"] = json!([{ "outcome": read, "label": "Listening" }]);
            whole(&format).stated.cohort_scores.len()
        };
        assert_eq!([stated("listening1"), stated("listening1_COHORT")], [0, 2]);
    }
}
