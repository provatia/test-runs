//! What one answer gives the score of an item, from the worst to the best: a
//! wrong option may take points away, or every option give some. It is read
//! from the response processing and the mappings, without scoring a response.

use std::collections::{BTreeSet, HashMap};
use std::slice;

use super::unmatched_keys::{Offer, can_be_given};
use crate::expression::{Expression, UnaryOperator, Variable, VariableReference};
use crate::item::AssessmentItem;
use crate::processing::{Condition, ResponseRule, StandardTemplate, TemplateRule, each_rule};
use crate::simple_types::{Identifier, Lexical};
use crate::variable_value::Single;
use crate::variables::{Cardinality, ExternalScored, ResponseDeclaration};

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

impl AssessmentItem {
    /// What one answer to the item gives its outcome variable `SCORE`: one
    /// range, or several, each once, where its responses are scored
    /// otherwise, without those that give nothing beside others. What no
    /// answer gives, by a branch for a response that is NULL, is left out,
    /// and so are the bounds of what several answers to one response give.
    ///
    /// They are read of the standard response processing templates, of the
    /// declared range of a score from outside, and of rules that each set the
    /// score, or add to it, a number or a mapping: under one test at most,
    /// beside a branch for no answer. Any other rule, and two for one choice,
    /// do not show what every answer gives, and none are returned.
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
        for scores in self.scores_by_response().unwrap_or_default() {
            if !distinct.contains(&scores) {
                distinct.push(scores);
            }
        }
        distinct
    }

    /// What an answer to each response gives, if the item shows it.
    fn scores_by_response(&self) -> Option<Vec<AnswerScores>> {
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

    /// The number that the outcome variable `outcome` holds before response
    /// processing: 0 where it declares none, and not known where template
    /// processing sets one.
    pub(super) fn number_at_start(&self, outcome: &'static str) -> Option<f64> {
        let outcome = Identifier::from_static(outcome);
        let mut is_set = false;
        if let Some(processing) = &self.template_processing {
            each_rule(&processing.rules, &mut |rule| {
                is_set |=
                    matches!(rule, TemplateRule::SetDefaultValue(set) if set.identifier == outcome);
            });
        }
        let declaration = self.outcome_declaration(&outcome).filter(|_| !is_set)?;
        let Some(default) = &declaration.default_value else {
            return Some(0.0);
        };
        match default.values.first()?.value.value() {
            Single::Float(number) => Some(number + 0.0),
            _ => None,
        }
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
        entries
            .filter(|entry| can_be_given(offer, &entry.map_key))
            .map(|entry| number(&entry.mapped_value))
            .chain((!is_each_mapped).then_some(default))
            .map(|given| {
                if is_whole {
                    bounded(declaration, given)
                } else {
                    given
                }
            })
            .map(Self::only)
            .reduce(Self::or)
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

/// An item whose response processing is read. What does not show what every
/// answer gets is `None`.
struct Reading<'i> {
    item: &'i AssessmentItem,
    offers: HashMap<&'i Identifier, Offer<'i>>,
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
    /// others give, or the latter alone after one for no answer.
    fn condition(
        &self,
        condition: &'i Condition<ResponseRule>,
        responses: &mut Responses<'i>,
    ) -> Option<Given> {
        let first = &condition.if_branch;
        let (blank, test) = match (&first.expression, &condition.else_if_branches[..]) {
            (Expression::Unary(UnaryOperator::IsNull, of), []) => (Some(of), None),
            (Expression::Unary(UnaryOperator::IsNull, of), [test]) => (Some(of), Some(test)),
            (_, []) => (None, Some(first)),
            _ => return None,
        };
        if let Some(response) = blank {
            self.compared(response, responses)?;
        }
        if let Some(test) = test {
            self.compared(&test.expression, responses)?;
        }
        let compared = responses.len();
        let others = condition.else_branch.as_deref().unwrap_or_default();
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
            Expression::BaseValue(value) => match value.value() {
                Single::Float(number) => AnswerScores::only(number + 0.0),
                #[expect(clippy::cast_precision_loss, reason = "a score is far below 2^52")]
                Single::Integer(number) => AnswerScores::only(*number as f64),
                _ => return None,
            },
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
        AnswerScores::mapped(declaration, self.offers.get(response))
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
    let least = mapping.attributes.lower_bound.as_ref().map(number);
    let most = mapping.attributes.upper_bound.as_ref().map(number);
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
