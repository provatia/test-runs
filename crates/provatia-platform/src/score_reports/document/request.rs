//! What a browser asks of the document of a score report, the language
//! of the candidate pages and the browser's time zone, read and bounded
//! where it enters, and what the document then prints: the platform's own
//! strings of that language, its numbers, and the report's two dates in
//! that zone, named beside them. A holder chooses no word of the document.

use jiff::Timestamp;
use jiff::fmt::temporal::DateTimeParser;
use jiff::tz::TimeZone;
use provatia_api::{Members, member};
use serde_json::Value;
use time::OffsetDateTime;
use utoipa::openapi::schema::AllOfBuilder;
use utoipa::openapi::{Ref, RefOr, Schema};
use utoipa::{PartialSchema, ToSchema};

use super::strings::Words;
use crate::api::problem::ApiError;
use crate::content::test_assembly::qti_document::PASS;
use crate::decimals::settled;
use crate::results::candidate::CandidateOutcome;
use crate::staff::assignments::{InRoom, Room};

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
    /// `Asia/Jakarta`, or its offset, such as `+07:00`.
    #[schema(value_type = String, max_length = 64, example = "Asia/Jakarta")]
    pub(super) time_zone: String,
    #[schema(ignore)]
    pub(super) zone: TimeZone,
}

impl DocumentRequest {
    /// The request `members` hold; any other member is refused.
    pub(crate) fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let request = Self::of(&mut members);
        members.finish(request)
    }

    /// The request among `members`, if they hold one.
    fn of(members: &mut Members<ApiError>) -> Option<Self> {
        let language = members.required("language", member::enumerated);
        let time_zone = members.required("time_zone", time_zone);
        let (time_zone, zone) = time_zone?;
        Some(Self {
            language: language?,
            time_zone,
            zone,
        })
    }

    /// What the document of a report completed at `completed_at`, issued at
    /// `issued_at`, and in the place of one withdrawn at `replaced_at`, prints,
    /// as this request asks.
    pub(crate) fn printed(
        &self,
        completed_at: OffsetDateTime,
        issued_at: OffsetDateTime,
        replaced_at: Option<OffsetDateTime>,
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
            replaced_on: replaced_at.map(|at| in_zone(at, false)),
        }
    }
}

/// What staff ask of the document of the reports of an examination: how it is
/// printed, and the room it is of, or none, where it is of every one.
#[derive(Debug)]
pub(crate) struct ReportsRequest {
    pub(crate) document: DocumentRequest,
    pub(crate) room: Option<Room>,
}

impl ReportsRequest {
    /// The request `members` hold; any other member is refused.
    pub(crate) fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let document = DocumentRequest::of(&mut members);
        let room = members.optional("room", member::parsed);
        members.finish(document.map(|document| Self { document, room }))
    }
}

impl PartialSchema for ReportsRequest {
    fn schema() -> RefOr<Schema> {
        let members = [DocumentRequest::name(), InRoom::name()].map(Ref::from_schema_name);
        members
            .into_iter()
            .fold(AllOfBuilder::new(), AllOfBuilder::item)
            .into()
    }
}

impl ToSchema for ReportsRequest {}

/// Reads the name of a time zone as a browser gives it, and the zone it
/// names: one of the time zone database that jiff bundles, or, on a device set
/// to an offset, that offset. The document prints no other text of the
/// request.
pub(super) fn time_zone(value: &Value) -> Result<(String, TimeZone), String> {
    let refused = || {
        "must name a time zone of the IANA time zone database, such as Asia/Jakarta, or an \
         offset, such as +07:00"
            .to_owned()
    };
    let name = value.as_str().ok_or_else(refused)?;
    if name.chars().count() > MAX_TIME_ZONE_CHARACTERS {
        return Err(refused());
    }
    let zone = if name.starts_with(['+', '-']) {
        DateTimeParser::new().parse_time_zone(name)
    } else {
        jiff::tz::db().get(name)
    }
    .map_err(|_| refused())?;
    Ok((name.to_owned(), zone))
}

/// What the document of a report prints: the strings of its language, with
/// how its numbers are written, and its dates in the browser's time zone, named
/// beside them.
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
    /// The day on which the report it took the place of was withdrawn,
    /// likewise.
    pub(super) replaced_on: Option<String>,
}

impl Printed {
    /// `value` as the strings write a number: rounded to thousandths, as
    /// `Intl.NumberFormat` writes it by default on the page that verifies the
    /// report, its whole part in groups of three digits.
    fn number(&self, value: f64) -> String {
        let thousandths = settled(value.abs() * 1000.0).round();
        let digits = format!("{:.3}", thousandths / 1000.0);
        let (whole, fraction) = digits.split_once('.').unwrap_or((&digits, ""));
        let mut written = String::new();
        if value < 0.0 && thousandths > 0.0 {
            written.push('-');
        }
        for (index, digit) in whole.chars().enumerate() {
            if index > 0 && (whole.len() - index).is_multiple_of(3) {
                written.push_str(self.strings.group_separator);
            }
            written.push(digit);
        }
        let fraction = fraction.trim_end_matches('0');
        if !fraction.is_empty() {
            written.push_str(self.strings.decimal_separator);
            written.push_str(fraction);
        }
        written
    }

    /// The label of `outcome`: the test's, or else that of whether the
    /// candidate passed, or of the score.
    pub(super) fn label_of<'a>(&self, outcome: &'a CandidateOutcome) -> &'a str {
        let own = match outcome.identifier.as_str() {
            PASS => self.strings.passed,
            _ => self.strings.score,
        };
        outcome.label.as_deref().unwrap_or(own)
    }

    /// The value of `outcome`, with the range it is declared in, what it asks
    /// for, and with how many it compares, as the result pages show it.
    pub(super) fn value_of(&self, outcome: &CandidateOutcome) -> String {
        let words = &self.strings;
        let value = outcome
            .value
            .as_ref()
            .map_or_else(|| "–".to_owned(), |value| self.single(value));
        let range = match (outcome.minimum, outcome.maximum) {
            (_, None) => String::new(),
            (None, Some(maximum)) => words.of_maximum.replace("{maximum}", &self.number(maximum)),
            (Some(minimum), Some(maximum)) => (words.on_scale)
                .replace("{minimum}", &self.number(minimum))
                .replace("{maximum}", &self.number(maximum)),
        };
        let asked = outcome.pass_score.map_or_else(String::new, |least| {
            words.to_pass.replace("{least}", &self.number(least))
        });
        let among = outcome
            .compared_with
            .map_or_else(String::new, |candidates| {
                let words = if candidates == 1 {
                    words.among_one
                } else {
                    words.among
                };
                words.replace("{candidates}", &self.number(f64::from(candidates)))
            });
        format!("{value}{range}{asked}{among}")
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
