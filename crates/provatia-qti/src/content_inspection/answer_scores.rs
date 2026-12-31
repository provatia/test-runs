//! What one answer gives the score of an item, from the worst to the best: a
//! wrong option may take points away, or every option give some. It is read
//! from the response processing and the mappings, without scoring a response.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::{iter, slice};

use super::unmatched_keys::{Offer, can_be_given};
use super::unreached_entries::beginning;
use crate::expression::{
    BinaryOperator, Expression, UnaryOperator, Variable, VariableReference, VariadicOperator,
};
use crate::item::AssessmentItem;
use crate::processing::{
    Condition, OutcomeRule, ResponseRule, Rule, StandardTemplate, TemplateRule, each_rule,
};
use crate::simple_types::{Identifier, Lexical, Shape};
use crate::test::{AssessmentTest, ItemVariableName};
use crate::variable_value::Single;
use crate::variables::{
    BaseType, Cardinality, ExternalScored, LookupTable, MappingAttributes, MatchTableEntry,
    ResponseDeclaration,
};

/// The outcome variable that holds the score of an item.
pub(super) const SCORE: &str = "SCORE";

/// The outcome variable whose value `CC2_match_basic` gives the right answer.
pub(super) const MAXSCORE: &str = "MAXSCORE";

/// What one answer gives the score of an item: an option chosen, a gap filled,
/// or a whole response where nothing less gives anything.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnswerScores {
    /// What the worst answer gives: less than 0 where it takes something away,
    /// and more than 0 where every answer gives something.
    pub minimum: f64,
    /// What the best answer gives.
    pub maximum: f64,
}

/// What an answer takes from the score.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cost {
    /// Nothing.
    Nothing,
    /// Perhaps points: the rules hold what can take some, and do not show when
    /// they do.
    NotShown,
    /// Points.
    Points,
}

/// That a wrong answer to an item, or none, takes points away, or may.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Penalty {
    /// What a wrong answer takes; of several items [`Cost::Points`] where each
    /// that takes some shows it.
    pub wrong_answer: Cost,
    /// What no answer takes; of several items [`Cost::Points`] where one shows
    /// it, and [`Cost::Nothing`] where each does that takes some.
    pub no_answer: Cost,
}

impl Penalty {
    const NONE: Self = Self {
        wrong_answer: Cost::Nothing,
        no_answer: Cost::Nothing,
    };

    /// That of what does not show it, such as an item whose document is not
    /// given.
    pub(super) const UNREAD: Self = Self {
        wrong_answer: Cost::NotShown,
        no_answer: Cost::NotShown,
    };

    /// That of two items together.
    pub(super) fn of_either(one: Option<Self>, other: Option<Self>) -> Option<Self> {
        let (Some(one), Some(other)) = (one, other) else {
            return one.or(other);
        };
        Some(Self {
            wrong_answer: match (one.wrong_answer, other.wrong_answer) {
                (Cost::Nothing, cost) | (cost, Cost::Nothing) => cost,
                (Cost::Points, Cost::Points) => Cost::Points,
                _ => Cost::NotShown,
            },
            no_answer: match (one.no_answer, other.no_answer) {
                (Cost::Points, _) | (_, Cost::Points) => Cost::Points,
                (Cost::Nothing, Cost::Nothing) => Cost::Nothing,
                _ => Cost::NotShown,
            },
        })
    }
}

impl AssessmentTest {
    /// What outcome processing itself may take for a wrong answer, beside what
    /// the `SCORE` of the items does: where it counts wrong answers, subtracts
    /// what the answers change, divides by how many there are, reads one of
    /// `below_0`, the names by which it knows what else the item of each
    /// reference may leave below 0, looks up how many there are in a table that
    /// gives less for more, or holds a number below 0, as a weight of the item
    /// references may be (`weighs_below_0`). An item that was opened and left
    /// unanswered is among the attempted and the wrong ones, so no answer takes
    /// some of `SCORE` where what takes them counts either without the answered
    /// ones, or stands within a condition on the wrong ones. One on those
    /// attempted mostly keeps a share from being divided by 0. Whether a
    /// condition itself takes some, and any other function of what the answers
    /// change, is not read.
    pub(super) fn penalty(
        &self,
        weighs_below_0: bool,
        below_0: &BTreeMap<String, BTreeSet<String>>,
    ) -> Option<Penalty> {
        let processing = self.outcome_processing.as_ref()?;
        let of_any: BTreeSet<_> = below_0.values().flatten().map(String::as_str).collect();
        let mut wrong_may_take = weighs_below_0;
        let mut counts = BTreeMap::new();
        let mut evaluated: Vec<Evaluated<'_>> = Vec::new();
        let mut rules: Vec<_> = (processing.rules.iter().rev())
            .map(|rule| (rule, None, None))
            .collect();
        while let Some((rule, within, around)) = rules.pop() {
            let mut takes = false;
            let expressions = rule.expressions();
            let count = (expressions.iter().filter_map(|of| counted(of, &counts))).max();
            for expression in expressions {
                expression.visit(&mut |part| match part {
                    Expression::NumberIncorrect(_) => wrong_may_take = true,
                    Expression::Binary(BinaryOperator::Subtract, operands, _) => {
                        takes |= stated(&operands[1]).is_none();
                    }
                    Expression::Binary(
                        BinaryOperator::Divide | BinaryOperator::IntegerDivide,
                        operands,
                        _,
                    ) => takes |= counted(&operands[1], &counts).is_some(),
                    Expression::TestVariables(of) => {
                        takes |= of_any.contains(of.variable_identifier.as_str());
                    }
                    Expression::Variable(of) => takes |= self.is_below_0(&of.identifier, below_0),
                    Expression::Default(of)
                    | Expression::MapResponse(of)
                    | Expression::MapResponsePoint(of) => {
                        takes |= self.is_below_0(&of.identifier, below_0);
                    }
                    part => takes |= stated(part).is_some_and(|number| number < 0.0),
                });
            }
            if count.is_some() {
                takes |= self.looked_up_in(rule).is_some_and(falls);
            }
            let around = around.or(count.filter(|count| *count == Count::Wrong));
            let count = count.or(around);
            if let (Some((_, set)), Some(count)) = (rule.set(), count) {
                counts.insert(&set.identifier, count);
            }
            wrong_may_take |= takes;
            let held = rule.held().into_iter().rev();
            rules.extend(held.map(|rule| (rule, Some(evaluated.len()), around)));
            evaluated.push(Evaluated {
                rule,
                within,
                takes_for_none: takes && count >= Some(Count::Attempted),
            });
        }
        wrong_may_take.then(|| Penalty {
            no_answer: if none_takes_of_score(&evaluated) {
                Cost::Points
            } else {
                Cost::NotShown
            },
            ..Penalty::UNREAD
        })
    }

    /// The table in which `rule` looks up what it sets, if it does.
    fn looked_up_in(&self, rule: &OutcomeRule) -> Option<&LookupTable> {
        let OutcomeRule::LookupOutcomeValue(set) = rule else {
            return None;
        };
        let declared = self.outcome_declaration(&set.identifier)?;
        declared.lookup_table.as_ref()
    }

    /// Whether the variable `identifier` is an outcome of the test that begins
    /// below 0, or that of an item and one of `below_0`.
    fn is_below_0(
        &self,
        identifier: &Identifier,
        below_0: &BTreeMap<String, BTreeSet<String>>,
    ) -> bool {
        let begins = (self.outcome_declaration(identifier))
            .and_then(|outcome| outcome.default_value.as_ref()?.values.first())
            .and_then(|begun| numeric(begun.value.value()));
        let of_item = ItemVariableName::of(identifier, |name| below_0.contains_key(name));
        begins.is_some_and(|number| number < 0.0)
            || of_item.is_some_and(|of| below_0[of.reference].contains(of.variable))
    }
}

impl AssessmentItem {
    /// What a wrong answer to the item takes, and no answer. A wrong one takes
    /// points where one of the [`Self::answer_scores`] begins below 0, unless
    /// the whole response cannot give less than 0, and where the whole answer
    /// may give less than none does; and may, where there are no such scores
    /// and response processing holds what can give less than 0. `None`
    /// where neither takes any, and where a person or another program gives the
    /// `SCORE`: they see what is wrong.
    #[must_use]
    pub fn penalty(&self) -> Option<Penalty> {
        let score = self.outcome_declaration(&Identifier::from_static(SCORE));
        if score.is_some_and(|score| score.external_scored.is_some()) {
            return None;
        }
        let blank = self.blank_score();
        let takes = |read: &[AnswerScores]| {
            let least = read.iter().map(|scores| scores.minimum);
            least.clone().any(|score| score < 0.0)
                || blank.is_some_and(|blank| least.sum::<f64>() < blank)
        };
        let wrong_answer = match self.scores_by_response(Answer::Whole) {
            Some(read) if takes(&read) => Cost::Points,
            None if self.may_give_less_than_nothing() => Cost::NotShown,
            _ => Cost::Nothing,
        };
        let no_answer = match blank {
            Some(score) if score < 0.0 => Cost::Points,
            None if wrong_answer != Cost::Nothing || self.may_give_less_than_nothing() => {
                Cost::NotShown
            }
            _ => Cost::Nothing,
        };
        let penalty = Penalty {
            wrong_answer,
            no_answer,
        };
        (penalty != Penalty::NONE).then_some(penalty)
    }

    /// The outcomes beside `SCORE` that response processing may leave below 0,
    /// and the responses that a mapping may give less than 0, which a test may
    /// count.
    pub(super) fn others_below_0(&self) -> Vec<Identifier> {
        let outcomes = self.outcomes_below_0().into_iter();
        let offers = Offer::of_each(self);
        let responses = self.response_declarations.iter().filter(|response| {
            let is_mapped = response.mapping.is_some();
            let has_areas = response.area_mapping.is_some();
            (is_mapped && !maps_to_no_less(response, offers.get(&response.identifier)))
                || (has_areas && !maps_areas_to_no_less(response))
        });
        (outcomes.filter(|of| of.as_str() != SCORE))
            .chain(responses.map(|response| &response.identifier))
            .cloned()
            .collect()
    }

    /// Whether response processing may leave `SCORE` below 0.
    fn may_give_less_than_nothing(&self) -> bool {
        let Some(processing) = &self.response_processing else {
            return false;
        };
        if processing.used_template().is_some() {
            let areas = (processing.standard_template())
                .filter(|template| *template == StandardTemplate::MapResponsePoint)
                .and_then(|_| self.response_declaration(&Identifier::from_static("RESPONSE")));
            return !areas.is_some_and(maps_areas_to_no_less);
        }
        let mut below = self.outcomes_below_0().into_iter();
        below.any(|of| of.as_str() == SCORE)
    }

    /// The numbers among the outcomes that the rules of response processing may
    /// leave below 0: those that begin there, those that are set to what may be
    /// below, and, where there is one of these, those that are set from an
    /// outcome.
    fn outcomes_below_0(&self) -> BTreeSet<&Identifier> {
        let Some(processing) = &self.response_processing else {
            return BTreeSet::new();
        };
        let numbers: BTreeSet<&Identifier> = (self.outcome_declarations.iter())
            .filter(|of| matches!(of.base_type, Some(BaseType::Float | BaseType::Integer)))
            .map(|of| &of.identifier)
            .collect();
        let offers = Offer::of_each(self);
        let mut below: BTreeSet<_> = (numbers.iter().copied())
            .filter(|of| (self.number_at_start(of.as_str())).is_none_or(|number| number < 0.0))
            .collect();
        let mut from_outcomes = BTreeSet::new();
        each_rule(&processing.rules, &mut |rule| {
            let (set, is_below) = match rule {
                ResponseRule::SetOutcomeValue(set) => {
                    set.expression.visit(&mut |part| {
                        if matches!(part, Expression::Variable(of)
                            if self.outcome_declaration(&of.identifier).is_some())
                        {
                            from_outcomes.insert(&set.identifier);
                        }
                    });
                    let is_below = !self.is_never_below(&set.expression, &offers);
                    (&set.identifier, is_below)
                }
                ResponseRule::LookupOutcomeValue(set) => (&set.identifier, true),
                _ => return,
            };
            if is_below && numbers.contains(set) {
                below.insert(set);
            }
        });
        if !below.is_empty() {
            below.extend(from_outcomes.intersection(&numbers));
        }
        below
    }

    /// Whether the number that `value` is cannot be below 0, where no outcome
    /// that it reads is.
    fn is_never_below(&self, value: &Expression, offers: &HashMap<&Identifier, Offer<'_>>) -> bool {
        match value {
            Expression::BaseValue(_) => stated(value).is_some_and(|number| number >= 0.0),
            Expression::Variable(of) => self.outcome_declaration(&of.identifier).is_some(),
            Expression::MapResponse(of) => (self.response_declaration(&of.identifier))
                .is_some_and(|response| maps_to_no_less(response, offers.get(&of.identifier))),
            Expression::MapResponsePoint(of) => {
                (self.response_declaration(&of.identifier)).is_some_and(maps_areas_to_no_less)
            }
            Expression::Sum(_)
            | Expression::Variadic(
                VariadicOperator::Max | VariadicOperator::Min | VariadicOperator::Product,
                _,
            )
            | Expression::Binary(BinaryOperator::Divide, ..)
            | Expression::Unary(
                UnaryOperator::IntegerToFloat | UnaryOperator::Round | UnaryOperator::Truncate,
                _,
            ) => (value.operands().iter()).all(|operand| self.is_never_below(operand, offers)),
            _ => false,
        }
    }

    /// The `SCORE` of an attempt that answers nothing, if the item shows it;
    /// not where a response begins with a value of its own.
    fn blank_score(&self) -> Option<f64> {
        let mut responses = self.response_declarations.iter();
        if responses.any(|response| {
            response.default_value.is_some() || self.template_begins(response.identifier.as_str())
        }) {
            return None;
        }
        let processing = self.response_processing.as_ref()?;
        match processing.standard_template() {
            Some(StandardTemplate::MatchBasic) => self.number_at_start(SCORE),
            // The others give 0 themselves where the response is NULL.
            Some(_) => Some(0.0),
            None => {
                let mut score = self.number_at_start(SCORE)?;
                for rule in processing.rules.iter().filter(|rule| may_score(rule)) {
                    let rules = match rule {
                        ResponseRule::ResponseCondition(of) => self.rules_for_blank(of)?,
                        rule => slice::from_ref(rule),
                    };
                    score = self.scored_by(rules, score)?;
                }
                Some(score)
            }
        }
    }

    /// The score of an attempt that answers nothing after `rules`, which each
    /// set it to what [`Self::number_for_blank`] reads, from `score`.
    fn scored_by(&self, rules: &[ResponseRule], mut score: f64) -> Option<f64> {
        for rule in rules.iter().filter(|rule| may_score(rule)) {
            let ResponseRule::SetOutcomeValue(set) = rule else {
                return None;
            };
            score = self.number_for_blank(&set.expression, Some(score))?;
        }
        Some(score)
    }

    /// The rules of `condition` for an attempt that answers nothing, if it
    /// shows them: those of the first branch that asks whether a response is
    /// NULL, or those of the last, where no test before is true.
    fn rules_for_blank<'i>(
        &self,
        condition: &'i Condition<ResponseRule>,
    ) -> Option<&'i [ResponseRule]> {
        for branch in iter::once(&condition.if_branch).chain(&condition.else_if_branches) {
            match asks_for_null(&branch.expression) {
                Some((of, is_for_blank)) if self.is_response(of) => {
                    if is_for_blank {
                        return Some(&branch.rules);
                    }
                }
                None if self.is_untrue_of_blank(&branch.expression) => {}
                _ => return None,
            }
        }
        Some(condition.else_branch.as_deref().unwrap_or_default())
    }

    /// Whether `test` is not true where every response is NULL: a comparison
    /// with one of them is NULL, and points that a mapping has to reach are
    /// not reached.
    fn is_untrue_of_blank(&self, test: &Expression) -> bool {
        match test {
            Expression::Variadic(VariadicOperator::And, tests) => {
                tests.iter().any(|test| self.is_untrue_of_blank(test))
            }
            Expression::Variadic(VariadicOperator::Or, tests) => {
                tests.iter().all(|test| self.is_untrue_of_blank(test))
            }
            Expression::Binary(BinaryOperator::Gte, operands, _) => {
                let [points, least] = &**operands;
                let given = self.number_for_blank(points, None).zip(stated(least));
                given.is_some_and(|(given, least)| given < least)
            }
            Expression::Binary(..)
            | Expression::Equal(_)
            | Expression::EqualRounded(_)
            | Expression::PatternMatch(_)
            | Expression::StringMatch(_)
            | Expression::Substring(_) => {
                let mut operands = test.operands().iter();
                operands.any(|operand| self.is_response(operand))
            }
            _ => false,
        }
    }

    /// The number that `value` is where every response is NULL, and `SCORE` is
    /// `score` so far.
    fn number_for_blank(&self, value: &Expression, score: Option<f64>) -> Option<f64> {
        let of_each = |terms: &[Expression]| -> Option<Vec<f64>> {
            let terms = terms.iter();
            terms
                .map(|term| self.number_for_blank(term, score))
                .collect()
        };
        match value {
            Expression::Variable(so_far) if so_far.identifier.as_str() == SCORE => score,
            Expression::Sum(terms) => Some(of_each(terms)?.iter().sum()),
            Expression::Binary(BinaryOperator::Subtract, terms, _) => of_each(&terms[..])?
                .into_iter()
                .reduce(|from, taken| from - taken),
            Expression::MapResponse(of) => blank_mapped(self.response_declaration(&of.identifier)?),
            value => stated(value),
        }
    }

    fn is_response(&self, expression: &Expression) -> bool {
        matches!(expression, Expression::Variable(variable)
            if self.response_declaration(&variable.identifier).is_some())
    }

    /// What one answer to the item gives its outcome variable `SCORE`: one
    /// range, or several, each once, where its responses are scored
    /// otherwise, without those that give nothing beside others. What no
    /// answer gives, by a branch for a response that is NULL, is left out,
    /// and so are the bounds of what several answers to one response give.
    ///
    /// They are read of the standard response processing templates, of the
    /// declared range of a score from outside, and of rules that each set the
    /// score, or add to it, a number or a mapping: under one test at most,
    /// beside a branch for no answer or, after the test, for any. Any other
    /// rule, and two for one choice, do not show what every answer gives, and
    /// none are returned.
    ///
    /// ```
    /// use provatia_qti::AssessmentItem;
    ///
    /// let item = AssessmentItem::read(
    ///     r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="queue" title="In a queue" time-dependent="false">
    ///   <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    ///     <qti-mapping>
    ///       <qti-map-entry map-key="A" mapped-value="1"/>
    ///       <qti-map-entry map-key="B" mapped-value="5"/>
    ///     </qti-mapping>
    ///   </qti-response-declaration>
    ///   <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
    ///   <qti-item-body>
    ///     <qti-choice-interaction response-identifier="RESPONSE">
    ///       <qti-simple-choice identifier="A">I push past.</qti-simple-choice>
    ///       <qti-simple-choice identifier="B">I wait.</qti-simple-choice>
    ///     </qti-choice-interaction>
    ///   </qti-item-body>
    ///   <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response.xml"/>
    /// </qti-assessment-item>"#,
    /// )?;
    /// let [scores] = item.answer_scores()[..] else { panic!("one range") };
    /// assert_eq!((scores.minimum, scores.maximum), (1.0, 5.0));
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn answer_scores(&self) -> Vec<AnswerScores> {
        let mut distinct = Vec::new();
        for scores in self.scores_by_response(Answer::Part).unwrap_or_default() {
            if !distinct.contains(&scores) {
                distinct.push(scores);
            }
        }
        distinct
    }

    /// Whether an answer can give the item's outcome variable `SCORE` a part of
    /// the greatest score it declares, a number between 0 and its
    /// `normal-maximum`, so that right and wrong do not say all of an answer.
    ///
    /// The numbers are those that a standard response processing template
    /// gives, and those that a rule sets the score to or adds to it: one it
    /// writes, or one of a mapping or of a lookup table. A score from outside
    /// may be any number. Where a rule sets the score anew after another
    /// scored, the document does not show what remains, and this is false.
    ///
    /// ```
    /// use provatia_qti::AssessmentItem;
    ///
    /// let item = |greatest: u32| {
    ///     AssessmentItem::read(&format!(
    ///         r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moon" title="The moon" time-dependent="false">
    ///   <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string">
    ///     <qti-correct-response><qti-value>Phobos</qti-value></qti-correct-response>
    ///   </qti-response-declaration>
    ///   <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="{greatest}"/>
    ///   <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
    /// </qti-assessment-item>"#
    ///     ))
    /// };
    /// assert!(!item(1)?.scores_in_part());
    /// // The template gives the right answer 1 point of the 2.
    /// assert!(item(2)?.scores_in_part());
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn scores_in_part(&self) -> bool {
        let Some(score) = self.outcome_declaration(&Identifier::from_static(SCORE)) else {
            return false;
        };
        let Some(greatest) = score.normal_maximum.as_ref().map(number) else {
            return false;
        };
        if score.external_scored.is_some() {
            return greatest > 0.0;
        }
        let mut given = self.numbers_given().into_iter();
        given.any(|number| number > 0.0 && number < greatest)
    }

    /// The numbers that response processing gives an answer, as far as the
    /// item shows them.
    fn numbers_given(&self) -> Vec<f64> {
        let Some(processing) = &self.response_processing else {
            return Vec::new();
        };
        let reading = Reading {
            item: self,
            offers: Offer::of_each(self),
            of: Answer::Part,
        };
        let response = Identifier::from_static("RESPONSE");
        let from_start = self.number_at_start(SCORE);
        match processing.standard_template() {
            Some(StandardTemplate::MatchCorrect) => vec![1.0],
            Some(StandardTemplate::MatchBasic) => {
                let right = self.number_at_start(MAXSCORE);
                right.into_iter().chain(from_start).collect()
            }
            Some(StandardTemplate::MapResponse | StandardTemplate::MapResponseFeedback) => {
                reading.mapped_numbers(&response)
            }
            Some(StandardTemplate::MapResponsePoint) => reading.point_numbers(&response),
            None if from_start == Some(0.0) => reading.numbers(&processing.rules),
            None => Vec::new(),
        }
    }

    /// What an answer to each response gives, `of` it or a part, if the item
    /// shows it.
    fn scores_by_response(&self, of: Answer) -> Option<Vec<AnswerScores>> {
        let score = self.outcome_declaration(&Identifier::from_static(SCORE))?;
        if let Some(scorer) = score.external_scored {
            let least = score.normal_minimum.as_ref().map(number);
            let by_default = (scorer == ExternalScored::Human).then_some(0.0);
            let minimum = least.or(by_default)?;
            let maximum = number(score.normal_maximum.as_ref()?);
            return Some(vec![AnswerScores { minimum, maximum }]);
        }
        let reading = Reading {
            item: self,
            offers: Offer::of_each(self),
            of,
        };
        let processing = self.response_processing.as_ref()?;
        let from_start = self.number_at_start(SCORE);
        match processing.standard_template() {
            Some(StandardTemplate::MatchCorrect) => {
                Some(vec![AnswerScores::NOTHING.or(AnswerScores::only(1.0))])
            }
            Some(StandardTemplate::MatchBasic) => {
                let right = AnswerScores::only(self.number_at_start(MAXSCORE)?);
                Some(vec![right.or(AnswerScores::only(from_start?))])
            }
            Some(StandardTemplate::MapResponse | StandardTemplate::MapResponseFeedback) => {
                Some(vec![reading.mapped(&Identifier::from_static("RESPONSE"))?])
            }
            None if from_start == Some(0.0) => reading.rules(&processing.rules),
            Some(StandardTemplate::MapResponsePoint) | None => None,
        }
    }

    /// Whether template processing gives `variable`, a response or an outcome,
    /// the value it begins with.
    fn template_begins(&self, variable: &str) -> bool {
        let mut is_set = false;
        if let Some(processing) = &self.template_processing {
            each_rule(&processing.rules, &mut |rule| {
                is_set |= matches!(rule, TemplateRule::SetDefaultValue(set) if set.identifier.as_str() == variable);
            });
        }
        is_set
    }

    /// The number that the outcome variable `outcome` holds before response
    /// processing: 0 where it declares none, and not known where template
    /// processing sets one.
    pub(super) fn number_at_start(&self, outcome: &str) -> Option<f64> {
        let mut declared = self
            .outcome_declarations
            .iter()
            .filter(|_| !self.template_begins(outcome));
        let declaration = declared.find(|of| of.identifier.as_str() == outcome)?;
        let Some(default) = &declaration.default_value else {
            return Some(0.0);
        };
        numeric(default.values.first()?.value.value())
    }
}

impl AnswerScores {
    const NOTHING: Self = Self::only(0.0);

    const fn only(number: f64) -> Self {
        Self {
            minimum: number,
            maximum: number,
        }
    }

    /// What the mapping of `declaration` gives one value that a candidate can
    /// give the interaction of `offer`. Where an answer is one of options that
    /// are all mapped, the default is out of reach.
    pub(super) fn mapped(
        declaration: &ResponseDeclaration,
        offer: Option<&Offer<'_>>,
    ) -> Option<Self> {
        let given = mapped_numbers(declaration, offer)?.into_iter();
        given.map(Self::only).reduce(Self::or)
    }

    /// The least and the greatest of these and `other`.
    fn or(self, other: Self) -> Self {
        Self {
            minimum: self.minimum.min(other.minimum),
            maximum: self.maximum.max(other.maximum),
        }
    }
}

/// What a rule gives an answer, and whether it adds that to the score so far.
struct Given {
    scores: AnswerScores,
    adds: bool,
}

/// The response variables that a rule compares or maps.
type Responses<'i> = BTreeSet<&'i Identifier>;

/// What of a response a mapping is read for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    /// One option chosen, or one gap filled.
    Part,
    /// All of it, within the bounds of the mapping.
    Whole,
}

/// An item whose response processing is read. What does not show what every
/// answer gets is `None`.
struct Reading<'i> {
    item: &'i AssessmentItem,
    offers: HashMap<&'i Identifier, Offer<'i>>,
    of: Answer,
}

impl<'i> Reading<'i> {
    /// What `rules` give one after the other, each for responses of its own:
    /// an option of a choice that one leaves at 0 may score by the next.
    fn rules(&self, rules: &'i [ResponseRule]) -> Option<Vec<AnswerScores>> {
        let mut given = Vec::new();
        let mut scored = Responses::new();
        for rule in rules.iter().filter(|rule| may_score(rule)) {
            let mut responses = Responses::new();
            let Given { scores, adds } = match rule {
                ResponseRule::ResponseCondition(of) => self.condition(of, &mut responses)?,
                rule => self.branch(slice::from_ref(rule), &mut responses)?,
            };
            if !adds && !given.is_empty() {
                return None;
            }
            if scores != AnswerScores::NOTHING {
                let mut choices = responses.iter().filter(|response| self.is_choice(response));
                if responses.is_empty() || !choices.all(|choice| scored.insert(choice)) {
                    return None;
                }
                given.push(scores);
            }
        }
        if given.is_empty() {
            given.push(AnswerScores::NOTHING);
        }
        Some(given)
    }

    fn is_choice(&self, response: &Identifier) -> bool {
        let declaration = self.item.response_declaration(response);
        self.offers.contains_key(response)
            && declaration.is_some_and(|of| of.cardinality != Cardinality::Ordered)
    }

    /// What the branch for the answers that pass a test and the one for the
    /// others give, beside one for no answer, or the one for the others alone
    /// after that.
    fn condition(
        &self,
        condition: &'i Condition<ResponseRule>,
        responses: &mut Responses<'i>,
    ) -> Option<Given> {
        let first = &condition.if_branch;
        let mut others = condition.else_branch.as_deref().unwrap_or_default();
        let (blank, test) = match &condition.else_if_branches[..] {
            [] => match asks_for_null(&first.expression) {
                Some((of, true)) => (Some(of), None),
                _ => (None, Some(first)),
            },
            [second] => {
                let asked = [first, second].map(|branch| asks_for_null(&branch.expression));
                match asked {
                    [Some((of, true)), None] => (Some(of), Some(second)),
                    [None, Some((of, is_for_blank))] => {
                        if !is_for_blank {
                            // What follows is for no answer alone.
                            others = &second.rules;
                        }
                        (Some(of), Some(first))
                    }
                    _ => return None,
                }
            }
            _ => return None,
        };
        if let Some(response) = blank {
            self.compared(response, responses)?;
        }
        if let Some(test) = test {
            self.compared(&test.expression, responses)?;
        }
        let compared = responses.len();
        let mut given = self.branch(others, responses)?;
        if let Some(test) = test {
            let passed = self.branch(&test.rules, responses)?;
            given.scores = given.scores.or(passed.scores);
            given.adds &= passed.adds;
        }
        let is_of_one = compared == 1 || blank.is_none();
        (is_of_one && responses.len() == compared).then_some(given)
    }

    /// Adds the responses that `test` compares to `responses`. It may read
    /// nothing else, nor ask whether one is NULL, which every answer passes or
    /// none.
    fn compared(&self, test: &'i Expression, responses: &mut Responses<'i>) -> Option<()> {
        match test {
            Expression::Unary(UnaryOperator::IsNull, _) => return None,
            Expression::Variable(Variable { identifier, .. })
            | Expression::Correct(VariableReference { identifier, .. })
            | Expression::MapResponse(VariableReference { identifier, .. }) => {
                self.item.response_declaration(identifier)?;
                responses.insert(identifier);
            }
            _ => {}
        }
        let mut operands = test.operands().iter();
        operands.try_for_each(|operand| self.compared(operand, responses))
    }

    /// What `rules` give, of which one at most scores, without a condition.
    fn branch(&self, rules: &'i [ResponseRule], responses: &mut Responses<'i>) -> Option<Given> {
        let mut scoring = rules.iter().filter(|rule| may_score(rule));
        let value = match (scoring.next(), scoring.next()) {
            (None, _) => {
                let scores = AnswerScores::NOTHING;
                return Some(Given { scores, adds: true });
            }
            (Some(ResponseRule::SetOutcomeValue(set)), None) => &set.expression,
            _ => return None,
        };
        let (value, adds) = match value {
            Expression::Sum(terms) => match &terms[..] {
                [Expression::Variable(so_far), value] if so_far.identifier.as_str() == SCORE => {
                    (value, true)
                }
                _ => return None,
            },
            value => (value, false),
        };
        let scores = match value {
            value @ Expression::BaseValue(_) => AnswerScores::only(stated(value)?),
            Expression::MapResponse(of) => {
                responses.insert(&of.identifier);
                self.mapped(&of.identifier)?
            }
            _ => return None,
        };
        Some(Given { scores, adds })
    }

    fn mapped(&self, response: &Identifier) -> Option<AnswerScores> {
        let declaration = self.item.response_declaration(response)?;
        let offer = self.offers.get(response);
        let scores = AnswerScores::mapped(declaration, offer)?;
        Some(match self.of {
            Answer::Part => scores,
            Answer::Whole => AnswerScores {
                minimum: least_mapped(declaration, offer)?,
                ..scores
            },
        })
    }

    /// The numbers that `rules` set the score to or add to it, none where one
    /// sets it anew after another.
    fn numbers(&self, rules: &'i [ResponseRule]) -> Vec<f64> {
        let mut numbers = Vec::new();
        let mut is_scored = false;
        for rule in rules {
            let (mut scores, mut sets_anew) = (false, false);
            each_rule([rule], &mut |rule| match rule {
                ResponseRule::SetOutcomeValue(set) if set.identifier.as_str() == SCORE => {
                    scores = true;
                    sets_anew |= !self.add_numbers(&set.expression, &mut numbers);
                }
                ResponseRule::LookupOutcomeValue(set) if set.identifier.as_str() == SCORE => {
                    (scores, sets_anew) = (true, true);
                    numbers.extend(self.table_numbers());
                }
                _ => {}
            });
            if is_scored && sets_anew {
                return Vec::new();
            }
            is_scored |= scores;
        }
        numbers
    }

    /// Adds what the expression `value` gives the score to `numbers`, and
    /// returns whether it adds that to the score so far.
    fn add_numbers(&self, value: &Expression, numbers: &mut Vec<f64>) -> bool {
        match value {
            Expression::Variable(so_far) => return so_far.identifier.as_str() == SCORE,
            Expression::Sum(terms) => {
                let mut adds = false;
                for term in terms {
                    adds |= self.add_numbers(term, numbers);
                }
                return adds;
            }
            Expression::BaseValue(value) => numbers.extend(numeric(value.value())),
            Expression::MapResponse(of) => numbers.extend(self.mapped_numbers(&of.identifier)),
            Expression::MapResponsePoint(of) => numbers.extend(self.point_numbers(&of.identifier)),
            _ => {}
        }
        false
    }

    /// What the mapping of `response` gives an answer of one value, and one
    /// that has, beside a value worth points, the option that takes the
    /// fewest away.
    fn mapped_numbers(&self, response: &Identifier) -> Vec<f64> {
        let Some(declaration) = self.item.response_declaration(response) else {
            return Vec::new();
        };
        let offer = self.offers.get(response);
        let alone = mapped_numbers(declaration, offer).unwrap_or_default();
        let taken = offer.and_then(|offer| fewest_taken(declaration, offer));
        let beside = taken.into_iter().flat_map(|taken| {
            let worth = alone.iter().filter(|number| **number > 0.0);
            worth.map(move |number| number + taken)
        });
        let given = alone.iter().copied().chain(beside);
        given.map(|sum| bounded(declaration, sum)).collect()
    }

    /// What the area mapping of `response` gives an answer of one point, in
    /// each of its areas and in none.
    fn point_numbers(&self, response: &Identifier) -> Vec<f64> {
        let declaration = self.item.response_declaration(response);
        let mapped = declaration.and_then(|of| Some((of.cardinality, of.area_mapping.as_ref()?)));
        let Some((cardinality, mapping)) = mapped else {
            return Vec::new();
        };
        let (areas, attributes) = (&mapping.entries, &mapping.attributes);
        let covers_all = areas.iter().any(|area| area.shape == Shape::Default);
        let outside = attributes.default_value.as_ref().map_or(0.0, number);
        let given = areas.iter().map(|area| number(&area.mapped_value));
        given
            .chain((!covers_all).then_some(outside))
            .map(|given| match cardinality {
                Cardinality::Single => given,
                _ => within_bounds(attributes, given),
            })
            .collect()
    }

    /// The numbers of the lookup table of the score.
    fn table_numbers(&self) -> Vec<f64> {
        let score = self
            .item
            .outcome_declaration(&Identifier::from_static(SCORE));
        let targets: Vec<&String> = match score.and_then(|score| score.lookup_table.as_ref()) {
            Some(LookupTable::MatchTable(table)) => table
                .entries
                .iter()
                .map(|entry| &entry.target_value)
                .collect(),
            Some(LookupTable::InterpolationTable(table)) => table
                .entries
                .iter()
                .map(|entry| &entry.target_value)
                .collect(),
            None => Vec::new(),
        };
        let numbers = targets
            .into_iter()
            .filter_map(|target| target.trim().parse().ok());
        numbers.collect()
    }
}

/// What the mapping of `declaration` gives each value that a candidate can
/// give the interaction of `offer`, and any other. Where an answer is one of
/// options that are all mapped, the default is out of reach.
fn mapped_numbers(
    declaration: &ResponseDeclaration,
    offer: Option<&Offer<'_>>,
) -> Option<Vec<f64>> {
    let mapping = declaration.mapping.as_ref()?;
    let is_whole = declaration.cardinality == Cardinality::Single
        || offer.is_some_and(|offer| offer.most == 1);
    let entries = mapping.entries.iter();
    let mapped = entries.clone().map(|entry| &entry.map_key[..]).collect();
    let is_each_mapped = is_whole && offer.is_some_and(|offer| offer.is_within(&mapped));
    let default = mapping
        .attributes
        .default_value
        .as_ref()
        .map_or(0.0, number);
    let given = entries.filter(|entry| can_be_given(offer, &entry.map_key));
    let numbers = given
        .map(|entry| number(&entry.mapped_value))
        .chain((!is_each_mapped).then_some(default));
    let counted = numbers.map(|number| {
        if is_whole {
            bounded(declaration, number)
        } else {
            number
        }
    });
    Some(counted.collect())
}

/// The fewest points that the mapping of `declaration` takes away for one of
/// the options of `offer`, as a number below 0, where an answer holds several.
fn fewest_taken(declaration: &ResponseDeclaration, offer: &Offer<'_>) -> Option<f64> {
    let is_container = declaration.cardinality != Cardinality::Single;
    let mapping = declaration.mapping.as_ref();
    let mapping = mapping.filter(|_| is_container && offer.takes_several_options())?;
    let entries = mapping.entries.iter();
    let mapped = entries.clone().map(|entry| &entry.map_key[..]).collect();
    let default = mapping.attributes.default_value.as_ref();
    entries
        .filter(|entry| offer.holds(&entry.map_key))
        .map(|entry| &entry.mapped_value)
        .chain(default.filter(|_| !offer.is_within(&mapped)))
        .map(number)
        .filter(|given| *given < 0.0)
        .reduce(f64::max)
}

/// The least that the mapping of `declaration` gives a whole response of one
/// value that a candidate can give the interaction of `offer`: its bounds are
/// counted, and its default is out of reach where every option is mapped.
fn least_mapped(declaration: &ResponseDeclaration, offer: Option<&Offer<'_>>) -> Option<f64> {
    let mapping = declaration.mapping.as_ref()?;
    let entries = mapping.entries.iter();
    let mapped = entries.clone().map(|entry| &entry.map_key[..]).collect();
    let is_each_mapped = offer.is_some_and(|offer| offer.is_within(&mapped));
    let default = (mapping.attributes.default_value.as_ref()).map_or(0.0, number);
    let least = entries
        .filter(|entry| can_be_given(offer, &entry.map_key))
        .map(|entry| number(&entry.mapped_value))
        .chain((!is_each_mapped).then_some(default))
        .reduce(f64::min);
    Some(bounded(declaration, least?))
}

/// What the mapping of `declaration` gives no response. NULL maps as an empty
/// container does (interpretation INT-031).
fn blank_mapped(declaration: &ResponseDeclaration) -> Option<f64> {
    let bounds = &declaration.mapping.as_ref()?.attributes;
    let least = bounds.lower_bound.as_ref().map_or(0.0, number).max(0.0);
    let most = bounds.upper_bound.as_ref().map(number);
    Some(least.min(most.unwrap_or(least)))
}

/// Whether what the mapping of `response` gives cannot be below 0.
fn maps_to_no_less(response: &ResponseDeclaration, offer: Option<&Offer<'_>>) -> bool {
    (least_mapped(response, offer).zip(blank_mapped(response)))
        .is_some_and(|(least, blank)| least.min(blank) >= 0.0)
}

/// How many items there are of a kind that the answers change. A value that
/// holds several is of the first: with the answered ones, the others mostly
/// leave out those that were opened and left unanswered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Count {
    /// The answered ones.
    Answered,
    /// Those opened, one left unanswered among them.
    Attempted,
    /// Those opened and not right, one left unanswered among them.
    Wrong,
}

/// What `value` counts, itself or by an outcome that `counts` names.
fn counted(value: &Expression, counts: &BTreeMap<&Identifier, Count>) -> Option<Count> {
    let mut held = Vec::new();
    value.visit(&mut |part| {
        held.extend(match part {
            Expression::NumberResponded(_) => Some(Count::Answered),
            Expression::NumberPresented(_) => Some(Count::Attempted),
            Expression::NumberIncorrect(_) => Some(Count::Wrong),
            Expression::Variable(of) => counts.get(&of.identifier).copied(),
            _ => None,
        });
    });
    held.into_iter().min()
}

/// A rule of outcome processing, in the order in which they are evaluated.
struct Evaluated<'t> {
    rule: &'t OutcomeRule,
    /// The place of the condition or the fragment that holds it.
    within: Option<usize>,
    /// Whether what it sets is less for an item opened and left unanswered.
    takes_for_none: bool,
}

/// Whether one of `rules` takes some for no answer, and sets `SCORE` or an
/// outcome that is read on the way to it.
fn none_takes_of_score(rules: &[Evaluated<'_>]) -> bool {
    let mut read = BTreeSet::from([SCORE]);
    let mut reaches = vec![false; rules.len()];
    for (place, of) in rules.iter().enumerate().rev() {
        let set = of.rule.set();
        reaches[place] |= set.is_some_and(|(_, set)| read.contains(set.identifier.as_str()));
        if !reaches[place] {
            continue;
        }
        if set.is_some() && of.takes_for_none {
            return true;
        }
        if let Some(within) = of.within {
            reaches[within] = true;
        }
        for expression in of.rule.expressions() {
            expression.visit(&mut |part| {
                if let Expression::Variable(of) = part {
                    read.insert(of.identifier.as_str());
                }
            });
        }
    }
    false
}

/// Whether `table` gives less for more answers. An interpolation table gives its
/// default to the numbers from 0 to below all its entries, and a match table to
/// each that it does not list: those from 0 to its greatest entry, and beyond
/// that one where the default is below 0.
fn falls(table: &LookupTable) -> bool {
    let given = |value: &String| value.parse::<f64>().ok();
    let mut values = Vec::new();
    match table {
        LookupTable::MatchTable(table) => {
            let default = table.default_value.as_ref().and_then(given);
            let listed = |entry: &MatchTableEntry| i64::from(*entry.source_value.value());
            let mut entries: Vec<_> = table.entries.iter().collect();
            entries.sort_by_key(|entry| listed(entry));
            entries.dedup_by_key(|entry| listed(entry));
            let mut next = 0;
            for entry in entries {
                if listed(entry) > next {
                    values.push(default);
                }
                values.push(given(&entry.target_value));
                next = listed(entry) + 1;
            }
            values.push(default.filter(|default| *default < 0.0));
        }
        LookupTable::InterpolationTable(table) => {
            let mut least = None;
            for entry in &table.entries {
                let from = beginning(entry);
                if least.is_none_or(|least| from < least) {
                    least = Some(from);
                    values.push(given(&entry.target_value));
                }
            }
            if least.is_some_and(|least| least > (0.0, false)) {
                values.push(table.default_value.as_ref().and_then(given));
            }
            values.reverse();
        }
    }
    let values: Vec<f64> = values.into_iter().flatten().collect();
    values.windows(2).any(|pair| pair[1] < pair[0])
}

/// What `test` asks for alone, whether it is NULL, and whether it is true
/// where it is.
fn asks_for_null(test: &Expression) -> Option<(&Expression, bool)> {
    match test {
        Expression::Unary(UnaryOperator::IsNull, of) => Some((of, true)),
        Expression::Unary(UnaryOperator::Not, test) => match &**test {
            Expression::Unary(UnaryOperator::IsNull, of) => Some((of, false)),
            _ => None,
        },
        _ => None,
    }
}

/// Whether the points of the area mapping of `response` cannot be below 0,
/// where it has any value or none.
fn maps_areas_to_no_less(response: &ResponseDeclaration) -> bool {
    response.area_mapping.as_ref().is_some_and(|mapping| {
        let entries = mapping.entries.iter().map(|entry| &entry.mapped_value);
        let bounds = &mapping.attributes;
        let mut mapped = entries
            .chain(&bounds.default_value)
            .chain(&bounds.upper_bound);
        mapped.all(|given| number(given) >= 0.0)
    })
}

/// The number that `value` states.
fn stated(value: &Expression) -> Option<f64> {
    let Expression::BaseValue(value) = value else {
        return None;
    };
    numeric(value.value())
}

fn numeric(value: &Single) -> Option<f64> {
    match value {
        Single::Float(number) => Some(number + 0.0),
        #[expect(clippy::cast_precision_loss, reason = "a score is far below 2^52")]
        Single::Integer(number) => Some(*number as f64),
        _ => None,
    }
}

/// What the mapping of `declaration` gives a whole response whose values it
/// gives the sum `given`: its bounds are those of a container alone (QTI 3.0.1
/// information model, section 5.88.1).
pub(super) fn bounded(declaration: &ResponseDeclaration, given: f64) -> f64 {
    let is_container = declaration.cardinality != Cardinality::Single;
    let Some(mapping) = declaration.mapping.as_ref().filter(|_| is_container) else {
        return given;
    };
    within_bounds(&mapping.attributes, given)
}

/// The number `given` within the bounds that `attributes` state.
fn within_bounds(attributes: &MappingAttributes, given: f64) -> f64 {
    let least = attributes.lower_bound.as_ref().map(number);
    let most = attributes.upper_bound.as_ref().map(number);
    let raised = given.max(least.unwrap_or(given));
    raised.min(most.unwrap_or(raised))
}

/// Whether `rule` sets the score, or ends what does.
fn may_score(rule: &ResponseRule) -> bool {
    match rule {
        ResponseRule::SetOutcomeValue(set) | ResponseRule::LookupOutcomeValue(set) => {
            set.identifier.as_str() == SCORE
        }
        ResponseRule::ResponseCondition(condition) => {
            let tested = [&condition.if_branch]
                .into_iter()
                .chain(&condition.else_if_branches);
            let mut rules = tested
                .flat_map(|branch| &branch.rules)
                .chain(condition.else_branch.iter().flatten());
            rules.any(may_score)
        }
        _ => true,
    }
}

/// The number that `value` writes, with `-0` as 0, which it equals.
fn number(value: &Lexical<f64>) -> f64 {
    value.value() + 0.0
}
