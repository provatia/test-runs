//! The marking settings of an examination: whether one marker marks each
//! response or two do, and how two marks are resolved to a score
//! (`specs/platform/marking` "Marking settings").

use std::fmt;

use provatia_api::{InvalidField, Members, json_pointer, member};
use provatia_kernel_client::QtiValue;
use provatia_qti::decimal;
use serde::Serialize;
use serde_json::{Value, json};
use thiserror::Error;
use utoipa::ToSchema;

use crate::api::problem::ApiError;
use crate::decimals::settled;

/// The markers of a response at least.
pub const MIN_MARKERS: i32 = 1;
/// The markers of a response at most.
pub const MAX_MARKERS: i32 = 2;

provatia_api::named_values! {
    /// The score two marks that differ by no more than the tolerance give.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Resolution(
        "a resolution of two marks",
        "The score two marks that differ by no more than the tolerance give."
    ) {
        /// The higher of the two.
        Higher = "higher",
        /// The lower of the two.
        Lower = "lower",
        /// Their mean.
        Mean = "mean",
    }
}

impl Resolution {
    /// The score `first` and `second`, two marks of one outcome, give when
    /// they differ by no more than `tolerance`; `None` when they differ by
    /// more, and when the mean of two whole numbers is none.
    #[must_use]
    pub fn resolve(self, tolerance: f64, first: &QtiValue, second: &QtiValue) -> Option<QtiValue> {
        let (one, other) = (first.number()?, second.number()?);
        if settled(decimal::difference(one, other).abs()) > settled(tolerance) {
            return None;
        }
        match self {
            Self::Higher => Some(if one >= other { first } else { second }.clone()),
            Self::Lower => Some(if one <= other { first } else { second }.clone()),
            Self::Mean => mean(first, second),
        }
    }
}

/// The marking settings of an examination.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MarkingSettings {
    /// One marker marks each response.
    OneMarker,
    /// Two markers mark each response.
    TwoMarkers {
        /// The difference of two marks at most that `resolution` resolves.
        tolerance: f64,
        /// The score two such marks give.
        resolution: Resolution,
    },
}

impl MarkingSettings {
    /// The settings `stated` states.
    ///
    /// # Errors
    ///
    /// Refuses two markers without a tolerance or a resolution, and one
    /// marker with either, naming each fault.
    pub fn new(stated: StatedSettings) -> Result<Self, SettingsError> {
        let StatedSettings {
            markers,
            tolerance,
            resolution,
        } = stated;
        let faults = if markers == MIN_MARKERS {
            [
                tolerance.map(|_| SettingsFault::ToleranceOfOneMarker),
                resolution.map(|_| SettingsFault::ResolutionOfOneMarker),
            ]
        } else {
            if let (Some(tolerance), Some(resolution)) = (tolerance, resolution) {
                return Ok(Self::TwoMarkers {
                    tolerance,
                    resolution,
                });
            }
            [
                tolerance
                    .is_none()
                    .then_some(SettingsFault::ToleranceMissing),
                resolution
                    .is_none()
                    .then_some(SettingsFault::ResolutionMissing),
            ]
        };
        let faults: Vec<SettingsFault> = faults.into_iter().flatten().collect();
        if faults.is_empty() {
            Ok(Self::OneMarker)
        } else {
            Err(SettingsError { faults })
        }
    }

    /// What states the settings.
    #[must_use]
    pub const fn stated(self) -> StatedSettings {
        match self {
            Self::OneMarker => StatedSettings {
                markers: MIN_MARKERS,
                tolerance: None,
                resolution: None,
            },
            Self::TwoMarkers {
                tolerance,
                resolution,
            } => StatedSettings {
                markers: MAX_MARKERS,
                tolerance: Some(tolerance),
                resolution: Some(resolution),
            },
        }
    }

    /// The settings once `change` is made to them.
    ///
    /// # Errors
    ///
    /// Refuses what [`Self::new`] refuses.
    pub fn changed_by(self, change: &SettingsChange) -> Result<Self, SettingsError> {
        let stated = self.stated();
        Self::new(StatedSettings {
            markers: change.markers.unwrap_or(stated.markers),
            tolerance: changed(change.tolerance, stated.tolerance),
            resolution: changed(change.resolution, stated.resolution),
        })
    }
}

/// How the responses of an examination are marked.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, ToSchema)]
#[schema(as = MarkingSettings)]
pub struct StatedSettings {
    /// How many markers mark each response, 1 or 2.
    #[schema(minimum = 1, maximum = 2)]
    pub markers: i32,
    /// With 2 markers, the difference of their marks at most that
    /// `resolution` resolves, 0 or more; marks further apart await
    /// adjudication.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    pub tolerance: Option<f64>,
    /// With 2 markers, the score that marks no further apart than the
    /// tolerance give.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub resolution: Option<Resolution>,
}

/// A change to how the responses of an examination are marked, as a JSON
/// merge patch.
#[derive(Debug, Default, ToSchema)]
#[schema(as = UpdateMarkingSettings)]
pub struct SettingsChange {
    /// How many markers mark each response, 1 or 2.
    #[schema(minimum = 1, maximum = 2, nullable = false)]
    pub markers: Option<i32>,
    /// The tolerance, or `null` for none, as 1 marker has.
    #[schema(value_type = Option<f64>, minimum = 0)]
    pub tolerance: Option<MemberChange<f64>>,
    /// The resolution, or `null` for none, as 1 marker has.
    #[schema(value_type = Option<Resolution>)]
    pub resolution: Option<MemberChange<Resolution>>,
}

/// A change of a member that settings may leave out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberChange<T> {
    /// The member becomes this.
    To(T),
    /// The settings leave it out.
    Removed,
}

/// Marking settings that do not go together.
#[derive(Debug, PartialEq, Eq, Error)]
#[error("the marking settings do not go together")]
pub struct SettingsError {
    /// Each member at fault.
    pub faults: Vec<SettingsFault>,
}

/// A member of marking settings that does not go with the number of
/// markers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsFault {
    /// Two markers need a tolerance.
    ToleranceMissing,
    /// Two markers need a resolution.
    ResolutionMissing,
    /// One marker has no tolerance.
    ToleranceOfOneMarker,
    /// One marker has no resolution.
    ResolutionOfOneMarker,
}

impl SettingsFault {
    /// The member at fault.
    #[must_use]
    pub const fn member(self) -> &'static str {
        match self {
            Self::ToleranceMissing | Self::ToleranceOfOneMarker => "tolerance",
            Self::ResolutionMissing | Self::ResolutionOfOneMarker => "resolution",
        }
    }
}

impl fmt::Display for SettingsFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ToleranceMissing | Self::ResolutionMissing => "is required with 2 markers",
            Self::ToleranceOfOneMarker | Self::ResolutionOfOneMarker => {
                "is not stated with 1 marker"
            }
        })
    }
}

/// The mean of `first` and `second`, two numbers of one base type, when the
/// type holds it.
fn mean(first: &QtiValue, second: &QtiValue) -> Option<QtiValue> {
    if first == second {
        return Some(first.clone());
    }
    let integer = |value: &QtiValue| value.0["base"]["integer"].as_i64();
    if let (Some(one), Some(other)) = (integer(first), integer(second)) {
        let whole = (one ^ other) & 1 == 0;
        return whole
            .then(|| QtiValue(json!({ "base": { "integer": i64::midpoint(one, other) } })));
    }
    let (one, other) = (first.number()?, second.number()?);
    let mean = decimal::sum(&[one / 2.0, other / 2.0]);
    Some(QtiValue(json!({ "base": { "float": mean } })))
}

/// The member `stated` once `change` is made to it.
fn changed<T: Copy>(change: Option<MemberChange<T>>, stated: Option<T>) -> Option<T> {
    match change {
        Some(MemberChange::To(value)) => Some(value),
        Some(MemberChange::Removed) => None,
        None => stated,
    }
}

/// The member of an examination that holds its marking settings.
const MARKING: &str = "marking";

/// The marking settings the request `members` hold states, or one marker
/// when it states none, or, with each fault recorded, when they are refused.
pub(crate) fn read(members: &mut Members<ApiError>) -> MarkingSettings {
    members
        .optional_object(MARKING, |marking| {
            let markers = marking.required("markers", markers);
            let tolerance = marking.optional("tolerance", tolerance);
            let resolution = marking.optional("resolution", member::enumerated);
            let settings = MarkingSettings::new(StatedSettings {
                markers: markers?,
                tolerance,
                resolution,
            });
            settings
                .map_err(|error| {
                    for fault in error.faults {
                        marking.fault(fault.member(), &fault.to_string());
                    }
                })
                .ok()
        })
        .unwrap_or(MarkingSettings::OneMarker)
}

/// The change to the marking settings the merge patch `members` hold makes,
/// if it makes one.
pub(crate) fn read_change(members: &mut Members<ApiError>) -> Option<SettingsChange> {
    members.optional_object(MARKING, |marking| {
        Some(SettingsChange {
            markers: marking.optional("markers", markers),
            tolerance: marking.optional("tolerance", |value| member_change(value, tolerance)),
            resolution: marking.optional("resolution", |value| {
                member_change(value, member::enumerated)
            }),
        })
    })
}

/// The fields at fault of marking settings `error` refuses.
pub(crate) fn refused(error: &SettingsError) -> Vec<InvalidField> {
    error
        .faults
        .iter()
        .map(|fault| InvalidField::new(json_pointer(&[MARKING, fault.member()]), fault.to_string()))
        .collect()
}

/// Reads a member that must be a number of markers.
fn markers(value: &Value) -> Result<i32, String> {
    member::integer_within(value, MIN_MARKERS..=MAX_MARKERS)
}

/// Reads a member that must be a tolerance.
fn tolerance(value: &Value) -> Result<f64, String> {
    value
        .as_f64()
        .filter(|tolerance| *tolerance >= 0.0)
        .ok_or_else(|| "must be a number of 0 or more".to_owned())
}

/// Reads a member of a merge patch that `null` removes, and that `read`
/// reads otherwise.
fn member_change<T>(
    value: &Value,
    read: impl FnOnce(&Value) -> Result<T, String>,
) -> Result<MemberChange<T>, String> {
    if value.is_null() {
        Ok(MemberChange::Removed)
    } else {
        read(value).map(MemberChange::To)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `markers` markers with `tolerance` and `resolution` state.
    const fn stated(
        markers: i32,
        tolerance: Option<f64>,
        resolution: Option<Resolution>,
    ) -> StatedSettings {
        StatedSettings {
            markers,
            tolerance,
            resolution,
        }
    }

    /// A mark of `number` for an outcome of base type `float`.
    fn float(number: f64) -> QtiValue {
        QtiValue(json!({ "base": { "float": number } }))
    }

    /// A mark of `number` for an outcome of base type `integer`.
    fn integer(number: i64) -> QtiValue {
        QtiValue(json!({ "base": { "integer": number } }))
    }

    /// platform/marking#One mark computed in two ways
    #[test]
    fn two_marks_within_the_tolerance_give_the_higher_the_lower_or_the_mean() {
        use Resolution::{Higher, Lower, Mean};
        for (resolution, tolerance, marks, score) in [
            (Higher, 0.0, (4.0, 4.0), Some(4.0)),
            (Higher, 1.0, (3.0, 4.0), Some(4.0)),
            (Lower, 1.0, (4.0, 3.0), Some(3.0)),
            (Mean, 1.0, (3.0, 4.0), Some(3.5)),
            (Mean, 1.0, (2.0, 5.0), None),
            (Higher, 0.0, (4.0, 4.5), None),
            // Their difference as floats is more than 0.1.
            (Lower, 0.1, (4.3, 4.4), Some(4.3)),
            (Lower, 0.1, (4.3, 4.41), None),
            // The first is 0.1 added a hundred times.
            (Higher, 0.0, (9.999_999_999_999_98, 10.0), Some(10.0)),
            // Their mean as floats is 3.1500000000000004.
            (Mean, 0.1, (3.1, 3.2), Some(3.15)),
        ] {
            let (one, other) = marks;
            assert_eq!(
                resolution.resolve(tolerance, &float(one), &float(other)),
                score.map(float),
                "{resolution:?} of {marks:?}"
            );
        }
    }

    #[test]
    fn the_mean_of_two_whole_numbers_is_a_score_when_it_is_one() {
        let mean = |one, other| Resolution::Mean.resolve(2.0, &integer(one), &integer(other));
        assert_eq!(mean(3, 5), Some(integer(4)));
        assert_eq!(mean(-3, -5), Some(integer(-4)));
        assert_eq!(mean(4, 4), Some(integer(4)));
        assert_eq!(mean(3, 4), None);
        assert_eq!(mean(-1, 0), None);
    }

    #[test]
    fn two_markers_need_a_tolerance_and_a_resolution_and_one_marker_takes_neither() {
        use SettingsFault::{
            ResolutionMissing, ResolutionOfOneMarker, ToleranceMissing, ToleranceOfOneMarker,
        };
        let two = MarkingSettings::TwoMarkers {
            tolerance: 0.0,
            resolution: Resolution::Mean,
        };
        for (stated, settings) in [
            (stated(1, None, None), Ok(MarkingSettings::OneMarker)),
            (stated(2, Some(0.0), Some(Resolution::Mean)), Ok(two)),
            (
                stated(2, None, None),
                Err(vec![ToleranceMissing, ResolutionMissing]),
            ),
            (stated(2, Some(1.0), None), Err(vec![ResolutionMissing])),
            (
                stated(1, Some(0.0), Some(Resolution::Lower)),
                Err(vec![ToleranceOfOneMarker, ResolutionOfOneMarker]),
            ),
        ] {
            assert_eq!(
                MarkingSettings::new(stated),
                settings.map_err(|faults| SettingsError { faults }),
                "{stated:?}"
            );
        }
        assert_eq!(MarkingSettings::new(two.stated()), Ok(two));
    }

    #[test]
    fn a_change_keeps_the_members_it_leaves_out_and_removes_those_it_removes() {
        let two = MarkingSettings::TwoMarkers {
            tolerance: 1.0,
            resolution: Resolution::Higher,
        };
        let to_one = SettingsChange {
            markers: Some(1),
            tolerance: Some(MemberChange::Removed),
            resolution: Some(MemberChange::Removed),
        };
        let tolerance = SettingsChange {
            tolerance: Some(MemberChange::To(2.0)),
            ..SettingsChange::default()
        };
        assert_eq!(
            two.changed_by(&tolerance),
            Ok(MarkingSettings::TwoMarkers {
                tolerance: 2.0,
                resolution: Resolution::Higher,
            })
        );
        assert_eq!(two.changed_by(&to_one), Ok(MarkingSettings::OneMarker));
        assert_eq!(
            MarkingSettings::OneMarker
                .changed_by(&tolerance)
                .map_err(|error| error.faults),
            Err(vec![SettingsFault::ToleranceOfOneMarker])
        );
    }
}
