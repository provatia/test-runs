//! The portable custom interaction, whose module may produce any value of
//! the variable it is bound to: "The value returned must follow the format
//! defined in Appendix C" (QTI 3 Best Practices and Implementation Guide,
//! section 3.7.12.7.3), the binding of every base type and cardinality;
//! but the recording interaction, which the player runs itself, whose
//! response is a file of the type `audio` (`specs/kernel/candidate-session`
//! "Files of portable custom interactions").

use provatia_qti::Identifier;
use provatia_qti::content::PortableCustomInteraction;

use super::file::FileUpload;
use super::{Bound, Interaction};

/// The type identifier of the recording interaction.
pub const RECORDING_INTERACTION: &str = "urn:provatia:interaction:recording";

impl Bound for PortableCustomInteraction {
    fn bound(&self) -> (&Identifier, Interaction) {
        let interaction = if self.custom_interaction_type_identifier == RECORDING_INTERACTION {
            Interaction::File(FileUpload::audio())
        } else {
            Interaction::Portable
        };
        (&self.response_identifier, interaction)
    }
}
