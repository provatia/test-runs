//! Durations in the JSON binding: an ISO 8601 duration, as Appendix C.1 of
//! the QTI 3 Best Practices and Implementation Guide writes one, and a
//! length that is not finite as the string of its `xs:double` lexical form,
//! `INF`, `-INF`, or `NaN` (interpretation INT-002 of the conformance
//! suite).

use serde_json::Value as Json;

use super::float;
use crate::Canonical;

/// The JSON of a duration `seconds` long: a finite length in seconds alone,
/// such as `PT25S` or `-PT0.5S`, which [`from_json`] reads back.
pub(super) fn to_json(seconds: f64) -> Json {
    Json::String(if !seconds.is_finite() {
        seconds.canonical()
    } else if seconds < 0.0 {
        format!("-PT{}S", -seconds)
    } else {
        // `abs` writes negative zero as `PT0S`, which reads back.
        format!("PT{}S", seconds.abs())
    })
}

/// The length in seconds of the duration `json` holds, or `None` when it
/// holds none.
pub(super) fn from_json(json: &Json) -> Option<f64> {
    let text = json.as_str()?;
    parse(text).or_else(|| float::not_finite(text))
}

/// Reads an ISO 8601 duration of weeks, days, hours, minutes, and seconds,
/// such as `PT1M5S` or `-P1DT0.5S`, as its length in seconds.
///
/// The designators come in that order, each at most once, with `T` before
/// the first of hours, minutes, and seconds and at least one number after
/// `P` and after `T`. Only the seconds may have a fraction. Years and months
/// have no fixed length in seconds, so a duration in either reads as `None`
/// (interpretation INT-005 of the conformance suite), as does any other
/// text.
fn parse(text: &str) -> Option<f64> {
    let (negative, text) = text
        .strip_prefix('-')
        .map_or((false, text), |rest| (true, rest));
    let body = text.strip_prefix('P')?;
    let (date, time) = match body.split_once('T') {
        Some((date, time)) if !time.is_empty() => (date, time),
        Some(_) => return None,
        None if body.is_empty() => return None,
        None => (body, ""),
    };
    let seconds = designated(date, &[('W', 604_800.0), ('D', 86_400.0)])?
        + designated(time, &[('H', 3_600.0), ('M', 60.0), ('S', 1.0)])?;
    Some(if negative { -seconds } else { seconds })
}

/// The length in seconds of `part`: numbers, each followed by a designator
/// of `units`, the designators in the order of `units` and each at most
/// once.
fn designated(part: &str, units: &[(char, f64)]) -> Option<f64> {
    let mut total = 0.0;
    let mut rest = part;
    let mut next = 0;
    while !rest.is_empty() {
        let end = rest.find(|character: char| !(character.is_ascii_digit() || character == '.'))?;
        let (number, after) = rest.split_at(end);
        let designator = after.chars().next()?;
        let index = next
            + units
                .get(next..)?
                .iter()
                .position(|(unit, _)| *unit == designator)?;
        // Rust reads `.5` and `1.` as numbers too.
        let well_formed = match number.split_once('.') {
            None => true,
            Some((whole, fraction)) => {
                designator == 'S' && !whole.is_empty() && !fraction.is_empty()
            }
        };
        if !well_formed {
            return None;
        }
        total += number.parse::<f64>().ok()? * units.get(index)?.1;
        next = index + 1;
        rest = after.get(designator.len_utf8()..)?;
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn weeks_days_hours_minutes_and_seconds_add_up() {
        assert_eq!(parse("PT1M5S"), Some(65.0));
        assert_eq!(parse("-P1DT0.5S"), Some(-86_400.5));
        assert_eq!(parse("P1DT1H0.5S"), Some(90_000.5));
        assert_eq!(parse("-P1W"), Some(-604_800.0));
        assert_eq!(parse("P1W1D"), Some(691_200.0));
        assert_eq!(parse("PT24H"), Some(86_400.0));
        assert_eq!(parse("PT0S"), Some(0.0));
    }

    #[test]
    fn durations_are_written_in_seconds_and_read_back_to_their_length() {
        assert_eq!(to_json(65.0), json!("PT65S"));
        assert_eq!(to_json(-3.5), json!("-PT3.5S"));
        assert_eq!(to_json(-0.0), json!("PT0S"));
        for seconds in [0.0, 25.0, 0.125, -90_000.5, 1e21] {
            assert_eq!(from_json(&to_json(seconds)), Some(seconds), "{seconds}");
        }
    }

    #[test]
    fn malformed_durations_are_not_read() {
        for text in [
            "", "P", "PT", "-P", "P1DT", "PT5S1M", "PT1M1M", "P1D1W", "PT1", "P1", "PT.5S",
            "PT1.S", "PT1.5M", "P1.5D", "PT+1S", "PT-1S", "T1S", "1S", "PT1s", "P1Y", "P1M",
            "PT1S ", " PT1S", "PT1H2H", "inf", "1.5",
        ] {
            assert_eq!(from_json(&json!(text)), None, "{text:?}");
        }
        assert_eq!(from_json(&json!(65)), None);
    }
}
