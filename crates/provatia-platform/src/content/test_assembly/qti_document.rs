//! The QTI 3.0.1 document of an assembled test, built in the model of
//! `provatia-qti` and written by it, so that what the assessment platform
//! writes is what the kernel reads.

use std::iter;

use provatia_authoring::references::{item_ref, section_ref, unused};
use provatia_kernel_client::PlacedItem;
use provatia_qti::content::{
    CommonAttributes, DefinedRubricUse, Direction, FlowStatic, RubricUse, TestRubricBlock,
};
use provatia_qti::expression::{
    BinaryOperator, Expression, ItemSubset, OutcomeBound, RoundTo, RoundingMode, TestVariables,
    Variable, VariadicOperator,
};
use provatia_qti::{
    AssessmentSection, AssessmentTest, BaseType, Cardinality, Controls, Identifier, Identifiers,
    ItemSessionControl, Lexical, Location, NumberOrVariable, Ordering, OutcomeDeclaration,
    OutcomeProcessing, OutcomeRule, SectionAssembly, SectionMember, Selection, SetValue, Single,
    SubmissionMode, TestPart, TestPartSection, TimeLimits, View, Views, decimal,
};
use reqwest::Url;

use super::paper_points::maximum;
use super::{
    Assembly, AssemblyPart, AssemblySection, ExplanationsShown, NavigationMode, PartSection, Rules,
    ScoreScale, TopicIdentifiers,
};
use crate::content::outlines::titled_by;
use crate::content::question_sets::{self, StoredSet};

/// The identifier of the outcome a test sums its items' scores in, and of
/// the outcome of each item it sums.
pub(crate) const SCORE: &str = "SCORE";

/// The identifier of the outcome that says whether a candidate passed.
pub(crate) const PASS: &str = "PASS";

/// The most that a score out of 100 reaches.
const FULL_SCORE: f64 = 100.0;

/// A question set that the root of a test holds.
#[derive(Debug)]
pub struct PlacedSet {
    /// The path of its section in the root.
    pub(crate) path: String,
    /// The version placed.
    pub(crate) stored: StoredSet,
}

/// How many items each section of `assembly` has, and how many of them each
/// attempt presents where these are not all, in order; `sets` are its
/// question sets, in order.
///
/// # Panics
///
/// Panics if a question set of it is missing in `sets`.
pub(super) fn extents(
    assembly: &Assembly,
    sets: &[PlacedSet],
) -> impl Iterator<Item = (usize, Option<usize>)> {
    let mut sets = sets.iter().map(|set| &set.stored.question_set);
    assembly.sections().map(move |section| {
        let (items, select) = match section {
            PartSection::Stated(section) => (section.items.len(), section.select),
            PartSection::QuestionSet(_) => {
                let set = sets.next().expect("each question set is placed");
                (set.items.len(), set.select)
            }
        };
        let select = select.and_then(|select| usize::try_from(select).ok());
        (items, select.filter(|select| *select < items))
    })
}

/// The title of each section of `assembly`, in order; `sets` are its question
/// sets, in order.
///
/// # Panics
///
/// Panics if a question set of it is missing in `sets`.
pub(super) fn titles<'a>(
    assembly: &'a Assembly,
    sets: &'a [PlacedSet],
) -> impl Iterator<Item = &'a str> {
    let mut sets = sets.iter().map(|set| &set.stored.question_set);
    assembly.sections().map(move |section| match section {
        PartSection::Stated(section) => section.title.as_str(),
        PartSection::QuestionSet(_) => {
            let set = sets.next().expect("each question set is placed");
            set.title.as_str()
        }
    })
}

/// The maxima that the scores of a test declare: each the most points to reach,
/// where these are the same for every candidate and every item declares its
/// own; or 100 of a score out of 100.
#[derive(Debug)]
pub struct Maxima {
    /// The test's.
    pub(crate) test: Option<f64>,
    /// Each test part's, in order, with those of its sections.
    pub(crate) parts: Vec<(Option<f64>, Vec<Option<f64>>)>,
}

impl Maxima {
    /// The maxima of `assembly`, which holds the question sets `sets`, and
    /// whose items' `SCORE`s, those of the sets among them, declare `items`,
    /// in its order, as far as known.
    ///
    /// # Panics
    ///
    /// Panics if a question set of it is missing in `sets`.
    #[must_use]
    pub fn of(assembly: &Assembly, sets: &[PlacedSet], items: &[Option<f64>]) -> Self {
        let mut extents = extents(assembly, sets);
        let mut items = items.iter().copied().chain(iter::repeat(None));
        let parts: Vec<(Option<f64>, Vec<Option<f64>>)> = assembly
            .parts
            .iter()
            .map(|part| {
                let sections: Vec<Option<f64>> = part
                    .sections
                    .iter()
                    .map(|_| {
                        let (count, select) = extents.next().expect("each section has one");
                        maximum(items.by_ref().take(count), select)
                    })
                    .collect();
                (sum(sections.iter().copied()), sections)
            })
            .collect();
        Self {
            test: match assembly.score_scale {
                ScoreScale::Points => sum(parts.iter().map(|(maximum, _)| *maximum)),
                ScoreScale::OutOf100 => Some(FULL_SCORE),
            },
            parts,
        }
    }
}

/// The scores by topic that a test declares, each with the label candidates
/// read it by and its maximum, as [`Maxima`] has one.
#[derive(Debug, PartialEq)]
pub struct TopicScores {
    /// That of each topic, in the order in which its topics first occur.
    topics: Vec<(String, Option<f64>)>,
    /// The place in `topics` of the topic of each item, in the order of the
    /// assembly.
    of_items: Vec<Option<usize>>,
    /// That of the items without a topic, where the test holds one.
    without_topic: Option<(String, Option<f64>)>,
}

impl TopicScores {
    /// The scores by topic of `assembly`, which holds the question sets
    /// `sets`, and whose items, those of the sets among them, have the topics
    /// `topics` and declare for `SCORE` `maxima`, in its order; those
    /// without a topic are labelled `without_topic_label`. `None` when that
    /// label is missing and an item has no topic.
    ///
    /// # Panics
    ///
    /// Panics if a question set of it is missing in `sets`.
    #[must_use]
    pub fn of(
        (assembly, sets): (&Assembly, &[PlacedSet]),
        without_topic_label: Option<&str>,
        topics: &[Option<String>],
        maxima: &[Option<f64>],
    ) -> Option<Self> {
        let selected = extents(assembly, sets)
            .flat_map(|(count, select)| iter::repeat_n(select.is_some(), count));
        let maxima = maxima
            .iter()
            .zip(selected)
            .map(|(maximum, selected)| maximum.filter(|_| !selected));
        let mut labels: Vec<&str> = Vec::new();
        let mut summed: Vec<Vec<Option<f64>>> = Vec::new();
        let mut without: Vec<Option<f64>> = Vec::new();
        let mut of_items = Vec::new();
        for (topic, maximum) in topics.iter().zip(maxima) {
            let Some(topic) = topic else {
                without.push(maximum);
                of_items.push(None);
                continue;
            };
            let place = labels
                .iter()
                .position(|label| label == topic)
                .unwrap_or_else(|| {
                    labels.push(topic);
                    summed.push(Vec::new());
                    labels.len() - 1
                });
            summed[place].push(maximum);
            of_items.push(Some(place));
        }
        let without_topic = if without.is_empty() {
            None
        } else {
            Some((without_topic_label?.to_owned(), sum(without)))
        };
        Some(Self {
            topics: labels
                .into_iter()
                .map(str::to_owned)
                .zip(summed.into_iter().map(sum))
                .collect(),
            of_items,
            without_topic,
        })
    }

    /// The topics scored, by their words, in the order in which they first
    /// occur.
    pub(super) fn topics(&self) -> impl Iterator<Item = &str> {
        self.topics.iter().map(|(topic, _)| topic.as_str())
    }

    /// Whether they score items without a topic.
    pub(super) fn has_items_without_topic(&self) -> bool {
        self.without_topic.is_some()
    }

    /// How many scores they are.
    pub(crate) fn count(&self) -> usize {
        self.topics.len() + usize::from(self.without_topic.is_some())
    }

    /// The declaration and the rule of each score: those of the topics, each
    /// with the categories of its items in `categories`, of which the first
    /// names its outcome, then that of the items without a topic, whose
    /// outcome is `without`.
    fn declared<'a>(
        &'a self,
        categories: &'a [Vec<Identifier>],
        without: Option<&'a Identifier>,
    ) -> impl Iterator<Item = (OutcomeDeclaration, OutcomeRule)> + 'a {
        let of_topics = self
            .topics
            .iter()
            .zip(categories)
            .map(|(score, categories)| {
                (
                    score,
                    &categories[0],
                    ItemSubset {
                        include_category: Some(Identifiers(categories.clone())),
                        ..every_item()
                    },
                )
            });
        let of_the_others = self.without_topic.iter().zip(without);
        let of_the_others = of_the_others.map(move |(score, without)| {
            let topics = (!categories.is_empty()).then(|| Identifiers(categories.concat()));
            (
                score,
                without,
                ItemSubset {
                    exclude_category: topics,
                    ..every_item()
                },
            )
        });
        of_topics
            .chain(of_the_others)
            .map(|((label, maximum), outcome, items)| {
                let declared = score_declaration(outcome.clone(), *maximum, Some(label));
                scored(declared, sum_of([scores_of(items)]))
            })
    }
}

/// The document of the test `identifier` assembled from `assembly`, whose test
/// parts and sections have their QTI identifiers ([`Assembly::identify`]), at
/// the top of a root that holds the assembly's items as `placed` and its
/// question sets as `sets`, each in its order, and whose scores have the
/// maxima `maxima`. Its item references are numbered in order, as `I1` is the
/// first, skipping the identifiers of test parts and sections. Its outcome
/// [`SCORE`], and the outcome named by each test part and section, is the sum
/// of those of the items presented in it, declared for the view `candidate`
/// where the assembly lets candidates read it, with its label as its
/// `interpretation` (interpretation INT-102 of the conformance suite). A score
/// out of 100 is computed of the test's sum alone. Where the assembly states
/// least scores, its outcome [`PASS`] says whether every score with one
/// reaches it. Where the assembly states scores by topic, given as `topics`
/// with their identifiers ([`TopicIdentifiers::identify`]), each item
/// reference names its topic as its category, by which their outcomes, after
/// all others, are summed; an item of a question set is summed by the category
/// it has there. Each test part lets the review show solutions and feedback,
/// unless its rules state otherwise.
///
/// # Panics
///
/// Panics if a test part, a section, or a topic has no QTI identifier, or one
/// that is not a QTI identifier, if instructions are no text of a question, or
/// if an item or a question set is not placed.
#[must_use]
pub fn document(
    identifier: Identifier,
    assembly: &Assembly,
    (placed, placed_sets): (&[PlacedItem], &[PlacedSet]),
    maxima: &Maxima,
    topics: Option<(&TopicScores, &TopicIdentifiers)>,
) -> String {
    let mut used = assembly.identifiers();
    let mut categories: Vec<Vec<Identifier>> = topics
        .iter()
        .flat_map(|(scores, identifiers)| {
            scores.topics().map(|topic| {
                let identifier = identifiers.topics.get(topic);
                vec![identifier.expect("each topic has its identifier").clone()]
            })
        })
        .collect();
    // Those of the items of the question sets among them.
    let mut topics_of_items = topics.iter().flat_map(|(scores, _)| &scores.of_items);
    let (mut placed, mut sets) = (placed.iter(), placed_sets.iter());
    let mut placed_section = |stated: &PartSection| match stated {
        PartSection::Stated(stated) => {
            let members = stated.items.iter().map(|_| {
                let placed = placed.next().expect("each item is placed");
                let topic = topics_of_items.next().copied().flatten();
                let identifier = Identifier::try_from(unused("I", &mut used))
                    .expect("a letter and a number are a QTI identifier");
                let category = topic.map(|topic| categories[topic][0].clone());
                item_ref(identifier, href(&placed.path), category)
            });
            let members = members.collect();
            let identifier = identified(stated.qti_identifier.as_deref());
            TestPartSection::Section(Box::new(section(identifier, stated, members)))
        }
        PartSection::QuestionSet(stated) => {
            let set = sets.next().expect("each question set is placed");
            for place in 0..set.stored.question_set.items.len() {
                if let Some(topic) = topics_of_items.next().copied().flatten() {
                    let named = question_sets::reference(&set.stored.qti_identifier, place);
                    categories[topic].push(named);
                }
            }
            let identifier = identified(stated.qti_identifier.as_deref());
            TestPartSection::SectionRef(section_ref(identifier, href(&set.path)))
        }
    };
    let mut titles = titles(assembly, placed_sets);
    let parts = assembly
        .parts
        .iter()
        .map(|stated| {
            let of_sections = titled_by(titles.by_ref().take(stated.sections.len()));
            let title = stated.title.clone().unwrap_or(of_sections);
            let sections = stated.sections.iter().map(&mut placed_section).collect();
            part(assembly, (stated, title), sections)
        })
        .collect();
    let (mut outcome_declarations, mut rules) = outcomes((assembly, placed_sets), maxima);
    if let Some((scores, identifiers)) = topics {
        let without_topic = identifiers.without_topic.as_ref();
        for (declaration, rule) in scores.declared(&categories, without_topic) {
            outcome_declarations.push(declaration);
            rules.push(rule);
        }
    }
    AssessmentTest {
        identifier,
        title: assembly.title.clone(),
        class: None,
        tool_name: None,
        tool_version: None,
        extensions: Vec::new(),
        context_declarations: Vec::new(),
        outcome_declarations,
        time_limits: time_limits(assembly.time_limit_seconds, assembly.least_time_seconds),
        stylesheets: Vec::new(),
        rubric_blocks: instructions(assembly.instructions.as_deref()),
        test_parts: parts,
        outcome_processing: Some(OutcomeProcessing { rules }),
        test_feedbacks: Vec::new(),
    }
    .to_xml()
}

/// The declarations and the rules of the outcomes of the test assembled from
/// `assembly`, which holds the question sets `sets`, but its scores by topic,
/// whose maxima are `maxima`: [`SCORE`], [`PASS`] where it states least
/// scores, and those of each test part and its sections. The rule of [`PASS`]
/// comes last, since it reads every other.
fn outcomes(
    (assembly, sets): (&Assembly, &[PlacedSet]),
    maxima: &Maxima,
) -> (Vec<OutcomeDeclaration>, Vec<OutcomeRule>) {
    let score = Identifier::from_static(SCORE);
    let shown = assembly.scores_shown.as_ref();
    let label = shown.map(|shown| shown.total_label.as_str());
    let mut titles = titles(assembly, sets);
    let mut reached: Vec<Expression> = assembly
        .pass_score
        .map(|least| reaches(score.clone(), least))
        .into_iter()
        .collect();
    let points = sum_of([scores_of(every_item())]);
    let points = match assembly.score_scale {
        ScoreScale::Points => points,
        ScoreScale::OutOf100 => out_of_100(points),
    };
    let total = OutcomeDeclaration {
        mastery_value: assembly.pass_score.map(Lexical::new),
        ..score_declaration(score, maxima.test, label)
    };
    let mut outcomes = vec![scored(total, points)];
    for (stated, (maximum, section_maxima)) in assembly.parts.iter().zip(&maxima.parts) {
        let part = identified(stated.qti_identifier.as_deref());
        let sections = stated
            .sections
            .iter()
            .zip(section_maxima)
            .zip(titles.by_ref())
            .map(|((section, maximum), title)| {
                let identifier = identified(section.qti_identifier());
                let least = section.pass_score();
                let is_read = assembly.shows_score_of(section);
                let points = sum_of([scores_of(items_of(&identifier))]);
                let declared = OutcomeDeclaration {
                    view: is_read.then(|| Views(vec![View::Candidate])),
                    interpretation: (is_read || least.is_some()).then(|| title.to_owned()),
                    mastery_value: least.map(Lexical::new),
                    ..score_declaration(identifier, *maximum, None)
                };
                scored(declared, points)
            });
        let sections: Vec<_> = sections.collect();
        let summed = sections
            .iter()
            .map(|(section, _)| items_of(&section.identifier));
        outcomes.push(scored(
            score_declaration(part, *maximum, None),
            sum_of(summed.map(scores_of)),
        ));
        outcomes.extend(sections);
        reached.extend(stated.sections.iter().filter_map(|section| {
            let identifier = identified(section.qti_identifier());
            Some(reaches(identifier, section.pass_score()?))
        }));
    }
    let (mut declarations, mut rules): (Vec<_>, Vec<_>) = outcomes.into_iter().unzip();
    if !reached.is_empty() {
        declarations.insert(1, pass_declaration(assembly.pass_label.as_deref()));
        rules.push(OutcomeRule::SetOutcomeValue(SetValue {
            identifier: Identifier::from_static(PASS),
            expression: Expression::Variadic(VariadicOperator::And, reached),
            location: Location::NOWHERE,
        }));
    }
    (declarations, rules)
}

/// The test part `stated` by `assembly`, titled `title`, which holds
/// `sections`. The time of the only section is that of the test part, since the
/// next opens as the time of the one before ends, and a section whose time has
/// ended keeps its candidates.
fn part(
    assembly: &Assembly,
    (stated, title): (&AssemblyPart, String),
    mut sections: Vec<TestPartSection>,
) -> TestPart {
    let time_limits = match &mut sections[..] {
        [TestPartSection::Section(alone)] => alone.controls.time_limits.take(),
        _ => None,
    };
    TestPart {
        identifier: identified(stated.qti_identifier.as_deref()),
        title: Some(title),
        class: None,
        navigation_mode: match assembly.navigation_mode {
            NavigationMode::Linear => provatia_qti::NavigationMode::Linear,
            NavigationMode::Nonlinear => provatia_qti::NavigationMode::Nonlinear,
        },
        // "In simultaneous mode [...] feedback cannot be seen during the
        // test" (QTI 3.0.1 information model, section 2.8.2); in the other,
        // it is seen as each item is submitted.
        submission_mode: match assembly.explanations_shown {
            ExplanationsShown::AfterTest => SubmissionMode::Simultaneous,
            ExplanationsShown::AfterEachItem => SubmissionMode::Individual,
        },
        extensions: Vec::new(),
        controls: Controls {
            // The examination states whether and when candidates read the
            // explanations and the solutions, and QTI would withhold them.
            item_session_control: Some(session_control(&Rules {
                may_read_explanations: stated.rules.may_read_explanations.or(Some(true)),
                may_read_solutions: stated.rules.may_read_solutions.or(Some(true)),
                ..stated.rules
            })),
            time_limits,
            ..controls(None)
        },
        rubric_blocks: Vec::new(),
        sections,
        test_feedbacks: Vec::new(),
        location: Location::NOWHERE,
    }
}

/// What QTI calls the rules `rules`.
fn session_control(rules: &Rules) -> ItemSessionControl {
    ItemSessionControl {
        max_attempts: rules.tries.map(Lexical::new),
        show_feedback: rules.may_read_explanations.map(Lexical::new),
        allow_review: rules.may_read_again.map(Lexical::new),
        show_solution: rules.may_read_solutions.map(Lexical::new),
        allow_comment: rules.may_comment.map(Lexical::new),
        allow_skipping: rules.may_skip.map(Lexical::new),
        validate_responses: rules.may_be_incomplete.map(|may| Lexical::new(!may)),
    }
}

/// The time limits of a unit of a test that is left after `least` seconds at
/// the earliest and `greatest` at the latest, when it has either.
fn time_limits(greatest: Option<i32>, least: Option<i32>) -> Option<TimeLimits> {
    let seconds = |seconds: Option<i32>| seconds.map(|seconds| Lexical::new(f64::from(seconds)));
    greatest.or(least).map(|_| TimeLimits {
        min_time: seconds(least),
        max_time: seconds(greatest),
        allow_late_submission: None,
    })
}

/// The block that shows the text `stated` to candidates, if it is stated: it
/// runs as its first letter is written, since no language is stated with it.
fn instructions(stated: Option<&str>) -> Vec<TestRubricBlock> {
    let block = stated.map(|markup| TestRubricBlock {
        rubric_use: Some(RubricUse::Defined(DefinedRubricUse::Instructions)),
        view: Views(vec![View::Candidate]),
        attributes: CommonAttributes {
            dir: Some(Direction::Auto),
            ..CommonAttributes::default()
        },
        stylesheets: Vec::new(),
        content_body: FlowStatic::read_all(markup)
            .expect("the instructions of an assembly are a text of a question"),
        catalog_info: None,
        printed_variable: None,
    });
    block.into_iter().collect()
}

/// The sum of `maxima`, or `None` when one is not known.
fn sum(maxima: impl IntoIterator<Item = Option<f64>>) -> Option<f64> {
    let maxima: Option<Vec<f64>> = maxima.into_iter().collect();
    maxima.map(|maxima| decimal::sum(&maxima))
}

/// The QTI identifier of a test part or a section of an identified
/// assembly.
fn identified(identifier: Option<&str>) -> Identifier {
    identifier
        .and_then(|identifier| Identifier::try_from(identifier.to_owned()).ok())
        .expect("an identified assembly names each test part and section by a QTI identifier")
}

/// The declaration of the outcome `identifier`, a score whose normal
/// maximum is `maximum` when given, for the view `candidate`, interpreted
/// as `candidate_label`, where that is given.
fn score_declaration(
    identifier: Identifier,
    maximum: Option<f64>,
    candidate_label: Option<&str>,
) -> OutcomeDeclaration {
    OutcomeDeclaration {
        identifier,
        cardinality: Cardinality::Single,
        base_type: Some(BaseType::Float),
        view: candidate_label.map(|_| Views(vec![View::Candidate])),
        interpretation: candidate_label.map(str::to_owned),
        long_interpretation: None,
        normal_maximum: maximum.map(Lexical::new),
        normal_minimum: None,
        mastery_value: None,
        external_scored: None,
        variable_identifier_ref: None,
        default_value: None,
        lookup_table: None,
        location: Location::NOWHERE,
    }
}

/// The declaration of the outcome [`PASS`], which candidates read by
/// `label`, or in their own language without one.
fn pass_declaration(label: Option<&str>) -> OutcomeDeclaration {
    OutcomeDeclaration {
        base_type: Some(BaseType::Boolean),
        view: Some(Views(vec![View::Candidate])),
        ..score_declaration(Identifier::from_static(PASS), None, label)
    }
}

/// The value of the outcome `identifier`.
fn variable(identifier: Identifier) -> Expression {
    Expression::Variable(Variable {
        identifier,
        weight_identifier: None,
        location: Location::NOWHERE,
    })
}

/// Whether the outcome `identifier`, a score, is `least` or more.
fn reaches(identifier: Identifier, least: f64) -> Expression {
    Expression::Binary(
        BinaryOperator::Gte,
        Box::new([variable(identifier), number(least)]),
        Location::NOWHERE,
    )
}

/// The number `number`.
fn number(number: f64) -> Expression {
    Expression::BaseValue(Lexical::new(Single::Float(number)))
}

/// Every item of a test.
const fn every_item() -> ItemSubset {
    ItemSubset {
        section_identifier: None,
        include_category: None,
        exclude_category: None,
        location: Location::NOWHERE,
    }
}

/// The items of the section `section`.
fn items_of(section: &Identifier) -> ItemSubset {
    ItemSubset {
        section_identifier: Some(section.clone()),
        ..every_item()
    }
}

/// The `SCORE`s of the items presented of `items`.
fn scores_of(items: ItemSubset) -> Expression {
    Expression::TestVariables(TestVariables {
        items,
        variable_identifier: Identifier::from_static(SCORE),
        weight_identifier: None,
        base_type: None,
    })
}

/// The sum of `terms`.
fn sum_of(terms: impl IntoIterator<Item = Expression>) -> Expression {
    Expression::Sum(terms.into_iter().collect())
}

/// What `points`, those of every item presented, are out of 100: of the maxima
/// of the items selected for the candidate, whether presented yet or not.
fn out_of_100(points: Expression) -> Expression {
    let most = sum_of([Expression::OutcomeMaximum(OutcomeBound {
        items: every_item(),
        outcome_identifier: Identifier::from_static(SCORE),
        weight_identifier: None,
    })]);
    let hundredfold =
        Expression::Variadic(VariadicOperator::Product, vec![number(FULL_SCORE), points]);
    let share = Expression::Binary(
        BinaryOperator::Divide,
        Box::new([hundredfold, most]),
        Location::NOWHERE,
    );
    let rounded = Expression::RoundTo(RoundTo {
        rounding_mode: RoundingMode::DecimalPlaces,
        figures: NumberOrVariable::Number(Lexical::new(2)),
        operand: Box::new(share),
        location: Location::NOWHERE,
    });
    Expression::Variadic(VariadicOperator::Max, vec![number(0.0), rounded])
}

/// The outcome `declared`, a score, with the rule that sets it to `points`.
fn scored(declared: OutcomeDeclaration, points: Expression) -> (OutcomeDeclaration, OutcomeRule) {
    let rule = OutcomeRule::SetOutcomeValue(SetValue {
        identifier: declared.identifier.clone(),
        expression: points,
        location: Location::NOWHERE,
    });
    (declared, rule)
}

/// The section `identifier` of a test, or of a question set, `stated` by its
/// assembly, which holds `members`.
pub(in crate::content) fn section(
    identifier: Identifier,
    stated: &AssemblySection,
    members: Vec<SectionMember>,
) -> AssessmentSection {
    AssessmentSection {
        identifier,
        title: stated.title.clone(),
        required: None,
        fixed: None,
        class: None,
        visible: Lexical::new(true),
        keep_together: None,
        extensions: Vec::new(),
        controls: Controls {
            item_session_control: (stated.rules != Rules::default())
                .then(|| session_control(&stated.rules)),
            ..controls(stated.time_limit_seconds)
        },
        assembly: SectionAssembly::Rules {
            selection: stated.select.map(|select| Selection {
                select: Lexical::new(select),
                with_replacement: None,
                extensions: Vec::new(),
                content: Vec::new(),
                location: Location::NOWHERE,
            }),
            ordering: stated.shuffle.then(|| Ordering {
                shuffle: Some(Lexical::new(true)),
                extensions: Vec::new(),
                content: Vec::new(),
                location: Location::NOWHERE,
            }),
        },
        rubric_blocks: instructions(stated.instructions.as_deref()),
        members,
        location: Location::NOWHERE,
    }
}

/// The relative reference that names `path` from the top of its root, each
/// segment percent-encoded as a URL's, since a path may hold a `%`, a `#`,
/// or a `?`, which a reference reads otherwise.
pub(crate) fn href(path: &str) -> String {
    let mut url = Url::parse("file:///").expect("the top of a file system is a URL");
    url.path_segments_mut()
        .expect("a file URL has path segments")
        .pop_if_empty()
        .extend(path.split('/'));
    url.path().trim_start_matches('/').to_owned()
}

/// Controls that state nothing but the time limit `seconds`, when given.
fn controls(seconds: Option<i32>) -> Controls {
    Controls {
        pre_conditions: Vec::new(),
        branch_rules: Vec::new(),
        item_session_control: None,
        time_limits: time_limits(seconds, None),
    }
}
