//! Reading the JSON of the sheets: the place of what it holds and may not,
//! and what each value rests on.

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
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Grounds {
    /// The documents it is drawn from.
    #[serde(default)]
    pub(crate) cites: Vec<Citation>,
    /// In place of `cites`, for a value that the owner keeps to itself and a
    /// reference simulation needs: the reason.
    pub(crate) placeholder: Option<String>,
    /// The demands of `demands.json` that it makes.
    #[serde(default, deserialize_with = "listed")]
    pub(crate) demands: Vec<String>,
    /// What a reader needs beside it, such as another document of the owner
    /// that disagrees with it.
    #[expect(dead_code, reason = "people read it")]
    note: Option<String>,
}

/// A place in a document of the owner.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Citation {
    /// Its key in the `documents` of the format sheet.
    pub(crate) document: String,
    /// The page, the article, or the section, as the document numbers it.
    #[expect(dead_code, reason = "people read it")]
    at: String,
    /// A few of its words, where they help.
    #[expect(dead_code, reason = "people read it")]
    quote: Option<String>,
}

impl Grounds {
    /// Takes what a value rests on out of its `members`.
    fn take(members: &mut Map<String, Value>) -> Result<Self, String> {
        let names = ["cites", "placeholder", "demands", "note"];
        let taken = names.iter().filter_map(|name| members.remove_entry(*name));
        let grounds: Self = read(taken.collect())?;
        match (&grounds.placeholder, grounds.cites.is_empty()) {
            (None, true) => Err("cites no document, and is no placeholder".to_owned()),
            (Some(_), false) => Err("is a placeholder, and cites a document".to_owned()),
            (None, false) | (Some(_), true) => Ok(grounds),
        }
    }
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

/// What each value of `sheet` rests on that cites or is a placeholder, by
/// its JSON Pointer.
pub(crate) fn grounds(sheet: &Value) -> Result<Vec<(String, Grounds)>, String> {
    let mut found = Vec::new();
    let below: Vec<(String, &Value)> = match sheet {
        Value::Object(members) => {
            if members.contains_key("cites") || members.contains_key("placeholder") {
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
