//! The kind `spoken`: an answer that a candidate records and a marker
//! scores, as an item of the portable custom interaction that records
//! (`docs/player.md`).

use provatia_api::fingerprint;
use serde::Serialize;
use utoipa::ToSchema;

use super::choices::asked;
use super::points::Points;
use super::reading::Reading;
use super::scoring::{self, Scoring};
use super::texts::Text;
use super::tree::Element;
use super::{Ask, Written};

/// The type identifier of the interaction that records.
pub const RECORDING: &str = "urn:provatia:interaction:recording";

/// The module that a spoken question loads in a player that does not run its
/// own, which stands in the root of each.
pub const MODULE: &str = include_str!("recording.js");

/// How the path of a module that records begins, from the top of a root, and
/// the whole of it in a package written elsewhere; without the extension
/// that its loader adds.
const MODULES: &str = "modules/recording";

/// The path of [`MODULE`], without the extension that its loader adds: named
/// by a digest of it, so that questions of two releases, whose modules
/// differ, are exported together.
fn module_name() -> String {
    let digest = fingerprint("recording module", &[MODULE.as_bytes()]);
    format!(
        "{MODULES}-{}",
        base16ct::lower::encode_string(&digest[..16])
    )
}

/// The path of [`MODULE`], from the top of a root.
#[must_use]
pub fn module_path() -> String {
    format!("{}.js", module_name())
}

/// Whether `path` names a module that records, that of this release or of
/// another.
pub(super) fn is_module(path: &str) -> bool {
    path.strip_prefix(MODULES).is_some_and(|rest| {
        rest.is_empty()
            || rest.strip_prefix('-').is_some_and(|digest| {
                digest.len() == 32 && digest.bytes().all(|digit| digit.is_ascii_hexdigit())
            })
    })
}

/// The attribute that lets a candidate end the preparation.
const BEGIN_EARLY: &str = "data-begin-early";

/// The attribute that lets a candidate end the recording, and hear it.
const PLAYBACK: &str = "data-playback";

/// What a spoken question states beside its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Spoken {
    /// The seconds to prepare, before the recording begins.
    #[schema(maximum = 600)]
    pub prepare_seconds: u16,
    /// The seconds to speak, at most.
    #[schema(minimum = 1, maximum = 600)]
    pub speak_seconds: u16,
    /// Whether a candidate may end the preparation, and speak at once;
    /// `false` when absent.
    #[schema(required = false)]
    pub begin_early: bool,
    /// Whether a candidate may end the recording, and hear it; `false` when
    /// absent.
    #[schema(required = false)]
    pub playback: bool,
    /// How to mark an answer, which markers read beside each and candidates
    /// never do.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Text, nullable = false)]
    pub guide: Option<Text>,
}

impl Spoken {
    /// The answer to `ask` as a part of an item.
    pub(super) fn write(&self, ask: &Ask<'_>) -> Written {
        let module = Element::new("qti-interaction-module")
            .with("id", "recording")
            .with("primary-path", module_name());
        let interaction = Element::new("qti-portable-custom-interaction")
            .with("response-identifier", ask.response)
            .with("module", "recording")
            .with("custom-interaction-type-identifier", RECORDING)
            .with("data-preparation-seconds", self.prepare_seconds)
            .with("data-response-seconds", self.speak_seconds)
            .with_optional(BEGIN_EARLY, self.begin_early.then_some(true))
            .with_optional(PLAYBACK, self.playback.then_some(true))
            .child(Element::new("qti-interaction-modules").child(module))
            .child(Element::new("qti-interaction-markup"));
        let mut body = asked(ask.text, interaction);
        body.extend(self.guide.as_ref().map(scoring::guide));
        Written {
            responses: vec![scoring::open_response(ask.response, "file")],
            body,
            scoring: Scoring::Marked(ask.points),
        }
    }

    /// The answers of the item of `reading`, and its points.
    pub(super) fn read(reading: &mut Reading<'_>) -> Option<(Self, Option<Points>)> {
        let mut seconds = |name: &str| {
            let seconds = reading.interaction.attribute(name);
            let seconds = seconds.and_then(|seconds| seconds.trim().parse().ok());
            if seconds.is_none() {
                reading.lacks(&format!("{name} of qti-portable-custom-interaction"));
            }
            seconds
        };
        let prepare_seconds = seconds("data-preparation-seconds");
        let speak_seconds = seconds("data-response-seconds");
        let lets = |name| reading.interaction.attribute(name) == Some("true");
        let spoken = Self {
            prepare_seconds: prepare_seconds?,
            speak_seconds: speak_seconds?,
            begin_early: lets(BEGIN_EARLY),
            playback: lets(PLAYBACK),
            guide: reading.guide(),
        };
        Some((spoken, reading.points_of_marker()))
    }
}
