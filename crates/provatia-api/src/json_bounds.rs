//! How deep the JSON of a request, or of another service's answer, may nest
//! and how many values it may hold, checked before it is read as values.

use std::fmt;

use serde::de::{self, DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};

use crate::error::RequestError;

/// The maximum nesting of arrays and objects in a JSON body. The deepest
/// body the kernel's API defines, a response map holding a record value,
/// nests fewer than 10.
pub const MAX_NESTING_LEVELS: usize = 32;

/// The maximum number of values in a JSON body, each array, each object, and
/// each entry and member of them being one: more than the 27,962 entries of
/// the longest list that the responses of an attempt may hold
/// (`docs/kernel.md`, "Limits"). An object of one member takes 690 bytes of
/// memory for 7 of the body, so that without this bound a body of 2 MiB
/// takes 196 MiB, as the allocator of `tests/memory.rs` counts them.
pub const MAX_VALUES: usize = 30_000;

/// Whether `json` is JSON that nests no deeper than [`MAX_NESTING_LEVELS`]
/// and holds at most `max_values` values, counted as a body's are. It is
/// read no further than the excess, and before any value takes memory, so
/// that an answer of another service is checked so before it is read as
/// values, which may take 100 times its bytes.
///
/// # Examples
///
/// ```
/// assert!(provatia_api::json_within(br#"{"items": ["a", "b"]}"#, 4));
/// assert!(!provatia_api::json_within(br#"{"items": ["a", "b", "c"]}"#, 4));
/// assert!(!provatia_api::json_within(b"{", 4));
/// ```
#[must_use]
pub fn json_within(json: &[u8], max_values: usize) -> bool {
    Shape::check(json, max_values).is_ok()
}

/// How deep a JSON body nests where it is read, and how many values it has
/// held until there, counted before any of them takes memory.
pub(crate) struct Shape {
    depth: usize,
    values: usize,
    max_values: usize,
}

impl Shape {
    /// Refuses `body` when it is not JSON, nests too deep, or holds more than
    /// `max_values`, reading it no further than the excess.
    pub(crate) fn check(body: &[u8], max_values: usize) -> Result<(), RequestError> {
        let mut shape = Self {
            depth: 0,
            values: 0,
            max_values,
        };
        let mut reader = serde_json::Deserializer::from_slice(body);
        let read = shape.deserialize(&mut reader).and_then(|()| reader.end());
        read.map_err(|error| {
            if shape.depth > MAX_NESTING_LEVELS {
                RequestError::TooDeep
            } else if shape.values > max_values {
                RequestError::TooManyValues
            } else {
                RequestError::NotJson(error)
            }
        })
    }

    /// Goes into an array or an object.
    fn enter<E: de::Error>(&mut self) -> Result<(), E> {
        self.depth += 1;
        if self.depth > MAX_NESTING_LEVELS {
            return Err(E::custom("nested too deep"));
        }
        Ok(())
    }
}

impl<'de> DeserializeSeed<'de> for &mut Shape {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, value: D) -> Result<(), D::Error> {
        self.values += 1;
        if self.values > self.max_values {
            return Err(de::Error::custom("too many values"));
        }
        value.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for &mut Shape {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }

    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }

    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }

    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }

    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut entries: A) -> Result<(), A::Error> {
        self.enter()?;
        while entries.next_element_seed(&mut *self)?.is_some() {}
        self.depth -= 1;
        Ok(())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut members: A) -> Result<(), A::Error> {
        self.enter()?;
        while members.next_key::<IgnoredAny>()?.is_some() {
            members.next_value_seed(&mut *self)?;
        }
        self.depth -= 1;
        Ok(())
    }
}
