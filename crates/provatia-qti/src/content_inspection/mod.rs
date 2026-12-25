//! Content inspection: what a document declares, and the conformance
//! features and vendor-defined extensions it uses, read without executing
//! it; a document as one role is to see it, and the catalog cards a PNP
//! document selects in it; and the resources a document loads.

mod asset_references;
mod catalog_cards;
mod describe;
mod feature;
mod inventory;
mod misfit_rules;
mod unmatched_keys;
mod vendor_extensions;
mod view;

pub(crate) use asset_references::carries_reference;
pub use asset_references::{AssetHref, AssetKind, rewrite_file_references, visit_asset_references};
pub use catalog_cards::CatalogCard;
pub use describe::{
    AdaptiveSection, ContextVariable, Description, DocumentKind, Outcome, PartStructure,
    SectionStructure, SectionsDescription, TestStructure, TimeLimitsDescription, UsedInteraction,
};
pub use feature::Feature;
pub use misfit_rules::MisfitRule;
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
