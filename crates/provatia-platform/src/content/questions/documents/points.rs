//! Points, with at most 2 decimals.

use std::fmt;
use std::iter::Sum;
use std::str::FromStr;

use serde::{Serialize, Serializer};
use thiserror::Error;
use utoipa::ToSchema;

/// The hundredths of the most points.
const MAX_HUNDREDTHS: u32 = 100_000;

/// Points: a number from 0 to 1,000 with at most 2 decimals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, ToSchema)]
#[schema(value_type = f64, minimum = 0, maximum = 1000, multiple_of = 0.01, example = 2.5)]
pub struct Points(u32);

/// Why a text or a number is no points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("must be a number from 0 to 1,000 with at most 2 decimals")]
pub struct PointsError;

impl Points {
    /// No points.
    pub const ZERO: Self = Self(0);
    /// One point.
    pub const ONE: Self = Self(100);

    /// Whether these are no points.
    #[must_use]
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde passes a reference"
    )]
    pub(super) fn is_zero(&self) -> bool {
        *self == Self::ZERO
    }

    /// These points for each of `count` things.
    pub(super) fn times(self, count: usize) -> Total {
        Total(u64::from(self.0).saturating_mul(count as u64))
    }

    /// These points as what a wrong answer takes away.
    pub(super) fn taken(self) -> String {
        match self {
            Self::ZERO => "0".to_owned(),
            points => format!("-{points}"),
        }
    }
}

/// The points that several things give together, which may be more than one
/// of them can.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Total(u64);

impl Sum for Total {
    fn sum<I: Iterator<Item = Self>>(points: I) -> Self {
        Self(points.map(|total| total.0).sum())
    }
}

impl From<Points> for Total {
    fn from(points: Points) -> Self {
        points.times(1)
    }
}

impl fmt::Display for Total {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (whole, hundredths) = (self.0 / 100, self.0 % 100);
        match (hundredths / 10, hundredths % 10) {
            (0, 0) => write!(f, "{whole}"),
            (tenths, 0) => write!(f, "{whole}.{tenths}"),
            (tenths, rest) => write!(f, "{whole}.{tenths}{rest}"),
        }
    }
}

impl fmt::Display for Points {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Total::from(*self).fmt(f)
    }
}

impl TryFrom<f64> for Points {
    type Error = PointsError;

    fn try_from(points: f64) -> Result<Self, PointsError> {
        // The shortest decimal of the number is the one that was written.
        points.to_string().parse()
    }
}

impl FromStr for Points {
    type Err = PointsError;

    fn from_str(text: &str) -> Result<Self, PointsError> {
        let (whole, decimals) = text.split_once('.').unwrap_or((text, ""));
        let decimals = decimals.trim_end_matches('0');
        let is_digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
        if whole.is_empty() || !is_digits(whole) || !is_digits(decimals) || decimals.len() > 2 {
            return Err(PointsError);
        }
        format!("{whole}{decimals:0<2}")
            .parse()
            .ok()
            .filter(|hundredths| *hundredths <= MAX_HUNDREDTHS)
            .map(Self)
            .ok_or(PointsError)
    }
}

impl Serialize for Points {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.0.is_multiple_of(100) {
            serializer.serialize_u32(self.0 / 100)
        } else {
            serializer.serialize_f64(f64::from(self.0) / 100.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_have_at_most_2_decimals_up_to_1000() {
        for (text, written) in [
            ("0", "0"),
            ("1.50", "1.5"),
            ("0.05", "0.05"),
            ("1000.0", "1000"),
        ] {
            let points: Points = text.parse().expect("points");
            assert_eq!(points.to_string(), written);
            assert_eq!(text.parse::<f64>().map(Points::try_from), Ok(Ok(points)));
        }
        assert_eq!(
            serde_json::to_string(&["2", "0.29"].map(|text| text.parse::<Points>().ok())).ok(),
            Some("[2,0.29]".to_owned())
        );
        for text in [
            "",
            "-1",
            "+1",
            ".5",
            "1.234",
            "1000.01",
            "1e2",
            "NaN",
            "99999999999",
        ] {
            assert_eq!(text.parse::<Points>(), Err(PointsError), "{text}");
        }
        assert_eq!(Points::try_from(f64::INFINITY), Err(PointsError));
    }

    #[test]
    fn points_of_each_right_answer_add_up_exactly() {
        let tenth: Points = "0.1".parse().expect("points");
        assert_eq!(tenth.times(3).to_string(), "0.3");
        assert_eq!(
            (tenth.taken(), Points::ZERO.taken()),
            ("-0.1".to_owned(), "0".to_owned())
        );
    }
}
