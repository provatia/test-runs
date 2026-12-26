//! The media interaction, whose response counts the plays of its media.

use provatia_qti::Identifier;
use provatia_qti::content::MediaInteraction;

use super::{Bound, Interaction, Limit};

/// Plays of a media object, within the limit `max_plays`. The response
/// counts them, "the number of times the media object was experienced"
/// (QTI 3.0.1 information model, section 2.4.4.2), so only a play sets it,
/// and a response given otherwise is rejected.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Media {
    max_plays: Limit,
}

impl Media {
    /// The count of plays after `played` plays and one more, or `None` when
    /// the media may not be played again.
    pub(crate) fn play(&self, played: i64) -> Option<i64> {
        let plays = played.saturating_add(1);
        usize::try_from(plays)
            .is_ok_and(|plays| self.max_plays.admits(plays))
            .then_some(plays)
    }

    /// The `max-plays` of the interaction, 0 for no limit.
    pub(crate) fn max_plays(&self) -> u64 {
        self.max_plays.most()
    }
}

impl Bound for MediaInteraction {
    fn bound(&self) -> (&Identifier, Interaction) {
        let media = Media {
            max_plays: Limit::of(self.max_plays()),
        };
        (&self.response_identifier, Interaction::Media(media))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_media_object_plays_up_to_max_plays_or_without_limit_at_0() {
        let twice = Media {
            max_plays: Limit::of(2),
        };
        assert_eq!(twice.play(0), Some(1));
        assert_eq!(twice.play(1), Some(2));
        assert_eq!(twice.play(2), None);
        let unlimited = Media {
            max_plays: Limit::of(0),
        };
        assert_eq!(unlimited.play(41), Some(42));
        assert_eq!(unlimited.play(i64::MAX), Some(i64::MAX));
    }
}
