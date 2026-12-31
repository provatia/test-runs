//! The kind `typed`: an answer that a candidate types, a number or a text,
//! as an item of one text entry interaction.

use std::collections::HashSet;
use std::str::FromStr;
use std::{fmt, mem};

use provatia_qti::{as_seen, case_folded};
use serde::{Serialize, Serializer};
use thiserror::Error;
use utoipa::ToSchema;

use super::points::{Points, Total};
use super::reading::Reading;
use super::scoring::{self, Mapped, Scoring, Test};
use super::tree::{Element, Node};
use super::{Ask, Written};

/// The interaction of a typed answer.
pub(super) const INTERACTION: &str = "qti-text-entry-interaction";

/// The characters of an accepted number at most.
const MAX_NUMBER_CHARACTERS: usize = 30;

/// The digits of an accepted whole number at most. A player reads what is
/// typed as a number of JavaScript, which holds each one of so many exactly.
const MAX_WHOLE_DIGITS: usize = 15;

/// The dashes, and the minus sign, for which a keyboard types a hyphen.
const DASHES: &str = "‐‑‒–—―−－";

/// The characters that a number may be typed in for each of ASCII, which
/// stands first: in full width, as an input method of Japanese or Chinese
/// types them, in those of Arabic, and in those of Persian and Urdu. The
/// Arabic mark of thousands, `٬`, does not stand beside the comma, which may
/// come before decimals.
const NUMBER_CHARACTERS: [&str; 13] = [
    "0０٠۰", "1１١۱", "2２٢۲", "3３٣۳", "4４٤۴", "5５٥۵", "6６٦۶", "7７٧۷", "8８٨۸", "9９٩۹",
    ".．٫", ",，", "+＋",
];

/// The attribute by which a field whose response is a text takes a number
/// alone, and its value (interpretation INT-161).
pub(super) const TAKES_NUMBER: (&str, &str) = ("data-takes", "number");

/// The marks that look like an apostrophe.
const APOSTROPHES: &str = "‘’‛ʻʼʾʿ′＇";

/// The marks that stand for an apostrophe between two letters alone, since
/// code is typed with them.
const APOSTROPHES_IN_WORDS: &str = "`´";

/// The characters that a word processor writes, or a page has, for each that a
/// keyboard types. No fraction is one, since `1½` is not `11/2`.
const TYPED: [(&str, &str); 4] = [
    (APOSTROPHES, "'"),
    ("“”„‟«»″", "\""),
    (DASHES, "-"),
    ("…", "..."),
];

/// The answers of a question that is answered by typing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Typed {
    /// Whether the answer is a number or a text, and what is accepted.
    #[serde(flatten)]
    pub accepted: Accepted,
    /// What a wrong answer takes away; 0 when absent.
    #[serde(skip_serializing_if = "Points::is_zero")]
    #[schema(required = false)]
    pub wrong_costs: Points,
}

/// What a candidate types, and the 1 to 20 answers accepted, the first of
/// which a review shows as the right one, without each that one before it
/// accepts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "answer", content = "accepted", rename_all = "snake_case")]
pub enum Accepted {
    /// A number, which counts by its value: `3.5`, `3.50`, and `3,5` are the
    /// same, as are `-3.5` and `- 3.5`, `1384.5` and `1.384,5`, and
    /// `１３８４．５` and `١٣٨٤٫٥`.
    /// Where every accepted number is whole, a whole number is typed, in the
    /// digits of ASCII.
    Number(Vec<Number>),
    /// A text, in any case, with any dash for a hyphen or another dash, with
    /// any mark that looks like an apostrophe for one, with its quotation
    /// marks and dots as a keyboard types them or as a word processor writes
    /// them, and also with a full stop behind it where it ends in a letter or
    /// a digit. It is kept without characters that show nothing, with one space
    /// between its words and none around them.
    Text(Vec<String>),
}

/// A number of at most 30 characters, a whole one of at most 15 digits,
/// without zeros that say nothing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, ToSchema)]
#[schema(as = AcceptedNumber, value_type = String, example = "3.5")]
pub struct Number(String);

/// Why a text is no accepted number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum NumberError {
    /// It is no number, or one of too many characters.
    #[error("must be a number of at most 30 characters, such as 42 or -3.5")]
    NoNumber,
    /// It is a whole number of too many digits.
    #[error("must have at most 15 digits where it is whole; accept a longer one as a text")]
    LongWhole,
}

impl Number {
    /// Whether it has no decimals, so that an item takes it as an integer.
    fn is_whole(&self) -> bool {
        !self.0.contains('.')
    }

    /// The pattern of the ways to type the number, those of
    /// [`Number::pattern_in_ascii`] in all [`NUMBER_CHARACTERS`].
    fn pattern(&self) -> String {
        let mut pattern = String::new();
        let mut is_in_class = false;
        let mut is_escaped = false;
        for character in self.pattern_in_ascii().chars() {
            let ways = NUMBER_CHARACTERS
                .iter()
                .find(|ways| ways.starts_with(character));
            match ways {
                Some(ways) if is_in_class => pattern.push_str(ways),
                // A plus sign is escaped, and a quantifier is not.
                Some(_) if character == '+' && !is_escaped => pattern.push('+'),
                Some(ways) => pattern.extend(["[", ways, "]"]),
                None if character == '\\' => {}
                None if is_escaped => pattern.extend(['\\', character]),
                None => pattern.push(character),
            }
            is_in_class = character == '[' || is_in_class && character != ']';
            is_escaped = character == '\\';
        }
        pattern
    }

    /// `pattern`, one that [`Number::pattern`] writes, in the characters of
    /// ASCII alone.
    fn in_ascii(pattern: &str) -> String {
        let ways = NUMBER_CHARACTERS.iter().copied();
        ways.fold(pattern.to_owned(), |pattern, ways| {
            let ascii = &ways[..1];
            let alone = if ".+".contains(ascii) {
                format!("\\{ascii}")
            } else {
                ascii.to_owned()
            };
            pattern
                .replace(&format!("[{ways}]"), &alone)
                .replace(ways, ascii)
        })
    }

    /// The pattern of the ways to type the number: with a decimal point or
    /// a decimal comma, with zeros that say nothing, with a space after its
    /// sign, and with its thousands parted by another mark than the one before
    /// its decimals, by a space, or by the Arabic mark of thousands. A point or
    /// a comma that stands twice, as in `3.000.000`, parts thousands, and one
    /// alone, as in `1.384`, is always that before decimals.
    ///
    /// Every text that the player gives of the number has to match: a field
    /// for a number refuses the others in words, and `tests/numbers.json`
    /// holds both to the same numbers.
    fn pattern_in_ascii(&self) -> String {
        if self.0 == "0" {
            return format!("\\s*[-+{DASHES}]?\\s*(0+([.,]0*)?|[.,]0+)\\s*");
        }
        let (sign, digits) = match self.0.strip_prefix('-') {
            Some(digits) => (format!("[-{DASHES}]\\s*"), digits),
            None => ("\\+?\\s*".to_owned(), self.0.as_str()),
        };
        let digits = match digits.split_once('.') {
            Some(("0", decimals)) => format!("[.,]{decimals}0*"),
            Some((whole, decimals)) if whole.len() > 3 => {
                let [points, commas] = ["[.\\s٬]?", "[,\\s٬]?"].map(|mark| in_threes(whole, mark));
                format!("({points},|{commas}\\.){decimals}0*")
            }
            Some((whole, decimals)) => format!("{whole}[.,]{decimals}0*"),
            None if digits.len() > 3 => {
                let [points, commas, spaces] =
                    ["[.\\s٬]?", "[,\\s٬]?", "[\\s٬]?"].map(|mark| in_threes(digits, mark));
                let mut ways = vec![format!("{points},0*"), format!("{commas}\\.0*"), spaces];
                if digits.len() > 6 {
                    ways.extend(["\\.", ","].map(|mark| in_threes(digits, mark)));
                }
                format!("({})", ways.join("|"))
            }
            None => format!("{digits}([.,]0*)?"),
        };
        format!("\\s*{sign}0*{digits}\\s*")
    }

    /// The number whose pattern `pattern` is, if it is one's.
    fn of_pattern(pattern: &str) -> Option<Self> {
        let zero = Self("0".to_owned());
        if zero.pattern() == pattern {
            return Some(zero);
        }
        // Every way to part the thousands holds the same digits.
        let ascii = Self::in_ascii(pattern);
        let with_decimals = (ascii.split_once(",|"), ascii.split_once("\\.)"));
        let one_way = if let Some((whole, _)) = ascii.split_once(",0*|") {
            whole.to_owned()
        } else if let (Some((whole, _)), Some((_, decimals))) = with_decimals {
            format!("{whole}[.,]{decimals}")
        } else {
            ascii
        };
        let digits = [
            ("([.,]0*)?", ""),
            ("[.\\s٬]?", ""),
            ("(", ""),
            ("\\s*", ""),
            ("\\+?", ""),
            (&format!("[-{DASHES}]"), "-"),
            ("0*", ""),
            ("[.,]", "."),
        ]
        .iter()
        .fold(one_way, |digits, (syntax, meant)| {
            digits.replace(syntax, meant)
        });
        digits
            .replacen("-.", "-0.", 1)
            .parse()
            .or_else(|_| format!("0{digits}").parse())
            .ok()
            .filter(|number: &Self| number.pattern() == pattern)
    }
}

impl FromStr for Number {
    type Err = NumberError;

    fn from_str(text: &str) -> Result<Self, NumberError> {
        let (sign, digits) = match text.strip_prefix('-') {
            Some(digits) => ("-", digits),
            None => ("", text),
        };
        let (whole, decimals) = digits.split_once('.').unwrap_or((digits, "0"));
        let is_digits =
            |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        if text.len() > MAX_NUMBER_CHARACTERS || !is_digits(whole) || !is_digits(decimals) {
            return Err(NumberError::NoNumber);
        }
        let whole = match whole.trim_start_matches('0') {
            "" => "0",
            whole => whole,
        };
        Ok(Self(match (whole, decimals.trim_end_matches('0')) {
            ("0", "") => "0".to_owned(),
            (whole, "") if whole.len() > MAX_WHOLE_DIGITS => return Err(NumberError::LongWhole),
            (whole, "") => format!("{sign}{whole}"),
            (whole, decimals) => format!("{sign}{whole}.{decimals}"),
        }))
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for Number {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl Accepted {
    /// The answers that are one of `numbers`, each once.
    pub(crate) fn numbers(mut numbers: Vec<Number>) -> Self {
        let mut before = HashSet::new();
        numbers.retain(|number| before.insert(number.clone()));
        Self::Number(numbers)
    }

    /// Whether they are numbers of which one has decimals, so that the text
    /// typed is compared, by patterns.
    fn has_decimals(&self) -> bool {
        matches!(self, Self::Number(numbers) if !numbers.iter().all(Number::is_whole))
    }

    /// The field in which one is typed as the answer `response`.
    pub(super) fn field(&self, response: &str) -> Element {
        let (attribute, value) = TAKES_NUMBER;
        Element::new(INTERACTION)
            .with("response-identifier", response)
            .with_optional(attribute, self.has_decimals().then_some(value))
    }

    /// How many digits the numbers have together where they are compared by
    /// patterns.
    pub(super) fn pattern_digits(&self) -> usize {
        match self {
            Self::Number(numbers) if self.has_decimals() => {
                let digits =
                    |number: &Number| number.0.matches(|it: char| it.is_ascii_digit()).count();
                numbers.iter().map(digits).sum()
            }
            Self::Number(_) | Self::Text(_) => 0,
        }
    }

    /// How many ways there are to write the texts, each of which an item lists.
    pub(super) fn ways(&self) -> usize {
        match self {
            Self::Number(_) => 0,
            Self::Text(texts) => texts.iter().map(|text| ways(text).len()).sum(),
        }
    }

    /// The answers that are one of `texts`, each [`as_seen`], but for one that
    /// shows nothing, or that another before it accepts.
    pub(crate) fn texts(texts: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        let mut before = HashSet::new();
        let texts = texts.into_iter().map(|text| as_seen(text.as_ref()));
        let texts = texts.filter(|text| {
            let is_new = !text.is_empty() && !before.contains(&case_folded(text));
            if is_new {
                before.extend(ways(text).iter().map(|way| case_folded(way)));
            }
            is_new
        });
        Self::Text(texts.collect())
    }

    /// The declaration of the response `identifier` to which these are the
    /// right ones, each for `points`, and its scoring, by which another
    /// takes `cost` away.
    pub(super) fn write(
        &self,
        identifier: &str,
        points: Points,
        cost: Points,
    ) -> (Element, Scoring) {
        let accepted: Vec<String> = match self {
            Self::Number(numbers) => numbers.iter().map(ToString::to_string).collect(),
            // Those stated come first, as the author wrote them.
            Self::Text(texts) => {
                let ways = texts.iter().flat_map(|text| ways(text));
                let mut before = HashSet::new();
                let texts = texts.iter().cloned().chain(ways);
                texts
                    .filter(|text| before.insert(case_folded(text)))
                    .collect()
            }
        };
        let right = |test: Test| Scoring::Right { test, points, cost };
        let response = |base_type: &str| {
            let first = accepted.first().map(String::as_str);
            scoring::response(identifier, "single", base_type, first)
        };
        let mapped = |response: Element| {
            let entries = accepted.iter().map(|accepted| (accepted.as_str(), points));
            let scoring = Scoring::Mapped {
                response: identifier.to_owned(),
                greatest: Total::from(points),
                right: Test::Reaches {
                    response: identifier.to_owned(),
                    points,
                },
            };
            (response.child(scoring::mapping(entries, cost)), scoring)
        };
        match self {
            Self::Number(_) if !self.has_decimals() => {
                let response = response("integer");
                if accepted.len() == 1 && cost.is_zero() {
                    (response, right(Test::Correct(identifier.to_owned())))
                } else {
                    mapped(response)
                }
            }
            // A player reads a decimal comma as no number at all, so the
            // text typed is the response, and is read here.
            Self::Number(numbers) => {
                let test = Test::Patterns {
                    response: identifier.to_owned(),
                    patterns: numbers.iter().map(Number::pattern).collect(),
                };
                (response("string"), right(test))
            }
            Self::Text(_) => mapped(response("string")),
        }
    }

    /// What the response `identifier` of the item of `reading` accepts, the
    /// points of it, and what another response takes away.
    pub(super) fn read(
        reading: &mut Reading<'_>,
        identifier: &str,
    ) -> Option<(Self, Option<Points>, Points)> {
        let declaration = reading.declaration_of(identifier)?;
        let right = scoring::right_values(declaration);
        if right.is_empty() {
            reading.lacks("qti-correct-response");
            return None;
        }
        let is_whole = declaration.attribute("base-type") == Some("integer");
        let numbers = |numbers: Vec<Option<Number>>| {
            let numbers: Option<Vec<_>> = numbers.into_iter().collect();
            numbers.map(Self::numbers)
        };
        let points = reading.points_of(identifier);
        let (accepted, points, cost) = if let Some(mapped) = Mapped::of(declaration) {
            let points = mapped.points();
            let is_right = |(_, given): &&(_, Points)| Some(*given) == points;
            let keys = mapped.entries.iter().filter(is_right).map(|(key, _)| *key);
            let accepted = if is_whole {
                numbers(keys.map(|key| key.trim().parse().ok()).collect())
            } else {
                Some(Self::texts(keys)).filter(|texts| *texts != Self::Text(Vec::new()))
            };
            (accepted, points, mapped.cost)
        } else if is_whole {
            let right = right.iter().map(|value| value.parse().ok()).collect();
            (numbers(right), points, reading.cost_of(identifier))
        } else {
            let patterns = reading.patterns_of(identifier);
            let accepted = patterns
                .iter()
                .map(|pattern| Number::of_pattern(pattern))
                .collect();
            (
                numbers(accepted).filter(|_| !patterns.is_empty()),
                points,
                reading.cost_of(identifier),
            )
        };
        if accepted.is_none() {
            reading.lacks(if is_whole {
                "a right answer of at most 15 digits"
            } else {
                "the points of an accepted answer in qti-mapping"
            });
        }
        Some((accepted?, points, cost))
    }
}

impl Typed {
    /// The answer to `ask` as a part of an item.
    pub(super) fn write(&self, ask: &Ask<'_>) -> Written {
        let (response, scoring) = self
            .accepted
            .write(ask.response, ask.points, self.wrong_costs);
        Written {
            responses: vec![response],
            body: with_field(ask.text.blocks(), self.accepted.field(ask.response)),
            scoring,
        }
    }

    /// The answers of the item of `reading`, and its points.
    pub(super) fn read(reading: &mut Reading<'_>) -> Option<(Self, Option<Points>)> {
        reading.before = without_field(mem::take(&mut reading.before));
        let response = reading.response();
        let (accepted, points, wrong_costs) = Accepted::read(reading, response)?;
        let answers = Self {
            accepted,
            wrong_costs,
        };
        Some((answers, points))
    }
}

/// `text` without the full stop behind the letter or the digit at its end.
pub(super) fn without_stop(text: &str) -> &str {
    let stopped = text.strip_suffix('.');
    stopped
        .filter(|text| text.ends_with(char::is_alphanumeric))
        .unwrap_or(text)
}

/// `text` as a keyboard types it.
pub(super) fn as_typed(text: &str) -> String {
    let text = TYPED
        .iter()
        .fold(text.to_owned(), |text, (written, typed)| {
            text.replace(|character| written.contains(character), typed)
        });
    replaced(&text, APOSTROPHES_IN_WORDS, '\'', |before, after| {
        before.is_alphabetic() && after.is_alphabetic()
    })
}

/// `text` with `mark` for each of the characters `others` that stands, by what
/// is before and after it, where `is_there` says; a space is at either end.
fn replaced(text: &str, others: &str, mark: char, is_there: impl Fn(char, char) -> bool) -> String {
    let mut before = ' ';
    let mut characters = text.chars().peekable();
    let mut written = String::with_capacity(text.len());
    while let Some(character) = characters.next() {
        let after = characters.peek().copied().unwrap_or(' ');
        let is_other = others.contains(character) && is_there(before, after);
        written.push(if is_other { mark } else { character });
        before = character;
    }
    written
}

/// The ways to write the accepted `text`, each once: it, those of [`set`] with
/// each dash for every hyphen or for each between spaces, which a word
/// processor sets alone, and as a keyboard types it with each mark that looks
/// like an apostrophe for every one; and each that ends in a letter or a digit
/// with a full stop as well, as a candidate ends a sentence.
fn ways(text: &str) -> Vec<String> {
    let mut ways = vec![text.to_owned()];
    let mut add = |way: String| {
        if !ways.contains(&way) {
            ways.push(way);
        }
    };
    let typed = as_typed(text);
    let set = set(&typed);
    for way in &set {
        add(way.clone());
    }
    for dash in DASHES.chars() {
        for way in &set {
            add(way.replace('-', dash.encode_utf8(&mut [0; 4])));
            add(replaced(way, "-", dash, |before, after| {
                before.is_whitespace() && after.is_whitespace()
            }));
        }
    }
    for mark in APOSTROPHES.chars() {
        add(typed.replace('\'', mark.encode_utf8(&mut [0; 4])));
    }
    for mark in APOSTROPHES_IN_WORDS.chars() {
        add(replaced(&typed, "'", mark, |before, after| {
            before.is_alphabetic() && after.is_alphabetic()
        }));
    }
    let unstopped = ways
        .iter()
        .filter(|way| way.ends_with(char::is_alphanumeric));
    let stopped: Vec<_> = unstopped.map(|way| format!("{way}.")).collect();
    ways.extend(stopped);
    ways
}

/// `typed`, a text as a keyboard types it, and as a word processor or a phone
/// sets it, which takes an apostrophe at the start of a word for an opening
/// quotation mark, and with that one mended.
fn set(typed: &str) -> [String; 3] {
    let mut opens = true;
    let set = typed.chars().map(|character| {
        let mark = match character {
            '\'' => ['’', '‘'],
            '"' => ['”', '“'],
            _ => {
                opens = character.is_whitespace() || "([{-".contains(character);
                return character;
            }
        };
        mark[usize::from(opens)]
    });
    let set = set.collect::<String>().replace("...", "…");
    let mended = set.replace('‘', "’");
    [typed.to_owned(), set, mended]
}

/// The digits `whole`, parted by `mark` in threes from the last.
fn in_threes(whole: &str, mark: &str) -> String {
    let threes = whole.as_bytes().rchunks(3).rev();
    let threes: Vec<_> = threes.map(String::from_utf8_lossy).collect();
    threes.join(mark)
}

/// The blocks `body` with the `field` of the answer at the end of the last
/// paragraph, or in one of its own after another block.
fn with_field(mut body: Vec<Node>, field: Element) -> Vec<Node> {
    match body.last_mut() {
        Some(Node::Element(paragraph)) if paragraph.name == "p" => {
            if !paragraph.content.is_empty() {
                paragraph.content.push(Node::Text(" ".to_owned()));
            }
            paragraph.content.push(Node::Element(field));
        }
        _ => body.push(Node::Element(Element::new("p").child(field))),
    }
    body
}

/// The blocks `body` without the field of the answer at the end of the
/// last: the text that [`with_field`] was given.
fn without_field(mut body: Vec<Node>) -> Vec<Node> {
    if let Some(Node::Element(paragraph)) = body.last_mut() {
        paragraph.content.retain(|node| {
            node.element()
                .is_none_or(|element| element.name != INTERACTION)
        });
        if let Some(Node::Text(text)) = paragraph.content.last_mut() {
            text.truncate(text.trim_end().len());
            if text.is_empty() {
                paragraph.content.pop();
            }
        }
        let is_empty = paragraph.content.is_empty();
        let mut before = body.iter().rev().skip(1).filter_map(Node::element);
        if is_empty && before.next().is_some_and(|before| before.name != "p") {
            body.pop();
        }
    }
    body
}

/// Whether `block` is a paragraph with the field of the answer at its end.
pub(super) fn ends_with_field(block: &Node) -> bool {
    let last = block.element().and_then(|block| {
        let content = &block.content;
        let last = content.iter().rfind(|node| !node.is_white_space());
        last.and_then(Node::element).filter(|_| block.name == "p")
    });
    last.is_some_and(|last| last.name == INTERACTION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_read_from_the_pattern_of_the_ways_to_type_it() {
        for (text, written) in [
            ("42", "42"),
            ("007", "7"),
            ("0", "0"),
            ("-0.0", "0"),
            ("3.50", "3.5"),
            ("0.5", "0.5"),
            ("-0.05", "-0.05"),
            ("-10.01", "-10.01"),
            ("100", "100"),
            ("1000", "1000"),
            ("-1234567", "-1234567"),
            ("1000.05", "1000.05"),
            ("-1234567.89", "-1234567.89"),
        ] {
            let number: Number = text.parse().expect("a number");
            assert_eq!(number.0, written);
            assert_eq!(Number::of_pattern(&number.pattern()), Some(number));
        }
        let hundreds: Number = "384.5".parse().expect("a number");
        assert_eq!(hundreds.pattern_in_ascii(), "\\s*\\+?\\s*0*384[.,]50*\\s*");
        assert_eq!(
            hundreds.pattern(),
            "\\s*[+＋]?\\s*[0０٠۰]*[3３٣۳][8８٨۸][4４٤۴][.．٫,，][5５٥۵][0０٠۰]*\\s*"
        );
        assert_eq!(Number::of_pattern("[a-z]*"), None);
        for text in ["", "-", "3,5", "1.", ".5", "+1", "1e3", "−1"] {
            assert_eq!(text.parse::<Number>(), Err(NumberError::NoNumber), "{text}");
        }
    }
}
