//! The answers to the questions of an examination as comma-separated values,
//! a row each (`specs/platform/results` "Table of the answers"), from which
//! staff judge its questions. They are read, written, and sent a few attempts
//! at a time.

use std::collections::{BTreeMap, HashMap};

use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::response::IntoResponse;
use futures_util::future::try_join_all;
use futures_util::{StreamExt, TryStreamExt, stream};
use provatia_authoring::questions::choices::AnswerOption;
use provatia_authoring::questions::gaps::{Filled, Gaps};
use provatia_authoring::questions::look::OptionLabels;
use provatia_authoring::questions::parts::Part;
use provatia_authoring::questions::{Answers, Asked, Question};
use provatia_kernel_client::{self as kernel_client, Client};
use provatia_qti::content::BodyPart;
use provatia_qti::{AssessmentItem, Identifier, ItemBody};
use serde_json::{Map, Value, json};

use super::endpoints::published_or_closed;
use super::export::cell;
use super::files::BegunFile;
use super::of_attempt::{ItemOfResult, answered_items, reads_answers};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, change, held_scopes};
use crate::api::kernel;
use crate::api::parts::body_of;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, ReadingProblems};
use crate::content::readings;
use crate::csv;
use crate::examinations::Examination;
use crate::examinations::entries::{self, AnsweredAttempt};
use crate::id::ExaminationId;
use crate::kernel::REQUESTS_AT_ONCE;
use crate::records::AuditRecord;
use crate::state::ApiState;
use crate::turns::SharedTurn;

/// The columns.
const COLUMNS: [&str; 16] = [
    "reference",
    "name",
    "attempt",
    "attempt_id",
    "question",
    "last_question",
    "title",
    "item",
    "version",
    "opened",
    "annulled",
    "answer",
    "right_answer",
    "correct",
    "score",
    "maximum",
];

#[utoipa::path(
    get,
    path = "/examinations/{examination}/results/answers",
    operation_id = "export_answers",
    tag = "results",
    summary = "Export the answers of an examination",
    description = "Every answer of a published or closed examination as comma-separated values: a first line that names \
                   the columns, and a row for each question that a completed attempt was given, in the order of the \
                   candidates' references and of the numbers they saw. Cancelled results and those of withdrawn \
                   entries are left out. `question` is the number, and `last_question` the last one of an item that \
                   holds several; `opened` says whether the candidate opened it, `annulled` whether everyone has its \
                   points, and `correct` whether the answer is right, empty where nothing says so. `score` is what \
                   the item earned, before the test weighs it, empty while a mark is awaited, and `maximum` the \
                   greatest it gives. `title`, `answer`, and `right_answer` are empty but for a request that also has \
                   `content:read` or, once the examination is closed, `results:release`: the audit trail then holds \
                   that it read the test, as `content.read`. An option is named by its label or, where it has none \
                   or each candidate saw the options in an order of their own, by its first words, a place on a picture \
                   by its name, a statement and a gap filled from a bank of words by its number, and otherwise by its \
                   QTI identifier; several values stand with `, ` between two, in the order of the question, and those \
                   of several gaps or parts with `; `. A text that a spreadsheet program would read as a formula, and \
                   one that starts with `{`, is written in the JSON binding of QTI values. The export is recorded in the audit trail. It is sent as it is written: a failure of \
                   the kernel after the first part, or a rescoring or a computation of the cohort scores that began \
                   or ended since, ends the answer before its last chunk.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses(
        (status = 200, description = "The answers", body = String, content_type = "text/csv"),
        (status = 409, description = "The examination is a draft: `examination_not_published`; or no result of it counts while it is rescored: `rescoring_in_progress`; or while its cohort scores are computed: `cohort_scoring_in_progress`"),
        ReadingProblems,
    ),
    security(("staff_session" = ["results:read"]), ("platform_credential" = ["results:read"])),
)]
pub(crate) async fn export(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
) -> Result<impl IntoResponse, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let read = (examination, Scope::ResultsRead);
    let turn = super::turn(&state, organization).await?;
    let (mut transaction, found, _) =
        published_or_closed(&state, organization, actor, read).await?;
    let held = held_scopes(&mut transaction, actor).await?;
    let attempts = entries::list_answered_attempts(&mut transaction, examination).await?;
    let of = (organization, examination);
    let file = BegunFile::begin(&mut transaction, &state.database, of).await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let with_answers = reads_answers(&held, &found);
    if with_answers {
        let (test, version) = found.settings.tested();
        readings::record(&state, &authenticated, Scope::ResultsRead, (&test, version)).await?;
    }
    let written = Written {
        _turn: turn,
        client,
        examination: found,
        attempts: attempts.into_iter(),
        with_answers,
        names: HashMap::new(),
    };
    // The columns go with the first part.
    let columns = Some(csv::write([COLUMNS]));
    let parts = stream::try_unfold((written, columns), async |(mut written, columns)| {
        let part = written.next_part().await?;
        let part = match (columns, part) {
            (Some(columns), part) => Some(columns + &part.unwrap_or_default()),
            (None, part) => part,
        };
        Ok::<_, ApiError>(part.map(|part| (part, (written, None))))
    });
    let written = body_of(file.of(parts).boxed()).await?;
    let access = Access::Scope(Scope::ResultsRead);
    change(&state.database, organization, actor, access, async |_| {
        let record = AuditRecord::new("examination.export_results", &examination);
        let answer = ([(CONTENT_TYPE, csv::MEDIA_TYPE)], written);
        Ok(Changed::recorded(answer, record))
    })
    .await
}

/// How the answers to an item are written.
struct Names {
    /// Each response the item asks for, in the order of its text, with its
    /// options.
    responses: Vec<(String, Options)>,
    /// Whether every candidate saw the same options in one order, so that a
    /// label names one of them.
    in_one_order: bool,
}

/// The options of a response, and the places that an answer puts them in, by
/// their identifiers; none of a response that offers no options.
type Options = HashMap<String, Named>;

/// What an option, or a place, is called.
struct Named {
    /// Where it stands among the others.
    place: usize,
    /// The label or the number before it, where every candidate saw the same.
    label: Option<String>,
    /// Its first words, or its name.
    words: String,
}

/// How a value of one response names its options: by the label that `seen`,
/// those of the version delivered, give, and otherwise by the words that
/// `worded` give.
#[derive(Clone, Copy)]
struct Naming<'a> {
    seen: &'a Options,
    worded: &'a Options,
}

impl<'a> Naming<'a> {
    /// The place and the name of the option `id`.
    fn of(self, id: &str) -> Option<(usize, &'a str)> {
        let label = self.seen.get(id).and_then(|option| {
            let label = option.label.as_deref()?;
            Some((option.place, label))
        });
        label.or_else(|| {
            let option = self.worded.get(id)?;
            Some((option.place, option.words.as_str()))
        })
    }
}

impl Names {
    /// The options of the response `response`.
    fn options_of(&self, response: &str) -> Option<&Options> {
        let mut responses = self.responses.iter();
        responses.find_map(|(asked, options)| (asked == response).then_some(options))
    }
}

/// The names of each item version.
type NamesOfVersions = HashMap<(kernel_client::ItemId, u32), Names>;

/// An export that is being written.
struct Written {
    _turn: SharedTurn,
    client: Client,
    examination: Examination,
    /// The attempts not written yet.
    attempts: std::vec::IntoIter<AnsweredAttempt>,
    /// Whether what was asked and answered is written.
    with_answers: bool,
    /// Those of each item version met so far.
    names: NamesOfVersions,
}

impl Written {
    /// The rows of the next attempts, or `None` once every one is written.
    async fn next_part(&mut self) -> Result<Option<String>, ApiError> {
        let some: Vec<AnsweredAttempt> = self.attempts.by_ref().take(REQUESTS_AT_ONCE).collect();
        if some.is_empty() {
            return Ok(None);
        }
        let read = try_join_all(some.iter().map(|answered| {
            let of = (&self.examination, &answered.attempt);
            answered_items(&self.client, of, self.with_answers)
        }))
        .await?;
        if self.with_answers {
            read_names(
                &self.client,
                &mut self.names,
                read.iter().flatten().flatten(),
            )
            .await?;
        }
        let rows = some.iter().zip(read).flat_map(|(answered, items)| {
            let items = items.unwrap_or_default().into_iter();
            // An item without a number holds no question.
            items.filter_map(|item| self.row(answered, &item))
        });
        Ok(Some(csv::write(rows)))
    }

    /// The row of `item`, which `answered` was given.
    fn row(&self, answered: &AnsweredAttempt, item: &ItemOfResult) -> Option<[String; 16]> {
        let of_version = |version| self.names.get(&(item.item.clone(), version));
        let delivered = of_version(item.delivered_version);
        let shown = |version, labels: &Option<Vec<String>>, values: &Option<_>| {
            let names = delivered.zip(of_version(version));
            names.map_or_default(|(delivered, worded)| match (labels, values) {
                (Some(labels), _) if delivered.in_one_order => text(&labels.join(", ")),
                (_, Some(values)) => shown_all(values, delivered, worded),
                (_, None) => String::new(),
            })
        };
        let written = |points: Option<f64>| points.map_or_default(|points| points.to_string());
        Some([
            answered.reference.clone(),
            answered.name.clone(),
            answered.number.to_string(),
            answered.attempt.id.to_string(),
            item.number?.to_string(),
            item.last_number.map_or_default(|last| last.to_string()),
            item.title.as_deref().map_or_default(text),
            item.item.to_string(),
            item.version.to_string(),
            item.opened.to_string(),
            item.annulled.to_string(),
            shown(item.delivered_version, &item.chosen_labels, &item.responses),
            shown(item.version, &item.correct_labels, &item.correct_responses),
            item.correct.map_or_default(|correct| correct.to_string()),
            written(item.points()),
            written(item.maximum),
        ])
    }
}

/// Reads into `names` those of each version that `items` were delivered in, or
/// that scored them, not met before.
async fn read_names(
    client: &Client,
    names: &mut NamesOfVersions,
    items: impl Iterator<Item = &ItemOfResult>,
) -> Result<(), ApiError> {
    let mut unread: Vec<(kernel_client::ItemId, u32)> = items
        .flat_map(|item| {
            let versions = [item.delivered_version, item.version];
            versions.map(|version| (item.item.clone(), version))
        })
        .filter(|version| !names.contains_key(version))
        .collect();
    unread.sort();
    unread.dedup();
    let read: Vec<_> = stream::iter(unread)
        .map(async |(item, version)| {
            let document = client.read_content_version(&item, version).await?;
            Ok(((item, version), names_in(&document)))
        })
        .buffer_unordered(REQUESTS_AT_ONCE)
        .try_collect()
        .await
        .map_err(|error| kernel::failure(&error))?;
    names.extend(read);
    Ok(())
}

/// Gives each of `items` that asks to choose, and whose options have no
/// labels, the names of its options in the place of labels: of those chosen
/// as the candidate read them, of the right ones as the version that scored it
/// has them.
pub(super) async fn name_choices(
    client: &Client,
    items: &mut [ItemOfResult],
) -> Result<(), ApiError> {
    let mut names = NamesOfVersions::new();
    let mut unnamed: Vec<&mut ItemOfResult> = (items.iter_mut())
        .filter(|item| {
            let mut right = item.correct_responses.iter().flat_map(BTreeMap::values);
            item.correct_labels.is_none() && right.any(holds_options)
        })
        .collect();
    read_names(client, &mut names, unnamed.iter().map(|item| &**item)).await?;
    for item in &mut unnamed {
        let of_version = |version| names.get(&(item.item.clone(), version));
        let names = of_version(item.delivered_version).zip(of_version(item.version));
        // Those of several responses are not told apart in one list.
        let Some(([(response, seen)], scored)) =
            names.map(|(delivered, scored)| (delivered.responses.as_slice(), scored))
        else {
            continue;
        };
        let Some(scored) = scored.options_of(response) else {
            continue;
        };
        if seen.is_empty() || scored.is_empty() {
            continue;
        }
        let labels = |values: &Option<BTreeMap<String, Value>>, worded| {
            let value = values.as_ref()?.get(response)?;
            Some(shown_each(value, Naming { seen, worded }))
        };
        item.chosen_labels = labels(&item.responses, seen);
        item.correct_labels = labels(&item.correct_responses, scored);
    }
    Ok(())
}

/// `text` as a cell holds it.
fn text(text: &str) -> String {
    cell(&json!({ "base": { "string": text } }))
}

/// The names in the item `document`.
fn names_in(document: &str) -> Names {
    let question = Question::read_only(document);
    let item = AssessmentItem::read(document).ok();
    let body = item.as_ref().and_then(|item| item.item_body.as_ref());
    let in_one_order = body.is_some_and(is_in_one_order);
    let mut responses = Vec::new();
    if let Some(body) = body {
        body.visit(|part| {
            // How often a sound was played is no answer.
            if let Some(response) = part.response_asked_for() {
                let options = question.as_ref().map_or_default(|(question, _)| {
                    let Question { asked, answers, .. } = question;
                    options_of((asked, answers), response, in_one_order)
                });
                responses.push((response.as_str().to_owned(), options));
            }
        });
    }
    Names {
        responses,
        in_one_order,
    }
}

/// Whether no choice of `body` shuffles its options, nor a template variable
/// hides one from some candidates.
fn is_in_one_order(body: &ItemBody) -> bool {
    let mut varies = false;
    body.visit(|part| {
        varies |= match part {
            BodyPart::ChoiceInteraction(choice) => choice.shuffles(),
            BodyPart::SimpleChoice(option) => option.choice.template_identifier.is_some(),
            _ => false,
        };
    });
    !varies
}

/// The options of the response `response` to a question or a part of one, by
/// what it asks and its answers.
fn options_of(
    (asked, answers): (&Asked, &Answers),
    response: &Identifier,
    in_one_order: bool,
) -> Options {
    let labels = asked.look.labels.filter(|_| in_one_order);
    let words = asked.text.marks();
    let named: Vec<(&str, Option<String>, String)> = match answers {
        Answers::OneAnswer(one) => called(one.options.iter().map(|scored| &scored.option), labels),
        Answers::SeveralAnswers(several) => called(&several.options, labels),
        Answers::Statements(asked) => {
            let statements = asked.statements.iter();
            let mut named: Vec<_> = numbered(statements.map(|asked| &asked.statement.id));
            named.extend(called(
                asked.columns.iter().map(|column| &column.column),
                None,
            ));
            named
        }
        Answers::Gaps(gaps) => match &gaps.filled {
            Filled::FromList { gaps } => (gaps.iter().find(|gap| gap.id == *response))
                .map_or_default(|gap| called(&gap.choices, None)),
            Filled::FromBank { gaps, bank } => {
                let mut named: Vec<_> = numbered(gaps.iter().map(|gap| &gap.id));
                named.extend(called(bank.iter().map(|word| &word.word), None));
                named
            }
            Filled::Typed { .. } => Vec::new(),
        },
        Answers::Words(_) => (words.iter())
            .filter_map(|word| Some((word.id, None, word.title()?)))
            .collect(),
        Answers::Places(asked) => (asked.places.iter())
            .map(|place| (place.id.as_str(), None, place.name.clone()))
            .collect(),
        Answers::Labels(asked) => {
            let places = asked.places.iter().map(|labelled| &labelled.place);
            let mut named: Vec<_> = places
                .map(|place| (place.id.as_str(), None, place.name.clone()))
                .collect();
            named.extend(called(asked.bank.iter().map(|word| &word.word), None));
            named
        }
        Answers::Parts(asked) => {
            return (asked.parts.iter().find(|part| asks_for(part, response))).map_or_default(
                |part| options_of((&part.asked, &part.answers), response, in_one_order),
            );
        }
        Answers::Typed(_) | Answers::Essay(_) | Answers::Spoken(_) => Vec::new(),
    };
    let named = named.into_iter().enumerate();
    named
        .map(|(place, (id, label, words))| {
            let named = Named {
                place,
                label,
                words,
            };
            (id.to_owned(), named)
        })
        .collect()
}

/// Each of `ids` with its number, which a candidate sees before it.
fn numbered<'a>(
    ids: impl Iterator<Item = &'a Identifier>,
) -> Vec<(&'a str, Option<String>, String)> {
    (1..)
        .zip(ids)
        .map(|(number, id): (usize, _)| {
            let number = number.to_string();
            (id.as_str(), Some(number.clone()), number)
        })
        .collect()
}

/// Whether `part` asks for the response `response`: its own, or that of one of
/// its gaps with a list.
fn asks_for(part: &Part, response: &Identifier) -> bool {
    part.id == *response
        || matches!(
            &part.answers,
            Answers::Gaps(Gaps { filled: Filled::FromList { gaps }, .. })
                if gaps.iter().any(|gap| gap.id == *response)
        )
}

/// Each of `options` by its identifier, with the one of `labels` that stands
/// before it, and its first words, with its number where another begins with
/// the same.
fn called<'a>(
    options: impl IntoIterator<Item = &'a AnswerOption>,
    labels: Option<OptionLabels>,
) -> Vec<(&'a str, Option<String>, String)> {
    let mut called: Vec<(&str, Option<String>, String)> = (options.into_iter().enumerate())
        .map(|(place, option)| {
            let id = option.id.as_str();
            let label = labels.and_then(|labels| labels.label(place));
            (
                id,
                label,
                option.text.title().unwrap_or_else(|| id.to_owned()),
            )
        })
        .collect();
    let begun: Vec<String> = called.iter().map(|(.., words)| words.clone()).collect();
    for (place, (.., words)) in called.iter_mut().enumerate() {
        if begun.iter().filter(|other| *other == words).count() > 1 {
            *words = format!("{words} ({})", place + 1);
        }
    }
    called
}

/// The values of the variables `values` as a cell holds them, in the order
/// that `delivered`, the names of the version delivered, gives, each option
/// by the label that it has there, or else by the words that `worded` gives.
fn shown_all(values: &BTreeMap<String, Value>, delivered: &Names, worded: &Names) -> String {
    let none = Options::new();
    let each: Vec<String> = if delivered.responses.is_empty() {
        let naming = Naming {
            seen: &none,
            worded: &none,
        };
        values.values().map(|value| shown(value, naming)).collect()
    } else {
        (delivered.responses.iter())
            .map(|(response, seen)| {
                let worded = worded.options_of(response).unwrap_or(&none);
                let value = values.get(response);
                value.map_or_default(|value| shown(value, Naming { seen, worded }))
            })
            .collect()
    };
    if each.iter().all(String::is_empty) {
        return String::new();
    }
    text(&each.join("; "))
}

/// `value`, in the JSON binding of QTI values, as a person reads it.
fn shown(value: &Value, naming: Naming<'_>) -> String {
    shown_each(value, naming).join(", ")
}

/// Each single value of `value`, in the order that `naming` gives.
fn shown_each(value: &Value, naming: Naming<'_>) -> Vec<String> {
    let mut singles: Vec<(Vec<usize>, String)> = (singles(value).into_iter())
        .map(|single| single_shown(single, naming))
        .collect();
    // Whoever chose the same options gave the same answer.
    singles.sort_by(|(place, _), (other, _)| place.cmp(other));
    singles.into_iter().map(|(_, shown)| shown).collect()
}

/// Whether `value` names options, or pairs of them.
fn holds_options(value: &Value) -> bool {
    let held = ["base", "list"]
        .into_iter()
        .filter_map(|held| value.get(held)?.as_object());
    held.flat_map(Map::keys)
        .any(|base_type| ["identifier", "pair", "directedPair"].contains(&base_type.as_str()))
}

/// The single values that `value` holds.
fn singles(value: &Value) -> Vec<&Value> {
    let typed = |name: &str| {
        let held = value.get(name).and_then(Value::as_object);
        held.into_iter().flat_map(Map::values)
    };
    let listed = typed("list").filter_map(Value::as_array).flatten();
    let fields = value.get("record").and_then(Value::as_array);
    let recorded = fields.into_iter().flatten().flat_map(singles);
    typed("base").chain(listed).chain(recorded).collect()
}

/// The single value `single`, after the place that `naming` gives: a file by
/// its name, a pair by its two options in their order, and a point by its two
/// numbers.
fn single_shown(single: &Value, naming: Naming<'_>) -> (Vec<usize>, String) {
    let beside = |shown: String| (vec![usize::MAX], shown);
    match single {
        Value::String(text) => match naming.of(text) {
            Some((place, name)) => (vec![place], name.to_owned()),
            None => beside(text.clone()),
        },
        Value::Array(parts) => {
            let mut parts: Vec<(Vec<usize>, String)> = parts
                .iter()
                .map(|part| single_shown(part, naming))
                .collect();
            parts.sort_by(|(place, _), (other, _)| place.cmp(other));
            let (places, shown): (Vec<_>, Vec<_>) = parts.into_iter().unzip();
            (places.concat(), shown.join(" "))
        }
        Value::Object(file) => {
            let named = file.get("name").or_else(|| file.get("id"));
            beside(named.and_then(Value::as_str).unwrap_or_default().to_owned())
        }
        other => beside(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The options that `named` gives by their identifiers and their words.
    fn options<'a>(named: impl IntoIterator<Item = (&'a str, &'a str)>) -> Options {
        let named = named.into_iter().enumerate();
        named
            .map(|(place, (id, words))| {
                let named = Named {
                    place,
                    label: None,
                    words: words.to_owned(),
                };
                (id.to_owned(), named)
            })
            .collect()
    }

    /// `value` as a person reads it who saw `options`.
    fn written(value: &Value, options: &Options) -> String {
        let naming = Naming {
            seen: options,
            worded: options,
        };
        shown(value, naming)
    }

    #[test]
    fn an_answer_is_written_as_a_person_reads_it() {
        let options = options([("S1", "1"), ("S2", "2"), ("ChoiceA", "A"), ("ChoiceC", "C")]);
        let none = Options::new();
        for (value, options, expected) in [
            (
                json!({ "base": { "identifier": "ChoiceC" } }),
                &options,
                "C",
            ),
            (
                json!({ "base": { "identifier": "ChoiceC" } }),
                &none,
                "ChoiceC",
            ),
            (
                json!({ "list": { "identifier": ["ChoiceC", "ChoiceA"] } }),
                &options,
                "A, C",
            ),
            (
                json!({ "list": { "directedPair": [["ChoiceA", "S2"], ["ChoiceC", "S1"]] } }),
                &options,
                "1 C, 2 A",
            ),
            (
                json!({ "list": { "pair": [["S2", "Yes"], ["S1", "No"]] } }),
                &none,
                "S2 Yes, S1 No",
            ),
            (json!({ "base": { "float": 2.5 } }), &none, "2.5"),
            (json!({ "base": { "point": [30, 5] } }), &none, "30 5"),
            (
                json!({ "base": { "file": { "id": "fil_1", "name": "scan.pdf" } } }),
                &none,
                "scan.pdf",
            ),
            (
                json!({ "record": [{ "name": "a", "base": { "integer": 3 } }] }),
                &none,
                "3",
            ),
            (json!({ "base": null }), &none, ""),
        ] {
            assert_eq!(written(&value, options), expected, "{value}");
        }
    }

    #[test]
    fn statements_are_written_in_the_order_of_their_numbers() {
        let numbers = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"];
        let ids = numbers.map(|number| format!("S{number}"));
        let statements = ids.iter().map(String::as_str).zip(numbers);
        let options = options(statements.chain([("T", "True")]));
        let pairs = json!([["S10", "T"], ["S2", "T"], ["S1", "T"]]);
        assert_eq!(
            written(&json!({ "list": { "directedPair": pairs } }), &options),
            "1 True, 2 True, 10 True"
        );
    }

    /// The names in an item whose body holds `body`, and which declares
    /// `responses` beside its own.
    fn names(responses: &str, body: &str) -> Names {
        names_in(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="i" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"><qti-correct-response><qti-value>A</qti-value></qti-correct-response></qti-response-declaration>{responses}
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body>{body}</qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>"#
        ))
    }

    #[test]
    fn the_answers_to_several_gaps_stand_in_the_order_of_the_text_and_none_is_empty() {
        let field = |response: &str| {
            format!(r#"<qti-text-entry-interaction response-identifier="{response}"/>"#)
        };
        let [first, second] = ["GAP_9", "GAP_1"].map(field);
        let played = r#"<qti-media-interaction response-identifier="PLAYS" autostart="false" max-plays="2"><audio src="mars.mp3"/></qti-media-interaction>"#;
        let declared = [("PLAYS", "integer"), ("GAP_9", "string"), ("GAP_1", "string")].map(
            |(response, base_type)| {
                format!(r#"<qti-response-declaration identifier="{response}" cardinality="single" base-type="{base_type}"/>"#)
            },
        );
        let names = names(
            &declared.concat(),
            &format!("{played}<p>{first} and {second}</p>"),
        );
        let gaps = |values: [Value; 2]| {
            let mut values: BTreeMap<String, Value> =
                (["GAP_9", "GAP_1"].map(str::to_owned).into_iter())
                    .zip(values)
                    .collect();
            values.insert("PLAYS".to_owned(), json!({ "base": { "integer": 2 } }));
            shown_all(&values, &names, &names)
        };
        let typed = |text: &str| json!({ "base": { "string": text } });
        let none = || json!({ "base": null });
        assert_eq!(gaps([typed("Mars"), none()]), "Mars; ");
        assert_eq!(gaps([typed("Mars"), typed("Venus")]), "Mars; Venus");
        assert_eq!(gaps([none(), none()]), "");
        assert_eq!(
            gaps([typed("=1+1"), typed("2")]),
            r#"{"base":{"string":"=1+1; 2"}}"#
        );
    }

    #[test]
    fn a_label_names_an_option_where_every_candidate_saw_the_same() {
        let choice = |attributes: &str, option: &str| {
            let names = names(
                "",
                &format!(
                    r#"<qti-choice-interaction response-identifier="RESPONSE" class="qti-labels-upper-alpha" max-choices="1" {attributes}><qti-prompt>Which?</qti-prompt>{option}<qti-simple-choice identifier="B">Venus</qti-simple-choice></qti-choice-interaction>"#
                ),
            );
            names.in_one_order
        };
        let table = "<table><tbody><tr><td>Mars</td></tr></tbody></table>";
        let holding = |content: &str| {
            format!(r#"<qti-simple-choice identifier="A">{content}</qti-simple-choice>"#)
        };
        let hidden = r#"<qti-simple-choice identifier="A" template-identifier="SHOWN" show-hide="show">Mars</qti-simple-choice>"#;
        for (attributes, option, is_one) in [
            ("", holding("Mars"), true),
            // No question states an option that holds a table.
            ("", holding(table), true),
            (r#"shuffle="true""#, holding(table), false),
            ("", hidden.to_owned(), false),
        ] {
            assert_eq!(choice(attributes, &option), is_one, "{attributes} {option}");
        }
    }

    #[test]
    fn options_that_begin_alike_are_told_apart_by_their_numbers() {
        let long = "word ".repeat(30);
        let choice = |id: &str, text: &str| {
            format!(r#"<qti-simple-choice identifier="{id}">{text}</qti-simple-choice>"#)
        };
        let choices = [
            choice("A", &format!("{long} one")),
            choice("B", "Mars"),
            choice("C", &format!("{long} two")),
        ];
        let names = names(
            "",
            &format!(
                r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>Which?</qti-prompt>{}</qti-choice-interaction>"#,
                choices.concat()
            ),
        );
        let shown = |id: &str| {
            let answered = json!({ "base": { "identifier": id } });
            shown_all(&[("RESPONSE".to_owned(), answered)].into(), &names, &names)
        };
        let begins = "word ".repeat(20);
        let begins = begins.trim_end();
        assert_eq!(
            ["A", "B", "C"].map(shown),
            [
                format!("{begins} (1)"),
                "Mars".to_owned(),
                format!("{begins} (3)")
            ]
        );
    }

    #[test]
    fn a_right_option_has_the_label_seen_or_the_words_of_the_version_that_scored() {
        let version = |attributes: &str, options: [(&str, &str); 2]| {
            let options = options.map(|(id, text)| {
                format!(r#"<qti-simple-choice identifier="{id}">{text}</qti-simple-choice>"#)
            });
            names(
                "",
                &format!(
                    r#"<qti-choice-interaction response-identifier="RESPONSE" max-choices="1" {attributes}><qti-prompt>Which?</qti-prompt>{}</qti-choice-interaction>"#,
                    options.concat()
                ),
            )
        };
        let labelled = r#"class="qti-labels-upper-alpha""#;
        let shuffled = r#"class="qti-labels-upper-alpha" shuffle="true""#;
        let seen = [("A", "Venus"), ("B", "Mercury")];
        let corrected = [("B", "Mars"), ("A", "Venus")];
        for (delivered, scored, expected) in [
            (labelled, labelled, ["B", "B"]),
            (labelled, shuffled, ["B", "B"]),
            (shuffled, labelled, ["Mercury", "Mars"]),
            ("", labelled, ["Mercury", "Mars"]),
            ("", "", ["Mercury", "Mars"]),
        ] {
            let delivered_names = version(delivered, seen);
            let scored_names = version(scored, corrected);
            let values = [(
                "RESPONSE".to_owned(),
                json!({ "base": { "identifier": "B" } }),
            )];
            let values = values.into();
            assert_eq!(
                [&delivered_names, &scored_names].map(|worded| shown_all(
                    &values,
                    &delivered_names,
                    worded
                )),
                expected,
                "{delivered}, then {scored}"
            );
        }
    }
}
