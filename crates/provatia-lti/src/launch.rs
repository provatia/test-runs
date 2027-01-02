//! The validation of an ID token as an LTI message: a resource link launch
//! request, LTI 1.3 Core, section 5, or a deep linking request, LTI Deep
//! Linking 2.0, section 4.4.

use std::collections::BTreeMap;
use std::time::Duration;

use jsonwebtoken::get_current_timestamp;
use serde::de::{self, IgnoredAny};
use serde::{Deserialize, Deserializer};
use thiserror::Error;

use crate::deep_linking::DeepLinkingSettings;
use crate::grade_services::GradeServices;
use crate::key_sets::{LEEWAY_SECONDS, VerificationError};
use crate::platform::Platform;

/// The only LTI version this crate reads and writes, LTI 1.3 Core, section
/// 5.3.2, and Deep Linking 2.0, section 4.5.3.
pub(crate) const LTI_VERSION: &str = "1.3.0";

/// The longest subject claim and the longest identifier of a resource link,
/// in bytes: LTI 1.3 Core, sections 5.3.5 and 5.3.6, lets neither exceed 255
/// ASCII characters.
const MAX_IDENTIFIER_BYTES: usize = 255;

/// The message type of a resource link launch request, LTI 1.3 Core,
/// section 5.3.1.
const RESOURCE_LINK_REQUEST: &str = "LtiResourceLinkRequest";

/// The message type of a deep linking request, Deep Linking 2.0, section
/// 4.4.2.
const DEEP_LINKING_REQUEST: &str = "LtiDeepLinkingRequest";

/// The claim naming a resource link launch's target, LTI 1.3 Core, section
/// 5.3.4.
const TARGET_LINK_URI_CLAIM: &str = "https://purl.imsglobal.org/spec/lti/claim/target_link_uri";

/// The claim of a launch's resource link, LTI 1.3 Core, section 5.3.5.
const RESOURCE_LINK_CLAIM: &str = "https://purl.imsglobal.org/spec/lti/claim/resource_link";

/// The claim of the user's roles, LTI 1.3 Core, section 5.3.7.
const ROLES_CLAIM: &str = "https://purl.imsglobal.org/spec/lti/claim/roles";

/// The claim of a deep linking request's settings, Deep Linking 2.0,
/// section 4.4.1.
const DEEP_LINKING_SETTINGS_CLAIM: &str =
    "https://purl.imsglobal.org/spec/lti-dl/claim/deep_linking_settings";

/// The context role `Learner` of the LIS vocabulary, LTI 1.3 Core,
/// appendix A.2.3.
const LEARNER: &str = "http://purl.imsglobal.org/vocab/lis/v2/membership#Learner";

/// The prefix of the sub-roles of `Learner`, appendix A.2.3.1.
const LEARNER_SUB_ROLE: &str = "http://purl.imsglobal.org/vocab/lis/v2/membership/Learner#";

/// The prefixes of the system and the institution roles of the LIS
/// vocabulary, appendices A.2.1 and A.2.2, and the deprecated one of both.
const PERSON_ROLES: [&str; 3] = [
    "http://purl.imsglobal.org/vocab/lis/v2/system/person#",
    "http://purl.imsglobal.org/vocab/lis/v2/institution/person#",
    "http://purl.imsglobal.org/vocab/lis/v2/person#",
];

/// An LTI message that the tool has accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    /// The issuer identifier of the learning platform.
    pub issuer: String,
    /// The deployment the message is for.
    pub deployment_id: String,
    /// The user's identifier at the learning platform, or `None` for an
    /// anonymous launch (LTI 1.3 Core, section 5.3.6.1).
    pub subject: Option<String>,
    /// The URIs of the user's roles in the message's context; none for a
    /// deep linking request without the roles claim, which Deep Linking
    /// 2.0, section 4.4.9, makes optional.
    pub roles: Vec<String>,
    /// The tag (BCP 47) of the language that the learning platform shows the
    /// user, when its launch presentation claim names one (LTI 1.3 Core,
    /// section 5.4.4).
    pub locale: Option<String>,
    /// What the message asks of the tool.
    pub message: Message,
}

/// A message whose ID token holds, from a deployment that the tool has yet to
/// look up among those it accepts messages for. A learning platform may have
/// thousands, such as one of each course.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct PendingLaunch(Launch);

impl PendingLaunch {
    /// The deployment the message is for.
    #[must_use]
    pub fn deployment_id(&self) -> &str {
        &self.0.deployment_id
    }

    /// The launch, when its deployment `is_registered`.
    ///
    /// # Errors
    ///
    /// Rejects the launch when it is not.
    pub fn complete(self, is_registered: bool) -> Result<Launch, LaunchError> {
        if is_registered {
            Ok(self.0)
        } else {
            Err(LaunchError::UnknownDeployment(self.0.deployment_id))
        }
    }
}

impl Launch {
    /// Whether the user is a learner in the launch's context: their roles
    /// include `Learner`, by its URI, by a sub-role of it, or by the simple
    /// name that appendix A.2.3 lets a learning platform send.
    ///
    /// # Examples
    ///
    /// ```
    /// use provatia_lti::{Launch, Message, ResourceLink};
    ///
    /// let launch = Launch {
    ///     issuer: "https://platform.example".to_owned(),
    ///     deployment_id: "1".to_owned(),
    ///     subject: Some("user-7".to_owned()),
    ///     roles: vec![
    ///         "http://purl.imsglobal.org/vocab/lis/v2/membership/Learner#NonCreditLearner"
    ///             .to_owned(),
    ///     ],
    ///     locale: Some("id".to_owned()),
    ///     message: Message::ResourceLink {
    ///         resource_link: ResourceLink { id: "link-1".to_owned() },
    ///         grade_services: None,
    ///         custom: Default::default(),
    ///     },
    /// };
    /// assert!(launch.is_learner());
    /// ```
    #[must_use]
    pub fn is_learner(&self) -> bool {
        self.roles
            .iter()
            .any(|role| role == LEARNER || role == "Learner" || role.starts_with(LEARNER_SUB_ROLE))
    }

    /// Whether the user's roles say of them only that they learn at the
    /// institution: `Student`, `Learner`, or `ProspectiveStudent`, beside no
    /// role but `User` and `None`, which give nobody a task. Such a user is no
    /// learner in the launch's context, and no teacher either.
    #[must_use]
    pub fn is_only_institution_learner(&self) -> bool {
        let mut learns = false;
        for role in &self.roles {
            match PERSON_ROLES
                .iter()
                .find_map(|prefix| role.strip_prefix(prefix))
            {
                Some("Student" | "Learner" | "ProspectiveStudent") => learns = true,
                Some("User" | "None") => {}
                _ => return false,
            }
        }
        learns
    }
}

/// What an accepted message asks of the tool, by its message type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// A resource link launch request, LTI 1.3 Core, section 5.3: the user
    /// follows a resource link to the tool.
    ResourceLink {
        /// The resource link launched.
        resource_link: ResourceLink,
        /// The Assignment and Grade Services the tool may use for the
        /// launch, when the learning platform offers any.
        grade_services: Option<GradeServices>,
        /// The custom parameters of the link (LTI 1.3 Core, section
        /// 5.4.6), such as those a deep linking response gave it.
        custom: BTreeMap<String, String>,
    },
    /// A deep linking request, Deep Linking 2.0, section 4.4: the user
    /// chooses what of the tool's to link to.
    DeepLinking(DeepLinkingSettings),
}

/// The resource link of a launch, LTI 1.3 Core, section 5.3.5.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ResourceLink {
    /// The link's identifier, unique within the deployment, of at most 255
    /// bytes.
    #[serde(deserialize_with = "identifier")]
    pub id: String,
}

/// An identifier of at most [`MAX_IDENTIFIER_BYTES`].
fn identifier<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let identifier = String::deserialize(deserializer)?;
    if identifier.len() > MAX_IDENTIFIER_BYTES {
        return Err(de::Error::invalid_length(
            identifier.len(),
            &"an identifier of at most 255 bytes",
        ));
    }
    Ok(identifier)
}

/// The [`identifier`] of a claim that a message may lack.
fn optional_identifier<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    #[derive(Deserialize)]
    struct Identifier(#[serde(deserialize_with = "identifier")] String);
    Option::<Identifier>::deserialize(deserializer)
        .map(|identifier| identifier.map(|Identifier(identifier)| identifier))
}

/// An LTI message the tool must not accept. No failure passes on a
/// retry of the same authentication response; the user launches again.
#[derive(Debug, Error)]
pub enum LaunchError {
    /// The authentication response's state is not the login's.
    #[error("the state is not the login's")]
    StateMismatch,
    /// The learning platform answered the authentication request with an
    /// error.
    #[error(
        "the learning platform refused the login: {error}{}",
        .description.as_ref().map_or_default(|description| format!(" ({description})"))
    )]
    ErrorResponse {
        /// The OpenID Connect error code, such as `login_required`.
        error: String,
        /// The learning platform's text for people, when it sends one.
        description: Option<String>,
    },
    /// The authentication response carries neither an ID token nor an
    /// error.
    #[error("the response carries no ID token")]
    MissingIdToken,
    /// The ID token's signature, lifetime, or form is not valid.
    #[error("the ID token is not valid")]
    Token(#[from] VerificationError),
    /// The issuer is not the registered learning platform's.
    #[error("the issuer is not the registered learning platform's")]
    WrongIssuer,
    /// The audience is not the tool's client identifier alone.
    #[error("the audience is not the tool's client identifier")]
    WrongAudience,
    /// The authorised party is not the tool's client identifier.
    #[error("the authorised party is not the tool's client identifier")]
    WrongAuthorizedParty,
    /// The ID token's `iat` claim is in the future.
    #[error("the ID token's iat claim is in the future")]
    IssuedAhead,
    /// The nonce is not the one the tool issued for the login.
    #[error("the nonce is not the one issued for the login")]
    NonceMismatch,
    /// The message is for an LTI version other than 1.3.0.
    #[error("LTI version {0} is not 1.3.0")]
    UnsupportedVersion(String),
    /// The deployment is not registered for the learning platform.
    #[error("deployment {0} is not registered")]
    UnknownDeployment(String),
    /// The message is neither a resource link launch request nor a deep
    /// linking request.
    #[error("message type {0} is not supported")]
    UnsupportedMessageType(String),
    /// The message lacks this claim, which its message type requires.
    #[error("the message has no claim {0}")]
    MissingClaim(&'static str),
}

/// The claims of an ID token that carries an LTI message. Claims this crate
/// does not read, such as the user's name and email address, are not
/// deserialised, as LTI 1.3 Core, section 4.3, permits. A claim that only
/// some message types require is optional here, and checked for its type.
#[derive(Deserialize)]
pub(crate) struct IdTokenClaims {
    iss: String,
    aud: Audience,
    azp: Option<String>,
    iat: f64,
    nonce: String,
    #[serde(default, deserialize_with = "optional_identifier")]
    sub: Option<String>,
    #[serde(rename = "https://purl.imsglobal.org/spec/lti/claim/message_type")]
    message_type: String,
    #[serde(rename = "https://purl.imsglobal.org/spec/lti/claim/version")]
    version: String,
    #[serde(rename = "https://purl.imsglobal.org/spec/lti/claim/deployment_id")]
    deployment_id: String,
    /// Required of a resource link launch, and not returned: the launch is
    /// at the tool's launch endpoint whatever its target.
    #[serde(rename = "https://purl.imsglobal.org/spec/lti/claim/target_link_uri")]
    target_link_uri: Option<IgnoredAny>,
    #[serde(rename = "https://purl.imsglobal.org/spec/lti/claim/resource_link")]
    resource_link: Option<ResourceLink>,
    #[serde(rename = "https://purl.imsglobal.org/spec/lti/claim/roles")]
    roles: Option<Vec<String>>,
    #[serde(rename = "https://purl.imsglobal.org/spec/lti/claim/launch_presentation")]
    launch_presentation: Option<LaunchPresentation>,
    #[serde(rename = "https://purl.imsglobal.org/spec/lti-ags/claim/endpoint")]
    grade_services: Option<GradeServices>,
    #[serde(rename = "https://purl.imsglobal.org/spec/lti/claim/custom", default)]
    custom: BTreeMap<String, String>,
    #[serde(rename = "https://purl.imsglobal.org/spec/lti-dl/claim/deep_linking_settings")]
    deep_linking_settings: Option<DeepLinkingSettings>,
}

/// The member of the launch presentation claim that this crate reads, LTI
/// 1.3 Core, section 5.4.4.
#[derive(Deserialize)]
struct LaunchPresentation {
    locale: Option<String>,
}

/// The `aud` claim of a JSON Web Token: one audience, or several (RFC 7519,
/// section 4.1.3).
#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Audience {
    /// One audience, written as a string.
    One(String),
    /// Audiences written as a list.
    Many(Vec<String>),
}

impl Audience {
    /// Whether the audiences are `client_id` and nothing else. The Security
    /// Framework, section 5.1.3, requires an ID token's audience to contain
    /// the client identifier, which an empty list does not.
    pub(crate) fn is_only(&self, client_id: &str) -> bool {
        match self {
            Self::One(audience) => audience == client_id,
            Self::Many(audiences) => {
                !audiences.is_empty() && audiences.iter().all(|audience| audience == client_id)
            }
        }
    }
}

/// Validates the verified `claims` of an ID token against `platform` and the
/// `nonce` the tool issued.
pub(crate) fn validate_claims(
    platform: &Platform,
    nonce: &str,
    claims: IdTokenClaims,
) -> Result<PendingLaunch, LaunchError> {
    if claims.iss != platform.issuer {
        return Err(LaunchError::WrongIssuer);
    }
    if !claims.aud.is_only(&platform.client_id) {
        return Err(LaunchError::WrongAudience);
    }
    if claims.azp.is_some_and(|party| party != platform.client_id) {
        return Err(LaunchError::WrongAuthorizedParty);
    }
    let latest = Duration::from_secs(get_current_timestamp() + LEEWAY_SECONDS);
    if claims.iat > latest.as_secs_f64() {
        return Err(LaunchError::IssuedAhead);
    }
    if claims.nonce != nonce {
        return Err(LaunchError::NonceMismatch);
    }
    if claims.version != LTI_VERSION {
        return Err(LaunchError::UnsupportedVersion(claims.version));
    }
    let (roles, message) = match claims.message_type.as_str() {
        RESOURCE_LINK_REQUEST => {
            claims
                .target_link_uri
                .ok_or(LaunchError::MissingClaim(TARGET_LINK_URI_CLAIM))?;
            let roles = claims.roles.ok_or(LaunchError::MissingClaim(ROLES_CLAIM))?;
            let resource_link = claims
                .resource_link
                .ok_or(LaunchError::MissingClaim(RESOURCE_LINK_CLAIM))?;
            let message = Message::ResourceLink {
                resource_link,
                grade_services: claims.grade_services,
                custom: claims.custom,
            };
            (roles, message)
        }
        DEEP_LINKING_REQUEST => {
            let settings = claims
                .deep_linking_settings
                .ok_or(LaunchError::MissingClaim(DEEP_LINKING_SETTINGS_CLAIM))?;
            (
                claims.roles.unwrap_or_default(),
                Message::DeepLinking(settings),
            )
        }
        _ => return Err(LaunchError::UnsupportedMessageType(claims.message_type)),
    };
    Ok(PendingLaunch(Launch {
        issuer: claims.iss,
        deployment_id: claims.deployment_id,
        subject: claims.sub.filter(|subject| !subject.trim().is_empty()),
        roles,
        locale: claims
            .launch_presentation
            .and_then(|presentation| presentation.locale),
        message,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_roles(roles: &[&str]) -> Launch {
        Launch {
            issuer: "https://platform.example".to_owned(),
            deployment_id: "1".to_owned(),
            subject: Some("user".to_owned()),
            roles: roles.iter().map(|role| (*role).to_owned()).collect(),
            locale: None,
            message: Message::ResourceLink {
                resource_link: ResourceLink {
                    id: "link".to_owned(),
                },
                grade_services: None,
                custom: BTreeMap::new(),
            },
        }
    }

    /// lti/launches#Learner sub-role or simple name
    #[test]
    fn a_learner_is_recognized_by_uri_sub_role_or_simple_name() {
        for role in [
            "http://purl.imsglobal.org/vocab/lis/v2/membership#Learner",
            "http://purl.imsglobal.org/vocab/lis/v2/membership/Learner#NonCreditLearner",
            "Learner",
        ] {
            assert!(with_roles(&[role]).is_learner(), "{role}");
        }
    }

    #[test]
    fn other_roles_are_not_learners() {
        for roles in [
            &[][..],
            &["http://purl.imsglobal.org/vocab/lis/v2/membership#Instructor"][..],
            &["http://purl.imsglobal.org/vocab/lis/v2/institution/person#Student"][..],
            &["http://purl.imsglobal.org/vocab/lis/v2/membership#LearnerX"][..],
        ] {
            assert!(!with_roles(roles).is_learner(), "{roles:?}");
        }
    }

    /// lti/deep-linking#Deep linking request of an institution's student
    #[test]
    fn who_only_learns_at_the_institution_is_recognized_whatever_else_says_nothing() {
        const SYSTEM_USER: &str = "http://purl.imsglobal.org/vocab/lis/v2/system/person#User";
        for roles in [
            &["http://purl.imsglobal.org/vocab/lis/v2/institution/person#Student"][..],
            &["http://purl.imsglobal.org/vocab/lis/v2/institution/person#Learner"][..],
            &["http://purl.imsglobal.org/vocab/lis/v2/institution/person#ProspectiveStudent"][..],
            &["http://purl.imsglobal.org/vocab/lis/v2/person#Student"][..],
            &[
                SYSTEM_USER,
                "http://purl.imsglobal.org/vocab/lis/v2/institution/person#Student",
            ][..],
        ] {
            assert!(with_roles(roles).is_only_institution_learner(), "{roles:?}");
        }
    }

    /// lti/deep-linking#Deep linking request of an institution's instructor
    #[test]
    fn who_teaches_or_whose_roles_name_no_learner_is_not_only_a_learner() {
        const STUDENT: &str = "http://purl.imsglobal.org/vocab/lis/v2/institution/person#Student";
        for roles in [
            &[][..],
            &["http://purl.imsglobal.org/vocab/lis/v2/system/person#User"][..],
            &["http://purl.imsglobal.org/vocab/lis/v2/institution/person#Instructor"][..],
            &["http://purl.imsglobal.org/vocab/lis/v2/institution/person#Administrator"][..],
            &[
                STUDENT,
                "http://purl.imsglobal.org/vocab/lis/v2/membership#Instructor",
            ][..],
            &[
                STUDENT,
                "http://purl.imsglobal.org/vocab/lis/v2/membership/Instructor#TeachingAssistant",
            ][..],
        ] {
            assert!(
                !with_roles(roles).is_only_institution_learner(),
                "{roles:?}"
            );
        }
    }
}
