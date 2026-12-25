//! What a browser asks of the document of a score report, the language
//! of the candidate pages and the browser's time zone, read and bounded
//! where it enters, and what the document then prints: the platform's own
//! strings of that language, its numbers, and the report's two dates in
//! that zone, named beside them. A holder chooses no word of the document.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use provatia_api::{Members, member};
use serde_json::Value;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::strings::Words;
use crate::api::problem::ApiError;
use crate::decimals::settled;
use crate::results::candidate::CandidateOutcome;

/// The most characters of the name of a time zone: the longest of the time
/// zone database is `America/Argentina/ComodRivadavia`, of 32.
const MAX_TIME_ZONE_CHARACTERS: usize = 64;

provatia_api::named_values! {
    /// A language the document of a report is printed in: one of the
    /// candidate pages' (`specs/platform/candidate-interface` "Language of
    /// the candidate pages").
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum ReportLanguage("a language of report documents", "A language the document of a score report is printed in, as a language tag (RFC 5646).") {
        /// English.
        English = "en",
        /// Indonesian.
        Indonesian = "id",
    }
}

/// What a browser asks of the document of a report: the language of the
/// candidate pages, and its time zone, in which the two dates are printed.
#[derive(Debug, ToSchema)]
#[schema(as = ReportDocumentRequest)]
pub(crate) struct DocumentRequest {
    /// The language the document is printed in.
    pub(super) language: ReportLanguage,
    /// The browser's time zone, as the time zone database names it, such as
    /// `Asia/Jakarta`.
    #[schema(value_type = String, max_length = 64, example = "Asia/Jakarta")]
    pub(super) time_zone: String,
    #[schema(ignore)]
    pub(super) zone: TimeZone,
}

impl DocumentRequest {
    /// The request `members` hold; any other member is refused.
    pub(crate) fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let language = members.required("language", member::enumerated);
        let time_zone = members.required("time_zone", time_zone);
        let request = match (language, time_zone) {
            (Some(language), Some((time_zone, zone))) => Some(Self {
                language,
                time_zone,
                zone,
            }),
            _ => None,
        };
        members.finish(request)
    }

    /// What the document of a report completed at `completed_at` and issued
    /// at `issued_at` prints, as this request asks.
    pub(crate) fn printed(
        &self,
        completed_at: OffsetDateTime,
        issued_at: OffsetDateTime,
    ) -> Printed {
        let in_zone = |instant: OffsetDateTime, with_time: bool| {
            let zoned = Timestamp::from_nanosecond(instant.unix_timestamp_nanos())
                .expect("a time of the database is within jiff's range")
                .to_zoned_datetime(self.zone.clone());
            format!(
                "{} ({})",
                super::strings::date(self.language, &zoned, with_time),
                self.time_zone
            )
        };
        Printed {
            language: self.language.name().to_owned(),
            strings: super::strings::of(self.language),
            completed_on: in_zone(completed_at, false),
            issued_on: in_zone(issued_at, true),
        }
    }
}

/// Reads the name of a time zone of the time zone database that jiff
/// bundles, and the zone it names.
pub(super) fn time_zone(value: &Value) -> Result<(String, TimeZone), String> {
    let refused =
        || "must name a time zone of the IANA time zone database, such as Asia/Jakarta".to_owned();
    let name = value.as_str().ok_or_else(refused)?;
    if name.chars().count() > MAX_TIME_ZONE_CHARACTERS {
        return Err(refused());
    }
    let zone = jiff::tz::db().get(name).map_err(|_| refused())?;
    Ok((name.to_owned(), zone))
}

/// What the document of a report prints: the strings of its language, with
/// how its numbers are written, and its two dates in the browser's time
/// zone, named beside them.
#[derive(Debug, Clone)]
pub(crate) struct Printed {
    /// The language of the strings, as a language tag, which the document
    /// states as its own.
    pub(super) language: String,
    /// The strings the document prints.
    pub(super) strings: &'static Words,
    /// The date the attempt completed, named in its zone.
    pub(super) completed_on: String,
    /// The time the report was issued, likewise.
    pub(super) issued_on: String,
}

impl Printed {
    /// `value` as the strings write a number: rounded to thousandths, as
    /// `Intl.NumberFormat` writes it by default on the page that verifies the
    /// report, its whole part in groups of three digits.
    fn number(&self, value: f64) -> String {
        let thousandths = settled(value.abs() * 1000.0).round();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a value of an outcome is far below 2^64 thousandths, and its sign is taken apart"
        )]
        let thousandths = thousandths as u64;
        let digits = (thousandths / 1000).to_string();
        let mut whole = String::new();
        for (index, digit) in digits.chars().enumerate() {
            if index > 0 && (digits.len() - index).is_multiple_of(3) {
                whole.push_str(self.strings.group_separator);
            }
            whole.push(digit);
        }
        let fraction = format!("{:03}", thousandths % 1000);
        let fraction = fraction.trim_end_matches('0');
        let sign = if value < 0.0 && thousandths > 0 {
            "-"
        } else {
            ""
        };
        if fraction.is_empty() {
            format!("{sign}{whole}")
        } else {
            format!("{sign}{whole}{}{fraction}", self.strings.decimal_separator)
        }
    }

    /// The value of `outcome`, of its maximum where it has one, as the
    /// result pages show it.
    pub(super) fn value_of(&self, outcome: &CandidateOutcome) -> String {
        let value = outcome
            .value
            .as_ref()
            .map_or_else(|| "–".to_owned(), |value| self.single(value));
        match outcome.maximum {
            None => value,
            // The maximum first, so that no text of the value is replaced.
            Some(maximum) => self
                .strings
                .value_of_maximum
                .replacen("{maximum}", &self.number(maximum), 1)
                .replacen("{value}", &value, 1),
        }
    }

    /// The text of the single value `value`, in the JSON binding of QTI
    /// values, holds.
    fn single(&self, value: &Value) -> String {
        let Some(base) = value.get("base").and_then(Value::as_object) else {
            return String::new();
        };
        if let Some(number) = base
            .get("float")
            .or_else(|| base.get("integer"))
            .and_then(Value::as_f64)
        {
            return self.number(number);
        }
        let scalar = |held: &Value| match held {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        match base.values().next() {
            Some(Value::Bool(true)) => self.strings.yes.to_owned(),
            Some(Value::Bool(false)) => self.strings.no.to_owned(),
            // A point, a pair, or a duration is written as the binding
            // writes it.
            Some(Value::Array(held)) => held.iter().map(scalar).collect::<Vec<_>>().join(" "),
            Some(held @ (Value::String(_) | Value::Number(_))) => scalar(held),
            _ => String::new(),
        }
    }
}
