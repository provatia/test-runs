//! One item instance of a test session, from which its item session is
//! derived.

use std::collections::BTreeMap;

use provatia_qti::{Identifier, VariableValue};
use serde_json::Value as Json;

use super::record::InstanceRecord;
use super::setup::SessionContext;
use super::{ItemKey, Place, TestContent};
use crate::item_session::ItemSession;
use crate::random::Random;
use crate::saved;

/// One item instance of a test session, at a position of its plan, which
/// gives its key.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ItemInstance {
    /// The categories of its reference.
    pub(super) categories: Vec<Identifier>,
    /// The sections that contain the item, outermost first.
    pub(super) sections: Vec<Identifier>,
    /// The seed of its session's randomness, from which its initial session
    /// is derived.
    pub(super) seed: u64,
    /// The values by template variable that replace their declared defaults
    /// in its session, which the template defaults of its reference gave
    /// when the test session was created and entered the item; empty for an
    /// item entered later, whose session holds the values they gave then.
    pub(super) template_defaults: BTreeMap<Identifier, VariableValue>,
    /// Its session, or `None` while the candidate was never at the item,
    /// whose session is derived from the seed and the template defaults
    /// when needed
    /// ([`TestSession::derived_session`](super::TestSession::derived_session)).
    pub(super) session: Option<ItemSession>,
}

impl ItemInstance {
    /// The instance of the item `place` holds, with a seed drawn from
    /// `random`, and no template defaults.
    pub(super) fn created(place: &Place, random: &Random) -> Self {
        Self {
            categories: place.categories.clone(),
            sections: place.sections.clone(),
            seed: random.next_u64(),
            template_defaults: BTreeMap::new(),
            session: None,
        }
    }

    /// The instance part of the serialised form of the instance of `key`.
    pub(super) fn save(&self, key: &ItemKey) -> Json {
        saved::to_versioned(&InstanceRecord {
            occurrence: key.occurrence,
            categories: self.categories.clone(),
            sections: self.sections.clone(),
            seed: self.seed,
            template_defaults: saved::to_saved(&self.template_defaults),
        })
    }

    /// The initial session of the instance's item, which `place` of
    /// `content` holds, derived from the seed and `template_defaults`,
    /// with the attempts its item session control allows, validating
    /// responses as it asks in a part that submits its items individually,
    /// and with the session's context `context`.
    pub(super) fn initial_session(
        &self,
        content: &TestContent,
        place: &Place,
        session_context: Option<&SessionContext>,
    ) -> ItemSession {
        self.session_with(
            content,
            place,
            session_context,
            self.template_defaults.clone(),
        )
    }

    /// The initial session of the instance's item, as
    /// [`ItemInstance::initial_session`] derives it, with the values by
    /// template variable `template_defaults` in place of the instance's.
    pub(super) fn session_with(
        &self,
        content: &TestContent,
        place: &Place,
        session_context: Option<&SessionContext>,
        template_defaults: BTreeMap<Identifier, VariableValue>,
    ) -> ItemSession {
        let control = place.control;
        ItemSession::in_test(
            &place.item,
            self.seed,
            template_defaults,
            control.validate_responses && !content.simultaneous(&place.test_part),
            control.max_attempts,
            session_context.map_or(VariableValue::Null, |session_context| {
                session_context.qti_context.clone()
            }),
            SessionContext::item_values(session_context, &place.item),
        )
    }
}
