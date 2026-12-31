//! The references of expressions and processing rules, the variables they
//! read and set and in a test the sections they name, and the types of the
//! values that rules, conditions, and operators are given. A weight needs no
//! declaration: one that no item reference declares weighs 1 (QTI 3.0.1
//! information model, section 7.47.2).

use super::{AreaMappingTable, Report, Taken, Variable, VariableKind, differ, misfit, value_type};
use crate::diagnostics::{Location, excerpt};
use crate::expression::{
    BinaryOperator, Equal, Expression, Index, Inside, OutcomeBound, PatternMatch, Repeat,
    RoundingMode, TestVariables, ToleranceMode, ToleranceValue,
};
use crate::processing::{Rule, SetElement, SetValue, each_rule};
use crate::simple_types::{Identifier, NumberOrVariable, Shape};
use crate::variables::{BaseType, Cardinality, ValueType};

/// What a reference to a variable must name.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Wanted {
    /// Any variable.
    Any,
    /// A response variable.
    Response,
    /// A response variable whose declaration has a `qti-mapping`.
    ResponseWithMapping,
    /// A response variable whose declaration has a `qti-area-mapping`.
    ResponseWithAreaMapping,
    /// An outcome variable.
    Outcome,
    /// An outcome variable whose declaration has a lookup table.
    OutcomeWithLookupTable,
    /// A template variable.
    Template,
    /// An outcome variable whose value shows or hides content.
    OutcomeThatShows,
    /// A template variable whose value shows or hides content.
    TemplateThatShows,
    /// A template or an outcome variable.
    TemplateOrOutcome,
    /// A response or an outcome variable.
    ResponseOrOutcome,
}

impl Wanted {
    /// Whether a variable of `kind` is wanted.
    fn admits(self, kind: VariableKind) -> bool {
        match self {
            Wanted::Any => true,
            Wanted::Response | Wanted::ResponseWithMapping | Wanted::ResponseWithAreaMapping => {
                kind == VariableKind::Response
            }
            Wanted::Outcome | Wanted::OutcomeWithLookupTable | Wanted::OutcomeThatShows => {
                kind == VariableKind::Outcome
            }
            Wanted::Template | Wanted::TemplateThatShows => kind == VariableKind::Template,
            Wanted::TemplateOrOutcome => {
                matches!(kind, VariableKind::Template | VariableKind::Outcome)
            }
            Wanted::ResponseOrOutcome => {
                matches!(kind, VariableKind::Response | VariableKind::Outcome)
            }
        }
    }

    /// What is wanted, completing "it must name ...".
    fn description(self) -> &'static str {
        match self {
            Wanted::Any => "a variable",
            Wanted::Response => "a response variable",
            Wanted::ResponseWithMapping => "a response variable with a mapping",
            Wanted::ResponseWithAreaMapping => "a response variable with an area mapping",
            Wanted::Outcome => "an outcome variable",
            Wanted::OutcomeWithLookupTable => "an outcome variable with a lookup table",
            Wanted::Template => "a template variable",
            Wanted::OutcomeThatShows => {
                "an outcome variable of base type identifier and single or multiple cardinality"
            }
            Wanted::TemplateThatShows => {
                "a template variable of base type identifier and single or multiple cardinality"
            }
            Wanted::TemplateOrOutcome => "a template or an outcome variable",
            Wanted::ResponseOrOutcome => "a response or an outcome variable",
        }
    }

    /// What `declared`, a variable of a kind wanted, lacks of what is
    /// wanted, completing "... a response variable ...".
    fn lacks(self, declared: &Variable) -> Option<&'static str> {
        match self {
            Wanted::OutcomeWithLookupTable if declared.tables.lookup.is_none() => {
                Some(" without a lookup table")
            }
            Wanted::ResponseWithMapping if !declared.tables.mapping => Some(" without a mapping"),
            Wanted::ResponseWithAreaMapping
                if declared.tables.area_mapping == AreaMappingTable::Absent =>
            {
                Some(" without an area mapping")
            }
            // QTI 3.0.1 information model, Tables 5.49.1, 5.52.1, 5.93.1,
            // 5.145.1, 5.155.1, 5.157.2, and those of the choices.
            Wanted::OutcomeThatShows | Wanted::TemplateThatShows
                if declared.base_type != Some(BaseType::Identifier)
                    || !matches!(
                        declared.cardinality,
                        Cardinality::Single | Cardinality::Multiple
                    ) =>
            {
                Some(" of another type")
            }
            _ => None,
        }
    }
}

/// What an identifier naming a variable resolves to in a scope.
pub(super) enum Resolution<'s> {
    /// A variable the scope declares, or a built-in one.
    Declared(&'s Variable),
    /// No variable of the scope.
    Undeclared,
    /// A variable the scope declares that no expression may read, with why,
    /// completing "names ..., ".
    Forbidden(&'static str),
    /// A variable the scope cannot see, such as an item's variable named in
    /// a test, whose item is not read, or one whose declaration says no more
    /// than its name.
    Unseen,
    /// No variable of the item a test names through this reference.
    UndeclaredByItem(&'s str),
}

/// The variables and sections of a document, against which the references
/// of its expressions and rules are checked.
pub(super) trait Scope {
    /// The document that declares the variables, completing "which the ...
    /// does not declare".
    const DOCUMENT: &'static str;

    /// What `identifier` names.
    fn resolve(&self, identifier: &Identifier) -> Resolution<'_>;

    /// Whether an image anchors the percentages of the areas of the
    /// variable `identifier` names, as the image on which a candidate gives
    /// the points of a response variable does.
    fn anchored(&self, identifier: &Identifier) -> bool;

    /// Reports `section`, which `element` at `location` names, unless it is
    /// a section of the document.
    fn section(
        &self,
        report: &mut Report<'_>,
        element: &str,
        section: &Identifier,
        location: &Location,
    );

    /// The base type, integer or float, of which every item that `read` may
    /// collect a number of declares its variable, if the document tells it:
    /// it does in a test alone.
    fn collected(&self, _read: &TestVariables) -> Option<BaseType> {
        None
    }
}

/// Reports `identifier`, which `element` at `location` names, unless it
/// names a variable `wanted` admits.
pub(super) fn variable<S: Scope>(
    scope: &S,
    report: &mut Report<'_>,
    element: &str,
    identifier: &Identifier,
    wanted: Wanted,
    location: &Location,
) {
    let declared = match scope.resolve(identifier) {
        Resolution::Unseen => return,
        Resolution::Undeclared => {
            report.at(
                location,
                format!(
                    "{element} names {identifier}, which the {} does not declare",
                    S::DOCUMENT
                ),
            );
            return;
        }
        Resolution::UndeclaredByItem(item) => {
            report.at(
                location,
                format!("{element} names {identifier}, which item {item} does not declare"),
            );
            return;
        }
        Resolution::Forbidden(why) => {
            report.at(location, format!("{element} names {identifier}, {why}"));
            return;
        }
        Resolution::Declared(declared) => declared,
    };
    let lacks = wanted.lacks(declared);
    if !wanted.admits(declared.kind) || lacks.is_some() {
        let without = lacks.unwrap_or_default();
        report.at(
            location,
            format!(
                "{element} names {identifier}, {}{without}; it must name {}",
                declared.kind.description(),
                wanted.description()
            ),
        );
    }
}

/// Checks the references of `expression` and of each expression it holds.
pub(super) fn expression(scope: &impl Scope, report: &mut Report<'_>, expression: &Expression) {
    let name = expression.name();
    sections_and_areas(scope, report, expression);
    operand_types(scope, report, expression);
    let mut reference = |identifier: &Identifier, wanted: Wanted, location: &Location| {
        variable(scope, report, name, identifier, wanted, location);
    };
    match expression {
        Expression::Variable(read) => reference(&read.identifier, Wanted::Any, &read.location),
        Expression::Default(read) => reference(&read.identifier, Wanted::Any, &read.location),
        Expression::Correct(read) => {
            reference(&read.identifier, Wanted::Response, &read.location);
        }
        Expression::MapResponse(read) => {
            reference(
                &read.identifier,
                Wanted::ResponseWithMapping,
                &read.location,
            );
        }
        Expression::MapResponsePoint(read) => {
            let wanted = Wanted::ResponseWithAreaMapping;
            reference(&read.identifier, wanted, &read.location);
        }
        Expression::RandomInteger(random) => {
            let numbers = [random.min.as_ref(), Some(&random.max), random.step.as_ref()];
            for number in numbers.into_iter().flatten() {
                number_reference(&mut reference, number, &random.location);
            }
        }
        Expression::RandomFloat(random) => {
            for number in random.min.iter().chain([&random.max]) {
                number_reference(&mut reference, number, &random.location);
            }
        }
        Expression::AnyN(any_n) => {
            for number in [&any_n.min, &any_n.max] {
                number_reference(&mut reference, number, &any_n.location);
            }
        }
        Expression::EqualRounded(equal) => {
            number_reference(&mut reference, &equal.figures, &equal.location);
            let mode = equal
                .rounding_mode
                .unwrap_or(RoundingMode::SignificantFigures);
            figures(
                report,
                expression.name(),
                mode,
                &equal.figures,
                &equal.location,
            );
        }
        Expression::RoundTo(round_to) => {
            number_reference(&mut reference, &round_to.figures, &round_to.location);
            let mode = round_to.rounding_mode;
            figures(
                report,
                expression.name(),
                mode,
                &round_to.figures,
                &round_to.location,
            );
        }
        Expression::Index(Index {
            n: NumberOrVariable::Variable(identifier),
            location,
            ..
        })
        | Expression::Repeat(Repeat {
            number_repeats: NumberOrVariable::Variable(identifier),
            location,
            ..
        }) => reference(identifier, Wanted::Any, location),
        Expression::Binary(operator, operands, location) => {
            comparison(scope, report, *operator, operands, location);
        }
        Expression::Equal(equal) => self::equal(scope, report, equal),
        Expression::PatternMatch(pattern_match) => {
            self::pattern_match(scope, report, pattern_match);
        }
        Expression::TestVariables(read) => test_variables(scope, report, read),
        _ => {}
    }
    for operand in expression.operands() {
        self::expression(scope, report, operand);
    }
}

/// Checks `condition` as [`expression`] does any, and that it may be true: it
/// "must have an effective base-type of boolean and single cardinality" (QTI
/// 3.0.1 information model, section 5.121).
pub(super) fn condition(scope: &impl Scope, report: &mut Report<'_>, condition: &Expression) {
    let location = place(condition).unwrap_or(&Location::NOWHERE);
    given_to(
        "a condition",
        Taken::BOOLEAN,
        scope,
        report,
        condition,
        location,
    );
    expression(scope, report, condition);
}

/// Reports each operand of `expression` that is never of a type the operator
/// takes, which gives NULL for it whatever the candidate answers, and the
/// operands of a container that are of two base types: "they must all be of
/// the same base-type" (QTI 3.0.1 information model, sections 2.11.3.8,
/// 2.11.3.9, and 2.11.3.42).
fn operand_types(scope: &impl Scope, report: &mut Report<'_>, expression: &Expression) {
    let Some(taken) = Taken::by(expression) else {
        return;
    };
    let location = place(expression).unwrap_or(&Location::NOWHERE);
    let (name, operands) = (expression.name(), expression.operands());
    for operand in operands {
        let location = place(operand).unwrap_or(location);
        given_to(name, taken, scope, report, operand, location);
    }
    if !matches!(
        expression,
        Expression::Container(..) | Expression::Repeat(_)
    ) {
        return;
    }
    let mut base_types = operands
        .iter()
        .filter_map(|operand| type_of(scope, operand).base_type);
    if let Some(first) = base_types.next()
        && let Some(other) = base_types.find(|base_type| *base_type != first)
    {
        report.at(
            location,
            format!(
                "{name} holds a value of base type {first} and one of base type {other}; all its \
                 values must be of one"
            ),
        );
    }
}

/// Reports `expression` at `location` where `receiver`, which takes `taken`,
/// takes none of its values.
fn given_to(
    receiver: &str,
    taken: Taken,
    scope: &impl Scope,
    report: &mut Report<'_>,
    expression: &Expression,
    location: &Location,
) {
    let given = type_of(scope, expression);
    if !taken.admits(given) {
        report.at(
            location,
            format!(
                "{receiver} takes {taken}, and {} gives one of type {given}",
                expression.name()
            ),
        );
    }
}

/// Where `expression` was read from, or the first of its operands that knows.
fn place(expression: &Expression) -> Option<&Location> {
    match expression {
        Expression::Variable(read) => Some(&read.location),
        Expression::Correct(read)
        | Expression::Default(read)
        | Expression::MapResponse(read)
        | Expression::MapResponsePoint(read) => Some(&read.location),
        Expression::Binary(_, _, location) => Some(location),
        _ => expression.operands().iter().find_map(place),
    }
}

/// The diagnostic of percentages that no image anchors, completing "..., in
/// percentages, ".
pub(super) const UNANCHORED: &str = "which no image anchors: a percentage is of the \
     image on which a candidate gives the points of the area's variable (interpretation INT-091)";

/// Reports the section `expression` names, unless it is a section of the
/// document, and its areas in percentages that no image anchors.
fn sections_and_areas(scope: &impl Scope, report: &mut Report<'_>, expression: &Expression) {
    if let Some((section, location)) = named_section(expression) {
        scope.section(report, expression.name(), section, location);
    }
    match expression {
        Expression::Inside(inside) => self::inside(scope, report, inside),
        Expression::MapResponsePoint(read) => {
            percentage_area_mapping(scope, report, &read.identifier, &read.location);
        }
        _ => {}
    }
}

/// Reports the area of `inside` when it is in percentages and its operand
/// is no variable an image anchors, which `scope` tells.
fn inside(scope: &impl Scope, report: &mut Report<'_>, inside: &Inside) {
    if inside.shape == Shape::Default || !inside.coords.as_str().contains('%') {
        return;
    }
    let anchored = match &*inside.operand {
        Expression::Variable(read) => scope.anchored(&read.identifier),
        _ => false,
    };
    if !anchored {
        report.at(
            &inside.location,
            format!(
                "qti-inside has the coordinates {} in percentages, {UNANCHORED}",
                excerpt(inside.coords.as_str())
            ),
        );
    }
}

/// Reports the response variable `identifier` names, which
/// `qti-map-response-point` at `location` maps, when its area mapping holds an
/// area in percentages that no image anchors, which `scope` tells.
fn percentage_area_mapping(
    scope: &impl Scope,
    report: &mut Report<'_>,
    identifier: &Identifier,
    location: &Location,
) {
    let Resolution::Declared(declared) = scope.resolve(identifier) else {
        return;
    };
    if declared.tables.area_mapping == AreaMappingTable::InPercentages
        && !scope.anchored(identifier)
    {
        report.at(
            location,
            format!(
                "qti-map-response-point maps {identifier}, whose area mapping holds an area in \
                 percentages, {UNANCHORED}"
            ),
        );
    }
}

/// Reports `read` where it collects integers and every item declares its
/// variable a float, or floats and every item declares it an integer, so that
/// it never has a value: a `base-type` "matches only variables declared with
/// this base-type" (QTI 3.0.1 information model, Table 7.39.6).
fn test_variables(scope: &impl Scope, report: &mut Report<'_>, read: &TestVariables) {
    let Some(wanted @ (BaseType::Integer | BaseType::Float)) = read.base_type else {
        return;
    };
    let Some(declared) = scope.collected(read).filter(|declared| *declared != wanted) else {
        return;
    };
    report.at(
        &read.items.location,
        format!(
            "qti-test-variables collects {variable} of base type {}, and the items declare \
             {variable} of base type {}; leave out its base-type",
            wanted.token(),
            declared.token(),
            variable = read.variable_identifier,
        ),
    );
}

/// The section `expression` names, an expression of outcome processing that
/// reads the items of a section, and where it was read from.
fn named_section(expression: &Expression) -> Option<(&Identifier, &Location)> {
    let (Expression::NumberCorrect(items)
    | Expression::NumberIncorrect(items)
    | Expression::NumberPresented(items)
    | Expression::NumberResponded(items)
    | Expression::NumberSelected(items)
    | Expression::OutcomeMaximum(OutcomeBound { items, .. })
    | Expression::OutcomeMinimum(OutcomeBound { items, .. })
    | Expression::TestVariables(TestVariables { items, .. })) = expression
    else {
        return None;
    };
    Some((items.section_identifier.as_ref()?, &items.location))
}

/// Checks `figures`, the number of figures the expression `name` rounds to,
/// where it is written as a number: in the mode of significant figures "a
/// non-zero positive integer", in that of decimal places "greater than or
/// equal to zero" (QTI 3.0.1 information model, Tables 5.47.2 and 5.119.2).
fn figures(
    report: &mut Report<'_>,
    name: &str,
    mode: RoundingMode,
    figures: &NumberOrVariable<i64>,
    location: &Location,
) {
    let least = match mode {
        RoundingMode::SignificantFigures => 1,
        RoundingMode::DecimalPlaces => 0,
    };
    if let NumberOrVariable::Number(number) = figures
        && *number.value() < least
    {
        report.at(
            location,
            format!(
                "{name} rounds to {} figures; in the {mode} mode it must be at least {least}",
                excerpt(number.text())
            ),
        );
    }
}

/// Checks the tolerance of `equal`, which the QTI 3.0.1 information model,
/// Table 5.46.2, requires in the absolute and relative modes: "The tolerance
/// consists of two positive numbers, t0 and t1, that define the lower and
/// upper bounds. If only one value is given it is used for both." A value
/// written as text names a template or outcome variable, as any other number
/// of an expression may (section 2.7.2).
fn equal(scope: &impl Scope, report: &mut Report<'_>, equal: &Equal) {
    let (name, location) = ("qti-equal", &equal.location);
    let mode = equal.tolerance_mode.unwrap_or(ToleranceMode::Exact);
    let values = equal
        .tolerance
        .as_ref()
        .map_or(&[][..], |tolerance| &tolerance.0[..]);
    if mode == ToleranceMode::Exact {
        return;
    }
    if !matches!(values.len(), 1 | 2) {
        report.at(
            location,
            format!("{name} in the {mode} mode needs a tolerance of one or two values"),
        );
        return;
    }
    for value in values {
        match value {
            ToleranceValue::Number(number) if *number.value() > 0.0 => {}
            ToleranceValue::Number(number) => report.at(
                location,
                format!(
                    "{name} has the tolerance {}; a tolerance is a positive number",
                    excerpt(number.text())
                ),
            ),
            ToleranceValue::Text(text) => match text.parse::<Identifier>() {
                Ok(identifier) => {
                    let wanted = Wanted::TemplateOrOutcome;
                    variable(scope, report, name, &identifier, wanted, location);
                }
                Err(_) => report.at(
                    location,
                    format!(
                        "{name} has the tolerance {}, which is neither a number nor a variable \
                         identifier",
                        excerpt(text)
                    ),
                ),
            },
        }
    }
}

/// Checks the pattern of `pattern_match`: a regular expression of XML
/// Schema Part 2, Appendix F, or the template variable that holds one, as
/// "A references must match the identifier in a corresponding 'template
/// declaration'" (QTI 3.0.1 information model, section 2.7.2).
fn pattern_match(scope: &impl Scope, report: &mut Report<'_>, pattern_match: &PatternMatch) {
    let (name, location) = ("qti-pattern-match", &pattern_match.location);
    match pattern_match.variable() {
        Some(identifier) => variable(scope, report, name, &identifier, Wanted::Template, location),
        None => report.pattern(name, "pattern", &pattern_match.pattern, location),
    }
}

/// Checks the references of `rules`, and of the rules and expressions they
/// hold, and that each rule can give the variable it sets a value.
pub(super) fn rules<R: Rule>(scope: &impl Scope, report: &mut Report<'_>, rules: &[R]) {
    each_rule(rules, &mut |rule| {
        let Some((element, set)) = rule.set() else {
            for condition in rule.expressions() {
                self::condition(scope, report, condition);
            }
            return;
        };
        let wanted = match element {
            SetElement::OutcomeValue => Wanted::Outcome,
            SetElement::LookupOutcomeValue => Wanted::OutcomeWithLookupTable,
            SetElement::TemplateValue => Wanted::Template,
            SetElement::CorrectResponse => Wanted::Response,
            SetElement::DefaultValue => Wanted::ResponseOrOutcome,
        };
        let (identifier, location) = (&set.identifier, &set.location);
        variable(scope, report, element.token(), identifier, wanted, location);
        // The lookup table, and not the expression, gives the value of a
        // qti-lookup-outcome-value.
        if element == SetElement::LookupOutcomeValue {
            looked_up(scope, report, set);
        } else {
            value_set(scope, report, element, set);
        }
        expression(scope, &mut report.within(location), &set.expression);
    });
}

/// Reports `set`, by which `qti-lookup-outcome-value` looks a value up that
/// the table of its outcome never takes, so that every candidate gets the
/// default of the table.
fn looked_up(scope: &impl Scope, report: &mut Report<'_>, set: &SetValue) {
    if let Resolution::Declared(outcome) = scope.resolve(&set.identifier)
        && let Some(taken) = outcome.tables.lookup
    {
        let table = format!("the lookup table of {}", set.identifier);
        given_to(&table, taken, scope, report, &set.expression, &set.location);
    }
}

/// Reports `set`, by which `element` sets a variable, where every value of
/// its expression is of another cardinality or base type than the variable,
/// which holds none of them (interpretation INT-109): "The expression which
/// must have an effective base-type and cardinality that matches the base-type
/// and cardinality of the outcome variable being set" (QTI 3.0.1 information
/// model, section 5.130.2).
fn value_set(scope: &impl Scope, report: &mut Report<'_>, element: SetElement, set: &SetValue) {
    if let Some(declared) = declared_type(scope, &set.identifier) {
        let variable = (&set.identifier, declared);
        let given = type_of(scope, &set.expression);
        value_given(report, element.token(), variable, given, &set.location);
    }
}

/// Reports `element` at `location`, which gives the variable `identifier`, of
/// the type `declared`, a value of the type `given`, where the variable holds
/// none of that type.
pub(super) fn value_given(
    report: &mut Report<'_>,
    element: &str,
    (identifier, declared): (&Identifier, ValueType),
    given: ValueType,
    location: &Location,
) {
    if !misfit(declared, given) {
        return;
    }
    let remedy = match (declared.cardinality, declared.base_type, given.base_type) {
        (Some(Cardinality::Multiple), ..) if declared.cardinality != given.cardinality => {
            "put qti-multiple around it"
        }
        (Some(Cardinality::Ordered), ..) if declared.cardinality != given.cardinality => {
            "put qti-ordered around it"
        }
        (_, Some(BaseType::Float), Some(BaseType::Integer)) => {
            "write it with base-type=\"float\", or put qti-integer-to-float around it"
        }
        (_, Some(BaseType::Integer), Some(BaseType::Float)) => {
            "write it with base-type=\"integer\", or put qti-round or qti-truncate around it"
        }
        _ => "the two must be the same",
    };
    report.at(
        location,
        format!(
            "{element} gives {identifier} a value of type {given}, and {identifier} is of type \
             {declared}; {remedy}"
        ),
    );
}

/// The type of what `expression` gives, as far as `scope` tells it.
pub(super) fn type_of(scope: &impl Scope, expression: &Expression) -> ValueType {
    value_type(expression, &|read| declared_type(scope, read), &|read| {
        scope.collected(read)
    })
}

/// The type of the variable that `identifier` names in `scope`, if it names
/// one.
fn declared_type(scope: &impl Scope, identifier: &Identifier) -> Option<ValueType> {
    match scope.resolve(identifier) {
        Resolution::Declared(variable) => Some(variable.value_type()),
        _ => None,
    }
}

/// Reports `operator`, read from `location`, where it never compares a value
/// of the one of `operands` with one of the other: `qti-contains`,
/// `qti-delete`, `qti-match`, and `qti-member` are NULL then, whatever the
/// candidate answers (QTI 3.0.1 information model, sections 2.11.3.17,
/// 2.11.3.18, 2.11.3.28, and 2.11.3.29).
fn comparison(
    scope: &impl Scope,
    report: &mut Report<'_>,
    operator: BinaryOperator,
    operands: &[Expression; 2],
    location: &Location,
) {
    let [first, second] = operands.each_ref().map(|operand| type_of(scope, operand));
    let (Some(one), Some(other)) = (first.cardinality, second.cardinality) else {
        return;
    };
    let is_container =
        |cardinality| matches!(cardinality, Cardinality::Multiple | Cardinality::Ordered);
    let (fits, wanted) = match operator {
        BinaryOperator::Match => (one == other, "both must be of one type"),
        BinaryOperator::Contains => (
            one == other && is_container(one),
            "both must be multiple, or both ordered, and of one base type",
        ),
        BinaryOperator::Member | BinaryOperator::Delete => (
            one == Cardinality::Single && is_container(other),
            "the first must be single, the second multiple or ordered, and both of one base type",
        ),
        _ => return,
    };
    if !fits || differ(first.base_type, second.base_type) {
        report.at(
            location,
            format!(
                "{} compares a value of type {first} with one of type {second}; {wanted}",
                operator.token()
            ),
        );
    }
}

/// Checks, with `reference`, the variable an attribute of an expression at
/// `location` names in place of a number: a template or an outcome variable,
/// as the QTI 3.0.1 information model, section 2.7.2, states for
/// `integerOrVariableRef` and `floatOrVariableRef`.
fn number_reference<T>(
    reference: &mut impl FnMut(&Identifier, Wanted, &Location),
    number: &NumberOrVariable<T>,
    location: &Location,
) {
    if let NumberOrVariable::Variable(identifier) = number {
        reference(identifier, Wanted::TemplateOrOutcome, location);
    }
}
