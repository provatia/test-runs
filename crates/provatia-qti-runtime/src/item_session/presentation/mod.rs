//! Presented content: the item as a session presents it, with the choices
//! in the session's order, the template blocks, template inlines, and
//! choices its template variables show, its printed variables printed, its
//! template variables substituted into MathML and object parameters, and
//! the feedback its outcome values make visible, in place (QTI 3.0.1
//! information model, sections 2.2.1 and 2.3.3, and the `show-hide`
//! characteristics of each).

mod decimal;
mod format;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use format::Format;
use provatia_qti::content::{
    BodyPart, BodyPartMut, HtmlInline, HtmlPartMut, HtmlText, Inline, Param, PrintedVariable,
    ValueType,
};
use provatia_qti::xml::replace_inadmissible;
use provatia_qti::{
    AssessmentItem, ExtensionElement, ExtensionNode, Identifier, NumberOrVariable, Single,
    VariableValue,
};

use super::variables::{COMPLETION_STATUS, CompletionStatus};
use super::visibility::{self, Visibility};
use super::{ItemContent, ItemSession, ItemState, shuffle};

/// The bound on the text the variables of one presentation print, in
/// bytes of UTF-8: a printed variable, a MathML identifier, or an object
/// parameter whose text would pass it prints nothing. One conversion writes
/// at most about 1400 characters, and a container holds up to 65,536
/// values, so without a bound one printed variable could print about 90 MB.
const MAX_PRINTED_BYTES: usize = 1 << 20;

/// The bound on the work of printing the variables of one presentation, a
/// unit for each value written and each byte of its text, also of a text
/// that passes [`MAX_PRINTED_BYTES`] and is dropped: once it is spent,
/// every further variable prints nothing.
const MAX_PRINTING_WORK: usize = 16 << 20;

/// Whether an item is presented with its feedback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feedback {
    /// The feedback the outcome values make visible is shown, and printed
    /// outcome variables print their values.
    Shown,
    /// The item is presented as at the start of an attempt, as the QTI
    /// 3.0.1 information model, section 7.19.3, defines the absence of
    /// feedback: no modal feedback is shown, and the outcomes take the
    /// values they start with, which decide the feedback blocks, inline
    /// feedback, and printed outcome variables (interpretation INT-029).
    Withheld,
}

/// The item `content` holds as `session` presents it, with or without
/// `feedback`: its `candidate` view, with the session's choice orders,
/// without the template content, choices, and feedback the variables hide,
/// but for the text of a hidden hottext,
/// with its variables printed and substituted, and with the modal feedback
/// visible once response processing has run, "shown to the candidate
/// directly following response processing" (section 2.6).
pub(crate) fn present(
    session: &ItemSession,
    content: &ItemContent,
    feedback: Feedback,
) -> AssessmentItem {
    let values = Values::new(session, content, feedback);
    let value = |identifier: &Identifier| values.value(identifier);
    let mut printer = Printer::of_item(&value, content);
    let mut presented = content.view().clone();
    let processed = feedback == Feedback::Shown
        && (session.state() == ItemState::Closed || session.between_attempts());
    if let Some(body) = &mut presented.item_body {
        body.visit_inline_mut(|inline| keep_text_of_hidden(inline, &values));
    }
    presented.retain(
        |part| values.shows(part),
        |modal| {
            processed
                && Visibility::new(
                    &modal.outcome_identifier,
                    &modal.identifier,
                    Some(modal.show_hide),
                )
                .shown(|identifier| values.value(identifier))
        },
    );
    if let Some(body) = &mut presented.item_body {
        body.visit_inline_mut(|inline| printer.print_in(inline));
        body.visit_mut(|part| printer.substitute(part));
    }
    if let Some(catalogs) = &mut presented.catalog_info {
        catalogs.visit_inline_mut(|inline| printer.print_in(inline));
        catalogs.visit_mut(|part| printer.substitute(part));
    }
    for modal in &mut presented.modal_feedbacks {
        modal.visit_inline_mut(|inline| printer.print_in(inline));
        modal.visit_mut(|part| printer.substitute(part));
    }
    shuffle::present(&mut presented, &session.choice_orders);
    presented
}

/// Replaces `inline`, where it is a hottext `values` hide, by its content in
/// a `span`: "the content of the choice must still be presented to the
/// candidate as if it were simply part of the surrounding material" (QTI
/// 3.0.1 information model, section 5.65).
fn keep_text_of_hidden(inline: &mut Inline, values: &Values<'_>) {
    if let Inline::Hottext(hottext) = inline
        && !values.shows(BodyPart::Hottext(hottext))
    {
        *inline = Inline::Html(HtmlInline::Span(Box::new(HtmlText {
            attributes: hottext.attributes.clone(),
            content: std::mem::take(&mut hottext.content),
        })));
    }
}

/// The values a presentation reads: those of the session, except that,
/// with feedback withheld, each outcome takes the value it starts an
/// attempt with.
struct Values<'s> {
    session: &'s ItemSession,
    /// With feedback withheld, the value each outcome starts an attempt
    /// with, `completionStatus` among them.
    outcomes: Option<BTreeMap<Identifier, VariableValue>>,
}

impl<'s> Values<'s> {
    fn new(session: &'s ItemSession, content: &ItemContent, feedback: Feedback) -> Self {
        let outcomes = (feedback == Feedback::Withheld).then(|| {
            let completion = if session.num_attempts == 0 {
                CompletionStatus::NotAttempted
            } else {
                CompletionStatus::Unknown
            };
            let mut outcomes = session.outcome_defaults(content);
            outcomes.insert(
                COMPLETION_STATUS.clone(),
                VariableValue::Single(Single::Identifier(Identifier::from_static(
                    completion.token(),
                ))),
            );
            outcomes
        });
        Self { session, outcomes }
    }

    /// The value of the variable `identifier`.
    fn value(&self, identifier: &Identifier) -> Option<Cow<'_, VariableValue>> {
        self.outcomes
            .as_ref()
            .and_then(|outcomes| outcomes.get(identifier))
            .map(Cow::Borrowed)
            .or_else(|| self.session.value_of(identifier))
    }

    /// Whether `part` is shown by the values.
    fn shows(&self, part: BodyPart<'_>) -> bool {
        visibility::shows(part, |identifier| self.value(identifier))
    }
}

/// The value of a variable by its identifier, as a presentation reads it.
type Lookup<'v> = dyn Fn(&Identifier) -> Option<Cow<'v, VariableValue>> + 'v;

/// What prints the variables of one presentation, within
/// [`MAX_PRINTED_BYTES`] and [`MAX_PRINTING_WORK`].
pub(crate) struct Printer<'v> {
    value: &'v Lookup<'v>,
    /// The template variables declared with `math-variable`.
    math_variables: BTreeSet<&'v Identifier>,
    /// The template variables declared with `param-variable`.
    param_variables: BTreeSet<&'v Identifier>,
    /// The bytes left to print.
    left: usize,
    /// The work left.
    work: usize,
}

impl<'v> Printer<'v> {
    /// The printer of content that declares no template variable, such as
    /// test feedback, whose variables `value` gives.
    pub(crate) fn new(value: &'v Lookup<'v>) -> Self {
        Self {
            value,
            math_variables: BTreeSet::new(),
            param_variables: BTreeSet::new(),
            left: MAX_PRINTED_BYTES,
            work: MAX_PRINTING_WORK,
        }
    }

    /// The printer of the item `content`, whose variables `value` gives.
    fn of_item(value: &'v Lookup<'v>, content: &'v ItemContent) -> Self {
        let declared = |flag: fn(&provatia_qti::TemplateDeclaration) -> bool| {
            content
                .item()
                .template_declarations
                .iter()
                .filter(move |declaration| flag(declaration))
                .map(|declaration| &declaration.identifier)
                .collect()
        };
        Self {
            value,
            math_variables: declared(|declaration| {
                declaration
                    .math_variable
                    .as_ref()
                    .is_some_and(|flag| *flag.value())
            }),
            param_variables: declared(|declaration| {
                declaration
                    .param_variable
                    .as_ref()
                    .is_some_and(|flag| *flag.value())
            }),
            left: MAX_PRINTED_BYTES,
            work: MAX_PRINTING_WORK,
        }
    }

    /// `inline` with a printed variable replaced by the text of its value.
    pub(crate) fn print_in(&mut self, inline: &mut Inline) {
        if let Inline::PrintedVariable(printed) = inline {
            let text = self.print(&printed.identifier, &Style::of(printed));
            *inline = Inline::Text(text);
        }
    }

    /// `part` with the template variables it names substituted: in a
    /// MathML expression, and in a parameter of an object.
    fn substitute(&mut self, part: BodyPartMut<'_>) {
        match part {
            BodyPartMut::Math(math) => self.substitute_math(math),
            BodyPartMut::Html(HtmlPartMut::Param(param)) => self.substitute_param(param),
            _ => {}
        }
    }

    /// `element`, a MathML element, with each `mi` and `ci` whose content
    /// names a template variable declared with `math-variable` replaced by
    /// an `mn` and a `cn` holding its value (section 2.3.3: "all instances
    /// of 'mi' and 'ci' that match the name of the template variable must
    /// be replaced by 'mn' and 'cn' respectively with the template
    /// variable's value as their content"). MathML ignores the whitespace
    /// around a token's content, and so does the match.
    fn substitute_math(&mut self, element: &mut ExtensionElement) {
        let replacement = match element.name.as_str() {
            "mi" => Some("mn"),
            "ci" => Some("cn"),
            _ => None,
        };
        let named = match element.content.as_slice() {
            [ExtensionNode::Text(text)] => text.trim().parse::<Identifier>().ok(),
            _ => None,
        };
        if let (Some(replacement), Some(variable)) = (replacement, named)
            && self.math_variables.contains(&variable)
        {
            let text = self.print(&variable, &Style::default());
            replacement.clone_into(&mut element.name);
            element.content = vec![ExtensionNode::Text(text)];
            return;
        }
        for node in &mut element.content {
            if let ExtensionNode::Element(child) = node {
                self.substitute_math(child);
            }
        }
    }

    /// `param` with its value replaced by that of the template variable it
    /// names, when the variable is declared with `param-variable` (section
    /// 7.29.2): of base type uri when the value is read as a reference, and
    /// of a base type other than file, which "cannot be used in parameter
    /// expansion".
    fn substitute_param(&mut self, param: &mut Param) {
        let Ok(variable) = param.value.parse::<Identifier>() else {
            return;
        };
        if !self.param_variables.contains(&variable) {
            return;
        }
        let expands = (self.value)(&variable).is_none_or(|value| {
            value.singles().all(|single| match param.valuetype {
                ValueType::Ref => matches!(single, Single::Uri(_)),
                ValueType::Data => !matches!(single, Single::File(_)),
            })
        });
        if expands {
            param.value = self.print(&variable, &Style::default());
        }
    }

    /// The text the variable `identifier` prints in `style`, by default
    /// that of a printed variable without other attributes (interpretation
    /// INT-048), or nothing when it passes a bound: nothing for NULL; for a
    /// container, the value at `index`, counted from 1, of an ordered one,
    /// or else each value with `delimiter` between them; for a record, the
    /// value of `field`, or else each field as its name,
    /// `mapping-indicator`, and value with `delimiter` between them (QTI
    /// 3.0.1 information model, section 7.30, read as interpretation INT-049
    /// states).
    fn print(&mut self, identifier: &Identifier, style: &Style<'_>) -> String {
        let value_of = self.value;
        let parameter = |parameter: &NumberOrVariable<i64>| match parameter {
            NumberOrVariable::Number(number) => Some(*number.value()),
            NumberOrVariable::Variable(variable) => match value_of(variable)?.as_ref() {
                VariableValue::Single(Single::Integer(value)) => Some(*value),
                _ => None,
            },
        };
        let base = style.base.and_then(parameter).unwrap_or(10);
        let index = style.index.and_then(parameter);
        let single = |single| text(single, style, base);
        let Some(value) = value_of(identifier) else {
            return String::new();
        };
        match (value.as_ref(), index, style.field) {
            (VariableValue::Ordered(values), Some(index), _) => {
                let value = usize::try_from(index)
                    .ok()
                    .and_then(|index| values.get(index.checked_sub(1)?));
                self.join(value.into_iter().map(single), "")
            }
            (VariableValue::Record(fields), _, Some(field)) => {
                let value = fields.iter().find(|(name, _)| name.as_str() == field);
                self.join(value.into_iter().map(|(_, value)| single(value)), "")
            }
            (VariableValue::Record(fields), _, None) => {
                let indicator = style.mapping_indicator.unwrap_or("=");
                let texts = fields
                    .iter()
                    .map(|(name, value)| Cow::Owned(format!("{name}{indicator}{}", single(value))));
                self.join(texts, style.delimiter.unwrap_or(";"))
            }
            (value, _, _) => self.join(value.singles().map(single), style.delimiter.unwrap_or(";")),
        }
    }

    /// `texts`, as XML can hold them, with `delimiter` between them, taken
    /// from what is left to print, or nothing once they pass it or the work
    /// left, so that no more of them is built.
    fn join<'t>(&mut self, texts: impl Iterator<Item = Cow<'t, str>>, delimiter: &str) -> String {
        let mut joined = String::new();
        for (position, text) in texts.enumerate() {
            let delimiter = if position > 0 { delimiter } else { "" };
            let text = replace_inadmissible(&text);
            let bytes = delimiter.len() + text.len();
            self.work = self.work.saturating_sub(bytes + 1);
            if self.work == 0 || joined.len() + bytes > self.left {
                return String::new();
            }
            joined.push_str(delimiter);
            joined.push_str(&text);
        }
        self.left -= joined.len();
        joined
    }
}

/// The attributes of a printed variable that decide the text of its value.
#[derive(Default)]
struct Style<'p> {
    /// Its `format`, or `None` when it has none or one that is no format.
    format: Option<Format>,
    base: Option<&'p NumberOrVariable<i64>>,
    index: Option<&'p NumberOrVariable<i64>>,
    /// Whether a float's exponent is written as a power of ten; absent, it
    /// is not.
    power_form: bool,
    field: Option<&'p str>,
    delimiter: Option<&'p str>,
    mapping_indicator: Option<&'p str>,
}

impl<'p> Style<'p> {
    /// The style `printed` gives.
    fn of(printed: &'p PrintedVariable) -> Self {
        Self {
            format: printed.format.as_deref().and_then(Format::parse),
            base: printed.base.as_ref(),
            index: printed.index.as_ref(),
            power_form: printed
                .power_form
                .as_ref()
                .is_some_and(|value| *value.value()),
            field: printed.field.as_deref(),
            delimiter: printed.delimiter.as_deref(),
            mapping_indicator: printed.mapping_indicator.as_deref(),
        }
    }
}

/// The text of `value` in `style`, `base` the base its `base` attribute
/// gives: a number by its `format`, or by `%i` for an integer and
/// `%G` for a float or a duration, in seconds, when it has none or none that
/// converts the number (interpretation INT-045); any other value in its
/// QTI form, and a file by its name (interpretation INT-049).
fn text<'s>(value: &'s Single, style: &Style<'_>, base: i64) -> Cow<'s, str> {
    let number = |default: &str, convert: &dyn Fn(&Format) -> Option<String>| {
        style
            .format
            .as_ref()
            .and_then(convert)
            .or_else(|| Format::parse(default).and_then(|format| convert(&format)))
    };
    Cow::Owned(match value {
        Single::Integer(integer) => number("%i", &|format| {
            format.format_integer(*integer, base, style.power_form)
        })
        .unwrap_or_else(|| integer.to_string()),
        Single::Float(float) | Single::Duration(float) => number("%G", &|format| {
            format.format_float(*float, style.power_form)
        })
        .unwrap_or_else(|| float.to_string()),
        Single::Boolean(value) => value.to_string(),
        Single::Identifier(identifier) => return Cow::Borrowed(identifier.as_str()),
        Single::String(text) | Single::Uri(text) => return Cow::Borrowed(text),
        Single::Point(point) => format!("{} {}", point.x, point.y),
        Single::Pair(pair) | Single::DirectedPair(pair) => {
            format!("{} {}", pair.first, pair.second)
        }
        Single::File(file) => return Cow::Borrowed(file.name.as_deref().unwrap_or_default()),
    })
}
