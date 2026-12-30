//! LTI Assignment and Grade Services 2.0.

use std::num::NonZeroU8;

use reqwest::{StatusCode, Url};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;
use time::OffsetDateTime;
use time::format_description::well_known::Iso8601;
use time::format_description::well_known::iso8601::{Config, EncodedConfig, TimePrecision};

use crate::access_token::{AccessTokenCache, AccessTokenError};
use crate::platform::{Platform, url_of_message};
use crate::signing::SigningKey;
use crate::trace::trace_headers;

/// The scope of the score publish service, section 3.4.2.
pub const SCORE_SCOPE: &str = "https://purl.imsglobal.org/spec/lti-ags/scope/score";

/// The media type of a score, section 3.4.3.
pub const SCORE_MEDIA_TYPE: &str = "application/vnd.ims.lis.v1.score+json";

/// The longest URL of a line item, in bytes, which a tool keeps with each
/// score that waits: beside a subject claim of 255 bytes it fits the 2,704
/// that PostgreSQL lets the key of an index hold.
const MAX_LINE_ITEM_BYTES: usize = 2048;

/// ISO 8601 in UTC with milliseconds, the sub-second precision a score's
/// timestamp must have (section 3.4.9).
const ISO8601_MILLISECONDS: EncodedConfig = Config::DEFAULT
    .set_time_precision(TimePrecision::Second {
        decimal_digits: NonZeroU8::new(3),
    })
    .encode();

/// The services of a launch's Assignment and Grade Services claim,
/// section 3.1.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GradeServices {
    /// The scopes the tool may ask an access token for.
    pub scope: Vec<String>,
    /// The URL of the line item of the launched resource link, when it has
    /// exactly one; section 3.1 lets a learning platform send it blank
    /// otherwise. It has a path, to which the score service's `/scores` is
    /// appended.
    #[serde(rename = "lineitem", default, deserialize_with = "line_item_url")]
    pub line_item: Option<Url>,
}

/// The status of the grading, section 3.4.8, of which a score has one of
/// these three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum GradingProgress {
    /// Grading is complete; the score is the final grade.
    FullyGraded,
    /// The final grade is pending, without manual intervention.
    Pending,
    /// The final grade is pending and needs manual intervention.
    PendingManual,
}

/// The points of a score: the score given and the maximum it is out of,
/// which section 3.4.4 requires together.
///
/// # Examples
///
/// ```
/// use provatia_lti::Points;
///
/// assert!(Points::new(8.0, 10.0).is_some());
/// assert_eq!(Points::new(-1.0, 10.0), None);
/// assert_eq!(Points::new(f64::NAN, 10.0), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Points {
    #[serde(rename = "scoreGiven")]
    given: f64,
    #[serde(rename = "scoreMaximum")]
    maximum: f64,
}

impl Points {
    /// The points `given` out of `maximum`, which they may exceed, or `None`
    /// unless `given` is the "positive number (including 0)" of section 3.4.4
    /// and `maximum`, its denominator, is above 0.
    #[must_use]
    pub fn new(given: f64, maximum: f64) -> Option<Self> {
        let valid = given.is_finite() && given >= 0.0 && maximum.is_finite() && maximum > 0.0;
        valid.then_some(Self { given, maximum })
    }
}

/// A score of one user for one line item, section 3.4, whose
/// `activityProgress`, section 3.4.7, is always `Completed`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    tag = "activityProgress",
    rename = "Completed",
    rename_all = "camelCase"
)]
pub struct Score {
    /// The learning platform's identifier of the user, the `sub` of their
    /// launches.
    pub user_id: String,
    /// When the score changed; strictly later for each score of the same
    /// user and line item (section 3.4.9).
    #[serde(serialize_with = "serialize_in_utc_milliseconds")]
    pub timestamp: OffsetDateTime,
    /// When the user ended the work, the same in each score of it
    /// (section 3.4.10.2). Canvas takes a score that names another time, or
    /// none, for a further submission.
    #[serde(rename = "submission", serialize_with = "serialize_submission")]
    pub submitted_at: OffsetDateTime,
    /// The points, absent when there is no score, which clears the score
    /// the learning platform holds.
    #[serde(flatten)]
    pub points: Option<Points>,
    /// Whether the score is final.
    pub grading_progress: GradingProgress,
}

/// Publishes `score` to the score service of the line item at `line_item`
/// (section 3.4.1) in `deployment_id` of `platform`: takes an access token for
/// the score scope from `tokens`, which requests one with a client assertion signed
/// with `key` (the Security Framework, section 4.1.1) unless it keeps one,
/// and posts the score with it. A kept token the score service refuses with
/// 401 is replaced by a new one, with which the score is posted once more.
///
/// # Errors
///
/// Returns why the token or the score was refused, or the request failed.
///
/// # Examples
///
/// ```no_run
/// use provatia_lti::{
///     AccessTokenCache, GradingProgress, Platform, Points, Score, SigningKey,
///     publish_score,
/// };
/// use reqwest::Url;
/// use time::OffsetDateTime;
///
/// # async fn example(platform: &Platform, key: &SigningKey) -> Result<(), Box<dyn std::error::Error>> {
/// let line_item = Url::parse("https://platform.example/lineitems/7/lineitem")?;
/// let score = Score {
///     user_id: "user-7".to_owned(),
///     timestamp: OffsetDateTime::now_utc(),
///     submitted_at: OffsetDateTime::now_utc(),
///     points: Points::new(8.0, 10.0),
///     grading_progress: GradingProgress::FullyGraded,
/// };
/// let tokens = AccessTokenCache::new();
/// publish_score(
///     &reqwest::Client::new(),
///     &tokens,
///     platform,
///     "deployment-1",
///     key,
///     &line_item,
///     &score,
/// )
/// .await?;
/// # Ok(())
/// # }
/// ```
pub async fn publish_score(
    http: &reqwest::Client,
    tokens: &AccessTokenCache,
    platform: &Platform,
    deployment_id: &str,
    key: &SigningKey,
    line_item: &Url,
    score: &Score,
) -> Result<(), ScoreError> {
    let score_service = score_service_url(line_item).ok_or(ScoreError::InvalidLineItem)?;
    let token = async |refused: Option<&str>| {
        tokens
            .token(http, platform, deployment_id, key, SCORE_SCOPE, refused)
            .await
            .map_err(ScoreError::AccessToken)
    };
    let (granted, kept) = token(None).await?;
    let mut status = post_score(http, &score_service, &granted, score).await?;
    if kept && status == StatusCode::UNAUTHORIZED {
        let (renewed, _) = token(Some(&granted)).await?;
        status = post_score(http, &score_service, &renewed, score).await?;
    }
    if status.is_success() {
        return Ok(());
    }
    Err(ScoreError::Refused(status))
}

/// Posts `score` to `score_service` with the access token `token`, and
/// returns the status of the answer.
async fn post_score(
    http: &reqwest::Client,
    score_service: &Url,
    token: &str,
    score: &Score,
) -> Result<StatusCode, ScoreError> {
    let response = http
        .post(score_service.clone())
        .bearer_auth(token)
        .header(reqwest::header::CONTENT_TYPE, SCORE_MEDIA_TYPE)
        .json(score)
        .headers(trace_headers())
        .send()
        .await
        .map_err(ScoreError::Transport)?;
    Ok(response.status())
}

/// A score the learning platform did not record. A refusal keeps only its
/// status: the score service's body may echo the score, and with it the
/// user's subject claim.
#[derive(Debug, Error)]
pub enum ScoreError {
    /// The line item's URL has no path to append `/scores` to.
    #[error("the line item's URL has no path")]
    InvalidLineItem,
    /// No access token for the score scope was obtained.
    #[error("no access token was granted")]
    AccessToken(#[source] AccessTokenError),
    /// The learning platform's score service answered with this error
    /// status.
    #[error("the score service refused the score ({0})")]
    Refused(StatusCode),
    /// The score could not be sent or the response read.
    #[error("the request failed")]
    Transport(#[source] reqwest::Error),
}

/// An optional line item URL, read as absent when blank. One that is no
/// `https` URL, nor one of a loopback address, is rejected, since the score
/// goes there with the access token, and so is one longer than
/// [`MAX_LINE_ITEM_BYTES`].
fn line_item_url<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Url>, D::Error> {
    let Some(value) =
        Option::<String>::deserialize(deserializer)?.filter(|value| !value.trim().is_empty())
    else {
        return Ok(None);
    };
    let url = url_of_message(&value).map_err(serde::de::Error::custom)?;
    if url.as_str().len() > MAX_LINE_ITEM_BYTES {
        return Err(serde::de::Error::invalid_length(
            url.as_str().len(),
            &"the URL of a line item of at most 2048 bytes",
        ));
    }
    Ok(Some(url))
}

/// Writes `time` as sections 3.4.9 and 3.4.10.2 require it: ISO 8601, in UTC,
/// to the millisecond.
fn serialize_in_utc_milliseconds<S: Serializer>(
    time: &OffsetDateTime,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let text = time
        .to_offset(time::UtcOffset::UTC)
        .format(&Iso8601::<ISO8601_MILLISECONDS>)
        .map_err(serde::ser::Error::custom)?;
    serializer.serialize_str(&text)
}

/// Writes `submitted_at` as the `submission` of section 3.4.10.
fn serialize_submission<S: Serializer>(
    submitted_at: &OffsetDateTime,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Submission {
        #[serde(serialize_with = "serialize_in_utc_milliseconds")]
        submitted_at: OffsetDateTime,
    }
    Submission {
        submitted_at: *submitted_at,
    }
    .serialize(serializer)
}

/// The score service of the line item at `line_item`: its URL with
/// `/scores` appended to the path, keeping the query (section 3.4.1), or
/// `None` for a URL without a path.
fn score_service_url(line_item: &Url) -> Option<Url> {
    let mut url = line_item.clone();
    url.path_segments_mut().ok()?.pop_if_empty().push("scores");
    Some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;
    use time::macros::datetime;

    #[test]
    fn a_score_is_written_with_a_timestamp_in_utc_to_the_millisecond() {
        let score = Score {
            user_id: "user-7".to_owned(),
            timestamp: datetime!(2026-12-05 17:00:00 +07:00),
            submitted_at: datetime!(2026-12-05 16:40:00.5 +07:00),
            points: Some(Points {
                given: 8.0,
                maximum: 10.0,
            }),
            grading_progress: GradingProgress::FullyGraded,
        };
        assert_eq!(
            serde_json::to_value(&score).expect("a score"),
            json!({
                "userId": "user-7",
                "timestamp": "2026-12-05T10:00:00.000Z",
                "submission": { "submittedAt": "2026-12-05T09:40:00.500Z" },
                "scoreGiven": 8.0,
                "scoreMaximum": 10.0,
                "activityProgress": "Completed",
                "gradingProgress": "FullyGraded",
            })
        );
    }

    #[test]
    fn a_score_without_points_names_neither_given_nor_maximum() {
        let score = Score {
            user_id: "user-7".to_owned(),
            timestamp: datetime!(2026-12-05 10:00:00.123456 UTC),
            submitted_at: datetime!(2026-12-05 09:40:00 UTC),
            points: None,
            grading_progress: GradingProgress::PendingManual,
        };
        assert_eq!(
            serde_json::to_value(&score).expect("a score"),
            json!({
                "userId": "user-7",
                "timestamp": "2026-12-05T10:00:00.123Z",
                "submission": { "submittedAt": "2026-12-05T09:40:00.000Z" },
                "activityProgress": "Completed",
                "gradingProgress": "PendingManual",
            })
        );
    }

    #[test]
    fn the_score_service_appends_scores_to_the_path_and_keeps_the_query() {
        let line_item =
            Url::parse("https://platform.example/lineitems/7/lineitem?type=a").expect("a URL");
        assert_eq!(
            score_service_url(&line_item).map(String::from).as_deref(),
            Some("https://platform.example/lineitems/7/lineitem/scores?type=a")
        );
        let trailing = Url::parse("https://platform.example/lineitems/7/").expect("a URL");
        assert_eq!(
            score_service_url(&trailing).map(String::from).as_deref(),
            Some("https://platform.example/lineitems/7/scores")
        );
    }
}
