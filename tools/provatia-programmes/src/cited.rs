//! Reading the JSON of the sheets: the place of what it holds and may not,
//! and what each value rests on.

use std::fmt::{self, Display, Formatter};
use std::ops::{Deref, DerefMut};

use serde::de::{DeserializeOwned, Error, Unexpected};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};
use serde_path_to_error::Segment;

/// A value of a format sheet or a statement of a journey sheet, which cites
/// the documents it is drawn from, or is a placeholder with a reason.
#[derive(Debug, Clone)]
pub(crate) struct Cited<T> {
    value: T,
    /// Whether the owner keeps the value to itself.
    pub(crate) is_placeholder: bool,
}

/// What a value rests on: the members it has beside its own.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Grounds {
    /// The documents it is drawn from.
    #[serde(default)]
    cites: Vec<Citation>,
    /// In place of `cites`, for a value that the owner keeps to itself and a
    /// reference simulation needs.
    pub(crate) placeholder: Option<Placeholder>,
    /// The documents that were looked through for what a journey sheet is
    /// asked and the owner does not say, which is then no value.
    #[serde(skip)]
    unsaid: Vec<String>,
    /// The demands of `demands.json` that it makes.
    #[serde(default, deserialize_with = "listed")]
    pub(crate) demands: Vec<String>,
    /// What a reader needs beside it, such as another document of the owner
    /// that disagrees with it.
    note: Option<String>,
    /// What a candidate is told of the value as it stands, and neither a
    /// quote nor the note holds.
    #[serde(skip)]
    pub(crate) unquoted: Vec<String>,
}

/// Why a value is one that its owner keeps to itself.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Placeholder {
    /// What the owner does not publish, and what the reference simulation
    /// takes instead. That of a fact which only news tells begins with
    /// `Unconfirmed: ` and names the source.
    pub(crate) reason: String,
    /// The documents that were looked through for the value.
    #[serde(default)]
    pub(crate) sought: Vec<String>,
}

/// A place in a document of the owner.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Citation {
    /// Its key in the `documents` of the format sheet.
    document: String,
    /// The page, the article, or the section, as the document numbers it.
    #[expect(dead_code, reason = "people read it")]
    at: String,
    /// A few of its words, where they help.
    quote: Option<String>,
}

impl Grounds {
    /// Takes what a value rests on out of its `members`.
    fn take(members: &mut Map<String, Value>) -> Result<Self, String> {
        let names = ["cites", "placeholder", "demands", "note"];
        let taken = names.iter().filter_map(|name| members.remove_entry(*name));
        let mut grounds: Self = read(taken.collect())?;
        if grounds.placeholder.is_none() {
            let quotes = grounds.cites.iter().filter_map(|of| of.quote.as_ref());
            let texts: Vec<&String> = quotes.chain(&grounds.note).collect();
            let told = told(members).into_iter();
            let unquoted = told.filter(|told| !texts.iter().any(|text| told.stands_in(text)));
            grounds.unquoted = unquoted.map(|told| told.to_string()).collect();
        }
        match (&grounds.placeholder, grounds.cites.is_empty()) {
            (None, true) => Err("cites no document, and is no placeholder".to_owned()),
            (Some(_), false) => Err("is a placeholder, and cites a document".to_owned()),
            (None, false) | (Some(_), true) => Ok(grounds),
        }
    }

    /// The key of each document that it names.
    pub(crate) fn documents(&self) -> impl Iterator<Item = &String> {
        let cited = self.cites.iter().map(|of| &of.document);
        let sought = self.placeholder.iter().flat_map(|of| &of.sought);
        cited.chain(sought).chain(&self.unsaid)
    }
}

/// What a candidate is told of a value as it stands there.
enum Told {
    /// An end of a scale, the least score of a pass, or a number of a table.
    Number(f64),
    Seconds(f64),
    LeastWords(f64),
    /// The name of a level in a table.
    Name(String),
}

impl Told {
    /// Whether `text`, a quote or a note, holds it: a time and the least words
    /// of a text by their unit, a time in minutes or hours too, and a name by
    /// its whole words.
    fn stands_in(&self, text: &str) -> bool {
        const TIMES: [(&str, f64); 6] = [
            ("sec", 1.0),
            ("detik", 1.0),
            ("min", 60.0),
            ("menit", 60.0),
            ("hour", 3600.0),
            ("jam", 3600.0),
        ];
        const WORDS: [(&str, f64); 2] = [("word", 1.0), ("kata", 1.0)];
        let with_unit = |units: &[(&str, f64)], told: &f64| {
            let numbers = numbers(text).into_iter().flat_map(|(number, unit)| {
                let unit = unit.to_lowercase();
                let units = units.iter().filter(move |(name, _)| unit.starts_with(name));
                units.map(move |(_, part)| number * part)
            });
            numbers.collect::<Vec<_>>().contains(told)
        };
        match self {
            Self::Number(told) => with_unit(&[("", 1.0)], told),
            Self::Seconds(told) => with_unit(&TIMES, told),
            Self::LeastWords(told) => with_unit(&WORDS, told),
            Self::Name(name) => text.match_indices(name.as_str()).any(|(at, _)| {
                let ends = |of: Option<char>| !of.is_some_and(char::is_alphanumeric);
                ends(text[..at].chars().next_back()) && ends(text[at + name.len()..].chars().next())
            }),
        }
    }
}

impl Display for Told {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(number) => write!(formatter, "{number}"),
            Self::Seconds(number) => write!(formatter, "the time of {number} seconds"),
            Self::LeastWords(number) => write!(formatter, "the least of {number} words"),
            Self::Name(name) => write!(formatter, "\"{name}\""),
        }
    }
}

/// The numbers that `text` writes in digits, each with a comma, and with a
/// point, as what parts thousands, and each with the word after it, past the
/// end of a range and what stands in parentheses, as in `23–30 (thirty) min`.
fn numbers(text: &str) -> Vec<(f64, &str)> {
    let mut numbers = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(|of: char| of.is_ascii_digit()) {
        let is_other = |of: char| !of.is_ascii_digit() && of != '.' && of != ',';
        let number = &rest[at..];
        let (digits, after) = number.split_at(number.find(is_other).unwrap_or(number.len()));
        let digits = digits.trim_end_matches(['.', ',']);
        let is_range =
            |of: char| of.is_ascii_digit() || of.is_whitespace() || of == '-' || of == '–';
        let unit = after.trim_start_matches(is_range);
        let beyond = unit.strip_prefix('(').and_then(|of| of.split_once(')'));
        let unit = beyond.map_or(unit, |(_, unit)| unit.trim_start());
        let continental = digits.replace('.', "").replace(',', ".");
        let read = [digits.replace(',', ""), continental].into_iter();
        numbers.extend(read.filter_map(|digits| Some((digits.parse().ok()?, unit))));
        rest = after;
    }
    numbers
}

/// What a candidate is told of a value of `members`, but for 0.
fn told(members: &Map<String, Value>) -> Vec<Told> {
    let mut names = members.keys();
    let is_range = names.all(|name| ["minimum", "maximum", "unanswered"].contains(&name.as_str()));
    let number = |value: &Value, told: fn(f64) -> Told| {
        let number = value.as_f64().filter(|number| *number != 0.0);
        number.map(told)
    };
    let cell = |value: &Value| match value {
        Value::String(name) => Some(Told::Name(name.clone())),
        value => number(value, Told::Number),
    };
    let told = members
        .iter()
        .flat_map(|(name, value)| match name.as_str() {
            "minimum" | "maximum" | "unanswered" if is_range => vec![number(value, Told::Number)],
            "seconds" | "preparationSeconds" | "responseSeconds" | "silentSeconds" => {
                vec![number(value, Told::Seconds)]
            }
            "leastWords" => vec![number(value, Told::LeastWords)],
            "table" => {
                let rows = value.as_array().into_iter().flatten();
                let cells = rows.flat_map(|row| row.as_array().into_iter().flatten());
                cells.map(cell).collect()
            }
            _ => Vec::new(),
        });
    told.flatten().collect()
}

impl<'de, T: DeserializeOwned> Deserialize<'de> for Cited<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut members = Map::deserialize(deserializer)?;
        let grounds = Grounds::take(&mut members).map_err(D::Error::custom)?;
        Ok(Self {
            value: read(members.into()).map_err(D::Error::custom)?,
            is_placeholder: grounds.placeholder.is_some(),
        })
    }
}

impl<T> Deref for Cited<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> DerefMut for Cited<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

/// What each value of `sheet` rests on that cites, is a placeholder, or is
/// left unsaid, by its JSON Pointer.
pub(crate) fn grounds(sheet: &Value) -> Result<Vec<(String, Grounds)>, String> {
    let mut found = Vec::new();
    let below: Vec<(String, &Value)> = match sheet {
        Value::Object(members) => {
            if let Some(documents) = members.get("unsaid") {
                let grounds = Grounds {
                    unsaid: read(documents.clone())?,
                    ..Grounds::default()
                };
                found.push((String::new(), grounds));
            } else if members.contains_key("cites") || members.contains_key("placeholder") {
                found.push((String::new(), Grounds::take(&mut members.clone())?));
            }
            let members = members.iter();
            members.map(|(name, value)| (member(name), value)).collect()
        }
        Value::Array(elements) => {
            let elements = elements.iter().enumerate();
            elements
                .map(|(index, value)| (format!("/{index}"), value))
                .collect()
        }
        _ => Vec::new(),
    };
    for (place, value) in below {
        let values = grounds(value)?.into_iter();
        found.extend(values.map(|(at, grounds)| (format!("{place}{at}"), grounds)));
    }
    Ok(found)
}

/// What `value` holds; or the JSON Pointer of the first place in it that
/// holds what it may not, and what it may.
pub(crate) fn read<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_path_to_error::deserialize(value).map_err(|error| {
        let segments = error.path().iter();
        let place: String = segments
            .map(|segment| match segment {
                Segment::Seq { index } => format!("/{index}"),
                Segment::Map { key } | Segment::Enum { variant: key } => member(key),
                Segment::Unknown => String::new(),
            })
            .collect();
        let problem = error.into_inner().to_string();
        // What a cited value holds is read by itself, and begins with its
        // place in it.
        if place.is_empty() || problem.starts_with('/') {
            format!("{place}{problem}")
        } else {
            format!("{place}: {problem}")
        }
    })
}

/// Reads a list of one or more.
pub(crate) fn listed<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    let list = Vec::deserialize(deserializer)?;
    if list.is_empty() {
        return Err(D::Error::invalid_value(Unexpected::Seq, &"one or more"));
    }
    Ok(list)
}

/// The JSON Pointer of the member `name` of an object.
pub(crate) fn member(name: &str) -> String {
    format!("/{}", name.replace('~', "~0").replace('/', "~1"))
}
