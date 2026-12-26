//! Response processing in the form the runtime runs it: rules built once,
//! when an item's content is built, from the item's own rules, the standard
//! template it names, or the template document supplied with it.

use std::sync::LazyLock;

use provatia_qti::expression::{
    BinaryOperator, Equal, Expression as Model, UnaryOperator, Variable, VariableReference,
};
use provatia_qti::{
    Branch, Condition, Identifier, Lexical, Location, OutcomeDeclaration, ResponseRule, SetValue,
    Single, StandardTemplate, VariableValue,
};

use super::lookup::LookupTable;
use super::variables::{COMPLETION_STATUS, CompletionStatus, SCORE, SessionVariables};
use super::{ItemContent, ItemSession, StoppedProcessing};
use crate::expression::{Expression, ItemScope, Patterns, Work};
use crate::processing::{self, Rule, set_outcome};
use crate::random::Random;
use crate::unsupported::ItemSupportError;

/// The response variable the standard templates read.
static RESPONSE: LazyLock<Identifier> = LazyLock::new(|| Identifier::from_static("RESPONSE"));

/// The rules of the response processing of `item`, in the form the runtime
/// runs them: none when it has no response processing; its own rules when
/// it has any, which take precedence over a template it names (QTI 3.0.1
/// information model, section 4.6.1); or else those of the standard
/// template it names. Their patterns are compiled into `patterns`.
pub(crate) fn rules(
    item: &ItemScope<'_>,
    patterns: &Patterns,
) -> Result<Vec<Rule>, ItemSupportError> {
    let Some(processing) = &item.item.response_processing else {
        return Ok(Vec::new());
    };
    match (processing.standard_template(), processing.used_template()) {
        (Some(standard), _) => checked(&standard_rules(standard), item, patterns),
        (None, Some(uri)) => Err(ItemSupportError::ResponseProcessingTemplate(uri.to_owned())),
        (None, None) => checked(&processing.rules, item, patterns),
    }
}

/// Runs the response processing of `content` on the recorded responses of
/// `session`, a session of `content`, its random expressions drawing from a
/// state that each attempt has of its own, so that a session evaluated again
/// draws the same. The outcomes and `completionStatus` start from their
/// defaults, an outcome that an external scorer gave a value from that,
/// unless the item is adaptive, whose outcomes carry from one attempt to the
/// next (section 2.5). A rule sets an outcome to its expression's value when
/// that value has the outcome's declared cardinality and base type, and to
/// NULL otherwise. A run that spends its work ([`Work`]) leaves the session
/// as it was, but for saying that it stopped (interpretation INT-054). An
/// annulled item runs none of its rules, and its score rests on no processing
/// that stopped.
pub(super) fn run(content: &ItemContent, session: &mut ItemSession) {
    if let Some(highest) = content.annulled_score() {
        session.outcomes = session.outcome_defaults(content);
        if let Some(score) = session.outcomes.get_mut(&*SCORE) {
            *score = VariableValue::Single(Single::Float(highest));
        }
        session.completion_status = session.starting_status();
        session.stopped_processing = None;
        return;
    }
    let (outcomes, completion_status) = (session.outcomes.clone(), session.completion_status);
    if !content.item().is_adaptive() {
        session.outcomes = session.outcome_defaults(content);
        for scored in &session.externally_scored {
            if let Some(score) = outcomes.get(scored) {
                session.outcomes.insert(scored.clone(), score.clone());
            }
        }
        session.completion_status = session.starting_status();
    }
    let random = Random::new(
        session
            .random
            .wrapping_add(u64::from(session.further_attempts)),
    );
    let work = Work::new();
    let evaluate = |expression: &Expression, session: &ItemSession| {
        expression.evaluate(&SessionVariables {
            session,
            content,
            random: &random,
            work: &work,
        })
    };
    let set = |session: &mut ItemSession, identifier: &Identifier, value| {
        set(session, content, identifier, value);
    };
    // Either way the run is over.
    let _ = Rule::run(content.rules(), session, &work, &evaluate, &set);
    if work.spent() {
        session.outcomes = outcomes;
        session.completion_status = completion_status;
        session
            .stopped_processing
            .get_or_insert(StoppedProcessing::Response);
    } else if !content.item().is_adaptive() {
        session
            .stopped_processing
            .take_if(|stopped| *stopped == StoppedProcessing::Response);
    }
}

/// `rules` in the form the runtime runs them, each variable they name
/// resolved against `item`.
fn checked(
    rules: &[ResponseRule],
    item: &ItemScope<'_>,
    patterns: &Patterns,
) -> Result<Vec<Rule>, ItemSupportError> {
    let mut checked = Vec::new();
    for rule in rules {
        add(rule, item, patterns, &mut checked)?;
    }
    Ok(checked)
}

/// Adds `rule`, in the form the runtime runs it, to `rules`: the rules of a
/// `qti-response-processing-fragment` in its place, since a fragment only
/// groups them (section 5.118).
fn add(
    rule: &ResponseRule,
    item: &ItemScope<'_>,
    patterns: &Patterns,
    rules: &mut Vec<Rule>,
) -> Result<(), ItemSupportError> {
    let expression = |expression: &Model| Expression::of(expression, item, patterns);
    rules.push(match rule {
        ResponseRule::ResponseCondition(condition) => {
            Rule::Condition(processing::Condition::of(condition, expression, |rules| {
                checked(rules, item, patterns)
            })?)
        }
        ResponseRule::SetOutcomeValue(set) if set.identifier == *COMPLETION_STATUS => {
            Rule::SetOutcomeValue {
                identifier: set.identifier.clone(),
                expression: expression(&set.expression)?,
            }
        }
        ResponseRule::SetOutcomeValue(set) => Rule::SetOutcomeValue {
            identifier: outcome(item, &set.identifier)?.identifier.clone(),
            expression: expression(&set.expression)?,
        },
        ResponseRule::LookupOutcomeValue(lookup) => {
            let declaration = outcome(item, &lookup.identifier)?;
            Rule::LookupOutcomeValue {
                identifier: declaration.identifier.clone(),
                expression: expression(&lookup.expression)?,
                table: item.tables.lookups.of(declaration, LookupTable::of)?,
            }
        }
        ResponseRule::ExitResponse => Rule::Exit,
        ResponseRule::ResponseProcessingFragment(fragment) => {
            for rule in fragment {
                add(rule, item, patterns, rules)?;
            }
            return Ok(());
        }
        ResponseRule::Include(_) => return Err(ItemSupportError::ResponseRule("xi:include")),
    });
    Ok(())
}

/// The declaration of the outcome variable `identifier` of `item`, which a
/// rule sets. The built-in `completionStatus` has none, so a lookup table
/// cannot set it.
fn outcome<'i>(
    item: &ItemScope<'i>,
    identifier: &Identifier,
) -> Result<&'i OutcomeDeclaration, ItemSupportError> {
    item.outcome(identifier)
        .ok_or_else(|| ItemSupportError::UndeclaredVariable(identifier.clone()))
}

/// The rules of a standard template, as its document at the location the
/// QTI 3.0.1 information model, section 2.5.1, gives writes them.
fn standard_rules(template: StandardTemplate) -> Vec<ResponseRule> {
    let variable = |identifier: &'static str| {
        Model::Variable(Variable {
            identifier: Identifier::from_static(identifier),
            weight_identifier: None,
            location: Location::default(),
        })
    };
    let reference = || VariableReference {
        identifier: RESPONSE.clone(),
        location: Location::default(),
    };
    let set = |identifier: &'static str, expression: Model| {
        ResponseRule::SetOutcomeValue(SetValue {
            identifier: Identifier::from_static(identifier),
            expression,
            location: Location::default(),
        })
    };
    let float = |value: f64| Model::BaseValue(Lexical::new(Single::Float(value)));
    let word = |word| {
        Model::BaseValue(Lexical::new(Single::Identifier(Identifier::from_static(
            word,
        ))))
    };
    let condition = |test, then, otherwise| {
        ResponseRule::ResponseCondition(Condition {
            if_branch: Branch {
                expression: test,
                rules: then,
            },
            else_if_branches: Vec::new(),
            else_branch: Some(otherwise),
        })
    };
    let matches = || {
        Model::Binary(
            BinaryOperator::Match,
            Box::new([variable("RESPONSE"), Model::Correct(reference())]),
            Location::NOWHERE,
        )
    };
    let mapped = |mapping| {
        condition(
            Model::Unary(UnaryOperator::IsNull, Box::new(variable("RESPONSE"))),
            vec![set("SCORE", float(0.0))],
            vec![set("SCORE", mapping)],
        )
    };
    match template {
        StandardTemplate::MatchCorrect => vec![condition(
            matches(),
            vec![set("SCORE", float(1.0))],
            vec![set("SCORE", float(0.0))],
        )],
        StandardTemplate::MatchBasic => vec![condition(
            matches(),
            vec![
                set("SCORE", variable("MAXSCORE")),
                set("FEEDBACKBASIC", word("correct")),
            ],
            vec![set("FEEDBACKBASIC", word("incorrect"))],
        )],
        StandardTemplate::MapResponse => vec![mapped(Model::MapResponse(reference()))],
        StandardTemplate::MapResponsePoint => vec![mapped(Model::MapResponsePoint(reference()))],
        StandardTemplate::MapResponseFeedback => vec![
            mapped(Model::MapResponse(reference())),
            condition(
                Model::Equal(Equal {
                    tolerance_mode: None,
                    tolerance: None,
                    include_lower_bound: None,
                    include_upper_bound: None,
                    operands: Box::new([variable("MAXSCORE"), variable("SCORE")]),
                    location: Location::default(),
                }),
                vec![set("FEEDBACK", word("correct"))],
                vec![set("FEEDBACK", word("incorrect"))],
            ),
        ],
    }
}

/// Sets `identifier` of `session`, a session of `content`, to `value`: the
/// built-in `completionStatus`, where `value` is one of its values, or an
/// outcome, as [`set_outcome`] does.
fn set(
    session: &mut ItemSession,
    content: &ItemContent,
    identifier: &Identifier,
    value: VariableValue,
) {
    if *identifier == *COMPLETION_STATUS {
        if let VariableValue::Single(Single::Identifier(value)) = value
            && let Some(status) = CompletionStatus::from_token(value.as_str())
        {
            session.completion_status = status;
        }
    } else if let Some(declaration) = content.outcome_declaration(identifier) {
        set_outcome(&mut session.outcomes, declaration, value);
    }
}

#[cfg(test)]
mod tests {
    use provatia_qti::{AssessmentItem, Point};

    use super::*;

    /// The value of `SCORE` as [`value`] gives it.
    fn scored(item: &str, responses: &[(&'static str, VariableValue)]) -> VariableValue {
        value(item, responses, "SCORE")
    }

    /// The value of `variable` once the response processing of `item`, with
    /// the response variables `responses` set, has run.
    fn value(
        item: &str,
        responses: &[(&'static str, VariableValue)],
        variable: &'static str,
    ) -> VariableValue {
        let content = ItemContent::new(AssessmentItem::read(item).expect("the item reads"))
            .expect("the runtime runs the item");
        let mut session = ItemSession::new(&content, 1);
        for (identifier, value) in responses {
            session
                .responses
                .insert(Identifier::from_static(identifier), value.clone());
        }
        run(&content, &mut session);
        session
            .variable(&Identifier::from_static(variable))
            .expect("the item declares the variable")
    }

    fn float(value: f64) -> VariableValue {
        VariableValue::Single(Single::Float(value))
    }

    /// qti/item-processing#map_response_point
    #[test]
    fn map_response_point_scores_a_point_inside_a_mapped_area() {
        let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="olympus" title="Olympus Mons" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="point">
               <qti-area-mapping default-value="0">
                 <qti-area-map-entry shape="circle" coords="120,80,20" mapped-value="1"/>
               </qti-area-mapping>
             </qti-response-declaration>
             <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
             <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/map_response_point.xml"/>
           </qti-assessment-item>"#;
        for (x, y, score) in [(125, 85, 1.0), (300, 85, 0.0)] {
            let point = VariableValue::Single(Single::Point(Point { x, y }));
            assert_eq!(
                scored(item, &[("RESPONSE", point)]),
                float(score),
                "({x}, {y})"
            );
        }
    }

    /// The branches of the templates of Common Cartridge that the fixtures
    /// of the conformance suite do not take.
    #[test]
    fn the_common_cartridge_templates_say_when_a_response_is_not_worth_the_most() {
        let item = |template: &str, table: &str| {
            format!(
                r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moon" title="Moon" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string">{table}</qti-response-declaration>
             <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
             <qti-outcome-declaration identifier="MAXSCORE" cardinality="single" base-type="float"><qti-default-value><qti-value>100</qti-value></qti-default-value></qti-outcome-declaration>
             <qti-outcome-declaration identifier="FEEDBACK" cardinality="single" base-type="identifier"/>
             <qti-outcome-declaration identifier="FEEDBACKBASIC" cardinality="single" base-type="identifier"/>
             <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/{template}.xml"/>
           </qti-assessment-item>"#
            )
        };
        let right = "<qti-correct-response><qti-value>Phobos</qti-value></qti-correct-response>";
        let mapping = r#"<qti-mapping default-value="0"><qti-map-entry map-key="Phobos" mapped-value="100"/><qti-map-entry map-key="Deimos" mapped-value="25"/></qti-mapping>"#;
        let incorrect =
            VariableValue::Single(Single::Identifier(Identifier::from_static("incorrect")));
        for (template, table, feedback, score) in [
            ("CC2_match_basic", right, "FEEDBACKBASIC", 0.0),
            ("CC2_map_response", mapping, "FEEDBACK", 25.0),
        ] {
            let item = item(template, table);
            let given = [(
                "RESPONSE",
                VariableValue::Single(Single::String("Deimos".into())),
            )];
            assert_eq!(value(&item, &given, "SCORE"), float(score), "{template}");
            assert_eq!(value(&item, &given, feedback), incorrect, "{template}");
        }
    }

    #[test]
    fn a_lookup_sets_the_value_its_table_gives_and_exit_stops_processing() {
        let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="grade" title="Grade" time-dependent="false">
             <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>
             <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float">
               <qti-interpolation-table default-value="0.5">
                 <qti-interpolation-table-entry source-value="1" target-value="2.5"/>
               </qti-interpolation-table>
             </qti-outcome-declaration>
             <qti-response-processing>
               <qti-response-condition>
                 <qti-response-if>
                   <qti-is-null><qti-variable identifier="RESPONSE"/></qti-is-null>
                   <qti-exit-response/>
                 </qti-response-if>
               </qti-response-condition>
               <qti-lookup-outcome-value identifier="SCORE"><qti-variable identifier="RESPONSE"/></qti-lookup-outcome-value>
             </qti-response-processing>
           </qti-assessment-item>"#;
        let integer = |value| VariableValue::Single(Single::Integer(value));
        assert_eq!(
            scored(item, &[]),
            float(0.0),
            "exit stops processing before the lookup"
        );
        assert_eq!(scored(item, &[("RESPONSE", integer(1))]), float(2.5));
        assert_eq!(scored(item, &[("RESPONSE", integer(0))]), float(0.5));
    }

    #[test]
    fn a_value_of_another_type_than_the_outcome_sets_it_to_null() {
        let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="typed" title="Typed" time-dependent="false">
             <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
             <qti-outcome-declaration identifier="FIELDS" cardinality="record"><qti-default-value><qti-value field-identifier="N" base-type="integer">3</qti-value></qti-default-value></qti-outcome-declaration>
             <qti-response-processing>
               <qti-set-outcome-value identifier="SCORE"><qti-field-value field-identifier="N"><qti-variable identifier="FIELDS"/></qti-field-value></qti-set-outcome-value>
             </qti-response-processing>
           </qti-assessment-item>"#;
        assert_eq!(scored(item, &[]), VariableValue::Null);
    }
}
