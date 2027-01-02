//! Content inspection: what a document declares, the vendor-defined
//! extensions it uses, what one answer to an item gives, the keys that no
//! candidate can give, and the entries of its mappings that no answer
//! reaches, read without executing it; a document as one role is to see it,
//! an item as one version asks it and another explains it, and the catalog
//! cards a PNP document selects in it; and the resources a document loads.

mod answer_scores;
mod asset_references;
mod catalog_cards;
mod changes;
mod describe;
mod explanations;
mod hidden_entries;
mod unmatched_keys;
mod unreached_entries;
mod vendor_extensions;
mod view;

pub use answer_scores::{AnswerScores, Cost, Penalty};
pub use asset_references::{AssetHref, AssetKind, rewrite_file_references, visit_asset_references};
pub(crate) use asset_references::{carries_reference, check_assets};
pub use catalog_cards::CatalogCard;
pub use changes::ItemChange;
pub use describe::{
    AdaptiveSection, ContextVariable, Description, DocumentKind, ItemInTest, Outcome, PartChoice,
    PartStructure, SectionStructure, SectionsDescription, TestStructure, TimeLimitsDescription,
    UsedInteraction,
};
pub use hidden_entries::HiddenEntries;
pub use unmatched_keys::UnmatchedKey;
pub use vendor_extensions::{VendorExtension, VendorExtensionKind};

use crate::content::walk_fields;
use crate::item::{
    AssessmentItem, AssessmentStimulus, CompanionMaterialsInfo, ItemBody, StimulusBody,
};

// The content of each document, walked in document order.
walk_fields!(AssessmentItem {
    companion_materials_info,
    stylesheets,
    item_body,
    catalog_info,
    modal_feedbacks
});
walk_fields!(CompanionMaterialsInfo { extensions });
walk_fields!(ItemBody { content });
walk_fields!(AssessmentStimulus {
    stylesheets,
    stimulus_body,
    catalog_info
});
walk_fields!(StimulusBody { content });
