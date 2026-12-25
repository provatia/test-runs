//! The regular expressions that `qti-pattern-match` and the `pattern-mask`
//! attribute are written in, read by [`RegularExpression`] in the grammar of
//! XML Schema Part 2, Appendix F, and compiled to automata. A pattern
//! matches a whole string: Appendix F anchors every regular expression at
//! both ends.
//!
//! The tree read is built as a `regex_syntax` expression, each class taken
//! within the XML characters, the only ones Appendix F identifies, and
//! compiled by `regex_automata`, whose engines "guarantee worst case
//! `O(m * n)` time complexity for all searches", `m` the size of the
//! regular expression and `n` the length of the text (its crate
//! documentation), so a match never backtracks. The bounds below hold `m`,
//! as the pattern's positions and its automaton's bytes, and the product of
//! the positions and `n`, as [`MAX_MATCH_STEPS`].

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

use provatia_qti::expression::PatternMatch;
use provatia_qti::{
    Identifier, RegularExpression, RegularExpressionError, Single, VariableValue, composed,
};
use regex_automata::meta::Regex;
use regex_syntax::hir::{Class, ClassUnicode, ClassUnicodeRange, Hir, Look, Repetition};
use thiserror::Error;

use super::{Scope, Variables, Work, boolean};
use crate::unsupported::ItemSupportError;

/// The longest pattern compiled, in characters. The longest pattern of the
/// QTI 3.0.1 XSD, with the schemas it imports, and of the `qti-examples`
/// corpus has 370 characters.
const MAX_PATTERN_CHARACTERS: usize = 1_024;

/// The positions a pattern may hold: its occurrences of characters and
/// classes once each repetition is unrolled as Appendix F defines it,
/// `S{n,m}` to `m` occurrences of `S` and `S{n,}`, which is `S{n}S*`, to
/// `n + 1`. The patterns of the QTI 3.0.1 XSD, with the schemas it imports,
/// and of the corpus hold at most 87 positions.
const MAX_POSITIONS: usize = 1_000;

/// The heap memory the automaton of a pattern may take, in bytes: 1 MiB.
/// As `Regex::memory_usage` reports, the patterns of the schemas and the
/// corpus take at most 9,980 bytes, `\p{L}{1,20}` takes 310,412, and
/// `.{0,1000}` 369,156.
const MAX_AUTOMATON_BYTES: usize = 1 << 20;

/// The heap memory the automata of an item's patterns may take together, in
/// bytes: 4 MiB, of which a template variable that holds a pattern reserves
/// [`MAX_AUTOMATON_BYTES`].
const MAX_ITEM_AUTOMATON_BYTES: usize = 4 << 20;

/// The greatest product of a pattern's positions and the bytes of a string
/// it is matched against. In a release build, `(a{1,999})*b`, of 1,000
/// positions, took 79 ms against 10,000 bytes of `a`, and 13 ms against the
/// 2,000 this bound allows it; `(.{1,998})*!x`, of 1,000 positions too,
/// took 199 ms against 30,000 bytes of `中`. The most a match took over the
/// content [`MAX_WORK`](super::work::MAX_WORK) was measured on is 354.
const MAX_MATCH_STEPS: usize = 2_000_000;

/// A regular expression of Appendix F, compiled, with its source.
#[derive(Debug, Clone)]
pub(crate) struct Pattern {
    source: String,
    regex: Regex,
    /// The pattern's positions, at least 1.
    positions: usize,
    /// The bytes of the longest string the pattern matches, or `None` when
    /// it matches strings of any length.
    maximum_length: Option<usize>,
}

impl Pattern {
    /// Compiles the regular expression `source`, failing when it breaks
    /// Appendix F's grammar or exceeds a bound on what compiling and
    /// matching it cost.
    pub(crate) fn new(source: &str) -> Result<Pattern, PatternError> {
        Pattern::within(source, MAX_AUTOMATON_BYTES)
    }

    /// The pattern `source` writes, the value of a template variable, or
    /// `None` when the runtime does not compile it, which makes an
    /// expression that matches it NULL, or when compiling it takes more than
    /// is left of `work`: the bytes of its automaton, no more than
    /// [`Patterns::variable`] reserves for it, or, when it is rejected
    /// before one is built, [`MAX_PATTERN_CHARACTERS`]. In a release build,
    /// `\p{L}{1,60}` took 5.5 ms to compile.
    pub(crate) fn of_value(source: &str, work: &Work) -> Option<Pattern> {
        let compiled = Pattern::new(source);
        let units = match &compiled {
            Ok(pattern) => pattern.regex.memory_usage(),
            Err(PatternError::Automaton) => MAX_AUTOMATON_BYTES,
            Err(_) => MAX_PATTERN_CHARACTERS,
        };
        let within = work.spend(units);
        compiled.ok().filter(|_| within)
    }

    /// The work of [`Pattern::matches`] with `text`: its bytes times the
    /// pattern's positions, none where the length alone decides, and more
    /// than a run may do where the match is not run, so that the run stops.
    pub(crate) fn work(&self, text: &str) -> usize {
        let text = &composed(text);
        let steps = self.steps(text);
        if self.too_short(text) {
            0
        } else if steps > MAX_MATCH_STEPS {
            usize::MAX
        } else {
            steps
        }
    }

    /// Whether the whole of `text` matches the pattern, or `None` when its
    /// bytes times the pattern's positions exceed [`MAX_MATCH_STEPS`]. A
    /// text longer than any string the pattern matches does not match,
    /// whatever its length. Text and pattern are both [`composed`].
    pub(crate) fn matches(&self, text: &str) -> Option<bool> {
        let text = &composed(text);
        if self.too_short(text) {
            return Some(false);
        }
        (self.steps(text) <= MAX_MATCH_STEPS).then(|| self.regex.is_match(text.as_ref()))
    }

    /// The bytes of `text` times the pattern's positions.
    fn steps(&self, text: &str) -> usize {
        self.positions.saturating_mul(text.len())
    }

    /// Whether every string the pattern matches is shorter than `text`.
    fn too_short(&self, text: &str) -> bool {
        self.maximum_length
            .is_some_and(|maximum| text.len() > maximum)
    }

    /// Compiles `source` into an automaton of at most `limit` bytes, no more
    /// than [`MAX_AUTOMATON_BYTES`]. Beyond a `limit` below that bound, the
    /// item's budget is spent.
    fn within(source: &str, limit: usize) -> Result<Pattern, PatternError> {
        if source.chars().nth(MAX_PATTERN_CHARACTERS).is_some() {
            return Err(PatternError::Length);
        }
        let expression: RegularExpression = composed(source)
            .parse()
            .map_err(PatternError::RegularExpression)?;
        let lowered = lowered(&expression)?;
        let anchored = Hir::concat(vec![
            Hir::look(Look::Start),
            lowered.hir,
            Hir::look(Look::End),
        ]);
        let beyond = if limit < MAX_AUTOMATON_BYTES {
            PatternError::Budget
        } else {
            PatternError::Automaton
        };
        // Only the PikeVM runs, whatever engines the features of another
        // crate of a build enable, so that the bounds mean the same in every
        // build.
        let config = Regex::config()
            .nfa_size_limit(Some(limit))
            .hybrid(false)
            .dfa(false)
            .onepass(false)
            .backtrack(false);
        let regex = Regex::builder()
            .configure(config)
            .build_from_hir(&anchored)
            // Of the failures of `regex_automata`'s NFA compiler, one
            // expression without capturing groups or word boundaries meets
            // only the size limit, so the error says nothing more.
            .map_err(|_| beyond)?;
        if regex.memory_usage() > limit {
            return Err(beyond);
        }
        Ok(Pattern {
            source: source.to_owned(),
            regex,
            positions: lowered.positions.max(1),
            maximum_length: anchored.properties().maximum_len(),
        })
    }
}

// Two patterns of one source match the same strings.
impl PartialEq for Pattern {
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source
    }
}

/// The regular expression of a `qti-pattern-match`: compiled when the
/// item's content is built, or the value of a template variable, which the
/// session compiles when the variable is set.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PatternSource {
    Compiled(Pattern),
    Variable(Identifier),
}

impl PatternSource {
    /// The pattern of `pattern_match`: a regular expression, compiled into
    /// `patterns`, or a template variable of `scope` that holds one, as
    /// interpretation INT-052 reads a reference in braces.
    pub(super) fn of(
        pattern_match: &PatternMatch,
        scope: &impl Scope,
        patterns: &Patterns,
    ) -> Result<Self, ItemSupportError> {
        match pattern_match.variable() {
            Some(identifier) => {
                if !scope.template(&identifier) {
                    return Err(ItemSupportError::UndeclaredVariable(identifier));
                }
                patterns.variable(&identifier)?;
                Ok(PatternSource::Variable(identifier))
            }
            None => patterns
                .compile(&pattern_match.pattern)
                .map(PatternSource::Compiled),
        }
    }

    /// `qti-pattern-match` of `value`: whether the string matches the
    /// whole pattern, or NULL when `value` is NULL, as the QTI 3.0.1
    /// information model, section 2.11.3.41, states, or no single string.
    /// The value is NULL too when the pattern's variable holds no pattern
    /// the runtime compiles, and a match that is not run ([`Pattern::work`])
    /// stops the run, as interpretation INT-053 reads the operator.
    pub(super) fn matches(
        &self,
        value: &VariableValue,
        variables: &impl Variables,
    ) -> VariableValue {
        let VariableValue::Single(Single::String(text)) = value else {
            return VariableValue::Null;
        };
        let pattern = match self {
            PatternSource::Compiled(pattern) => Some(pattern),
            PatternSource::Variable(identifier) => variables.pattern(identifier),
        };
        pattern
            .filter(|pattern| variables.work().spend(pattern.work(text)))
            .and_then(|pattern| pattern.matches(text))
            .map_or(VariableValue::Null, boolean)
    }
}

/// The patterns of one item while its content is built: the bytes of
/// [`MAX_ITEM_AUTOMATON_BYTES`] their automata leave, and the template
/// variables that hold patterns.
pub(crate) struct Patterns {
    remaining: Cell<usize>,
    variables: RefCell<BTreeSet<Identifier>>,
}

impl Patterns {
    /// The patterns of an item whose content is about to be built.
    pub(crate) fn new() -> Patterns {
        Patterns {
            remaining: Cell::new(MAX_ITEM_AUTOMATON_BYTES),
            variables: RefCell::new(BTreeSet::new()),
        }
    }

    /// Compiles `source`, a pattern the item writes, within the bytes the
    /// item's other patterns leave, or fails with why the runtime does not
    /// run the item.
    pub(crate) fn compile(&self, source: &str) -> Result<Pattern, ItemSupportError> {
        let remaining = self.remaining.get();
        let pattern =
            Pattern::within(source, remaining.min(MAX_AUTOMATON_BYTES)).map_err(|error| {
                ItemSupportError::Pattern {
                    pattern: source.to_owned(),
                    error,
                }
            })?;
        self.remaining
            .set(remaining.saturating_sub(pattern.regex.memory_usage()));
        Ok(pattern)
    }

    /// Records that the template variable `identifier` holds a pattern,
    /// reserving [`MAX_AUTOMATON_BYTES`] for it when it is first recorded,
    /// or fails when the item's other patterns leave less.
    pub(crate) fn variable(&self, identifier: &Identifier) -> Result<(), ItemSupportError> {
        if self.variables.borrow().contains(identifier) {
            return Ok(());
        }
        let remaining = self.remaining.get();
        if remaining < MAX_AUTOMATON_BYTES {
            return Err(ItemSupportError::Pattern {
                pattern: format!("{{{identifier}}}"),
                error: PatternError::Budget,
            });
        }
        self.remaining.set(remaining - MAX_AUTOMATON_BYTES);
        self.variables.borrow_mut().insert(identifier.clone());
        Ok(())
    }

    /// The template variables recorded as holding patterns.
    pub(crate) fn into_variables(self) -> BTreeSet<Identifier> {
        self.variables.into_inner()
    }
}

/// Why the runtime does not compile a regular expression: its syntax, or a
/// bound on its cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PatternError {
    /// The text is no regular expression of Appendix F, or exceeds a bound
    /// on reading one.
    #[error("{0}")]
    RegularExpression(RegularExpressionError),
    /// The pattern is longer than 1,024 characters.
    #[error("the pattern is longer than {} characters", MAX_PATTERN_CHARACTERS)]
    Length,
    /// The pattern holds more than 1,000 positions: occurrences of
    /// characters and classes once each repetition is unrolled, `S{n,m}` to
    /// `m` occurrences of `S` and `S{n,}` to `n + 1`.
    #[error(
        "the pattern holds more than {} characters and classes once its repetitions are unrolled",
        MAX_POSITIONS
    )]
    Positions,
    /// The automaton needs more than 1 MiB.
    #[error(
        "the pattern's automaton needs more than {} bytes",
        MAX_AUTOMATON_BYTES
    )]
    Automaton,
    /// The automata of the item's patterns need more than 4 MiB together,
    /// 1 MiB of them reserved for each template variable that holds a
    /// pattern.
    #[error(
        "the automata of the item's patterns need more than {} bytes",
        MAX_ITEM_AUTOMATON_BYTES
    )]
    Budget,
}

/// An expression lowered, with its positions.
struct Lowered {
    hir: Hir,
    positions: usize,
}

/// `expression` as a `regex_syntax` expression, failing when its positions
/// exceed [`MAX_POSITIONS`].
fn lowered(expression: &RegularExpression) -> Result<Lowered, PatternError> {
    let lowered = match expression {
        RegularExpression::Class(class) => Lowered {
            hir: Hir::class(Class::Unicode(ClassUnicode::new(
                class
                    .within_xml()
                    .ranges()
                    .map(|(first, last)| ClassUnicodeRange::new(first, last)),
            ))),
            positions: 1,
        },
        RegularExpression::Sequence(pieces) => {
            let (hirs, positions) = all(pieces)?;
            Lowered {
                hir: Hir::concat(hirs),
                positions,
            }
        }
        RegularExpression::Choice(branches) => {
            let (hirs, positions) = all(branches)?;
            Lowered {
                hir: Hir::alternation(hirs),
                positions,
            }
        }
        RegularExpression::Repeat {
            expression,
            min,
            max,
        } => {
            let inner = lowered(expression)?;
            // An expression without positions matches only the empty
            // string, as any repetition of it does.
            if inner.positions == 0 {
                return Ok(inner);
            }
            let occurrences = match max {
                Some(max) => u64::from(*max),
                None => u64::from(*min) + 1,
            };
            Lowered {
                positions: usize::try_from(occurrences)
                    .ok()
                    .and_then(|occurrences| occurrences.checked_mul(inner.positions))
                    .filter(|positions| *positions <= MAX_POSITIONS)
                    .ok_or(PatternError::Positions)?,
                hir: Hir::repetition(Repetition {
                    min: *min,
                    max: *max,
                    greedy: true,
                    sub: Box::new(inner.hir),
                }),
            }
        }
    };
    if lowered.positions > MAX_POSITIONS {
        Err(PatternError::Positions)
    } else {
        Ok(lowered)
    }
}

/// Each of `expressions` lowered, with their positions in all.
fn all(expressions: &[RegularExpression]) -> Result<(Vec<Hir>, usize), PatternError> {
    let mut positions = 0;
    let mut hirs = Vec::with_capacity(expressions.len());
    for expression in expressions {
        let lowered = lowered(expression)?;
        positions += lowered.positions;
        if positions > MAX_POSITIONS {
            return Err(PatternError::Positions);
        }
        hirs.push(lowered.hir);
    }
    Ok((hirs, positions))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use provatia_qti::expression::Expression as Model;
    use provatia_qti::{AssessmentItem, Location};

    use super::*;
    use crate::expression::{Expression, ItemScope};

    fn compiled(source: &str) -> Pattern {
        Pattern::new(source).expect("the pattern compiles")
    }

    fn failure(source: &str) -> PatternError {
        match Pattern::new(source) {
            Ok(_) => panic!("{source} is rejected"),
            Err(failure) => failure,
        }
    }

    /// Asserts that each pattern matches the first strings of its case and
    /// none of the second.
    fn assert_matches(cases: &[(&str, &[&str], &[&str])]) {
        for (source, matching, other) in cases {
            let pattern = compiled(source);
            for text in *matching {
                assert_eq!(pattern.matches(text), Some(true), "{source} on {text:?}");
            }
            for text in *other {
                assert_eq!(pattern.matches(text), Some(false), "{source} on {text:?}");
            }
        }
    }

    #[test]
    fn branches_pieces_and_groups_match_whole_strings() {
        assert_matches(&[
            // Branches, an empty branch, and the empty regular expression.
            ("Mars|Venus", &["Mars", "Venus"], &["MarsVenus", "Mar", ""]),
            ("Mars|", &["Mars", ""], &["M"]),
            ("", &[""], &["a"]),
            // Quantifiers.
            ("ab?c", &["ac", "abc"], &["abbc"]),
            ("ab*c", &["ac", "abc", "abbbc"], &["adc"]),
            ("ab+c", &["abc", "abbc"], &["ac"]),
            ("a{2}", &["aa"], &["a", "aaa"]),
            ("a{2,}", &["aa", "aaaaa"], &["a"]),
            ("a{1,3}", &["a", "aaa"], &["", "aaaa"]),
            ("a{0,0}", &[""], &["a"]),
            ("a{0}b", &["b"], &["ab"]),
            // Groups.
            ("(ab)+", &["ab", "abab"], &["", "aba"]),
            ("(a|bc)d", &["ad", "bcd"], &["abcd", "d"]),
            ("()", &[""], &["a"]),
            ("(){3}", &[""], &["a"]),
            // Anchoring at both ends, with the examples of Appendix F.
            ("A.*Z", &["AZ", "A to Z"], &["xAZ", "AZx", "A\nZ"]),
            (".*AAA.*", &["AAA", "xxAAAyy"], &["AAxA"]),
            // `^` and `$` are normal characters.
            ("^a$", &["^a$"], &["a"]),
            ("a$|^b", &["a$", "^b"], &["a", "b"]),
        ]);
    }

    /// Appendix F anchors a regular expression "at the head and tail" of the
    /// string, and a line end is neither, though the `^` and `$` of other
    /// dialects match beside one.
    #[test]
    fn a_match_spans_the_string_from_its_head_to_its_tail() {
        assert_matches(&[
            (
                "Mars",
                &["Mars"],
                &["Mars\n", "Mars\r\n", "Mars\r", "\nMars", "Mars\nMars"],
            ),
            ("Mars\\n", &["Mars\n"], &["Mars", "Mars\n\n"]),
            ("[a-z]+", &["mars"], &["mars\nvenus", "mars\n"]),
            ("Mars|Venus", &["Venus"], &["Mars\nVenus", "Venus\n"]),
        ]);
    }

    /// The test of interpretation INT-122 of the conformance suite.
    #[test]
    fn a_letter_and_its_accent_match_as_one_character_or_as_two() {
        let texts: &[&str] = &["Hu\u{1EBF}", "Hue\u{302}\u{301}"];
        assert_matches(&[
            ("Hu\u{1EBF}", texts, &["Hue"]),
            ("Hue\u{302}\u{301}", texts, &["Hue"]),
            ("H.{2}", texts, &["Hue\u{302}\u{301}!"]),
        ]);
    }

    #[test]
    fn classes_match_their_xml_characters() {
        assert_matches(&[
            (
                r"\p{Lu}\p{Ll}*",
                &["Phobos", "\u{C9}t\u{E9}"],
                &["phobos", ""],
            ),
            ("[a-z-[aeiou]]+", &["phbs"], &["phobos"]),
            ("[a--[b]]+", &["a-a"], &["ab"]),
            (
                r"([0-9.\\-]{0,10})",
                &["", "-1.5", "\\"],
                &["a", "12345678901"],
            ),
            // A class matches no character outside the XML characters.
            ("[^a]", &["b", "\u{10000}"], &["\u{1}", "\u{FFFE}"]),
            (".", &["\u{FFFD}"], &["\u{0}", "\u{B}"]),
            (r"\P{L}", &["1"], &["\u{1F}"]),
        ]);
    }

    #[test]
    fn a_text_outside_appendix_f_is_rejected_with_the_failure_of_reading_it() {
        assert_eq!(
            failure("a**"),
            PatternError::RegularExpression(RegularExpressionError::Syntax { position: 2 })
        );
    }

    #[test]
    fn a_pattern_beyond_a_bound_is_rejected() {
        // Classes of three characters, so that the length, not the
        // positions, is the bound met.
        let of_length = |length: usize| "[a]".repeat(length / 3) + &"a".repeat(length % 3);
        compiled(&of_length(MAX_PATTERN_CHARACTERS));
        assert_eq!(
            failure(&of_length(MAX_PATTERN_CHARACTERS + 1)),
            PatternError::Length
        );

        for source in ["a{1000}", "(ab){500}", "(a{10}){100}", "a{0,1000}"] {
            assert_eq!(compiled(source).positions, 1_000, "{source}");
        }
        for source in [
            "a{1001}",
            "(ab){501}",
            "(a{10}){101}",
            "(a{1,9999})*b",
            "a{4294967295}",
        ] {
            assert_eq!(failure(source), PatternError::Positions, "{source}");
        }
        compiled("(){4294967295}");

        compiled(r"\p{L}{1,20}");
        assert_eq!(failure(r"\p{L}{1,200}"), PatternError::Automaton);
    }

    /// `S{n,}` denotes the strings of `S{n}S*` in Appendix F, so it holds
    /// `n + 1` times the positions of `S`.
    #[test]
    fn a_repetition_without_an_end_counts_its_minimum_and_one_more() {
        for (unbounded, expanded) in [
            ("a{999,}", "a{999}a*"),
            ("(ab){499,}", "(ab){499}(ab)*"),
            ("(a{9}){99,}", "(a{9}){99}(a{9})*"),
            ("a{0,}", "a*"),
        ] {
            assert_eq!(
                compiled(unbounded).positions,
                compiled(expanded).positions,
                "{unbounded}"
            );
        }
        assert_eq!(compiled("a{999,}").positions, MAX_POSITIONS);
        assert_eq!(compiled("(ab){499,}").positions, MAX_POSITIONS);
        for source in ["a{1000,}", "(ab){500,}", "(a{10}){100,}"] {
            assert_eq!(failure(source), PatternError::Positions, "{source}");
        }
    }

    /// The test of interpretation INT-053 of the conformance suite.
    #[test]
    fn a_text_beyond_the_steps_of_a_match_is_not_matched() {
        let pattern = compiled("(.{1,99})*!x");
        assert_eq!(pattern.positions, 101);
        let longest = MAX_MATCH_STEPS / 101;
        assert_eq!(pattern.matches(&"a".repeat(longest)), Some(false));
        assert_eq!(pattern.matches(&"a".repeat(longest + 1)), None);
        let whole = compiled("(a{1,999})*b");
        assert_eq!(whole.work(&"a".repeat(2_000)), MAX_MATCH_STEPS);
        assert_eq!(whole.work(&"a".repeat(2_001)), usize::MAX, "the run stops");
        assert_eq!(whole.matches(&"a".repeat(2_000)), Some(false));
        assert_ne!(whole, pattern, "patterns of two sources");
        // A text longer than any match is not matched, whatever its length.
        let bounded = compiled("[0-9]{4}");
        assert_eq!(bounded.matches(&"1".repeat(1 << 21)), Some(false));
        assert_eq!(bounded.work("19690"), 0, "no match is run");
        assert_eq!(bounded.matches("1969"), Some(true));
    }

    /// A backtracking matcher tries each way of splitting the `a`s among
    /// the groups, a number that grows exponentially with the text's
    /// length; the automaton answers within the steps the pattern's
    /// positions allow it.
    #[test]
    fn nested_quantifiers_match_without_backtracking() {
        let pattern = compiled("((a|aa){1,10}){32,}b");
        assert_eq!(pattern.positions, 991);
        let longest = MAX_MATCH_STEPS / 991;
        let text = "a".repeat(longest);
        assert!(pattern.steps(&text) <= MAX_MATCH_STEPS);
        assert_eq!(pattern.matches(&text), Some(false));
        let ended = format!("{}b", &text[1..]);
        assert_eq!(pattern.matches(&ended), Some(true));
        assert_eq!(pattern.matches(&format!("{text}b")), None);
    }

    #[test]
    fn the_patterns_of_an_item_share_its_budget() {
        let letters = r"\p{L}{1,20}";
        let bytes = compiled(letters).regex.memory_usage();
        let patterns = Patterns::new();
        let mut fitted = 0;
        let failure = loop {
            match patterns.compile(letters) {
                Ok(_) => fitted += 1,
                Err(failure) => break failure,
            }
        };
        assert_eq!(fitted, MAX_ITEM_AUTOMATON_BYTES / bytes);
        assert_eq!(
            failure,
            ItemSupportError::Pattern {
                pattern: r"\p{L}{1,20}".to_owned(),
                error: PatternError::Budget,
            }
        );
        patterns.compile("[0-9]{4}").expect("a small pattern fits");

        let variables = Patterns::new();
        let mask = Identifier::from_static("MASK");
        for _ in 0..8 {
            variables
                .variable(&mask)
                .expect("a variable is reserved once");
        }
        for name in ["A", "B", "C"] {
            variables
                .variable(&Identifier::from_static(name))
                .expect("four variables fit");
        }
        assert_eq!(
            variables.variable(&Identifier::from_static("D")),
            Err(ItemSupportError::Pattern {
                pattern: "{D}".to_owned(),
                error: PatternError::Budget,
            })
        );
        assert_eq!(variables.into_variables().len(), 4);
    }

    /// The test of interpretation INT-052 of the conformance suite.
    #[test]
    fn the_variable_of_a_pattern_is_a_template_variable() {
        let item = AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-outcome-declaration identifier="NAME" cardinality="single" base-type="string"/>
                 <qti-template-declaration identifier="MASK" cardinality="single" base-type="string"/>
               </qti-assessment-item>"#,
        )
        .expect("the item reads");
        let pattern_match = |pattern: &str| {
            Model::PatternMatch(PatternMatch {
                pattern: pattern.to_owned(),
                operand: Box::new(Model::Null),
                location: Location::default(),
            })
        };
        let mask = Identifier::from_static("MASK");
        let patterns = Patterns::new();
        let scope = ItemScope {
            item: &item,
            declarations: &crate::item_session::Declarations::of(&item),
            spaces: &BTreeMap::new(),
        };
        assert_eq!(
            Expression::of(&pattern_match("{MASK}"), &scope, &patterns),
            Ok(Expression::PatternMatch(
                PatternSource::Variable(mask.clone()),
                Box::new(Expression::Null)
            ))
        );
        assert_eq!(
            Expression::of(&pattern_match("{NAME}"), &scope, &patterns),
            Err(ItemSupportError::UndeclaredVariable(
                Identifier::from_static("NAME")
            ))
        );
        assert_eq!(
            patterns.into_variables().into_iter().collect::<Vec<_>>(),
            [mask]
        );
    }
}
